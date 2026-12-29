#!/bin/bash
# Slice Yu-Maryland/BoolE src/ into applications/boole/{domain,ruleset/boole}/.
# Usage: boole-split.sh <BoolE checkout root> <applications/boole root>
set -euo pipefail

up="$1"
app="$2"
srcdir="${up}/src"

extract() { # $1 start, $2 end, $3 file
  local n
  n=$(sed -n "$1,$2p" "$3" | awk 'END{print NR}')
  if [[ "$2" == '$' ]]; then
    [[ "$n" -gt 0 ]] || {
      echo "extract $1,\$ $3: got 0 lines" >&2
      exit 1
    }
  else
    [[ "$n" -eq $(($2 - $1 + 1)) ]] || {
      echo "extract $1,$2 $3: got $n lines, want $(($2 - $1 + 1))" >&2
      exit 1
    }
  fi
  sed -n "$1,$2p" "$3"
}

# Line ranges in BoolE@d6680f2 src/:
#   language.rs:6..26      define_language! SimpleLanguage enum
#   language.rs:28..48     convert_to_simple_language_enum
#   rule1.rs:4..32         make_rules1_map
#   rule1.rs:34..47        make_rules1
#   static_rules.rs:10..18 make_rules2_map
#   static_rules.rs:20..29 make_rules2
#   static_rules.rs:31..61 make_rules3_map
#   static_rules.rs:63..72 make_rules3
#   lib.rs:18..80          topological_sort_or_cycle
#   lib.rs:83..118         find_cycle
#   lib.rs:120..146        dfs
#   lib.rs:148..165        construct_cycle
#   lib.rs:337..412        parse_graph_w_bench

# -- domain/language.rs -------------------------------------------------------
# The serde derive is dropped; it needs egg's serde-1 feature, unused here.
{
  cat <<'RS'
use egg::*;

RS
  extract 6 26 "${srcdir}/language.rs" | sed '/#\[derive(serde::Serialize)\]/d'
  echo
  extract 28 48 "${srcdir}/language.rs"
} >"${app}/domain/language.rs"

# -- ruleset/boole/rules.rs ----------------------------------------------------
# Upstream's six stage sets; ruleset/boole/mod.rs unions them per bench family.
# The sed retypes to Vec<Rewrite>; the awk renames the five rules upstream all
# calls "CUSTOM_RULE", renamed here in upstream source order.
{
  cat <<'RS'
use crate::domain::Rewrite;
use egg::rewrite;

RS
  extract 4 32 "${srcdir}/rule1.rs"
  echo
  extract 34 47 "${srcdir}/rule1.rs"
  echo
  extract 10 18 "${srcdir}/static_rules.rs"
  echo
  extract 20 29 "${srcdir}/static_rules.rs"
  echo
  extract 31 61 "${srcdir}/static_rules.rs" |
    awk -v names="MAJ3_CUSTOM_1 MAJ3_CUSTOM_2 MAJ3_CUSTOM_3 XOR3_CUSTOM_1 XOR3_CUSTOM_2" '
      BEGIN { split(names, nm, " ") }
      /^ *rewrite!\("CUSTOM_RULE"/ { sub(/"CUSTOM_RULE"/, "\"" nm[++i] "\"") }
      { print }'
  echo
  extract 63 72 "${srcdir}/static_rules.rs"
} | sed 's/Vec<Rewrite<SimpleLanguage, ()>>/Vec<Rewrite>/' >"${app}/ruleset/boole/rules.rs"

# -- domain/utils.rs -----------------------------------------------------------
# Our EGraph/Rewrite aliases, then upstream lib.rs's .bench reader verbatim.
# The sed renames a non-snake-case binding rustc would flag.
{
  cat <<'RS'
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::io::{self, BufRead, BufReader};

use indexmap::IndexSet;

use super::analysis::BooleAnalysis;
use super::language::SimpleLanguage;

pub type EGraph = egg::EGraph<SimpleLanguage, BooleAnalysis>;
pub type Rewrite = egg::Rewrite<SimpleLanguage, BooleAnalysis>;

RS
  extract 18 80 "${srcdir}/lib.rs"
  echo
  extract 83 118 "${srcdir}/lib.rs"
  echo
  extract 120 146 "${srcdir}/lib.rs"
  echo
  extract 148 165 "${srcdir}/lib.rs"
  echo
  extract 337 412 "${srcdir}/lib.rs"
} | sed 's/Map_Edge_OutputNode/map_edge_output_node/g' >"${app}/domain/utils.rs"

# bench/ regeneration lives in copy.sh under --include-bench.
