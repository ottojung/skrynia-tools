import assert from 'node:assert/strict';

const nodes = new Map();
for (const id of ['manager-form','manager-id','manager-key','manager-op','target-id','target-row',
  'module-file','module-row','manager-submit','manager-result','manager-reconciled']) {
  nodes.set(id, {value:'', hidden:false, disabled:false, textContent:'', handlers:{},
    addEventListener(name, fn) { this.handlers[name] = fn; }});
}
const $ = id => nodes.get(id);
$('manager-id').value = '10'.repeat(32);
$('manager-key').value = '20'.repeat(32);
$('manager-op').value = 'delete';
$('target-id').value = '30'.repeat(32);
globalThis.document = {getElementById:$};
globalThis.location = {origin:'https://admin.example.test'};
const storage = new Map();
let refuseStorage = false;
globalThis.sessionStorage = {
  getItem: key => storage.get(key) ?? null,
  setItem(key, value) {
    if (refuseStorage) throw Error('unavailable');
    storage.set(key, value);
  },
  removeItem(key) { storage.delete(key); },
};
let confirmResult = false;
globalThis.confirm = () => confirmResult;
let calls = 0, reject, response;
globalThis.fetch = async (url, init) => {
  calls++;
  assert.equal(url, 'https://admin.example.test/_skrynia/');
  assert.equal($('manager-key').value, '');
  assert.equal(init.body.length, 97);
  return new Promise((res, rej) => { response = res; reject = rej; });
};
await import('../../../web-admin-v3/program_management_ui.js');
const submit = () => $('manager-form').handlers.submit({preventDefault() {}});
assert.equal($('module-file').disabled, true);
await submit();
assert.equal(calls, 0, 'destructive operation requires confirmation');
confirmResult = true;
$('manager-id').value = 'invalid';
await submit();
assert.equal(calls,0,'invalid manager ID never reaches transport');
assert.equal(storage.size,0);
$('manager-id').value = '10'.repeat(32);
$('manager-key').value = '20'.repeat(32);
refuseStorage = true;
await submit();
assert.equal(calls,0,'cannot start a mutation without a pending marker');
refuseStorage = false;
$('manager-key').value = '20'.repeat(32);
const pending = submit();
assert.equal(calls, 1);
assert.deepEqual([...storage.values()], ['1']);
assert.equal($('manager-submit').disabled, true);
await submit();
assert.equal(calls, 1, 'double submit blocked');
reject(Error('private detail'));
await pending;
assert.equal($('manager-submit').disabled, true);
assert.equal($('manager-reconciled').hidden, false);
assert.match($('manager-result').textContent, /unknown/);
assert.doesNotMatch($('manager-result').textContent, /private detail/);
await submit();
assert.equal(calls, 1, 'ambiguous operation blocked until explicit reconciliation');
assert.deepEqual([...storage.values()], ['1']);
await import('../../../web-admin-v3/program_management_ui.js?reload=1');
assert.equal($('manager-submit').disabled,true,'reload preserves unresolved mutation');
await submit();
assert.equal(calls,1);
$('manager-reconciled').handlers.click();
assert.equal(storage.size,0);
assert.equal($('manager-submit').disabled, false);
$('manager-key').value = '20'.repeat(32);
const retry = submit();
response({status:200, arrayBuffer:async()=>new ArrayBuffer(4)});
await retry;
assert.equal(calls, 2);
assert.equal($('manager-result').textContent, 'Operation confirmed.');
assert.equal(storage.size,0,'definitive success clears pending flag');
assert.equal($('manager-submit').disabled, false);
console.log('Management UI confirms destructive operations and guards concurrent/unknown outcomes');
