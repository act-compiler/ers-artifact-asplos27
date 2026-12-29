use crate::ceres::optimize::RuleSubset;

/// An unsound candidate carries the score of its last iteration.
pub(crate) struct ScoredCandidate {
  pub mask: RuleSubset,
  pub cost: f64,
  pub size: usize,
  pub iter: usize,
  pub sound: bool,
  pub post_mask_cost: f64,
  pub post_mask_size: usize,
  pub generation: usize,
}
