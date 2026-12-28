<script>
	import { getContext } from 'svelte';
	import { _ } from 'svelte-i18n';
	import { bbcodeUrl } from '../bbcode';
	import { imageMenu, viewImages } from '../image-viewer.js';

	export let source;
	export let sourceStart = undefined;
	// An image inside a link opens that link instead.
	const linked = getContext('bbcode-link');
	let failed = false;
	let src;
	$: {
		src = bbcodeUrl(source);
		failed = false;
	}

	function enlarge({ currentTarget }) {
		const buttons = [...currentTarget.closest('.bbcode').querySelectorAll('button[data-enlarge]')];
		viewImages(buttons.map(button => button.dataset.enlarge), buttons.indexOf(currentTarget));
	}
</script>

{#key src}
	{#if !src}
		<span class="image-error" title={source} data-source-start={sourceStart}>{$_('bbcode.image_invalid')}</span>
	{:else if failed}
		<slot><span class="image-error" title={src} data-source-start={sourceStart}>{$_('bbcode.image_failed')}</span></slot>
	{:else if linked}
		<img {src} use:imageMenu={src} data-source-start={sourceStart} alt={$_('bbcode.img')} title={src} decoding="async" referrerpolicy="no-referrer" on:error={() => failed = true}/>
	{:else}
		<button type="button" data-enlarge={src} aria-label={$_('image_enlarge')} use:imageMenu={src} on:click={enlarge}><img {src} data-source-start={sourceStart} alt={$_('bbcode.img')} title={src} decoding="async" referrerpolicy="no-referrer" on:error={() => failed = true}/></button>
	{/if}
{/key}

<style>
	img {
		width: auto;
		height: auto;
		max-width: 100%;
		max-height: min(20rem, 35vh);
		object-fit: contain;
		vertical-align: middle;
	}
	button {
		max-width: 100%;
		padding: 0;
		border: 0;
		background: none;
		vertical-align: middle;
		cursor: zoom-in;
	}
	button:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: 2px;
	}
	.image-error {
		display: inline-block;
		max-width: 100%;
		padding: .4rem .7rem;
		border: 1px dashed var(--border-muted);
		border-radius: 4px;
		color: var(--text-muted);
		font-size: .85em;
		white-space: normal;
	}
</style>
