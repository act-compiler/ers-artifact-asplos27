#[cfg(feature = "dyn_decomp")]
use super::appliers::decomp;
use super::appliers::{CombineAlikeInputs, FuseCut, PermuteInput, ShannonCondense};
use crate::domain as lut;
use crate::domain::LutAnalysis;
use egg::{rewrite, Analysis, FromOp, Language, Pattern, Rewrite, Symbol};
use std::fmt::Display;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::{
  collections::HashMap,
  io::{BufRead, BufReader, Read},
};

/// Returns a list of structural mappings of logic functions to LUTs.
/// For example, MUXes are mapped to 3-LUTs and AND gates to 2-LUTs.
pub fn struct_lut_map<A>(bidirectional: bool) -> Vec<Rewrite<lut::LutLang, A>>
where
  A: Analysis<lut::LutLang> + std::default::Default,
{
  let mut rules: Vec<Rewrite<lut::LutLang, A>> = Vec::new();
  // Logic element conversions
  if bidirectional {
    rules.append(&mut rewrite!("nor2-conversion"; "(NOR ?a ?b)" <=> "(LUT 1 ?a ?b)"));
    rules.append(&mut rewrite!("and2-conversion"; "(AND ?a ?b)" <=> "(LUT 8 ?a ?b)"));
    rules.append(&mut rewrite!("xor2-conversion"; "(XOR ?a ?b)" <=> "(LUT 6 ?a ?b)"));
    rules.push(rewrite!("or2-conversion"; "(LUT 14 ?a ?b)" => "(NOT (NOR ?a ?b))"));
    rules.push(rewrite!("and-one-inv-conversion"; "(LUT 2 ?a ?b)" => "(AND (NOT ?a) ?b)"));
    rules.append(&mut rewrite!("xor2-nor-nand"; "(XOR ?a ?b)" <=> "(NOT (NOR (AND (NOT ?a) ?b) (AND (NOT ?b) ?a)))"));
    rules.append(
            &mut rewrite!("and-distributivity"; "(AND ?a (NOT (NOR ?b ?c)))" <=> "(NOT (NOR (AND ?a ?b) (AND ?a ?c)))"),
        );
    rules.append(
            &mut rewrite!("or-distributivity"; "(NOT (NOR ?a (AND ?b ?c)))" <=> "(AND (NOT (NOR ?a ?b)) (NOT (NOR ?a ?c)))"),
        );
    rules.append(
      &mut rewrite!("and-associativity"; "(AND (AND ?a ?b) ?c)" <=> "(AND ?a (AND ?b ?c))"),
    );
    rules.append(
            &mut rewrite!("or-associativity"; "(NOT (NOR ?a (NOT (NOR ?b ?c))))" <=> "(NOT (NOR (NOT (NOR ?a ?b)) ?c))"),
        );
    rules.append(&mut rewrite!("demorgan"; "(NOR ?a ?b)" <=> "(AND (NOT ?a) (NOT ?b))"));
  } else {
    rules.push(rewrite!("nor2-conversion"; "(NOR ?a ?b)" => "(LUT 1 ?a ?b)"));
    rules.push(rewrite!("and2-conversion"; "(AND ?a ?b)" => "(LUT 8 ?a ?b)"));
    rules.push(rewrite!("xor2-conversion"; "(XOR ?a ?b)" => "(LUT 6 ?a ?b)"));
  }

  rules.append(&mut rewrite!("inverter-conversion"; "(NOT ?a)" <=> "(LUT 1 ?a)"));
  // s? a : b
  rules.append(&mut rewrite!("mux2-1-conversion"; "(MUX ?s ?a ?b)" <=> "(LUT 202 ?s ?a ?b)"));

  rules
}

