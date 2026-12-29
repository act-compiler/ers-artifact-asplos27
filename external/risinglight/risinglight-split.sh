#!/bin/bash
# Slice risinglightdb/risinglight src/{planner,storage,binder,types,array,catalog}/ into
# applications/risinglight/{domain,ruleset/risinglight,runner/optimizer}/.
# Usage: risinglight-split.sh <risinglight checkout root> <applications/risinglight root>
set -euo pipefail

up="$1"
app="$2"
src="${up}/src/planner"
rules="${src}/rules"
types="${up}/src/types"
storage="${up}/src/storage"
binder="${up}/src/binder"
array="${up}/src/array"
catalog="${up}/src/catalog"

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

# Line ranges in risinglightdb/risinglight@930e0b8 src/, per emitted file:
#   domain/language.rs        planner/mod.rs:26-152,154-215,249-269,271-294
#   domain/cost.rs            planner/cost.rs:10-30,32-77,84-85
#   domain/analysis.rs        planner/rules/mod.rs:53-132,188-196; expr.rs:126-129,131-170,172-180;
#                             range.rs:11-85; plan.rs:532-549; schema.rs:7-44; rows.rs:9-123; order.rs:7-42
#   domain/utils.rs           planner/mod.rs:21-24; rules/mod.rs:198-210; optimizer.rs:16-21
#   domain/storage.rs         storage/mod.rs:228-234
#   domain/binder.rs          binder/create_table.rs:14-20,42-48; create_index.rs:13-42,44-51,74-80;
#                             create_function.rs:12-21,30-36; copy.rs:10-48
#   domain/types/date.rs      types/date.rs:11-145
#   domain/types/timestamp.rs types/timestamp.rs:10-154
#   domain/types/interval.rs  types/interval.rs:11-225
#   domain/types/blob.rs      types/blob.rs:13-103,105-157,159-168,171-210; vector.rs:9-67,70-109,111-140
#   domain/types/native.rs    types/native.rs:12-20,22-32,34-42
#   domain/types/datatype.rs  types/mod.rs:28-106,148-293
#   domain/types/value.rs     types/value.rs:13-203,209,211-249,251,253-303; array/mod.rs:277-296
#   domain/catalog/column.rs  catalog/column.rs:9-50,65-90,95-118
#   domain/catalog/table.rs   catalog/table.rs:8-142
#   domain/catalog/index.rs   catalog/index.rs:6-51
#   domain/catalog/function.rs catalog/function.rs:5-13
#   domain/catalog/schema.rs  catalog/schema.rs:11-111,120-180
#   domain/catalog/root.rs    catalog/root.rs:12-32,34-173,176-189,221-229
#   domain/catalog/mod.rs     catalog/mod.rs:22-156,157-182
#   ruleset/.../rules/expr.rs planner/rules/expr.rs:9-116,118-124,182-231
#   ruleset/.../rules/plan.rs planner/rules/plan.rs:13-280,477-486,488-497,499-508,521-530,355-401,403-421,423-475
#   ruleset/.../rules/schema.rs planner/rules/schema.rs:46-55
#   ruleset/.../rules/order.rs planner/rules/order.rs:44-72
#   ruleset/.../rules/range.rs planner/rules/range.rs:87-116
#   ruleset/.../appliers.rs   planner/rules/plan.rs:282-346,511-519,551-647 (4 Appliers, hoisted)
#   runner/optimizer/mod.rs   planner/optimizer.rs:10-14,23-81,113-147

mkdir -p "${app}/domain/types" "${app}/domain/catalog" "${app}/ruleset/risinglight/rules" "${app}/runner/optimizer"

# -- domain/language.rs -------------------------------------------------------
# define_language! Expr, impl Expr, ExprExt.
{
  cat <<'RS'
// Sliced from risinglight src/planner/mod.rs: the Expr language and its ExprExt support.

use egg::{Id, Symbol, define_language};

use crate::binder::ExtSource;
use crate::binder::{CreateFunction, CreateIndex, CreateTable};
use crate::catalog::{ColumnRefId, TableRefId};
use crate::types::{ColumnIndex, DataType, DataValue, DateTimeField};

RS
  extract 26 152 "${src}/mod.rs"
  echo
  extract 154 215 "${src}/mod.rs"
  extract 249 269 "${src}/mod.rs"
  echo
  extract 271 294 "${src}/mod.rs" | sed '1s/^trait ExprExt {$/pub trait ExprExt {/'
} >"${app}/domain/language.rs"

