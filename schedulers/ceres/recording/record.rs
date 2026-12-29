use crate::api::{Domain, Scheduler};
use crate::ceres::optimize::{DrsConfig, Label};
use crate::model_io::dump::dump_egraph;
use crate::model_io::featurize::{featurize_state, rule_shape_feats, GlobalsIn, StateTensors};
use crate::model_io::schema::Schema;
use egg::*;
use std::io::Write;
use std::path::{Path, PathBuf};

use super::search::fit_one_recording;

/// Recording format: append fields only.
#[derive(serde::Serialize)]
struct CandidateRecord<'a> {
  episode: usize,
  decision: usize,
  candidate: usize,
  mask: &'a [bool],
  cost: Option<f64>,
  size: usize,
  sound: bool,
  iter: usize,
  post_mask_cost: Option<f64>,
  post_mask_size: usize,
  generation: usize,
  draw: usize,
  finalist_cost: Option<f64>,
  finalist_size: Option<usize>,
}

/// The e-graph before a decision; append fields only.
#[derive(serde::Serialize)]
struct StateRecord<'a> {
  episode: usize,
  decision: usize,
  pre_state: bool,
  tensors: &'a StateTensors,
}

fn append_record<T: serde::Serialize>(path: &Path, record: &T) {
  let mut line = serde_json::to_vec(record).expect("serialize record");
  line.push(b'\n');
  let mut file = std::fs::OpenOptions::new()
    .create(true)
    .append(true)
    .open(path)
    .unwrap_or_else(|e| panic!("DRS_RECORD_DIR: open {}: {e}", path.display()));
  file
    .write_all(&line)
    .unwrap_or_else(|e| panic!("DRS_RECORD_DIR: write {}: {e}", path.display()));
}

fn schema_rule_context<L, N>(
  schema: &Schema,
  rules: &[Rewrite<L, N>],
) -> (Vec<Option<usize>>, Vec<[f32; 5]>)
where
  L: Language + std::fmt::Display,
  N: Analysis<L>,
{
  let rule_idx: Vec<Option<usize>> = rules
    .iter()
    .map(|r| schema.rules.binary_search(&r.name.to_string()).ok())
    .collect();
  let mut rule_shape = vec![[0f32; 5]; schema.rules.len()];
  for (shape, idx) in rule_shape_feats(rules).iter().zip(&rule_idx) {
    if let Some(i) = idx {
      rule_shape[*i] = *shape;
    }
  }
  (rule_idx, rule_shape)
}

/// Reorders a mask to schema rule order.
fn lift_mask_to_schema(mask: &[bool], rule_idx: &[Option<usize>], schema: &Schema) -> Vec<bool> {
  let mut lifted = vec![false; schema.rules.len()];
  for (j, (&bit, idx)) in mask.iter().zip(rule_idx).enumerate() {
    match idx {
      Some(i) => lifted[*i] = bit,
      None => panic!(
        "lift_mask_to_schema: live rule {j} not in schema {}",
        schema.application
      ),
    }
  }
  lifted
}

/// Match counts and match-site class ids per schema rule.
fn match_sweep<L, N>(
  egraph: &EGraph<L, N>,
  rules: &[Rewrite<L, N>],
  rule_idx: &[Option<usize>],
  schema: &Schema,
) -> (Vec<u32>, Vec<Vec<usize>>)
where
  L: Language,
  N: Analysis<L>,
{
  let mut counts = vec![0u32; schema.rules.len()];
  let mut sites: Vec<Vec<usize>> = vec![Vec::new(); schema.rules.len()];
  for (rule, idx) in rules.iter().zip(rule_idx) {
    if let Some(i) = idx {
      let matches = rule.search(egraph);
      counts[*i] = matches.len() as u32;
      sites[*i] = matches
        .iter()
        .map(|m| usize::from(egraph.find(m.eclass)))
        .collect();
    }
  }
  (counts, sites)
}

