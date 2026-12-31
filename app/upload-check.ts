import { invoke } from '@tauri-apps/api/core';
import { writable } from 'svelte/store';
import type { FileChanges } from './types';

export interface UploadCheck {
	/** What changed since the last upload from this computer, or null when there is nothing to compare with. */
	changes: FileChanges | null;
	checking: boolean;
}

/** Compares an addon's folder with its last upload. Only the latest check counts. */
export function createUploadCheck() {
	const { subscribe, set } = writable<UploadCheck>({ changes: null, checking: false });
	let latest = 0;

	return {
		subscribe,
		reset() {
			latest++;
			set({ changes: null, checking: false });
		},
		/** Waits for a check that starts once the folder has been read. */
		expect() {
			latest++;
			set({ changes: null, checking: true });
		},
		/** A quiet check keeps showing the previous result until it ends. */
		async run(addonId: number, contentPath: string, addonIgnore: string[], quiet = false) {
			const request = ++latest;
			if (!quiet) set({ changes: null, checking: true });
			let changes: FileChanges | null = null;
			try {
				changes = await invoke<FileChanges | null>('upload_changes', { addonId, contentPath, addonIgnore });
			} catch (error) {
				if (request === latest) console.warn('Could not compare the addon with its last upload:', error);
			}
			if (request === latest) set({ changes, checking: false });
		},
	};
}
