use std::convert::TryFrom;
use std::convert::TryInto;

use crate::domain::{Language, MyAnalysis, MyAnalysisData, PadType, RangeSet2};
use egg::PatternAst;
use egg::Symbol;
use egg::{rewrite, Applier, ConditionalApplier, EGraph, Id, Pattern, Rewrite, Subst, Var};
use itertools::Itertools;
use ndarray::Dimension;
use ndarray::IxDyn;

type EG = EGraph<Language, MyAnalysis>;
type RW = Rewrite<Language, MyAnalysis>;

fn constrain_vars(
  vars: Vec<Var>,
  constraint: impl Fn(Vec<MyAnalysisData>) -> bool,
) -> impl Fn(&mut EG, egg::Id, &egg::Subst) -> bool {
  move |egraph, _, subst| {
    constraint(
      vars
        .iter()
        .map(|var| &egraph[subst[*var]].data)
        .cloned()
        .collect::<Vec<_>>(),
    )
  }
}

fn constrain_access(
  access: Var,
  constraint: impl Fn(&super::language::AccessPatternData) -> bool,
) -> impl Fn(&mut EG, egg::Id, &egg::Subst) -> bool {
  move |egraph, _, subst| match &egraph[subst[access]].data {
    MyAnalysisData::AccessPattern(a) => constraint(a),
    _ => false,
  }
}

fn access_has_axis(axis: usize) -> impl Fn(&mut EG, egg::Id, &egg::Subst) -> bool {
  move |egraph, id, _subst| match &egraph[id].data {
    MyAnalysisData::AccessPattern(a) => axis < a.shape.ndim() + a.item_shape.ndim(),
    _ => panic!(),
  }
}

fn is_access() -> impl Fn(&mut EG, egg::Id, &egg::Subst) -> bool {
  move |egraph, id, _| match &egraph[id].data {
    MyAnalysisData::AccessPattern(_) => true,
    _ => false,
  }
}

/// True if a list is equal to 0..len(list)
fn list_is_0_through_len(list: Var) -> impl Fn(&mut EG, egg::Id, &egg::Subst) -> bool {
  move |egraph, _id, subst| {
    let list = match &egraph[subst[list]].data {
      MyAnalysisData::List(l) => l,
      _ => panic!(),
    };

    *list == (0..list.len()).collect::<Vec<_>>()
  }
}

fn same_item_axis(
  axis0: Var,
  access0: Var,
  axis1: Var,
  access1: Var,
) -> impl Fn(&mut EG, egg::Id, &egg::Subst) -> bool {
  move |egraph, _id, subst| {
    let (a0, a1) = match (&egraph[subst[access0]].data, &egraph[subst[access1]].data) {
      (MyAnalysisData::AccessPattern(a0), MyAnalysisData::AccessPattern(a1)) => (a0, a1),
      _ => panic!(),
    };
    let axis0 = MyAnalysis::get_usize(subst[axis0], egraph);
    let axis1 = MyAnalysis::get_usize(subst[axis1], egraph);

    axis0 >= a0.shape.ndim()
      && axis1 >= a1.shape.ndim()
      && axis0 - a0.shape.ndim() == axis1 - a1.shape.ndim()
  }
}

fn not_item_axis(axis: Var, access: Var) -> impl Fn(&mut EG, egg::Id, &egg::Subst) -> bool {
  move |egraph, _id, subst| match &egraph[subst[access]].data {
    MyAnalysisData::AccessPattern(a) => MyAnalysis::get_usize(subst[axis], egraph) < a.shape.ndim(),
    _ => panic!(),
  }
}

fn item_axis(axis: Var, access: Var) -> impl Fn(&mut EG, egg::Id, &egg::Subst) -> bool {
  move |egraph, _id, subst| match &egraph[subst[access]].data {
    MyAnalysisData::AccessPattern(a) => {
      MyAnalysis::get_usize(subst[axis], egraph) >= a.shape.ndim()
    }
    _ => panic!(),
  }
}

// TODO(@gussmith23) not sure all this should be public.
pub struct RewriteNonMatchingCartConcatenateApplier {
  pub a1: egg::Var,
  pub a2: egg::Var,
  pub a_axis: usize,
  pub b1: egg::Var,
  pub b2: egg::Var,
  pub b_axis: usize,
}
impl egg::Applier<Language, MyAnalysis> for RewriteNonMatchingCartConcatenateApplier {
  fn apply_one(
    &self,
    _egraph: &mut EG,
    _id: egg::Id,
    _subst: &Subst,
    _searcher_ast: Option<&PatternAst<Language>>,
    _rule_name: Symbol,
  ) -> std::vec::Vec<egg::Id> {
    // For now, just want to handle these cases.
    assert!(self.a_axis == 0 || self.a_axis == 1);
    assert!(self.b_axis == 0 || self.b_axis == 1);
    assert_ne!(self.a_axis, self.b_axis);

    // We will break up the as into smaller chunks and the bs into
    // smaller chunks, so that they all match in size.
    // The goal is to have the innermost concatenates be along axis 0, and
    // the outermost concatenates to be along axis 1. Additionally, the goal
    // is that the result should only involve cartesian products of
    // concatenates, where the left and right concatenate use the same axis.
    // Then, existing rewrites can be used to bubble the concatenates up
    // through the cartesian products.

    // Each a needs to be split into 4; each b needs to be split into 4.

    // First we want to construct all of the concatenates along the 1 axis.
    // These will become our innermost concatenates.
    // One of these is already concatenateted along the 1 axis!

    // TODO(@gussmith23) left off here, I think I should actually do something
    // simpler here and just rewrite the two concatenates that are the
    // children of this cartesian product.
    // It needs some information from elsewhere in the graph, though,
    // that's the tough thing.

    // So we're going to slice-and-concatenate all 4 tensors. We'll slice the
    // as based on the bs size, and slice the bs based on the as size.
    // TODO(@gussmith23) I could write an even simpler rewrite rule that slices
    // more indiscriminately, everywhere. Right now I'm using some
    // context clue (the overarching cartesian product) to only apply
    // this where needed.

    // All I actually want to do is to rewrite that second concatenate.
    //  (cartesian-product
    //   (concatenate ?a1 ?a2 0)
    //   (concatenate ?b1 ?b2 1)
    //  )
    //  (cartesian-product
    //   (concatenate ?a1 ?a2 0)
    //   (concatenate (concatenate (slice ?b1) (slice ?b1)  0)
    //  )
    //

    vec![]
  }
}

