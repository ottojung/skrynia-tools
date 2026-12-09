import {createProgramManagement, MAX_CODE} from './program_management.js';
const $ = id => document.getElementById(id);
const form = $('manager-form');
const submit = $('manager-submit');
const result = $('manager-result');
const reconciled = $('manager-reconciled');
let inFlight = false;
const PENDING = 'skrynia-v3-program-management-pending';
let uncertain = false;
let storageUnavailable = false;
try {
  // Only an unresolved-operation bit, never code, credentials or identifiers.
  uncertain = sessionStorage.getItem(PENDING) !== null;
} catch {
  storageUnavailable = true;
}
if (uncertain || storageUnavailable) {
  submit.disabled = true;
  reconciled.hidden = !uncertain;
  result.textContent = storageUnavailable
    ? 'Session storage unavailable; no management requests are permitted.'
    : 'A previous operation may have committed. Reconcile before continuing.';
}

function fields() {
  const op = $('manager-op').value;
  $('target-row').hidden = op === 'create';
  $('target-id').disabled = op === 'create';
  $('target-id').required = op !== 'create';
  $('module-row').hidden = op === 'delete';
  $('module-file').disabled = op === 'delete';
  $('module-file').required = op !== 'delete';
}
$('manager-op').addEventListener('change', fields);
fields();

reconciled.addEventListener('click', () => {
  if (inFlight || !uncertain) return;
  try { sessionStorage.removeItem(PENDING); } catch {
    result.textContent = 'Could not clear the pending operation marker.';
    return;
  }
  uncertain = false;
  reconciled.hidden = true;
  submit.disabled = false;
  result.textContent = 'Reconciliation acknowledged. Ready for a new operation.';
});

form.addEventListener('submit', async event => {
  event.preventDefault();
  if (inFlight || uncertain || storageUnavailable) return;
  const op = $('manager-op').value;
  const manager = $('manager-id').value;
  const target = $('target-id').value;
  if (op !== 'create' && !confirm('Confirm ' + op + ' for program ' + target + '?')) return;
  const key = $('manager-key').value;
  $('manager-key').value = '';
  inFlight = true;
  submit.disabled = true;
  result.textContent = 'Working…';
  let marked = false;
  try {
    const endpoint = new URL('/_skrynia/', location.origin);
    if (endpoint.protocol !== 'https:' &&
        !(endpoint.protocol === 'http:' && ['localhost', '127.0.0.1', '[::1]'].includes(endpoint.hostname))) {
      throw Error('Use a trusted HTTPS admin origin or a disposable loopback origin.');
    }
    const client = createProgramManagement(endpoint.href, manager);
    let code;
    if (op !== 'delete') {
      const file = $('module-file').files[0];
      if (!file || file.size > MAX_CODE) throw Error('Select a WASM file within the repository size limit.');
      code = new Uint8Array(await file.arrayBuffer());
    }
    // Persist the pending bit before fetch starts. Reload or navigation may
    // discard an acknowledgment; the next page must not allow blind replay.
    try { sessionStorage.setItem(PENDING, '1'); } catch {
      throw Error('Cannot record pending operation; no request was sent.');
    }
    marked = true;
    const id = await client[op](key, ...(op === 'create' ? [code] : op === 'modify' ? [target, code] : [target]));
    result.textContent = op === 'create' ? 'Created program: ' + id : 'Operation confirmed.';
    try { sessionStorage.removeItem(PENDING); } catch {
      uncertain = true;
      reconciled.hidden = false;
      result.textContent += ' Pending marker could not be cleared; reconcile before continuing.';
    }
  } catch (error) {
    uncertain = error?.code === 'uncertain';
    if (marked && !uncertain) {
      try { sessionStorage.removeItem(PENDING); } catch { uncertain = true; }
    }
    reconciled.hidden = !uncertain;
    result.textContent = error?.message || 'Management operation failed.';
  } finally {
    inFlight = false;
    submit.disabled = uncertain;
  }
});
