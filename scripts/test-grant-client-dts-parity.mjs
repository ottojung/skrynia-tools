#!/usr/bin/env node
// Export parity between the shared grant browser client and its TypeScript
// declarations. Every runtime function must be typed (otherwise a TS app
// fails its build on a valid import), and every typed function must exist
// (otherwise the declaration promises what the client cannot do). Type-only
// declarations (interfaces, type aliases) are intentionally one-sided: they
// describe shapes, not runtime values.

import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const js = readFileSync(join(root, 'grant-service/client/client.mjs'), 'utf8');
const dts = readFileSync(join(root, 'grant-service/client/client.d.mts'), 'utf8');

// Value exports only: functions and consts. Interfaces and type aliases are
// type-only and intentionally one-sided.
function jsValues(text) {
  const names = new Set();
  for (const match of text.matchAll(/^export\s+(?:async\s+)?function\s+([A-Za-z0-9_]+)/gm)) {
    names.add(match[1]);
  }
  for (const match of text.matchAll(/^export\s+const\s+([A-Za-z0-9_]+)/gm)) {
    names.add(match[1]);
  }
  return names;
}

function dtsValues(text) {
  const names = new Set();
  for (const match of text.matchAll(/^export\s+function\s+([A-Za-z0-9_]+)/gm)) {
    names.add(match[1]);
  }
  for (const match of text.matchAll(/^export\s+(?:declare\s+)?const\s+([A-Za-z0-9_]+)/gm)) {
    names.add(match[1]);
  }
  return names;
}

// Line-level sanity so the regexes above cannot silently match nothing.
assert.ok(/^export\s+(?:async\s+)?function\s+\w+/m.test(js), 'no runtime function exports found');
assert.ok(/^export\s+function\s+\w+/m.test(dts), 'no typed function declarations found');

const runtime = jsValues(js);
const typed = dtsValues(dts);
assert.ok(runtime.size >= 10, `expected a full client surface, saw ${runtime.size}`);
assert.ok(runtime.has('PROTOCOL_VERSION'), 'const exports must participate in the comparison');

for (const name of runtime) {
  assert.ok(typed.has(name), `runtime export ${name} has no TypeScript declaration`);
}
for (const name of typed) {
  assert.ok(runtime.has(name), `TypeScript declaration ${name} has no runtime export`);
}

console.log(`PASS grant client export parity: ${runtime.size}/${typed.size} runtime values typed`);

// The directory entry is what apps import. Its declarations must keep both
// halves: the client re-export and an explicit declaration for every frame
// runtime export (frame.mjs has no .d.mts of its own).
const entryJs = readFileSync(join(root, 'grant-service/client/index.mjs'), 'utf8');
const entryDts = readFileSync(join(root, 'grant-service/client/index.d.mts'), 'utf8');
const frameJs = readFileSync(join(root, 'grant-service/client/frame.mjs'), 'utf8');
assert.ok(/export \* from '\.\/client\.mjs';/.test(entryJs), 'entry must re-export the client');
assert.ok(/export \* from '\.\/frame\.mjs';/.test(entryJs), 'entry must re-export the frame codec');
assert.ok(/export \* from '\.\/client\.mjs';/.test(entryDts), 'entry typings must re-export the client');
const frameValues = [...frameJs.matchAll(/^export\s+function\s+([A-Za-z0-9_]+)/gm)].map((m) => m[1]);
assert.ok(frameValues.length >= 2, `expected frame exports, saw ${frameValues.length}`);
for (const name of frameValues) {
  assert.ok(new RegExp(`export\\s+function\\s+${name}\\b`).test(entryDts),
    `entry typings miss frame export ${name}`);
}
console.log(`PASS directory entry parity: client re-export + ${frameValues.length}/${frameValues.length} frame values typed`);

// Runtime completeness of the entry: importing index.mjs must expose exactly
// the union of the client and frame exports - no missing re-export and no
// surprise extra name that apps could come to depend on.
const { pathToFileURL } = await import('node:url');
async function entryRuntimeParity(base) {
  const load = (file) => import(pathToFileURL(join(base, 'grant-service/client', file)).href);
  const clientModule = await load('client.mjs');
  const frameModule = await load('frame.mjs');
  const entryModule = await load('index.mjs');
  const expected = new Set([...Object.keys(clientModule), ...Object.keys(frameModule)]);
  const actual = new Set(Object.keys(entryModule));
  assert.ok(expected.size >= 10, `expected a full entry surface, saw ${expected.size}`);
  assert.deepEqual([...actual].sort(), [...expected].sort(),
    'index.mjs must re-export exactly the client and frame runtime values');
  return { actual: actual.size, expected: expected.size };
}
const parity = await entryRuntimeParity(root);
console.log(`PASS directory entry runtime exports: ${parity.actual}/${parity.expected} names re-exported`);

// Non-vacuity: a dropped re-export in a copied entry must be detected.
const entryDir = mkdtempSync(join(tmpdir(), 'grant-entry-'));
try {
  mkdirSync(join(entryDir, 'grant-service/client'), { recursive: true });
  for (const file of ['client.mjs', 'frame.mjs', 'index.mjs']) {
    writeFileSync(join(entryDir, 'grant-service/client', file),
      readFileSync(join(root, 'grant-service/client', file)));
  }
  const entryPath = join(entryDir, 'grant-service/client/index.mjs');
  writeFileSync(entryPath, readFileSync(entryPath, 'utf8')
    .replace("export * from './frame.mjs';", ''));
  let rejected = false;
  try { await entryRuntimeParity(entryDir); } catch { rejected = true; }
  assert.ok(rejected, 'a missing entry re-export must be rejected');
  console.log('PASS mutation rejected: entry drops a runtime re-export');
} finally {
  rmSync(entryDir, { recursive: true, force: true });
}
