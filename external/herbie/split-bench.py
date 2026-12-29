# Split every multi-expression .fpcore file under <bench-root> into one
# expression per file under <stem>/<slug>.fpcore -- even single-expression
# files become folders, so the on-disk shape is uniform.
#
# Idempotent: re-splitting an already-split tree is a no-op (no .fpcore
# files remain at the leaves that got expanded).
#
# Usage: split-bench.py <bench-root>

import re
import sys
from pathlib import Path


def find_top_level_forms(text: str):
    """Yield (start, end) byte offsets of every top-level (FPCore ...) form,
    skipping ; line comments. FPCore grammar is s-expression with standard
    scheme conventions, so paren-balance is enough."""
    out = []
    depth = 0
    in_string = False
    in_comment = False
    start = None
    i = 0
    while i < len(text):
        c = text[i]
        if in_comment:
            if c == '\n':
                in_comment = False
            i += 1
            continue
        if in_string:
            if c == '\\' and i + 1 < len(text):
                i += 2
                continue
            if c == '"':
                in_string = False
            i += 1
            continue
        if c == ';':
            in_comment = True
        elif c == '"':
            in_string = True
        elif c == '(':
            if depth == 0:
                start = i
            depth += 1
        elif c == ')':
            depth -= 1
            if depth == 0 and start is not None:
                out.append((start, i + 1))
                start = None
        i += 1
    return out


_NAME_RE = re.compile(r':name\s+\"([^\"]*)\"')
_SLUG_NONALNUM = re.compile(r'[^a-z0-9]+')


def slug(name: str) -> str:
    s = _SLUG_NONALNUM.sub('_', name.lower()).strip('_')
    return s or 'expr'


def split_file(path: Path):
    text = path.read_text()
    forms = find_top_level_forms(text)
    fpcores = []
    for s, e in forms:
        chunk = text[s:e]
        # Only split FPCore forms; leave any non-FPCore top-level forms intact.
        if not chunk.lstrip('( ').startswith('FPCore'):
            return  # mixed file: don't rewrite
        fpcores.append(chunk)
    if not fpcores:
        return

    out_dir = path.with_suffix('')
    out_dir.mkdir(exist_ok=True)
    seen = {}
    for idx, chunk in enumerate(fpcores, start=1):
        m = _NAME_RE.search(chunk)
        base = slug(m.group(1)) if m else f'expr_{idx:03d}'
        n = seen.get(base, 0) + 1
        seen[base] = n
        name = base if n == 1 else f'{base}__{n}'
        (out_dir / f'{name}.fpcore').write_text(chunk + '\n')
    path.unlink()


if __name__ == '__main__':
    if len(sys.argv) != 2:
        print('Usage: split-bench.py <bench-root>', file=sys.stderr)
        sys.exit(2)
    root = Path(sys.argv[1])
    if not root.is_dir():
        print(f'not a directory: {root}', file=sys.stderr)
        sys.exit(1)
    for fpcore in sorted(root.rglob('*.fpcore')):
        split_file(fpcore)
