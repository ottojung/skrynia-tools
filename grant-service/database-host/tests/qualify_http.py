#!/usr/bin/env python3
"""Disposable exact-artifact HTTP and restart qualification. No production data."""
import argparse
import base64
import concurrent.futures
import hashlib
import http.client
import json
import os
from pathlib import Path
import shutil
import socket
import sqlite3
import struct
import subprocess
import tempfile
import threading
import time
from contextlib import contextmanager, nullcontext


def frame(request, body=b""):
    header = json.dumps({"v": 1, **request}, separators=(",", ":")).encode()
    return struct.pack("<I", len(header)) + header + body


class Machine:
    def __init__(self, root, host, kernel, p0, guest, staging_bytes=6_000_000):
        self.root, self.host, self.kernel, self.p0 = root, host, kernel, p0
        self.ram_dir = tempfile.TemporaryDirectory(prefix="skrynia-ram-", dir="/dev/shm")
        for name in ("operator", "user/p0-programs", "user/grant-service/versions",
                     "public", "stage", "private"):
            (root / name).mkdir(parents=True)
        self.program = hashlib.sha256(b"disposable-grant-id").digest()
        shutil.copyfile(guest, root / "user/p0-programs" / (self.program.hex() + ".wasm"))
        self.db = root / "private/grant.db"
        self.credential = root / "private/root"
        self.operator("init", self.db, self.credential, check=True,
                       env=dict(os.environ, SKRYNIA_MAX_STAGING_BYTES=str(staging_bytes),
                                SKRYNIA_MAX_STAGING_UPLOADS="32"))
        assert self.db.stat().st_mode & 0o777 == 0o600
        assert self.credential.stat().st_mode & 0o777 == 0o600
        self.grant_id, self.issuer = self.credential.read_text().splitlines()
        rejected = self.operator("init", self.db, root / "private/another",
                                 capture_output=True)
        assert rejected.returncode != 0
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            self.port = s.getsockname()[1]

    def operator(self, *args, **kwargs):
        return subprocess.run([self.host, *args], **kwargs)

    @staticmethod
    def wait_listening(proc, port, log):
        for _ in range(300):
            if proc.poll() is not None:
                raise RuntimeError(log.read_text()[-4000:])
            try:
                with socket.create_connection(("127.0.0.1", port), timeout=.2):
                    return
            except OSError:
                time.sleep(.05)
        raise RuntimeError("server did not listen: " + log.read_text()[-4000:])

    @staticmethod
    def stop(proc, crash):
        if proc.poll() is None:
            if crash:
                proc.kill()
            else:
                proc.terminate()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()

    @contextmanager
    def running(self, crash=False, ffi_transport=None):
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            ffi_port = s.getsockname()[1]
        env = dict(os.environ,
                   SKRYNIA_ROOT_WASM=str(self.p0),
                   SKRYNIA_OPERATOR_DIR=str(self.root / "operator"),
                   SKRYNIA_USER_DIR=str(self.root / "user"),
                   SKRYNIA_GRANT_DATABASE=str(self.db),
                   SKRYNIA_BIND=f"127.0.0.1:{self.port}",
                   SKRYNIA_FFI_BIND=f"127.0.0.1:{ffi_port}",
                   SKRYNIA_SYSCALL_URL=f"http://127.0.0.1:{ffi_port}",
                   SKRYNIA_RAM_DIR=self.ram_dir.name,
                   SKRYNIA_PUSH_SUBJECT="disabled",
                   PATH_TO_NGINX_SKRYNIA_ROOT=str(self.root / "public"),
                   PATH_TO_PUBLICATION_STAGE=str(self.root / "stage"))
        log = self.root / "server.log"
        with log.open("ab") as output:
            provider = subprocess.Popen([self.host, "serve"], env=env, stdout=output, stderr=output)
            proc = None
            try:
                self.wait_listening(provider, ffi_port, log)
                transport = ffi_transport(ffi_port) if ffi_transport else nullcontext(ffi_port)
                with transport as kernel_port:
                    kernel_env = dict(env, SKRYNIA_SYSCALL_URL=f"http://127.0.0.1:{kernel_port}")
                    proc = subprocess.Popen([self.kernel], env=kernel_env, stdout=output, stderr=output)
                    try:
                        self.wait_listening(proc, self.port, log)
                        yield provider
                    finally:
                        if ffi_transport is not None:
                            self.stop(proc, crash)
            except BaseException:
                print(f"process status before cleanup: provider={provider.poll()}, "
                      f"kernel={proc.poll() if proc else 'not started'}", flush=True)
                print(log.read_text()[-4000:], flush=True)
                raise
            finally:
                if proc is not None:
                    self.stop(proc, crash)
                self.stop(provider, crash)

    def invoke(self, request, body=b""):
        conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=45)
        try:
            conn.request("POST", "/", self.program + frame(request, body))
            resp = conn.getresponse()
            raw = resp.read()
            assert resp.status == 200, (resp.status, raw[:200])
            n, = struct.unpack("<I", raw[:4])
            return json.loads(raw[4:4+n]), raw[4+n:]
        finally:
            conn.close()

    def ok(self, request, body=b""):
        header, data = self.invoke(request, body)
        assert header["ok"], header
        return header["result"], data


def corrupt_read_must_not_acknowledge(machine, token):
    # Deliberate tampering only in this disposable fixture. Verify that
    # committed metadata is not enough to emit a success header: the GET
    # contract checks the full immutable inode before writing any success.
    key = "board/corruption-check"
    value = b"immutable"
    machine.ok({"op":"create","token":token,"key":key},value)
    with sqlite3.connect(machine.db) as db:
        version, = db.execute("SELECT version FROM objects WHERE key=?",(key,)).fetchone()
    path = machine.root / "user/grant-service/versions" / version

    def assert_refused():
        conn = http.client.HTTPConnection("127.0.0.1",machine.port,timeout=10)
        try:
            conn.request("POST","/",machine.program+frame({"op":"get","key":key}))
            response=conn.getresponse()
            # A negative kernel status may become a non-200 or a definitive
            # grant error frame. Neither may acknowledge success bytes.
            if response.status==200:
                raw=response.read()
                if len(raw)>=4:
                    n,=struct.unpack("<I",raw[:4])
                    assert 4+n>len(raw) or not json.loads(raw[4:4+n]).get("ok"), "corrupt object acknowledged"
        except (http.client.RemoteDisconnected, ConnectionResetError):
            pass
        finally:
            conn.close()

    for wrong in (b"x"*len(value),value[:-1],value+b"x"):
        path.write_bytes(wrong)
        assert_refused()
    path.write_bytes(value)
    assert machine.ok({"op":"get","key":key})[1]==value
    machine.ok({"op":"delete","token":token,"key":key})
    print("PASS: corrupted equal-size, shortened and extended object never acknowledged",flush=True)


def publication_authorization(machine, token):
    # Publication is an independent operation with its own scope check, not an
    # implied consequence of write access: a grant that may create, modify and
    # delete but not publish must never create a public path, and a publisher
    # may only publish keys inside its own location.
    def child(locations, operations):
        grant = machine.ok({"op": "delegate", "token": token, "locations": locations,
                            "operations": operations, "maxBytes": 100000,
                            "maxObjects": 10})[0]
        return machine.ok({"op": "issueToken", "id": grant["id"],
                           "token": grant["issuerToken"]})[0]["userToken"]

    writer = child("board/limited/*", ["create", "modify", "delete", "list"])
    limited, _ = machine.ok({"op": "create", "token": writer, "key": "board/limited/a"},
                            b"limited")
    for request in ({"op": "publish", "token": writer, "key": "board/limited/a",
                     "ifSha256": limited["sha256"]},
                    {"op": "unpublish", "token": writer, "key": "board/limited/a"}):
        refused = machine.invoke(request)[0]
        assert refused["ok"] is False, refused
        assert refused["error"] == "grant_operation_forbidden", refused
        assert not (machine.root / "public/board/limited/a").exists()
    # The same object and request do publish with the root token, so the
    # refusal above is the missing operation, not a broken fixture.
    machine.ok({"op": "publish", "token": token, "key": "board/limited/a",
                "ifSha256": limited["sha256"]})
    assert (machine.root / "public/board/limited/a").read_bytes() == b"limited"
    machine.ok({"op": "unpublish", "token": token, "key": "board/limited/a"})

    elsewhere = child("board/elsewhere/*", ["create", "publish", "delete", "list"])
    machine.ok({"op": "create", "token": elsewhere, "key": "board/elsewhere/a"}, b"else")
    for request in ({"op": "publish", "token": elsewhere, "key": "board/limited/a",
                     "ifSha256": limited["sha256"]},
                    {"op": "unpublish", "token": elsewhere, "key": "board/limited/a"}):
        refused = machine.invoke(request)[0]
        assert refused["ok"] is False, refused
        assert refused["error"] == "location_not_authorized", refused
        assert not (machine.root / "public/board/limited/a").exists()

    # The other direction is independent too: publish/unpublish need no write
    # permission on the key.
    source, _ = machine.ok({"op": "create", "token": token, "key": "board/pubonly"},
                           b"pubonly")
    publisher = child("board/pubonly", ["publish"])
    machine.ok({"op": "publish", "token": publisher, "key": "board/pubonly",
                "ifSha256": source["sha256"]})
    assert (machine.root / "public/board/pubonly").read_bytes() == b"pubonly"
    machine.ok({"op": "unpublish", "token": publisher, "key": "board/pubonly"})
    assert not (machine.root / "public/board/pubonly").exists()
    print("PASS: publication needs the independent publish operation and exact-key scope",
          flush=True)


def publication_refusal_contract(machine, token):
    # A definitive provider refusal is the stable `publication_rejected`
    # error, never an unknown outcome and never a byte-copy fallback. The
    # public root is provider-owned output: a conflicting or escaping layout
    # is refused, the private object and public tree stay intact, and the
    # identical request succeeds once only the obstruction is removed.
    public = machine.root / "public"
    stage = machine.root / "stage"
    outside = machine.root / "outside"
    outside.mkdir()

    def refused(request):
        header, _ = machine.invoke(request)
        assert header == {"v": 1, "ok": False, "error": "publication_rejected"}, header

    # A directory where the published file belongs is a definitive conflict,
    # not a reason to replace it or to copy bytes elsewhere.
    local, _ = machine.ok({"op": "create", "token": token, "key": "board/refused"},
                          b"refused")
    target = public / "board/refused"
    target.mkdir(parents=True)
    refused({"op": "publish", "token": token, "key": "board/refused",
             "ifSha256": local["sha256"]})
    assert target.is_dir() and not any(target.iterdir())
    assert machine.ok({"op": "get", "key": "board/refused"})[1] == b"refused"
    target.rmdir()
    machine.ok({"op": "publish", "token": token, "key": "board/refused",
                "ifSha256": local["sha256"]})
    assert target.read_bytes() == b"refused"
    machine.ok({"op": "unpublish", "token": token, "key": "board/refused"})

    # A symlinked ancestor must not redirect the hard link out of the public
    # root (the provider opens every component with O_NOFOLLOW), and the
    # outside directory stays empty.
    escaped, _ = machine.ok({"op": "create", "token": token, "key": "escape/x"},
                            b"escaped")
    (public / "escape").symlink_to(outside)
    refused({"op": "publish", "token": token, "key": "escape/x",
             "ifSha256": escaped["sha256"]})
    assert not any(outside.iterdir()) and (public / "escape").is_symlink()
    assert machine.ok({"op": "get", "key": "escape/x"})[1] == b"escaped"
    (public / "escape").unlink()
    machine.ok({"op": "publish", "token": token, "key": "escape/x",
                "ifSha256": escaped["sha256"]})
    assert (public / "escape/x").read_bytes() == b"escaped"
    machine.ok({"op": "unpublish", "token": token, "key": "escape/x"})

    # A symlink at the exact destination is not a managed regular file: it is
    # never replaced, and its target is untouched.
    linked, _ = machine.ok({"op": "create", "token": token,
                            "key": "board/linked-dest"}, b"dest")
    victim = outside / "victim"
    victim.write_bytes(b"victim")
    (public / "board/linked-dest").symlink_to(victim)
    refused({"op": "publish", "token": token, "key": "board/linked-dest",
             "ifSha256": linked["sha256"]})
    assert victim.read_bytes() == b"victim"
    assert (public / "board/linked-dest").is_symlink()
    (public / "board/linked-dest").unlink()
    machine.ok({"op": "publish", "token": token, "key": "board/linked-dest",
                "ifSha256": linked["sha256"]})
    assert (public / "board/linked-dest").read_bytes() == b"dest"
    machine.ok({"op": "unpublish", "token": token, "key": "board/linked-dest"})

    # An unwritable output directory fails the rename after the pending
    # staging link exists: the refusal is definitive and that link is not
    # leaked. Withdrawal is refused the same way through a non-directory
    # public parent while the moved public tree and private object survive.
    kept, _ = machine.ok({"op": "create", "token": token, "key": "refuse/keep"},
                         b"keep")
    machine.ok({"op": "publish", "token": token, "key": "refuse/keep",
                "ifSha256": kept["sha256"]})
    fresh, _ = machine.ok({"op": "create", "token": token, "key": "refuse/new"},
                          b"new")
    (public / "refuse").chmod(0o555)
    try:
        refused({"op": "publish", "token": token, "key": "refuse/new",
                 "ifSha256": fresh["sha256"]})
        assert not list(stage.iterdir())
    finally:
        (public / "refuse").chmod(0o755)
    machine.ok({"op": "publish", "token": token, "key": "refuse/new",
                "ifSha256": fresh["sha256"]})
    assert (public / "refuse/new").read_bytes() == b"new"
    machine.ok({"op": "unpublish", "token": token, "key": "refuse/new"})
    (public / "refuse").rename(public / "refuse.real")
    (public / "refuse").symlink_to(outside)
    refused({"op": "unpublish", "token": token, "key": "refuse/keep"})
    assert (public / "refuse.real/keep").read_bytes() == b"keep"
    assert machine.ok({"op": "get", "key": "refuse/keep"})[1] == b"keep"
    (public / "refuse").unlink()
    (public / "refuse.real").rename(public / "refuse")
    machine.ok({"op": "unpublish", "token": token, "key": "refuse/keep"})
    assert not (public / "refuse/keep").exists()
    print("PASS: definitive publication refusals keep the private object and public tree intact, leak no staging link, and the identical request then succeeds",
          flush=True)


def publication_pin_contract(machine, token):
    # Publish selects one immutable version by comparing the supplied
    # SHA-256 with stored metadata; it never re-reads or copies the bytes and
    # never follows a later private replacement. The public path is therefore
    # the same inode as the selected version, a stale pin is a definitive
    # refusal that changes nothing, and withdrawal touches only the public
    # link. No compiled acceptance asserted any of this.
    versions = machine.root / "user/grant-service/versions"
    stage = machine.root / "stage"

    def version(key):
        with sqlite3.connect(machine.db) as db:
            return db.execute("SELECT version FROM objects WHERE key=?",
                              (key,)).fetchone()[0]

    first, _ = machine.ok({"op": "create", "token": token, "key": "pin/object"},
                          b"first")
    public = machine.root / "public/pin/object"
    machine.ok({"op": "publish", "token": token, "key": "pin/object",
                "ifSha256": first["sha256"]})
    v1 = version("pin/object")
    assert public.samefile(versions / v1), "public entry is not the selected inode"
    assert public.stat().st_nlink == 2, public.stat().st_nlink
    assert not list(stage.iterdir()), "publication leaked a staging link"
    inode = public.stat().st_ino

    # A private replacement creates a fresh inode and does not touch the
    # already published one.
    second, _ = machine.ok({"op": "modify", "token": token, "key": "pin/object"},
                           b"second")
    v2 = version("pin/object")
    assert v2 != v1
    assert public.stat().st_ino == inode and public.read_bytes() == b"first"

    # The old digest is no longer the selected metadata: a definitive
    # content_mismatch with no trailing data, and the public entry is intact.
    stale, trailing = machine.invoke({"op": "publish", "token": token,
                                      "key": "pin/object",
                                      "ifSha256": first["sha256"]})
    assert stale == {"v": 1, "ok": False, "error": "content_mismatch"}, stale
    assert trailing == b""
    assert public.stat().st_ino == inode and public.read_bytes() == b"first"
    assert not list(stage.iterdir()), "refused publication leaked a staging link"

    # Publishing the current digest moves the public entry to the new inode;
    # withdrawal removes only that link and leaves the private object.
    machine.ok({"op": "publish", "token": token, "key": "pin/object",
                "ifSha256": second["sha256"]})
    assert public.samefile(versions / v2) and public.read_bytes() == b"second"
    assert public.stat().st_ino != inode
    assert not list(stage.iterdir()), "publication leaked a staging link"
    machine.ok({"op": "unpublish", "token": token, "key": "pin/object"})
    assert not public.exists()
    assert machine.ok({"op": "get", "key": "pin/object"})[1] == b"second"
    assert (versions / v2).is_file()

    # Overlapping requests for one key do not fail each other, and none is
    # confirmed before the key is settled.
    publish = {"op": "publish", "token": token, "key": "pin/object",
               "ifSha256": second["sha256"]}
    withdraw = {"op": "unpublish", "token": token, "key": "pin/object"}
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
        for request in (publish, withdraw) * 5:
            list(pool.map(lambda _: machine.ok(request), range(4)))
            assert public.exists() == (request is publish)
            with sqlite3.connect(machine.db) as db:
                assert not db.execute("SELECT 1 FROM publication_pending").fetchone()
    machine.ok({"op": "delete", "token": token, "key": "pin/object"})
    print("PASS: publication pins one immutable version by metadata, refuses a stale pin without changing the public inode, and never byte-copies or follows a private replacement",
          flush=True)


