// Sliced from risinglight src/planner/rules/{mod,expr,range,plan,schema,rows,order}.rs.

use std::collections::HashSet;

use egg::{Analysis, DidMerge, Id, Language};

use crate::catalog::{ColumnRefId, RootCatalogRef, TableRefId};
use crate::types::{DataValue, F32};

use super::language::Expr;
use super::utils::{Config, EGraph};

/// The unified analysis for all rules.
#[derive(Default, Clone)]
pub struct ExprAnalysis {
  pub catalog: RootCatalogRef,
  pub config: Config,
  pub stat: Statistics,
}

/// The analysis data associated with each eclass.
///
/// See [`egg::Analysis`] for how data is being processed.
#[derive(Debug, Clone)]
pub struct Data {
  /// Some if the expression is a constant.
  pub constant: ConstValue,

  /// Some if the expression is a range condition.
  pub range: RangeCondition,

  /// For expression node, it is the set of columns used in the expression.
  /// For plan node, it is the set of columns produced by the plan.
  pub columns: ColumnSet,

  /// A list of expressions produced by plan node.
  pub schema: Schema,

  /// Estimate rows.
  pub rows: Rows,

  /// Order key for plan node.
  pub orderby: OrderKey,
}

impl Analysis<Expr> for ExprAnalysis {
  type Data = Data;

  /// Analyze a node and give the result.
  fn make(egraph: &EGraph, enode: &Expr) -> Self::Data {
    Data {
      constant: eval_constant(egraph, enode),
      range: analyze_range(egraph, enode),
      columns: analyze_columns(egraph, enode),
      schema: analyze_schema(
        enode,
        |id| egraph[*id].data.schema.clone(),
        |id| egraph[*id].nodes[0].clone(),
      ),
      rows: analyze_rows(egraph, enode),
      orderby: analyze_order(egraph, enode),
    }
  }

  /// Merge the analysis data with previous one.
  ///
  /// This process makes the analysis data more accurate.
  ///
  /// For example, if we have an expr `a + 1 - a`, the constant analysis will give a result `None`
  /// since we are not sure if it is a constant or not. But after we applied a rule and turned
  /// it to `a - a + 1` -> `0 + 1`, we know it is a constant. Then in this function, we merge the
  /// new result `Some(1)` with the previous `None` and keep `Some(1)` as the final result.
  fn merge(&mut self, to: &mut Self::Data, from: Self::Data) -> DidMerge {
    let merge_const = egg::merge_max(&mut to.constant, from.constant);
    // if both are Some, choose arbitrary one. not sure whether it is safe.
    let merge_range = egg::merge_option(&mut to.range, from.range, |_, _| DidMerge(false, true));
    let merge_columns = merge_small_set(&mut to.columns, from.columns);
    let merge_schema = egg::merge_max(&mut to.schema, from.schema);
    let merge_rows = egg::merge_min(
      unsafe { std::mem::transmute::<&mut f32, &mut F32>(&mut to.rows) },
      F32::from(from.rows),
    );
    let merge_order = egg::merge_max(&mut to.orderby, from.orderby);
    merge_const | merge_range | merge_columns | merge_schema | merge_rows | merge_order
  }

  /// Modify the graph after analyzing a node.
  fn modify(egraph: &mut EGraph, id: Id) {
    union_constant(egraph, id);
  }
}

/// Merge two result set and keep the smaller one.
fn merge_small_set<T: Eq + std::hash::Hash>(to: &mut HashSet<T>, from: HashSet<T>) -> DidMerge {
  if from.len() < to.len() {
    *to = from;
    DidMerge(true, false)
  } else {
    DidMerge(false, true)
  }
}

// expr.rs (analysis half)

/// The data type of constant analysis.
///
/// `Some` for a known constant, `None` for unknown.
pub type ConstValue = Option<DataValue>;

/// Evaluate constant for a node.
pub fn eval_constant(egraph: &EGraph, enode: &Expr) -> ConstValue {
  use Expr::*;
  let x = |i: Id| egraph[i].data.constant.as_ref();
  if let Constant(v) = enode {
    Some(v.clone())
  } else if let Ref(e) = enode {
    Some(x(*e)?.clone())
  } else if let Some((op, divides, a, b)) = arith_op(enode) {
    let (a, b) = (x(a)?, x(b)?);
    if a.is_null() || b.is_null() {
      return Some(DataValue::Null);
    }
    if !foldable(a, b) || (divides && b.is_zero()) {
      return None;
    }
    Some(op(a, b))
  } else if let &IsNull(a) = enode {
    Some(DataValue::Bool(x(a)?.is_null()))
  } else if let &Max(a) | &Min(a) | &Avg(a) | &First(a) | &Last(a) = enode {
    x(a).cloned()
  } else {
    None
  }
}

