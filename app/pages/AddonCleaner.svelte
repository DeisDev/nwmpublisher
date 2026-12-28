<script>
	import { _, locale } from 'svelte-i18n';
	import { invoke, Channel } from '@tauri-apps/api/core';
	import { onDestroy } from 'svelte';
	import { cleanerBusy } from '../update-check.js';
	import ScanSearch from '@lucide/svelte/icons/scan-search';
	import CircleCheck from '@lucide/svelte/icons/circle-check';
	import Search from '@lucide/svelte/icons/search';
	import Folder from '@lucide/svelte/icons/folder';
	import LinkOut from '@lucide/svelte/icons/external-link';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import Package from '@lucide/svelte/icons/package';
	import Loading from '../components/Loading.svelte';
	import Modal from '../components/Modal.svelte';
	import ToolbarSort from '../components/ToolbarSort.svelte';
	import { entryIndex, moveIndex, takesNavigationKey } from '../addon-selection.js';
	import { workshopUrl } from '../collections.js';
	import { formatSize } from '../format.js';
	import { saveSettings, settings } from '../settings.js';
	import { playSound } from '../sounds';
	import { tippy } from '../tippy.js';
	import { taskError, taskMessage } from '../transactions.js';

	const DETAILS_BATCH = 50;
	const sortOptions = ['size', 'name', 'location'];
	const locations = ['addons', 'cache', 'workshop', 'steam_cache'];

	let section;
	let list;
	let searchInput;

	let scan = null;
	// Files that left the list since the scan, as scan indices; the scan itself stays valid for the rest.
	let gone = new Set();
	let selected = new Set();
	let failures = new Map();
	let notes = null;
	let lastToggled = null;

	let query = '';
	let sort = 'size';
	let location = 'all';

	let busy = false;
	let confirming = false;
	let permanent = false;

	let details = {};
	let failedImages = {};
	let detailsProgress = null;
	let detailsError = null;
	let detailsRequest = 0;

	let operation = 0;
	let progress = null;
	let started = 0;
	let lastUpdate = 0;
	let now = Date.now();
	const clock = setInterval(() => { if (busy) now = Date.now(); }, 1000);
	$: cleanerBusy.set(busy);
	onDestroy(() => { cleanerBusy.set(false); clearInterval(clock); operation++; detailsRequest++; });

	$: elapsed = Math.max(0, Math.floor((now - started) / 1000));
	$: quietSeconds = Math.max(0, Math.floor((now - lastUpdate) / 1000));
	$: savedPermanent = !!$settings.addon_cleaner_permanent_delete;

	const locationOf = file => file.steamCache ? 'steam_cache' : file.source;
	const totalSize = files => files.reduce((size, file) => size + file.size, 0);

	$: remaining = scan ? scan.files.filter(file => !gone.has(file.index)) : [];
	$: shownLocations = locations.filter(value => remaining.some(file => locationOf(file) === value));
	$: if (location !== 'all' && !shownLocations.includes(location)) location = 'all';
	$: shown = filterFiles(remaining, query, location, sort, details, $locale);
	// Only files on the list right now can be removed, so a search never hides what the button acts on.
	$: chosen = shown.filter(file => selected.has(file.index));
	$: chosenSize = totalSize(chosen);
	$: query, sort, location, list?.scrollTo({ top: 0 });

	function filterFiles(files, query, location, sort, details, selectedLocale) {
		const words = query.toLowerCase().split(/\s+/).filter(Boolean);
		const name = file => details[file.workshopId]?.title ?? file.fileName;
		const collator = new Intl.Collator(selectedLocale === 'kr' ? 'ko' : selectedLocale ?? 'en', { numeric: true, sensitivity: 'base' });
		const bySize = (a, b) => b.size - a.size;
		const byName = (a, b) => collator.compare(name(a), name(b));
		const compare = {
			size: (a, b) => bySize(a, b) || byName(a, b),
			name: (a, b) => byName(a, b) || bySize(a, b),
			location: (a, b) => locations.indexOf(locationOf(a)) - locations.indexOf(locationOf(b)) || bySize(a, b),
		}[sort];
		return files.filter(file => {
			if (location !== 'all' && locationOf(file) !== location) return false;
			const text = `${name(file)} ${file.workshopId} ${file.path}`.toLowerCase();
			return words.every(word => text.includes(word));
		}).sort(compare);
	}

	function startProgress() {
		const current = ++operation;
		started = lastUpdate = now = Date.now();
		progress = { stage: 'subscriptions', completed: 0, total: null, found: 0 };
		return new Channel(update => {
			if (current !== operation || !busy) return;
			progress = update;
			lastUpdate = now = Date.now();
		});
	}

	function toggleFile(file, checked, range) {
		const next = new Set(selected);
		const from = range ? shown.findIndex(other => other.index === lastToggled) : -1;
		const to = shown.indexOf(file);
		const files = from < 0 ? [file] : shown.slice(Math.min(from, to), Math.max(from, to) + 1);
		for (const { index } of files) checked ? next.add(index) : next.delete(index);
		selected = next;
		lastToggled = file.index;
	}

	function selectShown(checked) {
		const next = new Set(selected);
		for (const { index } of shown) checked ? next.add(index) : next.delete(index);
		selected = next;
	}

	function cancelDetails() {
		detailsRequest++;
		detailsProgress = null;
	}

	/** Loads names and icons for every file in the background, so search and sorting cover the whole list. */
	async function loadDetails() {
		const scanId = scan?.scanId;
		if (!scanId) return;
		const current = ++detailsRequest;
		detailsError = null;
		const pending = new Map();
		for (const file of [...remaining].sort((a, b) => b.size - a.size)) {
			if (!details[file.workshopId] && !pending.has(file.workshopId)) pending.set(file.workshopId, file.index);
		}
		const indices = [...pending.values()];
		try {
			for (let start = 0; start < indices.length; start += DETAILS_BATCH) {
				detailsProgress = { completed: start, total: indices.length };
				const items = await invoke('addon_cleaner_details', { scanId, selected: indices.slice(start, start + DETAILS_BATCH) });
				if (current !== detailsRequest) return;
				details = { ...details, ...Object.fromEntries(items.map(item => [item.id, item])) };
			}
		} catch (err) {
			if (current === detailsRequest) detailsError = err;
		}
		if (current === detailsRequest) detailsProgress = null;
	}

	function errorText(value) {
		return value?.key ? $_(value.key, { values: { detail: value.detail } }) : String(value);
	}

	async function scanAddons() {
		busy = true;
		scan = null;
		gone = new Set();
		selected = new Set();
		failures = new Map();
		notes = null;
		lastToggled = null;
		query = '';
		location = 'all';
		failedImages = {};
		detailsError = null;
		cancelDetails();
		const onProgress = startProgress();
		try {
			const result = await invoke('scan_addon_cleaner', { onProgress });
			result.files.forEach((file, index) => file.index = index);
			scan = result;
			selected = new Set(result.files.map(file => file.index));
		} catch (err) {
			taskError(errorText(err));
		} finally {
			busy = false;
			operation++;
		}
		if (scan) {
			// Lets `remaining` update before the loader reads it.
			await Promise.resolve();
			loadDetails();
		}
	}

	function askToClean() {
		permanent = savedPermanent;
		confirming = true;
	}

	async function clean() {
		confirming = false;
		const files = chosen;
		if (permanent !== savedPermanent) saveSettings({ addon_cleaner_permanent_delete: permanent }).catch(() => {});
		busy = true;
		notes = null;
		cancelDetails();
		const onProgress = startProgress();
		try {
			const result = await invoke('clean_addons', { scanId: scan.scanId, selected: files.map(file => file.index), permanent, onProgress });
			const byPath = new Map(files.map(file => [file.path, file]));
			const removed = result.removed.map(path => byPath.get(path));
			const handled = [...result.removed, ...result.steamCache].map(path => byPath.get(path).index);
			gone = new Set([...gone, ...handled]);
			const kept = result.failed.filter(failure => byPath.has(failure.path) && !gone.has(byPath.get(failure.path).index));
			failures = new Map([...failures, ...kept.map(failure => [byPath.get(failure.path).index, failure.error])]);
			selected = new Set([...selected].filter(index => !gone.has(index) && !failures.has(index)));
			// Leftover folders have no row of their own to show the error on.
			const other = result.failed.filter(failure => !kept.includes(failure));
			if (result.steamCache.length || other.length) notes = { steamCache: result.steamCache.length, failed: other };
			if (result.failed.length) {
				taskError($_('cleaner_result', { values: { removed: removed.length, failed: result.failed.length } }));
			} else if (removed.length) {
				taskMessage($_(permanent ? 'cleaner_deleted' : 'cleaner_trashed', { values: { count: removed.length, size: $formatSize(totalSize(removed)) } }));
				playSound('success');
			}
		} catch (err) {
			taskError(errorText(err));
		} finally {
			busy = false;
			operation++;
		}
		await Promise.resolve();
		loadDetails();
	}

	function searchKeydown(event) {
		if (event.key !== 'Escape' || !query) return;
		event.preventDefault();
		query = '';
	}

	function onKeydown(event) {
		if (event.defaultPrevented || !shown.length && !query || !section || section.offsetParent === null || document.querySelector('dialog:modal')) return;
		const inside = event.target === document.body || section.contains(event.target);
		const command = (event.ctrlKey || event.metaKey) && !event.altKey;
		if (command && inside && event.key.toLowerCase() === 'f') {
			event.preventDefault();
			searchInput?.focus();
			searchInput?.select();
		} else if (command && inside && event.key.toLowerCase() === 'a' && !busy && !event.target.closest('input[type="search"], select')) {
			event.preventDefault();
			selectShown(true);
		} else {
			moveRow(event);
		}
	}

	function moveRow(event) {
		if (busy || !list || event.altKey || event.key === 'ArrowLeft' || event.key === 'ArrowRight') return;
		const rows = [...list.querySelectorAll('.file')];
		const current = rows.indexOf(event.target.closest?.('.file'));
		if (!rows.length || (current < 0 && !takesNavigationKey(event, list))) return;
		const start = current < 0 ? entryIndex(rows, -1, list) : current;
		const pageRows = Math.max(Math.floor(list.clientHeight / rows[start].offsetHeight), 1);
		const target = current < 0 && event.key.startsWith('Arrow') ? start : moveIndex(event.key, start, rows.length, 1, pageRows, false);
		if (target === null) return;
		event.preventDefault();
		rows[target].querySelector('input').focus({ preventScroll: true });
		rows[target].scrollIntoView({ block: 'nearest' });
	}
