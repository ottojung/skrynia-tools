// Shared grant-service native frame codec (grant-service/protocol.md, v1).
//
// A frame is: u32 little-endian JSON-header byte length | UTF-8 JSON header
// | raw bytes. Request headers carry {v:1, op, ...}; responses carry
// {v:1, ok:true, result} or {v:1, ok:false, error}. No dependencies; runs in
// browsers and Node.

const VERSION = 1;

function toBytes(value) {
  if (value instanceof Uint8Array) return value;
  if (typeof value === 'string') return new TextEncoder().encode(value);
  throw new Error('frame body must be bytes');
}

export function encodeFrame(header, body) {
  if (!header || typeof header !== 'object' || Array.isArray(header)) {
    throw new Error('frame header must be an object');
  }
  const headerBytes = new TextEncoder().encode(JSON.stringify(header));
  const data = body === undefined || body === null ? new Uint8Array(0) : toBytes(body);
  if (headerBytes.length > 0xffffffff) throw new Error('frame header too large');
  const out = new Uint8Array(4 + headerBytes.length + data.length);
  const view = new DataView(out.buffer, out.byteOffset, out.byteLength);
  view.setUint32(0, headerBytes.length, true);
  out.set(headerBytes, 4);
  out.set(data, 4 + headerBytes.length);
  return out;
}

export function decodeFrame(bytes) {
  const buf = bytes instanceof Uint8Array ? bytes : null;
  if (!buf || buf.length < 4) throw new Error('malformed frame: too short');
  const view = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
  const headerLength = view.getUint32(0, true);
  if (4 + headerLength > buf.length) throw new Error('malformed frame: truncated header');
  let header;
  try {
    header = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(buf.subarray(4, 4 + headerLength)));
  } catch {
    throw new Error('malformed frame: header is not JSON');
  }
  if (!header || typeof header !== 'object' || Array.isArray(header)) {
    throw new Error('malformed frame: header is not an object');
  }
  if (header.v !== VERSION) throw new Error('unsupported frame version');
  return { header, body: buf.subarray(4 + headerLength) };
}
