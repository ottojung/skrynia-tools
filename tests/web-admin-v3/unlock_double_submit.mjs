import assert from 'node:assert/strict';

class Elem {
  constructor(tag = 'div') {
    this.tag = tag;
    this.children = [];
    this.listeners = new Map();
    this._text = '';
    this.hidden = false;
    this.disabled = false;
    this.className = '';
    this.value = '';
    this.type = '';
  }
  set textContent(v) { this._text = String(v); this.children = []; }
  get textContent() { return this._text + this.children.map(c => c.textContent).join(''); }
  append(...nodes) {
    for (const n of nodes) {
      if (n && n.__fragment) this.append(...n.children);
      else if (n != null) this.children.push(n);
    }
  }
  replaceChildren(...nodes) { this.children = []; this.append(...nodes); }
  addEventListener(k, fn) {
    if (!this.listeners.has(k)) this.listeners.set(k, []);
    this.listeners.get(k).push(fn);
  }
  querySelector(sel) {
    if (sel === 'button[type="submit"]') {
      return this.walk().find(n => n.tag === 'button' && n.type === 'submit') || null;
    }
    return null;
  }
  walk(out = []) { out.push(this); for (const c of this.children) c.walk(out); return out; }
}

function deferred() {
  let resolve, reject;
  const promise = new Promise((res, rej) => { resolve = res; reject = rej; });
  return {promise, resolve, reject};
}

async function waitFor(pred, label, timeoutMs = 5000) {
  const start = Date.now();
  while (!pred()) {
    if (Date.now() - start > timeoutMs) throw new Error('timeout waiting for ' + label);
    await new Promise(r => setImmediate(r));
  }
}

async function withEnv(label, body) {
  const ids = ['unlock-form', 'vault-secret', 'vault-context', 'workspace', 'unlock-section',
    'capability-status', 'apps', 'status', 'manifest-view', 'manifest-empty', 'lock', 'refresh-apps'];
  const nodes = new Map();
  for (const id of ids) nodes.set(id, new Elem('div'));
  nodes.get('workspace').hidden = true;
  const submitButton = new Elem('button');
  submitButton.type = 'submit';
  nodes.get('unlock-form').append(submitButton);

  const state = {
    label, nodes, submitButton,
    storage: new Map(),
    lockCalls: [],
    confirmCalls: 0,
    refreshStarted: 0,
    gate: null,
    handlers: [],
    lockHandlers: [],
  };

  const prev = {
    document: globalThis.document,
    localStorage: globalThis.localStorage,
    navigator: Object.getOwnPropertyDescriptor(globalThis, 'navigator'),
    confirm: globalThis.confirm,
    caps: globalThis.__skryniaV3AdminCapabilities,
  };
  try {
    globalThis.document = {
      createElement: t => new Elem(t),
      createDocumentFragment: () => { const e = new Elem('#fragment'); e.__fragment = true; return e; },
      createTextNode: t => { const e = new Elem('#text'); e._text = String(t); return e; },
      getElementById: id => nodes.get(id) ?? null,
    };
    globalThis.localStorage = {
      getItem: k => state.storage.get(k) ?? null,
      setItem: (k, v) => state.storage.set(k, String(v)),
    };
    Object.defineProperty(globalThis, 'navigator', {configurable: true, value: {locks: {
      request(name, opts, work) {
        state.lockCalls.push(name);
        return work();
      },
    }}});
    globalThis.confirm = () => { state.confirmCalls += 1; return true; };
    globalThis.__skryniaV3AdminCapabilities = () => ({
      kind: 'native',
      async listApps() {
        state.refreshStarted += 1;
        if (state.gate) return state.gate.promise;
        return [];
      },
      async getAppState(name) { return {name, active: null, pointerVersion: 0, versions: []}; },
      async getReleaseManifest() { return {raw: {}}; },
      async activateRelease() {},
    });

    const src = new URL('../../web-admin-v3/main.js', import.meta.url);
    src.searchParams.set('case', label + '-' + process.hrtime.bigint());
    await import(src.href);
    state.handlers = nodes.get('unlock-form').listeners.get('submit') || [];
    state.lockHandlers = nodes.get('lock').listeners.get('click') || [];
    assert.equal(state.handlers.length, 1, label + ': one submit handler');
    assert.equal(state.lockHandlers.length, 1, label + ': one lock handler');
    await body(state);
  } finally {
    globalThis.document = prev.document;
    globalThis.localStorage = prev.localStorage;
    if (prev.navigator) Object.defineProperty(globalThis, 'navigator', prev.navigator);
    else delete globalThis.navigator;
    globalThis.confirm = prev.confirm;
    globalThis.__skryniaV3AdminCapabilities = prev.caps;
  }
}

