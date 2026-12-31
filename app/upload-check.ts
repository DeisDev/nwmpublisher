import { invoke } from '@tauri-apps/api/core';
import { writable } from 'svelte/store';
import type { FileChanges } from './types';

export interface UploadCheck {
	/** What changed since the last upload from this computer, or null when there is nothing to compare with. */
	changes: FileChanges | null;
	checking: boolean;
	/** Whether the addon was updated on Steam since that upload, so `changes` doesn't say what differs from Steam. */
	updatedOnSteam: boolean;
}

const unknown: UploadCheck = { changes: null, checking: false, updatedOnSteam: false };

/** Compares an addon's folder and its Workshop page with the last upload. Only the latest checks count. */
export function createUploadCheck() {
	const { subscribe, set, update } = writable(unknown);
	const change = (values: Partial<UploadCheck>) => update(state => ({ ...state, ...values }));
	let latestFiles = 0;
	let latestSteam = 0;
	let steamCheck = Promise.resolve();

	return {
		subscribe,
		/** Forgets everything, for another addon or after an upload. */
		reset() {
			latestFiles++;
			latestSteam++;
			steamCheck = Promise.resolve();
			set(unknown);
		},
		/** Forgets the files. `checking` waits for a check that starts once the folder has been read. */
		clearFiles(checking = false) {
			latestFiles++;
			change({ changes: null, checking });
		},
		/** A quiet check keeps showing the previous result until it ends. */
		async checkFiles(addonId: number, contentPath: string, addonIgnore: string[], quiet = false) {
			const request = ++latestFiles;
			if (!quiet) change({ changes: null, checking: true });
			let changes: FileChanges | null = null;
			try {
				changes = await invoke<FileChanges | null>('upload_changes', { addonId, contentPath, addonIgnore });
			} catch (error) {
				if (request === latestFiles) console.warn('Could not compare the addon with its last upload:', error);
			}
			// The files only decide what to update when nobody else updated the addon.
			await steamCheck;
			if (request === latestFiles) change({ changes, checking: false });
		},
		/** Asks Steam whether the addon was updated elsewhere. Keeps the previous answer when that isn't known. */
		checkSteam(addonId: number) {
			const request = ++latestSteam;
			steamCheck = invoke<boolean | null>('updated_on_steam', { addonId }).then(updatedOnSteam => {
				if (request === latestSteam && updatedOnSteam !== null) change({ updatedOnSteam });
			}, error => console.warn('Could not check when the addon was updated on Steam:', error));
		},
	};
}
