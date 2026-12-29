// Synthesizes e-graphs of the size and depth that the settings give.

mod terms;
mod validity;

use std::collections::HashSet;
use std::panic::{self, AssertUnwindSafe};

use math_domain::app::MathApp;
use math_domain::domain::{EGraph, Rewrite};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use schedulers::Scheduler;

use crate::state_key::state_key;
use crate::RootedEGraph;

const MAX_ATTEMPTS: usize = 50;
const TERM_ATTEMPTS: usize = 24;

/// Allowed deviation from the drawn size
const TERM_TOLERANCE: f64 = 0.35;
const ENODES_TOLERANCE: f64 = 0.20;

/// Keep the draws of terms, sizes and deviations independent.
const TERM_STREAM: u64 = 0x9E37_79B9_7F4A_7C15;
const SIZE_STREAM: u64 = 0xBF58_476D_1CE4_E5B9;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
  /// Minimum, quartiles and maximum
  enodes: [f64; 5],
  /// Term nodes per e-node
  sharing: f64,
  /// Nodes on the longest path
  depth: usize,
  max_roots: usize,
  leaves: Vec<String>,
}

/// Interpolates `enodes` in log space at the quantile `u`.
fn enodes_at(enodes: &[f64; 5], u: f64) -> f64 {
  let i = ((u * 4.0).ceil() as usize).clamp(1, 4);
  let (lo, hi) = (enodes[i - 1].ln(), enodes[i].ln());
  let t = (u - (i - 1) as f64 * 0.25) / 0.25;
  (lo + t * (hi - lo)).exp()
}

fn within(value: usize, target: f64, tolerance: f64) -> bool {
  let value = value as f64;
  value >= target * (1.0 - tolerance) && value <= target * (1.0 + tolerance)
}

/// `None` if no term comes near `term_nodes`.
fn grow_egraph(shape: &Shape, term_nodes: f64, rng: &mut StdRng) -> Option<RootedEGraph> {
  let roots = rng.random_range(1..=shape.max_roots);
  for _ in 0..TERM_ATTEMPTS {
    let mut egraph = EGraph::default();
    let mut root_ids = Vec::with_capacity(roots);
    let mut nodes = 0;
    for _ in 0..roots {
      let term = terms::grow(shape.depth, &shape.leaves, rng);
      nodes += term.as_ref().len();
      root_ids.push(egraph.add_expr(&term));
    }
    egraph.rebuild();
    if within(nodes, term_nodes, TERM_TOLERANCE) {
      let root_ids = root_ids.into_iter().map(|r| egraph.find(r)).collect();
      return Some((egraph, root_ids));
    }
  }
  None
}

pub fn synthesize(
  count: usize,
  seed: u64,
  node_limit: usize,
  shape: &Shape,
  rules: &[Rewrite],
  backoff: &dyn Scheduler<MathApp>,
) -> Vec<RootedEGraph> {
  let mut egraphs = Vec::with_capacity(count);
  let mut seen = HashSet::new();
  for item in 0..count {
    let item_seed = seed ^ (item as u64).wrapping_mul(1_000_003);
    // Stratified over the size range
    let mut size_rng = StdRng::seed_from_u64(item_seed ^ SIZE_STREAM);
    let u = (item as f64 + size_rng.random_range(0.0..1.0)) / count as f64;
    let enodes = enodes_at(&shape.enodes, u);

    let attempt = |attempt: usize| {
      let attempt_seed = item_seed ^ TERM_STREAM ^ (attempt as u64).wrapping_mul(97);
      let mut rng = StdRng::seed_from_u64(attempt_seed);
      let (egraph, roots) = grow_egraph(shape, enodes * shape.sharing, &mut rng)?;
      let valid = within(egraph.total_number_of_nodes(), enodes, ENODES_TOLERANCE)
        && egraph.total_size() < node_limit
        && validity::is_valid(&egraph, &roots, rules, backoff);
      valid.then_some((egraph, roots))
    };
    // Constant folding can panic; such a term is drawn again.
    let hook = panic::take_hook();
    panic::set_hook(Box::new(|_| {}));
    let accepted = (0..MAX_ATTEMPTS).find_map(|i| {
      let (egraph, roots) = panic::catch_unwind(AssertUnwindSafe(|| attempt(i))).ok()??;
      let new = seen.insert(state_key(&egraph, &roots));
      new.then_some((egraph, roots))
    });
    panic::set_hook(hook);
    egraphs.push(accepted.unwrap_or_else(|| panic!("no valid e-graph {item}")));
  }
  egraphs
}
