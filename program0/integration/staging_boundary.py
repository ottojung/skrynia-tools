#!/usr/bin/env python3
"""Real compiled P0 staging boundary regression on disposable roots."""
import argparse
import hashlib
from pathlib import Path
from tempfile import TemporaryDirectory

from program_id_lifecycle import Machine

CAPACITY = 2 * 1024 * 1024 - 1152


def leb(n):
    out = bytearray()
    while True:
        b = n & 127
        n >>= 7
        out.append(b | (128 if n else 0))
        if not n:
            return bytes(out)


def section(kind, body):
    return bytes([kind]) + leb(len(body)) + body


def name(value):
    return leb(len(value)) + value


# One fixed import, `skrynia_main(i32,i32)->i32`, no linear memory.
SMALL = (
    b'\x00asm\x01\x00\x00\x00'
    + section(1, b'\x02\x60\x02\x7f\x7f\x01\x7f\x60\x01\x7f\x01\x7f')
    + section(2, b'\x01' + name(b'skrynia_v3_3') + name(b'close') + b'\x00\x01')
    + section(3, b'\x01\x00')
    + section(7, b'\x01' + name(b'skrynia_main') + b'\x00\x01')
    + section(10, b'\x01\x04\x00\x41\x00\x0b')
)


def padded(size):
    # A valid custom section makes the executable exactly the chosen size.
    prefix = name(b'pad')
    for width in range(1, 6):
        n = size - len(SMALL) - 1 - width
        if n >= len(prefix) and len(leb(n)) == width:
            out = SMALL + section(0, prefix + bytes(n - len(prefix)))
            assert len(out) == size
            return out
    raise ValueError(size)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--kernel', type=Path, required=True)
    parser.add_argument('--p0', type=Path, required=True)
    args = parser.parse_args()
    kernel, p0 = args.kernel.resolve(), args.p0.resolve()
    for label, path in [('kernel', kernel), ('p0', p0)]:
        print(label, hashlib.sha256(path.read_bytes()).hexdigest(), flush=True)
    with TemporaryDirectory(prefix='p0-stage-boundary-') as temp:
        root = Path(temp)
        registry = root / 'user/p0-programs'
        registry.mkdir(parents=True)
        (root / 'operator').mkdir()
        # Provision immutable fixtures before serving. Distinct program IDs
        # prevent an out-of-band file rewrite from bypassing the cache protocol.
        cases = [
            ('small', SMALL, 200),
            ('exact', padded(CAPACITY), 200),
            ('one-over', padded(CAPACITY + 1), 500),
            ('recovery', SMALL, 200),
        ]
        for case, code, _ in cases:
            ident = hashlib.sha256(case.encode()).hexdigest()
            (registry / (ident + '.wasm')).write_bytes(code)
        machine = Machine(root, kernel, p0)
        with machine.running():
            for case, code, want in cases:
                ident = hashlib.sha256(case.encode()).digest()
                actual, body = machine.post(ident)
                assert actual == want, (case, len(code), actual, want)
                if actual == 200:
                    assert body == b'', (case, len(body))
                print('PASS', case, len(code), actual, flush=True)


if __name__ == '__main__':
    main()
