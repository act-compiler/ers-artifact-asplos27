use std::env;
use std::path::{Path, PathBuf};

use egg::RecExpr;
use eqmap_domain::app::EqmapApp;
use eqmap_domain::domain::{canonicalize_expr, EGraph, LutLang};
use eqmap_domain::frontend::{sv_parse_wrapper, SVModule};
use eqmap_domain::ruleset::{all_static_rules, register_retiming};
use schedulers::{append_failure_jsonl, append_jsonl, load_schedulers, Arm};

const MAX_CANON_SIZE: usize = 30000;

#[derive(serde::Serialize)]
struct Label<'a> {
  bench: &'a str,
  scheduler: &'a str,
}

fn load_verilog_recexpr(bench_path: &Path) -> RecExpr<LutLang> {
  let text = std::fs::read_to_string(bench_path)
    .unwrap_or_else(|e| panic!("read {}: {}", bench_path.display(), e));
  let ast = sv_parse_wrapper(&text, Some(bench_path.to_path_buf()))
    .unwrap_or_else(|e| panic!("parse {}: {}", bench_path.display(), e));
  let module = SVModule::from_ast(&ast)
    .unwrap_or_else(|e| panic!("build module from {}: {}", bench_path.display(), e));
  module
    .to_single_lut_expr()
    .unwrap_or_else(|e| panic!("lower {} to LutLang: {}", bench_path.display(), e))
}

fn main() {
  let args: Vec<String> = env::args().collect();
  if args.len() < 3 {
    eprintln!("usage: eqmap-eval <bench.txt> <bench-id>");
    std::process::exit(1);
  }
  let bench_path = PathBuf::from(&args[1]);
  let bench_id = &args[2];

  let yaml_path = PathBuf::from(env::var("EVAL_CONFIG").expect("EVAL_CONFIG is required"));
  let log_dir = PathBuf::from(env::var("LOG_ROOT").expect("LOG_ROOT is required"));
  let bench_name = bench_id.rsplit('/').next().unwrap();
  let log_path = log_dir.join(format!("{}.jsonl", bench_name));

  let is_verilog = bench_path.extension().and_then(|e| e.to_str()) == Some("v");

  let expr: RecExpr<LutLang> = if is_verilog {
    load_verilog_recexpr(&bench_path)
  } else {
    let text = std::fs::read_to_string(&bench_path)
      .unwrap_or_else(|e| panic!("read {}: {}", bench_path.display(), e));
    text
      .trim()
      .parse()
      .unwrap_or_else(|e| panic!("parse {}: {:?}", bench_path.display(), e))
  };

  let expr = if expr.as_ref().len() > MAX_CANON_SIZE {
    eprintln!(
      "[eqmap] too large to canonicalize: {} nodes",
      expr.as_ref().len()
    );
    expr
  } else {
    canonicalize_expr(expr)
  };

  let mut rules = all_static_rules(false);
  rules.append(&mut register_retiming());

  let domain = EqmapApp;
  let arms: Vec<Arm<EqmapApp>> = load_schedulers(&yaml_path);

  let mut egraph = EGraph::default();
  let root = egraph.add_expr(&expr);
  let roots = vec![root];

  for arm in &arms {
    let label = Label {
      bench: bench_id,
      scheduler: arm.name(),
    };
    match arm.evaluate(egraph.clone(), &roots, &rules, &domain) {
      Ok(result) => {
        append_jsonl(&log_path, &label, &result).expect("append jsonl");
        println!(
          "[eqmap] {:<24} {:<14} cost={:<9} nodes={:<6} classes={:<6} iters={:<3}",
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
          "[eqmap] {:<24} {:<14} FAILED ({}): {}",
          bench_id,
          arm.name(),
          failure.stage,
          failure.reason,
        );
      }
    }
  }
}
