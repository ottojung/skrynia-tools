#!/usr/bin/env node
// Real native HTTP qualification using the public program-ID protocol.
// Disposable compiled kernel, Program 0 and ordinary native service only.
// The service retains its own application credentials; the routing ID is public.

import assert from 'node:assert/strict';
import { createHash, randomBytes } from 'node:crypto';
import { spawn } from 'node:child_process';
import { createServer } from 'node:net';
import net from 'node:net';
import http from 'node:http';
import { mkdtemp, mkdir, readFile, writeFile, rm, stat } from 'node:fs/promises';
import * as fsn from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { setTimeout as delay } from 'node:timers/promises';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const ADAPTER = new URL('../../../web-admin-v3/binary_transport.js', import.meta.url).href;
const { createProgramPostTransport } = await import(ADAPTER);

// Exact compiled-artifact pins (SHA-256 of bytes, verified at startup).
// The compiled-stack runner supplies both path and digest. No historical
// artifact is used as a default: an unpinned run fails closed.
const pin = (envPath, envSha, note) => {
  const path = process.env[envPath];
  const sha = process.env[envSha];
  if (!path || !/^[0-9a-f]{64}$/i.test(sha || '')) {
    throw new Error(`compiled-stack must supply ${envPath} and ${envSha}`);
  }
  return { path, sha256: sha.toLowerCase(), note };
};
export const PINS = {
  kernel: pin('SKRYNIA_KERNEL_BIN', 'SKRYNIA_KERNEL_SHA256',
    'explicit-root K10 kernel compiled by compiled-stack'),
  p0: pin('SKRYNIA_P0_WASM', 'SKRYNIA_P0_SHA256',
    'program-ID dispatcher compiled by compiled-stack'),
  service: pin('SKRYNIA_P1_WASM', 'SKRYNIA_P1_SHA256',
    'ordinary nonzero WASM service compiled by compiled-stack'),
  echo: pin('SKRYNIA_ECHO_GUEST', 'SKRYNIA_ECHO_SHA256',
    'ordinary private guest compiled by compiled-stack'),
};
export const P0_FRAME_PROTOCOL = 'program-id-32+opaque-payload';

