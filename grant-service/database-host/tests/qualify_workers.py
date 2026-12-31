#!/usr/bin/env python3
"""Exercise the real integrated worker startup, delivery receipts and ownership.

The database is fresh for the startup case, so the real WebPush worker can run
without contacting any endpoint. The delivery case then registers
subscriptions whose outcomes are decided without external network: a
structurally invalid path is retired, and an unresolvable host retries with
backoff until the configured attempt cap retires it. Optionally, one real
successful HTTPS delivery is made to a disposable public endpoint.
"""
import argparse
import os
from pathlib import Path
import socket
import sqlite3
import subprocess
import tempfile
import time
from qualify_http import Machine

KEYS = {
    "p256dh": "BOSgwShlW5VWrH-RTshPslWh7iuBSNRsEIkMYOHcqbuZGwBOk4ZlGMVDLvlOSzV4fj6g8KcWQj7BYNXN118cOO8",
    "auth": "rOyFFbLca6PRkVq0KjHmKA",
}


def environment(machine, port, push_subject):
    return dict(os.environ,
               SKRYNIA_FFI_BIND=f"127.0.0.1:{port}",
               SKRYNIA_RAM_DIR=machine.ram_dir.name,
               SKRYNIA_OPERATOR_DIR=str(machine.root / "operator"),
               SKRYNIA_USER_DIR=str(machine.root / "user"),
               SKRYNIA_GRANT_DATABASE=str(machine.db),
               PATH_TO_NGINX_SKRYNIA_ROOT=str(machine.root / "public"),
               PATH_TO_PUBLICATION_STAGE=str(machine.root / "stage"),
               SKRYNIA_PUSH_SUBJECT=push_subject,
               SKRYNIA_PUSH_TOPIC_HEX="00" * 16,
               SKRYNIA_PUSH_POLL_MS="50",
               SKRYNIA_PUSH_MAX_ATTEMPTS="2")


def start_provider(machine, push_subject, log):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    with log.open("ab") as out:
        provider = subprocess.Popen([machine.host, "serve"],
                                    env=environment(machine, port, push_subject),
                                    stdout=out, stderr=out)
    machine.wait_listening(provider, port, log)
    return provider


def wait_until(predicate, message, timeout=30):
    start = time.monotonic()
    while time.monotonic() - start < timeout:
        result = predicate()
        if result:
            return result
        time.sleep(.02)
    raise AssertionError(message)


