#!/usr/bin/env python3
"""Bounded-client-memory transfer qualification of the real shared RAM stack."""
import argparse
import hashlib
import http.client
import json
from pathlib import Path
import socket
import sqlite3
import struct
import tempfile
import time

from qualify_http import Machine, frame

CHUNK = 64 * 1024
REPORT_STEP = 1_000_000_000
# The pinned-inode stream must still be in flight when the version is unlinked.
# Kernel socket buffers plus the RAM slot are bounded well below this, so an
# object of this size cannot be fully buffered before the client drains it.
PINNED = 32 * 1024 * 1024


def blocks(size):
    # Deterministic, nonuniform data with a distinct block index.
    for offset in range(0, size, CHUNK):
        pattern = hashlib.sha256(struct.pack("<Q", offset)).digest()
        count = min(CHUNK, size - offset)
        yield (pattern * ((count + len(pattern) - 1) // len(pattern)))[:count]


def response_header(response):
    assert response.status == 200, response.status
    raw = response.read(4)
    assert len(raw) == 4
    n, = struct.unpack("<I", raw)
    assert 0 < n <= 65536
    raw = response.read(n)
    assert len(raw) == n
    header = json.loads(raw)
    assert header["ok"], header
    return header["result"]


def upload(machine, token, key, size, independent="large/independent"):
    digest = hashlib.sha256()
    conn = http.client.HTTPConnection("127.0.0.1", machine.port, timeout=120)
    prefix = machine.program + frame({"op": "create", "token": token, "key": key})
    try:
        conn.putrequest("POST", "/")
        conn.putheader("Content-Length", str(len(prefix) + size))
        conn.endheaders(prefix)
        sent = 0
        next_report = REPORT_STEP
        for i, block in enumerate(blocks(size)):
            try:
                conn.send(block)
            except (BrokenPipeError, ConnectionResetError) as error:
                # The guest can reject before consuming the whole body. A
                # client-side write failure alone hides its terminal reply.
                print(f"upload interrupted after {sent} bytes: {type(error).__name__}", flush=True)
                try:
                    response = conn.getresponse()
                    raw = response.read(65540)
                    print(f"early response HTTP {response.status}, {len(raw)} bytes", flush=True)
                    if len(raw) >= 4:
                        n, = struct.unpack("<I", raw[:4])
                        if 0 < n <= 65536 and len(raw) >= 4+n:
                            header = json.loads(raw[4:4+n])
                            print("early frame:", {"ok": header.get("ok"), "error": header.get("error")}, flush=True)
                except (OSError, http.client.HTTPException, ValueError):
                    print("early response unavailable", flush=True)
                raise
            digest.update(block)
            sent += len(block)
            if sent >= next_report:
                print(f"upload sent: {sent}/{size} bytes", flush=True)
                next_report += REPORT_STEP
            if i == 3:
                # Prove an independent mutation can complete with the large
                # upload incomplete and its durable staging reservation held.
                for _ in range(250):
                    with sqlite3.connect(machine.db) as db:
                        if db.execute("SELECT count(*) FROM staged_versions").fetchone()[0]:
                            break
                    time.sleep(.02)
                else:
                    raise AssertionError("upload never entered durable staging")
                machine.ok({"op": "create", "token": token, "key": independent}, b"parallel")
        response = conn.getresponse()
        meta = response_header(response)
        print(f"upload acknowledged: {size} bytes", flush=True)
        assert response.read() == b""
        assert meta == {"bytes": size, "sha256": digest.hexdigest()}, meta
        return meta
    finally:
        conn.close()


def download(machine, key, meta):
    # GET intentionally verifies the complete immutable file before emitting
    # a success header (including for the historic contract). A 10 GB read
    # on a shared, I/O-constrained host can take minutes before the first
    # response byte. This fixture is a byte-integrity/boundary test, not a
    # latency benchmark; keep a finite size-aware deadline for socket I/O.
    timeout = max(120, (meta["bytes"] + 9_999_999) // 10_000_000 + 60)
    print(f"requesting verified GET: {meta['bytes']} bytes; socket timeout {timeout}s", flush=True)
    conn = http.client.HTTPConnection("127.0.0.1", machine.port, timeout=timeout)
    try:
        conn.request("POST", "/", machine.program + frame({"op": "get", "key": key}))
        response = conn.getresponse()
        assert response_header(response) == meta
        count = 0
        next_report = REPORT_STEP
        digest = hashlib.sha256()
        while chunk := response.read(CHUNK):
            count += len(chunk)
            digest.update(chunk)
            if count >= next_report:
                print(f"download received: {count}/{meta['bytes']} bytes", flush=True)
                next_report += REPORT_STEP
        assert count == meta["bytes"]
        assert digest.hexdigest() == meta["sha256"]
        print(f"download verified: {count} bytes", flush=True)
    finally:
        conn.close()


def download_survives_unlink(machine, token, key, meta):
    # A verified native GET streams the inode it already opened and checked,
    # not the path name. Two independent cases on the same object:
    #  1. after the header, the private version name is renamed away and a
    #     same-size sentinel takes its place; the stream must stay original;
    #  2. after the header, the object is deleted and the reclaimer unlinks
    #     the retired private name; the stream must still deliver every byte.
    # The object is larger than all kernel transport buffers and the client
    # pauses after one chunk, so each mutation happens mid-stream rather than
    # after the whole body was buffered. A moderate receive buffer avoids a
    # pathological zero window.
    versions = machine.root / "user/grant-service/versions"
    with sqlite3.connect(machine.db) as db:
        version, = db.execute("SELECT version FROM objects WHERE key=?", (key,)).fetchone()

    def start():
        conn = http.client.HTTPConnection("127.0.0.1", machine.port, timeout=120)
        conn.connect()
        conn.sock.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 256 * 1024)
        conn.request("POST", "/", machine.program + frame({"op": "get", "key": key}))
        response = conn.getresponse()
        assert response_header(response) == meta
        prefix = response.read(CHUNK)
        assert len(prefix) == CHUNK
        return conn, response, prefix

    def drain(response, prefix):
        digest = hashlib.sha256(prefix)
        count = len(prefix)
        try:
            while chunk := response.read(CHUNK):
                digest.update(chunk)
                count += len(chunk)
        except http.client.IncompleteRead as error:
            digest.update(error.partial)
            count += len(error.partial)
            raise AssertionError(
                f"stream ended at {count} of {meta['bytes']} bytes") from error
        assert count == meta["bytes"], (count, meta["bytes"])
        assert digest.hexdigest() == meta["sha256"], "stream followed the changed path"
        return count

    # Case 1: the path name no longer selects the verified inode.
    conn, response, prefix = start()
    try:
        original, held = versions / version, versions / (version + ".held")
        original.rename(held)
        original.write_bytes(b"X" * meta["bytes"])
        try:
            count = drain(response, prefix)
        finally:
            original.unlink()
            held.rename(original)
    finally:
        conn.close()
    # Case 2: the object and its private version name are gone.
    conn, response, prefix = start()
    try:
        # Do not read while the independent delete commits; the guest blocks on
        # the full transport and the reclaimer can unlink the private name.
        machine.ok({"op": "delete", "token": token, "key": key,
                    "ifSha256": meta["sha256"]})
        for _ in range(400):
            with sqlite3.connect(machine.db) as db:
                retired = db.execute("SELECT count(*) FROM retired_versions").fetchone()[0]
            if retired == 0 and not (versions / version).exists():
                break
            time.sleep(.05)
        else:
            raise AssertionError("deleted version name was never reclaimed")
        # The object is gone and its private name unlinked, but the open
        # response must still carry every original byte.
        assert not machine.invoke({"op": "get", "key": key})[0]["ok"]
        drain(response, prefix)
    finally:
        conn.close()
    print(f"PASS: {count} bytes stayed on the verified inode across a path swap "
          f"and after its private version name was unlinked", flush=True)


def qualify(machine, size):
    key = "large/object"
    begin = time.monotonic()
    with machine.running(crash=True):
        issued, _ = machine.ok({"op": "issueToken", "id": machine.grant_id, "token": machine.issuer})
        token = issued["userToken"]
        meta = upload(machine, token, key, size)
        download(machine, key, meta)
        pinned = upload(machine, token, "large/pinned", PINNED,
                        independent="large/pinned-independent")
        download_survives_unlink(machine, token, "large/pinned", pinned)
        machine.ok({"op": "publish", "token": token, "key": key, "ifSha256": meta["sha256"]})
        print("publication acknowledged", flush=True)
        public = machine.root / "public" / key
        assert public.stat().st_size == size
        assert public.stat().st_nlink >= 2
        with public.open("rb") as stream:
            digest = hashlib.sha256()
            while chunk := stream.read(CHUNK):
                digest.update(chunk)
            assert digest.hexdigest() == meta["sha256"]
        assert machine.ok({"op": "get", "key": "large/independent"})[1] == b"parallel"
    print("restarting pair after crash", flush=True)
    with machine.running():
        download(machine, key, meta)
        machine.ok({"op": "unpublish", "token": token, "key": key})
        assert not public.exists()
        machine.ok({"op": "delete", "token": token, "key": key, "ifSha256": meta["sha256"]})
        assert not machine.invoke({"op": "head", "key": key})[0]["ok"]
    with sqlite3.connect(machine.db) as db:
        assert db.execute("SELECT bytes,uploads FROM staging_budget").fetchone() == (0, 0)
    print(f"PASS: {size} bytes, verified streaming create/get/restart/get, hard-link publish, CAS delete, parallel mutation; {time.monotonic()-begin:.2f}s")


def main():
    parser = argparse.ArgumentParser()
    for flag in ("host", "kernel", "p0", "guest"):
        parser.add_argument("--" + flag, type=lambda p: Path(p).resolve(), required=True)
    parser.add_argument("--bytes", type=int, default=32 * 1024 * 1024)
    args = parser.parse_args()
    if args.bytes < 5 * CHUNK or args.bytes > 10_000_000_000:
        parser.error("size must be at least five chunks and at most 10 GB")
    with tempfile.TemporaryDirectory(prefix="grant-db-stream-") as tmp:
        machine = Machine(Path(tmp), args.host, args.kernel, args.p0, args.guest,
                          staging_bytes=max(args.bytes, PINNED) + 1_000_000)
        try:
            qualify(machine, args.bytes)
        finally:
            machine.ram_dir.cleanup()


if __name__ == "__main__":
    main()
