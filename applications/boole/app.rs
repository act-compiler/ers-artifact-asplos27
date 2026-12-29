use egg::Id;
use schedulers::Domain;

use crate::domain::{recovered_full_adders, BooleAnalysis, EGraph, SimpleLanguage};

#[derive(Clone)]
pub struct BooleApp;

impl Domain for BooleApp {
  type Lang = SimpleLanguage;
  type Analysis = BooleAnalysis;

  // Negated: more adders is a lower cost.
  fn get_cost(&self, egraph: &EGraph, roots: &[Id]) -> f64 {
    -(recovered_full_adders(egraph, roots) as f64)
  }

  fn run_timeout_secs(&self) -> u64 {
    180
  }
}
