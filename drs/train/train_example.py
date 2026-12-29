#!/usr/bin/env python3
"""Trains ERS (Learned) on synthetic e-graphs, from scratch.

Usage: train_example.py <output_dir> --egraphs N --epochs N
Writes the model to <output_dir>/model.
"""

import argparse
import json
import os
import subprocess
import sys

import torch
import yaml

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..'))
SCHEMA = os.path.join(REPO, 'drs', 'models', 'math', 'schema.json')
DATAGEN = os.path.join(REPO, 'drs', 'datagen')
CONFIG = os.path.join(REPO, 'drs', 'configs', 'math.yaml')


def heading(text):
    print(f'\n########## {text} ##########\n', flush=True)


def run(command, **env):
    environment = {**os.environ, 'PYTHONPATH': os.path.join(REPO, 'drs', 'train'), **env}
    code = subprocess.run([str(c) for c in command], env=environment, check=False).returncode
    if code != 0:
        sys.exit(f'ERROR: {command[0]} exited {code}')


def build(crate):
    """Builds a crate; its output is shown on a failure."""
    command = ['cargo', 'build', '--release', '--locked', '--quiet']
    command += ['--manifest-path', os.path.join(crate, 'Cargo.toml')]
    done = subprocess.run(
        command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, check=False
    )
    if done.returncode != 0:
        sys.exit(f'{done.stdout}\nERROR: cargo build exited {done.returncode}')


def train_module(name, *args):
    run([sys.executable, '-m', f'drs_train.{name}', *args])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output')
    parser.add_argument('--egraphs', type=int, required=True)
    parser.add_argument('--epochs', type=int, required=True)
    args = parser.parse_args()
    output = os.path.abspath(args.output)
    with open(CONFIG) as f:
        config = yaml.safe_load(f)
    train = config['train']
    device = 'cuda' if torch.cuda.is_available() else 'cpu'
    print(f'Device:   {torch.cuda.get_device_name() if device == "cuda" else "CPU"}')

    heading(f'Stage 1 of 6: synthesize {args.egraphs} e-graphs, record ERS (Online) on them')
    build(DATAGEN)
    settings = {key: config[key] for key in ('seed', 'node_limit', 'synthesis', 'recording')}
    with open(os.path.join(output, 'settings.json'), 'w') as f:
        json.dump({'egraphs': args.egraphs, **settings}, f, indent=2)
    recording = os.path.join(output, 'recording')
    run(
        [f'{DATAGEN}/target/release/drs-datagen', f'{output}/settings.json'],
        DRS_RECORD_DIR=recording,
        DRS_RECORD_NAME='math',
        DRS_RECORD_SCHEMA=SCHEMA,
    )

    heading('Stage 2 of 6: split by e-graph')
    train_module(
        'split_episodes', '--recording', f'{recording}/math.jsonl', '--out', f'{output}/split'
    )

    heading('Stage 3 of 6: materialize')
    train_module('materialize', '--data', f'{output}/split', '--out', f'{output}/materialized')

    heading(f'Stage 4 of 6: train for {args.epochs} epochs')
    train_module(
        'train_policy',
        *('--materialized', f'{output}/materialized', '--schema', SCHEMA),
        *('--out', f'{output}/model', '--epochs', args.epochs),
        *('--batch-size', train['batch_size'], '--max-candidates', train['max_candidates']),
        *('--lr', train['lr'], '--seed', config['seed']),
        *('--device', device),
    )

    heading('Stage 5 of 6: fit the decision threshold on the validation e-graphs')
    run([sys.executable, os.path.join(REPO, 'drs', 'train', 'fit_threshold.py'), output])
