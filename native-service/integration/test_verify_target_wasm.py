import unittest
from verify_target_wasm import parse


def section(tag, payload):
    assert len(payload) < 128
    return bytes([tag, len(payload)]) + payload


def name(text):
    raw = text.encode()
    return bytes([len(raw)]) + raw


def module(result=0x7e, entry_params=b"\x02\x7f\x7f", start_section=False,
           namespace="skrynia_v3_2", field="read", entry="skrynia_main"):
    types = b"\x02\x60\x03\x7f\x7e\x7e\x01" + bytes([result])
    types += b"\x60" + entry_params + b"\x01\x7f"
    imports = b"\x01" + name(namespace) + name(field) + b"\x00\x00"
    funcs = b"\x01\x01"
    memory = b"\x01\x00\x01"
    exports = b"\x02" + name(entry) + b"\x00\x01" + name("memory") + b"\x02\x00"
    code = b"\x01\x04\x00\x41\x00\x0b"
    return (b"\0asm\x01\0\0\0" + section(1, types) + section(2, imports)
            + section(3, funcs) + section(5, memory) + section(7, exports)
            + (section(8, b"\x01") if start_section else b"") + section(10, code))


class SurfaceTests(unittest.TestCase):
    def test_tiny_valid_module(self):
        self.assertEqual(parse(module()), ["skrynia_main", "memory"])

    def test_wrong_import_result(self):
        with self.assertRaisesRegex(ValueError, "wrong signature for read"):
            parse(module(result=0x7f))

    def test_retired_and_unknown_imports(self):
        for args in [dict(namespace="p0", field="invoke"),
                     dict(namespace="skrynia_v3_1"), dict(field="copy")]:
            with self.assertRaisesRegex(ValueError, "unexpected direct ABI import"):
                parse(module(**args))

    def test_wrong_entry_params(self):
        with self.assertRaisesRegex(ValueError, "skrynia_main must be"):
            parse(module(entry_params=b"\x01\x7f"))

    def test_retired_entry(self):
        with self.assertRaisesRegex(ValueError, "skrynia_main"):
            parse(module(entry="_start"))

    def test_start_section_rejected(self):
        with self.assertRaisesRegex(ValueError, "start section"):
            parse(module(start_section=True))

    def test_truncated_and_duplicate_sections(self):
        for malformed in [module()[:-1], module() + section(7, b"\0")]:
            with self.assertRaises(ValueError):
                parse(malformed)


if __name__ == "__main__":
    unittest.main()
