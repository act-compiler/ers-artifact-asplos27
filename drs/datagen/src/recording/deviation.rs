// Draws the rule subsets that deviate from the search's choice.

use rand::rngs::StdRng;
use rand::Rng;

/// Rules flipped, clamped to the matched rules
const FLIPS: (usize, usize) = (2, 4);

/// Probability to keep a matched rule
const KEEP: f64 = 0.5;

/// Even branches flip rules of `chosen`, odd ones ignore it.
pub fn draw(branch: usize, chosen: &[bool], matched: &[bool], rng: &mut StdRng) -> Vec<bool> {
  if branch % 2 == 0 {
    flip(chosen, matched, rng)
  } else {
    matched
      .iter()
      .map(|&m| m && rng.random_bool(KEEP))
      .collect()
  }
}

fn flip(chosen: &[bool], matched: &[bool], rng: &mut StdRng) -> Vec<bool> {
  let matched: Vec<usize> = (0..matched.len()).filter(|&i| matched[i]).collect();
  let mut mask = chosen.to_vec();
  let max = matched.len().min(FLIPS.1);
  let flips = rng.random_range(FLIPS.0.min(max)..=max);
  for i in rand::seq::index::sample(rng, matched.len(), flips) {
    mask[matched[i]] = !mask[matched[i]];
  }
  mask
}
