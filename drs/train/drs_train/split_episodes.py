"""Splits the recorded decisions into training and validation, by e-graph.

Every tenth e-graph goes to validation.
"""

import argparse
import json
from pathlib import Path

VAL_EVERY = 10


def is_val(episode: int) -> bool:
    return episode % VAL_EVERY == VAL_EVERY - 1


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--recording', required=True, help='jsonl file of recorded decisions')
    p.add_argument('--out', required=True, help='folder to create, with train.jsonl and val.jsonl')
    args = p.parse_args()

    out = Path(args.out)
    out.mkdir()
    episodes = {'train': set(), 'val': set()}
    decisions = {'train': set(), 'val': set()}
    with (
        open(args.recording) as recording,
        open(out / 'train.jsonl', 'w') as train,
        open(out / 'val.jsonl', 'w') as val,
    ):
        files = {'train': train, 'val': val}
        for line in recording:
            record = json.loads(line)
            episode = record['episode']
            side = 'val' if is_val(episode) else 'train'
            files[side].write(line)
            episodes[side].add(episode)
            decisions[side].add((episode, record['decision']))

    for side in ('train', 'val'):
        if not episodes[side]:
            raise SystemExit(f'split: no e-graph in {side}')
        print(f'{side}: {len(episodes[side])} e-graphs, {len(decisions[side])} decisions')