/// The arithmetic `DataValue` implements natively. Upstream routes every operator through
/// `ArrayImpl`, which needs sqlparser and a nightly `array` module.
type ArithOp = fn(&DataValue, &DataValue) -> DataValue;

/// The operator, whether it divides, and its two operands.
fn arith_op(enode: &Expr) -> Option<(ArithOp, bool, Id, Id)> {
  use Expr::*;
  let (op, divides, ids): (ArithOp, bool, &[Id; 2]) = match enode {
    Add(ids) => (|a, b| a + b, false, ids),
    Sub(ids) => (|a, b| a - b, false, ids),
    Mul(ids) => (|a, b| a * b, false, ids),
    Div(ids) => (|a, b| a / b, true, ids),
    Mod(ids) => (|a, b| a % b, true, ids),
    _ => return None,
  };
  Some((op, divides, ids[0], ids[1]))
}

/// The type pairs `DataValue`'s arithmetic accepts; it panics on the rest.
fn foldable(a: &DataValue, b: &DataValue) -> bool {
  use DataValue::*;
  matches!(
    (a, b),
    (Int32(_), Int32(_))
      | (Int64(_), Int64(_))
      | (Float64(_), Float64(_))
      | (Decimal(_), Decimal(_))
      | (Date(_), Interval(_))
  )
}

/// Union `id` with a new constant node if it's constant.
pub fn union_constant(egraph: &mut EGraph, id: Id) {
  if let Some(val) = &egraph[id].data.constant {
    let added = egraph.add(Expr::Constant(val.clone()));
    egraph.union(id, added);
    // prune other nodes
    egraph[id].nodes.retain(|n| n.is_leaf());
  }
}

// range.rs (analysis half)

/// The data type of range analysis.
///
/// If Some, the expression is a range condition.
///
/// ```text
/// a = 1
/// a > 1
/// a <= 1
/// -1 < a < 1
/// ```
pub type RangeCondition = Option<(ColumnRefId, crate::storage::KeyRange)>;

/// Returns all columns involved in the node.
pub fn analyze_range(egraph: &EGraph, enode: &Expr) -> RangeCondition {
  use std::ops::Bound;

  use Expr::*;

  use crate::storage::KeyRange;

  let column = |i: &Id| {
    egraph[*i].nodes.iter().find_map(|e| match e {
      Expr::Column(c) => Some(*c),
      _ => None,
    })
  };
  let range = |i: &Id| egraph[*i].data.range.as_ref();
  let constant = |i: &Id| egraph[*i].data.constant.as_ref();
  match enode {
    Eq([a, b]) | Gt([a, b]) | GtEq([a, b]) | Lt([a, b]) | LtEq([a, b]) => {
      // normalize `v op k` to `k op v`
      let (k, v, enode) = if let (Some(v), Some(k)) = (constant(a), column(b)) {
        let revnode = match enode {
          Eq(_) => Eq([*b, *a]),
          Gt(_) => Lt([*b, *a]),
          GtEq(_) => LtEq([*b, *a]),
          Lt(_) => Gt([*b, *a]),
          LtEq(_) => GtEq([*b, *a]),
          _ => unreachable!(),
        };
        (k, v, revnode)
      } else if let (Some(k), Some(v)) = (column(a), constant(b)) {
        (k, v, enode.clone())
      } else {
        return None;
      };
      let start = match enode {
        Eq(_) | GtEq(_) => Bound::Included(v.clone()),
        Gt(_) => Bound::Excluded(v.clone()),
        Lt(_) | LtEq(_) => Bound::Unbounded,
        _ => unreachable!(),
      };
      let end = match enode {
        Eq(_) | LtEq(_) => Bound::Included(v.clone()),
        Lt(_) => Bound::Excluded(v.clone()),
        Gt(_) | GtEq(_) => Bound::Unbounded,
        _ => unreachable!(),
      };
      Some((k, KeyRange { start, end }))
    }
    And([a, b]) => {
      let (ka, ra) = range(a)?;
      let (kb, rb) = range(b)?;
      if ka != kb {
        return None;
      }
      // if both a and b have bound at start or end, return None
      let start = match (&ra.start, &rb.start) {
        (Bound::Unbounded, s) | (s, Bound::Unbounded) => s.clone(),
        _ => return None,
      };
      let end = match (&ra.end, &rb.end) {
        (Bound::Unbounded, s) | (s, Bound::Unbounded) => s.clone(),
        _ => return None,
      };
      Some((*ka, KeyRange { start, end }))
    }
    _ => None,
  }
}

