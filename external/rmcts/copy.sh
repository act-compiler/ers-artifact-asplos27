#!/bin/bash
# Reproduce schedulers/mcts-geb/ from hgl71964/rmcts@<sha>; under --include-bench,
# also run build-bench/ to dump one .expr per seed under applications/math/bench/sources/.
# Args: $1 = upstream checkout, $2 = repo root.
set -euo pipefail

UP="$1"
REPO="$2"
SCH="${REPO}/schedulers/mcts-geb"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
source "${SCRIPT_DIR}/../log.sh"
BB_DIR="${SCRIPT_DIR}/build-bench"
mkdir -p "${SCH}"

"${SCRIPT_DIR}/rmcts-split.sh" "${UP}" "${SCH}"
cp "${UP}/LICENSE" "${SCH}/LICENSE"
cp "${UP}/README.md" "${SCH}/README.md"

# Bring math.rs into build-bench/ for the include!; the seed-loop wrapper is
# ours, build_rand_expr itself comes from rmcts unchanged.
if [ "${INCLUDE_BENCH:-0}" = 1 ]; then
  cp "${UP}/tests/math.rs" "${BB_DIR}/tests-math.rs"

  # Dump one .expr file per seed.
  log_step bench "sources: 50 expressions" # sources in main.rs
  (cd "${BB_DIR}" && quiet cargo run --release --quiet -- "${REPO}/applications/math/bench")

  rm -f "${BB_DIR}/tests-math.rs" "${BB_DIR}/Cargo.lock"
  rm -rf "${BB_DIR}/target"
fi
