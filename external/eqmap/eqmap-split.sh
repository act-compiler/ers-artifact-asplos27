#!/bin/bash
# Slice cornell-zhang/eqmap@v0.10.1 src/ files into
# applications/eqmap/{domain,ruleset/eqmap,runner/frontend}/.
# Usage: eqmap-split.sh <eqmap checkout root> <applications/eqmap root>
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

# Line ranges in eqmap@v0.10.1 src/:
#   lut.rs:20..529        define_language! LutLang, its impl, deep_equals, concat_expr
#   lut.rs:541..588       eval_lut, to_bitvec, from_bitvec, eval_lut_bv
#   lut.rs:618..651       cofactors_in_msb, swap_pos
#   lut.rs:912..982       fold_node_into, fold_expr_greedily
#   lut.rs:992..1073      canonicalize_expr
#   analysis.rs:8..end    LutAnalysis
#   cost.rs:10..72        KLUTCostFn
#   check.rs:7..end       Check, equivalent, inconclusive, not_equivalent
#   logic.rs:1..91        four-state Logic
#   verilog.rs:22..172    sv_parse_wrapper, literal parse/format, REG_NAME, LUT_ROOT
#   verilog.rs:178..413   SVSignal, SVPrimitive
#   verilog.rs:458..477   SVModule struct
#   verilog.rs:692..718   trait VerilogParsing
#   verilog.rs:784..895   VerilogParsing for LutLang
#   verilog.rs:897..1247  SVModule::new, append_*, from_ast
#   verilog.rs:1472..1582 to_single_lut_expr, contains_cycles
#   rewrite.rs:20..281    struct_lut_map through all_static_rules
#   rewrite.rs:287..938   the five Appliers and mod decomp
#
# Gaps inside those ranges drop what the port never reaches: upstream's tests,
# the driver/emission trait impls, and the cost and rule-manager helpers.
# `cfg!(debug_assertions)` blocks go too -- runs are --release.

# -- domain/language.rs -------------------------------------------------------
# sed: egg 0.9.5 has no inherent `RecExpr::is_empty`; `pub` on canonicalize_expr,
# which upstream reaches through the dropped Canonical impl.
{
  extract 1 5 "${src}/lut.rs"
  cat <<'RS'
use super::analysis::LutAnalysis;
use super::utils::{Check, equivalent, inconclusive, not_equivalent};
RS
  extract 11 19 "${src}/lut.rs"
  extract 20 529 "${src}/lut.rs"
  extract 541 588 "${src}/lut.rs"
  extract 618 651 "${src}/lut.rs"
  extract 912 982 "${src}/lut.rs"
  extract 992 1036 "${src}/lut.rs"
  extract 1040 1048 "${src}/lut.rs"
  extract 1055 1065 "${src}/lut.rs"
  extract 1071 1073 "${src}/lut.rs"
} | sed -e 's/if expr\.is_empty() {/if expr.as_ref().is_empty() {/' \
  -e 's/^fn canonicalize_expr(/pub fn canonicalize_expr(/' >"${app}/domain/language.rs"

# -- domain/analysis.rs --------------------------------------------------------
# Line 7 becomes a module alias so the body's `lut::` paths stay byte-identical.
# The `Analysis::make` signature (0.11's 3-arg vs 0.9.5's 2-arg) is patched.
{
  extract 1 6 "${src}/analysis.rs"
  echo 'use super::language as lut;'
  extract 8 '$' "${src}/analysis.rs"
} >"${app}/domain/analysis.rs"

# -- domain/cost.rs ------------------------------------------------------------
# KLUTCostFn's `Cost` is retyped u64 -> f64 by patch, as herbie's AltCost is.
{
  extract 1 5 "${src}/cost.rs"
  cat <<'RS'
use super::language::LutLang;
use egg::{CostFunction, Id, Language};
RS
  extract 10 72 "${src}/cost.rs"
} >"${app}/domain/cost.rs"

