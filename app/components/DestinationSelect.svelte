<script>
	import { trimPath } from '../steam.js';
	import { _ } from 'svelte-i18n';
	import { tippy } from '../tippy.js';
	import Folder from '@lucide/svelte/icons/folder';
	import Download from '@lucide/svelte/icons/download';
	import FolderAdd from '@lucide/svelte/icons/folder-plus';
	import { saveSettings } from '../settings.js';
	import Modal from './Modal.svelte';
	import * as dialog from '@tauri-apps/plugin-dialog';

	export let active;
	export let text;
	export let callback;
	export let cancel = null;
	export let extractedName = null;
	export let forceCreateFolder = false;

	/** The chosen destination, its path, and whether to create a folder for the addon.
	 * @type {[string | null, string | null, boolean]} */
	let extractPath = [null, null, AppSettings.create_folder_on_extract];
	let extractPathInput;

	function computeExtractPath(click) {
		if (!click) {
			if (extractPathInput.value.length !== 0) return;
			if (extractPath[0]) return;
		}

		const dest = click ? this.dataset.dest : null;
		switch(this.dataset.dest) {
			case 'tmp':
				extractPath = [dest, trimPath(AppData.temp_dir) + PATH_SEPARATOR + 'nwmpublisher', AppSettings.create_folder_on_extract];
				break;

			case 'addons':
				extractPath = [dest, trimPath(AppData.gmod_dir) + PATH_SEPARATOR + 'garrysmod' + PATH_SEPARATOR + 'addons', AppSettings.create_folder_on_extract];
				break;

			case 'downloads':
				extractPath = [dest, trimPath(AppData.downloads_dir), AppSettings.create_folder_on_extract];
				break;

			default:
				extractPath = [null, null, AppSettings.create_folder_on_extract];
		}

		extractPathInput.value = '';
	}
	function extractDestHover() {
		if (this === extractPathInput) {
			if (this.value.length === 0) {
				extractPath = [null, null, AppSettings.create_folder_on_extract];
			} else {
				extractPath = ['browse', trimPath(this.value), AppSettings.create_folder_on_extract];
			}
		} else {
			computeExtractPath.call(this, false);
		}
	}
	function extractDestInputted() {
		if (this.value === "" || (extractPath[0] !== null && extractPath[0] !== 'browse')) return;
		extractPath = ['browse', trimPath(this.value), AppSettings.create_folder_on_extract];
		this.value = '';
	}
	function extractDestFocused() {
		if (!!extractPath[0]) {
			this.value = extractPath[1];
		}
	}
	/** @this {HTMLInputElement} */
	function extractDestLostFocus() {
		if (this.value.length > 0 && !!extractPath[1]) {
			this.value = '';
		}
	}
	function extractDestHoverLeave() {
		if (extractPathInput.value.length !== 0) return;
		if (extractPath[0] === null) {
			extractPath = [null, null, AppSettings.create_folder_on_extract];
		}
	}
	function updateExtractDest() {
		if (this.dataset.dest === extractPath[0]) {
			extractPath = [null, null, AppSettings.create_folder_on_extract];
		} else {
			computeExtractPath.call(this, true);
		}
	}
	function extractDestBrowse() {
		if ('browse' === extractPath[0]) {
			extractPath = [null, null, AppSettings.create_folder_on_extract];
		} else {
			dialog.open({
				defaultPath: AppSettings.destinations[0],
				directory: true,
			}).then(path => {
				if (!!path) extractPath = ['browse', trimPath(path), AppSettings.create_folder_on_extract]
			});
		}
	}
	function extractableHistoryPath() {
		extractPath = ['browse', trimPath(this.textContent), AppSettings.create_folder_on_extract];
	}
	function createFolderUpdated() {
		AppSettings.create_folder_on_extract = this.checked;
		extractPath = [extractPath[0], extractPath[1], this.checked];
		saveSettings({ create_folder_on_extract: AppSettings.create_folder_on_extract }).catch(() => {});
	}

	function doCallback() {
		switch (extractPath[0]) {
			case 'browse':
				return callback((forceCreateFolder || extractPath[2]) ? { NamedDirectory: extractPath[1] } : { Directory: extractPath[1] });

			case 'tmp':
				return callback('Temp');

			case 'addons':
				return callback('Addons');

			case 'downloads':
				return callback('Downloads');
		}
	}
</script>

