import assert from 'node:assert/strict';
import {sha256Hex} from '../../../web-admin-v3/grant.js';
import {
  activateRelease, activeBody, activeKey, asciiCompare, assertReleaseId, assertReleaseSelection,
  bootstrapKey, installBootstrap, installRelease, listReadyReleases, manifestDigest, manifestKey,
  normalizeReleasePath, parseActive, parseReadyMarker, readyKey, readyMarker, releaseEntries,
  releaseKey, stableIndexKey,
} from '../../../web-admin-v3/release.js';

const encoder = new TextEncoder();
const decoder = new TextDecoder();
const bytes = text => encoder.encode(text);
const app = 'demo';
const relA = 'a'.repeat(40);
const relB = 'b'.repeat(40);
const token = 'user-token';

function fakeService(initial = {}) {
  const objects = new Map(Object.entries(initial).map(([k, v]) => [k, typeof v === 'string' ? bytes(v) : v.slice()]));
  const publications = new Map();
  const calls = [];
  const faults = [];
  const service = {
    objects,
    publications,
    calls,
    denyNext(op, key, error) { faults.push({op, key, error}); },
    unknownNext(op, key) { faults.push({op, key, unknown: true}); },
    async request(header, body = new Uint8Array()) {
      calls.push({...header, body: body.slice()});
      const at = faults.findIndex(f => f.op === header.op && f.key === header.key);
      if (at >= 0) {
        const fault = faults.splice(at, 1)[0];
        if (fault.unknown) throw Object.assign(Error('transport failed'), {code: 'transport_unknown'});
        throw Object.assign(Error('Denied: ' + fault.error), {code: 'denied', error: fault.error});
      }
      const current = objects.get(header.key);
      const ack = async value => ({result: {bytes: value.length, sha256: await sha256Hex(value)}, body: new Uint8Array()});
      if (header.op === 'get') {
        if (!current) throw Object.assign(Error('Denied: object_not_found'), {code: 'denied', error: 'object_not_found'});
        return {result: {bytes: current.length, sha256: await sha256Hex(current)}, body: current.slice()};
      }
      if (header.op === 'head') {
        if (!current) throw Object.assign(Error('Denied: object_not_found'), {code: 'denied', error: 'object_not_found'});
        return {result: {bytes: current.length, sha256: await sha256Hex(current)}, body: new Uint8Array()};
      }
      if (header.op === 'create') {
        if (current) throw Object.assign(Error('Denied: object_exists'), {code: 'denied', error: 'object_exists'});
        objects.set(header.key, body.slice());
        return await ack(body);
      }
      if (header.op === 'modify') {
        if (!current) throw Object.assign(Error('Denied: object_not_found'), {code: 'denied', error: 'object_not_found'});
        if (header.ifSha256 !== undefined && header.ifSha256 !== await sha256Hex(current)) {
          throw Object.assign(Error('Denied: content_mismatch'), {code: 'denied', error: 'content_mismatch'});
        }
        objects.set(header.key, body.slice());
        return await ack(body);
      }
      if (header.op === 'publish') {
        assert.equal(body.length, 0);
        assert.match(header.ifSha256, /^[0-9a-f]{64}$/);
        if (!current || header.ifSha256 !== await sha256Hex(current)) {
          throw Object.assign(Error('Denied: content_mismatch'), {code: 'denied', error: 'content_mismatch'});
        }
        publications.set(header.key, current.slice());
        return {result: null, body: new Uint8Array()};
      }
      if (header.op === 'list') {
        const scope = header.locations;
        const prefix = scope.endsWith('*') ? scope.slice(0, -1) : scope;
        let keys = [...objects.keys()].filter(k => scope.endsWith('*') ? k.startsWith(prefix) : k === prefix).sort();
        if (header.after !== undefined) keys = keys.filter(k => k > header.after);
        const page = keys.slice(0, header.limit);
        const more = keys.length > page.length;
        return {result: {keys: page, ...(more ? {next: page.at(-1)} : {})}, body: new Uint8Array()};
      }
      throw Error('unexpected operation ' + header.op);
    },
  };
  return service;
}

async function install(service, release, files, extra = {}) {
  return await installRelease(service, {app, release, token, files, ...extra});
}

const fileA = [{rel: 'index.html', bytes: bytes('<h1>A</h1>')}, {rel: 'assets/app.js', bytes: bytes('A()')}];
const fileB = [{rel: 'index.html', bytes: bytes('<h1>B</h1>')}, {rel: 'assets/app.js', bytes: bytes('B()')}];

