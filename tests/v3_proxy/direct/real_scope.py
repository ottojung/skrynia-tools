#!/usr/bin/env python3
"""Disposable compiled direct-ABI scope checks, using only synthetic data.

An evaluated program has exactly the root ABI and no privilege layer: it may
read and mutate both the operator and the user root directly. The kernel still
enforces explicit root tokens, path grammar, descriptor modes and no-follow
walking, and a trapped child must not break the next request.
"""
import argparse
from contextlib import closing
import hashlib
import http.client
import os
from pathlib import Path
import socket
import struct
import subprocess
import tempfile
import time


def u32(n):
    return struct.pack('<I', n)


def request(port, program_id, payload):
    with closing(http.client.HTTPConnection('127.0.0.1', port, timeout=20)) as conn:
        conn.request('POST', '/', program_id + payload)
        reply = conn.getresponse()
        return reply.status, reply.read()


def run(args):
    program_id = hashlib.sha256(b'disposable direct-ABI scope fixture').digest()
    with tempfile.TemporaryDirectory(prefix='skrynia-scope-') as directory:
        base = Path(directory)
        operator, user = base / 'operator', base / 'user'
        (operator / 'security').mkdir(parents=True)
        (operator / 'programs').mkdir()
        (operator / 'data').mkdir()
        (user / 'data').mkdir(parents=True)
        verifier = hashlib.sha256(b'operator-only sentinel').digest()
        guest = args.guest.read_bytes()
        (operator / 'security/program0.sha256').write_bytes(verifier)
        (operator / 'programs/root.wasm').write_bytes(guest)
        (user / 'p0-programs').mkdir()
        (user / 'p0-programs' / (program_id.hex() + '.wasm')).write_bytes(guest)
        (user / 'data/allowed').write_bytes(b'allowed user data')
        (user / 'escape').symlink_to(operator / 'security/program0.sha256')
        (user / 'escape-dir').symlink_to(operator / 'security', target_is_directory=True)
        with socket.socket() as s:
            s.bind(('127.0.0.1', 0))
            port = s.getsockname()[1]
        env = {**os.environ, 'SKRYNIA_ROOT_WASM': str(args.p0.resolve()),
               'SKRYNIA_OPERATOR_DIR': str(operator), 'SKRYNIA_USER_DIR': str(user),
               'SKRYNIA_BIND': f'127.0.0.1:{port}'}
        env.pop('SKRYNIA_SYSCALL_URL', None)
        with (base / 'server.log').open('wb') as log:
            proc = subprocess.Popen([str(args.kernel.resolve())], env=env,
                                    stdout=log, stderr=subprocess.STDOUT)
            try:
                for _ in range(150):
                    if proc.poll() is not None:
                        raise RuntimeError('fixture kernel exited')
                    try:
                        with socket.create_connection(('127.0.0.1', port), 0.2):
                            break
                    except OSError:
                        time.sleep(0.2)
                else:
                    raise RuntimeError('fixture kernel did not listen')
                checks(port, program_id, operator, user, verifier, guest)
            finally:
                proc.terminate()
                try:
                    proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait(timeout=5)


def checks(port, program_id, operator, user, verifier, guest):
    def call(label, op, payload=b''):
        status, reply = request(port, program_id, bytes([op]) + payload)
        assert status == 200 and len(reply) >= 4, (label, status, len(reply))
        code = struct.unpack('<i', reply[:4])[0]
        print(label, code, flush=True)
        return code, reply[4:]

    def ok(label, op, payload, body):
        assert call(label, op, payload) == (0, body), label

    def denied(label, op, payload):
        code, body = call(label, op, payload)
        assert code < 0 and not body, (label, code, len(body))
        return code

    def read(path):
        return call('read:' + path.decode(errors='replace'), 1, path)

    # The same child ABI as root reaches both roots with no gateway.
    assert read(b'user/data/allowed') == (0, b'allowed user data')
    assert read(b'operator/security/program0.sha256') == (0, verifier)
    ok('operator-create', 2, u32(len(b'operator/data/owned.bin')) + b'operator/data/owned.bin' + b'owned', b'')
    assert (operator / 'data/owned.bin').read_bytes() == b'owned'
    assert read(b'operator/data/owned.bin') == (0, b'owned')
    ok('operator-rename', 4, u32(len(b'operator/data/owned.bin')) + b'operator/data/owned.bin'
       + u32(len(b'operator/data/moved.bin')) + b'operator/data/moved.bin', b'')
    assert not (operator / 'data/owned.bin').exists()
    assert (operator / 'data/moved.bin').read_bytes() == b'owned'
    ok('operator-mkdir', 5, b'operator/data/sub', b'')
    assert (operator / 'data/sub').is_dir()
    ok('operator-delete', 3, b'operator/data/moved.bin', b'')
    assert not (operator / 'data/moved.bin').exists()
    assert (operator / 'security/program0.sha256').read_bytes() == verifier
    assert (operator / 'programs/root.wasm').read_bytes() == guest

    # The kernel rejects malformed roots and never follows a symlink.
    for path in (b'/security/program0.sha256', b'security/program0.sha256',
                 b'user/../operator/security/program0.sha256', b'user//data/allowed',
                 b'user/data/allowed/'):
        assert denied('bad-path:' + path.decode(), 1, path) == -3
    denied('symlink-file', 1, b'user/escape')
    denied('symlink-directory', 1, b'user/escape-dir/program0.sha256')
    assert denied('missing', 1, b'user/data/missing') == -8
    assert denied('directory-as-file', 1, b'user/data') == -4
    code, body = call('closed-handle', 8, b'user/data/allowed')
    assert code == 0 and struct.unpack('<ii', body) == (-2, -2), body.hex()

    status, _ = request(port, bytes(32), b'\x01' + b'user/data/allowed')
    assert status != 200, ('unknown program ID', status)
    # A trap after output starts cannot replace an already-sent HTTP status.
    # The kernel must abort the response rather than acknowledge a complete
    # successful body. Verify the precise partial bytes in that case.
    try:
        status, _ = request(port, program_id, b'\xff')
    except http.client.IncompleteRead as exc:
        assert exc.partial == struct.pack('<i', 0) + b'before-trap', exc.partial
    else:
        assert status != 200, ('trap acknowledged', status)
    assert read(b'user/data/allowed') == (0, b'allowed user data')
    print('PASS: compiled direct-ABI child reaches both roots and survives a trap', flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('kernel', 'p0', 'guest'):
        parser.add_argument('--' + name, type=Path, required=True)
    args = parser.parse_args()
    for name in ('kernel', 'p0', 'guest'):
        artifact = getattr(args, name)
        print(name, hashlib.sha256(artifact.read_bytes()).hexdigest(), flush=True)
    run(args)
