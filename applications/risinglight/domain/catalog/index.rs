use crate::binder::IndexType;

use super::{ColumnId, IndexId, TableId};

/// The catalog of an index.
pub struct IndexCatalog {
  id: IndexId,
  name: String,
  table_id: TableId,
  column_idxs: Vec<ColumnId>,
  index_type: IndexType,
}

impl IndexCatalog {
  pub fn new(
    id: IndexId,
    name: String,
    table_id: TableId,
    column_idxs: Vec<ColumnId>,
    index_type: IndexType,
  ) -> Self {
    Self {
      id,
      name,
      table_id,
      column_idxs,
      index_type,
    }
  }

  pub fn table_id(&self) -> TableId {
    self.table_id
  }

  pub fn column_idxs(&self) -> &[ColumnId] {
    &self.column_idxs
  }

  pub fn id(&self) -> IndexId {
    self.id
  }

  pub fn name(&self) -> &str {
    &self.name
  }

  pub fn index_type(&self) -> IndexType {
    self.index_type.clone()
  }
}
