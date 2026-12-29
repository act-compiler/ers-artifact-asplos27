# Regenerate applications/eqmap/bench/lutlang/ from eqmap's FileCheck fixtures
# under tests/{lutlang,emitter,reg}/, one expression per file, deduplicated
# globally. An expression is a line whose text before `//` is non-empty.
# Usage: split-expr.py <eqmap upstream root> <applications/eqmap root>
import shutil
import sys
import pathlib

# invariance_no_greedy.txt skipped: same cases as invariance.txt, non-default flag.
SOURCES = [
    'tests/lutlang/bus.txt',
    'tests/lutlang/examples.txt',
    'tests/lutlang/gate_compare.txt',
    'tests/lutlang/hard_examples.txt',
    'tests/lutlang/invariance.txt',
    'tests/lutlang/proofs.txt',
    'tests/emitter/parity_checker.txt',
    'tests/emitter/idempotent.txt',
    'tests/reg/cycles.txt',
    'tests/reg/mux_retime.txt',
]


if __name__ == '__main__':
    up, app = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
    lutlang = app / 'bench' / 'lutlang'
    shutil.rmtree(lutlang, ignore_errors=True)
    lutlang.mkdir(parents=True)

    seen, written = set(), 0
    for rel in SOURCES:
        stem = pathlib.Path(rel).stem
        i = 0
        for line in (up / rel).read_text().splitlines():
            expr = line.split('//')[0].strip()
            if not expr:
                continue
            i += 1
            key = ' '.join(expr.split())
            if key in seen:
                continue
            seen.add(key)
            out = lutlang / stem
            out.mkdir(parents=True, exist_ok=True)
            (out / f'{i}.txt').write_text(expr + '\n')
            written += 1

    assert written == 19, f'expected 19 distinct expressions, got {written}'
