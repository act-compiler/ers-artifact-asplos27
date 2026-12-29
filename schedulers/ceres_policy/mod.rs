pub mod config;
pub(crate) mod search;

pub use config::CeresPolicyConfig;

use std::path::Path;

use egg::{Analysis, EGraph, Id, Rewrite};

use crate::api::{Domain, RawRunOutput, Scheduler};
use crate::ceres_policy::search::fit_policy;
use crate::model_io::remote::RemoteClient;
use crate::model_io::schema::Schema;

/// ERS (Learned): the model picks the rule subset per iteration.
pub struct CeresPolicy<D: Domain> {
  pub cfg: CeresPolicyConfig,
  pub schema: Schema,
  pub remote: RemoteClient,
  pub base: Box<dyn Scheduler<D>>,
}

impl<D: Domain> CeresPolicy<D> {
  pub fn make(
    cfg: CeresPolicyConfig,
    model_dir: &Path,
    remote: RemoteClient,
    base: Box<dyn Scheduler<D>>,
  ) -> Self {
    let schema_path = model_dir.join("schema.json");
    let schema = Schema::load(&schema_path)
      .unwrap_or_else(|e| panic!("ceres-policy: load {}: {e}", schema_path.display()));
    Self {
      cfg,
      schema,
      remote,
      base,
    }
  }
}

impl<D> Scheduler<D> for CeresPolicy<D>
where
  D: Domain,
  D::Lang: std::fmt::Display,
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
    if self.cfg.phase_rules != 0 && rules.len() != self.cfg.phase_rules {
      return self
        .base
        .run(egraph, roots, rules, domain, usize::MAX, false);
    }

    let (final_egraph, num_iters, stop_reason) = fit_policy(
      &self.cfg,
      egraph,
      rules,
      roots,
      domain,
      self.base.as_ref(),
      &self.remote,
      &self.schema,
    );
    RawRunOutput {
      egraph: final_egraph,
      iterations: num_iters,
      iter_costs: vec![],
      stop_reason: Some(stop_reason),
    }
  }
}
