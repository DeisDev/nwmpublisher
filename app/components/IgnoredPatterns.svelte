<script>
	import { _, number } from 'svelte-i18n';
	import { createEventDispatcher, onDestroy, tick } from 'svelte';
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Cross from '@lucide/svelte/icons/x';
	import Modal from './Modal.svelte';
	import { tippyFollow } from '../tippy.js';
	import { getFileTypeInfo } from '../steam.js';
	import { taskError } from '../transactions.js';
	import { translateError } from '../i18n';
	import { invoke } from '@tauri-apps/api/core';
	import { changeFolderIgnored, changeIgnored } from '../ignored-patterns.js';

	// Patterns from the addon's addon.json. Removing one also removes it from the file.
	export let addonIgnore = [];
	// Saved patterns for this addon's folder only.
	export let folderIgnore = [];
	/** @type {string | null} */
	export let contentPath = null;

	const dispatch = createEventDispatcher();
	const examples = [
		['*.zip', 'type'],
		['source/*', 'folder'],
		['notes.txt', 'root'],
		['*/notes.txt', 'nested'],
		['lua/test?.lua', 'character'],
	];
	const defaults = new Set(window.DEFAULT_IGNORE_GLOBS.map(ignore => ignore.toLowerCase()));
	let saved = [...new Set(AppSettings.ignore_globs)];
	let pattern = '';
	let scope = 'saved';
	let duplicate = false;
	let changed = false;
	// How many of the addon's files each pattern matches. Empty until known, and without a folder.
	let counts = {};
	let builtInCounts = {};
	// The count for the typed pattern, before it is added.
	let typedCount = null;
	let typedTimer;
	let typedRequest = 0;
	// The files of one pattern, shown in place of the patterns.
	let matches = null;
	let backButton;
	let returnFocus = null;
	let scrollTop = 0;
	let pending = null;
	let input;
	let list;

	$: groups = [
		{ id: 'folder', title: 'ignored_patterns.this_addon', help: 'ignored_patterns.this_addon_help', patterns: folderIgnore, counts, remove: removeFolder },
		{ id: 'addon', title: 'ignored_patterns.addon_json', help: 'ignored_patterns.addon_json_help', patterns: addonIgnore, counts, remove: removeAddon },
		{ id: 'saved', title: 'ignored_patterns.all_addons', help: 'ignored_patterns.all_addons_help', patterns: saved, counts, remove: removeSaved },
		{ id: 'built-in', title: 'ignored_patterns.built_in', help: 'ignored_patterns.built_in_help', patterns: Object.keys(builtInCounts).sort(), counts: builtInCounts, remove: null },
	].filter(group => group.id === 'saved' || group.patterns.length);

	countFiles([...saved, ...folderIgnore, ...addonIgnore]);

	async function countFiles(patterns) {
		if (!contentPath) return;
		try {
			const result = await invoke('count_ignored_files', { path: contentPath, patterns });
			counts = { ...counts, ...Object.fromEntries(patterns.map((ignore, index) => [ignore, result.patterns[index]])) };
			// Some built-in patterns differ only in case.
			builtInCounts = Object.fromEntries(Object.entries(result.builtIn).map(([ignore, count]) => [ignore.toLowerCase(), count]));
		} catch (error) {
			// The file list shows why the folder can't be read.
			console.error('Could not count ignored files:', error);
		}
	}

	// Files are matched by their lowercase path with forward slashes.
	const normalize = pattern => pattern.trim().replaceAll('\\', '/').toLowerCase();

	const isIgnored = ignore => saved.includes(ignore) || defaults.has(ignore)
		|| (scope === 'folder' && (folderIgnore.includes(ignore) || addonIgnore.some(other => normalize(other) === ignore)));

	function typed() {
		duplicate = false;
		clearTimeout(typedTimer);
		const request = ++typedRequest;
		const ignore = normalize(pattern);
		if (!ignore) {
			typedCount = null;
			return;
		}
		typedTimer = setTimeout(async () => {
			duplicate = isIgnored(ignore);
			if (duplicate || !contentPath) return;
			try {
				const result = await invoke('count_ignored_files', { path: contentPath, patterns: [ignore] });
				if (request === typedRequest) typedCount = result.patterns[0];
			} catch (error) {
				if (request === typedRequest) typedCount = null;
				console.error('Could not count ignored files:', error);
			}
		}, 120);
	}
	onDestroy(() => clearTimeout(typedTimer));

	async function showMatches(event, ignore, builtIn = false) {
		const button = event.currentTarget;
		try {
			const result = await invoke('list_ignored_files', { path: contentPath, pattern: ignore, builtIn });
			if (!matches) {
				returnFocus = button.dataset.typed ? null : { id: button.closest('[data-group]').dataset.group, ignore };
				scrollTop = list.scrollTop;
			}
			matches = { ...result, pattern: ignore };
		} catch (error) {
			taskError(translateError(String(error)));
			return;
		}
		await tick();
		list.scrollTop = 0;
		backButton?.focus();
	}

	async function hideMatches() {
		matches = null;
		await tick();
		if (list) list.scrollTop = scrollTop;
		const item = returnFocus && [...list.querySelectorAll(`[data-group="${returnFocus.id}"] li`)].find(item => item.dataset.pattern === returnFocus.ignore);
		(item?.querySelector('.count') ?? input)?.focus({ preventScroll: true });
	}

	async function save(operation) {
		if (pending) return false;
		pending = operation();
		try {
			await pending;
		} catch {
			return false; // The error is already shown.
		} finally {
			pending = null;
		}
		saved = AppSettings.ignore_globs;
		changed = true;
		return true;
	}

	async function add() {
		const added = normalize(pattern);
		if (!added) return;
		duplicate = isIgnored(added);
		if (duplicate || !await (scope === 'folder' ? saveFolder(added, true) : save(() => changeIgnored(added, true)))) return;
		countFiles([added]);
		pattern = '';
		typed();
		matches = null;
		await tick();
		list?.querySelector(`[data-group="${scope}"] li:last-child`)?.scrollIntoView({ block: 'nearest' });
	}

	async function removeSaved(ignore) {
		return save(() => changeIgnored(ignore, false));
	}

	function saveFolder(ignore, ignored) {
		return save(async () => {
			[folderIgnore] = await changeFolderIgnored(contentPath, ignore, ignored);
		});
	}

	async function removeFolder(ignore) {
		return saveFolder(ignore, false);
	}

	async function removeAddon(ignore) {
		return save(async () => {
			try {
				addonIgnore = [...new Set(await invoke('remove_addon_json_ignore', { contentPath, pattern: ignore }))];
			} catch (error) {
				taskError($_('ignored_patterns.addon_json_save_failed', { values: { error: translateError(String(error)) } }));
				throw error;
			}
		});
	}

	async function remove(group, ignore, index) {
		if (!await group.remove(ignore)) return;
		duplicate = false;
		await tick();
		const buttons = list?.querySelectorAll(`[data-group="${group.id}"] li .remove`) ?? [];
		(buttons[Math.min(index, buttons.length - 1)] ?? input)?.focus();
	}

	async function close() {
		await pending?.catch(() => {});
		await tick();
		dispatch('close', changed);
	}
