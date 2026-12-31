<script lang="ts">
	import { createEventDispatcher } from 'svelte';
	import { _ } from 'svelte-i18n';
	import { invoke } from '@tauri-apps/api/core';
	import * as dialog from '@tauri-apps/plugin-dialog';
	import Folder from '@lucide/svelte/icons/folder';
	import FileBrowser from './FileBrowser.svelte';
	import FilePreview from './FilePreview.svelte';
	import { tippyFollow } from '../tippy';
	import type { AddonFolder } from '../addon-folder';

	export let folder: AddonFolder;
	export let active = false;
	/** Whether the tab is on screen. */
	export let visible = false;
	export let disabled = false;
	export let ignore: (pattern: string, allAddons?: boolean) => void;
	export let editIgnored: () => void;

	const dispatch = createEventDispatcher<{ change: { path: string; sound: boolean } }>();
	const { entries } = folder;
	let input: HTMLInputElement;
	let selected: string | null = null;

	$: if (!active || $folder.pending || !$entries.some(entry => entry.path === selected)) deselect();
	// The file browser shows rejected files and missing folders itself.
	$: tip = $folder.rejected || $folder.missing ? null : $folder.error;

	function deselect() {
		selected = null;
	}

	function change(path: string, sound = false) {
		dispatch('change', { path, sound });
	}

	async function browse() {
		const isCurrent = folder.track();
		const path = await dialog.open({ directory: true });
		if (path && isCurrent()) change(path);
	}

	/** Uses a path that was typed but not left yet. Returns whether there was one. */
	export function commitPath() {
		if (input.value === $folder.path) return false;
		change(input.value, true);
		return true;
	}

	/** Drops a path that was typed but not left yet. */
	export function resetPath() {
		input.value = $folder.path;
	}

	function openEntry(path: string) {
		invoke('open', { path: $folder.path + PATH_SEPARATOR + path });
	}

	function openFolder() {
		invoke('open', { path: $folder.path });
	}
</script>

<div class="path-container" use:tippyFollow={tip}>
	<input type="text" class:error={!!$folder.error} bind:this={input} id="path" placeholder={$_('addon_path')} required on:change={() => change(input.value, true)} value={$folder.path}/>
	<button type="button" class="browse icon-button" aria-label={$_('browse')} on:click={browse}><Folder class="icon" size="1rem"/></button>
</div>
<div class="file-layout" class:has-preview={selected !== null}>
	<div class="file-list"><FileBrowser fileSelect={(path: string) => change(path)} dropActive={active && visible && !disabled} background={true} browsePath={$folder.path || null} entriesList={entries} rejectedFiles={$folder.rejected} folderMissing={$folder.missing} {ignore} ignoredCount={$folder.size === null ? 0 : $folder.ignoredCount} {editIgnored} previewEntry={(path: string) => selected = path} selectedPath={selected} entryAction="open" {openEntry} open={openFolder}/></div>
	{#if active && visible && selected && $folder.validated && !$folder.pending}
		<FilePreview contentPath={$folder.validated} addonIgnore={$folder.addonIgnore} entryPath={selected} close={deselect} {openEntry}/>
	{/if}
</div>

<style>
	.file-layout {
		display: flex;
		min-width: 0;
		border-radius: .4rem;
		overflow: hidden;
		flex: 1;
		min-height: 10rem;
	}
	.file-list { display: flex; flex: 1; min-width: 0; min-height: 0; }
	.has-preview .file-list { flex: 0 0 42%; }
	@media (max-width: 900px) {
		.file-layout { flex-direction: column; }
		.has-preview .file-list { flex: 0 0 38%; min-height: 8rem; }
	}
	input[type='text'] {
		appearance: none;
		font: inherit;
		border-radius: 4px;
		border: none;
		background: var(--fill);
		box-shadow: 0px 0px 2px 0px rgba(0, 0, 0, .4);
		padding: .7rem;
		color: var(--text);
		font-size: .85em;
		width: 100%;
	}
	input[type='text']:focus {
		box-shadow: inset 0 0 0px 1.5px #127cff;
		outline: none;
	}
	input[type='text'].error {
		outline: none !important;
		box-shadow: inset 0 0 0px 1.5px var(--error) !important;
	}
	.path-container {
		display: flex;
	}
	.path-container > input {
		flex: 1;
		min-width: 0;
	}
	.browse {
		margin-left: .75rem;
		padding: .7rem;
		width: 2.4rem;
		height: 2.4rem;
		display: flex;
	}
	/* The scrolling panels cut off outlines drawn outside a control. */
	.browse:focus-visible {
		outline-offset: -2px;
	}
</style>
