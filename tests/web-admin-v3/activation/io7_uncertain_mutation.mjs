#!/usr/bin/env node
// Deterministic red/green contract for PR131 d8ef2fa: native IO7 is a
// post-effect-capable error, so a committed admin mutation that answers IO7
// must be reported as an unknown outcome, never a definitive failure or a
// replay. Fake service, injected fetch, fake DOM; no network, no build.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';

const sha = b => createHash('sha256').update(Buffer.from(b)).digest();
const A = sha('io7-A').toString('hex');
const B = sha('io7-B').toString('hex');
const C = sha('io7-C').toString('hex');
const admin = sha('io7-admin');
const iid = sha(admin);
const app = iid.toString('hex');

const putId = b => {
  const x = Buffer.from(b), h = Buffer.alloc(2);
  h.writeUInt16LE(x.length);
  return Buffer.concat([h, x]);
};
const envelope = (status, body = Buffer.alloc(0)) => {
  const h = Buffer.alloc(6);
  h[0] = 1; h[1] = status; h.writeUInt32LE(body.length, 2);
  return Buffer.concat([h, body]);
};
const activeRecord = s => {
  const b = Buffer.alloc(42);
  b[0] = 3; b[1] = s.live ? 1 : 0;
  Buffer.from(s.hash, 'hex').copy(b, 2);
  b.writeBigUInt64LE(BigInt(s.revision), 34);
  return b;
};
const readId = (b, at) => {
  const len = b.readUInt16LE(at);
  return {data: b.subarray(at + 2, at + 2 + len), next: at + 2 + len};
};
const readBlob = (b, at) => {
  const len = b.readUInt32LE(at);
  return {data: b.subarray(at + 4, at + 4 + len), next: at + 4 + len};
};
const tick = () => new Promise(r => setTimeout(r, 0));

const sourceDir = process.env.SOURCE_DIR || null;
const dir = sourceDir
  ? sourceDir
  : new URL('../../../web-admin-v3/', import.meta.url).pathname;
const load = name => import(pathToFileURL(join(dir, name)).href);
const {createNativeCapabilities} = await load('native_capabilities.js');
const {createAppsController} = await load('apps_ui.js');