# -- domain/cost.rs ------------------------------------------------------------
# CostFn, minus tracing::debug!.
{
  cat <<'RS'
// Sliced from risinglight src/planner/cost.rs.

use egg::{Id, Language};

use super::language::Expr;
use super::utils::EGraph;

RS
  extract 10 30 "${src}/cost.rs"
  echo
  # fold the let-c wrapper; fix upstream's double-space typo; reindent +-chain to 2-space.
  extract 32 77 "${src}/cost.rs" |
    sed '1s/^        let c = match enode {$/        match enode {/
         $s/^        };$/        }/
         s/^                    + /          + /'
  extract 84 85 "${src}/cost.rs"
} >"${app}/domain/cost.rs"

# -- domain/analysis.rs --------------------------------------------------------
# ExprAnalysis/Data analysis, from rules/{mod,expr,range,plan,schema,rows,order}.rs.
{
  cat <<'RS'
// Sliced from risinglight src/planner/rules/{mod,expr,range,plan,schema,rows,order}.rs.

use std::collections::HashSet;

use egg::{Analysis, DidMerge, Id, Language};

use crate::catalog::{ColumnRefId, RootCatalogRef, TableRefId};
use crate::types::{DataValue, F32};

use super::language::Expr;
use super::utils::{Config, EGraph};

RS
  # add Clone, flatten module-prefixed names.
  extract 53 132 "${rules}/mod.rs" |
    sed -e 's/^#\[derive(Debug)\]$/#[derive(Debug, Clone)]/' \
      -e 's/expr::ConstValue/ConstValue/' \
      -e 's/range::RangeCondition/RangeCondition/' \
      -e 's/plan::ColumnSet/ColumnSet/' \
      -e 's/schema::Schema/Schema/' \
      -e 's/rows::Rows/Rows/' \
      -e 's/order::OrderKey/OrderKey/' \
      -e 's/expr::eval_constant/eval_constant/' \
      -e 's/range::analyze_range/analyze_range/' \
      -e 's/plan::analyze_columns/analyze_columns/' \
      -e 's/schema::analyze_schema/analyze_schema/' \
      -e 's/rows::analyze_rows/analyze_rows/' \
      -e 's/order::analyze_order/analyze_order/' \
      -e 's/expr::union_constant/union_constant/'
  echo
  extract 188 196 "${rules}/mod.rs" | sed 's/Eq + Hash/Eq + std::hash::Hash/'
  cat <<'RS'

// expr.rs (analysis half)

RS
  extract 126 129 "${rules}/expr.rs"
  echo
  # eval_constant: verbatim; ArrayImpl arms need a later patch to compile.
  extract 131 170 "${rules}/expr.rs"
  echo
  extract 172 180 "${rules}/expr.rs"
  cat <<'RS'

// range.rs (analysis half)

RS
  # fully-qualify KeyRange; scope Bound/KeyRange imports inside analyze_range.
  extract 11 85 "${rules}/range.rs" |
    sed -e 's/Option<(ColumnRefId, KeyRange)>/Option<(ColumnRefId, crate::storage::KeyRange)>/' \
      -e 's/^    use Expr::\*;$/    use std::ops::Bound;\n\n    use Expr::*;\n\n    use crate::storage::KeyRange;\n/'
  cat <<'RS'

// plan.rs (analysis half)

RS
  extract 532 549 "${rules}/plan.rs"
  cat <<'RS'

// schema.rs (analysis half)

RS
  extract 7 44 "${rules}/schema.rs"
  cat <<'RS'

// rows.rs

use std::collections::HashMap;

RS
  # analyze_rows calls Expr::as_list(); needs an explicit ExprExt import once flattened.
  extract 9 123 "${rules}/rows.rs" |
    sed 's/^pub fn analyze_rows(egraph: &EGraph, enode: &Expr) -> Rows {$/&\n  use super::language::ExprExt;/'
  cat <<'RS'

// order.rs (analysis half)

RS
  # analyze_order calls Expr::as_list()/as_column(); same ExprExt import as rows.rs.
  extract 7 42 "${rules}/order.rs" |
    sed 's/^pub fn analyze_order(egraph: &EGraph, enode: &Expr) -> OrderKey {$/&\n  use super::language::ExprExt;/'
} >"${app}/domain/analysis.rs"

