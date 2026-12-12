// Static file installation over ordinary grant operations only.
// No admin route, no backend: create the key, or compare its public
// SHA-256 and modify with a byte precondition. These writes never publish.
// Unknown outcomes stop.
import {assertKey, grantHeaders, sha256Hex} from './grant.js';

const HEX64 = /^[0-9a-f]{64}$/;
const unknown = message => Object.assign(Error(message), {code: 'transport_unknown'});

export function installKey(prefix, rel) {
  const base = String(prefix || '').replace(/\/+$/, '');
  const path = String(rel || '').split('/').filter(part => part !== '' && part !== '.').join('/');
  if (path === '' || path.split('/').some(part => part === '..')) {
    throw Object.assign(Error('Invalid relative install path'), {code: 'invalid_input'});
  }
  return assertKey(base === '' ? path : base + '/' + path);
}

// Chromium's directory picker returns "selected-root/relative/path".
export function selectedInstallPath(file, directory) {
  if (!directory) return file.name;
  const relative = String(file.webkitRelativePath || '');
  const slash = relative.indexOf('/');
  if (slash <= 0 || slash === relative.length - 1) {
    throw Object.assign(Error('Directory picker did not provide a relative file path'), {code: 'invalid_input'});
  }
  return relative.slice(slash + 1);
}

export function planAfterExists(currentSha, localSha) {
  if (!HEX64.test(currentSha) || !HEX64.test(localSha)) {
    throw Object.assign(Error('Existing and local SHA-256 are required'), {code: 'invalid_data'});
  }
  return currentSha === localSha ? 'skip' : 'modify';
}

function acknowledged(result, localSha) {
  if (!result || result.sha256 !== localSha) throw unknown('Acknowledged digest mismatch');
}

async function createOrObserve(client, token, key, bytes, localSha) {
  try {
    const {result} = await client.request(...grantHeaders.create(token, key, bytes));
    acknowledged(result, localSha);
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
  const reply = await client.request(...grantHeaders.modify(token, key, current, bytes));
  acknowledged(reply.result, localSha);
  return 'updated';
}

export async function installFiles(client, {prefix, token, files, onStep = () => {}}) {
  const report = {created: [], updated: [], unchanged: []};
  for (const file of files) {
    const key = installKey(prefix, file.rel);
    const bytes = file.bytes instanceof Uint8Array ? file.bytes : new Uint8Array(file.bytes);
    const localSha = await sha256Hex(bytes);
    const outcome = await createOrObserve(client, token, key, bytes, localSha);
    const status = outcome === 'created' ? 'created' : await replace(client, token, key, bytes, localSha);
    report[status].push(key);
    onStep(status, key);
  }
  return report;
}
