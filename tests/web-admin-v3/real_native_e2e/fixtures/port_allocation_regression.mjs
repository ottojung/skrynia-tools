#!/usr/bin/env node
// Regression: port allocation must not reuse a freed reservation for another
// listen(0) in the same fixture setup. This covers the TOCTOU class behind
// chromium_pagination_1000.mjs EADDRINUSE on 127.0.0.1:34013.
//
// No browser, kernel, gateway binary, or heavy build required.

import assert from 'node:assert/strict';
import http from 'node:http';

// run.mjs validates compiled-stack pin env at module import time; provide dummy
// values so this regression can exercise the port-allocation helpers only.
const DUMMY = '0'.repeat(64);
for (const [p, s] of [
  ['SKRYNIA_KERNEL_BIN', 'SKRYNIA_KERNEL_SHA256'],
  ['SKRYNIA_P0_WASM', 'SKRYNIA_P0_SHA256'],
  ['SKRYNIA_P1_WASM', 'SKRYNIA_P1_SHA256'],
  ['SKRYNIA_ECHO_GUEST', 'SKRYNIA_ECHO_SHA256'],
  ['SKRYNIA_EDGE_GATEWAY_BIN', 'SKRYNIA_EDGE_GATEWAY_SHA256'],
]) {
  process.env[p] ??= '/dev/null';
  process.env[s] ??= DUMMY;
}

const { freePort } = await import('../run.mjs');
const { startStaticHost } = await import('../chromium.mjs');

const results = [];
function rec(name, ok, detail = '') {
  results.push({ name, ok: Boolean(ok), detail: String(detail) });
  console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ' :: ' + detail : ''}`);
}

async function close(server) {
  if (!server) return;
  await new Promise(ok => server.close(ok));
}

async function main() {
  // 1) freePort() must not return process-local duplicates.
  const ports = [];
  for (let i = 0; i < 40; i += 1) ports.push(await freePort());
  rec('freePort returns no process-local duplicates', new Set(ports).size === ports.length,
    `${ports.length} ports, ${new Set(ports).size} unique`);

  // 2) startStaticHost(port 0) binds an OS-assigned port and reports it.
  const h1 = await startStaticHost({ port: 0, edgePort: 1, edgeCap: 'cap' });
  try {
    rec('startStaticHost port 0 returns actual port', Number.isInteger(h1.port) && h1.port > 0,
      String(h1.port));
    rec('startStaticHost derives host/origin from actual port',
      h1.host === `127.0.0.1:${h1.port}` && h1.origin === `http://127.0.0.1:${h1.port}`,
      h1.origin);
  } finally {
    await close(h1.server);
  }

  // 3) Two static hosts on port 0 get different ports.
  const a = await startStaticHost({ port: 0, edgePort: 1, edgeCap: 'cap-a' });
  const b = await startStaticHost({ port: 0, edgePort: 1, edgeCap: 'cap-b' });
  try {
    rec('two port-0 static hosts get different ports', a.port !== b.port, `${a.port} vs ${b.port}`);
  } finally {
    await close(a.server);
    await close(b.server);
  }

  // 4) Critical ordering: bind static first, reserve edge port while static is
  // bound, then bind a tiny fake upstream on that edge port and configure the
  // deferred edge destination. This proves the OS did not assign the static
  // port to the edge reservation and that requests route to the configured edge.
  const staticHost = await startStaticHost({ port: 0, edgeCap: 'cap-order' });
  let fakeEdge = null;
  try {
    const edgePort = await freePort();
    rec('edge reservation differs from already-bound static port',
      edgePort !== staticHost.port, `static=${staticHost.port} edge=${edgePort}`);

    const upstreamHits = [];
    fakeEdge = http.createServer((req, res) => {
      const chunks = [];
      req.on('data', c => chunks.push(c));
      req.on('end', () => {
        upstreamHits.push({
          method: req.method,
          path: req.url,
          host: req.headers.host,
          origin: req.headers.origin,
          edgeCap: req.headers['x-skrynia-edge-capability'],
          body: Buffer.concat(chunks),
        });
        res.writeHead(200, { 'Content-Type': 'application/octet-stream' });
        res.end(Buffer.from([7, 8, 9]));
      });
    });
    await new Promise((ok, no) => { fakeEdge.on('error', no); fakeEdge.listen(edgePort, '127.0.0.1', ok); });
    rec('fake edge binds reserved port', fakeEdge.address().port === edgePort, String(fakeEdge.address().port));

    staticHost.setEdgePort(edgePort);
    const body = Buffer.from([1, 2, 3, 4]);
    const proxied = await new Promise((resolve, reject) => {
      const req = http.request({
        hostname: '127.0.0.1', port: staticHost.port, path: '/_skrynia/', method: 'POST',
        headers: { 'Content-Type': 'application/octet-stream', 'Content-Length': body.length },
      }, res => {
        const chunks = [];
        res.on('data', c => chunks.push(c));
        res.on('end', () => resolve({ status: res.statusCode, body: Buffer.concat(chunks) }));
      });
      req.on('error', reject);
      req.end(body);
    });
    rec('proxy forwards to configured deferred edge port', proxied.status === 200 && proxied.body.equals(Buffer.from([7, 8, 9])),
      `status=${proxied.status} body=${proxied.body.toString('hex')}`);
    rec('proxy forwards method/path/headers/body to edge',
      upstreamHits.length === 1
        && upstreamHits[0].method === 'POST'
        && upstreamHits[0].path === '/_skrynia/'
        && upstreamHits[0].host === staticHost.host
        && upstreamHits[0].origin === staticHost.origin
        && upstreamHits[0].edgeCap === 'cap-order'
        && upstreamHits[0].body.equals(body),
      JSON.stringify(upstreamHits[0] && { ...upstreamHits[0], body: upstreamHits[0].body.toString('hex') }));
  } finally {
    await close(fakeEdge);
    await close(staticHost.server);
  }

  // 5) Deferred edgePort: before setEdgePort, proxy returns 502 (no wrong route).
  const deferred = await startStaticHost({ port: 0, edgeCap: 'cap-deferred' });
  try {
    const status = await new Promise((resolve, reject) => {
      const req = http.request({
        hostname: '127.0.0.1', port: deferred.port, path: '/_skrynia/', method: 'POST',
        headers: { 'Content-Type': 'application/octet-stream', 'Content-Length': 1 },
      }, res => { res.resume(); res.on('end', () => resolve(res.statusCode)); });
      req.on('error', reject);
      req.end(Buffer.from([0]));
    });
    rec('proxy fails closed before edge port is configured', status === 502, String(status));
  } finally {
    await close(deferred.server);
  }

  const failed = results.filter(r => !r.ok);
  if (failed.length) {
    console.error(`\n${failed.length} regression(s) failed`);
    process.exit(1);
  }
  console.log(`\nALL_OK ${results.length} regressions passed`);
}

main().catch(e => { console.error(e.stack || String(e)); process.exit(1); });
