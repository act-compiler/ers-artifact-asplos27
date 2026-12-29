use super::analysis::MyAnalysis;
use super::language::Language;

pub type EGraph = egg::EGraph<Language, MyAnalysis>;
pub type Rewrite = egg::Rewrite<Language, MyAnalysis>;
