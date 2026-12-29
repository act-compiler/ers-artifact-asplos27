#!/bin/bash
# Reproduce applications/eqmap/bench/circuit/{iscas85,lgsynth91}/ from
# ispras/hdl-benchmarks, LUT-mapped by external/eqmap/bench/yosys-map.sh.
# LGSynth uses the _orig variant; _sweep/_synth are already ABC-processed.
# Args: $1 = upstream checkout root, $2 = repo root.
set -euo pipefail

UP="$1"
REPO="$2"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
source "${SCRIPT_DIR}/../log.sh"
CIRCUIT_ROOT="${REPO}/applications/eqmap/bench/circuit"
MAP_SH="${SCRIPT_DIR}/../eqmap/bench/yosys-map.sh"

if [ "${INCLUDE_BENCH:-0}" = 1 ]; then
  command -v yowasp-yosys >/dev/null || {
    echo "hdl-benchmarks/copy.sh: yowasp-yosys missing -- rebuild the docker image" >&2
    exit 1
  }

  FAILDIR="$(mktemp -d)"
  trap 'rm -rf "${FAILDIR}"' EXIT
  mkdir -p "${FAILDIR}/iscas85" "${FAILDIR}/lgsynth91"

  ISCAS_OUT="${CIRCUIT_ROOT}/iscas85"
  ISCAS_CIRCUITS=(c17 c432 c499 c880 c1355 c1908 c2670 c3540 c5315 c6288 c7552)

  log_step bench "iscas85: ${#ISCAS_CIRCUITS[@]} circuits"
  mkdir -p "${ISCAS_OUT}"
  # Each circuit is an independent yosys invocation; fan out with xargs -P.
  printf '%s\n' "${ISCAS_CIRCUITS[@]}" | xargs -P "${JOBS}" -I{} bash -c \
    "bash '${MAP_SH}' '${UP}/iscas85/verilog/{}.v' '${ISCAS_OUT}/{}.v' 2>'${FAILDIR}/iscas85/{}.err' || :"
  for name in "${ISCAS_CIRCUITS[@]}"; do
    if [ -s "${FAILDIR}/iscas85/${name}.err" ]; then
      log_step skip "iscas85/${name}: $(<"${FAILDIR}/iscas85/${name}.err")" >&2
    fi
  done

  # LGSynth'91 combinational suite: 64 circuits from Verilog/cmlexamples.
  LGSYNTH_OUT="${CIRCUIT_ROOT}/lgsynth91"
  LGSYNTH_CIRCUITS=(
    9symml alu2 alu4 apex6 apex7 b1 b9 c8 cc cht cm138a cm150a cm151a cm152a
    cm162a cm163a cm42a cm82a cm85a cmb comp cordic count cu dalu decod des
    example2 f51m frg1 frg2 i1 i2 i3 i4 i5 i6 i7 i8 i9 i10 k2 lal majority mux
    my_adder pair parity pcle pcler8 pm1 rot sct t481 tcon term1 ttt2
    unreg vda x1 x2 x3 x4 z4ml
  )

  log_step bench "lgsynth91: ${#LGSYNTH_CIRCUITS[@]} circuits"
  mkdir -p "${LGSYNTH_OUT}"
  printf '%s\n' "${LGSYNTH_CIRCUITS[@]}" | xargs -P "${JOBS}" -I{} bash -c \
    "bash '${MAP_SH}' '${UP}/lgsynth91/Verilog/cmlexamples/{}_orig.v' '${LGSYNTH_OUT}/{}.v' 2>'${FAILDIR}/lgsynth91/{}.err' || :"
  for name in "${LGSYNTH_CIRCUITS[@]}"; do
    if [ -s "${FAILDIR}/lgsynth91/${name}.err" ]; then
      log_step skip "lgsynth91/${name}: $(<"${FAILDIR}/lgsynth91/${name}.err")" >&2
    fi
  done
fi
