use egg::{Extractor, Id};
use schedulers::Domain;

use crate::domain::{ConstantFold, EGraph, Math, MathCostFn};

#[derive(Clone)]
pub struct MathApp;

impl Domain for MathApp {
  type Lang = Math;
  type Analysis = ConstantFold;
  const LEARNED: bool = true;

  fn get_cost(&self, egraph: &EGraph, roots: &[Id]) -> f64 {
    let extractor = Extractor::new(egraph, MathCostFn);
    roots.iter().map(|&id| extractor.find_best_cost(id)).sum()
  }

  fn run_timeout_secs(&self) -> u64 {
    5
  }
}