def publication_withdrawal_contract(machine, token):
    # Unpublish is a publication-scope withdrawal, not a private-object
    # operation. The compiled guest must refuse malformed/unauthorized
    # requests the same way as publish, reject a missing or mismatched
    # publish precondition before any public change, and treat withdrawal as
    # idempotent even when no public entry or private source exists.
    def error(request, body=b""):
        header, trailing = machine.invoke(request, body)
        assert header["ok"] is False, (request, header, trailing)
        assert trailing == b"", (request, trailing)
        return header["error"]

    # Invalid key is rejected before authority or filesystem work.
    assert error({"op": "publish", "token": token, "key": "bad key",
                  "ifSha256": "0" * 64}) == "invalid_key"
    assert error({"op": "unpublish", "token": token, "key": "bad key"}) == "invalid_key"

    # Publish preconditions: malformed digest is refused before object
    # existence is consulted; a well-formed digest on a missing key is a
    # missing object; a wrong digest on an existing key is a mismatch.
    assert error({"op": "publish", "token": token, "key": "withdraw/missing",
                  "ifSha256": "xyz"}) == "invalid_precondition"
    assert error({"op": "publish", "token": token, "key": "withdraw/missing",
                  "ifSha256": "0" * 64}) == "object_not_found"
    created, _ = machine.ok({"op": "create", "token": token, "key": "withdraw/object"},
                            b"withdraw-me")
    assert error({"op": "publish", "token": token, "key": "withdraw/object",
                  "ifSha256": "xyz"}) == "invalid_precondition"
    assert error({"op": "publish", "token": token, "key": "withdraw/object",
                  "ifSha256": "0" * 64}) == "content_mismatch"
    public = machine.root / "public/withdraw/object"
    assert not public.exists()

    # A withdrawal with no public entry is a definitive no-op: it succeeds,
    # leaves the private object readable, and is repeatable.
    machine.ok({"op": "unpublish", "token": token, "key": "withdraw/object"})
    machine.ok({"op": "unpublish", "token": token, "key": "withdraw/object"})
    assert not public.exists()
    assert machine.ok({"op": "get", "key": "withdraw/object"})[1] == b"withdraw-me"

    # Publish/unpublish remain available for the same private version, and
    # withdrawal never deletes the private object.
    machine.ok({"op": "publish", "token": token, "key": "withdraw/object",
                "ifSha256": created["sha256"]})
    assert public.read_bytes() == b"withdraw-me"
    machine.ok({"op": "unpublish", "token": token, "key": "withdraw/object"})
    assert not public.exists()
    assert machine.ok({"op": "head", "key": "withdraw/object"})[0] == {
        "bytes": len(b"withdraw-me"), "sha256": created["sha256"]}

    # Withdrawal is source-free: after the private object is deleted, the
    # missing key still withdraws cleanly and publish reports the missing
    # object rather than a stale publication state.
    machine.ok({"op": "delete", "token": token, "key": "withdraw/object",
                "ifSha256": created["sha256"]})
    assert error({"op": "get", "key": "withdraw/object"}) == "object_not_found"
    machine.ok({"op": "unpublish", "token": token, "key": "withdraw/missing"})
    assert error({"op": "publish", "token": token, "key": "withdraw/object",
                  "ifSha256": created["sha256"]}) == "object_not_found"
    print("PASS: publication withdrawal is idempotent and source-free, while publish refuses malformed, missing or mismatched preconditions without changing public state",
          flush=True)


def authority_negatives(machine, token):
    # Every refusal below is the documented stable error for an unauthorized
    # or impossible request. The point is the real compiled guest: model
    # contract tests cannot cover the SQL authority and precondition checks.
    def error(request, body=b""):
        header, _ = machine.invoke(request, body)
        assert header["ok"] is False, header
        return header["error"]

    child_grant = machine.ok({"op": "delegate", "token": token,
                              "locations": "board/neg/*",
                              "operations": ["create", "modify", "delete", "list"],
                              "maxBytes": 5000, "maxObjects": 3})[0]
    child = machine.ok({"op": "issueToken", "id": child_grant["id"],
                        "token": child_grant["issuerToken"]})[0]["userToken"]
    # Malformed values are rejected before authority is consulted.
    assert error({"op": "create", "token": child, "key": "bad key"}, b"x") == "invalid_key"
    # A user token is required for object operations; an issuer token is not one.
    assert error({"op": "create", "token": "00" * 32, "key": "board/neg/a"}, b"x") == "invalid_grant_user_token"
    assert error({"op": "create", "token": child_grant["issuerToken"], "key": "board/neg/a"}, b"x") == "invalid_grant_user_token"
    # The grant's own location bounds every object and listing operation.
    for request in ({"op": "create", "token": child, "key": "board/other/a"},
                    {"op": "modify", "token": child, "key": "board/other/a"},
                    {"op": "delete", "token": child, "key": "board/other/a"}):
        body = b"" if request["op"] == "delete" else b"x"
        assert error(request, body) == "location_not_authorized"
    assert error({"op": "list", "token": child, "locations": "*"}) == "location_not_authorized"
    # Operations are independent: no write permission implies publication,
    # and a child without delegate cannot create a grant.
    assert error({"op": "publish", "token": child, "key": "board/neg/a",
                  "ifSha256": "0" * 64}) == "grant_operation_forbidden"
    assert error({"op": "delegate", "token": child, "locations": "board/neg/*",
                  "operations": ["create"], "maxBytes": 100,
                  "maxObjects": 1}) == "grant_operation_forbidden"
    # Credential operations need the exact issuer of the named grant.
    assert error({"op": "issueToken", "id": child_grant["id"],
                  "token": child}) == "invalid_grant_issuer_token"
    assert error({"op": "issueToken", "id": machine.grant_id,
                  "token": child_grant["issuerToken"]}) == "invalid_grant_issuer_token"
    assert error({"op": "revokeGrant", "id": child_grant["id"],
                  "token": child}) == "invalid_grant_issuer_token"
    assert error({"op": "revokeToken", "id": child_grant["id"], "userId": "00" * 16,
                  "token": child}) == "invalid_grant_issuer_token"
    assert error({"op": "revokeToken", "id": machine.grant_id, "userId": "00" * 16,
                  "token": child_grant["issuerToken"]}) == "invalid_grant_issuer_token"
    assert error({"op": "revokeToken", "id": child_grant["id"], "userId": "00" * 16,
                  "token": child_grant["issuerToken"]}) == "user_not_found"
    # Inspecting is limited to the grant that owns the presented user token.
    view, _ = machine.ok({"op": "inspect", "id": child_grant["id"], "token": child})
    assert view["id"] == child_grant["id"] and view["parent"] == machine.grant_id, view
    assert error({"op": "inspect", "id": machine.grant_id,
                  "token": child}) == "invalid_grant_user_token"
    # Object identity, preconditions and missing targets.
    first, _ = machine.ok({"op": "create", "token": child, "key": "board/neg/a"}, b"first")
    assert first["bytes"] == 5, first
    assert error({"op": "create", "token": child, "key": "board/neg/a"}, b"again") == "object_exists"
    assert error({"op": "get", "key": "board/neg/missing"}) == "object_not_found"
    assert error({"op": "head", "key": "board/neg/missing"}) == "object_not_found"
    assert error({"op": "get"}) == "invalid_request"
    assert error({"op": "head"}) == "invalid_request"
    assert error({"op": "get", "key": 1}) == "invalid_request"
    assert error({"op": "head", "key": None}) == "invalid_request"
    assert error({"op": "head", "key": "board/neg/a"}, b"trailing") == "invalid_request"
    assert error({"op": "modify", "token": child, "key": "board/neg/missing"}, b"x") == "object_not_found"
    assert error({"op": "delete", "token": child, "key": "board/neg/missing"}) == "object_not_found"
    assert error({"op": "modify", "token": child, "key": "board/neg/a",
                  "ifSha256": "0" * 64}, b"x") == "content_mismatch"
    assert error({"op": "delete", "token": child, "key": "board/neg/a",
                  "ifSha256": "0" * 64}) == "content_mismatch"
    assert error({"op": "modify", "token": child, "key": "board/neg/a",
                  "ifSha256": "xyz"}, b"x") == "invalid_precondition"
    assert error({"op": "delete", "token": child, "key": "board/neg/a",
                  "ifSha256": "xyz"}) == "invalid_precondition"
    # Malformed preconditions are refused before object existence; a
    # well-formed digest on a missing key is object_not_found (not mismatch).
    assert error({"op": "modify", "token": child, "key": "board/neg/missing",
                  "ifSha256": "xyz"}, b"x") == "invalid_precondition"
    assert error({"op": "delete", "token": child, "key": "board/neg/missing",
                  "ifSha256": "xyz"}) == "invalid_precondition"
    assert error({"op": "modify", "token": child, "key": "board/neg/missing",
                  "ifSha256": "0" * 64}, b"x") == "object_not_found"
    assert error({"op": "delete", "token": child, "key": "board/neg/missing",
                  "ifSha256": "0" * 64}) == "object_not_found"
    # An object cannot also be a directory.
    machine.ok({"op": "create", "token": child, "key": "board/neg/dir"}, b"d")
    assert error({"op": "create", "token": child, "key": "board/neg/dir/x"}, b"x") == "path_conflict"
    # The object quota refuses a new object but a delete is allowed at the
    # limit and frees capacity.
    machine.ok({"op": "create", "token": child, "key": "board/neg/b"}, b"b")
    assert error({"op": "create", "token": child, "key": "board/neg/c"}, b"c") == "grant_quota_exceeded"
    machine.ok({"op": "delete", "token": child, "key": "board/neg/dir"})
    machine.ok({"op": "create", "token": child, "key": "board/neg/c"}, b"c")
    # Listing is sorted, paginated and scoped.
    for request in ({"op": "list", "token": child, "locations": "board/neg/*", "limit": 0},
                    {"op": "list", "token": child, "locations": "board/neg/*", "limit": 1001},
                    {"op": "list", "token": child, "locations": "board/neg/*",
                     "after": "bad key"}):
        assert error(request) == "invalid_page"
    page, _ = machine.ok({"op": "list", "token": child, "locations": "board/neg/*", "limit": 2})
    assert page["keys"] == ["board/neg/a", "board/neg/b"], page
    assert page["next"] == "board/neg/b", page
    rest, _ = machine.ok({"op": "list", "token": child, "locations": "board/neg/*",
                          "limit": 2, "after": page["next"]})
    assert rest["keys"] == ["board/neg/c"] and "next" not in rest, rest
    # Malformed frames never reach policy.
    assert error({"op": "no-such-operation"}) == "invalid_request"
    assert error({"op": "create", "token": child, "key": "board/neg/z", "extra": 1}, b"x") == "invalid_request"
    assert error({"op": "get", "key": "board/neg/a"}, b"trailing") == "invalid_request"
    assert error({"op": "publish", "token": child, "key": "board/neg/a"}) == "invalid_request"
    # Delegation cannot enlarge its parent's location or operation set, and
    # still validates operations and limits.
    parent_grant = machine.ok({"op": "delegate", "token": token,
                               "locations": "board/neg/*",
                               "operations": ["delegate", "create"],
                               "maxBytes": 10000, "maxObjects": 5})[0]
    parent = machine.ok({"op": "issueToken", "id": parent_grant["id"],
                         "token": parent_grant["issuerToken"]})[0]["userToken"]
    base = {"op": "delegate", "token": parent, "locations": "board/neg/x*",
            "operations": ["create"], "maxBytes": 10, "maxObjects": 1}
    assert error(dict(base, locations="board/other/*")) == "location_not_authorized"
    assert error(dict(base, operations=["create", "modify"])) == "grant_operation_forbidden"
    assert error(dict(base, operations=["create", "create"])) == "invalid_operations"
    assert error(dict(base, maxBytes=0)) == "invalid_grant_limits"
    assert error(dict(base, locations="bad scope!")) == "invalid_locations"
    # The empty matcher means no keys: it is a valid vacuous subset, authorizes
    # no mutation and lists nothing.
    empty_grant = machine.ok({"op": "delegate", "token": token, "locations": "",
                              "operations": ["create", "list"],
                              "maxBytes": 100, "maxObjects": 1})[0]
    empty = machine.ok({"op": "issueToken", "id": empty_grant["id"],
                        "token": empty_grant["issuerToken"]})[0]["userToken"]
    empty_page, _ = machine.ok({"op": "list", "token": empty, "locations": ""})
    assert empty_page["keys"] == [] and "next" not in empty_page, empty_page
    assert error({"op": "create", "token": empty, "key": "board/neg/a"},
                 b"x") == "location_not_authorized"
    # Revoking one user token leaves the grant and its other user tokens intact.
    extra = machine.ok({"op": "issueToken", "id": child_grant["id"],
                        "token": child_grant["issuerToken"]})[0]
    machine.ok({"op": "revokeToken", "id": child_grant["id"],
                "userId": extra["userId"], "token": child_grant["issuerToken"]})
    assert error({"op": "create", "token": extra["userToken"],
                  "key": "board/neg/a"}, b"x") == "invalid_grant_user_token"
    machine.ok({"op": "list", "token": child, "locations": "board/neg/*"})
    machine.ok({"op": "delete", "token": token, "key": "board/neg/a"})
    machine.ok({"op": "delete", "token": token, "key": "board/neg/b"})
    machine.ok({"op": "delete", "token": token, "key": "board/neg/c"})
    print("PASS: compiled authority and precondition negatives return their stable errors", flush=True)


def unknown_grant_error_contract(machine, token):
    # Credential operations authenticate the named grant's issuer, so an
    # unknown grant id is grant_not_found before any token check. Inspect
    # authenticates a user token against the named grant and never reveals
    # whether an id exists. A revoked grant id behaves like an unknown one.
    def error(request, body=b""):
        header, _ = machine.invoke(request, body)
        assert header["ok"] is False, header
        return header["error"]

    def child(scope):
        grant = machine.ok({"op": "delegate", "token": token, "locations": scope,
                            "operations": ["create", "delegate"],
                            "maxBytes": 10000, "maxObjects": 5})[0]
        user = machine.ok({"op": "issueToken", "id": grant["id"],
                           "token": grant["issuerToken"]})[0]
        return grant, user

    first, first_user = child("unknown/first/*")
    second, second_user = child("unknown/second/*")
    unknown = "00" * 16
    # Grant existence is checked before the issuer token, so even an invalid
    # token gets grant_not_found rather than an invalid token error.
    for request in ({"op": "issueToken", "id": unknown, "token": machine.issuer},
                    {"op": "issueToken", "id": unknown, "token": "00" * 32},
                    {"op": "revokeGrant", "id": unknown, "token": machine.issuer},
                    {"op": "revokeToken", "id": unknown, "userId": "00" * 16,
                     "token": machine.issuer}):
        assert error(request) == "grant_not_found", request
    # Inspect never distinguishes a missing grant from a foreign one: only the
    # grant owning the presented user token can be inspected.
    assert error({"op": "inspect", "id": unknown,
                  "token": first_user["userToken"]}) == "invalid_grant_user_token"
    assert error({"op": "inspect", "id": first["id"],
                  "token": second_user["userToken"]}) == "invalid_grant_user_token"
    # A real credential id from another grant is user_not_found, and the
    # scoped delete leaves that grant's credential usable.
    assert error({"op": "revokeToken", "id": first["id"],
                  "userId": second_user["userId"],
                  "token": first["issuerToken"]}) == "user_not_found"
    machine.ok({"op": "create", "token": second_user["userToken"],
                "key": "unknown/second/alive"}, b"x")
    # A revoked grant id is indistinguishable from an id never issued.
    machine.ok({"op": "revokeGrant", "id": first["id"],
                "token": first["issuerToken"]})
    for request in ({"op": "issueToken", "id": first["id"],
                     "token": first["issuerToken"]},
                    {"op": "revokeGrant", "id": first["id"],
                     "token": first["issuerToken"]},
                    {"op": "revokeToken", "id": first["id"],
                     "userId": first_user["userId"],
                     "token": first["issuerToken"]}):
        assert error(request) == "grant_not_found", request
    print("PASS: unknown and revoked grant ids are grant_not_found for credential operations but invalid_grant_user_token for inspect, and a foreign credential id is user_not_found without cross-grant deletion", flush=True)