<Modal id="destination-select" cancel={cancel} active={active} padding="1.5rem">
	<h1>{$_('extract_where_to')}</h1>
	<h4>{$_('extract_overwrite_warning')}</h4>

	<input type="text" name="path" on:input={extractDestHover} on:focus={extractDestFocused} on:blur={extractDestLostFocus} on:change={extractDestInputted} bind:this={extractPathInput} placeholder={extractPath[0] ? (extractPath[1] + ((forceCreateFolder || extractPath[2]) ? (PATH_SEPARATOR + (extractedName ?? 'addon_name')) : '')) : (extractedName ?? 'addon_name')}/>

	{#if extractPath[0] === 'browse' && !forceCreateFolder}
		<div id="checkbox">
			<label>
				<input type="checkbox" id="named" name="named" on:change={createFolderUpdated} checked={AppSettings.create_folder_on_extract}>
				<span>{$_('create_folder')}</span>
			</label>
		</div>
	{/if}

	<div id="destinations">
		<button type="button" class="destination" class:active={extractPath[0] === 'browse'} aria-pressed={extractPath[0] === 'browse'} on:click={extractDestBrowse} data-dest="browse">
			<Folder class="icon"/>
			<span>{$_('browse')}</span>
		</button>

		<button type="button" class="destination" disabled={!AppData.temp_dir} class:active={extractPath[0] === 'tmp'} aria-pressed={extractPath[0] === 'tmp'} use:tippy={$_('extract_open_tip')} on:mouseover={extractDestHover} on:focus={extractDestHover} on:click={updateExtractDest} on:mouseleave={extractDestHoverLeave} on:blur={extractDestHoverLeave} data-dest="tmp">
			<FolderAdd class="icon"/>
			<span>{$_('open')}</span>
		</button>

		<button type="button" class="destination" disabled={!AppData.gmod_dir} class:active={extractPath[0] === 'addons'} aria-pressed={extractPath[0] === 'addons'} on:mouseover={extractDestHover} on:focus={extractDestHover} on:mouseleave={extractDestHoverLeave} on:blur={extractDestHoverLeave} on:click={updateExtractDest} data-dest="addons">
			<img src="/img/gmod.svg" alt=""/>
			<span>{$_('addons_folder')}</span>
		</button>

		<button type="button" class="destination" disabled={!AppData.downloads_dir} class:active={extractPath[0] === 'downloads'} aria-pressed={extractPath[0] === 'downloads'} on:mouseover={extractDestHover} on:focus={extractDestHover} on:mouseleave={extractDestHoverLeave} on:blur={extractDestHoverLeave} on:click={updateExtractDest} data-dest="downloads">
			<Download class="icon"/>
			<span>{$_('downloads_folder')}</span>
		</button>
	</div>

	{#if AppSettings.destinations.length > 0}
		<div id="history" class="hide-scroll">
			{#each AppSettings.destinations as path}
				<button type="button" on:click={extractableHistoryPath} class:active={extractPath[0] === 'browse' && extractPath[1] === path} aria-pressed={extractPath[0] === 'browse' && extractPath[1] === path}>{path}</button>
			{/each}
		</div>
	{/if}

	<button type="button" class="extract-btn" on:click={doCallback} disabled={!extractPath[0]}>{text}</button>
</Modal>

<style>
	:global(#destination-select) {
		text-align: center;
	}

	h1 {
		margin-top: 0;
		margin-bottom: 0;
	}
	h4 {
		margin-top: .8rem;
		margin-bottom: 1.5rem;
	}

	#destinations {
		display: grid;
		grid-template-rows: 7rem;
		grid-template-columns: 7rem 7rem 7rem 7rem;
		grid-gap: 1rem;
	}
	#destinations .destination {
		border-radius: .4rem;
		background-color: var(--bg-preview);
		box-shadow: 0 0 6px rgb(0 0 0 / 20%);
		border: 1px solid var(--border-sunken);
		cursor: pointer;
		height: 7rem;
		width: 7rem;
		padding: 1rem;
		display: flex;
		flex-direction: column;
		justify-content: center;
		align-items: center;
		font: inherit;
		color: inherit;
	}
	#destinations .destination:disabled {
		cursor: default !important;
		pointer-events: none !important;
		-webkit-pointer-events: none !important;
		filter: brightness(0.5) grayscale(1);
	}
	#destinations .destination:active,
	#destinations .destination.active {
		background-color: var(--bg-sunken-3);
	}
	#destinations .destination img, #destinations .destination :global(.icon) {
		height: 2.5rem;
		width: 2.5rem;
		margin-bottom: .6rem;
	}
	#destinations .destination > span {
		white-space: nowrap;
	}
	#destinations .destination:focus-visible, #history > button:focus-visible, .extract-btn:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: 2px;
	}
	input[type='text'] {
		appearance: none;
		border: none;
		border-radius: 0;
		text-align: left;
		display: block;
		margin-bottom: .8rem;
		padding: .8rem;
		background-color: var(--bg-sunken-3);
		width: 100%;
		font: inherit;
		color: var(--text);
		font-size: .9em;
	}
	input[type='text']:focus {
		outline: none;
	}
	input[type='text']:placeholder-shown {
		text-align: center;
	}
	#history {
		flex: 1;
		overflow: auto;
		margin-top: 1.5rem;
		background-color: var(--bg-preview);
		box-shadow: inset 0 0 6px 2px rgb(0 0 0 / 20%);
		border: 1px solid var(--border-sunken);
		border-radius: .4rem;
	}
	#history > button {
		display: block;
		width: 100%;
		border: 0;
		background: none;
		font: inherit;
		color: inherit;
		padding: .6rem;
		font-size: .9em;
		text-align: left;
		cursor: pointer;
		transition: background-color .1s;
		word-break: break-all;
	}
	#history > button:nth-child(2n-1) {
		background-color: rgb(0, 0, 0, .12);
	}
	#history > button.active {
		background-color: var(--bg-sunken-3);
	}
	#checkbox {
		margin-bottom: 1rem;
		display: inline-flex;
		justify-content: center;
		align-items: center;
	}
	#checkbox label {
		cursor: pointer;
	}
	#checkbox label > * {
		vertical-align: middle;
	}
	.extract-btn {
		margin-top: 1rem;
	}

	.extract-btn {
		display: block;
		width: 100%;
		border: 0;
		font: inherit;
		padding: .7rem;
		text-align: center;
		background-color: var(--neutral);
		color: #fff;
		z-index: 3;
		box-shadow: 0 0 5px rgba(0, 0, 0, .1);
		cursor: pointer;
		text-shadow: 0px 1px 0px rgba(0, 0, 0, .6);
		line-height: 1;
		transition: background-color .5s;
	}
	.extract-btn:disabled {
		background-color: var(--control-hover-alt);
		cursor: default;
	}
</style>
