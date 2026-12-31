#!/usr/bin/env python3
"""Exercise the HTTP contract across two containers on a private FFI network.

Normal mode uses the exact supplied kernel and provider images. Development
mode bind-mounts native host artifacts and their runtime store into a local
base image; it tests network/mount boundaries, not image reproducibility.
"""
import argparse
import http.client
import os
from contextlib import contextmanager
from pathlib import Path
import subprocess
import tempfile
import time
import uuid

from qualify_http import Machine, qualify


class ContainerMachine(Machine):
    def __init__(self, args, root):
        self.args = args
        super().__init__(root, args.host, args.kernel, args.p0, args.guest)
        self.prefix = "skrynia-qual-" + uuid.uuid4().hex[:12]
        self.ffi = self.prefix + "-ffi"
        self.front = self.prefix + "-front"
        self.provider = self.prefix + "-provider"
        self.server = self.prefix + "-kernel"

    def operator(self, operation, *paths, **kwargs):
        if self.args.dev_runtime_store:
            return super().operator(operation, *paths, **kwargs)
        # Normal image qualification initializes and bootstraps with the
        # exact image, not a separately built host binary. The provider
        # never needs network access for these offline operator actions.
        assert operation in ("init", "bootstrap", "root")
        self.prepare_owner()
        env = kwargs.pop("env", {})
        options = [self.args.engine, "run", "--rm", "--pull=never", "--read-only",
                   "--network", "none", "--user", self.args.user,
                   "--tmpfs", "/tmp:rw,noexec,nosuid,nodev",
                   "-v", f"{self.root}:/fixture:rw"]
        for key in ("SKRYNIA_MAX_STAGING_BYTES", "SKRYNIA_MAX_STAGING_UPLOADS"):
            if key in env:
                options += ["-e", f"{key}={env[key]}"]
        return subprocess.run([*options, self.args.provider_image, operation,
                               *["/fixture/" + str(Path(p).relative_to(self.root))
                                 for p in paths]], **kwargs)

    def cmd(self, *args, check=True):
        return subprocess.run([self.args.engine, *map(str, args)], check=check,
                              text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)

    def wait_container(self, name, port=None):
        for _ in range(300):
            state = self.cmd("inspect", "--format", "{{.State.Running}}", name, check=False)
            if state.returncode != 0 or state.stdout.strip() != "true":
                raise RuntimeError(self.cmd("logs", name, check=False).stderr)
            try:
                if port is None:
                    ready = self.cmd("exec", name, "bash", "-c",
                                     "exec 3<>/dev/tcp/127.0.0.1/8787", check=False)
                    if ready.returncode == 0:
                        return
                else:
                    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=.5)
                    try:
                        connection.request("POST", "/version", b"")
                        response = connection.getresponse()
                        if response.status == 200:
                            response.read()
                            return
                    finally:
                        connection.close()
            except (OSError, http.client.HTTPException):
                pass
            time.sleep(.1)
        raise RuntimeError(f"{name} not ready")

    def launch(self, name, image, binary, env, mounts, networks, extra, command):
        opts = ["run", "-d", "--name", name, "--pull=never", "--read-only",
                "--user", self.args.user, "--tmpfs", "/tmp:rw,noexec,nosuid,nodev"]
        for network in networks:
            opts += ["--network", network]
        for key, value in env.items():
            opts += ["-e", f"{key}={value}"]
        for host, container, mode in mounts:
            opts += ["-v", f"{host}:{container}:{mode}"]
        if self.args.dev_runtime_store:
            opts += ["-v", f"{self.args.dev_runtime_store}:/gnu/store:ro",
                     "-v", f"{binary}:/qualify-binary:ro", "--entrypoint", "/qualify-binary"]
        self.cmd(*opts, *extra, image, *command)
        uid, gid = self.args.user.split(":")
        assert self.cmd("exec", name, "id", "-u").stdout.strip() == uid
        assert self.cmd("exec", name, "id", "-g").stdout.strip() == gid

    def prepare_owner(self):
        # Explicitly opt in only when running the fixture as root in the
        # container engine's user namespace (e.g. podman unshare). The
        # fixture owns these disposable trees; never chown the supplied
        # binaries, program artifacts or external storage.
        if not self.args.map_fixture_owner:
            return
        uid, gid = map(int, self.args.user.split(":"))
        for root in (self.root, Path(self.ram_dir.name)):
            for directory, dirs, files in os.walk(root):
                os.chown(directory, uid, gid, follow_symlinks=False)
                for name in files:
                    os.chown(Path(directory) / name, uid, gid, follow_symlinks=False)

    @contextmanager
    def running(self, crash=False):
        shared = [(self.ram_dir.name, "/private/ram", "rw")]
        try:
            self.prepare_owner()
            self.cmd("network", "create", "--internal", self.ffi)
            self.cmd("network", "create", self.front)
            self.launch(self.provider, self.args.provider_image, self.host,
                        dict(SKRYNIA_FFI_BIND="0.0.0.0:8787",
                             SKRYNIA_RAM_DIR="/private/ram",
                             SKRYNIA_OPERATOR_DIR="/storage/operator",
                             SKRYNIA_USER_DIR="/storage/user",
                             SKRYNIA_GRANT_DATABASE="/storage/" + str(self.db.relative_to(self.root)),
                             PATH_TO_PUBLICATION_STAGE="/storage/stage",
                             PATH_TO_NGINX_SKRYNIA_ROOT="/storage/public",
                             SKRYNIA_PUSH_SUBJECT="disabled"),
                        shared + [(self.root, "/storage", "rw")],
                        [self.ffi], ["--network-alias", "ffi"], ["serve"])
            self.wait_container(self.provider)
            # The provider must have no published host port.
            assert not self.cmd("port", self.provider).stdout.strip()
            self.launch(self.server, self.args.kernel_image, self.kernel,
                        dict(SKRYNIA_BIND="0.0.0.0:17380",
                             SKRYNIA_SYSCALL_URL="http://ffi:8787",
                             SKRYNIA_RAM_DIR="/private/ram",
                             SKRYNIA_OPERATOR_DIR="/private/operator",
                             SKRYNIA_USER_DIR="/private/user",
                             SKRYNIA_ROOT_WASM="/private/program0.wasm"),
                        shared + [(self.root / "operator", "/private/operator", "rw"),
                                  (self.root / "user", "/private/user", "rw"),
                                  (self.p0, "/private/program0.wasm", "ro")],
                        [self.ffi, self.front], ["-p", f"127.0.0.1:{self.port}:17380"], [])
            self.wait_container(self.server, self.port)
            # The kernel is not given the DB, public tree, or provider stage.
            self.cmd("exec", self.server, "sh", "-c",
                     "test ! -e /storage && test ! -e /private/db")
            yield
        except BaseException:
            for name in (self.server, self.provider):
                log = self.cmd("logs", name, check=False)
                print(name, log.stdout[-4000:], log.stderr[-4000:], flush=True)
            raise
        finally:
            for name in (self.server, self.provider):
                if crash:
                    self.cmd("kill", name, check=False)
                else:
                    self.cmd("stop", "--time", "5", name, check=False)
                self.cmd("rm", "-f", name, check=False)
            for network in (self.front, self.ffi):
                self.cmd("network", "rm", network, check=False)


def main():
    parser = argparse.ArgumentParser()
    for flag in ("host", "kernel", "p0", "guest"):
        parser.add_argument("--" + flag, type=lambda p: Path(p).resolve(), required=True)
    parser.add_argument("--engine", default="podman")
    parser.add_argument("--kernel-image", required=True)
    parser.add_argument("--provider-image", required=True)
    parser.add_argument("--user", default="1000:1000")
    parser.add_argument("--dev-runtime-store", type=Path)
    parser.add_argument("--map-fixture-owner", action="store_true",
                        help="chown disposable trees from the container engine user namespace")
    args = parser.parse_args()
    if args.map_fixture_owner and os.geteuid() != 0:
        parser.error("--map-fixture-owner requires namespace root")
    with tempfile.TemporaryDirectory(prefix="grant-db-container-") as tmp:
        machine = ContainerMachine(args, Path(tmp))
        try:
            qualify(machine)
        finally:
            machine.ram_dir.cleanup()
    print("PASS: separate container network and mount boundaries" +
          (" (bind-mounted development binaries)" if args.dev_runtime_store else " (supplied images)"))


if __name__ == "__main__":
    main()