/// Move registers around LUTs
pub fn register_retiming<A>() -> Vec<Rewrite<lut::LutLang, A>>
where
  A: Analysis<lut::LutLang> + std::default::Default,
{
  let mut rules: Vec<Rewrite<lut::LutLang, A>> = Vec::new();
  // Logic element conversions
  rules.append(&mut rewrite!("lut1-retime"; "(LUT ?p (REG ?a ?clk ?ce ?rst))" <=> "(REG (LUT ?p ?a) ?clk ?ce ?rst)"));
  rules.append(
        &mut rewrite!("lut2-retime"; "(LUT ?p (REG ?a ?clk ?ce ?rst) (REG ?b ?clk ?ce ?rst))" <=> "(REG (LUT ?p ?a ?b) ?clk ?ce ?rst)"),
    );
  rules.append(
        &mut rewrite!("lut3-retime"; "(LUT ?p (REG ?a ?clk ?ce ?rst) (REG ?b ?clk ?ce ?rst) (REG ?c ?clk ?ce ?rst))" <=> "(REG (LUT ?p ?a ?b ?c) ?clk ?ce ?rst)"),
    );
  rules.append(
        &mut rewrite!("lut4-retime"; "(LUT ?p (REG ?a ?clk ?ce ?rst) (REG ?b ?clk ?ce ?rst) (REG ?c ?clk ?ce ?rst) (REG ?d ?clk ?ce ?rst))" <=> "(REG (LUT ?p ?a ?b ?c ?d) ?clk ?ce ?rst)"),
    );
  rules.append(
        &mut rewrite!("lut5-retime"; "(LUT ?p (REG ?a ?clk ?ce ?rst) (REG ?b ?clk ?ce ?rst) (REG ?c ?clk ?ce ?rst) (REG ?d ?clk ?ce ?rst) (REG ?e ?clk ?ce ?rst))" <=> "(REG (LUT ?p ?a ?b ?c ?d ?e) ?clk ?ce ?rst)"),
    );
  rules.append(
        &mut rewrite!("lut6-retime"; "(LUT ?p (REG ?a ?clk ?ce ?rst) (REG ?b ?clk ?ce ?rst) (REG ?c ?clk ?ce ?rst) (REG ?d ?clk ?ce ?rst) (REG ?e ?clk ?ce ?rst) (REG ?f ?clk ?ce ?rst))" <=> "(REG (LUT ?p ?a ?b ?c ?d ?e ?f) ?clk ?ce ?rst)"),
    );

  rules
}

/// Returns a list of rules for permuting inputs in LUTs. Each instance of these rules forms a group under composition (<https://en.wikipedia.org/wiki/Symmetric_group>).
/// Each of these groups have k-1 generators.
pub fn permute_groups() -> Vec<Rewrite<lut::LutLang, LutAnalysis>> {
  let mut rules: Vec<Rewrite<lut::LutLang, LutAnalysis>> = Vec::new();
  // LUT permutation groups
  rules.push(rewrite!("lut2-permute"; "(LUT ?p ?a ?b)" 
        => {PermuteInput::new(1, "?p".parse().unwrap(), vec!["?a".parse().unwrap(), "?b".parse().unwrap()])}));

  for i in 1..3 {
    let rname = format!("lut3-permute-{i}");
    rules.push(rewrite!(rname; "(LUT ?p ?a ?b ?c)" 
        => {PermuteInput::new(i, "?p".parse().unwrap(), vec!["?a".parse().unwrap(), "?b".parse().unwrap(), "?c".parse().unwrap()])}));
  }

  for i in 1..4 {
    let rname = format!("lut4-permute-{i}");
    rules.push(rewrite!(rname; "(LUT ?p ?a ?b ?c ?d)" 
        => {PermuteInput::new(i, "?p".parse().unwrap(), vec!["?a".parse().unwrap(), "?b".parse().unwrap(), "?c".parse().unwrap(), "?d".parse().unwrap()])}));
  }

  for i in 1..5 {
    let rname = format!("lut5-permute-{i}");
    rules.push(rewrite!(rname; "(LUT ?p ?a ?b ?c ?d ?e)" 
        => {PermuteInput::new(i, "?p".parse().unwrap(), vec!["?a".parse().unwrap(), "?b".parse().unwrap(), "?c".parse().unwrap(), "?d".parse().unwrap(), "?e".parse().unwrap()])}));
  }

  for i in 1..6 {
    let rname = format!("lut6-permute-{i}");
    rules.push(rewrite!(rname; "(LUT ?p ?a ?b ?c ?d ?e ?f)" 
        => {PermuteInput::new(i, "?p".parse().unwrap(), vec!["?a".parse().unwrap(), "?b".parse().unwrap(), "?c".parse().unwrap(), "?d".parse().unwrap(), "?e".parse().unwrap(), "?f".parse().unwrap()])}));
  }

  rules
}