// Path and identifier grammar.
assert.equal(normalizeReleasePath('a/./b//c.js'), 'a/b/c.js');
assert.throws(() => normalizeReleasePath('../x'), /Invalid relative release path/);
assert.throws(() => normalizeReleasePath('a/../../x'), /Invalid relative release path/);
assert.throws(() => normalizeReleasePath('/abs'), /Invalid relative release path/);
assert.throws(() => normalizeReleasePath('ready.json'), /reserved/);
assert.throws(() => normalizeReleasePath('sub/ready.json'), /reserved/);
assert.equal(assertReleaseId(relA), relA);
assert.equal(assertReleaseId('release-2026_12'), 'release-2026_12');
assert.throws(() => assertReleaseId(''), /Release identifier/);
assert.throws(() => assertReleaseId('ready.json'), /Release identifier/);

// Install writes create-only files and seals last.
{
  const service = fakeService();
  const result = await install(service, relA, fileA);
  assert.equal(result.sealed, true);
  assert.deepEqual(result.created, ['assets/app.js', 'index.html']);
  assert.equal(decoder.decode(service.objects.get(releaseKey(app, relA, 'index.html'))), '<h1>A</h1>');
  const creates = service.calls.filter(c => c.op === 'create').map(c => c.key);
  assert.equal(creates[0], manifestKey(app, relA), 'manifest claim is first');
  assert.equal(creates.at(-1), readyKey(app, relA), 'ready marker is last');
  assert.equal(creates.filter(k => k.endsWith('/ready.json')).length, 1);
  const publishes = service.calls.filter(c => c.op === 'publish');
  assert.deepEqual(publishes.map(c => c.key), fileA.map(f => releaseKey(app, relA, f.rel)).sort());
  assert.ok(service.calls.indexOf(publishes.at(-1)) < service.calls.findIndex(c => c.key === readyKey(app, relA) && c.op === 'create'));
  assert.equal(service.publications.has(readyKey(app, relA)), false);
  assert.equal(service.publications.has(manifestKey(app, relA)), false);
  assert.deepEqual(service.objects.get(manifestKey(app, relA)), service.objects.get(readyKey(app, relA)));
  const marker = parseReadyMarker(service.objects.get(readyKey(app, relA)), app, relA);
  assert.equal(marker.files, 2);
  assert.equal(marker.manifest, await manifestDigest(await releaseEntries(fileA)));
}

// Duplicate normalized paths, missing index and reserved inputs are refused.
await assert.rejects(install(fakeService(), relA,
  [{rel: 'a/./b.js', bytes: bytes('1')}, {rel: 'a/b.js', bytes: bytes('2')}, {rel: 'index.html', bytes: bytes('x')}]),
/duplicate normalized/i);
await assert.rejects(install(fakeService(), relA, [{rel: 'app.js', bytes: bytes('x')}]), /requires index\.html/);
await assert.rejects(install(fakeService(), relA,
  [{rel: 'index.html', bytes: bytes('x')}, {rel: 'ready.json', bytes: bytes('{}')}]), /reserved/);

// Identical existing bytes are accepted; conflicting bytes refuse before sealing.
{
  const service = fakeService();
  await service.request({op: 'create', key: releaseKey(app, relA, 'index.html')}, bytes('<h1>A</h1>'));
  const result = await install(service, relA, fileA);
  assert.ok(result.unchanged.includes('index.html'));
  assert.ok(service.objects.has(readyKey(app, relA)));
}
{
  const service = fakeService();
  await service.request({op: 'create', key: releaseKey(app, relA, 'index.html')}, bytes('different'));
  await assert.rejects(install(service, relA, [{rel: 'index.html', bytes: bytes('<h1>A</h1>')}]),
    error => error.code === 'conflict' && /different bytes/.test(error.message));
  assert.ok(!service.objects.has(readyKey(app, relA)));
}

// Unknown outcome stops immediately and never seals.
{
  const service = fakeService();
  service.unknownNext('create', releaseKey(app, relA, 'assets/app.js'));
  await assert.rejects(install(service, relA, fileA), error => error.code === 'transport_unknown');
  assert.equal(service.calls.filter(c => c.op === 'create').length, 2, 'manifest then one asset');
  assert.ok(service.objects.has(manifestKey(app, relA)));
  assert.ok(!service.objects.has(readyKey(app, relA)));
}