def envelope_version_contract(machine):
    # protocol.md: "The header is a JSON object. A request has v:1 and op".
    # The compiled guest checks that envelope before dispatching any op, but
    # no acceptance case sent a non-1 version: a guest that ignored v would
    # have passed every existing contract. A malformed envelope is a
    # definitive invalid_request, never a policy error or an unknown outcome.
    def send(payload):
        conn = http.client.HTTPConnection("127.0.0.1", machine.port, timeout=20)
        try:
            conn.request("POST", "/", machine.program + payload)
            response = conn.getresponse()
            raw = response.read()
            assert response.status == 200, (response.status, raw[:200])
            n, = struct.unpack("<I", raw[:4])
            return json.loads(raw[4:4+n]), raw[4+n:]
        finally:
            conn.close()

    def frame(header, body=b""):
        return struct.pack("<I", len(header)) + header + body

    def refused(header, body=b""):
        reply, trailing = send(frame(header, body))
        assert reply == {"v": 1, "ok": False, "error": "invalid_request"}, reply
        assert trailing == b"", trailing

    # Control: the documented envelope still reaches ordinary dispatch.
    reply, trailing = send(frame(b'{"v":1,"op":"vapid"}'))
    assert reply["v"] == 1 and reply["ok"] and "publicKey" in reply["result"], reply
    assert trailing == b""

    # v is mandatory and must be exactly the JSON integer 1. Strings,
    # booleans, floats and null are not the number 1.
    refused(b'{"op":"vapid"}')
    for version in (b'0', b'2', b'-1', b'"1"', b'true', b'1.0', b'null',
                    b'18446744073709551616'):
        refused(b'{"v":' + version + b',"op":"vapid"}')
    # The version gate precedes op dispatch and body handling for reads,
    # mutations and push ops alike.
    refused(b'{"v":2,"op":"vapid"}')
    refused(b'{"v":2,"op":"get","key":"board/any"}')
    refused(b'{"v":2,"op":"create","token":"00","key":"board/any"}', b"body")

    # The header must be one JSON object carrying the tagged request.
    for header in (b'[]', b'"x"', b'1', b'null', b'{', b'', b'{"v":1}'):
        refused(header)
    # A truncated inner frame is malformed too: neither a short header nor a
    # missing length prefix may be treated as an empty request.
    for payload in (struct.pack("<I", 100) + b'{"v":1', b'\x01\x00'):
        reply, trailing = send(payload)
        assert reply == {"v": 1, "ok": False, "error": "invalid_request"}, reply
        assert trailing == b"", trailing
    print("PASS: the compiled guest requires the documented v:1 request "
          "envelope and refuses every malformed header as invalid_request "
          "before dispatch", flush=True)


def request_payload_contract(machine, token):
    # protocol.md: "No payload bytes except the raw object value on
    # create/modify requests and successful get responses." Only get and head
    # ever received a trailing body, so a guest that ignored payload bytes on
    # any other non-body op (listing, mutation, publication, delegation,
    # credentials, push) would have passed the whole acceptance suite.
    def refuses(request):
        header, trailing = machine.invoke(request, b"payload")
        assert header == {"v": 1, "ok": False, "error": "invalid_request"}, (request, header)
        assert trailing == b"", (request, trailing)
        # The identical header without payload reaches dispatch and succeeds,
        # so the refusal above is the payload gate, not a malformed request.
        machine.ok(request)

    keys = {"p256dh": "BOSgwShlW5VWrH-RTshPslWh7iuBSNRsEIkMYOHcqbuZGwBOk4ZlGMVDLvlOSzV4fj6g8KcWQj7BYNXN118cOO8",
            "auth": "rOyFFbLca6PRkVq0KjHmKA"}
    grant = machine.ok({"op": "delegate", "token": token, "locations": "payload/*",
                        "operations": ["create", "modify", "delete", "list",
                                       "publish", "subscribe", "delegate"],
                        "maxBytes": 200000, "maxObjects": 10})[0]
    user = machine.ok({"op": "issueToken", "id": grant["id"],
                       "token": grant["issuerToken"]})[0]["userToken"]
    meta, _ = machine.ok({"op": "create", "token": user, "key": "payload/obj"}, b"value")
    refuses({"op": "get", "key": "payload/obj"})
    refuses({"op": "head", "key": "payload/obj"})
    refuses({"op": "list", "token": user, "locations": "payload/*"})
    refuses({"op": "inspect", "id": grant["id"], "token": user})
    refuses({"op": "vapid"})
    refuses({"op": "delegate", "token": user, "locations": "payload/x/*",
             "operations": ["create"], "maxBytes": 100, "maxObjects": 1})
    issued = machine.ok({"op": "issueToken", "id": grant["id"],
                         "token": grant["issuerToken"]})[0]
    refuses({"op": "revokeToken", "id": grant["id"], "userId": issued["userId"],
             "token": grant["issuerToken"]})
    disposable = machine.ok({"op": "delegate", "token": token,
                             "locations": "payload/disposable/*",
                             "operations": ["create"], "maxBytes": 100,
                             "maxObjects": 1})[0]
    refuses({"op": "revokeGrant", "id": disposable["id"],
             "token": disposable["issuerToken"]})
    subscription = machine.ok({"op": "subscribe", "token": user,
                               "locations": "payload/*",
                               "endpoint": "https://push.example.org/payload",
                               "keys": keys})[0]
    refuses({"op": "updateSubscription", "id": subscription["id"],
             "capability": subscription["capability"],
             "endpoint": "https://push.example.org/payload2"})
    refuses({"op": "unsubscribe", "id": subscription["id"],
             "capability": subscription["capability"]})
    refuses({"op": "publish", "token": user, "key": "payload/obj",
             "ifSha256": meta["sha256"]})
    refuses({"op": "unpublish", "token": user, "key": "payload/obj"})
    refuses({"op": "delete", "token": user, "key": "payload/obj"})
    print("PASS: payload bytes are refused as invalid_request on every "
          "operation that does not take an object body", flush=True)


