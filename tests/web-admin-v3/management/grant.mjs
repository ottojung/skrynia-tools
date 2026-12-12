import assert from 'node:assert/strict';
import {execFile} from 'node:child_process';
import {existsSync} from 'node:fs';
import {mkdtemp, mkdir, readFile, rm, writeFile} from 'node:fs/promises';
import http from 'node:http';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {promisify} from 'node:util';
import {fileURLToPath} from 'node:url';
import {manifestDigest, readyMarker, releaseEntries} from '../../../web-admin-v3/release.js';
import {assertScope, createGrantClient, decodeResponse, encodeFrame, grantHeaders, sha256Hex as clientSha} from '../../../web-admin-v3/grant.js';

const runFile = promisify(execFile);
const root = fileURLToPath(new URL('../../..', import.meta.url));
const binary = join(root, 'target/debug/skrynia-grant-cli');
const programId = 'ab'.repeat(32);

const headerBytes = header => {
  const raw = Buffer.from(JSON.stringify(header), 'utf8');
  const prefix = Buffer.alloc(4);
  prefix.writeUInt32LE(raw.length, 0);
  return Buffer.concat([prefix, raw]);
};

// Exact shared framing: 32-byte program ID, u32LE JSON length, JSON, body.
{
  const seen = [];
  const fetchImpl = async (url, init) => {
    seen.push(init.body);
    return {status: 200, body: null, async arrayBuffer() { return headerBytes({v: 1, ok: true, result: {bytes: 0, sha256: 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855'}}); }};
  };
  const client = createGrantClient({endpoint: 'https://grants.example.test/', programId, fetchImpl});
  await client.request(...grantHeaders.get('a/b'));
  assert.equal(seen.length, 1);
  const sent = Buffer.from(seen[0]);
  assert.deepEqual(sent.subarray(0, 32), Buffer.alloc(32, 0xab));
  assert.deepEqual(sent.subarray(32), Buffer.concat([headerBytes({v: 1, op: 'get', key: 'a/b'}), Buffer.alloc(0)]));
}

// Definitive denial carries no body and surfaces the server error string.
{
  const fetchImpl = async () => ({
    status: 200,
    body: null,
    async arrayBuffer() { return headerBytes({v: 1, ok: false, error: 'grant_quota_exceeded'}); },
  });
  const client = createGrantClient({endpoint: 'https://grants.example.test/', programId, fetchImpl});
  await assert.rejects(client.request(...grantHeaders.create('tok', 'k', new Uint8Array([1]))), error => {
    assert.equal(error.code, 'denied');
    assert.equal(error.error, 'grant_quota_exceeded');
    return true;
  });
}

// An error frame with trailing bytes is an unknown outcome, never a denial.
{
  const fetchImpl = async () => ({
    status: 200,
    body: null,
    async arrayBuffer() {
      return Buffer.concat([headerBytes({v: 1, ok: false, error: 'internal'}), Buffer.from([9])]);
    },
  });
  const client = createGrantClient({endpoint: 'https://grants.example.test/', programId, fetchImpl});
  await assert.rejects(client.request(...grantHeaders.head('k')), error => {
    assert.equal(error.code, 'transport_unknown');
    return true;
  });
}

// Transport failure is unknown and never replayed: exactly one attempt.
{
  let calls = 0;
  const fetchImpl = async () => {
    calls += 1;
    throw Error('connection reset');
  };
  const client = createGrantClient({endpoint: 'https://grants.example.test/', programId, fetchImpl});
  await assert.rejects(client.request(...grantHeaders.list('tok', 'apps.*', 10)), error => {
    assert.equal(error.code, 'transport_unknown');
    return true;
  });
  assert.equal(calls, 1);
}

// Client-side validation fails before any request bytes leave the browser.
{
  assert.throws(() => grantHeaders.get(''), /key/i);
  assert.doesNotThrow(() => grantHeaders.delegate('tok', 'a.*', [], 1, 1));
  assert.throws(() => grantHeaders.delegate('tok', 'a.*', [], Number.MAX_SAFE_INTEGER + 1, 1), /limits/i);
  assert.throws(() => assertScope('a/b/'), /key/i);
  assert.doesNotThrow(() => assertScope('a/b/*'));
  assert.throws(() => createGrantClient({endpoint: 'http://localhost.evil/', programId: programId, fetchImpl: async () => { throw Error('no'); }}), /loopback/i);
  assert.doesNotThrow(() => createGrantClient({endpoint: 'http://127.0.0.1:9/', programId: programId, fetchImpl: async () => { throw Error('no'); }}));
  assert.throws(() => grantHeaders.inspect('tok', 'zz'), /Grant ID/i);
}

// Successful reads return parsed metadata with the trailing object bytes.
{
  const fetchImpl = async () => ({
    status: 200,
    body: null,
    async arrayBuffer() {
      const sha = await clientSha(Buffer.from('hello'));
      return Buffer.concat([headerBytes({v: 1, ok: true, result: {bytes: 5, sha256: sha}}), Buffer.from('hello')]);
    },
  });
  const client = createGrantClient({endpoint: 'https://grants.example.test/', programId, fetchImpl});
  const {result, body} = await client.request(...grantHeaders.get('k'));
  assert.deepEqual(result, {bytes: 5, sha256: await clientSha(Buffer.from('hello'))});
  assert.deepEqual(Buffer.from(body), Buffer.from('hello'));
  const {header} = decodeResponse(encodeFrame({v: 1, ok: true, result: null}));
  assert.equal(header.v, 1);
}

// Ordinary grant admin objects above the retired frame ceiling round-trip.
{
  const body = new Uint8Array(17 * 1024 * 1024 + 3).fill(71);
  const meta = {bytes: body.length, sha256: await clientSha(body)};
  let calls = 0;
  let lying = false;
  const client = createGrantClient({endpoint:'https://grants.example.test/',programId,
    fetchImpl:async(_url, init)=>{
      calls++;
      const raw = Buffer.from(init.body);
      const n = raw.readUInt32LE(32);
      const h = JSON.parse(raw.subarray(36,36+n).toString());
      if (h.op === 'get') return new Response(frame({v:1,ok:true,result:meta},body));
      assert.equal(raw.length-36-n,body.length);
      return new Response(frame({v:1,ok:true,result:lying ? {...meta,sha256:'0'.repeat(64)} : meta}));
    }});
  assert.deepEqual((await client.request(...grantHeaders.create('tok','large',body))).result,meta);
  assert.equal((await client.request(...grantHeaders.get('large'))).body.length,body.length);
  lying = true;
  await assert.rejects(client.request(...grantHeaders.modify('tok','large',meta.sha256,body)),
    e=>e.code==='transport_unknown');
  assert.equal(calls,3);
}

console.log('grant shared request client tests passed');

// The compiled CLI speaks the same shared operations; hermetic smoke below.
async function run(args) {
  try {
    const {stdout, stderr} = await runFile(binary, args, {timeout: 30000});
    return {code: 0, stdout, stderr};
  } catch (error) {
    return {code: error.code ?? 2, stdout: error.stdout ?? '', stderr: error.stderr ?? ''};
  }
}

function frame(header, body = Buffer.alloc(0)) {
  const raw = Buffer.from(JSON.stringify(header), 'utf8');
  const prefix = Buffer.alloc(4);
  prefix.writeUInt32LE(raw.length, 0);
  return Buffer.concat([prefix, raw, body]);
}

const requests = [];
const adminStore = new Map();
const staticOutput = new Map();
let corruptPublicationAck;
let rejectPublication;
const bigStore = new Map();
const liarStore = new Map();
let corruptAck = false;
const server = http.createServer((req, res) => {
  const chunks = [];
  req.on('data', chunk => chunks.push(chunk));
  req.on('end', async () => {
    const raw = Buffer.concat(chunks);
    requests.push(raw);
    const id = raw.subarray(0, 32);
    assert.deepEqual(id, Buffer.alloc(32, 0xab));
    const length = raw.readUInt32LE(32);
    const header = JSON.parse(raw.subarray(36, 36 + length).toString('utf8'));
    const body = raw.subarray(36 + length);
    const admin = typeof header.key === 'string' && header.key.startsWith('apps/admin/');
    if (header.op === 'inspect') {
      res.end(frame({v: 1, ok: true, result: {id: header.id, userCount: 1}}));
    } else if (admin && header.op === 'head') {
      if (!adminStore.has(header.key)) res.end(frame({v: 1, ok: false, error: 'object_not_found'}));
      else {
        const current = adminStore.get(header.key);
        res.end(frame({v: 1, ok: true, result: {bytes: current.length, sha256: await clientSha(current)}}));
      }
    } else if (admin && header.op === 'publish') {
      const current = adminStore.get(header.key);
      assert.equal(body.length, 0);
      assert.match(header.ifSha256, /^[0-9a-f]{64}$/);
      if (header.key === rejectPublication) res.end(frame({v: 1, ok: false, error: 'publication_rejected'}));
      else if (!current || header.ifSha256 !== await clientSha(current)) {
        res.end(frame({v: 1, ok: false, error: 'content_mismatch'}));
      } else {
        staticOutput.set(header.key, current);
        res.end(frame({v: 1, ok: true, result: header.key === corruptPublicationAck ? {} : null}));
      }
    } else if (admin && header.op === 'unpublish') {
      assert.equal(body.length, 0);
      staticOutput.delete(header.key);
      res.end(frame({v: 1, ok: true, result: null}));
    } else if (admin && header.op === 'create') {
      if (adminStore.has(header.key)) res.end(frame({v: 1, ok: false, error: 'object_exists'}));
      else {
        adminStore.set(header.key, body);
        const sha = corruptAck ? 'f'.repeat(64) : await clientSha(body);
        res.end(frame({v: 1, ok: true, result: {bytes: body.length, sha256: sha}}));
      }
    } else if (admin && header.op === 'modify') {
      const current = adminStore.get(header.key);
      if (!current) res.end(frame({v: 1, ok: false, error: 'object_not_found'}));
      else if (header.ifSha256 !== await clientSha(current)) res.end(frame({v: 1, ok: false, error: 'content_mismatch'}));
      else {
        adminStore.set(header.key, body);
        res.end(frame({v: 1, ok: true, result: {bytes: body.length, sha256: await clientSha(body)}}));
      }
    } else if (header.op === 'create' && header.key === 'big') {
      bigStore.set('big', body);
      res.end(frame({v: 1, ok: true, result: {bytes: body.length, sha256: await clientSha(body)}}));
    } else if (header.op === 'create' && header.key === 'liar') {
      liarStore.set('liar', body);
      res.end(frame({v: 1, ok: true, result: {bytes: body.length, sha256: '0'.repeat(64)}}));
    } else if (header.op === 'create') {
      assert.deepEqual(body, Buffer.from('hello'));
      res.end(frame({v: 1, ok: false, error: 'grant_quota_exceeded'}));
    } else if (header.op === 'get' && header.key === 'big') {
      const data = bigStore.get('big') || Buffer.alloc(0);
      res.end(frame({v: 1, ok: true, result: {bytes: data.length, sha256: await clientSha(data)}}, data));
    } else if (header.op === 'get' && header.key === 'bad') {
      res.end(frame({v: 1, ok: true, result: {bytes: 5, sha256: 'f'.repeat(64)}}, Buffer.from('hello')));
    } else if (header.op === 'get') {
      res.end(frame({v: 1, ok: true, result: {bytes: 5, sha256: '2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824'}}, Buffer.from('hello')));
    } else {
      res.end(frame({v: 1, ok: false, error: 'internal'}));
    }
  });
});
await new Promise(done => server.listen(0, '127.0.0.1', done));
const endpoint = `http://127.0.0.1:${server.address().port}/`;
const base = ['--endpoint', endpoint, '--program-id', programId];

const work = await mkdtemp(join(tmpdir(), 'skrynia-grant-cli-'));
try {
  const before = requests.length;
  assert.throws(() => grantHeaders.publish('tok', 'k'), /SHA-256/);
  const init = await run(['init-local', '--dir', work, '--endpoint', endpoint, '--program-id', programId]);
  assert.equal(init.code, 0);
  const config = JSON.parse(await readFile(join(work, 'grant-admin.json'), 'utf8'));
  assert.deepEqual(config, {endpoint, programId});
  assert.equal(requests.length, before);

  for (const args of [[], ['frobnicate', ...base], ['get', ...base], ['get', ...base, '--key', 'a'], ['inspect', ...base, '--id', 'ab'.repeat(16)]]) {
    const probe = await run(args);
    assert.equal(probe.code, 3, JSON.stringify(args));
  }
  assert.equal(requests.length, before);
  const badScheme = await run(['get', '--endpoint', 'http://example.com/', '--program-id', programId, '--key', 'a', '--out', join(work, 'o')]);
  assert.equal(badScheme.code, 3);

  const tokenFile = join(work, 'token.txt');
  await writeFile(tokenFile, 'user-token\n');
  const inspected = await run(['inspect', ...base, '--token-file', tokenFile, '--id', 'ab'.repeat(16)]);
  assert.equal(inspected.code, 0);
  assert.equal(JSON.parse(inspected.stdout).userCount, 1);
  const outFile = join(work, 'object.bin');
  const gotten = await run(['get', ...base, '--key', 'a', '--out', outFile]);
  assert.equal(gotten.code, 0);
  assert.deepEqual(await readFile(outFile), Buffer.from('hello'));
  const denied = await run(['create', ...base, '--token', 'user-token', '--key', 'k', '--file', outFile]);
  assert.equal(denied.code, 1);
  assert.match(denied.stdout, /denied: grant_quota_exceeded/);

  // Publishing and revoking one exact stored version do not modify the object.
  const staticKey = 'apps/admin/example.txt';
  const directBase = [...base, '--token', 'user-token', '--key', staticKey];
  assert.equal((await run(['create', ...directBase, '--file', outFile])).code, 0);
  assert.ok(!staticOutput.has(staticKey));
  const sha = await clientSha(adminStore.get(staticKey));
  const noDigest = await run(['publish', ...directBase]);
  assert.equal(noDigest.code, 3);
  const exposed = await run(['publish', ...directBase, '--expect', sha]);
  assert.equal(exposed.code, 0, exposed.stdout + exposed.stderr);
  assert.equal(staticOutput.get(staticKey).toString(), 'hello');
  const hidden = await run(['unpublish', ...directBase]);
  assert.equal(hidden.code, 0);
  assert.ok(!staticOutput.has(staticKey));
  assert.equal(adminStore.get(staticKey).toString(), 'hello');
  adminStore.delete(staticKey);
  const browserClient = createGrantClient({endpoint, programId});
  adminStore.set(staticKey, Buffer.from('hello'));
  corruptPublicationAck = staticKey;
  await assert.rejects(browserClient.request(...grantHeaders.publish('tok', staticKey, sha)),
    e => e.code === 'transport_unknown');
  assert.deepEqual(await browserClient.request(...grantHeaders.unpublish('tok', staticKey)), {
    result: null, body: new Uint8Array(),
  });
  corruptPublicationAck = undefined;
  adminStore.delete(staticKey);

  // Subscription operations are the same shared wire, not new operations.
  const frameOp = raw => {
    const n = raw.readUInt32LE(32);
    return JSON.parse(raw.subarray(36, 36 + n).toString('utf8'));
  };
  const wireOp = async args => {
    const before = requests.length;
    const r = await run(args);
    assert.equal(r.code, 1, r.stdout + r.stderr);
    assert.equal(requests.length, before + 1);
    return frameOp(requests.at(-1));
  };
  assert.deepEqual(await wireOp(['vapid', ...base]), {v: 1, op: 'vapid'});
  assert.deepEqual(
    await wireOp(['subscribe', ...base, '--token', 'user-token', '--locations', 'apps/*',
      '--endpoint-url', 'https://push.example/x', '--p256dh', 'pk', '--auth', 'aa', '--events', 'create,modify']),
    {v: 1, op: 'subscribe', token: 'user-token', locations: 'apps/*',
      endpoint: 'https://push.example/x', keys: {p256dh: 'pk', auth: 'aa'}, events: ['create', 'modify']});
  assert.deepEqual(
    await wireOp(['update-subscription', ...base, '--id', 'ab'.repeat(16), '--capability', 'cap', '--endpoint-url', 'https://push.example/y']),
    {v: 1, op: 'updateSubscription', id: 'ab'.repeat(16), capability: 'cap', endpoint: 'https://push.example/y'});
  assert.deepEqual(
    await wireOp(['unsubscribe', ...base, '--id', 'ab'.repeat(16), '--capability', 'cap']),
    {v: 1, op: 'unsubscribe', id: 'ab'.repeat(16), capability: 'cap'});

  // Large files stream both ways: no 16 MiB client bound.
  const big = join(work, 'big.bin');
  await writeFile(big, Buffer.alloc(20 * 1024 * 1024, 0x5a));
  const uploaded = await run(['create', ...base, '--token', 'user-token', '--key', 'big', '--file', big]);
  assert.equal(uploaded.code, 0, uploaded.stdout + uploaded.stderr);
  assert.deepEqual(bigStore.get('big'), await readFile(big));
  const bigOut = join(work, 'big.out');
  const downloaded = await run(['get', ...base, '--key', 'big', '--out', bigOut]);
  assert.equal(downloaded.code, 0, downloaded.stdout + downloaded.stderr);
  assert.deepEqual(await readFile(bigOut), await readFile(big));
  // A successful upload ack that does not match the streamed bytes is unknown.
  const liar = await run(['create', ...base, '--token', 'user-token', '--key', 'liar', '--file', big]);
  assert.equal(liar.code, 2, liar.stdout + liar.stderr);
  assert.match(liar.stdout, /upload digest mismatch/);
  assert.deepEqual(liarStore.get('liar'), await readFile(big));

  const badOut = join(work, 'bad.out');
  const bad = await run(['get', ...base, '--key', 'bad', '--out', badOut]);
  assert.equal(bad.code, 2);
  assert.match(bad.stdout, /read digest mismatch/);
  assert.ok(!existsSync(badOut) && !existsSync(badOut + '.part'));

  // The ordinary CLI bootstraps the admin as an immutable release, using
  // the exact same marker encoding as the browser release manager.
  const opOf = raw => {
    const n = raw.readUInt32LE(32);
    return JSON.parse(raw.subarray(36, 36 + n).toString('utf8'));
  };
  const assets = join(work, 'assets');
  await mkdir(assets, {recursive: true});
  const shipped = ['grant.html', 'styles.css', 'binary_transport.js', 'grant.js', 'grant_install.js', 'grant_admin.js', 'release.js', 'release_ui.js', 'app_bootstrap.html', 'app_bootstrap.js'];
  for (const name of shipped) await writeFile(join(assets, name), await readFile(join(root, 'web-admin-v3', name)));
  const entries = async () => releaseEntries(await Promise.all(shipped.map(async name => ({
    rel: name === 'grant.html' ? 'index.html' : name,
    bytes: await readFile(join(assets, name)),
  }))));
  const idA = await manifestDigest(await entries());
  const installBase = [...base, '--assets', assets, '--token', 'user-token'];
  const markA = requests.length;
  const first = await run(['install-web-admin', ...installBase]);
  assert.equal(first.code, 0, first.stdout + first.stderr);
  assert.match(first.stdout, new RegExp('release ' + idA));
  const prefixA = 'apps/admin/releases/' + idA + '/';
  const expected = shipped.map(n => prefixA + (n === 'grant.html' ? 'index.html' : n))
    .concat([prefixA + 'manifest.json', prefixA + 'ready.json', 'apps/admin/bootstrap.js',
      'apps/admin/index.html', 'apps/admin/active.json']).sort();
  assert.deepEqual([...adminStore.keys()].sort(), expected);
  assert.deepEqual(JSON.parse(adminStore.get('apps/admin/active.json')), {release: idA});
  assert.deepEqual(adminStore.get(prefixA + 'manifest.json'), Buffer.from(await readyMarker('admin', idA, await entries())));
  assert.deepEqual(adminStore.get(prefixA + 'ready.json'), adminStore.get(prefixA + 'manifest.json'));
  const firstWrites = requests.slice(markA).map(opOf).filter(h => h.op === 'create');
  assert.equal(firstWrites[0].key, prefixA + 'manifest.json');
  assert.equal(firstWrites.at(-1).key, 'apps/admin/active.json');
  assert.ok(firstWrites.findIndex(h => h.key === prefixA + 'ready.json') > firstWrites.findIndex(h => h.key === prefixA + 'index.html'));
  const firstOps = requests.slice(markA).map(opOf);
  const publications = firstOps.filter(h => h.op === 'publish');
  assert.deepEqual(publications.map(h => h.key), [...shipped.map(n => prefixA + (n === 'grant.html' ? 'index.html' : n)).sort(),
    'apps/admin/bootstrap.js', 'apps/admin/index.html', 'apps/admin/active.json']);
  const readyAt = firstOps.findIndex(h => h.op === 'create' && h.key === prefixA + 'ready.json');
  assert.ok(firstOps.indexOf(publications.at(-4)) < readyAt, 'last release asset publishes before ready');
  assert.equal(firstOps.at(-1).op, 'publish');
  assert.deepEqual([...staticOutput.keys()], publications.map(h => h.key));
  assert.ok(!staticOutput.has(prefixA + 'manifest.json') && !staticOutput.has(prefixA + 'ready.json'));
  assert.deepEqual(adminStore.get('apps/admin/index.html'), await readFile(join(assets, 'app_bootstrap.html')));
  assert.deepEqual(adminStore.get('apps/admin/bootstrap.js'), await readFile(join(assets, 'app_bootstrap.js')));
  assert.ok(!adminStore.has('apps/admin/program_management.html'));

  const writes = () => requests.map(opOf).filter(h => ['create','modify','delete'].includes(h.op));
  const beforeRepeat = writes().length;
  const markRepeat = requests.length;
  const second = await run(['install-web-admin', ...installBase]);
  assert.equal(second.code, 0, second.stdout + second.stderr);
  assert.match(second.stdout, /unchanged apps\/admin\/active\.json/);
  assert.equal(writes().length, beforeRepeat);
  assert.deepEqual(requests.slice(markRepeat).map(opOf).filter(h => h.op === 'publish').map(h => h.key),
    ['apps/admin/bootstrap.js', 'apps/admin/index.html', 'apps/admin/active.json']);

  const oldActiveSha = await clientSha(adminStore.get('apps/admin/active.json'));
  const oldGrantJs = adminStore.get(prefixA + 'grant.js');
  await writeFile(join(assets, 'grant.js'), Buffer.from('// changed\n'));
  const idB = await manifestDigest(await entries());
  assert.notEqual(idA, idB);
  const idBReady = 'apps/admin/releases/' + idB + '/ready.json';
  rejectPublication = 'apps/admin/releases/' + idB + '/grant.js';
  const beforeFailure = requests.length;
  const failed = await run(['install-web-admin', ...installBase]);
  assert.equal(failed.code, 1);
  assert.match(failed.stdout, /publication_rejected/);
  assert.equal(requests.slice(beforeFailure).map(opOf)
    .filter(h => h.op === 'publish' && h.key === rejectPublication).length, 1);
  assert.ok(!adminStore.has(idBReady));
  assert.deepEqual(JSON.parse(staticOutput.get('apps/admin/active.json')), {release: idA});
  rejectPublication = undefined;
  const third = await run(['install-web-admin', ...installBase]);
  assert.equal(third.code, 0, third.stdout + third.stderr);
  assert.match(third.stdout, /updated apps\/admin\/active\.json/);
  assert.equal(adminStore.get('apps/admin/releases/' + idB + '/grant.js').toString(), '// changed\n');
  assert.deepEqual(adminStore.get(prefixA + 'grant.js'), oldGrantJs);
  assert.deepEqual(JSON.parse(adminStore.get('apps/admin/active.json')), {release: idB});
  assert.deepEqual(JSON.parse(staticOutput.get('apps/admin/active.json')), {release: idB});
  const modifies = requests.map(opOf).filter(h => h.op === 'modify');
  assert.equal(modifies.length, 1);
  assert.equal(modifies[0].key, 'apps/admin/active.json');
  assert.equal(modifies[0].ifSha256, oldActiveSha);

  // A different stable bootstrap is a conflict, not an in-place upgrade.
  const stable = adminStore.get('apps/admin/bootstrap.js');
  await writeFile(join(assets, 'app_bootstrap.js'), Buffer.from('// another bootstrap'));
  const beforeConflict = writes().length;
  const conflict = await run(['install-web-admin', ...installBase]);
  assert.equal(conflict.code, 1);
  assert.match(conflict.stdout, /immutable object differs/);
  assert.equal(writes().length, beforeConflict);
  await writeFile(join(assets, 'app_bootstrap.js'), stable);

  // A sealed release is verified but never repaired after a file disappears.
  adminStore.delete('apps/admin/releases/' + idB + '/grant.js');
  const beforeMissing = writes().length;
  const missing = await run(['install-web-admin', ...installBase]);
  assert.equal(missing.code, 1);
  assert.equal(writes().length, beforeMissing);

  // An unknown claim acknowledgement stops before any asset or activation.
  adminStore.clear();
  corruptAck = true;
  const mark = requests.length;
  const mismatch = await run(['install-web-admin', ...installBase]);
  corruptAck = false;
  assert.equal(mismatch.code, 2);
  assert.match(mismatch.stdout, /acknowledged digest mismatch/);
  assert.deepEqual(requests.slice(mark).map(opOf).filter(h => h.op === 'create').map(h => h.key),
    ['apps/admin/releases/' + idB + '/manifest.json']);
  assert.ok(!adminStore.has('apps/admin/active.json'));

  const closed = await run(['inspect', '--endpoint', 'http://127.0.0.1:1/', '--program-id', programId, '--token', 't', '--id', 'ab'.repeat(16)]);
  assert.equal(closed.code, 2);
  assert.match(closed.stdout + closed.stderr, /unknown outcome/);

  // The operator deadline is configurable; garbage is invalid input.
  const badTimeout = await run(['get', ...base, '--key', 'a', '--out', join(work, 'o'), '--timeout-secs', 'banana']);
  assert.equal(badTimeout.code, 3);
  assert.match(badTimeout.stdout + badTimeout.stderr, /timeout-secs/);
  const zeroTimeout = await run(['get', ...base, '--key', 'a', '--out', join(work, 'o'), '--timeout-secs', '0']);
  assert.equal(zeroTimeout.code, 3);
  assert.match(zeroTimeout.stdout + zeroTimeout.stderr, /timeout-secs/);

  // A hanging service hits the operator deadline on both paths, never hangs.
  const hanging = http.createServer(() => {});
  await new Promise(done => hanging.listen(0, '127.0.0.1', done));
  try {
    const slowBase = ['--endpoint', `http://127.0.0.1:${hanging.address().port}/`, '--program-id', programId, '--timeout-secs', '1'];
    const slowGet = await run(['get', ...slowBase, '--key', 'a', '--out', join(work, 'slow.bin')]);
    assert.equal(slowGet.code, 2, slowGet.stdout + slowGet.stderr);
    assert.match(slowGet.stdout, /unknown outcome/);
    const slowInspect = await run(['inspect', ...slowBase, '--token', 't', '--id', 'ab'.repeat(16)]);
    assert.equal(slowInspect.code, 2, slowInspect.stdout + slowInspect.stderr);
    assert.match(slowInspect.stdout, /unknown outcome/);
  } finally {
    await new Promise(done => hanging.close(done));
  }
} finally {
  await new Promise(done => server.close(done));
  await rm(work, {recursive: true, force: true});
}

console.log('grant CLI hermetic smoke tests passed');

// Static file installation uses only ordinary create/head/modify operations.
const {installFiles, installKey, planAfterExists, selectedInstallPath} = await import(
  new URL('../../../web-admin-v3/grant_install.js', import.meta.url).href);

assert.equal(selectedInstallPath({name: 'index.html'}, false), 'index.html');
assert.equal(selectedInstallPath({name: 'app.js', webkitRelativePath: 'dist/assets/app.js'}, true), 'assets/app.js');
assert.throws(() => selectedInstallPath({name: 'app.js'}, true), /relative file path/);
assert.throws(() => selectedInstallPath({webkitRelativePath: 'dist/'}, true), /relative file path/);

function fakeGrantService(initial = {}) {
  const objects = new Map(Object.entries(initial).map(([k, v]) => [k, new TextEncoder().encode(v)]));
  const calls = [];
  return {
    objects,
    calls,
    async request(header, body = new Uint8Array()) {
      calls.push(header);
      if (header.op === 'create') {
        if (objects.has(header.key)) throw Object.assign(Error('Denied: object_exists'), {code: 'denied', error: 'object_exists'});
        objects.set(header.key, body.slice());
        return {result: {bytes: body.length, sha256: await clientSha(body)}, body: new Uint8Array()};
      }
      if (header.op === 'head') {
        if (!objects.has(header.key)) throw Object.assign(Error('Denied: object_not_found'), {code: 'denied', error: 'object_not_found'});
        const bytes = objects.get(header.key);
        return {result: {bytes: bytes.length, sha256: await clientSha(bytes)}, body: new Uint8Array()};
      }
      if (header.op === 'modify') {
        const current = objects.get(header.key);
        if (!current) throw Object.assign(Error('Denied: object_not_found'), {code: 'denied', error: 'object_not_found'});
        if (header.ifSha256 !== await clientSha(current)) {
          throw Object.assign(Error('Denied: content_mismatch'), {code: 'denied', error: 'content_mismatch'});
        }
        objects.set(header.key, body.slice());
        return {result: {bytes: body.length, sha256: await clientSha(body)}, body: new Uint8Array()};
      }
      throw Error('unexpected operation ' + header.op);
    },
  };
}

{
  assert.equal(installKey('apps/demo/releases/1', 'assets/a.js'), 'apps/demo/releases/1/assets/a.js');
  assert.equal(installKey('', 'a.js'), 'a.js');
  assert.throws(() => installKey('apps', '../escape'), /Invalid relative install path/);
  assert.throws(() => installKey('apps', ''), /Invalid relative install path/);
  assert.equal(planAfterExists('a'.repeat(64), 'a'.repeat(64)), 'skip');
  assert.equal(planAfterExists('a'.repeat(64), 'b'.repeat(64)), 'modify');
  assert.throws(() => planAfterExists('short', 'b'.repeat(64)), /SHA-256/);
}

{
  const service = fakeGrantService({'apps/demo/main.js': 'same', 'apps/demo/changed.js': 'old'});
  const sameSha = await clientSha(new TextEncoder().encode('same'));
  const report = await installFiles(service, {
    prefix: 'apps/demo',
    token: 'user-token',
    files: [
      {rel: 'new.html', bytes: new TextEncoder().encode('<html>')},
      {rel: 'main.js', bytes: new TextEncoder().encode('same')},
      {rel: 'changed.js', bytes: new TextEncoder().encode('new')},
    ],
  });
  assert.deepEqual(report.created, ['apps/demo/new.html']);
  assert.deepEqual(report.unchanged, ['apps/demo/main.js']);
  assert.deepEqual(report.updated, ['apps/demo/changed.js']);
  assert.equal(service.calls.filter(c => c.op === 'modify').length, 1);
  assert.equal(service.calls.find(c => c.op === 'modify').ifSha256, await clientSha(new TextEncoder().encode('old')));
  assert.equal(new TextDecoder().decode(service.objects.get('apps/demo/changed.js')), 'new');
  assert.equal(sameSha.length, 64);
}

{
  let calls = 0;
  const unknown = {
    async request() {
      calls += 1;
      throw Object.assign(Error('transport failed; outcome unknown'), {code: 'transport_unknown'});
    },
  };
  await assert.rejects(
    installFiles(unknown, {prefix: 'apps/x', token: 't', files: [{rel: 'a.js', bytes: new Uint8Array([1])}]}),
    error => error.code === 'transport_unknown',
  );
  assert.equal(calls, 1, 'an unknown outcome is never replayed');
}

console.log('grant static file installer tests passed');
