// Exercise the actual client transport, not a duplicate server-side parser.
import assert from 'node:assert/strict';
import {createProgramPostTransport} from '../../../web-admin-v3/binary_transport.js';

const id = '00ff'.repeat(16);
const payload = Uint8Array.from([0, 7, 8, 1, 255]);
let calls = 0;
let status = 200;
const output = Uint8Array.from([9, 0, 255]);
const fetchImpl = async (url, init) => {
  calls++;
  assert.equal(url, 'http://127.0.0.1:1/_skrynia/');
  assert.equal(init.method, 'POST');
  assert.deepEqual(init.headers, {'Content-Type': 'application/octet-stream'});
  assert.deepEqual(Buffer.from(init.body.subarray(0, 32)), Buffer.from(id, 'hex'));
  assert.deepEqual(init.body.subarray(32), calls === 2 ? new Uint8Array() : payload);
  return {status, arrayBuffer: async () => output.buffer};
};
const client = createProgramPostTransport('http://127.0.0.1:1/_skrynia/', id, fetchImpl);
assert.deepEqual(await client.post(payload), output);
assert.deepEqual(await client.post(new Uint8Array()), output);
for (const bad of ['', 'ab', 'g'.repeat(64), 'ab'.repeat(33), undefined]) {
  assert.throws(() => createProgramPostTransport(client.endpoint, bad, fetchImpl), /program ID/);
}
assert.equal(calls, 2, 'invalid ID fails locally, before any request');
await assert.rejects(client.post(new Uint8Array(16 * 1024 * 1024)), /too large/);
assert.equal(calls, 2, 'oversize frame fails locally');
status = 202;
await assert.rejects(client.post(payload), e => e.status === 202 && e.code === 'transport_unknown');
status = 403;
await assert.rejects(client.post(payload), e => e.status === 403 && e.code === 'transport_unknown');
assert.equal(calls, 4, 'HTTP errors never trigger automatic replay');
console.log('public Program 0 invocation framing: exact ID prefix, opaque payload and no token');