// plan.rs (analysis half)

/// The data type of column analysis.
///
/// It is the set of columns used in the expression or plan.
/// The elements of the set are either `Column` or `Ref`.
pub type ColumnSet = HashSet<Expr>;

/// Returns all columns involved in the node.
pub fn analyze_columns(egraph: &EGraph, enode: &Expr) -> ColumnSet {
  use Expr::*;
  let columns = |i: &Id| &egraph[*i].data.columns;
  match enode {
    Column(_) | Ref(_) => [enode.clone()].into_iter().collect(),
    // others: merge from all children
    _ => (enode.children().iter())
      .flat_map(|id| columns(id).iter().cloned())
      .collect(),
  }
}

// schema.rs (analysis half)

/// The data type of schema analysis.
pub type Schema = Vec<Id>;

/// Returns the output expressions for plan node.
pub fn analyze_schema(
  enode: &Expr,
  x: impl Fn(&Id) -> Schema,
  node0: impl Fn(&Id) -> Expr,
) -> Schema {
  use Expr::*;
  let concat = |v1: Vec<Id>, v2: Vec<Id>| v1.into_iter().chain(v2).collect();
  match enode {
    // equal to child
    Filter([_, c]) | Order([_, c]) | Limit([_, _, c]) | TopN([_, _, _, c]) | Empty(c) => x(c),

    // concat 2 children
    Join([t, _, l, r])
    | HashJoin([t, _, _, _, l, r])
    | MergeJoin([t, _, _, _, l, r])
    | Apply([t, l, r]) => match node0(t) {
      Semi | Anti => x(l),
      _ => concat(x(l), x(r)),
    },

    // list is the source for the following nodes
    List(ids) => ids.to_vec(),

    // plans that change schema
    Scan([_, columns, _]) => x(columns),
    Values(vs) => x(&vs[0]),
    Proj([exprs, _]) | Agg([exprs, _]) => x(exprs),
    Window([exprs, child]) => concat(x(child), x(exprs)),
    HashAgg([keys, aggs, _]) | SortAgg([keys, aggs, _]) => concat(x(keys), x(aggs)),

    // not plan node
    _ => vec![],
  }
}

// rows.rs

use std::collections::HashMap;

/// The data type of row number analysis.
pub type Rows = f32;

