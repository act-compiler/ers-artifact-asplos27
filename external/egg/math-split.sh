#!/bin/bash
# Slice egg tests/math.rs into applications/math/{domain,ruleset/math}/.
# Usage: math-split.sh <math.rs> <applications/math root>
set -euo pipefail

src="$1"
app="$2"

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

# Line ranges in egg@v0.9.5 tests/math.rs:
#   7         Constant typedef
#   9..28     define_language! enum Math
#   30..46    MathCostFn + CostFunction impl
#   48..105   #[derive(Default)] ConstantFold + Analysis<Math> impl
#   107..144  is_const_or_distinct_var / is_const / is_sym / is_not_zero
#   146..211  rules()

{
  cat <<'RS'
use egg::{define_language, Id, Symbol};
use ordered_float::NotNan;

RS
  extract 7 7 "${src}"
  echo
  extract 9 28 "${src}"
} >"${app}/domain/language.rs"

{
  cat <<'RS'
use egg::{merge_option, Analysis, DidMerge, Id, Language, PatternAst};
use ordered_float::NotNan;

use super::language::{Constant, Math};
use super::utils::EGraph;

RS
  extract 48 105 "${src}"
} >"${app}/domain/analysis.rs"

{
  cat <<'RS'
use egg::{Id, Language};

use super::language::Math;

RS
  extract 30 46 "${src}"
} >"${app}/domain/cost.rs"

{
  cat <<'RS'
use egg::{rewrite as rw, Id, Subst};

use crate::domain::{EGraph, Math, Rewrite};

RS
  extract 107 144 "${src}"
  echo
  extract 146 211 "${src}"
} >"${app}/ruleset/math/rules.rs"