struct BubbleConcatenateThroughCartesianProductNotLastAxisRightApplier {
  left: Var,
  axis: Var,
}
impl Applier<Language, MyAnalysis>
  for BubbleConcatenateThroughCartesianProductNotLastAxisRightApplier
{
  fn apply_one(
    &self,
    egraph: &mut EG,
    matched_id: Id,
    subst: &Subst,
    _searcher_ast: Option<&PatternAst<Language>>,
    _rule_name: Symbol,
  ) -> Vec<Id> {
    // cart-prod [a1, ..., an, c] [b1, ..., bm, c]
    // = [a1, ..., an, b1, ..., bm, 2, c]
    // So the axis gets shifted over by the a1, ..., an added in.
    let left_shape = MyAnalysis::get_shape(subst[self.left], egraph);
    let left_shape_length: usize = left_shape.as_array_view().len();
    let old_axis: usize = MyAnalysis::get_usize(subst[self.axis], egraph);
    let new_axis = old_axis + left_shape_length - 1;

    let applier: Pattern<Language> = format!(
      "(concatenate
                    (cartesian-product ?left ?t1)
                    (cartesian-product ?left ?t2)
                    {})",
      new_axis
    )
    .parse()
    .unwrap();

    applier.apply_one(egraph, matched_id, subst, _searcher_ast, _rule_name)
  }
}

// pub fn flatten_unflatten_access_windows() -> RW {
//     rewrite!("access-windows-to-im2col";
//              "(access-windows ?access ?kernel-shape ?stride-0 ?stride-1)" =>
//              "(access-reshape
//                (access-flatten
//                 (access-windows ?access ?kernel-shape ?stride-0 ?stride-1)
//                )
//                (get-access-shape
//                 (access-windows ?access ?kernel-shape ?stride-0 ?stride-1)
//                )
//               )")
// }

pub fn flatten_unflatten_any_access() -> RW {
  rewrite!("flatten-unflatten-all-accesses";
             "?access" => "(access-reshape (access-flatten ?access) (get-access-shape ?access))"
             if is_access())
}

pub fn bubble_reshape_through_cartesian_product() -> RW {
  fn access_item_shapes_equal(
    left: Var,
    right: Var,
  ) -> impl Fn(&mut EG, egg::Id, &egg::Subst) -> bool {
    move |egraph, _, subst| match (&egraph[subst[left]].data, &egraph[subst[right]].data) {
      (MyAnalysisData::AccessPattern(left), MyAnalysisData::AccessPattern(right)) => {
        left.item_shape == right.item_shape
      }
      _ => false,
    }
  }

  struct ApplierImpl {
    left_shape: Var,
    right_shape: Var,
  }
  impl Applier<Language, MyAnalysis> for ApplierImpl {
    fn apply_one(
      &self,
      egraph: &mut EG,
      eclass: Id,
      subst: &Subst,
      _searcher_ast: Option<&PatternAst<Language>>,
      _rule_name: Symbol,
    ) -> Vec<Id> {
      let left_shape = match &egraph[subst[self.left_shape]].data {
        MyAnalysisData::AccessPattern(a) => a,
        _ => panic!(),
      };
      let right_shape = match &egraph[subst[self.right_shape]].data {
        MyAnalysisData::AccessPattern(a) => a,
        _ => panic!(),
      };

      // TODO(@gussmith23) Duplicated logic for cartprod shape calculation

      assert_eq!(
        left_shape.item_shape, right_shape.item_shape,
        "Cartesian product argument shapes must match"
      );

      let new_shape = IxDyn(
        left_shape
          .shape
          .as_array_view()
          .iter()
          .cloned()
          .chain(right_shape.shape.as_array_view().iter().cloned())
          .collect::<Vec<usize>>()
          .as_slice(),
      );
      let new_item_shape = IxDyn(
        std::iter::once(2)
          .chain(left_shape.item_shape.as_array_view().iter().cloned())
          .collect::<Vec<usize>>()
          .as_slice(),
      );

      assert_eq!(
        new_shape.as_array_view().iter().product::<usize>()
          * new_item_shape.as_array_view().iter().product::<usize>(),
        left_shape.shape.as_array_view().iter().product::<usize>()
          * right_shape.shape.as_array_view().iter().product::<usize>()
          * 2
          * left_shape
            .item_shape
            .as_array_view()
            .iter()
            .product::<usize>()
      );

      format!(
        "(access-reshape
                      (access-cartesian-product
                       ?left-access
                       ?right-access
                      )
                      (access-shape
                       (shape {})
                       (shape {})
                      )
                     )",
        new_shape
          .slice()
          .iter()
          .map(|v| v.to_string())
          .collect::<Vec<_>>()
          .join(" "),
        new_item_shape
          .slice()
          .iter()
          .map(|v| v.to_string())
          .collect::<Vec<_>>()
          .join(" ")
      )
      .parse::<Pattern<Language>>()
      .unwrap()
      .apply_one(egraph, eclass, subst, _searcher_ast, _rule_name)
    }
  }

  rewrite!("bubble-reshape-through-cartesian-product";
             "(access-cartesian-product
               (access-reshape
                ?left-access
                ?left-shape
               )
               (access-reshape
                ?right-access
                ?right-shape
               )
              )" =>
             { ApplierImpl {
                 left_shape: "?left-shape".parse().unwrap(),
                 right_shape: "?right-shape".parse().unwrap(),
             }}
             if access_item_shapes_equal("?left-access".parse().unwrap(),
                                         "?right-access".parse().unwrap()))
}

