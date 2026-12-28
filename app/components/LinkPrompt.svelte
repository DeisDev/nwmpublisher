<script>
	import { _ } from 'svelte-i18n';
	import { writeText } from '@tauri-apps/plugin-clipboard-manager';
	import { linkPrompt } from '../links.js';
	import { taskError, taskMessage } from '../transactions.js';
	import Modal from './Modal.svelte';

	let trust = false;
	$: prompt = $linkPrompt;
	$: if (prompt) trust = false;
	// Everything after the host, exactly as it will open.
	$: rest = prompt?.url.href.slice(prompt.url.origin.length);

	async function copy() {
		try {
			await writeText(prompt.url.href);
			taskMessage($_('links_copied', { values: { count: 1 } }));
		} catch (error) {
			taskError(String(error));
		}
	}
</script>

{#if prompt}
	<Modal active={true} cancel={() => prompt.answer(false)} padding="1.5rem" labelledby="link-prompt-title" describedby="link-prompt-note">
		<div class="prompt">
			<h2 id="link-prompt-title">{$_('external_link_title')}</h2>
			<p id="link-prompt-note">{$_(prompt.short ? 'external_link_short_note' : 'external_link_note')}</p>
			<div class="url scrollbar" dir="ltr">{prompt.url.protocol}//<strong>{prompt.url.host}</strong>{rest}</div>
			{#if prompt.rememberable}
				<label><input type="checkbox" bind:checked={trust}/><span>{$_('external_link_trust', { values: { host: prompt.host } })}</span></label>
			{/if}
			<div class="actions">
				<button type="button" class="copy" on:click={copy}>{$_('copy_link')}</button>
				<button type="button" on:click={() => prompt.answer(false)}>{$_('cancel')}</button>
				<button type="button" class="primary" on:click={() => prompt.answer(true, trust)}>{$_('external_link_open')}</button>
			</div>
		</div>
	</Modal>
{/if}

<style>
	.prompt { width: min(29rem, 70vw); }
	h2 { margin: 0 0 1rem; font-size: 1.15rem; }
	p { margin: 0 0 1rem; line-height: 1.5; }
	.url { max-block-size: 8rem; overflow-y: auto; padding: .65rem .75rem; border: 1px solid var(--border); border-radius: 4px; background: var(--bg-panel); color: var(--text-muted); font-size: .85rem; line-height: 1.5; overflow-wrap: anywhere; user-select: text; }
	strong { color: var(--text); }
	label { display: flex; align-items: flex-start; gap: .5rem; margin-top: 1rem; font-size: .9rem; cursor: pointer; overflow-wrap: anywhere; }
	input { flex-shrink: 0; margin: .15rem 0 0; accent-color: var(--neutral); }
	.actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: .75rem; margin-top: 1.5rem; }
	.copy { margin-inline-end: auto; }
	button { padding: .65rem .85rem; border: 1px solid var(--border-strong); border-radius: 4px; background: var(--control); color: var(--text); font: inherit; cursor: pointer; }
	button:hover { background: var(--control-hover); }
	button.primary { border-color: transparent; background: var(--neutral); color: #fff; }
	button.primary:hover { background: var(--neutral-dark); }
	button:focus-visible, input:focus-visible { outline: 2px solid #127cff; outline-offset: 2px; }
</style>
