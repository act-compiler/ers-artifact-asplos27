#!/bin/bash
# Per-upstream path declaration for the ruler upstream, sourced by external/common.sh.
# Owns no roots itself: its copy.sh writes rules.rkt files into herbie's ruleset
# root (wiped and attributed under herbie), so regenerate via --only-repos=herbie,ruler.

OWNED_ROOTS=()

BENCH_ROOTS=()

KEEP_FILES=()

OWNED_PREFIXES=()
