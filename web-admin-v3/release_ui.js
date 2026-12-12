// Browser wiring for cooperative release management. Every operation below is
// an ordinary shared grant request; credentials stay in the existing fields.
import {createGrantClient} from './grant.js';
import {selectedInstallPath} from './grant_install.js';
import {
  activateRelease, assertReleaseSelection, installBootstrap, installRelease, listReadyReleases,
} from './release.js';

const $ = id => document.getElementById(id);
const status = (id, message) => { $(id).textContent = message; };
const report = (id, value) => { $(id).textContent = JSON.stringify(value, null, 2); };
const failure = error => (error && error.code ? error.code + ': ' : '') + (error && error.message ? error.message : 'unknown failure');

function client(bound = selection()) {
  return createGrantClient({endpoint: bound.endpoint, programId: bound.programId});
}

function token() {
  const value = $('grant-user').value;
  if (!value) throw Object.assign(Error('A grant user token is required'), {code: 'invalid_input'});
  return value;
}

function app() {
  const value = $('release-app').value.trim();
  if (!value) throw Object.assign(Error('An application name is required'), {code: 'invalid_input'});
  return value;
}

async function selectedFiles() {
  const flat = [...$('release-files').files];
  const directory = [...$('release-directory').files];
  if (flat.length && directory.length) {
    throw Object.assign(Error('Choose files or a directory, not both'), {code: 'invalid_input'});
  }
  const files = [];
  for (const file of directory.length ? directory : flat) {
    if (file.size > 10_000_000_000) throw Error('Object exceeds 10 GB: ' + file.name);
    files.push({
      rel: selectedInstallPath(file, directory.length > 0),
      bytes: new Uint8Array(await file.arrayBuffer()),
    });
  }
  if (files.length === 0) throw Object.assign(Error('Select at least one release file'), {code: 'invalid_input'});
  return files;
}

$('release-install-form').addEventListener('submit', async event => {
  event.preventDefault();
  status('release-status', 'Installing…');
  $('release-report').textContent = '';
  try {
    const result = await installRelease(client(), {
      app: app(),
      release: $('release-id').value.trim(),
      token: token(),
      allowSealedVerify: $('release-verify-sealed').checked,
      files: await selectedFiles(),
      onStep: (step, key) => status('release-status', step + ' ' + key),
    });
    status('release-status', result.verified ? 'Sealed release verified.' : 'Release sealed and assets published.');
    report('release-report', result);
  } catch (error) {
    status('release-status', failure(error));
  }
});

function selection() {
  return {
    app: $('release-app').value.trim(),
    endpoint: $('grant-endpoint').value.trim(),
    programId: $('grant-program').value.trim(),
  };
}

async function activate(id, bound, targetApp) {
  status('release-active-status', 'Activating…');
  $('release-active-report').textContent = '';
  try {
    const current = selection();
    if (bound) assertReleaseSelection(bound, current);
    // No list traversal here: activation stays a constant number of requests.
    const result = await activateRelease(client(current), {app: targetApp ?? app(), release: id, token: token()});
    status('release-active-status', result.changed ? 'Active release changed.' : 'Active publication confirmed.');
    report('release-active-report', result);
  } catch (error) {
    status('release-active-status', failure(error));
  }
}

$('release-activate-form').addEventListener('submit', async event => {
  event.preventDefault();
  await activate($('release-activate-id').value.trim(), null);
});

function versionRow(entry, bound) {
  const row = document.createElement('div');
  const label = document.createElement('span');
  label.textContent = entry.marker
    ? entry.app + ' / ' + entry.release + ' (' + entry.marker.files + ' files, manifest ' + entry.marker.manifest + ')'
    : entry.app + ' / ' + entry.release + ' (unreadable ready marker: ' + entry.error + ')';
  row.append(label);
  const button = document.createElement('button');
  button.type = 'button';
  button.textContent = 'Activate';
  button.disabled = !entry.marker;
  button.addEventListener('click', () => activate(entry.release, bound, entry.app));
  row.append(button);
  return row;
}

let listingGeneration = 0;
async function refreshVersions() {
  const generation = ++listingGeneration;
  const host = $('release-versions');
  host.replaceChildren();
  status('release-active-status', 'Listing…');
  try {
    const bound = selection();
    const entries = await listReadyReleases(client(bound), {app: bound.app, token: token()});
    if (generation !== listingGeneration) return;
    assertReleaseSelection(bound, selection());
    if (entries.length === 0) host.textContent = 'No ready releases.';
    for (const entry of entries) host.append(versionRow(entry, bound));
    status('release-active-status', entries.length + ' ready release(s).');
  } catch (error) {
    if (generation === listingGeneration) status('release-active-status', failure(error));
  }
}

$('release-refresh').addEventListener('click', refreshVersions);

$('release-bootstrap-form').addEventListener('submit', async event => {
  event.preventDefault();
  status('release-bootstrap-status', 'Installing…');
  $('release-bootstrap-report').textContent = '';
  try {
    const bound = selection();
    const target = app();
    const grantToken = token();
    const htmlReply = await fetch('./app_bootstrap.html', {cache: 'no-store'});
    if (!htmlReply.ok) throw Error('bootstrap HTML unavailable (HTTP ' + htmlReply.status + ')');
    const scriptReply = await fetch('./app_bootstrap.js', {cache: 'no-store'});
    if (!scriptReply.ok) throw Error('bootstrap script unavailable (HTTP ' + scriptReply.status + ')');
    const html = await htmlReply.text();
    const script = await scriptReply.text();
    assertReleaseSelection(bound, selection());
    const result = await installBootstrap(client(bound), {app: target, token: grantToken, html, script});
    status('release-bootstrap-status', 'Stable bootstrap installed or verified.');
    report('release-bootstrap-report', result);
  } catch (error) {
    status('release-bootstrap-status', failure(error));
  }
});
