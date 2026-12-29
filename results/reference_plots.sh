#!/bin/bash

# Regenerates the paper's tables and figures from a folder of JSON Lines.
# Usage: reference_plots.sh [data_dir] [output_dir], relative to the repository

set -euo pipefail

cd "$(dirname "$0")/.."
DATA="${1:-results/raw}"
OUTPUT="${2:-results}"
mkdir -p "$OUTPUT/tables" "$OUTPUT/plots"

echo "Recomputing the tables..."
python3 -B results/tables.py --data "$DATA" --output "$OUTPUT/tables"

echo
echo "Redrawing the figures..."
python3 -B results/cost-grid.py --data "$DATA" --output "$OUTPUT/plots"
python3 -B results/mcts-scatter.py --data "$DATA" --output "$OUTPUT/plots"

echo
echo "Completed: 7 tables in $OUTPUT/tables/ and 2 figures in $OUTPUT/plots/."