// An unknown manifest claim writes no asset at all.
{
  const service = fakeService();
  service.unknownNext('create', manifestKey(app, relA));
  await assert.rejects(install(service, relA, fileA), error => error.code === 'transport_unknown');
  assert.equal(service.calls.filter(c => c.op === 'create').length, 1);
  assert.equal(service.objects.size, 0);
}

// A competing disjoint file set cannot add assets after an earlier claim.
{
  const service = fakeService();
  service.unknownNext('create', readyKey(app, relA));
  await assert.rejects(install(service, relA, fileA), error => error.code === 'transport_unknown');
  const claimed = new Map(service.objects);
  await assert.rejects(install(service, relA, fileB),
    error => error.code === 'conflict' && /different file set/.test(error.message));
  assert.deepEqual(service.objects, claimed, 'conflicting installer writes nothing');
  assert.equal(decoder.decode(service.objects.get(releaseKey(app, relA, 'index.html'))), '<h1>A</h1>');
  const retried = await install(service, relA, fileA);
  assert.equal(retried.sealed, true, 'matching explicit retry finishes the release');
  assert.ok(service.objects.has(readyKey(app, relA)));
}

// A sealed release is write-frozen unless explicitly verified.
{
  const service = fakeService();
  await install(service, relA, fileA);
  const before = service.calls.length;
  await assert.rejects(install(service, relA, fileA), error => error.code === 'release_sealed');
  assert.equal(service.calls.length, before + 1, 'only the ready head probe runs');
  const verified = await install(service, relA, fileA, {allowSealedVerify: true});
  assert.equal(verified.verified, true);
  await assert.rejects(install(service, relA, fileA.concat([{rel: 'extra.js', bytes: bytes('x')}]), {allowSealedVerify: true}),
    error => error.code === 'conflict');
}

// Activation refuses an unsealed release and otherwise touches only the pointer and markers.
{
  const service = fakeService();
  await assert.rejects(activateRelease(service, {app, release: relA, token}),
    error => error.code === 'release_not_ready');
  assert.equal(service.objects.has(activeKey(app)), false);
}
{
  const service = fakeService();
  await install(service, relA, fileA);
  await install(service, relB, fileB);
  let before = service.calls.length;
  assert.equal((await activateRelease(service, {app, release: relA, token})).changed, true);
  assert.deepEqual(service.calls.slice(before).map(c => c.op + ':' + c.key),
    ['get:' + readyKey(app, relA), 'get:' + manifestKey(app, relA), 'get:' + activeKey(app),
      'create:' + activeKey(app), 'publish:' + activeKey(app)]);
  before = service.calls.length;
  assert.equal((await activateRelease(service, {app, release: relB, token})).changed, true);
  assert.deepEqual(service.calls.slice(before).map(c => c.op + ':' + c.key),
    ['get:' + readyKey(app, relB), 'get:' + manifestKey(app, relB), 'get:' + activeKey(app),
      'modify:' + activeKey(app), 'publish:' + activeKey(app)]);
  before = service.calls.length;
  assert.equal((await activateRelease(service, {app, release: relA, token})).changed, true);
  assert.equal(service.calls.length - before, 5, 'A-B-A stays constant work');
  assert.equal(parseActive(service.publications.get(activeKey(app))), relA);
  assert.equal(parseActive(service.objects.get(activeKey(app))), relA);
  const modifies = service.calls.filter(c => c.op === 'modify');
  assert.equal(modifies.length, 2);
  assert.equal(modifies[0].ifSha256, await sha256Hex(activeBody(relA)));
  assert.equal(modifies[1].ifSha256, await sha256Hex(activeBody(relB)));
}

// Publication must be acknowledged before ready. A dropped reply is not replayed.
{
  const service = fakeService();
  const asset = releaseKey(app, relA, 'index.html');
  service.unknownNext('publish', asset);
  await assert.rejects(install(service, relA, fileA), error => error.code === 'transport_unknown');
  assert.equal(service.calls.filter(c => c.op === 'publish' && c.key === asset).length, 1);
  assert.ok(service.objects.has(asset));
  assert.ok(!service.objects.has(readyKey(app, relA)));
  await assert.rejects(activateRelease(service, {app, release: relA, token}),
    error => error.code === 'release_not_ready');
}