pub fn bubble_reshape_through_compute_dot_product() -> RW {
  fn is_dot_product(op: Var) -> impl Fn(&mut EG, egg::Id, &egg::Subst) -> bool {
    move |egraph, _, subst| match &egraph[subst[op]].data {
      MyAnalysisData::ComputeType(c) => *c == super::language::ComputeType::DotProduct,
      _ => false,
    }
  }
  struct ApplierImpl(Var);
  impl Applier<Language, MyAnalysis> for ApplierImpl {
    fn apply_one(
      &self,
      egraph: &mut EG,
      eclass: Id,
      subst: &Subst,
      _searcher_ast: Option<&PatternAst<Language>>,
      _rule_name: Symbol,
    ) -> Vec<Id> {
      let a = match &egraph[subst[self.0]].data {
        MyAnalysisData::AccessPattern(a) => a,
        _ => panic!(),
      };

      format!(
        "(access-reshape (compute ?op ?a) (access-shape (shape {}) (shape)))",
        a.shape
          .as_array_view()
          .iter()
          .map(|u: &usize| { format!("{}", u) })
          .collect::<Vec<_>>()
          .join(" ")
      )
      .parse::<Pattern<Language>>()
      .unwrap()
      .apply_one(egraph, eclass, subst, _searcher_ast, _rule_name)
    }
  }
  rewrite!("bubble-reshape-through-compute";
             "(compute ?op (access-reshape ?a ?shape))" =>
             { ApplierImpl("?shape".parse().unwrap()) }
             if is_dot_product("?op".parse().unwrap()))
}

pub fn systolic_array() -> Rewrite<Language, MyAnalysis> {
  struct ApplierImpl {
    a: Var,
    b: Var,
  }
  impl Applier<Language, MyAnalysis> for ApplierImpl {
    fn apply_one(
      &self,
      egraph: &mut EG,
      eclass: Id,
      subst: &Subst,
      _searcher_ast: Option<&PatternAst<Language>>,
      _rule_name: Symbol,
    ) -> Vec<Id> {
      let (a, b) = match (&egraph[subst[self.a]].data, &egraph[subst[self.b]].data) {
        (MyAnalysisData::AccessPattern(a), MyAnalysisData::AccessPattern(b)) => (a, b),
        _ => panic!(),
      };
      assert_eq!(a.item_shape.ndim(), 1);
      assert_eq!(b.shape.ndim(), 1);
      assert_eq!(b.item_shape.ndim(), 1);
      let rows: usize = b.item_shape.slice()[0];
      let cols: usize = b.shape.slice()[0];

      let pattern: Pattern<Language> = format!(
        "(systolic-array {} {}
                          ?access-1
                          (access (access-transpose ?access-2 (list 1 0)) 0)
                         )",
        rows, cols
      )
      .parse()
      .unwrap();

      pattern.apply_one(egraph, eclass, subst, _searcher_ast, _rule_name)
    }
  }

  rewrite!("systolic-array";
             "(compute dot-product
               (access-cartesian-product
                ?access-1
                ?access-2
               )
              )
             " =>
             { ApplierImpl{a: "?access-1".parse().unwrap(), b: "?access-2".parse().unwrap(),}}
             if constrain_access("?access-1".parse().unwrap(),
                                 |a| a.shape.ndim() <= 1 && a.item_shape.ndim() == 1)
             if constrain_access("?access-2".parse().unwrap(),
                                 |a| a.shape.ndim() == 1 && a.item_shape.ndim() == 1))
}

pub enum SliceConcatenateStrategy {
  /// Divides the axis by `divisor`; does not divide anything less than or
  /// equal to `limit`.
  DivideBy {
    divisor: usize,
    limit: usize,
  },
  DivideInto {
    segment_size: usize,
  },
  /// Slice into a dimension just once at the beginning, if there's at least
  /// `segment_size` remaining in the dimension.
  // TODO(@gussmith23) Test this
  SliceOnce {
    segment_size: usize,
  },
}

