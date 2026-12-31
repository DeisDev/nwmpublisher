<script>
	import { _, locale } from 'svelte-i18n';
	import { formatSize } from '../format.js';

	export let item;
	export let estimatedSize = null;
	/** One label and value per line, for a side column. */
	export let rows = false;
	$: numberLocale = $locale === 'kr' ? 'ko' : ($locale ?? 'en');
	$: collection = item.kind === 'collection';
	$: metrics = [...(collection ? [] : ['subscriptions']), 'favorites', 'views', 'comments', 'upvotes', 'downvotes'];
</script>

<dl class:rows>
	<slot></slot>
	<div><dt>{$_('workshop_settings_visibility')}</dt><dd>{item.visibility ? $_('workshop_visibility_' + item.visibility) : $_('workshop_unknown')}</dd></div>
	{#if !collection}
		<div><dt>{$_('workshop_published_size')}</dt><dd>{item.fileSize == null ? $_('workshop_unknown') : $formatSize(item.fileSize)}</dd></div>
	{/if}
	{#if estimatedSize != null}
		<div title={$_('workshop_estimated_size_help')}><dt>{$_('workshop_estimated_size')}</dt><dd>{$formatSize(estimatedSize)}</dd></div>
	{/if}
	{#each metrics as metric}
		<div><dt>{$_('workshop_stat_' + metric)}</dt><dd>{item.dead || item[metric] == null ? $_('workshop_unknown') : item[metric].toLocaleString(numberLocale)}</dd></div>
	{/each}
</dl>
{#if !rows}<p>{$_('workshop_stats_help')}</p>{/if}

<style>
	dl { display: grid; grid-template-columns: repeat(auto-fit, minmax(8rem, 1fr)); gap: .9rem 1rem; margin: .8rem 0; }
	dl :global(dt) { color: var(--text-muted); margin-bottom: .25rem; }
	dl :global(dd) { margin: 0; color: var(--text); font-size: 1.1em; font-variant-numeric: tabular-nums; }
	.rows { grid-template-columns: repeat(auto-fit, minmax(min(14rem, 100%), 1fr)); gap: 0 2rem; margin: 0; }
	.rows > :global(div) { display: flex; align-items: baseline; justify-content: space-between; gap: 1rem; padding: .5rem 0; border-bottom: 1px solid var(--fill); }
	.rows :global(dt) { margin: 0; }
	.rows :global(dd) { font-size: 1em; text-align: end; }
	p { color: var(--text-muted); margin: .5rem 0 0; font-size: .9em; line-height: 1.4; }
</style>
