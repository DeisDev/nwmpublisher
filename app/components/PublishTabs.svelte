<script lang="ts" context="module">
	export const PUBLISH_TABS = ['files', 'description', 'changelog', 'settings'] as const;
	export type PublishTab = typeof PUBLISH_TABS[number];
</script>

<script lang="ts">
	import { _ } from 'svelte-i18n';

	export let active: PublishTab;
	/** Tabs with text that can't be published. */
	export let invalid: PublishTab[] = [];
	/** Whether the Settings tab has unsaved changes. */
	export let unsaved = false;

	let list: HTMLElement;

	function onKeydown(event: KeyboardEvent, index: number) {
		let next: number;
		if (event.key === 'ArrowRight') next = (index + 1) % PUBLISH_TABS.length;
		else if (event.key === 'ArrowLeft') next = (index + PUBLISH_TABS.length - 1) % PUBLISH_TABS.length;
		else if (event.key === 'Home') next = 0;
		else if (event.key === 'End') next = PUBLISH_TABS.length - 1;
		else return;
		event.preventDefault();
		active = PUBLISH_TABS[next];
		list.querySelectorAll('button')[next].focus();
	}
</script>

<div class="workspace-tabs" role="tablist" aria-label={$_('publish_tabs.label')} bind:this={list}>
	{#each PUBLISH_TABS as tab, index}
		<button type="button" role="tab" id={`publish-tab-${tab}`} aria-controls={`publish-panel-${tab}`} aria-selected={active === tab} tabindex={active === tab ? 0 : -1} class:invalid={invalid.includes(tab)} on:click={() => active = tab} on:keydown={event => onKeydown(event, index)}>{$_('publish_tabs.' + tab)}{#if tab === 'settings' && unsaved}<span class="pending-dot" aria-label={$_('workshop_unsaved')}> •</span>{/if}</button>
	{/each}
</div>

<style>
	.workspace-tabs {
		display: flex;
		flex-wrap: wrap;
		flex-shrink: 0;
		border-bottom: 1px solid var(--border);
	}
	.workspace-tabs button {
		flex: 1;
		padding: .7rem;
		font: inherit;
		color: var(--text-muted);
		border: 0;
		border-bottom: 2px solid transparent;
		background: transparent;
		cursor: pointer;
	}
	.workspace-tabs button[aria-selected='true'] {
		color: var(--text);
		background: var(--bg-raised);
		border-bottom-color: var(--text);
	}
	.workspace-tabs button:hover {
		background: var(--control);
	}
	.workspace-tabs button.invalid {
		color: var(--text-error);
	}
	.workspace-tabs button:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: -2px;
	}
	.pending-dot { color: var(--neutral); }
</style>
