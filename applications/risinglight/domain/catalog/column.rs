use serde::{Deserialize, Serialize};

use crate::types::DataType;

use super::ColumnId;

/// A descriptor of a column.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ColumnDesc {
  name: String,
  data_type: DataType,
  is_nullable: bool,
  is_primary: bool,
}

impl ColumnDesc {
  pub fn new(name: impl Into<String>, datatype: DataType, is_nullable: bool) -> Self {
    ColumnDesc {
      name: name.into(),
      data_type: datatype,
      is_nullable,
      is_primary: false,
    }
  }

  pub fn set_primary(&mut self, is_primary: bool) {
    self.is_primary = is_primary;
  }

  pub fn is_primary(&self) -> bool {
    self.is_primary
  }

  pub fn set_nullable(&mut self, is_nullable: bool) {
    self.is_nullable = is_nullable;
  }

  pub fn is_nullable(&self) -> bool {
    self.is_nullable
  }

  pub fn data_type(&self) -> &DataType {
    &self.data_type
  }

  pub fn name(&self) -> &str {
    &self.name
  }
}

/// The catalog of a column.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ColumnCatalog {
  id: ColumnId,
  desc: ColumnDesc,
}

impl ColumnCatalog {
  pub fn new(id: ColumnId, desc: ColumnDesc) -> ColumnCatalog {
    ColumnCatalog { id, desc }
  }

  pub fn id(&self) -> ColumnId {
    self.id
  }

  pub fn set_id(&mut self, id: ColumnId) {
    self.id = id
  }

  pub fn name(&self) -> &str {
    &self.desc.name
  }

  pub fn desc(&self) -> &ColumnDesc {
    &self.desc
  }

  pub fn data_type(&self) -> DataType {
    self.desc.data_type.clone()
  }

  pub fn set_primary(&mut self, is_primary: bool) {
    self.desc.set_primary(is_primary);
  }

  pub fn is_primary(&self) -> bool {
    self.desc.is_primary()
  }

  pub fn set_nullable(&mut self, is_nullable: bool) {
    self.desc.set_nullable(is_nullable);
  }

  pub fn is_nullable(&self) -> bool {
    self.desc.is_nullable()
  }
}
