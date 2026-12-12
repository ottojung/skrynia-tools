"""Build-script contract; exercises the actual Rust build script in isolation."""
from pathlib import Path
import os
import subprocess
import tempfile
import unittest

BUILD = Path(__file__).resolve().parents[1] / "build.rs"
HEADER = b"\0asm\x01\0\0\0"
# A syntactically nonempty custom section; full surface validation is separate.
MODULE = HEADER + b"\0\x01\0"


class WorkerBuild(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temp = tempfile.TemporaryDirectory(prefix="skrynia-manager-build-")
        cls.root = Path(cls.temp.name)
        cls.bin = cls.root / "build-script"
        cls.crate = cls.root / "program-management"
        cls.crate.mkdir()
        subprocess.run(["rustc", "--edition=2024", str(BUILD), "-o", str(cls.bin)],
                       env={**os.environ, "CARGO_MANIFEST_DIR": str(cls.crate)}, check=True)

    @classmethod
    def tearDownClass(cls):
        cls.temp.cleanup()

    def run_build(self, target="wasm32-unknown-unknown", supervisor=True, override=None):
        env = {**os.environ, "TARGET": target, "PROFILE": "release"}
        for key in ("CARGO_TARGET_DIR", "CARGO_FEATURE_SUPERVISOR_ENTRY",
                    "SKRYNIA_MGMT_WORKER_WASM"):
            env.pop(key, None)
        if supervisor:
            env["CARGO_FEATURE_SUPERVISOR_ENTRY"] = "1"
        if override is not None:
            env["SKRYNIA_MGMT_WORKER_WASM"] = str(override)
        return subprocess.run([str(self.bin)], cwd=self.crate, env=env,
                              capture_output=True, text=True)

    def test_host_and_worker_dependency_do_not_embed(self):
        for target, feature in [("x86_64-unknown-linux-gnu", True),
                                ("wasm32-unknown-unknown", False)]:
            result = self.run_build(target, feature, "missing.wasm")
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertNotIn("cargo:rustc-env=", result.stdout)

    def test_missing_empty_and_wrong_version_fail(self):
        for data in (None, b"", HEADER, b"\0asm\x02\0\0\0X"):
            path = self.crate / "invalid.wasm"
            if data is None:
                path.unlink(missing_ok=True)
            else:
                path.write_bytes(data)
            result = self.run_build(override=path)
            self.assertNotEqual(result.returncode, 0, result.stdout)
            self.assertNotIn("cargo:rustc-env=", result.stdout)

    def test_relative_override_canonicalized_and_watched(self):
        path = self.crate / "worker.wasm"
        path.write_bytes(MODULE)
        result = self.run_build(override="worker.wasm")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(f"cargo:rustc-env=MGMT_WORKER_WASM={path}", result.stdout)
        self.assertIn(f"cargo:rerun-if-changed={path}", result.stdout)

    def test_default_path_and_absent_default(self):
        path = self.root / "target/wasm32-unknown-unknown/release/skrynia_program_management_worker.wasm"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.unlink(missing_ok=True)
        self.assertNotEqual(self.run_build().returncode, 0)
        path.write_bytes(MODULE)
        result = self.run_build()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(f"cargo:rustc-env=MGMT_WORKER_WASM={path}", result.stdout)
        path.unlink()


if __name__ == "__main__":
    unittest.main()
