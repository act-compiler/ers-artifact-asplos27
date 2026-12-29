use egg::{Extractor, Id};
use schedulers::Domain;

use crate::domain::{EGraph, KLUTCostFn, LutAnalysis, LutLang};

#[derive(Clone)]
pub struct EqmapApp;

impl Domain for EqmapApp {
  type Lang = LutLang;
  type Analysis = LutAnalysis;

  fn get_cost(&self, egraph: &EGraph, roots: &[Id]) -> f64 {
    let extractor = Extractor::new(egraph, KLUTCostFn::new(6));
    roots.iter().map(|&id| extractor.find_best_cost(id)).sum()
  }

  fn run_timeout_secs(&self) -> u64 {
    10
  }
}
