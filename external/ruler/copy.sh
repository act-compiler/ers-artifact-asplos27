#!/bin/bash
# Synthesise rules.rkt for the two ruler-derived Herbie rulesets via
# upstream's gen-rules.rkt. `main` is upstream Herbie's, not generated.
# Args: $1 = upstream checkout, $2 = repo root.
set -euo pipefail

UP="$1"
REPO="$2"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
source "${SCRIPT_DIR}/../log.sh"

CONFIGS=(ruler enumo)

cd "${UP}/scripts/oopsla23/fig_8"

# Each config is an independent racket invocation; fan out with xargs -P.
gen_one() {
  local cfg="$1" out
  out="${REPO}/applications/herbie/ruleset/${cfg}/rules.rkt"
  mkdir -p "$(dirname "${out}")"
  racket gen-rules.rkt "${cfg}" \
    "${UP}/scripts/oopsla23/precomputed.json" \
    "${out}" >/dev/null
}
export -f gen_one
export UP REPO

printf '%s\n' "${CONFIGS[@]}" | xargs -P "${JOBS}" -L1 bash -c 'gen_one "$@"' _
