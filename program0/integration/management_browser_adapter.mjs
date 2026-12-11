// Real disposable lifecycle through the exact browser-facing adapter.
// This is a test fixture, not an administration CLI.
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {createProgramManagement} from '../../web-admin-v3/program_management.js';
import {createProgramPostTransport} from '../../web-admin-v3/binary_transport.js';

const {SKRYNIA_TEST_ENDPOINT: endpoint, SKRYNIA_TEST_MANAGER: manager,
  SKRYNIA_TEST_MANAGEMENT_CREDENTIAL: credential,
  SKRYNIA_TEST_ECHO: echoPath, SKRYNIA_TEST_MARKER: markerPath} = process.env;
assert.match(endpoint, /^http:\/\/127\.0\.0\.1:[0-9]+\/$/);
const client = createProgramManagement(endpoint, manager);
const echo = new Uint8Array(await readFile(echoPath));
const marker = new Uint8Array(await readFile(markerPath));
await assert.rejects(client.create('00'.repeat(32), echo), e => e.code === 'denied');
const id = await client.create(credential, echo);
assert.match(id, /^[0-9a-f]{64}$/);
const invoke = createProgramPostTransport(endpoint, id);
const payload = Uint8Array.from([1, 0, 255, 42]);
assert.deepEqual(await invoke.post(payload), payload);
await client.modify(credential, id, marker);
assert.equal(new TextDecoder().decode(await invoke.post(payload)), 'marker');
await client.delete(credential, id);
await assert.rejects(invoke.post(payload), e => e.code === 'transport_unknown' && e.status === 500);
console.log('PASS browser management adapter against compiled kernel and WASM manager');
