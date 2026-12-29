use egg::{Extractor, Id};
use schedulers::Domain;

use crate::domain::{EGraph, Language, MyAnalysis, SimpleCostFunction};

#[derive(Clone)]
pub struct GlensideApp;

impl Domain for GlensideApp {
  type Lang = Language;
  type Analysis = MyAnalysis;

  fn get_cost(&self, egraph: &EGraph, roots: &[Id]) -> f64 {
    let extractor = Extractor::new(egraph, SimpleCostFunction::default());
    roots.iter().map(|&id| extractor.find_best_cost(id)).sum()
  }

  fn run_timeout_secs(&self) -> u64 {
    5
  }
}
