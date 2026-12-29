"""Decodes the recorded decisions once, so that every epoch reads tensors.

Writes one file per decision, and a manifest.json that names those of each side.
"""

import argparse
import json
import multiprocessing
from pathlib import Path

import torch

from drs_train.decisions import DecisionLines, index_recording, load_decision

WORKERS = 16


def materialize_one(task: tuple[DecisionLines, Path]) -> bool:
    lines, path = task
    decision = load_decision(lines)
    if decision is not None:
        torch.save(decision, path)
    return decision is not None


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--data', required=True, help='folder of drs_train.split_episodes')
    p.add_argument('--out', required=True, help='folder to create')
    args = p.parse_args()

    out = Path(args.out)
    out.mkdir()
    manifest = {}
    with multiprocessing.Pool(WORKERS) as pool:
        for side in ('train', 'val'):
            decisions = index_recording(Path(args.data, f'{side}.jsonl'))
            names = [f'{side}-{i}.pt' for i in range(len(decisions))]
            written = pool.map(
                materialize_one, [(d, out / name) for d, name in zip(decisions, names)]
            )
            manifest[side] = [name for name, ok in zip(names, written) if ok]
            print(f'{side}: {len(manifest[side])} decisions of {len(decisions)}')
    with open(out / 'manifest.json', 'w') as f:
        json.dump(manifest, f)
