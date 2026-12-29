#!/bin/bash
# Per-upstream path declaration for the risinglight upstream, sourced by external/common.sh.

OWNED_ROOTS=(
  applications/risinglight/domain
  applications/risinglight/ruleset
  applications/risinglight/runner/optimizer
)

BENCH_ROOTS=(
  applications/risinglight/bench
)

KEEP_FILES=(
  applications/risinglight/domain/mod.rs
  applications/risinglight/domain/types/mod.rs
  applications/risinglight/ruleset/risinglight/mod.rs
  applications/risinglight/ruleset/risinglight/rules/mod.rs
)

OWNED_PREFIXES=(
  applications/risinglight/
)