# -- domain/utils.rs ------------------------------------------------------------
# EGraph/Rewrite/Pattern/RecExpr aliases, var/pattern helpers, Config.
{
  cat <<'RS'
// Sliced from risinglight src/planner/{mod,optimizer}.rs and rules/mod.rs.

use super::analysis::ExprAnalysis;
use super::language::Expr;

RS
  # add pub to the three private aliases.
  extract 21 24 "${src}/mod.rs" |
    sed -e 's/^type EGraph/pub type EGraph/' \
      -e 's/^type Rewrite/pub type Rewrite/' \
      -e 's/^type Pattern/pub type Pattern/'
  echo
  # add pub, fully-qualify Var, drop the "helper for submodules" doc line.
  extract 198 210 "${rules}/mod.rs" |
    sed -e '/^\/\/\/$/d' \
      -e '/This is a helper function for submodules\.$/d' \
      -e 's/\[`Var`\]/[`egg::Var`]/' \
      -e 's/^fn var(s: &str) -> Var {/pub fn var(s: \&str) -> egg::Var {/' \
      -e 's/^fn pattern(s: &str) -> Pattern {/pub fn pattern(s: \&str) -> Pattern {/'
  echo
  extract 16 21 "${src}/optimizer.rs"
} >"${app}/domain/utils.rs"

# -- domain/storage.rs -------------------------------------------------------
# KeyRange, the only storage-layer piece analyze_range needs.
{
  cat <<'RS'
// Sliced from risinglight src/storage/mod.rs: KeyRange.

use std::ops::Bound;

use super::types::DataValue;

RS
  extract 228 234 "${storage}/mod.rs" |
    sed 's/#\[derive(Debug, Clone, Serialize)\]/#[derive(Debug, Clone)]/'
} >"${app}/domain/storage.rs"

# -- domain/binder.rs ---------------------------------------------------------
# DDL payload types; Display impls (need pretty_xmlish) are patched in.
{
  cat <<'RS'
// Sliced from risinglight src/binder/{create_table,create_index,create_function,copy}.rs.
// Display impls patched in: upstream's need pretty_xmlish, which is not ported.

use std::path::PathBuf;
use std::str::FromStr;

use crate::catalog::{ColumnCatalog, ColumnId, SchemaId, TableId};

RS
  extract 14 20 "${binder}/create_table.rs" | sed 's/, Serialize, Deserialize)\]/)]/'
  echo
  extract 42 48 "${binder}/create_table.rs" |
    sed 's/std::result::Result<Self, Self::Err>/Result<Self, Self::Err>/'
  cat <<'RS'

// create_index.rs

RS
  extract 13 42 "${binder}/create_index.rs" |
    sed -e 's/, Serialize, Deserialize)\]/)]/g' \
      -e 's/std::result::Result<Self, Self::Err>/Result<Self, Self::Err>/'
  echo
  extract 44 51 "${binder}/create_index.rs" | sed 's/, Serialize, Deserialize)\]/)]/'
  echo
  extract 74 80 "${binder}/create_index.rs" |
    sed 's/std::result::Result<Self, Self::Err>/Result<Self, Self::Err>/'
  cat <<'RS'

// create_function.rs

RS
  extract 12 21 "${binder}/create_function.rs" | sed 's/, Serialize, Deserialize)\]/)]/'
  echo
  extract 30 36 "${binder}/create_function.rs" |
    sed 's/std::result::Result<Self, Self::Err>/Result<Self, Self::Err>/'
  cat <<'RS'

// copy.rs

RS
  extract 10 48 "${binder}/copy.rs" |
    sed -e 's/, Serialize, Deserialize)\]/)]/g' \
      -e 's/std::result::Result<Self, Self::Err>/Result<Self, Self::Err>/'
} >"${app}/domain/binder.rs"

# -- domain/types/date.rs -----------------------------------------------------
# Date sliced verbatim; DateTimeField (ours, not sqlparser's) is patched in.
{
  cat <<'RS'
// Sliced from risinglight src/types/date.rs: Date.
// DateTimeField (patched in) replaces upstream's sqlparser-backed newtype.

use std::str::FromStr;

use chrono::{Datelike, NaiveDate};

use super::Interval;

RS
  extract 11 145 "${types}/date.rs" |
    sed -e 's/, Serialize)\]/)]/' \
      \
      -e 's/impl Display for Date {/impl std::fmt::Display for Date {/' \
      -e "s/Formatter<'_>/std::fmt::Formatter<'_>/"
} >"${app}/domain/types/date.rs"