pub fn slice_concatenate_accesses(
  axis: usize,
  strategy: SliceConcatenateStrategy,
) -> Rewrite<Language, MyAnalysis> {
  fn access_dimension_greater_than(
    axis: usize,
    greater_than: usize,
  ) -> impl Fn(&mut EG, egg::Id, &egg::Subst) -> bool {
    move |egraph, id, _subst| match &egraph[id].data {
      MyAnalysisData::AccessPattern(a) => {
        if axis < a.shape.ndim() {
          a.shape[axis] > greater_than
        } else {
          a.item_shape[axis - a.shape.ndim()] > greater_than
        }
      }
      _ => panic!(),
    }
  }

  fn access_dimension_divisible_by(
    axis: usize,
    divisor: usize,
  ) -> impl Fn(&mut EG, egg::Id, &egg::Subst) -> bool {
    move |egraph, id, _subst| match &egraph[id].data {
      MyAnalysisData::AccessPattern(a) => a[axis] % divisor == 0,
      _ => panic!(),
    }
  }

  struct DivideByApplier {
    axis: usize,
    divisor: usize,
  }
  impl Applier<Language, MyAnalysis> for DivideByApplier {
    fn apply_one(
      &self,
      egraph: &mut EG,
      id: egg::Id,
      _subst: &Subst,
      _searcher_ast: Option<&PatternAst<Language>>,
      _rule_name: Symbol,
    ) -> std::vec::Vec<egg::Id> {
      let shape = match &egraph[id].data {
        MyAnalysisData::AccessPattern(a) => a,
        _ => panic!(),
      };
      assert!(self.axis < shape.shape.ndim() + shape.item_shape.ndim());
      let dim_value = if self.axis < shape.shape.ndim() {
        shape.shape[self.axis]
      } else {
        shape.item_shape[self.axis - shape.shape.ndim()]
      };
      assert_eq!(dim_value % self.divisor, 0);

      let axis_id = egraph.add(Language::Num(self.axis.try_into().unwrap()));

      let top_concat_id = (0..self.divisor)
        .map(|segment_index| {
          let low_bound = segment_index * (dim_value / self.divisor);
          let high_bound = low_bound + (dim_value / self.divisor);
          let low_bound_id = egraph.add(Language::Num(low_bound.try_into().unwrap()));
          let high_bound_id = egraph.add(Language::Num(high_bound.try_into().unwrap()));
          egraph.add(Language::AccessSlice([
            id,
            axis_id,
            low_bound_id,
            high_bound_id,
          ]))
        })
        .collect::<Vec<_>>()
        .iter()
        .fold(None, |prev_concat_id, this_slice_id| match prev_concat_id {
          None => Some(*this_slice_id),
          Some(prev_concat_id) => Some(egraph.add(Language::AccessConcatenate([
            prev_concat_id,
            *this_slice_id,
            axis_id,
          ]))),
        })
        .unwrap();

      egraph.union(id, top_concat_id);

      vec![top_concat_id]
    }
  }

  // TODO(@gussmith23) This could be combined with the applier above.
  // Their implementations are nearly identical.
  struct DivideIntoApplier {
    axis: usize,
    segment_size: usize,
  }
  impl Applier<Language, MyAnalysis> for DivideIntoApplier {
    fn apply_one(
      &self,
      egraph: &mut EG,
      id: egg::Id,
      _subst: &Subst,
      _searcher_ast: Option<&PatternAst<Language>>,
      _rule_name: Symbol,
    ) -> std::vec::Vec<egg::Id> {
      let shape = match &egraph[id].data {
        MyAnalysisData::AccessPattern(a) => a,
        _ => panic!(),
      };
      assert!(self.axis < shape.shape.ndim() + shape.item_shape.ndim());
      let dim_value = if self.axis < shape.shape.ndim() {
        shape.shape[self.axis]
      } else {
        shape.item_shape[self.axis - shape.shape.ndim()]
      };
      assert_eq!(dim_value % self.segment_size, 0);

      let axis_id = egraph.add(Language::Num(self.axis.try_into().unwrap()));

      let top_concat_id = (0..(dim_value / self.segment_size))
        .map(|segment_index| {
          let low_bound = segment_index * self.segment_size;
          let high_bound = low_bound + self.segment_size;
          let low_bound_id = egraph.add(Language::Num(low_bound.try_into().unwrap()));
          let high_bound_id = egraph.add(Language::Num(high_bound.try_into().unwrap()));
          egraph.add(Language::AccessSlice([
            id,
            axis_id,
            low_bound_id,
            high_bound_id,
          ]))
        })
        .collect::<Vec<_>>()
        .iter()
        .fold(None, |prev_concat_id, this_slice_id| match prev_concat_id {
          None => Some(*this_slice_id),
          Some(prev_concat_id) => Some(egraph.add(Language::AccessConcatenate([
            prev_concat_id,
            *this_slice_id,
            axis_id,
          ]))),
        })
        .unwrap();

      egraph.union(id, top_concat_id);

      vec![top_concat_id]
    }
  }

  struct SliceOnceApplier {
    axis: usize,
    segment_size: usize,
  }
  impl Applier<Language, MyAnalysis> for SliceOnceApplier {
    fn apply_one(
      &self,
      egraph: &mut EG,
      id: egg::Id,
      _subst: &Subst,
      _searcher_ast: Option<&PatternAst<Language>>,
      _rule_name: Symbol,
    ) -> std::vec::Vec<egg::Id> {
      let access = match &egraph[id].data {
        MyAnalysisData::AccessPattern(a) => a,
        _ => panic!(),
      };

      format!(
        "
             (access-concatenate
              (access-slice ?a {axis} 0 {segment_size})
              (access-slice ?a {axis} {segment_size} {dim_length})
              {axis}
             )
             ",
        segment_size = self.segment_size,
        dim_length = access[self.axis],
        axis = self.axis
      )
      .parse::<Pattern<Language>>()
      .unwrap()
      .apply_one(egraph, id, _subst, _searcher_ast, _rule_name)
    }
  }

  match strategy {
    SliceConcatenateStrategy::DivideBy { divisor, limit } => {
      rewrite!(format!("slice-concatenate-access-axis-{}-divide-by-{}-limit-{}", axis, divisor, limit);
                     "?a" => { DivideByApplier {axis: axis, divisor: divisor} }
                     // TODO(@gussmith) Wouldn't need this if we had "access" op
                     // We could have an access op that takes the access type,
                     // the access config, and then a number of arguments. I.e.
                     // access-1 would take 1, access-2 would take 2, etc. Then
                     // we wouldn't need this check.
                     // TODO(@gussmith) Need to limit what gets sliced
                     // I used to do this with the old split() rewrite. It's a
                     // little trickier now with accesses, because you have to
                     // match only on accesses to tensor literals. Not
                     // impossible, obviously. I'm just being lazy right now.
                     if is_access()
                     if access_has_axis(axis)
                     if access_dimension_divisible_by(axis, divisor)
                     if access_dimension_greater_than(axis, limit))
    }
    SliceConcatenateStrategy::DivideInto { segment_size } => {
      rewrite!(format!("slice-concatenate-access-axis-{}-divide-into-{}", axis, segment_size);
                     "?a" => { DivideIntoApplier {axis: axis, segment_size:segment_size} }
                     if is_access()
                     if access_has_axis(axis)
                     if access_dimension_divisible_by(axis, segment_size))
    }
    SliceConcatenateStrategy::SliceOnce { segment_size } => {
      rewrite!(format!("slice-concatenate-access-axis-{}-slice-once-{}", axis, segment_size);
                     "?a" => { SliceOnceApplier {axis, segment_size} }
                     if is_access()
                     if access_has_axis(axis)
                     // Only slice if there's  at least `segment_size` to slice off.
                     if constrain_access("?a".parse().unwrap(), move |access| access[axis] > segment_size))
    }
  }
}

