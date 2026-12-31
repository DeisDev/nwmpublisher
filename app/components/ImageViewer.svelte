<script>
	import { onMount, tick } from 'svelte';
	import { get } from 'svelte/store';
	import { _, locale } from 'svelte-i18n';
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import ZoomIn from '@lucide/svelte/icons/zoom-in';
	import ZoomOut from '@lucide/svelte/icons/zoom-out';
	import X from '@lucide/svelte/icons/x';
	import Loading from './Loading.svelte';
	import { currentContext } from './ContextMenu.svelte';
	import { imageMenu, imageViewer } from '../image-viewer.js';
	import { closeDialog, openDialog } from '../modals.js';
	import { formatPercent } from '../format.js';
	import { tippy } from '../tippy.js';

	const MARGIN = 32;
	const MAX_ZOOM = 8;
	const STEP = 1.4;
	const DRAG_DISTANCE = 4;

	const { images } = $imageViewer;
	let { index } = $imageViewer;

	let dialog;
	let stage;
	let width = 0;
	let height = 0;
	let natural = null;
	let failed = false;
	// null keeps the image fitted while the window changes size.
	let zoom = null;
	let x = 0;
	let y = 0;
	let press = null;
	let dragging = false;

	$: src = images[index];
	$: fit = natural && width && height ? Math.min((width - MARGIN) / natural.width, (height - MARGIN) / natural.height, 2) : 1;
	$: max = Math.max(MAX_ZOOM, fit);
	$: scale = zoom === null ? fit : Math.max(zoom, fit);
	$: status = $_('image_position', { values: { number: index + 1, total: images.length } });

	onMount(() => {
		dialog.showModal();
		openDialog(dialog);
		stage.focus({ preventScroll: true });
		preload();
	});

	function closed(event) {
		if (event.target !== dialog) return;
		closeDialog(dialog);
		imageViewer.set(null);
	}

	function preload() {
		for (const step of [1, -1]) new Image().src = images[(index + step + images.length) % images.length];
	}

	function show(step) {
		if (images.length < 2) return;
		index = (index + step + images.length) % images.length;
		natural = null;
		failed = false;
		resetZoom();
		tick().then(preload);
	}

	function loaded({ currentTarget }) {
		natural = { width: currentTarget.naturalWidth, height: currentTarget.naturalHeight };
	}

	function resetZoom() {
		zoom = null;
		x = y = 0;
	}

	function pan(nextX, nextY, atScale) {
		const limitX = Math.max(0, (natural.width * atScale - width) / 2);
		const limitY = Math.max(0, (natural.height * atScale - height) / 2);
		x = Math.min(limitX, Math.max(-limitX, nextX));
		y = Math.min(limitY, Math.max(-limitY, nextY));
	}

	/** Zooms while keeping the point under the pointer, or the centre, in place. */
	function zoomTo(target, event = null) {
		if (!natural) return;
		const next = Math.min(target, max);
		if (next <= fit) {
			resetZoom();
			return;
		}
		const bounds = stage.getBoundingClientRect();
		const originX = event ? event.clientX - bounds.left - width / 2 : 0;
		const originY = event ? event.clientY - bounds.top - height / 2 : 0;
		const ratio = next / scale;
		pan(originX - (originX - x) * ratio, originY - (originY - y) * ratio, next);
		zoom = next;
	}

	function onWheel(event) {
		const lines = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 33 : 1;
		zoomTo(scale * Math.exp(-event.deltaY * lines * (event.ctrlKey ? .01 : .002)), event);
	}

	function onPointerdown(event) {
		if (event.button !== 0) return;
		// This click only dismisses an open right-click menu.
		press = { x: event.clientX, y: event.clientY, startX: x, startY: y, image: event.target !== stage, menu: !!get(currentContext), moved: false };
		stage.setPointerCapture(event.pointerId);
	}

	function onPointermove(event) {
		if (!press || !stage.hasPointerCapture(event.pointerId)) return;
		const offsetX = event.clientX - press.x;
		const offsetY = event.clientY - press.y;
		if (!press.moved && Math.hypot(offsetX, offsetY) < DRAG_DISTANCE) return;
		press.moved = true;
		if (zoom === null || !natural) return;
		dragging = true;
		pan(press.startX + offsetX, press.startY + offsetY, scale);
	}

	function onClick(event) {
		const ended = press;
		press = null;
		if (!ended || ended.moved || ended.menu) return;
		if (!ended.image) dialog.close();
		else if (zoom === null) zoomTo(Math.max(1, fit * 2.5), event);
		else resetZoom();
	}

	// Captured on the window so the page underneath, such as the quick look, does not act on the same keys.
	function onKeydown(event) {
		if (event.target.closest?.('[role="menu"]')) return;
		const owner = event.target.closest?.('dialog');
		if (owner && owner !== dialog) return;
		event.stopPropagation();
		if (event.altKey || event.target.closest?.('input, select, textarea')) return;
		switch (event.key) {
			case 'ArrowLeft': show(-1); break;
			case 'ArrowRight': show(1); break;
			case '+':
			case '=': zoomTo(scale * STEP); break;
			case '-': zoomTo(scale / STEP); break;
			case '0': resetZoom(); break;
			default: return;
		}
		event.preventDefault();
	}
