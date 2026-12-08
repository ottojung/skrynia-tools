#!/usr/bin/env node
// Regression contract for uncertain activation outcomes over the real P1 admin
// ABI. A lost ACK, gateway 5xx or malformed 2xx after the single u64 revision
// CAS leaves the outcome unknown; AGENTS.md requires that it be distinguished
// from a definitive conflict/denial and never silently replayed. Deterministic
// injected fetch + DOM only; no live backend and no Rust/WASM build.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';

const sha = b => createHash('sha256').update(Buffer.from(b)).digest();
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
  b[0] = 3; b[1] = 1;
  Buffer.from(s.hash).copy(b, 2);
  b.writeBigUInt64LE(BigInt(s.revision), 34);
  return b;
};
function readBlob(b, at) {
  const len = b.readUInt32LE(at);
  return {data: b.subarray(at + 4, at + 4 + len), next: at + 4 + len};
}
function readId(b, at) {
  const len = b.readUInt16LE(at);
  return {data: b.subarray(at + 2, at + 2 + len), next: at + 2 + len};
}

const {createNativeCapabilities} = await import(
  new URL('../../../web-admin-v3/native_capabilities.js', import.meta.url).href);
const {createAppsController} = await import(
  new URL('../../../web-admin-v3/apps_ui.js', import.meta.url).href);
const {createFakeCapabilities} = await import(
  new URL('../../../web-admin-v3/capabilities.js', import.meta.url).href);

const A = sha('native-A').toString('hex'), B = sha('native-B').toString('hex');
const admin = sha('admin'), iid = sha(admin), app = iid.toString('hex');

// Fake compiled service with an injected ACTIVATE outcome. Counts every CAS
// POST so the "no silent replay" obligation is directly observable.
function fakeService(casMode) {
  const sealed = new Set([A, B]);
  const active = {hash: Buffer.from(A, 'hex'), revision: 4, live: true};
  let casAttempts = 0;
  function handle(bytes) {
    const b = Buffer.from(bytes);
    assert.equal(b[0], 1, 'version byte');
    if (b[1] === 14) {
      const body = Buffer.alloc(34);
      body.writeUInt16LE(1, 0);
      iid.copy(body, 2);
      return envelope(0, body);
    }
    if (b[1] === 12) return envelope(0, activeRecord(active));
    if (b[1] === 13) {
      const body = Buffer.alloc(2 + sealed.size * 32);
      const sorted = [...sealed].map(h => Buffer.from(h, 'hex')).sort((x, y) => x.compare(y));
      body.writeUInt16LE(sorted.length, 0);
      sorted.forEach((h, i) => h.copy(body, 2 + i * 32));
      return envelope(0, body);
    }
    if (b[1] === 11) {
      casAttempts += 1;
      let at = 2;
      const cap = readId(b, at); at = cap.next;
      assert.deepEqual(cap.data, admin, 'admin capability');
      at += 8; // expected revision (u64 LE)
      const target = b.subarray(at, at + 32);
      active.hash = Buffer.from(target);
      active.revision = 5;
      if (casMode === 'conflict') return envelope(1, Buffer.from([10, 0]));
      if (casMode === 'unready') return envelope(1, Buffer.from([8]));
      if (casMode === 'malformed') return Buffer.from([1, 0, 9, 9, 9, 9]);
      if (casMode === 'server_error') return {httpStatus: 503, body: envelope(1)};
      if (casMode === 'gateway_denied') return {httpStatus: 403, body: envelope(1)};
      if (casMode === 'lost_ack') return {networkError: true};
      return envelope(0, activeRecord(active));
    }
    throw Error('unexpected opcode ' + b[1]);
  }
  const fetchImpl = async (_url, init) => {
    const frame = Buffer.from(init.body);
    assert.deepEqual(frame.subarray(0, 32), Buffer.alloc(32, 0x61));
    const out = handle(frame.subarray(32));
    if (out && out.networkError) {
      const e = Error('socket hang up');
      e.code = 'ECONNRESET';
      throw e;
    }
    if (out && out.httpStatus) {
      return {status: out.httpStatus, arrayBuffer: async () => out.body};
    }
    return {status: 200, arrayBuffer: async () =>
      out.buffer.slice(out.byteOffset, out.byteOffset + out.byteLength)};
  };
  return {fetchImpl, get casAttempts() { return casAttempts; }};
}