def subscription_contract(machine, token):
    # The documented push-subscription contract runs through the compiled
    # guest: independent registrations, capability refresh, authority, quota
    # sponsorship, update/unsubscribe and grant-revocation cleanup. The
    # in-memory model tests cannot cover the SQL checks.
    # Disposable P-256 public keys; no delivery ever uses them.
    keys = {
        "p256dh": "BOSgwShlW5VWrH-RTshPslWh7iuBSNRsEIkMYOHcqbuZGwBOk4ZlGMVDLvlOSzV4fj6g8KcWQj7BYNXN118cOO8",
        "auth": "rOyFFbLca6PRkVq0KjHmKA",
    }
    other_keys = {
        "p256dh": "BA4UpaEQCMIhu79HpjI2WdCW2kYun4ExNLiLFdKt8LVftA7SdMg8btXhlnIr9cWE_eqUjfFWROP67LsQ3SegLO8",
        "auth": "A" * 22,
    }
    endpoint = "https://push.example.org/subscription"

    def error(request):
        header, _ = machine.invoke(request)
        assert header["ok"] is False, header
        return header["error"]

    def grant(locations, operations, max_bytes, max_objects):
        issued = machine.ok({"op": "delegate", "token": token, "locations": locations,
                             "operations": operations, "maxBytes": max_bytes,
                             "maxObjects": max_objects})[0]
        user = machine.ok({"op": "issueToken", "id": issued["id"],
                           "token": issued["issuerToken"]})[0]["userToken"]
        return issued, user

    parent, sub = grant("board/sub/*",
                        ["create", "modify", "delete", "subscribe", "list"],
                        200000, 10)
    # A registration without events defaults to all three mutation kinds.
    first = machine.ok({"op": "subscribe", "token": sub, "locations": "board/sub/*",
                        "endpoint": endpoint, "keys": keys})[0]
    assert first["deduped"] is False and first["id"] and first["capability"]
    usage = machine.ok({"op": "inspect", "id": parent["id"], "token": sub})[0]["usage"]
    assert usage["objects"] == 1, usage
    # Refreshing the identical endpoint/scope/events needs its capability,
    # deduplicates, rotates that capability and charges nothing again.
    refreshed = machine.ok({"op": "subscribe", "capability": first["capability"],
                            "locations": "board/sub/*", "endpoint": endpoint,
                            "keys": keys})[0]
    assert refreshed["id"] == first["id"] and refreshed["deduped"] is True
    assert refreshed["capability"] != first["capability"]
    assert machine.ok({"op": "inspect", "id": parent["id"], "token": sub})[0]["usage"] == usage
    assert error({"op": "unsubscribe", "id": first["id"],
                  "capability": first["capability"]}) == "invalid_capability"
    # The same endpoint has independent registrations per event set and scope.
    by_event = machine.ok({"op": "subscribe", "token": sub, "locations": "board/sub/*",
                           "events": ["delete"], "endpoint": endpoint, "keys": keys})[0]
    by_scope = machine.ok({"op": "subscribe", "token": sub, "locations": "board/sub/deep/*",
                           "endpoint": endpoint, "keys": keys})[0]
    assert len({first["id"], by_event["id"], by_scope["id"]}) == 3
    assert by_event["deduped"] is False and by_scope["deduped"] is False
    twin = machine.ok({"op": "subscribe", "token": sub, "locations": "board/sub/*",
                       "endpoint": "https://push.example.org/twin", "keys": keys})[0]
    assert machine.ok({"op": "inspect", "id": parent["id"], "token": sub})[0]["usage"]["objects"] == 4
    # Invalid endpoint, keys, events and scope are rejected before authority.
    for bad in ({"endpoint": "http://push.example.org/x"},
                {"endpoint": "https://127.0.0.1/x"},
                {"endpoint": "https://push.example.org/x", "keys": {"p256dh": "bad", "auth": keys["auth"]}},
                {"endpoint": "https://push.example.org/x", "keys": {"p256dh": keys["p256dh"], "auth": "bad"}},
                {"endpoint": "https://push.example.org/x", "events": []},
                {"endpoint": "https://push.example.org/x", "events": ["create", "create"]},
                {"endpoint": "https://push.example.org/x", "events": ["bogus"]},
                {"endpoint": "https://push.example.org/x", "locations": "bad scope!"}):
        assert error({"op": "subscribe", "token": sub, "locations": "board/sub/*",
                      "keys": keys, **bad}) == "invalid_subscription"
    # Event shape is decoded before semantic validation: a wrong-typed value
    # or item is invalid_request, not invalid_subscription.
    for bad_events in ("create", [None], [1]):
        assert error({"op": "subscribe", "token": sub, "locations": "board/sub/*",
                      "endpoint": "https://push.example.org/x", "keys": keys,
                      "events": bad_events}) == "invalid_request", bad_events
    # Subscribe required endpoint/keys shape: missing or wrong-typed
    # endpoint/keys or missing/wrong-typed keys.p256dh/auth is
    # invalid_request (decode), not invalid_subscription.
    for bad in ({"op": "subscribe", "token": sub, "locations": "board/sub/*",
                 "keys": keys},
                {"op": "subscribe", "token": sub, "locations": "board/sub/*",
                 "endpoint": 1, "keys": keys},
                {"op": "subscribe", "token": sub, "locations": "board/sub/*",
                 "endpoint": None, "keys": keys},
                {"op": "subscribe", "token": sub, "locations": "board/sub/*",
                 "endpoint": endpoint},
                {"op": "subscribe", "token": sub, "locations": "board/sub/*",
                 "endpoint": endpoint, "keys": "bad"},
                {"op": "subscribe", "token": sub, "locations": "board/sub/*",
                 "endpoint": endpoint, "keys": 1},
                {"op": "subscribe", "token": sub, "locations": "board/sub/*",
                 "endpoint": endpoint, "keys": {"auth": keys["auth"]}},
                {"op": "subscribe", "token": sub, "locations": "board/sub/*",
                 "endpoint": endpoint, "keys": {"p256dh": 1, "auth": keys["auth"]}},
                {"op": "subscribe", "token": sub, "locations": "board/sub/*",
                 "endpoint": endpoint, "keys": {"p256dh": keys["p256dh"]}},
                {"op": "subscribe", "token": sub, "locations": "board/sub/*",
                 "endpoint": endpoint, "keys": {"p256dh": keys["p256dh"], "auth": 1}}):
        assert error(bad) == "invalid_request", bad
    # Subscribe required token/locations shape: wrong-typed token
    # (non-null; null is treated as absent and follows the semantic
    # grant_user_token_required path already pinned) and missing or
    # wrong-typed locations are invalid_request (decode), not semantic.
    for bad in ({"op": "subscribe", "token": 1, "locations": "board/sub/*",
                 "endpoint": endpoint, "keys": keys},
                {"op": "subscribe", "token": True, "locations": "board/sub/*",
                 "endpoint": endpoint, "keys": keys},
                {"op": "subscribe", "token": ["x"], "locations": "board/sub/*",
                 "endpoint": endpoint, "keys": keys},
                {"op": "subscribe", "token": {}, "locations": "board/sub/*",
                 "endpoint": endpoint, "keys": keys},
                {"op": "subscribe", "token": sub,
                 "endpoint": endpoint, "keys": keys},
                {"op": "subscribe", "token": sub, "locations": 1,
                 "endpoint": endpoint, "keys": keys},
                {"op": "subscribe", "token": sub, "locations": None,
                 "endpoint": endpoint, "keys": keys},
                {"op": "subscribe", "token": sub, "locations": True,
                 "endpoint": endpoint, "keys": keys},
                {"op": "subscribe", "token": sub, "locations": ["board/sub/*"],
                 "endpoint": endpoint, "keys": keys},
                {"op": "subscribe", "token": sub, "locations": {},
                 "endpoint": endpoint, "keys": keys}):
        assert error(bad) == "invalid_request", bad
    # Subscribe capability shape: wrong-typed capability (non-null) is
    # invalid_request (decode). null is treated as absent (semantic
    # refresh/new-registration path, not a shape error) and missing
    # capability is the semantic path already pinned below.
    for bad in ({"op": "subscribe", "capability": 1, "locations": "board/sub/*",
                 "endpoint": endpoint, "keys": keys},
                {"op": "subscribe", "capability": True, "locations": "board/sub/*",
                 "endpoint": endpoint, "keys": keys},
                {"op": "subscribe", "capability": ["x"], "locations": "board/sub/*",
                 "endpoint": endpoint, "keys": keys},
                {"op": "subscribe", "capability": {}, "locations": "board/sub/*",
                 "endpoint": endpoint, "keys": keys}):
        assert error(bad) == "invalid_request", bad
    # An existing registration requires its capability, never a grant token.
    assert error({"op": "subscribe", "token": sub, "locations": "board/sub/*",
                  "endpoint": endpoint, "keys": keys}) == "capability_required"
    assert error({"op": "subscribe", "capability": "not-the-capability",
                  "locations": "board/sub/*", "endpoint": endpoint,
                  "keys": keys}) == "invalid_capability"
    # A capability refresh applies only to the identical endpoint/scope/events
    # identity. A non-identical request is a new registration, so a capability
    # alone (no user token) is rejected as grant_user_token_required rather than
    # capability_required or invalid_capability.
    for mismatch in (
        {"locations": "board/other/*", "endpoint": endpoint, "keys": keys},
        {"locations": "board/sub/*", "endpoint": "https://push.example.org/other", "keys": keys},
        {"locations": "board/sub/*", "endpoint": endpoint, "keys": keys, "events": ["create"]},
    ):
        assert error({"op": "subscribe", "capability": refreshed["capability"],
                      **mismatch}) == "grant_user_token_required", mismatch
    # A new registration needs a user token with the subscribe operation and
    # a scope that is a subset of the grant's locations.
    fresh = {"op": "subscribe", "locations": "board/sub/new",
             "endpoint": "https://push.example.org/new", "keys": keys}
    assert error(fresh) == "grant_user_token_required"
    assert error(dict(fresh, token=parent["issuerToken"])) == "invalid_grant_user_token"
    plain, plain_token = grant("board/sub/plain/*", ["create"], 10000, 2)
    assert error(dict(fresh, token=plain_token)) == "grant_operation_forbidden"
    assert error(dict(fresh, token=sub, locations="board/*")) == "location_not_authorized"
    # A sponsored subscription charges 4096 bytes and one object to the
    # creating grant and its ancestors, and release on unsubscribe.
    tight, tight_token = grant("board/tight/*", ["create", "subscribe"], 5000, 2)
    assert error(dict(fresh, token=tight_token, locations="board/tight/*")) == "grant_quota_exceeded"
    one, one_token = grant("board/one/*", ["create", "subscribe"], 100000, 1)
    sponsored = machine.ok({"op": "subscribe", "token": one_token,
                            "locations": "board/one/*",
                            "endpoint": "https://push.example.org/one", "keys": keys})[0]
    assert error({"op": "create", "token": one_token, "key": "board/one/a"}) == "grant_quota_exceeded"
    machine.ok({"op": "unsubscribe", "id": sponsored["id"],
                "capability": sponsored["capability"]})
    machine.ok({"op": "create", "token": one_token, "key": "board/one/a"}, b"a")
    # Updates need the capability, change only endpoint/keys, and keep the
    # endpoint unique per scope and event set.
    cap = refreshed["capability"]
    assert error({"op": "updateSubscription", "id": first["id"],
                  "capability": cap}) == "nothing_to_update"
    assert error({"op": "updateSubscription", "id": first["id"], "capability": cap,
                  "endpoint": "http://push.example.org/x"}) == "invalid_subscription"
    assert error({"op": "updateSubscription", "id": first["id"], "capability": cap,
                  "endpoint": "https://push.example.org/twin"}) == "endpoint_in_use"
    assert error({"op": "updateSubscription", "id": "unknown", "capability": cap,
                  "endpoint": "https://push.example.org/x"}) == "not_found"
    assert error({"op": "updateSubscription", "id": first["id"], "capability": "wrong",
                  "endpoint": "https://push.example.org/x"}) == "invalid_capability"
    assert error({"op": "updateSubscription", "id": first["id"], "capability": cap,
                  "endpoint": "https://push.example.org/x",
                  "locations": "board/sub/*"}) == "invalid_request"
    assert error({"op": "updateSubscription", "id": first["id"], "capability": cap,
                  "endpoint": "https://127.0.0.1/x"}) == "invalid_subscription"
    assert error({"op": "updateSubscription", "id": first["id"], "capability": cap,
                  "keys": {"p256dh": "bad", "auth": keys["auth"]}}) == "invalid_subscription"
    assert error({"op": "updateSubscription", "id": first["id"], "capability": cap,
                  "keys": {"p256dh": keys["p256dh"], "auth": "bad"}}) == "invalid_subscription"
    # Unknown request fields are rejected as invalid_request (not silently
    # ignored) on subscribe, updateSubscription and unsubscribe.
    assert error({"op": "subscribe", "token": sub, "locations": "board/sub/*",
                  "endpoint": "https://push.example.org/extra",
                  "keys": keys, "extra": 1}) == "invalid_request"
    assert error({"op": "subscribe", "token": sub, "locations": "board/sub/*",
                  "endpoint": "https://push.example.org/extra",
                  "keys": {"p256dh": keys["p256dh"], "auth": keys["auth"],
                           "x": "y"}}) == "invalid_request"
    assert error({"op": "updateSubscription", "id": first["id"], "capability": cap,
                  "endpoint": "https://push.example.org/moved", "foo": 1}) == "invalid_request"
    assert error({"op": "updateSubscription", "id": first["id"], "capability": cap,
                  "keys": {"p256dh": keys["p256dh"], "auth": keys["auth"],
                           "x": "y"}}) == "invalid_request"
    assert error({"op": "unsubscribe", "id": first["id"],
                  "capability": cap, "extra": 1}) == "invalid_request"
    # UpdateSubscription required-field shape: missing, null, or wrong-typed
    # id/capability is invalid_request (decode), not a semantic
    # capability/id lookup. Null and other wrong types (int/bool/array/object)
    # are all shape-rejected.
    for bad in ({"op": "updateSubscription", "capability": cap,
                 "endpoint": "https://push.example.org/x"},
                {"op": "updateSubscription", "id": first["id"],
                 "endpoint": "https://push.example.org/x"},
                {"op": "updateSubscription", "id": None, "capability": cap,
                 "endpoint": "https://push.example.org/x"},
                {"op": "updateSubscription", "id": first["id"], "capability": None,
                 "endpoint": "https://push.example.org/x"},
                {"op": "updateSubscription", "id": 1, "capability": cap,
                 "endpoint": "https://push.example.org/x"},
                {"op": "updateSubscription", "id": True, "capability": cap,
                 "endpoint": "https://push.example.org/x"},
                {"op": "updateSubscription", "id": ["x"], "capability": cap,
                 "endpoint": "https://push.example.org/x"},
                {"op": "updateSubscription", "id": {"a": 1}, "capability": cap,
                 "endpoint": "https://push.example.org/x"},
                {"op": "updateSubscription", "id": first["id"], "capability": 1,
                 "endpoint": "https://push.example.org/x"},
                {"op": "updateSubscription", "id": first["id"], "capability": True,
                 "endpoint": "https://push.example.org/x"},
                {"op": "updateSubscription", "id": first["id"], "capability": ["x"],
                 "endpoint": "https://push.example.org/x"},
                {"op": "updateSubscription", "id": first["id"], "capability": {"a": 1},
                 "endpoint": "https://push.example.org/x"}):
        assert error(bad) == "invalid_request", bad

    # UpdateSubscription optional-field shape: wrong-typed endpoint/keys or
    # missing/wrong-typed keys inner fields is invalid_request (decode), not
    # invalid_subscription or nothing_to_update.
    for bad in ({"op": "updateSubscription", "id": first["id"], "capability": cap,
                 "endpoint": 1},
                {"op": "updateSubscription", "id": first["id"], "capability": cap,
                 "keys": "bad"},
                {"op": "updateSubscription", "id": first["id"], "capability": cap,
                 "keys": 1},
                {"op": "updateSubscription", "id": first["id"], "capability": cap,
                 "keys": {"auth": keys["auth"]}},
                {"op": "updateSubscription", "id": first["id"], "capability": cap,
                 "keys": {"p256dh": 1, "auth": keys["auth"]}},
                {"op": "updateSubscription", "id": first["id"], "capability": cap,
                 "keys": {"p256dh": keys["p256dh"]}},
                {"op": "updateSubscription", "id": first["id"], "capability": cap,
                 "keys": {"p256dh": keys["p256dh"], "auth": 1}}):
        assert error(bad) == "invalid_request", bad
    # Optional endpoint/keys are Option fields, so JSON null is the same as
    # absent - unlike the required id/capability, where null is invalid_request.
    # "Updating a subscription must include endpoint or keys (or both)": two
    # nulls (like both absent) are nothing_to_update, while one null must not
    # suppress the other present field. Capability/id authority is checked
    # first, so it wins over the nothing_to_update decision.
    for request in (
        {"op": "updateSubscription", "id": first["id"], "capability": cap,
         "endpoint": None},
        {"op": "updateSubscription", "id": first["id"], "capability": cap,
         "keys": None},
        {"op": "updateSubscription", "id": first["id"], "capability": cap,
         "endpoint": None, "keys": None},
    ):
        assert error(request) == "nothing_to_update", request
    assert error({"op": "updateSubscription", "id": first["id"], "capability": cap,
                  "endpoint": None,
                  "keys": {"p256dh": "bad", "auth": keys["auth"]}}) == "invalid_subscription"
    assert error({"op": "updateSubscription", "id": first["id"], "capability": cap,
                  "endpoint": "http://push.example.org/x",
                  "keys": None}) == "invalid_subscription"
    assert error({"op": "updateSubscription", "id": first["id"],
                  "capability": "wrong", "endpoint": None}) == "invalid_capability"
    assert error({"op": "updateSubscription", "id": "unknown", "capability": cap,
                  "keys": None}) == "not_found"
    # A null field is absent, not empty: the other present field still updates.
    machine.ok({"op": "updateSubscription", "id": first["id"], "capability": cap,
                "endpoint": None, "keys": other_keys})
    machine.ok({"op": "updateSubscription", "id": first["id"], "capability": cap,
                "endpoint": "https://push.example.org/null-moved", "keys": None})
    # Unsubscribe required-field shape: missing, null, or wrong-typed id/capability
    # is invalid_request (decode), not a semantic capability/id lookup.
    # Null and other wrong types (int/bool/array/object) are all shape-rejected.
    for bad in ({"op": "unsubscribe", "capability": cap},
                {"op": "unsubscribe", "id": first["id"]},
                {"op": "unsubscribe", "id": None, "capability": cap},
                {"op": "unsubscribe", "id": first["id"], "capability": None},
                {"op": "unsubscribe", "id": 1, "capability": cap},
                {"op": "unsubscribe", "id": True, "capability": cap},
                {"op": "unsubscribe", "id": ["x"], "capability": cap},
                {"op": "unsubscribe", "id": {"a": 1}, "capability": cap},
                {"op": "unsubscribe", "id": first["id"], "capability": 1},
                {"op": "unsubscribe", "id": first["id"], "capability": True},
                {"op": "unsubscribe", "id": first["id"], "capability": ["x"]},
                {"op": "unsubscribe", "id": first["id"], "capability": {"a": 1}}):
        assert error(bad) == "invalid_request", bad
    machine.ok({"op": "updateSubscription", "id": first["id"], "capability": cap,
                "endpoint": "https://push.example.org/moved"})
    machine.ok({"op": "updateSubscription", "id": first["id"], "capability": cap,
                "keys": other_keys})
    assert error({"op": "unsubscribe", "id": first["id"],
                  "capability": "wrong"}) == "invalid_capability"
    machine.ok({"op": "unsubscribe", "id": first["id"], "capability": cap})
    assert error({"op": "unsubscribe", "id": first["id"],
                  "capability": cap}) == "not_found"
    after = machine.ok({"op": "inspect", "id": parent["id"], "token": sub})[0]["usage"]
    assert after["objects"] == 3, after
    # Revoking the sponsoring grant removes its subscriptions.
    doomed, doomed_token = grant("board/sub/doomed/*", ["subscribe"], 20000, 2)
    orphan = machine.ok({"op": "subscribe", "token": doomed_token,
                         "locations": "board/sub/doomed/*",
                         "endpoint": "https://push.example.org/doomed", "keys": keys})[0]
    machine.ok({"op": "revokeGrant", "id": doomed["id"], "token": doomed["issuerToken"]})
    assert error({"op": "updateSubscription", "id": orphan["id"],
                  "capability": orphan["capability"],
                  "endpoint": "https://push.example.org/gone"}) == "not_found"
    assert error({"op": "unsubscribe", "id": orphan["id"],
                  "capability": orphan["capability"]}) == "not_found"
    # The durable outbox is the observable side of scope/event matching and
    # coalescing: only matching mutations enqueue, and repeats keep one entry.
    watched = machine.ok({"op": "subscribe", "token": sub,
                          "locations": "board/sub/out/*", "events": ["create"],
                          "endpoint": "https://push.example.org/out",
                          "keys": keys})[0]

    def pending(subscription):
        with sqlite3.connect(machine.db) as db:
            return db.execute("SELECT count(*) FROM outbox WHERE subscription=?",
                              (subscription,)).fetchone()[0]

    assert pending(watched["id"]) == 0 and pending(by_event["id"]) == 0
    machine.ok({"op": "create", "token": sub, "key": "board/sub/out/a"}, b"a")
    assert pending(watched["id"]) == 1
    machine.ok({"op": "create", "token": sub, "key": "board/sub/out/b"}, b"b")
    assert pending(watched["id"]) == 1
    machine.ok({"op": "modify", "token": sub, "key": "board/sub/out/a"}, b"a2")
    assert pending(watched["id"]) == 1
    machine.ok({"op": "delete", "token": sub, "key": "board/sub/out/a"})
    assert pending(watched["id"]) == 1
    assert pending(by_event["id"]) == 1
    machine.ok({"op": "create", "token": sub, "key": "board/sub/elsewhere"}, b"n")
    assert pending(watched["id"]) == 1
    print("PASS: compiled subscription contract: refresh, authority, quota, update, revoke and matching",
          flush=True)


def quota_accounting(machine, token):
    # Budgets are checked against the acting grant and every ancestor, and a
    # replacement is checked with the previous object logically removed. The
    # SQL usage view and triggers implement this; the compiled guest is what a
    # client actually reaches.
    def grant(parent, locations, operations, max_bytes, max_objects):
        issued = machine.ok({"op": "delegate", "token": parent,
                             "locations": locations, "operations": operations,
                             "maxBytes": max_bytes, "maxObjects": max_objects})[0]
        user = machine.ok({"op": "issueToken", "id": issued["id"],
                           "token": issued["issuerToken"]})[0]["userToken"]
        return issued, user

    def error(request, body=b""):
        header, _ = machine.invoke(request, body)
        assert header["ok"] is False, header
        return header["error"]

    def staging_is_clean():
        with sqlite3.connect(machine.db) as db:
            assert db.execute("SELECT bytes,uploads FROM staging_budget").fetchone() == (0, 0)

    # A roomy child is still bounded by its ancestor: the second 1000-byte
    # object fits the child's own 100000-byte limit but not the parent's 6000.
    parent, parent_token = grant(token, "board/quota/*", ["delegate", "create", "delete"],
                                 6000, 5)
    child, child_token = grant(parent_token, "board/quota/c/*",
                               ["create", "delete"], 100000, 5)
    machine.ok({"op": "create", "token": child_token, "key": "board/quota/c/a"}, b"a" * 1000)
    assert error({"op": "create", "token": child_token, "key": "board/quota/c/b"},
                 b"b" * 1000) == "grant_quota_exceeded"
    # The refusal left neither an object nor a staging reservation behind.
    assert machine.ok({"op": "inspect", "id": child["id"],
                       "token": child_token})[0]["usage"] == {"bytes": 1512 + 2048, "objects": 1}
    staging_is_clean()
    # A delete is allowed and frees the ancestor's capacity.
    machine.ok({"op": "delete", "token": child_token, "key": "board/quota/c/a"})
    machine.ok({"op": "create", "token": child_token, "key": "board/quota/c/b"}, b"b" * 1000)

    # A replacement is charged for the new object, never the sum: 4400 bytes
    # fit in 7000 only because the 4000-byte predecessor is logically removed.
    roomy, roomy_token = grant(token, "board/quota/r/*",
                               ["create", "modify", "delete"], 7000, 2)
    machine.ok({"op": "create", "token": roomy_token, "key": "board/quota/r/k"}, b"a" * 4000)
    machine.ok({"op": "modify", "token": roomy_token, "key": "board/quota/r/k"}, b"b" * 4400)
    assert error({"op": "modify", "token": roomy_token, "key": "board/quota/r/k"},
                 b"c" * 4600) == "grant_quota_exceeded"
    # The refused replacement is atomic: the old bytes and usage remain.
    assert machine.ok({"op": "get", "key": "board/quota/r/k"})[1] == b"b" * 4400
    assert machine.ok({"op": "inspect", "id": roomy["id"],
                       "token": roomy_token})[0]["usage"] == {"bytes": 4400 + 512 + 2048,
                                                              "objects": 1}
    staging_is_clean()
    machine.ok({"op": "delete", "token": roomy_token, "key": "board/quota/r/k"})
    assert machine.ok({"op": "inspect", "id": roomy["id"],
                       "token": roomy_token})[0]["usage"] == {"bytes": 2048, "objects": 0}
    print("PASS: compiled quota accounting: ancestor limits, replacement, refusal atomicity and release",
          flush=True)


