"""Offline exact-roster regression for deployment artifact verification."""
import hashlib
from pathlib import Path
import tempfile
import unittest

from verify_kit import FILES, verify


class ExactKit(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.kit = Path(self.tmp.name)
        self.tools = "a" * 40
        self.kernel = "b" * 40
        pins = {"tools_head": self.tools, "kernel": self.kernel,
                "kernel_head": self.kernel}
        for key, name in FILES.items():
            data = key.encode()
            (self.kit / name).write_bytes(data)
            pins["sha256_" + key] = hashlib.sha256(data).hexdigest()
        (self.kit / "COMMIT_MANIFEST.txt").write_text(
            "".join(f"{k}={v}\n" for k, v in pins.items()))
        for file, keys in [
            ("SHA256SUMS", ["kernel", "p0", "p1", "echo"]),
            ("SHA256SUMS.p2", ["p2"]),
            ("SHA256SUMS.management", ["management"]),
        ]:
            (self.kit / file).write_text("".join(
                f"{pins['sha256_' + key]}  {FILES[key]}\n" for key in keys))

    def check(self):
        verify(self.kit, self.tools, self.kernel)

    def test_valid(self):
        self.check()

    def test_tampered_management(self):
        (self.kit / FILES["management"]).write_bytes(b"wrong")
        with self.assertRaises(ValueError):
            self.check()

    def test_missing_management(self):
        (self.kit / FILES["management"]).unlink()
        with self.assertRaises(FileNotFoundError):
            self.check()

    def test_extra_roster_entry(self):
        p = self.kit / "SHA256SUMS.management"
        p.write_text(p.read_text() + "a" * 64 + "  root.wasm\n")
        with self.assertRaises(ValueError):
            self.check()

    def test_wrong_kernel(self):
        self.kernel = "c" * 40
        with self.assertRaises(ValueError):
            self.check()


if __name__ == "__main__":
    unittest.main()