# -- domain/types/timestamp.rs -------------------------------------------------
# Timestamp/TimestampTz, sliced verbatim.
{
  cat <<'RS'
// Sliced from risinglight src/types/timestamp.rs: Timestamp, TimestampTz.

use std::str::FromStr;
use std::sync::OnceLock;

use chrono::{DateTime, Datelike, FixedOffset, NaiveDateTime, Timelike};

RS
  extract 10 154 "${types}/timestamp.rs" |
    sed -e 's/, Serialize)\]/)]/g' \
      -e "s/impl Display for \\(Timestamp\\|TimestampTz\\) {/impl std::fmt::Display for \\1 {/" \
      -e "s/f: &mut Formatter<'_>/f: \&mut std::fmt::Formatter<'_>/g"
} >"${app}/domain/types/timestamp.rs"

# -- domain/types/interval.rs --------------------------------------------------
# Interval, sliced verbatim minus its #[cfg(test)] module.
{
  cat <<'RS'
// Sliced from risinglight src/types/interval.rs: Interval.

use std::num::ParseIntError;
use std::str::FromStr;

use std::iter::Sum;
use std::ops::{Add, Neg, Sub};

RS
  extract 11 225 "${types}/interval.rs" |
    sed -e 's/, Serialize)\]/)]/' \
      -e 's/impl Display for Interval {/impl std::fmt::Display for Interval {/' \
      -e "s/f: &mut Formatter<'_>/f: \&mut std::fmt::Formatter<'_>/"
} >"${app}/domain/types/interval.rs"

# -- domain/types/blob.rs ------------------------------------------------------
# Blob/BlobRef/VectorRef from blob.rs, Vector from vector.rs.
{
  cat <<'RS'
// Sliced from risinglight src/types/{blob,vector}.rs: Blob, BlobRef, Vector, VectorRef.

use std::borrow::Borrow;
use std::ops::Deref;
use std::str::FromStr;

use ref_cast::RefCast;

use super::F64;

RS
  # Blob struct + FromStr + Debug/Display for Blob.
  extract 13 103 "${types}/blob.rs" |
    sed -e 's/, Serialize, Deserialize,/,/' \
      -e 's/\bfmt::/std::fmt::/g'
  echo
  # BlobRef struct + impls.
  extract 105 157 "${types}/blob.rs" | sed -e 's/\bfmt::/std::fmt::/g'
  echo
  # Vector struct + Display/From/Borrow/AsRef/Deref, from vector.rs.
  extract 9 67 "${types}/vector.rs" | sed -e 's/, Serialize)\]/)]/'
  echo
  # VectorRef struct + new, from blob.rs; closed by vector.rs below.
  extract 159 168 "${types}/blob.rs"
  echo
  # norm_squared..to_vector, from vector.rs; closes the impl VectorRef block opened above.
  extract 70 109 "${types}/vector.rs"
  echo
  # ToOwned/AsRef/Deref/Debug/Display for VectorRef, from blob.rs.
  extract 171 210 "${types}/blob.rs" | sed -e 's/\bfmt::/std::fmt::/g'
  echo
  # ParseVectorError + FromStr for Vector, from vector.rs.
  extract 111 140 "${types}/vector.rs"
} >"${app}/domain/types/blob.rs"

# -- domain/types/native.rs ----------------------------------------------------
# NativeType/NumericType, fully-qualifies Debug (not imported).
{
  cat <<'RS'
// Sliced from risinglight src/types/native.rs: NativeType, NumericType.

use rust_decimal::Decimal;

use super::{Date, Interval, Timestamp, TimestampTz, F32, F64};

RS
  extract 12 20 "${types}/native.rs" |
    sed -e 's/PartialEq + Debug + Copy/PartialEq + std::fmt::Debug + Copy/g'
  echo
  extract 22 32 "${types}/native.rs" | sed -e 's/^    /  /'
  echo
  extract 34 42 "${types}/native.rs"
} >"${app}/domain/types/native.rs"