function capabilitiesFor(svc) {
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

// ---------- A) adapter: distinguish unknown from definitive outcomes ----------
for (const mode of ['lost_ack', 'server_error', 'malformed']) {
  const svc = fakeService(mode);
  await assert.rejects(
    capabilitiesFor(svc).activateRelease(app, B, {expectedActive: A, expectedPointerVersion: 4}),
    e => e && e.code === 'uncertain',
    mode + ' must surface an uncertain outcome');
  check(mode + ' -> code=uncertain', true);
  assert.equal(svc.casAttempts, 1, mode + ' must not replay the CAS');
  check(mode + ' spends exactly one CAS (no replay)', true);
}

{
  const svc = fakeService('conflict');
  await assert.rejects(
    capabilitiesFor(svc).activateRelease(app, B, {expectedActive: A, expectedPointerVersion: 4}),
    e => e && e.code === 'conflict',
    'definitive service CAS rejection must stay a conflict, not become uncertain');
  check('definitive conflict is not mislabelled uncertain', true);
}
{
  const svc = fakeService('unready');
  await assert.rejects(
    capabilitiesFor(svc).activateRelease(app, B, {expectedActive: A, expectedPointerVersion: 4}),
    e => e && e.code === 'invalid_state',
    'definitive unready rejection must stay invalid_state');
  check('definitive unready rejection is not mislabelled uncertain', true);
}
{
  const svc = fakeService('gateway_denied');
  await assert.rejects(
    capabilitiesFor(svc).activateRelease(app, B, {expectedActive: A, expectedPointerVersion: 4}),
    e => e && e.code === 'uncertain',
    'HTTP denial is not proof of a pre-effect program rejection');
  check('HTTP denial without a native response is uncertain', true);
}

// ---------- B) controller: block replay until explicit reconciliation ----------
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
    if (this.disabled) return; // mirror the real DOM: disabled buttons do not fire
    for (const fn of this.listeners.get('click') || []) await fn({type: 'click'});
  }
  walk(out = []) {
    out.push(this);
    for (const c of this.children) if (c instanceof Elem) c.walk(out);
    return out;
  }
}

const host = new Elem('div');
const hosts = new Map([['host', host]]);
globalThis.document = {
  createElement: t => new Elem(t),
  createDocumentFragment: () => {
    const e = new Elem('#fragment');
    e.__fragment = true;
    return e;
  },
  createTextNode: t => {
    const e = new Elem('#text');
    e._text = String(t);
    return e;
  },
  getElementById: id => hosts.get(id) ?? null,
};
const previousConfirm = globalThis.confirm;
globalThis.confirm = () => true;
const statuses = [];

try {
  const svc = fakeService('lost_ack');
  const caps = capabilitiesFor(svc);
  let activateCalls = 0;
  const originalActivate = caps.activateRelease.bind(caps);
  caps.activateRelease = async (...args) => { activateCalls += 1; return originalActivate(...args); };

  const controller = createAppsController({
    hostId: 'host',
    capabilities: caps,
    status: msg => statuses.push(String(msg)),
    onInspectManifest: () => {},
  });
  await controller.refresh();
  const activateButton = () => host.walk().find(e => e.tag === 'button' && /^Activate/.test(e.textContent));
  check('initial render offers activation', !!activateButton());

  await activateButton().click();
  assert.equal(activateCalls, 1);
  assert.ok(statuses.some(s => /unknown/i.test(s) && /reconcil|refresh/i.test(s)),
    'status must explain the unknown outcome and reconciliation step');
  check('unknown outcome is surfaced in status', true);
  assert.equal(activateButton().disabled, true, 'activation must be blocked until reconciled');
  check('activation button disabled after uncertain outcome', true);

  await activateButton().click();
  assert.equal(activateCalls, 1, 'controller must not replay an uncertain activation');
  check('controller does not replay while outcome is unknown', true);

  await controller.refresh();  // explicit authoritative state refresh
  assert.equal(activateButton().disabled, false, 'explicit refresh must re-enable activation');
  check('explicit refresh clears the reconciliation guard', true);
  await activateButton().click();
  assert.equal(activateCalls, 2);
  check('a fresh activation is allowed after reconciliation', true);
} finally {
  globalThis.confirm = previousConfirm;
  delete globalThis.document;
}

