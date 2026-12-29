use std::path::Path;
use std::sync::Arc;

use egg::{FromOp, Id, RecExpr};

use crate::catalog::{ColumnCatalog, ColumnId, RootCatalog, RootCatalogRef};
use crate::domain::{Config, Expr, Statistics};

#[derive(serde::Deserialize)]
struct JsonNode {
  op: String,
  ch: Vec<usize>,
}

#[derive(serde::Deserialize)]
struct JsonExpr {
  nodes: Vec<JsonNode>,
}

#[derive(serde::Deserialize)]
pub struct Setup {
  config: SetupConfig,
  statistics: std::collections::HashMap<String, u32>,
  tables: Vec<SetupTable>,
}

#[derive(serde::Deserialize)]
struct SetupConfig {
  enable_range_filter_scan: bool,
  table_is_sorted_by_primary_key: bool,
}

#[derive(serde::Deserialize)]
struct SetupTable {
  name: String,
  columns: Vec<ColumnCatalog>,
  ordered_pk_ids: Vec<ColumnId>,
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> T {
  let text =
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {}", path.display(), e));
  serde_json::from_str(&text).unwrap_or_else(|e| panic!("parse {} as json: {}", path.display(), e))
}

pub fn load_setup(bench_path: &Path) -> Setup {
  let family = bench_path.parent().expect("bench file has no family dir");
  read_json(&family.with_extension("json"))
}

pub fn load_plan(bench_path: &Path) -> RecExpr<Expr> {
  let parsed: JsonExpr = read_json(bench_path);

  let mut expr = RecExpr::default();
  for (i, node) in parsed.nodes.into_iter().enumerate() {
    for &c in &node.ch {
      assert!(
        c < i,
        "{}: node {} has non-earlier child index {}",
        bench_path.display(),
        i,
        c
      );
    }
    let children: Vec<Id> = node.ch.iter().map(|&c| Id::from(c)).collect();
    let n = Expr::from_op(&node.op, children).unwrap_or_else(|e| {
      panic!(
        "{}: node {} from_op({:?}): {}",
        bench_path.display(),
        i,
        node.op,
        e
      )
    });
    let id = expr.add(n);
    assert_eq!(
      usize::from(id),
      i,
      "{}: RecExpr::add did not preserve JSON node order",
      bench_path.display()
    );
  }
  expr
}

impl Setup {
  /// Table order fixes the ids that the plans refer to.
  pub fn catalog(&self) -> RootCatalogRef {
    let catalog = Arc::new(RootCatalog::new());
    let schema_id = catalog
      .get_schema_id_by_name(RootCatalog::DEFAULT_SCHEMA_NAME)
      .unwrap();
    for table in &self.tables {
      catalog
        .add_table(
          schema_id,
          table.name.clone(),
          table.columns.clone(),
          table.ordered_pk_ids.clone(),
        )
        .unwrap();
    }
    catalog
  }

  pub fn statistics(&self, catalog: &RootCatalogRef) -> Statistics {
    let mut stat = Statistics::default();
    for (table, count) in &self.statistics {
      let table_id = catalog
        .get_table_id_by_name(RootCatalog::DEFAULT_SCHEMA_NAME, table)
        .unwrap_or_else(|| panic!("statistics name {:?} is not a catalog table", table));
      stat.add_row_count(table_id, *count);
    }
    stat
  }

  pub fn config(&self) -> Config {
    Config {
      enable_range_filter_scan: self.config.enable_range_filter_scan,
      table_is_sorted_by_primary_key: self.config.table_is_sorted_by_primary_key,
    }
  }
}
