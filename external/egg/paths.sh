#!/bin/bash
# Per-upstream path declaration for the egg upstream, sourced by external/common.sh.
# egg owns the Math app (its language/ruleset come from egg's own test suite).

OWNED_ROOTS=(
  applications/math/domain
  applications/math/ruleset
)

# rmcts/copy.sh generates the math bench.
BENCH_ROOTS=()

KEEP_FILES=(
  applications/math/domain/mod.rs
  applications/math/domain/utils.rs
  applications/math/ruleset/math/mod.rs
)

OWNED_PREFIXES=(
  applications/math/
)