const results = [];
function rec(name, ok, detail = '') {
  results.push({ name, ok: Boolean(ok), detail: String(detail) });
  console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ' :: ' + detail : ''}`);
  return ok;
}
export const sha256hex = b => createHash('sha256').update(b).digest('hex');
export const sha256buf = b => createHash('sha256').update(b).digest();
export async function hashFile(p) { return sha256hex(await readFile(p)); }
export async function exists(p) { try { await stat(p); return true; } catch { return false; } }

const _reservedPorts = new Set();
export async function freePort() {
  for (let attempt = 0; attempt < 20; attempt += 1) {
    const port = await new Promise((ok, no) => {
      const s = createServer();
      s.on('error', no);
      s.listen(0, '127.0.0.1', () => {
        const p = s.address().port;
        s.close(e => e ? no(e) : ok(p));
      });
    });
    if (!_reservedPorts.has(port)) {
      _reservedPorts.add(port);
      return port;
    }
  }
  throw new Error('freePort: exhausted attempts allocating a process-unique port');
}
export async function waitTcp(port, proc, logPath, tries = 250) {
  for (let i = 0; i < tries; i += 1) {
    if (proc.exitCode !== null) {
      throw new Error('process died rc=' + proc.exitCode + ' tail=' + (await readFile(logPath, 'utf8')).slice(-800));
    }
    const up = await new Promise(res => {
      const s = net.createConnection({ host: '127.0.0.1', port }, () => { s.destroy(); res(true); });
      s.on('error', () => res(false)); s.setTimeout(200, () => { s.destroy(); res(false); });
    });
    if (up) return;
    await delay(100);
  }
  throw new Error('timeout waiting for tcp ' + port + ' tail=' + (await readFile(logPath, 'utf8')).slice(-800));
}
export async function stopProc(proc) {
  if (!proc || proc.exitCode !== null) return;
  proc.kill('SIGTERM');
  for (let i = 0; i < 50; i += 1) { if (proc.exitCode !== null) return; await delay(100); }
  try { proc.kill('SIGKILL'); } catch {}
}

// ---- native wire helpers (mirror the P1 ordinary service ABI; P0 decodes none) ----
export const putId = b => { const x = Buffer.from(b); const h = Buffer.alloc(2); h.writeUInt16LE(x.length); return Buffer.concat([h, x]); };
export const putBlob = b => { const x = Buffer.from(b); const h = Buffer.alloc(4); h.writeUInt32LE(x.length); return Buffer.concat([h, x]); };
export const registerOp = (opCap, adminCap, wasm) => Buffer.concat([Buffer.from([0x01, 0x0f]), putId(opCap), putId(adminCap), putBlob(wasm)]);
export const lookupOp = iid => Buffer.concat([Buffer.from([0x01, 0x04]), putId(iid)]);
export const invokeOp = (iid, payload) => Buffer.concat([Buffer.from([0x01, 0x03]), putId(iid), putBlob(payload)]);
export const appPutOp = (adminCap, key, value) => Buffer.concat([
  Buffer.from([0x01, 0x06]), putId(adminCap), putBlob(key),
  Buffer.from([0]), // expect-absent precondition
  putBlob(value),
]);
export const appCasOp = (adminCap, key, expectedHash, value) => Buffer.concat([
  Buffer.from([0x01, 0x06]), putId(adminCap), putBlob(key),
  Buffer.from([1]), Buffer.from(expectedHash), putBlob(value),
]);
export const appGetOp = (iid, key) => Buffer.concat([Buffer.from([0x01, 0x07]), putId(iid), putBlob(key)]);

// Kernel response envelope: 0x01(version) || status || u32 LE length || body.
export function decodeResponse(buf) {
  const b = Buffer.from(buf);
  if (b.length < 6 || b[0] !== 1) throw new Error('bad native response framing: ' + b.subarray(0, 16).toString('hex'));
  const len = b.readUInt32LE(2);
  if (6 + len !== b.length) throw new Error('bad native response length: ' + len + ' vs ' + (b.length - 6));
  return { status: b[1], body: b.subarray(6) };
}

// Direct kernel POST with an arbitrary full body (used only for forged frames).
export async function rawKernelBody(port, body, timeoutMs = 15000) {
  return await new Promise((ok, no) => {
    const req = http.request({ host: '127.0.0.1', port, path: '/', method: 'POST',
      headers: { 'Content-Type': 'application/octet-stream', 'Content-Length': body.length } }, res => {
      const chunks = []; res.on('data', c => chunks.push(c)); res.on('end', () => ok({ http: res.statusCode, body: Buffer.concat(chunks) }));
    });
    req.on('error', no); req.setTimeout(timeoutMs, () => req.destroy(new Error('kernel timeout')));
    req.end(Buffer.from(body));
  });
}
export function framed(programId, payload) {
  const id = Buffer.from(programId);
  assert.equal(id.length, 32, 'program ID width');
  return Buffer.concat([id, Buffer.from(payload)]);
}
export const directEndpoint = port => `http://127.0.0.1:${port}/`;
export function badRoutingFrames(programId, payload) {
  const changed = Buffer.from(programId);
  changed[0] ^= 1;
  return [
    ['unknown single-bit ID', framed(changed, payload)],
    ['unknown all-zero ID', framed(Buffer.alloc(32), payload)],
    ['unknown digest ID', framed(sha256buf(programId), payload)],
    ['empty frame', Buffer.alloc(0)],
    ['one-byte frame', programId.subarray(0, 1)],
    ['31-byte truncated ID', programId.subarray(0, 31)],
    ['withdrawn version/token envelope', Buffer.concat([Buffer.from([1]), changed, payload])],
  ];
}

