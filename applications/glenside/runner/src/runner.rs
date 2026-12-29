use std::collections::HashMap;
use std::env;
use std::path::PathBuf;

use egg::RecExpr;
use glenside_domain::app::GlensideApp;
use glenside_domain::domain::{EGraph, Language, MyAnalysis};
use glenside_domain::ruleset::tensorize_rules;
use schedulers::{append_failure_jsonl, append_jsonl, load_schedulers, Arm};

#[derive(serde::Serialize)]
struct Label<'a> {
  bench: &'a str,
  scheduler: &'a str,
}

fn main() {
  let args: Vec<String> = env::args().collect();
  if args.len() < 3 {
    eprintln!("usage: glenside-eval <program.glenside> <bench-id>");
    std::process::exit(1);
  }
  let program_path = PathBuf::from(&args[1]);
  let bench_id = &args[2];

  let yaml_path = PathBuf::from(env::var("EVAL_CONFIG").expect("EVAL_CONFIG is required"));
  let log_dir = PathBuf::from(env::var("LOG_ROOT").expect("LOG_ROOT is required"));
  let bench_name = bench_id.rsplit('/').next().unwrap();
  let log_path = log_dir.join(format!("{}.jsonl", bench_name));

  let text = std::fs::read_to_string(&program_path)
    .unwrap_or_else(|e| panic!("read {}: {}", program_path.display(), e));

  let shapes_path = program_path.with_extension("shapes.json");
  let shapes_text = std::fs::read_to_string(&shapes_path)
    .unwrap_or_else(|e| panic!("read {}: {}", shapes_path.display(), e));
  let name_to_shape: HashMap<String, Vec<usize>> = serde_json::from_str(&shapes_text)
    .unwrap_or_else(|e| panic!("parse {}: {}", shapes_path.display(), e));

  let expr: RecExpr<Language> = text
    .trim()
    .parse()
    .unwrap_or_else(|e| panic!("parse {}: {:?}", program_path.display(), e));

  let mut egraph = EGraph::new(MyAnalysis {
    name_to_shape,
    name_to_dtype: Default::default(),
  });
  let root = egraph.add_expr(&expr);
  let roots = vec![root];

  let rules = tensorize_rules();
  let domain = GlensideApp;
  let arms: Vec<Arm<GlensideApp>> = load_schedulers(&yaml_path);

  for arm in &arms {
    let label = Label {
      bench: bench_id,
      scheduler: arm.name(),
    };
    match arm.evaluate(egraph.clone(), &roots, &rules, &domain) {
      Ok(result) => {
        append_jsonl(&log_path, &label, &result).expect("append jsonl");
        println!(
          "[glenside] {:<24} {:<14} cost={:<9} nodes={:<6} classes={:<6} iters={:<3}",
          bench_id,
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
          "[glenside] {:<24} {:<14} FAILED ({}): {}",
          bench_id,
          arm.name(),
          failure.stage,
          failure.reason,
        );
      }
    }
  }
}
