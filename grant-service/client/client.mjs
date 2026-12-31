// Shared browser client for the grant-service native wire
// (grant-service/protocol.md, v1). Transport: POST program_id32 ++ frame to
// the opaque endpoint; the complete response frame is the acknowledgement.
// No dependencies beyond fetch and crypto globals; no Node imports.

import { decodeFrame, encodeFrame } from './frame.mjs';

export const PROTOCOL_VERSION = 1;

function hexToBytes32(hex) {
  if (typeof hex !== 'string' || !/^[0-9a-fA-F]{64}$/.test(hex)) {
    throw new Error('program id must be 64 hex characters');
  }
  const out = new Uint8Array(32);
  for (let i = 0; i < 32; i += 1) out[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  return out;
}

function concatBytes(parts) {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const part of parts) { out.set(part, at); at += part.length; }
  return out;
}

function requireToken(token) {
  if (typeof token !== 'string' || token.length === 0) throw new Error('grant token is required');
  return token;
}

export function buildGet(key) {
  return encodeFrame({ v: PROTOCOL_VERSION, op: 'get', key }, null);
}

export function buildCreate(token, key, value) {
  return encodeFrame({ v: PROTOCOL_VERSION, op: 'create', token: requireToken(token), key }, value);
}

export function buildList(token, locations, options = {}) {
  const header = { v: PROTOCOL_VERSION, op: 'list', token: requireToken(token), locations };
  if (options.limit !== undefined) header.limit = options.limit;
  if (options.after !== undefined) header.after = options.after;
  return encodeFrame(header, null);
}

export function parseResponse(bytes, options = {}) {
  const { header, body } = decodeFrame(bytes);
  if (header.ok === true) {
    if (header.result === undefined) throw new Error('malformed response: missing result');
    if (Object.keys(header).length !== 3) throw new Error('malformed response: extra fields');
    if (options.expectBody === false && body.length !== 0) {
      throw new Error('malformed response: unexpected trailing bytes');
    }
    return { result: header.result, body };
  }
  if (header.ok === false) {
    if (body.length || Object.keys(header).length !== 3 ||
        typeof header.error !== 'string' || !/^[a-z][a-z0-9_]*$/.test(header.error)) {
      throw new Error('malformed error response');
    }
    const error = new Error(`grant service error: ${header.error}`);
    error.code = header.error;
    throw error;
  }
  throw new Error('malformed response: missing ok');
}

export async function sha256Hex(bytes) {
  const cryptoObject = globalThis.crypto;
  if (!cryptoObject || !cryptoObject.subtle) throw new Error('this browser cannot hash bytes');
  const digest = await cryptoObject.subtle.digest('SHA-256', bytes);
  return Array.from(new Uint8Array(digest), (b) => b.toString(16).padStart(2, '0')).join('');
}

async function postBytes({ endpoint, programIdHex, frame, timeoutMs, fetchImpl, maxResponseBytes, signal }) {
  const programId = hexToBytes32(programIdHex);
  const requestBytes = concatBytes([programId, frame]);
  const fetchFunction = fetchImpl || globalThis.fetch;
  if (typeof fetchFunction !== 'function') throw new Error('no fetch implementation');
  const ctrl = typeof AbortController !== 'undefined' ? new AbortController() : null;
  const onAbort = () => { try { ctrl && ctrl.abort(signal?.reason); } catch { try { ctrl && ctrl.abort(); } catch {} } };
  if (signal) {
    if (signal.aborted) onAbort();
    else if (ctrl) signal.addEventListener('abort', onAbort, { once: true });
  }
  const timer = ctrl ? setTimeout(() => { try { ctrl.abort(new DOMException('The operation timed out.', 'TimeoutError')); } catch { ctrl.abort(); } }, timeoutMs) : null;
  try {
    const res = await fetchFunction(endpoint, {
      method: 'POST',
      headers: { 'Content-Type': 'application/octet-stream' },
      body: requestBytes,
      cache: 'no-store',
      credentials: 'omit',
      redirect: 'error',
      signal: ctrl ? ctrl.signal : (signal || undefined),
    });
    if (res.status !== 200 || !res.body) {
      await res.body?.cancel?.()?.catch?.(() => {});
      const error = new Error('grant service endpoint unavailable');
      error.transport = true;
      throw error;
    }
    const reader = res.body.getReader();
    const parts = [];
    let size = 0;
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      size += value.length;
      if (size > maxResponseBytes) {
        await reader.cancel().catch(() => {});
        const error = new Error('grant service response exceeds limit');
        error.transport = true;
        throw error;
      }
      parts.push(value);
    }
    return concatBytes(parts);
  } catch (error) {
    // Native fetch rejects with the AbortController's reason, including
    // TimeoutError. It is an unknown transport outcome for a mutation.
    if (error && (error.name === 'AbortError' || error.name === 'TimeoutError')) {
      error.transport = true;
      throw error;
    }
    if (error?.transport) throw error;
    const wrapped = new Error('grant service endpoint unreachable');
    wrapped.transport = true;
    throw wrapped;
  } finally {
    if (timer) clearTimeout(timer);
    if (signal && ctrl) signal.removeEventListener('abort', onAbort);
  }
}