// ---------- C) concurrent activation callbacks (deferred fake schedule) ----------
// The sequential case above cannot produce two in-flight activations or an
// explicit refresh that spans an unknown outcome. These scenarios use deferred
// capability calls to force those interleavings deterministically.
const tick = () => new Promise((r) => setTimeout(r, 0));
function pending() {
  let resolve, reject;
  const promise = new Promise((res, rej) => { resolve = res; reject = rej; });
  return {promise, resolve, reject};
}
const stateOf = (name) => ({
  name, active: 'v1', pointerVersion: 4,
  versions: [{id: 'v1', usable: true, ready: true}, {id: 'v2', usable: true, ready: true}],
});
function controllerCaps() {
  const stateWaits = [], activationWaits = new Map(), calls = [];
  return {
    async listApps() { return ['A', 'B']; },
    getAppState(name) {
      const d = pending();
      stateWaits.push({name, d});
      return d.promise;
    },
    async getReleaseManifest() { return {raw: {origin: 'test'}}; },
    activateRelease(app) {
      calls.push(app);
      const d = pending();
      activationWaits.set(app, d);
      return d.promise;
    },
    __stateWaits: stateWaits, __activationWaits: activationWaits, __calls: calls,
  };
}
const fireClick = (button) =>
  Promise.all((button.listeners.get('click') || []).map((fn) => fn({type: 'click'})));
async function resolveState(caps, name) {
  await tick();
  const i = caps.__stateWaits.findIndex((w) => w.name === name);
  assert.ok(i >= 0, 'expected a pending state load for ' + name);
  caps.__stateWaits.splice(i, 1)[0].d.resolve(stateOf(name));
  await tick();
}
async function settleRender(caps) {
  await resolveState(caps, 'A');
  await resolveState(caps, 'B');
}
const newController = (caps, statusLog) => createAppsController({
  hostId: 'host', capabilities: caps, status: (m) => statusLog.push(String(m)),
  onInspectManifest: () => {},
});
const activationButtons = (root) => root.walk()
  .filter((e) => e.tag === 'button' && /^Activate/.test(e.textContent));
const refreshButton = (root) => root.walk()
  .find((e) => e.tag === 'button' && e.textContent === 'Refresh state');

