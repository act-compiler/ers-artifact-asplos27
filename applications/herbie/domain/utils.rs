use egg::*;

use super::analysis::ConstantFold;
use super::cost::AltCost;
use super::language::{Math, RecExpr};

pub type EGraph = egg::EGraph<Math, ConstantFold>;
pub type Rewrite = egg::Rewrite<Math, ConstantFold>;
pub type Runner = egg::Runner<Math, ConstantFold, IterData>;
pub type Iteration = egg::Iteration<IterData>;

pub struct IterData {
  pub extracted: Vec<(Id, Extracted)>,
}

pub struct Extracted {
  pub best: RecExpr,
  pub cost: f64,
}

impl IterationData<Math, ConstantFold> for IterData {
  fn make(runner: &Runner) -> Self {
    let extractor = Extractor::new(&runner.egraph, AltCost::new(&runner.egraph));
    let extracted = runner
      .roots
      .iter()
      .map(|&root| {
        let (cost, best) = extractor.find_best(root);
        let ext = Extracted { cost, best };
        (root, ext)
      })
      .collect();
    Self { extracted }
  }
}
