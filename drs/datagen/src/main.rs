// Synthesizes Math e-graphs and records the decisions of ERS (Online) on them.
// Usage: drs-datagen <settings.json>

mod recording;
mod state_key;
mod synthesis;

use std::fs::File;

use math_domain::domain::EGraph;
use schedulers::Backoff;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
  egraphs: usize,
  seed: u64,
  node_limit: usize,
  synthesis: synthesis::Shape,
  recording: recording::Limits,
}

/// An e-graph and its roots
type RootedEGraph = (EGraph, Vec<egg::Id>);

fn main() {
  let args: Vec<String> = std::env::args().collect();
  let [_, settings] = args.as_slice() else {
    panic!("usage: drs-datagen <settings.json>");
  };
  let settings: Settings =
    serde_json::from_reader(File::open(settings).expect("open settings")).expect("parse settings");

  // Backoff as in applications/math/eval/
  let backoff = Backoff::make(settings.node_limit, 1000, 5);
  let rules = math_domain::ruleset::rules();
  let egraphs = synthesis::synthesize(
    settings.egraphs,
    settings.seed,
    settings.node_limit,
    &settings.synthesis,
    &rules,
    &backoff,
  );
  println!("synthesized {} e-graphs", egraphs.len());
  recording::record(
    egraphs,
    settings.seed,
    settings.node_limit,
    settings.recording,
    &rules,
    &backoff,
  );
}
