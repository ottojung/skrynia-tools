#!/usr/bin/env python3
"""Real public-ID dispatcher: echo, trap recovery and concurrent requests via
the direct child ABI."""
from __future__ import annotations
import argparse
import concurrent.futures
import hashlib
from pathlib import Path
import tempfile

from http_support import check_sha
from program_id_lifecycle import Machine

ECHO_ID = hashlib.sha256(b'disposable-echo-program').digest()
TRAP_ID = hashlib.sha256(b'disposable-trap-program').digest()


def run(args, base):
    (base / 'operator').mkdir()
    registry = base / 'user' / 'p0-programs'
    registry.mkdir(parents=True)
    for ident, guest in [(ECHO_ID, args.guest), (TRAP_ID, args.trap_guest)]:
        (registry / (ident.hex() + '.wasm')).write_bytes(guest.read_bytes())
    machine = Machine(base, args.kernel, args.p0)
    with machine.running():
        payload = b'public-dispatch\x00\xff'
        machine.invoke(ECHO_ID, payload, payload)
        machine.reject(b'\x00' * 31)
        machine.reject(b'\x00' * 32 + payload)
        machine.reject(TRAP_ID + b'trap')
        machine.invoke(ECHO_ID, payload, payload)
        # Concurrent requests are bounded by the dispatcher owner-slot budget.
        def invoke(i):
            payload = (f'parallel-{i:03d}-'.encode() + bytes([i])) * 20
            machine.invoke(ECHO_ID, payload, payload)
        with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
            list(pool.map(invoke, range(16)))
    print('PASS public dispatch, unknown/truncated IDs, trap recovery, 16 concurrent requests')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for name in ['kernel', 'p0', 'guest', 'trap-guest']:
        p.add_argument('--' + name, required=True, type=Path)
    for name in ['kernel', 'p0']:
        p.add_argument('--' + name + '-sha256')
    args = p.parse_args()
    for name in ['kernel', 'p0', 'guest', 'trap_guest']:
        setattr(args, name, getattr(args, name).resolve(strict=True))
    check_sha(args.kernel, args.kernel_sha256, 'kernel')
    check_sha(args.p0, args.p0_sha256, 'p0')
    with tempfile.TemporaryDirectory(prefix='skrynia-dispatch-trap-') as tmp:
        run(args, Path(tmp))


if __name__ == '__main__':
    main()
