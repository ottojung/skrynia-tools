// Cooperative immutable release management over ordinary shared grant
// operations. Release objects are create-only; ready certifies explicit
// publication, and activation publishes one pointer after a digest CAS.
import {grantHeaders, sha256Hex} from './grant.js';

export const MANIFEST_FILE = 'manifest.json';
export const READY_FILE = 'ready.json';
export const ACTIVE_FILE = 'active.json';
export const BOOTSTRAP_FILE = 'bootstrap.js';
export const RELEASE_SCHEMA = 'skrynia-static-release-v2';

const APP_RE = /^[a-z0-9][a-z0-9-]{0,63}$/;
const GIT_SHA_RE = /^(?:[0-9a-f]{40}|[0-9a-f]{64})$/;
const OPERATOR_ID_RE = /^[A-Za-z0-9_-][A-Za-z0-9_.-]{0,127}$/;
const PATH_PART_RE = /^[A-Za-z0-9_-][A-Za-z0-9_.-]*$/;
const HEX64 = /^[0-9a-f]{64}$/;
const RESERVED = new Set([MANIFEST_FILE, READY_FILE, ACTIVE_FILE, BOOTSTRAP_FILE]);
const textEncoder = new TextEncoder();
const textDecoder = new TextDecoder();

const invalidInput = message => Object.assign(Error(message), {code: 'invalid_input'});
const invalidData = message => Object.assign(Error(message), {code: 'invalid_data'});
const conflict = message => Object.assign(Error(message), {code: 'conflict'});
const notReady = message => Object.assign(Error(message), {code: 'release_not_ready'});
const sealed = message => Object.assign(Error(message), {code: 'release_sealed'});

// Canonical ASCII order: compare UTF-16 code units, never a process locale.
export function asciiCompare(a, b) {
  return a < b ? -1 : a > b ? 1 : 0;
}

export function assertAppName(app) {
  if (typeof app !== 'string' || !APP_RE.test(app)) {
    throw invalidInput('Application name must be 1..64 lowercase letters, digits or hyphens');
  }
  return app;
}

export function assertReleaseId(id) {
  if (typeof id !== 'string') throw invalidInput('Release identifier is required');
  if (GIT_SHA_RE.test(id)) return id;
  if (OPERATOR_ID_RE.test(id) && !RESERVED.has(id.toLowerCase())) return id;
  throw invalidInput('Release identifier must be a full Git SHA or a safe immutable name');
}

export function assertToken(token, label = 'Grant user token') {
  if (typeof token !== 'string' || token.length === 0) throw invalidInput(label + ' is required');
  return token;
}

export function normalizeReleasePath(rel) {
  const raw = String(rel ?? '');
  if (raw === '' || raw.startsWith('/') || raw.includes('\\') || raw.includes('\0')) {
    throw invalidInput('Invalid relative release path');
  }
  const parts = raw.split('/').filter(part => part !== '' && part !== '.');
  if (parts.length === 0 || parts.some(part => part === '..' || !PATH_PART_RE.test(part))) {
    throw invalidInput('Invalid relative release path');
  }
  if (parts.some(part => RESERVED.has(part.toLowerCase()))) {
    throw invalidInput('Release path uses a reserved name');
  }
  return parts.join('/');
}

export function releasePrefix(app, release) {
  return 'apps/' + assertAppName(app) + '/releases/' + assertReleaseId(release);
}

export function releaseKey(app, release, rel) {
  return releasePrefix(app, release) + '/' + normalizeReleasePath(rel);
}

export function manifestKey(app, release) {
  return releasePrefix(app, release) + '/' + MANIFEST_FILE;
}

export function readyKey(app, release) {
  return releasePrefix(app, release) + '/' + READY_FILE;
}

export function activeKey(app) {
  return 'apps/' + assertAppName(app) + '/' + ACTIVE_FILE;
}

export function bootstrapKey(app) {
  return 'apps/' + assertAppName(app) + '/' + BOOTSTRAP_FILE;
}

export function stableIndexKey(app) {
  return 'apps/' + assertAppName(app) + '/index.html';
}

function normalizedFiles(files) {
  if (!Array.isArray(files) || files.length === 0) throw invalidInput('At least one release file is required');
  const byPath = new Map();
  for (const file of files) {
    const path = normalizeReleasePath(file && file.rel);
    if (byPath.has(path)) throw invalidInput('Duplicate normalized release path: ' + path);
    const bytes = file.bytes instanceof Uint8Array ? file.bytes.slice() : new Uint8Array(file.bytes);
    byPath.set(path, {path, bytes});
  }
  if (!byPath.has('index.html')) throw invalidInput('A release requires index.html');
  return [...byPath.values()].sort((a, b) => asciiCompare(a.path, b.path));
}

