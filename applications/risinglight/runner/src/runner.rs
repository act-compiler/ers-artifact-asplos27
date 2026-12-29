use std::env;
use std::path::PathBuf;

use risinglight_domain::app;
use risinglight_domain::bench;
use risinglight_domain::optimizer::Optimizer;

fn main() {
  let args: Vec<String> = env::args().collect();
  if args.len() < 3 {
    eprintln!("usage: risinglight-eval <bench.json> <bench-id>");
    std::process::exit(1);
  }
  let bench_path = PathBuf::from(&args[1]);
  let bench_id = &args[2];

  let yaml_path = PathBuf::from(env::var("EVAL_CONFIG").expect("EVAL_CONFIG is required"));
  let log_dir = PathBuf::from(env::var("LOG_ROOT").expect("LOG_ROOT is required"));
  let bench_name = bench_id.rsplit('/').next().unwrap();
  let log_path = log_dir.join(format!("{}.jsonl", bench_name));

  let setup = bench::load_setup(&bench_path);
  let catalog = setup.catalog();
  let stat = setup.statistics(&catalog);
  let plan = bench::load_plan(&bench_path);

  app::init(bench_id.clone(), log_path, &yaml_path);
  Optimizer::new(catalog, stat, setup.config()).optimize(plan);
}
