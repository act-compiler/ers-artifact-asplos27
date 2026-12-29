/*!

  Simple cost functions that extracts LUTs with at most `k` fan-in.

*/
use super::language::LutLang;
use egg::{CostFunction, Id, Language};

/// A cost function that extracts LUTs with at most `k` fan-in.
/// Gates have cost [u64::MAX] to prevent their extraction.
/// Registers have cost one.
pub struct KLUTCostFn {
  k: usize,
  reg_cost: u64,
}

impl KLUTCostFn {
  /// The default cost of a register
  pub const DEF_REG_COST: u64 = 1;

  /// Returns a new cost function with the given `k` value.
  /// Registers have a default weight of [Self::DEF_REG_COST].
  pub fn new(k: usize) -> Self {
    if k < 1 || k > LutLang::MAX_LUT_SIZE {
      panic!("k must be between 1 and {}", LutLang::MAX_LUT_SIZE);
    }
    Self {
      k,
      reg_cost: Self::DEF_REG_COST,
    }
  }

  /// Updates the cost of registers to `weight`
  pub fn with_reg_weight(self, weight: u64) -> Self {
    Self {
      reg_cost: weight,
      ..self
    }
  }
}

impl CostFunction<LutLang> for KLUTCostFn {
  type Cost = f64;
  fn cost<C>(&mut self, enode: &LutLang, mut costs: C) -> Self::Cost
  where
    C: FnMut(Id) -> Self::Cost,
  {
    let op_cost = match enode {
      LutLang::Lut(l) => {
        if l.len() <= self.k + 1 {
          1.0
        } else {
          2.0 * l.len() as f64 * l.len() as f64
        }
      }
      LutLang::Program(_) => 0.0,
      LutLang::Bus(_) => 0.0,
      LutLang::Fdre(_) | LutLang::Fdse(_) | LutLang::Fdpe(_) | LutLang::Fdce(_) => {
        self.reg_cost as f64
      }
      LutLang::Cycle(_) => 0.0,
      LutLang::Arg(_) => 0.0,
      LutLang::Const(_) => 0.0,
      LutLang::Var(_) => 1.0,
      LutLang::DC => 0.0,
      _ => u64::MAX as f64,
    };
    enode.fold(op_cost, |sum, id| sum + costs(id))
  }
}
