<script>
	import { onDestroy } from 'svelte';
	import { _ } from 'svelte-i18n';
	import { defaults, readIcon, optimizeIcon, ICON_LIMIT } from '../icon-optimizer.js';
	import { formatSize } from '../format.js';
	import Loading from './Loading.svelte';
	import Modal from './Modal.svelte';
	import IconCrop from './IconCrop.svelte';

	/** @type {import('../types').OptimizedIcon | null} */
	export let result = null;
	export let busy = false;
	export let disabled = false;
	export let upscale = false;

	let input;
	let controller;
	let timer;
	let icon;
	let url;
	let settings;
	let draft;
	let error;
	let edge;
	let attempt;
	let seconds;
	let clock;
	let view;
	const targets = [1024, 768, 512, 256];
	const sizes = [0, 2048, 1024, 768, 512, 384, 256, 128];
	$: availableSizes = icon ? sizes.filter(n => n <= Math.max(icon.sourceWidth, icon.sourceHeight)) : [];

	export function browse() {
		if (disabled) return;
		if (result) open(result.file, result);
		else input.click();
	}

	function stop() {
		clearTimeout(timer);
		clearInterval(clock);
		controller?.abort();
	}

	export function cancel() {
		stop();
		if (url) URL.revokeObjectURL(url);
		url = icon = draft = null;
		busy = false;
	}
	onDestroy(cancel);

	function automatic() {
		return { ...defaults, square: upscale && icon.canSquare && icon.file.size <= ICON_LIMIT };
	}

	function failed(e) {
		error = ['icon_source_large', 'icon_timeout', 'icon_no_fit'].includes(e.message) ? e.message : 'icon_failed';
	}

	async function open(file, previous) {
		cancel();
		busy = true;
		error = null;
		edge = null;
		controller = new AbortController();
		const { signal } = controller;
		try {
			const source = await readIcon(file, signal);
			if (signal.aborted) return;
			url = URL.createObjectURL(source.source);
			icon = source;
			view = 'upload';
			if (previous) {
				settings = previous.options;
				draft = previous;
			} else prepare(automatic());
		} catch (e) {
			if (!signal.aborted) failed(e);
		}
	}

	function prepare(options, delay = 0) {
		stop();
		settings = options;
		draft = error = edge = null;
		attempt = seconds = 0;
		controller = new AbortController();
		const { signal } = controller;
		timer = setTimeout(async () => {
			const start = performance.now();
			clock = setInterval(() => seconds = Math.floor((performance.now() - start) / 1000), 1000);
			try {
				const next = await optimizeIcon(icon, options, signal, value => {
					if (signal.aborted) return;
					edge = value;
					attempt++;
				});
				if (!signal.aborted) draft = next;
			} catch (e) {
				if (!signal.aborted) failed(e);
			} finally {
				if (!signal.aborted) clearInterval(clock);
			}
		}, delay);
	}

	function change(key, value) {
		if (view !== 'crop') view = 'upload';
		prepare({ ...settings, [key]: value }, 180);
	}

	function toggleCrop() {
		if (settings.crop) {
			view = 'upload';
			change('crop', null);
		} else {
			const { sourceWidth: w, sourceHeight: h } = icon;
			const size = Math.min(w, h);
			view = 'crop';
			change('crop', { x: Math.floor((w - size) / 2), y: Math.floor((h - size) / 2), size });
		}
	}

	function apply() {
		if (!draft || disabled) return;
		result = draft;
		cancel();
	}
</script>

