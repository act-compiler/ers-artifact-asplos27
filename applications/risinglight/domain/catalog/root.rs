use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::binder::IndexType;
use crate::domain::RecExpr;
use crate::types::DataType;

use super::{
  CatalogError, ColumnCatalog, ColumnId, ColumnRefId, FunctionCatalog, IndexCatalog, IndexId,
  SchemaCatalog, SchemaId, TableCatalog, TableId, TableRefId,
};

/// The root of all catalogs.
pub struct RootCatalog {
  inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
  schema_idxs: HashMap<String, SchemaId>,
  schemas: HashMap<SchemaId, SchemaCatalog>,
  next_schema_id: SchemaId,
}

impl Default for RootCatalog {
  fn default() -> Self {
    Self::new()
  }
}

impl RootCatalog {
  pub fn new() -> RootCatalog {
    let mut inner = Inner::default();
    inner.add_schema(Self::DEFAULT_SCHEMA_NAME.into()).unwrap();
    RootCatalog {
      inner: Mutex::new(inner),
    }
  }

  pub fn all_schemas(&self) -> HashMap<SchemaId, SchemaCatalog> {
    let inner = self.inner.lock().unwrap();
    inner.schemas.clone()
  }

  pub fn get_schema_id_by_name(&self, name: &str) -> Option<SchemaId> {
    let inner = self.inner.lock().unwrap();
    inner.schema_idxs.get(name).cloned()
  }

  pub fn get_schema_by_id(&self, schema_id: SchemaId) -> Option<SchemaCatalog> {
    let inner = self.inner.lock().unwrap();
    inner.schemas.get(&schema_id).cloned()
  }

  pub fn get_schema_by_name(&self, name: &str) -> Option<SchemaCatalog> {
    let inner = self.inner.lock().unwrap();
    let id = inner.schema_idxs.get(name)?;
    inner.schemas.get(id).cloned()
  }

  pub fn get_table(&self, table_ref_id: &TableRefId) -> Option<Arc<TableCatalog>> {
    let schema = self.get_schema_by_id(table_ref_id.schema_id)?;
    schema.get_table_by_id(table_ref_id.table_id)
  }

  pub fn get_table_by_name(&self, name: &str) -> Option<Arc<TableCatalog>> {
    let name = name.to_lowercase();
    let (schema_name, table_name) = split_name(&name)?;
    let ref_id = self.get_table_id_by_name(schema_name, table_name)?;
    self.get_table(&ref_id)
  }

  pub fn get_column(&self, column_ref_id: &ColumnRefId) -> Option<ColumnCatalog> {
    self
      .get_table(&column_ref_id.table())?
      .get_column_by_id(column_ref_id.column_id)
  }

  pub fn add_table(
    &self,
    schema_id: SchemaId,
    name: String,
    columns: Vec<ColumnCatalog>,
    ordered_pk_ids: Vec<ColumnId>,
  ) -> Result<TableId, CatalogError> {
    let mut inner = self.inner.lock().unwrap();
    let schema = inner.schemas.get_mut(&schema_id).unwrap();
    schema.add_table(name, columns, ordered_pk_ids)
  }

  pub fn add_view(
    &self,
    schema_id: SchemaId,
    name: String,
    columns: Vec<ColumnCatalog>,
    query: RecExpr,
  ) -> Result<TableId, CatalogError> {
    let mut inner = self.inner.lock().unwrap();
    let schema = inner.schemas.get_mut(&schema_id).unwrap();
    schema.add_view(name, columns, query)
  }

  pub fn add_index(
    &self,
    schema_id: SchemaId,
    index_name: String,
    table_id: TableId,
    column_idxs: &[ColumnId],
    index_type: &IndexType,
  ) -> Result<IndexId, CatalogError> {
    let mut inner = self.inner.lock().unwrap();
    let schema = inner.schemas.get_mut(&schema_id).unwrap();
    schema.add_index(index_name, table_id, column_idxs.to_vec(), index_type)
  }

  pub fn get_index_on_table(&self, schema_id: SchemaId, table_id: TableId) -> Vec<IndexId> {
    let mut inner = self.inner.lock().unwrap();
    let schema = inner.schemas.get_mut(&schema_id).unwrap();
    schema.get_indexes_on_table(table_id)
  }

  pub fn get_index_by_id(
    &self,
    schema_id: SchemaId,
    index_id: IndexId,
  ) -> Option<Arc<IndexCatalog>> {
    let mut inner = self.inner.lock().unwrap();
    let schema = inner.schemas.get_mut(&schema_id).unwrap();
    schema.get_index_by_id(index_id)
  }

  pub fn drop_table(&self, table_ref_id: TableRefId) {
    let mut inner = self.inner.lock().unwrap();
    let schema = inner.schemas.get_mut(&table_ref_id.schema_id).unwrap();
    schema.delete_table(table_ref_id.table_id);
  }

  pub fn get_table_id_by_name(&self, schema_name: &str, table_name: &str) -> Option<TableRefId> {
    let schema = self.get_schema_by_name(schema_name)?;
    let table = schema.get_table_by_name(table_name)?;

    Some(TableRefId {
      schema_id: schema.id(),
      table_id: table.id(),
    })
  }

  pub fn get_function_by_name(
    &self,
    schema_name: &str,
    function_name: &str,
  ) -> Option<Arc<FunctionCatalog>> {
    let schema = self.get_schema_by_name(schema_name)?;
    schema.get_function_by_name(function_name)
  }

  #[allow(clippy::too_many_arguments)]
  pub fn create_function(
    &self,
    schema_name: String,
    name: String,
    arg_types: Vec<DataType>,
    arg_names: Vec<String>,
    return_type: DataType,
    language: String,
    body: String,
  ) {
    let schema_idx = self.get_schema_id_by_name(&schema_name).unwrap();
    let mut inner = self.inner.lock().unwrap();
    let schema = inner.schemas.get_mut(&schema_idx).unwrap();
    schema.create_function(name, arg_types, arg_names, return_type, language, body);
  }

  pub const DEFAULT_SCHEMA_NAME: &'static str = "postgres";
}

impl Inner {
  fn add_schema(&mut self, name: String) -> Result<SchemaId, CatalogError> {
    if self.schema_idxs.contains_key(&name) {
      return Err(CatalogError::Duplicated("schema", name));
    }
    let schema_id = self.next_schema_id;
    self.next_schema_id += 1;
    let schema_catalog = SchemaCatalog::new(schema_id, name.clone());
    self.schema_idxs.insert(name, schema_id);
    self.schemas.insert(schema_id, schema_catalog);
    Ok(schema_id)
  }
}

fn split_name(name: &str) -> Option<(&str, &str)> {
  match name.split('.').collect::<Vec<&str>>()[..] {
    [table] => Some((RootCatalog::DEFAULT_SCHEMA_NAME, table)),
    [schema, table] => Some((schema, table)),
    _ => None,
  }
}
