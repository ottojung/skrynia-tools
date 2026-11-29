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
  // its CAS is still in flight must not start an overlapping write.
  const inFlight = new Set();

  async function render({reconcile = false} = {}) {
    // Only reconcile guards that were already present when this explicit
    // refresh began. An outcome that becomes unknown while the state load is
    // in flight must survive this refresh.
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
      // Clear only the guards captured at refresh start, before rendering, so
      // the buttons reflect that reconciliation and any newer guard survives.
      if (reconcileGuards) {
        for (const [name, generation] of reconcileGuards) {
          if (uncertainApps.get(name) === generation) uncertainApps.delete(name);
        }
      }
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
      clear(host);
      host.append(el('p', error.message || 'Failed to load applications', 'error'));
      status('Failed to load applications: ' + (error.message || 'unknown error'));
    } finally {
      busy = false;
    }
  }

  function renderApp(appState) {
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
        await render({reconcile: true});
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
        try {
          status('Loading manifest ' + version.id + '…');
          const manifest = await inspectManifest(capabilities, appState.name, version.id);
          onInspectManifest(manifest);
          // The compiled service stores sealed content hashes, not static file
          // manifests. Say so rather than presenting an empty file list as if
          // it were complete release metadata.
          status(manifest.raw && manifest.raw.origin === 'native-p1-ready-hash'
            ? 'Sealed native release identity loaded: ' + version.id +
              ' (file metadata is not stored by the service)'
            : 'Manifest loaded: ' + version.id);
        } catch (error) {
          status('Manifest inspection failed: ' + (error.message || 'unknown error'));
        }
      });
      actions.append(inspect);

      if (appState.active !== version.id && version.usable) {
        const activate = el('button', appState.active ? 'Activate this version' : 'Activate');
        activate.type = 'button';
        activate.disabled = uncertainApps.has(appState.name) || inFlight.has(appState.name);
        activate.addEventListener('click', async () => {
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
          inFlight.add(appState.name);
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
            status('Activated ' + plan.app + ' → ' + plan.target);
            inFlight.delete(appState.name);
            await render();
          } catch (error) {
            if (error && error.code === 'uncertain') {
              uncertainApps.set(appState.name, ++guardGeneration);
              status('Activation outcome unknown for ' + appState.name +
                '; no automatic retry. Refresh authoritative state to reconcile.');
              // Release before redraw: the guard, not in-flight state, must
              // decide the button. Only an explicit refresh can clear it.
              inFlight.delete(appState.name);
              await render({reconcile: false});
              return;
            }
            const conflict = error && error.code === 'conflict'
              ? 'Conflict: active pointer changed concurrently.'
              : 'Activation failed.';
            status(conflict + ' ' + (error.message || 'unknown error'));
            inFlight.delete(appState.name);
            await render();
          } finally {
            inFlight.delete(appState.name);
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
    refresh: () => { if (!busy) return render({reconcile: true}); },
    clear: () => { clear(host); hideManifest('manifest-view', 'manifest-empty'); },
  };
}