// Fake compiled service. A `commit_*` mode spends the real side effect first,
// then returns the configured error: this is the with_prog_lock post-effect
// IO7 / durability shape. `no_write_*` modes are pre-effect rejections.
function fakeService(modes = {}) {
  const active = {hash: A, revision: 4, live: true};
  const ready = new Set([A, B, C]);
  const blobs = new Set();
  const attempts = {9: 0, 10: 0, 11: 0};
  const activations = [];
  function commit(op, parsed) {
    if (op === 9) {
      blobs.add(sha(parsed.code).toString('hex'));
      return envelope(0, sha(parsed.code));
    }
    if (op === 10) {
      ready.add(parsed.hash.toString('hex'));
      return envelope(0);
    }
    active.hash = parsed.target.toString('hex');
    active.revision = parsed.expected + 1;
    return envelope(0, activeRecord(active));
  }
  function errFrame(mode) {
    switch (mode) {
      case 'commit_io7': return envelope(1, Buffer.from([7]));
      case 'commit_empty': return envelope(1, Buffer.alloc(0));
      case 'commit_unknown': return envelope(1, Buffer.from([99]));
      case 'commit_status2': return envelope(2, Buffer.from([9]));
      case 'commit_lost': return {networkError: true};
      case 'commit_http503': return {httpStatus: 503, body: envelope(1, Buffer.from([7]))};
      case 'nohttp403': return {httpStatus: 403, body: envelope(1)};
      case 'no_write_conflict': return envelope(1, Buffer.from([10, 0]));
      case 'no_write_conflict_trailing': return envelope(1, Buffer.from([10, 0, 9]));
      case 'no_write_unauth': return envelope(1, Buffer.from([9]));
      case 'no_write_badreq': return envelope(1, Buffer.from([1]));
      case 'no_write_notfound': return envelope(1, Buffer.from([8]));
      case 'no_write_busy': return envelope(1, Buffer.from([11]));
      default: throw Error('unknown mode ' + mode);
    }
  }
  function handle(bytes) {
    const b = Buffer.from(bytes);
    assert.equal(b[0], 1, 'version byte');
    const op = b[1];
    if (op === 14) {
      const body = Buffer.alloc(34);
      body.writeUInt16LE(1, 0);
      iid.copy(body, 2);
      return envelope(0, body);
    }
    if (op === 12) return envelope(0, activeRecord(active));
    if (op === 13) {
      const sorted = [...ready].map(h => Buffer.from(h, 'hex')).sort((x, y) => x.compare(y));
      const body = Buffer.alloc(2 + sorted.length * 32);
      body.writeUInt16LE(sorted.length, 0);
      sorted.forEach((h, i) => h.copy(body, 2 + i * 32));
      return envelope(0, body);
    }
    if (op === 9 || op === 10 || op === 11) {
      attempts[op] += 1;
      let at = 2;
      const cap = readId(b, at); at = cap.next;
      assert.deepEqual(cap.data, admin, 'admin capability');
      let parsed;
      if (op === 9) {
        const blob = readBlob(b, at);
        parsed = {code: blob.data};
      } else if (op === 10) {
        parsed = {hash: b.subarray(at, at + 32)};
      } else {
        const expected = Number(b.readBigUInt64LE(at)); at += 8;
        parsed = {expected, target: b.subarray(at, at + 32)};
        activations.push({expected, target: parsed.target.toString('hex')});
        // A stale CAS is a pre-effect conflict regardless of configured mode.
        if (expected !== active.revision) return envelope(1, Buffer.from([10, 0]));
      }
      const mode = modes[op] || 'ok';
      if (mode !== 'ok' && !mode.startsWith('commit_')) return errFrame(mode);
      const okFrame = commit(op, parsed);
      if (mode === 'ok') return okFrame;
      return errFrame(mode);
    }
    throw Error('unexpected opcode ' + op);
  }
  const fetchImpl = async (_url, init) => {
    const frame = Buffer.from(init.body);
    assert.deepEqual(frame.subarray(0, 32), Buffer.alloc(32, 0x61));
    const out = handle(frame.subarray(32));
    if (out && out.networkError) {
      throw Object.assign(Error('socket hang up'), {code: 'ECONNRESET'});
    }
    if (out && out.httpStatus) {
      return {status: out.httpStatus, arrayBuffer: async () => out.body};
    }
    return {status: 200, arrayBuffer: async () =>
      out.buffer.slice(out.byteOffset, out.byteOffset + out.byteLength)};
  };
  return {fetchImpl, attempts, activations, blobs, ready,
    get active() { return {...active}; }};
}

function capsFor(svc) {
  return createNativeCapabilities({
    endpoint: 'http://127.0.0.1:1/_skrynia/',
    programId: '61'.repeat(32),
    readCap: app,
    adminCap: admin.toString('hex'),
  }, svc.fetchImpl);
}

let ok = 0;
const check = (name, cond, detail = '') => {
  assert.ok(cond, name + (detail ? ': ' + detail : ''));
  ok += 1;
  console.log('PASS ' + name + (detail ? ' :: ' + detail : ''));
};

