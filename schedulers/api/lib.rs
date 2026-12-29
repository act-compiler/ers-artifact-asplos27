use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use egg::{Analysis, EGraph, FromOp, Id, Language, Rewrite, Runner, StopReason};

/// Extraction cost after one iteration; `iter` is 1-based.
#[derive(Clone, Debug)]
pub struct IterCostRecord {
  pub iter: usize,
  pub cost: f64,
  pub size: usize,
  pub sound: bool,
}

pub(crate) type CostBuffer = Rc<RefCell<Vec<IterCostRecord>>>;

pub trait Domain: Sync + Send + Clone + 'static {
  type Lang: Language + FromOp + Clone + Send + Sync + 'static;
  type Analysis: Analysis<Self::Lang> + Clone + Default + Send + Sync + 'static;

  /// Whether the `ceres-policy` scheduler runs on this application.
  const LEARNED: bool = false;

  /// Extraction cost summed over roots; lower is better.
  fn get_cost(&self, egraph: &EGraph<Self::Lang, Self::Analysis>, roots: &[Id]) -> f64;

  /// False when a bad merge makes extracted costs meaningless.
  fn is_sound(&self, _egraph: &EGraph<Self::Lang, Self::Analysis>) -> bool {
    true
  }

  /// An override must also apply `run_timeout_secs`.
  fn configure_runner(
    &self,
    runner: Runner<Self::Lang, Self::Analysis>,
  ) -> Runner<Self::Lang, Self::Analysis> {
    runner.with_time_limit(Duration::from_secs(self.run_timeout_secs()))
  }

  fn run_timeout_secs(&self) -> u64;
}

/// `iter_costs` is filled only when the run tracks costs.
pub struct RawRunOutput<D: Domain> {
  pub egraph: EGraph<D::Lang, D::Analysis>,
  pub iterations: usize,
  pub iter_costs: Vec<IterCostRecord>,
  pub stop_reason: Option<StopReason>,
}

pub trait Scheduler<D: Domain>: Send + Sync {
  fn run(
    &self,
    egraph: EGraph<D::Lang, D::Analysis>,
    roots: &[Id],
    rules: &[Rewrite<D::Lang, D::Analysis>],
    domain: &D,
    iter_limit: usize,
    track_costs: bool,
  ) -> RawRunOutput<D>;
}

pub(crate) fn install_cost_hook<D: Domain>(
  runner: Runner<D::Lang, D::Analysis>,
  domain: &D,
  roots: &[Id],
  track_costs: bool,
) -> (Runner<D::Lang, D::Analysis>, Option<CostBuffer>) {
  if !track_costs {
    return (runner, None);
  }
  let records = Rc::new(RefCell::new(Vec::new()));
  let sink = records.clone();
  let dom = domain.clone();
  let root_ids = roots.to_vec();
  let runner = runner.with_hook(move |r| {
    sink.borrow_mut().push(IterCostRecord {
      iter: r.iterations.len() + 1,
      cost: dom.get_cost(&r.egraph, &root_ids),
      size: r.egraph.total_size(),
      sound: dom.is_sound(&r.egraph),
    });
    Ok(())
  });
  (runner, Some(records))
}

/// Appends the last iteration's end state.
pub(crate) fn finish_cost_records<D: Domain>(
  records: Option<CostBuffer>,
  domain: &D,
  egraph: &EGraph<D::Lang, D::Analysis>,
  roots: &[Id],
) -> Vec<IterCostRecord> {
  match records {
    None => Vec::new(),
    Some(records) => {
      let mut iter_costs = std::mem::take(&mut *records.borrow_mut());
      iter_costs.push(IterCostRecord {
        iter: iter_costs.len() + 1,
        cost: domain.get_cost(egraph, roots),
        size: egraph.total_size(),
        sound: domain.is_sound(egraph),
      });
      iter_costs
    }
  }
}
