#!/usr/bin/env node
// The shared browser client may only expose the operations the grant protocol
// defines, and its TypeScript surface must say the same. Drift in any of the
// three places is a real defect: an extra op is an unratified wire surface, and
// a missing one silently breaks an app the protocol promises. Compares
// grant-service/protocol.md's operation table with client.mjs's OPERATIONS set
// and client.d.mts's GrantOperation union, pins the per-op header fields that
// clients rely on, and proves the comparison is non-vacuous.

import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const FILES = {
  protocol: 'grant-service/protocol.md',
  client: 'grant-service/client/client.mjs',
  dts: 'grant-service/client/client.d.mts',
};

function protocolOps(text) {
  const start = text.indexOf('| op |');
  assert.ok(start >= 0, 'protocol operation table not found');
  const end = text.indexOf('\n\n', start);
  const table = text.slice(start, end < 0 ? text.length : end);
  const ops = new Set();
  for (const line of table.split('\n')) {
    const match = line.match(/^\| ([A-Za-z][A-Za-z0-9]*) \|/);
    if (match && match[1] !== 'op') ops.add(match[1]);
  }
  return ops;
}

function protocolFields(text) {
  const start = text.indexOf('| op |');
  assert.ok(start >= 0, 'protocol operation table not found');
  const end = text.indexOf('\n\n', start);
  const table = text.slice(start, end < 0 ? text.length : end);
  const fields = {};
  for (const line of table.split('\n')) {
    const match = line.match(/^\| ([A-Za-z][A-Za-z0-9]*) \| ([^|]+) \|/);
    if (!match || match[1] === 'op') continue;
    fields[match[1]] = match[2].split(',')
      .map((part) => part.trim().replace(/\?$/, '').replace(/\s*\(.*$/, '').trim())
      .filter(Boolean);
  }
  return fields;
}

function clientOps(text) {
  const match = text.match(/const OPERATIONS = new Set\(\[([\s\S]*?)\]\);/);
  assert.ok(match, 'client OPERATIONS set not found');
  return new Set([...match[1].matchAll(/'([A-Za-z][A-Za-z0-9]*)'/g)].map((m) => m[1]));
}

function dtsOps(text) {
  const match = text.match(/export type GrantOperation = ([^;]+);/);
  assert.ok(match, 'GrantOperation union not found');
  return new Set([...match[1].matchAll(/'([A-Za-z][A-Za-z0-9]*)'/g)].map((m) => m[1]));
}

const sorted = (set) => [...set].sort();

function check(texts) {
  const declared = protocolOps(texts.protocol);
  const implemented = clientOps(texts.client);
  const typed = dtsOps(texts.dts);
  assert.ok(declared.size >= 10, `protocol table looks vacuous: ${declared.size} ops`);
  assert.deepEqual(sorted(implemented), sorted(declared),
    'client operation set must equal the protocol operation table');
  assert.deepEqual(sorted(typed), sorted(declared),
    'GrantOperation union must equal the protocol operation table');

  // Public reads carry no token, delegate carries the exact quota fields and
  // object writes carry a scoped token.
  const fields = protocolFields(texts.protocol);
  assert.deepEqual(fields.get, ['key'], 'get must stay a tokenless key read');
  assert.deepEqual(fields.head, ['key'], 'head must stay a tokenless key read');
  assert.deepEqual(fields.vapid, ['none'], 'vapid must stay tokenless');
  assert.deepEqual(fields.delegate,
    ['token', 'locations', 'operations', 'maxBytes', 'maxObjects']);
  assert.deepEqual(fields.issueToken, ['token', 'id']);
  assert.ok(fields.list.includes('token') && fields.list.includes('locations'),
    'list must stay a token-scoped locations read');
  for (const op of ['create', 'modify', 'delete']) {
    assert.ok(fields[op].includes('token'), `${op} must stay a token-scoped write`);
  }
}

const read = () => Object.fromEntries(
  Object.entries(FILES).map(([name, path]) => [name, readFileSync(join(root, path), 'utf8')]));

check(read());
console.log('PASS grant client, typings and protocol declare the same operations');

function mutated(edits) {
  const texts = read();
  for (const [name, edit] of Object.entries(edits)) texts[name] = edit(texts[name]);
  const dir = mkdtempSync(join(tmpdir(), 'grant-ops-'));
  for (const [name, text] of Object.entries(texts)) writeFileSync(join(dir, name), text);
  return { dir, texts };
}

const cases = [
  ['client drops an operation', { client: (c) => c.replace("'unsubscribe'", "'unsubscribed'") }],
  ['client invents an operation', { client: (c) => c.replace("'unsubscribe'", "'unsubscribe','teleport'") }],
  ['protocol drops an operation', { protocol: (p) => p.replace(/^\| unsubscribe \|.*$/m, '') }],
  ['typings drop an operation', { dts: (d) => d.replace("'unsubscribe'", "'unsubscribed'") }],
  ['typings invent an operation', { dts: (d) => d.replace("'unsubscribe'", "'unsubscribe' | 'teleport'") }],
  ['protocol gives get a token', { protocol: (p) => p.replace('| get | key |', '| get | key, token |') }],
  ['protocol drops delegate maxBytes', { protocol: (p) => p.replace(
    '| delegate | token, locations, operations, maxBytes, maxObjects |',
    '| delegate | token, locations, operations, maxObjects |') }],
  ['protocol gives head a token', { protocol: (p) => p.replace('| head | key |', '| head | key, token |') }],
];
let failures = 0;
for (const [name, edits] of cases) {
  const { dir, texts } = mutated(edits);
  try {
    let rejected = false;
    try { check(texts); } catch { rejected = true; }
    console.log(`${rejected ? 'PASS' : 'FAIL'} mutation rejected: ${name}`);
    if (!rejected) failures += 1;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
if (failures) throw new Error(`${failures} mutation(s) were not rejected`);
console.log('PASS protocol/client/typings operation parity guard is non-vacuous');
