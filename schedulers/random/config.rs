#[derive(Debug, Clone)]
pub struct RandomConfig {
  pub seed: u64,
  pub node_limit: usize,
  pub num_samples: usize,
}

impl Default for RandomConfig {
  fn default() -> Self {
    Self {
      seed: 1,
      node_limit: 0,
      num_samples: 100,
    }
  }
}
