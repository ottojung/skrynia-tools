// Exercise the shipped helper as a process, not an equivalent mock encoder.
import test from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import {spawn} from 'node:child_process';
import {mkdtemp, rm, writeFile, chmod} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join, resolve} from 'node:path';
import {createHash} from 'node:crypto';

const credential = 'ab'.repeat(32);
const rel = 'apps/admin-v3/index.html';
const release = 'cd'.repeat(32);
const bytes = Buffer.from('disposable publication artifact');
const hash = createHash('sha256').update(bytes).digest('hex');

async function fixture(t, mode) {
  const root = await mkdtemp(join(tmpdir(), 'publication-helper-test-'));
  t.after(() => rm(root, {recursive:true, force:true}));
  const token = join(root, 'token.hex'), source = join(root, 'artifact');
  await writeFile(token, credential + '\n', {mode:0o600});
  await writeFile(source, bytes, {mode:0o600});
  const frames = [];
  const server = http.createServer(async (req, res) => {
    const parts = [];
    for await (const chunk of req) parts.push(chunk);
    frames.push({method:req.method, url:req.url, bytes:Buffer.concat(parts)});
    if (mode === 'incomplete') {
      res.writeHead(200, {'Content-Length':8});
      res.write(Buffer.alloc(4), () => res.destroy());
    } else if (mode === 'overlong-open') {
      res.writeHead(200);
      res.write(Buffer.alloc(5));
      // Deliberately leave the response open. The helper must close it.
    } else {
      const reply = Buffer.alloc(mode === 'overlong' ? 5 : 4);
      if (mode === 'rejected') reply.writeInt32LE(-3);
      res.writeHead(mode === 'http-error' ? 502 : 200, {'Content-Length':reply.length});
      res.end(reply);
    }
  });
  await new Promise(r => server.listen(0, '127.0.0.1', r));
  t.after(() => new Promise(r => { server.close(r); server.closeAllConnections(); }));
  const endpoint = 'http://127.0.0.1:' + server.address().port + '/';
  async function run(action='publish') {
    const child = spawn(process.execPath, [resolve('bootstrap/native-publish.mjs')], {
      env:{...process.env, SKRYNIA_PUBLICATION_URL:endpoint,
        SKRYNIA_PUBLICATION_TOKEN_FILE:token, SKRYNIA_ARTIFACT_ROOT:root,
        SKRYNIA_NGINX_ROOT:root},
      stdio:['pipe','pipe','pipe'], timeout:5000,
    });
    let out='', err='';
    child.stdout.on('data', c => {out += c});
    child.stderr.on('data', c => {err += c});
    child.stdin.end(JSON.stringify({action, app:'admin-v3', release,
      files:[{rel, abs:source, sha256:hash}]}));
    const status = await new Promise((r,j) => {
      child.once('error',j); child.once('close',r);
    });
    assert.ok(!out.includes(credential) && !err.includes(credential));
    return {status,out,err};
  }
  return {run,frames,token};
}

test('complete zero reply confirms exact independent publication frame', async t => {
  const {run,frames} = await fixture(t,'ok');
  for (const [action,op] of [['publish',1],['unpublish',2]]) {
    const result = await run(action);
    assert.equal(result.status,0);
    assert.deepEqual(JSON.parse(result.out), {ok:true,release,action});
    const frame = frames.at(-1);
    const path = Buffer.from(rel), len = Buffer.alloc(4);
    len.writeUInt32LE(path.length);
    assert.deepEqual(frame,{method:'POST',url:'/',bytes:Buffer.concat([
      Buffer.from([1]),Buffer.from(credential,'hex'),Buffer.from([op]),len,path])});
  }
  assert.equal(frames.length,2);
});
for (const mode of ['incomplete','overlong','overlong-open','rejected','http-error']) {
  test(mode + ' cannot confirm a mutation or cause replay',async t => {
    const {run,frames} = await fixture(t,mode);
    const result = await run();
    assert.equal(result.status,1);
    assert.equal(result.out,'');
    assert.match(result.err,/failed closed/);
    assert.equal(frames.length,1);
  });
}
test('unsafe credential file never reaches the publication instance',async t => {
  const {run,frames,token} = await fixture(t,'ok');
  await chmod(token,0o644);
  assert.equal((await run()).status,1);
  assert.equal(frames.length,0);
});
