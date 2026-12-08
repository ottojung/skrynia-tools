// Generic HTTP transport and public Program 0 invocation framing.
// Program IDs are routing names, not credentials. Application-level
// credentials are carried only by the selected program's own protocol.
export function createBinaryPostTransport(endpoint, fetchImpl = globalThis.fetch) {
  if (typeof endpoint !== 'string' || !/^https?:\/\//.test(endpoint)) {
    throw Error('A valid HTTP endpoint is required');
  }
  if (typeof fetchImpl !== 'function') {
    throw Error('Fetch capability is required');
  }
  const url = endpoint;
  return {
    endpoint: url,
    async post(bytes) {
      if (!(bytes instanceof Uint8Array)) bytes = new Uint8Array(bytes);
      let response;
      try {
        response = await fetchImpl(url, {
          method: 'POST',
          cache: 'no-store',
          redirect: 'error',
          headers: {'Content-Type': 'application/octet-stream'},
          body: bytes,
        });
      } catch {
        throw Object.assign(Error('Endpoint request failed; outcome unknown'), {
          code: 'transport_unknown',
        });
      }
      const body = new Uint8Array(await response.arrayBuffer());
      if (response.status !== 200) {
        throw Object.assign(Error('Unexpected endpoint response (HTTP ' + response.status + ')'), {
          code: 'rejected',
          status: response.status,
          body,
        });
      }
      return body;
    },
  };
}

// No opcode, version, authorization or transport metadata in the P0 prefix.
export function createProgramPostTransport(endpoint, programId, fetchImpl = globalThis.fetch) {
  if (typeof programId !== 'string' || !/^[0-9a-f]{64}$/.test(programId)) {
    throw Object.assign(Error('A 32-byte hexadecimal program ID is required'), {code: 'invalid_input'});
  }
  const id = Uint8Array.from(programId.match(/../g), part => parseInt(part, 16));
  const transport = createBinaryPostTransport(endpoint, fetchImpl);
  return {
    endpoint: transport.endpoint,
    async post(bytes) {
      const payload = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
      if (payload.length > 16 * 1024 * 1024 - id.length) {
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