/// Condenses two cofactors along a single boolean term into one combined function
pub fn condense_cofactors() -> Vec<Rewrite<lut::LutLang, LutAnalysis>> {
  let mut rules: Vec<Rewrite<lut::LutLang, LutAnalysis>> = Vec::new();

  // Condense Shannon expansion
  // TODO(matth2k): Rewrite these in terms of LUTs
  rules.push(rewrite!("mux-make-disjoint-or"; "(LUT 202 ?s true ?a)" => "(LUT 14 ?s ?a)"));
  rules.push(rewrite!("mux-make-disjoint-or-not"; "(LUT 202 ?s ?a true)" => "(LUT 14 (LUT 8 ?s ?a) (LUT 1 ?s))"));
  rules.push(rewrite!("mux-make-disjoint-and"; "(LUT 202 ?s ?a false)" => "(LUT 8 ?s ?a)"));
  rules.push(rewrite!("mux-make-disjoint-and-not"; "(LUT 202 ?s false ?a)" => "(LUT 2 ?s ?a)"));
  rules.push(rewrite!("mux-make-disjoint-xor"; "(LUT 202 ?s (NOT ?a) ?a)" => "(LUT 6 ?s ?a)"));
  rules.push(rewrite!("mux-make-disjoint-xnor"; "(LUT 202 ?s ?a (NOT ?a))" => "(LUT 9 ?s ?a)"));
  rules.push(rewrite!("lut2-shannon-condense"; "(LUT 202 ?s (LUT ?p ?a ?b) (LUT ?q ?a ?b))" => {ShannonCondense::new("?s".parse().unwrap(), "?p".parse().unwrap(), "?q".parse().unwrap(), vec!["?a".parse().unwrap(), "?b".parse().unwrap()])}));
  rules.push(rewrite!("lut3-shannon-condense"; "(LUT 202 ?s (LUT ?p ?a ?b ?c) (LUT ?q ?a ?b ?c))" => {ShannonCondense::new("?s".parse().unwrap(), "?p".parse().unwrap(), "?q".parse().unwrap(), vec!["?a".parse().unwrap(), "?b".parse().unwrap(), "?c".parse().unwrap()])}));
  rules.push(rewrite!("lut4-shannon-condense"; "(LUT 202 ?s (LUT ?p ?a ?b ?c ?d) (LUT ?q ?a ?b ?c ?d))" => {ShannonCondense::new("?s".parse().unwrap(), "?p".parse().unwrap(), "?q".parse().unwrap(), vec!["?a".parse().unwrap(), "?b".parse().unwrap(), "?c".parse().unwrap(), "?d".parse().unwrap()])}));
  rules.push(rewrite!("lut5-shannon-condense"; "(LUT 202 ?s (LUT ?p ?a ?b ?c ?d ?e) (LUT ?q ?a ?b ?c ?d ?e))" => {ShannonCondense::new("?s".parse().unwrap(), "?p".parse().unwrap(), "?q".parse().unwrap(), vec!["?a".parse().unwrap(), "?b".parse().unwrap(), "?c".parse().unwrap(), "?d".parse().unwrap(), "?e".parse().unwrap()])}));

  rules
}

fn p_q_cut_fuse(p: usize, q: usize) -> Rewrite<lut::LutLang, LutAnalysis> {
  assert!(p <= lut::LutLang::MAX_LUT_SIZE);
  assert!(q <= lut::LutLang::MAX_LUT_SIZE);
  let mut pi: Vec<String> = Vec::new();
  let mut qi: Vec<String> = Vec::new();
  for i in 0..p {
    pi.push(format!("?p{i}"));
  }
  for i in 0..q {
    qi.push(format!("?q{i}"));
  }
  let pattern: Pattern<lut::LutLang> =
    format!("(LUT ?pp {} (LUT ?qp {}))", pi.join(" "), qi.join(" "))
      .parse()
      .unwrap();
  let applier = FuseCut::new(
    "?pp".parse().unwrap(),
    pi.iter().map(|f| f.parse().unwrap()).collect(),
    "?qp".parse().unwrap(),
    qi.iter().map(|f| f.parse().unwrap()).collect(),
  );
  rewrite!(format!("lut{}-{}-fuse", p + 1, q); pattern => applier)
}