export async function releaseEntries(files) {
  const normalized = normalizedFiles(files);
  const entries = [];
  for (const file of normalized) {
    entries.push({path: file.path, bytes: file.bytes, sha256: await sha256Hex(file.bytes)});
  }
  return entries;
}

export function manifestDigest(entries) {
  if (!Array.isArray(entries) || entries.length === 0) throw invalidInput('Release manifest is empty');
  const rows = entries.map(entry => {
    if (!entry || typeof entry.path !== 'string' || !HEX64.test(entry.sha256)
        || !Number.isSafeInteger(entry.bytes.length) || entry.bytes.length < 0) {
      throw invalidInput('Invalid release manifest entry');
    }
    return [entry.path, entry.bytes.length, entry.sha256];
  });
  return sha256Hex(textEncoder.encode(JSON.stringify(rows)));
}

export async function readyMarker(app, release, entries) {
  return textEncoder.encode(JSON.stringify({
    v: 1,
    schema: RELEASE_SCHEMA,
    app: assertAppName(app),
    release: assertReleaseId(release),
    files: entries.length,
    manifest: await manifestDigest(entries),
  }));
}

export function parseReadyMarker(bytes, app, release) {
  let marker;
  try {
    marker = JSON.parse(textDecoder.decode(bytes));
  } catch {
    throw invalidData('Ready marker is not JSON');
  }
  const keys = ['v', 'schema', 'app', 'release', 'files', 'manifest'];
  if (!marker || typeof marker !== 'object' || Array.isArray(marker)
      || JSON.stringify(Object.keys(marker).sort()) !== JSON.stringify([...keys].sort())
      || marker.v !== 1 || marker.schema !== RELEASE_SCHEMA
      || marker.app !== assertAppName(app) || marker.release !== assertReleaseId(release)
      || !Number.isSafeInteger(marker.files) || marker.files < 1 || !HEX64.test(marker.manifest)) {
    throw invalidData('Ready marker does not describe this release');
  }
  return marker;
}

export function activeBody(release) {
  return textEncoder.encode(JSON.stringify({release: assertReleaseId(release)}));
}

export function parseActive(bytes) {
  let pointer;
  try {
    pointer = JSON.parse(textDecoder.decode(bytes));
  } catch {
    throw invalidData('Active pointer is not JSON');
  }
  if (!pointer || typeof pointer !== 'object' || Array.isArray(pointer)
      || Object.keys(pointer).length !== 1 || typeof pointer.release !== 'string') {
    throw invalidData('Active pointer must be exactly {release: ID}');
  }
  return assertReleaseId(pointer.release);
}

function acknowledged(result, localSha) {
  if (!result || result.sha256 !== localSha) {
    throw Object.assign(Error('Acknowledged digest mismatch'), {code: 'transport_unknown'});
  }
}

async function headObject(client, key) {
  try {
    const {result} = await client.request(...grantHeaders.head(key));
    if (!result || typeof result.sha256 !== 'string' || !Number.isSafeInteger(result.bytes)) {
      throw invalidData('Head response is incomplete');
    }
    return {bytes: result.bytes, sha256: result.sha256};
  } catch (error) {
    if (error.code === 'denied' && error.error === 'object_not_found') return null;
    throw error;
  }
}

async function getObject(client, key) {
  try {
    return await client.request(...grantHeaders.get(key));
  } catch (error) {
    if (error.code === 'denied' && error.error === 'object_not_found') return null;
    throw error;
  }
}

async function createExact(client, token, key, bytes, localSha) {
  try {
    const {result} = await client.request(...grantHeaders.create(token, key, bytes));
    acknowledged(result, localSha);
    return 'created';
  } catch (error) {
    if (error.code === 'denied' && error.error === 'object_exists') return 'exists';
    throw error;
  }
}

async function writeImmutable(client, token, key, bytes, localSha, onStep) {
  const outcome = await createExact(client, token, key, bytes, localSha);
  if (outcome === 'created') {
    onStep('created', key);
    return 'created';
  }
  const current = await headObject(client, key);
  if (!current) throw conflict('Existing object disappeared during release install: ' + key);
  if (current.sha256 !== localSha) {
    throw conflict('Release file already has different bytes: ' + key);
  }
  onStep('unchanged', key);
  return 'unchanged';
}

async function writeExactCas(client, token, key, bytes, localSha) {
  const current = await headObject(client, key);
  if (!current) {
    try {
      const {result} = await client.request(...grantHeaders.create(token, key, bytes));
      acknowledged(result, localSha);
      return 'created';
    } catch (error) {
      if (error.code === 'denied' && error.error === 'object_exists') {
        throw conflict('Object appeared concurrently: ' + key);
      }
      throw error;
    }
  }
  if (current.sha256 === localSha) return 'unchanged';
  try {
    const {result} = await client.request(...grantHeaders.modify(token, key, current.sha256, bytes));
    acknowledged(result, localSha);
  } catch (error) {
    if (error.code === 'denied' && error.error === 'content_mismatch') {
      throw conflict('Object changed concurrently; reconcile before retrying: ' + key);
    }
    throw error;
  }
  return 'updated';
}

