<script>
	import { onDestroy, onMount, tick } from 'svelte';
	import { _ } from 'svelte-i18n';
	import { invoke } from '@tauri-apps/api/core';
	import Search from '@lucide/svelte/icons/search';
	import SlidersHorizontal from '@lucide/svelte/icons/sliders-horizontal';
	import LayoutGrid from '@lucide/svelte/icons/layout-grid';
	import List from '@lucide/svelte/icons/list';
	import Columns3 from '@lucide/svelte/icons/columns-3';
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import SquareCheck from '@lucide/svelte/icons/square-check';
	import Check from '@lucide/svelte/icons/check';
	import X from '@lucide/svelte/icons/x';
	import CirclePlus from '@lucide/svelte/icons/circle-plus';
	import CircleMinus from '@lucide/svelte/icons/circle-minus';
	import CloudDownload from '@lucide/svelte/icons/cloud-download';
	import ListPlus from '@lucide/svelte/icons/list-plus';
	import LinkChain from '@lucide/svelte/icons/link';
	import LinkOut from '@lucide/svelte/icons/external-link';
	import Eye from '@lucide/svelte/icons/eye';
	import ScanEye from '@lucide/svelte/icons/scan-eye';
	import AddonScroller from '../components/AddonScroller.svelte';
	import BrowseFilters from '../components/BrowseFilters.svelte';
	import BrowseDetail from '../components/BrowseDetail.svelte';
	import BrowseQuickLook from '../components/BrowseQuickLook.svelte';
	import CardSize from '../components/CardSize.svelte';
	import { installedAddonsRevision } from '../steam';
	import { saveSettings } from '../settings.js';
	import { taskError, taskMessage } from '../transactions.js';
	import { playSound } from '../sounds.js';
	import ToolbarSort from '../components/ToolbarSort.svelte';
	import { tippy } from '../tippy.js';
	import ListChecks from '@lucide/svelte/icons/list-checks';
	import Square from '@lucide/svelte/icons/square';
	import { createSelection } from '../addon-selection.js';
	import { chooseCollections, workshopUrl } from '../collections.js';
	import {
		COLUMNS, KINDS, KIND_TAGS, TREND_DAYS, activeFilters, browseJob, browseOrigin, browsePager, browseRequest, defaultQuery, downloadItems, installedIds, itemReference,
		loadSubscribed, normalizeQuery, sortsFor, splitRequires, stopJob, subscribeItems, subscribedIds, unsubscribeItems,
	} from '../browse.js';

	let query = defaultQuery();
	let view = AppSettings.browse_view ?? 'grid';
	let columns = [...(AppSettings.browse_columns ?? [])];
	let filtersOpen = AppSettings.browse_filters_open ?? true;
	let searchText = '';
	let searchTimer;
	let searchInput;
	let section;
	let scroller;
	let total = 0;
	let more = null;
	let pageStats = [];
	let loadedPages = [];
	let paused = false;
	let tagOptions = [];
	let stack = [];
	let columnsOpen = false;
	let columnsMenu;
	let quickLook = null;

	$: next = makePager(query);
	$: scanned = pageStats.reduce((count, page) => count + (page?.scanned ?? 0), 0);
	$: matching = pageStats.find(Boolean)?.total ?? 0;
	$: chips = activeFilters(query);
	$: sorts = sortsFor(query.source, query.text);
	$: opened = stack[stack.length - 1] ?? null;
	$: selectable = query.kind !== 'collection';
	$: extra = cardExtra($subscribedIds, $installedIds, view);

	onMount(loadSubscribed);

	let seenRevision = $installedAddonsRevision;
	$: if ($installedAddonsRevision !== seenRevision) {
		seenRevision = $installedAddonsRevision;
		loadSubscribed();
	}

	function makePager(query) {
		pageStats = [];
		loadedPages = [];
		paused = false;
		const pager = browsePager(query, {
			onPage: (page, result) => pager === next && pageLoaded(page, result),
			onPause: value => {
				if (pager === next) paused = value;
			},
		});
		return pager;
	}

	function pageLoaded(page, result) {
		if (page === 1) {
			pageStats = [];
			loadedPages = [];
		}
		pageStats[page] = { scanned: result.scanned, total: result.total };
		loadedPages[page] = result.items;
		if (query.kind !== 'addon' && query.kind !== 'collection') {
			const known = new Set(tagOptions);
			for (const item of result.items) for (const tag of item.workshop.tags) if (!KIND_TAGS.has(tag.toLowerCase())) known.add(tag);
			tagOptions = [...known].sort((a, b) => a.localeCompare(b));
		}
	}

	function update(patch) {
		const kindChanged = patch.kind && patch.kind !== query.kind;
		query = normalizeQuery({ ...query, ...patch });
		if (kindChanged) tagOptions = [];
		selection.stop();
	}

	function resetFilters() {
		const reset = defaultQuery();
		update({ ...reset, kind: query.kind, sort: query.sort, trendDays: query.trendDays, text: query.text });
	}

	function clearChip(chip) {
		update(chip.clear);
	}

	function applySearch() {
		clearTimeout(searchTimer);
		const reference = itemReference(searchText);
		if (reference) {
			openItem(reference);
			return;
		}
		const { text, ids, invalid } = splitRequires(searchText);
		if (invalid.length || (ids.length && query.kind === 'collection')) {
			searchInput.setCustomValidity($_(invalid.length ? 'browse_requires_invalid' : 'browse_requires_collections'));
			searchInput.reportValidity();
			return;
		}
		const patch = {};
		if (ids.length) {
			const known = new Set(query.requires.map(item => item.id));
			patch.requires = [...query.requires, ...[...new Set(ids)].filter(id => !known.has(id)).map(id => ({ id, title: null }))];
			searchText = text;
		}
		if (text !== query.text.trim()) {
			patch.text = text;
			if (text && !query.text.trim() && query.source === 'everyone' && query.sort === 'popular') patch.sort = 'relevance';
		}
		if (Object.keys(patch).length) update(patch);
	}

	function searchKeydown(event) {
		if (event.key === 'Enter') {
			event.preventDefault();
			applySearch();
		} else if (event.key === 'Escape') {
			event.preventDefault();
			if (searchText) {
				searchText = '';
				applySearch();
			} else {
				scroller?.focusCurrent();
			}
		}
	}

	function onSearchInput() {
		clearTimeout(searchTimer);
		searchInput.setCustomValidity('');
		// requires: values are applied on Enter, so a half-typed ID is not searched for.
		if (!/(^|\s)requires:/i.test(searchText)) searchTimer = setTimeout(applySearch, 400);
	}

	function setView(value) {
		view = value;
		saveSettings({ browse_view: value }).catch(() => {});
	}

	function toggleColumn(column, checked) {
		columns = COLUMNS.filter(value => (value === column ? checked : columns.includes(value)));
		saveSettings({ browse_columns: columns }).catch(() => {});
	}

	function toggleFilters() {
		filtersOpen = !filtersOpen;
		saveSettings({ browse_filters_open: filtersOpen }).catch(() => {});
	}

	function dismissMenus(event) {
		if (columnsOpen && !columnsMenu?.contains(event.target)) columnsOpen = false;
	}

	const visible = () => !!section && section.offsetParent !== null;

	function onKeydown(event) {
		if (event.defaultPrevented || !visible() || quickLook) return;
		if (event.altKey && event.key === 'ArrowLeft') {
			if (!event.target.closest?.('dialog')) {
				event.preventDefault();
				goBack();
			}
			return;
		}
		if (columnsOpen && event.key === 'Escape') {
			columnsOpen = false;
			return;
		}
		if (opened) {
			if (event.key === 'Escape' && !event.target.closest?.('input, select, textarea, dialog, [role="dialog"]')) {
				event.preventDefault();
				back();
			}
			return;
		}
		if ((event.ctrlKey || event.metaKey) && !event.altKey && event.key.toLowerCase() === 'f' && (event.target === document.body || section.contains(event.target))) {
			event.preventDefault();
			searchInput?.focus();
			searchInput?.select();
			return;
		}
		if (event.altKey || !section.contains(event.target) || event.target.closest('input, select, textarea')) return;
		if (event.key === 'Escape' && $selection.active) {
			event.preventDefault();
			selection.stop();
		} else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'a' && selectable) {
			event.preventDefault();
			selectAll();
		}
	}

	function openItem(reference, title = null) {
		stack = [...stack, { reference: String(reference), title }];
	}

	let origin = null;
	let originDepth = 0;

	onDestroy(browseRequest.subscribe(request => {
		if (!request) return;
		browseRequest.set(null);
		if ($browseOrigin !== origin) {
			origin = $browseOrigin;
			originDepth = stack.length;
		}
		if (request.reference && stack[stack.length - 1]?.reference !== request.reference) openItem(request.reference);
	}));

	function returnToOrigin() {
		stack = stack.slice(0, originDepth);
		$browseOrigin.back();
	}

	function itemLoaded(index, workshop) {
		if (stack[index]) {
			stack[index] = { ...stack[index], title: workshop.title };
			stack = stack;
		}
	}

	async function back() {
		stack = stack.slice(0, -1);
		if (!stack.length) {
			await tick();
			scroller?.focusCurrent();
		}
	}

	function closeAll() {
		stack = [];
	}

	/** Steps back through the opened items, then to the page a link came from. */
	function goBack() {
		if ($browseOrigin && stack.length <= originDepth) returnToOrigin();
		else if (stack.length) back();
	}

	function onMouseup(event) {
		if (event.button !== 3 || !visible()) return;
		event.preventDefault();
		if (quickLook) closeQuickLook();
		else if (!event.target.closest?.('dialog')) goBack();
	}

	async function closeQuickLook() {
		if (!quickLook) return;
		quickLook = null;
		await tick();
		scroller?.focusCurrent();
	}

	function openFromQuickLook() {
		const item = quickLook;
		quickLook = null;
		openItem(String(item.id), item.title);
	}

	function showAuthor(author) {
		stack = [];
		searchText = '';
		update({ source: 'author', author, text: '', sort: 'newest' });
		if (!filtersOpen) toggleFilters();
	}

	function showRequiring(workshop) {
		stack = [];
		searchText = '';
		update({ kind: query.kind === 'collection' ? 'addon' : query.kind, requires: [{ id: String(workshop.id), title: workshop.title }], text: '' });
	}

	async function onClick(event, workshop) {
		const item = await workshop;
		if (item) openItem(String(item.id), item.title);
	}

	function cardExtra(subscribed, installed, view) {
		return addon => {
			const id = String(addon.workshop.id);
			const badge = subscribed.has(id) ? $_('browse_badge_subscribed') : installed.has(id) ? $_('browse_badge_installed') : null;
			return view === 'grid' ? { badge, details: true } : { badge };
		};
	}

	const selection = createSelection();
	$: selectedItems = [...$selection.items.values()];
	$: selectedCount = selectedItems.length;
	$: toSubscribe = selectedItems.filter(item => !$subscribedIds.has(String(item.id)));
	$: toUnsubscribe = selectedItems.filter(item => $subscribedIds.has(String(item.id)));
	$: downloadable = selectedItems.filter(item => item.kind === 'addon');

	function selectAll() {
		selection.setAll(loadedPages.flat().filter(Boolean).map(addon => [addon.workshop.id, addon.workshop]));
	}

	function toggleSelecting() {
		if ($selection.active) selection.stop();
		else selection.start();
	}

	async function copyLinks(items) {
		try {
			await navigator.clipboard.writeText(items.map(item => workshopUrl(item.id)).join('\n'));
		} catch (error) {
			taskError($_('links_copy_failed', { values: { error: String(error) } }));
			return;
		}
		taskMessage($_('links_copied', { values: { count: items.length } }));
		playSound('success');
	}

	const ids = items => items.map(item => String(item.id));
	const subscribe = items => subscribeItems(ids(items));
	const unsubscribe = items => unsubscribeItems(items.map(item => ({ id: String(item.id), title: item.title })));

	function contextItems(addon) {
		const item = addon.workshop;
		if (selectable && $selection.active && selectedCount > 1 && $selection.items.has(item.id)) {
			return [
				{ icon: CirclePlus, label: $_('browse_subscribe_count', { values: { count: toSubscribe.length } }), click: () => subscribe(toSubscribe), disabled: !toSubscribe.length || !!$browseJob },
				{ icon: CircleMinus, label: $_('browse_unsubscribe_count', { values: { count: toUnsubscribe.length } }), click: () => unsubscribe(toUnsubscribe), disabled: !toUnsubscribe.length || !!$browseJob },
				{ icon: CloudDownload, label: $_('browse_download_count', { values: { count: downloadable.length } }), click: () => downloadItems(ids(downloadable)), disabled: !downloadable.length },
				{ icon: ListPlus, label: $_('collections_menu'), click: () => chooseCollections(ids(selectedItems)) },
				{ divider: true },
				{ icon: LinkChain, label: $_('copy_links'), click: () => copyLinks(selectedItems) },
			];
		}
		const subscribed = $subscribedIds.has(String(item.id));
		/** @type {import('../types').MenuItem[]} */
		const menu = [
			{ icon: Eye, label: $_('open'), click: () => openItem(String(item.id), item.title) },
			{ icon: ScanEye, label: $_('browse_quick_look'), click: () => quickLook = item },
		];
		if (item.kind !== 'collection') {
			menu.push(subscribed
				? { icon: CircleMinus, label: $_('unsubscribe'), click: () => unsubscribe([item]), disabled: !!$browseJob }
				: { icon: CirclePlus, label: $_('browse_subscribe'), click: () => subscribe([item]), disabled: !!$browseJob });
			if (item.kind === 'addon') menu.push({ icon: CloudDownload, label: $_('download'), click: () => downloadItems([String(item.id)]) });
			menu.push({ icon: ListPlus, label: $_('collections_menu'), click: () => chooseCollections([String(item.id)]) });
		}
		menu.push({ divider: true });
		menu.push({ icon: LinkOut, label: $_('steam_workshop'), click: () => invoke('open_url', { url: workshopUrl(item.id) }).catch(error => taskError(String(error))) });
		menu.push({ icon: LinkChain, label: $_('copy_link'), click: () => copyLinks([item]) });
		return menu;
	}

	const columnLabel = column => $_('browse_column_' + column);
