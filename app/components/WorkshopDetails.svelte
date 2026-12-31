<script>
	import { _, locale } from 'svelte-i18n';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import ShieldAlert from '@lucide/svelte/icons/shield-alert';
	import { formatSize } from '../format.js';
	import Loading from './Loading.svelte';
	import Modal from './Modal.svelte';
	import Timestamp from './Timestamp.svelte';
	import WorkshopStatsList from './WorkshopStatsList.svelte';

	export let item;
	/** @type {number | null} */
	export let estimatedSize = null;
	export let refresh;
	export let refreshing = false;
	export let disabled = false;
	let open = false;
	let error = null;
	$: numberLocale = $locale === 'kr' ? 'ko' : ($locale ?? 'en');

	function show() {
		error = null;
		open = true;
	}

	async function reload() {
		error = null;
		error = await refresh();
	}
</script>

{#if item.banned}<div class="banned" role="status"><ShieldAlert size="1rem" aria-hidden="true"/>{$_('workshop_banned')}</div>{/if}
<button type="button" class="summary" aria-haspopup="dialog" on:click={show}>
	<span class="title">{$_('workshop_details')}<ChevronRight size=".9rem" aria-hidden="true"/></span>
	<span class="facts">
		<span><small>{$_('workshop_stat_subscriptions')}</small>{item.dead || item.subscriptions == null ? '–' : item.subscriptions.toLocaleString(numberLocale)}</span>
		<span><small>{$_('size')}</small>{item.fileSize == null ? '–' : $formatSize(item.fileSize)}</span>
		{#if item.timeUpdated}<span><small>{$_('updated')}</small>{#key item.timeUpdated}<Timestamp unix={item.timeUpdated}/>{/key}</span>{/if}
	</span>
</button>
{#if open}
	<Modal active={true} cancel={() => open = false} padding="1.5rem" labelledby="workshop-details-title">
		<div class="details">
			<h2 id="workshop-details-title">{$_('workshop_details')}</h2>
			<WorkshopStatsList {item} {estimatedSize}>
				{#if item.timeCreated}<div><dt>{$_('created')}</dt><dd>{#key item.timeCreated}<Timestamp unix={item.timeCreated}/>{/key}</dd></div>{/if}
				{#if item.timeUpdated}<div><dt>{$_('updated')}</dt><dd>{#key item.timeUpdated}<Timestamp unix={item.timeUpdated}/>{/key}</dd></div>{/if}
			</WorkshopStatsList>
			{#if error}<p class="error" role="alert">{error}</p>{/if}
			<footer>
				<button type="button" class="action" disabled={disabled || refreshing} on:click={reload}>{#if refreshing}<Loading inline size="1rem"/>{:else}<RefreshCw size="1rem" aria-hidden="true"/>{/if}{$_('workshop_reload')}</button>
				<button type="button" class="action" on:click={() => open = false}>{$_('close')}</button>
			</footer>
		</div>
	</Modal>
{/if}

<style>
	button { border: 0; border-radius: 4px; background: var(--control); color: var(--text); font: inherit; font-size: .85em; cursor: pointer; }
	button:hover:enabled { background: var(--control-hover); }
	button:disabled { opacity: .5; cursor: default; }
	button:focus-visible { outline: 2px solid #127cff; outline-offset: 1px; }
	.summary { display: flex; flex-direction: column; gap: .5rem; width: 100%; padding: .7rem; text-align: start; }
	.title { display: flex; align-items: center; justify-content: space-between; gap: .5rem; }
	.title > :global(svg) { color: var(--text-muted); }
	.facts { display: flex; flex-wrap: wrap; justify-content: space-between; gap: .4rem .75rem; font-size: .9em; font-variant-numeric: tabular-nums; }
	/* The dotted line marks a date to hover, but here the whole block is one button. */
	.facts :global(.timestamp) { text-decoration: none; }
	small { display: block; margin-bottom: .15rem; color: var(--text-muted); font-size: .9em; }
	.banned { display: flex; align-items: center; gap: .5rem; padding: .6rem .7rem; border-radius: 4px; background: var(--error-dark); color: #fff; font-size: .85em; }
	.details { width: min(34rem, 80vw); font-size: .85em; }
	h2 { margin: 0 0 1.25rem; font-size: 1.2rem; }
	footer { display: flex; justify-content: space-between; gap: .75rem; margin-top: 1.25rem; }
	.action { display: inline-flex; align-items: center; gap: .5rem; padding: .6rem 1rem; font-size: 1em; }
	.error { margin: 1rem 0 0; padding: .7rem; border-radius: 4px; background: var(--error-dark); color: #fff; overflow-wrap: anywhere; }
</style>
