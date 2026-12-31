<script>
	import { _, locale } from 'svelte-i18n';
	import { Channel, invoke } from '@tauri-apps/api/core';
	import IconOptimizer from './IconOptimizer.svelte';
	import { createEventDispatcher, onDestroy } from 'svelte';
	import { on } from 'svelte/events';
	import { collectionUpdateBlocked } from '../update-check.js';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import SquareCheck from '@lucide/svelte/icons/square-check';
	import Check from '@lucide/svelte/icons/check';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import Eye from '@lucide/svelte/icons/eye';
	import BellPlus from '@lucide/svelte/icons/bell-plus';
	import CloudDownload from '@lucide/svelte/icons/cloud-download';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import Search from '@lucide/svelte/icons/search';
	import Plus from '@lucide/svelte/icons/plus';
	import X from '@lucide/svelte/icons/x';
	import ImagePlus from '@lucide/svelte/icons/image-plus';
	import ListChecks from '@lucide/svelte/icons/list-checks';
	import ListX from '@lucide/svelte/icons/list-x';
	import Square from '@lucide/svelte/icons/square';
	import Copy from '@lucide/svelte/icons/copy';
	import FolderSync from '@lucide/svelte/icons/folder-sync';
	import ArrowLeftRight from '@lucide/svelte/icons/arrow-left-right';
	import CircleStop from '@lucide/svelte/icons/circle-stop';
	import Loading from './Loading.svelte';
	import Modal from './Modal.svelte';
	import ToolbarSort from './ToolbarSort.svelte';
	import Timestamp from './Timestamp.svelte';
	import BBCodeEditor from './BBCodeEditor.svelte';
	import CollectionItemRow from './CollectionItemRow.svelte';
	import { taskError, taskMessage } from '../transactions.js';
	import { formatSize } from '../format.js';
	import { playSound } from '../sounds';
	import { settings } from '../settings.js';
	import { tippy } from '../tippy.js';
	import { showPrompt } from '../modals.js';
	import { stopRemoval } from '../addon-removal.js';
	import { collections, compareTitles, copyWorkshopIds, ensureSnapshot, includeExtras, loadCollections, loadSnapshot, mirrors, planSync, setIncludeExtras, setMirror, setSubscribeOnAdd, subscribeOnAdd, subscriptionSnapshot, workshopUrl } from '../collections.js';

	/** The collection as `my_collections` returns it, or null for a new one.
	 * @type {{ id: string, fields: { title: string, description: string, visibility: string, items: string[] }, previewUrl: string | null, views: number | null, timeUpdated: number } | null} */
	export let collection = null;
	export let others = [];

	const dispatch = createEventDispatcher();
	const visibilityOptions = ['public', 'friends_only', 'private', 'unlisted'];
	const itemSortOptions = ['order', 'title', 'size', 'updated'];
	const titleMaxBytes = 128;
	const descriptionMaxBytes = 7999;
	const encoder = new TextEncoder();
	const problemsShown = 10;

	const creating = !collection;
	const id = collection?.id ?? null;
	let original = collection?.fields ?? { title: '', description: '', visibility: 'private', items: [] };
	let title = original.title;
	let description = original.description;
	let visibility = original.visibility;
	let items = [...original.items];
	let previewUrl = collection?.previewUrl ?? null;
	let preview = null;
	let picker;
	let imageBusy = false;
	let historyKey = 0;
	let titleTouched = false;
	let tab = creating ? 'details' : 'items';
	let saving = false;
	let saveProgress = null;
	let stopping = false;
	let reloading = false;
	let error = null;
	let needsReload = false;
	let destroyed = false;
	onDestroy(() => { collectionUpdateBlocked.set(false); destroyed = true; searchId++; });

	let entries = new Map();
	let entriesLoading = 0;
	let entriesError = null;
	const requested = new Set();

	async function loadEntries(ids, refresh = false) {
		const missing = [...new Set(ids)].filter(item => (refresh || !entries.has(item)) && !requested.has(item));
		if (!missing.length) return;
		missing.forEach(item => requested.add(item));
		entriesLoading++;
		entriesError = null;
		try {
			const lookup = await invoke('collection_entries', { references: missing });
			if (destroyed) return;
			const next = new Map(entries);
			for (const entry of lookup.entries) next.set(entry.id, entry);
			entries = next;
		} catch (err) {
			if (!destroyed) entriesError = String(err);
		} finally {
			missing.forEach(item => requested.delete(item));
			entriesLoading--;
		}
	}
	if (!creating) loadEntries(items);

	function findMissing(items, entries) {
		const present = new Set(items);
		const missing = new Map();
		for (const item of items) {
			for (const dependency of entries.get(item)?.dependencies ?? []) {
				if (present.has(dependency)) continue;
				if (!missing.has(dependency)) missing.set(dependency, []);
				missing.get(dependency).push(item);
			}
		}
		return missing;
	}

	function findDuplicates(items, others) {
		const duplicates = new Map();
		for (const item of items) {
			const list = others.filter(other => other.fields.items.includes(item));
			if (list.length) duplicates.set(item, list);
		}
		return duplicates;
	}

	$: originalSet = new Set(original.items);
	$: itemSet = new Set(items);
	$: additions = items.filter(item => !originalSet.has(item));
	$: removals = original.items.filter(item => !itemSet.has(item));
	$: detailsChanged = title !== original.title || description !== original.description || visibility !== original.visibility || !!preview;
	$: collectionDirty = additions.length > 0 || removals.length > 0 || detailsChanged;
	$: pendingSubscribe = items.filter(item => toSubscribe.has(item));
	$: dirty = creating || collectionDirty || pendingSubscribe.length > 0;
	$: titleBytes = encoder.encode(title).length;
	$: descriptionBytes = encoder.encode(description).length;
	$: titleError = !title.trim() ? $_('collections_title_required') : titleBytes > titleMaxBytes ? $_('collections_title_too_long', { values: { max: titleMaxBytes } }) : null;
	$: descriptionError = descriptionBytes > descriptionMaxBytes ? $_('collections_description_too_long', { values: { max: descriptionMaxBytes } }) : null;
	$: invalid = !!titleError || !!descriptionError;
	$: locked = saving || reloading || needsReload;
	$: collectionUpdateBlocked.set(dirty || saving || imageBusy || !!subscribing || !!reverseRun);
	$: numberLocale = $locale === 'kr' ? 'ko' : ($locale ?? 'en');
	$: totalSize = items.reduce((size, item) => size + (entries.get(item)?.fileSize ?? 0), 0);
	$: missingRequirements = findMissing(items, entries);
	$: loadEntries([...missingRequirements.keys()]);
	$: withStatus = status => items.filter(item => entries.get(item)?.status === status);
	$: unavailable = withStatus('unavailable');
	$: banned = withStatus('banned');
	$: unsupported = withStatus('unsupported');
	$: duplicates = findDuplicates(items, others);
	$: problemCount = unavailable.length + banned.length + unsupported.length + missingRequirements.size;
	$: otherNames = item => duplicates.get(item)?.map(other => other.fields.title).join(', ') ?? '';

	let itemQuery = '';
	let itemSort = 'order';
	let selectedItems = new Set();
	let selectionAnchor = null;
	let selectMode = false;
	$: selecting = selectMode || selectedItems.size > 0;
	$: shownItems = sortItems(items, entries, itemQuery, itemSort);

	function sortItems(items, entries, query, sort) {
		const term = query.trim().toLocaleLowerCase();
		const list = items.filter(item => !term || item === term || (entries.get(item)?.title ?? '').toLocaleLowerCase().includes(term));
		if (sort === 'title') list.sort((a, b) => compareTitles(entries.get(a)?.title ?? a, entries.get(b)?.title ?? b));
		else if (sort === 'size') list.sort((a, b) => (entries.get(b)?.fileSize ?? 0) - (entries.get(a)?.fileSize ?? 0));
		else if (sort === 'updated') list.sort((a, b) => (entries.get(b)?.timeUpdated ?? 0) - (entries.get(a)?.timeUpdated ?? 0));
		return list;
	}

	function toggleItem(item, checked) {
		selectionAnchor = item;
		const next = new Set(selectedItems);
		if (checked) next.add(item);
		else next.delete(item);
		selectedItems = next;
	}

	function replaceSelection(list) {
		selectedItems = new Set(list);
		selectionAnchor = null;
	}

	function toggleSelecting() {
		selectMode = !selecting;
		replaceSelection([]);
	}

	function selectRange(item, fallback = item) {
		if (!shownItems.includes(selectionAnchor)) selectionAnchor = fallback;
		const anchor = shownItems.indexOf(selectionAnchor);
		const end = shownItems.indexOf(item);
		const range = shownItems.slice(Math.min(anchor, end), Math.max(anchor, end) + 1);
		selectedItems = new Set([...selectedItems, ...range]);
	}

	function selectCheckbox(event) {
		const checkbox = event.currentTarget;
		if (event.shiftKey && !event.altKey) {
			selectRange(checkbox.value);
			checkbox.checked = true;
		} else toggleItem(checkbox.value, checkbox.checked);
	}

	function checkboxForRowClick(event) {
		if (locked || event.defaultPrevented || event.altKey || event.button !== 0 || event.target.closest('button, input')) return null;
		return event.target.closest('li')?.querySelector('input[type=checkbox]');
	}

	function selectWithModifiers(list) {
		const stopMousedown = on(list, 'mousedown', event => {
			if (event.shiftKey && checkboxForRowClick(event)) event.preventDefault();
		});
		const stopClick = on(list, 'click', event => {
			if (!selecting && !event.shiftKey && !event.ctrlKey && !event.metaKey) return;
			const checkbox = checkboxForRowClick(event);
			if (!checkbox) return;
			event.preventDefault();
			const item = checkbox.value;
			if (event.shiftKey) selectRange(item);
			else toggleItem(item, !selectedItems.has(item));
			checkbox.focus({ preventScroll: true });
		});
		return { destroy() { stopMousedown(); stopClick(); } };
	}

	function extendSelection(event) {
		if (locked || !event.shiftKey || event.altKey || !['ArrowUp', 'ArrowDown'].includes(event.key)) return;
		const checkbox = event.currentTarget;
		const row = checkbox.closest('li');
		const adjacent = event.key === 'ArrowUp' ? row.previousElementSibling : row.nextElementSibling;
		event.preventDefault();
		const next = adjacent?.querySelector('input[type=checkbox]');
		if (!next) return;
		selectRange(next.value, checkbox.value);
		next.focus({ preventScroll: true });
		next.scrollIntoView({ block: 'nearest' });
	}

	function addItems(list) {
		const fresh = list.filter(entry => entry.status === 'available' && entry.id !== id && !itemSet.has(entry.id));
		if (!fresh.length) return 0;
		const next = new Map(entries);
		for (const entry of fresh) next.set(entry.id, entry);
		entries = next;
		items = [...items, ...fresh.map(entry => entry.id)];
		return fresh.length;
	}

	function removeItems(list) {
		const remove = new Set(list);
		items = items.filter(item => !remove.has(item));
		selectedItems = new Set([...selectedItems].filter(item => !remove.has(item)));
		if (remove.has(selectionAnchor)) selectionAnchor = null;
		toSubscribe = new Set([...toSubscribe].filter(item => !remove.has(item)));
	}

	function restoreItem(item) {
		items = [...items, item];
	}

	let toSubscribe = new Set();
	// Split around the names so each one can be a button, wherever a translation puts them.
	$: neededByParts = $_('collections_needed_by', { values: { names: '' } }).split('').map(part => part.trim());

	function addMissing(list) {
		if (addItems(list) && $subscribeOnAdd) toSubscribe = new Set([...toSubscribe, ...list.map(entry => entry.id)]);
	}

	function toggleSubscribeOnAdd(checked) {
		setSubscribeOnAdd(checked).catch(() => {});
	}

	async function showProblems(problems, title) {
		playSound('error');
		const shown = problems.slice(0, problemsShown);
		if (problems.length > problemsShown) shown.push($_('bulk_removal_more', { values: { count: problems.length - problemsShown } }));
		await showPrompt({ title, message: shown.join('\n') });
	}

	let query = '';
	let searchedQuery = '';
	let results = [];
	let total = 0;
	let page = 0;
	let searching = false;
	let searched = false;
	let searchId = 0;
	let adding = new Set();

	function onSearchInput() {
		searchId++;
		searching = false;
		searched = false;
		results = [];
	}

	async function search(more = false) {
		if (locked || searching || !query.trim()) return;
		const request = ++searchId;
		const term = more ? searchedQuery : query.trim();
		const nextPage = more ? page + 1 : 1;
		searching = true;
		if (!more) { results = []; searched = false; }
		try {
			const response = await invoke('search_required_addons', { query: term, page: nextPage });
			if (request !== searchId) return;
			results = more ? [...results, ...response.items.filter(entry => !results.some(current => current.id === entry.id))] : response.items;
			total = response.total;
			page = nextPage;
			searchedQuery = term;
			searched = true;
		} catch (err) {
			if (request === searchId) taskError(String(err));
		} finally {
			if (request === searchId) searching = false;
		}
	}

	async function addResult(result) {
		adding = new Set(adding).add(result.id);
		try {
			const lookup = await invoke('collection_entries', { references: [result.id] });
			if (!addItems(lookup.entries)) taskError($_('collections_cannot_add', { values: { title: result.title ?? result.id } }));
		} catch (err) {
			taskError(String(err));
		} finally {
			const next = new Set(adding);
			next.delete(result.id);
			adding = next;
		}
	}

	let addingItems = false;
	let pasteText = '';
	let pasting = false;

	async function addPasted() {
		const references = pasteText.split(/[\s,]+/).filter(Boolean);
		if (locked || pasting || !references.length) return;
		pasting = true;
		try {
			const lookup = await invoke('collection_entries', { references });
			const added = addItems(lookup.entries);
			taskMessage($_('collections_paste_result', { values: { added, skipped: references.length - added } }));
			if (added) {
				pasteText = '';
				playSound('success');
			}
		} catch (err) {
			taskError(String(err));
		} finally {
			pasting = false;
		}
	}

	function discard() {
		picker?.cancel();
		title = original.title;
		description = original.description;
		visibility = original.visibility;
		items = [...original.items];
		preview = null;
		replaceSelection([]);
		toSubscribe = new Set();
		historyKey++;
	}

	/** Drops sync removals of items subscribed to in Steam since the comparison. */
	async function keepResubscribed() {
		const pending = removals.filter(item => stagedBySync.has(item));
		if (!pending.length) return;
		const local = new Set(await invoke('local_subscribed_ids'));
		const resubscribed = pending.filter(item => local.has(item));
		if (!resubscribed.length) return;
		items = [...items, ...resubscribed];
		taskMessage($_('collections_sync_resubscribed', { values: { count: resubscribed.length } }));
	}

	function countChanges(before, after) {
		const beforeSet = new Set(before);
		const afterSet = new Set(after);
		return after.filter(item => !beforeSet.has(item)).length + before.filter(item => !afterSet.has(item)).length;
	}

	async function save() {
		if (locked || imageBusy || !dirty || invalid || subscribeBusy) return;
		saving = true;
		stopping = false;
		error = null;
		try {
			if (creating) {
				const created = await invoke('create_collection', { draft: { title, description, visibility, preview: preview ? { data: preview.dataUrl } : null } });
				playSound('success');
				dispatch('created', created);
				return;
			}
			if ((!collectionDirty || await saveCollection()) && await subscribePending()) {
				taskMessage($_('collections_saved'));
				playSound('success');
			}
		} catch (err) {
			if (creating) {
				taskError(String(err));
			} else {
				error = String(err);
				needsReload = true;
			}
		} finally {
			saving = false;
			saveProgress = null;
		}
	}

	async function saveCollection() {
		try {
			await keepResubscribed();
		} catch (err) {
			taskError(String(err));
			return false;
		}
		const before = original.items;
		saveProgress = { completed: 0, total: countChanges(before, items), retryIn: null };
		const result = await invoke('save_collection', {
			request: {
				collectionId: id,
				original,
				desired: { title, description, visibility, items },
				preview: preview ? { data: preview.dataUrl } : null,
			},
			onProgress: new Channel(update => { if (saving) saveProgress = update; }),
		});
		original = result.saved;
		if (result.previewSaved) {
			picker?.cancel();
			previewUrl = preview.dataUrl;
			preview = null;
		}
		if (result.error) {
			error = result.error;
			needsReload = true;
		} else if (result.stopped) {
			taskMessage($_('collections_save_stopped', { values: { saved: countChanges(before, original.items), pending: countChanges(original.items, items) } }));
		} else {
			title = original.title;
			description = original.description;
			visibility = original.visibility;
			items = [...original.items];
		}
		dispatch('saved');
		return !result.error && !result.stopped;
	}

	/** Runs once the collection is saved, so every marked item is in it. Unfinished items stay marked for the next save. */
	async function subscribePending() {
		const ids = items.filter(item => toSubscribe.has(item));
		if (!ids.length) return true;
		saveProgress = { subscribing: true, completed: 0, total: ids.length, retryIn: null };
		let result;
		try {
			result = await invoke('subscribe_workshop_items', { ids, onProgress: new Channel((/** @type {{ completed: number, total: number, retryIn: number | null }} */ update) => { if (saving) saveProgress = { subscribing: true, ...update }; }) });
		} catch (err) {
			taskError(String(err));
			return false;
		}
		if ($subscriptionSnapshot.data) loadSnapshot();
		const failed = new Set(result.failures.map(failure => failure.id));
		const finished = !result.error && !result.stopped;
		if (finished) {
			const done = new Set(ids.filter(item => !failed.has(item)));
			toSubscribe = new Set([...toSubscribe].filter(item => !done.has(item)));
		}
		if (result.subscribed || result.alreadySubscribed || result.skipped) taskMessage($_('collections_subscribe_result', { values: { subscribed: result.subscribed, already: result.alreadySubscribed, skipped: result.skipped } }));
		const problems = [...(result.error ? [result.error] : []), ...result.failures.map(failure => `${entries.get(failure.id)?.title ?? failure.id}: ${failure.error}`)];
		if (problems.length) showProblems(problems, $_('collections'));
		return finished && !failed.size;
	}

	function stopSaving() {
		stopping = true;
		invoke('stop_collection_change');
	}

	async function reload() {
		if (creating || saving || reloading) return;
		reloading = true;
		await loadCollections();
		reloading = false;
		if (destroyed) return;
		const latest = $collections.items.find(other => other.id === id);
		if ($collections.error) taskError($collections.error);
		else if (!latest) taskError($_('collections_missing'));
		else rebase(latest);
	}

	function rebase(latest) {
		const pendingAdditions = additions;
		const pendingRemovals = new Set(removals);
		const keepTitle = title !== original.title;
		const keepDescription = description !== original.description;
		const keepVisibility = visibility !== original.visibility;
		original = latest.fields;
		previewUrl = latest.previewUrl;
		items = [...original.items.filter(item => !pendingRemovals.has(item)), ...pendingAdditions.filter(item => !original.items.includes(item))];
		if (!keepTitle) title = original.title;
		if (!keepDescription) { description = original.description; historyKey++; }
		if (!keepVisibility) visibility = original.visibility;
		needsReload = false;
		error = null;
		loadEntries([...items, ...entries.keys()], true);
	}

	async function back() {
		if (saving) return;
		const unsaved = creating ? !!(title || description || preview) : dirty;
		if (unsaved && !await showPrompt({ title: $_('collections'), message: $_('collections_discard_confirm'), confirmLabel: $_('workshop_discard'), danger: true })) return;
		dispatch('close');
	}

	let subscribing = null;

	async function subscribeAll() {
		if (subscribing) return;
		subscribing = { completed: 0, total: 0 };
		try {
			const result = await invoke('subscribe_collection', { collectionId: id, onProgress: new Channel(update => { if (subscribing) subscribing = update; }) });
			taskMessage($_('collections_subscribe_result', { values: { subscribed: result.subscribed, already: result.alreadySubscribed, skipped: result.skipped } }));
			const problems = [...(result.error ? [result.error] : []), ...result.failures.map(failure => `${entries.get(failure.id)?.title ?? failure.id}: ${failure.error}`)];
			if (problems.length) showProblems(problems, $_('collections'));
			else playSound('success');
		} catch (err) {
			taskError(String(err));
		} finally {
			subscribing = null;
			if ($subscriptionSnapshot.data) loadSnapshot();
		}
	}

	function downloadAll() {
		invoke('workshop_download', { ids: [Number(id)] });
		playSound('success');
		taskMessage($_('sent_to_downloader'));
	}

	let mirrorSaving = false;
	let stagedBySync = new Set();
	let skipAdd = new Set();
	let skipRemove = new Set();

	if (!creating && $mirrors.has(id)) ensureSnapshot();
	$: if (tab === 'sync' && !saving) ensureSnapshot();
	$: mirrored = !creating && $mirrors.has(id);
	$: snapshot = $subscriptionSnapshot.data;
	$: subscriptionEntries = new Map((snapshot?.items ?? []).map(entry => [entry.id, entry]));
	$: entryOf = item => entries.get(item) ?? subscriptionEntries.get(item);
	$: known = item => entries.has(item) || subscriptionEntries.has(item);
	$: planReady = !!snapshot && !creating && (!entriesLoading || (original.items.every(known) && items.every(known)));
	$: savedPlan = planReady ? planSync(id, original.items, entries, snapshot.items, $includeExtras) : null;
	$: workingPlan = planReady ? planSync(id, items, entries, snapshot.items, $includeExtras) : null;
	$: drift = savedPlan ? savedPlan.add.length + savedPlan.remove.length : null;
	$: chosenAdd = (workingPlan?.add ?? []).filter(item => !skipAdd.has(item));
	$: chosenRemove = (workingPlan?.remove ?? []).filter(item => !skipRemove.has(item));
	$: notCompared = workingPlan ? workingPlan.skipped.unsupported + workingPlan.skipped.extras + workingPlan.skipped.unavailable : 0;
	$: reverseSubscribe = (savedPlan?.remove ?? []).filter(item => entryOf(item)?.status === 'available');
	$: reverseUnsubscribe = savedPlan?.add ?? [];

	function toggled(set, item, checked) {
		const next = new Set(set);
		if (checked) next.delete(item);
		else next.add(item);
		return next;
	}

	function toggleMirror(checked) {
		mirrorSaving = true;
		setMirror(id, checked).then(() => { if (checked) ensureSnapshot(); }, () => {}).finally(() => mirrorSaving = false);
	}

	function toggleExtras(checked) {
		setIncludeExtras(checked).catch(() => {});
	}

	async function stageSync(add, remove) {
		if (locked) return;
		if (remove.length) {
			let local;
			try {
				local = new Set(await invoke('local_subscribed_ids'));
			} catch (err) {
				taskError(String(err));
				return;
			}
			const resubscribed = remove.filter(item => local.has(item));
			if (resubscribed.length) {
				remove = remove.filter(item => !local.has(item));
				skipRemove = new Set([...skipRemove, ...resubscribed]);
				taskMessage($_('collections_sync_resubscribed', { values: { count: resubscribed.length } }));
			}
		}
		const added = addItems(add.map(item => subscriptionEntries.get(item)).filter(Boolean));
		removeItems(remove);
		if (added + remove.length) {
			taskMessage($_('collections_sync_staged', { values: { count: added + remove.length } }));
			playSound('success');
		}
		stagedBySync = new Set([...stagedBySync, ...remove]);
	}

	function skippedList(skipped, listLocale) {
		const parts = Object.entries(skipped).filter(([, count]) => count).map(([kind, count]) => $_('collections_sync_skipped_' + kind, { values: { count } }));
		return new Intl.ListFormat(listLocale).format(parts);
	}

	function errorText(err) {
		return err?.key ? $_(err.key, { values: { detail: err.detail } }) : String(err);
	}

	let reverse = null;
	let reverseRun = null;
	$: subscribeBusy = pendingSubscribe.length > 0 && (!!subscribing || !!reverseRun);

	async function openReverse() {
		reverse = { loading: true, error: null, preview: null, subscribe: false, unsubscribe: false, deleteFiles: !!$settings.unsubscribe_delete_files, permanent: $settings.addon_delete_mode === 'permanent' };
		try {
			const preview = await invoke('preview_subscription_sync', { collectionId: id, includeExtras: $includeExtras });
			if (reverse) reverse = { ...reverse, loading: false, preview, subscribe: preview.subscribe.length > 0 };
		} catch (err) {
			if (reverse) reverse = { ...reverse, loading: false, error: errorText(err) };
		}
	}

	async function runReverse() {
		const { preview, subscribe, unsubscribe, deleteFiles, permanent } = reverse;
		reverse = null;
		reverseRun = { stage: subscribe ? 'subscribing' : 'unsubscribing', completed: 0, total: 0, retryIn: null };
		let result;
		try {
			result = await invoke('sync_subscriptions', {
				collectionId: id,
				subscribe: subscribe ? preview.subscribe : [],
				unsubscribe: unsubscribe ? preview.unsubscribe : [],
				includeExtras: $includeExtras,
				deleteFiles: unsubscribe && deleteFiles,
				permanent,
				onProgress: new Channel(update => { if (reverseRun) reverseRun = update; }),
			});
		} catch (err) {
			playSound('error');
			taskError(errorText(err));
			return;
		} finally {
			reverseRun = null;
			loadSnapshot();
		}
		if (result.subscribed || result.unsubscribed) taskMessage($_('collections_sync_reverse_result', { values: { subscribed: result.subscribed, unsubscribed: result.unsubscribed, files: result.filesRemoved } }));
		if (result.stopped) taskMessage($_('collections_sync_reverse_stopped'));
		if (result.skipped) taskMessage($_('collections_sync_reverse_skipped', { values: { count: result.skipped } }));
		const problems = [
			...(result.error ? [errorText(result.error)] : []),
			...result.failures.map(failure => `${entryOf(failure.id)?.title ?? failure.id}: ${errorText(failure.error)}`),
			...result.fileFailures.map(failure => `${failure.path}: ${errorText(failure.error)}`),
		];
		if (problems.length) await showProblems(problems, $_('collections_sync_reverse_title'));
		else if (result.subscribed || result.unsubscribed) playSound('success');
	}
