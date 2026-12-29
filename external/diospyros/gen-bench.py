# Reproduce applications/diospyros/bench/ from cucapra's Racket frontend
# src/example-gen.rkt (#lang rosette). cucapra ships no spec.rkt; each is
# generated here, driven by the full upstream evaluation/asplos_parameters.json
# (all reg-size 4). Dir names follow params_to_name (evaluation/eval_benchmarks.py)
# without the reg-size (_4r) suffix; q-prod has no dims, so it stays 4r.
# example-gen's raw (list (box ...)) spec is committed as emitted, unformatted.
#
# Usage: gen-bench.py <upstream-checkout-root> <app-root>

import concurrent.futures
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

BENCHES = ('2d-conv', 'mat-mul', 'q-prod', 'qr-decomp')


def params_to_name(bench, p):
    """Directory name for a config, mirroring eval_benchmarks.py params_to_name
    minus the reg-size (_4r) suffix."""
    if bench == '2d-conv':
        return f'{p["input-rows"]}x{p["input-cols"]}_{p["filter-rows"]}x{p["filter-cols"]}'
    if bench == 'mat-mul':
        return f'{p["A-rows"]}x{p["A-cols"]}_{p["B-rows"]}x{p["B-cols"]}'
    if bench == 'qr-decomp':
        return f'{p["N"]}'
    if bench == 'q-prod':
        return f'{p["reg-size"]}r'
    raise SystemExit(f'unknown benchmark: {bench}')


def run_quiet(cmd):
    """Run cmd; replay its output on stderr only if it fails."""
    result = subprocess.run(cmd, capture_output=True, text=True)
    if result.returncode != 0:
        sys.stderr.write(result.stdout)
        sys.stderr.write(result.stderr)
        result.check_returncode()


def gen_one(gen, app, bench, p):
    name = params_to_name(bench, p)
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        params_file = tmp / 'params.json'
        out = tmp / 'out'
        params_file.write_text(json.dumps(p))
        run_quiet(
            [
                'racket',
                str(gen),
                '-b',
                bench,
                '-p',
                str(params_file),
                '-o',
                str(out),
                '-w',
                '4',
            ]
        )
        dest = app / 'bench' / bench / name / 'spec.rkt'
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(out / 'spec.rkt', dest)


if __name__ == '__main__':
    if len(sys.argv) != 3:
        print('Usage: gen-bench.py <upstream-checkout-root> <app-root>', file=sys.stderr)
        sys.exit(2)

    up = Path(sys.argv[1])
    app = Path(sys.argv[2])
    gen = up / 'src' / 'example-gen.rkt'
    manifest = json.loads((up / 'evaluation' / 'asplos_parameters.json').read_text())

    items = [(bench, p) for bench in BENCHES for p in manifest.get(bench, [])]
    jobs = int(os.environ.get('JOBS') or os.cpu_count() or 1)
    with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
        futures = [pool.submit(gen_one, gen, app, bench, p) for bench, p in items]
        for future in futures:
            future.result()
