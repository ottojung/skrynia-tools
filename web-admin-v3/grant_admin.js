import {createGrantClient, grantHeaders} from './grant.js';
import {installFiles, selectedInstallPath} from './grant_install.js';

const $ = id => document.getElementById(id);
const status = msg => { $('grant-status').textContent = msg; };
const view = $('grant-view');
const download = $('grant-download');

function showResult(result, body) {
  view.textContent = JSON.stringify(result, null, 2);
  if (body && body.length > 0) {
    const blob = new Blob([body], {type: 'application/octet-stream'});
    if (download.href.startsWith('blob:')) URL.revokeObjectURL(download.href);
    download.href = URL.createObjectURL(blob);
    download.hidden = false;
  } else {
    download.hidden = true;
  }
}

async function readBody() {
  const files = $('grant-file').files;
  if (!files || files.length === 0) return new Uint8Array();
  if (files[0].size > 10_000_000_000) throw Error('Object exceeds 10 GB');
  return new Uint8Array(await files[0].arrayBuffer());
}

function unsigned(value, fallback) {
  if (value === '') return fallback;
  const parsed = Number(value);
  if (!Number.isSafeInteger(parsed) || parsed < 1) throw Error('Positive integer required');
  return parsed;
}

$('grant-form').addEventListener('submit', async event => {
  event.preventDefault();
  status('Running…');
  view.textContent = '';
  download.hidden = true;
  try {
    const client = createGrantClient({
      endpoint: $('grant-endpoint').value.trim(),
      programId: $('grant-program').value.trim(),
    });
    const user = $('grant-user').value;
    const issuer = $('grant-issuer').value;
    const op = $('grant-op').value;
    const key = $('grant-key').value.trim();
    const locations = $('grant-locations').value.trim();
    const id = $('grant-id').value.trim();
    const body = ['create', 'modify'].includes(op) ? await readBody() : new Uint8Array();
    const expect = $('grant-expect').value.trim() || undefined;
    let header;
    let payload = body;
    switch (op) {
      case 'get': [header, payload] = grantHeaders.get(key); break;
      case 'head': [header, payload] = grantHeaders.head(key); break;
      case 'create': [header, payload] = grantHeaders.create(user, key, body); break;
      case 'modify': [header, payload] = grantHeaders.modify(user, key, expect, body); break;
      case 'delete': [header, payload] = grantHeaders.remove(user, key, expect); break;
      case 'publish': [header, payload] = grantHeaders.publish(user, key, expect); break;
      case 'unpublish': [header, payload] = grantHeaders.unpublish(user, key); break;
      case 'list': {
        const limit = $('grant-limit').value.trim() === '' ? 1000 : unsigned($('grant-limit').value.trim());
        const after = $('grant-after').value.trim() || undefined;
        [header, payload] = grantHeaders.list(user, locations, limit, after);
        break;
      }
      case 'delegate': {
        const operations = $('grant-operations').value.split(',').map(s => s.trim()).filter(s => s !== '');
        [header, payload] = grantHeaders.delegate(user, locations, operations,
          unsigned($('grant-max-bytes').value.trim()), unsigned($('grant-max-objects').value.trim()));
        break;
      }
      case 'inspect': [header, payload] = grantHeaders.inspect(user, id); break;
      case 'issue-token': [header, payload] = grantHeaders.issueToken(issuer, id); break;
      case 'revoke-token': [header, payload] = grantHeaders.revokeToken(issuer, id, $('grant-user-id').value.trim()); break;
      case 'revoke-grant': [header, payload] = grantHeaders.revokeGrant(issuer, id); break;
      default: throw Error('Unknown operation');
    }
    const needsUser = ['create', 'modify', 'delete', 'publish', 'unpublish', 'list', 'delegate', 'inspect'].includes(op);
    const needsIssuer = ['issue-token', 'revoke-token', 'revoke-grant'].includes(op);
    if (needsUser && !user) throw Object.assign(Error('A grant user token is required'), {code: 'invalid_input'});
    if (needsIssuer && !issuer) throw Object.assign(Error('The exact grant issuer token is required'), {code: 'invalid_input'});
    const {result, body: data} = await client.request(header, payload);
    status('Acknowledged.');
    showResult(result, data);
  } catch (error) {
    status((error && error.code ? error.code + ': ' : '') + (error.message || 'unknown failure'));
  }
});

$('install-form').addEventListener('submit', async event => {
  event.preventDefault();
  const installStatus = $('install-status');
  const report = $('install-report');
  report.textContent = '';
  installStatus.textContent = 'Installing…';
  try {
    const token = $('grant-user').value;
    if (!token) throw Object.assign(Error('A grant user token is required'), {code: 'invalid_input'});
    const files = [];
    const flat = $('install-files').files;
    const directory = $('install-directory').files;
    if (flat.length && directory.length) throw Object.assign(Error('Choose files or a directory, not both'), {code: 'invalid_input'});
    for (const file of directory.length ? directory : flat) {
      if (file.size > 10_000_000_000) throw Error('Object exceeds 10 GB: ' + file.name);
      files.push({rel: selectedInstallPath(file, directory.length > 0), bytes: new Uint8Array(await file.arrayBuffer())});
    }
    if (files.length === 0) throw Object.assign(Error('Select at least one file'), {code: 'invalid_input'});
    const client = createGrantClient({
      endpoint: $('grant-endpoint').value.trim(),
      programId: $('grant-program').value.trim(),
    });
    const result = await installFiles(client, {
      prefix: $('install-prefix').value.trim(),
      token,
      files,
      onStep: (status, key) => { installStatus.textContent = status + ' ' + key; },
    });
    installStatus.textContent = 'Upload complete. No objects were published.';
    report.textContent = JSON.stringify(result, null, 2);
  } catch (error) {
    // Unknown outcomes are never retried here; reconcile authoritative keys first.
    installStatus.textContent = (error && error.code ? error.code + ': ' : '') + (error.message || 'unknown failure');
  }
});