// Install a fresh DOM for the concurrent section (the sequential one removed it).
{
  const host = new Elem('div');
  globalThis.document = {
    createElement: (tag) => new Elem(tag),
    createDocumentFragment: () => {
      const e = new Elem('#fragment');
      e.__fragment = true;
      return e;
    },
    createTextNode: (text) => {
      const e = new Elem('#text');
      e._text = String(text);
      return e;
    },
    getElementById: (id) => (id === 'host' ? host : null),
  };
  const previousConfirm = globalThis.confirm;
  globalThis.confirm = () => true;
  try {
    // C1: another app's success redraw must not clear A's unknown guard, and
    // must leave B's own activation button enabled.
    {
      const caps = controllerCaps(), log = [], controller = newController(caps, log);
      const first = controller.refresh();
      await settleRender(caps);
      await first;
      const [a, b] = activationButtons(host);
      const aClick = fireClick(a), bClick = fireClick(b);
      await tick();
      caps.__activationWaits.get('A').reject({code: 'uncertain', message: 'lost ack'});
      await tick();
      caps.__activationWaits.get('B').resolve({ok: true});
      await settleRender(caps);
      await settleRender(caps);
      await Promise.all([aClick, bClick]);
      const buttons = activationButtons(host);
      assert.equal(buttons.length, 2, 'both activation buttons must be rendered');
      assert.equal(buttons[0].disabled, true, 'A must stay gated after unknown');
      assert.equal(buttons[1].disabled, false,
        'B must be enabled after its completed successful activation');
      check('other app success preserves unknown guard and enables its own button', true);
    }

    // C2: a queued callback from an older render must not submit another CAS.
    {
      const caps = controllerCaps(), log = [], controller = newController(caps, log);
      const first = controller.refresh();
      await settleRender(caps);
      await first;
      const stale = activationButtons(host)[0];
      const click = fireClick(stale);
      await tick();
      caps.__activationWaits.get('A').reject({code: 'uncertain', message: 'lost ack'});
      await settleRender(caps);
      await click;
      stale.disabled = false;
      await fireClick(stale);
      assert.equal(caps.__calls.length, 1, 'stale callback must not spend another CAS');
      check('stale callback refused while outcome unknown', true);
    }

    // C3: explicit refresh started BEFORE the unknown outcome must not clear
    // the newer guard when its state load completes.
    {
      const caps = controllerCaps(), log = [], controller = newController(caps, log);
      const first = controller.refresh();
      await settleRender(caps);
      await first;
      const stale = activationButtons(host)[0];
      const refresh = controller.refresh();
      await tick();
      const click = fireClick(stale);
      await tick();
      caps.__activationWaits.get('A').reject({code: 'uncertain', message: 'lost ack'});
      await resolveState(caps, 'A'); // refresh's first state
      await resolveState(caps, 'A'); // A's redraw state
      await resolveState(caps, 'B'); // refresh's second state
      await refresh;
      await resolveState(caps, 'B'); // A's redraw state
      await click;
      assert.equal(activationButtons(host)[0].disabled, true,
        'early explicit refresh must not clear a newer unknown guard');
      check('early refresh preserves newer unknown guard', true);
    }

    // C4: two refreshes that both captured an old guard must not let the
    // second, stale one delete a newer guard (generation-token check).
    {
      const caps = controllerCaps(), log = [], controller = newController(caps, log);
      const first = controller.refresh();
      await settleRender(caps);
      await first;
      let click = fireClick(activationButtons(host)[0]);
      await tick();
      caps.__activationWaits.get('A').reject({code: 'uncertain', message: 'lost ack'});
      await settleRender(caps);
      await click;
      const staleActivation = activationButtons(host)[0];
      const laterButton = refreshButton(host);
      assert.ok(laterButton, 'refresh button must be present while unknown');
      const earlier = controller.refresh();
      const later = fireClick(laterButton);
      await resolveState(caps, 'A'); // earlier refresh
      await resolveState(caps, 'A'); // later refresh
      await resolveState(caps, 'B'); // earlier refresh completes
      await earlier;
      // The earlier refresh reconciled the old guard; a new CAS becomes unknown.
      click = fireClick(staleActivation);
      await tick();
      caps.__activationWaits.get('A').reject({code: 'uncertain', message: 'lost ack again'});
      await resolveState(caps, 'B'); // later, stale refresh completes
      await later;
      await resolveState(caps, 'A');
      await resolveState(caps, 'B');
      await click;
      assert.equal(activationButtons(host)[0].disabled, true,
        'stale refresh must not delete the newer guard generation');
      check('stale refresh preserves newer guard generation', true);
    }

    // C5: same-app activations must not overlap before either completes.
    {
      const caps = controllerCaps(), log = [], controller = newController(caps, log);
      const first = controller.refresh();
      await settleRender(caps);
      await first;
      const a = activationButtons(host)[0];
      const click = fireClick(a);
      await tick();
      await fireClick(a); // queued second click, bypassing DOM disabled
      assert.equal(caps.__calls.length, 1, 'second CAS must not be started');
      check('same-app overlapping activation refused', true);
      caps.__activationWaits.get('A').reject({code: 'uncertain', message: 'lost ack'});
      await settleRender(caps);
      await click;
      assert.equal(caps.__calls.length, 1, 'no automatic replay after unknown');
      check('no auto replay after unknown', true);
    }
  } finally {
    globalThis.confirm = previousConfirm;
    delete globalThis.document;
  }
}

// One app's panel refresh must not clear another app's unknown guard.
{
  const scopedHost = new Elem('div');
  globalThis.document = {
    createElement: (tag) => new Elem(tag),
    createDocumentFragment: () => { const e = new Elem('#fragment'); e.__fragment = true; return e; },
    createTextNode: (t) => { const e = new Elem('#text'); e._text = String(t); return e; },
    getElementById: (id) => (id === 'host' ? scopedHost : null),
  };
  globalThis.confirm = () => true;
  const tick = () => new Promise((r) => setTimeout(r, 0));
  const deferred = () => { let resolve, reject;
    const promise = new Promise((a, b) => { resolve = a; reject = b; });
    return {promise, resolve, reject}; };
  const waits = [], activations = new Map();
  const caps = {
    async listApps() { return ['A', 'B']; },
    getAppState(name) { const d = deferred(); waits.push({name, d}); return d.promise; },
    async getReleaseManifest() { return {raw: {origin: 'test'}}; },
    activateRelease(app) { const d = deferred(); activations.set(app, d); return d.promise; },
  };
  const settle = async () => {
    for (let pass = 0; pass < 8; pass++) {
      await tick();
      const batch = waits.splice(0);
      if (!batch.length) break;
      for (const w of batch) w.d.resolve({name: w.name, active: 'v1', pointerVersion: 4,
        versions: [{id: 'v1', usable: true, ready: true},
          {id: 'v2', usable: true, ready: true}]});
    }
    await tick();
  };
  const panel = (app) => scopedHost.walk().find((e) => e.tag === 'section'
    && e.textContent.startsWith(app + ' —'));
  try {
    const controller = createAppsController({hostId: 'host', capabilities: caps,
      status: () => {}, onInspectManifest: () => {}});
    const first = controller.refresh(); await settle(); await first;
    for (const app of ['A', 'B']) {
      Array.from(panel(app).walk()).filter((e) => e.tag === 'button'
        && /^Activate/.test(e.textContent)).forEach((b) => b.click());
    }
    await tick();
    for (const app of ['A', 'B']) activations.get(app).reject({code: 'uncertain'});
    await settle();
    const aRefresh = panel('A').walk().find((e) => e.tag === 'button'
      && e.textContent === 'Refresh state');
    const refreshClick = aRefresh.click(); await settle(); await refreshClick;
    const bStillGuarded = Array.from(panel('B').walk())
      .filter((e) => e.tag === 'button' && /^Activate/.test(e.textContent))
      .every((b) => b.disabled)
      && !!panel('B').walk().find((e) => e.tag === 'button'
        && e.textContent === 'Refresh state');
    assert.equal(bStillGuarded, true, 'refreshing A must not clear B unknown guard');
    check('panel refresh is scoped to its own app', true);
  } finally {
    delete globalThis.document;
  }
}