# -- domain/types/datatype.rs --------------------------------------------------
# DataType/ColumnIndex/error types; DataType keeps Serialize/Deserialize for bench/setup.json.
{
  cat <<'RS'
// Sliced from risinglight src/types/mod.rs: DataType, ColumnIndex, error types.
// impl From<&crate::parser::DataType> for DataType dropped (sqlparser).

use std::num::ParseIntError;
use std::str::FromStr;

use parse_display::Display;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use super::{DataValue, ParseBlobError, ParseIntervalError, ParseTimestampError, ParseVectorError};

RS
  extract 28 106 "${types}/mod.rs" | sed -e 's/\.try_collect()?;/.collect::<Option<Vec<_>>>()?;/'
  echo
  extract 148 293 "${types}/mod.rs"
} >"${app}/domain/types/datatype.rs"

# -- domain/types/value.rs -----------------------------------------------------
# DataValue, minus cast (needs the unported array module).
{
  cat <<'RS'
// Sliced from risinglight src/types/value.rs: DataValue.
// DataValue::cast dropped (needs the unported array module).

use std::str::FromStr;

use parse_display::Display;
use rust_decimal::Decimal;

use super::{Blob, BlobRef, ConvertError, DataType, Date, Interval, ParseBlobError, ParseDateError, ParseIntervalError, Timestamp, TimestampTz, Vector, VectorRef};

RS
  # up to as_str; ToPrimitive moves into as_usize; F32/F64 fully-qualify OrderedFloat.
  extract 13 203 "${types}/value.rs" |
    sed -e 's/, Serialize)\]/)]/' \
      -e 's/pub type F32 = OrderedFloat<f32>;/pub type F32 = ordered_float::OrderedFloat<f32>;/' \
      -e 's/pub type F64 = OrderedFloat<f64>;/pub type F64 = ordered_float::OrderedFloat<f64>;/' \
      -e 's/pub fn as_usize(&self) -> Result<Option<usize>, ConvertError> {/pub fn as_usize(\&self) -> Result<Option<usize>, ConvertError> {\n        use num_traits::ToPrimitive;/'
  # close `impl DataValue` (its `cast` method, in between, is dropped).
  extract 209 209 "${types}/value.rs"
  echo
  extract 211 249 "${types}/value.rs"
  cat <<'RS'

// Inlined from risinglight src/array/mod.rs; only the variant/type columns are read.
RS
  # dedent for macro_rules! (rustfmt won't reindent it).
  extract 277 296 "${array}/mod.rs" | sed -e 's/^    /  /'
  echo
  extract 251 251 "${types}/value.rs"
  echo
  extract 253 303 "${types}/value.rs"
} >"${app}/domain/types/value.rs"

# -- domain/catalog/column.rs ----------------------------------------------------
# ColumnDesc/ColumnCatalog keep Serialize/Deserialize for bench/setup.json.
{
  cat <<'RS'
use serde::{Deserialize, Serialize};

use crate::types::DataType;

use super::ColumnId;

RS
  extract 9 50 "${catalog}/column.rs"
  extract 65 90 "${catalog}/column.rs"
  extract 95 118 "${catalog}/column.rs"
} >"${app}/domain/catalog/column.rs"

# -- domain/catalog/table.rs -----------------------------------------------------
{
  cat <<'RS'
use std::collections::HashMap;

use crate::domain::RecExpr;
use crate::types::DataType;

use super::{CatalogError, ColumnCatalog, ColumnDesc, ColumnId, TableId};

RS
  extract 8 142 "${catalog}/table.rs" | sed 's/\bBTreeMap\b/std::collections::BTreeMap/g'
} >"${app}/domain/catalog/table.rs"

# -- domain/catalog/index.rs -----------------------------------------------------
{
  cat <<'RS'
use crate::binder::IndexType;

use super::{ColumnId, IndexId, TableId};

RS
  extract 6 51 "${catalog}/index.rs"
} >"${app}/domain/catalog/index.rs"

# -- domain/catalog/function.rs --------------------------------------------------
{
  cat <<'RS'
use crate::types::DataType;

RS
  extract 5 13 "${catalog}/function.rs"
} >"${app}/domain/catalog/function.rs"

