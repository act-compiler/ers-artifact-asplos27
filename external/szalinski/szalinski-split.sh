#!/bin/bash
# Slice uwplse/szalinski src/{cad,num,permute,rules,solve,eval}.rs into
# applications/szalinski/{domain,ruleset/szalinski,runner/prepare}/.
# Usage: szalinski-split.sh <szalinski checkout root> <applications/szalinski root>
set -euo pipefail

up="$1"
app="$2"
src="${up}/src"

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

# Line ranges in szalinski@9ce7acc src/:
#   cad.rs:13..16       EGraph/Rewrite/Cost/EClass aliases
#   cad.rs:20..106      ListVar, BlackBox, define_language! Cad
#   cad.rs:108..263     MetaAnalysis, Meta, eval, impl Analysis<Cad>
#   cad.rs:265..312     CostFn
#   num.rs:9..112       Num, its conversions and unify_close_nums
#   permute.rs:4..93    Permutation and Partitioning
#   rules.rs:15..40     is_not_zero / is_eq / is_pos searcher conditions
#   rules.rs:42..413    pre_rules and rules
#   rules.rs:415..985   get_float through Flatten: the 6 Appliers and their helpers
#   solve.rs:15..$      the affine-formula solver, minus its import header
#   eval.rs:17..187     remove_empty and its two accessors

# Every sz_param! site becomes the const its sz_params entry sets.

# -- domain/language.rs -------------------------------------------------------
# cad.rs's Cad, num.rs's Num, permute.rs's Permutation/Partitioning.
{
  cat <<'RS'
use std::fmt;
use std::str::FromStr;

use egg::{define_language, Id, Language};
use log::{debug, info};

use super::utils::EGraph;

pub type Vec3 = (Num, Num, Num);

RS
  extract 20 106 "${src}/cad.rs"
  echo
  extract 9 112 "${src}/num.rs" |
    sed -e 's/^sz_param!(ABS_EPSILON: f64 = 0.0001);$/const ABS_EPSILON: \&f64 = \&0.0001;/' \
      -e 's/^sz_param!(REL_EPSILON: f64 = 0.0001);$/const REL_EPSILON: \&f64 = \&0.0001;/'
  echo
  extract 4 93 "${src}/permute.rs"
} >"${app}/domain/language.rs"

# -- domain/analysis.rs --------------------------------------------------------
# cad.rs's MetaAnalysis; the derive gains Clone.
{
  cat <<'RS'
use egg::{Analysis, CostFunction, DidMerge, Id, Language};

use super::cost::CostFn;
use super::language::{num, Cad};
use super::utils::{Cost, EGraph};

RS
  extract 108 263 "${src}/cad.rs" |
    sed '1s/^#\[derive(Debug, Default)\]$/#[derive(Debug, Default, Clone)]/'
} >"${app}/domain/analysis.rs"

# -- domain/cost.rs ------------------------------------------------------------
# cad.rs's CostFn, minus println_cad.
{
  cat <<'RS'
use egg::{Id, Language};

use super::language::Cad;
use super::utils::Cost;

RS
  extract 265 312 "${src}/cad.rs"
} >"${app}/domain/cost.rs"

# -- domain/utils.rs -----------------------------------------------------------
# cad.rs's alias block, minus the unused EClass.
{
  cat <<'RS'
use super::analysis::MetaAnalysis;
use super::language::Cad;

RS
  extract 13 16 "${src}/cad.rs" | grep -v '^pub type EClass'
} >"${app}/domain/utils.rs"

