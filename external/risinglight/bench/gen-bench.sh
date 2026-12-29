#!/bin/bash
# Regenerate applications/risinglight/bench/tpch/ from upstream's own TPC-H planner test:
# tests/planner_test/tpch.planner.sql's prepare block and tests/sql/tpch/q*.sql.
# Args: $1 = risinglight upstream checkout root (at the pinned SHA), $2 = applications/risinglight root.
# Applies db-accessors.patch and injects examples/dump_bench.rs into the checkout, builds, dumps,
# then reverts. Any query that fails to bind or round-trip fails the run.
# Needs protoc (upstream's risinglight_proto shells out to it); the docker image has one.
# All 22 queries run in one dump_bench process: they share the database the prepare block seeds.
set -euo pipefail

UP="$1"
APP="$2"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
source "${SCRIPT_DIR}/../../log.sh"

if [ -z "${PROTOC:-}" ]; then
  if command -v protoc >/dev/null 2>&1; then
    PROTOC="$(command -v protoc)"
  else
    echo "risinglight/gen-bench.sh: no protoc found -- set PROTOC=/path/to/protoc" >&2
    exit 1
  fi
fi
export PROTOC

# Only a patch this run applied is reverted; a pre-patched checkout is left alone.
patched=0
cleanup() {
  if [ "${patched}" = 1 ]; then
    git -C "${UP}" apply -R "${SCRIPT_DIR}/db-accessors.patch" >/dev/null ||
      echo "risinglight/gen-bench.sh: reverse-apply failed; ${UP} left dirty" >&2
  fi
  rm -f "${UP}/examples/dump_bench.rs"
}
trap cleanup EXIT

if grep -q "pub fn bind_plan" "${UP}/src/db.rs"; then
  log_step skip "db-accessors.patch already applied"
else
  quiet git -C "${UP}" apply "${SCRIPT_DIR}/db-accessors.patch"
  patched=1
fi
mkdir -p "${UP}/examples"
cp "${SCRIPT_DIR}/dump_bench.rs" "${UP}/examples/dump_bench.rs"

(cd "${UP}" && quiet cargo build --quiet --release --example dump_bench)

log_step bench "tpch: 22 queries + setup.json" # QUERIES in dump_bench.rs

mkdir -p "${APP}/bench/tpch"
"${UP}/target/release/examples/dump_bench" "${APP}/bench/tpch"