// A v1 marker says only that private data was written, not that it was published.
{
  const service = fakeService();
  await install(service, relA, fileA);
  const marker = decoder.decode(service.objects.get(readyKey(app, relA)));
  service.objects.set(readyKey(app, relA), bytes(marker.replace('release-v2', 'release-v1')));
  const before = service.calls.length;
  await assert.rejects(activateRelease(service, {app, release: relA, token}),
    error => error.code === 'invalid_data');
  assert.ok(service.calls.slice(before).every(c => c.op === 'get'));
}

// Activation validates the actual ready marker body, not mere existence.
{
  const service = fakeService();
  await install(service, relA, fileA);
  service.objects.set(readyKey(app, relA), bytes('not a marker'));
  const before = service.calls.length;
  await assert.rejects(activateRelease(service, {app, release: relA, token}),
    error => error.code === 'invalid_data');
  assert.equal(service.calls.length - before, 1, 'only the ready get runs');
  assert.ok(!service.objects.has(activeKey(app)));
}

// Activation requires the manifest claim to agree with the ready marker.
{
  const service = fakeService();
  await install(service, relA, fileA);
  service.objects.delete(manifestKey(app, relA));
  let before = service.calls.length;
  await assert.rejects(activateRelease(service, {app, release: relA, token}),
    error => error.code === 'conflict' && /no manifest claim/.test(error.message));
  assert.equal(service.calls.length - before, 2, 'only ready and claim reads run');
  assert.ok(!service.objects.has(activeKey(app)));
  const marker = parseReadyMarker(service.objects.get(readyKey(app, relA)), app, relA);
  service.objects.set(manifestKey(app, relA), bytes(JSON.stringify({...marker, files: marker.files + 1})));
  before = service.calls.length;
  await assert.rejects(activateRelease(service, {app, release: relA, token}),
    error => error.code === 'conflict' && /disagree/.test(error.message));
  assert.equal(service.calls.length - before, 2, 'mismatched claim stops before active pointer');
  assert.ok(!service.objects.has(activeKey(app)));
}

// A failed CAS reports conflict and is never retried.
{
  const service = fakeService();
  await install(service, relA, fileA);
  await install(service, relB, fileB);
  await activateRelease(service, {app, release: relA, token});
  service.denyNext('modify', activeKey(app), 'content_mismatch');
  const before = service.calls.filter(c => c.op === 'modify').length;
  await assert.rejects(activateRelease(service, {app, release: relB, token}), error => error.code === 'conflict');
  assert.equal(service.calls.filter(c => c.op === 'modify').length, before + 1);
  assert.equal(parseActive(service.objects.get(activeKey(app))), relA);
}

// An unknown activation outcome stops without replay.
{
  const service = fakeService();
  await install(service, relA, fileA);
  service.unknownNext('create', activeKey(app));
  await assert.rejects(activateRelease(service, {app, release: relA, token}), error => error.code === 'transport_unknown');
  assert.equal(service.calls.filter(c => c.key === activeKey(app) && c.op === 'create').length, 1);
  assert.ok(!service.objects.has(activeKey(app)));
}

// Losing the publish reply does not re-run it or erase the previous public pointer.
// An explicit, fresh activation can recover even when the private pointer is unchanged.
{
  const service = fakeService();
  await install(service, relA, fileA);
  await install(service, relB, fileB);
  await activateRelease(service, {app, release: relA, token});
  const key = activeKey(app);
  const before = service.calls.length;
  service.unknownNext('publish', key);
  await assert.rejects(activateRelease(service, {app, release: relB, token}),
    error => error.code === 'transport_unknown');
  assert.equal(service.calls.slice(before).filter(c => c.op === 'publish').length, 1);
  assert.equal(parseActive(service.objects.get(key)), relB);
  assert.equal(parseActive(service.publications.get(key)), relA);
  assert.equal((await activateRelease(service, {app, release: relB, token})).changed, false);
  assert.equal(parseActive(service.publications.get(key)), relB);
}

// The final publish carries the digest of the exact pointer selected.
{
  const service = fakeService();
  await install(service, relA, fileA);
  const call = service.request.bind(service);
  const key = activeKey(app);
  service.request = async (header, body) => {
    if (header.op === 'publish' && header.key === key) service.objects.set(key, activeBody(relB));
    return await call(header, body);
  };
  await assert.rejects(activateRelease(service, {app, release: relA, token}),
    error => error.code === 'conflict');
  assert.equal(service.publications.has(key), false);
}

