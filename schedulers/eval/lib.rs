// Builds the schedulers of a profile and runs them.

use std::any::Any;
use std::fs::OpenOptions;
use std::io::Write;
use std::panic::AssertUnwindSafe;
use std::path::Path;

use egg::{Analysis, EGraph, Id, LpCostFunction, Rewrite};

use crate::api::{Domain, RawRunOutput, Scheduler};
use crate::model_io::remote::RemoteClient;

use rmcts::run::MCTSArgs;

#[derive(Debug, serde::Serialize)]
pub struct EvalResult {
  pub cost: f64,
  pub nodes: usize,
  pub classes: usize,
  pub iterations: usize,
  pub stop_reason: String,
  /// When false, `cost` is meaningless.
  pub sound: bool,
}

pub fn evaluate<D: Domain>(
  scheduler: &dyn Scheduler<D>,
  egraph: EGraph<D::Lang, D::Analysis>,
  roots: &[Id],
  rules: &[Rewrite<D::Lang, D::Analysis>],
  domain: &D,
) -> EvalResult {
  let RawRunOutput {
    egraph: final_egraph,
    iterations,
    stop_reason,
    ..
  } = scheduler.run(egraph, roots, rules, domain, usize::MAX, false);

  let sound = domain.is_sound(&final_egraph);
  let cost = domain.get_cost(&final_egraph, roots);

  EvalResult {
    cost,
    nodes: final_egraph.total_size(),
    classes: final_egraph.number_of_classes(),
    iterations,
    stop_reason: stop_reason_label(stop_reason),
    sound,
  }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct ArmFailure {
  /// `build` or `run`.
  pub stage: &'static str,
  pub reason: String,
}

/// One yaml entry; a failure affects this arm alone.
pub struct Arm<D: Domain> {
  name: String,
  built: Result<Box<dyn Scheduler<D>>, ArmFailure>,
}

impl<D: Domain> Arm<D> {
  pub fn name(&self) -> &str {
    &self.name
  }

  pub fn evaluate(
    &self,
    egraph: EGraph<D::Lang, D::Analysis>,
    roots: &[Id],
    rules: &[Rewrite<D::Lang, D::Analysis>],
    domain: &D,
  ) -> Result<EvalResult, ArmFailure> {
    let scheduler = self.built.as_ref().map_err(Clone::clone)?;
    catch(|| evaluate(scheduler.as_ref(), egraph, roots, rules, domain)).map_err(|reason| {
      ArmFailure {
        stage: "run",
        reason,
      }
    })
  }
}

fn catch<T>(f: impl FnOnce() -> T) -> Result<T, String> {
  std::panic::catch_unwind(AssertUnwindSafe(f)).map_err(|payload| panic_message(payload.as_ref()))
}

fn panic_message(payload: &(dyn Any + Send)) -> String {
  if let Some(s) = payload.downcast_ref::<&str>() {
    (*s).to_string()
  } else if let Some(s) = payload.downcast_ref::<String>() {
    s.clone()
  } else {
    "non-string panic".to_string()
  }
}

fn stop_reason_label(s: Option<egg::StopReason>) -> String {
  match s {
    Some(egg::StopReason::Saturated) => "saturated".to_string(),
    Some(egg::StopReason::NodeLimit(_)) => "node_limit".to_string(),
    Some(egg::StopReason::IterationLimit(_)) => "iter_limit".to_string(),
    Some(egg::StopReason::TimeLimit(_)) => "time_limit".to_string(),
    Some(egg::StopReason::Other(s)) => format!("other({})", s),
    None => "ran".to_string(),
  }
}

#[derive(Clone, Copy)]
struct UnitCost;
impl<L: egg::Language> egg::CostFunction<L> for UnitCost {
  type Cost = usize;
  fn cost<C>(&mut self, enode: &L, mut costs: C) -> Self::Cost
  where
    C: FnMut(Id) -> Self::Cost,
  {
    enode.fold(1usize, |sum, id| sum.saturating_add(costs(id)))
  }
}
impl<L: egg::Language, N: Analysis<L>> LpCostFunction<L, N> for UnitCost {
  fn node_cost(&mut self, _egraph: &EGraph<L, N>, _eclass: Id, _enode: &L) -> f64 {
    1.0
  }
}

pub struct MctsGeb {
  pub args: MCTSArgs,
}

impl MctsGeb {
  pub fn make(args: MCTSArgs) -> Self {
    Self { args }
  }
}

impl<D> Scheduler<D> for MctsGeb
where
  D: Domain,
  <D::Analysis as Analysis<D::Lang>>::Data: Send + Sync + Clone,
{
  fn run(
    &self,
    egraph: EGraph<D::Lang, D::Analysis>,
    roots: &[Id],
    rules: &[Rewrite<D::Lang, D::Analysis>],
    _domain: &D,
    iter_limit: usize,
    _track_costs: bool,
  ) -> RawRunOutput<D> {
    let root = roots
      .first()
      .copied()
      .expect("MCTS-GEB requires at least one root");
    let cloned_args = MCTSArgs {
      budget: self.args.budget,
      max_sim_step: self.args.max_sim_step,
      gamma: self.args.gamma,
      expansion_worker_num: self.args.expansion_worker_num,
      simulation_worker_num: self.args.simulation_worker_num,
      lp_extract: self.args.lp_extract,
      cost_threshold: self.args.cost_threshold,
      iter_limit,
      node_limit: self.args.node_limit,
      time_limit: self.args.time_limit,
    };
    let final_egraph =
      rmcts::run::run_mcts(egraph, root, rules.to_vec(), UnitCost, Some(cloned_args));
    RawRunOutput {
      egraph: final_egraph,
      iterations: 0,
      iter_costs: vec![],
      stop_reason: None,
    }
  }
}

/// Appends one `{"label": ..., "result": ...}` line.
pub fn append_jsonl<L: serde::Serialize>(
  path: &Path,
  label: &L,
  result: &EvalResult,
) -> std::io::Result<()> {
  append_line(path, &serde_json::to_string(&Record { label, result })?)
}

/// Appends one line to `<stem>.failures.jsonl`.
pub fn append_failure_jsonl<L: serde::Serialize>(
  path: &Path,
  label: &L,
  failure: &ArmFailure,
) -> std::io::Result<()> {
  let path = path.with_extension("failures.jsonl");
  append_line(
    &path,
    &serde_json::to_string(&FailureRecord { label, failure })?,
  )
}

fn append_line(path: &Path, line: &str) -> std::io::Result<()> {
  if let Some(parent) = path.parent() {
    std::fs::create_dir_all(parent)?;
  }
  let mut f = OpenOptions::new().create(true).append(true).open(path)?;
  f.write_all(line.as_bytes())?;
  f.write_all(b"\n")?;
  Ok(())
}

#[derive(serde::Serialize)]
struct Record<'a, L: serde::Serialize> {
  label: &'a L,
  result: &'a EvalResult,
}

