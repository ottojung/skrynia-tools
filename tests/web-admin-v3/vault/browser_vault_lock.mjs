import assert from 'node:assert/strict';
import {createLocalStorageVaultStorage} from '../../../web-admin-v3/browser_storage.js';

const previousStorage = Object.getOwnPropertyDescriptor(globalThis, 'localStorage');
const previousNavigator = Object.getOwnPropertyDescriptor(globalThis, 'navigator');
const previousDigest = Object.getOwnPropertyDescriptor(globalThis.crypto.subtle, 'digest');
function replace(name, value) {
  Object.defineProperty(globalThis, name, {value, configurable: true, writable: true});
}
function restore(name, descriptor) {
  if (descriptor) Object.defineProperty(globalThis, name, descriptor);
  else delete globalThis[name];
}

// save() awaits digest(next) BEFORE requesting the lock, so the winning writer
// is the first digest to complete, not the first save() call. A deterministic
// digest stand-in lets the test schedule that completion explicitly. Only the
// hex identity matters here; real SHA-256 is covered by crypto_vault.mjs.
const hashCache = new Map();
const keyOf = bytes => [...bytes].join(',');
function fakeHash(bytes) {
  const key = keyOf(bytes);
  let out = hashCache.get(key);
  if (!out) {
    out = new Uint8Array(32);
    let h = 2166136261;
    for (const byte of bytes) h = Math.imul(h ^ byte, 16777619);
    for (let i = 0; i < out.length; i++) {
      h = Math.imul(h ^ i, 16777619);
      out[i] = h & 0xff;
    }
    hashCache.set(key, out);
  }
  return out.buffer;
}
let gates = new Map();
function gate(bytes) { gates.set(keyOf(bytes), {open: false, waiters: []}); }
function open(bytes) {
  const g = gates.get(keyOf(bytes));
  assert.ok(g && !g.open, 'expected a closed digest gate');
  g.open = true;
  for (const resolve of g.waiters) resolve();
  g.waiters.length = 0;
}
function subtleDigest(algorithm, bytes) {
  assert.equal(algorithm, 'SHA-256');
  const view = new Uint8Array(bytes);
  const buffer = fakeHash(view);
  const g = gates.get(keyOf(view));
  if (!g || g.open) return Promise.resolve(buffer);
  return new Promise(resolve => g.waiters.push(() => resolve(buffer)));
}
const flush = async () => { for (let i = 0; i < 6; i++) await Promise.resolve(); };

try {
  const values = new Map();
  replace('localStorage', {
    getItem: key => values.get(key) ?? null,
    setItem: (key, value) => values.set(key, value),
  });

  replace('navigator', {});
  assert.throws(() => createLocalStorageVaultStorage('test'), /Web Locks/);

  let tail = Promise.resolve();
  let active = 0;
  let lockRequests = 0;
  replace('navigator', {locks: {
    request: (name, opts, callback) => {
      assert.equal(name, 'skrynia-v3-vault:test');
      assert.equal(opts.mode, 'exclusive');
      lockRequests++;
      const result = tail.then(async () => {
        active++;
        assert.equal(active, 1, 'writes must not overlap');
        try { return await callback(); }
        finally { active--; }
      });
      tail = result.catch(() => {});
      return result;
    }
  }});
  Object.defineProperty(globalThis.crypto.subtle, 'digest', {
    value: subtleDigest, configurable: true, writable: true,
  });

  const a = Uint8Array.from([1, 2, 3]);
  const b = Uint8Array.from([4, 5, 6]);
  const c = Uint8Array.from([7, 8, 9]);
  const pair = () => [createLocalStorageVaultStorage('test'), createLocalStorageVaultStorage('test')];

  async function casRace(firstWins, verifySchedule) {
    values.clear();
    gates = new Map();
    const [first, second] = pair();
    const created = await first.save(a, null);
    assert.deepEqual((await second.load()).bytes, a);
    lockRequests = 0;

    gate(b);
    gate(c);
    const pending = Promise.allSettled([
      first.save(b, created.digest),
      second.save(c, created.digest),
    ]);
    const winner = firstWins ? b : c;
    const loser = firstWins ? c : b;
    if (verifySchedule) {
      await flush();
      assert.equal(lockRequests, 0, 'gated digests must delay every lock request');
      open(winner);
      await flush();
      assert.equal(lockRequests, 1, 'only the first completed digest may request the lock');
    } else {
      open(winner);
    }
    open(loser);
    const results = await pending;

    assert.equal(results.filter(x => x.status === 'fulfilled').length, 1,
      'exactly one writer must succeed');
    const conflict = results.find(x => x.status === 'rejected');
    assert.equal(results.filter(x => x.status === 'rejected').length, 1,
      'the other writer must conflict');
    assert.equal(conflict.reason.code, 'conflict');

    const winnerIndex = results.findIndex(x => x.status === 'fulfilled');
    const winnerBytes = winnerIndex === 0 ? b : c;
    assert.equal(winnerBytes, winner,
      'winner is the first digest to complete, not the first save() call');
    const winnerDigest = results[winnerIndex].value.digest;
    for (const storage of [first, second]) {
      const loaded = await storage.load();
      assert.deepEqual(loaded.bytes, winnerBytes, 'both loads must show the winning writer bytes');
      assert.equal(loaded.digest, winnerDigest, 'loaded digest must equal the returned winner digest');
    }
  }

  // Both digest completion orders, with the gate schedule itself verified.
  await casRace(true, true);
  await casRace(false, true);
  // Repeated stress across both orders; the CAS invariant is re-checked each time.
  for (let i = 0; i < 100; i++) await casRace(i % 2 === 0, false);

  console.log('v3 vault atomic cross-tab lock, stale-session rejection and CAS winner tests passed');
} finally {
  restore('localStorage', previousStorage);
  restore('navigator', previousNavigator);
  if (previousDigest) Object.defineProperty(globalThis.crypto.subtle, 'digest', previousDigest);
  else delete globalThis.crypto.subtle.digest;
}
