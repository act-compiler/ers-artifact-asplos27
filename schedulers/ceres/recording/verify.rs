use crate::api::{Domain, Scheduler};
use crate::ceres::optimize::{DrsConfig, RuleSubset};
use egg::*;

use super::config::ScoredCandidate;

#[allow(clippy::too_many_arguments)]
pub(crate) fn score_candidate_recording<App>(
  mask: RuleSubset,
  config: &DrsConfig,
  orig_egraph: &EGraph<App::Lang, App::Analysis>,
  roots: &[Id],
  rules: &[Rewrite<App::Lang, App::Analysis>],
  app: &App,
  base: &dyn Scheduler<App>,
) -> ScoredCandidate
where
  App: Domain + Clone + 'static,
  <App::Analysis as Analysis<App::Lang>>::Data: Sync + Send + Clone,
{
  let mut egraph = orig_egraph.clone();

  // phase 1: apply the subset for one iteration
  let subset: Vec<Rewrite<App::Lang, App::Analysis>> = mask
    .iter()
    .enumerate()
    .filter(|&(_i, &bit)| bit)
    .map(|(i, &_bit)| rules[i].clone())
    .collect();
  let phase1 = base.run(egraph, roots, subset.as_slice(), app, 1, false);
  egraph = phase1.egraph;

  let cost_after_mask = app.get_cost(&egraph, roots);
  let size_after_mask = egraph.total_size();
  let sound_after_mask = app.is_sound(&egraph);

  // phase 2: saturate with all rules
  let iters_left = config.iter_limit.saturating_sub(1);
  let result = base.run(egraph, roots, rules, app, iters_left, true);

  // phase 3: best sound cost, else the last iteration
  let mut have_sound = sound_after_mask;
  let mut best_cost = cost_after_mask;
  let mut best_size = size_after_mask;
  let mut best_iter = 1;
  let mut last_cost = cost_after_mask;
  let mut last_size = size_after_mask;
  let mut last_iter = 1;
  for rec in &result.iter_costs {
    last_cost = rec.cost;
    last_size = rec.size;
    last_iter = rec.iter;
    if rec.sound && (!have_sound || rec.cost < best_cost) {
      best_cost = rec.cost;
      best_size = rec.size;
      best_iter = rec.iter;
      have_sound = true;
    }
  }
  if have_sound {
    ScoredCandidate {
      mask,
      cost: best_cost,
      size: best_size,
      iter: best_iter,
      sound: true,
      post_mask_cost: cost_after_mask,
      post_mask_size: size_after_mask,
      generation: 0,
    }
  } else {
    ScoredCandidate {
      mask,
      cost: if last_cost.is_finite() {
        last_cost
      } else {
        f64::INFINITY
      },
      size: last_size,
      iter: last_iter,
      sound: false,
      post_mask_cost: cost_after_mask,
      post_mask_size: size_after_mask,
      generation: 0,
    }
  }
}