/// Generally condenses a k-Cut to a single LUT. This rule works even when inputs are not mutually-exclusive.
/// When k > 6, the rule does no rewriting (instead of crashing).
pub fn general_cut_fusion() -> Vec<Rewrite<lut::LutLang, LutAnalysis>> {
  let mut rules: Vec<Rewrite<lut::LutLang, LutAnalysis>> = Vec::new();
  // LUT fuse inputs (exclusive or not, sometimes the opposite of DSD)
  for p in 0..6 {
    for q in 1..6 {
      rules.push(p_q_cut_fuse(p, q));
    }
  }

  rules
}

/// Returns a list of rules for evaluating constant LUTs
pub fn constant_luts<A>() -> Vec<Rewrite<lut::LutLang, A>>
where
  A: Analysis<lut::LutLang>,
{
  let mut rules: Vec<Rewrite<lut::LutLang, A>> = Vec::new();
  // LUT fuse inputs (exclusive or not, sometimes the opposite of DSD)
  for k in 2..7 {
    let mask = if k < 6 { (1 << (1 << k)) - 1 } else { u64::MAX };
    let vars = (0..k).map(|i| format!("?v{i}")).collect::<Vec<String>>();
    let pattern_true: Pattern<lut::LutLang> = format!("(LUT {} {})", mask, vars.join(" "))
      .parse()
      .unwrap();
    let pattern_false: Pattern<lut::LutLang> =
      format!("(LUT 0 {})", vars.join(" ")).parse().unwrap();
    let rname_true = format!("lut{k}-const-true");
    let rname_false = format!("lut{k}-const-false");
    rules.push(rewrite!(rname_true; pattern_true => "true"));
    rules.push(rewrite!(rname_false; pattern_false => "false"));
  }

  rules
}

/// Known decompositions of LUTs based on disjoint support decompositions
pub fn known_decompositions() -> Vec<Rewrite<lut::LutLang, LutAnalysis>> {
  let mut rules: Vec<Rewrite<lut::LutLang, LutAnalysis>> = Vec::new();
  // https://people.eecs.berkeley.edu/~alanmi/publications/2008/iccad08_lp.pdf
  // Boolean Factoring and Decomposition of Logic Networks
  rules.push(rewrite!("mux4-1-dsd"; "(LUT 18374951396690406058 ?s1 ?s0 ?a ?b ?c ?d)" => "(LUT 51952 ?s1 (LUT 61642 ?s1 ?s0 ?c ?d) ?a ?b)"));
  rules
}

/// Find dynamic decompositions of LUTs at runtime.
/// Finds compositions in any variable order when `any_order` is true
#[cfg(feature = "dyn_decomp")]
pub fn dyn_decompositions(any_order: bool) -> Vec<Rewrite<lut::LutLang, LutAnalysis>> {
  let mut rules: Vec<Rewrite<lut::LutLang, LutAnalysis>> = Vec::new();
  rules
    .push(rewrite!("mux-expand"; "(LUT 202 ?s ?a ?b)" => "(LUT 14 (LUT 8 ?s ?a) (LUT 2 ?s ?b))"));
  rules.push(rewrite!("lut3-shannon-expand"; "(LUT ?p ?a ?b ?c)" => {decomp::ShannonExpand::new("?p".parse().unwrap(), vec!["?a".parse().unwrap(), "?b".parse().unwrap(), "?c".parse().unwrap()], any_order)}));
  rules.push(rewrite!("lut4-shannon-expand"; "(LUT ?p ?a ?b ?c ?d)" => {decomp::ShannonExpand::new("?p".parse().unwrap(), vec!["?a".parse().unwrap(), "?b".parse().unwrap(), "?c".parse().unwrap(), "?d".parse().unwrap()], any_order)}));
  rules.push(rewrite!("lut5-shannon-expand"; "(LUT ?p ?a ?b ?c ?d ?e)" => {decomp::ShannonExpand::new("?p".parse().unwrap(), vec!["?a".parse().unwrap(), "?b".parse().unwrap(), "?c".parse().unwrap(), "?d".parse().unwrap(), "?e".parse().unwrap()], any_order)}));
  rules.push(rewrite!("lut6-shannon-expand"; "(LUT ?p ?a ?b ?c ?d ?e ?f)" => {decomp::ShannonExpand::new("?p".parse().unwrap(), vec!["?a".parse().unwrap(), "?b".parse().unwrap(), "?c".parse().unwrap(), "?d".parse().unwrap(), "?e".parse().unwrap(), "?f".parse().unwrap()], any_order)}));
  rules
}

