pub mod config;
pub mod search;

pub use config::RandomConfig;

use egg::{Analysis, EGraph, Id, Rewrite};

use crate::api::{Domain, RawRunOutput, Scheduler};

/// Baseline: random rule subsets, scored by cost after one iteration.
pub struct RandomSearch {
  pub cfg: RandomConfig,
}

impl RandomSearch {
  pub fn make(cfg: RandomConfig) -> Self {
    Self { cfg }
  }
}

impl<D: Domain> Scheduler<D> for RandomSearch
where
  <D::Analysis as Analysis<D::Lang>>::Data: Send + Sync + Clone,
{
  fn run(
    &self,
    egraph: EGraph<D::Lang, D::Analysis>,
    roots: &[Id],
    rules: &[Rewrite<D::Lang, D::Analysis>],
    domain: &D,
    iter_limit: usize,
    _track_costs: bool,
  ) -> RawRunOutput<D> {
    let (final_egraph, num_iters, stop_reason) =
      search::fit(&self.cfg, &egraph, rules, roots, domain, iter_limit);
    RawRunOutput {
      egraph: final_egraph,
      iterations: num_iters,
      iter_costs: vec![],
      stop_reason: Some(stop_reason),
    }
  }
}
