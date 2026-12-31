<script>
	import { _ } from 'svelte-i18n';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import { formatSize } from '../format.js';
	import { workshopUrl } from '../collections.js';
	import { settings } from '../settings.js';
	import PreviewImage from './PreviewImage.svelte';

	export let id;
	/** @type {import('../types').CollectionEntry | null} */
	export let entry = null;
	export let pending = false;
	export let selected = false;
	export let willSubscribe = false;
	export let note = '';
</script>

<li class:pending class:selected data-preview-host>
	<slot name="start"></slot>
	{#if entry?.previewUrl}<span class="thumbnail"><PreviewImage src={entry.previewUrl}/></span>{:else}<div class="image-placeholder" aria-hidden="true">?</div>{/if}
	<div class="text">
		<a href={workshopUrl(id)} target="_blank" rel="noreferrer">{entry?.title ?? (entry ? $_('collections_unavailable_item') : id)}{#if !$settings.open_workshop_pages_in_app}<ExternalLink size=".75rem"/>{/if}</a>
		<small>{id}{#if entry?.fileSize}{' · '}{$formatSize(entry.fileSize)}{/if}{#if entry && entry.status !== 'available'}{' · '}<span class="status">{$_('collections_status_' + entry.status)}</span>{/if}{#if note}{' · '}{note}{/if}{#if pending}{' · '}<span class="pending-label">{$_('workshop_pending_addition')}</span>{/if}{#if willSubscribe}{' · '}<span class="pending-label">{$_('collections_will_subscribe')}</span>{/if}</small>
		<slot name="detail"></slot>
	</div>
	<slot></slot>
</li>

<style>
	li { display: flex; align-items: center; gap: .75rem; padding: .6rem .75rem; background: var(--bg-preview); border-radius: 4px; margin-bottom: .5rem; }
	li.pending { background: color-mix(in srgb, var(--neutral) 12%, var(--bg-preview)); }
	li.selected { background: color-mix(in srgb, var(--neutral) 18%, var(--bg-preview)); box-shadow: inset 0 0 0 2px var(--neutral); }
	.thumbnail, .image-placeholder { width: 2.6rem; height: 2.6rem; border-radius: 4px; flex-shrink: 0; overflow: hidden; background: var(--control); }
	.image-placeholder { display: grid; place-items: center; color: var(--text-muted); }
	.text { min-width: 0; flex: 1; }
	a { display: inline-flex; align-items: center; gap: .3rem; color: var(--link); overflow-wrap: anywhere; font-size: .9em; text-decoration: none; }
	a:hover { text-decoration: underline; }
	a:focus-visible { outline: 2px solid #127cff; outline-offset: 1px; }
	small { display: block; color: var(--text-muted); font-size: .8em; margin-top: .25rem; overflow-wrap: anywhere; }
	.status { color: var(--text-error-soft); }
	.pending-label { color: var(--text); }
</style>
