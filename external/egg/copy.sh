#!/bin/bash
# Reproduce applications/math/{domain,ruleset/math}/ from egg-tutorial tests/math.rs.
# Args: $1 = upstream checkout, $2 = repo root.
set -euo pipefail

UP="$1"
REPO="$2"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
APP="${REPO}/applications/math"

mkdir -p "${APP}/domain" "${APP}/ruleset/math"
bash "${SCRIPT_DIR}/math-split.sh" "${UP}/tests/math.rs" "${APP}"
