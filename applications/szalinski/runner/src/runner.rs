use std::env;
use std::path::PathBuf;
use std::time::Duration;

use egg::{Extractor, RecExpr, Runner};
use szalinski_domain::app;
use szalinski_domain::domain::{Cad, CostFn, MetaAnalysis};
use szalinski_domain::prepare::remove_empty;
use szalinski_domain::ruleset::{pre_rules, rules};

// Limits of the pre-pass, the same for every scheduler.
const SPINE_ITER_LIMIT: usize = 500;
const SPINE_NODE_LIMIT: usize = 3_000_000;
const SPINE_PRE_SECS: f64 = 1.0;

fn pre_extract(expr: &RecExpr<Cad>, bench_id: &str) -> RecExpr<Cad> {
  let runner = Runner::<Cad, MetaAnalysis>::default()
    .with_iter_limit(SPINE_ITER_LIMIT)
    .with_node_limit(SPINE_NODE_LIMIT)
    .with_time_limit(Duration::from_secs_f64(SPINE_PRE_SECS))
    .with_expr(expr)
    .run(&pre_rules());
  println!(
    "[szalinski] {:<20} spine nodes={:<6} iters={:<6} stop={:?}",
    bench_id,
    runner.egraph.total_size(),
    runner.iterations.len(),
    runner.stop_reason.as_ref().expect("spine stop reason"),
  );
  Extractor::new(&runner.egraph, CostFn)
    .find_best(runner.roots[0])
    .1
}

fn main() {
  let args: Vec<String> = env::args().collect();
  if args.len() < 3 {
    eprintln!("usage: szalinski-eval <bench.csexp> <bench-id>");
    std::process::exit(1);
  }
  let bench_path = PathBuf::from(&args[1]);
  let bench_id = &args[2];

  let yaml_path = PathBuf::from(env::var("EVAL_CONFIG").expect("EVAL_CONFIG is required"));
  let log_dir = PathBuf::from(env::var("LOG_ROOT").expect("LOG_ROOT is required"));
  let bench_name = bench_id.rsplit('/').next().unwrap();
  let log_path = log_dir.join(format!("{}.jsonl", bench_name));

  let text = std::fs::read_to_string(&bench_path)
    .unwrap_or_else(|e| panic!("read {}: {}", bench_path.display(), e));
  let expr: RecExpr<Cad> = text
    .trim()
    .parse()
    .unwrap_or_else(|e| panic!("parse {}: {:?}", bench_path.display(), e));

  let mut pruned = RecExpr::from(vec![]);
  remove_empty(&expr, (expr.as_ref().len() - 1).into(), &mut pruned).expect("input was empty");

  app::init(bench_id.clone(), log_path, &yaml_path);
  app::evaluate_on(&pruned, &pre_rules(), "pre");
  app::evaluate_on(&pre_extract(&pruned, bench_id), &rules(), "main");
}
