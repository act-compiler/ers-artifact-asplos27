#!/bin/bash

# Runs Herbie's benchmarks with one ruleset under a scheduler profile, inside the amd64 evaluation image.
# Usage: run-herbie.sh <ruleset> <profile.yaml> <output_dir> [bench]...
# <output_dir> must be new; [bench] is a file or folder of the application.

set -euo pipefail

[ $# -ge 3 ] || { echo "Usage: $0 <ruleset> <profile.yaml> <output_dir> [bench]..." && exit 1; }
RULESET="$1"
PROFILE="$(realpath -e "$2")"
OUT="$(realpath "$3")"
shift 3
cd "$(dirname "$0")/../applications/herbie"
[ $# -gt 0 ] || set -- bench/hamming

# The simplify phase is known by its number of rules.
case "$RULESET" in
  main) export DRS_EVAL_PHASE_RULES=209 ;;
  enumo) export DRS_EVAL_PHASE_RULES=274 ;;
  ruler) export DRS_EVAL_PHASE_RULES=133 ;;
  *) echo "Error: unknown ruleset $RULESET" && exit 1 ;;
esac

FILES="$(find "$@" -name '*.fpcore' -type f | sort)"
[ -n "$FILES" ] || { echo "Error: no herbie benchmark in $*" && exit 1; }
RULES="$(realpath -e "ruleset/$RULESET/rules.rkt")"
mkdir "$OUT"

echo "[herbie] build with the $RULESET ruleset"
install -m 0644 "$RULES" runner/src/syntax/rules.rkt
{
  cargo build --release --locked --manifest-path runner/egg-herbie/Cargo.toml &&
    make -C runner install
} >"$OUT/build.log" 2>&1 || { cat "$OUT/build.log" && exit 1; }

RC=0
for file in $FILES; do
  bench="${file%.fpcore}"
  log="$OUT/herbie/$RULESET/$bench.log" # the runner writes <bench>.jsonl beside it
  echo "[herbie] $bench"
  mkdir -p "$(dirname "$log")"
  LOG_ROOT="$OUT" EVAL_CONFIG="$PROFILE" RULESET="$RULESET" BENCH="$bench" \
    racket -y runner/src/herbie.rkt report --note "$RULESET" --profile --seed 1 --threads 1 \
    -o generate:taylor --timeout +inf.0 "$PWD/$file" "$OUT/report" >"$log" 2>&1 &&
    [ -s "${log%.log}.jsonl" ] ||
    { echo "[herbie] FAILED: see $log" && RC=1; }
  rm -rf "$OUT/report"
done

# A scheduler that failed is recorded beside the rows, and the runner still exits 0.
FAILURES="$(find "$OUT" -name '*.failures.jsonl')"
if [ -n "$FAILURES" ]; then
  echo "[herbie] FAILED schedulers are recorded in:"
  echo "$FAILURES"
  RC=1
fi
exit $RC
