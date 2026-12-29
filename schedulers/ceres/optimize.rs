use crate::api::{Domain, Scheduler};
use egg::*;
use rand::prelude::*;
use rand::rngs::StdRng;
use rayon::prelude::*;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Debug, Clone)]
pub struct DrsConfig {
  pub seed: u64,
  pub num_generations: usize,
  pub num_samples: usize,
  /// Best samples kept per generation
  pub num_top: usize,
  /// Learning rate
  pub alpha: f64,
  /// Lookahead iterations per sample
  pub iter_limit: usize,
  pub node_limit: usize,
}

pub type RuleSubset = Vec<bool>;

/// A rule subset and its score.
#[derive(Debug, Clone)]
pub struct Sample {
  pub mask: RuleSubset,
  pub cost: f64,
  pub size: usize,
  /// Iteration that reached `cost`
  pub iter: usize,
}

impl PartialEq for Sample {
  fn eq(&self, other: &Self) -> bool {
    self.cost == other.cost && self.size == other.size
  }
}

impl Eq for Sample {}

impl PartialOrd for Sample {
  fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
    Some(self.cmp(other))
  }
}

impl Ord for Sample {
  // Lower cost first, then smaller size
  fn cmp(&self, other: &Self) -> Ordering {
    if self.cost != other.cost {
      self
        .cost
        .partial_cmp(&other.cost)
        .unwrap_or(Ordering::Equal)
    } else {
      self
        .size
        .partial_cmp(&other.size)
        .unwrap_or(Ordering::Equal)
    }
  }
}

pub struct Label {
  pub important_mask: Vec<bool>,
  pub use_drs: bool,
}

/// Clear when `iter_limit` changes. `None` = unsound.
type ScoreCache = Mutex<HashMap<RuleSubset, Option<Sample>>>;

fn compute_sample<App>(
  idx: usize,
  config: &DrsConfig,
  prob_vec: &[f64],
  orig_egraph: &EGraph<App::Lang, App::Analysis>,
  roots: &[Id],
  rules: &[Rewrite<App::Lang, App::Analysis>],
  app: &App,
  base: &dyn Scheduler<App>,
  cache: &ScoreCache,
) -> Option<Sample>
where
  App: Domain + Clone + 'static,
  <App::Analysis as Analysis<App::Lang>>::Data: Sync + Send + Clone,
{
  let mut rng = StdRng::seed_from_u64(config.seed + idx as u64);

  // phase 1: apply a sampled subset for one iteration
  let mask: Vec<bool> = prob_vec.iter().map(|&p| rng.random_bool(p)).collect();
  let cached = cache.lock().unwrap().get(&mask).cloned();
  if let Some(hit) = cached {
    return hit;
  }
  let mut egraph = orig_egraph.clone();
  let subset: Vec<Rewrite<App::Lang, App::Analysis>> = mask
    .iter()
    .enumerate()
    .filter_map(|(i, &bit)| bit.then(|| rules[i].clone()))
    .collect();
  let phase1 = base.run(egraph, roots, subset.as_slice(), app, 1, false);
  egraph = phase1.egraph;

  let cost_after_mask = app.get_cost(&egraph, roots);
  let size_after_mask = egraph.total_size();
  let sound_after_mask = app.is_sound(&egraph);

  // phase 2: saturate with all rules
  let iters_left = config.iter_limit.saturating_sub(1);
  let result = base.run(egraph, roots, rules, app, iters_left, true);

  // phase 3: best cost over sound iterations
  let mut have_sound = sound_after_mask;
  let mut best_cost = cost_after_mask;
  let mut best_size = size_after_mask;
  let mut best_iter = 1;
  for rec in &result.iter_costs {
    if rec.sound && (!have_sound || rec.cost < best_cost) {
      best_cost = rec.cost;
      best_size = rec.size;
      best_iter = rec.iter;
      have_sound = true;
    }
  }
  let scored = have_sound.then(|| Sample {
    mask: mask.clone(),
    cost: best_cost,
    size: best_size,
    iter: best_iter,
  });
  cache.lock().unwrap().insert(mask, scored.clone());
  scored
}

