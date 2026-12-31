<script>
	import { getFileTypeInfo } from '../steam.js';
	import { _ } from 'svelte-i18n';
	import { formatSize } from '../format.js';
	import { tippyFollow } from '../tippy.js';
	import ChevronUp from '@lucide/svelte/icons/chevron-up';
	import Copy from '@lucide/svelte/icons/copy';
	import FileDown from '@lucide/svelte/icons/file-down';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import Folder from '@lucide/svelte/icons/folder';
	import Search from '@lucide/svelte/icons/search';
	import FolderAdd from '@lucide/svelte/icons/folder-plus';
	import FolderX from '@lucide/svelte/icons/folder-x';
	import { afterUpdate, onDestroy } from 'svelte';
	import Dead from './Dead.svelte';
	import RejectedFiles from './RejectedFiles.svelte';
	import * as dialog from '@tauri-apps/plugin-dialog';
	import { taskError } from '../transactions.js';
	import { elementAtDrop } from '../settings.js';
	import { ignoreMenu } from '../ignored-patterns.js';
	import { TauriEvent } from '@tauri-apps/api/event';
	import { getCurrentWebview } from '@tauri-apps/api/webview';

	export let browsePath;
	/** @type {import('svelte/store').Readable<{ path: string, size: number }[]> | null} */
	export let entriesList = null;
	export let openEntry;
	/** @type {((path: string) => void) | null} */
	export let previewEntry = null;
	export let entryAction = 'extract';
	/** @type {string | null} */
	export let selectedPath = null;
	export let open;
	export let background = false;
	/** @type {((path: string) => void) | null} */
	export let fileSelect = null;
	export let dropActive = false;
	/** @type {string[] | null} */
	export let rejectedFiles = null;
	export let folderMissing = false;
	/** @type {(() => void) | null} */
	export let editIgnored = null;
	/** @type {((pattern: string, allAddons?: boolean) => void) | null} */
	export let ignore = null;
	export let ignoredCount = 0;

	let browsing = {
		dirs: Object.create(null),
		files: [],
		path: '',
		size: 0,
		total_files: 0,
	};

	// Rendering every match of a short search in a large addon would freeze the window.
	const MAX_MATCHES = 500;
	let allFiles = [];
	let query = '';
	let root;
	let searchInput;
	// Ignoring files reloads the list, which should stay in the same folder.
	let openFolder = '';
	$: browsePath, (query = '', openFolder = '');
	$: words = query.toLowerCase().split(/\s+/).filter(Boolean);
	$: searching = words.length > 0;
	$: matches = searching ? allFiles.filter(file => words.every(word => file.path.toLowerCase().includes(word))) : [];
	$: matchedSize = matches.reduce((size, file) => size + file.size, 0);
	$: shownFiles = searching ? matches.slice(0, MAX_MATCHES) : browsing.files;

	function onWindowKeydown(event) {
		if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey || event.key.toLowerCase() !== 'f') return;
		if (!searchInput || root.offsetParent === null) return;
		if (event.target !== document.body && event.target.closest?.('dialog') !== root.closest('dialog')) return;
		event.preventDefault();
		searchInput.focus();
		searchInput.select();
	}

	// Escape clears the search first, so it does not close the dialog around it.
	function searchKeydown(event) {
		if (event.key !== 'Escape' || !query) return;
		event.preventDefault();
		event.stopPropagation();
		query = '';
	}

	function initBrowser(fileEntries) {
		allFiles = [];
		const entries = {
			dirs: Object.create(null),
			files: [],
			path: '',
			size: 0,
			total_files: 0,
		};

		for (let i = 0; i < fileEntries.length; i++) {
			const entry = fileEntries[i];
			const components = entry.path.split('/');
			let path = entries;
			let path_str = '';
			// Count each file once per ancestor before collapsing directory shortcuts.
			path.size += entry.size;
			path.total_files++;
			for (let k = 0; k < components.length-1; k++) {
				const component = components[k];
				path_str += (k > 0 ? '/' : '') + component;

				if (!(component in path.dirs))
					path.dirs[component] = {
						dirs: Object.assign(Object.create(null), { '../': path }),
						files: [],
						path: path_str,
						size: 0,
						total_files: 0,
					};

				path = path.dirs[component];
				path.size += entry.size;
				path.total_files++;
			}

			const name = components[components.length-1];
			const [icon, type, extension] = getFileTypeInfo(name);

			const file = {
				path: entry.path,
				folder: components.slice(0, -1).join('/'),
				name,
				icon,
				type,
				extension,
				size: entry.size,
				typeTip: $_('file_types.' + type, { values: { extension } }),
			};
			path.files.push(file);
			allFiles.push(file);
		}

		browsing = createDirShortcuts(entries, '');
		if (ignore) reopenFolder();
	}

	function reopenFolder() {
		const next = Object.entries(browsing.dirs).find(([dir, entries]) => dir !== '../' && (openFolder + '/').startsWith(entries.path + '/'));
		if (!next) return;
		browsing = next[1];
		reopenFolder();
	}

	function createDirShortcuts(entries, path) {
		let i = 0; let _dir;
		for (let dir in entries.dirs) {
			if (dir === '../') continue;
			i++; _dir = dir;
			entries.dirs[dir] = createDirShortcuts(entries.dirs[dir], path + (path.length > 0 ? '/' : '') + dir);
			entries.dirs[dir].dirs['../'] = entries;
		}
		if (entries.files.length === 0 && i === 1 && path !== '') {
			let dir = entries.dirs[_dir];
			if (!("shortcut" in dir)) {
				dir.shortcut = path;
				dir.shortcut_dest = _dir;
			}
			return dir;
		}
		return entries;
	}

	let pathContainer;
	function scrollPath() {
		if (!pathContainer) return;
		pathContainer.scrollTo({
			left: pathContainer.scrollWidth,
			behavior: 'smooth'
		});
	}
	afterUpdate(scrollPath);

	function browseDirectory() {
		const path = this.dataset.path;
		browsing = browsing.dirs[path];
		openFolder = browsing.path;
	}

	function goUp() {
		if ("../" in browsing.dirs) {
			browsing = browsing.dirs['../'];
			openFolder = browsing.path;
		}
	}

	function selectFile() {
		dialog.open({ directory: true }).then(path => {
			if (path && path.length > 0) {
				fileSelect(path);
			}
		});
	}

	function folderDrop(node, enabled) {
		let stopListening = () => {};

		function update(enabled) {
			stopListening();
			if (!enabled) return;

			let closed = false;
			let unlisten;
			getCurrentWebview().listen(TauriEvent.DRAG_DROP, ({ payload: { paths, position } }) => {
				if (closed || !dropActive || !fileSelect) return;
				const target = elementAtDrop(position);
				if (!node.contains(target)) return;
				if (paths.length !== 1) {
					taskError($_('file_browser_drop_one_folder'));
					return;
				}
				fileSelect(paths[0]);
			}).then(stop => {
				// Closing can precede completion of the native listener registration.
				if (closed) stop();
				else unlisten = stop;
			}, error => {
				console.error('Failed to listen for folder drops:', error);
				if (!closed) taskError($_('file_browser_drop_error', { values: { error: String(error) } }));
			});

			stopListening = () => {
				if (closed) return;
				closed = true;
				unlisten?.();
			};
		}

		update(enabled);
		return { update, destroy: () => stopListening() };
	}

	function copy() {
		let path = pathContainer.innerText.trim();
		if (path.length > 0) {
			if (PATH_SEPARATOR !== '/') {
				path = path.replace(/\//g, PATH_SEPARATOR);
			}
			navigator.clipboard.writeText(path);
		}
	}

	function countDirs(dirs) {
		let count = 0;
		for (let dir in dirs) {
			if (dir === '../') continue;
			count++;
		}
		return count;
	}

	if (entriesList && entriesList.subscribe) {
		onDestroy(entriesList.subscribe(initBrowser));
	}
</script>

<svelte:window on:keydown={onWindowKeydown}/>

<main id="file-browser" bind:this={root} use:folderDrop={dropActive && !!fileSelect}>
	<div id="nav">
		{#if browsePath}
			<button type="button" id="up" class="control" aria-label={$_('go_up')} on:click={goUp}><ChevronUp class="icon" size="1rem"/></button>
			<div id="path" class="select hide-scroll" bind:this={pathContainer}>
				{#if browsing}
					{browsePath.replace(/\\/g, '/')}{browsing.path.length > 0 ? '/' : ''}{browsing.path}
				{:else}
					{browsePath.replace(/\\/g, '/')}
				{/if}
			</div>
			<button type="button" id="copy" class="control" aria-label={$_('copy_path')} on:click={copy} use:tippyFollow={$_('copy_path')}><Copy class="icon" size="1rem"/></button>
			<button type="button" id="open" class="control" aria-label={$_('open_addon_location')} on:click={open} use:tippyFollow={$_('open_addon_location')}><Folder class="icon" size="1rem"/></button>
		{:else}
			<div id="path" class="select hide-scroll" bind:this={pathContainer}>
				<div style="text-align:center">{$_('file_browser')}</div>
			</div>
		{/if}
	</div>

	{#if browsePath && !rejectedFiles && allFiles.length}
		<div class="search">
			<Search size="1rem" aria-hidden="true"/>
			<input type="search" bind:value={query} bind:this={searchInput} placeholder={$_('file_browser_search')} aria-label={$_('file_browser_search')} on:keydown={searchKeydown}/>
		</div>
	{/if}

	<div id="entries" class="hide-scroll" class:background={background}>
		{#if (!browsePath || folderMissing) && fileSelect}
			<button type="button" id="file-select" class:missing={folderMissing} on:click={selectFile}>
				<span>
					{#if folderMissing}
						<FolderX class="icon" size="4rem" stroke-width="1"/>
						<strong>{$_('file_browser_missing')}</strong>
						<small>{$_('file_browser_missing_help')}</small>
					{:else}
						<FolderAdd class="icon" size="4rem" stroke-width="1"/>
					{/if}
					<span>{$_('file_browser_select')}</span>
				</span>
			</button>
		{:else if rejectedFiles}
			<RejectedFiles files={rejectedFiles} {editIgnored} {ignore}/>
		{:else if browsing.total_files === 0}
			<div id="no-files">
				<div>
					<Dead size="4rem"/>
					<div>{$_('no_files_found')}</div>
				</div>
			</div>
		{:else if searching && !matches.length}
			<p class="no-matches" role="status">{$_('file_browser_no_matches')}</p>
		{:else}
			<table>
				<tbody>
					{#each searching ? [] : Object.entries(browsing.dirs) as [dir, entries]}
						{#if dir !== "../"}
							<tr on:click={browseDirectory} data-path={dir} use:ignoreMenu={{ path: entries.path, isFolder: true, ignore }}>
								<td><img use:tippyFollow={$_('file_types.folder')} src="/img/silkicons/folder.png" alt=""/></td>
								<td>
									<button type="button" class="file-name" data-path={dir} on:click|stopPropagation={browseDirectory}>
										{#if entries.shortcut}
											<span class="shortcut">{entries.shortcut}/</span><span>{entries.shortcut_dest}</span>
										{:else}
											<span>{dir}</span>
										{/if}
									</button>
								</td>
								<td><span>{entries.total_files === 1 ? $_('items_one') : $_('items_num', { values: { n: entries.total_files } })}</span></td>
								<td><span>{$formatSize(entries.size)}</span></td>
								{#if previewEntry}<td></td>{/if}
							</tr>
						{/if}
					{/each}
					{#each shownFiles as entry (entry.path)}
						<tr class:selected={selectedPath === entry.path} use:ignoreMenu={{ path: entry.path, ignore }} on:click={() => (previewEntry ?? openEntry)(entry.path)}>
							<td><img class="icon" use:tippyFollow={entry.typeTip} src="/img/silkicons/{entry.icon}" alt=""/></td>
							<td><button type="button" class="file-name" on:click|stopPropagation={() => (previewEntry ?? openEntry)(entry.path)}>{#if searching && entry.folder}<span class="shortcut">{entry.folder}/</span>{/if}{entry.name}</button></td>
							<td><span>{entry.typeTip}</span></td>
							<td><span>{$formatSize(entry.size)}</span></td>
							{#if previewEntry}
								<td><button type="button" class="entry-action" title={$_(entryAction === 'open' ? 'file_preview.open_file' : 'file_preview.extract_file', { values: { name: entry.name } })} aria-label={$_(entryAction === 'open' ? 'file_preview.open_file' : 'file_preview.extract_file', { values: { name: entry.name } })} on:click|stopPropagation={() => openEntry(entry.path)}>{#if entryAction === 'open'}<ExternalLink class="icon" size="1rem"/>{:else}<FileDown class="icon" size="1rem"/>{/if}</button></td>
							{/if}
						</tr>
					{/each}
				</tbody>
			</table>
		{/if}
	</div>

	{#if !rejectedFiles}
		<div id="ribbon">
			{#if searching}
				{$_('file_browser_matches', { values: { count: matches.length, total: allFiles.length } })}{#if matches.length > shownFiles.length}&nbsp;&nbsp;∣&nbsp;&nbsp;{$_('items_shown', { values: { n: shownFiles.length } })}{/if}&nbsp;&nbsp;∣&nbsp;&nbsp;{$formatSize(matchedSize)}
			{:else}
				<span>{browsing.total_files === 1 ? $_('items_one') : $_('items_num', { values: { n: browsing.total_files } })}&nbsp;&nbsp;∣&nbsp;&nbsp;{$_('items_shown', { values: { n: browsing.files.length + countDirs(browsing.dirs) } })}&nbsp;&nbsp;∣&nbsp;&nbsp;{$formatSize(browsing.size)}{#if ignoredCount}&nbsp;&nbsp;∣&nbsp;&nbsp;<button type="button" class="ignored" on:click={editIgnored}>{$_('ignored_patterns.ignored_count', { values: { count: ignoredCount } })}</button>{/if}</span>
			{/if}
		</div>
	{/if}
</main>

<style>
	.file-name { display: block; width: 100%; font: inherit; text-align: start; overflow-wrap: anywhere; }
	.file-name, .entry-action { color: inherit; background: transparent; border: 0; padding: 0; cursor: pointer; }
	.ignored { padding: 0; border: 0; background: none; color: var(--link); font: inherit; cursor: pointer; }
	.ignored:hover { text-decoration: underline; }
	.entry-action { display: flex; align-items: center; padding: .2rem; border-radius: 4px; }
	.entry-action:hover { background: var(--control); }
	button:focus-visible { outline: 2px solid #127cff; }
	#entries > table tr.selected { background: var(--control); }

	#entries > table td, #entries > table td > span, #entries > table td > img {
		vertical-align: middle;
	}
	#entries > table tr {
		cursor: pointer;
	}

	#entries > table {
		border-collapse: collapse;
		width: 100%;
		font-size: .9em;
	}
	#entries > table td {
		padding: .6rem;
		vertical-align: top !important;
	}
	#entries > table td:nth-child(3) {
		text-align: right;
	}
	#entries > table td:nth-child(4) {
		text-align: center;
	}
	#entries > table td:nth-child(1), #entries > table td:nth-child(4) {
		width: 1px;
		white-space: nowrap;
	}
	#entries > table td:nth-child(2) {
		padding-left: 0 !important;
		word-break: break-all;
	}
	#entries > table tr {
		transition: background-color .1s;
	}
	#entries > table tr:hover {
		background-color: var(--bg-panel);
	}
	#entries td:first-child img {
		width: 16px;
		height: 16px;
	}

	#file-browser {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
	}
	#entries {
		flex: 1;
		height: 0;
	}
	#entries.background {
		background-color: var(--bg-preview);
		box-shadow: inset 0 0 6px 2px rgb(0 0 0 / 20%);
		border: 1px solid var(--border-sunken);
	}
	.search {
		display: flex;
		align-items: center;
		gap: .45rem;
		padding-inline: .6rem;
		border-block-start: 1px solid var(--border);
		background: var(--bg-sunken);
		color: var(--text-muted);
	}
	.search:focus-within { box-shadow: inset 0 0 0 2px #127cff; }
	.search > :global(svg) { flex: none; }
	.search input {
		flex: 1;
		min-width: 0;
		padding: .5rem 0;
		border: 0;
		outline: none;
		background: transparent;
		color: var(--text);
		font: inherit;
		font-size: .85em;
	}
	.no-matches { margin: 0; padding: 2rem 1rem; color: var(--text-muted); text-align: center; }
	#entries .shortcut {
		opacity: .5;
	}
	#nav {
		background-color: var(--bg-sunken);
		font-size: .8em;
		display: flex;
	}
	#nav .control {
		padding: .6rem;
		cursor: pointer;
		position: relative;
		box-sizing: content-box;
		width: 1rem;
		border: 0;
		background: none;
		color: inherit;
		font: inherit;
	}
	#nav .control:not(:last-child) {
		padding-right: 0;
	}
	#nav .control :global(.icon) {
		position: absolute;
		top: 0;
		left: 0;
		right: 0;
		bottom: 0;
		margin: auto;
	}
	#path {
		padding: .6rem;
		padding-left: 0;
		padding-right: 0;
		flex: 1;
		white-space: nowrap;
		width: 0;
	}
	#ribbon {
		position: relative;
		font-size: .8em;
		text-align: center;
		padding: .6rem;
		background-color: var(--bg-sunken);
		transition: background-color .25s;
		display: grid;
		grid-template-rows: 1fr;
		grid-template-columns: 1fr;
	}

	#file-select, #no-files {
		display: flex;
		width: 100%;
		height: 100%;
		align-items: center;
		justify-content: center;
		padding: 1rem;
		opacity: .25;
	}
	#file-select {
		cursor: pointer;
		transition: opacity .25s;
		border: 0;
		background: none;
		color: inherit;
		font: inherit;
	}
	#file-select:hover, #file-select:focus-visible, #file-select.missing {
		opacity: 1;
	}
	#file-select strong, #file-select small {
		display: block;
	}
	#file-select strong {
		font-size: 1.3em;
	}
	#file-select small {
		margin: .4rem 0 1.25rem;
		font-size: .95em;
		color: var(--text-muted);
	}
	#file-select.missing > span > span {
		font-size: 1em;
		color: var(--link);
	}
	#file-select > span, #no-files > div {
		text-align: center;
	}
	#file-select > span > span {
		display: block;
	}
	#file-select > span > span, #no-files > div > div {
		font-size: 1.3em;
	}
	#file-select > span > :global(.icon), #no-files > div > :global(.dead) {
		margin-bottom: 1rem;
	}
</style>