function sameBytes(left, right) {
  if (left.length !== right.length) return false;
  for (let i = 0; i < left.length; i += 1) if (left[i] !== right[i]) return false;
  return true;
}

async function verifySealed(client, app, release, entries) {
  const claimReply = await getObject(client, manifestKey(app, release));
  if (!claimReply) throw conflict('Sealed release has no manifest claim');
  const claim = parseReadyMarker(claimReply.body, app, release);
  const markerReply = await getObject(client, readyKey(app, release));
  if (!markerReply) throw notReady('Release has no ready marker: ' + release);
  const marker = parseReadyMarker(markerReply.body, app, release);
  if (claim.files !== marker.files || claim.manifest !== marker.manifest) {
    throw conflict('Manifest claim and ready marker disagree');
  }
  if (marker.files !== entries.length || marker.manifest !== await manifestDigest(entries)) {
    throw conflict('Provided files do not match the sealed release manifest');
  }
  for (const entry of entries) {
    const current = await headObject(client, releaseKey(app, release, entry.path));
    if (!current || current.sha256 !== entry.sha256) {
      throw conflict('Sealed release file differs: ' + entry.path);
    }
  }
  return marker;
}

export async function installRelease(client, {app, release, token, files, allowSealedVerify = false, onStep = () => {}}) {
  assertAppName(app);
  assertReleaseId(release);
  assertToken(token);
  const entries = await releaseEntries(files);
  const markerBytes = await readyMarker(app, release, entries);
  const markerSha = await sha256Hex(markerBytes);
  const existingReady = await headObject(client, readyKey(app, release));
  if (existingReady) {
    if (!allowSealedVerify) {
      throw sealed('Release is already sealed; explicit verification is required');
    }
    const marker = await verifySealed(client, app, release, entries);
    return {sealed: true, verified: true, created: [], unchanged: entries.map(e => e.path), marker};
  }
  // Claim the exact immutable file set before any asset write. A competing
  // installer with different files is refused here, never after partial writes.
  const claim = await createExact(client, token, manifestKey(app, release), markerBytes, markerSha);
  if (claim === 'exists') {
    const existing = await getObject(client, manifestKey(app, release));
    if (!existing || !sameBytes(existing.body, markerBytes)) {
      throw conflict('Release manifest claim exists with a different file set');
    }
    const readyAfterClaim = await headObject(client, readyKey(app, release));
    if (readyAfterClaim) {
      if (!allowSealedVerify) {
        throw sealed('Release was sealed concurrently; explicit verification is required');
      }
      const marker = await verifySealed(client, app, release, entries);
      return {sealed: true, verified: true, created: [], unchanged: entries.map(e => e.path), marker};
    }
  }
  const created = [];
  const unchanged = [];
  for (const entry of entries) {
    const key = releaseKey(app, release, entry.path);
    const outcome = await writeImmutable(client, token, key, entry.bytes, entry.sha256, onStep);
    (outcome === 'created' ? created : unchanged).push(entry.path);
  }
  // Every immutable source is present before any static asset is made public.
  // Linking to the release is safe only after all publications acknowledge.
  for (const entry of entries) {
    const key = releaseKey(app, release, entry.path);
    await publishExact(client, token, key, entry.sha256);
    onStep('published', key);
  }
  const seal = await createExact(client, token, readyKey(app, release), markerBytes, markerSha);
  if (seal === 'exists') {
    const current = await getObject(client, readyKey(app, release));
    if (!current || !sameBytes(current.body, markerBytes)) {
      throw conflict('Release ready marker already exists with different contents');
    }
  }
  onStep('sealed', readyKey(app, release));
  return {sealed: true, verified: false, created, unchanged, marker: parseReadyMarker(markerBytes, app, release)};
}

export async function readActive(client, app) {
  const reply = await getObject(client, activeKey(app));
  if (!reply) return null;
  return {release: parseActive(reply.body), body: reply.body,
    sha256: reply.result && reply.result.sha256};
}

export async function activateRelease(client, {app, release, token}) {
  assertAppName(app);
  assertReleaseId(release);
  assertToken(token);
  const ready = await getObject(client, readyKey(app, release));
  if (!ready) throw notReady('Release is not sealed: ' + release);
  const marker = parseReadyMarker(ready.body, app, release);
  const claimReply = await getObject(client, manifestKey(app, release));
  if (!claimReply) throw conflict('Sealed release has no manifest claim');
  const claim = parseReadyMarker(claimReply.body, app, release);
  if (claim.files !== marker.files || claim.manifest !== marker.manifest) {
    throw conflict('Manifest claim and ready marker disagree');
  }
  const current = await readActive(client, app);
  const key = activeKey(app);
  const body = activeBody(release);
  const digest = await sha256Hex(body);
  const changed = await writeActive(client, token, key, body, digest, current);
  // A matching private pointer may come from a prior publication failure.
  // An explicit activation publishes it, without silently repeating a failed call.
  await publishExact(client, token, key, digest);
  return {active: release, previous: current?.release ?? null, changed};
}

