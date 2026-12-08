#!/usr/bin/env python3
"""Disposable real-kernel check of framed descriptor ops 5-10 through P0.

Boots a compiled K4 kernel with a freshly built target-ABI Program 0 and a
single-import guest that issues MKDIR/OPEN_DISK/WRITE/SYNC/RENAME/DELETE/
OPEN_DIRECTORY/NEXT_ENTRY frames. Public fixture ID, isolated temp dirs, no
production. The seeded listing file and all guest writes live in the user
root under K10's explicit `user/` token; operator root is empty.
"""
from __future__ import annotations

import argparse, hashlib, pathlib, shutil, sys, tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from http_support import check_sha
from program_id_lifecycle import Machine

PROGRAM_ID = hashlib.sha256(b't2-ops5to10-program-id').digest()


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument('--kernel', required=True)
    ap.add_argument('--p0', required=True)
    ap.add_argument('--guest', required=True)
    ap.add_argument('--kernel-sha256')
    ap.add_argument('--p0-sha256')
    ap.add_argument('--workdir')
    ap.add_argument('--want', default='OPS5TO10_OK', help='expected guest body')
    ap.add_argument('--label', default='OPS5TO10', help='result label')
    args = ap.parse_args()
    kernel, p0, guest = (pathlib.Path(x) for x in (args.kernel, args.p0, args.guest))
    for path, name in ((kernel, 'kernel'), (p0, 'p0'), (guest, 'guest')):
        if not path.is_file():
            raise SystemExit(f'missing {name}: {path}')
    check_sha(kernel, args.kernel_sha256, 'kernel')
    check_sha(p0, args.p0_sha256, 'p0')
    work = pathlib.Path(args.workdir) if args.workdir else pathlib.Path(
        tempfile.mkdtemp(prefix='t2-ops5to10-'))
    work.mkdir(parents=True, exist_ok=True)
    try:
        op, us = work / 'operator', work / 'user'
        op.mkdir(parents=True, exist_ok=True)
        (us / 'p0-programs').mkdir(parents=True, exist_ok=True)
        for name in ('active', 'blob', 'ready', 'appdata'):
            (us / 'programs' / name).mkdir(parents=True, exist_ok=True)
        (us / 'p0-programs' / (PROGRAM_ID.hex() + '.wasm')).write_bytes(guest.read_bytes())
        (us / 'programs' / 'appdata' / 'p0ops').mkdir(parents=True, exist_ok=True)
        (us / 'programs' / 'appdata' / 'p0ops' / 'seed.bin').write_bytes(b'seed')
        machine = Machine(work, kernel.resolve(), p0.resolve())
        with machine.running():
            status, raw = machine.post(PROGRAM_ID + b'p0-descriptor-ops')
            ok = status == 200 and raw == args.want.encode()
            print(args.label + '_' + ('PASS' if ok else 'FAIL'), status, raw, flush=True)
            print('RAW', raw.hex(), flush=True)
            return 0 if ok else 1
    finally:
        if not args.workdir:
            shutil.rmtree(work, ignore_errors=True)


if __name__ == '__main__':
    raise SystemExit(main())
