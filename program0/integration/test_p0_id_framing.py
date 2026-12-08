#!/usr/bin/env python3
"""Standalone unit tests for the candidate program-ID request framing.

Runnable with a bare interpreter, no kernel build, no network, no secrets:
    python3 program0/integration/test_p0_id_framing.py
Exit nonzero on any failure.
"""
from __future__ import annotations

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from p0_id_framing import ID_LEN, frame_request, split_request


def check(name, cond):
    print(("PASS " if cond else "FAIL ") + name)
    if not cond:
        raise SystemExit(1)


def main() -> int:
    check("id_len_is_32", ID_LEN == 32)

    prog = bytes(range(32))
    payload = b"opaque-payload-bytes"
    framed = frame_request(prog, payload)
    check("exact_bytes_id_then_payload", framed == prog + payload)
    check("length_is_32_plus_payload", len(framed) == 32 + len(payload))
    check("no_version_or_token_prefix", framed[:32] == prog)

    check("empty_payload_ok", frame_request(prog) == prog)
    check("large_payload_ok", frame_request(prog, b"x" * 65536) == prog + b"x" * 65536)
    check("bytearray_accepted", frame_request(bytearray(prog), bytearray(payload)) == prog + payload)

    for bad in (b"", prog[:31], prog + b"\x00", "not-bytes"):
        try:
            frame_request(bad, payload)
        except (ValueError, TypeError):
            check(f"rejects_bad_id_{len(bad) if isinstance(bad, bytes) else 'str'}", True)
        else:
            check(f"rejects_bad_id_{bad!r}", False)
    try:
        frame_request(prog, "not-bytes")
    except TypeError:
        check("rejects_non_bytes_payload", True)
    else:
        check("rejects_non_bytes_payload", False)

    got_id, got_payload = split_request(framed)
    check("split_round_trip", got_id == prog and got_payload == payload)
    check("split_id_only", split_request(prog) == (prog, b""))
    for bad in (b"", prog[:31], "not-bytes"):
        try:
            split_request(bad)
        except (ValueError, TypeError):
            check("split_rejects_truncated", True)
        else:
            check("split_rejects_truncated", False)

    # IDs are non-secret opaque names: safe to log as hex, unlike bearer tokens.
    check("id_hex_loggable", prog.hex() == "".join(f"{b:02x}" for b in range(32)))

    print("P0_ID_FRAMING_OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
