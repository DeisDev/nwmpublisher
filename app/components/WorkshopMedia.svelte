<script>
	import { _ } from 'svelte-i18n';
	import { onDestroy, tick } from 'svelte';
	import { invoke } from '@tauri-apps/api/core';
	import { TauriEvent } from '@tauri-apps/api/event';
	import { getCurrentWebview } from '@tauri-apps/api/webview';
	import Box from '@lucide/svelte/icons/box';
	import ImagePlus from '@lucide/svelte/icons/image-plus';
	import Play from '@lucide/svelte/icons/play';
	import Pencil from '@lucide/svelte/icons/pencil';
	import Undo from '@lucide/svelte/icons/undo-2';
	import X from '@lucide/svelte/icons/x';
	import Loading from './Loading.svelte';
	import { formatSize } from '../format.js';
	import { shrinkImage } from '../icon-optimizer.js';
	import { imageMenu, viewImages } from '../image-viewer.js';
	import { elementAtDrop } from '../settings.js';
	import { tippy } from '../tippy.js';
	import { taskError } from '../transactions.js';
	import { hasVideo, newItem, youtubeId } from '../workshop-media.js';

	export let items = [];
	export let disabled = false;
	export let busy = false;
	/** Whether the section is on screen, so it can take pasted and dropped images. */
	export let active = false;

	const IMAGE_NAME = /\.(png|jpe?g|gif)$/i;
	let section;
	let input;
	let linkInput;
	let link = '';
	let linkError = null;
	// The item that the next chosen image or typed link replaces.
	let imageTarget = null;
	let videoTarget = null;
	let preparing = [];
	let nextJob = 0;
	let dragging = false;
	let announcement = '';
	const controller = new AbortController();

	$: busy = preparing.length > 0;
	$: count = items.filter(item => !item.removed).length;
	$: if (!items.some(item => item.key === videoTarget)) videoTarget = null;
	$: listenForDrops(active && !disabled);

	const source = item => (item.media ?? item).value;
	const thumbnail = item => item.kind === 'youtube' ? `https://i.ytimg.com/vi/${source(item)}/mqdefault.jpg` : source(item);
	const isImage = item => item.kind === 'image' && !item.removed;

	function status(item) {
		if (item.removed) return $_('workshop_media_removed');
		if (item.index === null) return $_('workshop_media_new');
		if (item.media) return $_('workshop_media_replaced');
		return $_('workshop_media_kind_' + item.kind);
	}

	function sizes({ size, originalSize }) {
		return originalSize > size
			? $_('workshop_media_shrunk', { values: { from: $formatSize(originalSize), to: $formatSize(size) } })
			: $formatSize(size);
	}

	function enlarge(item) {
		const images = items.filter(isImage);
		viewImages(images.map(source), images.indexOf(item));
	}

	function chooseImages(target = null) {
		imageTarget = target;
		input.click();
	}

	function chosen() {
		const files = [...input.files];
		input.value = '';
		addImages(files.map(file => ({ name: file.name, read: async () => file })), imageTarget);
	}

	/** Images are prepared one at a time, so many large ones don't use up the memory. */
	async function addImages(sources, target = null) {
		if (disabled || !sources.length) return;
		const jobs = sources.map(({ name, read }) => ({ id: nextJob++, name, read, target }));
		const waiting = preparing.length > 0;
		preparing = [...preparing, ...jobs];
		if (!target) tick().then(() => section?.querySelector('.preparing')?.scrollIntoView({ block: 'nearest' }));
		if (!waiting) prepareNext();
	}

	async function prepareNext() {
		while (preparing.length && !controller.signal.aborted) {
			const { name, read, target } = preparing[0];
			try {
				const { dataUrl, size, originalSize } = await shrinkImage(await read(), controller.signal);
				const media = { kind: 'image', value: dataUrl, size, originalSize };
				if (controller.signal.aborted) return;
				if (target) items = items.map(item => item.key === target ? { ...item, media, removed: false } : item);
				else items = [...items, newItem(media)];
				announcement = $_(target ? 'workshop_media_replaced' : 'workshop_media_added', { values: { name } });
			} catch (error) {
				if (controller.signal.aborted) return;
				const known = { icon_source_large: 'icon_source_large', icon_failed: 'workshop_media_unreadable', media_gif_large: 'workshop_media_gif_large' };
				const reason = known[error.message ?? error];
				taskError($_('workshop_media_failed', { values: { name, error: reason ? $_(reason) : String(error.message ?? error) } }));
			}
			preparing = preparing.slice(1);
		}
	}

	function addVideo(text = link) {
		if (disabled) return false;
		const id = youtubeId(text);
		linkError = !id ? 'workshop_media_link_invalid' : hasVideo(items, id) ? 'workshop_media_link_duplicate' : null;
		if (linkError) return false;
		const media = { kind: 'youtube', value: id };
		items = videoTarget
			? items.map(item => item.key === videoTarget ? { ...item, media, removed: false } : item)
			: [...items, newItem(media)];
		announcement = $_(videoTarget ? 'workshop_media_replaced' : 'workshop_media_added', { values: { name: $_('workshop_media_kind_youtube') } });
		link = '';
		videoTarget = null;
		return true;
	}

	function replace(item) {
		if (item.kind === 'image') return chooseImages(item.key);
		videoTarget = item.key;
		linkError = null;
		linkInput.focus();
	}

	function stopReplacing() {
		videoTarget = null;
		link = '';
		linkError = null;
	}

	// The buttons of a tile change with its state, so the focus moves to the ones that took their place.
	async function update(item, change) {
		const index = items.indexOf(item);
		items = change === null ? items.filter(other => other !== item) : items.map(other => other === item ? { ...item, ...change } : other);
		await tick();
		const tiles = section.querySelectorAll('.tile');
		(tiles[Math.min(index, tiles.length - 1)]?.querySelector('.actions button, .undo') ?? section.querySelector('.add'))?.focus();
	}

	function remove(item) {
		if (item.index === null) update(item, null);
		else update(item, { removed: true, media: null });
	}

	function onPaste(event) {
		if (!active || disabled || document.querySelectorAll('dialog:modal').length !== 1) return;
		const files = [...event.clipboardData.files].filter(file => file.type.startsWith('image/'));
		const typing = event.target.closest?.('input, textarea, [contenteditable]');
		if (files.length && (!typing || typing === linkInput)) {
			event.preventDefault();
			addImages(files.map(file => ({ name: file.name, read: async () => file })));
		} else if (!typing && youtubeId(event.clipboardData.getData('text/plain'))) {
			event.preventDefault();
			link = event.clipboardData.getData('text/plain').trim();
			if (!addVideo()) linkInput.focus();
		}
	}

	let stopDrops = null;

	// Images can be dropped anywhere in the tab, because the section may be scrolled out of view.
	function listenForDrops(enabled) {
		if (enabled === !!stopDrops) return;
		if (!enabled) return stopDrops();
		let closed = false;
		const over = position => section?.closest('[role="tabpanel"]')?.contains(elementAtDrop(position));
		const webview = getCurrentWebview();
		const listeners = [
			webview.listen(TauriEvent.DRAG_OVER, ({ payload }) => dragging = !closed && over(payload.position)),
			webview.listen(TauriEvent.DRAG_LEAVE, () => dragging = false),
			webview.listen(TauriEvent.DRAG_DROP, ({ payload: { paths, position } }) => {
				dragging = false;
				if (closed || !over(position)) return;
				const images = paths.filter(path => IMAGE_NAME.test(path));
				if (images.length < paths.length) taskError($_('workshop_media_drop_unsupported'));
				section.scrollIntoView({ block: 'nearest' });
				addImages(images.map(path => {
					const name = path.split(/[\\/]/).pop();
					return { name, read: async () => new File([await invoke('read_dropped_image', { path })], name) };
				}));
			}),
		];
		stopDrops = () => {
			closed = true;
			dragging = false;
			stopDrops = null;
			for (const listener of listeners) listener.then(stop => stop(), () => {});
		};
		Promise.all(listeners).catch(error => console.error('Failed to listen for dropped images:', error));
	}

	onDestroy(() => {
		controller.abort();
		stopDrops?.();
	});