# -- domain/catalog/schema.rs ----------------------------------------------------
{
  cat <<'RS'
use std::collections::HashMap;
use std::sync::Arc;

use crate::binder::IndexType;
use crate::domain::RecExpr;
use crate::types::DataType;

use super::{CatalogError, ColumnCatalog, ColumnId, FunctionCatalog, IndexCatalog, IndexId, SchemaId, TableCatalog, TableId};

RS
  extract 11 111 "${catalog}/schema.rs"
  extract 120 180 "${catalog}/schema.rs"
} >"${app}/domain/catalog/schema.rs"

# -- domain/catalog/root.rs ------------------------------------------------------
# Drops the system schema; pg_catalog needs the SQL parser.
{
  cat <<'RS'
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::binder::IndexType;
use crate::domain::RecExpr;
use crate::types::DataType;

use super::{CatalogError, ColumnCatalog, ColumnId, ColumnRefId, FunctionCatalog, IndexCatalog, IndexId, SchemaCatalog, SchemaId, TableCatalog, TableId, TableRefId};

RS
  extract 12 32 "${catalog}/root.rs"
  extract 34 173 "${catalog}/root.rs"
  extract 176 189 "${catalog}/root.rs"
  extract 221 229 "${catalog}/root.rs"
} >"${app}/domain/catalog/root.rs"

# -- domain/catalog/mod.rs -------------------------------------------------------
# ColumnRefId::from_str gains the (occurrence) suffix by patch.
{
  cat <<'RS'
// Sliced from risinglight src/catalog/. The default schema is id 0: pg_catalog is not ported.

mod column;
mod function;
mod index;
mod root;
mod schema;
mod table;

pub use column::{ColumnCatalog, ColumnDesc};
pub use function::FunctionCatalog;
pub use index::IndexCatalog;
pub use root::RootCatalog;
pub use schema::SchemaCatalog;
pub use table::{TableCatalog, TableKind};

use std::str::FromStr;
use std::sync::Arc;

RS
  extract 22 156 "${catalog}/mod.rs" | sed -e 's/, Serialize, Deserialize//' -e 's/, Serialize//'
  extract 157 182 "${catalog}/mod.rs"
} >"${app}/domain/catalog/mod.rs"

# -- ruleset/risinglight/rules/expr.rs -------------------------------------------
{
  cat <<'RS'
use egg::{rewrite as rw, Id, Subst};

use crate::domain::{var, EGraph, Rewrite};
use crate::types::DataValue;

RS
  extract 9 116 "${rules}/expr.rs"
  echo
  extract 118 124 "${rules}/expr.rs"
  echo
  extract 182 231 "${rules}/expr.rs"
} | sed 's/[[:space:]]*$//' >"${app}/ruleset/risinglight/rules/expr.rs"

# -- ruleset/risinglight/rules/plan.rs -------------------------------------------
# Appliers hoist to appliers.rs; let-chain rewritten for edition 2021.
{
  cat <<'RS'
use egg::{rewrite as rw, Id, Subst};

use crate::binder::{IndexType, VectorDistance};
use crate::domain::{pattern, var, EGraph, Expr, Rewrite};
use crate::types::DataValue;

use super::super::appliers::{apply_column0, apply_proj, column_prune, extract_key, produced};
use super::schema::schema_is_eq;

RS
  extract 13 19 "${rules}/plan.rs"
  echo
  extract 21 28 "${rules}/plan.rs"
  echo
  extract 30 44 "${rules}/plan.rs"
  echo
  extract 46 104 "${rules}/plan.rs"
  echo
  extract 106 112 "${rules}/plan.rs"
  echo
  extract 114 142 "${rules}/plan.rs"
  echo
  extract 144 202 "${rules}/plan.rs"
  echo
  extract 204 280 "${rules}/plan.rs"
  echo
  extract 477 486 "${rules}/plan.rs"
  echo
  extract 488 497 "${rules}/plan.rs"
  echo
  extract 499 508 "${rules}/plan.rs"
  echo
  extract 521 530 "${rules}/plan.rs"
  echo
  extract 355 401 "${rules}/plan.rs"
  echo
  extract 403 421 "${rules}/plan.rs"
  echo
  # Rewrite the let-chain (relative lines 45..49 of this 53-line slice) to nested `if let`.
  extract 423 475 "${rules}/plan.rs" | sed \
    -e '45s/index_type()$/index_type() {/' \
    -e '46d' \
    -e '47s/{/if distance == vector_op {/' \
    -e '49a}'
} | sed 's/[[:space:]]*$//' >"${app}/ruleset/risinglight/rules/plan.rs"

