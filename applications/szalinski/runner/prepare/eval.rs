use egg::{Id, Language, RecExpr};

use crate::domain::Cad;

pub fn remove_empty(expr: &RecExpr<Cad>, p: Id, out: &mut RecExpr<Cad>) -> Option<Id> {
  let e = expr[p].clone();
  // let child = |i: usize| &expr[e.children()[i]];
  // let recurse = |i: usize| remove_empty(expr, e.children()[i], out);
  use Cad::*;
  let res = match e {
    Empty => None,
    BlackBox(ref b, args) => {
      let args: Vec<_> = args
        .iter()
        .map(|c| remove_empty(expr, *c, out).unwrap_or_else(|| out.add(Cad::Empty)))
        .collect();
      Some(out.add(BlackBox(b.clone(), args)))
    }
    Hull(args) => {
      let args = args.map(|c| remove_empty(expr, c, out).unwrap_or_else(|| out.add(Cad::Empty)));
      Some(out.add(Cad::Hull(args)))
    }
    List(args) => {
      let args: Vec<_> = args
        .iter()
        .map(|c| remove_empty(expr, *c, out).unwrap_or_else(|| out.add(Cad::Empty)))
        .collect();
      Some(out.add(List(args)))
    }
    Cube(args) => {
      let args = args.map(|c| remove_empty(expr, c, out).unwrap_or_else(|| out.add(Cad::Empty)));
      let v = get_vec3_nums(out, args[0]);
      if v.0 == 0.0 || v.1 == 0.0 || v.2 == 0.0 {
        None
      } else {
        Some(out.add(Cube(args)))
      }
    }
    Sphere(args) => {
      let args = args.map(|c| remove_empty(expr, c, out).unwrap_or_else(|| out.add(Cad::Empty)));
      let r = get_num(out, args[0]);
      if r == 0.0 {
        None
      } else {
        Some(out.add(Sphere(args)))
      }
    }
    Cylinder(args) => {
      let args = args.map(|c| remove_empty(expr, c, out).unwrap_or_else(|| out.add(Cad::Empty)));
      let (h, r1, r2) = get_vec3_nums(out, args[0]);
      if h == 0.0 || (r1, r2) == (0.0, 0.0) {
        None
      } else {
        Some(out.add(Cylinder(args)))
      }
    }
    Affine(args) => {
      let args = args.map(|c| remove_empty(expr, c, out).unwrap_or_else(|| out.add(Cad::Empty)));
      Some(out.add(Affine(args)))
      // TODO check scale
    }
    Binop(args) => {
      let args = args.map(|c| remove_empty(expr, c, out));
      let bop_id = args[0].expect("op should be valid");
      let bop = out[bop_id].clone();
      let a = args[1];
      let b = args[2];
      match bop {
        Union => {
          if a.is_none() || b.is_none() {
            a.or(b)
          } else {
            Some(out.add(Binop([bop_id, a.unwrap(), b.unwrap()])))
          }
        }
        Inter => {
          if a.is_none() || b.is_none() {
            None
          } else {
            Some(out.add(Binop([bop_id, a.unwrap(), b.unwrap()])))
          }
        }
        Diff => {
          if a.is_none() {
            b
          } else if b.is_none() {
            a
          } else {
            Some(out.add(Binop([bop_id, a.unwrap(), b.unwrap()])))
          }
        }
        _ => panic!("unexpected binop: {:?}", bop),
      }
    }
    Fold(args) => {
      let bop = expr[args[0]].clone();
      let list = expr[args[1]].clone();
      assert!(matches!(list, List(_)));
      let listargs = list.children().iter().map(|e| remove_empty(expr, *e, out));
      match bop {
        Union => {
          let non_empty: Vec<Id> = listargs.filter_map(|e| e).collect();
          if non_empty.is_empty() {
            None
          } else {
            let listexpr = List(non_empty);
            let union_expr = out.add(Union);
            let listexpr = out.add(listexpr);
            Some(out.add(Fold([union_expr, listexpr])))
          }
        }
        Inter => {
          let args: Option<Vec<Id>> = listargs.collect();
          let listexpr = List(args?);
          let inter = out.add(Inter);
          let listexpr = out.add(listexpr);
          Some(out.add(Fold([inter, listexpr])))
        }
        Diff => {
          let mut listargs = listargs;
          // if first is empty, then we are empty
          let first = listargs.next().unwrap()?;

          let non_empty: Vec<Id> = listargs.filter_map(|e| e).collect();
          if non_empty.is_empty() {
            Some(first)
          } else {
            let mut args = vec![first];
            args.extend(non_empty);
            let listexpr = List(args);
            let diff = out.add(Diff);
            let listexpr = out.add(listexpr.into());
            Some(out.add(Fold([diff, listexpr])))
          }
        }
        _ => panic!("unexpected binop: {:?}", bop),
      }
    }
    _ => {
      let e = e.map_children(|id| remove_empty(expr, id, out).unwrap_or_else(|| out.add(Empty)));
      Some(out.add(e))
      // todo!()

      // panic!("unexpected cad: {} {}", e, expr.pretty(80))
    }
  };
  if res.is_none() {
    // println!("Found empty: {}", expr.pretty(80));
  }
  res
}

fn get_num(expr: &RecExpr<Cad>, p: Id) -> f64 {
  match expr[p] {
    Cad::Num(num) => num.to_f64(),
    _ => panic!("Not a num"), // is panic the right thing?
  }
}

fn get_vec3_nums(expr: &RecExpr<Cad>, p: Id) -> (f64, f64, f64) {
  match expr[p] {
    Cad::Vec3(arg) => (
      get_num(expr, arg[0]),
      get_num(expr, arg[1]),
      get_num(expr, arg[2]),
    ),
    _ => panic!("Not a vec3"), // is panic the right thing?
  }
}
