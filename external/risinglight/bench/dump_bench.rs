// Dump harness, not upstream: runs upstream's TPC-H planner-test setup and writes each query's
// pre-optimization plan as a JSON node array (json index == RecExpr `Id`), plus a sidecar naming
// the family it was planned against. Injected into a transient upstream checkout by bench/gen-bench.sh.
use std::collections::BTreeMap;

use egg::{FromOp, Id, Language};
use risinglight::catalog::{ColumnCatalog, ColumnId, ColumnRefId, TableRefId};
use risinglight::planner::Expr;
use risinglight::storage::SecondaryStorageOptions;
use risinglight::types::DataValue;
use risinglight::Database;
use serde::Serialize;

// The prepare block runs up to the first `-- tpch-q` marker: DDL + SET mock_rowcount_*.
const TPCH_PLANNER: &str = include_str!(concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/tests/planner_test/tpch.planner.sql"
));
const PREPARE_SOURCE: &str =
  "risinglightdb/risinglight tests/planner_test/tpch.planner.sql prepare block, plus the view q15 creates";

const QUERIES: &[&str] = &[
  "q1", "q2", "q3", "q4", "q5", "q6", "q7", "q8", "q9", "q10", "q11", "q12", "q13", "q14", "q15",
  "q16", "q17", "q18", "q19", "q20", "q21", "q22",
];

#[derive(Serialize)]
struct JsonNode {
  op: String,
  ch: Vec<usize>,
}

#[derive(Serialize)]
struct JsonExpr {
  source: String,
  nodes: Vec<JsonNode>,
}

#[derive(Serialize)]
struct SetupConfig {
  enable_range_filter_scan: bool,
  table_is_sorted_by_primary_key: bool,
}

#[derive(Serialize)]
struct SetupTable {
  name: String,
  columns: Vec<ColumnCatalog>,
  ordered_pk_ids: Vec<ColumnId>,
}

#[derive(Serialize)]
struct Setup {
  source: String,
  config: SetupConfig,
  statistics: BTreeMap<String, u32>,
  tables: Vec<SetupTable>,
}

/// Render an op upstream's own `FromStr` re-parses. `DataValue`'s `Display` prints
/// dates, intervals and blobs bare, but `FromStr` wants the prefixed forms.
fn render_op(n: &Expr) -> String {
  match n {
    Expr::Constant(v @ DataValue::Date(_)) => format!("date '{v}'"),
    Expr::Constant(v @ DataValue::Interval(_)) => format!("interval '{v}'"),
    Expr::Constant(v @ DataValue::Blob(_)) => format!("b'{v}'"),
    _ => normalize(n).to_string(),
  }
}

/// The port's catalog holds no pg_catalog, so its default schema is id 0, not upstream's 1.
fn normalize(n: &Expr) -> Expr {
  match n {
    Expr::Column(c) => Expr::Column(ColumnRefId { schema_id: 0, ..*c }),
    Expr::Table(t) => Expr::Table(TableRefId { schema_id: 0, ..*t }),
    other => other.clone(),
  }
}

/// Split `sql` into trimmed, non-empty statements on `;`.
/// Safe for this corpus: no TPC-H query embeds a `;` inside a literal.
fn split_statements(sql: &str) -> Vec<&str> {
  sql
    .split(';')
    .map(str::trim)
    .filter(|s| !s.is_empty())
    .collect()
}

async fn dump_query(db: &Database, q: &str, out_dir: &str) {
  let path = format!("{}/tests/sql/tpch/{q}.sql", env!("CARGO_MANIFEST_DIR"));
  let sql = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("dump_bench: {q}: {e}"));

  let stmts = split_statements(&sql);
  let query_idx = stmts
    .iter()
    .position(|s| s.to_lowercase().starts_with("select"))
    .unwrap_or_else(|| panic!("dump_bench: {q}: no select statement found"));
  for setup in &stmts[..query_idx] {
    db.run(setup)
      .await
      .unwrap_or_else(|e| panic!("dump_bench: {q}: setup statement failed: {e}"));
  }

  let plan = db
    .bind_plan(stmts[query_idx])
    .unwrap_or_else(|e| panic!("dump_bench: {q}: bind failed: {e}"));

  let nodes: Vec<JsonNode> = plan
    .as_ref()
    .iter()
    .enumerate()
    .map(|(i, n)| {
      let op = render_op(n);
      let ch: Vec<Id> = n.children().to_vec();
      // Every node must re-parse to itself.
      let reparsed = Expr::from_op(&op, ch.clone()).unwrap_or_else(|e| {
        panic!("dump_bench: {q}: node {i}: round-trip parse of {op:?} failed: {e}")
      });
      assert_eq!(
        reparsed,
        normalize(n),
        "dump_bench: {q}: node {i}: round-trip mismatch for {op:?}"
      );
      JsonNode {
        op,
        ch: ch.into_iter().map(usize::from).collect(),
      }
    })
    .collect();

  let json = JsonExpr {
    source: format!(
      "risinglightdb/risinglight tests/sql/tpch/{q}.sql -> Database::bind_plan (pre-optimization)"
    ),
    nodes,
  };
  let f = std::fs::File::create(format!("{out_dir}/{q}.plan.json")).unwrap();
  serde_json::to_writer(f, &json).unwrap();
}

/// Emit the catalog, statistics and config the queries were bound against.
fn write_setup(db: &Database, out_dir: &str) {
  let config = db.config();
  let stats = db.mock_statistics();
  let catalog = db.catalog();
  let schema = catalog
    .get_schema_by_name("postgres")
    .expect("dump_bench: no postgres schema");

  let mut tables: Vec<_> = schema.all_tables().into_iter().collect();
  tables.sort_by_key(|(id, _)| *id);
  for (want, (id, _)) in tables.iter().enumerate() {
    assert_eq!(
      *id, want as u32,
      "dump_bench: table ids not contiguous from 0"
    );
  }

  let mut statistics = BTreeMap::new();
  let mut setup_tables = Vec::new();
  for (id, table) in &tables {
    let table_ref_id = TableRefId::new(schema.id(), *id);
    if let Some(count) = stats.get_row_count(table_ref_id) {
      statistics.insert(table.name().to_string(), count);
    }
    let columns = table.all_columns().into_values().collect();
    setup_tables.push(SetupTable {
      name: table.name().to_string(),
      columns,
      ordered_pk_ids: table.primary_keys(),
    });
  }

  let setup = Setup {
    source: PREPARE_SOURCE.to_string(),
    config: SetupConfig {
      enable_range_filter_scan: config.enable_range_filter_scan,
      table_is_sorted_by_primary_key: config.table_is_sorted_by_primary_key,
    },
    statistics,
    tables: setup_tables,
  };
  let f = std::fs::File::create(format!("{out_dir}.json")).unwrap();
  serde_json::to_writer(f, &setup).unwrap();
}

#[tokio::main]
async fn main() {
  let out_dir = std::env::args()
    .nth(1)
    .expect("usage: dump_bench <out-dir>");

  let db = Database::new_on_disk(SecondaryStorageOptions::default_for_test()).await;
  let prepare = TPCH_PLANNER
    .split_once("\n-- tpch-q")
    .expect("tpch.planner.sql: no '-- tpch-q' marker")
    .0;
  db.run(prepare).await.expect("run tpch prepare block");

  std::fs::create_dir_all(&out_dir).unwrap();
  for q in QUERIES {
    dump_query(&db, q, &out_dir).await;
  }
  // After the queries: q15 binds against a view it creates, which the plans reference.
  write_setup(&db, &out_dir);
}
