"""Loading and scoring shared by the tables and the figures."""

import json
import math
import os
from collections import defaultdict
from fractions import Fraction

# costs are sums over a lattice of this step, so a smaller gap is rounding
COST_STEPS = {'diospyros': 1000, 'szalinski': 1_000_000}
HERBIE_LIMITS = ['2K', '4K', '8K', '16K', '32K', '48K', '64K', '80K', '96K']
EQMAP_LIMITS = ['1K', '2K', '4K', '8K', '16K', '32K', '48K', '64K', '80K', '96K']
WIDE_LIMITS = ['1K', '2K', '5K', '10K', '20K', '50K', '100K']
SHORT_LIMITS = ['500', '1K', '2K', '5K', '10K', '20K']


def is_epfl(label):
    return 'epfl' in label['bench']


# name -> data set, default node limit, node limits
APPS = {
    'Herbie': ('herbie-enumo', '8K', HERBIE_LIMITS),
    'EqMap': ('eqmap', '8K', EQMAP_LIMITS),
    'Szalinski': ('szalinski', '10K', WIDE_LIMITS),
    'RisingLight': ('risinglight', '10K', SHORT_LIMITS),
    'Math': ('math', '5K', SHORT_LIMITS[:-1]),
    'Diospyros': ('diospyros', '10K', WIDE_LIMITS),
    'BoolE': ('boole', '2K', SHORT_LIMITS),
    'Glenside': ('glenside', '2K', WIDE_LIMITS),
}

# applications with ERS (Learned) rows, in learned.jsonl
LEARNED = ['EqMap', 'Szalinski', 'RisingLight', 'Math', 'Diospyros']
# those with rows of the mini models, in learned-mini.jsonl
MINI = ['EqMap', 'Szalinski', 'RisingLight', 'Math', 'Diospyros']

# applications scored in units of their own, where higher is better
UNITS = {
    'BoolE': ('Full Adders Recovered', lambda cost: -cost),
    'Glenside': ('Programs Mapped', lambda cost: cost < 1e9),
}


def limit_value(limit):
    """Node limit as a number: '8K' is 8000."""
    return int(limit[:-1]) * 1000 if limit.endswith('K') else int(limit)


def load(data, name, schedulers, scope=None):
    """E-graphs of one data set, each a dict from scheduler to its result.
    Reads <data>/<name>/<scheduler>.jsonl for every scheduler, which must exist."""
    egraphs = defaultdict(dict)
    for scheduler in schedulers:
        with open(os.path.join(data, name, f'{scheduler}.jsonl')) as f:
            for row in map(json.loads, f):
                label = row['label']
                arm = label.pop('scheduler')
                if scope is None or scope(label):
                    egraphs[tuple(sorted(label.items()))][arm] = row['result']
    if not egraphs:
        raise SystemExit(f'{data}/{name}: no rows in scope')
    return list(egraphs.values())


def load_app(data, app):
    # EPFL is reported on its own, in eqmap-families
    scope = (lambda label: not is_epfl(label)) if app == 'EqMap' else None
    schedulers = ['backoff', 'online']
    schedulers += ['learned'] if app in LEARNED else []
    schedulers += ['learned-mini'] if app in MINI else []
    return load(data, APPS[app][0], schedulers, scope)


def score(egraphs, name, arm, ref):
    """Geomean cost reduction in percent and (wins, ties, losses) of arm against ref.
    The geomean takes the ratios of positive costs, and is None if there is none."""
    ratios, wins, ties, losses = [], 0, 0, 0
    for e in egraphs:
        if not (e[arm]['sound'] and e[ref]['sound']):
            continue
        a, r = e[arm]['cost'], e[ref]['cost']
        if a > 0 and r > 0:
            ratios.append(a / r)
        if name in COST_STEPS:
            a, r = (round(Fraction(c) * COST_STEPS[name]) for c in (a, r))
        wins += a < r
        ties += a == r
        losses += a > r
    gain = None
    if ratios:
        gain = (1 - math.exp(sum(map(math.log, ratios)) / len(ratios))) * 100
    return gain, (wins, ties, losses)


def total_wtl(egraphs, name, limits):
    """W/T/L of ERS (Online) against Backoff summed over the node limits."""
    per_limit = [score(egraphs, name, f'ceres-{n}', f'backoff-{n}')[1] for n in limits]
    return tuple(map(sum, zip(*per_limit)))


def curves(egraphs, app, default, limits):
    """Quality at every node limit, for Backoff and ERS (Online).
    Relative cost to Backoff at the default limit, or the application's own unit.
    Averages over the e-graphs every run extracts soundly."""
    arms = [f'{s}-{n}' for s in ('backoff', 'ceres') for n in limits]
    kept = [e for e in egraphs if all(e[a]['sound'] for a in arms)]

    def value(arm):
        if app in UNITS:
            unit = UNITS[app][1]
            total = sum(unit(e[arm]['cost']) for e in kept)
            return total if app == 'Glenside' else total / len(kept)
        logs = [math.log(e[arm]['cost'] / e[f'backoff-{default}']['cost']) for e in kept]
        return math.exp(sum(logs) / len(logs))

    return [value(f'backoff-{n}') for n in limits], [value(f'ceres-{n}') for n in limits]


def node_limit_reduction(app, limits, backoff, online):
    """Limit where Backoff first reaches its best, and where ERS (Online) reaches the same.
    The second is None if ERS (Online) never does."""
    sign = -1 if app in UNITS else 1
    best = min(sign * v for v in backoff)
    slack = abs(best) * 1e-9
    at_backoff = next(n for n, v in zip(limits, backoff) if sign * v <= best + slack)
    at_online = next((n for n, v in zip(limits, online) if sign * v <= best + slack), None)
    return at_backoff, at_online
