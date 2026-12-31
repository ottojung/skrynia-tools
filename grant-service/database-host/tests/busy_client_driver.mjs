// Drive the shared grant client's real busy retry loop against a running
// provider. The provider is held busy by the Python acceptance harness; this
// process performs one ordinary create through the same client code the
// applications use. Each attempt is recorded before the fetch, and the request
// bodies are hashed to prove every repeated request is byte-identical.
import { createHash } from 'node:crypto';
import { appendFileSync, writeFileSync } from 'node:fs';
import { grantCreate } from '../../client/client.mjs';

const [endpoint, programIdHex, token, key, value, attemptsFile, resultFile] =
  process.argv.slice(2);
const bodies = [];
let calls = 0;
const fetchImpl = async (url, options) => {
  calls += 1;
  bodies.push(createHash('sha256').update(options.body).digest('hex'));
  appendFileSync(attemptsFile, `${calls}\n`);
  return fetch(url, options);
};

try {
  const reply = await grantCreate({
    endpoint, programIdHex, token, key, value: Buffer.from(value, 'utf8'), fetchImpl,
  });
  writeFileSync(resultFile, JSON.stringify({
    ok: true, calls, identical: new Set(bodies).size === 1, result: reply.result,
  }));
} catch (error) {
  writeFileSync(resultFile, JSON.stringify({
    ok: false, calls, identical: new Set(bodies).size === 1,
    code: error.code, transport: error.transport, message: error.message,
  }));
  process.exitCode = 1;
}