#[derive(serde::Serialize)]
struct FailureRecord<'a, L: serde::Serialize> {
  label: &'a L,
  failure: &'a ArmFailure,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchedulerSpec {
  pub name: String,
  pub kind: String,
  #[serde(default)]
  pub node_limit: usize,
  #[serde(default)]
  pub iter_limit: Option<usize>,
  // Backoff
  #[serde(default)]
  pub match_limit: Option<usize>,
  #[serde(default)]
  pub ban_length: Option<usize>,
  // Ceres; `num_samples` also for Random
  #[serde(default)]
  pub num_generations: usize,
  #[serde(default)]
  pub num_samples: usize,
  #[serde(default)]
  pub num_top: usize,
  #[serde(default)]
  pub alpha: Option<f64>,
  #[serde(default)]
  pub seed: Option<u64>,
  #[serde(default)]
  pub base: Option<Box<SchedulerSpec>>,
  // CeresPolicy
  #[serde(default)]
  pub model_dir: String,
  #[serde(default)]
  pub threshold: Option<f64>,
  #[serde(default)]
  pub phase_rules: usize,
  // Unix socket of `drs_train.serve`, else `DRS_SERVE_SOCK`
  #[serde(default)]
  pub serve_sock: Option<String>,
  // MctsGeb
  #[serde(default)]
  pub budget: u32,
  #[serde(default)]
  pub max_sim_step: u32,
  #[serde(default)]
  pub gamma: f32,
  #[serde(default)]
  pub expansion_worker_num: usize,
  #[serde(default)]
  pub simulation_worker_num: usize,
  #[serde(default)]
  pub cost_threshold: usize,
  #[serde(default)]
  pub time_limit: usize,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
  schedulers: Vec<SchedulerSpec>,
}

