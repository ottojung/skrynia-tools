// Stable application entry. Resolves the active immutable release through the
// ordinary public active pointer, then redirects once. It carries no token and
// performs no grant mutation.
const SAFE_RELEASE = /^(?:[0-9a-f]{40}|[0-9a-f]{64}|[A-Za-z0-9_-][A-Za-z0-9_.-]{0,127})$/;
const status = document.getElementById('skrynia-bootstrap-status');

function fail(message) {
  if (status) status.textContent = message;
}

async function main() {
  // A release page (or any nested asset) must never redirect back into itself.
  if (location.pathname.startsWith('/releases/')) return;
  try {
    const response = await fetch('/active.json', {
      cache: 'no-store', credentials: 'omit', redirect: 'error',
    });
    if (!response.ok) throw Error('active pointer unavailable (HTTP ' + response.status + ')');
    const text = await response.text();
    if (text.length > 4096) throw Error('active pointer is too large');
    let pointer;
    try { pointer = JSON.parse(text); } catch { throw Error('active pointer is not JSON'); }
    if (!pointer || typeof pointer !== 'object' || Array.isArray(pointer)
        || Object.keys(pointer).length !== 1
        || typeof pointer.release !== 'string' || !SAFE_RELEASE.test(pointer.release)) {
      throw Error('active pointer must be exactly {release: ID}');
    }
    const root = location.pathname === '/' || location.pathname === '';
    const target = '/releases/' + pointer.release
      + (root ? '/index.html' : location.pathname)
      + location.search + location.hash;
    if (target === location.pathname + location.search + location.hash) return;
    location.replace(target);
  } catch (error) {
    fail('Cannot open the application: ' + (error && error.message ? error.message : 'unknown error'));
  }
}

main();
