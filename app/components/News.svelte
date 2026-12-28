<script>
	import { _, locale } from 'svelte-i18n';
	import { fetchNews, NEWS_PAGE } from '../news.js';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import { formatDate, formatShortDate } from '../format.js';
	import { settings } from '../settings.js';
	import { tippy } from '../tippy.js';

	const SHOWN = 3;

	let items = null;
	let failed = false;
	let imageFailed = false;

	async function load() {
		failed = false;
		try {
			items = (await fetchNews()).slice(0, SHOWN);
		} catch (error) {
			console.error('Failed to load Garry\'s Mod news:', error);
			failed = true;
		}
	}
	load();

	$: [latest, ...older] = items ?? [];
</script>

<section class="news" aria-labelledby="news-heading">
	<h2 id="news-heading"><a href={NEWS_PAGE} target="_blank" rel="noreferrer">{$_('news_title')}<ChevronRight size=".9rem"/></a></h2>
	{#if failed}
		<p role="status">{$_('news_failed')} <button type="button" on:click={load}>{$_('workshop_retry')}</button></p>
	{:else if !items}
		<p role="status">{$_('loading')}</p>
	{:else if !latest}
		<p>{$_('news_empty')}</p>
	{:else}
		<a class="latest" href={latest.url} target="_blank" rel="noreferrer">
			{#if latest.image && !imageFailed}
				<span class="image"><img src={latest.image} alt="" decoding="async" referrerpolicy="no-referrer" on:error={() => imageFailed = true}/></span>
			{/if}
			<span class="body">
				<strong>{latest.title}</strong>
				{#if latest.summary}<span class="summary">{latest.summary}</span>{/if}
				{#if latest.published}<small>{formatDate(latest.published, $locale)}</small>{/if}
			</span>
		</a>
		{#if older.length && !$settings.news_latest_only}
			<ul>
				{#each older as item (item.url)}
					<li>
						<a href={item.url} target="_blank" rel="noreferrer" use:tippy={item.summary}>
							<span class="title">{item.title}</span>
							{#if item.published}<small>{formatShortDate(item.published, $locale)}</small>{/if}
						</a>
					</li>
				{/each}
			</ul>
		{/if}
	{/if}
</section>

<style>
	.news {
		padding-block: .75rem .6rem;
		border-block-start: 1px solid var(--border);
		font-size: .8rem;
		line-height: 1.35;
	}
	h2 {
		margin: 0 0 .5rem;
		padding-inline: .7rem;
		color: var(--text-muted);
		font-size: .75rem;
		font-weight: 600;
	}
	h2 a {
		display: flex;
		align-items: center;
		justify-content: space-between;
		text-decoration: none;
		transition: color .12s;
	}
	h2 a:hover {
		color: var(--text);
	}
	p {
		margin: 0;
		padding-inline: .7rem;
		color: var(--text-muted);
	}
	button {
		padding: 0;
		border: 0;
		background: none;
		color: var(--link);
		font: inherit;
		cursor: pointer;
	}
	a:focus-visible, button:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: 2px;
	}
	small {
		color: var(--text-muted);
		font-size: .7rem;
	}
	.latest {
		display: block;
		overflow: hidden;
		border: 1px solid var(--border);
		border-radius: 6px;
		background: var(--bg-raised);
		text-decoration: none;
		transition: background-color .12s, border-color .12s;
	}
	.latest:hover {
		border-color: var(--border-muted);
		background: var(--bg-card);
	}
	.image {
		display: block;
		overflow: hidden;
		aspect-ratio: 16 / 9;
		background: var(--bg-sunken-2);
	}
	img {
		display: block;
		width: 100%;
		height: 100%;
		object-fit: cover;
		transition: transform .25s;
	}
	.latest:hover img {
		transform: scale(1.03);
	}
	.body {
		display: grid;
		gap: .2rem;
		padding: .55rem .65rem .6rem;
	}
	strong {
		font-size: .85rem;
		font-weight: 600;
		overflow-wrap: anywhere;
	}
	.summary {
		display: -webkit-box;
		overflow: hidden;
		color: var(--text-soft);
		font-size: .75rem;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 2;
		line-clamp: 2;
	}
	ul {
		margin: .4rem 0 0;
		padding: 0;
		list-style: none;
	}
	li a {
		display: flex;
		align-items: baseline;
		gap: .5rem;
		padding: .3rem .7rem;
		border-radius: 4px;
		color: var(--text-soft);
		font-size: .75rem;
		text-decoration: none;
		transition: background-color .12s, color .12s;
	}
	li a:hover {
		background: var(--fill);
		color: var(--text);
	}
	.title {
		flex: 1;
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	li small {
		white-space: nowrap;
	}
	/* The page links and credits keep their room in short windows. */
	@media (max-height: 900px) {
		.image { display: none; }
	}
	@media (max-height: 780px) {
		ul, .summary { display: none; }
	}
	@media (max-height: 680px) {
		.news { display: none; }
	}
	@media (prefers-reduced-motion: reduce) {
		a, img { transition: none !important; }
		.latest:hover img { transform: none; }
	}
</style>
