#!/usr/bin/env python3
"""Stopped-state backup/restore: private and public trees in one archive."""
import argparse
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile
import time

from qualify_http import Machine


def qualify(machine, root):
    with machine.running():
        token = machine.ok({"op": "issueToken", "id": machine.grant_id, "token": machine.issuer})[0]["userToken"]
        first = machine.ok({"op": "create", "token": token, "key": "restore/older"}, b"published-v1")[0]
        machine.ok({"op": "publish", "token": token, "key": "restore/older", "ifSha256": first["sha256"]})
        second = machine.ok({"op": "modify", "token": token, "key": "restore/older",
                             "ifSha256": first["sha256"]}, b"private-v2")[0]
        assert second != first
        linked = machine.ok({"op": "create", "token": token, "key": "restore/linked"}, b"same-inode")[0]
        machine.ok({"op": "publish", "token": token, "key": "restore/linked", "ifSha256": linked["sha256"]})
        vapid = machine.ok({"op": "vapid"})[0]
        # Grant authority and accounting are part of the complete data root, not
        # object bytes alone: a child grant with one object and a one-object quota,
        # plus its user credential. A copy that lost or reset the grant metadata
        # could still serve the exported bytes, so pin the exact records here.
        child = machine.ok({"op": "delegate", "token": token, "locations": "restore/child/*",
                            "operations": ["create", "modify", "delete", "list"],
                            "maxBytes": 100000, "maxObjects": 1})[0]
        child_token = machine.ok({"op": "issueToken", "id": child["id"],
                                  "token": child["issuerToken"]})[0]["userToken"]
        machine.ok({"op": "create", "token": child_token, "key": "restore/child/one"}, b"child-exported")
        root_record = machine.ok({"op": "inspect", "id": machine.grant_id, "token": token})[0]
        child_record = machine.ok({"op": "inspect", "id": child["id"], "token": child_token})[0]
        keys = machine.ok({"op": "list", "locations": "restore/*", "token": token})[0]["keys"]
        # A public entry can outlive every private name: after the object is
        # deleted the collector retires its immutable version, leaving the
        # public hard link as the only reference (the database has no
        # publication row). The stopped archive must still carry it.
        only = machine.ok({"op": "create", "token": token,
                           "key": "restore/public-only"}, b"public-only")[0]
        machine.ok({"op": "publish", "token": token, "key": "restore/public-only",
                    "ifSha256": only["sha256"]})
        machine.ok({"op": "delete", "token": token, "key": "restore/public-only",
                    "ifSha256": only["sha256"]})
        public_only = machine.root / "public/restore/public-only"
        assert public_only.read_bytes() == b"public-only"
        versions = machine.root / "user/grant-service/versions"
        for _ in range(400):
            with sqlite3.connect(machine.db) as db:
                retired = db.execute("SELECT count(*) FROM retired_versions").fetchone()[0]
            if retired == 0 and not any(path.is_file() and path.samefile(public_only)
                                       for path in versions.rglob("*")):
                break
            time.sleep(.05)
        else:
            raise AssertionError("published private version name was never reclaimed")
        assert public_only.stat().st_nlink == 1
        assert not machine.invoke({"op": "head", "key": "restore/public-only"})[0]["ok"]
    # Both processes have stopped. Include the DB, root credential, private
    # object versions and separate public links. Do not back up volatile RAM.
    archive = root / "stopped.tar"
    fd = os.open(archive, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    os.close(fd)
    subprocess.run(["tar", "-cpf", str(archive), "-C", str(machine.root),
                    "operator", "user", "private", "public", "stage"], check=True)
    assert archive.stat().st_mode & 0o777 == 0o600
    original = machine.root, machine.db, machine.credential
    restored = root / "restored"
    restored.mkdir()
    subprocess.run(["tar", "-xpf", str(archive), "-C", str(restored)], check=True)
    machine.root = restored
    machine.db = restored / "private/grant.db"
    machine.credential = restored / "private/root"
    assert machine.credential.stat().st_mode & 0o777 == 0o600
    assert machine.credential.read_text().splitlines() == [machine.grant_id, machine.issuer]
    assert (restored / "public/restore/older").read_bytes() == b"published-v1"
    public = restored / "public/restore/linked"
    assert public.stat().st_nlink >= 2
    versions = restored / "user/grant-service/versions"
    assert any(path.is_file() and path.samefile(public) for path in versions.rglob("*"))
    # The public-only entry is exported exactly once and only under public/:
    # the archive carries no private name for its inode.
    names = subprocess.run(["tar", "-tf", str(archive)], capture_output=True,
                           text=True, check=True).stdout.splitlines()
    assert [n for n in names if n.endswith("restore/public-only")] == ["public/restore/public-only"]
    public_only = restored / "public/restore/public-only"
    assert public_only.read_bytes() == b"public-only"
    assert public_only.stat().st_nlink == 1
    assert not any(path.is_file() and path.samefile(public_only)
                   for path in (restored / "user").rglob("*"))
    with sqlite3.connect(machine.db) as db:
        assert db.execute("PRAGMA integrity_check").fetchone() == ("ok",)
    with machine.running():
        assert machine.ok({"op": "get", "key": "restore/older"})[1] == b"private-v2"
        assert machine.ok({"op": "get", "key": "restore/linked"})[1] == b"same-inode"
        assert machine.ok({"op": "vapid"})[0] == vapid
        # The imported root, child grant and listing are exactly the exported
        # ones, and the imported accounting (not fresh defaults) is enforced.
        assert machine.ok({"op": "inspect", "id": machine.grant_id, "token": token})[0] == root_record
        assert machine.ok({"op": "inspect", "id": child["id"], "token": child_token})[0] == child_record
        assert machine.ok({"op": "list", "locations": "restore/*", "token": token})[0]["keys"] == keys
        assert machine.ok({"op": "get", "key": "restore/child/one"})[1] == b"child-exported"
        over = machine.invoke({"op": "create", "token": child_token, "key": "restore/child/two"}, b"over-quota")[0]
        assert over["ok"] is False and over["error"] == "grant_quota_exceeded", over
        machine.ok({"op": "delete", "key": "restore/child/one", "token": child_token})
        assert machine.ok({"op": "inspect", "id": child["id"], "token": child_token})[0]["usage"]["objects"] == 0
        machine.ok({"op": "create", "token": child_token, "key": "restore/child/two"}, b"after-delete")
        machine.ok({"op": "publish", "token": token, "key": "restore/older", "ifSha256": second["sha256"]})
        assert (restored / "public/restore/older").read_bytes() == b"private-v2"
        # Withdrawal authority is part of the imported grant state and needs no
        # live private source: the public entry outlives the private name until
        # it is explicitly withdrawn, withdrawal is repeatable, and it never
        # deletes the private object.
        gone = machine.ok({"op": "create", "token": token, "key": "restore/gone"}, b"withdraw-me")[0]
        machine.ok({"op": "publish", "token": token, "key": "restore/gone", "ifSha256": gone["sha256"]})
        machine.ok({"op": "delete", "token": token, "key": "restore/gone", "ifSha256": gone["sha256"]})
        assert (restored / "public/restore/gone").read_bytes() == b"withdraw-me"
        refused = machine.invoke({"op": "publish", "token": token, "key": "restore/gone",
                                  "ifSha256": gone["sha256"]})[0]
        assert refused["ok"] is False and refused["error"] == "object_not_found", refused
        machine.ok({"op": "unpublish", "token": token, "key": "restore/gone"})
        machine.ok({"op": "unpublish", "token": token, "key": "restore/gone"})
        assert not (restored / "public/restore/gone").exists()
        kept = machine.ok({"op": "create", "token": token, "key": "restore/kept"}, b"keep-me")[0]
        machine.ok({"op": "publish", "token": token, "key": "restore/kept", "ifSha256": kept["sha256"]})
        machine.ok({"op": "unpublish", "token": token, "key": "restore/kept"})
        assert machine.ok({"op": "get", "key": "restore/kept"})[1] == b"keep-me"
        machine.ok({"op": "publish", "token": token, "key": "restore/kept", "ifSha256": kept["sha256"]})
        assert (restored / "public/restore/kept").read_bytes() == b"keep-me"
        # The imported public-only entry has no private source or database row,
        # yet its bytes are served from public/ and it can be withdrawn.
        assert not machine.invoke({"op": "get", "key": "restore/public-only"})[0]["ok"]
        machine.ok({"op": "unpublish", "token": token, "key": "restore/public-only"})
        assert not public_only.exists()
    # Mutations made in the imported copy never reach the original.
    machine.root, machine.db, machine.credential = original
    with machine.running():
        assert machine.ok({"op": "get", "key": "restore/child/one"})[1] == b"child-exported"
        assert machine.ok({"op": "inspect", "id": child["id"], "token": child_token})[0] == child_record
        assert not machine.invoke({"op": "get", "key": "restore/gone"})[0]["ok"]
        assert not (machine.root / "public/restore/gone").exists()
        assert (machine.root / "public/restore/public-only").read_bytes() == b"public-only"
    # A damaged imported database must be refused, never silently replaced by
    # a fresh root while the imported objects remain, and never rewritten.
    corrupt = root / "corrupt"
    corrupt.mkdir()
    subprocess.run(["tar", "-xpf", str(archive), "-C", str(corrupt)], check=True)
    bad = corrupt / "private/grant.db"
    # An interrupted copy that cannot hold the schema page. A truncation at an
    # arbitrary (here half) page boundary can leave every queried b-tree page
    # intact, so SQLite opens it and the workers legitimately rewrite it; that
    # is no longer a damaged-database case. Below one page refusal is exact.
    bad.write_bytes(bad.read_bytes()[:512])
    damaged = bad.read_bytes()
    machine.root = corrupt
    machine.db = bad
    machine.credential = corrupt / "private/root"
    try:
        with machine.running():
            header = machine.invoke({"op": "get", "key": "restore/older"})[0]
            assert header["ok"] is False, header
    except RuntimeError:
        pass  # refused at startup
    assert bad.read_bytes() == damaged, "a refused imported database was rewritten"
    print("PASS: stopped backup restores SQLite, root authority, VAPID, immutable public versions, hard-link identity and a public-only entry that outlived its private name")
    print("PASS: imported grant authority, usage and quota are authoritative, the copy is independent, withdrawal is source-free and repeatable, and a damaged database is refused unrewritten")


def main():
    parser = argparse.ArgumentParser()
    for flag in ("host", "kernel", "p0", "guest"):
        parser.add_argument("--" + flag, type=lambda p: Path(p).resolve(), required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="grant-db-backup-") as tmp:
        root = Path(tmp)
        machine = Machine(root / "original", args.host, args.kernel, args.p0, args.guest)
        try:
            qualify(machine, root)
        finally:
            machine.ram_dir.cleanup()


if __name__ == "__main__":
    main()
