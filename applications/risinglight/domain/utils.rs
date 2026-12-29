// Sliced from risinglight src/planner/{mod,optimizer}.rs and rules/mod.rs.

use super::analysis::ExprAnalysis;
use super::language::Expr;

pub type EGraph = egg::EGraph<Expr, ExprAnalysis>;
pub type Rewrite = egg::Rewrite<Expr, ExprAnalysis>;
pub type Pattern = egg::Pattern<Expr>;
pub type RecExpr = egg::RecExpr<Expr>;

/// Create a [`egg::Var`] from string.
pub fn var(s: &str) -> egg::Var {
  s.parse().expect("invalid variable")
}

/// Create a [`Pattern`] from string.
pub fn pattern(s: &str) -> Pattern {
  s.parse().expect("invalid pattern")
}

/// Optimizer configurations.
#[derive(Debug, Clone, Default)]
pub struct Config {
  pub enable_range_filter_scan: bool,
  pub table_is_sorted_by_primary_key: bool,
}