// clear() is the vault-lock session boundary: it must reset controller state,
// not just the DOM, so a post-unlock refresh is not dropped and a late
// pre-clear render cannot repopulate the host.
{
  const tick = () => new Promise((r) => setTimeout(r, 0));
  const deferred = () => {
    let resolve, reject;
    const promise = new Promise((a, b) => { resolve = a; reject = b; });
    return {promise, resolve, reject};
  };
  const lockHost = new Elem('div');
  const lockHosts = new Map([['host', lockHost],
    ['manifest-view', new Elem('pre')], ['manifest-empty', new Elem('p')]]);
  globalThis.document = {
    createElement: (t) => new Elem(t),
    createDocumentFragment: () => {
      const e = new Elem('#fragment'); e.__fragment = true; return e;
    },
    createTextNode: (t) => {
      const e = new Elem('#text'); e._text = String(t); return e;
    },
    getElementById: (id) => lockHosts.get(id) ?? null,
  };
  const loads = [];
  const caps = {
    async listApps() { return ['A']; },
    getAppState() {
      const d = deferred(); loads.push(d); return d.promise;
    },
    async getReleaseManifest() { return {raw: {}}; },
    async activateRelease() {},
  };
  const panels = () => lockHost.walk().filter((e) => e.tag === 'section').length;
  const state = {name: 'A', active: 'v1', pointerVersion: 4,
    versions: [{id: 'v1', usable: true, ready: true}]};
  try {
    const controller = createAppsController({hostId: 'host', capabilities: caps,
      status: () => {}, onInspectManifest: () => {}});
    const stale = controller.refresh();
    await tick();
    assert.equal(loads.length, 1, 'initial load started');
    controller.clear();
    assert.equal(panels(), 0, 'host cleared on lock');
    const fresh = controller.refresh();
    assert.ok(fresh, 'post-unlock refresh must not be skipped by a stale busy flag');
    loads[0].resolve(state);
    await stale;
    await tick();
    assert.equal(panels(), 0, 'late pre-clear render must not repopulate host');
    await tick();
    assert.equal(loads.length, 2, 'fresh render started its own load');
    loads[1].resolve(state);
    await fresh;
    assert.equal(panels(), 1, 'fresh render shows current state');
    check('clear() resets controller across a lock/unlock boundary', true);
  } finally {
    delete globalThis.document;
  }
}

