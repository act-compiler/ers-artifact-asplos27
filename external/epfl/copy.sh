#!/bin/bash
# Reproduce applications/eqmap/bench/circuit/epfl/ from lsils/benchmarks (the
# EPFL combinational benchmark suite), LUT-mapped through eqmap's own yosys
# recipe (external/eqmap/bench/yosys-map.sh) -- the same recipe as the iscas85
# and lgsynth91 tracks, so all three go through upstream eqmap's Bring Your
# Own RTL flow identically.
# Args: $1 = upstream checkout root, $2 = repo root.
set -euo pipefail

UP="$1"
REPO="$2"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
source "${SCRIPT_DIR}/../log.sh"
OUT="${REPO}/applications/eqmap/bench/circuit/epfl"
MAP_SH="${SCRIPT_DIR}/../eqmap/bench/yosys-map.sh"

if [ "${INCLUDE_BENCH:-0}" = 1 ]; then
  command -v yowasp-yosys >/dev/null || {
    echo "epfl/copy.sh: yowasp-yosys missing -- rebuild the docker image" >&2
    exit 1
  }

  CIRCUITS=(
    arithmetic/adder arithmetic/bar arithmetic/div arithmetic/log2
    arithmetic/max arithmetic/multiplier arithmetic/sin arithmetic/sqrt arithmetic/square
    random_control/arbiter random_control/cavlc random_control/ctrl random_control/dec
    random_control/i2c random_control/int2float random_control/mem_ctrl
    random_control/priority random_control/router random_control/voter
  )

  mkdir -p "${OUT}"
  FAILDIR="$(mktemp -d)"
  trap 'rm -rf "${FAILDIR}"' EXIT
  mkdir -p "${FAILDIR}/arithmetic" "${FAILDIR}/random_control"

  log_step bench "epfl: ${#CIRCUITS[@]} circuits"
  # Each circuit is an independent yosys invocation; fan out with xargs -P.
  printf '%s\n' "${CIRCUITS[@]}" | xargs -P "${JOBS}" -I{} bash -c \
    "bash '${MAP_SH}' '${UP}/{}.v' \"${OUT}/\$(basename {}).v\" 2>'${FAILDIR}/{}.err' || :"
  for rel in "${CIRCUITS[@]}"; do
    name="${rel#*/}"
    if [ -s "${FAILDIR}/${rel}.err" ]; then
      log_step skip "${name}: $(<"${FAILDIR}/${rel}.err")" >&2
    fi
  done
fi
