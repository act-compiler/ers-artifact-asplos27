#!/bin/bash
# Replays BoolE's benchmark/gen.sh five multiplier families through berkeley-abc,
# then main.rs:340's .aig -> .bench step, over upstream's full N=4..128 step 4 sweep.
# Widths above 32 are gitignored; only N<=32 is tracked.
# Args: $1 = upstream checkout root, $2 = applications/boole root.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
source "${SCRIPT_DIR}/../log.sh"

UP="$1"
APP="$2"
GENLIB="${UP}/benchmark/7nm.genlib"

command -v berkeley-abc >/dev/null || {
  echo "boole/gen-bench.sh: berkeley-abc missing -- rebuild the docker image" >&2
  exit 1
}

WORK="$(mktemp -d)"
trap 'rm -rf "${WORK}"' EXIT
cd "${WORK}"

WIDTHS=($(seq 4 4 128))
FAMS=(csa booth csa_map booth_map dch)
for fam in "${FAMS[@]}"; do
  mkdir -p "${APP}/bench/${fam}"
done

# gen.sh:57,61,65,71,77; `st` there is abc's alias for `strash`.
gen_one() {
  local N="$1" fam="$2" stem gen blif
  # Per-item blif name: the workers share one scratch dir.
  blif="t${N}_${fam}.blif"
  case "${fam}" in
    csa) stem="mul${N}" gen="gen -N ${N} -m ${blif}; strash" ;;
    booth) stem="mul${N}_booth" gen="gen -N ${N} -b ${blif}; strash" ;;
    csa_map) stem="mul${N}_map" gen="gen -N ${N} -m ${blif}; read ${GENLIB}; map; strash" ;;
    booth_map) stem="mul${N}_booth_map" gen="gen -N ${N} -b ${blif}; read ${GENLIB}; map; strash" ;;
    dch) stem="mul${N}_dch" gen="gen -N ${N} -m ${blif}; strash; dch -v" ;;
  esac
  berkeley-abc -c "${gen}; write ${stem}.aig" >/dev/null
  berkeley-abc -c "read ${stem}.aig; write ${stem}.bench" >/dev/null
  # Drop abc's "written by ABC on <timestamp>" header, the one non-reproducible line.
  tail -n +2 "${stem}.bench" >"${APP}/bench/${fam}/${stem}.bench"
}
export -f gen_one
export APP GENLIB

log_step bench "multipliers: $((${#WIDTHS[@]} * ${#FAMS[@]})) netlists"

for N in "${WIDTHS[@]}"; do
  for fam in "${FAMS[@]}"; do
    printf '%s %s\n' "${N}" "${fam}"
  done
done | xargs -P "${JOBS}" -L1 bash -c 'gen_one "$@"' _
