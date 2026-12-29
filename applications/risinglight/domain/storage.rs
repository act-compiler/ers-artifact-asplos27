// Sliced from risinglight src/storage/mod.rs: KeyRange.

use std::ops::Bound;

use super::types::DataValue;

#[derive(Debug, Clone)]
pub struct KeyRange {
  /// Start bound.
  pub start: Bound<DataValue>,
  /// End bound.
  pub end: Bound<DataValue>,
}
