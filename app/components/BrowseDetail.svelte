<script>
	import { _, locale } from 'svelte-i18n';
	import { invoke } from '@tauri-apps/api/core';
	import { onDestroy, onMount } from 'svelte';
	import { takesNavigationKey } from '../addon-selection.js';
	import ThumbsUp from '@lucide/svelte/icons/thumbs-up';
	import ThumbsDown from '@lucide/svelte/icons/thumbs-down';
	import Star from '@lucide/svelte/icons/star';
	import CirclePlus from '@lucide/svelte/icons/circle-plus';
	import CircleMinus from '@lucide/svelte/icons/circle-minus';
	import CloudDownload from '@lucide/svelte/icons/cloud-download';
	import ListPlus from '@lucide/svelte/icons/list-plus';
	import LinkOut from '@lucide/svelte/icons/external-link';
	import LinkChain from '@lucide/svelte/icons/link';
	import Loading from './Loading.svelte';
	import BBCode from './BBCode.svelte';
	import BrowseGallery from './BrowseGallery.svelte';
	import WorkshopStats from './WorkshopStats.svelte';
	import CollectionItemRow from './CollectionItemRow.svelte';
	import BrowseCollection from './BrowseCollection.svelte';
	import { formatPercent, formatSize } from '../format.js';
	import { taskError, taskMessage } from '../transactions.js';
	import { playSound } from '../sounds.js';
	import { imageMenu, viewImages } from '../image-viewer.js';
	import { chooseCollections, collections, ensureCollections, workshopUrl } from '../collections.js';
	import { KIND_TAGS, authors, browseJob, downloadItems, favoriteIds, loadFavorites, quickBusy, requestAuthor, requiredBy, setFavorite, setVote, subscribeItems, subscribedIds, tagLabel, toggleSubscription, unsubscribeItems } from '../browse.js';

	export let reference;
	export let onOpen;
	export let onAuthor;
	export let onRequiring;
	export let onLoaded = null;

	let details = null;
	let error = null;
	let loading = true;
	let neededBy = [];
	let voting = false;
	let favoriting = false;
	let destroyed = false;
	onDestroy(() => destroyed = true);

	// The page holds focus so the browser's own scrolling keys work; keys pressed outside it are brought back here.
	let detail;
	onMount(() => detail.focus({ preventScroll: true }));

	function onKeydown(event) {
		if (!takesNavigationKey(event, detail)) return;
		const page = detail.clientHeight * .875;
		const top = { ArrowUp: -40, ArrowDown: 40, PageUp: -page, PageDown: page, Home: -detail.scrollHeight, End: detail.scrollHeight }[event.key];
		if (top === undefined) return;
		event.preventDefault();
		detail.focus({ preventScroll: true });
		detail.scrollBy({ top });
	}

	$: load(reference);
	$: workshop = details?.workshop;
	$: id = workshop ? String(workshop.id) : null;
	$: collection = workshop?.kind === 'collection';
	$: author = workshop && $authors.get(workshop.steamid64);
	$: tags = workshop ? workshop.tags.filter(tag => !KIND_TAGS.has(tag.toLowerCase())) : [];
	$: subscribed = id && $subscribedIds.has(id);
	$: favorite = id && !!$favoriteIds?.has(id);
	$: memberOf = id ? $collections.items.filter(item => item.fields.items.includes(id)) : [];
	$: missingRequired = details ? details.dependencies.filter(entry => entry.status === 'available' && !$subscribedIds.has(entry.id)).map(entry => entry.id) : [];
	$: changing = !!$browseJob || !!$quickBusy;
	$: $subscribedIds, loadNeededBy(id);

	async function load(reference) {
		loading = true;
		error = null;
		details = null;
		try {
			const result = await invoke('browse_item', { reference });
			if (destroyed || reference !== currentReference()) return;
			details = result;
			requestAuthor(result.workshop.steamid64);
			onLoaded?.(result.workshop);
		} catch (err) {
			if (!destroyed && reference === currentReference()) error = String(err);
		} finally {
			if (!destroyed && reference === currentReference()) loading = false;
		}
	}
	const currentReference = () => reference;

	async function loadNeededBy(item) {
		if (!item) {
			neededBy = [];
			return;
		}
		try {
			const items = await requiredBy([item]);
			if (!destroyed && item === id) neededBy = items;
		} catch (err) {
			console.error('Required by:', err);
		}
	}

	ensureCollections();
	loadFavorites();

	async function vote(up) {
		voting = true;
		if (await setVote(id, up)) details = { ...details, vote: up ? 'up' : 'down' };
		voting = false;
	}

	async function toggleFavorite() {
		favoriting = true;
		await setFavorite(id, !favorite);
		favoriting = false;
	}

	async function copyLink() {
		try {
			await navigator.clipboard.writeText(workshopUrl(id));
		} catch (err) {
			taskError($_('links_copy_failed', { values: { error: String(err) } }));
			return;
		}
		taskMessage($_('links_copied', { values: { count: 1 } }));
		playSound('success');
	}
