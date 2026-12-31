<script>
	import { _, locale } from 'svelte-i18n';
	import { createEventDispatcher, onDestroy } from 'svelte';
	import { invoke } from '@tauri-apps/api/core';
	import Search from '@lucide/svelte/icons/search';
	import Plus from '@lucide/svelte/icons/plus';
	import X from '@lucide/svelte/icons/x';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import Loading from './Loading.svelte';
	import DeleteWorkshopAddon from './DeleteWorkshopAddon.svelte';
	import Setting from './Setting.svelte';
	import WorkshopMedia from './WorkshopMedia.svelte';
	import { playSound } from '../sounds';
	import { taskError, taskMessage } from '../transactions.js';
	import { existingItems, mediaChanges, pendingCount, rebaseItems } from '../workshop-media.js';

	export let item;
	export let active = false;
	/** Whether the tab itself is showing. */
	export let visible = false;
	export let disabled = false;
	export let busy = false;
	export let dirty = false;
	export let loading = true;
	/** @type {(() => Promise<unknown>) | null} */
	export let beforeDelete = null;
	const dispatch = createEventDispatcher();
	const visibilityOptions = ['public', 'friends_only', 'private', 'unlisted'].map(option => [option, ['workshop_visibility_' + option]]);
	const labelOptions = ['nudity', 'violence', 'adult_only', 'gratuitous', 'mature'];
	let sessionId = null;
	let wasActive = false;
	let loadId = 0;
	let searchId = 0;
	let loaded = false;
	let canEdit = false;
	let original = [];
	let dependencies = [];
	let originalVisibility = null;
	let visibility = null;
	let details = null;
	let originalMedia = [];
	let media = [];
	let preparingMedia = false;
	let saving = false;
	let deleting = false;
	$: busy = saving || deleting;
	let originalLabels = [];
	let labels = [];
	let error = null;
	let needsReload = false;
	let query = '';
	let searchedQuery = '';
	let results = [];
	let total = 0;
	let page = 0;
	let searching = false;
	let searched = false;
	let announcement = '';

	$: syncSession(active, item.id);
	$: additions = dependencies.filter(entry => !original.some(old => old.id === entry.id));
	$: removals = original.filter(entry => !dependencies.some(current => current.id === entry.id));
	$: changedMedia = pendingCount(media);
	$: changedLabels = labelOptions.filter(label => labels.includes(label) !== originalLabels.includes(label));
	$: dirty = loaded && (additions.length > 0 || removals.length > 0 || visibility !== originalVisibility || changedMedia > 0 || changedLabels.length > 0 || preparingMedia);
	$: summary = [
		visibility !== originalVisibility && $_('workshop_visibility_changed'),
		changedMedia > 0 && $_('workshop_media_changed', { values: { count: changedMedia } }),
		changedLabels.length > 0 && $_('workshop_labels_changed', { values: { count: changedLabels.length } }),
		additions.length + removals.length > 0 && $_('workshop_requirements_changed', { values: { added: additions.length, removed: removals.length } }),
	].filter(Boolean).join(' · ');
	$: locked = disabled || busy || loading || !loaded || !canEdit;
	$: numberLocale = $locale === 'kr' ? 'ko' : ($locale ?? 'en');

	function syncSession(open, id) {
		if (open && (!wasActive || sessionId !== String(id))) {
			sessionId = String(id);
			loaded = false;
			query = '';
			results = [];
			searched = false;
			searching = false;
			searchId++;
			load(false);
		}
		wasActive = open;
	}

	async function load(preserveDraft, saved = false) {
		const requestId = ++loadId;
		const id = sessionId;
		loading = true;
		error = null;
		try {
			const loadedDetails = await invoke('workshop_details', { addonId: id });
			if (requestId !== loadId) return;
			details = loadedDetails;
			const pendingAdditions = dependencies.filter(entry => !original.some(old => old.id === entry.id));
			const pendingRemovals = original.filter(entry => !dependencies.some(current => current.id === entry.id));
			const visibilityChanged = visibility !== originalVisibility;
			original = details.dependencies;
			originalVisibility = details.item.visibility;
			if (!preserveDraft || !loaded) {
				dependencies = [...original];
				visibility = originalVisibility;
			} else {
				dependencies = [
					...original.filter(entry => !pendingRemovals.some(removed => removed.id === entry.id)),
					...pendingAdditions.filter(entry => !original.some(current => current.id === entry.id)),
				];
				if (!visibilityChanged) visibility = originalVisibility;
			}
			const keepExtras = preserveDraft && loaded && !saved;
			const toggled = keepExtras ? changedLabels : [];
			originalMedia = details.media;
			media = keepExtras ? rebaseItems(media, originalMedia) : existingItems(originalMedia);
			originalLabels = details.labels;
			labels = labelOptions.filter(label => originalLabels.includes(label) !== toggled.includes(label));
			canEdit = details.canEdit;
			loaded = true;
			needsReload = false;
			dispatch('details', details.item);
		} catch (err) {
			if (requestId === loadId) {
				error = String(err);
				needsReload = true;
				if (saved) discardExtras();
			}
		} finally {
			if (requestId === loadId) loading = false;
		}
	}

	/** Reloads from Steam, keeping unsaved changes. Resolves to the error, if any. */
	export async function refresh() {
		await load(true);
		return error;
	}

	function changeVisibility() {
		visibility = this.value;
	}

	function discardExtras() {
		media = existingItems(originalMedia);
		labels = [...originalLabels];
	}

	function discard() {
		dependencies = [...original];
		visibility = originalVisibility;
		discardExtras();
	}

	function toggleLabel(label) {
		labels = labels.includes(label) ? labels.filter(other => other !== label) : [...labels, label];
	}

	function add(entry) {
		if (locked || entry.banned || entry.id === sessionId || dependencies.some(current => current.id === entry.id)) return;
		dependencies = [...dependencies, entry];
		announcement = $_('workshop_dependency_added', { values: { title: entry.title ?? entry.id } });
	}

	function remove(entry) {
		dependencies = dependencies.filter(current => current.id !== entry.id);
		announcement = $_('workshop_dependency_removed', { values: { title: entry.title ?? entry.id } });
	}

	function onSearchInput() {
		searchId++;
		searching = false;
		searched = false;
		results = [];
	}

	async function search(more = false) {
		if (locked || searching || !query.trim()) return;
		const requestId = ++searchId;
		const term = more ? searchedQuery : query.trim();
		const nextPage = more ? page + 1 : 1;
		searching = true;
		if (!more) { results = []; searched = false; }
		try {
			const response = await invoke('search_required_addons', { query: term, page: nextPage });
			if (requestId !== searchId) return;
			results = more ? [...results, ...response.items.filter(entry => !results.some(current => current.id === entry.id))] : response.items;
			total = response.total;
			page = nextPage;
			searchedQuery = term;
			searched = true;
		} catch (err) {
			if (requestId === searchId) taskError(String(err));
		} finally {
			if (requestId === searchId) searching = false;
		}
	}

	async function save() {
		if (locked || !dirty || needsReload || preparingMedia) return;
		saving = true;
		error = null;
		try {
			const result = await invoke('save_workshop_settings', { request: {
				addonId: sessionId,
				originalDependencies: original.map(entry => entry.id),
				dependencies: dependencies.map(entry => entry.id),
				originalVisibility,
				visibility,
				media: mediaChanges(media, originalMedia),
				originalLabels,
				labels,
			} });
			const known = [...dependencies, ...original];
			original = result.dependencies.map(id => known.find(entry => entry.id === id) ?? { id, title: null, previewUrl: null, banned: null });
			originalVisibility = result.visibility;
			dispatch('saved');
			if (result.error) {
				error = result.error;
				needsReload = true;
			} else {
				dependencies = [...original];
				visibility = originalVisibility;
				taskMessage($_('workshop_settings_saved'));
				playSound('success');
				await load(true, true);
			}
		} catch (err) {
			error = String(err);
			needsReload = true;
		} finally {
			saving = false;
		}
	}

	onDestroy(() => { loadId++; searchId++; });
