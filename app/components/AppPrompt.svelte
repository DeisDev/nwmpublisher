<script>
	import { _ } from 'svelte-i18n';
	import { dialogPrompts } from '../modals.js';
	import Modal from './Modal.svelte';

	let modal;
	$: prompt = $dialogPrompts[0];

	function dismiss(accepted) {
		modal.close();
		prompt.answer(accepted);
	}
</script>

{#if prompt}
	{#key prompt}
		<Modal bind:this={modal} active={true} cancel={() => dismiss(false)} padding="1.5rem" labelledby="prompt-title" describedby={prompt.confirmLabel ? 'prompt-message' : null}>
			<div class="prompt">
				<h2 id="prompt-title">{prompt.title}</h2>
				<p class="message scrollbar" class:warning={prompt.danger} id="prompt-message">{prompt.message}</p>
				<div class="actions">
					{#if prompt.confirmLabel}
						<button type="button" on:click={() => dismiss(false)}>{$_('cancel')}</button>
						<button type="button" class="primary" class:danger={prompt.danger} on:click={() => dismiss(true)}>{prompt.confirmLabel}</button>
					{:else}
						<button type="button" on:click={() => dismiss(false)}>{$_('close')}</button>
					{/if}
				</div>
			</div>
		</Modal>
	{/key}
{/if}

<style>
	.prompt { width: min(29rem, 70vw); }
	h2 { margin: 0 0 1rem; font-size: 1.15rem; overflow-wrap: anywhere; }
	.message { max-block-size: 45vh; margin: 0; line-height: 1.5; white-space: pre-wrap; overflow-wrap: anywhere; }
	.warning { border-inline-start: 3px solid var(--error); padding-inline-start: .75rem; }
	.actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: .75rem; margin-top: 1.5rem; }
	button { padding: .65rem .85rem; border: 1px solid var(--border-strong); border-radius: 4px; background: var(--control); color: var(--text); font: inherit; cursor: pointer; }
	button:hover { background: var(--control-hover); }
	button.primary { border-color: transparent; background: var(--neutral); color: #fff; }
	button.primary:hover { background: var(--neutral-dark); }
	button.danger { background: var(--error); }
	button.danger:hover { background: var(--error-dark); }
	button:focus-visible { outline: 2px solid #127cff; outline-offset: 2px; }
</style>
