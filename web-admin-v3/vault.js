import {decryptVault, encryptVault, digest} from './crypto.js';

export function createMemoryVaultStorage(initialBytes = null) {
  let bytes = initialBytes ? new Uint8Array(initialBytes) : null;
  let currentDigest = null;
  let loadingDigest = null;
  return {
    kind: 'memory',
    async load() {
      if (bytes == null) throw Object.assign(Error('Vault not found'), {code: 'not_found'});
      if (currentDigest == null) {
        // Every first load hashes the same initial snapshot through one shared
        // promise. A save cannot commit until currentDigest exists, so no stale
        // first-load digest can overwrite a committed revision afterwards.
        const pending = loadingDigest ?? (loadingDigest = digest(bytes));
        try {
          currentDigest = await pending;
        } catch (error) {
          // A failed digest must not be cached: a later load may retry it.
          if (loadingDigest === pending) loadingDigest = null;
          throw error;
        }
      }
      return {bytes: new Uint8Array(bytes), digest: currentDigest};
    },
    async save(nextBytes, expectedDigest) {
      const next = new Uint8Array(nextBytes);
      // The only await is before the check. Every value used by the check is
      // already committed state, and the compare-and-commit is synchronous, so
      // a concurrent save cannot observe a stale digest or slip between them.
      const nextDigest = await digest(next);
      if (bytes == null) {
        if (expectedDigest != null) {
          throw Object.assign(Error('Vault does not exist'), {code: 'conflict'});
        }
      } else {
        if (currentDigest == null) {
          throw Object.assign(Error('Vault state not loaded'), {code: 'invalid_state'});
        }
        if (expectedDigest !== currentDigest) {
          throw Object.assign(Error('Vault was modified elsewhere'), {code: 'conflict'});
        }
      }
      bytes = next;
      currentDigest = nextDigest;
      return {digest: nextDigest};
    },
  };
}

export async function createVaultSession(storage, password, context) {
  const loaded = await storage.load();
  const data = await decryptVault(loaded.bytes, password, context);
  return {
    storage,
    context,
    password,
    data,
    hash: loaded.digest,
    unresolved: false,
  };
}

export async function initializeVault(storage, password, context, initialData) {
  if (!initialData || initialData.schema !== 1) {
    throw Error('Invalid initial vault data');
  }
  const bytes = await encryptVault(initialData, password, context);
  const saved = await storage.save(bytes, null);
  return {
    storage,
    context,
    password,
    data: structuredClone(initialData),
    hash: saved.digest,
    unresolved: false,
  };
}

export async function saveVaultSession(session, updated) {
  if (session.unresolved) {
    throw Error('Vault save outcome unknown; reload to reconcile');
  }
  if (!updated || updated.schema !== 1) throw Error('Invalid vault contents');
  // Capture the revision and contents before any await. A lock during
  // encryption must not change the CAS expectation, and caller mutation of
  // `updated` must not change which bytes this save claims to have written.
  const expectedDigest = session.hash;
  const snapshot = structuredClone(updated);
  const bytes = await encryptVault(snapshot, session.password, session.context);
  if (session.unresolved) {
    // Locked, or another save left the outcome unknown, before submission.
    // No mutation was submitted, so do not attempt a write at all.
    throw Error('Vault session became unresolved before the mutation was submitted; no write occurred');
  }
  try {
    const saved = await session.storage.save(bytes, expectedDigest);
    // A lock may clear the secret and plaintext while the write is in flight.
    // Never restore them from a save that started before the lock.
    if (session.unresolved) {
      throw Error('Vault session was locked during save');
    }
    session.hash = saved.digest;
    session.data = snapshot;
    return saved;
  } catch (error) {
    if (error && error.code === 'conflict') throw error;
    session.unresolved = true;
    throw error;
  }
}

export function lockVaultSession(session) {
  if (!session) return;
  session.password = '';
  session.data = null;
  session.hash = null;
  session.unresolved = true;
}
