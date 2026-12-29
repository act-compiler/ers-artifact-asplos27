#!/bin/bash
# Regenerate external/<u>/patches/ from `git diff` between the upstream-
# derived state (after copy.sh) and HEAD. Run setup.sh afterwards.
# Patches only ever cover hand-edited upstream source, so bench roots stay out.
# --only-repos=r1,r2 restricts the regeneration to those upstreams.
set -euo pipefail

EXT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "${EXT_DIR}/.." && pwd)"
cd "${REPO_ROOT}"

source "${EXT_DIR}/common.sh"
CACHE="${REPO_ROOT}/.cache/external"
START="${SECONDS}"

parse_upstreams_yaml "${EXT_DIR}/upstreams.yaml"
parse_common_args nobench "$@"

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

format_wipe_roots

for u in "${UPSTREAM_ORDER[@]}"; do
  rm -f "${EXT_DIR}/${u}/patches/"*.patch
  mkdir -p "${EXT_DIR}/${u}/patches"
done

declare -A WROTE
while IFS= read -r f; do
  [ -z "${f}" ] && continue
  if ! u=$(owner_for "${f}"); then
    continue
  fi
  # Dirty files of unselected upstreams are not ours to patch.
  is_selected "${u}" || continue
  slug=$(echo "${f}" | sed -e 's|applications/||' -e 's|schedulers/||' -e 's|/|__|g')
  out="${EXT_DIR}/${u}/patches/${slug}.patch"
  git diff -R HEAD -- "${f}" >"${out}"
  if [ ! -s "${out}" ]; then
    rm -f "${out}"
    continue
  fi
  WROTE[${u}]=1
  log wrote "${out#${REPO_ROOT}/}"
done < <(git diff --name-only HEAD --)

for u in "${UPSTREAM_ORDER[@]}"; do
  [ -z "${WROTE[${u}]:-}" ] && rmdir "${EXT_DIR}/${u}/patches" 2>/dev/null || true
done

# Restore/clean only regenerated roots; other areas may have in-progress work.
if [ "${#WIPE_ROOTS[@]}" -gt 0 ]; then
  quiet git checkout HEAD -- "${WIPE_ROOTS[@]}"
  git clean -fd "${WIPE_ROOTS[@]}" >/dev/null 2>&1 || true
fi

rm -rf "${CACHE}"
rmdir "${REPO_ROOT}/.cache" 2>/dev/null || true

echo
log done "patches regenerated in $(elapsed "${START}"); run external/setup.sh to verify zero diff."
