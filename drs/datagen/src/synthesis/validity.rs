// The checks that a synthesized e-graph has to pass.

use std::collections::HashSet;
use std::panic::{catch_unwind, AssertUnwindSafe};

use egg::{ENodeOrVar, Id, Language};
use math_domain::app::MathApp;
use math_domain::domain::{EGraph, Rewrite};
use schedulers::Scheduler;

/// Constant folding leaves at most one class unreached.
const MAX_ORPHANS: usize = 1;

const BACKOFF_ITERS: usize = 3;

pub fn is_valid(
  egraph: &EGraph,
  roots: &[Id],
  rules: &[Rewrite],
  backoff: &dyn Scheduler<MathApp>,
) -> bool {
  egraph.classes().all(|class| class.nodes.len() == 1)
    && is_acyclic(egraph)
    && orphans(egraph, roots) <= MAX_ORPHANS
    && matches_a_rule(egraph, rules)
    && survives(egraph, roots, rules, backoff)
}

fn is_acyclic(egraph: &EGraph) -> bool {
  // Classes whose descendants are all known
  let mut done: HashSet<Id> = HashSet::new();
  loop {
    let before = done.len();
    for class in egraph.classes() {
      let children = class.nodes.iter().flat_map(|node| node.children());
      if children
        .into_iter()
        .all(|&c| done.contains(&egraph.find(c)))
      {
        done.insert(class.id);
      }
    }
    if done.len() == before {
      return before == egraph.number_of_classes();
    }
  }
}

fn orphans(egraph: &EGraph, roots: &[Id]) -> usize {
  let mut reached: HashSet<Id> = HashSet::new();
  let mut stack = roots.to_vec();
  while let Some(id) = stack.pop() {
    let id = egraph.find(id);
    if reached.insert(id) {
      stack.extend(egraph[id].nodes.iter().flat_map(|node| node.children()));
    }
  }
  egraph.number_of_classes() - reached.len()
}

/// A rule whose left side is a bare variable matches anything.
fn matches_a_rule(egraph: &EGraph, rules: &[Rewrite]) -> bool {
  rules.iter().any(|rule| {
    let pattern = rule.searcher.get_pattern_ast().expect("a pattern");
    let is_variable = matches!(pattern.as_ref().last(), Some(ENodeOrVar::Var(_)));
    !is_variable && !rule.search(egraph).is_empty()
  })
}

/// Whether Backoff runs without a panic.
fn survives(
  egraph: &EGraph,
  roots: &[Id],
  rules: &[Rewrite],
  backoff: &dyn Scheduler<MathApp>,
) -> bool {
  let run = || {
    (0..BACKOFF_ITERS).fold(egraph.clone(), |egraph, _| {
      backoff.run(egraph, roots, rules, &MathApp, 1, false).egraph
    })
  };
  catch_unwind(AssertUnwindSafe(run)).is_ok()
}
