#!/bin/bash
# Reproduce applications/diospyros/{domain,ruleset/diospyros}/ from
# cucapra/diospyros src/dios-egraphs/src/, and bench/ from the Racket
# frontend src/example-gen.rkt.
# Args: $1 = upstream checkout root, $2 = repo root.
set -euo pipefail

UP="$1"
REPO="$2"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
source "${SCRIPT_DIR}/../log.sh"
APP="${REPO}/applications/diospyros"

mkdir -p "${APP}/domain" "${APP}/ruleset/diospyros"
bash "${SCRIPT_DIR}/dios-split.sh" "${UP}/src/dios-egraphs/src" "${APP}"
if [ "${INCLUDE_BENCH:-0}" = 1 ]; then
  log_step bench "kernels: 21 configs" # evaluation/asplos_parameters.json
  python "${SCRIPT_DIR}/gen-bench.py" "${UP}" "${APP}"
fi
