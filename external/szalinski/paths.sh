#!/bin/bash
# Per-upstream path declaration for the szalinski upstream, sourced by external/common.sh.

OWNED_ROOTS=(
  applications/szalinski/domain
  applications/szalinski/ruleset
  applications/szalinski/runner/prepare
)

BENCH_ROOTS=(
  applications/szalinski/bench
)

KEEP_FILES=(
  applications/szalinski/domain/mod.rs
  applications/szalinski/ruleset/szalinski/mod.rs
  applications/szalinski/runner/prepare/mod.rs
)

OWNED_PREFIXES=(
  applications/szalinski/
)
