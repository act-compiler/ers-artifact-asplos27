use egg::{Id, Language};

use super::language::Cad;
use super::utils::Cost;

pub struct CostFn;
impl egg::CostFunction<Cad> for CostFn {
  type Cost = Cost;

  fn cost<C>(&mut self, enode: &Cad, mut costs: C) -> Self::Cost
  where
    C: FnMut(Id) -> Self::Cost,
  {
    use Cad::*;
    const BIG: f64 = 100_000_000.0;
    const SMALL: f64 = 0.001;

    let cost = match enode {
      Num(n) => {
        let s = format!("{}", n);
        1.0 + (0.000001 * s.len() as Cost)
      }
      Bool(_) | ListVar(_) => SMALL,
      Add(_args) | Sub(_args) | Mul(_args) | Div(_args) => SMALL,

      BlackBox(..) => 1.0,
      Cube(_) | Empty | Nil | Sphere(_) | Cylinder(_) | Hull(_) => 1.0,

      Trans | TransPolar | Scale | Rotate => 1.0,

      Union | Diff | Inter => 1.0,

      Repeat(_) => 0.99,
      MapI(_) => 1.0,
      Fold(_) => 1.0,
      Map2(_) => 1.0,
      Affine(_) => 1.0,
      Binop(_) => 1.0,

      Concat(_) => 1.0,
      Cons(_) => 1.0,
      List(_) => 1.0,
      Vec3(_) => 1.0,

      Unpolar(_) => BIG,
      Sort(_) | Unsort(_) | Part(_) | Unpart(_) => BIG,
      Partitioning(_) => BIG,
      Permutation(_) => BIG,
    };

    enode.fold(cost, |sum, i| sum + costs(i))
  }
}
