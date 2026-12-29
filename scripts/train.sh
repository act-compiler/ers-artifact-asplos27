#!/bin/bash

set -e

EGRAPHS=200
EPOCHS=40
while [ $# -gt 0 ]; do
  case "$1" in
    --egraphs) EGRAPHS="$2" && shift 2 ;;
    --epochs) EPOCHS="$2" && shift 2 ;;
    *)
      echo "Usage: $0 [--egraphs N] [--epochs N]"
      exit 1
      ;;
  esac
done

# Every tenth e-graph is a validation one.
if ! [ "$EGRAPHS" -ge 10 ]; then
  echo "Error: --egraphs needs a number of at least 10"
  exit 1
fi

cd "$(dirname "$0")/../"
HOST_MOUNT="$(pwd)"

ARCH="$(uname -m)"
if [[ "$ARCH" == "x86_64" ]]; then
  ERS_IMAGE="devanshdvj/ers-asplos27-artifact:eval-amd64"
elif [[ "$ARCH" == "arm64" || "$ARCH" == "aarch64" ]]; then
  ERS_IMAGE="devanshdvj/ers-asplos27-artifact:eval-arm64"
else
  echo "Error: Unsupported architecture: $ARCH"
  exit 1
fi

"$HOST_MOUNT/scripts/setup.sh" --full

# CUDA_VISIBLE_DEVICES, if set, picks the GPU.
GPU_FLAG=""
if nvidia-smi >/dev/null 2>&1 && docker info 2>/dev/null | grep -q 'Runtimes:.*nvidia'; then
  GPU_FLAG="--gpus all -e CUDA_VISIBLE_DEVICES"
fi

RUN_DIR="results/train_run_$(date +%Y%m%d_%H%M%S)"
mkdir "$RUN_DIR"
exec > >(tee -a "$RUN_DIR/run.log") 2>&1

# The container writes as root; hand the tree back however this script exits.
restore_ownership() {
  docker run --rm -v "$HOST_MOUNT:/ers" "$ERS_IMAGE" \
    bash -c "chown -R $(id -u):$(id -g) /ers/*" >/dev/null 2>&1 ||
    echo "Warning: could not restore ownership of $HOST_MOUNT." >&2
}
trap restore_ownership EXIT

echo
echo "=== ERS Training Run Started at $(date) ==="
printf "%-10s%s\n" "Image:" "$ERS_IMAGE"
printf "%-10s%s\n" "Output:" "$RUN_DIR"
printf "%-10s%s\n" "Train:" "Math, $EGRAPHS synthetic e-graphs, $EPOCHS epochs"

RC=0
docker run --rm --init --name ers-train $GPU_FLAG \
  -v "$HOST_MOUNT:/ers" \
  -w /ers \
  -e PYTHONUNBUFFERED=1 \
  -e PYTHONDONTWRITEBYTECODE=1 \
  "$ERS_IMAGE" \
  bash -c "python drs/train/train_example.py $RUN_DIR --egraphs $EGRAPHS --epochs $EPOCHS && \
    python drs/train/evaluate_example.py $RUN_DIR" || RC=$?

echo
echo "=== ERS Training Run Ended with exit code $RC at $(date) ==="
echo
echo "Model: $RUN_DIR/model/"
echo "Log:   $RUN_DIR/run.log"
exit $RC
