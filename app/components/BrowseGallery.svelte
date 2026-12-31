<script>
	import { _ } from 'svelte-i18n';
	import Play from '@lucide/svelte/icons/play';
	import BBCodeWidget from './BBCodeWidget.svelte';
	import { imageMenu, viewImages } from '../image-viewer.js';

	export let media = [];
	/** Fits the frame to a lone image instead of showing it in a 16:9 one. */
	export let fitSingle = false;

	let shown = 0;
	$: current = media[Math.min(shown, media.length - 1)];

	function enlarge() {
		const images = media.filter(item => item.type === 'image');
		viewImages(images.map(item => item.value), images.indexOf(current));
	}
</script>

<div class="gallery">
	<div class="stage" class:fit={fitSingle && media.length === 1 && current.type === 'image'}>
		{#if !current}
			<div class="empty"></div>
		{:else if current.type === 'youtube'}
			<BBCodeWidget widget={{ type: 'youtube', src: 'https://www.youtube.com/embed/' + current.value }} href={'https://www.youtube.com/watch?v=' + current.value}/>
		{:else}
			<button type="button" class="enlarge" aria-label={$_('image_enlarge')} use:imageMenu={current.value} on:click={enlarge}><img src={current.value} alt=""/></button>
		{/if}
	</div>
	{#if media.length > 1}
		<div class="thumbs scrollbar">
			{#each media as item, index}
				<button type="button" class:active={index === shown} aria-label={$_(item.type === 'youtube' ? 'browse_show_video' : 'browse_show_image', { values: { number: index + 1 } })} on:click={() => shown = index}>
					<img src={item.type === 'youtube' ? `https://i.ytimg.com/vi/${item.value}/default.jpg` : item.value} alt="" loading="lazy"/>
					{#if item.type === 'youtube'}<span class="play"><Play size="1rem"/></span>{/if}
				</button>
			{/each}
		</div>
	{/if}
</div>

<style>
	.gallery {
		min-width: 0;
	}
	.stage {
		aspect-ratio: 16 / 9;
		width: 100%;
		max-height: 55vh;
		display: flex;
		align-items: center;
		justify-content: center;
		overflow: hidden;
		border-radius: 4px;
		background: var(--bg-sunken-2);
		box-shadow: 0 0 2px 1px rgba(0, 0, 0, .5);
	}
	.stage.fit {
		aspect-ratio: auto;
		width: fit-content;
		max-width: 100%;
		max-height: none;
	}
	.stage.fit img {
		max-height: 55vh;
	}
	.stage img {
		max-width: 100%;
		max-height: 100%;
		object-fit: contain;
	}
	.enlarge {
		display: flex;
		align-items: center;
		justify-content: center;
		width: 100%;
		height: 100%;
		padding: 0;
		border: 0;
		background: none;
		cursor: zoom-in;
	}
	.enlarge:focus-visible {
		outline: 2px solid var(--text);
		outline-offset: -2px;
	}
	.stage :global(.widget), .stage :global(iframe) {
		width: 100%;
		height: 100%;
		border: 0;
	}
	.thumbs {
		display: flex;
		gap: .5rem;
		margin-top: .5rem;
		overflow-x: auto;
		padding-bottom: .25rem;
	}
	.thumbs button {
		position: relative;
		display: flex;
		flex: 0 0 4.5rem;
		height: 3.2rem;
		padding: 0;
		border: 2px solid transparent;
		border-radius: 4px;
		overflow: hidden;
		background: var(--bg-sunken-2);
		cursor: pointer;
	}
	.thumbs button.active {
		border-color: var(--neutral);
	}
	.thumbs button:focus-visible {
		outline: 2px solid var(--text);
		outline-offset: 2px;
	}
	.thumbs img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.play {
		position: absolute;
		inset: 0;
		display: flex;
		align-items: center;
		justify-content: center;
		color: #fff;
		background: rgb(0 0 0 / 35%);
	}
</style>
