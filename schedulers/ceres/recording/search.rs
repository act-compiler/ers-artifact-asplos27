use crate::api::{Domain, Scheduler};
use crate::ceres::optimize::{update_prob_vec, DrsConfig, Label, RuleSubset, Sample};
use egg::*;
use rand::prelude::*;
use rand::rngs::StdRng;
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::Mutex;

use super::config::ScoredCandidate;
use super::verify::score_candidate_recording;

#[derive(Clone, Copy)]
struct CachedScore {
  cost: f64,
  size: usize,
  iter: usize,
  sound: bool,
  post_mask_cost: f64,
  post_mask_size: usize,
}

type ScoreCache = Mutex<HashMap<RuleSubset, CachedScore>>;

#[allow(clippy::too_many_arguments)]
fn compute_sample_recording<App>(
  idx: usize,
  config: &DrsConfig,
  prob_vec: &[f64],
  orig_egraph: &EGraph<App::Lang, App::Analysis>,
  roots: &[Id],
  rules: &[Rewrite<App::Lang, App::Analysis>],
  app: &App,
  base: &dyn Scheduler<App>,
  cache: &ScoreCache,
  generation: usize,
) -> ScoredCandidate
where
  App: Domain + Clone + 'static,
  <App::Analysis as Analysis<App::Lang>>::Data: Sync + Send + Clone,
{
  let mut rng = StdRng::seed_from_u64(config.seed + idx as u64);
  let mask: Vec<bool> = prob_vec.iter().map(|&p| rng.random_bool(p)).collect();
  let cached = cache.lock().unwrap().get(&mask).copied();
  if let Some(hit) = cached {
    return ScoredCandidate {
      mask,
      cost: hit.cost,
      size: hit.size,
      iter: hit.iter,
      sound: hit.sound,
      post_mask_cost: hit.post_mask_cost,
      post_mask_size: hit.post_mask_size,
      generation,
    };
  }
  let mut scored = score_candidate_recording(mask, config, orig_egraph, roots, rules, app, base);
  scored.generation = generation;
  cache.lock().unwrap().insert(
    scored.mask.clone(),
    CachedScore {
      cost: scored.cost,
      size: scored.size,
      iter: scored.iter,
      sound: scored.sound,
      post_mask_cost: scored.post_mask_cost,
      post_mask_size: scored.post_mask_size,
    },
  );
  scored
}

#[allow(clippy::too_many_arguments)]
fn gen_samples_recording<App>(
  config: &DrsConfig,
  prob_vec: &[f64],
  orig_egraph: &EGraph<App::Lang, App::Analysis>,
  roots: &[Id],
  rules: &[Rewrite<App::Lang, App::Analysis>],
  app: &App,
  base: &(dyn Scheduler<App> + Sync),
  cache: &ScoreCache,
  generation: usize,
) -> Vec<ScoredCandidate>
where
  App: Domain + Clone + 'static,
  <App::Analysis as Analysis<App::Lang>>::Data: Sync + Send + Clone,
{
  (0..config.num_samples)
    .into_par_iter()
    .map(|idx| {
      compute_sample_recording(
        idx,
        config,
        prob_vec,
        orig_egraph,
        roots,
        rules,
        app,
        base,
        cache,
        generation,
      )
    })
    .collect()
}