async function writeActive(client, token, key, body, digest, current) {
  if (current?.sha256 === digest) return false;
  if (current && (typeof current.sha256 !== 'string' || !HEX64.test(current.sha256))) {
    throw invalidData('Active pointer has no verifiable digest');
  }
  const request = current ? grantHeaders.modify(token, key, current.sha256, body)
    : grantHeaders.create(token, key, body);
  try {
    const {result} = await client.request(...request);
    acknowledged(result, digest);
  } catch (error) {
    if (error.code === 'denied' && ['object_exists', 'content_mismatch'].includes(error.error)) {
      throw conflict('Active pointer changed concurrently; reconcile before retrying');
    }
    throw error;
  }
  return true;
}

async function publishExact(client, token, key, digest) {
  try {
    await client.request(...grantHeaders.publish(token, key, digest));
  } catch (error) {
    if (error.code === 'denied' && error.error === 'content_mismatch') {
      throw conflict('Publication source changed concurrently; reconcile before retrying: ' + key);
    }
    throw error;
  }
}

async function listKeys(client, token, locations, limit) {
  const keys = [];
  const seenKeys = new Set();
  const seenCursors = new Set();
  let after;
  for (;;) {
    const {result} = await client.request(...grantHeaders.list(token, locations, limit, after));
    if (!result || !Array.isArray(result.keys) || result.keys.some(key => typeof key !== 'string')) {
      throw invalidData('List response is incomplete');
    }
    for (const key of result.keys) {
      if (!seenKeys.has(key)) { seenKeys.add(key); keys.push(key); }
    }
    if (result.next === undefined || result.next === null || result.next === '') return keys;
    if (typeof result.next !== 'string' || seenCursors.has(result.next)) {
      throw invalidData('List pagination cursor did not advance');
    }
    seenCursors.add(result.next);
    after = result.next;
  }
}

// With no app filter, list all retained releases under the ordinary apps
// scope. A caller needs list authority for the requested scope.
export async function listReadyReleases(client, {app = '', token, limit = 1000}) {
  if (app !== '') assertAppName(app);
  assertToken(token);
  const scope = app === '' ? 'apps/*' : 'apps/' + app + '/releases/*';
  const keys = await listKeys(client, token, scope, limit);
  const candidates = [];
  for (const key of keys) {
    const parts = key.split('/');
    if (parts.length !== 5 || parts[0] !== 'apps' || parts[2] !== 'releases'
        || parts[4] !== READY_FILE || (app !== '' && parts[1] !== app)) continue;
    try {
      candidates.push({app: assertAppName(parts[1]), release: assertReleaseId(parts[3]), key});
    } catch {}
  }
  const entries = [];
  for (const entry of candidates.sort((a, b) =>
    asciiCompare(a.app, b.app) || asciiCompare(a.release, b.release))) {
    try {
      const reply = await getObject(client, entry.key);
      if (!reply) throw notReady('Ready marker disappeared');
      entries.push({...entry, marker: parseReadyMarker(reply.body, entry.app, entry.release)});
    } catch (error) {
      entries.push({...entry, marker: null, error: error.message || String(error)});
    }
  }
  return entries;
}

export async function installBootstrap(client, {app, token, html, script}) {
  assertAppName(app);
  assertToken(token);
  if (typeof html !== 'string' || html.length === 0 || typeof script !== 'string' || script.length === 0) {
    throw invalidInput('Bootstrap HTML and script are required');
  }
  const report = {};
  // Publish the script before exposing stable HTML that loads it.
  for (const [name, key, text] of [
    [BOOTSTRAP_FILE, bootstrapKey(app), script], ['index.html', stableIndexKey(app), html],
  ]) {
    const body = textEncoder.encode(text);
    const digest = await sha256Hex(body);
    report[name] = await writeExactCas(client, token, key, body, digest);
    await publishExact(client, token, key, digest);
  }
  return report;
}

// A rendered version row is bound to the app/endpoint/program it was listed
// from. Reusing it after any of those inputs changes is refused.
export function assertReleaseSelection(bound, current) {
  for (const field of ['app', 'endpoint', 'programId']) {
    if (!bound || bound[field] !== current[field]) {
      throw Object.assign(Error('Stale release row: ' + field + ' changed'), {code: 'stale_selection'});
    }
  }
  return true;
}
