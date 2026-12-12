#!/usr/bin/env python3
"""Disposable compiled-kernel test of public dispatch and ordinary management."""
from __future__ import annotations
import argparse
import hashlib
import http.client
import os
from pathlib import Path
import struct
import subprocess
import tempfile
from contextlib import contextmanager

from http_support import free_port, wait_port

MANAGER_ID = hashlib.sha256(b"disposable-management-id").digest()
SECRET = hashlib.sha256(b"disposable-management-credential").digest()
UNKNOWN_ID = hashlib.sha256(b"disposable-unknown-id").digest()
TRAP_MANAGER_ID = hashlib.sha256(b"disposable-trap-manager-id").digest()
TRAP_MARKER = b"management-worker-held-lease"


class Machine:
    def __init__(self, base: Path, kernel: Path, p0: Path):
        self.base = base
        self.kernel = kernel
        self.p0 = p0
        self.port = free_port()

    @contextmanager
    def running(self):
        env = {
            **os.environ,
            "SKRYNIA_ROOT_WASM": str(self.p0),
            "SKRYNIA_OPERATOR_DIR": str(self.base / "operator"),
            "SKRYNIA_USER_DIR": str(self.base / "user"),
            "SKRYNIA_BIND": f"127.0.0.1:{self.port}",
        }
        env.pop("SKRYNIA_SYSCALL_URL", None)
        log_path = self.base / "server.log"
        with log_path.open("ab") as log:
            proc = subprocess.Popen(
                [str(self.kernel)], env=env, stdout=log, stderr=subprocess.STDOUT
            )
            try:
                wait_port(self.port, proc, log_path)
                yield self
            except BaseException:
                print(log_path.read_text(errors="replace")[-4000:])
                raise
            finally:
                proc.terminate()
                try:
                    proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait(timeout=5)

    def post(self, body: bytes) -> tuple[int, bytes]:
        conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=45)
        try:
            conn.request("POST", "/", body)
            response = conn.getresponse()
            return response.status, response.read()
        finally:
            conn.close()

    def invoke(self, ident: bytes, payload: bytes, expected: bytes):
        got = self.post(ident + payload)
        assert got == (200, expected), (got, expected)

    def reject(self, body: bytes):
        status, raw = self.post(body)
        assert status != 200, (status, raw)

    def confirm_trapped_management_worker(self):
        body = TRAP_MANAGER_ID + SECRET + b"\0"
        conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=45)
        try:
            conn.putrequest("POST", "/")
            conn.putheader("Content-Length", str(len(body) + 1))
            conn.endheaders(body)
            response = conn.getresponse()
            assert response.status == 200
            assert response.read(len(TRAP_MARKER)) == TRAP_MARKER
            conn.send(b"\xa5")
            try:
                response.read()
            except http.client.IncompleteRead as exc:
                assert exc.partial == b"", exc.partial
            else:
                raise AssertionError("worker did not trap after emitting its marker")
        finally:
            conn.close()

    def manage(self, op: int, payload: bytes, expected: int = 0,
               credential: bytes = SECRET) -> bytes:
        status, body = self.post(MANAGER_ID + credential + bytes([op]) + payload)
        assert status == 200, (status, body)
        assert len(body) >= 4, body
        assert struct.unpack("<i", body[:4])[0] == expected, body.hex()
        assert len(body) == (36 if op == 0 and expected == 0 else 4), body.hex()
        return body[4:]


@contextmanager
def hidden_files(registry, *ids):
    # This is a disposable test only. Absent files make any disk read fail.
    hidden = []
    try:
        for ident in ids:
            original = registry / (ident.hex() + ".wasm")
            hidden_path = original.with_suffix(".hidden")
            original.rename(hidden_path)
            hidden.append((original, hidden_path))
        yield
    finally:
        for original, hidden_path in reversed(hidden):
            hidden_path.rename(original)


