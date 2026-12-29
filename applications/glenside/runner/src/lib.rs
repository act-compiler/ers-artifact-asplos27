#[path = "../../domain/mod.rs"]
pub mod domain;
// The domain refers to `crate::language`.
pub use domain as language;

#[path = "../../ruleset/glenside/mod.rs"]
pub mod ruleset;

#[path = "../../app.rs"]
pub mod app;
