mod rules;

// Upstream's rewrites.rs names `super::language::`; keep it byte-identical.
use crate::domain as language;
use rules::*;

use crate::domain::{PadType, Rewrite};

pub fn tensorize_rules() -> Vec<Rewrite> {
  let mut rws = vec![
    flatten_unflatten_any_access(),
    bubble_reshape_through_cartesian_product(),
    bubble_reshape_through_compute_dot_product(),
    bubble_access_concatenate_through_access_cartesian_product_not_item_axis_left(),
    bubble_access_concatenate_through_access_cartesian_product_not_item_axis_right(),
    bubble_access_concatenate_through_access_cartesian_product_same_item_axis(),
    bubble_access_concatenate_through_compute_dot_product_item_axis(),
    bubble_access_concatenate_through_compute_dot_product_not_item_axis(),
    bubble_access_slice_through_access_pad_inequal_axes(),
    pad_slice_accesses(
      0,
      PadSliceStrategy::PadToClosestMultipleOf {
        multiple_of: 64,
        pad_location: PadLocation::End,
        pad_type: PadType::ZeroPadding,
      },
    ),
    pad_slice_accesses(
      1,
      PadSliceStrategy::PadToClosestMultipleOf {
        multiple_of: 64,
        pad_location: PadLocation::End,
        pad_type: PadType::ZeroPadding,
      },
    ),
    slice_concatenate_accesses(0, SliceConcatenateStrategy::DivideInto { segment_size: 64 }),
    slice_concatenate_accesses(1, SliceConcatenateStrategy::DivideInto { segment_size: 64 }),
    bubble_access_slice_through_access_cartesian_product_not_item_axis_left(),
    bubble_access_slice_through_access_cartesian_product_not_item_axis_right(),
    bubble_access_slice_through_access_cartesian_product_same_item_axis(),
    bubble_access_slice_through_compute_dot_product_not_item_axis(),
    bubble_access_slice_through_compute_dot_product_item_axis_not_tuple_axis(),
    collapse_nested_accesses(),
    collapse_nested_transposes(),
    remove_trivial_transpose(),
  ];
  rws.push(rules::systolic_array());
  rws
}
