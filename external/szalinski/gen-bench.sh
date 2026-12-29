#!/bin/bash
# Replays uwplse/szalinski's own Makefile pipeline over every model in inputs/:
# openscad -o (Makefile:65) -> scripts/reduce-fn.py (:68) -> parse-csg with
# SZ_PARSE_SHUFFLE_RNG=0 (:72).
# BENCH_NAMES is upstream's 16 .scad minus the 3 byte-identical aec-fig15 duplicates.
# Args: $1 = upstream checkout root, $2 = repo root.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
source "${SCRIPT_DIR}/../log.sh"

UP="$1"
OUT="$2/applications/szalinski/bench"

command -v openscad >/dev/null || {
  echo "szalinski/gen-bench.sh: openscad missing -- rebuild the docker image" >&2
  exit 1
}

cd "${UP}"
export OPENSCADPATH=.
quiet cargo build --release --bin parse-csg
mkdir -p out "${OUT}"

# name -> relative .scad path.
declare -A BENCH_NAMES=(
  [CardFramer]=aec-table2/CardFramer.scad
  [CassetteStorage]=aec-table2/CassetteStorage.scad
  [ChargingStation]=aec-table2/ChargingStation.scad
  [CircleCell]=aec-table2/CircleCell.scad
  [CNCBitCase]=aec-table2/CNCBitCase.scad
  [HexWrenchHolder]=aec-table2/HexWrenchHolder.scad
  [RaspberryPiCover]=aec-table2/RaspberryPiCover.scad
  [SDCardRack]=aec-table2/SDCardRack.scad
  [SingleRowHolder]=aec-table2/SingleRowHolder.scad
  [TackleBox]=aec-table2/TackleBox.scad
  [GearFlat]=aec-fig15/gear_flat.scad
  [Nintendo]=aec-fig15/nintendo.scad
  [Tray]=aec-fig15/tray.scad
)

gen_one() {
  local name="$1" stem="$2" raw fn csexp
  # openscad -o writes next to the .scad.
  raw="inputs/${stem}.raw.csg"
  fn="out/${stem}.fn.csg"
  csexp="out/${stem}.normal.csexp"
  mkdir -p "$(dirname "${fn}")"
  quiet openscad -o "$(basename "${raw}")" "inputs/${stem}.scad"
  quiet ./scripts/reduce-fn.py "${raw}" "${fn}"
  rm -f "${raw}"
  quiet env SZ_PARSE_SHUFFLE_RNG=0 target/release/parse-csg "${fn}" "${csexp}"
  cp "${csexp}" "${OUT}/${name}.csexp"
}
export -f gen_one quiet
export OUT

log_step bench "csexp: ${#BENCH_NAMES[@]} models"

for name in "${!BENCH_NAMES[@]}"; do
  printf '%s %s\n' "${name}" "${BENCH_NAMES[$name]%.scad}"
done | xargs -P "${JOBS}" -L1 bash -c 'gen_one "$@"' _
