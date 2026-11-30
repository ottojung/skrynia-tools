// Adversarial synthetic P0 import, using the actual compiled ordinary service.
// No real filesystem, HTTP, or mutation effects beyond this fixture's trace.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const mod = new WebAssembly.Module(readFileSync(process.argv[2]));
assert.deepEqual(WebAssembly.Module.imports(mod), [{module:'p0', name:'invoke', kind:'function'}]);

function run(input, badReply = null) {
  const queue = [...input, -1n], frame = [], writes = [], ops = [];
  const invoke = (ctx, op, value) => {
    assert.equal(ctx, 0);
    ops.push(op);
    if (op === 0) { assert.ok(queue.length, 'extra GET'); return queue.shift(); }
    if (op === 1) { assert.ok(value >= 0 && value <= 255); frame.push(value); return 0n; }
    assert.equal(op, 2);
    const b = Buffer.from(frame.splice(0));
    assert.equal(b[0], 3); assert.equal(b.readUInt32LE(1), 1);
    const n = b.readUInt32LE(5); assert.equal(b.length, 9 + n);
    writes.push(b.subarray(9).toString('hex'));
    const reply = Buffer.alloc(4); reply.writeInt32LE(n);
    queue.push(...Array.from(reply, BigInt), -1n);
    if (badReply !== null) queue[0] = badReply < 0 ? badReply : queue[0] + badReply;
    return 0n;
  };
  let trapped = false;
  try { new WebAssembly.Instance(mod, {p0:{invoke}}).exports._start(); }
  catch (e) { if (!(e instanceof WebAssembly.RuntimeError)) throw e; trapped = true; }
  return {trapped, writes, ops, remaining:queue.length};
}

for (const input of [[], [255n]]) {
  const result = run(input);
  assert.equal(result.trapped, false);
  assert.deepEqual(result.writes, ['01010100000001']);
  assert.equal(result.remaining, 0);
}
for (const scalar of [256n, 511n, 4294967296n, -77n, -2147483648n, -4294967296n, -4294967304n]) {
  assert.deepEqual(run([scalar,1n]), {trapped:true, writes:[], ops:[0], remaining:2}, 'input '+scalar);
}
for (const scalar of [256n, -77n, -4294967296n, -4294967304n]) {
  const result = run([255n], scalar);
  assert.equal(result.trapped, true, 'write reply '+scalar);
  assert.deepEqual(result.writes, ['01010100000001']);
  assert.equal(result.ops.filter(op=>op===2).length, 1);
  assert.equal(result.remaining, 4);
}
console.log('PASS compiled P1 gateway scalar validation, EOF and no replay');