<input hidden type="file" accept=".jpg,.jpeg,.png,.gif" bind:this={input} on:change={() => {
	const file = input.files[0];
	input.value = '';
	if (file) open(file);
}}/>
<Modal active={busy} {cancel} labelledby="icon-options-title">
	<div class="editor">
		<header>
			<h2 id={busy ? 'icon-options-title' : undefined}>{$_('icon_options')}</h2>
			<button type="button" on:click={() => input.click()}>{$_('icon_replace')}</button>
		</header>
		{#if icon}
			<div class="workspace">
				<div class="preview">
					<div class="views">
						<button type="button" aria-pressed={view === 'original' || (view === 'upload' && !draft)} on:click={() => view = 'original'}>{$_('icon_original')}</button>
						{#if settings.crop}
							<button type="button" aria-pressed={view === 'crop'} on:click={() => view = 'crop'}>{$_('icon_crop')}</button>
						{/if}
						<button type="button" aria-pressed={view === 'upload' && !!draft} disabled={!draft} on:click={() => view = 'upload'}>{$_('icon_upload')}</button>
					</div>
					{#if view === 'crop'}
						<IconCrop src={url} width={icon.sourceWidth} height={icon.sourceHeight} crop={settings.crop}
							change={crop => prepare({ ...settings, crop }, 300)}/>
					{:else}
						<img src={view === 'upload' && draft ? draft.dataUrl : url} alt=""/>
					{/if}
				</div>
				<div class="options">
					<strong title={icon.file.name}>{icon.file.name}</strong>
					<p>{icon.sourceWidth} &times; {icon.sourceHeight} &middot; {$formatSize(icon.file.size)}</p>
					<label><input type="checkbox" checked={!!settings.crop} on:change={toggleCrop}/>{$_('icon_square_crop')}</label>
					{#if settings.crop}
						<p>{$_('icon_pan')}</p>
					{:else if icon.canSquare}
						<label><input type="checkbox" checked={settings.square} on:change={e => change('square', e.currentTarget.checked)}/>{$_('upscale_addon_icon')}</label>
					{/if}
					<label>{$_('icon_target')}
						<select value={settings.target} on:change={e => change('target', +e.currentTarget.value)}>
							{#each targets as n}<option value={n}>{$formatSize(n * 1024)}</option>{/each}
						</select>
					</label>
					{#if availableSizes.length > 1 && (!settings.square || settings.crop)}
						<label>{$_('icon_edge')}
							<select value={settings.maxEdge} on:change={e => change('maxEdge', +e.currentTarget.value)}>
								{#each availableSizes as n}<option value={n}>{n ? n + ' px' : $_('icon_auto')}</option>{/each}
							</select>
						</label>
					{/if}
					{#if icon.gif}
						<label>{$_('icon_colors')}
							<select value={settings.colors} on:change={e => change('colors', +e.currentTarget.value)}>
								{#each [256, 128, 64, 32, 16] as n}<option value={n}>{n}</option>{/each}
							</select>
						</label>
						<label>{$_('icon_loss')}
							<select value={settings.loss} on:change={e => change('loss', +e.currentTarget.value)}>
								{#each [0, 20, 40, 80, 160] as n}<option value={n}>{$_('icon_loss_' + n)}</option>{/each}
							</select>
						</label>
						<p>{$_('icon_gif_tip')}</p>
					{:else if icon.jpeg}
						<label>{$_('icon_quality')}
							<select value={settings.quality} on:change={e => change('quality', +e.currentTarget.value)}>
								{#each [100, 95, 92, 85, 75, 60] as n}<option value={n}>{n}%</option>{/each}
							</select>
						</label>
					{/if}
					<button type="button" on:click={() => { view = 'upload'; prepare(automatic()); }}>{$_('icon_reset')}</button>
				</div>
			</div>
		{/if}
		<footer>
			<div role="status">
				{#if error}
					<span class="error">{$_(error)}</span>
				{:else if draft}
					{$_('icon_upload')} &middot; {draft.width} &times; {draft.height} &middot; <b>{$formatSize(draft.size)}</b>
				{:else}
					<div class="progress">
						<Loading inline/>
						{#if edge}
							{$_('icon_compressing', { values: { edge, attempt, seconds } })}
						{:else}
							{$_('icon_processing')}
						{/if}
					</div>
				{/if}
			</div>
			<button type="button" on:click={cancel}>{$_('cancel')}</button>
			{#if error === 'icon_timeout'}
				<button type="button" class="apply" disabled={disabled} on:click={() => prepare(settings)}>{$_('workshop_retry')}</button>
			{:else}
				<button type="button" class="apply" disabled={!draft || disabled} on:click={apply}>{$_('icon_apply')}</button>
			{/if}
		</footer>
	</div>
</Modal>

<style>
	.editor { width: min(48rem, 88vw); max-height: 88vh; overflow: auto; font-size: .875rem; color: var(--text); }
	header, footer, label, .views { display: flex; align-items: center; gap: .5rem; }
	header, footer { padding: 1rem 1.25rem; background: var(--bg-panel); }
	header, label { justify-content: space-between; }
	h2 { margin: 0; font-size: 1.1rem; }
	.workspace { display: grid; grid-template-columns: 1.25fr 1fr; gap: 1.25rem; padding: 1.25rem; }
	.preview, .options { min-width: 0; }
	.views { margin-bottom: .75rem; flex-wrap: wrap; }
	.views button { flex: 1 1 auto; }
	img { width: 100%; aspect-ratio: 1; display: block; object-fit: contain; background: var(--bg-content); }
	.options { padding: 1rem; background: var(--bg-panel); border-radius: 6px; align-self: start; }
	strong { display: block; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
	label { margin-block: .8rem; flex-wrap: wrap; }
	label:has(input) { justify-content: flex-start; }
	input { accent-color: var(--neutral); }
	button, select { color: var(--text); background: var(--control); padding: .45rem .7rem; border: 1px solid var(--border); border-radius: 4px; cursor: pointer; font: inherit; max-width: 100%; }
	select { min-width: 7rem; }
	button:hover, select:hover { background: var(--control-hover); }
	button[aria-pressed=true] { border-color: var(--neutral); background: var(--fill); }
	.progress { display: flex; align-items: center; gap: .65rem; }
	button.apply { background: var(--neutral); color: white; }
	button:disabled { opacity: .5; cursor: default; }
	p, [role=status] { color: var(--text-muted); line-height: 1.4; }
	p { margin: .25rem 0 .75rem; }
	[role=status] { flex: 1; }
	b { color: var(--text); }
	.error { color: var(--text-error); }
	@media (max-width: 700px) {
		.workspace { grid-template-columns: 1fr; }
		footer { flex-wrap: wrap; }
		[role=status] { flex-basis: 100%; }
	}
</style>