</script>

<svelte:window on:paste={onPaste}/>
<input hidden type="file" multiple={!imageTarget} accept=".jpg,.jpeg,.png,.gif" bind:this={input} on:change={chosen}/>

<section bind:this={section}>
	<h3>{$_('workshop_media')} <span class="count">{count}</span></h3>
	<p>{$_('workshop_media_help')}</p>
	<div class="group" class:dragging>
		<ul>
			{#each items as item (item.key)}
				{@const replacing = preparing.some(job => job.target === item.key)}
				<li class="tile" class:pending={item.index === null || item.media || item.key === videoTarget} class:removed={item.removed}>
					<div class="picture">
						{#if item.kind === 'image'}
							<button type="button" class="view" disabled={item.removed} aria-label={$_('image_enlarge')} use:imageMenu={item.media ? null : item.value} on:click={() => enlarge(item)}><img src={thumbnail(item)} alt="" loading="lazy"/></button>
						{:else if item.kind === 'youtube'}
							<a class="view" href={'https://www.youtube.com/watch?v=' + source(item)} target="_blank" rel="noreferrer" aria-label={$_('workshop_media_watch')}><img src={thumbnail(item)} alt="" loading="lazy"/><span class="play"><Play size="1.1rem" fill="currentColor"/></span></a>
						{:else}
							<div class="view other"><Box size="1.75rem"/></div>
						{/if}
						{#if replacing}
							<div class="cover"><Loading size="1.5rem"/></div>
						{:else if item.removed}
							<div class="cover"><button type="button" class="undo" {disabled} on:click={() => update(item, { removed: false })}><Undo size=".95rem"/>{$_('workshop_undo')}</button></div>
						{:else if item.kind !== 'other'}
							<div class="actions">
								{#if item.index !== null && item.media}
									<button type="button" {disabled} aria-label={$_('workshop_undo')} use:tippy={$_('workshop_undo')} on:click={() => update(item, { media: null })}><Undo size=".95rem"/></button>
								{:else if item.index !== null}
									<button type="button" {disabled} aria-label={$_('workshop_media_replace')} use:tippy={$_('workshop_media_replace')} on:click={() => replace(item)}><Pencil size=".9rem"/></button>
								{/if}
								<button type="button" class="remove" {disabled} aria-label={$_('workshop_media_remove')} use:tippy={$_('workshop_media_remove')} on:click={() => remove(item)}><X size=".95rem"/></button>
							</div>
						{/if}
					</div>
					<div class="caption"><b>{status(item)}</b>{#if item.media?.size && !item.removed}<span>{sizes(item.media)}</span>{:else if item.kind === 'other'}<span>{$_('workshop_media_other_help')}</span>{/if}</div>
				</li>
			{/each}
			{#each preparing.filter(job => !job.target) as job (job.id)}
				<li class="preparing">
					<div class="picture"><div class="view other"><Loading size="1.5rem"/></div></div>
					<div class="caption"><b>{$_('workshop_media_preparing')}</b><span>{job.name}</span></div>
				</li>
			{/each}
			<li class="add-item" class:alone={!items.length && !preparing.length}>
				<button type="button" class="add" {disabled} on:click={() => chooseImages()}>
					<ImagePlus size="1.5rem" strokeWidth={1.75}/>
					<b>{$_(dragging ? 'workshop_media_drop' : 'workshop_media_add')}</b>
					<span>{$_('workshop_media_add_help')}</span>
				</button>
			</li>
		</ul>
		<form class="video" on:submit|preventDefault={() => addVideo()}>
			<label for="workshop-video">{$_(videoTarget ? 'workshop_media_replace_video' : 'workshop_media_add_video')}</label>
			<div class="link">
				<input type="text" id="workshop-video" bind:this={linkInput} bind:value={link} on:input={() => linkError = null} {disabled} spellcheck="false" autocomplete="off" placeholder="https://www.youtube.com/watch?v=…" class:error={linkError} aria-invalid={!!linkError} aria-describedby={linkError ? 'workshop-video-error' : null}/>
				{#if videoTarget}<button type="button" on:click={stopReplacing}>{$_('cancel')}</button>{/if}
				<button type="submit" disabled={disabled || !link.trim()}>{$_(videoTarget ? 'workshop_media_replace' : 'workshop_add')}</button>
			</div>
			{#if linkError}<p class="link-error" id="workshop-video-error" role="alert">{$_(linkError)}</p>{/if}
		</form>
	</div>
	<span class="sr-only" role="status">{announcement}</span>
</section>

<style>
	h3 { margin: 0 0 .35rem; font-size: .9rem; }
	p { margin: 0 0 .6rem; color: var(--text-muted); line-height: 1.4; font-size: .8rem; }
	.count { margin-inline-start: .3rem; color: var(--text-muted); font-weight: 400; }
	.group { border: 1px solid var(--border); border-radius: 6px; background: var(--bg-panel); transition: border-color .12s, box-shadow .12s; }
	.group.dragging { border-color: var(--neutral); box-shadow: inset 0 0 0 1px var(--neutral); }
	ul { display: grid; grid-template-columns: repeat(auto-fill, minmax(10rem, 1fr)); gap: 1rem; margin: 0; padding: 1rem; list-style: none; }
	li { min-width: 0; display: flex; flex-direction: column; }
	.picture { position: relative; aspect-ratio: 16 / 9; border-radius: 4px; overflow: hidden; background: var(--bg-sunken-2); box-shadow: 0 0 0 1px var(--border); }
	.pending .picture { box-shadow: 0 0 0 2px var(--neutral); }
	.view { display: flex; align-items: center; justify-content: center; width: 100%; height: 100%; padding: 0; border: 0; border-radius: 4px; background: none; color: inherit; }
	button.view { cursor: zoom-in; }
	button.view:disabled { cursor: default; }
	.view img { width: 100%; height: 100%; object-fit: contain; }
	.view.other { color: var(--text-muted); }
	.view:focus-visible { outline: 2px solid #127cff; outline-offset: -2px; }
	.play { position: absolute; inset: 0; margin: auto; width: 2.4rem; height: 1.7rem; display: grid; place-items: center; border-radius: 6px; background: rgb(0 0 0 / 70%); color: #fff; pointer-events: none; }
	.removed .view { opacity: .25; filter: grayscale(1); }
	.actions { position: absolute; top: .35rem; inset-inline-end: .35rem; display: flex; gap: .3rem; }
	.actions button { display: grid; place-items: center; width: 1.75rem; height: 1.75rem; padding: 0; border: 0; border-radius: 4px; background: rgb(20 20 20 / 85%); box-shadow: 0 0 0 1px rgb(255 255 255 / 20%); color: #fff; cursor: pointer; transition: background-color .12s; }
	.actions button:hover:enabled { background: var(--neutral); }
	.actions button.remove:hover:enabled { background: var(--error); }
	.actions button:disabled { opacity: .5; cursor: default; }
	.actions button:focus-visible { outline: 2px solid #fff; outline-offset: -2px; }
	.cover { position: absolute; inset: 0; display: grid; place-items: center; }
	.undo { box-shadow: 0 1px 4px rgb(0 0 0 / 35%); }
	.caption { display: flex; flex-direction: column; gap: .1rem; margin-top: .4rem; color: var(--text-muted); font-size: .75rem; line-height: 1.35; }
	.caption b { font-weight: 400; }
	.pending .caption b, .removed .caption b { color: var(--text); }
	.caption span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.add { flex-direction: column; gap: .3rem; aspect-ratio: 16 / 9; width: 100%; padding: .5rem; border: 1px dashed var(--border-muted); background: none; color: var(--text-muted); }
	.add b { color: var(--text); font-weight: 500; }
	.add span { font-size: .75rem; }
	.add:hover:enabled, .dragging .add { border-color: var(--neutral); background: color-mix(in srgb, var(--neutral) 12%, transparent); }
	.add-item.alone { grid-column: 1 / -1; }
	.alone .add { aspect-ratio: auto; padding: 1.6rem 1rem; }
	.video { padding: .8rem 1rem 1rem; border-top: 1px solid var(--border); }
	label { display: block; margin-bottom: .5rem; font-size: .9rem; }
	.link { display: flex; flex-wrap: wrap; gap: .5rem; }
	input, button:not(.view) { font: inherit; font-size: .85rem; border-radius: 4px; }
	input { flex: 1 1 12rem; min-width: 0; padding: .55rem .8rem; border: 0; background: var(--fill); color: var(--text); box-shadow: 0 0 2px rgba(0, 0, 0, .4); }
	input:focus { outline: none; box-shadow: inset 0 0 0 1.5px #127cff; }
	input.error { box-shadow: inset 0 0 0 1.5px var(--error); }
	input:disabled { color: var(--text-muted); }
	.add, .undo, .link button { display: inline-flex; align-items: center; justify-content: center; line-height: 1.2; cursor: pointer; transition: background-color .12s, border-color .12s; }
	.undo, .link button { gap: .4rem; padding: .55rem .8rem; border: 0; background: var(--control); color: var(--text); }
	.undo:hover:enabled, .link button:hover:enabled { background: var(--control-hover); }
	.add:disabled, .undo:disabled, .link button:disabled { color: var(--text-muted); cursor: default; }
	.add:focus-visible, .undo:focus-visible, .link button:focus-visible { outline: 2px solid #127cff; outline-offset: 1px; }
	.link-error { margin: .4rem 0 0; color: var(--text-error); }
	.sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
	@media (prefers-reduced-motion: reduce) { * { transition: none !important; } }
</style>
