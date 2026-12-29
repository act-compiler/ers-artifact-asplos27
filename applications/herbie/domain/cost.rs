use egg::*;
use num_integer::Integer;
use num_traits::One;

use super::language::Math;
use super::utils::EGraph;

#[derive(Clone)]
pub struct AltCost<'a> {
  pub egraph: &'a EGraph,
}

impl<'a> AltCost<'a> {
  pub fn new(egraph: &'a EGraph) -> Self {
    Self { egraph }
  }
}

impl<'a> CostFunction<Math> for AltCost<'a> {
  type Cost = f64;

  fn cost<C>(&mut self, enode: &Math, mut costs: C) -> Self::Cost
  where
    C: FnMut(Id) -> Self::Cost,
  {
    if let Math::Pow([_, _, i]) = enode {
      if let Some((n, _reason)) = &self.egraph[*i].data {
        if !n.denom().is_one() && n.denom().is_odd() {
          return usize::MAX as f64;
        }
      }
    }

    enode.fold(1.0, |sum, id| sum + costs(id))
  }
}
