<script lang="ts">
	import { createEventDispatcher } from 'svelte';
	import { _ } from 'svelte-i18n';
	import { invoke } from '@tauri-apps/api/core';
	import CloudUpload from '@lucide/svelte/icons/cloud-upload';
	import Cross from '@lucide/svelte/icons/x';
	import Folder from '@lucide/svelte/icons/folder';
	import IconOptimizer from './IconOptimizer.svelte';
	import { translateError } from '../i18n';
	import { tippy, tippySticky } from '../tippy';
	import { taskError } from '../transactions';
	import type { OptimizedIcon } from '../types';

	/** The published addon's icon. */
	export let publishedUrl: string | null = null;
	/** Whether the addon is already on the Workshop. */
	export let published = false;
	export let active = false;
	export let disabled = false;
	export let icon: OptimizedIcon | null = null;
	export let busy = false;

	const dispatch = createEventDispatcher<{ publish: void }>();
	let picker: IconOptimizer;
	// The preview image the backend uploads when no icon is chosen: the user's Steam avatar
	let defaultUrl: string | null = '/img/steam_anonymous.jpg';

	$: url = icon?.dataUrl ?? publishedUrl;
	$: if (!active) picker?.cancel();
	$: if (active) refreshDefaultIcon();
	refreshDefaultIcon();

	function refreshDefaultIcon() {
		invoke<string>('default_workshop_icon').then(icon => {
			if (icon) defaultUrl = 'data:image/png;base64,' + icon;
		}).catch(error => {
			defaultUrl = null;
			taskError(translateError(String(error)));
		});
	}

	function browse() {
		picker.browse();
	}

	export function remove() {
		picker?.cancel();
		icon = null;
	}
</script>

{#if url}
	<button type="button" id="icon-container" aria-label={$_(icon ? 'icon_options' : 'choose_icon')} on:click={browse}>
		<span id="addon-icon-background" style="background-image: url('{url}')"></span>
		<span id="addon-icon"><img src={url} alt=""/></span>
	</button>
{:else}
	<button type="button" id="icon-container" aria-label={$_('choose_icon')} on:click={browse} use:tippySticky={$_('default_icon_tip')}>
		<span id="addon-icon-background" style="background-image: url('{defaultUrl}')"></span>
		<span id="addon-icon"><img src={defaultUrl} alt=""/></span>
	</button>
{/if}
<div id="icon-browse-container">
	{#if icon}
		<button type="button" id="icon-browse" on:click={remove}><Cross class="icon" size="1rem"/>{$_(published ? 'workshop_undo' : 'remove_icon')}</button>
	{:else}
		<button type="button" id="icon-browse" on:click={browse}><Folder class="icon" size="1rem"/>{$_('browse')}</button>
	{/if}
	{#if published && !disabled}
		<button type="button" id="icon-publish" aria-label={$_('publish_icon')} aria-disabled={busy || !icon} on:click={() => dispatch('publish')} use:tippy={$_('publish_icon')} class:disabled={busy || !icon}><CloudUpload class="icon" size="1rem"/></button>
	{/if}
</div>
<IconOptimizer bind:this={picker} bind:result={icon} bind:busy upscale={AppSettings.upscale_addon_icon} {disabled}/>

<style>
	#icon-container, #icon-browse-container {
		flex-shrink: 0;
		margin-bottom: .6rem;
	}
	#icon-container {
		position: relative;
		overflow: hidden;
		cursor: pointer;
		background-color: var(--bg-sunken-4);
		box-shadow: inset 0 0 6px 2px rgb(0 0 0 / 20%);
		border: 1px solid var(--border-sunken);
		border-radius: .4rem;
		display: block;
		width: 100%;
		padding: 0;
	}
	#icon-container:focus-visible, #icon-browse:focus-visible, #icon-publish:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: -2px;
	}
	#icon-browse-container {
		display: flex;
	}
	#icon-browse {
		flex: 1;
	}
	#icon-browse, #icon-publish {
		cursor: pointer;
		background: var(--control);
		box-shadow: 0px 0px 2px 0px rgb(0 0 0 / 40%);
		border-radius: 4px;
		padding: .7rem;
		display: flex;
		align-items: center;
		justify-content: center;
		border: 0;
		font: inherit;
		color: inherit;
	}
	#icon-publish {
		margin-left: .5rem;
		background-color: var(--neutral);
		color: #fff;
		transition: background-color .5s;
	}
	#icon-publish.disabled {
		cursor: default;
		background-color: var(--control);
	}
	#icon-browse:active, #icon-publish:active {
		background: var(--bg-raised);
	}
	#icon-browse > :global(.icon) {
		margin-right: .5rem;
	}
	#addon-icon {
		display: block;
		width: 100%;
		height: 100%;
		position: relative;
		max-height: 100%;
	}
	#addon-icon img {
		position: absolute;
		background-image: url('/img/transparency.svg');
		margin: auto;
		top: 0;
		left: 0;
		right: 0;
		bottom: 0;
		max-width: 100%;
		max-height: 100%;
		display: block;
	}
	#addon-icon-background {
		position: absolute;
		width: calc(100% + 10px);
		height: calc(100% + 10px);
		background-size: cover;
		background-position: 50% 50%;
		filter: blur(5px);
		left: -5px;
		top: -5px;
		z-index: 0;
	}
	#icon-container {
		flex: 0 1 18rem;
		min-height: 9rem;
	}
</style>
