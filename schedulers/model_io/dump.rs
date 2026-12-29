use egg::{EGraph, Id, Language};

use crate::api::Domain;

pub struct DumpNode {
  pub op: String,
  pub children: Vec<usize>,
}

pub struct DumpClass {
  pub id: usize,
  pub nodes: Vec<DumpNode>,
}

pub struct EGraphDump {
  /// Sorted by id.
  pub classes: Vec<DumpClass>,
  pub roots: Vec<usize>,
}

pub fn dump_egraph<D: Domain>(egraph: &EGraph<D::Lang, D::Analysis>, roots: &[Id]) -> EGraphDump
where
  D::Lang: std::fmt::Display,
{
  let mut classes: Vec<DumpClass> = egraph
    .classes()
    .map(|class| DumpClass {
      id: usize::from(egraph.find(class.id)),
      nodes: class
        .nodes
        .iter()
        .map(|node| DumpNode {
          op: node.to_string(),
          children: node
            .children()
            .iter()
            .map(|&c| usize::from(egraph.find(c)))
            .collect(),
        })
        .collect(),
    })
    .collect();
  classes.sort_by_key(|c| c.id);

  let roots = roots.iter().map(|&r| usize::from(egraph.find(r))).collect();

  EGraphDump { classes, roots }
}