def run(args, base: Path):
    registry = base / "user/p0-programs"
    registry.mkdir(parents=True)
    (base / "operator").mkdir()
    security = base / "user/security"
    security.mkdir()
    (security / "program-management.sha256").write_bytes(hashlib.sha256(SECRET).digest())
    (registry / (MANAGER_ID.hex() + ".wasm")).write_bytes(args.management.read_bytes())
    if args.trapping_management:
        (registry / (TRAP_MANAGER_ID.hex() + ".wasm")).write_bytes(
            args.trapping_management.read_bytes()
        )
    echo, marker = args.echo.read_bytes(), args.marker.read_bytes()
    machine = Machine(base, args.kernel, args.p0)
    with machine.running():
        machine.reject(b"short")
        for _ in range(32):
            machine.reject(UNKNOWN_ID + b"unknown")
        machine.manage(0, echo, -100, credential=bytes(32))
        assert len(list(registry.glob("*.wasm"))) == (2 if args.trapping_management else 1)
        if args.trapping_management:
            # A marker emitted only while the real supervisor's lease is held
            # makes this non-vacuous: failure before eval is not sufficient.
            assert machine.post(TRAP_MANAGER_ID + bytes(32) + b"\0") == (
                200, struct.pack("<i", -100)
            )
            machine.confirm_trapped_management_worker()
            # Subsequent authenticated create must not report a busy lease.
            recovered = machine.manage(0, echo)
            machine.invoke(recovered, b"after management trap", b"after management trap")
            machine.manage(2, recovered)
            print("PASS real management worker trap releases registry lease without restart")
        first = machine.manage(0, echo)
        second = machine.manage(0, marker)
        assert len({first, second, MANAGER_ID}) == 3
        machine.invoke(first, b"opaque\x00\xff", b"opaque\x00\xff")
        machine.invoke(first, b"cache hit", b"cache hit")
        machine.invoke(second, b"opaque", b"marker")
        with hidden_files(registry, first, second):
            for _ in range(3):
                machine.invoke(first, b"cached echo", b"cached echo")
                machine.invoke(second, b"cached marker", b"marker")
        machine.manage(1, first + marker, -100, credential=bytes(32))
        machine.invoke(first, b"unchanged", b"unchanged")
        machine.manage(1, first + marker)
        machine.invoke(first, b"replaced", b"marker")
        with hidden_files(registry, second):
            machine.invoke(second, b"unchanged cache", b"marker")
        machine.manage(2, second)
        machine.reject(second + b"deleted")
        with hidden_files(registry, first):
            machine.invoke(first, b"other removal leaves cache", b"marker")
        print("PASS multiple resident IDs, no hot disk reads, and selective invalidation")
        machine.manage(2, second, -102)
        assert not list(registry.glob("*.tmp"))
        print("PASS public dispatch, rejected IDs, management authorization, create/modify/delete")
        # Exercise the shipped browser adapter, not just a parallel encoder.
        env = {
            **os.environ,
            "SKRYNIA_TEST_ENDPOINT": f"http://127.0.0.1:{machine.port}/",
            "SKRYNIA_TEST_MANAGER": MANAGER_ID.hex(),
            "SKRYNIA_TEST_MANAGEMENT_CREDENTIAL": SECRET.hex(),
            "SKRYNIA_TEST_ECHO": str(args.echo),
            "SKRYNIA_TEST_MARKER": str(args.marker),
        }
        subprocess.run(
            ["node", str(Path(__file__).with_name("management_browser_adapter.mjs"))],
            env=env, check=True, timeout=90,
        )
    with machine.running():
        machine.invoke(first, b"restart", b"marker")
        machine.reject(second + b"deleted")
        machine.manage(2, first)
        machine.reject(first + b"deleted")
        print("PASS durable replacement and deletion across restart")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kernel", "p0", "management", "echo", "marker"):
        parser.add_argument("--" + name, required=True, type=Path)
    parser.add_argument("--trapping-management", type=Path)
    args = parser.parse_args()
    for name in ("kernel", "p0", "management", "echo", "marker"):
        value = getattr(args, name).resolve(strict=True)
        setattr(args, name, value)
        print(name, hashlib.sha256(value.read_bytes()).hexdigest())
    if args.trapping_management:
        args.trapping_management = args.trapping_management.resolve(strict=True)
        print("trapping_management", hashlib.sha256(args.trapping_management.read_bytes()).hexdigest())
    with tempfile.TemporaryDirectory(prefix="skrynia-program-id-") as directory:
        run(args, Path(directory))


if __name__ == "__main__":
    main()
