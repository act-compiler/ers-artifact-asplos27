#!/bin/bash
# Per-upstream path declaration for the glenside upstream, sourced by external/common.sh.

OWNED_ROOTS=(
  applications/glenside/domain
  applications/glenside/ruleset
)

BENCH_ROOTS=(
  applications/glenside/bench
)

KEEP_FILES=(
  applications/glenside/domain/mod.rs
  applications/glenside/domain/utils.rs
)

OWNED_PREFIXES=(
  applications/glenside/
)