// A manifest inspection that resolves after a vault lock must not re-show the
// manifest view or overwrite the locked status with stale session data.
{
  const tick = () => new Promise((r) => setTimeout(r, 0));
  const viewHost = new Elem('div');
  const manifestView = new Elem('pre'), manifestEmpty = new Elem('p');
  const hosts = new Map([['host', viewHost], ['manifest-view', manifestView],
    ['manifest-empty', manifestEmpty]]);
  globalThis.document = {
    createElement: (t) => new Elem(t),
    createDocumentFragment: () => {
      const e = new Elem('#fragment'); e.__fragment = true; return e;
    },
    createTextNode: (t) => {
      const e = new Elem('#text'); e._text = String(t); return e;
    },
    getElementById: (id) => hosts.get(id) ?? null,
  };
  const appName = 'inspect-app';
  const releaseId = sha('inspect-release').toString('hex');
  const releaseManifest = {schema: 'skrynia-native-static-v1', app: appName,
    release: releaseId, commit: '', repo: '', files: []};
  const base = createFakeCapabilities({apps: {[appName]: {
    active: null, pointerVersion: 0,
    releases: [{id: releaseId, ready: true, manifest: releaseManifest}],
  }}});
  let pendingInspection = null;
  const caps = {...base, getReleaseManifest() {
    let resolve, reject;
    const promise = new Promise((a, b) => { resolve = a; reject = b; });
    pendingInspection = {resolve, reject};
    return promise;
  }};
  let callbacks = 0;
  const statuses = [];
  try {
    const controller = createAppsController({hostId: 'host', capabilities: caps,
      status: (m) => statuses.push(String(m)),
      onInspectManifest: () => { callbacks += 1; manifestView.hidden = false; },
    });
    await controller.refresh();
    const inspectButton = viewHost.walk().find((e) => e.tag === 'button'
      && e.textContent === 'Inspect manifest');
    assert.ok(inspectButton && !inspectButton.disabled, 'inspect available');
    const click = inspectButton.click();
    await tick();
    assert.ok(pendingInspection, 'inspection in flight');
    controller.clear();
    assert.equal(manifestView.hidden, true, 'manifest hidden on lock');
    pendingInspection.resolve({raw: releaseManifest});
    await click;
    await tick();
    assert.equal(callbacks, 0, 'late inspection must not deliver after clear');
    assert.equal(manifestView.hidden, true, 'late inspection must not re-show manifest');
    check('late manifest inspection is discarded across a lock', true);
  } finally {
    delete globalThis.document;
  }
}

// Concurrent per-app "Refresh state" renders must not let a stale response
// overwrite newer authoritative state. A double-click can start two renders;
// only the latest render may write the host.
{
  const tick = () => new Promise((r) => setTimeout(r, 0));
  const host = new Elem('div');
  const hosts = new Map([['host', host], ['manifest-view', new Elem('pre')],
    ['manifest-empty', new Elem('p')]]);
  globalThis.document = {
    createElement: (t) => new Elem(t),
    createDocumentFragment: () => {
      const e = new Elem('#fragment'); e.__fragment = true; return e;
    },
    createTextNode: (t) => {
      const e = new Elem('#text'); e._text = String(t); return e;
    },
    getElementById: (id) => hosts.get(id) ?? null,
  };
  globalThis.confirm = () => true;
  const A = sha('race-A').toString('hex');
  const B = sha('race-B').toString('hex');
  const C = sha('race-C').toString('hex');
  const mkState = (active) => ({name: 'race', active, pointerVersion: 4,
    versions: [
      {id: A, usable: true, ready: true},
      {id: B, usable: true, ready: true},
      {id: C, usable: true, ready: true},
    ]});
  const loadDeferreds = [];
  const caps = {
    async listApps() { return ['race']; },
    async getAppState() {
      const d = {};
      d.promise = new Promise((res, rej) => { d.resolve = res; d.reject = rej; });
      loadDeferreds.push(d);
      return d.promise;
    },
    async getReleaseManifest() { return {}; },
    async activateRelease() { const e = new Error('lost'); e.code = 'uncertain'; throw e; },
  };
  const statuses = [];
  try {
    const controller = createAppsController({hostId: 'host', capabilities: caps,
      status: (m) => statuses.push(String(m)), onInspectManifest: () => {}});
    const p1 = controller.refresh();
    await tick(); await tick();
    loadDeferreds.shift().resolve(mkState(A));
    await tick(); await tick(); await p1;

    const activateBtn = host.walk().find((e) => e.tag === 'button'
      && /^Activate this version/.test(e.textContent));
    assert.ok(activateBtn, 'activate button present');
    const cp = Promise.all((activateBtn.listeners.get('click') || []).map((fn) => fn()));
    await tick(); await tick();
    loadDeferreds.shift().resolve(mkState(A)); // render after uncertain
    await tick(); await tick(); await cp;

    const refreshBtn = host.walk().find((e) => e.tag === 'button'
      && e.textContent === 'Refresh state');
    assert.ok(refreshBtn, 'Refresh state button present');
    // Two concurrent clicks before either render settles.
    const c1 = Promise.all((refreshBtn.listeners.get('click') || []).map((fn) => fn()));
    const c2 = Promise.all((refreshBtn.listeners.get('click') || []).map((fn) => fn()));
    await tick(); await tick();
    assert.equal(loadDeferreds.length, 2, 'two concurrent refresh renders started');
    const d1 = loadDeferreds.shift(); // first render
    const d2 = loadDeferreds.shift(); // second (latest) render
    d2.resolve(mkState(B)); // newer authoritative state arrives first
    await tick(); await tick();
    d1.resolve(mkState(A)); // stale response arrives later
    await tick(); await tick();
    await c1; await c2;
    const guard = host.walk().find((e) => e.tag === 'button'
      && e.textContent === 'Refresh state');
    check('stale concurrent refresh does not overwrite newer authoritative state',
      !host.textContent.includes('Active pointer: ' + A)
      && host.textContent.includes('Active pointer: ' + B)
      && !guard);
  } finally {
    delete globalThis.document;
    delete globalThis.confirm;
  }
}