fn policy_server(spec: &SchedulerSpec) -> RemoteClient {
  let sock = spec
    .serve_sock
    .clone()
    .or_else(|| std::env::var("DRS_SERVE_SOCK").ok())
    .unwrap_or_else(|| {
      panic!(
        "ceres-policy `{}`: serve_sock (yaml) or DRS_SERVE_SOCK (env) is required",
        spec.name
      )
    });
  RemoteClient::connect(Path::new(&sock))
}

/// Recursive: `base` is itself a spec.
pub fn build_scheduler<D>(spec: &SchedulerSpec) -> Box<dyn Scheduler<D>>
where
  D: Domain + 'static,
  D::Lang: std::fmt::Display,
  <D::Analysis as Analysis<D::Lang>>::Data: Send + Sync + Clone,
{
  assert!(
    spec.node_limit != 0,
    "scheduler `{}` ({}): node_limit is required",
    spec.name,
    spec.kind
  );
  match spec.kind.as_str() {
    "backoff" => Box::new(crate::backoff::Backoff::make(
      spec.node_limit,
      // egg's defaults
      spec.match_limit.unwrap_or(1000),
      spec.ban_length.unwrap_or(5),
    )),
    "ceres" => {
      assert!(
        spec.num_generations != 0,
        "ceres `{}`: num_generations is required",
        spec.name
      );
      assert!(
        spec.num_samples != 0,
        "ceres `{}`: num_samples is required",
        spec.name
      );
      assert!(
        spec.num_top != 0,
        "ceres `{}`: num_top is required",
        spec.name
      );
      let base_spec = spec.base.as_ref().expect("ceres entry requires `base:`");
      let cfg = crate::DrsConfig {
        num_generations: spec.num_generations,
        num_samples: spec.num_samples,
        num_top: spec.num_top,
        node_limit: spec.node_limit,
        seed: spec.seed.unwrap_or(1),
        alpha: spec.alpha.unwrap_or(0.7),
        iter_limit: spec.iter_limit.unwrap_or(usize::MAX),
      };
      let base = build_scheduler::<D>(base_spec);
      Box::new(crate::Ceres::<D>::make(cfg, base))
    }
    "ceres-policy" if D::LEARNED => {
      assert!(
        !spec.model_dir.is_empty(),
        "ceres-policy `{}`: model_dir is required",
        spec.name
      );
      let remote = policy_server(spec);
      let base_spec = spec
        .base
        .as_ref()
        .expect("ceres-policy entry requires `base:`");
      let cfg = crate::CeresPolicyConfig {
        node_limit: spec.node_limit,
        threshold: spec.threshold.unwrap_or(0.5),
        phase_rules: spec.phase_rules,
      };
      let base = build_scheduler::<D>(base_spec);
      Box::new(crate::CeresPolicy::<D>::make(
        cfg,
        Path::new(&spec.model_dir),
        remote,
        base,
      ))
    }
    "random" => {
      let d = crate::RandomConfig::default();
      let cfg = crate::RandomConfig {
        node_limit: spec.node_limit,
        seed: spec.seed.unwrap_or(d.seed),
        num_samples: if spec.num_samples == 0 {
          d.num_samples
        } else {
          spec.num_samples
        },
      };
      Box::new(crate::RandomSearch::make(cfg))
    }
    "mcts-geb" => Box::new(MctsGeb::make(MCTSArgs {
      budget: spec.budget,
      max_sim_step: spec.max_sim_step,
      gamma: spec.gamma,
      expansion_worker_num: spec.expansion_worker_num,
      simulation_worker_num: spec.simulation_worker_num,
      lp_extract: false,
      cost_threshold: spec.cost_threshold,
      iter_limit: spec.iter_limit.unwrap_or(30),
      node_limit: spec.node_limit,
      time_limit: spec.time_limit,
    })),
    other => panic!("unknown scheduler kind: {}", other),
  }
}

/// Panics on an unreadable file, not on a bad entry.
pub fn load_schedulers<D>(path: &Path) -> Vec<Arm<D>>
where
  D: Domain + 'static,
  D::Lang: std::fmt::Display,
  <D::Analysis as Analysis<D::Lang>>::Data: Send + Sync + Clone,
{
  let text =
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {}", path.display(), e));
  let manifest: Manifest =
    serde_yaml::from_str(&text).unwrap_or_else(|e| panic!("parse {}: {}", path.display(), e));
  manifest
    .schedulers
    .iter()
    .map(|s| Arm {
      name: s.name.clone(),
      built: catch(|| build_scheduler::<D>(s)).map_err(|reason| ArmFailure {
        stage: "build",
        reason,
      }),
    })
    .collect()
}
