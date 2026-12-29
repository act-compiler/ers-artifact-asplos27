use std::env;
use std::path::PathBuf;

use diospyros_domain::app::DiospyrosApp;
use diospyros_domain::domain::{convert_string, list_to_concats, EGraph, VecLang};
use diospyros_domain::ruleset::{filter_applicable_rules, rules};
use egg::RecExpr;
use schedulers::{append_failure_jsonl, append_jsonl, load_schedulers, Arm};

#[derive(serde::Serialize)]
struct Label<'a> {
  bench: &'a str,
  scheduler: &'a str,
}

fn main() {
  let args: Vec<String> = env::args().collect();
  if args.len() < 3 {
    eprintln!("usage: diospyros-eval <spec.rkt> <bench-id>");
    std::process::exit(1);
  }
  let spec_path = PathBuf::from(&args[1]);
  let bench_id = &args[2];

  let yaml_path = PathBuf::from(env::var("EVAL_CONFIG").expect("EVAL_CONFIG is required"));
  let log_dir = PathBuf::from(env::var("LOG_ROOT").expect("LOG_ROOT is required"));
  let bench_name = bench_id.rsplit('/').next().unwrap();
  let log_path = log_dir.join(format!("{}.jsonl", bench_name));

  let raw = std::fs::read_to_string(&spec_path)
    .unwrap_or_else(|e| panic!("read {}: {}", spec_path.display(), e));
  let converted =
    convert_string(&raw).unwrap_or_else(|e| panic!("convert {}: {}", spec_path.display(), e));
  let concats = list_to_concats(&converted)
    .unwrap_or_else(|e| panic!("concats {}: {}", spec_path.display(), e));
  let prog: RecExpr<VecLang> = concats
    .parse()
    .unwrap_or_else(|e| panic!("parse {}: {:?}", spec_path.display(), e));

  let mut egraph = EGraph::default();
  egraph.add(VecLang::Num(0));
  let root = egraph.add_expr(&prog);
  let roots = vec![root];

  let mut rules = rules(true, false);
  filter_applicable_rules(&mut rules, &prog);
  let domain = DiospyrosApp;
  let arms: Vec<Arm<DiospyrosApp>> = load_schedulers(&yaml_path);

  for arm in &arms {
    let label = Label {
      bench: bench_id,
      scheduler: arm.name(),
    };
    match arm.evaluate(egraph.clone(), &roots, &rules, &domain) {
      Ok(result) => {
        append_jsonl(&log_path, &label, &result).expect("append jsonl");
        println!(
          "[diospyros] {:<20} {:<14} cost={:<9} nodes={:<6} classes={:<6} iters={:<3}",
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
          "[diospyros] {:<20} {:<14} FAILED ({}): {}",
          bench_id,
          arm.name(),
          failure.stage,
          failure.reason,
        );
      }
    }
  }
}
