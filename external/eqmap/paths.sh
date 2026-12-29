#!/bin/bash
# Per-upstream path declaration for the eqmap upstream, sourced by external/common.sh.

OWNED_ROOTS=(
  applications/eqmap/domain
  applications/eqmap/ruleset
  applications/eqmap/runner/frontend
)

BENCH_ROOTS=(
  applications/eqmap/bench/lutlang
  applications/eqmap/bench/circuit/disassemble
  applications/eqmap/bench/circuit/driver
  applications/eqmap/bench/circuit/verilog
  applications/eqmap/bench/circuit/verify
)

KEEP_FILES=(
  applications/eqmap/domain/mod.rs
  applications/eqmap/ruleset/eqmap/mod.rs
  applications/eqmap/runner/frontend/mod.rs
)

OWNED_PREFIXES=(
  applications/eqmap/
)