def capacity_tree_contract(machine, token):
    # The normative accounting is per grant: 2048 bytes for every grant in the
    # inclusive descendant tree, 128 for every extra user token, and object
    # bytes for every matching object regardless of which grant created it.
    # Limits are checked only on the acting grant and its ancestors. The
    # in-memory model tests cover the arithmetic; the SQL usage view, triggers
    # and ancestor join are a separate implementation, so pin them through the
    # compiled guest.
    def grant(parent, locations, operations, max_bytes, max_objects):
        issued = machine.ok({"op": "delegate", "token": parent,
                             "locations": locations, "operations": operations,
                             "maxBytes": max_bytes, "maxObjects": max_objects})[0]
        user = machine.ok({"op": "issueToken", "id": issued["id"],
                           "token": issued["issuerToken"]})[0]["userToken"]
        return issued, user

    def usage(grant_id, grant_token):
        return machine.ok({"op": "inspect", "id": grant_id,
                           "token": grant_token})[0]["usage"]

    def error(request, body=b""):
        header, _ = machine.invoke(request, body)
        assert header["ok"] is False, header
        return header["error"]

    parent, parent_token = grant(token, "board/metaq/*",
                                 ["delegate", "create", "delete"],
                                 2048 * 2 + 128, 100)
    assert usage(parent["id"], parent_token) == {"bytes": 2048, "objects": 0}
    child, child_token = grant(parent_token, "board/metaq/c/*",
                               ["delegate", "create", "delete"], 1_000_000, 100)
    assert usage(parent["id"], parent_token) == {"bytes": 4096, "objects": 0}
    assert usage(child["id"], child_token) == {"bytes": 2048, "objects": 0}
    # The first extra user token fits the remaining 128 bytes exactly.
    extra = machine.ok({"op": "issueToken", "id": child["id"],
                        "token": child["issuerToken"]})[0]
    assert usage(parent["id"], parent_token) == {"bytes": 4224, "objects": 0}
    # A second one, or one more grant record, is refused by the ancestor.
    assert error({"op": "issueToken", "id": child["id"],
                  "token": child["issuerToken"]}) == "grant_quota_exceeded"
    assert error({"op": "delegate", "token": child_token,
                  "locations": "board/metaq/c/*", "operations": ["create"],
                  "maxBytes": 10, "maxObjects": 1}) == "grant_quota_exceeded"
    machine.ok({"op": "revokeToken", "id": child["id"],
                "userId": extra["userId"], "token": child["issuerToken"]})
    assert usage(parent["id"], parent_token) == {"bytes": 4096, "objects": 0}

    # Two independent grants with overlapping matchers share the matching
    # object usage, but neither one's limits can veto the other's writes.
    tight, tight_token = grant(token, "board/overlap/*",
                               ["create", "delete"], 2600, 1)
    roomy, roomy_token = grant(token, "board/overlap/s/*",
                               ["create", "delete"], 4000, 10)
    machine.ok({"op": "create", "token": roomy_token,
                "key": "board/overlap/s/a"}, b"a" * 10)
    assert usage(tight["id"], tight_token) == {"bytes": 2048 + 512 + 10,
                                              "objects": 1}
    # tight is over both limits after this second write through the unrelated
    # roomy grant, which must still succeed.
    machine.ok({"op": "create", "token": roomy_token,
                "key": "board/overlap/s/b"}, b"b" * 10)
    assert usage(tight["id"], tight_token) == {"bytes": 2048 + 2 * (512 + 10),
                                              "objects": 2}
    assert error({"op": "create", "token": tight_token,
                  "key": "board/overlap/s/c"}, b"c") == "grant_quota_exceeded"
    # Releasing the objects restores tight's own headroom for its own write.
    machine.ok({"op": "delete", "token": roomy_token, "key": "board/overlap/s/a"})
    machine.ok({"op": "delete", "token": roomy_token, "key": "board/overlap/s/b"})
    assert usage(tight["id"], tight_token) == {"bytes": 2048, "objects": 0}
    machine.ok({"op": "create", "token": tight_token,
                "key": "board/overlap/s/c"}, b"c" * 10)
    assert usage(tight["id"], tight_token) == {"bytes": 2048 + 512 + 10,
                                              "objects": 1}
    machine.ok({"op": "delete", "token": tight_token, "key": "board/overlap/s/c"})
    print("PASS: compiled capacity accounting charges grant metadata and extra credentials, and overlapping grants share usage without sharing limits",
          flush=True)


def inspect_result_contract(machine, token):
    # protocol.md documents the complete inspect result: id, parent,
    # locations, operations, maxBytes, maxObjects, userCount and
    # usage:{bytes,objects}. Other contracts use inspect indirectly for
    # authority and accounting; this pins the documented surface itself:
    # exactly those fields (no extras), delegated values echoed back,
    # parent identity, and userCount as the grant's own user credentials.
    def view(grant_id, grant_token):
        result, data = machine.ok({"op": "inspect", "id": grant_id,
                                   "token": grant_token})
        assert data == b"", data
        assert isinstance(result, dict), result
        assert set(result) == {"id", "parent", "locations", "operations",
                               "maxBytes", "maxObjects", "userCount",
                               "usage"}, result
        assert set(result["usage"]) == {"bytes", "objects"}, result
        return result

    def usage_row(grant_id):
        with sqlite3.connect(machine.db) as db:
            bytes_, objects = db.execute(
                "SELECT bytes,objects FROM grant_usage WHERE id=?",
                (grant_id,)).fetchone()
        return {"bytes": bytes_, "objects": objects}

    root = view(machine.grant_id, token)
    assert root["id"] == machine.grant_id, root
    assert root["parent"] is None, root
    assert root["locations"] == "*", root
    # The root grant carries every operation; a new operation must update
    # this acceptance explicitly rather than silently widen root authority.
    assert set(root["operations"]) == {"create", "modify", "delete", "list",
                                       "delegate", "subscribe", "publish"}, root
    assert root["maxBytes"] is None and root["maxObjects"] is None, root
    assert root["userCount"] == 1, root
    assert root["usage"] == usage_row(machine.grant_id), root

    child = machine.ok({"op": "delegate", "token": token,
                        "locations": "board/inspect/*",
                        "operations": ["create", "list"],
                        "maxBytes": 12345, "maxObjects": 7})[0]
    child_user = machine.ok({"op": "issueToken", "id": child["id"],
                             "token": child["issuerToken"]})[0]["userToken"]
    delegated = view(child["id"], child_user)
    assert delegated["id"] == child["id"], delegated
    assert delegated["parent"] == machine.grant_id, delegated
    assert delegated["locations"] == child["locations"] == "board/inspect/*", delegated
    assert delegated["operations"] == child["operations"], delegated
    assert set(delegated["operations"]) == {"create", "list"}, delegated
    assert delegated["maxBytes"] == child["maxBytes"] == 12345, delegated
    assert delegated["maxObjects"] == child["maxObjects"] == 7, delegated
    assert delegated["userCount"] == 1, delegated
    assert delegated["usage"] == usage_row(child["id"]), delegated

    # userCount is this grant's own credentials, not its subtree: a user
    # token on the child does not change the root count.
    assert view(machine.grant_id, token)["userCount"] == 1
    extra = machine.ok({"op": "issueToken", "id": child["id"],
                        "token": child["issuerToken"]})[0]
    with_extra = view(child["id"], child_user)
    assert with_extra["userCount"] == 2, with_extra
    assert with_extra["usage"] == usage_row(child["id"]), with_extra
    assert with_extra["usage"]["bytes"] > delegated["usage"]["bytes"]
    machine.ok({"op": "revokeToken", "id": child["id"],
                "userId": extra["userId"], "token": child["issuerToken"]})
    after_revoke = view(child["id"], child_user)
    assert after_revoke["userCount"] == 1, after_revoke
    assert after_revoke["usage"] == delegated["usage"], after_revoke

    # The same view reports object accounting after an ordinary create; the
    # exact arithmetic stays capacity_tree_contract's subject.
    machine.ok({"op": "create", "token": child_user, "key": "board/inspect/a"},
               b"a" * 1000)
    with_object = view(child["id"], child_user)
    assert with_object["usage"] == usage_row(child["id"]), with_object
    assert with_object["usage"]["objects"] == 1, with_object
    print("PASS: compiled inspect result is exactly the documented fields with delegated values, parent identity and direct-credential userCount",
          flush=True)


def vapid_contract(machine, token):
    # protocol.md documents vapid with no header fields and result
    # publicKey. The rest of the suite only compares vapid with itself across
    # restart; this pins the exact result surface, the configured key, and
    # the serde unit-variant tolerance for extra fields (no authority
    # effect), against a struct variant that refuses the same extra field.
    def get(request):
        result, data = machine.ok(request)
        assert data == b"", data
        assert isinstance(result, dict), result
        assert set(result) == {"publicKey"}, result
        return result["publicKey"]

    key = get({"op": "vapid"})
    with sqlite3.connect(machine.db) as db:
        stored, = db.execute(
            "SELECT vapid_public FROM push_config WHERE singleton=1").fetchone()
    assert key == stored, (key, stored)
    raw = base64.urlsafe_b64decode(key + "=" * (-len(key) % 4))
    assert len(raw) == 65 and raw[0] == 4, (len(raw), raw[:1])
    # Uncompressed point must satisfy y^2 = x^3 - 3x + b over P-256.
    p = 0xffffffff00000001000000000000000000000000ffffffffffffffffffffffff
    x = int.from_bytes(raw[1:33], "big")
    y = int.from_bytes(raw[33:], "big")
    b = 0x5ac635d8aa3a93e7b3ebbd55769886bc651d06b0cc53b0f63bce3c3e27d2604b
    assert (y * y - (x * x * x - 3 * x + b)) % p == 0
    # Request::Vapid is a serde unit variant: extra fields are ignored, with
    # no token or authority effect. Struct variants deny them.
    assert get({"op": "vapid", "junk": 1}) == key
    assert get({"op": "vapid", "token": "not-a-token"}) == key
    machine.ok({"op": "create", "token": token, "key": "board/vapid-probe"}, b"v")
    denied, _ = machine.invoke({"op": "get", "key": "board/vapid-probe", "junk": 1})
    assert not denied["ok"] and denied["error"] == "invalid_request", denied
    print("PASS: compiled vapid result is exactly the configured P-256 public key and tolerates unit-variant extra fields",
          flush=True)


def success_result_contract(machine, token):
    # protocol.md documents the success result of every operation in the
    # operations table, and that a response is v:1, ok:true, result. Other
    # contracts consume individual fields (authority, accounting, limits,
    # pagination), but none asserts the exact success document: an extra
    # result field, or a non-null result for an operation documented as null,
    # would pass the whole suite. inspect and vapid are pinned separately.
    keys = {
        "p256dh": "BOSgwShlW5VWrH-RTshPslWh7iuBSNRsEIkMYOHcqbuZGwBOk4ZlGMVDLvlOSzV4fj6g8KcWQj7BYNXN118cOO8",
        "auth": "rOyFFbLca6PRkVq0KjHmKA",
    }

    def ok(request, body=b""):
        header, trailing = machine.invoke(request, body)
        assert header["v"] == 1 and header["ok"] is True, (request, header)
        assert set(header) == {"v", "ok", "result"}, (request, header)
        return header["result"], trailing

    def meta(body):
        return {"bytes": len(body), "sha256": hashlib.sha256(body).hexdigest()}

    # Object metadata is exactly bytes+sha256 and agrees with the payload,
    # including an empty object, binary bytes and a body past one 64 KiB
    # streaming chunk.
    for i, body in enumerate((b"", b"\x00binary\xffvalue", b"z" * 65537)):
        key = f"surface/object{i}"
        created, trailing = ok({"op": "create", "token": token, "key": key}, body)
        assert created == meta(body) and trailing == b"", created
        assert ok({"op": "head", "key": key}) == (created, b"")
        assert ok({"op": "get", "key": key}) == (created, body)
        changed_body = body + b"!"
        changed, trailing = ok({"op": "modify", "token": token, "key": key},
                               changed_body)
        assert changed == meta(changed_body) and trailing == b"", changed
        assert ok({"op": "get", "key": key}) == (changed, changed_body)
        assert ok({"op": "delete", "token": token, "key": key}) == (None, b"")

    # Publication returns null; it is not an object-metadata reply.
    source, _ = ok({"op": "create", "token": token, "key": "surface/publish"}, b"p")
    assert ok({"op": "publish", "token": token, "key": "surface/publish",
               "ifSha256": source["sha256"]}) == (None, b"")
    assert ok({"op": "unpublish", "token": token,
               "key": "surface/publish"}) == (None, b"")

    # A page is exactly keys plus next only when another page exists.
    for i in range(2):
        ok({"op": "create", "token": token, "key": f"surface/list/{i}"}, b"x")
    page, _ = ok({"op": "list", "token": token, "locations": "surface/list/*",
                  "limit": 1})
    assert set(page) == {"keys", "next"} and len(page["keys"]) == 1, page
    rest, _ = ok({"op": "list", "token": token, "locations": "surface/list/*",
                  "limit": 1, "after": page["next"]})
    assert set(rest) == {"keys"} and len(rest["keys"]) == 1, rest
    assert ok({"op": "list", "token": token,
               "locations": "surface/none/*"}) == ({"keys": []}, b"")

    # Delegation echoes the validated spec and returns only the documented
    # grant fields; the issuer token is a real credential for that grant.
    spec = {"locations": "surface/child/*", "operations": ["create", "list"],
            "maxBytes": 12345, "maxObjects": 7}
    delegated, _ = ok({"op": "delegate", "token": token, **spec})
    assert set(delegated) == {"id", "issuerToken", "locations", "operations",
                              "maxBytes", "maxObjects"}, delegated
    for field in ("locations", "operations", "maxBytes", "maxObjects"):
        assert delegated[field] == spec[field], (field, delegated)

    # Credential issuance returns exactly the grant, credential id and token;
    # revoking that credential returns null.
    issued, _ = ok({"op": "issueToken", "id": machine.grant_id,
                    "token": machine.issuer})
    assert set(issued) == {"grantId", "userId", "userToken"}, issued
    assert issued["grantId"] == machine.grant_id, issued
    assert ok({"op": "revokeToken", "id": machine.grant_id,
               "userId": issued["userId"], "token": machine.issuer}) == (None, b"")

    # Grant revocation returns null.
    disposable, _ = ok({"op": "delegate", "token": token,
                        "locations": "surface/gone/*",
                        "operations": ["create"], "maxBytes": 100,
                        "maxObjects": 1})
    assert ok({"op": "revokeGrant", "id": disposable["id"],
               "token": disposable["issuerToken"]}) == (None, b"")

    # A registration reports id, capability and whether it deduplicated an
    # identical refresh; update and unsubscribe return null.
    endpoint = "https://push.example.org/surface"
    first, _ = ok({"op": "subscribe", "token": token,
                   "locations": "surface/push/*", "endpoint": endpoint,
                   "keys": keys})
    assert set(first) == {"id", "capability", "deduped"}, first
    assert first["deduped"] is False, first
    refreshed, _ = ok({"op": "subscribe", "capability": first["capability"],
                       "locations": "surface/push/*", "endpoint": endpoint,
                       "keys": keys})
    assert set(refreshed) == {"id", "capability", "deduped"}, refreshed
    assert refreshed["id"] == first["id"] and refreshed["deduped"] is True, refreshed
    assert ok({"op": "updateSubscription", "id": first["id"],
               "capability": refreshed["capability"],
               "endpoint": endpoint + "-moved"}) == (None, b"")
    assert ok({"op": "unsubscribe", "id": first["id"],
               "capability": refreshed["capability"]}) == (None, b"")
    print("PASS: every documented success result is exact: metadata agrees with "
          "the payload, null results are null, and page/grant/credential/"
          "subscription documents carry only their fields", flush=True)