// One request/response round trip. Transport failures and malformed responses
// are unknown outcomes for mutations: the caller must not auto-replay.
// A complete busy frame is different: the request was definitively rejected
// without committing the requested mutation. Private staging may have occurred.
// Retry with exponential backoff up to a bounded scheduled-wait budget;
// the caller's abort signal still stops it.
const BUSY_RETRY_BASE_MS = 25;
const BUSY_RETRY_CAP_MS = 500;
const BUSY_RETRY_BUDGET_MS = 30_000;

export async function grantRequest({ endpoint, programIdHex, frame, timeoutMs = 15000,
    maxResponseBytes = 10_000_000_000 + 1024 * 1024, fetchImpl, expectBody, signal }) {
  let busyWaitedMs = 0;
  for (let attempt = 0; ; attempt++) {
    signal?.throwIfAborted();
    // Transport errors occur outside the retry handler: never replay an
    // ambiguous request, even if a fetch implementation uses code "busy".
    const raw = await postBytes({ endpoint, programIdHex, frame, timeoutMs, maxResponseBytes, fetchImpl, signal });
    try {
      return parseResponse(raw, { expectBody: expectBody ?? decodeFrame(frame).header.op === "get" });
    } catch (error) {
      // Only this definitive rejection is safe to retry, for both reads
      // and mutations. An unknown transport outcome is not a busy frame.
      if (error.code === 'busy' && !signal?.aborted) {
        const delay = Math.min(BUSY_RETRY_BASE_MS * 2 ** Math.min(attempt, 10), BUSY_RETRY_CAP_MS);
        if (busyWaitedMs + delay > BUSY_RETRY_BUDGET_MS) throw error;
        busyWaitedMs += delay;
        await new Promise(resolve => setTimeout(resolve, delay));
        continue;
      }
      if (!error.code) {
        const unknown = new Error('grant service response malformed');
        unknown.transport = true;
        throw unknown;
      }
      throw error;
    }
  }
}

// Every specified operation uses this same transport. Higher-level app
// protocols may perform sequences of these calls; there is no app-specific
// program or command. Hash validation is part of acknowledging byte objects.
const OPERATIONS = new Set(['get','head','create','modify','delete','publish','unpublish','list','delegate',
  'inspect','issueToken','revokeToken','revokeGrant','vapid','subscribe',
  'updateSubscription','unsubscribe']);

export async function grantCall(config, header, body = null) {
  if (!header || !OPERATIONS.has(header.op)) throw new Error('unknown grant operation');
  const op = header.op;
  const wireHeader = { v: PROTOCOL_VERSION, ...header };
  wireHeader.v = PROTOCOL_VERSION;
  const frame = encodeFrame(wireHeader, body);
  const reply = await grantRequest({ ...config, frame, expectBody: op === 'get' });
  if (op === 'get' || op === 'create' || op === 'modify') {
    const expected = op === 'get' ? reply.body : decodeFrame(frame).body;
    if (reply.result?.bytes !== expected.length ||
        reply.result?.sha256 !== await sha256Hex(expected)) {
      const error = new Error('grant service object acknowledgement mismatch');
      error.transport = true;
      throw error;
    }
  }
  if ((op === 'publish' || op === 'unpublish') && reply.result !== null) {
    const error = new Error('grant service publication acknowledgement malformed');
    error.transport = true;
    throw error;
  }
  return reply;
}

export async function grantGet({ key, signal, ...config }) {
  return grantCall({ ...config, signal }, { op:'get', key });
}
export async function grantCreate({ token, key, value, ...config }) {
  return grantCall(config, { op:'create', token:requireToken(token), key }, value);
}
export async function grantList({ token, locations, limit, after, ...config }) {
  return grantRequest({ ...config, frame:buildList(token,locations,{limit,after}), expectBody:false });
}
export async function grantHead({ key, ...config }) {
  return grantCall(config, { op:'head', key });
}
export async function grantModify({ token, key, value, ifSha256, ...config }) {
  return grantCall(config, { op:'modify', token:requireToken(token), key, ifSha256 }, value);
}
export async function grantDelete({ token, key, ifSha256, ...config }) {
  return grantCall(config, { op:'delete', token:requireToken(token), key, ifSha256 });
}

export async function grantPublish({ token, key, ifSha256, ...config }) {
  return grantCall(config, { op:'publish', token:requireToken(token), key, ifSha256 });
}
export async function grantUnpublish({ token, key, ...config }) {
  return grantCall(config, { op:'unpublish', token:requireToken(token), key });
}
