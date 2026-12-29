#!/bin/bash
# Reproduce applications/herbie/ from herbie-fp/herbie@<sha>.
# Args: $1 = upstream checkout, $2 = repo root.
set -euo pipefail

UP="$1"
REPO="$2"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
source "${SCRIPT_DIR}/../log.sh"
APP="${REPO}/applications/herbie"

mkdir -p "${APP}/runner/egg-herbie/src" "${APP}/runner/src" \
  "${APP}/bench" "${APP}/domain" "${APP}/ruleset/main"

if [ "${INCLUDE_BENCH:-0}" = 1 ]; then
  cp -rT "${UP}/bench" "${APP}/bench"
fi
cp -rT "${UP}/src" "${APP}/runner/src"
cp "${UP}/Makefile" "${APP}/runner/Makefile"
cp -rT "${UP}/egg-herbie" "${APP}/runner/egg-herbie"

# Upstream's Cargo.toml has no trailing newline; add one to match this repo's convention.
cargo_toml="${APP}/runner/egg-herbie/Cargo.toml"
if [ -n "$(tail -c1 "${cargo_toml}")" ]; then
  printf '\n' >>"${cargo_toml}"
fi

# The cdylib needs the schedulers crate + serde (derive) to bridge into
# schedulers::Domain; upstream's own Cargo.toml has neither dependency.
sed -i '/^egg = "0.9.3"$/a schedulers = { path = "../../../../schedulers" }\nserde = { version = "1", features = ["derive"] }' \
  "${cargo_toml}"

# Split multi-expression FPCores into one-expression-per-file folders so
# each Herbie invocation maps to exactly one bench input.
if [ "${INCLUDE_BENCH:-0}" = 1 ]; then
  python "${SCRIPT_DIR}/split-bench.py" "${APP}/bench"
  n="$(find "${APP}/bench" -name '*.fpcore' | wc -l)"
  log_step bench "fpcore: ${n} benches"
fi

# rules.rkt belongs under the per-ruleset folder, not the runner tree.
rm -f "${APP}/runner/src/syntax/rules.rkt"
cp "${UP}/src/syntax/rules.rkt" "${APP}/ruleset/main/rules.rkt"

# Slice math.rs into domain/{language,analysis,cost,utils}.rs; cdylib's
# lib.rs imports the split via #[path], so the monolith goes.
bash "${SCRIPT_DIR}/domain-split.sh" \
  "${APP}/runner/egg-herbie/src/math.rs" \
  "${APP}/domain"
rm -f "${APP}/runner/egg-herbie/src/math.rs"
