<script>
	import Square from '@lucide/svelte/icons/square';
	import ListChecks from '@lucide/svelte/icons/list-checks';
	import { tick } from 'svelte';
	import { writable } from 'svelte/store';
	import { _ } from 'svelte-i18n';
	import { invoke } from '@tauri-apps/api/core';
	import { Steam, installedAddonsRevision } from '../steam';
	import { saveSettings, settings } from '../settings.js';
	import { formatSize } from '../format.js';
	import ToolbarSort from '../components/ToolbarSort.svelte';
	import { tippy } from '../tippy.js';
	import { playSound } from '../sounds';
	import { taskError, taskMessage } from '../transactions.js';
	import { addonName, addonRemoval, addonRemovals, confirmRemoval, deleteRequest, removalJob, removedPaths, stopRemoval } from '../addon-removal.js';
	import { createSelection } from '../addon-selection.js';
	import Filter from '@lucide/svelte/icons/list-filter';
	import Search from '@lucide/svelte/icons/search';
	import SquareCheck from '@lucide/svelte/icons/square-check';
	import Check from '@lucide/svelte/icons/check';
	import FolderAdd from '@lucide/svelte/icons/folder-plus';
	import CircleMinus from '@lucide/svelte/icons/circle-minus';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import LinkChain from '@lucide/svelte/icons/link';
	import Folder from '@lucide/svelte/icons/folder';
	import ListPlus from '@lucide/svelte/icons/list-plus';
	import Link2Off from '@lucide/svelte/icons/link-2-off';
	import CirclePlus from '@lucide/svelte/icons/circle-plus';
	import { chooseCollections } from '../collections.js';
	import { browseJob, missingRequirements, subscribeItems } from '../browse.js';
	import CardSize from '../components/CardSize.svelte';
	import Loading from '../components/Loading.svelte';
	import AddonScroller from '../components/AddonScroller.svelte';
	import PreviewGMA from '../components/PreviewGMA.svelte';
	import DestinationSelect from '../components/DestinationSelect.svelte';

	/** @type {import('../types').AddonType[]} */
	const typeOptions = ['gamemode', 'map', 'weapon', 'vehicle', 'npc', 'entity', 'tool', 'effects', 'model', 'ServerContent', 'other'];
	const sortOptions = ['modified', 'installed', 'name', 'size', 'type'];
	const MAX_LOCATIONS = 10;
	let types = [...AppSettings.installed_addons_types];
	let sort = AppSettings.installed_addons_sort;
	let saved = { types, sort };
	let saveRequest = 0;
	let filtersOpen = false;
	$: filterLabel = $_('toolbar_filter_count', { values: { label: $_('workshop_filters'), shown: types.length, total: typeOptions.length } });
	let filterMenu;
	let filterButton;
	let query = '';
	let searchInput;

	let missingOnly = false;
	let missing = null;
	let missingRequest = 0;

	$: onlyIds = missingOnly && missing ? missing.addons : null;
	$: next = page => Steam.getInstalledAddons(page, sort, types, query, onlyIds);

	// Removals and rescans reload the shown pages in place instead of starting over at the top.
	let seenRevision = $installedAddonsRevision;
	$: if ($installedAddonsRevision !== seenRevision) {
		seenRevision = $installedAddonsRevision;
		scroller?.refresh();
	}

	function searchKeydown(event) {
		if (event.key !== 'Escape') return;
		event.preventDefault();
		if (query) query = '';
		else scroller?.focusCurrent();
	}

	function savePreferences(nextTypes, nextSort) {
		const request = ++saveRequest;
		types = nextTypes;
		sort = nextSort;
		selectAllRequest++;
		selection.clear();
		saveSettings({
			installed_addons_types: nextTypes,
			installed_addons_sort: nextSort,
		}).then(() => {
			saved = { types: nextTypes, sort: nextSort };
			AppSettings.installed_addons_types = nextTypes;
			AppSettings.installed_addons_sort = nextSort;
		}, () => {
			if (request !== saveRequest) return;
			types = saved.types;
			sort = saved.sort;
		});
	}

	function toggleType(value, checked) {
		savePreferences(typeOptions.filter(option => option === value ? checked : types.includes(option)), sort);
	}

	function dismissFilters(event) {
		if (filtersOpen && !filterMenu.contains(event.target)) filtersOpen = false;
	}

	let section;
	const visible = () => !!section && section.offsetParent !== null;

	function onKeydown(event) {
		if (event.defaultPrevented || !visible()) return;
		if (filtersOpen && event.key === 'Escape') {
			filtersOpen = false;
			filterButton.focus();
			return;
		}
		if ((event.ctrlKey || event.metaKey) && !event.altKey && event.key.toLowerCase() === 'f' && (event.target === document.body || section?.contains(event.target))) {
			event.preventDefault();
			searchInput?.focus();
			searchInput?.select();
			return;
		}
		if (event.altKey || !section?.contains(event.target) || event.target.closest('input, select, textarea')) return;
		if (event.key === 'Escape' && $selection.active) {
			event.preventDefault();
			selection.stop();
		} else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'a') {
			event.preventDefault();
			selectAll();
		}
	}

	let scroller;
	let total = 0;
	let returnFocus = null;

	function rememberFocus() {
		returnFocus = document.activeElement;
	}

	async function restoreFocus() {
		await tick();
		if (document.activeElement && document.activeElement !== document.body) return;
		if (returnFocus?.isConnected && returnFocus.getAttribute('role') !== 'option') returnFocus.focus({ preventScroll: true });
		else scroller?.focusCurrent();
		returnFocus = null;
	}

	let previewingGMA = false;
	const promises = writable([new Promise(() => {}), new Promise(() => {})]);
	function onClick(_, workshop, installed) {
		rememberFocus();
		previewingGMA = true;
		$promises = [workshop, installed];
	}

	function closePreview() {
		previewingGMA = false;
		restoreFocus();
	}

	const selection = createSelection();
	$: selectedPaths = [...$selection.items.keys()];
	$: selectedCount = selectedPaths.length;
	$: selectedSize = [...$selection.items.values()].reduce((size, gma) => size + (gma.size ?? 0), 0);
	$: selection.remove($removedPaths);
	$: scroller?.remove($removedPaths);

	let selectAllRequest = 0;
	async function selectAll() {
		const request = ++selectAllRequest;
		try {
			const addons = await invoke('browse_all_installed_addons', { sort, types, query, onlyIds });
			if (request === selectAllRequest) selection.setAll(addons.map(addon => [addon.installed.path, addon.installed]));
		} catch (error) {
			if (request === selectAllRequest) taskError($_('select_all_failed', { values: { error: String(error) } }));
		}
	}

	function toggleSelecting() {
		if ($selection.active) selection.stop();
		else selection.start();
	}

	async function checkMissing() {
		const request = ++missingRequest;
		try {
			const result = await missingRequirements();
			if (request === missingRequest) missing = result;
		} catch (error) {
			if (request !== missingRequest) return;
			missingOnly = false;
			taskError($_('installed_missing_failed', { values: { error: String(error) } }));
		}
	}

	function toggleMissing() {
		missingOnly = !missingOnly;
		missing = null;
		missingRequest++;
		selectAllRequest++;
		selection.clear();
		if (missingOnly) checkMissing();
	}

	async function subscribeMissing() {
		await subscribeItems(missing.items.map(item => item.id), { offer: false });
		if (missingOnly) checkMissing();
	}

	let removals = new Map();
	let removalsRevision = null;
	let removalsRequest = 0;
	let removalsTimer;
	function loadRemovals(paths, revision) {
		if (revision !== removalsRevision) {
			removals = new Map();
			removalsRevision = revision;
		}
		clearTimeout(removalsTimer);
		const missing = paths.filter(path => !removals.has(path));
		if (!missing.length) return;
		const request = ++removalsRequest;
		removalsTimer = setTimeout(() => {
			addonRemovals(missing).then(values => {
				if (request !== removalsRequest || revision !== removalsRevision) return;
				const known = new Map(removals);
				missing.forEach((path, index) => known.set(path, values[index]));
				removals = known;
			}, error => console.error(error));
		}, 100);
	}
	$: loadRemovals(selectedPaths, $installedAddonsRevision);
	$: unsubscribePaths = selectedPaths.filter(path => removals.get(path) === 'unsubscribe');
	$: deletePaths = selectedPaths.filter(path => removals.get(path) === 'delete');
	$: blockedCount = selectedPaths.filter(path => removals.has(path) && !removals.get(path)).length;
	$: linkIds = [...new Set([...$selection.items.values()].map(gma => gma.id).filter(id => id != null))];
	$: linklessCount = [...$selection.items.values()].filter(gma => gma.id == null).length;
	$: folders = new Map(selectedPaths.map(path => [path.slice(0, Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'))), path]));
	$: tooManyFolders = folders.size > MAX_LOCATIONS;
	$: unsubscribeLabel = $_($settings.unsubscribe_delete_files ? 'bulk_unsubscribe_delete' : 'bulk_unsubscribe', { values: { count: unsubscribePaths.length } });
	$: deleteLabel = $_('bulk_delete', { values: { count: deletePaths.length } });
	$: extractLabel = $_('bulk_extract_button', { values: { count: selectedCount } });
	$: bulkJob = $removalJob?.total > 1 ? $removalJob : null;

	let awaitingDialog = false;
	$: if (awaitingDialog && !$deleteRequest) {
		awaitingDialog = false;
		restoreFocus();
	}

	function openRemoval(items, unsubscribe) {
		rememberFocus();
		awaitingDialog = true;
		confirmRemoval(items, unsubscribe);
	}

	function removeSelected(unsubscribe) {
		const paths = unsubscribe ? unsubscribePaths : deletePaths;
		if (!paths.length || $removalJob) return;
		openRemoval(paths.map(path => ({ path, name: addonName(null, $selection.items.get(path)) })), unsubscribe);
	}

	let unsubscribeButton;
	async function deleteKey(addon) {
		if ($removalJob) return;
		if (selectedCount) {
			if (unsubscribePaths.length && deletePaths.length) unsubscribeButton?.focus();
			else if (unsubscribePaths.length || deletePaths.length) removeSelected(unsubscribePaths.length > 0);
			return;
		}
		const path = addon.installed.path;
		const removal = await addonRemoval(path);
		if (removal) openRemoval([{ path, name: addonName(addon.workshop, addon.installed) }], removal === 'unsubscribe');
	}

	let choosingDestination = false;
	function chooseDestination() {
		if (!selectedCount) return;
		rememberFocus();
		choosingDestination = true;
	}

	function cancelDestination() {
		choosingDestination = false;
		restoreFocus();
	}

	async function extractSelected(destination) {
		const paths = selectedPaths;
		cancelDestination();
		try {
			const queued = await invoke('extract_installed_addons', { paths, destination });
			if (queued) {
				taskMessage($_('bulk_extract_queued', { values: { count: queued } }));
				playSound('success');
			}
			if (queued < paths.length) taskMessage($_('bulk_extract_skipped', { values: { count: paths.length - queued } }));
		} catch (error) {
			taskError($_('bulk_extract_failed', { values: { error: String(error) } }));
		}
	}

	async function copyLinks() {
		if (!linkIds.length) return;
		const ids = linkIds;
		const skipped = linklessCount;
		try {
			await navigator.clipboard.writeText(ids.map(id => 'https://steamcommunity.com/sharedfiles/filedetails/?id=' + id).join('\n'));
		} catch (error) {
			taskError($_('links_copy_failed', { values: { error: String(error) } }));
			return;
		}
		taskMessage($_('links_copied', { values: { count: ids.length } }));
		playSound('success');
		if (skipped) taskMessage($_('links_skipped', { values: { count: skipped } }));
	}

	function openLocations() {
		if (!folders.size || tooManyFolders) return;
		for (const path of folders.values()) invoke('open_file_location', { path });
	}

	function contextItems(addon) {
		if (!$selection.active || selectedCount < 2 || !$selection.items.has(addon.installed?.path)) return null;
		return [
			{ icon: FolderAdd, label: extractLabel, click: chooseDestination },
			{ icon: CircleMinus, label: unsubscribeLabel, click: () => removeSelected(true), disabled: !unsubscribePaths.length || !!$removalJob },
			{ icon: Trash2, label: deleteLabel, click: () => removeSelected(false), disabled: !deletePaths.length || !!$removalJob },
			{ divider: true },
			{ icon: LinkChain, label: $_('copy_links'), click: copyLinks, disabled: !linkIds.length },
			{ icon: ListPlus, label: $_('collections_menu'), click: () => chooseCollections(linkIds), disabled: !linkIds.length },
			{ icon: Folder, label: $_('open_locations'), click: openLocations, disabled: !folders.size || tooManyFolders },
		];
	}
</script>

<svelte:window on:pointerdown={dismissFilters} on:keydown={onKeydown}/>

<section class="installed" bind:this={section}>
	<div class="page-toolbar">
		<div class="toolbar-search">
			<Search size="1rem"/>
			<input type="search" bind:value={query} bind:this={searchInput} placeholder={$_('installed_search')} aria-label={$_('installed_search')} on:keydown={searchKeydown}/>
		</div>
		<div class="toolbar-options">
			<ToolbarSort id="installed-addons-sort-options">
				<select class="toolbar-select" value={sort} aria-label={$_('workshop_sort')} use:tippy={$_('installed_sort_' + sort)} on:change={event => savePreferences(types, event.currentTarget.value)}>
					{#each sortOptions as value}<option {value}>{$_('installed_sort_' + value)}</option>{/each}
				</select>
			</ToolbarSort>
			<div class="filters" bind:this={filterMenu}>
				<button type="button" class="toolbar-button" aria-label={filterLabel} use:tippy={filterLabel} class:active={types.length !== typeOptions.length} aria-expanded={filtersOpen} aria-controls="installed-filters" bind:this={filterButton} on:click={() => filtersOpen = !filtersOpen}>
					<Filter size="1rem"/>
					<span class="toolbar-label">{filterLabel}</span>
				</button>
				{#if filtersOpen}
					<fieldset id="installed-filters">
						<legend>{$_('installed_types')}</legend>
						{#each typeOptions as value}
							<label>
								<input type="checkbox" checked={types.includes(value)} on:change={event => toggleType(value, event.currentTarget.checked)}/>
								{$_('addon_types.' + value)}
							</label>
						{/each}
					</fieldset>
				{/if}
			</div>
		</div>
		<div class="toolbar-actions">
			<button type="button" class="toolbar-button" class:active={missingOnly} aria-pressed={missingOnly} on:click={toggleMissing} aria-label={$_('installed_missing')} use:tippy={$_('installed_missing')}><Link2Off size="1rem"/><span class="toolbar-label">{$_('installed_missing')}</span></button>
			<CardSize/>
			<button type="button" class="toolbar-button" class:active={$selection.active} aria-label={$_($selection.active ? 'done' : 'select')} use:tippy={$_($selection.active ? 'done' : 'select')} on:click={toggleSelecting}>
				{#if $selection.active}<Check size="1rem"/>{:else}<SquareCheck size="1rem"/>{/if}
				<span class="toolbar-label">{$_($selection.active ? 'done' : 'select')}</span>
			</button>
		</div>
	</div>
	{#if missingOnly && !missing}
		<p class="status" role="status"><Loading inline size="1rem"/> {$_('installed_missing_checking')}</p>
	{:else if missingOnly && missing.items.length}
		<div class="panel">
			<span>{$_('installed_missing_summary', { values: { count: missing.items.length } })}</span>
			<div class="selection-actions">
				<button type="button" disabled={!!$browseJob} on:click={subscribeMissing}>{#if $browseJob}<Loading inline size="1rem"/>{:else}<CirclePlus size="1rem"/>{/if}{$_('browse_subscribe_count', { values: { count: missing.items.length } })}</button>
			</div>
		</div>
	{/if}
	{#if $selection.active}
		<div class="panel page-selection">
			<div class="selection-summary">
				<span class="count">{$_('browse_selection_count', { values: { count: selectedCount } })}</span>
				{#if selectedCount}<span class="size">{$formatSize(selectedSize)}</span>{/if}
				<button type="button" class="selection-button plain" on:click={selectAll} aria-label={$_('select_all_count', { values: { count: total } })} use:tippy={$_('select_all_count', { values: { count: total } })}><ListChecks size="1rem"/><span class="toolbar-label">{$_('select_all_count', { values: { count: total } })}</span></button>
				<button type="button" class="selection-button plain" disabled={!selectedCount} on:click={selection.clear} aria-label={$_('clear_selection_label')} use:tippy={$_('clear_selection_label')}><Square size="1rem"/><span class="toolbar-label">{$_('clear_selection')}</span></button>
			</div>
			<div class="selection-actions">
				<button type="button" class="selection-button" disabled={!selectedCount} on:click={chooseDestination} aria-label={$_('extract')} use:tippy={$_('extract')}><FolderAdd size="1rem"/><span class="toolbar-label">{$_('extract')}</span></button>
				<button type="button" class="selection-button" bind:this={unsubscribeButton} disabled={!unsubscribePaths.length || !!$removalJob} on:click={() => removeSelected(true)} aria-label={unsubscribeLabel} use:tippy={unsubscribeLabel}><CircleMinus size="1rem"/><span class="toolbar-label">{unsubscribeLabel}</span></button>
				<button type="button" class="selection-button" disabled={!deletePaths.length || !!$removalJob} on:click={() => removeSelected(false)} aria-label={deleteLabel} use:tippy={deleteLabel}><Trash2 size="1rem"/><span class="toolbar-label">{deleteLabel}</span></button>
				<span class="separator" aria-hidden="true"></span>
				<button type="button" class="selection-button" disabled={!linkIds.length} on:click={copyLinks} aria-label={$_('copy_links')} use:tippy={$_('copy_links')}><LinkChain size="1rem"/><span class="toolbar-label">{$_('copy_links')}</span></button>
				<button type="button" class="selection-button" disabled={!linkIds.length} on:click={() => chooseCollections(linkIds)} aria-label={$_('collections_menu')} use:tippy={$_('collections_menu')}><ListPlus size="1rem"/><span class="toolbar-label">{$_('collections_menu')}</span></button>
				<span use:tippy={tooManyFolders ? $_('open_locations_limit', { values: { max: MAX_LOCATIONS } }) : ''}>
					<button type="button" class="selection-button" disabled={!folders.size || tooManyFolders} on:click={openLocations} aria-label={$_('open_locations')} use:tippy={$_('open_locations')}><Folder size="1rem"/><span class="toolbar-label">{$_('open_locations')}</span></button>
				</span>
			</div>
			{#if blockedCount}<p class="note">{$_('bulk_cant_remove', { values: { count: blockedCount } })}</p>{/if}
		</div>
	{/if}
	<span class="sr-only" role="status">{$selection.active ? $_('selection_count', { values: { count: selectedCount } }) : ''}</span>
	{#if bulkJob}
		<div class="panel job">
			<span id="bulk-job-status">{$_(bulkJob.unsubscribe ? 'bulk_unsubscribing' : 'bulk_deleting', { values: { completed: bulkJob.completed, total: bulkJob.total } })}</span>
			<progress max={bulkJob.total} value={bulkJob.completed} aria-labelledby="bulk-job-status"></progress>
			<button type="button" on:click={stopRemoval}>{$_('stop')}</button>
		</div>
	{/if}
	{#if types.length === 0}
		<p class="status" role="status">{$_('installed_no_types')}</p>
	{:else}
		<div class="results">
			<AddonScroller bind:this={scroller} bind:total {next} {onClick} {selection} {contextItems} label={$_('installed_addons')} emptyMessage={query ? $_('installed_no_matches') : missingOnly ? $_('installed_missing_none') : null} onSelectAll={selectAll} onDelete={deleteKey}/>
		</div>
	{/if}
</section>

<PreviewGMA active={previewingGMA} {promises} cancel={closePreview}/>
<DestinationSelect active={choosingDestination} cancel={cancelDestination} callback={extractSelected} text={extractLabel} forceCreateFolder={true}/>

<style>
	.installed {
		display: flex;
		flex-direction: column;
		height: 100%;
		min-height: 0;
	}
	.panel, .selection-summary, .selection-actions {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: .75rem;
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
	.selection-summary, .selection-actions {
		gap: .5rem;
	}
	.selection-actions {
		margin-inline-start: auto;
	}
	.panel button {
		padding: .45rem .7rem;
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
	button:hover:not(:disabled), select:hover {
		background: var(--control-hover);
	}
	button:disabled {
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
	button:focus-visible, select:focus-visible, input[type='checkbox']:focus-visible {
		outline: 2px solid var(--text);
		outline-offset: 2px;
	}
	.count {
		font-weight: 600;
	}
	.size { color: var(--text-muted); }
	.separator {
		align-self: stretch;
		width: 1px;
		margin: .25rem;
		background: var(--border);
	}
	.note {
		flex-basis: 100%;
		margin: 0;
		color: var(--text-muted);
		font-size: .85rem;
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
	.sr-only {
		position: absolute;
		width: 1px;
		height: 1px;
		overflow: hidden;
		clip-path: inset(50%);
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
	.status {
		display: flex;
		align-items: center;
		gap: .5rem;
		margin: .5rem 1.5rem 0;
		color: var(--text-soft);
	}
	.results {
		flex: 1;
		min-height: 0;
	}
</style>
