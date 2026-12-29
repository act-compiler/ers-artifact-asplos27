#!/bin/bash
# Reproduce applications/risinglight/{domain,ruleset/risinglight,runner/optimizer,bench}/ from
# risinglightdb/risinglight src/.
# Args: $1 = upstream checkout root, $2 = repo root.
set -euo pipefail

UP="$1"
REPO="$2"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
APP="${REPO}/applications/risinglight"

mkdir -p "${APP}/domain" "${APP}/ruleset/risinglight" "${APP}/runner" "${APP}/bench"
bash "${SCRIPT_DIR}/risinglight-split.sh" "${UP}" "${APP}"

if [ "${INCLUDE_BENCH:-0}" = 1 ]; then
  # TPC-H plan dumps (q1..q22) + bench/tpch/setup.json (upstream's own planner-test setup).
  bash "${SCRIPT_DIR}/bench/gen-bench.sh" "${UP}" "${APP}"
fi
