#!/usr/bin/env python3
"""Two real hosts: copying, manual takeover, planned switch and rejoining."""
import argparse
import os
from pathlib import Path
import shutil
import socket
import sqlite3
import subprocess
import tempfile
import threading
import time

from qualify_http import Machine

OTHERS = "--others-are-stopped"


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


class Host(Machine):
    def __init__(self, name, root, args, leader=None):
        self.name = name
        super().__init__(root, args.host, args.kernel, args.p0, args.guest)
        if leader:
            # Only the empty replica database is needed, not a second root.
            for path in (root / "private").iterdir():
                path.unlink()
            self.operator("init-replica", self.db, check=True)
            self.grant_id, self.issuer = leader.grant_id, leader.issuer
        self.link = free_port()
        self.ffi = free_port()
        self.log = root / "server.log"
        self.provider = self.front = None

    def start(self, peers):
        secret = self.root / "secret"
        secret.write_text("a disposable secret of enough length\n".replace(" ", "-"))
        self.env = dict(
            os.environ, SKRYNIA_ROOT_WASM=str(self.p0),
            SKRYNIA_OPERATOR_DIR=str(self.root / "operator"), SKRYNIA_USER_DIR=str(self.root / "user"),
            SKRYNIA_GRANT_DATABASE=str(self.db), SKRYNIA_BIND=f"127.0.0.1:{self.port}",
            SKRYNIA_FFI_BIND=f"127.0.0.1:{self.ffi}", SKRYNIA_SYSCALL_URL=f"http://127.0.0.1:{self.ffi}",
            SKRYNIA_RAM_DIR=self.ram_dir.name, SKRYNIA_PUSH_SUBJECT="disabled",
            PATH_TO_NGINX_SKRYNIA_ROOT=str(self.root / "public"),
            PATH_TO_PUBLICATION_STAGE=str(self.root / "stage"),
            SKRYNIA_REPLICATION_NAME=self.name, SKRYNIA_REPLICATION_POLL_MS="100",
            SKRYNIA_REPLICATION_BIND=f"127.0.0.1:{self.link}", SKRYNIA_REPLICATION_SECRET_FILE=str(secret),
            SKRYNIA_REPLICATION_PEERS=",".join(f"{p.name}=http://127.0.0.1:{p.link}" for p in peers))
        self.seen_log = len(self.log.read_text()) if self.log.exists() else 0
        self.provider = self.spawn(self.host, "serve")

    def spawn(self, *command):
        with self.log.open("ab") as log:
            return subprocess.Popen([str(c) for c in command], env=self.env, stdout=log, stderr=log)

    def serve(self):
        """Start the kernel, as an operator does on the host that leads."""
        self.wait_listening(self.provider, self.ffi, self.log)
        self.front = self.spawn(self.kernel)
        self.wait_listening(self.front, self.port, self.log)

    def stop_front(self):
        if self.front:
            self.stop(self.front, True)
            self.front = None

    def halt(self, crash=True):
        self.stop_front()
        if self.provider:
            self.stop(self.provider, crash)
            self.provider = None

    def serving(self):
        with socket.socket() as s:
            return s.connect_ex(("127.0.0.1", self.ffi)) == 0

    def waits(self):
        """It has started and knows that it may not serve."""
        size = self.seen_log
        until(lambda: "not serving; see resume" in self.log.read_text()[size:], "waiting", [self])
        assert not self.serving()

    def command(self, *args):
        done = self.operator(args[0], self.db, *args[1:], capture_output=True, text=True, env=self.env)
        return done.returncode, done.stdout + done.stderr

    def position(self):
        first = self.command("status")[1].splitlines()[0]
        role, term, position = first.split(", ")
        return role[5:], int(term[5:]), int(position[9:])


def until(check, what, hosts=(), seconds=20):
    end = time.monotonic() + seconds
    while not check():
        if time.monotonic() > end:
            for host in hosts:
                print(host.name, host.command("status"), host.log.read_text()[-2000:])
            raise AssertionError("timed out: " + what)
        time.sleep(.05)


def public(host):
    root = host.root / "public"
    return {str(p.relative_to(root)): p.read_bytes() for p in root.rglob("*") if p.is_file()}


def same_public(want, *hosts):
    """Public links follow an installed checkpoint, a moment later."""
    until(lambda: all(public(h) == want for h in hosts), "public files", hosts)