# -- ruleset/szalinski/appliers.rs ---------------------------------------------
# rules.rs's searcher conditions and 6 Appliers; both gain pub(super).
{
  cat <<'RS'
use std::{fmt::Debug, hash::Hash, mem::discriminant};

use indexmap::{IndexMap, IndexSet};
use itertools::Itertools;
use log::warn;

use egg::{Applier, ConditionEqual, Id, Language, Pattern, PatternAst, Subst, Symbol, Var};

use crate::domain::{num, Cad, EGraph, MetaAnalysis, Num, Partitioning, Permutation, Vec3};

RS
  extract 15 40 "${src}/rules.rs"
  echo
  extract 415 985 "${src}/rules.rs"
} | sed \
  -e 's/^fn \(is_not_zero\|is_eq\|is_pos\)(/pub(super) fn \1(/' \
  -e 's/^\([[:space:]]*\)sz_param!(PARTITIONING: bool);$/\1const PARTITIONING: \&bool = \&true;/' \
  -e 's/^\([[:space:]]*\)sz_param!(PARTITIONING_MAX: usize);$/\1const PARTITIONING_MAX: \&usize = \&5;/' \
  -e 's/^sz_param!(AFFINE_SIGNATURE_MAX_LEN: usize);$/const AFFINE_SIGNATURE_MAX_LEN: usize = 10;/' \
  -e 's/^sz_param!(STRUCTURE_MATCH_LIMIT: usize);$/const STRUCTURE_MATCH_LIMIT: \&usize = \&1000;/' \
  -e 's/crate::solve::solve/super::solve::solve/' |
  awk '
    /^struct (ListApplier|SortApplier|PartApplier|UnpartApplier|SortUnpartApplier|Flatten) \{$/ {
      print "pub(super) " $0; in_struct = 1; next
    }
    in_struct && /^\}$/ { in_struct = 0; print; next }
    in_struct { sub(/^[[:space:]]*/, "&pub(super) "); print; next }
    { print }
  ' >"${app}/ruleset/szalinski/appliers.rs"

# -- ruleset/szalinski/rules.rs ------------------------------------------------
# rules.rs's rule builders; SUSPECT_RULES becomes a false const.
{
  cat <<'RS'
use egg::{rewrite as rw, Pattern};
use log::info;

use super::appliers::{
  is_eq, is_not_zero, is_pos, Flatten, ListApplier, PartApplier, SortApplier, SortUnpartApplier,
  UnpartApplier,
};
use crate::domain::{Cad, Rewrite};

RS
  extract 42 413 "${src}/rules.rs" |
    sed -e 's/^\([[:space:]]*\)sz_param!(CAD_IDENTS: bool);$/\1const CAD_IDENTS: \&bool = \&true;/' \
      -e 's/^\([[:space:]]*\)sz_param!(INV_TRANS: bool);$/\1const INV_TRANS: \&bool = \&true;/' \
      -e 's/^\([[:space:]]*\)if std::env::var("SUSPECT_RULES") == Ok("1".into()) {$/\1const SUSPECT_RULES: bool = false;\n\1if SUSPECT_RULES {/'
} >"${app}/ruleset/szalinski/rules.rs"

# -- ruleset/szalinski/solve.rs ------------------------------------------------
# Upstream solve.rs, minus its import header.
{
  cat <<'RS'
use std::f64::consts;

use log::debug;

use indexmap::{indexset, IndexMap};

use egg::Id;

use crate::domain::{Cad, EGraph, ListVar as LV, Num, Permutation, Vec3};

RS
  extract 15 '$' "${src}/solve.rs" |
    sed 's/^sz_param!(SOLVE_ROUND: f64 = 0.01);$/const SOLVE_ROUND: \&f64 = \&0.01;/'
} >"${app}/ruleset/szalinski/solve.rs"

# -- runner/prepare/eval.rs ----------------------------------------------------
# eval.rs's remove_empty and its accessors, the input path optimize.rs runs first.
# The rest of eval.rs is the CSG evaluator and Scad, unreached here.
{
  cat <<'RS'
use egg::{Id, Language, RecExpr};

use crate::domain::Cad;

RS
  extract 17 187 "${src}/eval.rs"
} >"${app}/runner/prepare/eval.rs"