</script>

<svelte:window on:keydown|capture={onKeydown}/>

<dialog bind:this={dialog} aria-label={$_('image_viewer')} on:close={closed}>
	<div class="layout">
		<div class="bar">
			<span class="position" role="status">{images.length > 1 ? status : ''}</span>
			<button type="button" aria-label={$_('image_zoom_out')} use:tippy={$_('image_zoom_out')} disabled={!natural || scale <= fit} on:click={() => zoomTo(scale / STEP)}><ZoomOut size="1.2rem"/></button>
			<button type="button" class="percent" aria-label={$_('image_zoom_fit')} use:tippy={$_('image_zoom_fit')} disabled={!natural} on:click={resetZoom}>{natural ? formatPercent(Math.round(scale * 100) / 100, $locale) : ''}</button>
			<button type="button" aria-label={$_('image_zoom_in')} use:tippy={$_('image_zoom_in')} disabled={!natural || scale >= max} on:click={() => zoomTo(scale * STEP)}><ZoomIn size="1.2rem"/></button>
			<button type="button" aria-label={$_('close')} use:tippy={$_('close')} on:click={() => dialog.close()}><X size="1.2rem"/></button>
		</div>
		<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
		<div class="stage" class:zoomed={zoom !== null} class:dragging tabindex="-1" bind:this={stage} bind:clientWidth={width} bind:clientHeight={height}
			use:imageMenu={src.startsWith('data:') ? null : src}
			on:wheel|nonpassive|preventDefault={onWheel}
			on:pointerdown={onPointerdown}
			on:pointermove={onPointermove}
			on:lostpointercapture={() => dragging = false}
			on:click={onClick}>
			{#if failed}
				<p role="alert">{$_('image_load_failed')}</p>
			{:else}
				{#if !natural}<div class="loading-image"><Loading size="2rem"/></div>{/if}
				{#key src}
					<img {src} alt={status} draggable="false" referrerpolicy="no-referrer" class:ready={natural}
						style:width={natural ? natural.width * scale + 'px' : null}
						style:height={natural ? natural.height * scale + 'px' : null}
						style:transform={`translate(-50%, -50%) translate(${x}px, ${y}px)`}
						on:load={loaded} on:error={() => failed = true}/>
				{/key}
			{/if}
		</div>
		{#if images.length > 1}
			<button type="button" class="step previous" aria-label={$_('image_previous')} use:tippy={$_('image_previous')} on:click={() => show(-1)}><ChevronLeft size="1.75rem"/></button>
			<button type="button" class="step next" aria-label={$_('image_next')} use:tippy={$_('image_next')} on:click={() => show(1)}><ChevronRight size="1.75rem"/></button>
		{/if}
	</div>
</dialog>

<style>
	dialog {
		position: fixed;
		inset: 0;
		width: 100%;
		height: 100%;
		max-width: none;
		max-height: none;
		margin: 0;
		padding: 0;
		border: 0;
		overflow: hidden;
		overscroll-behavior: contain;
		background: transparent;
		color: var(--text);
	}
	dialog::backdrop {
		overflow: hidden;
		overscroll-behavior: contain;
		background: rgb(0 0 0 / 94%);
	}
	.layout {
		position: absolute;
		inset: 0;
		display: flex;
		flex-direction: column;
		color: #fff;
	}
	.bar {
		display: flex;
		align-items: center;
		gap: .4rem;
		padding: .6rem .75rem;
	}
	.position {
		margin-inline-end: auto;
		padding-inline-start: .4rem;
	}
	button {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		min-width: 2.25rem;
		height: 2.25rem;
		padding: 0 .4rem;
		border: 0;
		border-radius: 4px;
		background: rgb(255 255 255 / 12%);
		color: #fff;
		font: inherit;
		cursor: pointer;
	}
	button:hover:not(:disabled) {
		background: rgb(255 255 255 / 24%);
	}
	button:disabled {
		opacity: .45;
		cursor: default;
	}
	button:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: 2px;
	}
	.percent {
		min-width: 4rem;
		font-variant-numeric: tabular-nums;
	}
	.stage {
		position: relative;
		flex: 1;
		min-height: 0;
		overflow: hidden;
		touch-action: none;
	}
	.stage:focus {
		outline: none;
	}
	.stage p {
		margin: 0;
		position: absolute;
		inset: 0;
		display: grid;
		place-items: center;
	}
	.loading-image {
		position: absolute;
		inset: 0;
		display: grid;
	}
	img {
		position: absolute;
		top: 50%;
		left: 50%;
		max-width: none;
		visibility: hidden;
		cursor: zoom-in;
	}
	img.ready {
		visibility: visible;
	}
	.zoomed img {
		cursor: grab;
	}
	.dragging img {
		cursor: grabbing;
	}
	.step {
		position: absolute;
		top: 50%;
		width: 2.75rem;
		height: 3.5rem;
		transform: translateY(-50%);
		background: rgb(0 0 0 / 55%);
	}
	.step.previous {
		left: .75rem;
	}
	.step.next {
		right: .75rem;
	}
</style>
