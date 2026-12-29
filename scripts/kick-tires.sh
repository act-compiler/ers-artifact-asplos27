#!/bin/bash

set -e

docker stop ers-main >/dev/null 2>&1 || true

cd "$(dirname "$0")/../"
HOST_MOUNT="$(pwd)"

ARCH="$(uname -m)"
if [[ "$ARCH" == "x86_64" ]]; then
  ERS_IMAGE="devanshdvj/ers-asplos27-artifact:amd64"
elif [[ "$ARCH" == "arm64" || "$ARCH" == "aarch64" ]]; then
  ERS_IMAGE="devanshdvj/ers-asplos27-artifact:arm64"
else
  echo "Error: Unsupported architecture: $ARCH"
  exit 1
fi

"$HOST_MOUNT/scripts/setup.sh"

echo
echo "Regenerating the paper's tables and figures with image: $ERS_IMAGE"

# The container writes as root; hand its outputs back.
docker run --rm --name ers-main \
  -v "$HOST_MOUNT:/ers" \
  -w /ers \
  "$ERS_IMAGE" \
  bash -c "trap 'chown -R $(id -u):$(id -g) results' EXIT; bash results/reference_plots.sh"
