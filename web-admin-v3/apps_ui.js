import {activationPlan, inspectManifest, loadAllAppStates} from './apps.js';

function el(tag, text, className) {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  if (className) node.className = className;
  return node;
}

function clear(node) {
  node.replaceChildren();
}

function showManifest(viewId, emptyId, manifest) {
  const view = document.getElementById(viewId);
  const empty = document.getElementById(emptyId);
  empty.hidden = true;
  view.hidden = false;
  view.textContent = JSON.stringify(manifest.raw ?? manifest, null, 2);
}

function hideManifest(viewId, emptyId) {
  const view = document.getElementById(viewId);
  const empty = document.getElementById(emptyId);
  view.hidden = true;
  empty.hidden = false;
  view.textContent = '';
}

export function createAppsController({hostId, capabilities, status, onInspectManifest}) {
  const host = document.getElementById(hostId);
  let busy = false;
  // Apps whose last activation returned an untrustworthy response, keyed by a
  // generation token. The write may or may not have committed, so no further
  // CAS is offered until the operator explicitly refreshes authoritative
  // state. The token lets a refresh that began before a newer unknown outcome
  // leave that newer guard intact. No automatic retry.
  const uncertainApps = new Map();
  let guardGeneration = 0;
  // One activation per app at a time. A second click for the same app while
  // its CAS is still in flight must not start an overlapping write. The value
  // is a per-operation owner token: a completed operation's late finally must
  // not release ownership that a newer operation has since acquired.
  const inFlight = new Map();
  // clear() is the lock/session boundary. Invalidate any render already in
  // flight so its late state load cannot repopulate the host after the view
  // was cleared, and so the next refresh is not dropped by a stale busy flag.
  let viewGeneration = 0;
  // Only the latest render may write the host. Concurrent renders (e.g. a
  // double-clicked per-app "Refresh state") must not let a stale response
  // overwrite newer authoritative state.
  let renderGeneration = 0;

  async function render({reconcile = null} = {}) {
    const generation = viewGeneration;
    const myRender = ++renderGeneration;
    const viewStale = () => generation !== viewGeneration;
    const renderStale = () => myRender !== renderGeneration;
    // Reconcile only the named guards that were present when this refresh
    // began. A panel refresh names one app; a public refresh names all apps.
    // An outcome that becomes unknown while the state load is in flight has
    // a new generation and must survive either refresh.
    const reconcileGuards = reconcile ? new Map(uncertainApps) : null;
    if (!capabilities) {
      clear(host);
      host.append(el('p', 'No capability adapter configured.', 'error'));
      return;
    }
    busy = true;
    clear(host);
    host.append(el('p', 'Loading applications and release history…'));
    try {
      const states = await loadAllAppStates(capabilities);
      if (viewStale()) return; // a clear() superseded this render
      // Clear only the guards captured at refresh start, before rendering, so
      // the buttons reflect that reconciliation and any newer guard survives.
      // A concurrent newer render makes this one render-stale; apply guard
      // reconciliation (generation-token checked) but do not overwrite DOM.
      if (reconcileGuards) {
        for (const [name, capturedGeneration] of reconcileGuards) {
          if (reconcile.has(name) && uncertainApps.get(name) === capturedGeneration) {
            uncertainApps.delete(name);
          }
        }
      }
      if (renderStale()) return;
      const fragment = document.createDocumentFragment();
      if (states.length === 0) {
        fragment.append(el('p', 'No applications found.'));
      }
      for (const appState of states) {
        fragment.append(renderApp(appState));
      }
      clear(host);
      host.append(fragment);
      status('Loaded ' + states.length + ' application(s).');
    } catch (error) {
      if (viewStale() || renderStale()) return;
      clear(host);
      host.append(el('p', error.message || 'Failed to load applications', 'error'));
      status('Failed to load applications: ' + (error.message || 'unknown error'));
    } finally {
      if (!viewStale() && !renderStale()) busy = false;
    }
  }

  function renderApp(appState) {
    // Remember the view generation this panel was rendered into. A callback
    // retained from a pre-clear DOM must not submit into the new session even
    // if it is invoked after the lock bumped viewGeneration.
    const panelGeneration = viewGeneration;
    const panel = el('section', undefined, 'app-panel');
    const title = el('h3', appState.name + ' — ' + appState.versions.length + ' release(s)');
    panel.append(title);
    const activeText = appState.active ? appState.active : 'none';
    panel.append(el('p', 'Active pointer: ' + activeText));
    if (uncertainApps.has(appState.name)) {
      panel.append(el('p',
        'Activation outcome unknown for ' + appState.name +
        '. The pointer may or may not have changed; refresh authoritative state before retrying.',
        'error'));
      const refresh = el('button', 'Refresh state');
      refresh.type = 'button';
      refresh.addEventListener('click', async () => {
        status('Refreshing authoritative state for ' + appState.name + '…');
        await render({reconcile: new Set([appState.name])});
      });
      panel.append(refresh);
    }
    if (!appState.versions.length) {
      panel.append(el('p', 'No releases found.'));
      return panel;
    }
    for (const version of [...appState.versions].sort((a, b) => a.id.localeCompare(b.id))) {
      const row = el('div', undefined, 'version-row');
      const left = el('div', undefined, 'version-meta');
      left.append(document.createTextNode(version.id));
      if (appState.active === version.id) left.append(el('span', 'ACTIVE', 'badge active'));
      if (version.ready) left.append(el('span', 'ready', 'badge ready'));
      if (!version.usable) left.append(el('span', 'unavailable', 'badge error'));
      const details = [];
      if (version.commit) details.push('commit ' + version.commit);
      if (typeof version.files === 'number') details.push(version.files + ' file(s)');
      if (version.error) details.push(version.error);
      if (details.length) left.append(document.createTextNode(' · ' + details.join(' · ')));
      row.append(left);

      const actions = el('div', undefined, 'version-actions');
      const inspect = el('button', 'Inspect manifest');
      inspect.type = 'button';
      // Buttons are created while the initial render is in flight; gate on
      // release usability, not the transient render flag, so they stay usable.
      inspect.disabled = !version.usable;
      inspect.addEventListener('click', async () => {
        const inspectionGeneration = viewGeneration;
        try {
          status('Loading manifest ' + version.id + '…');
          const manifest = await inspectManifest(capabilities, appState.name, version.id);
          // A lock clears the manifest view; a late reply must not re-show it
          // with data from the previous session.
          if (inspectionGeneration !== viewGeneration) return;
          onInspectManifest(manifest);
          // The compiled service stores sealed content hashes, not static file
          // manifests. Say so rather than presenting an empty file list as if
          // it were complete release metadata.
          status(manifest.raw && manifest.raw.origin === 'native-p1-ready-hash'
            ? 'Sealed native release identity loaded: ' + version.id +
              ' (file metadata is not stored by the service)'
            : 'Manifest loaded: ' + version.id);
        } catch (error) {
          if (inspectionGeneration !== viewGeneration) return;
          status('Manifest inspection failed: ' + (error.message || 'unknown error'));
        }
      });
      actions.append(inspect);

      if (appState.active !== version.id && version.usable) {
        const activate = el('button', appState.active ? 'Activate this version' : 'Activate');
        activate.type = 'button';
        activate.disabled = uncertainApps.has(appState.name) || inFlight.has(appState.name);
        activate.addEventListener('click', async () => {
          // clear() is the vault-lock session boundary. This panel remembers
          // the generation it was rendered into, so a retained pre-clear
          // callback cannot submit into the new session and a late result
          // cannot write status, guards or the redraw of the new session.
          const stale = () => panelGeneration !== viewGeneration;
          if (stale()) return;
          // A queued callback from an older render must not submit while the
          // outcome is unknown, nor overlap another activation of this app.
          if (uncertainApps.has(appState.name)) {
            status('Activation outcome unknown for ' + appState.name +
              '; refresh authoritative state before retrying.');
            return;
          }
          if (inFlight.has(appState.name)) {
            status('Activation already in progress for ' + appState.name);
            return;
          }
          const owner = Symbol('activation');
          inFlight.set(appState.name, owner);
          // Release only this operation's own ownership. A late finally from
          // an earlier operation must not clear a newer in-flight CAS.
          const release = () => {
            if (inFlight.get(appState.name) === owner) inFlight.delete(appState.name);
          };
          try {
            const plan = activationPlan(appState, version.id);
            const prompt = [
              'Activate release by compare-and-swap pointer only (O(1), no data migration).',
              'Application: ' + plan.app,
              'Current active: ' + (plan.current || 'none'),
              'Target release: ' + plan.target,
              'Expected current pointer: ' + (plan.expectedActive || 'none'),
              'Expected pointer revision: ' + plan.expectedPointerVersion,
              '',
              'Continue?',
            ].join('\n');
            if (!confirm(prompt)) return;
            status('Activating ' + plan.app + ' → ' + plan.target + '…');
            await capabilities.activateRelease(plan.app, plan.target, {
              expectedActive: plan.expectedActive,
              expectedPointerVersion: plan.expectedPointerVersion,
            });
            if (stale()) return;
            status('Activated ' + plan.app + ' → ' + plan.target);
            release();
            await render();
          } catch (error) {
            if (stale()) return;
            if (error && error.code === 'uncertain') {
              uncertainApps.set(appState.name, ++guardGeneration);
              status('Activation outcome unknown for ' + appState.name +
                '; no automatic retry. Refresh authoritative state to reconcile.');
              // Release before redraw: the guard, not in-flight state, must
              // decide the button. Only an explicit refresh can clear it.
              release();
              await render({reconcile: false});
              return;
            }
            const conflict = error && error.code === 'conflict'
              ? 'Conflict: active pointer changed concurrently.'
              : 'Activation failed.';
            status(conflict + ' ' + (error.message || 'unknown error'));
            release();
            await render();
          } finally {
            // Idempotent by owner token: clear() empties the map and a late
            // finally from a superseded operation releases nothing.
            release();
          }
        });
        actions.append(activate);
      }
      row.append(actions);
      panel.append(row);
    }
    return panel;
  }

  return {
    refresh: () => {
      if (busy) return undefined;
      return render({reconcile: new Set(uncertainApps.keys())});
    },
    clear: () => {
      // Reset the controller, not just the DOM. A lock is a session boundary;
      // guards and CAS tracking from the locked session must not suppress a
      // refresh in the next one.
      viewGeneration++;
      busy = false;
      uncertainApps.clear();
      inFlight.clear();
      clear(host);
      hideManifest('manifest-view', 'manifest-empty');
    },
  };
}
