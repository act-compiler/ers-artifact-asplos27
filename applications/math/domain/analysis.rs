use egg::{merge_option, Analysis, DidMerge, Id, Language, PatternAst};
use ordered_float::NotNan;

use super::language::{Constant, Math};
use super::utils::EGraph;

#[derive(Default, Clone)]
pub struct ConstantFold;
impl Analysis<Math> for ConstantFold {
  type Data = Option<(Constant, PatternAst<Math>)>;

  fn make(egraph: &EGraph, enode: &Math) -> Self::Data {
    let x = |i: &Id| egraph[*i].data.as_ref().map(|d| d.0);
    Some(match enode {
      Math::Constant(c) => (*c, format!("{}", c).parse().unwrap()),
      Math::Add([a, b]) => (
        x(a)? + x(b)?,
        format!("(+ {} {})", x(a)?, x(b)?).parse().unwrap(),
      ),
      Math::Sub([a, b]) => (
        x(a)? - x(b)?,
        format!("(- {} {})", x(a)?, x(b)?).parse().unwrap(),
      ),
      Math::Mul([a, b]) => (
        x(a)? * x(b)?,
        format!("(* {} {})", x(a)?, x(b)?).parse().unwrap(),
      ),
      Math::Div([a, b]) if x(b) != Some(NotNan::new(0.0).unwrap()) => (
        x(a)? / x(b)?,
        format!("(/ {} {})", x(a)?, x(b)?).parse().unwrap(),
      ),
      _ => return None,
    })
  }

  fn merge(&mut self, to: &mut Self::Data, from: Self::Data) -> DidMerge {
    merge_option(to, from, |a, b| {
      assert_eq!(a.0, b.0, "Merged non-equal constants");
      DidMerge(false, false)
    })
  }

  fn modify(egraph: &mut EGraph, id: Id) {
    let data = egraph[id].data.clone();
    if let Some((c, pat)) = data {
      if egraph.are_explanations_enabled() {
        egraph.union_instantiations(
          &pat,
          &format!("{}", c).parse().unwrap(),
          &Default::default(),
          "constant_fold".to_string(),
        );
      } else {
        let added = egraph.add(Math::Constant(c));
        egraph.union(id, added);
      }
      // to not prune, comment this out
      egraph[id].nodes.retain(|n| n.is_leaf());

      #[cfg(debug_assertions)]
      egraph[id].assert_unique_leaves();
    }
  }
}