def location_matcher_contract(machine, token):
    # A matcher is literal: an exact key, a byte prefix ending in `*`, all
    # keys or none. `_` and letter case are ordinary characters, a prefix
    # covers the exact key at its boundary but no longer name sharing its
    # bytes, and the same matcher bounds object operations and listing.
    # Listings enumerate the shared keyspace regardless of which grant
    # created an object. The SQL range and subset comparisons are a separate
    # implementation from the in-memory model, so pin them through the real
    # guest; the compiled negatives only exercised a simple `board/neg/*`.
    def grant(parent, locations, operations, max_bytes=200000, max_objects=30):
        issued = machine.ok({"op": "delegate", "token": parent,
                             "locations": locations, "operations": operations,
                             "maxBytes": max_bytes, "maxObjects": max_objects})[0]
        user = machine.ok({"op": "issueToken", "id": issued["id"],
                           "token": issued["issuerToken"]})[0]["userToken"]
        return issued, user

    def error(request, body=b""):
        header, _ = machine.invoke(request, body)
        assert header["ok"] is False, header
        return header["error"]

    def keys(user, locations, **fields):
        return machine.ok({"op": "list", "token": user,
                           "locations": locations, **fields})[0]["keys"]

    # A prefix matcher starts at its prefix only as a whole path segment:
    # `boundary/*` neither reaches nor lists the exact `boundary` key and
    # never sees the longer `boundaryX`, while `boundary*` sees both.
    machine.ok({"op": "create", "token": token, "key": "boundary"}, b"root")
    machine.ok({"op": "create", "token": token, "key": "boundaryX"}, b"neighbour")
    bounded, bounded_token = grant(token, "boundary/*",
                                   ["create", "modify", "delete", "list"])
    for request in ({"op": "create", "token": bounded_token, "key": "boundary"},
                    {"op": "modify", "token": bounded_token, "key": "boundary"},
                    {"op": "delete", "token": bounded_token, "key": "boundary"}):
        body = b"" if request["op"] == "delete" else b"x"
        assert error(request, body) == "location_not_authorized", request
    assert error({"op": "create", "token": bounded_token,
                  "key": "boundaryX"}, b"x") == "location_not_authorized"
    assert error({"op": "list", "token": bounded_token,
                  "locations": "boundary"}) == "location_not_authorized"
    assert keys(bounded_token, "boundary/*") == []
    assert keys(token, "boundary") == ["boundary"]
    assert keys(token, "boundary*") == ["boundary", "boundaryX"]

    # `_` and case are literal bytes, not LIKE wildcards, for both a mutation
    # and a listing: each grant creates only what its matcher actually names.
    literal, literal_token = grant(token, "literal/u_*",
                                   ["create", "delete", "list"])
    machine.ok({"op": "create", "token": literal_token,
                "key": "literal/u_y"}, b"y")
    assert error({"op": "create", "token": literal_token,
                  "key": "literal/uxy"}, b"x") == "location_not_authorized"
    assert keys(literal_token, "literal/u_*") == ["literal/u_y"]
    assert error({"op": "list", "token": literal_token,
                  "locations": "literal/u*"}) == "location_not_authorized"
    cased, cased_token = grant(token, "literal/C*", ["create", "list"])
    machine.ok({"op": "create", "token": cased_token,
                "key": "literal/Case"}, b"C")
    assert error({"op": "create", "token": cased_token,
                  "key": "literal/case"}, b"c") == "location_not_authorized"
    assert keys(cased_token, "literal/C*") == ["literal/Case"]

    # Listing is over the one shared keyspace, not over a grant's own
    # objects: a narrow grant's object is visible to the wide ancestor.
    wide, wide_token = grant(token, "shared/*",
                             ["create", "modify", "delete", "list", "delegate"])
    narrow, narrow_token = grant(wide_token, "shared/sub/*",
                                 ["create", "delete", "list"])
    for user, key in ((wide_token, "shared/alpha"), (wide_token, "shared/a_b"),
                      (wide_token, "shared/axb"), (wide_token, "shared/Upper"),
                      (wide_token, "shared/upper"),
                      (narrow_token, "shared/sub/deep")):
        machine.ok({"op": "create", "token": user, "key": key}, b"v")
    machine.ok({"op": "create", "token": token, "key": "sharedX"}, b"n")
    full = ["shared/Upper", "shared/a_b", "shared/alpha", "shared/axb",
            "shared/sub/deep", "shared/upper"]
    assert keys(wide_token, "shared/*") == full
    assert keys(wide_token, "shared/alpha") == ["shared/alpha"]
    assert keys(wide_token, "shared/sub/*") == ["shared/sub/deep"]
    assert keys(wide_token, "shared/a_*") == ["shared/a_b"]
    assert keys(wide_token, "shared/U*") == ["shared/Upper"]
    # The cursor pages the same ordered set to completion.
    pages, after = [], None
    while True:
        page = machine.ok({"op": "list", "token": wide_token,
                           "locations": "shared/*", "limit": 2,
                           **({"after": after} if after else {})})[0]
        pages += page["keys"]
        if "next" not in page:
            break
        after = page["next"]
    assert pages == full, (pages, full)

    # An exact grant owns one key only: it cannot create a child or a longer
    # sibling and cannot widen a listing, but lists and mutates its own key.
    exact, exact_token = grant(wide_token, "shared/exact",
                               ["create", "modify", "delete", "list"])
    assert error({"op": "create", "token": exact_token,
                  "key": "shared/exact/child"}, b"c") == "location_not_authorized"
    assert error({"op": "create", "token": exact_token,
                  "key": "shared/exactx"}, b"x") == "location_not_authorized"
    assert error({"op": "list", "token": exact_token,
                  "locations": "shared/*"}) == "location_not_authorized"
    machine.ok({"op": "create", "token": exact_token, "key": "shared/exact"}, b"e")
    assert keys(exact_token, "shared/exact") == ["shared/exact"]
    machine.ok({"op": "modify", "token": exact_token, "key": "shared/exact"},
               b"e2")
    machine.ok({"op": "delete", "token": exact_token, "key": "shared/exact"})

    # A malformed or missing matcher is rejected before authority.
    assert error({"op": "list", "token": wide_token,
                  "locations": "shared/**"}) == "invalid_locations"
    assert error({"op": "list", "token": wide_token}) == "invalid_request"
    print("PASS: compiled location matching is literal and shared by authority and listing: exact and prefix boundaries, underscore and case, cross-grant visibility and pagination",
          flush=True)


def list_limit_contract(machine, token):
    # protocol.md: list takes an optional limit (default 1000) and an optional
    # after cursor. The default is a real bound, not "unlimited", and the
    # cursor resumes strictly after the last returned key. The existing
    # negatives only covered 0, 1001 and one malformed cursor with two keys,
    # so neither accepted boundary nor the default/exhaustion behavior was
    # pinned through the compiled guest.
    grant = machine.ok({"op": "delegate", "token": token,
                        "locations": "limits/*",
                        "operations": ["create", "list"],
                        "maxBytes": 4_000_000, "maxObjects": 1100})[0]
    user = machine.ok({"op": "issueToken", "id": grant["id"],
                       "token": grant["issuerToken"]})[0]["userToken"]
    names = [f"limits/k{i:04d}" for i in range(1001)]
    for key in names:
        machine.ok({"op": "create", "token": user, "key": key}, b"")
    base = {"op": "list", "token": user, "locations": "limits/*"}

    def page(**fields):
        result, _ = machine.ok(dict(base, **fields))
        assert set(result) <= {"keys", "next"}, result
        return result

    def error(**fields):
        header, _ = machine.invoke(dict(base, **fields))
        assert header["ok"] is False, header
        return header["error"]

    # Both accepted boundaries return exactly that many keys, and `next` is
    # the last key of the page, not the first key of the following page.
    one = page(limit=1)
    assert one == {"keys": names[:1], "next": names[0]}, one
    thousand = page(limit=1000)
    assert thousand == {"keys": names[:1000], "next": names[999]}, thousand
    # An absent limit is exactly the documented default of 1000, not every
    # key and not some smaller implementation default.
    assert page() == thousand
    # Exactly 1000 keys remain after the first one: the page is full but
    # exhausted, so it carries no next cursor.
    assert page(limit=1000, after=names[0]) == {"keys": names[1:]}
    # Resuming at or beyond the last key yields an empty terminal page.
    assert page(after=names[-1]) == {"keys": []}
    assert page(after="limits/zzz") == {"keys": []}
    # The cursor is strict: the page's last key is not repeated.
    assert page(limit=1, after=one["next"]) == {
        "keys": names[1:2], "next": names[1]}
    # A JSON integer outside 1..=1000 is an invalid page; a non-integer is a
    # malformed request and never reaches the range check.
    for bad in (0, 1001):
        assert error(limit=bad) == "invalid_page", bad
    for bad in (-1, "1", True, 1.5, 2**64):
        assert error(limit=bad) == "invalid_request", bad
    print("PASS: compiled list limits: exact 1 and 1000, default 1000, "
          "strict cursor, and terminal page at the boundary", flush=True)


def delegation_subset_contract(machine, token):
    # A delegated matcher must be a literal subset of its parent's, and the
    # SQL scope comparison is a separate implementation from the in-memory
    # model. The compiled negative only exercised one disjoint pair; these
    # are the boundaries where a string-prefix comparison can drift: a prefix
    # covers the exact key at its boundary and longer prefixes, never the
    # reverse, and an exact matcher covers only itself.
    def grant(parent, locations, max_bytes=200000, max_objects=30):
        issued = machine.ok({"op": "delegate", "token": parent,
                             "locations": locations,
                             "operations": ["delegate"],
                             "maxBytes": max_bytes,
                             "maxObjects": max_objects})[0]
        return machine.ok({"op": "issueToken", "id": issued["id"],
                           "token": issued["issuerToken"]})[0]["userToken"]

    def error(request):
        header, _ = machine.invoke(request)
        assert header["ok"] is False, header
        return header["error"]

    cases = {
        "edge/*": (["edge", "edgeX"], ["edge/x", "edge/*"]),
        "edge*": (["edg"], ["edge", "edge/*", "edgeX", "edgeX/*"]),
        "edge/x": (["edge/x*", "edge/xy", "edge/x/y"], ["edge/x"]),
        "edge/x*": ([], ["edge/x", "edge/xy", "edge/xy*", "edge/x/y"]),
        "edge/xy*": (["edge/x*", "edge/x"], ["edge/xy", "edge/xyz"]),
        "": (["a"], [""]),
    }
    for parent_scope, (refused, accepted) in cases.items():
        parent = grant(token, parent_scope)
        for child_scope in accepted:
            grant(parent, child_scope, 10, 1)
        for child_scope in refused:
            assert error({"op": "delegate", "token": parent,
                          "locations": child_scope,
                          "operations": ["delegate"],
                          "maxBytes": 10,
                          "maxObjects": 1}) == "location_not_authorized", child_scope
    print("PASS: delegated matchers are literal subsets at prefix boundaries: a "
          "prefix covers its exact boundary and longer prefixes, never the reverse",
          flush=True)


def delegate_limits_contract(machine, token):
    # The model README states "Child limits are positive safe integers", and
    # both the pure model and the SQL authority bound maxBytes/maxObjects to
    # 1..=2^53-1. The compiled acceptance only exercised maxBytes=0, so the
    # upper boundary, the maxObjects half, and the split between a policy
    # refusal and a malformed u64 were unqualified.
    safe = 9_007_199_254_740_991
    base = {"op": "delegate", "token": token, "locations": "dlimits/*",
            "operations": ["create"], "maxBytes": 10, "maxObjects": 10}

    def error(**fields):
        header, trailing = machine.invoke(dict(base, **fields))
        assert header["ok"] is False, (fields, header)
        assert trailing == b"", (fields, trailing)
        return header["error"]

    # The largest safe integer is accepted in both fields, echoed by the issue
    # result and inspect, and an ordinary write still fits under it.
    issued = machine.ok(dict(base, maxBytes=safe, maxObjects=safe))[0]
    assert issued["maxBytes"] == safe and issued["maxObjects"] == safe, issued
    user = machine.ok({"op": "issueToken", "id": issued["id"],
                       "token": issued["issuerToken"]})[0]["userToken"]
    view = machine.ok({"op": "inspect", "id": issued["id"], "token": user})[0]
    assert (view["maxBytes"], view["maxObjects"]) == (safe, safe), view
    machine.ok({"op": "create", "token": user, "key": "dlimits/fits"}, b"x")

    # One past the safe integer, zero and the largest representable u64 are
    # policy refusals in either field.
    for fields in ({"maxBytes": safe + 1}, {"maxObjects": safe + 1},
                   {"maxBytes": 0}, {"maxObjects": 0},
                   {"maxBytes": 2**64 - 1}, {"maxObjects": 2**64 - 1}):
        assert error(**fields) == "invalid_grant_limits", fields

    # Beyond u64, every wrong JSON type and a missing required field are
    # malformed requests and never reach the range check.
    for fields in ({"maxBytes": 2**64}, {"maxObjects": 2**64},
                   {"maxBytes": "1"}, {"maxObjects": "1"},
                   {"maxBytes": 1.5}, {"maxObjects": 1.5},
                   {"maxBytes": -1}, {"maxObjects": -1},
                   {"maxBytes": True}, {"maxObjects": True},
                   {"maxBytes": None}, {"maxObjects": None}):
        assert error(**fields) == "invalid_request", fields
    for field in ("maxBytes", "maxObjects"):
        request = dict(base)
        del request[field]
        header, trailing = machine.invoke(request)
        assert header == {"v": 1, "ok": False, "error": "invalid_request"}, (field, header)
        assert trailing == b"", (field, trailing)
    print("PASS: compiled delegation limits are positive safe integers in both "
          "fields: 2^53-1 accepted and echoed, 0/2^53/u64::MAX refused as "
          "invalid_grant_limits, beyond-u64 and wrong types as invalid_request",
          flush=True)


def busy_admission_contract(machine, token):
    # A complete busy frame is a definitive rejection of a mutation that did
    # not commit (private staging may have occurred), so the identical
    # request may be repeated. Force the real staging admission limit to one
    # slot, hold it with a partial upload, and prove the second request is
    # busy, commits nothing, and then succeeds unchanged after the release.
    grant = machine.ok({"op": "delegate", "token": token, "locations": "board/busy/*",
                        "operations": ["create", "delete"], "maxBytes": 1000000,
                        "maxObjects": 5})[0]
    user = machine.ok({"op": "issueToken", "id": grant["id"],
                       "token": grant["issuerToken"]})[0]["userToken"]
    with sqlite3.connect(machine.db) as db:
        db.execute("UPDATE staging_budget SET max_uploads=1")
    conn = http.client.HTTPConnection("127.0.0.1", machine.port, timeout=30)
    payload = machine.program + frame({"op": "create", "token": user,
                                       "key": "board/busy/held"})
    chunk = b"z" * 131072
    try:
        conn.putrequest("POST", "/")
        conn.putheader("Content-Length", str(len(payload) + len(chunk) * 2))
        conn.endheaders(payload + chunk)
        for _ in range(300):
            with sqlite3.connect(machine.db) as db:
                staged, = db.execute("SELECT count(*) FROM staged_versions").fetchone()
            if staged:
                break
            time.sleep(.02)
        assert staged == 1, "held upload never entered staging"
        before = machine.ok({"op": "inspect", "id": grant["id"],
                             "token": user})[0]["usage"]
        header, _ = machine.invoke({"op": "create", "token": user,
                                    "key": "board/busy/retry"}, b"r")
        assert header == {"v": 1, "ok": False, "error": "busy"}, header
        assert not machine.invoke({"op": "head", "key": "board/busy/retry"})[0]["ok"]
        assert machine.ok({"op": "inspect", "id": grant["id"],
                           "token": user})[0]["usage"] == before
        conn.send(chunk)
        response = conn.getresponse()
        raw = response.read()
        n, = struct.unpack("<I", raw[:4])
        assert response.status == 200 and json.loads(raw[4:4+n])["ok"]
    finally:
        conn.close()
        with sqlite3.connect(machine.db) as db:
            db.execute("UPDATE staging_budget SET max_uploads=32")
    # The busy rejection did not poison the identical request.
    machine.ok({"op": "create", "token": user, "key": "board/busy/retry"}, b"r")
    machine.ok({"op": "delete", "token": user, "key": "board/busy/retry"})
    machine.ok({"op": "delete", "token": user, "key": "board/busy/held"})
    with sqlite3.connect(machine.db) as db:
        assert db.execute("SELECT bytes,uploads FROM staging_budget").fetchone() == (0, 0)
    print("PASS: a complete busy frame rejects without committing and the identical request then succeeds",
          flush=True)


