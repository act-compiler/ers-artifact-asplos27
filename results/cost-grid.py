"""Expression quality against node limit, Backoff and ERS (Online), one panel per application."""

import argparse
import os

import numpy as np
from matplotlib.lines import Line2D
from matplotlib.ticker import FixedLocator, FuncFormatter, LogLocator, NullFormatter
from style import BACKOFF, GRID, INK, ONLINE, plt, use_style
from utils import APPS, UNITS, curves, limit_value, load_app, node_limit_reduction

# per panel: y scale, y ticks, y tick format
PANELS = {
    'Herbie': ('log', [0.1, 0.2, 0.5, 1, 2], 'g'),
    'EqMap': ('linear', [0.992, 1, 1.008, 1.016, 1.024], '.3f'),
    'Szalinski': ('linear', [0.8, 1, 1.2, 1.4], '.1f'),
    'RisingLight': ('linear', [0.8, 1.2, 1.6, 2], '.1f'),
    'Math': ('linear', [0.96, 1.02, 1.08, 1.14], '.2f'),
    'Diospyros': ('log', [0.2, 0.5, 1, 2, 5], 'g'),
    'BoolE': ('linear', [0, 5, 10, 15, 20], 'g'),
    'Glenside': ('linear', [0, 1, 2, 3, 4], 'g'),
}
# quality and node-limit notes: x and y in axes fraction, alignment
NOTES = {
    'Herbie': ((0.392, 0.499, 'right'), (0.755, 0.544, 'center')),
    'EqMap': ((0.986, 0.500, 'right'), (0.815, 0.269, 'center')),
    'Szalinski': ((0.988, 0.510, 'right'), (0.815, 0.297, 'center')),
    'RisingLight': ((0.985, 0.431, 'right'), (0.376, 0.060, 'center')),
    'Math': ((0.657, 0.151, 'right'), (0.985, 0.465, 'right')),
    'Diospyros': ((0.484, 0.105, 'right'), (0.800, 0.501, 'center')),
    'BoolE': ((0.448, 0.472, 'left'), None),
    'Glenside': ((0.250, 0.512, 'left'), (0.986, 0.650, 'right')),
}
# dashes are in units of the line width
BACKOFF_LINE = {'linestyle': (0, (4, 2)), 'marker': 's', 'markersize': 4, 'color': BACKOFF}
ONLINE_LINE = {'marker': 'o', 'markersize': 4.4, 'color': ONLINE}
DEFAULT_LINE = {'linestyle': (0, (3.2, 2.2)), 'color': INK, 'linewidth': 0.7}
BEST_LINE = {'linestyle': (0, (1.1, 1.6)), 'color': INK, 'linewidth': 0.7}


def gap_note(app, backoff, online):
    """Text for the quality gap at the default node limit."""
    if app == 'BoolE':
        return f'{(online / backoff - 1) * 100:+.0f}% adders'
    if app == 'Glenside':
        return f'{online - backoff:+.0f} program'
    drop = (1 - online / backoff) * 100
    change = f'{abs(drop):.1f}' if abs(drop) < 1 else f'{abs(drop):.0f}'
    text = f'{change}% ' + ('lower' if drop >= 0 else 'higher')
    return text + ('\ncost' if app in ('Herbie', 'RisingLight') else ' cost')


def y_limits(values, scale):
    """Limits that leave room below the curves for notes and above them for titles."""
    log = scale == 'log'
    lo, hi = (np.log10(f(values)) if log else f(values) for f in (min, max))
    below, above = (0.16, 0.24) if log else (0.14, 0.34)
    ends = lo - below * (hi - lo), hi + above * (hi - lo)
    return [10**v for v in ends] if log else ends


def arrow(ax, start, end):
    style = {
        'arrowstyle': '<->',
        'color': INK,
        'linewidth': 0.8,
        'shrinkA': 0.5,
        'shrinkB': 0.5,
        'mutation_scale': 6,
    }
    ax.annotate('', xytext=start, xy=end, arrowprops=style, zorder=5)


