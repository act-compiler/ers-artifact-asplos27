// Sliced from risinglight src/binder/{create_table,create_index,create_function,copy}.rs.
// Display impls patched in: upstream's need pretty_xmlish, which is not ported.

use std::path::PathBuf;
use std::str::FromStr;

use crate::catalog::{ColumnCatalog, ColumnId, SchemaId, TableId};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Clone)]
pub struct CreateTable {
  pub schema_id: SchemaId,
  pub table_name: String,
  pub columns: Vec<ColumnCatalog>,
  pub ordered_pk_ids: Vec<ColumnId>,
}

impl std::fmt::Display for CreateTable {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "CreateTable")
  }
}

impl FromStr for Box<CreateTable> {
  type Err = ();

  fn from_str(_s: &str) -> Result<Self, Self::Err> {
    Err(())
  }
}

// create_index.rs

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Clone)]
pub enum VectorDistance {
  Cosine,
  L2,
  NegativeDotProduct,
}

impl FromStr for VectorDistance {
  type Err = String;

  fn from_str(s: &str) -> Result<Self, Self::Err> {
    match s {
      "cosine" | "<=>" => Ok(VectorDistance::Cosine),
      "l2" | "<->" => Ok(VectorDistance::L2),
      "dotproduct" | "<#>" => Ok(VectorDistance::NegativeDotProduct),
      _ => Err(format!("invalid vector distance: {}", s)),
    }
  }
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Clone)]
pub enum IndexType {
  Hnsw,
  IvfFlat {
    distance: VectorDistance,
    nlists: usize,
    nprobe: usize,
  },
  Btree,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Clone)]
pub struct CreateIndex {
  pub schema_id: SchemaId,
  pub index_name: String,
  pub table_id: TableId,
  pub columns: Vec<ColumnId>,
  pub index_type: IndexType,
}

impl std::fmt::Display for CreateIndex {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "CreateIndex")
  }
}

impl FromStr for Box<CreateIndex> {
  type Err = ();

  fn from_str(_s: &str) -> Result<Self, Self::Err> {
    Err(())
  }
}

// create_function.rs

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Clone)]
pub struct CreateFunction {
  pub schema_name: String,
  pub name: String,
  pub arg_types: Vec<crate::types::DataType>,
  pub arg_names: Vec<String>,
  pub return_type: crate::types::DataType,
  pub language: String,
  pub body: String,
}

impl std::fmt::Display for CreateFunction {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "CreateFunction")
  }
}

impl FromStr for CreateFunction {
  type Err = ();

  fn from_str(_s: &str) -> Result<Self, Self::Err> {
    Err(())
  }
}

// copy.rs

#[derive(Debug, PartialEq, PartialOrd, Ord, Hash, Eq, Clone)]
pub struct ExtSource {
  pub path: PathBuf,
  pub format: FileFormat,
}

/// File format.
#[derive(Debug, PartialEq, PartialOrd, Ord, Hash, Eq, Clone)]
pub enum FileFormat {
  Csv {
    /// Delimiter to parse.
    delimiter: char,
    /// Quote to use.
    quote: char,
    /// Escape character to use.
    escape: Option<char>,
    /// Whether or not the file has a header line.
    header: bool,
  },
}

impl std::fmt::Display for ExtSource {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{self:?}")
  }
}

impl std::fmt::Display for FileFormat {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{self:?}")
  }
}

impl FromStr for Box<ExtSource> {
  type Err = ();
  fn from_str(_s: &str) -> Result<Self, Self::Err> {
    Err(())
  }
}
