// Writes one .expr per seed (0..50) to <bench-dir>/sources/<seed>.expr.
//
// The generator algorithm (build_rand_expr, dfs, Math language) comes from
// rmcts upstream's tests/math.rs, brought in by external/rmcts/copy.sh.

use std::env;
use std::fs;
use std::path::PathBuf;

// Pulls in rmcts/tests/math.rs via include! (Math, ConstantFold, MathCostFn,
// rules(), build_rand_expr, dfs, and inert #[test] functions).
include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests-math.rs"));

fn main() {
  let args: Vec<String> = env::args().collect();
  let bench_dir = PathBuf::from(args.get(1).expect("usage: build-bench <bench-dir>"));

  let seeds: Vec<u64> = (0..50).collect();

  // Depth is a CERES-side knob, not scheduler-config; thesis-canonical value
  // is 10, override with the optional depth=N second arg.
  let depth: u32 = args
    .get(2)
    .map(|s| s.parse().expect("depth must be a u32"))
    .unwrap_or(10);

  let out_dir = bench_dir.join("sources");
  fs::create_dir_all(&out_dir).expect("create sources/ dir");

  for seed in seeds {
    let expr = build_rand_expr(seed, depth);
    let path = out_dir.join(format!("{:02}.expr", seed));
    fs::write(&path, expr.to_string()).expect("write .expr");
  }
}
