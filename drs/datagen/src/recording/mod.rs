// Records the decisions of ERS (Online) on every e-graph, along its own run
// and along random deviations from it.

mod deviation;

use std::collections::HashSet;
use std::panic::{catch_unwind, AssertUnwindSafe};

use egg::Id;
use math_domain::app::MathApp;
use math_domain::domain::{EGraph, Rewrite};
use rand::rngs::StdRng;
use rand::SeedableRng;
use schedulers::ceres::optimize::Label;
use schedulers::ceres::recording::record_decision;
use schedulers::{DrsConfig, Scheduler};

use crate::state_key::{state_key, StateKey};
use crate::RootedEGraph;

/// The search settings of ERS (Online)
const GENERATIONS: usize = 4;
const SAMPLES: usize = 100;
const TOP: usize = 10;
const LEARNING_RATE: f64 = 0.7;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
  /// Decisions followed per e-graph
  max_steps: usize,
  /// Deviations tried at each of them
  branches: usize,
  /// Decisions followed per deviation
  branch_depth: usize,
  /// Decisions recorded on deviations, per e-graph
  max_branch_decisions: usize,
}

struct Recorder<'a> {
  seed: u64,
  node_limit: usize,
  limits: Limits,
  rules: &'a [Rewrite],
  backoff: &'a (dyn Scheduler<MathApp> + Sync),
  seen: HashSet<StateKey>,
  /// Decisions recorded on deviations, over all e-graphs
  branch_decisions: usize,
}

/// What the search carries from one decision to the next.
#[derive(Clone, Copy)]
struct Best {
  cost: f64,
  size: usize,
  tail_iters: usize,
}

/// Position in the recording of one e-graph.
struct Cursor {
  episode: usize,
  step: usize,
  decisions: usize,
  branch_decisions: usize,
}

pub fn record(
  egraphs: Vec<RootedEGraph>,
  seed: u64,
  node_limit: usize,
  limits: Limits,
  rules: &[Rewrite],
  backoff: &(dyn Scheduler<MathApp> + Sync),
) {
  let count = egraphs.len();
  let mut recorder = Recorder {
    seed,
    node_limit,
    limits,
    rules,
    backoff,
    seen: HashSet::new(),
    branch_decisions: 0,
  };
  let mut dropped = 0;
  for (episode, (egraph, roots)) in egraphs.into_iter().enumerate() {
    let run = AssertUnwindSafe(|| recorder.record_run(episode, egraph, &roots));
    if catch_unwind(run).is_err() {
      eprintln!("e-graph {episode}: stopped by the panic above");
      dropped += 1;
    }
  }
  assert!(dropped < count, "no e-graph was recorded to its end");
  println!("recorded {count} e-graphs, {dropped} of them stopped by a panic");
}

impl Recorder<'_> {
  /// Follows ERS (Online), and tries deviations at each of its decisions.
  fn record_run(&mut self, episode: usize, mut egraph: EGraph, roots: &[Id]) {
    let mut best = Best {
      cost: f64::INFINITY,
      size: usize::MAX,
      tail_iters: 0,
    };
    let mut cursor = Cursor {
      episode,
      step: 0,
      decisions: 0,
      branch_decisions: 0,
    };
    while cursor.step < self.limits.max_steps && egraph.total_size() < self.node_limit {
      self.seen.insert(state_key(&egraph, roots));
      let label = self.decide(self.seed, &egraph, roots, &mut best, &mut cursor);

      let matched: Vec<bool> = self
        .rules
        .iter()
        .map(|rule| !rule.search(&egraph).is_empty())
        .collect();
      for branch in 0..self.limits.branches {
        let mut rng = StdRng::seed_from_u64(
          self.seed
            ^ (episode as u64).wrapping_mul(1_000_003)
            ^ (cursor.step as u64).wrapping_mul(8191)
            ^ (branch as u64).wrapping_mul(97),
        );
        let mask = deviation::draw(branch, &label.important_mask, &matched, &mut rng);
        let deviated = self.apply(egraph.clone(), roots, &mask);
        self.record_deviation(deviated, roots, best, &mut cursor);
      }

      if !label.use_drs {
        break;
      }
      egraph = self.apply(egraph, roots, &label.important_mask);
      cursor.step += 1;
    }
  }

  /// Follows ERS (Online) from a deviation, up to an e-graph already recorded.
  fn record_deviation(
    &mut self,
    mut egraph: EGraph,
    roots: &[Id],
    mut best: Best,
    cursor: &mut Cursor,
  ) {
    best.tail_iters = 0;
    for _ in 0..self.limits.branch_depth {
      if egraph.total_size() >= self.node_limit
        || cursor.branch_decisions >= self.limits.max_branch_decisions
      {
        return;
      }
      let key = state_key(&egraph, roots);
      if self.seen.contains(&key) {
        return;
      }
      let seed = self.seed ^ self.branch_decisions as u64;
      let label = self.decide(seed, &egraph, roots, &mut best, cursor);
      self.seen.insert(key);
      self.branch_decisions += 1;
      cursor.branch_decisions += 1;
      if !label.use_drs || !label.important_mask.contains(&true) {
        return;
      }
      egraph = self.apply(egraph, roots, &label.important_mask);
    }
  }

  /// Records one decision of ERS (Online).
  fn decide(
    &mut self,
    seed: u64,
    egraph: &EGraph,
    roots: &[Id],
    best: &mut Best,
    cursor: &mut Cursor,
  ) -> Label {
    let decision = cursor.decisions;
    cursor.decisions += 1;
    record_decision(
      &mut DrsConfig {
        seed,
        num_generations: GENERATIONS,
        num_samples: SAMPLES,
        num_top: TOP,
        alpha: LEARNING_RATE,
        iter_limit: usize::MAX,
        node_limit: self.node_limit,
      },
      egraph,
      self.rules,
      roots,
      &MathApp,
      self.backoff,
      &mut best.cost,
      &mut best.size,
      &mut best.tail_iters,
      cursor.episode,
      decision,
    )
  }

  /// One iteration of Backoff over the rules of `mask`
  fn apply(&self, egraph: EGraph, roots: &[Id], mask: &[bool]) -> EGraph {
    let rules: Vec<Rewrite> = self
      .rules
      .iter()
      .zip(mask)
      .filter(|(_, &bit)| bit)
      .map(|(rule, _)| rule.clone())
      .collect();
    self
      .backoff
      .run(egraph, roots, &rules, &MathApp, 1, false)
      .egraph
  }
}
