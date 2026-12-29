"""Rerun targets, compare them with the recorded rows, and redraw the tables and figures.
Usage: rerun.py <output_dir> <target>..., where a target is a folder of results/raw.
Exits 3 when a rerun is incomplete."""

import csv
import glob
import itertools
import json
import os
import shutil
import subprocess
import sys

FIELDS = ['cost', 'nodes', 'classes', 'iterations', 'stop_reason', 'sound']
# scheduler profile -> the files of a target that it reproduces
PROFILES = {
    'paper': ['backoff', 'online'],
    'learned': ['learned'],
    'learned-mini': ['learned-mini'],
}
RECORDED_ONLY = 'bench/qr-decomp/4'


def read_rows(paths):
    """Rows of JSONL files by label."""
    rows = {}
    for path in paths:
        with open(path) as f:
            for row in map(json.loads, f):
                rows[' '.join(f'{k}={v}' for k, v in sorted(row['label'].items()))] = row
    return rows


def in_scope(label):
    """The tables use stage 3 of RisingLight, and EqMap's EPFL circuits at 8K."""
    epfl = 'epfl' in label.get('bench', '')
    return label.get('stage', 3) == 3 and (not epfl or label['scheduler'].endswith('-8K'))


def rerun(target, profile, folder):
    """Rows of a fresh run, and whether every scheduler succeeded on every benchmark."""
    app, _, ruleset = target.partition('-')
    command = ['evaluation/run-herbie.sh', ruleset] if ruleset else ['evaluation/run.sh', app]
    command += [f'applications/{app}/eval/{profile}.yaml', folder]
    succeeded = subprocess.run(command, check=False).returncode == 0
    paths = glob.glob(f'{folder}/**/*.jsonl', recursive=True)
    rows = read_rows(p for p in paths if not p.endswith('.failures.jsonl'))
    return {k: r for k, r in rows.items() if in_scope(r['label'])}, succeeded


def compare(data, recorded, fresh, writer):
    """Compare the rows of one file, and return its rows after the rerun and the counts."""
    merged, counts = dict(recorded), {'match': 0, 'differ': 0, 'missing': 0}
    for key, row in recorded.items():
        if row['label'].get('bench') == RECORDED_ONLY:
            continue
        if key not in fresh:
            print(f'MISSING {data} {key}')
            writer.writerow([data, key, 'missing'])
            counts['missing'] += 1
            continue
        merged[key] = fresh[key]
        old, new = row['result'], fresh[key]['result']
        differing = [field for field in FIELDS if old[field] != new[field]]
        counts['differ' if differing else 'match'] += 1
        values = [x for field in FIELDS for x in (old[field], new[field])]
        writer.writerow([data, key, ' '.join(differing) or 'match', *values])
    return merged, counts


if __name__ == '__main__':
    output, targets = sys.argv[1], sys.argv[2:]
    shutil.copytree('results/raw', f'{output}/raw')
    os.mkdir(f'{output}/rerun')

    summary, incomplete = [], []
    with open(f'{output}/comparison.csv', 'w') as f:
        writer = csv.writer(f, lineterminator='\n')
        pairs = [f'{side}_{field}' for field in FIELDS for side in ('recorded', 'rerun')]
        writer.writerow(['data', 'row', 'differs', *pairs])
        for target, profile in itertools.product(targets, PROFILES):
            if not os.path.exists(f'applications/{target.split("-")[0]}/eval/{profile}.yaml'):
                continue
            print(f'\n########## {target}, {profile} profile ##########\n', flush=True)
            names = [f'{target}/{file}' for file in PROFILES[profile]]
            recorded = {data: read_rows([f'results/raw/{data}.jsonl']) for data in names}
            fresh, complete = rerun(target, profile, f'{output}/rerun/{target}-{profile}')

            unknown = [key for key in fresh if not any(key in rows for rows in recorded.values())]
            for key in unknown:
                print(f'NOT RECORDED {target} {key}')
            merged = {}
            for data, rows in recorded.items():
                merged[data], counts = compare(data, rows, fresh, writer)
                line = f'{data:<24}' + ''.join(f'{n:>6} {name}' for name, n in counts.items())
                print(line)
                summary.append(line)
                complete = complete and not counts['missing']
            f.flush()

            if unknown or not complete:
                incomplete += names
                continue
            # Update the copy in the output folder
            for data, rows in merged.items():
                with open(f'{output}/raw/{data}.jsonl', 'w') as out:
                    lines = (json.dumps(row, separators=(',', ':')) for row in rows.values())
                    out.writelines(line + '\n' for line in lines)

    print('\n########## Tables and figures ##########\n', flush=True)
    drawn = subprocess.run(['results/reference_plots.sh', f'{output}/raw', output], check=False)

    print(f'\nRerun rows against the recorded ones, on {", ".join(FIELDS)}:')
    print('\n'.join(f'  {line}' for line in summary))
    if drawn.returncode != 0:
        print('ERROR: the tables or the figures were not redrawn.')
    if incomplete:
        print(f'ERROR: incomplete, and kept as recorded: {", ".join(incomplete)}')
        sys.exit(3)
    sys.exit(drawn.returncode)
