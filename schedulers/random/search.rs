use std::cmp::Ordering;

use egg::{Analysis, EGraph, Id, Rewrite, Runner, SimpleScheduler, StopReason};
use rand::prelude::*;
use rand::rngs::StdRng;
use rayon::prelude::*;

use crate::api::Domain;

use super::config::RandomConfig;

fn run_one_iter<App>(
  egraph: EGraph<App::Lang, App::Analysis>,
  roots: &[Id],
  rules: &[Rewrite<App::Lang, App::Analysis>],
  app: &App,
  node_limit: usize,
) -> Runner<App::Lang, App::Analysis>
where
  App: Domain,
  <App::Analysis as Analysis<App::Lang>>::Data: Send + Sync + Clone,
{
  let mut runner = Runner::<App::Lang, App::Analysis>::new(Default::default())
    .with_egraph(egraph)
    .with_node_limit(node_limit)
    .with_iter_limit(1)
    .with_scheduler(SimpleScheduler);
  runner.roots = roots.to_vec();
  runner = app.configure_runner(runner);
  runner.run(rules)
}

/// The rules that match the e-graph.
fn eligible_indices<App>(
  egraph: &EGraph<App::Lang, App::Analysis>,
  rules: &[Rewrite<App::Lang, App::Analysis>],
) -> Vec<usize>
where
  App: Domain,
{
  (0..rules.len())
    .filter(|&i| !rules[i].search(egraph).is_empty())
    .collect()
}

fn draw_mask(seed: u64, num_rules: usize, eligible: &[usize]) -> Vec<bool> {
  let mut rng = StdRng::seed_from_u64(seed);
  let mut mask = vec![false; num_rules];
  for &i in eligible {
    mask[i] = rng.random_bool(0.5);
  }
  mask
}

/// NaN sorts last, so it never wins.
fn cmp_score(a: f64, b: f64) -> Ordering {
  match (a.is_nan(), b.is_nan()) {
    (true, true) => Ordering::Equal,
    (true, false) => Ordering::Greater,
    (false, true) => Ordering::Less,
    (false, false) => a.partial_cmp(&b).unwrap(),
  }
}

#[allow(clippy::too_many_arguments)]
fn score_mask<App>(
  seed: u64,
  num_rules: usize,
  eligible: &[usize],
  orig_egraph: &EGraph<App::Lang, App::Analysis>,
  roots: &[Id],
  rules: &[Rewrite<App::Lang, App::Analysis>],
  app: &App,
  node_limit: usize,
) -> (Vec<bool>, f64)
where
  App: Domain,
  <App::Analysis as Analysis<App::Lang>>::Data: Send + Sync + Clone,
{
  let mask = draw_mask(seed, num_rules, eligible);
  let subset: Vec<Rewrite<App::Lang, App::Analysis>> = mask
    .iter()
    .enumerate()
    .filter(|&(_, &bit)| bit)
    .map(|(i, _)| rules[i].clone())
    .collect();
  let runner = run_one_iter(
    orig_egraph.clone(),
    roots,
    subset.as_slice(),
    app,
    node_limit,
  );
  let cost = app.get_cost(&runner.egraph, roots);
  (mask, cost)
}

/// Seeds are `seed_base + idx`, so none repeats across decisions.
#[allow(clippy::too_many_arguments)]
fn draw_candidates<App>(
  seed_base: u64,
  num_samples: usize,
  num_rules: usize,
  eligible: &[usize],
  orig_egraph: &EGraph<App::Lang, App::Analysis>,
  roots: &[Id],
  rules: &[Rewrite<App::Lang, App::Analysis>],
  app: &App,
  node_limit: usize,
) -> Vec<(Vec<bool>, f64)>
where
  App: Domain,
  <App::Analysis as Analysis<App::Lang>>::Data: Send + Sync + Clone,
{
  (0..num_samples)
    .into_par_iter()
    .map(|idx| {
      score_mask(
        seed_base + idx as u64,
        num_rules,
        eligible,
        orig_egraph,
        roots,
        rules,
        app,
        node_limit,
      )
    })
    .collect()
}

pub fn fit<App>(
  cfg: &RandomConfig,
  init_egraph: &EGraph<App::Lang, App::Analysis>,
  rules: &[Rewrite<App::Lang, App::Analysis>],
  roots: &[Id],
  app: &App,
  iter_limit: usize,
) -> (EGraph<App::Lang, App::Analysis>, usize, StopReason)
where
  App: Domain,
  <App::Analysis as Analysis<App::Lang>>::Data: Send + Sync + Clone,
{
  let mut egraph = init_egraph.clone();
  egraph.rebuild();

  let mut num_iters = 0;
  let mut spent = 0u64;
  let mut saturated = false;

  while egraph.total_size() < cfg.node_limit && num_iters < iter_limit {
    let eligible = eligible_indices::<App>(&egraph, rules);
    if eligible.is_empty() {
      saturated = true;
      break;
    }

    let seed_base = cfg.seed + spent;
    let candidates = draw_candidates(
      seed_base,
      cfg.num_samples,
      rules.len(),
      &eligible,
      &egraph,
      roots,
      rules,
      app,
      cfg.node_limit,
    );
    spent += cfg.num_samples as u64;

    let (winner_mask, _) = candidates
      .into_iter()
      .min_by(|a, b| cmp_score(a.1, b.1))
      .expect("num_samples > 0 => at least one candidate");

    let subset: Vec<Rewrite<App::Lang, App::Analysis>> = winner_mask
      .iter()
      .enumerate()
      .filter(|&(_, &bit)| bit)
      .map(|(i, _)| rules[i].clone())
      .collect();
    let runner = run_one_iter(egraph, roots, subset.as_slice(), app, cfg.node_limit);
    egraph = runner.egraph;
    num_iters += 1;

    if matches!(runner.stop_reason, Some(StopReason::Saturated)) {
      saturated = true;
      break;
    }
  }

  let stop_reason = if saturated {
    StopReason::Saturated
  } else {
    StopReason::NodeLimit(cfg.node_limit)
  };
  (egraph, num_iters, stop_reason)
}
