mod rules;

use crate::domain::Rewrite;

pub fn rules_for(bench: &str) -> Vec<Rewrite> {
  if bench.ends_with("_map") {
    mapped_rules()
  } else {
    plain_rules()
  }
}

fn mapped_rules() -> Vec<Rewrite> {
  let mut rules = rules::make_rules1_map();
  rules.extend(rules::make_rules2_map());
  rules.extend(rules::make_rules3_map());
  rules
}

fn plain_rules() -> Vec<Rewrite> {
  let mut rules = rules::make_rules1();
  rules.extend(rules::make_rules2());
  rules.extend(rules::make_rules3());
  rules
}
