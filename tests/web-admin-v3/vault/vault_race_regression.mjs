import assert from 'node:assert/strict';
import {decryptVault} from '../../../web-admin-v3/crypto.js';
import {
  createMemoryVaultStorage,
  initializeVault,
  saveVaultSession,
  lockVaultSession,
} from '../../../web-admin-v3/vault.js';

const password = 'correct horse battery staple secret';
const context = 'tools.a.vau.place/default';
const flush = async () => { for (let i = 0; i < 8; i++) await Promise.resolve(); };

// Per-call digest gate, following the schedule control in browser_vault_lock.mjs.
// Only the bytes->hex identity matters; the real SHA-256 path is covered by
// crypto_vault.mjs. Each digest() invocation gets its own gate so two loads of
// the same bytes can be resolved in a chosen order.
function fakeHash(bytes) {
  const out = new Uint8Array(32);
  let h = 2166136261;
  for (const byte of bytes) h = Math.imul(h ^ byte, 16777619);
  for (let i = 0; i < out.length; i++) {
    h = Math.imul(h ^ i, 16777619);
    out[i] = h & 0xff;
  }
  return out;
}
const keyOf = bytes => [...bytes].join(',');
const hashHex = bytes => [...fakeHash(bytes)]
  .map(x => x.toString(16).padStart(2, '0')).join('');

let digestCalls = [];
function gatedDigest(algorithm, bytes) {
  assert.equal(algorithm, 'SHA-256');
  const view = new Uint8Array(bytes);
  const buffer = fakeHash(view).buffer;
  return new Promise((resolve, reject) => {
    digestCalls.push({key: keyOf(view), buffer, resolve, reject, settled: false});
  });
}
function settle(key, error = null) {
  const call = digestCalls.find(c => c.key === key && !c.settled);
  assert.ok(call, `expected a pending digest for ${key}`);
  call.settled = true;
  if (error) call.reject(error);
  else call.resolve(call.buffer);
}
function pending(key) {
  return digestCalls.some(c => c.key === key && !c.settled);
}
async function gateSubtle(name) {
  const previous = Object.getOwnPropertyDescriptor(globalThis.crypto.subtle, name);
  const real = globalThis.crypto.subtle[name].bind(globalThis.crypto.subtle);
  let entered;
  const enteredPromise = new Promise(resolve => { entered = resolve; });
  let release;
  const gate = new Promise(resolve => { release = resolve; });
  Object.defineProperty(globalThis.crypto.subtle, name, {
    value: async (...args) => { entered(); await gate; return real(...args); },
    configurable: true, writable: true,
  });
  return {
    enteredPromise,
    release,
    restore: () => {
      if (previous) Object.defineProperty(globalThis.crypto.subtle, name, previous);
      else delete globalThis.crypto.subtle[name];
    },
  };
}

// (1) First-load digest race in the injected memory adapter. Two loads start
// against old bytes; after the first publishes oldHash a save commits newBytes
// with newHash; a stale second old digest must not overwrite currentDigest.
{
  const previousDigest = Object.getOwnPropertyDescriptor(globalThis.crypto.subtle, 'digest');
  try {
    Object.defineProperty(globalThis.crypto.subtle, 'digest', {
      value: gatedDigest, configurable: true, writable: true,
    });
    digestCalls = [];
    const oldBytes = Uint8Array.of(1, 2, 3);
    const newBytes = Uint8Array.of(4, 5, 6);
    const oldKey = keyOf(oldBytes);
    const newKey = keyOf(newBytes);
    const oldHash = hashHex(oldBytes);
    const newHash = hashHex(newBytes);

    const storage = createMemoryVaultStorage(oldBytes);
    const first = storage.load();
    const second = storage.load();
    await flush();

    // Publish the initial revision, then commit an expected-hash save while a
    // stale first-load digest is still pending.
    settle(oldKey);
    await flush();
    const save = storage.save(newBytes, oldHash);
    await flush();
    settle(newKey);
    await flush();
    const saved = await save;
    assert.equal(saved.digest, newHash);
    while (pending(oldKey)) settle(oldKey);
    await flush();

    const loaded = await Promise.all([first, second]);
    for (const [label, item] of [['first', loaded[0]], ['second', loaded[1]]]) {
      assert.equal(item.digest, hashHex(item.bytes),
        `${label} load returned bytes and digest from different revisions`);
    }
    const current = await storage.load();
    assert.deepEqual(current.bytes, newBytes);
    assert.equal(current.digest, newHash,
      'a stale first-load digest overwrote the committed revision hash');
  } finally {
    if (previousDigest) Object.defineProperty(globalThis.crypto.subtle, 'digest', previousDigest);
    else delete globalThis.crypto.subtle.digest;
  }
}

