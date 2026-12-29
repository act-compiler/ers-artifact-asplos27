"""Recompute the paper's tables from the JSON results, as text and as CSV."""

import argparse
import csv
import os

from utils import (
    APPS,
    HERBIE_LIMITS,
    MINI,
    UNITS,
    curves,
    is_epfl,
    limit_value,
    load,
    load_app,
    node_limit_reduction,
    score,
    total_wtl,
)


def percent(x):
    return f'{x:.2f}%'


def wtl(x):
    return '/'.join(map(str, x))


def emit(out, name, title, header, rows):
    """Print one table and write it to <name>.csv."""
    with open(os.path.join(out, f'{name}.csv'), 'w', newline='') as f:
        csv.writer(f, lineterminator='\n').writerows([header, *rows])
    widths = [max(len(str(r[i])) for r in [header, *rows]) for i in range(len(header))]
    print(f'\n{title}')
    for row in [header, ['-' * w for w in widths], *rows]:
        cells = [
            str(c).ljust(w) if i == 0 else str(c).rjust(w)
            for i, (c, w) in enumerate(zip(row, widths))
        ]
        print('  ' + '  '.join(cells))


def learned_cells(egraphs, app, limit):
    """Geomean, W/T/L and capture of ERS (Learned), '--' where the limit has no rows."""
    if not any(f'drs-{limit}' in e for e in egraphs):
        return ['--'] * 3
    name = APPS[app][0]
    gain, _ = score(egraphs, name, f'ceres-{limit}', f'backoff-{limit}')
    learned, counts = score(egraphs, name, f'drs-{limit}', f'backoff-{limit}')
    if app in UNITS:
        return ['--', wtl(counts), '--']
    return [percent(learned), wtl(counts), f'{learned / gain * 100:.1f}%']


def quality(data):
    rows = []
    for app, (name, default, _) in APPS.items():
        egraphs = load_app(data, app)
        gain, counts = score(egraphs, name, f'ceres-{default}', f'backoff-{default}')
        row = [app, default, '--' if app in UNITS else percent(gain), wtl(counts)]
        rows.append(row + learned_cells(egraphs, app, default))
    return rows


def mini_models(data):
    rows = []
    for app in MINI:
        name, default, _ = APPS[app]
        egraphs = load_app(data, app)
        gain, _ = score(egraphs, name, f'ceres-{default}', f'backoff-{default}')
        mini, counts = score(egraphs, name, f'drs-mini-{default}', f'backoff-{default}')
        rows.append([app, percent(mini), wtl(counts), f'{mini / gain * 100:.1f}%'])
    return rows


def node_limits(data):
    rows = []
    for app, (name, default, limits) in APPS.items():
        egraphs = load_app(data, app)
        at_backoff, at_online = node_limit_reduction(
            app, limits, *curves(egraphs, app, default, limits)
        )
        factor = '--'
        if at_online:
            factor = f'{limit_value(at_backoff) / limit_value(at_online):g}x'
        span = f'{limits[0]}--{limits[-1]}'
        rows.append([app, span, wtl(total_wtl(egraphs, name, limits)), factor])
    return rows


def eqmap_families(data):
    rows = []
    families = {
        'All except EPFL': lambda b: not is_epfl(b),
        'EPFL': is_epfl,
    }
    for family, scope in families.items():
        egraphs = load(data, 'eqmap', ['backoff', 'online', 'learned'], scope)
        gain, counts = score(egraphs, 'eqmap', 'ceres-8K', 'backoff-8K')
        row = [family, len(egraphs), percent(gain), wtl(counts)]
        rows.append(row + learned_cells(egraphs, 'EqMap', '8K'))
    return rows


def rulesets(data):
    rows = []
    for ruleset, name in (('Expert', 'main'), ('Ruler', 'ruler'), ('Enumo', 'enumo')):
        egraphs = load(data, f'herbie-{name}', ['backoff', 'online'])
        gain, counts = score(egraphs, 'herbie', 'ceres-8K', 'backoff-8K')
        total = total_wtl(egraphs, 'herbie', HERBIE_LIMITS)
        rows.append([ruleset, percent(gain), wtl(counts), wtl(total)])
    return rows


def diospyros_costs(data):
    limits = ['10K', '100K']
    egraphs = load_app(data, 'Diospyros')
    backoff, online = curves(egraphs, 'Diospyros', '10K', limits)
    rows = []
    for n, b, o in zip(limits, backoff, online):
        # cost is against Backoff at 10K, capture at the same limit
        cost, capture = '--', learned_cells(egraphs, 'Diospyros', n)[2]
        if capture != '--':
            learned, _ = score(egraphs, 'diospyros', f'drs-{n}', 'backoff-10K')
            cost = f'{1 - learned / 100:.3f}'
        rows.append([n, f'{b:.3f}', f'{o:.3f}', cost, capture])
    return rows


def math_schedulers(data):
    egraphs = load(data, 'math', ['backoff', 'online', 'mcts-geb', 'random'])
    arms = {
        'ERS (Online)': 'ceres-5K',
        'MCTS-GEB': 'mcts-geb-5K',
        'Random (400 samples)': 'random-matching-400-5K',
        'Random (100 samples)': 'random-matching-100-5K',
    }
    rows = []
    for label, arm in arms.items():
        gain, counts = score(egraphs, 'math', arm, 'backoff-5K')
        larger = sum(e[arm]['nodes'] > e['backoff-5K']['nodes'] for e in egraphs)
        rows.append([label, percent(gain), wtl(counts), larger])
    return rows


# table -> function, title, columns
TABLES = {
    'quality': (
        quality,
        'Cost reduction over Backoff at the default node limit, ERS (Online) and ERS (Learned)',
        'Application,Node Limit,Geomean,W/T/L,Learned Geomean,Learned W/T/L,Capture',
    ),
    'mini-models': (
        mini_models,
        'Mini ERS (Learned) models, over Backoff at the default node limit',
        'Application,Geomean,W/T/L,Capture',
    ),
    'node-limits': (
        node_limits,
        'Node-limit reduction of ERS (Online) at similar quality',
        'Application,Node Limits,W/T/L,Reduction',
    ),
    'eqmap-families': (
        eqmap_families,
        'EqMap at 8K over Backoff by benchmark family, ERS (Online) and ERS (Learned)',
        'Benchmark Family,Benchmarks,Geomean,W/T/L,Learned Geomean,Learned W/T/L,Capture',
    ),
    'math-schedulers': (
        math_schedulers,
        'Math at 5K, each scheduler over Backoff',
        'Scheduler,Geomean,W/T/L,Larger E-Graph',
    ),
    'herbie-rulesets': (
        rulesets,
        'Herbie by ruleset, ERS (Online) over Backoff',
        'Ruleset,Geomean at 8K,W/T/L at 8K,W/T/L at 2K--96K',
    ),
    'diospyros-costs': (
        diospyros_costs,
        'Diospyros cost relative to Backoff at 10K',
        'Node Limit,Backoff,ERS (Online),ERS (Learned),Capture',
    ),
}


if __name__ == '__main__':
    here = os.path.dirname(os.path.abspath(__file__))
    parser = argparse.ArgumentParser()
    parser.add_argument('--data', default=os.path.join(here, 'raw'))
    parser.add_argument('--output', default=os.path.join(here, 'tables'))
    args = parser.parse_args()
    os.makedirs(args.output, exist_ok=True)
    for name, (rows, title, columns) in TABLES.items():
        emit(args.output, name, title, columns.split(','), rows(args.data))