#[allow(clippy::too_many_arguments)]
fn featurize_live_state<D>(
  egraph: &EGraph<D::Lang, D::Analysis>,
  roots: &[Id],
  rules: &[Rewrite<D::Lang, D::Analysis>],
  rule_idx: &[Option<usize>],
  schema: &Schema,
  rule_shape: &[[f32; 5]],
  ctx_cost: f64,
  ctx_size: usize,
) -> StateTensors
where
  D: Domain + Clone + 'static,
  D::Lang: std::fmt::Display,
  <D::Analysis as Analysis<D::Lang>>::Data: Send + Sync + Clone,
{
  let (rule_match_counts, rule_match_sites) = match_sweep(egraph, rules, rule_idx, schema);
  let dump = dump_egraph::<D>(egraph, roots);
  featurize_state(
    &dump.classes,
    &dump.roots,
    GlobalsIn {
      prev_best_cost: ctx_cost.is_finite().then_some(ctx_cost),
      prev_best_size: (ctx_size != usize::MAX).then_some(ctx_size),
    },
    schema,
    &rule_match_counts,
    &rule_match_sites,
    rule_shape,
  )
}

fn required_env(name: &str) -> String {
  std::env::var(name).unwrap_or_else(|_| panic!("{name} is required"))
}

/// `fit_one`, recorded in `$DRS_RECORD_DIR/$DRS_RECORD_NAME.jsonl`.
#[allow(clippy::too_many_arguments)]
pub fn record_decision<App>(
  config: &mut DrsConfig,
  orig_egraph: &EGraph<App::Lang, App::Analysis>,
  rules: &[Rewrite<App::Lang, App::Analysis>],
  roots: &[Id],
  app: &App,
  base: &(dyn Scheduler<App> + Sync),
  prev_best_cost: &mut f64,
  prev_best_size: &mut usize,
  tail_iters: &mut usize,
  episode: usize,
  decision: usize,
) -> Label
where
  App: Domain + Clone + 'static,
  App::Lang: std::fmt::Display,
  <App::Analysis as Analysis<App::Lang>>::Data: Sync + Send + Clone,
{
  let dir = PathBuf::from(required_env("DRS_RECORD_DIR"));
  let name = required_env("DRS_RECORD_NAME");
  let schema_path = required_env("DRS_RECORD_SCHEMA");
  std::fs::create_dir_all(&dir).expect("DRS_RECORD_DIR: create directory");
  let log = dir.join(format!("{name}.jsonl"));
  let schema = Schema::load(Path::new(&schema_path))
    .unwrap_or_else(|e| panic!("DRS_RECORD_SCHEMA: load {schema_path}: {e}"));
  let (rule_idx, rule_shape) = schema_rule_context(&schema, rules);

  let ctx_cost = *prev_best_cost;
  let ctx_size = *prev_best_size;
  let (label, candidates) = fit_one_recording(
    config,
    orig_egraph,
    rules,
    roots,
    app,
    base,
    prev_best_cost,
    prev_best_size,
    tail_iters,
  );

  let pre_tensors = featurize_live_state::<App>(
    orig_egraph,
    roots,
    rules,
    &rule_idx,
    &schema,
    &rule_shape,
    ctx_cost,
    ctx_size,
  );
  append_record(
    &log,
    &StateRecord {
      episode,
      decision,
      pre_state: true,
      tensors: &pre_tensors,
    },
  );

  for (candidate, sc) in candidates.iter().enumerate() {
    let lifted = lift_mask_to_schema(&sc.mask, &rule_idx, &schema);
    append_record(
      &log,
      &CandidateRecord {
        episode,
        decision,
        candidate,
        mask: &lifted,
        cost: sc.cost.is_finite().then_some(sc.cost),
        size: sc.size,
        sound: sc.sound,
        iter: sc.iter,
        post_mask_cost: sc.post_mask_cost.is_finite().then_some(sc.post_mask_cost),
        post_mask_size: sc.post_mask_size,
        generation: sc.generation,
        draw: 0,
        finalist_cost: None,
        finalist_size: None,
      },
    );
  }

  label
}
