#!/bin/bash
# Per-upstream path declaration for the diospyros upstream, sourced by external/common.sh.

OWNED_ROOTS=(
  applications/diospyros/domain
  applications/diospyros/ruleset
)

BENCH_ROOTS=(
  applications/diospyros/bench
)

KEEP_FILES=(
  applications/diospyros/domain/mod.rs
  applications/diospyros/domain/analysis.rs
  applications/diospyros/ruleset/diospyros/mod.rs
)

OWNED_PREFIXES=(
  applications/diospyros/
)
