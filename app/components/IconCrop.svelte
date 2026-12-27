<script>
	import { _ } from 'svelte-i18n';

	export let src;
	export let width;
	export let height;
	export let crop;
	export let change;

	let drag;
	function move(x, y, size = crop.size) {
		x = Math.round(Math.max(0, Math.min(width - size, x)));
		y = Math.round(Math.max(0, Math.min(height - size, y)));
		if (x !== crop.x || y !== crop.y || size !== crop.size) change({ x, y, size });
	}

	function zoom(value) {
		const size = Math.max(1, Math.round(Math.min(width, height) / value));
		const offset = (crop.size - size) / 2;
		move(crop.x + offset, crop.y + offset, size);
	}

	function start(event) {
		if (event.button !== 0 || drag) return;
		event.currentTarget.setPointerCapture(event.pointerId);
		drag = { id: event.pointerId, x: event.clientX, y: event.clientY, crop, scale: crop.size / event.currentTarget.clientWidth };
	}

	function pan(event) {
		if (drag?.id !== event.pointerId) return;
		move(drag.crop.x + (drag.x - event.clientX) * drag.scale, drag.crop.y + (drag.y - event.clientY) * drag.scale);
	}

	function key(event) {
		const step = event.shiftKey ? 10 : 1;
		const delta = { ArrowLeft: [step, 0], ArrowRight: [-step, 0], ArrowUp: [0, step], ArrowDown: [0, -step] }[event.key];
		if (!delta) return;
		event.preventDefault();
		event.stopPropagation();
		move(crop.x + delta[0], crop.y + delta[1]);
	}
</script>

<button type="button" class:dragging={drag} aria-label={$_('icon_pan')} on:pointerdown={start} on:pointermove={pan}
	on:lostpointercapture={() => drag = null} on:keydown={key}>
	<img {src} alt="" draggable="false" style:width={width / crop.size * 100 + '%'} style:height={height / crop.size * 100 + '%'}
		style:left={-crop.x / crop.size * 100 + '%'} style:top={-crop.y / crop.size * 100 + '%'}/>
	<span></span>
</button>
<label>{$_('icon_zoom')}
	<input type="range" min="1" max="5" step=".01" value={Math.min(width, height) / crop.size} on:input={e => zoom(+e.currentTarget.value)}/>
	{crop.size} × {crop.size}
</label>

<style>
	button {
		position: relative; display: block; overflow: hidden; touch-action: none; cursor: grab;
		background: var(--bg-content); padding: 0; border: 0; width: 100%; aspect-ratio: 1;
	}
	button.dragging { cursor: grabbing; }
	img, span { position: absolute; pointer-events: none; max-width: none; }
	span { inset: 33.333% 0; border-block: 1px solid #ffffffaa; }
	span::after { content: ''; position: absolute; inset: -110% 33.333%; border-inline: 1px solid #ffffffaa; }
	label { display: flex; gap: .65rem; align-items: center; margin-top: .8rem; }
	input { flex: 1; min-width: 0; accent-color: var(--neutral); }
</style>
