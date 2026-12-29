#!/bin/bash
# Slice upstream egg-herbie/src/math.rs into domain/{language,analysis,cost,utils}.rs.
# Usage: domain-split.sh <math.rs> <out dir>
set -euo pipefail

src="$1"
out="$2"
mkdir -p "${out}"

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

# Line ranges in herbie@53aaf9e egg-herbie/src/math.rs:
#   9..11     Constant/RecExpr/Pattern type aliases
#   12..15    EGraph/Rewrite/Runner/Iteration type aliases
#   17..24    IterData + Extracted structs
#   28..36    AltCost struct + impl (constructor)
#   38..55    AltCost CostFunction impl
#   57..71    IterationData impl
#   74..97    define_language! enum Math
#   99..103   ConstantFold struct
#   105..113  Default impl
#   115..259  Analysis<Math> impl

{
  cat <<'RS'
use egg::*;

RS
  extract 9 11 "${src}"
  echo
  extract 74 97 "${src}"
} >"${out}/language.rs"

{
  cat <<'RS'
use egg::*;
use std::sync::atomic::{AtomicBool, Ordering};

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::Ratio;
use num_traits::{One, Pow, Signed, Zero};

use super::language::{Constant, Math};
use super::utils::EGraph;

RS
  extract 99 103 "${src}"
  echo
  extract 105 113 "${src}"
  echo
  extract 115 259 "${src}"
} >"${out}/analysis.rs"

{
  cat <<'RS'
use egg::*;
use num_integer::Integer;
use num_traits::One;

use super::language::Math;
use super::utils::EGraph;

RS
  extract 28 36 "${src}"
  echo
  extract 38 55 "${src}"
} >"${out}/cost.rs"

{
  cat <<'RS'
use egg::*;

use super::analysis::ConstantFold;
use super::cost::AltCost;
use super::language::{Math, RecExpr};

RS
  extract 12 15 "${src}"
  echo
  extract 17 24 "${src}"
  echo
  extract 57 71 "${src}"
} >"${out}/utils.rs"
