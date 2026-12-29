use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use egg::Id;
use math_domain::app::MathApp;
use math_domain::domain::EGraph;
use schedulers::model_io::dump::dump_egraph;

pub type StateKey = (Vec<u64>, Vec<u64>);

fn hash_one<T: Hash>(v: &T) -> u64 {
  let mut hasher = std::collections::hash_map::DefaultHasher::new();
  v.hash(&mut hasher);
  hasher.finish()
}

/// True iff `a` and `b` induce the same partition of positions.
fn partition_eq(a: &[u64], b: &[u64]) -> bool {
  let mut fwd: HashMap<u64, u64> = HashMap::new();
  let mut rev: HashMap<u64, u64> = HashMap::new();
  a.iter()
    .zip(b)
    .all(|(&x, &y)| *fwd.entry(x).or_insert(y) == y && *rev.entry(y).or_insert(x) == x)
}

/// Weisfeiler-Lehman key, independent of class ids and order.
pub fn state_key(egraph: &EGraph, roots: &[Id]) -> StateKey {
  let dump = dump_egraph::<MathApp>(egraph, roots);
  let classes = &dump.classes;
  let idx_of: HashMap<usize, usize> = classes.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
  let mut h: Vec<u64> = classes
    .iter()
    .map(|c| {
      let mut sig: Vec<(&str, usize)> = c
        .nodes
        .iter()
        .map(|n| (n.op.as_str(), n.children.len()))
        .collect();
      sig.sort_unstable();
      hash_one(&sig)
    })
    .collect();

  for _ in 0..classes.len() {
    let next: Vec<u64> = classes
      .iter()
      .map(|c| {
        let mut node_hashes: Vec<u64> = c
          .nodes
          .iter()
          .map(|n| {
            let child_h: Vec<u64> = n.children.iter().map(|cid| h[idx_of[cid]]).collect();
            hash_one(&(n.op.as_str(), child_h))
          })
          .collect();
        node_hashes.sort_unstable();
        hash_one(&node_hashes)
      })
      .collect();
    let stable = partition_eq(&h, &next);
    h = next;
    if stable {
      break;
    }
  }

  let root_keys: Vec<u64> = dump.roots.iter().map(|r| h[idx_of[r]]).collect();
  h.sort_unstable();
  (h, root_keys)
}
