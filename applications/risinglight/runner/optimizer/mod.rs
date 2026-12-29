// Sliced from risinglight src/planner/optimizer.rs.

use std::sync::LazyLock;

use crate::catalog::RootCatalogRef;
use crate::domain::{Config, CostFn, ExprAnalysis, RecExpr, Rewrite, Statistics};
use crate::ruleset::rules;

/// Plan optimizer.
#[derive(Clone)]
pub struct Optimizer {
  analysis: ExprAnalysis,
}

impl Optimizer {
  /// Creates a new optimizer.
  pub fn new(catalog: RootCatalogRef, stat: Statistics, config: Config) -> Self {
    Self {
      analysis: ExprAnalysis {
        catalog,
        config,
        stat,
      },
    }
  }

  /// Optimize the given expression.
  pub fn optimize(&self, mut expr: RecExpr) -> RecExpr {
    let mut cost = f32::MAX;

    // define extra rules for some configurations
    let mut extra_rules = vec![];
    if self.analysis.config.enable_range_filter_scan {
      extra_rules.append(&mut rules::range::filter_scan_rule());
    }

    // 1. pushdown apply
    self.optimize_stage(1, &mut expr, &mut cost, STAGE1_RULES.iter(), 2, 6);
    // 2. pushdown predicate and projection
    let rules = STAGE2_RULES.iter().chain(&extra_rules);
    self.optimize_stage(2, &mut expr, &mut cost, rules, 4, 6);
    // 3. join reorder and hashjoin
    self.optimize_stage(3, &mut expr, &mut cost, STAGE3_RULES.iter(), 3, 8);
    expr
  }

  /// Optimize the expression with the given rules in multiple iterations.
  /// In each iteration, the best expression is selected as the input of the next iteration.
  fn optimize_stage<'a>(
    &self,
    stage: usize,
    expr: &mut RecExpr,
    cost: &mut f32,
    rules: impl IntoIterator<Item = &'a Rewrite> + Clone,
    iteration: usize,
    iter_limit: usize,
  ) {
    for round in 0..iteration {
      crate::app::evaluate_on(&self.analysis, expr, rules.clone(), stage, round);
      let runner = egg::Runner::<_, _, ()>::new(self.analysis.clone())
        .with_expr(expr)
        .with_iter_limit(iter_limit)
        .run(rules.clone());
      let cost_fn = CostFn {
        egraph: &runner.egraph,
      };
      let extractor = egg::Extractor::new(&runner.egraph, cost_fn);
      let cost0;
      (cost0, *expr) = extractor.find_best(runner.roots[0]);
      if cost0 >= *cost {
        break;
      }
      *cost = cost0;
    }
  }
}

/// Stage1 rules in the optimizer.
/// - pushdown apply and turn into join
static STAGE1_RULES: LazyLock<Vec<Rewrite>> = LazyLock::new(|| {
  let mut rules = vec![];
  rules.append(&mut rules::expr::and_rules());
  rules.append(&mut rules::plan::always_better_rules());
  rules.append(&mut rules::plan::subquery_rules());
  rules
});

/// Stage2 rules in the optimizer.
/// - pushdown predicate, projection, and index scan
static STAGE2_RULES: LazyLock<Vec<Rewrite>> = LazyLock::new(|| {
  let mut rules = vec![];
  rules.append(&mut rules::expr::rules());
  rules.append(&mut rules::plan::always_better_rules());
  rules.append(&mut rules::plan::predicate_pushdown_rules());
  rules.append(&mut rules::plan::projection_pushdown_rules());
  rules.append(&mut rules::plan::index_scan_rules());
  rules
});

/// Stage3 rules in the optimizer.
/// - join reorder and hashjoin
static STAGE3_RULES: LazyLock<Vec<Rewrite>> = LazyLock::new(|| {
  let mut rules = vec![];
  rules.append(&mut rules::expr::and_rules());
  rules.append(&mut rules::plan::always_better_rules());
  rules.append(&mut rules::plan::join_reorder_rules());
  rules.append(&mut rules::plan::hash_join_rules());
  rules.append(&mut rules::plan::predicate_pushdown_rules());
  rules.append(&mut rules::plan::projection_pushdown_rules());
  rules.append(&mut rules::order::order_rules());
  rules
});