def qualify(a, b, c):
    hosts = (a, b)
    copied = lambda: a.position()[1:] == b.position()[1:]
    # Even a new leader asks whether another host leads already.
    a.start([b])
    a.waits()
    assert a.command("resume", OTHERS)[0] == 0
    a.serve()
    code, text = a.command("status", "--check", "60")
    assert code != 0 and "b does not copy" in text, "a host that never connected"
    token = a.ok({"op": "issueToken", "id": a.grant_id, "token": a.issuer})[0]["userToken"]
    put = lambda host, key, data, op="create": host.ok({"op": op, "token": token, "key": key}, data)[0]
    one = put(a, "r/one", b"1" * 300_000)
    a.ok({"op": "publish", "token": token, "key": "r/one", "ifSha256": one["sha256"]})
    b.start([a])
    until(copied, "first copy", hosts)
    same_public({"r/one": b"1" * 300_000}, b)
    assert not b.serving(), "a replica must not serve"
    # Follow changes, including a replaced object whose old version is public.
    put(a, "r/one", b"private", "modify")
    put(a, "r/two", b"two")
    until(copied, "later changes", hosts)
    # A monitor learns whether the copy is good, and why it is not.
    for host in hosts:
        assert host.command("status", "--check", "60")[0] == 0, host.command("status")
        assert host.command("verify")[0] == 0, host.command("verify")
    assert b.command("status", "--check", "5")[0] != 0, "a limit below what is recorded"
    two = b.root / "user/grant-service/versions" / sqlite3.connect(b.db).execute(
        "SELECT version FROM objects WHERE key='r/two'").fetchone()[0]
    two.write_bytes(b"owt")
    code, text = b.command("verify")
    assert code != 0 and "r/two" in text and "content has changed" in text, text
    two.write_bytes(b"two")
    # The link requires the secret.
    import http.client
    conn = http.client.HTTPConnection("127.0.0.1", a.link)
    conn.request("GET", "/status?name=b&role=leader&term=99999999999&sequence=0")
    assert conn.getresponse().status == 401

    # The leader keeps serving while its only replica is down.
    b.halt()
    before = len(a.log.read_text())
    noticed = lambda: a.log.read_text()[before:].count("cannot be reached")
    put(a, "r/while-down", b"kept")
    until(noticed, "the leader noticing", hosts)
    put(a, "r/while-down-2", b"kept")
    time.sleep(1)
    assert noticed() == 1, a.log.read_text()[before:]
    assert " changes behind" in a.command("status")[1], a.command("status")
    a.halt()
    # After a restart it cannot know whether the replica took over.
    a.start([b])
    a.waits()
    assert a.command("switch", "b")[0] != 0, "a waiting leader gave its role away"
    code, text = a.command("resume")
    assert code != 0 and "nothing changed" in text, text
    assert a.command("resume", OTHERS)[0] == 0
    # The permission is for that provider alone, not for the next one.
    a.halt()
    a.start([b])
    a.waits()
    assert a.command("resume", OTHERS)[0] == 0
    assert a.command("resume", OTHERS)[0] != 0, "it serves already"
    a.serve()
    assert a.ok({"op": "get", "key": "r/while-down"})[1] == b"kept"
    b.start([a])
    until(copied, "catching up", hosts)
    # With the replica reachable, a restart needs no operator.
    a.halt(crash=False)
    old = a.root.parent / "old"
    shutil.copytree(a.root, old)
    a.start([b])
    a.serve()

    # A leader restored from a backup does not reuse what it has forgotten.
    put(a, "r/newer", b"newer than the backup")
    until(copied, "a change after the backup", hosts)
    a.halt()
    shutil.rmtree(a.root)
    old.rename(a.root)
    a.start([b])
    until(lambda: a.position()[0] == "replica", "noticing the newer term", hosts)
    code, text = a.command("takeover")
    assert code != 0 and "b has a newer copy" in text, text
    assert a.command("takeover", OTHERS)[0] == 0
    a.serve()
    put(a, "r/other", b"other")
    until(copied, "following the restored leader", hosts)

    # A switch to a host that has just failed can be called off.
    b.halt()
    assert a.command("switch", "b")[0] == 0
    until(lambda: not a.serving(), "handing over", hosts)
    assert a.command("resume", OTHERS)[0] == 0
    a.stop_front()
    a.serve()
    # Also before the provider has noticed the switch.
    b.start([a])
    until(copied, "copying again", hosts)
    b.halt()
    assert a.command("switch", "b")[0] == 0
    code, text = a.command("resume", OTHERS)
    assert code == 0, text
    a.stop_front()
    a.serve()
    b.start([a])

    # The leader fails with one change the replica never saw.
    until(copied, "before failure", hosts)
    b.halt()
    code, text = b.command("takeover", OTHERS)
    assert code != 0 and "Start the provider first" in text, text
    put(a, "r/lost", b"lost")
    put(a, "r/two", b"lost edit", "modify")
    a.halt()
    b.start([a])
    time.sleep(1)
    assert b.position()[0] == "replica" and not b.serving(), "a replica promoted itself"
    code, text = b.command("takeover")
    assert code != 0 and "will be lost" in text and "last seen leading" in text, text
    code, text = b.command("takeover", OTHERS)
    assert code == 0, text
    b.serve()
    code, text = b.command("status", "--check", "60")
    assert code != 0 and "a leads too" in text, text
    assert b.ok({"op": "get", "key": "r/two"})[1] == b"two"
    assert not b.invoke({"op": "head", "key": "r/lost"})[0]["ok"]
    put(b, "r/after", b"after")

    # The old leader never serves on its own, even when it cannot reach b.
    b.halt()
    a.start([])
    a.waits()
    a.halt()
    a.start([b])
    a.waits()
    b.start([a])
    b.serve()
    until(copied, "the old leader rejoining", hosts)
    assert a.position()[0] == "replica"
    assert "full pass" not in b.log.read_text(), "rejoining needed a full pass"
    same_public({"r/one": b"1" * 300_000}, a, b)

    # A planned switch loses nothing.
    for i in range(5):
        put(b, f"r/switch-{i}", b"%d" % i)
    assert b.command("switch", "nobody")[0] != 0
    code, text = b.command("switch", "a")
    assert code == 0, text
    until(lambda: a.position()[0] == "leader" and b.position()[0] == "replica", "switch", hosts)
    b.stop_front()
    assert not b.serving()
    a.serve()
    for i in range(5):
        assert a.ok({"op": "get", "key": f"r/switch-{i}"})[1] == b"%d" % i
    put(a, "r/last", b"last")
    until(copied, "following after the switch", hosts)

    # An operator who takes over too early: the old leader is still running.
    assert b.command("takeover", OTHERS)[0] == 0
    until(lambda: a.position()[0] == "replica" and copied(), "the old leader stepping down", hosts)
    assert not a.serving()

    # A new root is a change that only a leader may make.
    b.halt()
    a.halt()
    assert a.command("bootstrap", str(a.root / "private/new-root"))[0] != 0
    assert "replicated" in a.command("bootstrap", str(a.root / "private/new-root"))[1]
    b.start([a])
    a.start([b])

    # A third host joins without anything in the design changing.
    for host in (a, b):
        host.halt()
    a.start([b, c]); b.start([a, c]); c.start([a, b])
    b.serve()
    until(lambda: a.position()[1:] == b.position()[1:] == c.position()[1:], "third host", (a, b, c))
    same_public(public(b), c)
    put(b, "r/three", b"3")
    until(lambda: a.position()[1:] == b.position()[1:] == c.position()[1:], "three hosts", (a, b, c))
    b.halt()
    assert c.command("takeover", OTHERS)[0] == 0
    c.serve()
    assert c.ok({"op": "get", "key": "r/three"})[1] == b"3"
    until(lambda: a.position()[1:] == c.position()[1:], "the other replica following", (a, c))
    b.start([a, c])
    stopping(c, a, b, token)
    print("PASS: copying, bounded catch-up, a restored leader, manual takeover, old leader rejoining, planned switch, three hosts and stopping")