/// `fit_one_cross_entropy`, sending every candidate to `sink`.
#[allow(clippy::too_many_arguments)]
fn fit_one_cross_entropy_recording<App>(
  config: &mut DrsConfig,
  egraph: &EGraph<App::Lang, App::Analysis>,
  rules: &[Rewrite<App::Lang, App::Analysis>],
  roots: &[Id],
  app: &App,
  base: &(dyn Scheduler<App> + Sync),
  prev_best_cost: &mut f64,
  prev_best_size: &mut usize,
  tail_iters: &mut usize,
  sink: &mut Vec<ScoredCandidate>,
) -> Label
where
  App: Domain + Clone + 'static,
  <App::Analysis as Analysis<App::Lang>>::Data: Sync + Send + Clone,
{
  let matched_mask: Vec<bool> = rules
    .iter()
    .map(|rule| !rule.search(egraph).is_empty())
    .collect();
  let mut prob_vec: Vec<f64> = matched_mask
    .iter()
    .map(|&m| if m { 0.5 } else { 0.0 })
    .collect();
  let mut best_sample = Sample {
    mask: vec![false; rules.len()],
    cost: *prev_best_cost,
    size: *prev_best_size,
    iter: 0,
  };

  let cache: ScoreCache = Mutex::new(HashMap::new());

  for gen_idx in 0..config.num_generations {
    let recorded = gen_samples_recording(
      config, &prob_vec, egraph, roots, rules, app, base, &cache, gen_idx,
    );
    let samples: Vec<Sample> = recorded
      .iter()
      .filter(|c| c.sound)
      .map(|c| Sample {
        mask: c.mask.clone(),
        cost: c.cost,
        size: c.size,
        iter: c.iter,
      })
      .collect();
    sink.extend(recorded);
    let Some(top_sample) = update_prob_vec(config, &mut prob_vec, &samples) else {
      continue;
    };

    if top_sample < best_sample {
      best_sample = top_sample;
    }
    if best_sample.iter < config.iter_limit {
      config.iter_limit = best_sample.iter;
      cache.lock().unwrap().clear();
    }
  }

  let important_mask = best_sample.mask;
  let use_drs = best_sample.cost < *prev_best_cost
    || (best_sample.cost == *prev_best_cost && best_sample.size < *prev_best_size);

  if use_drs {
    *prev_best_cost = best_sample.cost;
    *prev_best_size = best_sample.size;
    *tail_iters = best_sample.iter.saturating_sub(1);
  }

  Label {
    important_mask,
    use_drs,
  }
}

/// `fit_one`, returning every candidate.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fit_one_recording<App>(
  config: &mut DrsConfig,
  orig_egraph: &EGraph<App::Lang, App::Analysis>,
  rules: &[Rewrite<App::Lang, App::Analysis>],
  roots: &[Id],
  app: &App,
  base: &(dyn Scheduler<App> + Sync),
  prev_best_cost: &mut f64,
  prev_best_size: &mut usize,
  tail_iters: &mut usize,
) -> (Label, Vec<ScoredCandidate>)
where
  App: Domain + Clone + 'static,
  <App::Analysis as Analysis<App::Lang>>::Data: Sync + Send + Clone,
{
  assert!(orig_egraph.total_size() < config.node_limit);
  let matched_mask: Vec<bool> = rules
    .iter()
    .map(|rule| !rule.search(orig_egraph).is_empty())
    .collect();
  let matching_indices: Vec<usize> = matched_mask
    .iter()
    .enumerate()
    .filter(|&(_i, bit)| *bit)
    .map(|(i, _bit)| i)
    .collect();
  let n_matched = matching_indices.len();

  let mut sink = Vec::new();

  if n_matched > 8 {
    let label = fit_one_cross_entropy_recording(
      config,
      orig_egraph,
      rules,
      roots,
      app,
      base,
      prev_best_cost,
      prev_best_size,
      tail_iters,
      &mut sink,
    );
    return (label, sink);
  }

  let total = 1usize << n_matched;
  let recorded: Vec<ScoredCandidate> = (0..total)
    .into_par_iter()
    .map(|bitmask| {
      let mut mask = vec![false; rules.len()];
      for (i, &rule_idx) in matching_indices.iter().enumerate() {
        if (bitmask & (1 << i)) != 0 {
          mask[rule_idx] = true;
        }
      }
      score_candidate_recording(mask, config, orig_egraph, roots, rules, app, base)
    })
    .collect();

  let best_sample = recorded
    .iter()
    .filter(|c| c.sound)
    .map(|c| Sample {
      mask: c.mask.clone(),
      cost: c.cost,
      size: c.size,
      iter: c.iter,
    })
    .min();
  sink.extend(recorded);

  let Some(best_sample) = best_sample else {
    return (
      Label {
        important_mask: vec![false; rules.len()],
        use_drs: false,
      },
      sink,
    );
  };

  let important_mask = best_sample.mask;
  let use_drs = best_sample.cost < *prev_best_cost
    || (best_sample.cost == *prev_best_cost && best_sample.size < *prev_best_size);

  if use_drs {
    *prev_best_cost = best_sample.cost;
    *prev_best_size = best_sample.size;
    *tail_iters = best_sample.iter.saturating_sub(1);
  }

  (
    Label {
      important_mask,
      use_drs,
    },
    sink,
  )
}