// A failed first digest must not be cached: a later load retries and still
// returns a bytes/digest pair that matches the current bytes.
{
  const previousDigest = Object.getOwnPropertyDescriptor(globalThis.crypto.subtle, 'digest');
  try {
    Object.defineProperty(globalThis.crypto.subtle, 'digest', {
      value: gatedDigest, configurable: true, writable: true,
    });
    digestCalls = [];
    const bytes = Uint8Array.of(7, 8, 9);
    const key = keyOf(bytes);
    const storage = createMemoryVaultStorage(bytes);
    const first = storage.load();
    await flush();
    settle(key, Error('digest failed once'));
    await assert.rejects(() => first, /digest failed once/);
    const second = storage.load();
    await flush();
    settle(key); // must be a new digest call, not the cached rejection
    const loaded = await second;
    assert.deepEqual(loaded.bytes, bytes);
    assert.equal(loaded.digest, hashHex(bytes));
    const after = await storage.load();
    assert.equal(after.digest, hashHex(bytes));
  } finally {
    if (previousDigest) Object.defineProperty(globalThis.crypto.subtle, 'digest', previousDigest);
    else delete globalThis.crypto.subtle.digest;
  }
}

// (2) Lock while a submitted save is in flight. The write was already sent,
// so it commits and stays readable, but the locked session must not regain its
// secret, plaintext data or revision hash.
{
  const storage = createMemoryVaultStorage();
  const session = await initializeVault(storage, password, context, {schema: 1, a: 1});
  const realSave = storage.save.bind(storage);
  const realLoad = storage.load.bind(storage);
  let saveCalls = 0;
  let entered;
  const enteredPromise = new Promise(resolve => { entered = resolve; });
  let release;
  const gate = new Promise(resolve => { release = resolve; });
  session.storage = {
    kind: 'memory-gated',
    load: realLoad,
    save: async (bytes, expectedDigest) => {
      saveCalls++;
      entered();
      await gate;
      return realSave(bytes, expectedDigest);
    },
  };

  const updated = {schema: 1, a: 2};
  const pendingSave = saveVaultSession(session, updated);
  await enteredPromise;
  lockVaultSession(session);
  assert.equal(session.password, '');
  assert.equal(session.data, null);
  assert.equal(session.hash, null);
  assert.equal(session.unresolved, true);
  release();
  let outcome;
  try { await pendingSave; outcome = null; }
  catch (error) { outcome = error; }
  assert.ok(outcome instanceof Error, 'a save resumed after lock must not resolve silently');
  assert.match(outcome.message, /during save/, 'post-submission guard must reject');
  assert.equal(saveCalls, 1, 'the save was submitted before the lock');
  assert.equal(session.password, '', 'a locked session regained its password');
  assert.equal(session.data, null, 'a locked session regained plaintext data');
  assert.equal(session.hash, null, 'a locked session regained a revision hash');
  assert.equal(session.unresolved, true, 'a locked session became resolved again');
  assert.deepEqual(await decryptVault((await realLoad()).bytes, password, context), updated,
    'the write committed before the lock must remain readable');
}

// (3) Lock during encryption, before the mutation is submitted. No write may
// be attempted at all, and the locked session stays locked.
{
  const storage = createMemoryVaultStorage();
  const session = await initializeVault(storage, password, context, {schema: 1, a: 1});
  const realSave = storage.save.bind(storage);
  const realLoad = storage.load.bind(storage);
  let saveCalls = 0;
  session.storage = {
    kind: 'memory-spy',
    load: realLoad,
    save: async (...args) => { saveCalls++; return realSave(...args); },
  };
  const gated = await gateSubtle('encrypt');
  try {
    const pendingSave = saveVaultSession(session, {schema: 1, a: 2});
    await gated.enteredPromise;
    lockVaultSession(session);
    gated.release();
    let outcome;
    try { await pendingSave; outcome = null; }
    catch (error) { outcome = error; }
    assert.ok(outcome instanceof Error, 'a save locked during encryption must reject');
    assert.match(outcome.message, /no write occurred/, 'pre-submission guard must reject');
    assert.equal(saveCalls, 0, 'a lock before submission must not call storage.save');
    assert.equal(session.password, '');
    assert.equal(session.data, null);
    assert.equal(session.hash, null);
    assert.equal(session.unresolved, true);
    assert.deepEqual(await decryptVault((await realLoad()).bytes, password, context),
      {schema: 1, a: 1}, 'storage must keep the pre-lock value');
  } finally {
    gated.restore();
  }
}

// (4) Caller mutates the object after saveVaultSession started. The encrypted
// bytes and session.data must both describe one snapshot, not a later edit.
{
  const storage = createMemoryVaultStorage();
  const session = await initializeVault(storage, password, context, {schema: 1, a: 1});
  const gated = await gateSubtle('deriveKey');
  try {
    const updated = {schema: 1, a: 2};
    const pendingSave = saveVaultSession(session, updated);
    await gated.enteredPromise;
    updated.a = 99; // before JSON.stringify, which runs after deriveKey resolves
    gated.release();
    await pendingSave;
    assert.deepEqual(session.data, {schema: 1, a: 2},
      'session data must be the snapshot taken at save start');
    assert.deepEqual(await decryptVault((await storage.load()).bytes, password, context),
      {schema: 1, a: 2}, 'encrypted bytes must match the same snapshot');
  } finally {
    gated.restore();
  }
}

console.log('vault digest retry, first-load and lock-race regression tests passed');
