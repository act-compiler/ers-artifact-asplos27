use std::collections::HashMap;
use std::env;
use std::path::PathBuf;

use boole_domain::app::BooleApp;
use boole_domain::domain::{
  convert_to_simple_language_enum, parse_graph_w_bench, EGraph, SimpleLanguage,
};
use boole_domain::ruleset::rules_for;
use egg::{Id, RecExpr};
use indexmap::IndexSet;
use schedulers::{append_failure_jsonl, append_jsonl, load_schedulers, Arm};

#[derive(serde::Serialize)]
struct Label<'a> {
  bench: &'a str,
  scheduler: &'a str,
}

fn build_expr(
  vertices: &IndexSet<String>,
  in_pairs: &HashMap<String, String>,
  edge_pairs: &HashMap<String, Vec<String>>,
  output_data: &[String],
) -> RecExpr<SimpleLanguage> {
  let mut expr: RecExpr<SimpleLanguage> = RecExpr::default();
  let mut vertices_map: HashMap<String, Id> = HashMap::new();
  let mut out_id: HashMap<String, Id> = HashMap::new();

  for operation in vertices.iter() {
    let id = if let Some(input_edge) = in_pairs.get(operation) {
      // Topological order puts every operand before its consumers.
      let operands = edge_pairs
        .get(input_edge)
        .unwrap_or_else(|| panic!("unknown edge: {input_edge}"));
      let in_id: Vec<Id> = operands
        .iter()
        .map(|v| {
          *vertices_map
            .get(v)
            .unwrap_or_else(|| panic!("unknown operand: {v}"))
        })
        .collect();

      let name: Vec<&str> = input_edge.split('_').collect();
      assert_eq!(name.len(), 2, "edge format error: {input_edge}");
      let stripped_name = name[0].to_lowercase();
      let node = convert_to_simple_language_enum(in_id, &stripped_name)
        .unwrap_or_else(|| panic!("unknown gate keyword: {stripped_name}"));
      expr.add(node)
    } else {
      expr.add(SimpleLanguage::Symbol(operation.as_str().into()))
    };

    if output_data.contains(operation) {
      out_id.insert(operation.clone(), id);
    }
    vertices_map.insert(operation.clone(), id);
  }

  let outs: Vec<Id> = output_data.iter().map(|o| out_id[o]).collect();
  expr.add(SimpleLanguage::OUT(outs));
  expr
}

fn main() {
  let args: Vec<String> = env::args().collect();
  if args.len() < 3 {
    eprintln!("usage: boole-eval <bench.bench> <bench-id>");
    std::process::exit(1);
  }
  let bench_path = PathBuf::from(&args[1]);
  let bench_id = &args[2];

  let yaml_path = PathBuf::from(env::var("EVAL_CONFIG").expect("EVAL_CONFIG is required"));
  let log_dir = PathBuf::from(env::var("LOG_ROOT").expect("LOG_ROOT is required"));
  let bench_name = bench_id.rsplit('/').next().unwrap();
  let log_path = log_dir.join(format!("{}.jsonl", bench_name));

  let (vertices, _edges, in_pairs, _out_pairs, edge_pairs, _input_data, output_data) =
    parse_graph_w_bench(bench_path.to_str().expect("non-utf8 bench path"))
      .unwrap_or_else(|e| panic!("parse {}: {}", bench_path.display(), e));
  let expr = build_expr(&vertices, &in_pairs, &edge_pairs, &output_data);

  let mut egraph = EGraph::default();
  let root = egraph.add_expr(&expr);
  let roots = vec![root];

  let rules = rules_for(bench_id);
  let domain = BooleApp;
  let arms: Vec<Arm<BooleApp>> = load_schedulers(&yaml_path);

  for arm in &arms {
    let label = Label {
      bench: bench_id,
      scheduler: arm.name(),
    };
    match arm.evaluate(egraph.clone(), &roots, &rules, &domain) {
      Ok(result) => {
        append_jsonl(&log_path, &label, &result).expect("append jsonl");
        println!(
          "[boole] {:<20} {:<14} cost={:<9} nodes={:<6} classes={:<6} iters={:<3}",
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
          "[boole] {:<20} {:<14} FAILED ({}): {}",
          bench_id,
          arm.name(),
          failure.stage,
          failure.reason,
        );
      }
    }
  }
}
