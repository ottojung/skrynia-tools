// Generic HTTP transport and public Program 0 invocation framing.
// Program IDs are routing names, not credentials. Application-level
// credentials are carried only by the selected program's own protocol.
const MAX_FRAME = 16 * 1024 * 1024;
const unknown = () => Object.assign(Error('Endpoint request failed; outcome unknown'), {
  code: 'transport_unknown',
});

function endpointUrl(endpoint) {
  if (typeof endpoint !== 'string' || !/^https?:\/\//.test(endpoint)) {
    throw Error('A valid HTTP endpoint is required');
  }
  let url;
  try { url = new URL(endpoint); } catch { throw Error('A valid HTTP endpoint is required'); }
  if (!['http:', 'https:'].includes(url.protocol) ||
      url.username || url.password || url.search || url.hash ||
      endpoint.includes('?') || endpoint.includes('#')) {
    throw Error('Endpoint must not contain credentials, query or fragment');
  }
  return url.href;
}

async function readBounded(response, maxFrame) {
  // The browser fetch Response always has a ReadableStream or a null body.
  // A minimal injected test transport may instead supply arrayBuffer().
  if (!response.body?.getReader) {
    const bytes = new Uint8Array(await response.arrayBuffer());
    if (bytes.length > maxFrame) throw unknown();
    return bytes;
  }
  const reader = response.body.getReader();
  const parts = [];
  let total = 0;
  try {
    while (true) {
      const {done, value} = await reader.read();
      if (done) break;
      if (!(value instanceof Uint8Array) || value.length > maxFrame - total) {
        // Do not drain an unbounded response or wait for its sender to finish.
        void reader.cancel().catch(() => {});
        throw unknown();
      }
      total += value.length;
      parts.push(value);
    }
    const bytes = new Uint8Array(total);
    let at = 0;
    for (const part of parts) {
      bytes.set(part, at);
      at += part.length;
    }
    return bytes;
  } finally {
    reader.releaseLock();
  }
}

export function createBinaryPostTransport(endpoint, fetchImpl = globalThis.fetch, maxFrame = MAX_FRAME) {
  const url = endpointUrl(endpoint);
  if (typeof fetchImpl !== 'function') {
    throw Error('Fetch capability is required');
  }
  return {
    endpoint: url,
    async post(bytes) {
      if (!(bytes instanceof Uint8Array)) bytes = new Uint8Array(bytes);
      if (bytes.length > maxFrame) {
        throw Object.assign(Error('Invocation request too large'), {code: 'invalid_input'});
      }
      let response;
      try {
        response = await fetchImpl(url, {
          method: 'POST',
          cache: 'no-store',
          credentials: 'omit',
          redirect: 'error',
          headers: {'Content-Type': 'application/octet-stream'},
          body: bytes,
        });
      } catch {
        throw unknown();
      }
      if (response.status !== 200) {
        if (response.body?.cancel) void response.body.cancel().catch(() => {});
        throw Object.assign(Error('Unexpected endpoint response (HTTP ' + response.status + ')'), {
          code: 'rejected',
          status: response.status,
        });
      }
      try { return await readBounded(response, maxFrame); } catch { throw unknown(); }
    },
  };
}

// No opcode, version, authorization or transport metadata in the P0 prefix.
export function createProgramPostTransport(endpoint, programId, fetchImpl = globalThis.fetch, maxFrame = MAX_FRAME) {
  if (typeof programId !== 'string' || !/^[0-9a-f]{64}$/.test(programId)) {
    throw Object.assign(Error('A 32-byte hexadecimal program ID is required'), {code: 'invalid_input'});
  }
  const id = Uint8Array.from(programId.match(/../g), part => parseInt(part, 16));
  const transport = createBinaryPostTransport(endpoint, fetchImpl, maxFrame);
  return {
    endpoint: transport.endpoint,
    async post(bytes) {
      const payload = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
      if (payload.length > maxFrame - id.length) {
        throw Object.assign(Error('Invocation request too large'), {code: 'invalid_input'});
      }
      const frame = new Uint8Array(id.length + payload.length);
      frame.set(id);
      frame.set(payload, id.length);
      return transport.post(frame);
    },
  };
}

export function createFailClosedNativeProtocol(reason = 'Native Program 0 protocol not frozen') {
  return {
    kind: 'native-protocol-unavailable',
    async request() {
      throw Object.assign(Error(reason), {code: 'protocol_not_frozen'});
    },
  };
}
