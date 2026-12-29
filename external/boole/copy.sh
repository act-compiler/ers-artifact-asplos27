#!/bin/bash
# Reproduce applications/boole/{domain,ruleset/boole,bench}/ from Yu-Maryland/BoolE.
# Args: $1 = upstream checkout root, $2 = repo root.
set -euo pipefail

UP="$1"
REPO="$2"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
APP="${REPO}/applications/boole"

mkdir -p "${APP}/domain" "${APP}/ruleset/boole"
bash "${SCRIPT_DIR}/boole-split.sh" "${UP}" "${APP}"

if [ "${INCLUDE_BENCH:-0}" = 1 ]; then
  bash "${SCRIPT_DIR}/gen-bench.sh" "${UP}" "${APP}"
fi
