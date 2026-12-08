// This adapter speaks to an ordinary management program, not to Program 0's
// execution interface. Neither the credential nor code is stored by the UI.
import {createProgramPostTransport} from './binary_transport.js';

export const MAX_CODE = 2_096_000;
const HEADER = [0, 97, 115, 109, 1, 0, 0, 0];
const hex = bytes => Array.from(bytes, b => b.toString(16).padStart(2, '0')).join('');
const failure = (code, message) => Object.assign(Error(message), {code});
function bytes32(value, label) {
  if (typeof value !== 'string' || !/^[0-9a-f]{64}$/.test(value)) {
    throw failure('invalid_input', label + ' must be 64 lowercase hex digits');
  }
  return Uint8Array.from(value.match(/../g), part => parseInt(part, 16));
}
function wasm(code) {
  if (!(code instanceof Uint8Array) || code.length > MAX_CODE ||
      !HEADER.every((b, i) => code[i] === b)) {
    throw failure('invalid_input', 'Select a WebAssembly module within the repository size limit');
  }
  return code;
}
function unknown() {
  return failure('uncertain', 'Management outcome unknown. Reconcile before another mutation.');
}

const REJECTIONS = new Map([
  [-100, ['denied', 'Management credential rejected']],
  [-101, ['invalid_input', 'Invalid management request']],
  [-102, ['missing', 'Program does not exist']],
  [-103, ['busy', 'Repository busy; no mutation performed']],
  [-105, ['collision', 'Could not allocate a fresh program ID']],
]);

export function createProgramManagement(endpoint, managerId, fetchImpl = globalThis.fetch) {
  const transport = createProgramPostTransport(endpoint, managerId, fetchImpl);
  async function mutate(op, credential, id, code) {
    const target = op === 0 ? new Uint8Array() : bytes32(id, 'Target ID');
    const module = op === 2 ? new Uint8Array() : wasm(code);
    const key = bytes32(credential, 'Management credential');
    const frame = new Uint8Array(33 + target.length + module.length);
    frame.set(key);
    key.fill(0);
    frame[32] = op;
    frame.set(target, 33);
    frame.set(module, 33 + target.length);
    let raw;
    try {
      raw = await transport.post(frame);
    } catch {
      // HTTP errors, lost response bodies, and network errors may occur after
      // the operation committed. Do not expose a response body or replay.
      throw unknown();
    } finally {
      frame.fill(0);
    }
    if (raw.length < 4) throw unknown();
    const status = new DataView(raw.buffer, raw.byteOffset, raw.byteLength).getInt32(0, true);
    if (status === 0 && raw.length === (op === 0 ? 36 : 4)) {
      return op === 0 ? hex(raw.subarray(4)) : undefined;
    }
    const rejected = raw.length === 4 && REJECTIONS.get(status);
    if (rejected) throw failure(...rejected);
    throw unknown();
  }
  return {
    create: (credential, code) => mutate(0, credential, null, code),
    modify: (credential, id, code) => mutate(1, credential, id, code),
    delete: (credential, id) => mutate(2, credential, id),
  };
}
