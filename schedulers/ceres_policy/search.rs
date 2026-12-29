use egg::{Analysis, EGraph, Id, Rewrite, StopReason};

use crate::api::{Domain, Scheduler};
use crate::ceres_policy::config::CeresPolicyConfig;
use crate::model_io::dump::dump_egraph;
use crate::model_io::featurize::{featurize_state, rule_shape_feats, GlobalsIn};
use crate::model_io::remote::RemoteClient;
use crate::model_io::schema::Schema;

/// Guards against a run that never stops.
const MAX_ITERS: usize = 100;

fn sigmoid(x: f64) -> f64 {
  1.0 / (1.0 + (-x).exp())
}

/// Rules outside the schema always fire.
fn decide_mask(threshold: f64, logits: &[f32], rule_idx: &[Option<usize>]) -> Vec<bool> {
  rule_idx
    .iter()
    .map(|idx| match idx {
      None => true,
      Some(i) => sigmoid(logits[*i] as f64) >= threshold,
    })
    .collect()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn fit_policy<D>(
  cfg: &CeresPolicyConfig,
  init_egraph: EGraph<D::Lang, D::Analysis>,
  rules: &[Rewrite<D::Lang, D::Analysis>],
  roots: &[Id],
  domain: &D,
  base: &dyn Scheduler<D>,
  remote: &RemoteClient,
  schema: &Schema,
) -> (EGraph<D::Lang, D::Analysis>, usize, StopReason)
where
  D: Domain,
  D::Lang: std::fmt::Display,
  <D::Analysis as Analysis<D::Lang>>::Data: Send + Sync + Clone,
{
  let mut egraph = init_egraph;
  egraph.rebuild();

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

  let mut prev_best_cost = f64::INFINITY;
  let mut prev_best_size = usize::MAX;
  let mut num_iters = 0usize;
  let mut last_stop: Option<StopReason> = None;

  while egraph.total_size() < cfg.node_limit && num_iters < MAX_ITERS {
    let dump = dump_egraph::<D>(&egraph, roots);
    let mut counts = vec![0u32; schema.rules.len()];
    let mut sites: Vec<Vec<usize>> = vec![Vec::new(); schema.rules.len()];
    for (rule, idx) in rules.iter().zip(&rule_idx) {
      if let Some(i) = idx {
        let matches = rule.search(&egraph);
        counts[*i] = matches.len() as u32;
        sites[*i] = matches
          .iter()
          .map(|m| usize::from(egraph.find(m.eclass)))
          .collect();
      }
    }
    let tensors = featurize_state(
      &dump.classes,
      &dump.roots,
      GlobalsIn {
        prev_best_cost: prev_best_cost.is_finite().then_some(prev_best_cost),
        prev_best_size: (prev_best_size != usize::MAX).then_some(prev_best_size),
      },
      schema,
      &counts,
      &sites,
      &rule_shape,
    );
    let logits = remote.forward(&tensors);

    let chosen = decide_mask(cfg.threshold, &logits, &rule_idx);
    let subset: Vec<Rewrite<D::Lang, D::Analysis>> = rules
      .iter()
      .zip(&chosen)
      .filter(|&(_, &c)| c)
      .map(|(r, _)| r.clone())
      .collect();

    let mut stalled = subset.is_empty();
    if !stalled {
      let size_before = egraph.total_size();
      let result = base.run(egraph, roots, &subset, domain, 1, false);
      last_stop = result.stop_reason;
      egraph = result.egraph;
      num_iters += 1;
      if !domain.is_sound(&egraph) {
        break;
      }
      stalled =
        matches!(last_stop, Some(StopReason::Saturated)) || egraph.total_size() == size_before;
    }

    // A stalled subset is not saturation: try all rules.
    if stalled {
      let size_before = egraph.total_size();
      let result = base.run(egraph, roots, rules, domain, 1, false);
      last_stop = result.stop_reason;
      egraph = result.egraph;
      num_iters += 1;
      if !domain.is_sound(&egraph) {
        break;
      }
      if matches!(last_stop, Some(StopReason::Saturated)) || egraph.total_size() == size_before {
        break;
      }
    }

    let cost = domain.get_cost(&egraph, roots);
    let size = egraph.total_size();
    if cost < prev_best_cost || (cost == prev_best_cost && size < prev_best_size) {
      prev_best_cost = cost;
      prev_best_size = size;
    }
  }

  // Always run the tail: `Saturated` covers the subset alone.
  if domain.is_sound(&egraph) && egraph.total_size() < cfg.node_limit {
    let result = base.run(egraph, roots, rules, domain, MAX_ITERS, false);
    last_stop = result.stop_reason;
    egraph = result.egraph;
    num_iters += result.iterations;
  }

  let stop_reason = match last_stop {
    Some(StopReason::IterationLimit(_)) | None => {
      if egraph.total_size() >= cfg.node_limit {
        StopReason::NodeLimit(cfg.node_limit)
      } else {
        StopReason::Other("DRS stop".to_string())
      }
    }
    Some(reason) => reason,
  };

  (egraph, num_iters, stop_reason)
}