// ---- A) IO7 (and other ambiguous nonzero statuses) after a real commit ----
for (const [op, mode] of [[11, 'commit_io7'], [10, 'commit_io7'], [9, 'commit_io7']]) {
  const svc = fakeService({[op]: mode});
  const caps = capsFor(svc);
  const invoke = op === 11
    ? () => caps.activateRelease(app, B, {expectedActive: A, expectedPointerVersion: 4})
    : op === 10 ? () => caps.sealRelease(app, B)
      : () => caps.stageRelease(app, Buffer.from('io7-code'));
  await assert.rejects(invoke(), e => e && e.code === 'uncertain',
    'op ' + op + ' IO7 after commit must be an unknown outcome');
  check('op ' + op + ' committed IO7 -> code=uncertain', true);
  assert.equal(svc.attempts[op], 1, 'op ' + op + ' must not replay');
  check('op ' + op + ' spends exactly one mutation (no replay)', true);
}
{
  const svc = fakeService({11: 'commit_io7'});
  const caps = capsFor(svc);
  await assert.rejects(
    caps.activateRelease(app, B, {expectedActive: A, expectedPointerVersion: 4}),
    e => e && e.code === 'uncertain');
  const state = await caps.getAppState(app);
  check('IO7 case really committed A->B rev4->5', state.pointerVersion === 5 && state.active === B,
    'rev ' + state.pointerVersion + ' active ' + state.active);
}

for (const mode of ['commit_empty', 'commit_unknown', 'commit_status2']) {
  const svc = fakeService({11: mode});
  await assert.rejects(
    capsFor(svc).activateRelease(app, B, {expectedActive: A, expectedPointerVersion: 4}),
    e => e && e.code === 'uncertain', mode + ' must be an unknown outcome');
  check(mode + ' -> code=uncertain', true);
  assert.equal(svc.attempts[11], 1, mode + ' must not replay');
  const state = await capsFor(svc).getAppState(app);
  check(mode + ' still committed rev5/B', state.pointerVersion === 5 && state.active === B);
}

// ---- B) only proven pre-effect rejections stay definitive ----
for (const [name, mode, code] of [
  ['conflict', 'no_write_conflict', 'conflict'],
  ['unauth', 'no_write_unauth', 'unauthorized'],
  ['unready', 'no_write_notfound', 'invalid_state'],
  ['badreq', 'no_write_badreq', null],
  ['busy', 'no_write_busy', null],
]) {
  const svc = fakeService({11: mode});
  await assert.rejects(
    capsFor(svc).activateRelease(app, B, {expectedActive: A, expectedPointerVersion: 4}),
    e => e && e.code !== 'uncertain' && (code === null || e.code === code),
    name + ' must stay a definitive failure');
  check('definitive ' + name + ' not mislabelled uncertain', true);
  assert.equal(svc.attempts[11], 1, name + ' must not replay');
  assert.deepEqual(svc.active, {hash: A, revision: 4, live: true}, name + ' must not commit');
}
// Malformed conflict (trailing bytes) is not the canonical [10,0] -> uncertain.
{
  const svc = fakeService({11: 'no_write_conflict_trailing'});
  await assert.rejects(
    capsFor(svc).activateRelease(app, B, {expectedActive: A, expectedPointerVersion: 4}),
    e => e && e.code === 'uncertain',
    'malformed conflict body must be uncertain');
  check('malformed conflict trailing bytes -> uncertain', true);
  assert.equal(svc.attempts[11], 1);
  assert.deepEqual(svc.active, {hash: A, revision: 4, live: true});
}

// ---- C) HTTP failures do not prove the mutation outcome ----
{
  const svc = fakeService({11: 'nohttp403'});
  await assert.rejects(
    capsFor(svc).activateRelease(app, B, {expectedActive: A, expectedPointerVersion: 4}),
    e => e && e.code === 'uncertain', 'HTTP 403 is not proof of a pre-effect rejection');
  check('HTTP 403 without a native response is uncertain', true);
  assert.equal(svc.attempts[11], 1);
}
{
  const svc = fakeService({11: 'commit_http503'});
  await assert.rejects(
    capsFor(svc).activateRelease(app, B, {expectedActive: A, expectedPointerVersion: 4}),
    e => e && e.code === 'uncertain', 'gateway 5xx after commit is unknown');
  check('gateway 503 after commit -> uncertain', true);
  assert.equal(svc.attempts[11], 1, 'gateway 503 must not replay');
  const state = await capsFor(svc).getAppState(app);
  check('gateway 503 case really committed rev5/B', state.pointerVersion === 5 && state.active === B);
}
{
  const svc = fakeService({11: 'commit_lost'});
  await assert.rejects(
    capsFor(svc).activateRelease(app, B, {expectedActive: A, expectedPointerVersion: 4}),
    e => e && e.code === 'uncertain', 'lost reply is unknown');
  check('lost reply after commit -> uncertain', true);
  assert.equal(svc.attempts[11], 1);
}

