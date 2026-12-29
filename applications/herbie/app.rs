use crate::domain::{AltCost, ConstantFold, EGraph, Math, Rewrite};

use schedulers::{append_failure_jsonl, append_jsonl, load_schedulers, Arm, Domain};

use egg::*;

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

thread_local! {
  static EGRAPH_IDX: Cell<usize> = const { Cell::new(0) };
}

#[derive(serde::Serialize)]
struct HerbieLabel<'a> {
  bench: String,
  egraph_idx: usize,
  scheduler: &'a str,
}

pub fn evaluate_on(egraph: &EGraph, roots: &[Id], rules: &[Rewrite]) {
  let Ok(eval_config) = std::env::var("EVAL_CONFIG") else {
    return;
  };
  // Evaluate only the phase with this many rules.
  if let Ok(n) = std::env::var("DRS_EVAL_PHASE_RULES") {
    let n: usize = n.parse().expect("DRS_EVAL_PHASE_RULES must be a usize");
    if rules.len() != n {
      EGRAPH_IDX.with(|c| c.set(c.get() + 1));
      return;
    }
  }
  let bench = std::env::var("BENCH").expect("BENCH is required");
  let ruleset = std::env::var("RULESET").expect("RULESET is required");
  let yaml_path = PathBuf::from(eval_config);

  let egraph_idx = EGRAPH_IDX.with(|c| {
    let v = c.get();
    c.set(v + 1);
    v
  });

  let log_root = PathBuf::from(std::env::var("LOG_ROOT").expect("LOG_ROOT is required"));
  let log_path = log_root.join(format!("herbie/{}/{}.jsonl", ruleset, bench));
  let domain = HerbieApp;
  let arms: Vec<Arm<HerbieApp>> = load_schedulers(&yaml_path);

  let roots_vec = roots.to_vec();
  for arm in &arms {
    let label = HerbieLabel {
      bench: bench.clone(),
      egraph_idx,
      scheduler: arm.name(),
    };
    match arm.evaluate(egraph.clone(), &roots_vec, rules, &domain) {
      Ok(result) => {
        append_jsonl(&log_path, &label, &result).expect("append_jsonl");
        println!(
          "bench={} egraph={:<3} {:<14} cost={:<7} nodes={:<5} classes={:<5} iters={:<3}",
          bench,
          egraph_idx,
          arm.name(),
          result.cost,
          result.nodes,
          result.classes,
          result.iterations,
        );
      }
      Err(failure) => {
        append_failure_jsonl(&log_path, &label, &failure).expect("append_failure_jsonl");
        eprintln!(
          "bench={} egraph={:<3} {:<14} FAILED ({}): {}",
          bench,
          egraph_idx,
          arm.name(),
          failure.stage,
          failure.reason,
        );
      }
    }
  }
}

#[derive(Clone)]
pub struct HerbieApp;

impl Domain for HerbieApp {
  type Lang = Math;
  type Analysis = ConstantFold;

  fn get_cost(&self, egraph: &EGraph, roots: &[Id]) -> f64 {
    let extractor = Extractor::new(egraph, AltCost::new(egraph));
    roots.iter().map(|&id| extractor.find_best_cost(id)).sum()
  }

  fn is_sound(&self, egraph: &EGraph) -> bool {
    !egraph.analysis.unsound.load(Ordering::SeqCst)
  }

  fn configure_runner(
    &self,
    runner: egg::Runner<Math, ConstantFold>,
  ) -> egg::Runner<Math, ConstantFold> {
    runner
      .with_time_limit(std::time::Duration::from_secs(self.run_timeout_secs()))
      .with_hook(|r| {
        if r.egraph.analysis.unsound.load(Ordering::SeqCst) {
          Err("Unsoundness detected".into())
        } else {
          Ok(())
        }
      })
  }

  fn run_timeout_secs(&self) -> u64 {
    180
  }
}

impl Clone for ConstantFold {
  fn clone(&self) -> Self {
    Self {
      constant_fold: self.constant_fold,
      prune: self.prune,
      unsound: std::sync::atomic::AtomicBool::new(self.unsound.load(Ordering::SeqCst)),
    }
  }
}