# -- ruleset/risinglight/rules/schema.rs -----------------------------------------
{
  cat <<'RS'
use egg::{Id, Subst};

use crate::domain::{var, EGraph};

RS
  extract 46 55 "${rules}/schema.rs" | sed 's/^pub fn schema_is_eq/pub(super) fn schema_is_eq/'
} >"${app}/ruleset/risinglight/rules/schema.rs"

# -- ruleset/risinglight/rules/order.rs ------------------------------------------
{
  cat <<'RS'
use egg::{rewrite as rw, Id, Subst};

use crate::domain::{var, EGraph, Rewrite};

RS
  extract 44 72 "${rules}/order.rs"
} >"${app}/ruleset/risinglight/rules/order.rs"

# -- ruleset/risinglight/rules/range.rs ------------------------------------------
{
  cat <<'RS'
use egg::{rewrite as rw, Id, Subst};

use crate::domain::{var, EGraph, Rewrite};

RS
  extract 87 116 "${rules}/range.rs"
} >"${app}/ruleset/risinglight/rules/range.rs"

# -- ruleset/risinglight/appliers.rs ---------------------------------------------
{
  cat <<'RS'
// Sliced from risinglight src/planner/rules/plan.rs: its 4 custom Appliers, hoisted to top level.

use std::collections::HashSet;

use egg::{Applier, Id, PatternAst, Subst, Symbol};
use itertools::Itertools;

use crate::domain::{pattern, var, EGraph, Expr, ExprAnalysis, ExprExt, Pattern};

RS
  # apply_column0: constructor head and tail around the hoisted struct.
  extract 282 283 "${rules}/plan.rs" | sed 's/^fn apply_column0/pub fn apply_column0/'
  extract 312 317 "${rules}/plan.rs"
  echo
  extract 284 288 "${rules}/plan.rs" | sed 's/\bVar\b/egg::Var/g'
  echo
  extract 289 311 "${rules}/plan.rs"
  echo

  # extract_key: constructor head and tail around the hoisted struct.
  extract 319 320 "${rules}/plan.rs" | sed 's/^fn extract_key/pub fn extract_key/'
  extract 347 353 "${rules}/plan.rs"
  echo
  extract 321 326 "${rules}/plan.rs" | sed 's/\bVar\b/egg::Var/g'
  echo
  extract 327 346 "${rules}/plan.rs"
  echo

  # apply_proj: constructor head and tail around the hoisted struct.
  extract 551 556 "${rules}/plan.rs" | sed 's/^fn apply_proj/pub fn apply_proj/'
  extract 593 606 "${rules}/plan.rs"
  echo
  extract 557 561 "${rules}/plan.rs" | sed 's/\bVar\b/egg::Var/g'
  echo
  extract 562 592 "${rules}/plan.rs"
  echo

  # column_prune: constructor head and tail around the hoisted struct.
  extract 608 612 "${rules}/plan.rs" | sed 's/^fn column_prune/pub fn column_prune/'
  extract 642 647 "${rules}/plan.rs"
  echo
  extract 613 617 "${rules}/plan.rs" | sed 's/\bVar\b/egg::Var/g'
  echo
  extract 618 641 "${rules}/plan.rs"
  echo

  cat <<'RS'
RS
  extract 511 519 "${rules}/plan.rs" | sed 's/^fn produced/pub(super) fn produced/'
} >"${app}/ruleset/risinglight/appliers.rs"

# -- runner/optimizer/mod.rs --------------------------------------------------
# Skips Config (16-21, lives in domain/utils.rs) and costs/rows/catalog (83-110, unported EXPLAIN).
{
  cat <<'RS'
// Sliced from risinglight src/planner/optimizer.rs.

use std::sync::LazyLock;

use crate::catalog::RootCatalogRef;
use crate::domain::{Config, CostFn, ExprAnalysis, RecExpr, Rewrite, Statistics};
use crate::ruleset::rules;

RS
  extract 10 14 "${src}/optimizer.rs"
  echo
  extract 23 81 "${src}/optimizer.rs" | sed 's/cost::CostFn/CostFn/'
  echo "}"
  echo
  extract 113 147 "${src}/optimizer.rs"
} >"${app}/runner/optimizer/mod.rs"
