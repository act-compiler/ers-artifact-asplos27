#!/bin/bash
# Reproduce upstream-derived files from the manifest in upstreams.yaml.
# Runs in the amd64 evaluation image, on a git clone; README.md has the command.
# --include-bench also regenerates the bench roots (off by default).
# --only-repos=r1,r2 restricts wipe/clone/copy/patch/assert to those upstreams.
set -euo pipefail

EXT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "${EXT_DIR}/.." && pwd)"
cd "${REPO_ROOT}"

source "${EXT_DIR}/common.sh"
CACHE="${REPO_ROOT}/.cache/external"
START="${SECONDS}"

parse_upstreams_yaml "${EXT_DIR}/upstreams.yaml"
parse_common_args bench "$@"

require_wipe_roots_clean
wipe_upstream_paths
fetch_upstreams

for u in "${UPSTREAM_ORDER[@]}"; do
  copy="${EXT_DIR}/${u}/copy.sh"
  if [ -x "${copy}" ]; then
    log copy "${u}"
    "${copy}" "${UPSTREAM_DIR[${u}]}" "${REPO_ROOT}"
  fi
done

rm -rf "${CACHE}"
rmdir "${REPO_ROOT}/.cache" 2>/dev/null || true

format_wipe_roots

# Apply patches after format: regen-patches.sh diffs post-format, so patch context is formatted.
for u in "${UPSTREAM_ORDER[@]}"; do
  patches_dir="${EXT_DIR}/${u}/patches"
  if [ -d "${patches_dir}" ]; then
    for patch in "${patches_dir}"/*.patch; do
      [ -e "${patch}" ] || continue
      log patch "${patch#${REPO_ROOT}/}"
      git apply --whitespace=nowarn "${patch}"
    done
  fi
done

# Only the selected roots are regenerated, so only they are asserted (the default
# selection spans every upstream, i.e. the flagless run asserts all of them).
if [ "${#WIPE_ROOTS[@]}" -eq 0 ]; then
  echo
  log note "--only-repos selection owns no wipe roots; zero-diff assert skipped."
elif ! git diff --quiet -- "${WIPE_ROOTS[@]}"; then
  echo
  echo "external/setup.sh: reproduction left a non-empty diff:" >&2
  git diff --stat -- "${WIPE_ROOTS[@]}" >&2
  exit 1
else
  echo
  log done "working tree matches HEAD in $(elapsed "${START}")."
fi
