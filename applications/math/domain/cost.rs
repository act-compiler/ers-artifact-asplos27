use egg::{Id, Language, LpCostFunction};

use super::analysis::ConstantFold;
use super::language::Math;
use super::utils::EGraph;

// You could use egg::AstSize, but this is useful for debugging, since
// it will really try to get rid of the Diff operator
#[derive(Clone)]
pub struct MathCostFn;
impl egg::CostFunction<Math> for MathCostFn {
  type Cost = f64;
  fn cost<C>(&mut self, enode: &Math, mut costs: C) -> Self::Cost
  where
    C: FnMut(Id) -> Self::Cost,
  {
    let op_cost = match enode {
      Math::Diff(..) => 100.0,
      Math::Integral(..) => 100.0,
      _ => 1.0,
    };
    enode.fold(op_cost, |sum, i| sum + costs(i))
  }
}

// Required by rmcts::run_mcts, which bounds CF: LpCostFunction even
// when lp_extract = false. Uniform 1.0 cost (matches upstream).
impl LpCostFunction<Math, ConstantFold> for MathCostFn {
  fn node_cost(&mut self, _egraph: &EGraph, _eclass: Id, _enode: &Math) -> f64 {
    1.0
  }
}
