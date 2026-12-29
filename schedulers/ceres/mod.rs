pub mod optimize;
pub mod recording;

pub use optimize::{fit, DrsConfig};

use egg::{Analysis, EGraph, Id, Rewrite};

use crate::api::{Domain, RawRunOutput, Scheduler};

/// ERS (Online): cross-entropy search over rule subsets.
pub struct Ceres<D: Domain> {
  pub cfg: DrsConfig,
  pub base: Box<dyn Scheduler<D>>,
}

impl<D: Domain> Ceres<D> {
  pub fn make(cfg: DrsConfig, base: Box<dyn Scheduler<D>>) -> Self {
    Self { cfg, base }
  }
}

impl<D> Scheduler<D> for Ceres<D>
where
  D: Domain + Clone + 'static,
  <D::Analysis as Analysis<D::Lang>>::Data: Send + Sync + Clone,
{
  fn run(
    &self,
    egraph: EGraph<D::Lang, D::Analysis>,
    roots: &[Id],
    rules: &[Rewrite<D::Lang, D::Analysis>],
    domain: &D,
    _iter_limit: usize,
    _track_costs: bool,
  ) -> RawRunOutput<D> {
    let (final_egraph, num_iters, stop_reason) =
      fit(&self.cfg, &egraph, rules, roots, domain, self.base.as_ref());
    RawRunOutput {
      egraph: final_egraph,
      iterations: num_iters,
      iter_costs: vec![],
      stop_reason: Some(stop_reason),
    }
  }
}
