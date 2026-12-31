#!/usr/bin/env python3
"""Exercise the ordinary release CLI against the exact compiled stack."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

from qualify_http import Machine


class Cli:
    """The unmodified grant CLI from the release tuple, as an operator runs it."""

    def __init__(self, machine, binary):
        self.machine, self.binary = machine, binary

    def invoke(self, *args):
        return subprocess.run(
            [str(self.binary), *map(str, args),
             "--endpoint", f"http://127.0.0.1:{self.machine.port}",
             "--program-id", self.machine.program.hex()],
            capture_output=True, text=True)

    def ok(self, *args):
        result = self.invoke(*args)
        assert result.returncode == 0, (args, result.returncode, result.stdout, result.stderr)
        return json.loads(result.stdout) if result.stdout.strip() else None

    def denied(self, *args):
        result = self.invoke(*args)
        assert result.returncode == 1, (args, result.returncode, result.stdout, result.stderr)
        prefix = "denied: "
        assert result.stdout.startswith(prefix), (args, result.stdout, result.stderr)
        return result.stdout[len(prefix):].strip()

    def usage(self, *args):
        result = self.invoke(*args)
        assert result.returncode == 3, (args, result.returncode, result.stdout, result.stderr)
        assert "invalid input: " in result.stdout + result.stderr, (
            args, result.stdout, result.stderr)


def cli_contract(machine, cli):
    # The CLI is the operator's ordinary client for the shared interface: the
    # same compiled guest, program 0 dispatch and credential rules, with its
    # own argument, streaming, output and exit-code behavior.
    root = cli.ok("issue-token", "--issuer", machine.issuer, "--id", machine.grant_id)
    token = root["userToken"]
    child = cli.ok("delegate", "--token", token, "--locations", "cli/*",
                   "--operations", "create,modify,delete,list,delegate,publish",
                   "--max-bytes", "100000", "--max-objects", "10")
    user = cli.ok("issue-token", "--issuer", child["issuerToken"], "--id", child["id"])
    second = cli.ok("issue-token", "--issuer", child["issuerToken"], "--id", child["id"])
    utoken = user["userToken"]

    # Binary create streams the file, and head/get agree with the exact digest.
    payload = machine.root / "payload"
    payload.write_bytes(b"\x00first\nbinary\xff")
    first = cli.ok("create", "--token", utoken, "--key", "cli/a", "--file", payload)
    assert first["bytes"] == len(payload.read_bytes()), first
    assert cli.ok("head", "--key", "cli/a") == first
    out = machine.root / "out"
    assert cli.ok("get", "--key", "cli/a", "--out", out) == first
    assert out.read_bytes() == payload.read_bytes()
    empty = cli.ok("create", "--token", utoken, "--key", "cli/empty")
    assert empty["bytes"] == 0 and cli.ok("head", "--key", "cli/empty") == empty
    assert cli.denied("get", "--key", "cli/missing", "--out", machine.root / "missing") == "object_not_found"
    assert not (machine.root / "missing").exists()

    # A token file is accepted where operators keep credentials.
    token_file = machine.root / "token"
    token_file.write_text(utoken + "\n")
    assert cli.ok("list", "--token-file", token_file, "--locations", "cli/*",
                  "--limit", "2")["keys"] == ["cli/a", "cli/empty"]

    # Listing pages are the server's sorted keys with an exclusive cursor.
    for i in range(3):
        payload.write_bytes(f"value-{i}".encode())
        cli.ok("create", "--token", utoken, "--key", f"cli/k{i}", "--file", payload)
    page = cli.ok("list", "--token", utoken, "--locations", "cli/k*", "--limit", "2")
    assert page["keys"] == ["cli/k0", "cli/k1"] and page["next"] == "cli/k1", page
    rest = cli.ok("list", "--token", utoken, "--locations", "cli/k*",
                  "--limit", "2", "--after", page["next"])
    assert rest["keys"] == ["cli/k2"] and "next" not in rest, rest

    # Conditional replacement is exact; a stale precondition changes nothing.
    replacement = b"replacement" * 100
    payload.write_bytes(replacement)
    modified = cli.ok("modify", "--token", utoken, "--key", "cli/a",
                      "--expect", first["sha256"], "--file", payload)
    assert modified["sha256"] != first["sha256"]
    assert cli.denied("modify", "--token", utoken, "--key", "cli/a",
                      "--expect", first["sha256"], "--file", payload) == "content_mismatch"
    assert machine.ok({"op": "get", "key": "cli/a"})[1] == replacement

    # Publication is a separate operation; withdrawal leaves the private object.
    cli.ok("publish", "--token", utoken, "--key", "cli/a", "--expect", modified["sha256"])
    assert (machine.root / "public/cli/a").read_bytes() == replacement
    cli.ok("unpublish", "--token", utoken, "--key", "cli/a")
    assert not (machine.root / "public/cli/a").exists()
    assert machine.ok({"op": "get", "key": "cli/a"})[1] == replacement

    # Inspect reflects the same authority and accounting as the wire.
    view = cli.ok("inspect", "--token", utoken, "--id", child["id"])
    assert view["id"] == child["id"] and view["parent"] == machine.grant_id, view
    assert view["userCount"] == 2 and view["usage"]["objects"] == 5, view

    # User and issuer credentials stay distinct through the CLI too.
    assert cli.denied("create", "--token", child["issuerToken"], "--key", "cli/x",
                     "--file", payload) == "invalid_grant_user_token"
    assert cli.denied("issue-token", "--issuer", utoken,
                      "--id", child["id"]) == "invalid_grant_issuer_token"
    assert cli.denied("create", "--token", utoken, "--key", "elsewhere/x",
                     "--file", payload) == "location_not_authorized"

    # Revocation is immediate for one user, then for the whole subtree, while
    # the objects themselves remain readable.
    cli.ok("delete", "--token", utoken, "--key", "cli/k0", "--expect",
           machine.ok({"op": "head", "key": "cli/k0"})[0]["sha256"])
    cli.ok("revoke-token", "--issuer", child["issuerToken"], "--id", child["id"],
           "--user", second["userId"])
    assert cli.denied("list", "--token", second["userToken"],
                      "--locations", "cli/*") == "invalid_grant_user_token"
    cli.ok("revoke-grant", "--issuer", child["issuerToken"], "--id", child["id"])
    assert cli.denied("list", "--token", utoken, "--locations", "cli/*") == "invalid_grant_user_token"
    assert machine.ok({"op": "get", "key": "cli/a"})[1] == replacement
    print("PASS: ordinary CLI: credential separation, binary create/get, pagination, CAS, publication and revocation",
          flush=True)


def cli_push_contract(machine, cli):
    # Push management is the remaining CLI operation family. It reaches the
    # same compiled subscription SQL as the wire contract through the real
    # client: capability rotation, update, quota charge and release.
    keys = {
        "p256dh": "BOSgwShlW5VWrH-RTshPslWh7iuBSNRsEIkMYOHcqbuZGwBOk4ZlGMVDLvlOSzV4fj6g8KcWQj7BYNXN118cOO8",
        "auth": "rOyFFbLca6PRkVq0KjHmKA",
    }
    other_keys = {
        "p256dh": "BA4UpaEQCMIhu79HpjI2WdCW2kYun4ExNLiLFdKt8LVftA7SdMg8btXhlnIr9cWE_eqUjfFWROP67LsQ3SegLO8",
        "auth": "A" * 22,
    }
    endpoint = "https://push.example.org/cli"

    def usage(grant):
        return cli.ok("inspect", "--token", grant[1], "--id", grant[0]["id"])["usage"]

    token = cli.ok("issue-token", "--issuer", machine.issuer,
                   "--id", machine.grant_id)["userToken"]
    push = cli.ok("delegate", "--token", token, "--locations", "cli-push/*",
                  "--operations", "subscribe,create", "--max-bytes", "30000",
                  "--max-objects", "4")
    push_token = cli.ok("issue-token", "--issuer", push["issuerToken"],
                        "--id", push["id"])["userToken"]
    # The CLI's vapid call is the same compiled operation as the wire's.
    assert cli.ok("vapid") == machine.ok({"op": "vapid"})[0]

    first = cli.ok("subscribe", "--token", push_token, "--locations", "cli-push/*",
                   "--endpoint-url", endpoint, "--p256dh", keys["p256dh"],
                   "--auth", keys["auth"])
    assert first["deduped"] is False and first["id"] and first["capability"], first
    assert usage((push, push_token)) == {"bytes": 2048 + 4096, "objects": 1}

    # An identical registration needs its capability, deduplicates, rotates
    # that capability and charges nothing again.
    refreshed = cli.ok("subscribe", "--capability", first["capability"],
                       "--locations", "cli-push/*", "--endpoint-url", endpoint,
                       "--p256dh", keys["p256dh"], "--auth", keys["auth"])
    assert refreshed["id"] == first["id"] and refreshed["deduped"] is True
    assert refreshed["capability"] != first["capability"]
    assert cli.denied("unsubscribe", "--id", first["id"],
                      "--capability", first["capability"]) == "invalid_capability"
    assert usage((push, push_token)) == {"bytes": 2048 + 4096, "objects": 1}

    # Updates change only endpoint or both key halves; request-free refusals
    # leave the registration usable.
    cli.ok("update-subscription", "--id", first["id"],
           "--capability", refreshed["capability"],
           "--endpoint-url", "https://push.example.org/cli-moved")
    cli.ok("update-subscription", "--id", first["id"],
           "--capability", refreshed["capability"],
           "--p256dh", other_keys["p256dh"], "--auth", other_keys["auth"])
    cli.usage("update-subscription", "--id", first["id"],
              "--capability", refreshed["capability"])
    cli.usage("update-subscription", "--id", first["id"],
              "--capability", refreshed["capability"], "--p256dh", other_keys["p256dh"])
    cli.ok("update-subscription", "--id", first["id"],
           "--capability", refreshed["capability"], "--endpoint-url", endpoint)

    # An event subset is an independent registration and is charged separately.
    by_event = cli.ok("subscribe", "--token", push_token, "--locations",
                      "cli-push/events/*", "--events", "create, delete",
                      "--endpoint-url", "https://push.example.org/cli-events",
                      "--p256dh", keys["p256dh"], "--auth", keys["auth"])
    assert by_event["deduped"] is False and by_event["id"] != first["id"]
    assert usage((push, push_token)) == {"bytes": 2048 + 2 * 4096, "objects": 2}

    # Sponsored subscriptions are checked against the creating grant and all
    # ancestors: a refusal leaves no subscription or staging behind.
    tight = cli.ok("delegate", "--token", token, "--locations", "cli-push/tight/*",
                   "--operations", "subscribe,create", "--max-bytes", "5000",
                   "--max-objects", "2")
    tight_token = cli.ok("issue-token", "--issuer", tight["issuerToken"],
                         "--id", tight["id"])["userToken"]
    assert cli.denied("subscribe", "--token", tight_token, "--locations",
                      "cli-push/tight/*", "--endpoint-url",
                      "https://push.example.org/cli-tight", "--p256dh",
                      keys["p256dh"], "--auth", keys["auth"]) == "grant_quota_exceeded"
    assert usage((tight, tight_token)) == {"bytes": 2048, "objects": 0}
    assert cli.ok("create", "--token", tight_token,
                  "--key", "cli-push/tight/object")["bytes"] == 0

    # Unsubscribing releases the exact charge. The tight grant's object lies
    # inside this grant's scope, so this grant observes it without ever being
    # consulted for the tight grant's quota checks (the documented
    # shared-keyspace accounting), and ordinary writes remain possible.
    cli.ok("unsubscribe", "--id", first["id"], "--capability", refreshed["capability"])
    cli.ok("unsubscribe", "--id", by_event["id"], "--capability", by_event["capability"])
    assert usage((push, push_token)) == {"bytes": 2048 + 512, "objects": 1}
    assert cli.ok("create", "--token", push_token,
                  "--key", "cli-push/object")["bytes"] == 0
    assert usage((push, push_token)) == {"bytes": 2048 + 2 * 512, "objects": 2}
    print("PASS: ordinary CLI push management: vapid, capability rotation, update, quota and release",
          flush=True)


def cli_error_surface(machine, cli, token):
    # Usage errors are decided before any request: exit 3 and no mutation.
    before = machine.ok({"op": "list", "token": token, "locations": "cli/*"})[0]["keys"]
    cli.usage("levitate")
    cli.usage("create", "--token", token)
    cli.usage("get", "--key", "cli/a")
    after = machine.ok({"op": "list", "token": token, "locations": "cli/*"})[0]["keys"]
    assert after == before, (before, after)
    print("PASS: ordinary CLI rejects unknown operations and missing arguments without a request",
          flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("host", "kernel", "p0", "guest", "cli"):
        parser.add_argument("--" + flag, type=lambda p: Path(p).resolve(), required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="grant-cli-") as tmp:
        machine = Machine(Path(tmp), args.host, args.kernel, args.p0, args.guest)
        try:
            with machine.running():
                cli = Cli(machine, args.cli)
                cli_contract(machine, cli)
                cli_push_contract(machine, cli)
                # A fresh root user token for the request-free error surface.
                token = cli.ok("issue-token", "--issuer", machine.issuer,
                               "--id", machine.grant_id)["userToken"]
                cli_error_surface(machine, cli, token)
        finally:
            machine.ram_dir.cleanup()


if __name__ == "__main__":
    main()
