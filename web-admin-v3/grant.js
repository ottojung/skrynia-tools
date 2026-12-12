import {createProgramPostTransport} from './binary_transport.js';

const textEncoder = new TextEncoder();
const textDecoder = new TextDecoder();
const MAX_FRAME = 10_000_000_000 + 1024 * 1024;
const HEX64 = /^[0-9a-f]{64}$/;
const HEX32 = /^[0-9a-f]{32}$/;

const invalidInput = message => Object.assign(Error(message), {code: 'invalid_input'});
const unknown = message => Object.assign(Error(message || 'Response failed; outcome unknown'), {code: 'transport_unknown'});

export function assertKey(key) {
  if (typeof key !== 'string' || key.length === 0 || key.length > 255) {
    throw invalidInput('A 1..255 byte object key is required');
  }
  for (const part of key.split('/')) {
    if (!/^[A-Za-z0-9_-][A-Za-z0-9_.-]*$/.test(part)) throw invalidInput('Malformed object key');
  }
  return key;
}

export function assertScope(locations) {
  if (typeof locations !== 'string' || locations.length > 257) {
    throw invalidInput('A location matcher up to 257 bytes is required');
  }
  if (locations === '*' || locations === '') return locations;
  // A trailing slash belongs only to the prefix form `path/*`.
  if (locations.endsWith('*')) assertKey(locations.slice(0, -1).replace(/\/$/, ''));
  else assertKey(locations);
  return locations;
}

export function assertHex(text, length, label) {
  const pattern = length === 64 ? HEX64 : HEX32;
  if (typeof text !== 'string' || !pattern.test(text)) {
    throw invalidInput(label + ' must be ' + length + ' lowercase hexadecimal characters');
  }
  return text;
}

export function assertLimit(limit) {
  if (!Number.isInteger(limit) || limit < 1 || limit > 1000) {
    throw invalidInput('Listing limit must be an integer from 1 to 1000');
  }
  return limit;
}

export async function sha256Hex(bytes) {
  const digest = await crypto.subtle.digest('SHA-256', bytes);
  return [...new Uint8Array(digest)].map(b => b.toString(16).padStart(2, '0')).join('');
}

export function encodeFrame(header, body = new Uint8Array()) {
  const raw = textEncoder.encode(JSON.stringify(header));
  const total = 4 + raw.length + body.length;
  if (!Number.isSafeInteger(total) || total > MAX_FRAME) throw invalidInput('Request exceeds frame limit');
  const out = new Uint8Array(total);
  new DataView(out.buffer).setUint32(0, raw.length, true);
  out.set(raw, 4);
  out.set(body, 4 + raw.length);
  return out;
}

export function decodeResponse(frame) {
  const bytes = frame instanceof Uint8Array ? frame : new Uint8Array(frame);
  if (bytes.length < 4 || bytes.length > MAX_FRAME) throw unknown();
  const end = 4 + new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength).getUint32(0, true);
  if (end > bytes.length) throw unknown();
  let header;
  try {
    header = JSON.parse(textDecoder.decode(bytes.subarray(4, end)));
  } catch {
    throw unknown();
  }
  if (!header || typeof header !== 'object' || Array.isArray(header)
      || header.v !== 1 || Object.keys(header).length !== 3) {
    throw unknown();
  }
  if (header.ok === true && 'result' in header) return {header, body: bytes.slice(end)};
  if (header.ok === false && typeof header.error === 'string') return {header, body: bytes.slice(end)};
  throw unknown();
}

