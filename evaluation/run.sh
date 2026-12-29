#!/bin/bash

# Runs one application's benchmarks under a scheduler profile, inside the evaluation image.
# Usage: run.sh <app> <profile.yaml> <output_dir> [bench]...
# <output_dir> must be new; [bench] is a file or folder of the application.

set -euo pipefail

[ $# -ge 3 ] || { echo "Usage: $0 <app> <profile.yaml> <output_dir> [bench]..." && exit 1; }
APP="$1"
PROFILE="$(realpath -e "$2")"
OUT="$(realpath "$3")"
shift 3
cd "$(dirname "$0")/../applications/$APP"

BENCHES=(bench)
case "$APP" in # how the input files end
  math) INPUT='\.expr' ;;
  boole) INPUT='\.bench' BENCHES=(bench/{csa,booth,dch}/mul[48]*.bench bench/*_map/mul4_*.bench) ;;
  glenside) INPUT='\.glenside' ;;
  risinglight) INPUT='\.plan\.json' ;;
  diospyros) INPUT='/spec\.rkt' ;;
  szalinski) INPUT='\.csexp' ;;
  eqmap) INPUT='\.(txt|v)' ;;
  *) echo "Error: use run-herbie.sh for $APP" && exit 1 ;;
esac
[ $# -eq 0 ] || BENCHES=("$@")

FILES="$(find "${BENCHES[@]}" -regextype posix-extended -regex ".*$INPUT" -type f | sort)"
[ -n "$FILES" ] || { echo "Error: no $APP benchmark in ${BENCHES[*]}" && exit 1; }
mkdir "$OUT"

echo "[$APP] build"
cargo build --release --locked --manifest-path runner/Cargo.toml >"$OUT/build.log" 2>&1 ||
  { cat "$OUT/build.log" && exit 1; }

# ERS (Learned) asks a model server for its decisions.
MODEL="$(sed -n 's/^ *model_dir: *//p' "$PROFILE" | sort -u)"
if [ -n "$MODEL" ]; then
  export DRS_SERVE_SOCK="/tmp/$APP.sock"
  PYTHONPATH=../../drs/train python -B -m drs_train.serve --checkpoint "$MODEL" \
    --sock "$DRS_SERVE_SOCK" >"$OUT/server.log" 2>&1 &
  SERVER=$!
  trap 'kill $SERVER 2>/dev/null || true' EXIT
  # Wait up to 600 s, or until the server exits.
  for ((i = 0; i < 600; i++)); do
    if grep -q 'listening on' "$OUT/server.log" || ! kill -0 $SERVER 2>/dev/null; then break; fi
    sleep 1
  done
  grep 'listening on' "$OUT/server.log" ||
    { echo "[$APP] FAILED: no model server, see $OUT/server.log" && exit 1; }
fi

RC=0
for file in $FILES; do
  bench="$(sed -E "s@$INPUT\$@@" <<<"$file")"
  echo "[$APP] $bench"
  mkdir -p "$OUT/$(dirname "$bench")"
  LOG_ROOT="$OUT/$(dirname "$bench")" EVAL_CONFIG="$PROFILE" \
    "runner/target/release/$APP-eval" "$file" "$bench" >"$OUT/$bench.log" 2>&1 ||
    { echo "[$APP] FAILED: see $OUT/$bench.log" && RC=1; }
done

# A scheduler that failed is recorded beside the rows, and the runner still exits 0.
FAILURES="$(find "$OUT" -name '*.failures.jsonl')"
if [ -n "$FAILURES" ]; then
  echo "[$APP] FAILED schedulers are recorded in:"
  echo "$FAILURES"
  RC=1
fi
exit $RC