</script>

<svelte:window on:keydown={onKeydown}/>

<div class="detail item-page scrollbar" tabindex="-1" bind:this={detail}>
	{#if loading}
		<p class="status" role="status"><Loading inline size="1rem"/> {$_('browse_loading_item')}</p>
	{:else if error}
		<div class="status error" role="alert">
			<p>{error}</p>
			<button type="button" on:click={() => load(reference)}>{$_('workshop_retry')}</button>
		</div>
	{:else if workshop}
		<div class="item-layout">
			<header class="item-header">
				{#if workshop.previewUrl}
					<button type="button" class="preview" aria-label={$_('image_enlarge')} use:imageMenu={workshop.previewUrl} on:click={() => viewImages([workshop.previewUrl], 0)}><img src={workshop.previewUrl} alt=""/></button>
				{/if}
				<div class="summary">
					<h2 class="select">{workshop.title}</h2>
					<p class="author">
						{$_('browse_by', { values: { name: author?.name ?? workshop.steamid64 } })}
						{#if workshop.steamid64}<button type="button" class="plain" on:click={() => onAuthor({ id: workshop.steamid64, name: author?.name ?? null })}>{$_('browse_more_by_author')}</button>{/if}
					</p>
					{#if tags.length}
						<div class="tags">{#each tags as tag}<span class="tag-chip" data-tag={tag.toLowerCase()}>{tagLabel(tag)}</span>{/each}</div>
					{/if}
				</div>
			</header>

			<aside class="item-side">
				<div class="actions">
					{#if !collection}
						{#if subscribed}
							<button type="button" class="wide" disabled={!!$browseJob} on:click={() => unsubscribeItems([{ id, title: workshop.title }])}><CircleMinus size="1rem"/>{$_('unsubscribe')}</button>
						{:else}
							<button type="button" class="wide primary" disabled={!!$browseJob} on:click={() => subscribeItems([id])}><CirclePlus size="1rem"/>{$_('browse_subscribe')}</button>
						{/if}
						{#if workshop.kind === 'addon'}
							<button type="button" on:click={() => downloadItems([id])}><CloudDownload size="1rem"/>{$_('download')}</button>
						{/if}
						<button type="button" on:click={() => chooseCollections([id])}><ListPlus size="1rem"/>{$_('collections_menu')}</button>
					{/if}
					<div class="icons">
						<button type="button" class:active={details.vote === 'up'} aria-pressed={details.vote === 'up'} disabled={voting} title={$_('browse_vote_up')} aria-label={$_('browse_vote_up')} on:click={() => vote(true)}><ThumbsUp size="1rem"/></button>
						<button type="button" class:active={details.vote === 'down'} aria-pressed={details.vote === 'down'} disabled={voting} title={$_('browse_vote_down')} aria-label={$_('browse_vote_down')} on:click={() => vote(false)}><ThumbsDown size="1rem"/></button>
						<button type="button" class:active={favorite} aria-pressed={favorite} disabled={favoriting || !$favoriteIds} title={$_(favorite ? 'browse_unfavorite' : 'browse_favorite')} aria-label={$_(favorite ? 'browse_unfavorite' : 'browse_favorite')} on:click={toggleFavorite}><Star size="1rem"/></button>
						<button type="button" title={$_('copy_link')} aria-label={$_('copy_link')} on:click={copyLink}><LinkChain size="1rem"/></button>
					</div>
				</div>

				<WorkshopStats item={workshop}>
					{#if collection}
						<div><dt>{$_('browse_items')}</dt><dd>{(workshop.numChildren ?? 0).toLocaleString($locale === 'kr' ? 'ko' : $locale)}</dd></div>
						{#if details.totalSize != null}<div><dt>{$_('browse_total_size')}</dt><dd>{$formatSize(details.totalSize)}</dd></div>{/if}
					{/if}
					<div><dt>{$_('browse_column_rating')}</dt><dd>{formatPercent(workshop.score ?? 0, $locale)}</dd></div>
				</WorkshopStats>

				<div class="links">
					{#if !collection}<button type="button" class="plain" on:click={() => onRequiring(workshop)}>{$_('browse_find_requiring')}</button>{/if}
					<a href={workshopUrl(id)} target="_blank" rel="noreferrer" data-external>{$_('steam_workshop')}<LinkOut size=".8rem"/></a>
					<a href={'https://steamcommunity.com/sharedfiles/filedetails/comments/' + id} target="_blank" rel="noreferrer">{$_('browse_comments')}<LinkOut size=".8rem"/></a>
					{#if !collection}<a href={'https://steamcommunity.com/sharedfiles/filedetails/changelog/' + id} target="_blank" rel="noreferrer">{$_('browse_change_notes')}<LinkOut size=".8rem"/></a>{/if}
				</div>
			</aside>

			<div class="item-body">
				{#if details.previews.length}<BrowseGallery media={details.previews} fitSingle/>{/if}

				{#if collection}
					<BrowseCollection {workshop} children={details.children} {onOpen}/>
				{/if}

				{#if workshop.description}
					<section class="description" aria-label={$_('browse_description')}><BBCode value={workshop.description}/></section>
				{/if}

				{#if details.dependencies.length}
					<section>
						<div class="section-head">
							<h3>{$_('browse_required_addons')} <span class="count">{details.dependencies.length}</span></h3>
							{#if missingRequired.length}
								<button type="button" disabled={changing} on:click={() => subscribeItems(missingRequired)}><CirclePlus size="1rem"/>{$_('browse_subscribe_count', { values: { count: missingRequired.length } })}</button>
							{/if}
						</div>
						<ul>
							{#each details.dependencies as entry (entry.id)}
								<CollectionItemRow id={entry.id} {entry}>
									{#if entry.status === 'available'}
										{#if $subscribedIds.has(entry.id)}
											<button type="button" disabled={changing} on:click={() => toggleSubscription(entry)}><CircleMinus size="1rem"/>{$_('unsubscribe')}</button>
										{:else}
											<button type="button" class="primary" disabled={changing} on:click={() => toggleSubscription(entry)}><CirclePlus size="1rem"/>{$_('browse_subscribe')}</button>
										{/if}
										<button type="button" on:click={() => onOpen(entry.id)}>{$_('open')}</button>
									{/if}
								</CollectionItemRow>
							{/each}
						</ul>
					</section>
				{/if}

				{#if neededBy.length}
					<section>
						<h3>{$_('browse_required_by')} <span class="count">{neededBy.length}</span></h3>
						<ul>
							{#each neededBy as entry (entry.id)}
								<CollectionItemRow id={entry.id} {entry}>
									<button type="button" on:click={() => onOpen(entry.id)}>{$_('open')}</button>
								</CollectionItemRow>
							{/each}
						</ul>
					</section>
				{/if}

				{#if memberOf.length}
					<section>
						<h3>{$_('browse_in_your_collections')} <span class="count">{memberOf.length}</span></h3>
						<p class="members">{memberOf.map(item => item.fields.title).join(', ')}</p>
					</section>
				{/if}
			</div>
		</div>
	{/if}
</div>

<style>
	.detail {
		height: 100%;
		overflow-y: auto;
		padding: 1.25rem 1.5rem 2rem;
	}
	.detail:focus {
		outline: none;
	}
	.status {
		display: flex;
		align-items: center;
		gap: .5rem;
		margin: 0;
		color: var(--text-soft);
	}
	.status.error {
		flex-direction: column;
		align-items: flex-start;
		color: var(--text-error-soft);
	}
	.status p {
		margin: 0;
	}
	.item-header {
		display: flex;
		align-items: flex-start;
		gap: 1.25rem;
	}
	.preview {
		flex: 0 0 7rem;
		height: 7rem;
		padding: 0;
		border: 0;
		overflow: hidden;
		background: var(--bg-sunken-2);
		cursor: zoom-in;
	}
	.preview img {
		width: 100%;
		height: 100%;
		object-fit: contain;
	}
	.summary {
		min-width: 0;
	}
	h2 {
		margin: 0 0 .35rem;
		font-size: 1.65rem;
		font-weight: 600;
		line-height: 1.25;
		overflow-wrap: anywhere;
	}
	.author {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: .25rem .75rem;
		margin: 0 0 .75rem;
		color: var(--text-soft);
	}
	.tags {
		display: flex;
		flex-wrap: wrap;
		gap: .35rem;
	}
	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: .5rem;
		max-width: 24rem;
		margin-bottom: 1rem;
	}
	.actions button {
		flex: 1 1 auto;
		justify-content: center;
	}
	.actions .wide {
		flex-basis: 100%;
		padding-block: .65rem;
	}
	.icons {
		display: flex;
		flex: 1 1 100%;
		gap: .5rem;
	}
	button {
		display: inline-flex;
		align-items: center;
		gap: .5rem;
		padding: .5rem .75rem;
		border: 1px solid var(--border-strong);
		border-radius: 4px;
		background: var(--control);
		color: var(--text);
		font: inherit;
		cursor: pointer;
	}
	button:hover:not(:disabled, .plain, .preview) {
		background: var(--control-hover);
	}
	button:disabled {
		opacity: .45;
		cursor: default;
	}
	button.primary {
		border-color: var(--neutral);
		background: var(--neutral);
		color: #fff;
	}
	button.primary:hover:not(:disabled) {
		background: var(--neutral);
		filter: brightness(1.15);
	}
	button.active {
		border-color: var(--neutral);
		background: var(--neutral-dark);
		color: #fff;
	}
	button.plain {
		padding: 0;
		border: 0;
		background: none;
		color: var(--link);
	}
	button:focus-visible, a:focus-visible {
		outline: 2px solid var(--text);
		outline-offset: 2px;
	}
	.links {
		display: flex;
		flex-flow: column wrap;
		align-items: flex-start;
		gap: .6rem;
		margin-top: 1rem;
		font-size: .9em;
	}
	@container item-page (max-width: 50rem) {
		.links {
			flex-flow: row wrap;
			gap: .6rem 1.25rem;
		}
	}
	.links a {
		display: inline-flex;
		align-items: center;
		gap: .3rem;
		color: var(--link);
		text-decoration: none;
	}
	.links a:hover, button.plain:hover {
		text-decoration: underline;
	}
	section {
		margin-top: 1.75rem;
	}
	.item-body > :global(:first-child) {
		margin-top: 0;
	}
	h3 {
		margin: 0 0 .6rem;
		font-size: 1rem;
	}
	.section-head {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: .5rem;
		margin-bottom: .6rem;
	}
	.section-head h3 {
		margin: 0;
	}
	.count {
		color: var(--text-muted);
		font-weight: normal;
	}
	.description {
		line-height: 1.6;
	}
	ul {
		list-style: none;
		margin: 0;
		padding: 0;
	}
	.members {
		margin: 0;
		color: var(--text-soft);
	}
</style>