// ---- D) UI guard retained until an authoritative refresh ----
class Elem {
  constructor(tag) {
    this.tag = tag;
    this.children = [];
    this.listeners = new Map();
    this._text = '';
    this.className = '';
    this.hidden = false;
    this.type = '';
    this.disabled = false;
  }
  set textContent(v) { this._text = String(v); this.children = []; }
  get textContent() { return this._text + this.children.map(c => c.textContent).join(''); }
  append(...nodes) {
    for (const n of nodes) {
      if (n && n.__fragment) this.children.push(...n.children);
      else this.children.push(n);
    }
  }
  replaceChildren(...nodes) { this.children = []; this.append(...nodes); }
  addEventListener(ev, fn) {
    if (!this.listeners.has(ev)) this.listeners.set(ev, []);
    this.listeners.get(ev).push(fn);
  }
  async click() {
    if (this.disabled) return;
    for (const fn of this.listeners.get('click') || []) await fn({type: 'click'});
  }
  walk(out = []) {
    out.push(this);
    for (const c of this.children) if (c instanceof Elem) c.walk(out);
    return out;
  }
}
{
  const host = new Elem('div');
  globalThis.document = {
    createElement: t => new Elem(t),
    createDocumentFragment: () => Object.assign(new Elem('#fragment'), {__fragment: true}),
    createTextNode: t => Object.assign(new Elem('#text'), {_text: String(t)}),
    getElementById: id => id === 'host' ? host : null,
  };
  const previousConfirm = globalThis.confirm;
  globalThis.confirm = () => true;
  try {
    const svc = fakeService({11: 'commit_io7'});
    const caps = capsFor(svc);
    let activateCalls = 0;
    const original = caps.activateRelease.bind(caps);
    caps.activateRelease = async (...args) => { activateCalls += 1; return original(...args); };
    const statuses = [];
    const controller = createAppsController({
      hostId: 'host', capabilities: caps,
      status: msg => statuses.push(String(msg)),
      onInspectManifest: () => {},
    });
    await controller.refresh();
    const button = () => host.walk().find(e => e.tag === 'button' && /^Activate/.test(e.textContent));
    check('initial render offers activation', !!button());
    await button().click();
    assert.equal(activateCalls, 1);
    check('IO7 outcome reported unknown in status',
      statuses.some(s => /unknown/i.test(s) && /reconcil|refresh/i.test(s)));
    assert.equal(button().disabled, true, 'guard must disable activation until refresh');
    check('UI guard retained after committed IO7', true);
    assert.ok(host.textContent.includes('Activation outcome unknown'), 'guard message rendered');
    await button().click();
    assert.equal(activateCalls, 1, 'no replay while guard is held');
    check('no automatic replay while guard retained', true);
    await controller.refresh();
    assert.equal(button().disabled, false, 'explicit refresh clears the guard');
    check('authoritative refresh clears guard', true);
    await button().click();
    assert.equal(activateCalls, 2, 'fresh activation allowed after refresh');
    check('fresh CAS allowed after authoritative refresh', true);
    assert.equal(svc.activations.length, 2, 'exactly two CAS frames total');
    assert.equal(svc.activations[1].expected, 5, 'retry uses freshly read revision 5');
    check('retry uses fresh revision (no stale precondition)', true,
      svc.activations.map(a => a.expected).join('->'));
  } finally {
    globalThis.confirm = previousConfirm;
    delete globalThis.document;
  }
}

console.log('PASS io7 uncertain-mutation contract (' + ok + ' checks)');
