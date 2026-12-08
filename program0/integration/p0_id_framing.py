#!/usr/bin/env python3
"""Candidate client-side Program 0 request framing: 32 raw ID bytes + payload.

Implements the proposed public-invocation format from tools
docs/intent-records/program-dispatch.md and docs/program0-target-api.md
(merged at 1f77f13): a 32-byte cryptographically random target program ID
followed by opaque payload bytes to end of input. No version/operation byte,
no global token, no caller identity, no transport-specific field.

Program IDs are opaque names, NOT credentials and NOT secret: callers may log,
hex-encode and compare them freely. Never substitute a secret token here and
never treat knowledge of an ID as management authority.

This module is ADDITIVE and independent: it does not change the deployed
token-gating runtime (program0/src/auth.rs) or any existing integration
script. It is a candidate for the migration; the wire is coordinated with
the captain's Program 0 implementation lane.
"""
from __future__ import annotations

ID_LEN = 32


def frame_request(program_id: bytes, payload: bytes = b"") -> bytes:
    """Frame a public Program 0 invocation: ID_LEN raw ID bytes + payload."""
    if not isinstance(program_id, (bytes, bytearray)):
        raise TypeError("program_id must be bytes")
    if len(program_id) != ID_LEN:
        raise ValueError(f"program_id must be exactly {ID_LEN} bytes")
    if not isinstance(payload, (bytes, bytearray)):
        raise TypeError("payload must be bytes")
    return bytes(program_id) + bytes(payload)


def split_request(data: bytes) -> tuple[bytes, bytes]:
    """Split a framed request into (program_id, payload)."""
    if not isinstance(data, (bytes, bytearray)):
        raise TypeError("data must be bytes")
    if len(data) < ID_LEN:
        raise ValueError(f"framed request must carry at least {ID_LEN} ID bytes")
    return bytes(data[:ID_LEN]), bytes(data[ID_LEN:])
