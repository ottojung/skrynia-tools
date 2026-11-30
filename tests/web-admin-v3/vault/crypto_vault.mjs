import assert from 'node:assert/strict';
import {decryptVault, encryptVault, digest} from '../../../web-admin-v3/crypto.js';
import {
  createMemoryVaultStorage,
  createVaultSession,
  initializeVault,
  saveVaultSession,
  lockVaultSession,
} from '../../../web-admin-v3/vault.js';

const password = 'correct horse battery staple secret';
const context = 'tools.a.vau.place/default';

{
  const value = {schema: 1, native: null, notes: ['ok'], nested: {x: 1}};
  const bytes = await encryptVault(value, password, context);
  const out = await decryptVault(bytes, password, context);
  assert.deepEqual(out, value);
  const text = new TextDecoder().decode(bytes);
  assert.equal(text.includes(password), false);
  assert.equal(text.includes('notes'), false);
  await assert.rejects(() => decryptVault(bytes, 'wrong-password', context), /Unlock failed/);
  await assert.rejects(() => decryptVault(bytes, password, 'other-context'), /Unlock failed/);
}

{
  const storage = createMemoryVaultStorage();
  const initial = {schema: 1, native: {endpoint: 'https://example.invalid/p0'}, pending: null};
  const session = await initializeVault(storage, password, context, initial);
  assert.equal(session.unresolved, false);
  const loaded = await createVaultSession(storage, password, context);
  assert.deepEqual(loaded.data, initial);
  const updated = {schema: 1, native: initial.native, pending: {op: 'x'}};
  await saveVaultSession(session, updated);
  assert.deepEqual(session.data, updated);
  const reloaded = await createVaultSession(storage, password, context);
  assert.deepEqual(reloaded.data, updated);
}

{
  const storage = createMemoryVaultStorage();
  const a = await initializeVault(storage, password, context, {schema: 1, a: 1});
  const b = await createVaultSession(storage, password, context);
  await saveVaultSession(a, {schema: 1, a: 2});
  await assert.rejects(() => saveVaultSession(b, {schema: 1, a: 3}), /modified elsewhere/);
  assert.equal(b.unresolved, false);
}

{
  const storage = createMemoryVaultStorage();
  const session = await initializeVault(storage, password, context, {schema: 1, a: 1});
  const badStorage = {
    async load() { return storage.load(); },
    async save() { throw Error('disk vanished'); },
  };
  session.storage = badStorage;
  await assert.rejects(() => saveVaultSession(session, {schema: 1, a: 2}), /disk vanished/);
  assert.equal(session.unresolved, true);
  await assert.rejects(() => saveVaultSession(session, {schema: 1, a: 3}), /outcome unknown/);
}


{
  const storage = createMemoryVaultStorage();
  const session = await initializeVault(storage, password, context, {schema: 1, a: 1});
  lockVaultSession(session);
  assert.equal(session.password, '');
  assert.equal(session.data, null);
  assert.equal(session.unresolved, true);
  await assert.rejects(() => saveVaultSession(session, {schema: 1, a: 2}), /outcome unknown/);
}

// The writer must never commit an envelope its own reader refuses. The bound
// applies to the serialized envelope, not to the plaintext being encrypted.
{
  const storage = createMemoryVaultStorage();
  const session = await initializeVault(storage, password, context, {schema: 1, a: 1});
  const before = await storage.load();
  const huge = {schema: 1, notes: 'x'.repeat(800000)};
  await assert.rejects(() => saveVaultSession(session, huge), /Vault exceeds 1 MiB/);
  await assert.rejects(() => encryptVault(huge, password, context), /Vault exceeds 1 MiB/);
  assert.equal(session.unresolved, false);
  assert.deepEqual(await storage.load(), before);
  assert.deepEqual(session.data, {schema: 1, a: 1});
  const fresh = createMemoryVaultStorage();
  await assert.rejects(() => initializeVault(fresh, password, context, huge), /Vault exceeds 1 MiB/);
  await assert.rejects(() => fresh.load(), e => e.code === 'not_found');
  const near = {schema: 1, notes: 'x'.repeat(780000)};
  await saveVaultSession(session, near);
  assert.deepEqual((await createVaultSession(storage, password, context)).data, near);
}

// The memory adapter's compare-and-commit must be atomic even while digest
// computations yield: two saves with the same expected revision cannot both win.
for (const initial of [null, Uint8Array.of(0)]) {
  const storage = createMemoryVaultStorage(initial);
  // A caller obtains the expected revision from an authoritative load.
  if (initial !== null) await storage.load();
  const expected = initial === null ? null : await digest(initial);
  const results = await Promise.allSettled([
    storage.save(Uint8Array.of(1), expected),
    storage.save(Uint8Array.of(2), expected),
  ]);
  assert.equal(results.filter((r) => r.status === 'fulfilled').length, 1);
  assert.equal(results.filter((r) => r.status === 'rejected' &&
    r.reason.code === 'conflict').length, 1);
  const loaded = await storage.load();
  assert.equal(loaded.digest, await digest(loaded.bytes));
  assert.equal(loaded.digest, results.find((r) => r.status === 'fulfilled').value.digest);
}

console.log('v3 crypto and encrypted browser vault tests passed');
