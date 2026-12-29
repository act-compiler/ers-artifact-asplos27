// The domain refers to these modules at the crate root.

#[path = "../../domain/types/mod.rs"]
pub mod types;

#[path = "../../domain/catalog/mod.rs"]
pub mod catalog;

#[path = "../../domain/storage.rs"]
pub mod storage;

#[path = "../../domain/binder.rs"]
pub mod binder;

#[path = "../../domain/mod.rs"]
pub mod domain;

#[path = "../../ruleset/risinglight/mod.rs"]
pub mod ruleset;

#[path = "../optimizer/mod.rs"]
pub mod optimizer;

pub mod bench;

#[path = "../../app.rs"]
pub mod app;