#[allow(clippy::too_many_arguments)]
fn gen_samples<App>(
  config: &DrsConfig,
  prob_vec: &Vec<f64>,
  orig_egraph: &EGraph<App::Lang, App::Analysis>,
  roots: &[Id],
  rules: &[Rewrite<App::Lang, App::Analysis>],
  app: &App,
  base: &(dyn Scheduler<App> + Sync),
  cache: &ScoreCache,
) -> Vec<Sample>
where
  App: Domain + Clone + 'static,
  <App::Analysis as Analysis<App::Lang>>::Data: Sync + Send + Clone,
{
  (0..config.num_samples)
    .into_par_iter()
    .filter_map(|idx| {
      compute_sample(
        idx,
        config,
        prob_vec,
        orig_egraph,
        roots,
        rules,
        app,
        base,
        cache,
      )
    })
    .collect()
}

// Moves `prob_vec` toward the top samples, returns the best one
pub(crate) fn update_prob_vec(
  config: &DrsConfig,
  prob_vec: &mut Vec<f64>,
  samples: &[Sample],
) -> Option<Sample> {
  if samples.is_empty() {
    return None;
  }

  let mut indices: Vec<usize> = (0..samples.len()).collect();
  indices.sort_by(|&i, &j| samples[i].cmp(&samples[j]));

  let top_k = config.num_top.min(samples.len());
  let top_indices = &indices[..top_k];
  let num_rules = prob_vec.len();
  for i in 0..num_rules {
    let count = top_indices.iter().filter(|&&j| samples[j].mask[i]).count();
    let mean = count as f64 / top_indices.len() as f64;
    prob_vec[i] = config.alpha * mean + (1.0 - config.alpha) * prob_vec[i];
  }
  Some(samples[top_indices[0]].clone())
}