pub fn bubble_access_concatenate_through_access_cartesian_product_not_item_axis_left(
) -> Rewrite<Language, MyAnalysis> {
  rewrite!("bubble-access-concatenate-through-access-cartesian-product-not-item-axis-left";
             "(access-cartesian-product (access-concatenate ?t1 ?t2 ?axis) ?right)" =>
             "(access-concatenate
               (access-cartesian-product ?t1 ?right)
               (access-cartesian-product ?t2 ?right)
               ?axis
              )"
             if not_item_axis("?axis".parse().unwrap(), "?t1".parse().unwrap()))
}

pub fn bubble_access_concatenate_through_access_cartesian_product_not_item_axis_right(
) -> Rewrite<Language, MyAnalysis> {
  struct ApplierImpl {
    axis: Var,
    left: Var,
  }
  impl Applier<Language, MyAnalysis> for ApplierImpl {
    fn apply_one(
      &self,
      egraph: &mut EG,
      eclass: Id,
      subst: &Subst,
      _searcher_ast: Option<&PatternAst<Language>>,
      _rule_name: Symbol,
    ) -> Vec<Id> {
      let left = match &egraph[subst[self.left]].data {
        MyAnalysisData::AccessPattern(a) => a,
        _ => panic!(),
      };
      let axis = MyAnalysis::get_usize(subst[self.axis], egraph);
      format!(
        "(access-concatenate
                   (access-cartesian-product ?left ?t1)
                   (access-cartesian-product ?left ?t2)
                   {}
                  )",
        axis + left.shape.ndim()
      )
      .parse::<Pattern<Language>>()
      .unwrap()
      .apply_one(egraph, eclass, subst, _searcher_ast, _rule_name)
    }
  }
  rewrite!("bubble-access-concatenate-through-access-cartesian-product-not-item-axis-right";
                 "(access-cartesian-product ?left (access-concatenate ?t1 ?t2 ?axis))" =>
             { ApplierImpl {
                 axis: "?axis".parse().unwrap(),
                 left: "?left".parse().unwrap(),
             } }
                 if not_item_axis("?axis".parse().unwrap(), "?t1".parse().unwrap()))
}

pub fn bubble_access_concatenate_through_access_cartesian_product_same_item_axis(
) -> Rewrite<Language, MyAnalysis> {
  struct ApplierImpl {
    axis0: Var,
    access1: Var,
  }
  impl Applier<Language, MyAnalysis> for ApplierImpl {
    fn apply_one(
      &self,
      egraph: &mut EG,
      matched_id: Id,
      subst: &Subst,
      _searcher_ast: Option<&PatternAst<Language>>,
      _rule_name: Symbol,
    ) -> Vec<Id> {
      let a1 = match &egraph[subst[self.access1]].data {
        MyAnalysisData::AccessPattern(a) => a,
        _ => panic!(),
      };
      let axis0 = MyAnalysis::get_usize(subst[self.axis0], egraph);

      let new_axis = axis0 + a1.shape.ndim() + 1;

      format!(
        "(access-concatenate
                    (access-cartesian-product ?t1 ?t3)
                    (access-cartesian-product ?t2 ?t4)
                    {})",
        new_axis
      )
      .parse::<Pattern<Language>>()
      .unwrap()
      .apply_one(egraph, matched_id, subst, _searcher_ast, _rule_name)
    }
  }
  rewrite!("bubble-access-concatenate-through-access-cartesian-product-same-axis";
           "(access-cartesian-product (access-concatenate ?t1 ?t2 ?axis0) (access-concatenate ?t3 ?t4 ?axis1))" =>
           { ApplierImpl {
               axis0: "?axis0".parse().unwrap(),
               access1: "?t3".parse().unwrap()
           }}
           if same_item_axis("?axis0".parse().unwrap(), "?t1".parse().unwrap(), "?axis1".parse().unwrap(), "?t3".parse().unwrap())
  )
}

/// When bubbling up through (compute dot-product ...), what you do depends on
/// whether you're concatenating along an item axis or not. If you are not, it's
/// easy: you just bubble it straight through. If you are, then you are
/// concatenating along an axis that's getting reduced in the reduction sum. So
/// we need to explicitly insert another reduction.
pub fn bubble_access_concatenate_through_compute_dot_product_not_item_axis(
) -> Rewrite<Language, MyAnalysis> {
  rewrite!("bubble-access-concatenate-through-compute-dot-product-not-item-axis";
             "(compute dot-product (access-concatenate ?a0 ?a1 ?axis))" =>
             "(access-concatenate
               (compute dot-product ?a0)
               (compute dot-product ?a1)
               ?axis
              )"
             if not_item_axis("?axis".parse().unwrap(), "?a0".parse().unwrap()))
}

