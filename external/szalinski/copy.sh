#!/bin/bash
# Reproduce applications/szalinski/{domain,ruleset/szalinski,runner/prepare}/ from
# uwplse/szalinski src/, and bench/ from inputs/**/*.scad under --include-bench.
# Args: $1 = upstream checkout root, $2 = repo root.
set -euo pipefail

UP="$1"
REPO="$2"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
APP="${REPO}/applications/szalinski"

mkdir -p "${APP}/domain" "${APP}/ruleset/szalinski" "${APP}/runner/prepare"
bash "${SCRIPT_DIR}/szalinski-split.sh" "${UP}" "${APP}"

if [ "${INCLUDE_BENCH:-0}" = 1 ]; then
  mkdir -p "${APP}/bench"
  # csexp corpus: openscad -> reduce-fn.py -> parse-csg.
  bash "${SCRIPT_DIR}/gen-bench.sh" "${UP}" "${REPO}"
fi
