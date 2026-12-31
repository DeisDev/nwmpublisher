<script>
	import { _ } from 'svelte-i18n';
	import ShieldAlert from '@lucide/svelte/icons/shield-alert';
	import Timestamp from './Timestamp.svelte';
	import WorkshopStatsList from './WorkshopStatsList.svelte';

	export let item;
</script>

<section class="workshop-stats" aria-label={$_('workshop_details')}>
	{#if item.banned}
		<div class="banned" role="status"><ShieldAlert size="1rem" aria-hidden="true"/>{$_('workshop_banned')}</div>
	{/if}
	<WorkshopStatsList {item} rows>
		<slot></slot>
		{#if item.timeUpdated}<div><dt>{$_('updated')}</dt><dd>{#key item.timeUpdated}<Timestamp unix={item.timeUpdated}/>{/key}</dd></div>{/if}
		{#if item.timeCreated}<div><dt>{$_('created')}</dt><dd>{#key item.timeCreated}<Timestamp unix={item.timeCreated}/>{/key}</dd></div>{/if}
	</WorkshopStatsList>
</section>

<style>
	.workshop-stats { font-size: .9em; }
	.banned { display: flex; align-items: center; gap: .6rem; margin-bottom: .5rem; padding: .6rem .75rem; border-radius: 4px; background: var(--error-dark); color: #fff; }
</style>