</script>

<svelte:window on:keydown={onKeydown} on:pointerdown={dismissMenus} on:mouseup={onMouseup}/>

<section class="browse" bind:this={section}>
	<div class="page-toolbar">
		<div class="heading" class:plain-heading={!opened && !$browseOrigin}>
			{#if $browseOrigin}
				<button type="button" class="plain origin toolbar-button" aria-label={$_('browse_back_to', { values: { page: $_($browseOrigin.name) } })} use:tippy={$_('browse_back_to', { values: { page: $_($browseOrigin.name) } })} on:click={returnToOrigin}><ArrowLeft size="1rem"/><span class="toolbar-label">{$_('browse_back_to', { values: { page: $_($browseOrigin.name) } })}</span></button>
			{/if}
			{#if opened}
				<button type="button" class="plain crumb" on:click={closeAll}>{$_('browse_workshop')}</button>
				{#if stack.length > 1}
					<ChevronRight size="1rem"/>
					<button type="button" class="plain crumb" on:click={back}>{stack[stack.length - 2].title ?? stack[stack.length - 2].reference}</button>
				{/if}
				<ChevronRight size="1rem"/>
				<span class="current">{opened.title ?? opened.reference}</span>
			{:else}
				<span class="page-name">{$_('browse_workshop')}</span>
			{/if}
		</div>
		{#if !opened}
			<div class="toolbar-controls">
				<div class="toolbar-search">
					<Search size="1rem"/>
					<input type="search" bind:value={searchText} bind:this={searchInput} placeholder={$_('browse_search')} aria-label={$_('browse_search')} on:input={onSearchInput} on:keydown={searchKeydown}/>
				</div>
				<div class="toolbar-options">
					<ToolbarSort id="browse-sort-options">
						<select class="toolbar-select" value={query.sort} disabled={sorts.length < 2} aria-label={$_('workshop_sort')} use:tippy={$_('browse_sort_' + query.sort)} on:change={event => update({ sort: event.currentTarget.value })}>
							{#each sorts as sort}<option value={sort}>{$_('browse_sort_' + sort)}</option>{/each}
						</select>
						{#if query.sort === 'popular'}
							<select class="toolbar-select" value={query.trendDays} aria-label={$_('browse_period')} use:tippy={$_('browse_trend_' + query.trendDays)} on:change={event => update({ trendDays: Number(event.currentTarget.value) })}>
								{#each TREND_DAYS as days}<option value={days}>{$_('browse_trend_' + days)}</option>{/each}
							</select>
						{/if}
					</ToolbarSort>
					<button type="button" class="toolbar-button" class:active={filtersOpen} aria-pressed={filtersOpen} aria-label={$_('workshop_filters')} use:tippy={$_('workshop_filters')} on:click={toggleFilters}>
						<SlidersHorizontal size="1rem"/><span class="toolbar-label">{$_('workshop_filters')}{#if chips.length} ({chips.length}){/if}</span>
					</button>
				</div>
				<div class="toolbar-actions">
					<div class="view" role="group" aria-label={$_('browse_view')}>
						<button type="button" class="toolbar-button" class:active={view === 'grid'} aria-pressed={view === 'grid'} title={$_('browse_view_grid')} aria-label={$_('browse_view_grid')} on:click={() => setView('grid')}><LayoutGrid size="1rem"/></button>
						<button type="button" class="toolbar-button" class:active={view === 'list'} aria-pressed={view === 'list'} title={$_('browse_view_list')} aria-label={$_('browse_view_list')} on:click={() => setView('list')}><List size="1rem"/></button>
					</div>
					{#if view === 'list'}
						<div class="menu" bind:this={columnsMenu}>
							<button type="button" class="toolbar-button" aria-expanded={columnsOpen} aria-controls="browse-columns" title={$_('browse_columns')} aria-label={$_('browse_columns')} on:click={() => columnsOpen = !columnsOpen}><Columns3 size="1rem"/><ChevronDown size=".9rem"/></button>
							{#if columnsOpen}
								<fieldset id="browse-columns">
									<legend>{$_('browse_columns')}</legend>
									{#each COLUMNS as column}
										<label><input type="checkbox" checked={columns.includes(column)} on:change={event => toggleColumn(column, event.currentTarget.checked)}/>{columnLabel(column)}</label>
									{/each}
								</fieldset>
							{/if}
						</div>
					{:else}
						<CardSize/>
					{/if}
					{#if selectable}
						<button type="button" class="toolbar-button" class:active={$selection.active} aria-label={$_($selection.active ? 'done' : 'select')} use:tippy={$_($selection.active ? 'done' : 'select')} on:click={toggleSelecting}>
							{#if $selection.active}<Check size="1rem"/>{:else}<SquareCheck size="1rem"/>{/if}
							<span class="toolbar-label">{$_($selection.active ? 'done' : 'select')}</span>
						</button>
					{/if}
				</div>
			</div>
		{/if}
	</div>

	<div class="body">
		<div class="results-area" inert={!!opened} aria-hidden={!!opened}>
			<div class="modes" role="tablist" aria-label={$_('browse_mode')}>
				{#each KINDS as kind}
					<button type="button" role="tab" aria-selected={query.kind === kind} class:selected={query.kind === kind} on:click={() => update({ kind })}>{$_('browse_mode_' + kind)}</button>
				{/each}
			</div>
			<div class="content">
				{#if filtersOpen}
					<BrowseFilters {query} {tagOptions} onChange={update}/>
				{/if}
				<div class="results">
					{#if chips.length}
						<div class="chips">
							{#each chips as chip (chip.key)}
								<button type="button" class="chip" aria-label={$_('browse_remove_filter', { values: { filter: chip.label } })} on:click={() => clearChip(chip)}>{chip.label}<X size=".8rem"/></button>
							{/each}
							<button type="button" class="plain" on:click={resetFilters}>{$_('browse_clear_filters')}</button>
						</div>
					{/if}
					<p class="status" role="status">
						{#if pageStats.length}{$_('browse_scan_status', { values: { shown: total, scanned, total: matching } })}{/if}
						{#if query.source !== 'everyone'}<span class="limit">{$_('browse_source_limit')}</span>{/if}
					</p>
					{#if paused}
						<div class="panel">
							<span>{$_('browse_paused', { values: { scanned } })}</span>
							<button type="button" on:click={() => next.resume()}>{$_('browse_keep_scanning')}</button>
						</div>
					{/if}
					{#if selectable && $selection.active}
						<div class="panel page-selection">
							<div class="selection-summary">
								<span class="count">{$_('browse_selection_count', { values: { count: selectedCount } })}</span>
								<button type="button" class="plain selection-button" aria-label={$_('browse_select_loaded')} use:tippy={$_('browse_select_loaded')} on:click={selectAll}><ListChecks size="1rem"/><span class="toolbar-label">{$_('browse_select_loaded')}</span></button>
								<button type="button" class="plain selection-button" disabled={!selectedCount} aria-label={$_('clear_selection_label')} use:tippy={$_('clear_selection_label')} on:click={selection.clear}><Square size="1rem"/><span class="toolbar-label">{$_('clear_selection')}</span></button>
							</div>
							<div class="selection-actions">
								<button type="button" class="selection-button" disabled={!toSubscribe.length || !!$browseJob} aria-label={$_('browse_subscribe_count', { values: { count: toSubscribe.length } })} use:tippy={$_('browse_subscribe_count', { values: { count: toSubscribe.length } })} on:click={() => subscribe(toSubscribe)}><CirclePlus size="1rem"/><span class="toolbar-label">{$_('browse_subscribe_count', { values: { count: toSubscribe.length } })}</span></button>
								<button type="button" class="selection-button" disabled={!toUnsubscribe.length || !!$browseJob} aria-label={$_('browse_unsubscribe_count', { values: { count: toUnsubscribe.length } })} use:tippy={$_('browse_unsubscribe_count', { values: { count: toUnsubscribe.length } })} on:click={() => unsubscribe(toUnsubscribe)}><CircleMinus size="1rem"/><span class="toolbar-label">{$_('browse_unsubscribe_count', { values: { count: toUnsubscribe.length } })}</span></button>
								<button type="button" class="selection-button" disabled={!selectedCount} aria-label={$_('collections_menu')} use:tippy={$_('collections_menu')} on:click={() => chooseCollections(ids(selectedItems))}><ListPlus size="1rem"/><span class="toolbar-label">{$_('collections_menu')}</span></button>
								{#if query.kind === 'addon'}
									<button type="button" class="selection-button" disabled={!downloadable.length} aria-label={$_('browse_download_count', { values: { count: downloadable.length } })} use:tippy={$_('browse_download_count', { values: { count: downloadable.length } })} on:click={() => downloadItems(ids(downloadable))}><CloudDownload size="1rem"/><span class="toolbar-label">{$_('browse_download_count', { values: { count: downloadable.length } })}</span></button>
								{/if}
								<button type="button" class="selection-button" disabled={!selectedCount} aria-label={$_('copy_links')} use:tippy={$_('copy_links')} on:click={() => copyLinks(selectedItems)}><LinkChain size="1rem"/><span class="toolbar-label">{$_('copy_links')}</span></button>
							</div>
						</div>
					{/if}
					{#if $browseJob && (!$browseJob.quiet || $browseJob.retryIn)}
						<div class="panel job">
							<span id="browse-job-status">{$browseJob.retryIn ? $_('collections_save_throttled', { values: { seconds: $browseJob.retryIn } }) : $_($browseJob.action === 'subscribe' ? 'collections_subscribing' : 'bulk_unsubscribing', { values: { completed: $browseJob.completed, total: $browseJob.total } })}</span>
							<progress max={$browseJob.total} value={$browseJob.completed} aria-labelledby="browse-job-status"></progress>
							{#if $browseJob.stoppable}<button type="button" on:click={stopJob}>{$_('stop')}</button>{/if}
						</div>
					{/if}
					<AddonScroller bind:this={scroller} bind:total bind:more {next} {onClick} selection={selectable ? selection : null} quickSubscribe={selectable} {contextItems} {view} {columns} {columnLabel} {extra} label={$_('browse_workshop')} emptyMessage={$_('browse_no_results')} onSelectAll={selectable ? selectAll : null} onQuickLook={addon => quickLook = addon.workshop} placeholders={!paused}/>
				</div>
			</div>
		</div>
		{#if opened}
			<div class="detail-area">
				{#key opened.reference + ':' + stack.length}
					<BrowseDetail reference={opened.reference} onOpen={reference => openItem(reference)} onAuthor={showAuthor} onRequiring={showRequiring} onLoaded={workshop => itemLoaded(stack.length - 1, workshop)}/>
				{/key}
			</div>
		{/if}
	</div>
</section>

{#if quickLook}
	{#key quickLook.id}
		<BrowseQuickLook workshop={quickLook} onOpen={openFromQuickLook} onClose={closeQuickLook}/>
	{/key}
{/if}

<style>
	.browse {
		display: flex;
		flex-direction: column;
		height: 100%;
		min-height: 0;
	}
	.heading {
		display: flex;
		align-items: center;
		gap: .4rem;
		margin-inline-end: auto;
		min-width: 0;
	}
	.page-name, .current {
		font-weight: 600;
	}
	.current {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.selection-summary, .selection-actions, .chips, .panel {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: .5rem;
	}
	@container page-toolbar (max-width: 65rem) {
		.plain-heading { display: none; }
	}
	.body {
		position: relative;
		isolation: isolate;
		flex: 1;
		min-height: 0;
	}
	.results-area, .detail-area {
		position: absolute;
		inset: 0;
		display: flex;
		flex-direction: column;
		min-height: 0;
	}
	.detail-area {
		z-index: 2;
		background: var(--bg-content);
	}
	.content {
		display: flex;
		flex: 1;
		min-height: 0;
	}
	.results {
		--scroller-top: .5rem;
		display: flex;
		flex-direction: column;
		flex: 1;
		min-width: 0;
		min-height: 0;
	}
	.modes {
		display: flex;
		flex-wrap: wrap;
		gap: 1rem;
		padding: 0 1.5rem;
		border-bottom: 1px solid var(--border);
	}
	.modes button {
		padding: .5rem .1rem;
		border: 0;
		border-bottom: 2px solid transparent;
		border-radius: 0;
		background: none;
		color: var(--text-soft);
	}
	.modes button:hover:not(:disabled) {
		background: none;
		color: var(--text);
	}
	.modes button.selected {
		border-bottom-color: var(--neutral);
		color: var(--text);
		font-weight: 600;
	}
	.chips {
		padding: .6rem 1.5rem 0;
	}
	.chip {
		padding: .25rem .5rem;
		gap: .3rem;
		font-size: .85rem;
	}
	.status {
		display: flex;
		flex-wrap: wrap;
		gap: .25rem 1rem;
		min-height: 1.2em;
		margin: .75rem 1.5rem 0;
		color: var(--text-soft);
	}
	.limit {
		color: var(--text-muted);
	}
	.panel {
		gap: .5rem 1rem;
		margin: .5rem 1.5rem 0;
		padding: .5rem;
		padding-inline-start: 1rem;
		border: 1px solid var(--border);
		border-radius: 4px;
		background: var(--bg-panel);
	}
	.selection-actions { margin-inline-start: auto; }
	.panel button {
		padding: .45rem .7rem;
	}
	.count {
		font-weight: 600;
	}
	.job span {
		color: var(--text-soft);
	}
	progress {
		flex: 1;
		min-width: 8rem;
		height: .5rem;
		accent-color: var(--neutral);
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
	button:hover:not(:disabled), select:hover:not(:disabled) {
		background: var(--control-hover);
	}
	button:disabled, select:disabled {
		opacity: .45;
		cursor: default;
	}
	button.active {
		border-color: var(--neutral);
		background: var(--neutral-dark);
		color: #fff;
	}
	button.active:hover:not(:disabled) {
		background: var(--neutral);
	}
	button.plain {
		border-color: transparent;
		background: none;
		color: var(--link);
	}
	button.plain:hover:not(:disabled) {
		background: var(--control);
	}
	button.crumb {
		padding-inline: .25rem;
		color: var(--text);
	}
	button.origin {
		flex-shrink: 0;
		margin-inline-end: .35rem;
		padding-inline: .5rem;
	}
	button:focus-visible, select:focus-visible, input:focus-visible {
		outline: 2px solid var(--text);
		outline-offset: 2px;
	}
	.view {
		display: inline-flex;
		gap: .25rem;
	}
	.menu {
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
		padding: .4rem .25rem;
		cursor: pointer;
	}
	input[type='checkbox'] {
		accent-color: var(--neutral);
	}
</style>
