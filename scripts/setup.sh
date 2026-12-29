#!/bin/bash

set -e

ARCH=$(uname -m)

if [ "$ARCH" = "x86_64" ]; then
  ERS_IMAGE="devanshdvj/ers-asplos27-artifact:amd64"
  ERS_FULL_IMAGE="devanshdvj/ers-asplos27-artifact:eval-amd64"
elif [ "$ARCH" = "arm64" ] || [ "$ARCH" = "aarch64" ]; then
  ERS_IMAGE="devanshdvj/ers-asplos27-artifact:arm64"
  ERS_FULL_IMAGE="devanshdvj/ers-asplos27-artifact:eval-arm64"
else
  echo "Error: Unsupported architecture: $ARCH"
  exit 1
fi

cd "$(dirname "$0")/../"
REPO_DIR="$(pwd)"

prune() {
  echo
  echo "Cleaning up dangling Docker images..."
  docker image prune -f --filter label=artifact=ers
}

FULL=""
BUILD=""
for arg in "$@"; do
  case "$arg" in
    --full) FULL="1" ;;
    --build) BUILD="1" ;;
    *)
      echo "Usage: $0 [--full] [--build]"
      exit 1
      ;;
  esac
done

ERS_FOLDER="artifact-ers"
if [[ -n "$FULL" ]]; then
  ERS_IMAGE="$ERS_FULL_IMAGE"
  ERS_FOLDER="artifact-eval"
fi

if [[ -n "$BUILD" ]]; then
  echo "Building $ERS_IMAGE locally."
  echo

  "$REPO_DIR/$ERS_FOLDER/build.sh"

  prune
  exit 0
fi

if docker image inspect "$ERS_IMAGE" >/dev/null 2>&1; then
  echo "$ERS_IMAGE is already present."
  exit 0
fi

echo "Pulling $ERS_IMAGE from Docker Hub."
docker pull "$ERS_IMAGE" || {
  echo "Error: Failed to pull $ERS_IMAGE from Docker Hub."
  echo "You can build the image locally using: ./scripts/setup.sh${FULL:+ --full} --build"
  exit 1
}

prune
