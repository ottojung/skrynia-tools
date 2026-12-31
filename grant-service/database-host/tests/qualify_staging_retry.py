#!/usr/bin/env python3
"""Fault-inject only a disposable provider acknowledgement, not production."""
import argparse
from contextlib import contextmanager
import hashlib
import http.client
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import sqlite3
import struct
import tempfile
import threading
import time

from qualify_http import Machine, frame

CHUNK = 65536


class LoseReply:
    def __init__(self, db):
        self.db = db
        self.arm = None
        self.events = []
        self.publications = 0
        self.lock = threading.Lock()

    def state(self):
        with sqlite3.connect(self.db) as db:
            staged, = db.execute("SELECT coalesce(sum(reserved_bytes),0) FROM staged_versions").fetchone()
            objects, = db.execute("SELECT count(*) FROM objects").fetchone()
        return staged, objects

    @contextmanager
    def serve(self, upstream):
        fixture = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def relay(self):
                size = int(self.headers.get("Content-Length", "0"))
                assert self.path in ("/version", "/syscalls_list", "/sql_batch", "/sql_publication")
                assert size == (38 if self.path in ("/sql_batch", "/sql_publication") else 0)
                payload = self.rfile.read(size)
                with fixture.lock:
                    before = fixture.state()
                    conn = http.client.HTTPConnection("127.0.0.1", upstream, timeout=60)
                    try:
                        conn.request(self.command, self.path, payload)
                        reply = conn.getresponse()
                        status, body = reply.status, reply.read()
                    finally:
                        conn.close()
                    after = fixture.state()
                    if status == 200 and self.path == "/sql_publication":
                        fixture.publications += 1
                        if fixture.arm == "publication":
                            fixture.events.append((fixture.arm, before, after))
                            fixture.arm = None
                            # The hard link and its public rename are durable;
                            # discard the acknowledgement only.
                            status, body = 500, b""
                    if status == 200 and self.path == "/sql_batch":
                        if ((fixture.arm == "reserve" and after[0] > before[0])
                                or (fixture.arm == "commit" and after[1] > before[1])):
                            fixture.events.append((fixture.arm, before, after))
                            fixture.arm = None
                            # The upstream transaction is durable; discard
                            # its reply and report an unacknowledged FFI call.
                            status, body = 500, b""
                self.send_response(status)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            do_GET = relay
            do_POST = relay

        server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield server.server_port
        finally:
            server.shutdown()
            server.server_close()
            thread.join()


def qualify(machine):
    proxy = LoseReply(machine.db)
    with machine.running(ffi_transport=proxy.serve):
        token = machine.ok({"op":"issueToken","id":machine.grant_id,
                            "token":machine.issuer})[0]["userToken"]
        conn = http.client.HTTPConnection("127.0.0.1", machine.port, timeout=120)
        key = "fault/reservation"
        value = b"r" * (8 * 1024 * 1024 + 17)
        prefix = machine.program + frame({"op":"create","key":key,"token":token})
        try:
            conn.putrequest("POST","/")
            conn.putheader("Content-Length",str(len(prefix)+len(value)))
            conn.endheaders(prefix+value[:CHUNK])
            # The first reservation has been acknowledged and the guest
            # has already written bytes before fault injection is armed.
            for _ in range(500):
                if any(p.stat().st_size >= CHUNK for p in
                       (machine.root/"user/grant-service/versions").iterdir()):
                    break
                time.sleep(.02)
            else:
                raise AssertionError("upload never entered staging")
            with proxy.lock:
                proxy.arm = "reserve"
            conn.send(value[CHUNK:])
            response = conn.getresponse()
            assert response.status == 200, response.status
            raw = response.read()
            n, = struct.unpack("<I",raw[:4])
            result = json.loads(raw[4:4+n])
            assert result["ok"] and result["result"] == {
                "bytes":len(value),"sha256":hashlib.sha256(value).hexdigest()}
            assert len(proxy.events) == 1 and proxy.events[0][0] == "reserve"
            assert proxy.events[0][1][0] < proxy.events[0][2][0]
            assert machine.ok({"op":"get","key":key})[1] == value
            assert proxy.state() == (0, 1)
        finally:
            conn.close()

        # Object commit is NOT idempotent. Losing its successful reply
        # must not fabricate a success or discard its durable bytes.
        with proxy.lock:
            proxy.arm = "commit"
        conn = http.client.HTTPConnection("127.0.0.1",machine.port,timeout=45)
        try:
            conn.request("POST","/",machine.program+frame(
                {"op":"create","key":"fault/commit","token":token},b"durable"))
            response = conn.getresponse()
            assert response.status == 500, response.status
            assert response.read() == b""
        finally:
            conn.close()
        assert len(proxy.events) == 2 and proxy.events[1][0] == "commit"
        assert proxy.state() == (0, 2)
        assert machine.ok({"op":"get","key":"fault/commit"})[1] == b"durable"

        # Publication has an external effect: losing its successful reply is
        # an unknown outcome. The client must not replay it automatically,
        # and must reconcile the actual public path before trying again.
        pubkey = "fault/publication"
        pubvalue = b"published once"
        created = machine.ok({"op":"create","token":token,"key":pubkey},pubvalue)[0]
        public = machine.root/"public"/pubkey
        with proxy.lock:
            proxy.arm = "publication"
        conn = http.client.HTTPConnection("127.0.0.1",machine.port,timeout=45)
        try:
            conn.request("POST","/",machine.program+frame(
                {"op":"publish","token":token,"key":pubkey,"ifSha256":created["sha256"]}))
            response = conn.getresponse()
            assert response.status == 500, response.status
            assert response.read() == b""
        finally:
            conn.close()
        assert len(proxy.events) == 3 and proxy.events[2][0] == "publication"
        assert proxy.publications == 1, proxy.publications
        # The effect committed before the discarded acknowledgement.
        assert public.read_bytes() == pubvalue
        inode = public.stat().st_ino
        selected = machine.ok({"op":"head","key":pubkey})[0]
        # Reconciliation found the public path; the identical pin is then a
        # no-op replacement of the same inode, not a second public entry.
        machine.ok({"op":"publish","token":token,"key":pubkey,"ifSha256":selected["sha256"]})
        assert public.stat().st_ino == inode and public.read_bytes() == pubvalue
        machine.ok({"op":"unpublish","token":token,"key":pubkey})
        assert not public.exists()
        assert machine.ok({"op":"get","key":pubkey})[1] == pubvalue
        machine.ok({"op":"delete","token":token,"key":pubkey})
        print("PASS: lost staging acknowledgement recovered; lost object commit acknowledgement preserved durable bytes; lost publication acknowledgement is not replayed and reconciles from the public inode",flush=True)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for flag in ("host","kernel","p0","guest"):
        p.add_argument("--"+flag,type=lambda v:Path(v).resolve(),required=True)
    a=p.parse_args()
    with tempfile.TemporaryDirectory(prefix="grant-staging-fault-") as tmp:
        machine=Machine(Path(tmp),a.host,a.kernel,a.p0,a.guest,staging_bytes=16_000_000)
        try:
            qualify(machine)
        finally:
            machine.ram_dir.cleanup()


if __name__ == "__main__":
    main()
