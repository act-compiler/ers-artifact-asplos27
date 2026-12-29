#!/bin/bash
# Shared gate-to-LUT recipe, run as `yosys-map.sh <src> <out>`.
# The recipe itself is map.ys (upstream eqmap's bin/eqmap:65-70, FAMILY:43, SYNTH_OPT:46).
# No `ulimit -v` (WASI yosys needs the address space) and no time bound.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
src="$1"
out="$2"
work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT

cp "${src}" "${work}/in.v"
cp "${SCRIPT_DIR}/map.ys" "${work}/map.ys"

if ! (cd "${work}" && yowasp-yosys -q -s map.ys >map.log 2>&1); then
  echo "eqmap/yosys-map.sh: yosys synth failed on ${src}:" >&2
  # Always emits a reason, so a caller can classify on non-empty stderr.
  if [ -s "${work}/map.log" ]; then
    tail -20 "${work}/map.log" >&2
  else
    echo "  (no log output)" >&2
  fi
  exit 1
fi
mv "${work}/out.v" "${out}"
