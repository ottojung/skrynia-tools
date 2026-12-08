// Real browser operator lifecycle through published assets and compiled WASM.
// All credentials, programs and filesystem state are disposable.
import assert from 'node:assert/strict';
import {readFile, readdir, stat} from 'node:fs/promises';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
const sha = b => createHash('sha256').update(b).digest('hex');
const PENDING = 'skrynia-v3-program-management-pending';

export async function exerciseManagementPage({
  page, origin, repository, managerId, credential, echo, managementWasm, rec,
}) {
  const url = origin + '/apps/admin-v3/program_management.html';
  const path = id => join(repository, id + '.wasm');
  const count = async () => (await readdir(repository)).filter(n => n.endsWith('.wasm')).length;
  const initial = await count();
  const waitStatus = text => page.waitForFunction(
    want => document.getElementById('manager-result').textContent.includes(want), text);
  const fill = async (op, key, target, wasm) => {
    await page.fill('#manager-id',managerId.toString('hex'));
    await page.fill('#manager-key',key.toString('hex'));
    await page.selectOption('#manager-op',op);
    if (target) await page.fill('#target-id',target);
    if (wasm) await page.setInputFiles('#module-file',{
      name:'fixture.wasm',mimeType:'application/wasm',buffer:wasm,
    });
    if (op !== 'create') page.once('dialog',d=>d.accept());
    await page.click('#manager-submit');
  };
  const invoke = async (id,payload) => {
    const r = await fetch(origin+'/_skrynia/',{
      method:'POST',headers:{'Content-Type':'application/octet-stream'},
      body:Buffer.concat([Buffer.from(id,'hex'),payload]),redirect:'error',
    });
    return {status:r.status,bytes:Buffer.from(await r.arrayBuffer())};
  };
  const pending = () => page.evaluate(key => sessionStorage.getItem(key),PENDING);

  await page.goto(url,{waitUntil:'load'});
  rec('management-page-served',await page.locator('#manager-form').isVisible());
  await fill('create',Buffer.alloc(32),null,echo);
  await waitStatus('Management credential rejected');
  rec('management-unauthorized-no-mutation',await count()===initial && await pending()===null);

  await fill('create',credential,null,echo);
  await waitStatus('Created program:');
  const id = (await page.locator('#manager-result').textContent()).split(': ').at(-1);
  assert.match(id,/^[0-9a-f]{64}$/);
  rec('management-create-authoritative-bytes',await count()===initial+1 &&
    sha(await readFile(path(id)))===sha(echo) && await pending()===null);
  // This echo fixture forwards the caller bytes to P0's callback queue.
  // Use a complete generic WRITE frame targeting the output descriptor.
  const payload=Buffer.from([0,17,255,42]), frame=Buffer.alloc(9);
  frame[0]=3;frame.writeUInt32LE(1,1);frame.writeUInt32LE(payload.length,5);
  const echoed=await invoke(id,Buffer.concat([frame,payload]));
  rec('management-created-id-executable',echoed.status===200&&echoed.bytes.equals(payload));

  await fill('modify',credential,id,managementWasm);
  await waitStatus('Operation confirmed.');
  rec('management-replace-authoritative-bytes',sha(await readFile(path(id)))===sha(managementWasm));
  const replaced=await invoke(id,Buffer.concat([Buffer.alloc(32),Buffer.from([2]),Buffer.alloc(32)]));
  rec('management-replaced-id-executable',replaced.status===200&&replaced.bytes.length===4&&
    replaced.bytes.readInt32LE(0)===-100);

  // The actual kernel commits deletion. The browser sees only a lost reply.
  let dropped=0;
  const routeUrl=origin+'/_skrynia/';
  await page.route(routeUrl,async route=>{
    const response=await route.fetch();
    const body=await response.body();
    assert.equal(response.status(),200);
    assert.equal(body.length,4);
    assert.equal(body.readInt32LE(0),0);
    dropped++;
    await route.abort('failed');
  });
  await fill('delete',credential,id,null);
  await waitStatus('outcome unknown');
  await page.unroute(routeUrl);
  const missing=await stat(path(id)).then(()=>false,e=>e.code==='ENOENT');
  rec('management-delete-committed-lost-reply',dropped===1 && missing &&
    await count()===initial && await pending()==='1');
  rec('management-deleted-id-rejected',(await invoke(id,Buffer.alloc(0))).status!==200);
  await page.reload({waitUntil:'load'});
  rec('management-reload-keeps-reconciliation-guard',
    await page.locator('#manager-submit').isDisabled() &&
    await page.locator('#manager-reconciled').isVisible());
  await page.click('#manager-reconciled');
  rec('management-explicit-reconciliation-clears-guard',await pending()===null &&
    await page.locator('#manager-submit').isEnabled());
}
