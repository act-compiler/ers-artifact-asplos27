use egg::{Analysis, CostFunction, DidMerge, Id, Language};

use super::cost::CostFn;
use super::language::{num, Cad};
use super::utils::{Cost, EGraph};

#[derive(Debug, Default, Clone)]
pub struct MetaAnalysis;
#[derive(Debug, Clone)]
pub struct Meta {
  pub list: Option<Vec<Id>>,
  pub cost: Cost,
  pub best: Cad,
}

fn eval(egraph: &EGraph, enode: &Cad) -> Option<Cad> {
  use Cad::*;
  // let a = |i: usize| enode.children()[i].clone();
  match enode {
    Add(args) => {
      assert_eq!(args.len(), 2);
      match (&egraph[args[0]].data.best, &egraph[args[1]].data.best) {
        (Num(f1), Num(f2)) => Some(Num(num(f1.to_f64() + f2.to_f64()))),
        _ => None,
      }
    }
    Sub(args) => {
      assert_eq!(args.len(), 2);
      match (&egraph[args[0]].data.best, &egraph[args[1]].data.best) {
        (Num(f1), Num(f2)) => Some(Num(num(f1.to_f64() - f2.to_f64()))),
        _ => None,
      }
    }
    Mul(args) => {
      assert_eq!(args.len(), 2);
      match (&egraph[args[0]].data.best, &egraph[args[1]].data.best) {
        (Num(f1), Num(f2)) => Some(Num(num(f1.to_f64() * f2.to_f64()))),
        _ => None,
      }
    }
    Div(args) => {
      assert_eq!(args.len(), 2);
      match (&egraph[args[0]].data.best, &egraph[args[1]].data.best) {
        (Num(f1), Num(f2)) => {
          let f = f1.to_f64() / f2.to_f64();
          if f.is_finite() && !f2.is_close(0) {
            Some(Num(num(f)))
          } else {
            None
          }
        }
        _ => None,
      }
    }
    _ => None,
  }
}

impl Analysis<Cad> for MetaAnalysis {
  type Data = Meta;

  fn merge(&mut self, a: &mut Self::Data, b: Self::Data) -> DidMerge {
    let mut did_merge = DidMerge(false, false);
    did_merge.0 |= a.list.is_none() && b.list.is_some();
    did_merge.1 |= a.list.is_some() && b.list.is_none();
    did_merge.0 |= a.cost > b.cost;
    did_merge.1 |= a.cost < b.cost;
    if a.list.is_none() {
      a.list = b.list;
    }

    if a.cost > b.cost {
      a.cost = b.cost;
      a.best = b.best;
    }

    did_merge
  }
  fn make(egraph: &EGraph, enode: &Cad) -> Self::Data {
    // let const_args: Option<Vec<Cad>> = enode
    //     .map_children(|&id| {
    //         let e: &Cad = egraph[id].data.best.as_ref();
    //         if e.children().is_empty() {
    //             Some(e.op.clone())
    //         } else {
    //             None
    //         }
    //     })
    //     .collect();

    let best = eval(&egraph, enode).unwrap_or_else(|| enode.clone());

    let cost = CostFn.cost(enode, |id| egraph[id].data.cost);

    let list = match enode {
      Cad::Nil => Some(vec![]),
      Cad::Cons(args) => {
        assert_eq!(args.len(), 2);
        let head = std::iter::once(args[0]);
        let tail_meta = &egraph[args[1]].data;
        tail_meta
          .list
          .as_ref()
          .map(|tail| head.chain(tail.iter().copied()).collect())
        // let tail = tail_meta
        //     .list
        //     .as_ref()
        //     .expect("should be a list here")
        //     .iter()
        //     .copied();
        // Some(head.chain(tail).collect())
      }
      Cad::List(list) => Some(list.clone()),
      _ => None,
    };

    Self::Data { list, best, cost }
  }

  fn modify(egraph: &mut EGraph, id: Id) {
    let eclass = &egraph[id];
    if let Some(list1) = eclass.nodes.iter().find(|n| matches!(n, Cad::List(_))) {
      for list2 in eclass.nodes.iter().filter(|n| matches!(n, Cad::List(_))) {
        assert_eq!(
          list1.children().len(),
          list2.children().len(),
          "at id {}, nodes:\n{:#?}",
          eclass.id,
          eclass.nodes
        )
      }
    }

    if let Some(list) = &eclass.data.list {
      let list = list.clone();
      let id2 = egraph.add(Cad::List(list));
      egraph.union(id, id2);
    }
    let eclass = &egraph[id];

    // // here we prune away excess unsorts, as that will cause some stuff to spin out
    // let mut n_unsorts = 0;
    // let limit = 1000;
    // eclass.nodes.retain(|n| match n.op {
    //     Cad::Unsort => {
    //         n_unsorts += 1;
    //         n_unsorts <= limit
    //     }
    //     _ => true,
    // });
    // if n_unsorts > limit {
    //     warn!("Went over unsort limit: {} > {}", n_unsorts, limit);
    // }

    let best = &eclass.data.best;
    if best.is_leaf() {
      let best = best.clone();
      let id2 = egraph.add(best);
      egraph.union(id, id2);
    }
  }
}