def busy_client_retry_contract(machine, token):
    # The shared JS client owns the busy retry policy; the wire test above only
    # proves the server's busy frame. Hold the only staging slot with a partial
    # upload and run the actual client in node against the real provider: the
    # client must repeat the byte-identical request until the slot is released,
    # commit nothing while busy, and then commit exactly once.
    grant = machine.ok({"op": "delegate", "token": token,
                        "locations": "board/busy-client/*",
                        "operations": ["create", "delete"],
                        "maxBytes": 1000000, "maxObjects": 5})[0]
    user = machine.ok({"op": "issueToken", "id": grant["id"],
                       "token": grant["issuerToken"]})[0]["userToken"]
    with sqlite3.connect(machine.db) as db:
        db.execute("UPDATE staging_budget SET max_uploads=1")
    conn = http.client.HTTPConnection("127.0.0.1", machine.port, timeout=30)
    payload = machine.program + frame({"op": "create", "token": user,
                                       "key": "board/busy-client/held"})
    chunk = b"z" * 131072
    value = b"busy-client-value"
    attempts_file = machine.root / "busy-client-attempts"
    outcome_file = machine.root / "busy-client-outcome.json"
    driver = Path(__file__).with_name("busy_client_driver.mjs")
    proc = None
    observed = 0
    try:
        conn.putrequest("POST", "/")
        conn.putheader("Content-Length", str(len(payload) + len(chunk) * 2))
        conn.endheaders(payload + chunk)
        for _ in range(300):
            with sqlite3.connect(machine.db) as db:
                staged, = db.execute("SELECT count(*) FROM staged_versions").fetchone()
            if staged:
                break
            time.sleep(.02)
        assert staged == 1, "held upload never entered staging"
        proc = subprocess.Popen(
            ["node", str(driver), f"http://127.0.0.1:{machine.port}/",
             machine.program.hex(), user, "board/busy-client/retry", value.decode(),
             str(attempts_file), str(outcome_file)],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        deadline = time.time() + 15
        while time.time() < deadline:
            observed = (len(attempts_file.read_text().splitlines())
                        if attempts_file.exists() else 0)
            if observed >= 2:
                break
            time.sleep(.02)
        assert observed >= 2, (
            f"the real provider busy did not drive a client retry (attempts={observed})")
        # While the slot is still held, the retried request committed nothing.
        assert not machine.invoke({"op": "head", "key": "board/busy-client/retry"})[0]["ok"]
        conn.send(chunk)
        response = conn.getresponse()
        raw = response.read()
        n, = struct.unpack("<I", raw[:4])
        assert response.status == 200 and json.loads(raw[4:4+n])["ok"]
        stdout, stderr = proc.communicate(timeout=60)
        assert proc.returncode == 0, (proc.returncode, stdout, stderr)
        outcome = json.loads(outcome_file.read_text())
        assert outcome["ok"] and outcome["calls"] >= 2 and outcome["identical"], outcome
        assert machine.ok({"op": "get", "key": "board/busy-client/retry"})[1] == value
    finally:
        if proc is not None and proc.poll() is None:
            proc.kill()
            proc.communicate()
        conn.close()
        with sqlite3.connect(machine.db) as db:
            db.execute("UPDATE staging_budget SET max_uploads=32")
    machine.ok({"op": "delete", "token": user, "key": "board/busy-client/retry"})
    machine.ok({"op": "delete", "token": user, "key": "board/busy-client/held"})
    with sqlite3.connect(machine.db) as db:
        assert db.execute("SELECT bytes,uploads FROM staging_budget").fetchone() == (0, 0)
    print("PASS: the shared JS client retries the identical request on real provider busy and then commits once",
          flush=True)


def outbox_full_contract(machine, token):
    # A full notification outbox is a definitive refusal of the whole
    # mutation: the object, its directories, usage and staging reservation all
    # roll back. Pending notifications coalesce per subscription, so a repeat
    # for an already-pending registration needs no new outbox slot.
    keys = {
        "p256dh": "BOSgwShlW5VWrH-RTshPslWh7iuBSNRsEIkMYOHcqbuZGwBOk4ZlGMVDLvlOSzV4fj6g8KcWQj7BYNXN118cOO8",
        "auth": "rOyFFbLca6PRkVq0KjHmKA",
    }

    def error(request, body=b""):
        header, _ = machine.invoke(request, body)
        assert header["ok"] is False, header
        return header["error"]

    def grant(locations, operations, max_bytes, max_objects):
        issued = machine.ok({"op": "delegate", "token": token, "locations": locations,
                             "operations": operations, "maxBytes": max_bytes,
                             "maxObjects": max_objects})[0]
        user = machine.ok({"op": "issueToken", "id": issued["id"],
                           "token": issued["issuerToken"]})[0]["userToken"]
        return issued, user

    def outbox():
        with sqlite3.connect(machine.db) as db:
            return db.execute("SELECT count(*) FROM outbox").fetchone()[0]

    def configured(limit):
        with sqlite3.connect(machine.db) as db:
            db.execute("UPDATE push_config SET max_outbox=?", (limit,))

    parent, user = grant("board/outbox/*", ["create", "modify", "delete", "subscribe"],
                         200000, 10)
    first = machine.ok({"op": "subscribe", "token": user, "locations": "board/outbox/*",
                        "events": ["create"], "endpoint": "https://push.example.org/outbox-1",
                        "keys": keys})[0]
    machine.ok({"op": "create", "token": user, "key": "board/outbox/a"}, b"a")
    assert outbox() == 1
    # Shrink the real configured limit behind the running provider.
    configured(1)
    try:
        # The pending entry coalesces: no new slot is needed.
        machine.ok({"op": "create", "token": user, "key": "board/outbox/b"}, b"b")
        assert outbox() == 1
        second = machine.ok({"op": "subscribe", "token": user, "locations": "board/outbox/*",
                             "events": ["create"], "endpoint": "https://push.example.org/outbox-2",
                             "keys": keys})[0]
        before = machine.ok({"op": "inspect", "id": parent["id"], "token": user})[0]["usage"]
        assert error({"op": "create", "token": user, "key": "board/outbox/c"},
                     b"c") == "outbox_full"
        assert not machine.invoke({"op": "head", "key": "board/outbox/c"})[0]["ok"]
        assert machine.ok({"op": "inspect", "id": parent["id"],
                           "token": user})[0]["usage"] == before
        with sqlite3.connect(machine.db) as db:
            assert db.execute("SELECT bytes,uploads FROM staging_budget").fetchone() == (0, 0)
    finally:
        configured(10000)
    # The refusal was not a permanent state: the identical request succeeds.
    machine.ok({"op": "create", "token": user, "key": "board/outbox/c"}, b"c")
    assert outbox() == 2
    machine.ok({"op": "unsubscribe", "id": first["id"], "capability": first["capability"]})
    machine.ok({"op": "unsubscribe", "id": second["id"], "capability": second["capability"]})
    assert outbox() == 0
    print("PASS: compiled outbox-full refusal is atomic and coalesced notifications need no slot",
          flush=True)


def subtree_revocation_contract(machine, token):
    # The issuer revokes the whole grant subtree, not one row: every
    # descendant credential, sponsored subscription and pending delivery
    # disappears and its metadata charge is released, while object bytes and
    # grants outside the subtree are untouched. The legacy normative contract
    # states this explicitly; no compiled acceptance exercised more than a
    # single leaf grant.
    keys = {
        "p256dh": "BOSgwShlW5VWrH-RTshPslWh7iuBSNRsEIkMYOHcqbuZGwBOk4ZlGMVDLvlOSzV4fj6g8KcWQj7BYNXN118cOO8",
        "auth": "rOyFFbLca6PRkVq0KjHmKA",
    }

    def error(request, body=b""):
        header, _ = machine.invoke(request, body)
        assert header["ok"] is False, header
        return header["error"]

    def grant(parent, locations, operations, max_bytes, max_objects):
        issued = machine.ok({"op": "delegate", "token": parent,
                             "locations": locations, "operations": operations,
                             "maxBytes": max_bytes, "maxObjects": max_objects})[0]
        user = machine.ok({"op": "issueToken", "id": issued["id"],
                           "token": issued["issuerToken"]})[0]["userToken"]
        return issued, user

    parent, parent_user = grant(token, "board/subtree/*",
                                ["delegate", "create", "subscribe", "list"],
                                200000, 10)
    child, child_user = grant(parent_user, "board/subtree/child/*",
                              ["delegate", "create", "subscribe", "list"],
                              100000, 8)
    # A second credential on the child costs 128 bytes in every ancestor.
    second_child_user = machine.ok({"op": "issueToken", "id": child["id"],
                                    "token": child["issuerToken"]})[0]["userToken"]
    grand, grand_user = grant(child_user, "board/subtree/child/deep/*",
                              ["create", "subscribe", "list"], 50000, 5)
    sibling, sibling_user = grant(token, "board/sibling/*",
                                  ["create", "list"], 10000, 2)
    machine.ok({"op": "create", "token": child_user,
                "key": "board/subtree/child/a"}, b"child")
    machine.ok({"op": "create", "token": grand_user,
                "key": "board/subtree/child/deep/b"}, b"grand")
    child_sub = machine.ok({"op": "subscribe", "token": child_user,
                            "locations": "board/subtree/child/*",
                            "events": ["create"],
                            "endpoint": "https://push.example.org/subtree-child",
                            "keys": keys})[0]
    grand_sub = machine.ok({"op": "subscribe", "token": grand_user,
                            "locations": "board/subtree/child/deep/*",
                            "events": ["create"],
                            "endpoint": "https://push.example.org/subtree-grand",
                            "keys": keys})[0]
    machine.ok({"op": "create", "token": child_user,
                "key": "board/subtree/child/c"}, b"child2")
    machine.ok({"op": "create", "token": grand_user,
                "key": "board/subtree/child/deep/d"}, b"grand2")
    ids = (child_sub["id"], grand_sub["id"])
    with sqlite3.connect(machine.db) as db:
        assert db.execute("SELECT count(*) FROM outbox WHERE subscription IN (?,?)",
                          ids).fetchone() == (2,)
    before = machine.ok({"op": "inspect", "id": machine.grant_id,
                         "token": token})[0]["usage"]
    machine.ok({"op": "revokeGrant", "id": parent["id"],
                "token": parent["issuerToken"]})
    # Revoking an interior grant invalidates every descendant credential,
    # including the extra one, not only the credentials of the named grant.
    for name, user in (("parent", parent_user), ("child", child_user),
                       ("second child", second_child_user),
                       ("grandchild", grand_user)):
        assert error({"op": "list", "token": user,
                      "locations": "*"}) == "invalid_grant_user_token", name
    # Descendant subscription records and their pending deliveries are gone.
    for subscription in (child_sub, grand_sub):
        assert error({"op": "unsubscribe", "id": subscription["id"],
                      "capability": subscription["capability"]}) == "not_found"
    with sqlite3.connect(machine.db) as db:
        assert db.execute("SELECT count(*) FROM outbox WHERE subscription IN (?,?)",
                          ids).fetchone() == (0,)
    # Values are not grants: all four objects remain readable byte-exact.
    assert machine.ok({"op": "get", "key": "board/subtree/child/a"})[1] == b"child"
    assert machine.ok({"op": "get", "key": "board/subtree/child/c"})[1] == b"child2"
    assert machine.ok({"op": "get", "key": "board/subtree/child/deep/b"})[1] == b"grand"
    assert machine.ok({"op": "get", "key": "board/subtree/child/deep/d"})[1] == b"grand2"
    # Exactly the subtree's metadata is released: three grants, one extra
    # credential and two sponsored subscriptions; the four objects stay.
    after = machine.ok({"op": "inspect", "id": machine.grant_id,
                        "token": token})[0]["usage"]
    assert (before["bytes"] - after["bytes"],
            before["objects"] - after["objects"]) == (3 * 2048 + 128 + 2 * 4096, 2), (
                before, after)
    # A grant outside the revoked subtree keeps its authority.
    machine.ok({"op": "create", "token": sibling_user,
                "key": "board/sibling/ok"}, b"ok")
    assert machine.ok({"op": "list", "token": sibling_user,
                       "locations": "board/sibling/*"})[0]["keys"] == ["board/sibling/ok"]
    print("PASS: revoking an interior grant removes descendant credentials, subscriptions and pending deliveries, releases their exact charge and keeps object bytes",
          flush=True)


def concurrent_mutation_contract(machine, token):
    # $id-4013692984671235 requires concurrent database-backed grants over
    # remote shared-RAM FFI. The in-process Rust tests cover transaction
    # serialization; the real provider with parallel HTTP clients, one
    # staging budget and the live reclaimer is a separate path. Two writers
    # that observed the same state must never both commit, a loser must be a
    # definitive rejection, and no losing upload may leak its reservation.
    def attempt(request, body=b""):
        # `busy` is the documented definitive, retryable rejection: the
        # reservation step may have run but no mutation committed, so the
        # identical request is repeated. Only one 4 MiB reservation fits the
        # fixture's staging budget at a time.
        for _ in range(500):
            header, _ = machine.invoke(request, body)
            if header.get("error") != "busy":
                return header
            time.sleep(.01)
        raise AssertionError("a concurrent request stayed busy")

    def race(calls):
        barrier = threading.Barrier(len(calls), timeout=30)

        def run(call):
            barrier.wait()
            return call()

        with concurrent.futures.ThreadPoolExecutor(max_workers=len(calls)) as pool:
            return list(pool.map(run, calls))

    grant = machine.ok({"op": "delegate", "token": token,
                        "locations": "race/*",
                        "operations": ["create", "modify", "delete", "delegate", "list"],
                        "maxBytes": 1000000, "maxObjects": 20})[0]
    user = machine.ok({"op": "issueToken", "id": grant["id"],
                       "token": grant["issuerToken"]})[0]["userToken"]

    # Eight unconditional creates of one absent key: exactly one commits.
    key = "race/create"
    bodies = [f"created-{i}".encode() for i in range(8)]
    results = race([lambda body=body: (body, attempt(
        {"op": "create", "token": user, "key": key}, body)) for body in bodies])
    winners = [body for body, header in results if header["ok"]]
    assert len(winners) == 1, results
    for body, header in results:
        if not header["ok"]:
            assert header["error"] == "object_exists", (body, header)
    assert machine.ok({"op": "get", "key": key})[1] == winners[0]

    # Eight CAS replacements from the same observed digest: exactly one
    # commits and the stored object is exactly that winner, never a mix.
    key = "race/cas"
    original = machine.ok({"op": "create", "token": user, "key": key},
                          b"original")[0]
    bodies = [f"replaced-{i}".encode() for i in range(8)]
    results = race([lambda body=body: (body, attempt(
        {"op": "modify", "token": user, "key": key,
         "ifSha256": original["sha256"]}, body)) for body in bodies])
    winners = [body for body, header in results if header["ok"]]
    assert len(winners) == 1, results
    for body, header in results:
        if not header["ok"]:
            assert header["error"] == "content_mismatch", (body, header)
    assert machine.ok({"op": "get", "key": key})[1] == winners[0]
    assert machine.ok({"op": "head", "key": key})[0] == {
        "bytes": len(winners[0]),
        "sha256": hashlib.sha256(winners[0]).hexdigest()}

    # A conditional replacement and a conditional delete from the same
    # digest cannot both commit, and the loser's error matches the winner.
    key = "race/delete"
    before = machine.ok({"op": "create", "token": user, "key": key},
                        b"before")[0]
    outcomes = dict(race([
        lambda: ("modify", attempt({"op": "modify", "token": user, "key": key,
                                    "ifSha256": before["sha256"]}, b"after")),
        lambda: ("delete", attempt({"op": "delete", "token": user, "key": key,
                                    "ifSha256": before["sha256"]})),
    ]))
    committed = [name for name, header in outcomes.items() if header["ok"]]
    assert len(committed) == 1, outcomes
    if committed[0] == "delete":
        assert machine.invoke({"op": "get", "key": key})[0]["error"] == "object_not_found"
        assert outcomes["modify"]["error"] == "object_not_found", outcomes
    else:
        assert machine.ok({"op": "get", "key": key})[1] == b"after"
        assert outcomes["delete"]["error"] == "content_mismatch", outcomes

    # Two children racing for the last 2048 metadata bytes in a parent: the
    # SQL usage trigger admits exactly one, and the loser is a definitive
    # quota refusal rather than an over-committed tree.
    parent = machine.ok({"op": "delegate", "token": token,
                         "locations": "race/quota/*",
                         "operations": ["delegate"],
                         "maxBytes": 4096, "maxObjects": 10})[0]
    parent_user = machine.ok({"op": "issueToken", "id": parent["id"],
                              "token": parent["issuerToken"]})[0]["userToken"]
    results = race([lambda i=i: attempt(
        {"op": "delegate", "token": parent_user,
         "locations": f"race/quota/c{i}/*", "operations": ["delegate"],
         "maxBytes": 100, "maxObjects": 1}) for i in range(2)])
    winners = [header for header in results if header["ok"]]
    assert len(winners) == 1, results
    for header in results:
        if not header["ok"]:
            assert header["error"] == "grant_quota_exceeded", header
    assert machine.ok({"op": "inspect", "id": parent["id"],
                       "token": parent_user})[0]["usage"] == {
        "bytes": 4096, "objects": 0}
    machine.ok({"op": "revokeGrant", "id": winners[0]["result"]["id"],
                "token": winners[0]["result"]["issuerToken"]})
    assert machine.ok({"op": "inspect", "id": parent["id"],
                       "token": parent_user})[0]["usage"] == {
        "bytes": 2048, "objects": 0}

    # No losing upload left a staged version or a staging charge behind.
    with sqlite3.connect(machine.db) as db:
        assert db.execute("SELECT bytes,uploads FROM staging_budget").fetchone() == (0, 0)
    for key in ("race/create", "race/cas", "race/delete"):
        if machine.invoke({"op": "head", "key": key})[0]["ok"]:
            machine.ok({"op": "delete", "token": user, "key": key})
    print("PASS: concurrent conflicting creates, CAS replacements, delete and "
          "metadata-boundary delegations commit exactly one winner and leak no "
          "staging", flush=True)


def durable_delivery_setup(machine, token):
    # Subscription state and delivery state are committed SQLite, not process
    # memory: the capability and the pending outbox generation must survive an
    # abrupt restart exactly like object bytes and grant authority do. The
    # sender is disabled in this fixture, so the pending row stays observable.
    keys = {
        "p256dh": "BOSgwShlW5VWrH-RTshPslWh7iuBSNRsEIkMYOHcqbuZGwBOk4ZlGMVDLvlOSzV4fj6g8KcWQj7BYNXN118cOO8",
        "auth": "rOyFFbLca6PRkVq0KjHmKA",
    }
    grant = machine.ok({"op": "delegate", "token": token,
                        "locations": "board/durable/*",
                        "operations": ["create", "delete", "subscribe", "list"],
                        "maxBytes": 50000, "maxObjects": 4})[0]
    user = machine.ok({"op": "issueToken", "id": grant["id"],
                       "token": grant["issuerToken"]})[0]["userToken"]
    subscription = machine.ok({"op": "subscribe", "token": user,
                               "locations": "board/durable/*",
                               "events": ["create"],
                               "endpoint": "https://push.example.org/durable",
                               "keys": keys})[0]
    machine.ok({"op": "create", "token": user, "key": "board/durable/a"}, b"a")
    with sqlite3.connect(machine.db) as db:
        pending = db.execute(
            "SELECT generation,attempts,next_at FROM outbox WHERE subscription=?",
            (subscription["id"],)).fetchone()
    assert pending is not None, "a matching mutation enqueued no delivery"
    usage = machine.ok({"op": "inspect", "id": grant["id"], "token": user})[0]["usage"]
    return grant, user, subscription, keys, pending, usage


def durable_delivery_verify(machine, state):
    # Runs only after the abrupt kill of both processes.
    grant, user, subscription, keys, pending, usage = state
    with sqlite3.connect(machine.db) as db:
        row = db.execute(
            "SELECT generation,attempts,next_at FROM outbox WHERE subscription=?",
            (subscription["id"],)).fetchone()
    assert row == pending, (row, pending)
    # The capability is durable too: the identical refresh deduplicates,
    # rotates it and charges the sponsor nothing again.
    refreshed = machine.ok({"op": "subscribe", "capability": subscription["capability"],
                            "locations": "board/durable/*", "events": ["create"],
                            "endpoint": "https://push.example.org/durable",
                            "keys": keys})[0]
    assert refreshed["id"] == subscription["id"] and refreshed["deduped"] is True
    assert refreshed["capability"] != subscription["capability"]
    assert machine.ok({"op": "inspect", "id": grant["id"],
                       "token": user})[0]["usage"] == usage
    # A matching mutation after restart still coalesces into the same durable
    # pending row instead of allocating another outbox slot.
    machine.ok({"op": "create", "token": user, "key": "board/durable/b"}, b"b")
    with sqlite3.connect(machine.db) as db:
        rows = db.execute(
            "SELECT subscription,generation FROM outbox WHERE subscription=?",
            (subscription["id"],)).fetchall()
    assert len(rows) == 1 and rows[0][0] == subscription["id"], rows
    assert rows[0][1] >= pending[0], (rows, pending)
    # Unsubscribing removes the pending delivery and releases the exact
    # sponsor charge while the two ordinary objects remain.
    machine.ok({"op": "unsubscribe", "id": subscription["id"],
                "capability": refreshed["capability"]})
    with sqlite3.connect(machine.db) as db:
        assert db.execute("SELECT count(*) FROM outbox WHERE subscription=?",
                          (subscription["id"],)).fetchone() == (0,)
    released = machine.ok({"op": "inspect", "id": grant["id"], "token": user})[0]["usage"]
    # 2048 grant bytes plus two one-byte objects with 512 bytes overhead each;
    # the subscription charge is gone.
    assert released == {"bytes": 2048 + 2 * (512 + 1), "objects": 2}, released
    print("PASS: subscription capability and pending delivery generation survive an abrupt restart, still coalesce and release on unsubscribe",
          flush=True)


def key_grammar_contract(machine, token):
    # The key grammar bounds the whole private object keyspace. Every object
    # operation validates it in the compiled guest before authority or
    # filesystem work, while the model unit test covers only the predicate.
    def error(request, body=b""):
        header, _ = machine.invoke(request, body)
        assert header["ok"] is False, header
        return header["error"]

    valid = [
        "keys/a",
        "keys/_",
        "keys/-",
        "keys/A9",
        "keys/a..b",     # consecutive dots inside a segment
        "keys/a.",       # a trailing dot is not a leading dot
        "keys/a.b-c_d/e-f.g",
        "keys/deep/" + "x" * 100 + "/" + "y" * 100 + "/z",
        "keys/" + "a" * 250,     # exactly 255 bytes in total
    ]
    for key in valid:
        body = ("value:" + key).encode()
        created, _ = machine.ok({"op": "create", "token": token, "key": key}, body)
        assert created["bytes"] == len(body), (key, created)
        assert machine.ok({"op": "get", "key": key})[1] == body, key
        assert machine.ok({"op": "head", "key": key})[0] == {
            "bytes": len(body), "sha256": created["sha256"]}, key
    page, _ = machine.ok({"op": "list", "token": token, "locations": "keys/*"})
    assert page["keys"] == sorted(valid) and "next" not in page, page
    # An exact matcher addresses a key whose bytes are otherwise ambiguous
    # for shell or glob consumers.
    exact, _ = machine.ok({"op": "list", "token": token, "locations": "keys/a..b"})
    assert exact["keys"] == ["keys/a..b"], exact

    invalid = [
        "", ".a", "a/.b", "a//b", "a/..", "a/.", "a/", "/a",
        "a b", "a*", "a\tb", "%2e%2e", "ї", "a" * 256,
    ]
    for key in invalid:
        assert error({"op": "create", "token": token, "key": key}, b"x") == "invalid_key", key
        # The refusal happens before any filesystem work: nothing is stored.
        with sqlite3.connect(machine.db) as db:
            assert db.execute("SELECT count(*) FROM objects WHERE key=?",
                              (key,)).fetchone() == (0,)
    # The same grammar governs lookup, mutation, deletion and the list cursor.
    for key in invalid:
        assert error({"op": "get", "key": key}) == "invalid_key", key
        assert error({"op": "head", "key": key}) == "invalid_key", key
    assert error({"op": "modify", "token": token, "key": "a/.b"}, b"x") == "invalid_key"
    assert error({"op": "delete", "token": token, "key": "a//b"}) == "invalid_key"
    assert error({"op": "list", "token": token, "locations": "keys/*",
                  "after": "a/.."}) == "invalid_page"
    # An object cannot also be a directory in either direction.
    machine.ok({"op": "create", "token": token, "key": "keys/tree/leaf"}, b"leaf")
    assert error({"op": "create", "token": token, "key": "keys/tree"}, b"t") == "path_conflict"
    machine.ok({"op": "create", "token": token, "key": "keys/file"}, b"file")
    assert error({"op": "create", "token": token, "key": "keys/file/child"},
                 b"c") == "path_conflict"
    print("PASS: compiled key grammar accepts the documented edge keys and "
          "refuses invalid, traversal and over-long keys before storage", flush=True)


def provider_layout_contract(machine):
    # serve/ and the publication provider refuse operator layouts that
    # could expose private storage through nginx, serve the private source,
    # put the database inside a served root, or hard-link across mounts
    # (which would force a byte copy). These guards were only covered by the
    # Rust unit layer; no compiled acceptance started the real provider on a
    # rejected layout and proved the refusal.
    layout = machine.root / "layout"
    root = layout / "root"
    for name in ("operator", "user/p0-programs", "user/grant-service/versions",
                 "public", "stage", "private", "ram"):
        (root / name).mkdir(parents=True)
    database, credential = root / "private/grant.db", root / "private/root"
    machine.operator("init", database, credential, check=True)
    shm = Path(tempfile.mkdtemp(prefix="grant-layout-", dir="/dev/shm"))
    try:
        assert os.stat(shm).st_dev != os.stat(root).st_dev, "needs a separate mount"
        (shm / "grant-service/versions").mkdir(parents=True)

        def run(public=None, stage=None, user=None, ram=None, db=None):
            with socket.socket() as s:
                s.bind(("127.0.0.1", 0))
                ffi = s.getsockname()[1]
            env = dict(os.environ,
                       SKRYNIA_ROOT_WASM=str(machine.p0),
                       SKRYNIA_OPERATOR_DIR=str(root / "operator"),
                       SKRYNIA_USER_DIR=str(user or root / "user"),
                       SKRYNIA_GRANT_DATABASE=str(db or database),
                       SKRYNIA_BIND="127.0.0.1:0",
                       SKRYNIA_FFI_BIND=f"127.0.0.1:{ffi}",
                       SKRYNIA_SYSCALL_URL=f"http://127.0.0.1:{ffi}",
                       SKRYNIA_RAM_DIR=str(ram or root / "ram"),
                       SKRYNIA_PUSH_SUBJECT="disabled",
                       PATH_TO_NGINX_SKRYNIA_ROOT=str(public or root / "public"),
                       PATH_TO_PUBLICATION_STAGE=str(stage or root / "stage"))
            proc = subprocess.Popen([machine.host, "serve"], env=env,
                                    stdout=subprocess.PIPE,
                                    stderr=subprocess.STDOUT, text=True)
            started = False
            for _ in range(200):
                if proc.poll() is not None:
                    break
                try:
                    with socket.create_connection(("127.0.0.1", ffi), timeout=.2):
                        started = True
                        break
                except OSError:
                    time.sleep(.05)
            if started:
                proc.terminate()
            try:
                output, _ = proc.communicate(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()
                output, _ = proc.communicate()
            return started, output

        def snapshot():
            return sorted(str(p.relative_to(root / "public"))
                          for p in (root / "public").rglob("*"))

        def refused(fragment, **paths):
            before = snapshot()
            started, output = run(**paths)
            assert not started, output
            assert fragment in output, output
            assert snapshot() == before, "a refused layout created a public entry"

        # The ordinary layout starts; each refusal below changes exactly one
        # root property, so the failure is the guard and not the fixture.
        started, output = run()
        assert started, output
        refused("must share one mount", public=shm)
        refused("must share one mount", stage=shm)
        refused("must share one mount", user=shm)
        (root / "user/p0-programs/public").mkdir()
        refused("public root overlaps private storage",
                public=root / "user/p0-programs/public")
        (root / "public/ram").mkdir()
        refused("public root overlaps private storage", ram=root / "public/ram")
        (root / "public/stage2").mkdir()
        refused("public root overlaps private storage", stage=root / "public/stage2")
        shutil.copyfile(database, root / "public/grant.db")
        (root / "public/grant.db").chmod(0o600)
        refused("database must be outside all publication roots",
                db=root / "public/grant.db")
        database.chmod(0o644)
        try:
            refused("database must be an existing private regular file",
                    db=database)
        finally:
            database.chmod(0o600)
        refused("Not a directory", public=credential)
    finally:
        shutil.rmtree(shm)
    print("PASS: the provider refuses overlapping, cross-mount and non-private "
          "root layouts instead of serving private storage or copying bytes",
          flush=True)


def qualify(machine):
    provider_layout_contract(machine)
    with machine.running(crash=True):
        issued, _ = machine.ok({"op": "issueToken", "id": machine.grant_id, "token": machine.issuer})
        token = issued["userToken"]
        corrupt_read_must_not_acknowledge(machine, token)
        publication_authorization(machine, token)
        publication_refusal_contract(machine, token)
        publication_pin_contract(machine, token)
        publication_withdrawal_contract(machine, token)
        authority_negatives(machine, token)
        unknown_grant_error_contract(machine, token)
        envelope_version_contract(machine)
        request_payload_contract(machine, token)
        busy_admission_contract(machine, token)
        busy_client_retry_contract(machine, token)
        outbox_full_contract(machine, token)
        subscription_contract(machine, token)
        quota_accounting(machine, token)
        capacity_tree_contract(machine, token)
        inspect_result_contract(machine, token)
        vapid_contract(machine, token)
        success_result_contract(machine, token)
        location_matcher_contract(machine, token)
        list_limit_contract(machine, token)
        delegation_subset_contract(machine, token)
        delegate_limits_contract(machine, token)
        key_grammar_contract(machine, token)
        subtree_revocation_contract(machine, token)
        concurrent_mutation_contract(machine, token)
        meta, _ = machine.ok({"op": "create", "token": token, "key": "board/pointer"}, b"first")
        machine.ok({"op": "publish", "token": token, "key": "board/pointer", "ifSha256": meta["sha256"]})
        with concurrent.futures.ThreadPoolExecutor(max_workers=12) as pool:
            jobs = [pool.submit(machine.ok, {"op": "get", "key": "board/pointer"}) for _ in range(8)]
            jobs += [pool.submit(machine.ok, {"op": "create", "token": token, "key": f"board/shard{i}"}, bytes([i])*100_000) for i in range(4)]
            for i, job in enumerate(jobs):
                _, data = job.result()
                if i < 8:
                    assert data == b"first"
        # Send only part of a valid upload and wait for its durable stage.
        # A separate read and write must finish before the upload completes.
        conn = http.client.HTTPConnection("127.0.0.1", machine.port, timeout=30)
        payload = machine.program + frame({"op": "create", "token": token, "key": "board/slow"})
        chunk = b"z" * 131072
        try:
            conn.putrequest("POST", "/")
            conn.putheader("Content-Length", str(len(payload) + len(chunk) * 2))
            conn.endheaders(payload + chunk)
            for _ in range(200):
                with sqlite3.connect(machine.db) as db:
                    staged, = db.execute("SELECT count(*) FROM staged_versions").fetchone()
                if staged:
                    break
                time.sleep(.02)
            assert staged == 1, "upload never entered staging"
            with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
                read = pool.submit(machine.ok, {"op": "get", "key": "board/pointer"})
                write = pool.submit(machine.ok, {"op": "create", "token": token, "key": "board/other"}, b"independent")
                # Allow the incomplete upload to finish even if the assertion
                # fails, so fixture teardown cannot deadlock on the workers.
                try:
                    assert read.result(timeout=10)[1] == b"first"
                    write.result(timeout=10)
                finally:
                    conn.send(chunk)
            resp = conn.getresponse()
            data = resp.read()
            n, = struct.unpack("<I", data[:4])
            assert resp.status == 200 and json.loads(data[4:4+n])["ok"]
            assert machine.ok({"op": "get", "key": "board/slow"})[1] == chunk * 2
        finally:
            conn.close()
        # More bytes than the configured staging budget must be refused
        # without publishing a partial object or leaking the reservation.
        denied, _ = machine.invoke({"op": "create", "token": token, "key": "board/too-big"},
                                   b"x" * 6_100_000)
        assert not denied["ok"], denied
        assert not machine.invoke({"op": "head", "key": "board/too-big"})[0]["ok"]
        with sqlite3.connect(machine.db) as db:
            assert db.execute("SELECT bytes,uploads FROM staging_budget").fetchone() == (0,0)
        machine.ok({"op": "create", "token": token, "key": "board/after-denial"}, b"small")
        replacement, _ = machine.ok({"op": "modify", "token": token, "key": "board/pointer",
                                      "ifSha256": meta["sha256"]}, b"second")
        assert (machine.root / "public/board/pointer").read_bytes() == b"first"
        durable = durable_delivery_setup(machine, token)
    # Abrupt termination after acknowledged writes: same program ID and credentials.
    with machine.running():
        durable_delivery_verify(machine, durable)
        assert machine.ok({"op": "get", "key": "board/pointer"})[1] == b"second"
        for i in range(4):
            assert machine.ok({"op": "get", "key": f"board/shard{i}"})[1] == bytes([i])*100_000
        machine.ok({"op": "publish", "token": token, "key": "board/pointer",
                    "ifSha256": replacement["sha256"]})
        assert (machine.root / "public/board/pointer").read_bytes() == b"second"
        machine.ok({"op": "unpublish", "token": token, "key": "board/pointer"})
        assert not (machine.root / "public/board/pointer").exists()
    # Revocation survives ordinary server restart; only an explicit offline
    # bootstrap can create new root authority. Public data and VAPID survive.
    with machine.running():
        vapid, _ = machine.ok({"op":"vapid"})
        machine.ok({"op":"revokeGrant","id":machine.grant_id,"token":machine.issuer})
        assert not machine.invoke({"op":"create","key":"board/revoked","token":token},b"x")[0]["ok"]
    with machine.running():
        assert machine.ok({"op":"get","key":"board/pointer"})[1] == b"second"
        assert not machine.invoke({"op":"create","key":"board/revoked","token":token},b"x")[0]["ok"]
        assert machine.ok({"op":"vapid"})[0] == vapid
    new_file = machine.root / "private/new-root"
    machine.operator("bootstrap", machine.db, new_file, check=True)
    root_id,issuer = new_file.read_text().splitlines()
    assert root_id != machine.grant_id and issuer != machine.issuer
    assert new_file.stat().st_mode & 0o777 == 0o600
    with machine.running():
        new_token = machine.ok({"op":"issueToken","id":root_id,"token":issuer})[0]["userToken"]
        machine.ok({"op":"create","key":"board/new-root","token":new_token},b"x")
        assert machine.ok({"op":"get","key":"board/pointer"})[1] == b"second"
        assert machine.ok({"op":"vapid"})[0] == vapid
        assert not machine.invoke({"op":"create","key":"board/revoked","token":token},b"x")[0]["ok"]
    assert not list(machine.root.rglob("state.json"))
    print("PASS: HTTP Program 0 dispatch, parallel reads/writes, hard-link publication, crash/restart, credential continuity")


def main():
    parser = argparse.ArgumentParser()
    for flag in ("host", "kernel", "p0", "guest"):
        parser.add_argument("--" + flag, type=Path, required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="grant-db-http-") as tmp:
        qualify(Machine(Path(tmp), args.host.resolve(), args.kernel.resolve(), args.p0.resolve(), args.guest.resolve()))


if __name__ == "__main__":
    main()
