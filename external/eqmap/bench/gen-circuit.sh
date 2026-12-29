#!/bin/bash
# Regenerate applications/eqmap/bench/circuit/ from upstream's own tests/**/*.v.
# Each design is classified by its `// RUN:` line: MAPPED is copied verbatim,
# GATE_LEVEL goes through yosys-map.sh. A declared circuit that fails is a defect.
# Args: $1 = eqmap checkout root, $2 = applications/eqmap root.
set -euo pipefail

UP="$(cd "$1" && pwd)"
APP="$(cd "$2" && pwd)"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
source "${SCRIPT_DIR}/../../log.sh"

command -v yowasp-yosys >/dev/null || {
  echo "eqmap/gen-circuit.sh: yowasp-yosys missing -- rebuild the docker image" >&2
  exit 1
}

WORK="$(mktemp -d)"
trap 'rm -rf "${WORK}"' EXIT

rm -rf "${APP}/bench/circuit/disassemble" "${APP}/bench/circuit/driver" \
  "${APP}/bench/circuit/verilog" "${APP}/bench/circuit/verify"
mkdir -p "${APP}/bench/circuit"

# RUN line calls eqmap_fpga directly, so these are already mapped.
MAPPED=(
  tests/driver/add_synth.v tests/driver/big_decimal.v tests/driver/gate_test.v
  tests/driver/mk_rpt.v tests/driver/rewrite_bug.v tests/driver/unused_input.v
  tests/disassemble/mux_l4.v tests/verilog/top_5xp1_y0_synth.v
  tests/verilog/top_5xp1_y1_synth.v verilog/multPipe_n4.v
)

# RUN line calls bin/eqmap, which synthesizes before eqmap_fpga.
GATE_LEVEL=(
  tests/verify/add_synth.v
)

# Copy `$2` into bench/circuit under upstream's own directory layout.
emit_circuit() {
  local rel="$1" src="$2" updir stem
  updir="$(basename "$(dirname "${rel}")")"
  stem="$(basename "${rel}" .v)"
  mkdir -p "${APP}/bench/circuit/${updir}"
  cp "${src}" "${APP}/bench/circuit/${updir}/${stem}.v"
}

log_step bench "circuits: $((${#MAPPED[@]} + ${#GATE_LEVEL[@]})) designs"

for rel in "${MAPPED[@]}"; do
  emit_circuit "${rel}" "${UP}/${rel}"
done

for rel in "${GATE_LEVEL[@]}"; do
  stem="$(basename "${rel}" .v)"
  bash "${SCRIPT_DIR}/yosys-map.sh" "${UP}/${rel}" "${WORK}/${stem}.v"
  emit_circuit "${rel}" "${WORK}/${stem}.v"
done