fn fit_one_cross_entropy<App>(
  config: &mut DrsConfig,
  egraph: &EGraph<App::Lang, App::Analysis>,
  rules: &[Rewrite<App::Lang, App::Analysis>],
  roots: &[Id],
  app: &App,
  base: &(dyn Scheduler<App> + Sync),
  prev_best_cost: &mut f64,
  prev_best_size: &mut usize,
  tail_iters: &mut usize,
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

  for _ in 0..config.num_generations {
    let samples = gen_samples(&config, &prob_vec, &egraph, roots, rules, app, base, &cache);
    let Some(top_sample) = update_prob_vec(&config, &mut prob_vec, &samples) else {
      continue;
    };

    if top_sample < best_sample {
      best_sample = top_sample;
    }
    // shrink the lookahead to what the best sample needed
    if best_sample.iter < config.iter_limit {
      config.iter_limit = best_sample.iter;
      cache.lock().unwrap().clear();
    }
  }

  let important_mask = best_sample.mask;
  let use_drs = if best_sample.cost < *prev_best_cost {
    true
  } else if best_sample.cost == *prev_best_cost && best_sample.size < *prev_best_size {
    true
  } else {
    false
  };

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

/// Picks the rule subset for one decision.
pub fn fit_one<App>(
  config: &mut DrsConfig,
  orig_egraph: &EGraph<App::Lang, App::Analysis>,
  rules: &[Rewrite<App::Lang, App::Analysis>],
  roots: &[Id],
  app: &App,
  base: &(dyn Scheduler<App> + Sync),
  prev_best_cost: &mut f64,
  prev_best_size: &mut usize,
  tail_iters: &mut usize,
) -> Label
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
    .filter_map(|(i, bit)| bit.then(|| i))
    .collect();
  let n_matched = matching_indices.len();

  if n_matched > 8 {
    return fit_one_cross_entropy(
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
  }

  let Some(best_sample) = (0..(1 << n_matched))
    .into_par_iter()
    .filter_map(|bitmask| {
      let mut egraph = orig_egraph.clone();
      // phase 1: apply the subset for one iteration
      let mut mask = vec![false; rules.len()];
      for (i, &rule_idx) in matching_indices.iter().enumerate() {
        if (bitmask & (1 << i)) != 0 {
          mask[rule_idx] = true;
        }
      }
      let subset: Vec<Rewrite<App::Lang, App::Analysis>> = mask
        .iter()
        .enumerate()
        .filter_map(|(i, &bit)| bit.then(|| rules[i].clone()))
        .collect();
      let phase1 = base.run(egraph, roots, subset.as_slice(), app, 1, false);
      egraph = phase1.egraph;

      let cost_after_mask = app.get_cost(&egraph, roots);
      let size_after_mask = egraph.total_size();
      let sound_after_mask = app.is_sound(&egraph);

      // phase 2: saturate with all rules
      let iters_left = config.iter_limit.saturating_sub(1);
      let result = base.run(egraph, roots, rules, app, iters_left, true);

      // phase 3: best cost over sound iterations
      let mut have_sound = sound_after_mask;
      let mut best_cost = cost_after_mask;
      let mut best_size = size_after_mask;
      let mut best_iter = 1;
      for rec in &result.iter_costs {
        if rec.sound && (!have_sound || rec.cost < best_cost) {
          best_cost = rec.cost;
          best_size = rec.size;
          best_iter = rec.iter;
          have_sound = true;
        }
      }
      if !have_sound {
        return None;
      }
      Some(Sample {
        mask,
        cost: best_cost,
        size: best_size,
        iter: best_iter,
      })
    })
    .min()
  else {
    return Label {
      important_mask: vec![false; rules.len()],
      use_drs: false,
    };
  };

  let important_mask = best_sample.mask;
  let use_drs = if best_sample.cost < *prev_best_cost {
    true
  } else if best_sample.cost == *prev_best_cost && best_sample.size < *prev_best_size {
    true
  } else {
    false
  };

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

/// Returns the optimized e-graph, applied iterations, and stop reason.
pub fn fit<App>(
  config: &DrsConfig,
  init_egraph: &EGraph<App::Lang, App::Analysis>,
  rules: &[Rewrite<App::Lang, App::Analysis>],
  roots: &[Id],
  app: &App,
  base: &(dyn Scheduler<App> + Sync),
) -> (EGraph<App::Lang, App::Analysis>, usize, StopReason)
where
  App: Domain + Clone + 'static,
  <App::Analysis as Analysis<App::Lang>>::Data: Sync + Send + Clone,
{
  let mut egraph = init_egraph.clone();
  let mut prev_best_cost = f64::INFINITY;
  let mut prev_best_size = usize::MAX;
  let mut tail_iters = 0;
  let mut num_iters = 0;

  if rules.len() == 0 {
    return (egraph, 0, StopReason::Saturated);
  }

  egraph.rebuild();
  let mut converged = false;
  let mut last_stop: Option<StopReason> = None;
  while egraph.total_size() < config.node_limit {
    let mut config_copy = config.clone();
    let label = fit_one(
      &mut config_copy,
      &egraph,
      rules,
      roots,
      app,
      base,
      &mut prev_best_cost,
      &mut prev_best_size,
      &mut tail_iters,
    );

    if label.use_drs {
      let important_rules: Vec<Rewrite<App::Lang, App::Analysis>> = label
        .important_mask
        .iter()
        .enumerate()
        .filter_map(|(i, &bit)| bit.then(|| rules[i].clone()))
        .collect();
      let result = base.run(egraph, roots, important_rules.as_slice(), app, 1, false);
      // A saturated subset does not end the run.
      last_stop = match result.stop_reason {
        Some(StopReason::Saturated) => None,
        other => other,
      };
      egraph = result.egraph;
      num_iters += 1;
    } else {
      // Converged: spend the remaining iterations on `base`.
      if tail_iters > 0 {
        let result = base.run(egraph, roots, rules, app, tail_iters, false);
        last_stop = result.stop_reason;
        egraph = result.egraph;
        num_iters += result.iterations;
      }
      converged = true;
      break;
    }
  }

  let stop_reason = match last_stop {
    Some(StopReason::IterationLimit(_)) | None => {
      if converged {
        StopReason::Other("CERES converged".to_string())
      } else {
        StopReason::NodeLimit(config.node_limit)
      }
    }
    Some(reason) => reason,
  };
  (egraph, num_iters, stop_reason)
}