def delivery(machine, delivery_endpoint):
    # The sender is disabled while the public kernel/guest fixture sets this
    # up, so the pending outbox rows are observable exactly as committed.
    with machine.running():
        token = machine.ok({"op": "issueToken", "id": machine.grant_id,
                            "token": machine.issuer})[0]["userToken"]
        grant = machine.ok({"op": "delegate", "token": token,
                            "locations": "workers/*",
                            "operations": ["create", "delete", "subscribe", "list"],
                            "maxBytes": 100000, "maxObjects": 10})[0]
        user = machine.ok({"op": "issueToken", "id": grant["id"],
                           "token": grant["issuerToken"]})[0]["userToken"]

        def watch(scope, endpoint, events=("create",)):
            sub = machine.ok({"op": "subscribe", "token": user,
                              "locations": scope, "events": list(events),
                              "endpoint": endpoint, "keys": KEYS})[0]
            machine.ok({"op": "create", "token": user, "key": scope.rstrip("*") + "a"},
                       b"a")
            return sub

        # Accepted at registration, refused by the sender's URL policy: the
        # fragment is not part of a valid endpoint path.
        retired = watch("workers/retire/*", "https://push.example.org/retire#path")
        # Accepted at registration, unresolvable at delivery: retry with
        # backoff, then retire at the attempt cap.
        retried = watch("workers/retry/*", "https://nxdomain-push.example.org/push")
        delivered = None
        if delivery_endpoint:
            delivered = watch("workers/deliver/*", delivery_endpoint)
        with sqlite3.connect(machine.db) as db:
            pending = db.execute("SELECT count(*) FROM outbox").fetchone()[0]
        assert pending == (3 if delivered else 2), pending

    log = machine.root / "workers.log"
    provider = start_provider(machine, "mailto:test@example.org", log)
    seen_retry = []
    try:
        def observed():
            with sqlite3.connect(machine.db) as db:
                gone = [db.execute("SELECT count(*) FROM subscriptions WHERE id=?",
                                   (sub["id"],)).fetchone()[0] == 0
                        for sub in (retired, retried)]
                retry = db.execute(
                    "SELECT attempts,next_at FROM outbox WHERE subscription=?",
                    (retried["id"],)).fetchone()
                acked = not delivered or db.execute(
                    "SELECT count(*) FROM outbox WHERE subscription=?",
                    (delivered["id"],)).fetchone()[0] == 0
            if retry and retry[0] == 1 and not seen_retry:
                seen_retry.append(retry)
            return all(gone) and retry is None and acked

        wait_until(observed, "the integrated sender did not retire both "
                             "subscriptions and acknowledge the delivered one")
        assert seen_retry and seen_retry[0][1] > 0, (
            "the retry receipt with backoff was never observable")
        assert provider.poll() is None, log.read_text()
        time.sleep(.2)
        text = log.read_text()
        assert "webpush:" in text, text
        assert "retried: 1" in text and "retired: 1" in text, text
        if delivered:
            assert "acked: 1" in text, text
            with sqlite3.connect(machine.db) as db:
                assert db.execute("SELECT count(*) FROM subscriptions WHERE id=?",
                                  (delivered["id"],)).fetchone()[0] == 1
    finally:
        machine.stop(provider, False)

    # The receipt, not process memory, is what the next provider sees.
    with machine.running():
        for sub in (retired, retried):
            refused = machine.invoke({"op": "unsubscribe", "id": sub["id"],
                                      "capability": sub["capability"]})[0]
            assert refused["ok"] is False and refused["error"] == "not_found", refused
        if delivered:
            # A successful delivery keeps the registration and its capability.
            machine.ok({"op": "unsubscribe", "id": delivered["id"],
                        "capability": delivered["capability"]})
        usage = machine.ok({"op": "inspect", "id": grant["id"],
                            "token": user})[0]["usage"]
        # Grant metadata plus the immutable objects; both subscriptions (and
        # the delivered registration, withdrawn above) released their charge.
        objects = 3 if delivered else 2
        assert usage == {"bytes": 2048 + objects * (512 + 1),
                         "objects": objects}, usage
        assert machine.ok({"op": "get", "key": "workers/retire/a"})[1] == b"a"
        assert machine.ok({"op": "get", "key": "workers/retry/a"})[1] == b"a"
    print("PASS: integrated sender retires a refused endpoint, backs off an "
          "unresolvable one until its cap, and commits those receipts",
          flush=True)
    if delivered:
        print("PASS: integrated sender delivered a real HTTPS wakeup and "
              "acknowledged it", flush=True)


def qualify(machine, delivery_endpoint):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    log = machine.root / "workers.log"
    provider = start_provider(machine, "mailto:test@example.invalid", log)
    try:
        duplicate = subprocess.run(
            [machine.host, "serve"],
            env=dict(environment(machine, 0, "disabled")),
            capture_output=True, timeout=5)
        assert duplicate.returncode != 0, "duplicate provider accepted"
        credentials = machine.root / "private/blocked-bootstrap"
        result = subprocess.run([machine.host, "bootstrap", machine.db, credentials],
                                capture_output=True, timeout=5)
        assert result.returncode != 0 and not credentials.exists()
        # Survive multiple real sender polls and collector ticks.
        time.sleep(2.2)
        assert provider.poll() is None, log.read_text()
    finally:
        machine.stop(provider, False)
    print("PASS: integrated real workers, exclusive provider, offline "
          "bootstrap fencing", flush=True)
    delivery(machine, delivery_endpoint)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for flag in ("host", "kernel", "p0", "guest"):
        parser.add_argument("--" + flag, type=Path, required=True)
    parser.add_argument("--delivery-endpoint", help="disposable public HTTPS "
                        "endpoint returning 2xx, for one real sender delivery")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="grant-db-workers-") as tmp:
        machine = Machine(Path(tmp), args.host.resolve(), args.kernel.resolve(),
                          args.p0.resolve(), args.guest.resolve())
        try:
            qualify(machine, args.delivery_endpoint)
        finally:
            machine.ram_dir.cleanup()
