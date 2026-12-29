#!/usr/bin/env python3
"""Fits the decision threshold of a trained model on its validation e-graphs.

The best threshold has the highest geomean cost reduction over Backoff.
Usage: fit_threshold.py <output_dir>
Writes <output_dir>/model/threshold.json.
"""

import argparse
import json
import math
import operator
import os
from collections import defaultdict
from fractions import Fraction

import yaml
from evaluate_example import BACKOFF, RUNNER, backoff_arm, model_server, policy_arm, run_math
from train_example import CONFIG, SCHEMA, build
from utils import load, score

GRID = [i / 20 for i in range(1, 20)]
FOLDS = {'+': operator.add, '-': operator.sub, '*': operator.mul, '/': operator.truediv}


def constant(feats):
    """`feats` starts with arity, sign, log magnitude, and an integer flag."""
    _arity, sign, log_abs, is_int = feats[:4]
    value = sign * math.expm1(log_abs)
    return round(value) if is_int else float(Fraction(value).limit_denominator(1000))


def folding(orphan, constants):
    """A constant that folds from the orphan and another one: (folded, op, left, right)."""
    for folded in constants.keys() - {orphan}:
        for other in constants:
            for left, right in ((orphan, other), (other, orphan)):
                for op, apply in FOLDS.items():
                    if op == '/' and constants[right] == 0:
                        continue
                    if apply(constants[left], constants[right]) == constants[folded]:
                        return folded, op, left, right
    raise ValueError(f'no constant folds from {constants[orphan]}')


def expression(tensors, ops):
    """The term of a synthesized e-graph, whose classes hold one e-node each."""
    enode_of = dict(tensors['member_edges'])
    children = defaultdict(dict)
    for enode, child, position in tensors['child_edges']:
        children[enode][position] = child
    op_of = {c: ops[tensors['enode_ops'][e]] for c, e in enode_of.items()}
    constants = {
        c: constant(tensors['enode_feats'][e]) for c, e in enode_of.items() if op_of[c] == '<CONST>'
    }
    folds, reached = {}, set()

    def term(c):
        reached.add(c)
        if c in folds:
            op, left, right = folds[c]
            return f'({op} {constants[left]} {constants[right]})'
        if c in constants:
            return str(constants[c])
        if op_of[c] == '<UNK>':
            return 'a'
        kids = children[enode_of[c]]
        return f'({op_of[c]} {" ".join(term(kids[p]) for p in sorted(kids))})'

    root = next(c for c, feats in enumerate(tensors['class_feats']) if feats[0])
    text = term(root)
    # Constant folding leaves at most one class that the root does not reach
    orphans = enode_of.keys() - reached
    if orphans:
        (orphan,) = orphans
        folded, *fold = folding(orphan, constants)
        folds[folded] = fold
        text = term(root)
    return text


def write_expressions(recording, folder):
    """Writes <episode>.expr for every recorded e-graph."""
    with open(SCHEMA) as f:
        schema = json.load(f)
    ops = schema['reserved'] + schema['ops']
    with open(recording) as f:
        for line in f:
            record = json.loads(line)
            if record.get('pre_state') and record['decision'] == 0:
                with open(os.path.join(folder, f'{record["episode"]}.expr'), 'w') as out:
                    out.write(expression(record['tensors'], ops) + '\n')


def score_grid(output):
    """Runs Backoff and every threshold on the validation e-graphs: threshold -> geomean."""
    folder = os.path.join(output, 'fit')
    sources, rows_dir = os.path.join(folder, 'sources'), os.path.join(folder, 'rows')
    os.makedirs(sources)
    os.mkdir(rows_dir)
    write_expressions(os.path.join(output, 'split', 'val.jsonl'), sources)
    build(RUNNER)

    with open(CONFIG) as f:
        limit = yaml.safe_load(f)['node_limit']
    model, sock = os.path.join(output, 'model'), os.path.join(folder, 'model.sock')
    names = {threshold: f'drs-{threshold:.2f}' for threshold in GRID}
    arms = [backoff_arm(BACKOFF, limit)]
    arms += [policy_arm(name, model, sock, t, limit) for t, name in names.items()]
    profile = os.path.join(folder, 'profile.yaml')
    with open(profile, 'w') as f:
        yaml.safe_dump({'schedulers': arms}, f, sort_keys=False)

    with model_server(model, sock, os.path.join(folder, 'server.log')):
        for source in sorted(os.listdir(sources)):
            run_math(os.path.join(sources, source), profile, rows_dir, f'{folder}/runner.log')

    os.mkdir(os.path.join(folder, 'math'))
    with open(os.path.join(folder, 'math', 'grid.jsonl'), 'w') as out:
        for name in sorted(os.listdir(rows_dir)):
            if not name.endswith('.failures.jsonl'):
                with open(os.path.join(rows_dir, name)) as f:
                    out.write(f.read())
    egraphs = load(folder, 'math', ['grid'])
    scored = [e for e in egraphs if len(e) == len(arms)]
    print(f'{len(scored)} validation e-graphs of {len(os.listdir(sources))}')
    if not scored:
        raise SystemExit(f'ERROR: every e-graph has a failed run, see {folder}/runner.log')
    return {threshold: score(scored, 'math', name, BACKOFF)[0] for threshold, name in names.items()}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output')
    output = os.path.abspath(parser.parse_args().output)

    scores = score_grid(output)
    # A tie takes the threshold nearest 0.5
    best = max(scores, key=lambda t: (scores[t], -round(abs(t - 0.5), 2)))
    print(f'\n{"Threshold":<12}{"Geomean":>9}')
    for threshold, gain in scores.items():
        print(f'{threshold:<12.2f}{gain:>8.2f}%{"  picked" if threshold == best else ""}')
    with open(os.path.join(output, 'model', 'threshold.json'), 'w') as f:
        json.dump({'threshold': best, 'scores': scores}, f, indent=2)
