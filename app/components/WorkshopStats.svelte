<script>
	import { _ } from 'svelte-i18n';
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import ShieldAlert from '@lucide/svelte/icons/shield-alert';
	import Timestamp from './Timestamp.svelte';
	import WorkshopStatsList from './WorkshopStatsList.svelte';

	export let item;
	let expanded = false;
</script>

{#if item}
	<section class="workshop-stats" aria-label={$_('workshop_details')}>
		{#if item.banned}
			<div class="banned" role="status"><ShieldAlert size="1rem"/>{$_('workshop_banned')}</div>
		{/if}
		<details bind:open={expanded}>
			<summary>
				<span class="details-label">{$_('workshop_details')}<ChevronDown size=".9rem"/></span>
				<span class="dates">
					{#if item.timeCreated}<span>{$_('created')}: {#key item.timeCreated}<Timestamp unix={item.timeCreated}/>{/key}</span>{/if}
					{#if item.timeUpdated}<span>{$_('updated')}: {#key item.timeUpdated}<Timestamp unix={item.timeUpdated}/>{/key}</span>{/if}
				</span>
			</summary>
			<div class="expanded">
				<WorkshopStatsList {item}/>
			</div>
		</details>
	</section>
{/if}

<style>
	.workshop-stats { flex: 0 0 auto; border: 1px solid var(--border); border-radius: 4px; background: var(--bg-preview); font-size: .85em; }
	summary { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: .4rem 1rem; padding: .6rem .75rem; cursor: pointer; list-style: none; border-radius: 4px; }
	summary:hover { background: var(--control); }
	summary::-webkit-details-marker { display: none; }
	summary:focus-visible { outline: 2px solid #127cff; outline-offset: -2px; }
	.details-label, .dates, .banned { display: flex; align-items: center; gap: .6rem; }
	.details-label { color: var(--text); font-weight: 600; }
	.dates { flex-wrap: wrap; color: var(--text-muted); gap: .4rem 1rem; }
	.dates > span { white-space: nowrap; }
	.expanded { max-height: 28vh; overflow: auto; padding: 0 .75rem .6rem; border-top: 1px solid var(--border); }
	.banned { color: #fff; padding: .6rem .75rem; background: var(--error-dark); border-radius: 3px 3px 0 0; }
</style>