def draw(ax, app, data):
    _, default, limits = APPS[app]
    backoff, online = curves(load_app(data, app), app, default, limits)
    scale, yticks, ytick_format = PANELS[app]
    gap_at, limit_at = NOTES[app]
    x = [limit_value(n) for n in limits]
    at = limits.index(default)
    best = (max if app in UNITS else min)(backoff)

    ax.axvline(x[at], ymax=0.86, zorder=2, **DEFAULT_LINE)
    ax.axhline(best, zorder=2, **BEST_LINE)
    ax.plot(x, backoff, zorder=3, **BACKOFF_LINE)
    ax.plot(x, online, zorder=4, **ONLINE_LINE)

    box = {'facecolor': 'white', 'edgecolor': 'none', 'boxstyle': 'square,pad=0.15'}
    note = {
        'transform': ax.transAxes,
        'fontsize': 7,
        'weight': 'bold',
        'va': 'center',
        'bbox': box,
        'zorder': 6,
    }
    arrow(ax, (x[at], online[at]), (x[at], backoff[at]))
    ax.text(*gap_at[:2], gap_note(app, backoff[at], online[at]), ha=gap_at[2], **note)
    reached = node_limit_reduction(app, limits, backoff, online)
    ends = [limit_value(n) for n in reached if n]
    if limit_at and len(ends) == 2 and ends[0] >= ends[1]:
        arrow(ax, (ends[1], best), (ends[0], best))
        split = ' ' if app in ('RisingLight', 'Glenside') else '\n'
        ax.text(
            *limit_at[:2], f'{ends[0] / ends[1]:g}x lower{split}node limit', ha=limit_at[2], **note
        )

    ax.set_xscale('log')
    ax.set_yscale(scale)
    ax.set_xlim(x[0] / (2.3 if app == 'Herbie' else 1.7), x[-1] * 1.7)
    ax.set_ylim(*((-0.35, 5.15) if app == 'Glenside' else y_limits(backoff + online, scale)))
    ax.xaxis.set_major_locator(LogLocator(numticks=9))
    ax.xaxis.set_major_formatter(FuncFormatter(lambda v, _: f'{v / 1000:g}K'))
    ax.xaxis.set_minor_locator(LogLocator(subs=np.arange(2, 10) * 0.1, numticks=60))
    ax.xaxis.set_minor_formatter(NullFormatter())
    ax.yaxis.set_major_locator(FixedLocator(yticks))
    ax.yaxis.set_major_formatter(FuncFormatter(lambda v, _: f'{v:{ytick_format}}'))
    ax.yaxis.set_minor_formatter(NullFormatter())
    ax.grid(axis='y', color=GRID, linewidth=0.5)
    ax.set_xlabel('Node Limit', labelpad=1.5)
    ax.set_ylabel(UNITS[app][0] if app in UNITS else 'Relative Cost', labelpad=2)
    direction = 'Higher' if app in UNITS else 'Lower'
    ax.text(0.018, 0.972, f'{direction} Is Better', transform=ax.transAxes, va='top', fontsize=7)
    ax.text(0.985, 0.972, app, transform=ax.transAxes, va='top', ha='right', fontsize=8)


if __name__ == '__main__':
    here = os.path.dirname(os.path.abspath(__file__))
    parser = argparse.ArgumentParser()
    parser.add_argument('--data', default=os.path.join(here, 'raw'))
    parser.add_argument('--output', default=os.path.join(here, 'plots'))
    args = parser.parse_args()
    os.makedirs(args.output, exist_ok=True)

    use_style(8)
    fig = plt.figure(figsize=(7.0, 5.2651))
    # six columns, so the last row's two panels sit centered
    grid = fig.add_gridspec(
        3, 6, left=0.0643, right=0.9823, top=0.9265, bottom=0.0735, wspace=0.9266, hspace=0.4397
    )
    for i, app in enumerate(PANELS):
        col = 2 * (i % 3) + (1 if i >= 6 else 0)
        draw(fig.add_subplot(grid[i // 3, col : col + 2]), app, args.data)

    fig.legend(
        handles=[
            Line2D([], [], label='Backoff Scheduler', **BACKOFF_LINE),
            Line2D([], [], label='ERS (Online)', **ONLINE_LINE),
            Line2D([], [], label='Default', **DEFAULT_LINE),
            Line2D([], [], label='Backoff Best', **BEST_LINE),
        ],
        loc='upper center',
        ncol=4,
        frameon=False,
        handlelength=2,
        handletextpad=0.5,
        borderpad=0,
    )
    path = os.path.join(args.output, 'cost-grid.pdf')
    fig.savefig(path)
    print(f'Wrote {path}')