export async function startKernel({ base, port, programId, opCap, logs, management }) {
  const op = join(base, 'operator'), us = join(base, 'user');
  const repository = join(us, 'p0-programs');
  assert.equal(programId.length, 32, 'program ID width');
  const file = join(repository, programId.toString('hex') + '.wasm');
  const capFile = join(us, 'programs', 'operator.cap');
  if (await exists(us)) {
    // Restart means read the existing state, never silently repair it.
    assert.equal(management, undefined, 'manager provisioning is first boot only');
    assert.equal(await hashFile(file), PINS.service.sha256, 'persisted service pin');
    assert.deepEqual(await readFile(capFile), Buffer.from(opCap));
  } else {
    await mkdir(op, { recursive: true });
    await mkdir(repository, { recursive: true });
    for (const s of ['active', 'blob', 'ready', 'appdata']) await mkdir(join(us, 'programs', s), { recursive: true });
    await writeFile(file, await readFile(PINS.service.path), { flag: 'wx' });
    await writeFile(capFile, opCap, { mode: 0o600, flag: 'wx' });
    if (management) {
      assert.equal(management.id.length, 32);
      assert.equal(management.verifier.length, 32);
      assert.notDeepEqual(management.id, programId);
      const security = join(us, 'security');
      await mkdir(security, { mode: 0o700 });
      await writeFile(join(security, 'program-management.sha256'),
        management.verifier, {mode:0o600,flag:'wx'});
      await writeFile(join(repository, management.id.toString('hex') + '.wasm'),
        management.wasm, {mode:0o600,flag:'wx'});
    }
  }
  const logPath = join(base, logs);
  const fd = fsn.openSync(logPath, 'a');
  const env = {...process.env, SKRYNIA_ROOT_WASM: PINS.p0.path,
    SKRYNIA_OPERATOR_DIR: op, SKRYNIA_USER_DIR: us, SKRYNIA_BIND: `127.0.0.1:${port}`};
  delete env.SKRYNIA_SYSCALL_URL;
  const proc = spawn(PINS.kernel.path, [], { env, stdio: ['ignore', fd, fd] });
  proc.on('close', () => { try { fsn.closeSync(fd); } catch {} });
  try { await waitTcp(port, proc, logPath); }
  catch (error) { await stopProc(proc); throw error; }
  return { proc, op, us, logPath };
}