def stopping(leader, replica, third, token):
    """A provider that is asked to stop does so at once, and loses nothing."""
    def ask(host):
        host.provider.terminate()
        begun = time.monotonic()
        # A process that does not handle the signal ends with -15 instead.
        assert host.provider.wait(timeout=10) == 0
        assert time.monotonic() - begun < 5, "stopping took long"
        host.halt()

    hosts, sure = (leader, replica, third), {}
    same = lambda: len({h.position()[1:] for h in hosts}) == 1

    def write(n):
        for i in range(100_000):
            key, data = f"stop/{n}/{i}", b"%d" % i * 20_000
            try:
                leader.ok({"op": "create", "token": token, "key": key}, data)
            except Exception:
                return
            sure[key] = data

    writers = [threading.Thread(target=write, args=(n,)) for n in range(4)]
    for w in writers:
        w.start()
    until(lambda: len(sure) > 20, "writes", hosts)
    # A copy is under way too. What it had is not fetched again.
    ask(replica)
    ask(leader)
    for w in writers:
        w.join()
    replica.start([leader, third])
    leader.start([replica, third])
    leader.serve()
    for key, data in sure.items():
        assert leader.ok({"op": "get", "key": key})[1] == data, key
    until(same, "copies after stopping", hosts)
    for host in hosts:
        assert host.command("verify")[0] == 0, host.command("verify")
    # Also one that waits for the others.
    for host in (replica, third, leader):
        ask(host)
    leader.start([replica, third])
    leader.waits()
    ask(leader)


def main():
    parser = argparse.ArgumentParser()
    for flag in ("host", "kernel", "p0", "guest"):
        parser.add_argument("--" + flag, type=lambda p: Path(p).resolve(), required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="grant-replication-") as tmp:
        a = Host("a", Path(tmp) / "a", args)
        b = Host("b", Path(tmp) / "b", args, a)
        c = Host("c", Path(tmp) / "c", args, a)
        try:
            qualify(a, b, c)
        except BaseException:
            for host in (a, b, c):
                if host.log.exists():
                    print(f"--- {host.name}\n{host.log.read_text()[-3000:]}")
            raise
        finally:
            for host in (a, b, c):
                host.halt()
                host.ram_dir.cleanup()


if __name__ == "__main__":
    main()
