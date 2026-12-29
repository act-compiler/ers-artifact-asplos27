#!/bin/bash
# Reproduce applications/glenside/{domain,ruleset/glenside}/ from
# gussmith23/glenside@f8e341e src/, and bench/ from glenside-programs/ + data/
# under --include-bench.
# Args: $1 = upstream checkout root, $2 = repo root.
set -euo pipefail

UP="$1"
REPO="$2"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
source "${SCRIPT_DIR}/../log.sh"
APP="${REPO}/applications/glenside"

mkdir -p "${APP}/domain" "${APP}/ruleset/glenside"
bash "${SCRIPT_DIR}/glenside-split.sh" "${UP}" "${APP}"

if [ "${INCLUDE_BENCH:-0}" = 1 ]; then
  mkdir -p "${APP}/bench"

  # The three programs upstream feeds its own rewrite pipeline, at upstream's
  # own shapes. conv2d and mlp ship a sibling shapes JSON in the `<name>: [dims]`
  # form the demo subcommand reads (glenside-cli.rs:451-468).
  cp "${UP}/glenside-programs/matrix-matrix-multiplication/program.glenside" "${APP}/bench/matmul.glenside"
  cp "${UP}/data/conv2d/conv2d.glenside" "${APP}/bench/conv2d.glenside"
  cp "${UP}/data/conv2d/conv2d-shapes.json" "${APP}/bench/conv2d.shapes.json"
  cp "${UP}/data/asplos-demo/mlp.glenside" "${APP}/bench/mlp.glenside"
  cp "${UP}/data/asplos-demo/mlp-shapes.json" "${APP}/bench/mlp.shapes.json"

  cp "${UP}/glenside-programs/conv2d-nchw-oihw/program.glenside" "${APP}/bench/conv2d_nchw_oihw.glenside"

  n="$(find "${APP}/bench" -name '*.glenside' | wc -l)"
  log_step bench "programs: ${n} files"

  # The two glenside-programs/ entries ship .npy operands instead of a shapes
  # JSON, so their shapes are read off those operands' headers.
  python3 "${SCRIPT_DIR}/npy-shapes.py" \
    "${UP}/glenside-programs/matrix-matrix-multiplication" "${APP}/bench/matmul.shapes.json"
  python3 "${SCRIPT_DIR}/npy-shapes.py" \
    "${UP}/glenside-programs/conv2d-nchw-oihw" "${APP}/bench/conv2d_nchw_oihw.shapes.json"

fi