async function main() {
  for (const [name, a] of Object.entries(PINS)) {
    const okName = `pin ${name} sha256 ${a.sha256.slice(0, 12)}`;
    rec(okName, (await exists(a.path)) && (await hashFile(a.path)) === a.sha256, a.note);
    assert.equal(await hashFile(a.path), a.sha256, `pinned ${name} sha256 mismatch`);
  }

  const tmp = await mkdtemp(join(tmpdir(), 'webadmin-v3-native-e2e-'));
  const procs = [];
  const programId = randomBytes(32);
  const opCap = sha256buf(Buffer.from('webadmin-v3-e2e-operator-cap'));
  const adminCap = sha256buf(Buffer.from('webadmin-v3-e2e-admin-cap'));
  const iid = sha256buf(adminCap);
  let ok = false;
  try {
    const kernelPort = await freePort();
    const kernel = await startKernel({ base: join(tmp, 'kernel'), port: kernelPort, programId, opCap, logs: 'kernel.log' });
    procs.push(kernel.proc);
    rec('pinned kernel booted with P0 root + ordinary P1 service', kernel.proc.exitCode === null,
      `bind 127.0.0.1:${kernelPort}`);

    const endpoint = directEndpoint(kernelPort);
    const transport = createProgramPostTransport(endpoint, programId.toString('hex'));
    rec('adapter bound directly to kernel endpoint', transport.endpoint === endpoint);
    const op = async (payload, label) => {
      const resp = await transport.post(payload);
      assert.ok(resp instanceof Uint8Array, `${label}: adapter must return bytes`);
      const d = decodeResponse(resp);
      rec(label, d.status === 0, `native status ${d.status}, body ${d.body.length}B`);
      return d;
    };
    const echoWasm = await readFile(PINS.echo.path);
    await op(registerOp(opCap, adminCap, echoWasm), 'A1 register ordinary private guest via adapter');
    await op(lookupOp(iid), 'A2 lookup registered guest via adapter');
    const invoked = await op(invokeOp(iid, Buffer.from('webadmin-v3-e2e-payload')), 'A3 invoke ordinary guest via adapter');
    rec('A3b ordinary service echoed payload byte-exact', invoked.body.toString() === 'webadmin-v3-e2e-payload');

    const key = Buffer.from('app/release-pointer');
    const v1 = Buffer.from('release-A');
    await op(appPutOp(adminCap, key, v1), 'A4 AppPut initial value via adapter');
    const got1 = await op(appGetOp(iid, key), 'A5 AppGet initial value via adapter');
    rec('A5b value round-tripped through P0 to ordinary service', got1.body.toString() === 'release-A');

    const v2 = Buffer.from('release-B');
    await op(appCasOp(adminCap, key, sha256buf(v1), v2), 'A6 bounded CAS via adapter');
    const got2 = await op(appGetOp(iid, key), 'A7 AppGet after CAS via adapter');
    rec('A7b CAS updated value through the real stack', got2.body.toString() === 'release-B');
    const gotAgain = await op(appGetOp(iid, key), 'A8 repeatable read (rollback target readable)');
    rec('A8b repeat read stable', gotAgain.body.toString() === 'release-B');

    // Unknown or truncated public IDs must be rejected by Program 0,
    // not merely decoded as errors by the ordinary service.
    for (const [name, body] of badRoutingFrames(programId, lookupOp(iid))) {
      const r = await rawKernelBody(kernelPort, body);
      const hex = r.body.toString('hex');
      const leaked = [opCap, adminCap].some(c => hex.includes(c.toString('hex')));
      rec(name, r.http >= 400 && !leaked, `http ${r.http}`);
    }
    // Liveness: P0 denied frames must not kill the kernel or corrupt state.
    const alive = await op(appGetOp(iid, key), 'B11 kernel alive after forged frames');
    rec('B11b state unchanged after denial', alive.body.toString() === 'release-B');

    // The public ID does not convey application mutation authority.
    const wrongAdmin = randomBytes(32);
    const wrongRegister = decodeResponse(await transport.post(registerOp(randomBytes(32), wrongAdmin, echoWasm)));
    rec('public route does not authorize registration', wrongRegister.status === 1);
    // Any 32-byte value may name a new, independent write namespace. A read
    // capability used as a write capability cannot CAS the original object.
    const wrongWrite = decodeResponse(await transport.post(appCasOp(iid, key, sha256buf(v2), Buffer.from('forged'))));
    rec('read capability cannot CAS the original object', wrongWrite.status === 1);
    const unchanged = decodeResponse(await transport.post(appGetOp(iid, key)));
    rec('application state unchanged after denied writes', unchanged.status === 0 && unchanged.body.equals(v2));

    const evidence = {
      kind: 'web-admin-v3 real native HTTP E2E',
      p0_frame_protocol: P0_FRAME_PROTOCOL,
      verified_at: new Date().toISOString(),
      pins: Object.fromEntries(Object.entries(PINS).map(([k, v]) => [k, { path: v.path, sha256: v.sha256, note: v.note }])),
      adapter: ADAPTER,
      adapter_endpoint: endpoint,
      processes: { kernel: PINS.kernel.path },
      authority_policy: 'public routing ID; private disposable ordinary service capabilities',
      results,
      ALL_OK: results.every(r => r.ok),
    };
    if (process.env.E2E_EVIDENCE_OUT) {
      await writeFile(process.env.E2E_EVIDENCE_OUT, JSON.stringify(evidence, null, 2) + '\n');
    }
    console.log(JSON.stringify(evidence, null, 2));
    console.log(evidence.ALL_OK
      ? 'PASS web-admin-v3 real native HTTP E2E: adapter+kernel+P0+ordinary service end-to-end, forged P0 framing fail-closed'
      : 'FAIL web-admin-v3 real native HTTP E2E');
    ok = evidence.ALL_OK;
    if (!ok) process.exitCode = 1;
  } finally {
    for (const p of procs) { try { await stopProc(p); } catch {} }
    await delay(200);
    if (ok) await rm(tmp, { recursive: true, force: true });
    else console.error('preserved tmp for diagnosis:', tmp);
  }
}

// Reusable as a library (see chromium.mjs); run only when invoked directly.
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch(e => { console.error(e.stack || String(e)); process.exit(1); });
}
