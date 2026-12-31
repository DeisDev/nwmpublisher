import { get } from 'svelte/store';
import { _ } from 'svelte-i18n';
import FileX from '@lucide/svelte/icons/file-x';
import Files from '@lucide/svelte/icons/files';
import FolderX from '@lucide/svelte/icons/folder-x';
import { invoke } from '@tauri-apps/api/core';
import { saveSettings } from './settings.js';
import { taskError } from './transactions.js';
import { registerContext } from './components/ContextMenu.svelte';

/** @type {Promise<unknown>} */
let queue = Promise.resolve();

/** Saves the patterns `change` returns for the saved ones. Queued, so quick changes can't undo each other. */
function update(change) {
	const operation = queue.then(async () => {
		const saved = AppSettings.ignore_globs;
		const patterns = change(saved);
		if (patterns.length === saved.length) return false;
		await saveSettings({ ignore_globs: patterns });
		AppSettings.ignore_globs = patterns;
		return true;
	});
	queue = operation.catch(() => {});
	return operation;
}

/** Adds or removes a pattern for all addons. Resolves to whether it changed, and rejects after showing a save error. */
export function changeIgnored(pattern, ignored) {
	return update(saved => {
		if (!ignored) return saved.filter(other => other !== pattern);
		return saved.includes(pattern) ? saved : [...saved, pattern];
	});
}

/** The same for one addon folder. Resolves to the folder's patterns and whether they changed. */
export async function changeFolderIgnored(contentPath, pattern, ignored) {
	try {
		return await invoke('change_folder_ignore', { contentPath, pattern, ignored });
	} catch (error) {
		taskError(get(_)('settings_save_failed') + ': ' + error);
		throw error;
	}
}

function items(path, isFolder, ignore) {
	const t = get(_);
	const item = (icon, key, name, pattern, allAddons = false) => ({ icon, label: t('ignored_patterns.' + key, { values: { name } }), click: () => ignore(pattern, allAddons) });
	if (isFolder) return [item(FolderX, 'ignore_folder', path, path + '/*')];

	const slash = path.lastIndexOf('/');
	const name = path.slice(slash + 1);
	const dot = name.lastIndexOf('.');
	return [
		item(FileX, 'ignore_file', name, path),
		...(dot > 0 && dot < name.length - 1 ? [item(Files, 'ignore_type', name.slice(dot), '*' + name.slice(dot), true)] : []),
		...(slash > 0 ? [item(FolderX, 'ignore_folder', path.slice(0, slash), path.slice(0, slash) + '/*')] : []),
	];
}

/** Right-click menu for a file or folder in an addon, which calls `ignore(pattern, allAddons)`. Does nothing without `ignore`. */
export function ignoreMenu(node, options) {
	registerContext(node, () => options.ignore && [null, null, null, items(options.path, options.isFolder, options.ignore)]);
	return { update: next => options = next };
}
