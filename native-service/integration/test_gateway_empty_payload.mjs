// Deliberately malformed synthetic P0 descriptor responses to compiled AppGet.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

const mod = new WebAssembly.Module(readFileSync(process.argv[2]));
function run(status, extra) {
  const req = Buffer.concat([Buffer.from([1,7,32,0]),Buffer.alloc(32,0x42),Buffer.from([1,0,0,0,0x6b])]);
  const queue = [...Array.from(req, BigInt), -1n], frame = [], ops = [];
  let output;
  const invoke = (ctx, op, value) => {
    assert.equal(ctx, 0);
    if (op === 0) { assert.ok(queue.length); return queue.shift(); }
    if (op === 1) { frame.push(value); return 0n; }
    assert.equal(op, 2);
    const b = Buffer.from(frame.splice(0)); ops.push(b[0]);
    let reply = Buffer.alloc(4);
    if (b[0] === 1) {
      reply = Buffer.alloc(4 + extra); reply.writeInt32LE(status);
      if (extra) reply[4] = 0xff;
    } else if (b[0] === 2 || b[0] === 4) {
      assert.equal(b.readUInt32LE(1), 5);
    } else {
      assert.equal(b[0], 3); assert.equal(b.readUInt32LE(1), 1);
      output = b.subarray(9); assert.equal(b.readUInt32LE(5), output.length);
      reply.writeInt32LE(output.length);
    }
    queue.push(...Array.from(reply, BigInt), -1n);
    return 0n;
  };
  new WebAssembly.Instance(mod,{p0:{invoke}}).exports._start();
  assert.equal(queue.length, 0);
  return {ops, output:output.toString('hex')};
}
assert.deepEqual(run(-8,0), {ops:[1,3],output:'01010100000008'});
assert.deepEqual(run(-2,0), {ops:[1,3],output:'01010100000007'});
assert.deepEqual(run(5,0), {ops:[1,2,4,3],output:'010000000000'});
assert.deepEqual(run(-8,1), {ops:[1,3],output:'01010100000007'});
assert.deepEqual(run(5,1), {ops:[1,3],output:'01010100000007'});
for (const handle of [0,1]) {
  assert.deepEqual(run(handle,0), {ops:[1,3],output:'01010100000007'});
}
console.log('PASS compiled P1 scalar-only reply payload validation');
