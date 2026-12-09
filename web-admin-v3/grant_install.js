// Static file installation over ordinary grant operations only.
// No admin route, no backend: create the key, or compare its public
// SHA-256 and modify with a byte precondition. Unknown outcomes stop.
import {grantHeaders} from './grant.js';

const HEX64 = /^[0-9a-f]{64}$/;

export function installKey(prefix, rel) {
  const base = String(prefix || '').replace(/\/+$/, '');
  const path = String(rel || '').split('/').filter(part => part !== '' && part !== '.').join('/');
  if (path === '' || path.split('/').some(part => part === '..')) {
    throw Object.assign(Error('Invalid relative install path'), {code: 'invalid_input'});
  }
  return base === '' ? path : base + '/' + path;
}

export function planAfterExists(currentSha, localSha) {
  if (!HEX64.test(currentSha) || !HEX64.test(localSha)) {
    throw Object.assign(Error('Existing and local SHA-256 are required'), {code: 'invalid_data'});
  }
  return currentSha === localSha ? 'skip' : 'modify';
}

export async function sha256Hex(bytes) {
  const digest = await crypto.subtle.digest('SHA-256', bytes);
  return [...new Uint8Array(digest)].map(b => b.toString(16).padStart(2, '0')).join('');
}

async function createOrObserve(client, token, key, bytes) {
  try {
    await client.request(...grantHeaders.create(token, key, bytes));
    return 'created';
  } catch (error) {
    if (error.code === 'denied' && error.error === 'object_exists') return 'exists';
    throw error;
  }
}

async function replace(client, token, key, bytes, localSha) {
  const {result} = await client.request(...grantHeaders.head(key));
  const current = result && result.sha256;
  const plan = planAfterExists(current, localSha);
  if (plan === 'skip') return 'unchanged';
  await client.request(...grantHeaders.modify(token, key, current, bytes));
  return 'updated';
}

export async function installFiles(client, {prefix, token, files, onStep = () => {}}) {
  const report = {created: [], updated: [], unchanged: []};
  for (const file of files) {
    const key = installKey(prefix, file.rel);
    const bytes = file.bytes instanceof Uint8Array ? file.bytes : new Uint8Array(file.bytes);
    const localSha = await sha256Hex(bytes);
    const outcome = await createOrObserve(client, token, key, bytes);
    const status = outcome === 'created' ? 'created' : await replace(client, token, key, bytes, localSha);
    report[status].push(key);
    onStep(status, key);
  }
  return report;
}