/// Canonicalizes LUTs with redundant inputs
pub fn redundant_inputs() -> Vec<Rewrite<lut::LutLang, LutAnalysis>> {
  let mut rules: Vec<Rewrite<lut::LutLang, LutAnalysis>> = Vec::new();
  rules.push(rewrite!("lut3-redundant-mux"; "(LUT 202 ?s ?a ?a)" => "?a"));
  rules.push(rewrite!("lut2-redundant"; "(LUT ?p ?a ?a)" => {CombineAlikeInputs::new("?p".parse().unwrap(), vec!["?a".parse().unwrap(), "?a".parse().unwrap()])}));
  rules.push(rewrite!("lut3-redundant"; "(LUT ?p ?a ?b ?b)" => {CombineAlikeInputs::new("?p".parse().unwrap(), vec!["?a".parse().unwrap(), "?b".parse().unwrap(), "?b".parse().unwrap()])}));
  rules.push(rewrite!("lut4-redundant"; "(LUT ?p ?a ?b ?c ?c)" => {CombineAlikeInputs::new("?p".parse().unwrap(), vec!["?a".parse().unwrap(), "?b".parse().unwrap(), "?c".parse().unwrap(), "?c".parse().unwrap()])}));
  rules.push(rewrite!("lut5-redundant"; "(LUT ?p ?a ?b ?c ?d ?d)" => {CombineAlikeInputs::new("?p".parse().unwrap(), vec!["?a".parse().unwrap(), "?b".parse().unwrap(), "?c".parse().unwrap(), "?d".parse().unwrap(), "?d".parse().unwrap()])}));
  rules.push(rewrite!("lut6-redundant"; "(LUT ?p ?a ?b ?c ?d ?e ?e)" => {CombineAlikeInputs::new("?p".parse().unwrap(), vec!["?a".parse().unwrap(), "?b".parse().unwrap(), "?c".parse().unwrap(), "?d".parse().unwrap(), "?e".parse().unwrap(), "?e".parse().unwrap()])}));

  rules
}

/// Returns a list of all static LUT rewrite rules
/// `bidirectional` determines if gates are inserted for 2-LUTs
pub fn all_static_rules(bidirectional: bool) -> Vec<Rewrite<lut::LutLang, LutAnalysis>> {
  let mut rules: Vec<Rewrite<lut::LutLang, LutAnalysis>> = Vec::new();

  // Structural mappings of gates to LUTs
  rules.append(&mut struct_lut_map(bidirectional));

  // Evaluate constant programs
  rules.append(&mut constant_luts());

  // Evaluate constant inputs (impl as modify-analysis for multi-input cases)
  rules.push(rewrite!("lut1-const-false"; "(LUT 0 ?a)" => "false"));
  rules.push(rewrite!("lut1-const-true"; "(LUT 3 ?a)" => "true"));
  rules.push(rewrite!("lut1-const-id"; "(LUT 2 ?a)" => "?a"));
  rules.push(rewrite!("lut2-invariant"; "(LUT 12 ?a ?b)" => "(LUT 2 ?a)"));
  rules.push(rewrite!("lut1-const-true-inv"; "(LUT 1 false)" => "true"));
  rules.push(rewrite!("lut1-const-false-inv"; "(LUT 1 true)" => "false"));
  rules.push(rewrite!("double-complement"; "(NOT (NOT ?a))" => "?a"));

  // Remove redundant inputs
  rules.append(&mut redundant_inputs());

  // TODO: DSD an input 6-LUT into two 4-LUTs
  // DSD with one shared variable: an k-LUT (k even) into two (N/2 + 1)-LUTS

  // LUT permutation groups
  rules.append(&mut permute_groups());

  // Condense cofactors and general cuts
  rules.append(&mut condense_cofactors());
  rules.append(&mut general_cut_fusion());

  // Compile-time decompositions
  rules.append(&mut known_decompositions());

  // LUT fuse non-mutually exclusive inputs (hard, opposite of DSD)
  rules
}