pub fn bubble_access_concatenate_through_compute_dot_product_item_axis(
) -> Rewrite<Language, MyAnalysis> {
  rewrite!("bubble-access-concatenate-through-compute-dot-product-item-axis";
             "(compute dot-product (access-concatenate ?a0 ?a1 ?axis))" =>
             "(compute reduce-sum
               (access-pair
                (compute dot-product ?a0)
                (compute dot-product ?a1)
               )
              )"
             if item_axis("?axis".parse().unwrap(), "?a0".parse().unwrap()))
}

pub fn collapse_nested_transposes() -> Rewrite<Language, MyAnalysis> {
  struct ApplierImpl {
    inner_list: Var,
    outer_list: Var,
  }
  impl Applier<Language, MyAnalysis> for ApplierImpl {
    fn apply_one(
      &self,
      egraph: &mut EG,
      matched_id: Id,
      subst: &Subst,
      _searcher_ast: Option<&PatternAst<Language>>,
      _rule_name: Symbol,
    ) -> Vec<Id> {
      let inner_list = match &egraph[subst[self.inner_list]].data {
        MyAnalysisData::List(l) => l,
        _ => panic!(),
      };
      let outer_list = match &egraph[subst[self.outer_list]].data {
        MyAnalysisData::List(l) => l,
        _ => panic!(),
      };

      assert_eq!(inner_list.len(), outer_list.len());

      let new_list = outer_list
        .iter()
        .map(|outer_index| inner_list[*outer_index])
        .collect::<Vec<_>>();

      format!(
        "(access-transpose ?a (list {}))",
        itertools::join(new_list.iter().map(|v| v.to_string()), " ")
      )
      .parse::<Pattern<Language>>()
      .unwrap()
      .apply_one(egraph, matched_id, subst, _searcher_ast, _rule_name)
    }
  }
  rewrite!("collapse-nested-transposes";
           "(access-transpose (access-transpose ?a ?inner-list) ?outer-list)" =>
           { ApplierImpl {
               inner_list: "?inner-list".parse().unwrap(),
               outer_list: "?outer-list".parse().unwrap(),
           } }
  )
}

pub fn remove_trivial_transpose() -> Rewrite<Language, MyAnalysis> {
  rewrite!("remove-trivial-transpose";
           "(access-transpose ?a ?list)" => "?a"
           if list_is_0_through_len("?list".parse().unwrap())
  )
}

pub fn collapse_nested_accesses() -> Rewrite<Language, MyAnalysis> {
  rewrite!("collapse-nested-accesses";
             "(access (access ?a ?unused) ?new)" => "(access ?a ?new)")
}

#[derive(Copy, Clone)]
pub enum PadLocation {
  End,
}
impl std::fmt::Display for PadLocation {
  fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
    write!(
      f,
      "{}",
      match self {
        PadLocation::End => "end",
      }
    )
  }
}
pub enum PadSliceStrategy {
  PadToClosestMultipleOf {
    multiple_of: usize,
    pad_location: PadLocation,
    pad_type: PadType,
  },
  PadToMultiplesOf {
    multiples_of: usize,
    limit: usize,
    pad_location: PadLocation,
    pad_type: PadType,
  },
}

