import assert from 'node:assert/strict';
import {createProgramPostTransport} from '../../../web-admin-v3/binary_transport.js';
const id = '12'.repeat(32), endpoint = 'https://admin.example.test/_skrynia/';
const MAX = 16 * 1024 * 1024;
let calls = 0;
const fixture = fn => createProgramPostTransport(endpoint, id, async (url, init) => {
  ++calls;
  assert.equal(url, endpoint);
  assert.equal(init.credentials, 'omit');
  assert.equal(init.redirect, 'error');
  return fn();
});
for (const bad of ['https://', 'https://user:password@example.test/',
  'https://example.test/?', 'https://example.test/#', 'https://example.test/?secret=1']) {
  assert.throws(() => createProgramPostTransport(bad,id,()=>{}), /endpoint|Endpoint/);
}
assert.equal(calls,0);
const small = fixture(() => new Response(new ReadableStream({
  start(c) { c.enqueue(Uint8Array.of(1,2)); c.enqueue(Uint8Array.of(3)); c.close(); }
})));
assert.deepEqual(await small.post(new Uint8Array()),Uint8Array.of(1,2,3));
const exact = fixture(() => new Response(new Uint8Array(MAX)));
assert.equal((await exact.post(new Uint8Array())).length,MAX);
let cancelled = false;
const large = fixture(() => new Response(new ReadableStream({
  start(c) { c.enqueue(new Uint8Array(MAX)); c.enqueue(Uint8Array.of(7)); },
  cancel() { cancelled = true; }
})));
await assert.rejects(large.post(new Uint8Array()),e=>e.code==='transport_unknown');
assert.equal(cancelled,true);
const broken = fixture(() => new Response(new ReadableStream({
  start(c) {c.enqueue(Uint8Array.of(1)); c.error(Error('private response detail'));}
})));
await assert.rejects(broken.post(new Uint8Array()),
  e=>e.code==='transport_unknown'&&!e.message.includes('private'));
let rejectedCancelled = false;
const rejected = fixture(() => new Response(new ReadableStream({
  cancel(){ rejectedCancelled = true; }
}),{status:403}));
await assert.rejects(rejected.post(new Uint8Array()), e=>e.code==='transport_unknown'&&e.status===403&&!('body' in e));
assert.equal(rejectedCancelled,true);
assert.equal(calls,5,'one request per call; no replay');
console.log('Bounded native browser response, strict URL, no ambient credentials and no replay');
