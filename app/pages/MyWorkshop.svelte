<script>
	import { Steam, deletedAddons, myWorkshopCount } from '../steam';
	import AddonScroller from '../components/AddonScroller.svelte';
	import { _ } from 'svelte-i18n';
	import ToolbarSort from '../components/ToolbarSort.svelte';
	import { tippy } from '../tippy.js';
	import { writable } from 'svelte/store';
	import PreparePublish from '../components/PreparePublish.svelte';
	import { remountAddonScroller } from '../publish-jobs';
	import { onDestroy } from 'svelte';
	import { saveSettings } from '../settings.js';
	import Filter from '@lucide/svelte/icons/list-filter';
	import Search from '@lucide/svelte/icons/search';
	import Loading from '../components/Loading.svelte';
	import CardSize from '../components/CardSize.svelte';

	/** @type {import('../types').Visibility[]} */
	const visibilityOptions = ['public', 'friends_only', 'private', 'unlisted'];
	const sortOptions = ['updated_desc', 'updated_asc', 'subscribers_desc', 'subscribers_asc', 'created_desc', 'created_asc', 'title_asc', 'title_desc'];
	let visibility = [...AppSettings.my_workshop_visibility];
	let sort = AppSettings.my_workshop_sort;
	let saved = { visibility, sort };
	let saveRequest = 0;
	let filtersOpen = false;
	$: filterLabel = $_('toolbar_filter_count', { values: { label: $_('workshop_filters'), shown: visibility.length, total: visibilityOptions.length } });
	let filterMenu;
	let filterButton;
	let section;
	let query = '';
	let searchInput;
	let addons = [];
	let loading = true;
	let loadedCount = 0;
	let total = 0;
	let loadError = null;
	let loadId = 0;
	let listLoad = {};

	$: visibleAddons = selectAddons(addons, visibility, sort, query);
	// A new `next` starts the list over, so a deleted addon must not create one.
	$: next = createNext(visibility, sort, query, listLoad);
	const createNext = (/** @type {unknown[]} */ ...inputs) => () => Promise.resolve([visibleAddons.length, visibleAddons]);

	function selectAddons(items, selectedVisibility, selectedSort, search) {
		const words = search.toLowerCase().split(/\s+/).filter(Boolean);
		const matches = ({ workshop }) => words.every(word => workshop.title.toLowerCase().includes(word) || String(workshop.id).includes(word));
		const [field, direction] = selectedSort.split('_');
		const multiplier = direction === 'asc' ? 1 : -1;
		return items.filter(addon => selectedVisibility.includes(addon.workshop.visibility) && matches(addon)).sort((a, b) => {
			const left = a.workshop;
			const right = b.workshop;
			let order;
			if (field === 'title') {
				order = left.title.localeCompare(right.title, undefined, { numeric: true, sensitivity: 'base' });
			} else {
				const property = { updated: 'timeUpdated', created: 'timeCreated', subscribers: 'subscriptions' }[field];
				order = left[property] - right[property];
			}
			return order * multiplier || left.id - right.id;
		});
	}

	async function loadAddons() {
		const requestId = ++loadId;
		loading = true;
		loadError = null;
		addons = [];
		listLoad = {};
		loadedCount = 0;
		total = 0;
		const fetched = [];
		try {
			// Sort only after every Steam page is loaded, so subscriber ordering is global.
			for (let page = 1; ; page++) {
				const [fetchedTotal, items] = await Steam.getMyWorkshop(page);
				if (requestId !== loadId) return;
				total = fetchedTotal;
				fetched.push(...items);
				loadedCount = fetched.length;
				if (loadedCount >= total) break;
				if (items.length === 0) throw new Error($_('workshop_incomplete'));
			}
			addons = fetched.filter(addon => !deletedAddons.has(addon.workshop.id));
			listLoad = {};
			myWorkshopCount.set(addons.length);
		} catch (error) {
			if (requestId === loadId) loadError = String(error);
		} finally {
			if (requestId === loadId) loading = false;
		}
	}
	loadAddons();
	onDestroy(() => loadId++);

	function retryLoad() {
		Steam.MyWorkshop = [];
		loadAddons();
	}

	function savePreferences(nextVisibility, nextSort) {
		const request = ++saveRequest;
		visibility = nextVisibility;
		sort = nextSort;
		saveSettings({
			my_workshop_visibility: nextVisibility,
			my_workshop_sort: nextSort,
		}).then(() => {
			saved = { visibility: nextVisibility, sort: nextSort };
			AppSettings.my_workshop_visibility = nextVisibility;
			AppSettings.my_workshop_sort = nextSort;
		}, () => {
			if (request !== saveRequest) return;
			visibility = saved.visibility;
			sort = saved.sort;
		});
	}

	function toggleVisibility(value, checked) {
		savePreferences(checked ? [...visibility, value] : visibility.filter(item => item !== value), sort);
	}

	function dismissFilters(event) {
		if (filtersOpen && !filterMenu.contains(event.target)) filtersOpen = false;
	}

	function onKeydown(event) {
		if (event.defaultPrevented || !section || section.offsetParent === null) return;
		if (filtersOpen && event.key === 'Escape') {
			filtersOpen = false;
			filterButton.focus();
		} else if ((event.ctrlKey || event.metaKey) && !event.altKey && event.key.toLowerCase() === 'f' && (event.target === document.body || section?.contains(event.target))) {
			event.preventDefault();
			searchInput?.focus();
			searchInput?.select();
		}
	}

	function searchKeydown(event) {
		if (event.key !== 'Escape') return;
		event.preventDefault();
		if (query) query = '';
		else scroller?.focusCurrent();
	}

	let scroller;

	let updatingAddon = writable(null);
	let preparePublish = writable(false);

	function togglePreparePublish() {
		$updatingAddon = null;
		$preparePublish = !$preparePublish;
	}

	async function editPublishedAddon(_, addon) {
		const addonAwaited = await addon;
		if (addonAwaited != $updatingAddon) {
			$updatingAddon = addonAwaited;
		}
		$preparePublish = !$preparePublish;
	}

	function addonDeleted({ detail: id }) {
		deletedAddons.add(id);
		Steam.MyWorkshop = [];
		addons = addons.filter(addon => addon.workshop.id !== id);
		myWorkshopCount.set(addons.length);
		scroller.remove([id]);
	}

	// Not in afterUpdate: when another store's change runs it, this store can't be reset yet, so it would reload forever.
	onDestroy(remountAddonScroller.subscribe(remount => {
		if (!remount) return;
		remountAddonScroller.set(false);
		loadAddons();
	}));
