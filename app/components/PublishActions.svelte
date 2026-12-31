<script lang="ts">
	import { createEventDispatcher } from 'svelte';
	import { _ } from 'svelte-i18n';
	import { invoke } from '@tauri-apps/api/core';
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import CloudUpload from '@lucide/svelte/icons/cloud-upload';
	import Package from '@lucide/svelte/icons/package';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import Loading from './Loading.svelte';
	import { tippy } from '../tippy';
	import type { PublishAction } from '../update-mode';

	/** What the main button does. `none` when there is nothing to update. */
	export let action: PublishAction | 'none';
	/** Whether the addon is already on the Workshop. */
	export let published = false;
	export let active = false;
	export let enabled = false;
	export let publishing = false;
	/** Whether the chosen action is still being saved. */
	export let saving = false;
	export let label: string;
	/** Something to know before publishing. */
	export let notice: string | null = null;
	/** Why this action was chosen. */
	export let reason: string | null = null;
	export let help: string;
	/** The archive that was just saved. */
	export let packagePath: string | null = null;

	const dispatch = createEventDispatcher<{ publish: void; select: PublishAction }>();
	let open = false;
	let root: HTMLElement;
	let trigger: HTMLButtonElement;

	$: if (!active || publishing) open = false;

	function select(next: PublishAction) {
		open = false;
		trigger.focus();
		dispatch('select', next);
	}

	function dismiss(event: Event) {
		if (open && !root.contains(event.target as Node)) open = false;
	}

	function onKeydown(event: KeyboardEvent) {
		if (!open || event.key !== 'Escape') return;
		event.preventDefault();
		event.stopPropagation();
		open = false;
		trigger.focus();
	}
</script>

<svelte:window on:click={dismiss} on:focusin={dismiss} on:keydown|capture={onKeydown}/>

<div id="publish-actions" bind:this={root}>
	<button type="button" id="publish-btn" on:click={() => dispatch('publish')} disabled={!enabled} aria-keyshortcuts="Control+Enter Meta+Enter" use:tippy={`${$_('shortcuts.keys.ctrl')}+${$_('shortcuts.keys.enter')}`} aria-describedby={[notice && 'publish-notice', reason && 'publish-reason', 'publish-help'].filter(Boolean).join(' ')}>
		{#if publishing}
			<Loading size="1.1rem"/>
		{:else if action === 'local'}
			<Package class="icon" size="1.1rem"/>
		{:else}
			<CloudUpload class="icon" size="1.1rem"/>
		{/if}
		<span>{label}</span>
	</button>
	<button type="button" id="publish-mode-button" bind:this={trigger} on:click={() => open = !open} disabled={publishing || saving} aria-label={$_('choose_publish_action')} aria-expanded={open} aria-controls="publish-modes">
		<ChevronDown class="icon" size="1rem"/>
	</button>
	<div id="publish-modes" role="group" aria-label={$_('choose_publish_action')} hidden={!open}>
		{#if published}
			<button type="button" aria-pressed={action === 'description'} on:click={() => select('description')} disabled={publishing || saving}>{$_('details_only')}</button>
		{/if}
		<button type="button" aria-pressed={action === 'package'} on:click={() => select('package')} disabled={publishing || saving}>{$_(published ? 'package_update' : 'package_publish')}</button>
		<button type="button" aria-pressed={action === 'local'} on:click={() => select('local')} disabled={publishing || saving}>{$_('package_only')}</button>
	</div>
</div>
{#if notice}<p id="publish-notice" role="status"><TriangleAlert size="1rem" aria-hidden="true"/><span>{notice}</span></p>{/if}
{#if reason}<p id="publish-reason" role="status">{reason}</p>{/if}
<p id="publish-help" aria-live="polite">{help}</p>
{#if packagePath}
	<div class="package-result" role="status">
		<span>{$_('package_saved')}</span>
		<span class="select package-path">{packagePath}</span>
		<button type="button" on:click={() => invoke('open_file_location', { path: packagePath })}>{$_('open_folder')}</button>
	</div>
{/if}

<style>
	#publish-notice {
		display: flex;
		gap: .5rem;
		padding: .6rem .7rem;
		background: color-mix(in srgb, var(--warning) 24%, var(--bg-panel));
		border: 1px solid color-mix(in srgb, var(--warning) 70%, var(--bg-panel));
		border-radius: .3rem;
		font-size: .8em;
	}
	:global(:root[data-theme='light']) #publish-notice {
		background: color-mix(in srgb, var(--warning) 14%, var(--bg-panel));
	}
	#publish-notice > :global(svg) {
		flex-shrink: 0;
		color: color-mix(in srgb, var(--warning) 60%, var(--text));
	}
	#publish-actions, p, .package-result {
		flex-shrink: 0;
		margin-bottom: .6rem;
	}
	p {
		margin-top: 0;
		white-space: pre-line;
		line-height: 1.4;
	}
	#publish-actions {
		display: flex;
		position: relative;
	}
	.package-result {
		display: flex;
		flex-direction: column;
		gap: .5rem;
		padding: .75rem;
		border: 1px solid var(--border);
		border-radius: 4px;
		font-size: .8em;
	}
	.package-path { overflow-wrap: anywhere; color: var(--text-muted); }
	.package-result button {
		font: inherit;
		padding: .5rem;
		border: 1px solid var(--border);
		border-radius: 4px;
		background: var(--control);
		color: var(--text);
		cursor: pointer;
	}
	.package-result button:focus-visible { outline: 2px solid #127cff; }
	#publish-actions button {
		font: inherit;
		color: var(--text);
		border: 0;
		cursor: pointer;
	}
	#publish-btn, #publish-mode-button {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: .4rem;
		padding: .7rem;
		text-align: center;
		background-color: var(--neutral);
		color: #fff;
		box-shadow: 0 0 5px rgba(0, 0, 0, .1);
		text-shadow: 0px 1px 0px rgba(0, 0, 0, .6);
		line-height: 1.2;
		border-radius: 4px;
		transition: background-color .5s;
	}
	#publish-btn {
		flex: 1;
		min-width: 0;
	}
	#publish-btn:not(:last-child) {
		border-radius: 4px 0 0 4px;
	}
	#publish-mode-button {
		flex-shrink: 0;
		border-radius: 0 4px 4px 0;
	}
	#publish-actions #publish-mode-button {
		border-left: 1px solid rgba(0, 0, 0, .3);
	}
	#publish-actions button:disabled {
		background-color: var(--control);
		color: var(--text-muted);
		cursor: default;
	}
	#publish-actions button:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: -2px;
	}
	#publish-modes {
		position: absolute;
		bottom: calc(100% + .4rem);
		left: 0;
		right: 0;
		z-index: 4;
		padding: .25rem;
		border: 1px solid var(--border-stronger);
		border-radius: 4px;
		background: var(--bg-raised);
		box-shadow: 0 2px 10px rgba(0, 0, 0, .4);
	}
	#publish-modes button {
		display: block;
		width: 100%;
		padding: .7rem;
		text-align: left;
		border-radius: 2px;
		background: transparent;
	}
	#publish-modes button[aria-pressed='true'] {
		background: color-mix(in srgb, var(--neutral) 16%, var(--control-hover));
	}
	#publish-modes button:hover {
		background: var(--control-hover-strong);
	}
	#publish-reason {
		font-size: .8em;
		text-align: left;
	}
	#publish-help {
		font-size: .8em;
		color: var(--text-muted);
		text-align: left;
	}
</style>