// Retained versions paginate through ordinary list and ignore non-ready keys.
{
  const service = fakeService();
  const entries = [{path: 'index.html', bytes: bytes('xxxx'), sha256: 'c'.repeat(64)}];
  for (let i = 0; i < 23; i += 1) {
    const id = 'r' + String(i).padStart(3, '0');
    service.objects.set(readyKey(app, id), await readyMarker(app, id, entries));
    service.objects.set(releaseKey(app, id, 'index.html'), bytes('x'));
  }
  service.objects.set('apps/demo/releases/broken/ready.json', bytes('not json'));
  service.objects.set('apps/demo/releases/nested/foo/ready.json', await readyMarker(app, 'nested', entries));
  const listed = await listReadyReleases(service, {app, token, limit: 5});
  const ready = listed.filter(e => !e.error);
  assert.equal(ready.length, 23);
  assert.equal(new Set(ready.map(e => e.release)).size, 23);
  assert.ok(listed.some(e => e.release === 'broken' && e.error));
  assert.ok(!listed.some(e => e.release === 'nested'));
  assert.ok(service.calls.filter(c => c.op === 'list').length > 1);
}

// All retained apps use the same ordinary list operation, not a registry.
{
  const service = fakeService();
  await install(service, relA, fileA);
  await installRelease(service, {app: 'second', release: relA, token, files: fileB});
  const all = await listReadyReleases(service, {token, limit: 2});
  assert.deepEqual(all.map(e => [e.app, e.release]), [['demo', relA], ['second', relA]]);
  assert.ok(service.calls.filter(c => c.op === 'list').every(c => c.locations === 'apps/*'));
  const filtered = await listReadyReleases(service, {app: 'second', token});
  assert.deepEqual(filtered.map(e => [e.app, e.release]), [['second', relA]]);
}

// Stable bootstrap writes the two entry files and updates by digest CAS.
{
  const service = fakeService();
  const html = '<!doctype html><script src="./bootstrap.js"></script>';
  const script = 'location.replace("/x")';
  const first = await installBootstrap(service, {app, token, html, script});
  assert.deepEqual(first, {'index.html': 'created', 'bootstrap.js': 'created'});
  assert.deepEqual([...service.publications.keys()], [bootstrapKey(app), stableIndexKey(app)]);
  assert.equal(decoder.decode(service.objects.get(stableIndexKey(app))), html);
  assert.equal(decoder.decode(service.objects.get(bootstrapKey(app))), script);
  const creates = service.calls.filter(c => c.op === 'create').map(c => c.key);
  assert.ok(creates.indexOf(bootstrapKey(app)) < creates.indexOf(stableIndexKey(app)),
    'bootstrap script is written before the HTML that references it');
  const second = await installBootstrap(service, {app, token, html, script});
  assert.deepEqual(second, {'index.html': 'unchanged', 'bootstrap.js': 'unchanged'});
  const third = await installBootstrap(service, {app, token, html, script: 'location.replace("/y")'});
  assert.equal(third['bootstrap.js'], 'updated');
  assert.equal(service.calls.filter(c => c.op === 'modify').length, 1);
  service.denyNext('modify', bootstrapKey(app), 'content_mismatch');
  await assert.rejects(installBootstrap(service, {app, token, html, script: 'location.replace("/z")'}),
    error => error.code === 'conflict' && /changed concurrently/.test(error.message));
}

// File ordering and manifest identity are canonical ASCII, not locale order.
{
  const unordered = [
    {rel: 'a.js', bytes: bytes('lower')},
    {rel: 'index.html', bytes: bytes('<html>')},
    {rel: 'B.js', bytes: bytes('upper')},
  ];
  const forward = await releaseEntries(unordered);
  const reverse = await releaseEntries([...unordered].reverse());
  assert.deepEqual(forward.map(e => e.path), ['B.js', 'a.js', 'index.html']);
  assert.equal(await manifestDigest(forward), await manifestDigest(reverse));
  assert.equal(asciiCompare('B.js', 'a.js'), -1);
}

// A stale listed row cannot act on a changed app, endpoint or program.
{
  const bound = {app: 'demo', endpoint: 'https://a.test/_skrynia/', programId: 'a'.repeat(64)};
  assert.equal(assertReleaseSelection(bound, {...bound}), true);
  for (const field of ['app', 'endpoint', 'programId']) {
    assert.throws(() => assertReleaseSelection(bound, {...bound, [field]: 'changed'}),
      error => error.code === 'stale_selection');
  }
}

console.log('release management: install, seal, CAS activation, pagination and bootstrap tests passed');