export const grantHeaders = {
  get: key => [{v: 1, op: 'get', key: assertKey(key)}, new Uint8Array()],
  head: key => [{v: 1, op: 'head', key: assertKey(key)}, new Uint8Array()],
  create: (token, key, body) => [
    {v: 1, op: 'create', token, key: assertKey(key)}, body,
  ],
  modify: (token, key, ifSha256, body) => {
    if (ifSha256 !== undefined) assertHex(ifSha256, 64, 'Precondition SHA-256');
    const header = {v: 1, op: 'modify', token, key: assertKey(key)};
    if (ifSha256 !== undefined) header.ifSha256 = ifSha256;
    return [header, body];
  },
  remove: (token, key, ifSha256) => {
    if (ifSha256 !== undefined) assertHex(ifSha256, 64, 'Precondition SHA-256');
    const header = {v: 1, op: 'delete', token, key: assertKey(key)};
    if (ifSha256 !== undefined) header.ifSha256 = ifSha256;
    return [header, new Uint8Array()];
  },
  publish: (token, key, ifSha256) => [{
    v: 1, op: 'publish', token, key: assertKey(key),
    ifSha256: assertHex(ifSha256, 64, 'Publication SHA-256'),
  }, new Uint8Array()],
  unpublish: (token, key) => [{v: 1, op: 'unpublish', token, key: assertKey(key)}, new Uint8Array()],
  list: (token, locations, limit = 1000, after) => {
    const header = {v: 1, op: 'list', token, locations: assertScope(locations), limit: assertLimit(limit)};
    if (after !== undefined) header.after = assertKey(after);
    return [header, new Uint8Array()];
  },
  inspect: (token, id) => [{v: 1, op: 'inspect', token, id: assertHex(id, 32, 'Grant ID')}, new Uint8Array()],
  delegate: (token, locations, operations, maxBytes, maxObjects) => {
    if (!Array.isArray(operations)) throw invalidInput('Delegation operations must be an array');
    // An empty operation list is valid: a grant may be narrowed to no operations.
    if (![maxBytes, maxObjects].every(v => Number.isSafeInteger(v) && v >= 1)) {
      throw invalidInput('Delegation needs positive safe-integer limits');
    }
    return [{v: 1, op: 'delegate', token, locations: assertScope(locations), operations, maxBytes, maxObjects}, new Uint8Array()];
  },
  issueToken: (issuer, id) => [{v: 1, op: 'issueToken', token: issuer, id: assertHex(id, 32, 'Grant ID')}, new Uint8Array()],
  revokeToken: (issuer, id, userId) => [
    {v: 1, op: 'revokeToken', token: issuer, id: assertHex(id, 32, 'Grant ID'), userId: assertHex(userId, 32, 'User ID')},
    new Uint8Array(),
  ],
  revokeGrant: (issuer, id) => [{v: 1, op: 'revokeGrant', token: issuer, id: assertHex(id, 32, 'Grant ID')}, new Uint8Array()],
};

function assertEndpointHost(endpoint) {
  let url;
  try {
    url = new URL(endpoint);
  } catch {
    throw invalidInput('A valid HTTP endpoint is required');
  }
  if (url.protocol === 'http:' && !['localhost', '127.0.0.1', '[::1]', '::1'].includes(url.hostname)) {
    throw invalidInput('Plain HTTP is allowed only for exact loopback hosts');
  }
  return endpoint;
}

export function createGrantClient({endpoint, programId, fetchImpl = globalThis.fetch}) {
  const transport = createProgramPostTransport(assertEndpointHost(endpoint), programId, fetchImpl, MAX_FRAME);
  return {
    endpoint: transport.endpoint,
    async request(header, body = new Uint8Array()) {
      const bytes = body instanceof Uint8Array ? body : new Uint8Array(body);
      const reply = await transport.post(encodeFrame(header, bytes));
      const {header: response, body: data} = decodeResponse(reply);
      if (response.ok === true) {
        const reading = header.op === 'get';
        if (!reading && data.length !== 0) throw unknown('Unexpected trailing bytes');
        if ((header.op === 'publish' || header.op === 'unpublish') && response.result !== null) {
          throw unknown('Unexpected publication acknowledgement');
        }
        if (reading || header.op === 'create' || header.op === 'modify') {
          const expected = reading ? data : bytes;
          const meta = response.result;
          if (!meta || meta.bytes !== expected.length || meta.sha256 !== await sha256Hex(expected)) {
            throw unknown('Object acknowledgement digest mismatch');
          }
        }
        return {result: response.result, body: data};
      }
      if (data.length !== 0) throw unknown('Error frame carries data');
      throw Object.assign(Error('Denied: ' + response.error), {code: 'denied', error: response.error});
    },
  };
}
