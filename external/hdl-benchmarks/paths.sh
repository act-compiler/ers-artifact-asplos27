#!/bin/bash
# Per-upstream path declaration for the hdl-benchmarks upstream (ispras/hdl-benchmarks),
# sourced by external/common.sh.

OWNED_ROOTS=()

BENCH_ROOTS=(
  applications/eqmap/bench/circuit/iscas85
  applications/eqmap/bench/circuit/lgsynth91
)

KEEP_FILES=()

OWNED_PREFIXES=(
  applications/eqmap/bench/circuit/iscas85/
  applications/eqmap/bench/circuit/lgsynth91/
)