</script>

<svelte:window on:pointerdown={dismissFilters} on:keydown={onKeydown}/>

<section class="workshop" bind:this={section}>
	<div class="page-toolbar">
		<div class="toolbar-search">
			<Search size="1rem"/>
			<input type="search" bind:value={query} bind:this={searchInput} placeholder={$_('my_workshop_search')} aria-label={$_('my_workshop_search')} on:keydown={searchKeydown}/>
		</div>
		<div class="toolbar-options">
			<ToolbarSort id="my-workshop-sort-options">
				<select class="toolbar-select" value={sort} aria-label={$_('workshop_sort')} use:tippy={$_('workshop_sort_' + sort)} on:change={event => savePreferences(visibility, event.currentTarget.value)}>
					{#each sortOptions as value}<option {value}>{$_('workshop_sort_' + value)}</option>{/each}
				</select>
			</ToolbarSort>
			<div class="filters" bind:this={filterMenu}>
				<button type="button" class="toolbar-button" aria-label={filterLabel} use:tippy={filterLabel} class:active={visibility.length !== visibilityOptions.length} aria-expanded={filtersOpen} aria-controls="workshop-filters" bind:this={filterButton} on:click={() => filtersOpen = !filtersOpen}>
					<Filter size="1rem"/>
					<span class="toolbar-label">{filterLabel}</span>
				</button>
				{#if filtersOpen}
					<fieldset id="workshop-filters">
						<legend>{$_('workshop_visibility')}</legend>
						{#each visibilityOptions as value}
							<label>
								<input type="checkbox" checked={visibility.includes(value)} on:change={event => toggleVisibility(value, event.currentTarget.checked)}/>
								{$_('workshop_visibility_' + value)}
							</label>
						{/each}
					</fieldset>
				{/if}
			</div>
		</div>
		<div class="toolbar-actions">
			<CardSize/>
		</div>
	</div>
	{#if loading}
		<p class="status" role="status"><Loading inline size="1rem"/> {$_('workshop_loading', { values: { num: loadedCount, total } })}</p>
	{:else if loadError}
		<div class="error" role="alert">
			<p>{$_('workshop_load_error', { values: { error: loadError } })}</p>
			<button type="button" on:click={retryLoad}>{$_('workshop_retry')}</button>
		</div>
	{:else}
		<p class="status" role="status">
			{#if visibility.length === 0}
				{$_('workshop_no_visibility')}
			{:else if visibleAddons.length === 0}
				{$_(query ? 'workshop_no_search_matches' : 'workshop_no_matches')}
			{:else}
				{$_('showing_num_addons', { values: { num: visibleAddons.length.toLocaleString(), total: addons.length.toLocaleString() } })}
			{/if}
		</p>
	{/if}
	<div class="results">
		<AddonScroller bind:this={scroller} {next} onClick={editPublishedAddon} onNewAddonClick={togglePreparePublish} label={$_('my_workshop')}/>
	</div>
</section>

<PreparePublish {preparePublish} {updatingAddon} on:deleted={addonDeleted}/>

<style>
	.workshop {
		display: flex;
		flex-direction: column;
		height: 100%;
		min-height: 0;
	}
	button, select {
		border: 1px solid var(--border-strong);
		border-radius: 4px;
		padding: .6rem .75rem;
		background: var(--control);
		color: var(--text);
		font: inherit;
		cursor: pointer;
	}
	button {
		display: inline-flex;
		align-items: center;
		gap: .5rem;
	}
	button:hover, select:hover {
		background: var(--control-hover);
	}
	button.active {
		border-color: var(--neutral);
		background: var(--neutral-dark);
		color: #fff;
	}
	button:focus-visible, select:focus-visible, input:focus-visible {
		outline: 2px solid var(--text);
		outline-offset: 2px;
	}
	.filters {
		position: relative;
	}
	fieldset {
		position: absolute;
		top: calc(100% + .5rem);
		inset-inline-end: 0;
		z-index: 5;
		min-width: 200px;
		margin: 0;
		padding: .75rem;
		border: 1px solid var(--border-strong);
		border-radius: 4px;
		background: var(--bg-raised);
		box-shadow: 0 6px 18px #0008;
	}
	legend {
		padding: 0 .35rem;
		background: var(--bg-raised);
	}
	fieldset label {
		display: flex;
		align-items: center;
		gap: .5rem;
		padding: .5rem .25rem;
		cursor: pointer;
	}
	input {
		accent-color: var(--neutral);
	}
	.status, .error {
		margin: .5rem 1.5rem 0;
	}
	.status {
		color: var(--text-soft);
	}
	.error {
		color: var(--text-error-soft);
	}
	.results {
		flex: 1;
		min-height: 0;
	}
</style>
