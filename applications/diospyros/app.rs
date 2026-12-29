use egg::{Extractor, Id};
use schedulers::Domain;

use crate::domain::{EGraph, VecAnalysis, VecCostFn, VecLang};

#[derive(Clone)]
pub struct DiospyrosApp;

impl Domain for DiospyrosApp {
  type Lang = VecLang;
  type Analysis = VecAnalysis;
  const LEARNED: bool = true;

  fn get_cost(&self, egraph: &EGraph, roots: &[Id]) -> f64 {
    let extractor = Extractor::new(egraph, VecCostFn { egraph });
    roots.iter().map(|&id| extractor.find_best_cost(id)).sum()
  }

  fn run_timeout_secs(&self) -> u64 {
    180
  }
}
