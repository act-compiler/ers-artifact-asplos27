use std::env;
use std::path::PathBuf;

use egg::RecExpr;
use math_domain::app::MathApp;
use math_domain::domain::{EGraph, Math};
use math_domain::ruleset::rules;
use schedulers::{append_failure_jsonl, append_jsonl, load_schedulers, Arm};

#[derive(serde::Serialize)]
struct Label<'a> {
  seed: u64,
  scheduler: &'a str,
}

fn main() {
  let args: Vec<String> = env::args().collect();
  if args.len() < 2 {
    eprintln!("usage: math-eval <expr-file>");
    std::process::exit(1);
  }
  let expr_path = PathBuf::from(&args[1]);
  let seed: u64 = expr_path
    .file_stem()
    .and_then(|s| s.to_str())
    .and_then(|s| s.parse().ok())
    .unwrap_or_else(|| panic!("expr filename stem must be a u64: {}", expr_path.display()));

  let yaml_path = PathBuf::from(env::var("EVAL_CONFIG").expect("EVAL_CONFIG is required"));
  let log_dir = PathBuf::from(env::var("LOG_ROOT").expect("LOG_ROOT is required"));
  let log_path = log_dir.join(format!("{}.jsonl", seed));

  let expr_text = std::fs::read_to_string(&expr_path)
    .unwrap_or_else(|e| panic!("read {}: {}", expr_path.display(), e));
  let expr: RecExpr<Math> = expr_text
    .trim()
    .parse()
    .unwrap_or_else(|e| panic!("parse {}: {:?}", expr_path.display(), e));
  let mut egraph = EGraph::default();
  let root = egraph.add_expr(&expr);
  let roots = vec![root];

  let rules = rules();
  let domain = MathApp;
  let arms: Vec<Arm<MathApp>> = load_schedulers(&yaml_path);

  for arm in &arms {
    let label = Label {
      seed,
      scheduler: arm.name(),
    };
    match arm.evaluate(egraph.clone(), &roots, &rules, &domain) {
      Ok(result) => {
        append_jsonl(&log_path, &label, &result).expect("append jsonl");
        println!(
          "[math] seed={:<3} {:<14} cost={:<7} nodes={:<5} classes={:<5} iters={:<3}",
          seed,
          arm.name(),
          result.cost,
          result.nodes,
          result.classes,
          result.iterations,
        );
      }
      Err(failure) => {
        append_failure_jsonl(&log_path, &label, &failure).expect("append failure jsonl");
        eprintln!(
          "[math] seed={:<3} {:<14} FAILED ({}): {}",
          seed,
          arm.name(),
          failure.stage,
          failure.reason,
        );
      }
    }
  }
}
