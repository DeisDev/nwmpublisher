import { invoke } from '@tauri-apps/api/core';
import { get, writable } from 'svelte/store';
import { _ } from 'svelte-i18n';
import { translateError } from './i18n';
import { playSound } from './sounds';
import { taskError } from './transactions';
import type { AddonJson, GmaEntry } from './types';

export interface FolderState {
	path: string;
	/** The path once its files were read and accepted. */
	validated: string | null;
	pending: boolean;
	missing: boolean;
	error: string | null;
	/** Files Garry's Mod doesn't accept. */
	rejected: string[] | null;
	size: number | null;
	/** Patterns from the folder's addon.json, kept out of Settings because they belong to this addon only. */
	addonIgnore: string[];
	/** Saved patterns for this folder. The backend applies them itself. */
	folderIgnore: string[];
	ignoredCount: number;
}

interface FolderEvents {
	/** A new check started, so nothing is known about the folder yet. */
	checking(): void;
	/** The folder's addon.json was read, or there is none. */
	details(json: AddonJson | null): void;
	/** The files were accepted. */
	accepted(path: string): void;
	rejected(): void;
	/** The check ended either way. */
	checked(): void;
}

const empty: FolderState = {
	path: '', validated: null, pending: false, missing: false, error: null, rejected: null,
	size: null, addonIgnore: [], folderIgnore: [], ignoredCount: 0,
};

/** Reads and checks the folder chosen in the publisher. Only the latest check counts. */
export function createAddonFolder(events: FolderEvents) {
	const state = writable<FolderState>(empty);
	const entries = writable<GmaEntry[]>([]);
	const change = (values: Partial<FolderState>) => state.update(current => ({ ...current, ...values }));
	let latest = 0;
	let detailsPath: string | null = null;

	/** Returns whether the folder is still the same, for work that waits. */
	function track() {
		const request = latest;
		return () => request === latest;
	}

	function reset() {
		latest++;
		detailsPath = null;
		state.set(empty);
		entries.set([]);
	}

	async function readDetails(path: string, isCurrent: () => boolean) {
		let json: AddonJson | null = null;
		let failure: unknown = null;
		if (AppSettings.read_addon_json) {
			try {
				json = await invoke<AddonJson | null>('read_addon_json', { contentPath: path });
			} catch (error) {
				failure = error;
			}
		}
		// A folder that can't be read is reported by the file check.
		const folderIgnore = await invoke<string[]>('get_folder_ignore', { contentPath: path }).catch(() => []);
		if (!isCurrent()) return;
		if (failure !== null) taskError(get(_)('addon_json_failed', { values: { error: String(failure) } }));
		detailsPath = path;
		change({ addonIgnore: [...new Set(json?.ignore)], folderIgnore });
		events.details(json);
	}

	async function check(path: string, { sound = false, reread = false } = {}) {
		latest++;
		const isCurrent = track();
		change({ path, validated: null, pending: true, missing: false, error: null, rejected: null, size: null });
		entries.set([]);
		events.checking();
		if (reread || detailsPath !== path) {
			change({ ignoredCount: 0 });
			await readDetails(path, isCurrent);
			if (!isCurrent()) return;
		}
		const { addonIgnore } = get(state);
		let files: GmaEntry[];
		let size: number;
		try {
			[files, size] = await invoke<[GmaEntry[], number]>('verify_whitelist', { path, addonIgnore });
		} catch (error) {
			if (!isCurrent()) return;
			change({
				pending: false,
				missing: error === 'ERR_INVALID_CONTENT_PATH',
				error: translateError(error),
				rejected: String(error).match(/^ERR_WHITELIST:([\s\S]+)$/)?.[1].split('\n') ?? null,
			});
			events.rejected();
			playSound('error');
			events.checked();
			return;
		}
		if (!isCurrent()) return;
		change({ pending: false, validated: path, size });
		entries.set(files);
		events.accepted(path);
		invoke<number>('total_ignored_files', { path, addonIgnore }).then(ignoredCount => {
			if (isCurrent()) change({ ignoredCount });
		}, error => {
			console.warn('Could not count the ignored files:', error);
			if (isCurrent()) change({ ignoredCount: 0 });
		});
		if (sound) playSound('success');
		events.checked();
	}

	/** Loads a missing folder once it is back, for example after connecting its drive. */
	async function recheckMissing() {
		const { path, missing } = get(state);
		if (!missing) return;
		const isCurrent = track();
		if (await invoke<boolean>('check_dir', { path }) && isCurrent()) check(path, { reread: true });
	}

	return { subscribe: state.subscribe, set: state.set, entries, track, reset, check, recheckMissing };
}

export type AddonFolder = ReturnType<typeof createAddonFolder>;