</script>

<div class="settings">
	<header><h3>{$_('workshop_settings')}</h3><p>{$_('workshop_settings_intro')}</p></header>
	{#if loading}<p class="notice" role="status"><Loading inline size="1rem"/> {$_('workshop_details_loading')}</p>{/if}
	{#if error}
		<div class="error" role="alert"><p>{error}</p><button type="button" disabled={loading || busy || disabled} on:click={() => load(true)}>{$_('workshop_reload_review')}</button></div>
	{/if}
	{#if loaded && !canEdit}<p class="notice">{$_('workshop_owner_only')}</p>{/if}
	{#if loaded}
		<div class="group">
			<Setting id="workshop-visibility" type="select" value={visibility} choices={visibilityOptions} help={$_('workshop_visibility_help_' + visibility)} disabled={locked} afterChange={changeVisibility}>{$_('workshop_settings_visibility')}</Setting>
		</div>
		{#if canEdit}
			{#key sessionId}<WorkshopMedia bind:items={media} bind:busy={preparingMedia} active={active && visible} disabled={locked}/>{/key}
			<section>
				<h3>{$_('workshop_labels')}</h3>
				<p>{$_('workshop_labels_help')}</p>
				<div class="group rows">
					{#each labelOptions as label}
						<Setting id={'workshop-label-' + label} type="bool" value={labels.includes(label)} help={$_('workshop_label_help_' + label)} disabled={locked} afterChange={() => toggleLabel(label)}>{$_('workshop_label_' + label)}</Setting>
					{/each}
				</div>
			</section>
		{/if}
		<section class="dependencies">
			<h3>{$_('workshop_required_addons')} <span class="count">{dependencies.length}</span></h3>
			<p>{$_('workshop_dependencies_help')}</p>
			<div class="group">
				{#if dependencies.length === 0}<p class="empty">{$_('workshop_no_dependencies')}</p>{/if}
				<ul class="addon-list">
					{#each dependencies as entry (entry.id)}
						<li class:pending={additions.some(added => added.id === entry.id)}>
							{#if entry.previewUrl}<img src={entry.previewUrl} alt="" loading="lazy"/>{:else}<div class="image-placeholder" aria-hidden="true">?</div>{/if}
							<div class="addon-text"><a href={`https://steamcommunity.com/sharedfiles/filedetails/?id=${entry.id}`} target="_blank" rel="noreferrer">{entry.title ?? $_('workshop_unavailable_addon')}<ExternalLink size=".75rem"/></a><small>{entry.id}{#if entry.banned}{' · '}{$_('workshop_banned')}{:else if !entry.title}{' · '}{$_('workshop_dependency_unavailable')}{/if}{#if additions.some(added => added.id === entry.id)}{' · '}<span class="pending-label">{$_('workshop_pending_addition')}</span>{/if}</small></div>
							<button type="button" class="icon-button" disabled={locked} on:click={() => remove(entry)} aria-label={$_('workshop_remove_dependency', { values: { title: entry.title ?? entry.id } })}><X size="1rem"/></button>
						</li>
					{/each}
				</ul>
				{#if removals.length}
					<div class="removed"><span>{$_('workshop_pending_removals')}</span>{#each removals as entry (entry.id)}<button type="button" disabled={locked} on:click={() => dependencies = [...dependencies, entry]}>{entry.title ?? entry.id} · {$_('workshop_undo')}</button>{/each}</div>
				{/if}
			</div>
			<form on:submit|preventDefault={() => search()}>
				<label for="dependency-search">{$_('workshop_find_addons')}</label>
				<div class="search-input"><input id="dependency-search" type="search" bind:value={query} on:input={onSearchInput} disabled={locked} maxlength="512" placeholder={$_('workshop_search_placeholder')}/><button type="submit" disabled={locked || searching || !query.trim()}><Search size="1rem"/>{$_('workshop_search')}</button></div>
				<p>{$_('workshop_search_help')}</p>
			</form>
			{#if searched}
				<p class="result-count" role="status">{results.length ? $_('workshop_search_results', { values: { count: total.toLocaleString(numberLocale) } }) : $_('workshop_search_empty')}</p>
				<ul class="addon-list search-results" class:group={results.length > 0}>
					{#each results as entry (entry.id)}
						{@const selected = dependencies.some(current => current.id === entry.id)}
						{@const self = entry.id === sessionId}
						<li>
							{#if entry.previewUrl}<img src={entry.previewUrl} alt="" loading="lazy"/>{:else}<div class="image-placeholder" aria-hidden="true">?</div>{/if}
							<div class="addon-text"><a href={`https://steamcommunity.com/sharedfiles/filedetails/?id=${entry.id}`} target="_blank" rel="noreferrer">{entry.title}<ExternalLink size=".75rem"/></a><small>{entry.id}{#if entry.banned}{' · '}{$_('workshop_banned')}{/if}</small></div>
							<button type="button" disabled={locked || selected || self || entry.banned} on:click={() => add(entry)} aria-label={$_('workshop_add_dependency', { values: { title: entry.title ?? entry.id } })}>{#if selected}{$_('workshop_added')}{:else if self}{$_('workshop_this_addon')}{:else}<Plus size=".85rem"/>{$_('workshop_add')}{/if}</button>
						</li>
					{/each}
				</ul>
				{#if page * 50 < total}<button type="button" disabled={locked || searching} on:click={() => search(true)}>{$_('workshop_load_more')}</button>{/if}
			{/if}
			{#if searching}<p class="notice" role="status"><Loading inline size="1rem"/> {$_('workshop_searching')}</p>{/if}
		</section>
	{/if}
	<slot></slot>
	{#if loaded && canEdit}<DeleteWorkshopAddon item={details.item} disabled={disabled || busy || loading || preparingMedia} {beforeDelete} bind:busy={deleting} on:deleted/>{/if}
</div>
<footer>
	<div class="save-status" aria-live="polite">{#if preparingMedia}{$_('workshop_media_preparing')}{:else if dirty}{summary}{:else}{$_('workshop_no_pending_changes')}{/if}</div>
	<div class="save-actions"><button type="button" disabled={locked || !dirty || preparingMedia} on:click={discard}>{$_('workshop_discard')}</button><button type="button" class="primary" disabled={locked || !dirty || needsReload || preparingMedia} on:click={save}>{#if saving}<Loading inline size="1rem"/>{/if}{$_(saving ? 'workshop_saving' : 'workshop_save_settings')}</button></div>
</footer>
<span class="sr-only" role="status">{announcement}</span>

<style>
	.settings { display: flex; flex-direction: column; gap: 1.5rem; overflow: auto; flex: 1; min-height: 0; padding: 0 .75rem 1.25rem 0; container: settings / inline-size; }
	.settings > :global(*) { flex-shrink: 0; }
	header { margin-bottom: -.9rem; }
	h3 { margin: 0 0 .35rem; font-size: .9rem; }
	p { margin: 0 0 .6rem; color: var(--text-muted); line-height: 1.4; font-size: .8rem; }
	header p { margin: 0; }
	.group { border: 1px solid var(--border); border-radius: 6px; background: var(--bg-panel); }
	.rows > :global(* + *) { border-top: 1px solid var(--border); }
	button, input { font: inherit; font-size: .85rem; border: 0; border-radius: 4px; color: var(--text); padding: .55rem .8rem; }
	button { display: inline-flex; align-items: center; justify-content: center; gap: .5rem; cursor: pointer; flex-shrink: 0; background: var(--control); line-height: 1.2; transition: background-color .1s; }
	button:hover:enabled { background: var(--control-hover); }
	button:disabled { background: var(--control); color: var(--text-muted); cursor: default; }
	button:focus-visible, a:focus-visible { outline: 2px solid #127cff; outline-offset: 1px; }
	input { min-width: 0; flex: 1; background: var(--fill); box-shadow: 0 0 2px rgba(0,0,0,.4); }
	input:focus { outline: none; box-shadow: inset 0 0 0 1.5px #127cff; }
	input:disabled { color: var(--text-muted); cursor: default; }
	.icon-button { padding: .55rem; }
	label { display: block; font-size: .9rem; margin-bottom: .5rem; }
	.count { margin-inline-start: .3rem; color: var(--text-muted); font-weight: 400; }
	.addon-list { list-style: none; margin: 0; padding: 0; }
	li { display: flex; align-items: center; gap: .75rem; padding: .6rem 1rem; }
	li + li { border-top: 1px solid var(--border); }
	li.pending { background: color-mix(in srgb, var(--neutral) 12%, transparent); }
	li img, .image-placeholder { width: 2.4rem; height: 2.4rem; border-radius: 4px; flex-shrink: 0; object-fit: cover; background: var(--control); }
	.image-placeholder { display: grid; place-items: center; color: var(--text-muted); }
	.addon-text { min-width: 0; flex: 1; }
	a { display: flex; align-items: center; gap: .3rem; color: var(--link); overflow-wrap: anywhere; font-size: .9rem; text-decoration: none; }
	a:hover { text-decoration: underline; }
	small { display: block; color: var(--text-muted); font-size: .8rem; margin-top: .15rem; overflow-wrap: anywhere; }
	.pending-label { color: var(--text); }
	.empty { margin: 0; padding: .8rem 1rem; }
	.removed { display: flex; flex-wrap: wrap; align-items: center; gap: .5rem .75rem; padding: .6rem 1rem; border-top: 1px solid var(--border); color: var(--text-muted); font-size: .8rem; }
	.removed button { font-size: inherit; padding: .4rem .6rem; }
	form { margin-top: 1rem; }
	form p { margin: .4rem 0 0; }
	.search-input { display: flex; gap: .5rem; }
	.result-count { margin: .8rem 0 .5rem; }
	.search-results { margin-bottom: .6rem; }
	.error { background: var(--error-dark); color: #fff; padding: .8rem 1rem; border-radius: 4px; overflow-wrap: anywhere; }
	.error p { color: inherit; }
	.notice { display: flex; gap: .5rem; align-items: center; margin: 0; }
	footer { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: .5rem 1rem; flex-shrink: 0; border-top: 1px solid var(--border); padding-top: .75rem; }
	.save-status { color: var(--text-muted); font-size: .8rem; }
	.save-actions { display: flex; justify-content: flex-end; gap: .5rem; flex-wrap: wrap; margin-inline-start: auto; }
	.primary { background: var(--neutral); color: #fff; text-shadow: 0 1px rgba(0,0,0,.6); }
	.primary:hover:enabled { background: var(--neutral-dark); color: #fff; }
	.sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
</style>
