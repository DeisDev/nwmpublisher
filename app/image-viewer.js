import { invoke } from '@tauri-apps/api/core';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { get, writable } from 'svelte/store';
import { _ } from 'svelte-i18n';
import Copy from '@lucide/svelte/icons/copy';
import Download from '@lucide/svelte/icons/download';
import Image from '@lucide/svelte/icons/image';
import LinkOut from '@lucide/svelte/icons/external-link';
import { registerContext } from './components/ContextMenu.svelte';
import { taskError, taskMessage } from './transactions.js';

/** The open viewer's `{ images, index }`, or null. */
export const imageViewer = writable(null);

export function viewImages(images, index = 0) {
	if (images.length) imageViewer.set({ images, index: Math.max(index, 0) });
}

const t = (key, values) => get(_)(key, { values });

async function run(action, done, failed) {
	try {
		if (await action() === false) return;
		taskMessage(t(done));
	} catch (error) {
		taskError(t(failed, { error: String(error) }));
	}
}

function menuItems(url) {
	return [
		{ icon: Copy, label: t('image_copy'), click: () => run(() => invoke('copy_image', { url }), 'image_copied', 'image_copy_failed') },
		{ icon: Download, label: t('image_save'), click: () => run(() => invoke('save_image', { url }), 'image_saved', 'image_save_failed') },
		{ divider: true },
		{ icon: LinkOut, label: t('open_image'), click: () => invoke('open_url', { url }).catch(error => taskError(String(error))) },
		{ icon: Image, label: t('copy_image_link'), click: () => run(() => writeText(url), 'image_link_copied', 'image_copy_failed') },
	];
}

/** Gives an element the right-click menu for the image at `url`. */
export function imageMenu(node, url) {
	const register = url => registerContext(node, () => url && [null, null, false, menuItems(url)]);
	register(url);
	return { update: register };
}