pub fn pad_slice_accesses(
  axis: usize,
  strategy: PadSliceStrategy,
) -> Rewrite<Language, MyAnalysis> {
  struct PadToClosestMultipleOfApplier {
    axis: usize,
    multiple_of: usize,
    pad_location: PadLocation,
    pad_type: PadType,
  }
  impl Applier<Language, MyAnalysis> for PadToClosestMultipleOfApplier {
    fn apply_one(
      &self,
      egraph: &mut EG,
      id: egg::Id,
      _subst: &Subst,
      _searcher_ast: Option<&PatternAst<Language>>,
      _rule_name: Symbol,
    ) -> std::vec::Vec<egg::Id> {
      let access = match &egraph[id].data {
        MyAnalysisData::AccessPattern(a) => a,
        _ => panic!(),
      };

      let dim_val = access[self.axis];
      let pad_to = closest_multiple(self.multiple_of, access[self.axis]);

      let pad_before = match self.pad_location {
        PadLocation::End => 0,
      };
      let pad_after = match self.pad_location {
        PadLocation::End => pad_to - dim_val,
      };
      assert!(
        (pad_before > 0 && pad_before < self.multiple_of)
          || (pad_after > 0 && pad_after < self.multiple_of)
      );
      let low = match self.pad_location {
        PadLocation::End => 0,
      };
      let high = match self.pad_location {
        PadLocation::End => dim_val,
      };

      format!(
        "(access-slice
                  (access-pad
                   ?a
                   {} {} {} {}
                  )
                  {} {} {}
                 )",
        self.pad_type, self.axis, pad_before, pad_after, self.axis, low, high
      )
      .parse::<Pattern<Language>>()
      .unwrap()
      .apply_one(egraph, id, _subst, _searcher_ast, _rule_name)
    }
  }
  struct PadToMultiplesOfApplier {
    axis: usize,
    limit: usize,
    multiples_of: usize,
    pad_location: PadLocation,
    pad_type: PadType,
  }
  impl Applier<Language, MyAnalysis> for PadToMultiplesOfApplier {
    fn apply_one(
      &self,
      egraph: &mut EG,
      eclass: egg::Id,
      _subst: &Subst,
      _searcher_ast: Option<&PatternAst<Language>>,
      _rule_name: Symbol,
    ) -> std::vec::Vec<egg::Id> {
      let access = match &egraph[eclass].data {
        MyAnalysisData::AccessPattern(a) => a,
        _ => panic!(),
      };

      let dim_val = access[self.axis];
      let mut ids = Vec::new();
      let mut pad_to = closest_greater_multiple(self.multiples_of, access[self.axis]);

      while pad_to <= self.limit {
        let pad_before = match self.pad_location {
          PadLocation::End => 0,
        };
        let pad_after = match self.pad_location {
          PadLocation::End => pad_to - dim_val,
        };
        let low = match self.pad_location {
          PadLocation::End => 0,
        };
        let high = match self.pad_location {
          PadLocation::End => dim_val,
        };

        let pad_before_id = egraph.add(Language::Num(pad_before));
        let pad_after_id = egraph.add(Language::Num(pad_after.try_into().unwrap()));
        let low_id = egraph.add(Language::Num(low));
        let high_id = egraph.add(Language::Num(high.try_into().unwrap()));
        let axis_id = egraph.add(Language::Num(self.axis.try_into().unwrap()));
        let pad_type_id = egraph.add(Language::PadType(self.pad_type));

        let access_pad_id = egraph.add(Language::AccessPad([
          eclass,
          pad_type_id,
          axis_id,
          pad_before_id,
          pad_after_id,
        ]));
        let access_slice_id = egraph.add(Language::AccessSlice([
          access_pad_id,
          axis_id,
          low_id,
          high_id,
        ]));

        ids.push(access_slice_id);

        pad_to += self.multiples_of;
      }

      for id in &ids {
        egraph.union(eclass, *id);
      }
      ids
    }
  }

  /// Given closest_to and multiple_of, returns n such that n >= closest_to,
  /// n % multiple_of == 0, and n-closest_to < multiple_of.
  ///
  /// for closest_to in 0..100 {
  ///   for multiple_of in 0..100 {
  ///     let closest_multiple = closest_multiple(multiple_of, closest_to);
  ///     assert!(closest_multiple >= closest_to);
  ///     assert_eq!(closest_multiple % multiple_of, 0);
  ///     assert!(closest_multiple - closest_to < multiple_of);
  ///   }
  /// }
  ///
  /// TODO(@gussmith23) Test this
  fn closest_multiple(multiple_of: usize, closest_to: usize) -> usize {
    closest_to + ((multiple_of - (closest_to % multiple_of)) % multiple_of)
  }
  fn closest_greater_multiple(multiple_of: usize, closest_to: usize) -> usize {
    let multiple = closest_multiple(multiple_of, closest_to);
    if multiple == closest_to {
      multiple + multiple_of
    } else {
      multiple
    }
  }

  match strategy {
    PadSliceStrategy::PadToClosestMultipleOf {
      multiple_of,
      pad_location,
      pad_type,
    } => rewrite!(
        format!("pad-slice-accesses-axis-{}-pad-to-nearest-multiple-of-{}-location-{}",
                axis, multiple_of, pad_location);
        "?a" =>
        {
            PadToClosestMultipleOfApplier{
                axis,
                multiple_of,
                pad_location,
                pad_type
            }
        }
        if is_access()
        if access_has_axis(axis)
        // Don't run if it's already divisible.
        if constrain_access("?a".parse().unwrap(), move |access| access[axis] % multiple_of != 0)
    ),
    PadSliceStrategy::PadToMultiplesOf {
      multiples_of,
      limit,
      pad_location,
      pad_type,
    } => rewrite!(
        format!("pad-slice-accesses-axis-{}-pad-to-nearest-multiple-of-{}-limit-{}-location-{}",
                        axis, multiples_of, limit, pad_location);
                        "?a" =>
        { PadToMultiplesOfApplier{
            limit,
            axis,
            multiples_of,
            pad_location,
            pad_type

        } }
                        if  is_access()
                        if access_has_axis(axis)
                        if constrain_access("?a".parse().unwrap(), move |a| {
                                closest_greater_multiple(a[axis], multiples_of) <= limit
                        })

    ),
  }
}

pub fn bubble_access_slice_through_access_pad_inequal_axes() -> Rewrite<Language, MyAnalysis> {
  rewrite! {"bubble-access-slice-through-access-pad-inequal-axes";
      "(access-pad
               (access-slice ?a ?slice-axis ?low ?high)
               ?padding ?pad-axis ?pad-before ?pad-after
              )" =>
      "(access-slice
               (access-pad ?a ?padding ?pad-axis ?pad-before ?pad-after)
               ?slice-axis ?low ?high
              )"
  if constrain_vars(vec!["?slice-axis".parse().unwrap(), "?pad-axis".parse().unwrap()], |data| {
      assert_eq!(data.len(), 2);
      let slice_axis = match &data[0] {
          MyAnalysisData::Num(l) => *l,
          _ =>panic!(),
      };
      let pad_axis = match &data[1] {
          MyAnalysisData::Num(l) => *l,
          _ =>panic!(),
      };
      slice_axis != pad_axis
  })}
}

pub fn bubble_access_slice_through_access_cartesian_product_not_item_axis_left(
) -> Rewrite<Language, MyAnalysis> {
  rewrite!("bubble-access-slice-through-access-cartesian-product-not-item-axis-left";
             "(access-cartesian-product (access-slice ?a ?axis ?low ?high) ?right)" =>
             "(access-slice
               (access-cartesian-product ?a ?right)
               ?axis
               ?low
               ?high
              )"
             if not_item_axis("?axis".parse().unwrap(), "?a".parse().unwrap()))
}

pub fn bubble_access_slice_through_access_cartesian_product_not_item_axis_right(
) -> Rewrite<Language, MyAnalysis> {
  struct ApplierImpl {
    axis: Var,
    left: Var,
  }
  impl Applier<Language, MyAnalysis> for ApplierImpl {
    fn apply_one(
      &self,
      egraph: &mut EG,
      eclass: Id,
      subst: &Subst,
      _searcher_ast: Option<&PatternAst<Language>>,
      _rule_name: Symbol,
    ) -> Vec<Id> {
      let left = match &egraph[subst[self.left]].data {
        MyAnalysisData::AccessPattern(a) => a,
        _ => panic!(),
      };
      let axis = MyAnalysis::get_usize(subst[self.axis], egraph);
      format!(
        "(access-slice
                  (access-cartesian-product ?left ?a)
                  {}
                  ?low
                  ?high
                 )",
        axis + left.shape.ndim()
      )
      .parse::<Pattern<Language>>()
      .unwrap()
      .apply_one(egraph, eclass, subst, _searcher_ast, _rule_name)
    }
  }
  rewrite!("bubble-access-slice-through-access-cartesian-product-not-item-axis-right";
                 "(access-cartesian-product ?left (access-slice ?a ?axis ?low ?high))" =>
             { ApplierImpl {
                 axis: "?axis".parse().unwrap(),
                 left: "?left".parse().unwrap(),
             } }
                 if not_item_axis("?axis".parse().unwrap(), "?a".parse().unwrap()))
}

