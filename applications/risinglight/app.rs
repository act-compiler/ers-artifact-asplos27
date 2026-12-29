use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use egg::{Extractor, Id};
use schedulers::{append_failure_jsonl, append_jsonl, load_schedulers, Arm, Domain};

use crate::domain::{CostFn, EGraph, Expr, ExprAnalysis, RecExpr, Rewrite};

#[derive(serde::Serialize)]
struct Label<'a> {
  bench: &'a str,
  stage: usize,
  round: usize,
  scheduler: &'a str,
}

struct EvalSite {
  bench: String,
  log_path: PathBuf,
  arms: Vec<Arm<RisingLightApp>>,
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

pub fn evaluate_on<'a>(
  analysis: &ExprAnalysis,
  expr: &RecExpr,
  rules: impl IntoIterator<Item = &'a Rewrite>,
  stage: usize,
  round: usize,
) {
  let site = SITE.get().expect("evaluation site is not bound");
  let rules: Vec<Rewrite> = rules.into_iter().cloned().collect();
  let mut egraph = EGraph::new(analysis.clone());
  let roots = vec![egraph.add_expr(expr)];
  let domain = RisingLightApp;

  for arm in &site.arms {
    let label = Label {
      bench: &site.bench,
      stage,
      round,
      scheduler: arm.name(),
    };
    match arm.evaluate(egraph.clone(), &roots, &rules, &domain) {
      Ok(result) => {
        append_jsonl(&site.log_path, &label, &result).expect("append jsonl");
        println!(
          "[risinglight] {:<12} s{}r{} {:<14} cost={:<14} nodes={:<6} classes={:<6} iters={:<3}",
          site.bench,
          stage,
          round,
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
          "[risinglight] {:<12} s{}r{} {:<14} FAILED ({}): {}",
          site.bench,
          stage,
          round,
          arm.name(),
          failure.stage,
          failure.reason,
        );
      }
    }
  }
}

#[derive(Clone)]
pub struct RisingLightApp;

impl Domain for RisingLightApp {
  type Lang = Expr;
  type Analysis = ExprAnalysis;
  const LEARNED: bool = true;

  fn get_cost(&self, egraph: &EGraph, roots: &[Id]) -> f64 {
    let extractor = Extractor::new(egraph, CostFn { egraph });
    roots
      .iter()
      .map(|&id| extractor.find_best_cost(id) as f64)
      .sum()
  }

  fn run_timeout_secs(&self) -> u64 {
    5
  }
}