// An activation result that resolves after a vault lock must not write status,
// guards or DOM into the new session. Both a definitive success and a conflict
// are covered; the parent writes stale status and redraws in both cases.
{
  const tick = () => new Promise((r) => setTimeout(r, 0));
  const deferred = () => {
    let resolve, reject;
    const promise = new Promise((a, b) => { resolve = a; reject = b; });
    return {promise, resolve, reject};
  };
  const state = {name: 'A', active: 'v1', pointerVersion: 4,
    versions: [{id: 'v1', usable: true, ready: true}, {id: 'v2', usable: true, ready: true}]};
  const previousConfirm = globalThis.confirm;
  globalThis.confirm = () => true;

  async function runActivationAfterClear(outcome) {
    const caseHost = new Elem('div');
    const caseHosts = new Map([['host', caseHost], ['manifest-view', new Elem('pre')],
      ['manifest-empty', new Elem('p')]]);
    globalThis.document = {
      createElement: (t) => new Elem(t),
      createDocumentFragment: () => { const e = new Elem('#fragment'); e.__fragment = true; return e; },
      createTextNode: (t) => { const e = new Elem('#text'); e._text = String(t); return e; },
      getElementById: (id) => caseHosts.get(id) ?? null,
    };
    const loads = [], activations = [], statuses = [];
    const caps = {
      async listApps() { return ['A']; },
      getAppState() { const d = deferred(); loads.push(d); return d.promise; },
      async getReleaseManifest() { return {raw: {}}; },
      activateRelease() { const d = deferred(); activations.push(d); return d.promise; },
    };
    const settleLoads = async (max) => {
      for (let i = 0; i < max; i++) {
        await tick();
        const d = loads.find((x) => !x.done);
        if (!d) continue;
        d.done = true;
        d.resolve({...state});
      }
      await tick();
    };
    const controller = createAppsController({hostId: 'host', capabilities: caps,
      status: (m) => statuses.push(String(m)), onInspectManifest: () => {}});
    const initial = controller.refresh();
    await settleLoads(1);
    await initial;
    const button = caseHost.walk().find((e) => e.tag === 'button' && /^Activate/.test(e.textContent));
    assert.ok(button, 'activation available before lock');
    const click = button.click();
    await tick();
    assert.equal(activations.length, 1, 'activation in flight before lock');
    controller.clear();
    statuses.push('VAULT_LOCKED');
    const locked = statuses.lastIndexOf('VAULT_LOCKED');
    if (outcome === 'success') activations[0].resolve({ok: true});
    else activations[0].reject(Object.assign(new Error('pointer changed'), {code: 'conflict'}));
    // On the parent, each post-await branch starts a redraw and thus a new
    // state load; resolving it lets the stale status/render complete.
    await settleLoads(6);
    await click;
    await tick();
    return {statusesAfterLock: statuses.slice(locked + 1),
      panels: caseHost.walk().filter((e) => e.tag === 'section').length};
  }

  try {
    const success = await runActivationAfterClear('success');
    assert.deepEqual(success.statusesAfterLock, [],
      'late activation success must not write status after clear: ' +
        JSON.stringify(success.statusesAfterLock));
    assert.equal(success.panels, 0, 'late activation success must not repopulate host after clear');
    check('late activation success discarded across a lock', true);

    const conflict = await runActivationAfterClear('conflict');
    assert.deepEqual(conflict.statusesAfterLock, [],
      'late activation conflict must not write status after clear: ' +
        JSON.stringify(conflict.statusesAfterLock));
    assert.equal(conflict.panels, 0, 'late activation conflict must not repopulate host after clear');
    check('late activation conflict discarded across a lock', true);
  } finally {
    globalThis.confirm = previousConfirm;
    delete globalThis.document;
  }
}

