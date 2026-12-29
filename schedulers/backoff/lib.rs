pub use egg::BackoffScheduler;

use egg::{Analysis, EGraph, Id, Rewrite, Runner};

use crate::api::{Domain, RawRunOutput, Scheduler};

pub struct Backoff {
  pub node_limit: usize,
  pub match_limit: usize,
  pub ban_length: usize,
}

impl Backoff {
  pub fn make(node_limit: usize, match_limit: usize, ban_length: usize) -> Self {
    Self {
      node_limit,
      match_limit,
      ban_length,
    }
  }
}

impl<D: Domain> Scheduler<D> for Backoff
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
    track_costs: bool,
  ) -> RawRunOutput<D> {
    let mut backoff = BackoffScheduler::default().with_ban_length(self.ban_length);
    for rule in rules {
      backoff = backoff.rule_match_limit(rule.name, self.match_limit);
    }
    let mut runner = Runner::<D::Lang, D::Analysis>::new(Default::default())
      .with_egraph(egraph)
      .with_node_limit(self.node_limit)
      .with_iter_limit(iter_limit)
      .with_scheduler(backoff);
    runner.roots = roots.to_vec();
    runner = domain.configure_runner(runner);
    let (runner, records) = crate::api::install_cost_hook(runner, domain, roots, track_costs);
    let runner = runner.run(rules);
    let iter_costs = crate::api::finish_cost_records(records, domain, &runner.egraph, roots);
    RawRunOutput {
      egraph: runner.egraph,
      iterations: runner.iterations.len(),
      iter_costs,
      stop_reason: runner.stop_reason,
    }
  }
}
