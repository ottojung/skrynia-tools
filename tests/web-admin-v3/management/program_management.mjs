import assert from 'node:assert/strict';
import {createProgramManagement, MAX_CODE} from '../../../web-admin-v3/program_management.js';

const endpoint = 'https://admin.example.test/_skrynia/';
const manager = '10'.repeat(32), credential = '20'.repeat(32), target = '30'.repeat(32);
const module = Uint8Array.from([0, 97, 115, 109, 1, 0, 0, 0]);
const bytes = hex => Buffer.from(hex, 'hex');
const response = (status, suffix = []) => {
  const result = Buffer.alloc(4 + suffix.length);
  result.writeInt32LE(status);
  result.set(suffix, 4);
  return new Uint8Array(result);
};
let calls = [];
let reply = response(0, bytes(target));
let httpStatus = 200;
let mode = 'ok';
const client = createProgramManagement(endpoint, manager, async (url, init) => {
  assert.equal(url, endpoint);
  assert.equal(init.method, 'POST');
  assert.equal(init.redirect, 'error');
  calls.push(Buffer.from(init.body));
  if (mode === 'network') throw Error('sensitive network detail');
  return {status: httpStatus, arrayBuffer: async () => {
    if (mode === 'body') throw Error('sensitive body detail');
    return reply.buffer;
  }};
});
const frame = (op, tail) => Buffer.concat([bytes(manager), bytes(credential), Buffer.from([op]), tail]);
assert.equal(await client.create(credential, module), target);
assert.deepEqual(calls.at(-1), frame(0, module));
reply = response(0);
await client.modify(credential, target, module);
assert.deepEqual(calls.at(-1), frame(1, Buffer.concat([bytes(target), module])));
await client.delete(credential, target);
assert.deepEqual(calls.at(-1), frame(2, bytes(target)));
let before = calls.length;
await assert.rejects(client.create('bad', module), e => e.code === 'invalid_input');
await assert.rejects(client.modify(credential, 'bad', module), e => e.code === 'invalid_input');
await assert.rejects(client.create(credential, new Uint8Array([1, 2])), e => e.code === 'invalid_input');
const huge = new Uint8Array(MAX_CODE + 1); huge.set(module);
await assert.rejects(client.create(credential, huge), e => e.code === 'invalid_input');
assert.equal(calls.length, before, 'invalid input never reaches the endpoint');
for (const [status, code] of [[-100,'denied'],[-101,'invalid_input'],[-102,'missing'],[-103,'busy'],[-105,'collision']]) {
  reply = response(status);
  await assert.rejects(client.delete(credential, target), e => e.code === code);
}
const uncertain = e => e.code === 'uncertain' && !e.message.includes('sensitive') && !e.message.includes(credential);
for (const raw of [response(-104), response(91), new Uint8Array(0), response(0), response(-100, [1])]) {
  reply = raw;
  before = calls.length;
  await assert.rejects(client.create(credential, module), uncertain);
  assert.equal(calls.length, before + 1, 'uncertainty must never retry');
}
reply = response(0, bytes(target));
for (const kind of ['network','body','http']) {
  mode = kind;
  httpStatus = kind === 'http' ? 502 : 200;
  before = calls.length;
  await assert.rejects(client.create(credential, module), uncertain);
  assert.equal(calls.length, before + 1);
}
console.log('Ordinary management adapter: exact frames, local validation, explicit errors, uncertain outcomes never replayed');
