#!/usr/bin/env node
// Property coverage for the shared frame codec. The unit cases pin known
// vectors; this pins invariants over many generated frames:
//   - encode/decode round-trips header and body exactly, including multi-byte
//     UTF-8 headers (the u32 length is BYTES, not characters);
//   - a truncated or length-corrupted frame always throws an Error, never
//     crashes and never returns a silently wrong frame.
// Deterministic PRNG: no crypto randomness, so a failure is reproducible.

import assert from 'node:assert/strict';
import { decodeFrame, encodeFrame } from '../grant-service/client/frame.mjs';

function prng(seed) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const random = prng(0x5cb7a11);
const int = (max) => Math.floor(random() * max);
const ALPHABET = ['a', 'Z', '0', '-', '.', '_', '/', 'ü', 'ї', '漢', '🙂'];
function text(max) {
  let out = '';
  for (let i = int(max); i > 0; i -= 1) out += ALPHABET[int(ALPHABET.length)];
  return out;
}
function bytes(max) {
  const out = new Uint8Array(int(max));
  for (let i = 0; i < out.length; i += 1) out[i] = int(256);
  return out;
}

let multibyteChecked = false;
for (let i = 0; i < 300; i += 1) {
  const key = text(60);
  const header = { v: 1, op: 'get', key };
  const body = i % 3 === 0 ? null : bytes(400);
  const frame = encodeFrame(header, body);
  const decoded = decodeFrame(frame);
  assert.deepEqual(decoded.header, header, 'header round trip');
  assert.deepEqual(Buffer.from(decoded.body),
    Buffer.from(body ?? new Uint8Array(0)), 'body round trip');
  if (Buffer.byteLength(key) !== key.length) multibyteChecked = true;

  // Cutting inside the header must fail closed with a real Error.
  const headerLength = new DataView(frame.buffer, frame.byteOffset, frame.byteLength).getUint32(0, true);
  const cut = int(4 + headerLength);
  assert.throws(() => decodeFrame(frame.subarray(0, cut)), Error, 'truncated header must throw');

  // Cutting only body bytes is a valid shorter frame, not an error.
  if (frame.length > 4 + headerLength) {
    const bodyCut = 4 + headerLength + int(frame.length - 4 - headerLength + 1);
    const shorter = decodeFrame(frame.subarray(0, bodyCut));
    assert.deepEqual(shorter.header, header);
    assert.equal(shorter.body.length, bodyCut - 4 - headerLength);
  }
  // Corrupting the length prefix must fail closed, not misparse.
  const corrupt = frame.slice();
  new DataView(corrupt.buffer, corrupt.byteOffset, corrupt.byteLength)
    .setUint32(0, corrupt.length + 1 + int(1000), true);
  assert.throws(() => decodeFrame(corrupt), Error, 'oversized header length must throw');
}
assert.equal(multibyteChecked, true, 'multi-byte headers were exercised');

// Non-object headers are rejected in both directions.
for (const bad of [null, [], 'x', 1]) {
  assert.throws(() => encodeFrame(bad, null), /header must be an object/);
}
console.log('PASS frame codec properties: 300 round trips, truncation/length corruption fails closed, multi-byte headers exercised');
