#!/bin/bash
# Reproduce applications/eqmap/{domain,ruleset/eqmap,bench}/ from
# cornell-zhang/eqmap src/ and tests/.
# Args: $1 = upstream checkout root, $2 = repo root.
set -euo pipefail

UP="$1"
REPO="$2"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
source "${SCRIPT_DIR}/../log.sh"
APP="${REPO}/applications/eqmap"

mkdir -p "${APP}/domain" "${APP}/ruleset/eqmap" "${APP}/runner/frontend" "${APP}/bench"
bash "${SCRIPT_DIR}/eqmap-split.sh" "${UP}" "${APP}"

if [ "${INCLUDE_BENCH:-0}" = 1 ]; then
  # Both the expression and circuit corpora come from this upstream alone.
  python3 "${SCRIPT_DIR}/bench/split-expr.py" "${UP}" "${APP}"
  n="$(find "${APP}/bench/lutlang" -type f -name '*.txt' | wc -l)"
  log_step bench "lutlang: ${n} expressions"
  bash "${SCRIPT_DIR}/bench/gen-circuit.sh" "${UP}" "${APP}"
fi
