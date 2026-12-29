#!/bin/bash
# Slice dios-egraphs/src/ files into applications/diospyros/{domain,ruleset/diospyros}/.
# Usage: dios-split.sh <dios-egraphs/src dir> <applications/diospyros root>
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

# Line ranges in dios-egraphs@6b9b2ff src/:
#   veclang.rs:1..57           define_language! VecLang
#   cost.rs:4..end             VecCostFn
#   config.rs:1..end           vector_width
#   rewriteconcats.rs:5..end   list_to_concats
#   stringconversion.rs:5..end convert_string
#   searchutils.rs:4..end      pattern-search helpers
#   binopsearcher.rs:6..end    build_binop_or_zero_rule
#   macsearcher.rs:6..end      build_mac_rule
#   rules.rs:14..50,84..end    rules, filter_applicable_rules (minus run())

# -- language.rs --------------------------------------------------------------
# The trailing `pub type EGraph` typedef is dropped; ours lives in utils.rs.
extract 1 57 "${src}/veclang.rs" >"${app}/domain/language.rs"

# -- cost.rs ------------------------------------------------------------------
# Crate-relative imports replace upstream's.
{
  cat <<'RS'
use egg::*;

use super::language::VecLang;
use super::utils::EGraph;

RS
  extract 4 '$' "${src}/cost.rs"
} >"${app}/domain/cost.rs"

# -- utils.rs -----------------------------------------------------------------
# Three upstream files fold in here to keep the standard domain shape.
# list_to_concats's `use crate::config::*` drops; vector_width is now local.
{
  cat <<'RS'
use itertools::Itertools;
use std::collections::HashMap;
use std::io::{self};

use super::analysis::VecAnalysis;
use super::language::VecLang;

pub type EGraph = egg::EGraph<VecLang, VecAnalysis>;
pub type Rewrite = egg::Rewrite<VecLang, VecAnalysis>;

RS
  extract 1 '$' "${src}/config.rs"
  echo
  extract 5 '$' "${src}/rewriteconcats.rs"
  echo
  extract 5 '$' "${src}/stringconversion.rs"
} >"${app}/domain/utils.rs"

# -- searchutils.rs ------------------------------------------------------------
# The config glob is replaced with the specific vector_width symbol.
{
  cat <<'RS'
use egg::*;

use crate::domain::vector_width;

RS
  extract 4 '$' "${src}/searchutils.rs"
} >"${app}/ruleset/diospyros/searchutils.rs"

# -- binopsearcher.rs ----------------------------------------------------------
# Upstream import block: lines 1-5.  We swap in our crate-relative imports.
# Behavioral delta (search_eclass_with_limit + ast field) is in the patch.
{
  cat <<'RS'
use egg::{rewrite as rw, *};

use std::str::FromStr;

use crate::domain::VecLang;

use super::searchutils::*;

RS
  extract 6 '$' "${src}/binopsearcher.rs"
} >"${app}/ruleset/diospyros/binopsearcher.rs"

# -- macsearcher.rs ------------------------------------------------------------
# Upstream import block: lines 1-5.  We swap in our crate-relative imports.
# Behavioral delta (search_eclass_with_limit + ast field) is in the patch.
{
  cat <<'RS'
use egg::{rewrite as rw, *};

use std::str::FromStr;

use crate::domain::{vector_width, VecLang};

use super::searchutils::*;

RS
  extract 6 '$' "${src}/macsearcher.rs"
} >"${app}/ruleset/diospyros/macsearcher.rs"

# -- rules.rs ------------------------------------------------------------------
# Upstream's own `run` driver is dropped; app.rs drives the runner instead.
# sed: `pub` on filter_applicable_rules, called from app.rs; egg 0.9.5's
# `Rewrite::name` is a field, not a method.
{
  cat <<'RS'
use egg::{rewrite as rw, *};

use itertools::Itertools;

use crate::domain::{vector_width, EGraph, VecLang};

use super::{binopsearcher::build_binop_or_zero_rule, macsearcher::build_mac_rule, searchutils::*};

RS
  {
    extract 14 50 "${src}/rules.rs"
    extract 84 '$' "${src}/rules.rs"
  } |
    sed -e 's/^fn filter_applicable_rules/pub fn filter_applicable_rules/' \
      -e 's/dropped, r\.name())/dropped, r.name)/'
} >"${app}/ruleset/diospyros/rules.rs"
