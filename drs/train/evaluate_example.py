#!/usr/bin/env python3
"""Runs the trained ERS (Learned) model on the Math benchmarks and scores it.

Usage: evaluate_example.py <output_dir>
"""

import argparse
import contextlib
import json
import os
import shutil
import subprocess
import sys
import time

import yaml

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..'))
sys.path.insert(0, os.path.join(REPO, 'results'))

from train_example import CONFIG, build, heading
from utils import load, score

BENCH = os.path.join(REPO, 'applications', 'math', 'bench', 'sources')
RUNNER = os.path.join(REPO, 'applications', 'math', 'runner')
RECORDED = os.path.join(REPO, 'results', 'raw', 'math')
LEARNED, ONLINE, BACKOFF = 'drs-5K', 'ceres-5K', 'backoff-5K'


def backoff_arm(name, limit):
    return {'name': name, 'kind': 'backoff', 'node_limit': limit}


def policy_arm(name, model, sock, threshold, limit):
    return {
        'name': name,
        'kind': 'ceres-policy',
        'node_limit': limit,
        'model_dir': model,
        'serve_sock': sock,
        'threshold': threshold,
        'base': backoff_arm('backoff-inner', limit),
    }


@contextlib.contextmanager
def model_server(model, sock, log):
    """Serves the model for the length of the block."""
    command = [sys.executable, '-m', 'drs_train.serve', '--checkpoint', model]
    command += ['--sock', sock]
    env = {**os.environ, 'PYTHONPATH': os.path.join(REPO, 'drs', 'train')}
    with open(log, 'w') as f:
        server = subprocess.Popen(command, env=env, stdout=f, stderr=subprocess.STDOUT)
    try:
        while True:
            with open(log) as f:
                if 'listening on' in f.read():
                    break
            if server.poll() is not None:
                sys.exit(f'ERROR: the model server exited {server.returncode}, see {log}')
            time.sleep(0.5)
        yield
    finally:
        server.terminate()
        server.wait()
        if os.path.exists(sock):
            os.remove(sock)


def run_math(expr, profile, rows_dir, log):
    command = [f'{RUNNER}/target/release/math-eval', expr]
    env = {**os.environ, 'EVAL_CONFIG': profile, 'LOG_ROOT': rows_dir}
    done = subprocess.run(
        command, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, check=False
    )
    with open(log, 'a') as f:
        f.write(done.stdout)
    if done.returncode != 0:
        sys.exit(f'ERROR: {expr} exited {done.returncode}, see {log}')
    return done.stdout


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output')
    output = os.path.abspath(parser.parse_args().output)
    model, rows_dir = os.path.join(output, 'model'), os.path.join(output, 'evaluation')
    fitted = os.path.join(model, 'threshold.json')
    if not os.path.exists(fitted):
        sys.exit(f'ERROR: {fitted} is missing, run fit_threshold.py first')
    with open(fitted) as f:
        threshold = json.load(f)['threshold']
    os.mkdir(rows_dir)
    with open(CONFIG) as f:
        config = yaml.safe_load(f)
    limit = config['node_limit']
    assert limit == 5000, 'the recorded rows are read at 5K'

    benches = sorted(os.listdir(BENCH))
    heading(f'Stage 6 of 6: evaluate on {len(benches)} benchmarks at 5K')
    build(RUNNER)

    sock = os.path.join(output, 'model.sock')
    profile = os.path.join(output, 'profile.yaml')
    with open(profile, 'w') as f:
        arm = policy_arm(LEARNED, model, sock, threshold, limit)
        yaml.safe_dump({'schedulers': [arm]}, f, sort_keys=False)

    log = os.path.join(output, 'evaluation.log')
    with model_server(model, sock, os.path.join(output, 'server.log')):
        for bench in benches:
            stdout = run_math(os.path.join(BENCH, bench), profile, rows_dir, log)
            print(*(line for line in stdout.splitlines() if line.startswith('[math]')))

    fresh = []
    for name in sorted(os.listdir(rows_dir)):
        if name.endswith('.failures.jsonl'):
            sys.exit(f'ERROR: a run failed, see {rows_dir}/{name}')
        with open(os.path.join(rows_dir, name)) as f:
            fresh += f.readlines()
    if len(fresh) != len(benches):
        sys.exit(f'ERROR: {len(fresh)} rows for {len(benches)} benchmarks')

    # The recorded rows of Backoff and ERS (Online)
    scored = os.path.join(output, 'math')
    os.mkdir(scored)
    for scheduler in ('backoff', 'online'):
        shutil.copy(os.path.join(RECORDED, f'{scheduler}.jsonl'), scored)
    with open(os.path.join(scored, 'learned.jsonl'), 'w') as f:
        f.writelines(fresh)

    egraphs = load(output, 'math', ['backoff', 'online', 'learned'])
    scores = {arm: score(egraphs, 'math', arm, BACKOFF) for arm in (ONLINE, LEARNED)}
    print(f'\nMath, {len(egraphs)} benchmarks at 5K, cost reduction over Backoff\n')
    print(f'{"":<16}{"Geomean":>9}{"W/T/L":>12}{"Capture":>10}')
    for name, arm in (('ERS (Online)', ONLINE), ('ERS (Learned)', LEARNED)):
        mean, wtl = scores[arm]
        capture = mean / scores[ONLINE][0] * 100
        print(f'{name:<16}{mean:>8.2f}%{"/".join(map(str, wtl)):>12}{capture:>9.1f}%')
