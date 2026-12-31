<script>
	import { _ } from 'svelte-i18n';
	import { createEventDispatcher } from 'svelte';
	import { invoke } from '@tauri-apps/api/core';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import Loading from './Loading.svelte';
	import Modal from './Modal.svelte';
	import { taskError, taskMessage } from '../transactions.js';

	export let item;
	export let disabled = false;
	export let busy = false;
	export let beforeDelete = null;
	const dispatch = createEventDispatcher();

	let open = false;
	let deleting = false;
	let typed = '';
	let error = null;
	let input;
	$: title = item.title.trim();
	$: confirmed = title !== '' && typed.trim() === title;
	$: if (open && input) input.focus();

	function show() {
		typed = '';
		error = null;
		open = true;
	}

	function cancel() {
		if (!deleting) open = false;
	}

	async function confirm() {
		if (!confirmed || deleting || disabled) return;
		deleting = busy = true;
		error = null;
		try {
			await beforeDelete?.();
			const cleanupError = await invoke('delete_workshop_addon', { addonId: String(item.id), title: typed });
			deleting = busy = open = false;
			dispatch('deleted', item.id);
			if (cleanupError) taskError($_('workshop_delete_cleanup_failed', { values: { error: cleanupError } }));
			else taskMessage($_('workshop_deleted', { values: { title } }));
		} catch (err) {
			error = String(err);
			deleting = busy = false;
		}
	}
</script>

<section>
	<h3>{$_('workshop_delete')}</h3>
	<div class="group">
		<p>{$_('workshop_delete_help')}</p>
		<button type="button" class="danger" aria-haspopup="dialog" disabled={disabled || busy} on:click={show}><Trash2 size="1rem"/>{$_('workshop_delete')}</button>
	</div>
</section>

{#if open}
	<Modal active={true} {cancel} padding="1.5rem" labelledby="delete-workshop-title" describedby="delete-workshop-warning">
		<form on:submit|preventDefault={confirm}>
			<h2 id="delete-workshop-title">{$_('workshop_delete_question')}</h2>
			<div id="delete-workshop-warning">
				<p class="warning">{$_('workshop_delete_warning', { values: { count: item.subscriptions ?? 0 } })}</p>
				<p>{$_('workshop_delete_folder')}</p>
			</div>
			<label for="delete-workshop-confirm">{$_('workshop_delete_confirm')}</label>
			<div class="title select" id="delete-workshop-name">{title}</div>
			<input type="text" id="delete-workshop-confirm" bind:this={input} bind:value={typed} disabled={deleting} aria-describedby="delete-workshop-name" placeholder={$_('addon_title')} spellcheck="false" autocomplete="off"/>
			{#if error}<p class="error" role="alert">{error}</p>{/if}
			<div class="actions">
				<button type="button" disabled={deleting} on:click={cancel}>{$_('cancel')}</button>
				<button type="submit" class="danger" disabled={!confirmed || deleting || disabled}>{#if deleting}<Loading inline size="1rem"/>{:else}<Trash2 size="1rem"/>{/if}{$_(deleting ? 'workshop_deleting' : 'workshop_delete')}</button>
			</div>
		</form>
	</Modal>
{/if}

<style>
	h3 { margin: 0 0 .6rem; font-size: .9rem; color: var(--text-error); }
	.group { display: flex; align-items: center; justify-content: space-between; gap: .8rem 1.5rem; padding: .8rem 1rem; border: 1px solid color-mix(in srgb, var(--error) 60%, var(--border)); border-radius: 6px; background: color-mix(in srgb, var(--error) 10%, var(--bg-panel)); }
	.group p { margin: 0; color: var(--text-muted); font-size: .8rem; }
	@container settings (max-width: 28rem) { .group { flex-direction: column; align-items: stretch; } }
	form { width: min(28rem, 70vw); }
	h2 { margin: 0 0 .75rem; font-size: 1.1rem; }
	p { margin: 0 0 .75rem; line-height: 1.5; }
	.warning { color: var(--text-error-soft); }
	label { display: block; margin: 1.25rem 0 .5rem; font-size: .9rem; }
	.title { max-height: 6rem; overflow-y: auto; margin-bottom: .5rem; padding: .55rem .7rem; border: 1px solid var(--border); border-radius: 4px; background: var(--bg-panel); font-weight: 600; font-size: .9rem; white-space: pre-wrap; overflow-wrap: anywhere; }
	input { width: 100%; padding: .65rem .7rem; border: 0; border-radius: 4px; background: var(--fill); box-shadow: 0 0 2px rgba(0, 0, 0, .4); color: var(--text); font: inherit; font-size: .9rem; }
	input:focus { outline: none; box-shadow: inset 0 0 0 1.5px #127cff; }
	.error { margin: .75rem 0 0; color: var(--text-error); font-size: .85rem; overflow-wrap: anywhere; }
	.actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: .75rem; margin-top: 1.5rem; }
	button { display: inline-flex; align-items: center; justify-content: center; gap: .5rem; flex-shrink: 0; padding: .6rem .85rem; border: 0; border-radius: 4px; background: var(--control); color: var(--text); font: inherit; font-size: .85rem; line-height: 1.2; cursor: pointer; transition: background-color .12s; }
	button:hover:enabled { background: var(--control-hover); }
	button.danger { background: var(--error); color: #fff; }
	button.danger:hover:enabled { background: var(--error-dark); }
	button:disabled { opacity: .45; cursor: default; }
	button:focus-visible { outline: 2px solid #127cff; outline-offset: 2px; }
</style>
