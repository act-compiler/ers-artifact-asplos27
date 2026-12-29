#[derive(Debug, Clone)]
pub struct CeresPolicyConfig {
  pub node_limit: usize,
  /// A rule fires at or above this probability.
  pub threshold: f64,
  /// Rule count that the model runs on; 0 = any.
  pub phase_rules: usize,
}
