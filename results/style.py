"""Colors and matplotlib settings shared by the figures."""

import matplotlib

matplotlib.use('pdf')
import matplotlib.pyplot as plt

BACKOFF, ONLINE, INK, RANDOM = '#d79b00', '#1a5fb4', '#333333', '#009e73'
GRID, SHADE = '#e6e6e6', '#dcdcdc'


def use_style(size):
    """Apply the paper's figure style, with a base font size in points."""
    plt.rcParams.update({
        'pdf.fonttype': 42,
        'font.family': 'DejaVu Sans',
        'font.size': size,
        'axes.labelsize': size,
        'legend.fontsize': size,
        'xtick.labelsize': size - 1,
        'ytick.labelsize': size - 1,
        'axes.edgecolor': INK,
        'axes.labelcolor': INK,
        'text.color': INK,
        'xtick.color': INK,
        'ytick.color': INK,
        'lines.linewidth': 1.2,
        'lines.markeredgewidth': 0,
        'axes.linewidth': 0.6,
        'xtick.major.width': 0.6,
        'ytick.major.width': 0.6,
        'xtick.minor.width': 0.4,
        'xtick.major.size': 2.2,
        'ytick.major.size': 2.2,
        'xtick.minor.size': 1.1,
        **{f'{axis}tick.{level}.pad': 1.6 for axis in 'xy' for level in ('major', 'minor')},
        'axes.spines.top': False,
        'axes.spines.right': False,
        'axes.axisbelow': True,
    })  # fmt: skip