</script>

<section class="editor-view">
	<header class="page-toolbar">
		<div class="page-crumbs">
			<button type="button" on:click={back} disabled={saving}>{$_('collections')}</button>
			<ChevronRight size="1rem" aria-hidden="true"/>
			<h2 use:tippy={creating ? $_('collections_new') : original.title}>{creating ? $_('collections_new') : original.title}</h2>
		</div>
		{#if !creating}
			<div class="toolbar-actions">
				<a class="button toolbar-button" href={workshopUrl(id)} target="_blank" rel="noreferrer" aria-label={$_('steam_workshop')} use:tippy={$_('steam_workshop')}><svelte:component this={$settings.open_workshop_pages_in_app ? Eye : ExternalLink} size="1rem"/><span class="toolbar-label">{$_('steam_workshop')}</span></a>
				<button type="button" class="toolbar-button" disabled={!!subscribing || saving || !!reverseRun || !original.items.length} aria-label={$_('collections_subscribe_all')} use:tippy={$_('collections_subscribe_all')} on:click={subscribeAll}>{#if subscribing}<Loading inline size="1rem"/>{:else}<BellPlus size="1rem"/>{/if}<span class="toolbar-label">{$_('collections_subscribe_all')}</span></button>
				<button type="button" class="toolbar-button" disabled={!original.items.length} aria-label={$_('collections_download_all')} use:tippy={$_('collections_download_all')} on:click={downloadAll}><CloudDownload size="1rem"/><span class="toolbar-label">{$_('collections_download_all')}</span></button>
				<button type="button" class="toolbar-button" disabled={saving || reloading} on:click={reload} aria-label={$_('collections_reload')} use:tippy={$_('collections_reload')}><RefreshCw size="1rem"/></button>
				<button type="button" class="toolbar-button delete" disabled={saving} on:click={() => dispatch('delete', id)} aria-label={$_('collections_delete_one')} use:tippy={$_('collections_delete_one')}><Trash2 size="1rem"/></button>
			</div>
		{/if}
	</header>

	{#if subscribing}
		<div class="panel" role="status">
			<span>{$_('collections_subscribing', { values: { completed: subscribing.completed, total: subscribing.total } })}</span>
			<progress max={subscribing.total || 1} value={subscribing.completed}></progress>
		</div>
	{/if}
	{#if error}
		<div class="message error" role="alert">
			<p>{error}</p>
			<button type="button" disabled={reloading} on:click={reload}>{$_('collections_reload_review')}</button>
		</div>
	{/if}

	{#if !creating}
		<div class="tabs" role="tablist">
			<button type="button" role="tab" aria-selected={tab === 'items'} class:active={tab === 'items'} on:click={() => tab = 'items'}>{$_('collections_tab_items', { values: { count: items.length } })}</button>
			<button type="button" role="tab" aria-selected={tab === 'details'} class:active={tab === 'details'} on:click={() => tab = 'details'}>{$_('collections_tab_details')}</button>
			<button type="button" role="tab" aria-selected={tab === 'problems'} class:active={tab === 'problems'} on:click={() => tab = 'problems'}>{$_('collections_tab_problems', { values: { count: problemCount } })}</button>
			<button type="button" role="tab" aria-selected={tab === 'sync'} class:active={tab === 'sync'} on:click={() => tab = 'sync'}>{drift == null ? $_('collections_tab_sync') : $_('collections_tab_sync_count', { values: { count: drift } })}</button>
			<p class="meta">
				{$_('workshop_visibility_' + original.visibility)}{#if totalSize}{' · '}{$formatSize(totalSize)}{/if}
				{#if collection.views != null}{' · '}{$_('collections_visitors', { values: { count: collection.views.toLocaleString(numberLocale) } })}{/if}
				{#if collection.timeUpdated}{' · '}{$_('collections_updated')} <Timestamp unix={collection.timeUpdated}/>{/if}
			</p>
		</div>
	{/if}

	<div class="body scrollbar">
		{#if removals.length && tab !== 'details'}
			<div class="removed scrollbar"><span>{$_('workshop_pending_removals')}</span>{#each removals as item (item)}<button type="button" disabled={locked} on:click={() => restoreItem(item)}>{entries.get(item)?.title ?? item} · {$_('workshop_undo')}</button>{/each}</div>
		{/if}
		{#if tab === 'items'}
			<div class="page-toolbar list-toolbar">
				<div class="toolbar-search">
					<Search size="1rem"/>
					<input type="search" bind:value={itemQuery} placeholder={$_('collections_filter_items')} aria-label={$_('collections_filter_items')}/>
				</div>
				<div class="toolbar-options">
					<ToolbarSort id="collection-item-sort">
						<select class="toolbar-select" bind:value={itemSort} aria-label={$_('workshop_sort')} use:tippy={$_('collections_items_sort_' + itemSort)}>
							{#each itemSortOptions as value}<option {value}>{$_('collections_items_sort_' + value)}</option>{/each}
						</select>
					</ToolbarSort>
				</div>
				<div class="toolbar-actions">
					<button type="button" class="toolbar-button" class:active={selecting} aria-label={$_(selecting ? 'done' : 'select')} use:tippy={$_(selecting ? 'done' : 'select')} disabled={!items.length} on:click={toggleSelecting}>
						{#if selecting}<Check size="1rem"/>{:else}<SquareCheck size="1rem"/>{/if}
						<span class="toolbar-label">{$_(selecting ? 'done' : 'select')}</span>
					</button>
					<button type="button" class="toolbar-button primary" disabled={locked} aria-label={$_('collections_find_items')} use:tippy={$_('collections_find_items')} on:click={() => addingItems = true}><Plus size="1rem"/><span class="toolbar-label">{$_('collections_find_items')}</span></button>
				</div>
			</div>
			{#if selecting}
				<div class="panel page-selection" role="group" aria-label={$_('collections_item_selection')}>
					<div class="selection-summary">
						<span class="count">{$_('browse_selection_count', { values: { count: selectedItems.size } })}</span>
						<button type="button" class="selection-button plain" disabled={locked || !shownItems.length} aria-label={$_('collections_select_shown')} use:tippy={$_('collections_select_shown')} on:click={() => replaceSelection(shownItems)}><ListChecks size="1rem"/><span class="toolbar-label">{$_('collections_select_shown')}</span></button>
						<button type="button" class="selection-button plain" disabled={!selectedItems.size} aria-label={$_('clear_selection_label')} use:tippy={$_('clear_selection_label')} on:click={() => replaceSelection([])}><Square size="1rem"/><span class="toolbar-label">{$_('clear_selection')}</span></button>
					</div>
					<div class="selection-actions">
						<button type="button" class="selection-button" disabled={!selectedItems.size} aria-label={$_('copy_workshop_ids')} use:tippy={$_('copy_workshop_ids')} on:click={() => copyWorkshopIds(items.filter(item => selectedItems.has(item)))}><Copy size="1rem"/><span class="toolbar-label">{$_('copy_workshop_ids')}</span></button>
						<button type="button" class="selection-button" disabled={locked || !selectedItems.size} aria-label={$_('collections_remove_selected', { values: { count: selectedItems.size } })} use:tippy={$_('collections_remove_selected', { values: { count: selectedItems.size } })} on:click={() => removeItems([...selectedItems])}><ListX size="1rem"/><span class="toolbar-label">{$_('collections_remove_selected', { values: { count: selectedItems.size } })}</span></button>
					</div>
				</div>
			{/if}
			{#if entriesLoading}<p class="message status" role="status"><Loading inline size="1rem"/> {$_('collections_loading_items')}</p>{/if}
			{#if entriesError}<div class="message error" role="alert"><p>{entriesError}</p><button type="button" on:click={() => loadEntries(items)}>{$_('workshop_retry')}</button></div>{/if}
			{#if !items.length}
				<div class="empty">{$_('collections_no_items')}</div>
			{:else if !shownItems.length}
				<div class="empty">{$_('collections_no_item_matches')}</div>
			{/if}
			<ul class="items item-grid" class:selecting use:selectWithModifiers>
				{#each shownItems as item (item)}
					<CollectionItemRow id={item} entry={entries.get(item)} selected={selectedItems.has(item)} pending={!originalSet.has(item)} willSubscribe={toSubscribe.has(item)} note={duplicates.has(item) ? $_('collections_also_in', { values: { names: otherNames(item) } }) : ''}>
						<input slot="start" class="item-check" type="checkbox" value={item} checked={selectedItems.has(item)} disabled={locked} on:keydown={extendSelection} on:click={selectCheckbox} aria-label={$_('collections_select_item', { values: { title: entries.get(item)?.title ?? item } })}/>
						<button type="button" class="icon-button" disabled={locked} on:click={() => removeItems([item])} aria-label={$_('collections_remove_item', { values: { title: entries.get(item)?.title ?? item } })}><X size="1rem"/></button>
					</CollectionItemRow>
				{/each}
			</ul>
		{:else if tab === 'details'}
			<div class="details">
				<div class="details-fields">
					<div class="field">
						<label for="collection-title">{$_('collections_title')}</label>
						<input id="collection-title" type="text" bind:value={title} disabled={locked} on:input={() => titleTouched = true} aria-invalid={!!titleError && (titleTouched || !creating)}/>
						<p class="hint">{$_('workshop_description_size', { values: { bytes: titleBytes, max: titleMaxBytes } })}</p>
						{#if titleError && (titleTouched || !creating)}<p class="error-text">{titleError}</p>{/if}
					</div>
					<div class="field">
						<label for="collection-visibility">{$_('workshop_settings_visibility')}</label>
						<select id="collection-visibility" bind:value={visibility} disabled={locked}>
							{#each visibilityOptions as option}<option value={option}>{$_('workshop_visibility_' + option)}</option>{/each}
						</select>
						<p class="hint">{$_('collections_visibility_help_' + visibility)}</p>
					</div>
					<div class="field image-field">
						<span class="label">{$_('collections_image')}</span>
						<div class="image-row">
							{#if preview || previewUrl}<img src={preview?.dataUrl ?? previewUrl} alt=""/>{:else}<div class="image-placeholder large" aria-hidden="true">?</div>{/if}
							<div class="image-actions">
								<button type="button" disabled={locked} on:click={() => picker.browse()}><ImagePlus size="1rem"/>{$_(preview ? 'icon_options' : 'collections_image_choose')}</button>
								{#if preview}<button type="button" class="plain" disabled={locked} on:click={() => { picker.cancel(); preview = null; }}>{$_('workshop_undo')}</button>{/if}
								<IconOptimizer bind:this={picker} bind:result={preview} bind:busy={imageBusy}
									disabled={locked}/>
							</div>
						</div>
					</div>
				</div>
				<div class="description">
					<BBCodeEditor id="collection-description" label={$_('collections_description')} value={description} on:input={event => description = event.detail} disabled={locked} error={descriptionError} size={$_('workshop_description_size', { values: { bytes: descriptionBytes, max: descriptionMaxBytes } })} active={tab === 'details'} historyKey={`collection:${id}:${historyKey}`}/>
				</div>
			</div>
		{:else if tab === 'problems'}
			<div class="problems">
				{#if entriesLoading}<p class="message status" role="status"><Loading inline size="1rem"/> {$_('collections_loading_items')}</p>{/if}
				{#if !problemCount && !duplicates.size}<div class="empty">{$_('collections_no_problems')}</div>{/if}
				{#each [['unavailable', unavailable], ['banned', banned], ['unsupported', unsupported]] as [kind, list] (kind)}
					{#if list.length}
						<section>
							<div class="group-heading"><h3>{$_('collections_problem_' + kind)} <span class="count">{list.length}</span></h3><button type="button" disabled={locked} on:click={() => removeItems(list)}><ListX size="1rem"/>{$_('collections_remove_all', { values: { count: list.length } })}</button></div>
							<p class="hint">{$_('collections_problem_' + kind + '_help')}</p>
							<ul class="items item-grid">
								{#each list as item (item)}
									<CollectionItemRow id={item} entry={entries.get(item)}>
										<button type="button" disabled={locked} on:click={() => removeItems([item])}>{$_('remove')}</button>
									</CollectionItemRow>
								{/each}
							</ul>
						</section>
					{/if}
				{/each}
				{#if missingRequirements.size}
					{@const addable = [...missingRequirements.keys()].map(item => entries.get(item)).filter(entry => entry?.status === 'available')}
					<section>
						<div class="group-heading">
							<h3>{$_('collections_problem_missing')} <span class="count">{missingRequirements.size}</span></h3>
							<div class="group-actions">
								<label class="toggle"><input type="checkbox" checked={$subscribeOnAdd} on:change={event => toggleSubscribeOnAdd(event.currentTarget.checked)}/>{$_('collections_subscribe_on_add')}</label>
								<button type="button" disabled={locked || !addable.length} on:click={() => addMissing(addable)}><Plus size="1rem"/>{$_('collections_add_all', { values: { count: addable.length } })}</button>
							</div>
						</div>
						<p class="hint">{$_('collections_problem_missing_help')}</p>
						<ul class="items item-grid">
							{#each [...missingRequirements] as [item, neededBy] (item)}
								{@const entry = entries.get(item)}
								<CollectionItemRow id={item} {entry}>
									<div slot="detail" class="needed-by">
										{#if neededByParts[0]}<span>{neededByParts[0]}</span>{/if}
										{#each neededBy as parent (parent)}
											{@const removeLabel = $_('collections_remove_item', { values: { title: entries.get(parent)?.title ?? parent } })}
											<button type="button" class="chip" disabled={locked} on:click={() => removeItems([parent])} aria-label={removeLabel} title={removeLabel}><span>{entries.get(parent)?.title ?? parent}</span><X size=".8rem"/></button>
										{/each}
										{#if neededByParts[1]}<span>{neededByParts[1]}</span>{/if}
									</div>
									<button type="button" disabled={locked || entry?.status !== 'available'} on:click={() => addMissing([entry])}><Plus size=".85rem"/>{$_('workshop_add')}</button>
								</CollectionItemRow>
							{/each}
						</ul>
					</section>
				{/if}
				{#if duplicates.size}
					<details>
						<summary><h3>{$_('collections_problem_duplicates')} <span class="count">{duplicates.size}</span></h3></summary>
						<p class="hint">{$_('collections_problem_duplicates_help')}</p>
						<ul class="items item-grid">
							{#each [...duplicates.keys()] as item (item)}
								<CollectionItemRow id={item} entry={entries.get(item)} note={$_('collections_also_in', { values: { names: otherNames(item) } })}>
									<button type="button" class="icon-button" disabled={locked} aria-label={$_('collections_remove_everywhere')} use:tippy={$_('collections_remove_everywhere')} on:click={() => dispatch('removeEverywhere', item)}><ListX size="1rem"/></button>
									<button type="button" class="icon-button" disabled={locked} aria-label={$_('collections_remove_here')} use:tippy={$_('collections_remove_here')} on:click={() => removeItems([item])}><X size="1rem"/></button>
								</CollectionItemRow>
							{/each}
						</ul>
					</details>
				{/if}
			</div>
		{:else}
			<div class="sync">
				<div class="sync-bar">
					<div class="sync-summary" role="status">
						{#if $subscriptionSnapshot.loading}
							{@const progress = $subscriptionSnapshot.progress}
							<Loading inline size="1rem"/>
							<span>{progress?.total ? $_('collections_sync_loading_count', { values: { completed: progress.completed, total: progress.total } }) : $_('collections_sync_loading')}</span>
							{#if progress?.total}<progress max={progress.total} value={progress.completed}></progress>{/if}
						{:else if snapshot}
							<span>{$_('collections_sync_status', { values: { count: snapshot.items.length } })} · {#key snapshot.fetchedAt}<Timestamp unix={snapshot.fetchedAt}/>{/key}</span>
						{/if}
						<button type="button" class="icon-button" disabled={saving || $subscriptionSnapshot.loading} on:click={() => loadSnapshot(true)} aria-label={$_('collections_sync_refresh')} title={$_('collections_sync_refresh')}><RefreshCw size="1rem"/></button>
					</div>
					<label class="inline" use:tippy={$_('collections_sync_mirror_help')}><input type="checkbox" checked={mirrored} disabled={mirrorSaving} on:change={event => toggleMirror(event.currentTarget.checked)}/>{$_('collections_sync_mirror')}</label>
					<label class="inline"><input type="checkbox" checked={$includeExtras} disabled={locked} on:change={event => toggleExtras(event.currentTarget.checked)}/>{$_('collections_sync_include_extras')}</label>
				</div>
				{#if $subscriptionSnapshot.error}<div class="message error" role="alert"><p>{$subscriptionSnapshot.error}</p><button type="button" disabled={saving} on:click={() => loadSnapshot(true)}>{$_('workshop_retry')}</button></div>{/if}
				{#if entriesLoading}<p class="message status" role="status"><Loading inline size="1rem"/> {$_('collections_loading_items')}</p>{/if}
				{#if workingPlan}
					<div class="directions">
						<section class="card">
							<h3>{$_('collections_sync_collection_title')}</h3>
							<p class="hint">{$_('collections_sync_collection_help')}</p>
							{#if workingPlan.add.length || workingPlan.remove.length}
								<p class="figures">{$_('collections_sync_collection_counts', { values: { add: chosenAdd.length, remove: chosenRemove.length } })}</p>
								<button type="button" class="primary" disabled={locked || !(chosenAdd.length + chosenRemove.length)} on:click={() => stageSync(chosenAdd, chosenRemove)}><FolderSync size="1rem"/>{$_('collections_sync_stage', { values: { count: chosenAdd.length + chosenRemove.length } })}</button>
							{:else}
								<p class="figures">{$_(drift ? 'collections_sync_nothing_left' : 'collections_sync_matches')}</p>
							{/if}
						</section>
						<section class="card">
							<h3>{$_('collections_sync_reverse_title')}</h3>
							<p class="hint">{$_('collections_sync_reverse_help')}</p>
							{#if reverseSubscribe.length || reverseUnsubscribe.length}
								<p class="figures">{$_('collections_sync_reverse_counts', { values: { subscribe: reverseSubscribe.length, unsubscribe: reverseUnsubscribe.length } })}</p>
							{:else}
								<p class="figures">{$_('collections_sync_reverse_matches')}</p>
							{/if}
							{#if reverseRun}
								<div class="panel inset" role="status">
									<span>{reverseRun.retryIn ? $_('collections_save_throttled', { values: { seconds: reverseRun.retryIn } }) : $_('collections_sync_reverse_' + reverseRun.stage, { values: { completed: reverseRun.completed, total: reverseRun.total } })}</span>
									<progress max={reverseRun.total || 1} value={reverseRun.completed}></progress>
									<button type="button" on:click={stopRemoval}><CircleStop size="1rem"/>{$_('collections_stop')}</button>
								</div>
							{:else if reverseSubscribe.length || reverseUnsubscribe.length}
								<button type="button" disabled={saving || !!subscribing} on:click={openReverse}><ArrowLeftRight size="1rem"/>{$_('collections_sync_reverse_button')}</button>
							{/if}
						</section>
					</div>
					{#if workingPlan.add.length || workingPlan.remove.length}
						<div class="columns">
							<section>
								<div class="column-heading">
									<h3>{$_('collections_sync_group_remove')} <span class="count">{workingPlan.remove.length}</span></h3>
									{#if workingPlan.remove.length}<button type="button" class="plain" disabled={locked} on:click={() => skipRemove = chosenRemove.length === workingPlan.remove.length ? new Set(workingPlan.remove) : new Set()}>{$_(chosenRemove.length === workingPlan.remove.length ? 'collections_sync_select_none' : 'collections_sync_select_all')}</button>{/if}
								</div>
								{#if !workingPlan.remove.length}<div class="empty">{$_('collections_compare_empty')}</div>{/if}
								<ul class="items item-grid">
									{#each workingPlan.remove as item (item)}
										<CollectionItemRow id={item} entry={entryOf(item)} pending={!originalSet.has(item)} note={duplicates.has(item) ? $_('collections_also_in', { values: { names: otherNames(item) } }) : ''}>
											<input slot="start" type="checkbox" checked={!skipRemove.has(item)} disabled={locked} on:change={event => skipRemove = toggled(skipRemove, item, event.currentTarget.checked)} aria-label={$_('collections_select_item', { values: { title: entryOf(item)?.title ?? item } })}/>
										</CollectionItemRow>
									{/each}
								</ul>
							</section>
							<section>
								<div class="column-heading">
									<h3>{$_('collections_sync_group_add')} <span class="count">{workingPlan.add.length}</span></h3>
									{#if workingPlan.add.length}<button type="button" class="plain" disabled={locked} on:click={() => skipAdd = chosenAdd.length === workingPlan.add.length ? new Set(workingPlan.add) : new Set()}>{$_(chosenAdd.length === workingPlan.add.length ? 'collections_sync_select_none' : 'collections_sync_select_all')}</button>{/if}
								</div>
								{#if !workingPlan.add.length}<div class="empty">{$_('collections_compare_empty')}</div>{/if}
								<ul class="items item-grid">
									{#each workingPlan.add as item (item)}
										<CollectionItemRow id={item} entry={entryOf(item)}>
											<input slot="start" type="checkbox" checked={!skipAdd.has(item)} disabled={locked} on:change={event => skipAdd = toggled(skipAdd, item, event.currentTarget.checked)} aria-label={$_('collections_select_item', { values: { title: entryOf(item)?.title ?? item } })}/>
										</CollectionItemRow>
									{/each}
								</ul>
							</section>
						</div>
					{/if}
					{#if workingPlan.both.length}
						<details>
							<summary><h3>{$_('collections_sync_group_both')} <span class="count">{workingPlan.both.length}</span></h3></summary>
							<ul class="items item-grid">
								{#each workingPlan.both as item (item)}
									<CollectionItemRow id={item} entry={entryOf(item)} pending={!originalSet.has(item)}/>
								{/each}
							</ul>
						</details>
					{/if}
					{#if notCompared}<p class="hint">{$_('collections_sync_not_compared', { values: { list: skippedList(workingPlan.skipped, numberLocale) } })}</p>{/if}
				{/if}
			</div>
		{/if}
	</div>

	<footer>
		<div class="save-status" aria-live="polite">
			{#if saveProgress?.total}
				<div class="panel footer-progress">
					<span>{saveProgress.retryIn ? $_('collections_save_throttled', { values: { seconds: saveProgress.retryIn } }) : $_(saveProgress.subscribing ? 'collections_subscribing' : 'collections_save_progress', { values: { completed: saveProgress.completed, total: saveProgress.total } })}</span>
					<progress max={saveProgress.total} value={saveProgress.completed}></progress>
					<button type="button" disabled={stopping} on:click={stopSaving}><CircleStop size="1rem"/>{$_('collections_stop')}</button>
				</div>
			{:else if creating}{$_('collections_create_help')}{:else if dirty}{$_('workshop_pending_summary', { values: { added: additions.length, removed: removals.length } })}{#if pendingSubscribe.length}{' · '}{$_('collections_pending_subscribe', { values: { count: pendingSubscribe.length } })}{/if}{#if detailsChanged}{' · '}{$_('collections_details_changed')}{/if}{:else}{$_('collections_no_pending')}{/if}
		</div>
		<div class="save-actions">
			{#if creating}
				<button type="button" disabled={saving} on:click={back}>{$_('cancel')}</button>
			{:else}
				<button type="button" disabled={locked || !dirty} on:click={discard}>{$_('workshop_discard')}</button>
			{/if}
			<button type="button" class="primary" disabled={locked || imageBusy || !dirty || invalid || subscribeBusy} on:click={save}>{#if saving}<Loading inline size="1rem"/>{/if}{$_(saving ? 'workshop_saving' : creating ? 'collections_create' : 'collections_save')}</button>
		</div>
	</footer>
</section>

{#if addingItems}
	<Modal active={true} cancel={() => addingItems = false} padding="1.5rem" labelledby="add-items-title">
		<div class="dialog wide">
			<h2 id="add-items-title">{$_('collections_find_items')}</h2>
			<form on:submit|preventDefault={() => search()}>
				<div class="search-input"><input type="search" aria-label={$_('collections_find_items')} bind:value={query} on:input={onSearchInput} disabled={locked} maxlength="512" placeholder={$_('workshop_search_placeholder')}/><button type="submit" disabled={locked || searching || !query.trim()}><Search size="1rem"/>{$_('workshop_search')}</button></div>
			</form>
			{#if searching}<p class="message status" role="status"><Loading inline size="1rem"/> {$_('workshop_searching')}</p>{/if}
			{#if searched}
				<p class="hint" role="status">{results.length ? $_('workshop_search_results', { values: { count: total.toLocaleString(numberLocale) } }) : $_('workshop_search_empty')}</p>
				<ul class="items results scrollbar">
					{#each results as result (result.id)}
						{@const present = itemSet.has(result.id)}
						<CollectionItemRow id={result.id} entry={{ ...result, status: result.banned ? 'banned' : 'available' }}>
							<button type="button" disabled={locked || present || result.banned || adding.has(result.id)} on:click={() => addResult(result)}>{#if present}{$_('workshop_added')}{:else if adding.has(result.id)}<Loading inline size=".85rem"/>{:else}<Plus size=".85rem"/>{$_('workshop_add')}{/if}</button>
						</CollectionItemRow>
					{/each}
				</ul>
				{#if page * 50 < total}<button type="button" disabled={locked || searching} on:click={() => search(true)}>{$_('workshop_load_more')}</button>{/if}
			{/if}
			<form class="paste" on:submit|preventDefault={addPasted}>
				<label for="collection-paste">{$_('collections_paste_label')}</label>
				<textarea id="collection-paste" rows="3" bind:value={pasteText} disabled={locked || pasting} placeholder={$_('collections_paste_placeholder')}></textarea>
				<button type="submit" disabled={locked || pasting || !pasteText.trim()}>{#if pasting}<Loading inline size="1rem"/>{:else}<Plus size="1rem"/>{/if}{$_('collections_paste_add')}</button>
			</form>
			<div class="actions"><button type="button" on:click={() => addingItems = false}>{$_('done')}</button></div>
		</div>
	</Modal>
{/if}

{#if reverse}
	<Modal active={true} cancel={() => reverse = null} padding="1.5rem" labelledby="reverse-sync-title">
		<div class="dialog">
			<h2 id="reverse-sync-title">{$_('collections_sync_reverse_confirm_title')}</h2>
			{#if reverse.loading}
				<p class="message status" role="status"><Loading inline size="1rem"/> {$_('collections_sync_loading')}</p>
			{:else if reverse.error}
				<p class="error-text" role="alert">{reverse.error}</p>
			{:else}
				<label class="choice"><input type="checkbox" bind:checked={reverse.subscribe} disabled={!reverse.preview.subscribe.length}/>{$_('collections_sync_reverse_subscribe', { values: { count: reverse.preview.subscribe.length } })}</label>
				<label class="choice"><input type="checkbox" bind:checked={reverse.unsubscribe} disabled={!reverse.preview.unsubscribe.length}/>{$_('collections_sync_reverse_unsubscribe', { values: { count: reverse.preview.unsubscribe.length } })}</label>
				{#if reverse.unsubscribe}
					<div class="unsubscribe-options">
						<label class="choice"><input type="checkbox" bind:checked={reverse.deleteFiles}/>{$_('collections_sync_reverse_delete_files')}</label>
						{#if reverse.deleteFiles}
							<p class="hint">{$_('addon_unsubscribe_delete_note')}</p>
							<fieldset>
								<legend>{$_('cleaner_removal')}</legend>
								<label class="choice"><input type="radio" name="reverse-sync-mode" value={false} bind:group={reverse.permanent}/>{$_('cleaner_trash')}</label>
								<label class="choice"><input type="radio" name="reverse-sync-mode" value={true} bind:group={reverse.permanent}/>{$_('cleaner_permanent')}</label>
							</fieldset>
							{#if reverse.preview.files != null}<p class="hint">{$_('collections_sync_reverse_files', { values: { count: reverse.preview.files } })}</p>{/if}
						{/if}
					</div>
					<p class="warning">{$_('collections_sync_reverse_warning')}</p>
				{/if}
				{#if reverse.preview.skipped}<p class="hint">{$_('collections_sync_reverse_unavailable', { values: { count: reverse.preview.skipped } })}</p>{/if}
			{/if}
			<div class="actions">
				<button type="button" on:click={() => reverse = null}>{$_('cancel')}</button>
				<button type="button" class="danger" disabled={reverse.loading || !reverse.preview || !(reverse.subscribe || reverse.unsubscribe)} on:click={runReverse}><ArrowLeftRight size="1rem"/>{$_('collections_sync_reverse_confirm')}</button>
			</div>
		</div>
	</Modal>
{/if}

<style>
	.editor-view { display: flex; flex-direction: column; height: 100%; min-height: 0; }
	.image-placeholder { display: grid; place-items: center; color: var(--text-muted); background: var(--control); }
	button, select, input, textarea, .button { font: inherit; font-size: .9em; border: 1px solid var(--border-strong); border-radius: 4px; color: var(--text); background: var(--control); padding: .55rem .75rem; }
	button, .button { display: inline-flex; align-items: center; justify-content: center; gap: .5rem; cursor: pointer; flex-shrink: 0; text-decoration: none; line-height: 1.2; }
	button:hover:not(:disabled), .button:hover, select:hover:not(:disabled) { background: var(--control-hover); }
	button:disabled { opacity: .45; cursor: default; }
	button.active { border-color: var(--neutral); background: var(--neutral-dark); color: #fff; }
	button.active:hover:not(:disabled) { background: var(--neutral); }
	button:focus-visible, select:focus-visible, input:focus-visible, textarea:focus-visible, .button:focus-visible, .tabs button:focus-visible { outline: 2px solid #127cff; outline-offset: 1px; }
	.icon-button { padding: .55rem; }
	.toolbar-button.delete:hover:not(:disabled) { border-color: var(--error); background: var(--error); color: #fff; }
	button.plain { border-color: transparent; background: none; color: var(--link); }
	button.plain:hover:not(:disabled) { background: var(--control); }
	input, textarea, select { background: var(--fill); }
	input:disabled, textarea:disabled, select:disabled { color: var(--text-muted); }
	input[type='checkbox'] { accent-color: var(--neutral); flex-shrink: 0; }
	option { background: var(--control); color: var(--text); }
	.panel { display: flex; align-items: center; flex-wrap: wrap; gap: .5rem 1rem; margin: 0 1.5rem .5rem; padding: .5rem 1rem; border: 1px solid var(--border); border-radius: 4px; background: var(--bg-panel); color: var(--text-soft); }
	progress { flex: 1; min-width: 8rem; height: .5rem; accent-color: var(--neutral); }
	.message { margin: 0 1.5rem .5rem; line-height: 1.5; overflow-wrap: anywhere; }
	.body .message { margin-inline: 0; }
	.message.error { padding: .75rem 1rem; border-radius: 4px; background: var(--error-dark); color: #fff; }
	.message.error p { margin: 0 0 .5rem; }
	.message.error p:last-child { margin: 0; }
	.message.status { display: flex; align-items: center; gap: .5rem; color: var(--text-soft); }
	.error-text { color: var(--text-error-soft); margin: .35rem 0 0; font-size: .85rem; }
	.meta { margin: 0; margin-inline-start: auto; overflow: hidden; color: var(--text-muted); font-size: .85em; text-overflow: ellipsis; white-space: nowrap; }
	.tabs { display: flex; align-items: center; gap: 1rem; padding: 0 1.5rem; border-bottom: 1px solid var(--border); }
	.tabs button { border: 0; border-bottom: 2px solid transparent; border-radius: 0; background: none; color: var(--text-soft); font-size: 1em; padding: .5rem .1rem; }
	.tabs button:hover:not(:disabled) { background: none; color: var(--text); }
	.tabs button.active { border-bottom-color: var(--neutral); color: var(--text); font-weight: 600; }
	.body { flex: 1; min-height: 0; overflow: auto; padding: 1rem 1.5rem; container: collection-body / inline-size; }
	.list-toolbar { padding: 0 0 .75rem; }
	.body .page-selection { margin: 0 0 .75rem; padding-inline-end: .5rem; }
	.selection-summary, .selection-actions { display: flex; align-items: center; gap: .5rem; }
	.page-selection .count { margin: 0; padding: 0; background: none; color: var(--text); font-size: 1em; font-weight: 600; }
	/* Like the addon cards, the checkbox covers the image and shows on hover, focus, or while selecting. */
	.item-grid .item-check { position: absolute; inset-block-start: .85rem; inset-inline-start: 1rem; z-index: 1; width: 1.1rem; height: 1.1rem; margin: 0; color-scheme: light; opacity: 0; transition: opacity .1s; }
	.item-grid.selecting { cursor: pointer; }
	.item-grid.selecting .item-check, .item-grid .item-check:focus-visible, .item-grid > :global(li:hover > .item-check) { opacity: 1; }
	.inline { display: flex; align-items: center; gap: .5rem; color: var(--text-soft); }
	.items { list-style: none; margin: 0 0 1rem; padding: 0; }
	.items :global(li > button) { padding: .45rem .7rem; }
	.empty { margin-bottom: 1rem; border-radius: 4px; padding: 1.25rem; background: var(--bg-preview); color: var(--text-muted); text-align: center; font-size: .9em; }
	.removed { max-height: 7rem; overflow-y: auto; display: flex; flex-wrap: wrap; align-items: center; gap: .5rem; margin-bottom: 1rem; color: var(--text-muted); font-size: .85em; }
	.dialog.wide { width: min(44rem, 80vw); }
	.results { max-height: min(24rem, 40vh); overflow-y: auto; }
	.paste label, .field label, .label { display: block; font-weight: 600; font-size: .9em; margin-bottom: .5rem; }
	.search-input { display: flex; gap: .5rem; margin-bottom: .75rem; }
	.search-input input { flex: 1; min-width: 0; }
	.paste { margin-top: 1rem; padding-top: 1rem; border-top: 1px solid var(--border); }
	.paste textarea { display: block; width: 100%; resize: vertical; margin-bottom: .5rem; }
	.hint { margin: .35rem 0 .75rem; color: var(--text-muted); font-size: .85em; line-height: 1.5; }
	.details {
		display: grid;
		grid-template-columns: 22rem minmax(0, 1fr);
		gap: 1.25rem;
		block-size: 100%;
		min-block-size: 26rem;
	}
	.details-fields {
		display: grid;
		gap: 1rem;
		align-self: start;
		padding: 1rem;
		border: 1px solid var(--border);
		border-radius: 4px;
		background: var(--bg-panel);
	}
	.field input, .field select { inline-size: 100%; }
	.field .hint { margin-bottom: 0; }
	.image-row { display: flex; align-items: flex-start; gap: 1rem; flex-wrap: wrap; }
	.image-row img, .image-placeholder.large { inline-size: 8rem; block-size: 8rem; border-radius: 4px; object-fit: cover; }
	.image-actions { display: flex; flex-direction: column; align-items: flex-start; gap: .5rem; flex: 1; min-inline-size: min(100%, 9rem); }
	.description { display: flex; min-block-size: 0; }
	@container collection-body (max-width: 56rem) {
		.details {
			grid-template-columns: minmax(0, 1fr);
			grid-template-rows: auto minmax(26rem, 1fr);
			block-size: auto;
			min-block-size: 100%;
		}
		.details-fields { grid-template-columns: repeat(2, minmax(0, 1fr)); }
		.image-field { grid-column: 2; grid-row: 1 / span 2; }
	}
	.problems section, .sync details { margin-bottom: 1.5rem; }
	.sync-bar { display: flex; align-items: center; flex-wrap: wrap; gap: .5rem 1.5rem; margin-bottom: 1rem; }
	.sync-summary { flex: 1; min-width: 16rem; display: flex; align-items: center; gap: .6rem; color: var(--text-soft); font-size: .9em; }
	.sync-summary progress { flex: 0 1 14rem; }
	.directions { display: grid; grid-template-columns: repeat(auto-fit, minmax(18rem, 1fr)); gap: 1rem; margin-bottom: 1.5rem; }
	.card { display: flex; flex-direction: column; align-items: flex-start; gap: .4rem; padding: 1rem 1.25rem; border: 1px solid var(--border); border-radius: 4px; background: var(--bg-panel); }
	.card .hint { margin: 0; }
	.card .figures { margin: .35rem 0 .5rem; color: var(--text); font-weight: 600; }
	.card > button { margin-top: auto; }
	.card .panel.inset { width: 100%; margin: 0; }
	.columns > section { margin-bottom: 1rem; }
	.column-heading { display: flex; align-items: center; justify-content: space-between; gap: .5rem; min-height: 2rem; margin-bottom: .5rem; }
	.column-heading button { padding: .3rem .5rem; }
	.toggle { display: inline-flex; align-items: center; gap: .5rem; color: var(--text-soft); font-size: .9em; cursor: pointer; }
	.panel.inset { margin: 0 0 1rem; }
	.footer-progress { margin: 0; padding: .35rem .75rem; min-width: min(28rem, 60vw); }
	.footer-progress button { padding: .35rem .6rem; }
	summary { cursor: pointer; margin-bottom: .75rem; }
	summary h3 { display: inline; }
	summary:focus-visible { outline: 2px solid #127cff; outline-offset: 1px; }
	.dialog { width: min(30rem, 70vw); }
	.dialog h2 { margin: 0 0 1rem; font-size: 1.1rem; overflow-wrap: anywhere; }
	.dialog .message { margin: 0 0 1rem; }
	.choice { display: flex; align-items: center; gap: .5rem; margin-bottom: .6rem; cursor: pointer; line-height: 1.4; }
	.unsubscribe-options { margin: 0 0 .75rem 1.5rem; }
	fieldset { display: flex; flex-direction: column; margin: 0 0 .5rem; padding: .5rem .75rem 0; border: 1px solid var(--border); border-radius: 4px; }
	legend { padding: 0 .35rem; font-size: .85rem; color: var(--text-muted); }
	.warning { margin: 0 0 1rem; line-height: 1.5; color: var(--text-error-soft); }
	.actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: .75rem; margin-top: 1.25rem; }
	.danger { background: var(--error); border-color: var(--error); color: #fff; }
	.danger:hover:not(:disabled) { background: var(--error-dark); }
	.group-heading { display: flex; align-items: center; justify-content: space-between; gap: 1rem; flex-wrap: wrap; }
	.group-actions { display: flex; align-items: center; flex-wrap: wrap; gap: .5rem 1rem; }
	.needed-by { display: flex; align-items: center; flex-wrap: wrap; gap: .35rem; margin-top: .4rem; color: var(--text-muted); font-size: .8em; }
	.chip { flex-shrink: 1; min-width: 0; max-width: 100%; gap: .3rem; padding: .2rem .45rem; border-color: var(--border); color: var(--text-soft); font-size: 1em; }
	.chip span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.chip :global(svg) { flex-shrink: 0; }
	.chip:hover:not(:disabled) { background: var(--error); border-color: var(--error); color: #fff; }
	h3 { margin: 0; font-size: .95em; }
	.count { color: var(--text-muted); background: var(--control); border-radius: 4px; padding: .1rem .4rem; font-size: .85em; margin-inline-start: .3rem; }
	footer { flex-shrink: 0; display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: .75rem; border-top: 1px solid var(--border); padding: .75rem 1.5rem; }
	.save-status { color: var(--text-muted); font-size: .85em; }
	.save-actions { display: flex; gap: .75rem; flex-wrap: wrap; margin-inline-start: auto; }
	.primary { background: var(--neutral); border-color: var(--neutral); color: #fff; }
	.primary:hover:not(:disabled) { background: var(--neutral-dark); }
</style>
