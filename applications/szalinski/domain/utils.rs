use super::analysis::MetaAnalysis;
use super::language::Cad;

pub type EGraph = egg::EGraph<Cad, MetaAnalysis>;
pub type Rewrite = egg::Rewrite<Cad, MetaAnalysis>;
pub type Cost = f64;
