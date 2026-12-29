use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use egg::{Extractor, Id, RecExpr};
use schedulers::{append_failure_jsonl, append_jsonl, load_schedulers, Arm, Domain};

use crate::domain::{Cad, CostFn, EGraph, MetaAnalysis, Rewrite};

#[derive(serde::Serialize)]
struct Label<'a> {
  bench: &'a str,
  phase: &'a str,
  scheduler: &'a str,
}

struct EvalSite {
  bench: String,
  log_path: PathBuf,
  arms: Vec<Arm<SzalinskiApp>>,
}

static SITE: OnceLock<EvalSite> = OnceLock::new();

pub fn init(bench: String, log_path: PathBuf, eval_config: &Path) {
  let arms = load_schedulers(eval_config);
  let site = EvalSite {
    bench,
    log_path,
    arms,
  };
  if SITE.set(site).is_err() {
    panic!("evaluation site already bound");
  }
}

pub fn evaluate_on(expr: &RecExpr<Cad>, rules: &[Rewrite], phase: &str) {
  let site = SITE.get().expect("evaluation site is not bound");
  let mut egraph = EGraph::default();
  let roots = vec![egraph.add_expr(expr)];
  let domain = SzalinskiApp;

  for arm in &site.arms {
    let label = Label {
      bench: &site.bench,
      phase,
      scheduler: arm.name(),
    };
    match arm.evaluate(egraph.clone(), &roots, rules, &domain) {
      Ok(result) => {
        append_jsonl(&site.log_path, &label, &result).expect("append jsonl");
        println!(
          "[szalinski] {:<20} {:<5} {:<14} cost={:<9} nodes={:<6} classes={:<6} iters={:<6}",
          site.bench,
          phase,
          arm.name(),
          result.cost,
          result.nodes,
          result.classes,
          result.iterations,
        );
      }
      Err(failure) => {
        append_failure_jsonl(&site.log_path, &label, &failure).expect("append failure jsonl");
        eprintln!(
          "[szalinski] {:<20} {:<5} {:<14} FAILED ({}): {}",
          site.bench,
          phase,
          arm.name(),
          failure.stage,
          failure.reason,
        );
      }
    }
  }
}

#[derive(Clone)]
pub struct SzalinskiApp;

impl Domain for SzalinskiApp {
  type Lang = Cad;
  type Analysis = MetaAnalysis;
  const LEARNED: bool = true;

  fn get_cost(&self, egraph: &EGraph, roots: &[Id]) -> f64 {
    let extractor = Extractor::new(egraph, CostFn);
    roots.iter().map(|&id| extractor.find_best_cost(id)).sum()
  }

  fn run_timeout_secs(&self) -> u64 {
    10
  }
}
