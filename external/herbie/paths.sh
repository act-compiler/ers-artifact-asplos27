#!/bin/bash
# Per-upstream path declaration for the herbie upstream, sourced by external/common.sh.
# The ruleset root also holds ruler-generated rules.rkt files, so a narrowed
# regeneration of herbie needs --only-repos=herbie,ruler.

OWNED_ROOTS=(
  applications/herbie/domain
  applications/herbie/runner
  applications/herbie/ruleset
)

BENCH_ROOTS=(
  applications/herbie/bench
)

KEEP_FILES=(
  applications/herbie/domain/mod.rs
  applications/herbie/runner/egg-herbie/Cargo.lock
)

OWNED_PREFIXES=(
  applications/herbie/
)