</script>

<Modal active={true} cancel={() => matches ? hideMatches() : close()} padding="1.5rem" labelledby="ignored-patterns-title" describedby="ignored-patterns-help">
	<div class="patterns">
		<h2 id="ignored-patterns-title">{$_('ignored_file_patterns')}</h2>
		<p id="ignored-patterns-help">{$_('ignored_patterns.help')}</p>
		<form on:submit|preventDefault={add}>
			<input type="text" bind:this={input} bind:value={pattern} on:input={typed} placeholder={$_('ignored_patterns.pattern')} aria-label={$_('ignored_patterns.pattern')} aria-invalid={duplicate} aria-describedby={duplicate ? 'ignored-patterns-error' : null} autocomplete="off" spellcheck="false"/>
			{#if contentPath}
				<div class="scope">
					<select bind:value={scope} on:change={typed} aria-label={$_('ignored_patterns.applies_to')}>
						<option value="saved">{$_('ignored_patterns.all_addons')}</option>
						<option value="folder">{$_('ignored_patterns.this_addon')}</option>
					</select>
					<ChevronDown size="1rem" aria-hidden="true"/>
				</div>
			{/if}
			<button type="submit" class="primary" disabled={!pattern.trim()}>{$_('ignored_patterns.add')}</button>
		</form>
		<div class="hints">
			<details class="examples">
				<summary><span class="chevron"><ChevronRight size=".9rem" aria-hidden="true"/></span>{$_('ignored_patterns.examples.label')}</summary>
				<dl>
					{#each examples as [example, meaning]}
						<dt class="select">{example}</dt>
						<dd>{$_('ignored_patterns.examples.' + meaning)}</dd>
					{/each}
				</dl>
			</details>
			{#if duplicate}
				<p id="ignored-patterns-error" class="error" role="alert">{$_('ignored_patterns.duplicate')}</p>
			{:else if typedCount !== null}
				<p role="status">
					{#if typedCount}
						<button type="button" class="link" data-typed="true" on:click={event => showMatches(event, normalize(pattern))}>{$_('ignored_patterns.matches', { values: { count: typedCount } })}</button>
					{:else}
						{$_('ignored_patterns.matches', { values: { count: 0 } })}
					{/if}
				</p>
			{/if}
		</div>
		<div class="list" bind:this={list}>
			{#if matches}
				<div class="matches-heading">
					<button type="button" class="back" bind:this={backButton} on:click={hideMatches}><ArrowLeft size="1rem" aria-hidden="true"/>{$_('ignored_patterns.back')}</button>
					<h3>{$_('ignored_patterns.matching', { values: { pattern: matches.pattern, count: matches.total } })}</h3>
				</div>
				<ul class="files">
					{#each matches.files as file (file)}
						<li><img src="/img/silkicons/{getFileTypeInfo(file)[0]}" alt=""/><span class="select">{file}</span></li>
					{/each}
				</ul>
				{#if matches.total > matches.files.length}<p>{$_('ignored_patterns.more', { values: { count: matches.total - matches.files.length } })}</p>{/if}
			{:else}
				{#each groups as group (group.id)}
					<section data-group={group.id}>
						<h3 id="ignored-patterns-{group.id}">{$_(group.title)}</h3>
						<p>{$_(group.help)}</p>
						{#if group.patterns.length}
							<ul aria-labelledby="ignored-patterns-{group.id}">
								{#each group.patterns as ignore, index (ignore)}
									<li data-pattern={ignore} class:unused={group.counts[ignore] === 0}>
										<span class="select">{ignore}</span>
										{#if group.counts[ignore]}<button type="button" class="count" aria-label={$_('ignored_patterns.show_matches', { values: { pattern: ignore, count: group.counts[ignore] } })} use:tippyFollow={$_('ignored_patterns.show_matches', { values: { pattern: ignore, count: group.counts[ignore] } })} on:click={event => showMatches(event, ignore, group.id === 'built-in')}>{$number(group.counts[ignore])}</button>{:else if ignore in group.counts}<small>{$number(0)}</small>{/if}
										{#if group.remove}<button type="button" class="remove" aria-label={$_('ignored_patterns.remove', { values: { pattern: ignore } })} on:click={() => remove(group, ignore, index)}><Cross size=".9rem" aria-hidden="true"/></button>{/if}
									</li>
								{/each}
							</ul>
						{:else}
							<p class="empty">{$_('ignored_patterns.empty')}</p>
						{/if}
					</section>
				{/each}
			{/if}
		</div>
		<div class="actions">
			<button type="button" on:click={close}>{$_('close')}</button>
		</div>
	</div>
</Modal>

<style>
	.patterns { display: flex; flex-direction: column; width: min(48rem, 80vw); height: min(38rem, 90vh - 3rem); }
	h2 { margin: 0 0 .5rem; font-size: 1.1rem; }
	p { margin: 0 0 1rem; color: var(--text-muted); font-size: .85rem; line-height: 1.5; }
	form { display: flex; gap: .75rem; margin-bottom: .75rem; }
	input { flex: 1; min-width: 0; padding: .65rem .75rem; border: 1px solid var(--border-strong); border-radius: .25rem; background: var(--control); color: var(--text); font: inherit; }
	.scope { position: relative; flex-shrink: 0; }
	.scope > :global(svg) { position: absolute; inset-inline-end: .6rem; top: calc(50% - .5rem); pointer-events: none; }
	select { height: 100%; padding-block: 0; padding-inline: .75rem 2.1rem; border: 1px solid var(--border-strong); border-radius: .25rem; appearance: none; background: var(--control); color: var(--text); font: inherit; cursor: pointer; }
	input[aria-invalid='true'] { border-color: var(--text-error); }
	.hints { display: grid; grid-template-columns: 1fr auto; gap: 1rem; align-items: start; }
	.hints p { margin: 0; line-height: normal; }
	.hints .error { color: var(--text-error); }
	.link { padding: 0; border: 0; background: none; color: var(--link); font: inherit; cursor: pointer; }
	.link:hover { text-decoration: underline; }
	summary { display: flex; align-items: center; gap: .5rem; width: fit-content; list-style: none; font-size: .85rem; cursor: pointer; }
	.chevron { display: inline-flex; transition: transform .15s; }
	details[open] .chevron { transform: rotate(90deg); }
	.examples { flex-shrink: 0; }
	.examples summary { color: var(--text-muted); }
	.examples summary:hover { color: var(--text); }
	dl { display: grid; grid-template-columns: auto 1fr; gap: .35rem 1.25rem; margin: 0; padding: .6rem 0 0 1.4rem; font-size: .8rem; line-height: 1.4; }
	dt { font-weight: 600; }
	dd { margin: 0; color: var(--text-muted); }
	.list { flex: 1; min-height: 6rem; margin: 1rem 0; padding-top: 1.25rem; overflow-y: auto; border-top: 1px solid var(--border); }
	section { margin-bottom: 1.5rem; }
	section:last-child { margin-bottom: 0; }
	h3 { margin: 0 0 .2rem; font-size: .9rem; font-weight: 600; }
	section > p { margin: 0 0 .7rem; font-size: .8rem; }
	section > .empty { margin: 0; color: var(--text); }
	ul { margin: 0; padding: 0; list-style: none; }
	section ul { display: flex; flex-wrap: wrap; gap: .5rem; }
	section li { display: flex; align-items: center; max-width: 100%; border: 1px solid var(--border); border-radius: 4px; background: var(--control); font-size: .85rem; }
	section li span { min-width: 0; padding: .4rem .2rem .4rem .65rem; overflow-wrap: anywhere; }
	li small, .count { padding: .1rem .35rem; color: var(--text-muted); font-size: .8rem; font-variant-numeric: tabular-nums; }
	.unused span { color: var(--text-muted); opacity: .75; }
	.count { border: 0; border-radius: 3px; background: none; font-family: inherit; cursor: pointer; }
	.count:hover { background: var(--fill); color: var(--text); }
	.matches-heading { display: flex; align-items: center; gap: 1rem; margin-bottom: .75rem; }
	.matches-heading h3 { min-width: 0; margin: 0; overflow-wrap: anywhere; }
	.back { display: flex; flex-shrink: 0; align-items: center; gap: .4rem; padding: .4rem .65rem; border: 0; border-radius: .25rem; background: var(--control); color: var(--text); font: inherit; font-size: .85rem; cursor: pointer; }
	.back:hover { background: var(--control-hover); }
	.files li { display: flex; align-items: center; gap: .6rem; padding: .35rem 0; font-size: .85rem; }
	.files span { min-width: 0; overflow-wrap: anywhere; }
	.files + p { margin: .5rem 0 0; }
	section .remove { display: flex; flex-shrink: 0; align-self: stretch; align-items: center; padding: 0 .5rem; border: 0; border-radius: 3px; background: none; color: var(--text-muted); cursor: pointer; }
	section .remove:hover { background: var(--error); color: #fff; }
	[data-group='built-in'] li { padding-inline-end: .3rem; background: none; }
	.actions { display: flex; justify-content: flex-end; }
	form button, .actions button { padding: .65rem .85rem; border: 0; border-radius: .25rem; background: var(--control); color: var(--text); font: inherit; cursor: pointer; }
	form .primary { background: var(--neutral); color: #fff; }
	form button:hover:enabled, .actions button:hover { filter: brightness(1.15); }
	form button:disabled { opacity: .45; cursor: default; }
	input:focus-visible, select:focus-visible, button:focus-visible { outline: 2px solid var(--text); outline-offset: 2px; }
	.list button:focus-visible, summary:focus-visible { outline: 2px solid var(--text); outline-offset: -2px; }
	@media (prefers-reduced-motion: reduce) { .chevron { transition: none; } }
</style>
