use egg::{CostFunction, Id, Language as LanguageTrait};

use super::language::Language;

/// This cost function applies the bare minimum amount of logic to produce a
/// valid hardware/software program. Most importantly, it blocks Compute nodes
/// from being extracted, as these nodes should be replaced by hardware atoms
/// (or, perhaps in the future, kernel calls). It also filters out old Glenside
/// constructs.
pub struct SimpleCostFunction {
  /// Whether to prioritize systolic-array or systolic-array-with-blocking
  // TODO(@gussmith23) This needs to be tested
  pub prefer_systolic_arrays_with_blocking: bool,
}
impl Default for SimpleCostFunction {
  fn default() -> Self {
    SimpleCostFunction {
      prefer_systolic_arrays_with_blocking: false,
    }
  }
}
impl CostFunction<Language> for SimpleCostFunction {
  type Cost = f64;

  fn cost<C>(&mut self, enode: &Language, mut costs: C) -> Self::Cost
  where
    C: FnMut(Id) -> Self::Cost,
  {
    use crate::language::Language::*;
    let base_cost = match enode {
      Language::RelayOperator(_) => todo!(),
      // The one arm the 22 rules reach (flatten_unflatten_any_access builds it);
      // scored as MonolithicCostFunction scores it.
      Language::GetAccessShape(_) => 1.0,
      Language::RelayOperatorCall(_) => todo!(),
      Language::RelayActivationLayout(_) => todo!(),
      Language::RelayKernelLayout(_) => todo!(),
      Language::DataType(_) => todo!(),
      Language::SystolicArrayConv2dNchwOihwWithBlocking(_) => todo!(),
      Language::SystolicArrayConv2dNhwcHwioWithBlocking(_) => todo!(),
      Language::SystolicArrayConv2dIm2colNchwOihwWithBlocking(_) => todo!(),
      Language::SystolicArrayConv2dIm2colNhwcHwioWithBlocking(_) => todo!(),
      Language::ConstructTuple(_) => todo!(),
      Language::TupleGetItem(_) => todo!(),

      // Cannot extract compute: compute must be lowered to an atom.
      Compute(_) => 1000000000.0, // From MonolithicCostFunction.
      AcceleratorFunc(_) => 1.0,
      AcceleratorCall(_) => 1.0,
      ConstantTensor(_) => 1.0,
      // Extracting hardware atoms is encouraged
      SystolicArray(_) => {
        if !self.prefer_systolic_arrays_with_blocking {
          1.0
        } else {
          1000000000.0 // From MonolithicCostFunction.
        }
      }
      SystolicArrayWithBlocking(_) => {
        if self.prefer_systolic_arrays_with_blocking {
          1.0
        } else {
          1000000000.0 // From MonolithicCostFunction.
        }
      }
      // Extracting various access patterns is essential.
      AccessWindows(_)
      | Access(_)
      | AccessLiteral(_)
      | AccessTranspose(_)
      | AccessCartesianProduct(_)
      | AccessReshape(_)
      | AccessFlatten(_)
      | AccessSlice(_)
      | AccessConcatenate(_)
      | AccessPair(_)
      | AccessShiftRight(_)
      | AccessTensor(_)
      | AccessSqueeze(_)
      | AccessPad(_)
      | AccessInsertAxis(_)
      | AccessBroadcast(_) => 1.0,
      // Other glenside constructs that are necessary.
      Shape(_) | ShapeOf(_) | SliceShape(_) | ShapeInsertAxis(_) | ShapeRemoveAxis(_) | List(_)
      | AccessShape(_) | Num(_) | PadType(_) | ComputeType(_) | Symbol(_) | Literal(_)
      | NotNanFloat64(_) => 1.0,
    };

    enode.fold(base_cost, |sum, id| sum + costs(id))
  }
}
