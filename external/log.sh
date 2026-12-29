#!/bin/bash
# Console vocabulary shared by setup.sh, regen-patches.sh and every copy.sh:
# one line per unit of work, printed before it runs.
# Tags: clone copy bench format patch wrote note done skip.

# Top-level line; the six-wide tag aligns every message.
log() { printf '[%-6s] %s\n' "$1" "$2"; }

# A step nested under the upstream being copied.
log_step() { printf '[%-6s]   %s\n' "$1" "$2"; }

# Run a command, replaying its output on stderr only if it fails.
quiet() {
  local out status=0
  out="$(mktemp)"
  "$@" >"${out}" 2>&1 || status=$?
  [ "${status}" -eq 0 ] || cat "${out}" >&2
  rm -f "${out}"
  return "${status}"
}

# Wall time since the SECONDS snapshot in $1, as 3s or 4m12s.
elapsed() {
  local s=$((SECONDS - $1))
  if [ "${s}" -ge 60 ]; then
    printf '%dm%02ds' "$((s / 60))" "$((s % 60))"
  else
    printf '%ds' "${s}"
  fi
}

# Fan-out width for the per-item loops; setup.sh exports it to every copy.sh.
JOBS="${JOBS:-$(nproc)}"
