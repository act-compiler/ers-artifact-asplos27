// Sliced from risinglight src/planner/rules/plan.rs: its 4 custom Appliers, hoisted to top level.

use std::collections::HashSet;

use egg::{Applier, Id, PatternAst, Subst, Symbol};
use itertools::Itertools;

use crate::domain::{pattern, var, EGraph, Expr, ExprAnalysis, ExprExt, Pattern};

/// Returns an applier that replaces `?column0` with the first column of `?subquery`.
pub fn apply_column0(pattern_str: &str) -> impl Applier<Expr, ExprAnalysis> {
  ApplyColumn0 {
    pattern: pattern(pattern_str),
    subquery: var("?subquery"),
    column0: var("?column0"),
  }
}

struct ApplyColumn0 {
  pattern: Pattern,
  subquery: egg::Var,
  column0: egg::Var,
}

impl Applier<Expr, ExprAnalysis> for ApplyColumn0 {
  fn apply_one(
    &self,
    egraph: &mut EGraph,
    eclass: Id,
    subst: &Subst,
    searcher_ast: Option<&PatternAst<Expr>>,
    rule_name: Symbol,
  ) -> Vec<Id> {
    let mut id = egraph[subst[self.subquery]].data.schema[0];
    if !egraph[id]
      .nodes
      .iter()
      .any(|e| matches!(e, Expr::Column(_) | Expr::Ref(_)))
    {
      id = egraph.add(Expr::Ref(id));
    }
    let mut subst = subst.clone();
    subst.insert(self.column0, id);
    self
      .pattern
      .apply_one(egraph, eclass, &subst, searcher_ast, rule_name)
  }
}

/// Returns an applier that replaces `?new_keys` with the schema of `?left` (|| `?keys`).
pub fn extract_key(pattern_str: &str) -> impl Applier<Expr, ExprAnalysis> {
  ExtractKey {
    pattern: pattern(pattern_str),
    left: var("?left"),
    keys: var("?keys"),
    new_keys: var("?new_keys"),
  }
}

struct ExtractKey {
  pattern: Pattern,
  left: egg::Var,
  keys: egg::Var,
  new_keys: egg::Var,
}

impl Applier<Expr, ExprAnalysis> for ExtractKey {
  fn apply_one(
    &self,
    egraph: &mut EGraph,
    eclass: Id,
    subst: &Subst,
    searcher_ast: Option<&PatternAst<Expr>>,
    rule_name: Symbol,
  ) -> Vec<Id> {
    let mut new_keys = egraph[subst[self.left]].data.schema.clone();
    if let Some(keys_id) = subst.get(self.keys) {
      new_keys.extend_from_slice(&egraph[*keys_id].data.schema);
    }
    let id = egraph.add(Expr::List(new_keys.into()));
    let mut subst = subst.clone();
    subst.insert(self.new_keys, id);
    self
      .pattern
      .apply_one(egraph, eclass, &subst, searcher_ast, rule_name)
  }
}

/// Returns an applier that:
/// 1. collect all used columns from `[?vars]`.
/// 2. generate a `proj` node over `?child`, `?left` or `?right`. the projection list is the
///    intersection of used and produced columns.
/// 3. apply the rest `pattern`.
pub fn apply_proj(pattern_str: &str) -> impl Applier<Expr, ExprAnalysis> {
  ProjectionPushdown {
    pattern: pattern(&pattern_str.replace(['[', ']'], "")),
    used: pattern_str
      .split_whitespace()
      .filter(|s| s.starts_with('[') && s.ends_with(']'))
      .map(|s| var(&s[1..s.len() - 1]))
      .collect(),
    children: ["?child", "?left", "?right"]
      .into_iter()
      .filter(|s| pattern_str.contains(s))
      .map(var)
      .collect(),
  }
}

struct ProjectionPushdown {
  pattern: Pattern,
  used: Vec<egg::Var>,
  children: Vec<egg::Var>,
}

impl Applier<Expr, ExprAnalysis> for ProjectionPushdown {
  fn apply_one(
    &self,
    egraph: &mut EGraph,
    eclass: Id,
    subst: &Subst,
    searcher_ast: Option<&PatternAst<Expr>>,
    rule_name: Symbol,
  ) -> Vec<Id> {
    let used = (self.used.iter())
      .flat_map(|v| &egraph[subst[*v]].data.columns)
      .cloned()
      .collect::<HashSet<Expr>>();

    let mut subst = subst.clone();
    for &child in &self.children {
      // filter out unused columns from child's schema
      let child_id = subst[child];
      let filtered = produced(egraph, child_id)
        .filter(|col| used.contains(col))
        .collect_vec();
      let filtered_ids = filtered.into_iter().map(|col| egraph.add(col)).collect();
      let id = egraph.add(Expr::List(filtered_ids));
      let id = egraph.add(Expr::Proj([id, child_id]));
      subst.insert(child, id);
    }

    self
      .pattern
      .apply_one(egraph, eclass, &subst, searcher_ast, rule_name)
  }
}

/// Returns an applier that:
/// 1. collect all used columns from `?exprs` and `?filter`.
/// 2. filter out unused columns from `?columns`.
/// 3. apply the rest `pattern`.
pub fn column_prune(pattern_str: &str) -> impl Applier<Expr, ExprAnalysis> {
  ColumnPrune {
    pattern: pattern(pattern_str),
    used: [var("?exprs"), var("?filter")],
    columns: var("?columns"),
  }
}

struct ColumnPrune {
  pattern: Pattern,
  used: [egg::Var; 2],
  columns: egg::Var,
}

impl Applier<Expr, ExprAnalysis> for ColumnPrune {
  fn apply_one(
    &self,
    egraph: &mut EGraph,
    eclass: Id,
    subst: &Subst,
    searcher_ast: Option<&PatternAst<Expr>>,
    rule_name: Symbol,
  ) -> Vec<Id> {
    let used1 = &egraph[subst[self.used[0]]].data.columns;
    let used2 = &egraph[subst[self.used[1]]].data.columns;
    let used = used1.union(used2).cloned().collect();
    let columns = egraph[subst[self.columns]].as_list();
    let filtered = (columns.iter().cloned())
      .filter(|id| egraph[*id].data.columns.is_subset(&used))
      .collect();
    let id = egraph.add(Expr::List(filtered));

    let mut subst = subst.clone();
    subst.insert(self.columns, id);
    self
      .pattern
      .apply_one(egraph, eclass, &subst, searcher_ast, rule_name)
  }
}

pub(super) fn produced(egraph: &EGraph, plan: Id) -> impl Iterator<Item = Expr> + '_ {
  (egraph[plan].data.schema.iter()).map(|id| {
    egraph[*id]
      .iter()
      .find(|e| matches!(e, Expr::Column(_) | Expr::Ref(_)))
      .cloned()
      .unwrap_or(Expr::Ref(*id))
  })
}