// Two concurrent submits: first initializes/unlocks, second must be refused
// before it can start a competing vault/CAS attempt and overwrite status.
await withEnv('double-submit', async s => {
  s.nodes.get('vault-secret').value = 'double-submit-secret';
  s.nodes.get('vault-context').value = 'default';
  const settled = await Promise.allSettled([
    s.handlers[0]({preventDefault() {}}),
    s.handlers[0]({preventDefault() {}}),
  ]);
  assert.deepEqual(settled.map(x => x.status), ['fulfilled', 'fulfilled']);
  assert.equal(s.confirmCalls, 1, 'only one confirm/init');
  assert.equal(s.lockCalls.length, 1, 'only one vault lock acquisition');
  assert.equal(s.storage.size, 1, 'exactly one vault key');
  assert.equal(s.nodes.get('workspace').hidden, false);
  assert.equal(s.nodes.get('unlock-section').hidden, true);
  assert.doesNotMatch(s.nodes.get('status').textContent, /modified elsewhere|Unlock failed/);
  assert.equal(s.submitButton.disabled, false, 'submit re-enabled after flight');
});

// Failure recovery: a wrong secret reports an error and leaves the unlock form
// usable; a subsequent correct secret still unlocks.
await withEnv('failure-recovery', async s => {
  s.nodes.get('vault-secret').value = 'correct-secret';
  s.nodes.get('vault-context').value = 'default';
  await s.handlers[0]({preventDefault() {}});
  assert.equal(s.nodes.get('workspace').hidden, false);
  s.lockHandlers[0]({});
  assert.equal(s.nodes.get('workspace').hidden, true);
  s.nodes.get('vault-secret').value = 'wrong-secret';
  await s.handlers[0]({preventDefault() {}});
  assert.match(s.nodes.get('status').textContent, /Unlock failed/);
  assert.equal(s.nodes.get('workspace').hidden, true, 'failed unlock must not reveal workspace');
  assert.equal(s.submitButton.disabled, false, 'submit re-enabled after failed unlock');
  s.nodes.get('vault-secret').value = 'correct-secret';
  await s.handlers[0]({preventDefault() {}});
  assert.equal(s.nodes.get('workspace').hidden, false, 'retry after failure must unlock');
  assert.doesNotMatch(s.nodes.get('status').textContent, /Unlock failed/);
});

// Lock while the initial refresh is stalled: the guard is released before the
// refresh, so a subsequent unlock succeeds; the stale refresh must not clear
// the newer attempt's guard or overwrite its status when it finally settles.
await withEnv('lock-during-refresh', async s => {
  s.nodes.get('vault-secret').value = 'correct-secret';
  s.nodes.get('vault-context').value = 'default';
  const firstGate = deferred();
  s.gate = firstGate;
  const p1 = s.handlers[0]({preventDefault() {}});
  await waitFor(() => s.refreshStarted >= 1, 'first refresh start');
  assert.equal(s.nodes.get('workspace').hidden, false, 'workspace revealed before refresh');

  // Duplicate submission while workspace is visible is refused immediately.
  await s.handlers[0]({preventDefault() {}});
  assert.equal(s.confirmCalls, 1, 'duplicate submit must not re-initialize');
  assert.equal(s.lockCalls.length, 1, 'duplicate submit must not take another lock');

  // Operator locks while the first refresh is still pending.
  s.lockHandlers[0]({});
  assert.equal(s.nodes.get('workspace').hidden, true);

  // A new unlock must be allowed; the new refresh completes immediately.
  s.nodes.get('vault-secret').value = 'correct-secret';
  s.gate = null;
  const p2 = s.handlers[0]({preventDefault() {}});
  await p2;
  assert.equal(s.nodes.get('workspace').hidden, false, 'next unlock succeeded');
  assert.doesNotMatch(s.nodes.get('status').textContent, /Unlock failed|modified elsewhere/);

  // Let the stale first refresh settle. apps.clear() at lock invalidated its
  // view generation, so it must not overwrite the newer status.
  const before = s.nodes.get('status').textContent;
  firstGate.resolve([]);
  await p1;
  assert.equal(s.nodes.get('status').textContent, before, 'stale refresh must not overwrite status');
  assert.equal(s.submitButton.disabled, false);
  assert.equal(s.confirmCalls, 1);
});

console.log('unlock double-submit regression passed (3 cases)');