# -- domain/utils.rs -----------------------------------------------------------
# Our typedefs splice in after the module doc comment; `/*! */` must stay first.
{
  head -6 "${src}/check.rs"
  cat <<'RS'
use super::analysis::LutAnalysis;
use super::language::LutLang;

pub type EGraph = egg::EGraph<LutLang, LutAnalysis>;
pub type Rewrite = egg::Rewrite<LutLang, LutAnalysis>;

RS
  tail -n +7 "${src}/check.rs"
} >"${app}/domain/utils.rs"

# -- runner/frontend/logic.rs --------------------------------------------------
# The frontend reads Logic::{unwrap,is_dont_care,as_str} only.
{
  extract 1 31 "${src}/logic.rs"
  extract 41 55 "${src}/logic.rs"
  extract 60 91 "${src}/logic.rs"
} >"${app}/runner/frontend/logic.rs"

# -- runner/frontend/verilog.rs ------------------------------------------------
# The sv_parse_wrapper -> SVModule::from_ast -> to_single_lut_expr path only.
# `LutLang` reaches across the runner/domain split via `crate::domain`.
{
  extract 1 5 "${src}/verilog.rs"
  cat <<'RS'
use safety_pass::CellType;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    str::FromStr,
};

use egg::{Id, Language, RecExpr};
use sv_parser::{unwrap_node, Identifier, Locate, NodeEvent, RefNode};

use crate::domain::LutLang;
use super::logic::Logic;
RS
  extract 22 157 "${src}/verilog.rs"
  extract 170 172 "${src}/verilog.rs"
  extract 178 240 "${src}/verilog.rs"
  extract 257 306 "${src}/verilog.rs"
  extract 345 413 "${src}/verilog.rs"
  extract 458 477 "${src}/verilog.rs"
  extract 692 718 "${src}/verilog.rs"
  extract 784 895 "${src}/verilog.rs"
  extract 897 911 "${src}/verilog.rs"
  extract 924 950 "${src}/verilog.rs"
  extract 972 1247 "${src}/verilog.rs"
  extract 1472 1489 "${src}/verilog.rs"
  extract 1534 1570 "${src}/verilog.rs"
  extract 1582 1582 "${src}/verilog.rs"
} >"${app}/runner/frontend/verilog.rs"

# -- ruleset/eqmap/rules.rs ----------------------------------------------------
# `lut` aliases `crate::domain` so the body's `lut::LutLang` paths stay put.
{
  cat <<'RS'
use crate::domain::LutAnalysis;
use crate::domain as lut;
use super::appliers::{CombineAlikeInputs, FuseCut, PermuteInput, ShannonCondense};
#[cfg(feature = "dyn_decomp")]
use super::appliers::decomp;
use egg::{rewrite, Analysis, FromOp, Language, Pattern, Rewrite, Symbol};
use std::fmt::Display;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read},
};

RS
  extract 20 281 "${src}/rewrite.rs"
} >"${app}/ruleset/eqmap/rules.rs"

# -- ruleset/eqmap/appliers.rs -------------------------------------------------
# The nested import block inside `mod decomp` is re-aliased the same way.
{
  cat <<'RS'
use crate::domain::LutAnalysis;
use crate::domain as lut;
use crate::domain::to_bitvec;
use bitvec::{bitvec, order::Lsb0, vec::BitVec};
use egg::{Analysis, Applier, PatternAst, Subst, Var};
use std::collections::{HashMap, HashSet};

RS
  extract 287 698 "${src}/rewrite.rs"
  cat <<'RS'
    use crate::domain as lut;
    use crate::domain as analysis;
    use crate::domain::{LutAnalysis, LutLang, from_bitvec, to_bitvec};
    use bitvec::prelude::*;
    use egg::{Analysis, Applier, Id, Var};
RS
  extract 705 918 "${src}/rewrite.rs"
  extract 938 938 "${src}/rewrite.rs"
} >"${app}/ruleset/eqmap/appliers.rs"

# bench/ regeneration lives in copy.sh under --include-bench.
