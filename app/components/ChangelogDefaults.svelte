<script>
	import { _ } from 'svelte-i18n';
	import { createEventDispatcher, onDestroy, tick } from 'svelte';
	import { invoke } from '@tauri-apps/api/core';
	import { taskError } from '../transactions.js';
	import Setting from './Setting.svelte';

	export let id;
	export let global = false;
	/** @type {number | null} */
	export let addonId = null;
	/** @type {string | null} */
	export let contentPath = null;
	export let active = false;
	export let disabled = false;
	export let busy = false;
	export let currentChangelog = '';
	/** @type {(() => Promise<unknown>) | null} */
	export let beforeSave = null;

	const dispatch = createEventDispatcher();
	let state = null;
	let context = null;
	let wasActive = false;
	let loadId = 0;
	let loading = false;
	let loadError = null;
	let mode = 'blank';
	let template = '';
	let saveTimer = null;

	$: syncSession(active, global, addonId, addonId ? null : contentPath);
	$: locked = disabled || loading || !!loadError || !state || (!global && state.key === 'new');
	$: modes = global ? ['blank', 'template', 'last_entered'] : ['inherit', 'blank', 'template', 'last_entered'];
	$: help = mode === 'inherit' ? $_('changelog_defaults.inherit_help', { values: { mode: $_('changelog_defaults.mode_' + (state?.defaults.mode ?? 'blank')) } }) : $_('changelog_defaults.help_' + mode);

	function syncSession(open, allAddons, addon, path) {
		const next = JSON.stringify([allAddons, addon, path]);
		if (saveTimer && (!open || next !== context)) save();
		if (open && (!wasActive || next !== context)) {
			context = next;
			load();
		}
		if (!open && wasActive) loadId++;
		wasActive = open;
	}

	function setPreferences(next) {
		state = next;
		const preferences = global ? next.defaults : next.addon;
		mode = preferences?.mode ?? 'inherit';
		template = (preferences ?? next.defaults).template;
	}

	async function load() {
		const request = ++loadId;
		loading = true;
		loadError = null;
		try {
			const next = await invoke('get_changelog', {
				addonId: global ? null : addonId,
				contentPath: global || addonId ? null : contentPath,
			});
			if (request === loadId) setPreferences(next);
		} catch (error) {
			if (request === loadId) loadError = String(error);
		} finally {
			if (request === loadId) loading = false;
		}
	}

	function changed() {
		const saved = global ? state.defaults : state.addon;
		if (mode === 'inherit') return !!saved;
		return saved?.mode !== mode || saved.template !== template;
	}

	function changeMode() {
		mode = this.value;
		save();
	}

	function onTemplateInput() {
		clearTimeout(saveTimer);
		saveTimer = setTimeout(save, 800);
	}

	function copyCurrent() {
		template = currentChangelog;
		save();
	}

	async function save() {
		clearTimeout(saveTimer);
		saveTimer = null;
		// Changes made while saving are picked up when it finishes.
		if (busy || !state || (!global && state.key === 'new') || !changed()) return;
		const request = loadId;
		const previousMode = (global ? state.defaults : state.addon)?.mode ?? 'inherit';
		const payload = { key: state.key, global, preferences: mode === 'inherit' ? null : { mode, template } };
		busy = true;
		try {
			if (beforeSave) await beforeSave();
			const next = await invoke('save_changelog_defaults', payload);
			if (request !== loadId) return;
			state = next;
			dispatch('saved', next);
		} catch (error) {
			if (request === loadId) mode = previousMode;
			taskError($_('changelog_defaults.error', { values: { error: String(error) } }));
			return;
		} finally {
			busy = false;
		}
		await tick();
		save();
	}

	onDestroy(() => {
		if (saveTimer) save();
		loadId++;
	});
</script>

<section class="preferences" aria-labelledby={`${id}-title`}>
	<h3 id={`${id}-title`}>{$_(global ? 'changelog_defaults.global_title' : 'changelog_defaults.addon_title')}</h3>
	<p class="intro">{$_(global ? 'changelog_defaults.global_help' : 'changelog_defaults.addon_help')}</p>
	{#if loadError}
		<div class="error" role="alert"><p>{$_('changelog_defaults.error', { values: { error: loadError } })}</p><button type="button" disabled={disabled || loading || busy} on:click={load}>{$_('changelog_defaults.reload')}</button></div>
	{:else if !global && state?.key === 'new'}
		<p class="notice">{$_('changelog_defaults.select_folder')}</p>
	{:else}
		<div class="group">
			<Setting id={`${id}-mode`} type="select" value={mode} choices={modes.map(option => [option, ['changelog_defaults.mode_' + option]])} {help} disabled={locked} afterChange={changeMode}>{$_('changelog_defaults.prefill')}</Setting>
			{#if mode === 'template'}
				<div class="template">
					<div class="template-heading">
						<label for={`${id}-template`}>{$_(global ? 'changelog_defaults.global_template' : 'changelog_defaults.addon_template')}</label>
						{#if !global}<button type="button" disabled={locked} on:click={copyCurrent}>{$_('changelog_defaults.copy_current')}</button>{/if}
					</div>
					<textarea id={`${id}-template`} rows="6" bind:value={template} disabled={locked} aria-describedby={`${id}-template-help`} on:input={onTemplateInput} on:change={save}></textarea>
					<p id={`${id}-template-help`}>{$_('changelog_defaults.template_help')}</p>
				</div>
			{/if}
		</div>
	{/if}
</section>

<style>
	.preferences { min-width: 0; }
	h3 { margin: 0 0 .6rem; font-size: .9rem; }
	p { margin: 0; color: var(--text-muted); font-size: .8rem; line-height: 1.4; }
	.intro { margin: -.25rem 0 .6rem; }
	.group { border: 1px solid var(--border); border-radius: 6px; background: var(--bg-panel); }
	.template { display: flex; flex-direction: column; gap: .6rem; padding: .8rem 1rem; border-top: 1px solid var(--border); }
	.template-heading { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: .5rem 1rem; }
	label { font-size: .9rem; }
	button, textarea { font: inherit; font-size: .85rem; color: var(--text); border: 0; border-radius: 4px; padding: .55rem .8rem; }
	textarea { width: 100%; box-sizing: border-box; min-height: 7rem; background: var(--fill); box-shadow: 0 0 2px rgb(0 0 0 / 40%); resize: vertical; }
	textarea:focus { outline: none; box-shadow: inset 0 0 0 1.5px #127cff; }
	button { background: var(--control); cursor: pointer; }
	button:hover:enabled { background: var(--control-hover); }
	button:disabled, textarea:disabled { opacity: .5; cursor: default; }
	button:focus-visible { outline: 2px solid #127cff; outline-offset: 2px; }
	.error { padding: .7rem; background: var(--error-dark); color: #fff; border-radius: 4px; overflow-wrap: anywhere; }
	.error p { margin-bottom: .7rem; color: inherit; }
	.notice { padding: .8rem 1rem; border: 1px solid var(--border); border-radius: 6px; background: var(--bg-panel); }
</style>
