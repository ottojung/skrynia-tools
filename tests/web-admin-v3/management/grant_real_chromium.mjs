#!/usr/bin/env node
// Real Chromium proof of the installed grant admin bundle against an ordinary
// shared grant guest. No simulator, no special admin WASM. Boots disposable
// kernel + dumb P0 + compiled grant guest + FFI publication provider. Installs
// the bundle through ordinary grants, serves only the provider's public output,
// and reverse-proxies
// /_skrynia/ to the kernel, then drives the real UI to mint a scoped child
// credential, install and A-B-A activate versioned releases and install the
// stable bootstrap.
//
// Run with a durable compiled stack, for example:
//   SKRYNIA_KERNEL_BIN=<kernel-release> SKRYNIA_P0_WASM=<program0.wasm> \
//   SKRYNIA_GRANT_GUEST_WASM=<skrynia_grant_guest.wasm> \
//   SKRYNIA_GRANT_BOOTSTRAP=<grant-bootstrap> SKRYNIA_GRANT_CLI=<grant-cli> \
//   SKRYNIA_PUBLISH_PROVIDER_BIN=<publish-provider> CHROME_BIN=chromium \
//   node tests/web-admin-v3/management/grant_real_chromium.mjs

import assert from 'node:assert/strict';
import {spawn, execFile} from 'node:child_process';
import {promisify} from 'node:util';
import {createHash, randomBytes} from 'node:crypto';
import {mkdtemp, mkdir, readFile, rm, writeFile} from 'node:fs/promises';
import {createServer} from 'node:net';
import http from 'node:http';
import net from 'node:net';
import {tmpdir} from 'node:os';
import {dirname, extname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {setTimeout as delay} from 'node:timers/promises';

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(HERE, '../../..');
const WEB = join(ROOT, 'web-admin-v3');
const CHROME = process.env.CHROME_BIN || 'chromium';
const runFile = promisify(execFile);
const sha256 = b => createHash('sha256').update(Buffer.from(b)).digest('hex');

function need(name) {
  const v = process.env[name];
  if (!v) return null;
  return v;
}

const ASSETS = ['grant.html', 'styles.css', 'binary_transport.js', 'grant.js', 'grant_install.js', 'grant_admin.js',
  'release.js', 'release_ui.js', 'app_bootstrap.html', 'app_bootstrap.js'];
const MIME = {'.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8'};

async function freePort() {
  return await new Promise((ok, no) => {
    const s = createServer();
    s.on('error', no);
    s.listen(0, '127.0.0.1', () => { const p = s.address().port; s.close(e => e ? no(e) : ok(p)); });
  });
}
async function waitTcp(port, proc, logPath) {
  for (let i = 0; i < 300; i += 1) {
    if (proc.exitCode !== null) throw Error('process exited ' + proc.exitCode + ' tail=' + (await readFile(logPath, 'utf8').catch(() => '')).slice(-800));
    const up = await new Promise(res => { const s = net.createConnection({host: '127.0.0.1', port}, () => { s.destroy(); res(true); }); s.on('error', () => res(false)); s.setTimeout(200, () => { s.destroy(); res(false); }); });
    if (up) return;
    await delay(100);
  }
  throw Error('timeout waiting for tcp ' + port);
}
async function stopProc(proc) {
  if (!proc || proc.exitCode !== null) return;
  proc.kill('SIGTERM');
  for (let i = 0; i < 50; i += 1) { if (proc.exitCode !== null) return; await delay(100); }
  try { proc.kill('SIGKILL'); } catch {}
}

function frame(programId, header, body = Buffer.alloc(0)) {
  const raw = Buffer.from(JSON.stringify(header), 'utf8');
  const prefix = Buffer.alloc(4);
  prefix.writeUInt32LE(raw.length, 0);
  return Buffer.concat([programId, prefix, raw, body]);
}
function decode(buf) {
  const b = Buffer.from(buf);
  const n = b.readUInt32LE(0);
  const h = JSON.parse(b.subarray(4, 4 + n).toString('utf8'));
  return {header: h, body: b.subarray(4 + n)};
}

async function postProgram(origin, programId, header, body = Buffer.alloc(0)) {
  const bytes = frame(programId, header, body);
  return await new Promise((ok, no) => {
    const req = http.request(origin + '/_skrynia/', {method: 'POST', headers: {'Content-Type': 'application/octet-stream', 'Content-Length': bytes.length}}, res => {
      const chunks = []; res.on('data', c => chunks.push(c)); res.on('end', () => ok({http: res.statusCode, raw: Buffer.concat(chunks)}));
    });
    req.on('error', no); req.end(bytes);
  });
}
async function call(origin, programId, header, body) {
  const r = await postProgram(origin, programId, header, body);
  assert.equal(r.http, 200);
  const d = decode(r.raw);
  if (d.header.ok !== true) throw Error('denied: ' + d.header.error);
  return d;
}

async function cdpTarget(port) {
  for (let i = 0; i < 200; i += 1) {
    try {
      const r = await fetch('http://127.0.0.1:' + port + '/json/list');
      const page = (await r.json()).find(p => p.type === 'page' && p.webSocketDebuggerUrl);
      if (page) return page.webSocketDebuggerUrl;
    } catch {}
    await delay(100);
  }
  throw Error('Chromium CDP target unavailable');
}
function cdp(socket) {
  let next = 0; const pending = new Map();
  socket.addEventListener('message', event => {
    const msg = JSON.parse(event.data);
    const p = pending.get(msg.id);
    if (!p) return; pending.delete(msg.id);
    if (msg.error || msg.result?.exceptionDetails) p.reject(Error(JSON.stringify(msg.error || msg.result.exceptionDetails)));
    else p.resolve(msg.result);
  });
  const send = (method, params = {}) => new Promise((resolveP, reject) => { const id = ++next; pending.set(id, {resolve: resolveP, reject}); socket.send(JSON.stringify({id, method, params})); });
  const evaluate = async expression => (await send('Runtime.evaluate', {expression, awaitPromise: true, returnByValue: true}))?.result?.value;
  return {send, evaluate};
}
async function until(evaluate, expression, label, tries = 250) {
  let last;
  for (let i = 0; i < tries; i += 1) { try { last = await evaluate(expression); if (last) return last; } catch (e) { last = String(e); } await delay(100); }
  throw Error('timeout: ' + label + ' last=' + JSON.stringify(last));
}

async function main() {
  const kernelBin = need('SKRYNIA_KERNEL_BIN');
  const p0Wasm = need('SKRYNIA_P0_WASM');
  const guestWasm = need('SKRYNIA_GRANT_GUEST_WASM');
  const bootstrapBin = need('SKRYNIA_GRANT_BOOTSTRAP');
  const cliBin = need('SKRYNIA_GRANT_CLI');
  const providerBin = need('SKRYNIA_PUBLISH_PROVIDER_BIN');
  const missing = ['SKRYNIA_KERNEL_BIN','SKRYNIA_P0_WASM','SKRYNIA_GRANT_GUEST_WASM','SKRYNIA_GRANT_BOOTSTRAP','SKRYNIA_GRANT_CLI','SKRYNIA_PUBLISH_PROVIDER_BIN'].filter(n => !process.env[n]);
  if (missing.length) {
    console.log('SKIP grant_real_chromium: missing ' + missing.join(', '));
    return;
  }

  const tmp = await mkdtemp(join(tmpdir(), 'grant-web-real-'));
  const procs = [];
  let staticServer;
  let browser;
  let releaseHeldList;
  try {
    const user = join(tmp, 'user');
    const operator = join(tmp, 'operator');
    const registry = join(user, 'p0-programs');
    const store = join(user, 'grant-service', 'store');
    const requests = join(user, 'grant-service', 'publication-requests');
    const staging = join(tmp, 'provider-stage');
    const publicRoot = join(tmp, 'public');
    for (const dir of [operator, registry, store, requests, staging, publicRoot]) {
      await mkdir(dir, {recursive: true});
    }
    const programId = randomBytes(32);
    await writeFile(join(registry, programId.toString('hex') + '.wasm'), await readFile(guestWasm));

    const init = spawn(bootstrapBin, ['init', user], {stdio: ['ignore', 'pipe', 'pipe']});
    let initErr = ''; init.stderr.on('data', c => initErr += c);
    const initCode = await new Promise(ok => init.on('close', ok));
    assert.equal(initCode, 0, initErr);
    const rootInfo = JSON.parse((await new Promise((ok, no) => {
      const p = spawn(bootstrapBin, ['root', user], {stdio: ['ignore', 'pipe', 'pipe']});
      let out = '', err = ''; p.stdout.on('data', c => out += c); p.stderr.on('data', c => err += c);
      p.on('close', code => code === 0 ? ok(out) : no(Error(err || String(code))));
    })).trim());
    const rootId = rootInfo.id;
    const rootIssuer = rootInfo.issuerToken;

    const {createWriteStream} = await import('node:fs');
    const providerPort = await freePort();
    const providerLogPath = join(tmp, 'provider.log');
    const providerLog = createWriteStream(providerLogPath);
    const provider = spawn(providerBin, [], {
      env: {
        ...process.env,
        PUBLICATION_PROVIDER_BIND: `127.0.0.1:${providerPort}`,
        PATH_TO_PUBLICATION_REQUESTS: requests,
        PATH_TO_SKRYNIA_DISK: store,
        PATH_TO_PUBLICATION_STAGE: staging,
        PATH_TO_NGINX_SKRYNIA_ROOT: publicRoot,
      },
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    provider.stdout.pipe(providerLog);
    provider.stderr.pipe(providerLog);
    procs.push(provider);
    await waitTcp(providerPort, provider, providerLogPath);

    const kernelPort = await freePort();
    const logPath = join(tmp, 'kernel.log');
    const log = createWriteStream(logPath);
    const kernel = spawn(kernelBin, [], {
      env: {
        ...process.env,
        SKRYNIA_ROOT_WASM: p0Wasm,
        SKRYNIA_OPERATOR_DIR: operator,
        SKRYNIA_USER_DIR: user,
        SKRYNIA_SYSCALL_URL: `http://127.0.0.1:${providerPort}`,
        SKRYNIA_BIND: `127.0.0.1:${kernelPort}`,
      },
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    kernel.stdout.pipe(log); kernel.stderr.pipe(log);
    procs.push(kernel);
    await waitTcp(kernelPort, kernel, logPath);

    // Only published admin bytes are static; /_skrynia/ is a separate POST proxy.
    const appPort = await freePort();
    const seen = [];
    let holdList;
    let observedList;
    staticServer = http.createServer(async (req, res) => {
      const u = new URL(req.url, 'http://127.0.0.1');
      if (u.pathname === '/_skrynia/') {
        seen.push(u.pathname);
        if (req.method !== 'POST') { res.writeHead(405); res.end(); return; }
        const chunks = []; for await (const c of req) chunks.push(c);
        const body = Buffer.concat(chunks);
        if (holdList && decode(body.subarray(32)).header.op === 'list') {
          observedList();
          await holdList;
          holdList = null;
        }
        const up = http.request({hostname: '127.0.0.1', port: kernelPort, path: '/', method: 'POST', headers: {'Content-Type': 'application/octet-stream', 'Content-Length': body.length}}, upRes => {
          const out = []; upRes.on('data', c => out.push(c)); upRes.on('end', () => { res.writeHead(upRes.statusCode, {'Content-Type': 'application/octet-stream'}); res.end(Buffer.concat(out)); });
        });
        up.on('error', () => { res.writeHead(502); res.end(); });
        up.end(body);
        return;
      }
      const name = u.pathname === '/' ? 'index.html' : u.pathname.slice(1);
      if (!name.split('/').every(part => /^[A-Za-z0-9_-][A-Za-z0-9_.-]*$/.test(part))) {
        res.writeHead(404); res.end(); return;
      }
      let data;
      try { data = await readFile(join(publicRoot, 'apps/admin', name)); }
      catch { res.writeHead(404); res.end(); return; }
      res.writeHead(200, {'Content-Type': MIME[extname(name)] || 'application/octet-stream', 'Cache-Control': 'no-store'});
      res.end(data);
    });
    await new Promise(ok => staticServer.listen(appPort, '127.0.0.1', ok));
    const appOrigin = `http://127.0.0.1:${appPort}`;

    // Mint root user token through ordinary grant operation (same as CLI/UI bootstrap).
    const rootUser = (await call(appOrigin, programId, {v: 1, op: 'issueToken', token: rootIssuer, id: rootId})).header.result.userToken;
    assert.match(rootUser, /^[0-9a-f]{64}$/);

    // Install the actual CLI's versioned admin bundle through ordinary grants.
    const tokenPath = join(tmp, 'root-user');
    await writeFile(tokenPath, rootUser, {mode: 0o600});
    const installArgs = ['install-web-admin', '--endpoint', appOrigin + '/_skrynia/',
      '--program-id', programId.toString('hex'), '--token-file', tokenPath, '--assets', WEB];
    const installed = await runFile(cliBin, installArgs);
    const adminRelease = installed.stdout.match(/^release ([0-9a-f]{64})$/m)?.[1];
    assert.ok(adminRelease, installed.stdout);
    const adminPrefix = 'apps/admin/releases/' + adminRelease + '/';
    for (const source of ASSETS) {
      const name = source === 'grant.html' ? 'index.html' : source;
      assert.deepEqual(await readFile(join(store, adminPrefix + name)), await readFile(join(WEB, source)));
      assert.deepEqual(await readFile(join(publicRoot, adminPrefix + name)), await readFile(join(WEB, source)));
    }
    assert.deepEqual(JSON.parse(await readFile(join(store, 'apps/admin/active.json'), 'utf8')), {release: adminRelease});
    assert.match(await readFile(join(publicRoot, 'apps/admin/index.html'), 'utf8'), /src="\/bootstrap\.js"/);
    assert.equal((await fetch(appOrigin + '/releases/' + adminRelease + '/ready.json')).status, 404);
    const privateKey = 'apps/admin/integration-private.txt';
    const privateBody = Buffer.from('not a static site asset');
    await call(appOrigin, programId, {v: 1, op: 'create', key: privateKey, token: rootUser}, privateBody);
    assert.equal((await fetch(appOrigin + '/integration-private.txt')).status, 404);
    assert.deepEqual(await readFile(join(store, privateKey)), privateBody);
    console.log('PASS a raw grant creation is absent from the static URL tree');
    // Real Chromium drives the installed page.
    const cdpPort = await freePort();
    const profile = join(tmp, 'chrome');
    await mkdir(profile, {recursive: true});
    browser = spawn(CHROME, ['--headless=new', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage', '--no-first-run', '--remote-debugging-port=' + cdpPort, '--user-data-dir=' + profile, 'about:blank'], {stdio: ['ignore', 'ignore', 'pipe']});
    const wsUrl = await cdpTarget(cdpPort);
    const socket = new WebSocket(wsUrl);
    await new Promise((ok, no) => { socket.addEventListener('open', ok, {once: true}); socket.addEventListener('error', no, {once: true}); });
    const {send, evaluate} = cdp(socket);
    await send('Page.enable');
    await send('Page.navigate', {url: appOrigin + '/'});
    await until(evaluate, "document.readyState==='complete' && !!document.getElementById('grant-form')", 'grant admin loaded');
    assert.equal(await evaluate('location.pathname'), '/releases/' + adminRelease + '/index.html');
    console.log('PASS actual CLI installs versioned admin and Chromium follows its active pointer');

    // Fill endpoint/program and issue a scoped child credential via the real UI.
    const set = async (id, value) => evaluate(`(() => { const el = document.getElementById(${JSON.stringify(id)}); el.value = ${JSON.stringify(value)}; el.dispatchEvent(new Event('input', {bubbles:true})); el.dispatchEvent(new Event('change', {bubbles:true})); return true; })()`);
    await set('grant-endpoint', appOrigin + '/_skrynia/');
    await set('grant-program', programId.toString('hex'));
    await set('grant-user', rootUser);
    await set('grant-locations', 'apps/demo/*');
    await set('grant-operations', 'create,modify,delete,list,publish');
    await set('grant-max-bytes', '100000');
    await set('grant-max-objects', '50');
    await set('grant-op', 'delegate');
    await evaluate("document.getElementById('grant-form').requestSubmit(); true");
    await until(evaluate, "document.getElementById('grant-status').textContent.includes('Acknowledged')", 'delegate acknowledged');
    const delegated = JSON.parse(await evaluate("document.getElementById('grant-view').textContent"));
    assert.match(delegated.id, /^[0-9a-f]{32}$/);
    assert.match(delegated.issuerToken, /^[0-9a-f]{64}$/);
    console.log('PASS Chromium grant admin delegates a scoped child credential through the shared guest');

    // Issue the child user token from the delegated issuer token.
    await set('grant-issuer', delegated.issuerToken);
    await set('grant-id', delegated.id);
    await set('grant-op', 'issue-token');
    await evaluate("document.getElementById('grant-form').requestSubmit(); true");
    await until(evaluate, "(() => { const t = document.getElementById('grant-status').textContent; const v = document.getElementById('grant-view').textContent; return t.includes('Acknowledged') && v.includes('userToken'); })()", 'issue-token acknowledged');
    const issued = JSON.parse(await evaluate("document.getElementById('grant-view').textContent"));
    assert.match(issued.userToken, /^[0-9a-f]{64}$/);
    console.log('PASS Chromium grant admin issues the child user token from the delegated issuer token');

    // Use the issued child token to install another static app through the real UI.
    await set('grant-user', issued.userToken);
    await set('install-prefix', 'apps/demo/releases/1');
    // Create a tiny app bundle in a temp dir and feed file inputs via CDP.
    const demoDir = join(tmp, 'demo');
    await mkdir(demoDir, {recursive: true});
    await writeFile(join(demoDir, 'index.html'), '<!doctype html><h1>demo</h1>\n');
    await mkdir(join(demoDir, 'assets'));
    await writeFile(join(demoDir, 'assets', 'app.js'), 'console.log("demo")\n');
    const {root: domRoot} = await send('DOM.getDocument');
    const {nodeId} = await send('DOM.querySelector', {nodeId: domRoot.nodeId, selector: '#install-directory'});
    await send('DOM.setFileInputFiles', {files: [demoDir], nodeId});
    // Directory enumeration completes asynchronously after the CDP command.
    await until(evaluate, "JSON.stringify(Array.from(document.getElementById('install-directory').files, f => f.webkitRelativePath).sort()) === JSON.stringify(['demo/assets/app.js','demo/index.html'])", 'directory enumerated');
    await evaluate("document.getElementById('install-form').requestSubmit(); true");
    await until(evaluate, "document.getElementById('install-status').textContent.includes('Upload complete')", 'install complete', 400);
    const report = JSON.parse(await evaluate("document.getElementById('install-report').textContent"));
    assert.deepEqual(report.created.sort(), ['apps/demo/releases/1/assets/app.js', 'apps/demo/releases/1/index.html']);
    console.log('PASS Chromium grant admin installs a nested static app directory with the child token');

    // Verify through ordinary shared guest reads (public get).
    const gotIndex = await call(appOrigin, programId, {v: 1, op: 'get', key: 'apps/demo/releases/1/index.html'});
    assert.equal(Buffer.from(gotIndex.body).toString('utf8'), '<!doctype html><h1>demo</h1>\n');
    await assert.rejects(readFile(join(publicRoot, 'apps/demo/releases/1/index.html')), {code: 'ENOENT'});
    const gotJs = await call(appOrigin, programId, {v: 1, op: 'get', key: 'apps/demo/releases/1/assets/app.js'});
    assert.equal(Buffer.from(gotJs.body).toString('utf8'), 'console.log("demo")\n');

    // The child token must not write outside its scope (ordinary denial).
    await set('grant-key', 'apps/other/nope.txt');
    await set('grant-op', 'create');
    await evaluate("document.getElementById('grant-form').requestSubmit(); true");
    await until(evaluate, "document.getElementById('grant-status').textContent.includes('denied')", 'out-of-scope denied');
    const deniedText = await evaluate("document.getElementById('grant-status').textContent");
    assert.match(deniedText, /location_not_authorized|grant_operation_forbidden|denied/);

    // Versioned release management through the real UI and compiled guest.
    const relA = 'a'.repeat(40), relB = 'b'.repeat(40);
    for (const [id, title] of [[relA, 'release A'], [relB, 'release B']]) {
      const dir = join(tmp, id);
      await mkdir(join(dir, 'assets'), {recursive: true});
      await writeFile(join(dir, 'index.html'), `<!doctype html><h1>${title}</h1>\n`);
      await writeFile(join(dir, 'assets', 'app.js'), `console.log(${JSON.stringify(title)})\n`);
    }
    const chooseReleaseDirectory = async id => {
      const {root: domRoot} = await send('DOM.getDocument');
      const {nodeId} = await send('DOM.querySelector', {nodeId: domRoot.nodeId, selector: '#release-directory'});
      await send('DOM.setFileInputFiles', {files: [join(tmp, id)], nodeId});
      const expected = JSON.stringify([id + '/assets/app.js', id + '/index.html']);
      await until(evaluate,
        `JSON.stringify(Array.from(document.getElementById('release-directory').files, f => f.webkitRelativePath).sort()) === ${JSON.stringify(expected)}`,
        'release directory enumerated');
    };
    const installUiRelease = async (id, app = 'demo') => {
      await set('release-app', app);
      await set('release-id', id);
      await chooseReleaseDirectory(id);
      await evaluate("document.getElementById('release-install-form').requestSubmit(); true");
      await until(evaluate, "document.getElementById('release-status').textContent.includes('Release sealed')", 'release sealed ' + id, 400);
    };
    const activateUiRelease = async id => {
      await set('release-activate-id', id);
      await evaluate("document.getElementById('release-activate-form').requestSubmit(); true");
      await until(evaluate, "document.getElementById('release-active-status').textContent.includes('Active release changed')", 'release activated ' + id, 400);
    };
    await installUiRelease(relA);
    await activateUiRelease(relA);
    await installUiRelease(relB);
    await activateUiRelease(relB);
    await activateUiRelease(relA);
    const activeReply = await call(appOrigin, programId, {v: 1, op: 'get', key: 'apps/demo/active.json'});
    assert.deepEqual(JSON.parse(Buffer.from(activeReply.body).toString('utf8')), {release: relA});
    assert.deepEqual(JSON.parse(await readFile(join(publicRoot, 'apps/demo/active.json'), 'utf8')), {release: relA});
    for (const id of [relA, relB]) {
      const ready = await call(appOrigin, programId, {v: 1, op: 'get', key: `apps/demo/releases/${id}/ready.json`});
      assert.equal(JSON.parse(Buffer.from(ready.body).toString('utf8')).release, id);
    }
    console.log('PASS Chromium release UI installs and A-B-A activates immutable releases through the compiled guest');

    // Delay an actual list request until the selected app has changed. The
    // reply belongs to the old selection, not the value present on return.
    holdList = new Promise(resolve => { releaseHeldList = resolve; });
    const listSeen = new Promise(resolve => { observedList = resolve; });
    await set('release-app', 'demo');
    await evaluate("document.getElementById('release-refresh').click(); true");
    await Promise.race([listSeen, delay(10000).then(() => { throw Error('list was not sent'); })]);
    await set('release-app', 'other');
    releaseHeldList();
    await until(evaluate, "document.getElementById('release-active-status').textContent.includes('stale_selection')", 'delayed list refused');
    assert.equal(await evaluate("document.querySelectorAll('#release-versions button').length"), 0);

    // All-app inventory uses ordinary root list authority, and each row
    // activates the named app even if a different app has the same release ID.
    await set('grant-user', rootUser);
    await installUiRelease(relA, 'other');
    await set('release-app', '');
    await evaluate("document.getElementById('release-refresh').click(); true");
    await until(evaluate, "document.querySelectorAll('#release-versions button').length === 4", 'all apps listed');
    assert.ok((await evaluate("document.getElementById('release-versions').textContent")).includes('admin / ' + adminRelease));
    assert.match(await evaluate("document.getElementById('release-versions').textContent"), /demo \/ a{40}/);
    assert.match(await evaluate("document.getElementById('release-versions').textContent"), /other \/ a{40}/);
    await evaluate("Array.from(document.querySelectorAll('#release-versions div')).find(row=>row.textContent.startsWith('other / ')).querySelector('button').click(); true");
    await until(evaluate, "document.getElementById('release-active-status').textContent.includes('Active release changed')", 'all-app row activated');
    const other = await call(appOrigin, programId, {v: 1, op: 'get', key: 'apps/other/active.json'});
    assert.deepEqual(JSON.parse(Buffer.from(other.body).toString('utf8')), {release: relA});
    const demo = await call(appOrigin, programId, {v: 1, op: 'get', key: 'apps/demo/active.json'});
    assert.deepEqual(JSON.parse(Buffer.from(demo.body).toString('utf8')), {release: relA});
    await set('release-app', 'demo');
    await evaluate("Array.from(document.querySelectorAll('#release-versions div')).find(row=>row.textContent.startsWith('other / ')).querySelector('button').click(); true");
    await until(evaluate, "document.getElementById('release-active-status').textContent.includes('stale_selection')", 'stale row refused');
    console.log('PASS Chromium all-app inventory and request-time selection binding, including delayed list reply');

    // Stable bootstrap installation and reads through the compiled guest.
    await set('release-app', 'demo');
    await evaluate("document.getElementById('release-bootstrap-form').requestSubmit(); true");
    await until(evaluate, "document.getElementById('release-bootstrap-status').textContent.includes('installed or verified')", 'bootstrap installed', 400);
    const stableHtml = await call(appOrigin, programId, {v: 1, op: 'get', key: 'apps/demo/index.html'});
    assert.match(Buffer.from(stableHtml.body).toString('utf8'), /src="\/bootstrap\.js"/);
    const stableScript = await call(appOrigin, programId, {v: 1, op: 'get', key: 'apps/demo/bootstrap.js'});
    assert.match(Buffer.from(stableScript.body).toString('utf8'), /location\.replace/);
    console.log('PASS Chromium installs the stable bootstrap with an absolute /bootstrap.js entry');

    const updateDir = join(tmp, 'admin-update');
    await mkdir(updateDir);
    for (const source of ASSETS) {
      const data = await readFile(join(WEB, source));
      await writeFile(join(updateDir, source), source === 'grant.html'
        ? Buffer.from(data.toString().replace('<title>', '<title>Updated ')) : data);
    }
    const updated = await runFile(cliBin, [...installArgs.slice(0,-1), updateDir]);
    const nextAdmin = updated.stdout.match(/^release ([0-9a-f]{64})$/m)?.[1];
    assert.ok(nextAdmin && nextAdmin !== adminRelease);
    await send('Page.navigate', {url: appOrigin + '/'});
    await until(evaluate, `document.readyState === 'complete' && location.pathname === '/releases/${nextAdmin}/index.html' && !!document.getElementById('grant-form')`, 'updated admin visible');
    await set('grant-endpoint', appOrigin + '/_skrynia/');
    await set('grant-program', programId.toString('hex'));
    await set('grant-user', rootUser);
    await set('release-app', 'admin');
    await evaluate("document.getElementById('release-refresh').click(); true");
    await until(evaluate, "document.querySelectorAll('#release-versions button').length === 2", 'both admin versions listed');
    await evaluate(`Array.from(document.querySelectorAll('#release-versions div')).find(row=>row.textContent.includes('${adminRelease}')).querySelector('button').click(); true`);
    await until(evaluate, "document.getElementById('release-active-status').textContent.includes('Active release changed')", 'admin rollback');
    await send('Page.navigate', {url: appOrigin + '/'});
    await until(evaluate, `document.readyState === 'complete' && location.pathname === '/releases/${adminRelease}/index.html' && !!document.getElementById('grant-form')`, 'rolled back admin visible');
    console.log('PASS actual CLI upgrade and browser self-rollback of the retained admin versions');

    console.log(JSON.stringify({ok: true, installed: report.created, releases: [relA, relB], seenProxyRequests: seen.length}));
  } finally {
    if (releaseHeldList) releaseHeldList();
    try { if (browser) await stopProc(browser); } catch {}
    try { if (staticServer) await new Promise(ok => staticServer.close(ok)); } catch {}
    for (const p of procs) { try { await stopProc(p); } catch {} }
    await rm(tmp, {recursive: true, force: true});
  }
}

main().catch(e => { console.error(e.stack || String(e)); process.exit(1); });
