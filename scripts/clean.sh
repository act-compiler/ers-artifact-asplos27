#!/bin/bash

set -e

cd "$(dirname "$0")/../"

# A live run writes to the folders removed below.
LIVE="$(docker ps --format '{{.Names}}' | grep -E '^ers-(eval|train)$' || true)"
if [ -n "$LIVE" ]; then
  echo "Error: a run is in progress. Wait for it, or stop it with: docker stop" $LIVE
  exit 1
fi

# Also runs as root inside the image below.
clean_tree() {
  local rc=0

  # Tables, figures and run folders, never the data in results/raw.
  rm -rf results/plots/ results/tables/ results/*_run_*/ || rc=1

  # Cargo and Racket build output.
  rm -rf applications/*/runner/target/ applications/herbie/runner/egg-herbie/target/ || rc=1
  rm -rf drs/datagen/target/ applications/herbie/runner/src/syntax/rules.rkt || rc=1
  find applications/herbie/runner -type d -name compiled -prune -exec rm -rf {} + || rc=1

  # Python caches.
  find . -type d -name __pycache__ -prune -exec rm -rf {} + || rc=1

  return $rc
}

echo "Cleaning generated files..."

# A run killed before its chown leaves root-owned files behind.
if ! clean_tree 2>/dev/null; then
  IMAGE="$(docker images -q devanshdvj/ers-asplos27-artifact | head -1)"
  if [ -z "$IMAGE" ]; then
    echo "Error: some files are owned by root. Remove them with sudo, or run ./scripts/setup.sh first."
    exit 1
  fi
  echo "Removing files a killed run left owned by root..."
  docker run --rm -v "$(pwd):/ers" -w /ers "$IMAGE" bash -c "$(declare -f clean_tree); clean_tree"
fi

echo "Done."
