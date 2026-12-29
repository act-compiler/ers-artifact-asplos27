# Emit a glenside shapes JSON from a glenside-programs/<name>/ directory.
# Each .npy operand names a symbol of the sibling program.glenside, keyed by
# file stem, as tests/run-glenside-examples.rs binds them; output.npy is the
# expected result, not an input. Reads the npy header only, so numpy is not
# required.
# Usage: npy-shapes.py <glenside-programs/<name> dir> <out.json>

import ast
import json
import struct
import sys
from pathlib import Path

MAGIC = b'\x93NUMPY'


def npy_shape(path):
    with path.open('rb') as f:
        if f.read(6) != MAGIC:
            raise ValueError(f'{path}: not a .npy file')
        major, _minor = f.read(2)
        width = 2 if major == 1 else 4
        fmt = '<H' if major == 1 else '<I'
        (header_len,) = struct.unpack(fmt, f.read(width))
        header = ast.literal_eval(f.read(header_len).decode('latin1'))
    return list(header['shape'])


if __name__ == '__main__':
    if len(sys.argv) != 3:
        sys.exit('usage: npy-shapes.py <glenside-programs/<name> dir> <out.json>')
    src, out = Path(sys.argv[1]), Path(sys.argv[2])
    shapes = {p.stem: npy_shape(p) for p in sorted(src.glob('*.npy')) if p.stem != 'output'}
    if not shapes:
        sys.exit(f'{src}: no input .npy operands found')
    out.write_text(json.dumps(shapes, indent=2) + '\n')