// In-flight ownership is per-operation. When a first activation succeeds and
// awaits its redraw, a second activation for the same app may start, but the
// first operation's late finally must not release the second one's ownership.
// A callback retained from a pre-clear DOM must not submit into the new session.
{
  const tick = () => new Promise((r) => setTimeout(r, 0));
  const deferred = () => {
    let resolve, reject;
    const promise = new Promise((a, b) => { resolve = a; reject = b; });
    return {promise, resolve, reject};
  };
  const state = {name: 'A', active: 'v1', pointerVersion: 4,
    versions: [{id: 'v1', usable: true, ready: true}, {id: 'v2', usable: true, ready: true}]};
  const previousConfirm = globalThis.confirm;
  globalThis.confirm = () => true;

  function makeController() {
    const caseHost = new Elem('div');
    const caseHosts = new Map([['host', caseHost], ['manifest-view', new Elem('pre')],
      ['manifest-empty', new Elem('p')]]);
    globalThis.document = {
      createElement: (t) => new Elem(t),
      createDocumentFragment: () => {
        const e = new Elem('#fragment'); e.__fragment = true; return e;
      },
      createTextNode: (t) => { const e = new Elem('#text'); e._text = String(t); return e; },
      getElementById: (id) => caseHosts.get(id) ?? null,
    };
    const loads = [], activations = [], calls = [], statuses = [];
    const caps = {
      async listApps() { return ['A']; },
      getAppState() { const d = deferred(); loads.push(d); return d.promise; },
      async getReleaseManifest() { return {raw: {}}; },
      activateRelease(app) {
        calls.push(app); const d = deferred(); activations.push(d); return d.promise;
      },
    };
    const controller = createAppsController({hostId: 'host', capabilities: caps,
      status: (m) => statuses.push(String(m)), onInspectManifest: () => {}});
    const button = () => caseHost.walk()
      .find((e) => e.tag === 'button' && /^Activate/.test(e.textContent));
    return {controller, caps, button, loads, activations, calls, statuses};
  }
  async function settle(c) {
    for (const d of c.activations) if (!d.done) { d.done = true; d.resolve({ok: true}); }
    for (let i = 0; i < 8; i++) {
      await tick();
      const d = c.loads.shift();
      if (d) d.resolve({...state});
    }
  }

  async function ownershipCase() {
    const c = makeController();
    const initial = c.controller.refresh();
    await tick(); c.loads.shift().resolve({...state}); await tick(); await initial;
    const btn = c.button();
    assert.ok(btn, 'activation available');
    const first = btn.click();
    await tick();
    assert.equal(c.calls.length, 1, 'first CAS started');
    c.activations[0].resolve({ok: true});   // first releases ownership, awaits redraw
    await tick();
    assert.equal(c.loads.length, 1, 'post-success render in flight');
    const second = btn.click();             // second starts while first awaits
    await tick();
    const afterSecond = c.calls.length;
    c.loads.shift().resolve({...state});    // first redraw finishes; its finally runs
    await tick(); await first;
    const third = btn.click();              // must be refused: second still owns
    await tick();
    const afterThird = c.calls.length;
    await settle(c);
    await Promise.allSettled([second, third]);
    return {afterSecond, afterThird};
  }

  async function preClearCase() {
    const c = makeController();
    const initial = c.controller.refresh();
    await tick(); c.loads.shift().resolve({...state}); await tick(); await initial;
    const btn = c.button();
    assert.ok(btn, 'activation available before clear');
    c.controller.clear();                   // vault lock: session boundary
    const click = btn.click();              // retained pre-clear callback
    await tick();
    const callsAfter = c.calls.length;
    await settle(c);
    await Promise.allSettled([click]);
    return {callsAfter};
  }

  try {
    const own = await ownershipCase();
    assert.equal(own.afterSecond, 2, 'a fresh activation may start once the first CAS completed');
    check('completed activation permits a fresh same-app activation', true);
    assert.equal(own.afterThird, 2, 'an older finally must not release a newer in-flight CAS');
    check('older finally preserves newer in-flight ownership', true);
    const stale = await preClearCase();
    assert.equal(stale.callsAfter, 0, 'pre-clear detached callback must not submit a CAS');
    check('pre-clear DOM callback cannot submit into the new session', true);
  } finally {
    globalThis.confirm = previousConfirm;
    delete globalThis.document;
  }
}

console.log(`PASS uncertain activation reconciliation contract (${ok} checks)`);
