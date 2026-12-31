import { invoke } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { get, writable } from 'svelte/store';
import { _ } from 'svelte-i18n';
import { taskError } from './transactions.js';

/** @type {import('svelte/store').Writable<import('./types').Settings>} */
export const settings = writable(/** @type {import('./types').Settings} */ ({}));
export const settingsSave = writable({ state: 'saved', error: null });
let queue = Promise.resolve();
let pending = 0;
let batchError = null;

function saveFailed(error) {
	settingsSave.set({ state: 'failed', error });
	taskError(get(_)('settings_save_failed') + ': ' + error);
}

export function saveSettings(patch) {
	const values = structuredClone(patch);
	if (pending === 0) batchError = null;
	pending++;
	settingsSave.set({ state: 'saving', error: null });
	const operation = queue.then(() => invoke('update_settings', { patch: values }));
	queue = operation.catch(() => {});
	return operation.then(result => {
		if (--pending === 0) settingsSave.set({ state: batchError ? 'failed' : 'saved', error: batchError });
		return result;
	}, error => {
		pending--;
		batchError = String(error);
		saveFailed(batchError);
		throw error;
	});
}

export function applyCardSize(size) {
	document.documentElement.style.setProperty('--addon-card-size', size + 'px');
}

let interfaceScale = 100;
export function applyInterfaceScale(percent) {
	if (percent === interfaceScale) return;
	interfaceScale = percent;
	getCurrentWebview().setZoom(percent / 100).catch(error => console.error('Failed to set the interface size:', error));
}

/** Native drop positions are physical pixels; DOM hit testing uses CSS pixels. */
export function elementAtDrop({ x, y }) {
	// Only WebView2, on Windows, includes the zoom in devicePixelRatio.
	const ratio = PATH_SEPARATOR === '\\' ? window.devicePixelRatio : window.devicePixelRatio * interfaceScale / 100;
	return document.elementFromPoint(x / ratio, y / ratio);
}

window.addEventListener('settings-save-error', event => saveFailed(String(event.detail)));