pub fn bubble_access_slice_through_access_cartesian_product_same_item_axis(
) -> Rewrite<Language, MyAnalysis> {
  struct ApplierImpl {
    axis0: Var,
    access1: Var,
  }
  impl Applier<Language, MyAnalysis> for ApplierImpl {
    fn apply_one(
      &self,
      egraph: &mut EG,
      matched_id: Id,
      subst: &Subst,
      _searcher_ast: Option<&PatternAst<Language>>,
      _rule_name: Symbol,
    ) -> Vec<Id> {
      let a1 = match &egraph[subst[self.access1]].data {
        MyAnalysisData::AccessPattern(a) => a,
        _ => panic!(),
      };
      let axis0 = MyAnalysis::get_usize(subst[self.axis0], egraph);

      let new_axis = axis0 + a1.shape.ndim() + 1;

      format!(
        "(access-slice
                    (access-cartesian-product ?a0 ?a1)
                    {} ?low ?high)",
        new_axis
      )
      .parse::<Pattern<Language>>()
      .unwrap()
      .apply_one(egraph, matched_id, subst, _searcher_ast, _rule_name)
    }
  }
  rewrite! {"bubble-access-slice-through-access-cartesian-product-same-item-axis";
  "(access-cartesian-product
               (access-slice ?a0 ?axis0 ?low ?high)
               (access-slice ?a1 ?axis1 ?low ?high)
              )" =>
  { ApplierImpl {
      axis0: "?axis0".parse().unwrap(),
      access1: "?a1".parse().unwrap()
  }}
            if same_item_axis("?axis0".parse().unwrap(), "?a0".parse().unwrap(), "?axis1".parse().unwrap(), "?a1".parse().unwrap())
  if constrain_vars(vec!["?a0".parse().unwrap(), "?a1".parse().unwrap(), "?axis0".parse().unwrap(), "?axis1".parse().unwrap()], |data| {
      let a0 = match &data[0] {
          MyAnalysisData::AccessPattern(a) =>a,
          _ => panic!(),
      };
      let a1 = match &data[1] {
          MyAnalysisData::AccessPattern(a) =>a,
          _ => panic!(),
      };
      let axis0 = match &data[2] {
          MyAnalysisData::Num(l) => *l,
          _ => panic!(),
      };
      let axis1 = match &data[3] {
          MyAnalysisData::Num(l) => *l,
          _ => panic!(),
      };

      // The unsliced dimensions must be cartesian-product-compatible (i.e. equal)
      a0[axis0.try_into().unwrap()] == a1[axis1.try_into().unwrap()]
  })}
}

/// If we're not slicing in an axis that's being computed over, then removing
/// the slice has no potential to effect the computation. It will just result in
/// a larger computation, with some of the data being sliced away.
pub fn bubble_access_slice_through_compute_dot_product_not_item_axis(
) -> Rewrite<Language, MyAnalysis> {
  rewrite!("bubble-access-slice-through-compute-dot-product-not-item-axis";
             "(compute dot-product (access-slice ?a ?axis ?low ?high))" =>
             "(access-slice
               (compute dot-product ?a)
               ?axis ?low ?high
              )"
             if not_item_axis("?axis".parse().unwrap(), "?a".parse().unwrap()))
}

/// If we're slicing in an item axis that isn't the tuple axis (i.e. the first
/// item axis), then computing before slicing has the potential to affect the
/// computation, as it is adding data. So we need to be able to prove that this
/// region will not affect the computation.
pub fn bubble_access_slice_through_compute_dot_product_item_axis_not_tuple_axis(
) -> Rewrite<Language, MyAnalysis> {
  rewrite!("bubble-access-slice-through-compute-dot-product-item-axis";
           "(compute dot-product (access-slice ?a ?axis ?low ?high))" =>
           "(compute dot-product ?a)"
           if item_axis("?axis".parse().unwrap(), "?a".parse().unwrap())
           // This checks that everything outside of the sliced region in
           // this axis is zero.
           if constrain_vars(vec!["?a".parse().unwrap(), "?axis".parse().unwrap(), "?low".parse().unwrap(), "?high".parse().unwrap()],
                             |data| {
                                 let a = match &data[0] {
                                     MyAnalysisData::AccessPattern(a) =>a,
                                     _ => panic!(),
                                 };
                                 let axis = match &data[1] {
                                     MyAnalysisData::Num(l) => *l,
                                     _ => panic!(),
                                 };
                                 let low = match &data[2] {
                                     MyAnalysisData::Num(l) => *l,
                                     _ => panic!(),
                                 };
                                 let high = match &data[3] {
                                     MyAnalysisData::Num(l) => *l,
                                     _ => panic!(),
                                 };

                                 a.zero_regions.get(&axis.try_into().unwrap()).map_or(false,
                                                                  |range_set|{
                                                                      range_set.covered((0, low.try_into().unwrap()))
                                                                          &&
                                                                          range_set.covered((high.try_into().unwrap(), a[axis.try_into().unwrap()]))
                                                                  })
                             })

  )
}
