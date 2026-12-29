#!/bin/bash

# Reruns Math only, into results/lite_run_<timestamp>/.
exec "$(dirname "$0")/full.sh" --lite
