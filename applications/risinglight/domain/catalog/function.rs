use crate::types::DataType;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct FunctionCatalog {
  pub name: String,
  pub arg_types: Vec<DataType>,
  pub arg_names: Vec<String>,
  pub return_type: DataType,
  pub language: String,
  pub body: String,
}
