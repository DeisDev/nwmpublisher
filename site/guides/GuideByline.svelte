<script>
	import { _, date, locale } from 'svelte-i18n';

	export let guide;
	// Off where the whole card is already a link.
	export let links = false;

	$: authors = new Intl.ListFormat($locale, { type: 'conjunction' }).formatToParts(guide.authors);
	$: updated = $date(new Date(`${guide.updated}T00:00:00Z`), { dateStyle: links ? 'long' : 'medium', timeZone: 'UTC' });
</script>

<p class="guide-byline">
	<span>{$_('website.guide_authors')} {#each authors as part}{#if links && part.type === 'element'}<a href={`https://github.com/${part.value}`} rel="author">{part.value}</a>{:else}{part.value}{/if}{/each}</span>
	<time datetime={guide.updated}>{$_('website.guide_updated', { values: { date: updated } })}</time>
</p>
