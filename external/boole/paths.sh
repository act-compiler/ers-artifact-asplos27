#!/bin/bash
# Per-upstream path declaration for the boole upstream, sourced by external/common.sh.

OWNED_ROOTS=(
  applications/boole/domain
  applications/boole/ruleset
)

BENCH_ROOTS=(
  applications/boole/bench
)

KEEP_FILES=(
  applications/boole/domain/mod.rs
  applications/boole/domain/analysis.rs
  applications/boole/domain/extract.rs
  applications/boole/ruleset/boole/mod.rs
)

OWNED_PREFIXES=(
  applications/boole/
)