/// Returns the estimated rows for plans, or selectivity for expressions.
pub fn analyze_rows(egraph: &EGraph, enode: &Expr) -> Rows {
  use super::language::ExprExt;
  use Expr::*;
  let x = |i: &Id| egraph[*i].data.rows;
  let get_limit_num = |id: &Id| {
    (egraph[*id].data.constant.as_ref())
      .expect("limit should be constant")
      .as_usize()
      .unwrap()
      .map_or(f32::MAX, |x| x as f32)
  };
  let list_len = |id: &Id| egraph[*id].as_list().len();
  match enode {
    // for plan nodes, the result represents estimated rows
    Values(v) => v.len() as f32,
    Scan([tid, _, _]) => {
      let table_id = egraph[*tid].nodes[0].as_table();
      egraph
        .analysis
        .stat
        .get_row_count(table_id)
        .unwrap_or(DEFAULT_ROW_COUNT) as f32
    }
    Proj([_, c]) | Order([_, c]) | Window([_, c]) => x(c),
    Agg(_) => 1.0,
    HashAgg([keys, _, c]) | SortAgg([keys, _, c]) => {
      // TODO: consider distinct values of group keys
      10_f32.powi(list_len(keys) as i32).min(x(c))
    }
    Filter([cond, c]) => x(c) * x(cond),
    Limit([limit, _, c]) | TopN([limit, _, _, c]) => x(c).min(get_limit_num(limit)),
    Join([t, on, l, r]) => match egraph[*t].nodes[0] {
      Semi | Anti => x(l) * x(on),
      _ => x(l) * x(r) * x(on),
    },
    HashJoin([t, on, lkey, rkey, l, r]) | MergeJoin([t, on, lkey, rkey, l, r]) => {
      if let Semi | Anti = egraph[*t].nodes[0] {
        return x(l) * x(on) * 0.5f32.powi(list_len(lkey) as i32);
      }
      let contains_primary_key = |list: &Id| {
        let catalog = &egraph.analysis.catalog;
        egraph[*list].as_list().iter().any(|cid| {
          for node in &egraph[*cid].nodes {
            if let Column(cid) = node {
              return match catalog.get_column(cid) {
                Some(col) => col.is_primary(),
                None => false,
              };
            }
          }
          false
        })
      };
      if contains_primary_key(lkey) {
        x(r) * x(on)
      } else if contains_primary_key(rkey) {
        x(l) * x(on)
      } else {
        x(l) * x(r) * x(on) * 0.5f32.powi(list_len(lkey) as i32)
      }
    }
    Apply([t, l, r]) => match egraph[*t].nodes[0] {
      Semi | Anti => x(l),
      _ => x(l) * x(r),
    },
    Empty(_) => 0.0,
    Max1Row(_) => 1.0,

    // for boolean expressions, the result represents selectivity
    Ref(a) => x(a),
    Constant(DataValue::Bool(false)) => 0.0,
    Constant(DataValue::Bool(true)) => 1.0,
    And([a, b]) => x(a) * x(b),              // TODO: consider dependency
    Or([a, b]) => x(a) + x(b) - x(a) * x(b), // TODO: consider dependency
    Xor([a, b]) => x(a) + x(b) - 2.0 * x(a) * x(b),
    Not(a) => 1.0 - x(a),
    Gt(_) | Lt(_) | GtEq(_) | LtEq(_) | Eq(_) | NotEq(_) | Like(_) => 0.5,
    In([_, b]) => 1.0 / x(b),
    Exists(_) => 0.5,

    _ => 1.0,
  }
}

const DEFAULT_ROW_COUNT: u32 = 1000;

/// Statistic from storage for row estimation.
#[derive(Debug, Clone, Default)]
pub struct Statistics {
  row_counts: HashMap<TableRefId, u32>,
  distinct_values: HashMap<ColumnRefId, u32>,
}

impl Statistics {
  pub fn add_row_count(&mut self, table_id: TableRefId, count: u32) {
    self.row_counts.insert(table_id, count);
  }

  pub fn get_row_count(&self, table_id: TableRefId) -> Option<u32> {
    self.row_counts.get(&table_id).copied()
  }

  pub fn add_distinct_values(&mut self, mut column_id: ColumnRefId, count: u32) {
    column_id.table_occurrence = 0;
    self.distinct_values.insert(column_id, count);
  }

  pub fn get_distinct_values(&self, mut column_id: ColumnRefId) -> Option<u32> {
    column_id.table_occurrence = 0;
    self.distinct_values.get(&column_id).copied()
  }
}

// order.rs (analysis half)

/// The data type of order analysis.
///
/// The value is a list of `Id`s to order key nodes. e.g. `[a, (desc b)]`.
/// If unordered, the value is `[]`.
pub type OrderKey = Box<[Id]>;

/// Returns the order key for plan node.
pub fn analyze_order(egraph: &EGraph, enode: &Expr) -> OrderKey {
  use super::language::ExprExt;
  use Expr::*;
  let x = |id: &Id| &egraph[*id].data.orderby;
  match enode {
    List(keys) => keys.clone(),
    // scanned table is ordered by primary key in secondary storage
    Scan([_, cols, _]) if egraph.analysis.config.table_is_sorted_by_primary_key => {
      let primary_key = egraph[*cols].as_list().iter().find(|id| {
        let catalog = &egraph.analysis.catalog;
        match catalog.get_column(&egraph[**id].as_column()) {
          Some(col) => col.is_primary(),
          None => false,
        }
      });
      match primary_key {
        Some(id) => Box::new([*id]),
        None => Box::new([]),
      }
    }
    // plans that sort rows
    Order([keys, _]) | TopN([_, _, keys, _]) => x(keys).clone(),
    // plans that preserve order
    Proj([_, c]) | Filter([_, c]) | Window([_, c]) | Limit([_, _, c]) => x(c).clone(),
    MergeJoin([_, _, _, _, _, r]) => x(r).clone(),
    SortAgg([_, _, c]) => x(c).clone(),
    // unordered for other plans
    _ => Box::new([]),
  }
}