</script>

<svelte:window on:keydown={onKeydown}/>

<section class="cleaner" bind:this={section}>
	{#if remaining.length}
		<div class="page-toolbar">
			<div class="toolbar-search">
				<Search size="1rem"/>
				<input type="search" bind:value={query} bind:this={searchInput} placeholder={$_('cleaner_search')} aria-label={$_('cleaner_search')} on:keydown={searchKeydown}/>
			</div>
			<div class="toolbar-options">
				<ToolbarSort id="cleaner-sort-options">
					<select class="toolbar-select" bind:value={location} aria-label={$_('cleaner_location')} use:tippy={$_('cleaner_location')}>
						<option value="all">{$_('cleaner_all_locations')}</option>
						{#each shownLocations as value (value)}<option {value}>{$_('cleaner_source_' + value)}</option>{/each}
					</select>
					<select class="toolbar-select" bind:value={sort} aria-label={$_('workshop_sort')} use:tippy={$_('workshop_sort')}>
						{#each sortOptions as value (value)}<option {value}>{$_('cleaner_sort_' + value)}</option>{/each}
					</select>
				</ToolbarSort>
			</div>
			<div class="toolbar-actions">
				<button type="button" class="toolbar-button" on:click={scanAddons} disabled={busy} aria-label={$_('cleaner_scan_again')} use:tippy={$_('cleaner_scan_again')}><ScanSearch size="1rem"/><span class="toolbar-label">{$_('cleaner_scan_again')}</span></button>
			</div>
		</div>
		<div class="status">
			<span role="status">{$_('cleaner_showing', { values: { shown: shown.length, total: remaining.length, size: $formatSize(totalSize(shown)) } })}</span>
			{#if detailsProgress}
				<span class="muted"><Loading inline size=".8rem"/> {$_('cleaner_details_progress', { values: detailsProgress })}</span>
			{/if}
			<span class="muted account">{$_('cleaner_account', { values: { account: scan.account } })}</span>
		</div>
		{#if detailsError}
			<div class="panel">
				<span class="error" role="alert">{errorText(detailsError)}</span>
				<button type="button" disabled={busy} on:click={loadDetails}>{$_('cleaner_retry_details')}</button>
			</div>
		{/if}
	{/if}

	{#if busy && progress}
		<div class="panel progress-panel" class:centered={!remaining.length}>
			<div class="progress" role="status"><Loading inline size="1.25rem"/>
				<span>{$_(progress.stage === 'subscriptions' && progress.total === null ? 'cleaner_progress_connecting' : `cleaner_progress_${progress.stage}`, { values: { completed: progress.completed, found: progress.found, total: progress.total ?? 0 } })}</span>
			</div>
			{#if progress.total !== null && progress.total > 0}
				<progress value={progress.completed} max={progress.total} aria-label={$_(`cleaner_stage_${progress.stage}`)}></progress>
			{/if}
			{#if progress.path}<small class="current" title={progress.path}>{progress.path}</small>{/if}
			<small>{$_('cleaner_elapsed', { values: { seconds: elapsed } })}
				{#if quietSeconds >= 2}{' · '}{$_(progress.stage === 'subscriptions' ? 'cleaner_waiting_steam' : 'cleaner_last_update', { values: { seconds: quietSeconds } })}{/if}
			</small>
		</div>
	{:else if remaining.length}
		<div class="panel">
			<label class="select-all"><input type="checkbox" checked={!!shown.length && chosen.length === shown.length} indeterminate={!!chosen.length && chosen.length < shown.length} disabled={!shown.length} on:change={event => selectShown(event.currentTarget.checked)}>{$_('cleaner_select_all', { values: { count: shown.length } })}</label>
			<strong class="count" role="status">{$_('cleaner_selected', { values: { count: chosen.length, size: $formatSize(chosenSize) } })}</strong>
			<button type="button" class="remove" disabled={!chosen.length} on:click={askToClean}><Trash2 size="1rem"/>{$_(savedPermanent ? 'cleaner_delete_selected' : 'cleaner_trash_selected')}</button>
		</div>
	{/if}

	{#if notes && !busy}
		<div class="panel notes" role="status">
			{#if notes.steamCache}<p>{$_('cleaner_result_steam', { values: { count: notes.steamCache } })}</p>{/if}
			{#each notes.failed as failure}
				<p class="error"><span class="path">{failure.path}</span><br>{errorText(failure.error)}</p>
			{/each}
		</div>
	{/if}

	{#if remaining.length}
		{#if shown.length}
			<ul class="files scrollbar" class:busy bind:this={list} aria-label={$_('addon_cleaner')}>
				{#each shown as file (file.index)}
					{@const item = details[file.workshopId]}
					{@const failure = failures.get(file.index)}
					<li class="file" class:selected={selected.has(file.index)}>
						<label>
							<input type="checkbox" checked={selected.has(file.index)} disabled={busy} on:click={event => toggleFile(file, event.currentTarget.checked, event.shiftKey)}
								aria-label={$_('cleaner_select_file', { values: { name: item?.title ?? file.fileName } })}>
							<span class="preview">
								{#if item?.previewUrl && !failedImages[file.workshopId]}
									<img src={item.previewUrl} width="56" height="56" alt="" loading="lazy" decoding="async" on:error={() => failedImages = { ...failedImages, [file.workshopId]: true }}>
								{:else}<Package size={24}/>{/if}
							</span>
							<span class="file-info">
								<span class="title">{item?.title ?? file.fileName}</span>
								<small>{$_('cleaner_source_' + locationOf(file))} · {$_('cleaner_workshop_id', { values: { id: file.workshopId } })}{#if file.folder}{' · '}{$_('cleaner_empty_folder')}{/if}{#if item && !item.title}{' · '}{$_('cleaner_details_unavailable')}{/if}</small>
								<small class="path">{file.path}</small>
								{#if failure}<small class="error">{errorText(failure)}</small>{/if}
							</span>
							<span class="size">{$formatSize(file.size)}</span>
						</label>
						<button type="button" class="icon" aria-label={$_('open_addon_location')} use:tippy={$_('open_addon_location')} on:click={() => invoke('open_file_location', { path: file.path })}><Folder size="1rem"/></button>
						<a class="icon" href={workshopUrl(file.workshopId)} target="_blank" rel="noreferrer" aria-label={$_('open_workshop')} use:tippy={$_('open_workshop')}><LinkOut size="1rem"/></a>
					</li>
				{/each}
			</ul>
		{:else}
			<p class="empty" role="status">{$_('cleaner_no_matches')}</p>
		{/if}
	{:else if !busy}
		<div class="intro">
			{#if scan}<CircleCheck size="3rem" strokeWidth={1.5}/>{:else}<ScanSearch size="3rem" strokeWidth={1.5}/>{/if}
			<h2>{$_('addon_cleaner')}</h2>
			<p role="status">{$_(!scan ? 'cleaner_intro' : gone.size ? 'cleaner_done' : 'cleaner_empty')}</p>
			{#if scan}<p class="muted">{$_('cleaner_account', { values: { account: scan.account } })}</p>{/if}
			<button type="button" class="scan" on:click={scanAddons}><ScanSearch size="1rem"/>{$_(scan ? 'cleaner_scan_again' : 'cleaner_scan')}</button>
		</div>
	{/if}
</section>

{#if confirming}
	<Modal active={true} cancel={() => confirming = false} padding="1.5rem" labelledby="cleaner-confirm-title">
		<div class="confirmation">
			<h2 id="cleaner-confirm-title">{$_('addon_cleaner')}</h2>
			<p>{$_(permanent ? 'cleaner_confirm_delete' : 'cleaner_confirm_trash', { values: { count: chosen.length, size: $formatSize(chosenSize) } })}</p>
			<fieldset>
				<legend>{$_('cleaner_removal')}</legend>
				<label><input type="radio" name="cleaner-mode" value={false} bind:group={permanent}>{$_('cleaner_trash')}</label>
				<label><input type="radio" name="cleaner-mode" value={true} bind:group={permanent}>{$_('cleaner_permanent')}</label>
			</fieldset>
			<div class="actions">
				<button type="button" on:click={() => confirming = false}>{$_('cancel')}</button>
				<button type="button" class="remove" on:click={clean}><Trash2 size="1rem"/>{$_(permanent ? 'cleaner_permanent' : 'cleaner_trash')}</button>
			</div>
		</div>
	</Modal>
{/if}

<style>
	.cleaner { display: flex; flex-direction: column; height: 100%; min-height: 0; }
	h2 { margin: 0; font-size: 1.15rem; overflow-wrap: anywhere; }
	p { margin: 0; line-height: 1.5; }
	small, .muted { color: var(--text-muted); }
	small { display: block; margin-top: .2rem; font-size: .8rem; }
	.error { color: var(--text-error-soft); overflow-wrap: anywhere; }
	button, select {
		border: 1px solid var(--border-strong);
		border-radius: 4px;
		padding: .5rem .75rem;
		background: var(--control);
		color: var(--text);
		font: inherit;
		cursor: pointer;
	}
	button { display: inline-flex; align-items: center; justify-content: center; gap: .5rem; }
	button:hover:not(:disabled), select:hover { background: var(--control-hover); }
	button:disabled { opacity: .45; cursor: default; }
	button.scan { border-color: var(--neutral); background: var(--neutral); color: #fff; }
	button.remove { border-color: var(--error); background: var(--error); color: #fff; }
	button.scan:hover, button.remove:hover:not(:disabled) { filter: brightness(1.15); }
	button.scan:hover { background: var(--neutral); }
	button.remove:hover:not(:disabled) { background: var(--error); }
	button:focus-visible, select:focus-visible, input:not([type='search']):focus-visible, a:focus-visible { outline: 2px solid var(--text); outline-offset: 2px; }
	input { accent-color: var(--neutral); }
	.status { display: flex; flex-wrap: wrap; gap: .25rem 1rem; margin: .25rem 1.5rem 0; color: var(--text-soft); }
	.account { margin-inline-start: auto; }
	.panel {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: .5rem 1rem;
		margin: .75rem 1.5rem 0;
		padding: .5rem;
		padding-inline-start: 1rem;
		border: 1px solid var(--border);
		border-radius: 4px;
		background: var(--bg-panel);
	}
	.panel > :global(button) { margin-inline-start: auto; }
	.select-all { display: flex; align-items: center; gap: .75rem; cursor: pointer; }
	.count { font-weight: 600; }
	.notes { flex-direction: column; align-items: flex-start; max-height: 25%; overflow-y: auto; padding-block: .75rem; }
	.progress-panel { flex-direction: column; align-items: stretch; gap: .5rem; padding: 1rem; }
	.progress-panel.centered { width: min(36rem, calc(100% - 3rem)); margin: auto; }
	.progress { display: flex; align-items: center; gap: .75rem; }
	progress { width: 100%; height: .5rem; accent-color: var(--neutral); }
	.current { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.files { flex: 1; min-height: 0; margin: .75rem 0 0; padding: 0 1.5rem 1.5rem; list-style: none; }
	.files.busy { opacity: .6; }
	.file {
		display: flex;
		align-items: center;
		gap: .25rem;
		padding-inline-end: .75rem;
		background: var(--bg-preview);
		border-radius: 4px;
		content-visibility: auto;
		contain-intrinsic-size: auto none auto 5rem;
	}
	.file + .file { margin-top: .35rem; }
	.file:hover { background: var(--bg-hover); }
	.file.selected { background: color-mix(in srgb, var(--neutral) 18%, var(--bg-preview)); }
	.file label { display: flex; align-items: center; flex: 1; min-width: 0; gap: .75rem; padding: .65rem .75rem; cursor: pointer; }
	.files.busy label { cursor: default; }
	.file input { flex-shrink: 0; }
	.preview { display: flex; align-items: center; justify-content: center; width: 56px; height: 56px; flex-shrink: 0; border-radius: 4px; overflow: hidden; background: var(--bg-panel); color: var(--text-muted); }
	.preview img { width: 100%; height: 100%; object-fit: contain; }
	.file-info { flex: 1; min-width: 0; }
	.title { display: block; font-weight: 600; overflow-wrap: anywhere; }
	.path { overflow-wrap: anywhere; }
	.size { white-space: nowrap; font-weight: 600; font-variant-numeric: tabular-nums; }
	.icon { display: inline-flex; flex: none; padding: .5rem; border: 0; border-radius: 4px; background: none; color: var(--text-muted); }
	.icon:hover { background: var(--fill); color: var(--text); }
	.icon:focus-visible { outline-offset: -2px; }
	.empty { margin: 1rem 1.5rem; color: var(--text-soft); }
	.intro { display: flex; flex-direction: column; align-items: center; gap: .75rem; width: min(34rem, calc(100% - 3rem)); margin: auto; text-align: center; }
	.intro > :global(svg) { color: var(--text-muted); }
	.intro p { color: var(--text-soft); }
	.intro p.muted { color: var(--text-muted); }
	.intro button { margin-top: .5rem; }
	.confirmation { width: min(28rem, 70vw); }
	.confirmation h2 { margin-bottom: .5rem; }
	fieldset { display: flex; flex-direction: column; gap: .5rem; margin: 1rem 0 0; padding: .75rem; border: 1px solid var(--border); border-radius: 4px; }
	legend { padding: 0 .35rem; font-size: .85rem; color: var(--text-muted); }
	fieldset label { display: flex; align-items: center; gap: .5rem; cursor: pointer; }
	.actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: .75rem; margin-top: 1.5rem; }
</style>
