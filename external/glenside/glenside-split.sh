#!/bin/bash
# Slice gussmith23/glenside@f8e341e src/ files into
# applications/glenside/{domain,ruleset/glenside}/.
# Usage: glenside-split.sh <glenside checkout root> <applications/glenside root>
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

# Line ranges in glenside@f8e341e:
#   language.rs:16..792       define_language! Language + its impls
#   language.rs:794..798      AcceleratorFuncData
#   language.rs:800..932      MyAnalysisData, AccessPatternData, RangeSet2
#   language.rs:1015..1163    BoolVecRangeSet, RangeHashSet
#   language.rs:1235..4474    MyAnalysis and its impl Analysis<Language>
#   rewrites.rs:21..37        EG and RW aliases, constrain_vars
#   rewrites.rs:45..119       constrain_access, access_has_axis, item_axis
#   rewrites.rs:154..220      RewriteNonMatchingCartConcatenateApplier
#   rewrites.rs:289..326      BubbleConcatenateThroughCartesianProduct...RightApplier
#   rewrites.rs:459..641      flatten_unflatten_any_access, the two bubble_reshape rules
#   rewrites.rs:1021..1313    systolic_array, SliceConcatenateStrategy, slice_concatenate_accesses
#   rewrites.rs:1525..1654    the bubble_access_concatenate rules
#   rewrites.rs:1757..2254    collapse/remove rules, PadSliceStrategy, the bubble_access_slice rules
#   extraction/mod.rs:142..226 SimpleCostFunction
#   glenside-cli.rs:499..541  the demo subcommand's rule list

# -- domain/language.rs -------------------------------------------------------
# `DataType` lives below the split point (in analysis.rs); imported back in.
# `AcceleratorFuncData` is hoisted to analysis.rs instead: it's used only
# from MyAnalysisData, and upstream's field privacy breaks across modules.
{
  cat <<'RS'
use egg::{define_language, Id};
use ordered_float::NotNan;

use std::fmt::Display;
use std::str::FromStr;

use self::RelayOperator::*;
use super::analysis::DataType;

RS
  extract 16 792 "${src}/language/language.rs"
} >"${app}/domain/language.rs"

# -- domain/analysis.rs --------------------------------------------------------
# Imports rewritten crate-relative; `ordered_float::NotNan` dropped (unused
# standalone). `MyAnalysis`'s
# `#[derive(Default)]` gains `Clone` by patch, as egg's math split does.
{
  cat <<'RS'
use egg::{DidMerge, EGraph, Id, Language as LanguageTrait};
use itertools::{any, multizip};
use log::debug;
use ndarray::Ix0;
use ndarray::{s, Dimension, Ix, IxDyn};

use std::collections::{HashMap, HashSet};
use std::convert::TryFrom;
use std::convert::TryInto;
use std::fmt::Display;
use std::iter::FromIterator;
use std::str::FromStr;

use super::language::RelayOperator::*;
use super::language::{
    AcceleratorFunc, ComputeType, Language, PadType, RelayActivationLayout, RelayKernelLayout,
    RelayOperator,
};

RS
  extract 794 798 "${src}/language/language.rs"
  echo
  {
    extract 800 932 "${src}/language/language.rs"
    extract 1015 1163 "${src}/language/language.rs"
    extract 1235 4474 "${src}/language/language.rs"
  }
} >"${app}/domain/analysis.rs"

# -- domain/cost.rs ------------------------------------------------------------
# extraction/mod.rs's SimpleCostFunction, the extractor upstream's demo pairs
# with this rule set (glenside-cli.rs:597-601, the default --blocking path).
# Its `Cost` is retyped usize -> f64 by patch, as herbie's AltCost is, and the
# blocked arms take 1e9 rather than usize::MAX: f64 has no saturating add, and
# upstream pairs its finite infinity with a plain `+` for that reason
# (MonolithicCostFunction, extraction/mod.rs:30-35).
# MonolithicCostFunction scores every systolic array that is not its configured
# size as infinite, which this ruleset's operand-sized arrays never match;
# AcceleratorCostFunction inverts the objective. Both are dropped.
{
  cat <<'RS'
use egg::{CostFunction, Id, Language as LanguageTrait};

use super::language::Language;

RS
  extract 142 226 "${src}/extraction/mod.rs"
} >"${app}/domain/cost.rs"

# -- ruleset/glenside/rules.rs -------------------------------------------------
# Import lines swapped crate-relative. The gaps keep only what
# `tensorize_rules()` reaches transitively: the 22 rule constructors, the
# appliers and helpers they call, and the RW alias. That also drops
# `lstm_to_flexasr`, which names `tvm::ir::module::IRModule` ungated.
{
  cat <<'RS'
use std::convert::TryFrom;
use std::convert::TryInto;

use crate::domain::{Language, MyAnalysis, MyAnalysisData, PadType, RangeSet2};
use egg::Symbol;
use egg::{rewrite, Applier, ConditionalApplier, EGraph, Id, Pattern, Rewrite, Subst, Var};
use egg::PatternAst;
use itertools::Itertools;
use ndarray::Dimension;
use ndarray::IxDyn;

RS
  {
    extract 21 37 "${src}/language/rewrites.rs"
    extract 45 119 "${src}/language/rewrites.rs"
    extract 154 220 "${src}/language/rewrites.rs"
    extract 289 326 "${src}/language/rewrites.rs"
    extract 459 641 "${src}/language/rewrites.rs"
    extract 1021 1313 "${src}/language/rewrites.rs"
    extract 1525 1654 "${src}/language/rewrites.rs"
    extract 1757 2254 "${src}/language/rewrites.rs"
  }
} >"${app}/ruleset/glenside/rules.rs"

# -- ruleset/glenside/mod.rs ---------------------------------------------------
# The demo subcommand's rule list, verbatim. `--blocking` defaults to
# `glenside`, which is what pushes systolic_array().
{
  cat <<'RS'
mod rules;

// Upstream's rewrites.rs names `super::language::`; keep it byte-identical.
use crate::domain as language;
use rules::*;

use crate::domain::{PadType, Rewrite};

pub fn tensorize_rules() -> Vec<Rewrite> {
RS
  extract 499 541 "${up}/examples/glenside-cli.rs" |
    sed 's/glenside::language::rewrites:://'
  cat <<'RS'
    rws.push(rules::systolic_array());
    rws
}
RS
} >"${app}/ruleset/glenside/mod.rs"
