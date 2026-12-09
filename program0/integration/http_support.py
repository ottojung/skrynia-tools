"""Process and exact-artifact helpers for disposable compiled-kernel tests."""
from __future__ import annotations
import hashlib
from pathlib import Path
import socket
import subprocess
import time
from dataclasses import dataclass


def check_sha(path: Path, expected: str | None, name: str):
    if expected is None:
        return
    got = hashlib.sha256(path.read_bytes()).hexdigest()
    if got != expected:
        raise SystemExit(f'{name} sha256 mismatch: expected {expected} got {got}')


def free_port() -> int:
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        return sock.getsockname()[1]


def wait_port(port, proc, log_path, timeout=30):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(f'server died rc={proc.returncode}\n'
                               + log_path.read_text(errors='replace')[-500:])
        try:
            with socket.create_connection(('127.0.0.1', port), 0.2):
                return
        except OSError:
            time.sleep(0.2)
    raise RuntimeError('server did not listen\n'
                       + log_path.read_text(errors='replace')[-500:])


@dataclass
class RunningServer:
    port: int
    proc: object
    log: object

    def stop(self):
        try:
            if self.proc.poll() is None:
                self.proc.terminate()
                try:
                    self.proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    self.proc.kill()
                    self.proc.wait(timeout=5)
        finally:
            self.log.close()
