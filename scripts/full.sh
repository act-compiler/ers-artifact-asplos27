#!/bin/bash

set -e

KIND="full"
TARGETS=""
for arg in "$@"; do
  case "$arg" in
    --lite) KIND="lite" TARGETS="math" ;; # used by lite.sh
    --run-szalinski) TARGETS="$TARGETS szalinski" ;;
    --run-eqmap) TARGETS="$TARGETS eqmap" ;;
    --run-herbie) TARGETS="$TARGETS herbie-enumo" ;;
    --run-herbie-rulesets) TARGETS="$TARGETS herbie-main herbie-ruler" ;;
    *)
      echo "Usage: $0 [--run-szalinski] [--run-eqmap] [--run-herbie] [--run-herbie-rulesets]"
      exit 1
      ;;
  esac
done
# Without an option, the shorter applications.
TARGETS="${TARGETS:-math boole glenside risinglight diospyros}"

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

if [[ "$ARCH" != "x86_64" && "$TARGETS" == *herbie* ]]; then
  echo "Error: --run-herbie and --run-herbie-rulesets run on amd64, not on $ARCH."
  exit 1
fi

# A second run would share the build folders of the first.
if docker container inspect ers-eval >/dev/null 2>&1; then
  echo "Error: another run is in progress. Wait for it, or stop it with: docker stop ers-eval"
  exit 1
fi

"$HOST_MOUNT/scripts/setup.sh" --full

# CUDA_VISIBLE_DEVICES, if set, picks the GPU.
GPU_FLAG=""
DEVICE="CPU"
if nvidia-smi >/dev/null 2>&1 && docker info 2>/dev/null | grep -q 'Runtimes:.*nvidia'; then
  GPU_FLAG="--gpus all -e CUDA_VISIBLE_DEVICES"
  DEVICE="GPU"
fi

RUN_DIR="results/${KIND}_run_$(date +%Y%m%d_%H%M%S)"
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
echo "=== ERS $KIND run Started at $(date) ==="
printf "%-10s%s\n" "Image:" "$ERS_IMAGE"
printf "%-10s%s\n" "Output:" "$RUN_DIR"
printf "%-10s%s\n" "Rerun:" "$TARGETS"
printf "%-10s%s\n" "Device:" "$DEVICE for ERS (Learned), CPU for the rest"

RC=0
docker run --rm --init --name ers-eval $GPU_FLAG \
  -v "$HOST_MOUNT:/ers" \
  -w /ers \
  -e PYTHONUNBUFFERED=1 \
  "$ERS_IMAGE" \
  python -B evaluation/rerun.py "$RUN_DIR" $TARGETS || RC=$?

echo
echo "=== ERS $KIND run Ended with exit code $RC at $(date) ==="
echo
echo "Figures and tables: $RUN_DIR/plots/, $RUN_DIR/tables/"
echo "Every row compared: $RUN_DIR/comparison.csv"
echo "Log:                $RUN_DIR/run.log"
printf "Total:              %dh %02dm %02ds\n" $((SECONDS / 3600)) $((SECONDS % 3600 / 60)) $((SECONDS % 60))
exit $RC
