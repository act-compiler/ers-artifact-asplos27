"""Math at a 5K node limit: extracted cost against final e-graph size, relative to Backoff."""

import argparse
import os

import numpy as np
from matplotlib import patheffects
from matplotlib.ticker import FixedLocator, FuncFormatter, LogLocator, NullFormatter
from style import BACKOFF, GRID, INK, ONLINE, RANDOM, SHADE, plt, use_style
from utils import load

REF = 'backoff-5K'
# drawn back to front
SERIES = [
    ('ERS (Online)', 'ceres-5K', 'o', 4.2, ONLINE),
    ('MCTS-GEB', 'mcts-geb-5K', '^', 3.6, INK),
    ('Random', 'random-matching-400-5K', 's', 3.0, RANDOM),
]
XLIM, YLIM = (4e-3, 1.6e2), (0.72, 1.20)


if __name__ == '__main__':
    here = os.path.dirname(os.path.abspath(__file__))
    parser = argparse.ArgumentParser()
    parser.add_argument('--data', default=os.path.join(here, 'raw'))
    parser.add_argument('--output', default=os.path.join(here, 'plots'))
    args = parser.parse_args()
    os.makedirs(args.output, exist_ok=True)

    egraphs = load(args.data, 'math', ['backoff', 'online', 'mcts-geb', 'random'])
    use_style(8)
    fig, ax = plt.subplots(figsize=(3.3, 2.8))
    fig.subplots_adjust(left=0.155, right=0.985, top=0.885, bottom=0.155)

    # smaller and better than Backoff
    ax.fill_between([XLIM[0], 1], YLIM[0], 1, color=SHADE, alpha=0.5, linewidth=0, zorder=0)
    ax.axvline(1, color=INK, linewidth=0.7, linestyle=(0, (1.1, 1.6)), zorder=1)
    ax.axhline(1, color=INK, linewidth=0.7, linestyle=(0, (1.1, 1.6)), zorder=1)
    note = {
        'transform': ax.transAxes,
        'ha': 'center',
        'va': 'bottom',
        'fontsize': 7,
        'weight': 'bold',
    }
    ax.text(0.30, 0.055, 'Smaller and Better', **note)

    handles = {}
    for label, arm, marker, size, color in SERIES:
        x = [e[arm]['nodes'] / e[REF]['nodes'] for e in egraphs]
        y = [e[arm]['cost'] / e[REF]['cost'] for e in egraphs]
        ax.plot(
            x, y, marker, markersize=size, color=color, alpha=0.6, markeredgewidth=0.3, zorder=3
        )
        handles[label] = ax.plot(
            [], [], marker, markersize=size, markeredgewidth=0.3, color=color, label=label
        )[0]
    halo = [patheffects.withStroke(linewidth=2.6, foreground='white')]
    cross = {
        'markersize': 4.6,
        'markeredgewidth': 1.1,
        'color': BACKOFF,
        'label': 'Backoff Scheduler',
    }
    handles['Backoff'] = ax.plot([1], [1], 'x', zorder=6, path_effects=halo, **cross)[0]

    ax.set_xscale('log')
    ax.set_xlim(*XLIM)
    ax.set_ylim(*YLIM)
    ax.xaxis.set_major_locator(LogLocator(numticks=12))
    ax.xaxis.set_major_formatter(FuncFormatter(lambda v, _: f'{v:g}'))
    ax.xaxis.set_minor_locator(LogLocator(subs=np.arange(2, 10) * 0.1, numticks=60))
    ax.xaxis.set_minor_formatter(NullFormatter())
    ax.yaxis.set_major_locator(FixedLocator(np.arange(0.75, 1.21, 0.05)))
    ax.yaxis.set_major_formatter(FuncFormatter(lambda v, _: f'{v:.2f}'))
    ax.grid(axis='y', color=GRID, linewidth=0.5)
    ax.set_xlabel('Relative Final E-Graph Size', labelpad=1.5)
    ax.set_ylabel('Relative Cost', labelpad=2)

    order = ['Backoff', 'ERS (Online)', 'MCTS-GEB', 'Random']
    fig.legend(
        handles=[handles[k] for k in order], loc='upper center', ncol=2, frameon=False,
        bbox_to_anchor=(0.5, 1.005), handlelength=0.8, columnspacing=1.1, handletextpad=0.35,
        borderpad=0, labelspacing=0.5,
    )  # fmt: skip
    path = os.path.join(args.output, 'mcts-scatter.pdf')
    fig.savefig(path)
    print(f'Wrote {path}')
