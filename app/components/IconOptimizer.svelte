<script>
	import { onDestroy } from 'svelte';
	import { _ } from 'svelte-i18n';
	import { defaults, optimizeIcon, ICON_LIMIT } from '../icon-optimizer.js';
	import { formatSize } from '../format.js';

	export let result = null;
	export let busy = false;
	export let disabled = false;
	export let upscale = false;
	export let original = null;
	let input;
	let controller;
	let error = '';
	let edge;
	let expanded = false;
	$: if (!expanded && original) stopComparing();
	let settings = result?.options ?? defaults;
	const targets = [1024, 768, 512, 256];
	const sizes = [0, 2048, 1024, 768, 512, 384, 256, 128];
	$: availableSizes = result ? sizes.filter(n => n <= Math.max(result.sourceWidth, result.sourceHeight)) : [];

	export function browse() {
		if (!disabled) input.click();
	}

	function stopComparing() {
		if (original) URL.revokeObjectURL(original);
		original = null;
	}

	export function cancel() {
		controller?.abort();
		stopComparing();
		settings = result?.options ?? defaults;
		error = '';
		busy = false;
	}
	onDestroy(cancel);

	function automatic(file) {
		return { ...defaults, square: upscale && file.size <= ICON_LIMIT };
	}

	async function prepare(file, options) {
		if (!file || disabled) return;
		cancel();
		controller = new AbortController();
		const { signal } = controller;
		busy = true;
		edge = null;
		settings = options;
		try {
			const next = await optimizeIcon(file, options, signal, value => { if (!signal.aborted) edge = value; });
			if (!signal.aborted) result = next;
		} catch (e) {
			if (signal.aborted) return;
			settings = result?.options ?? defaults;
			error = ['icon_source_large', 'icon_timeout', 'icon_no_fit'].includes(e.message) ? e.message : 'icon_failed';
		} finally {
			if (!signal.aborted) busy = false;
		}
	}

	function change(key, value) {
		prepare(result.file, { ...settings, [key]: value });
	}
</script>

<input hidden type="file" accept=".jpg,.jpeg,.png,.gif" bind:this={input} on:change={() => {
	const file = input.files[0];
	if (file) prepare(file, automatic(file));
	input.value = '';
}}/>
<div class="optimization">
	<div role="status">
		{#if busy}
			<div class="row">
				<span>{$_('icon_processing')}{edge ? ' · ' + edge + ' px' : ''}</span>
				<button type="button" on:click={cancel}>{$_('cancel')}</button>
			</div>
		{:else if error}
			<p class="error">{$_(error)} {result ? $_('icon_kept') : ''}</p>
		{:else if result}
			<div class="row">
				{#if original}
					<strong>{$_('icon_original')}</strong>
					<span>{result.sourceWidth} × {result.sourceHeight}</span>
					<span>{$formatSize(result.file.size)}</span>
				{:else}
					<span class="sizes">
						{#if result.changed}<span>{$formatSize(result.file.size)}</span><span aria-hidden="true">→</span>{/if}
						<strong>{$formatSize(result.size)}</strong>
					</span>
					<span>{result.width} × {result.height}</span>
				{/if}
			</div>
		{/if}
	</div>
	<details bind:open={expanded}>
		<summary>{$_('icon_options')}</summary>
		{#if result}
			<fieldset disabled={disabled || busy}>
				<label>{$_('icon_target')}
					<select value={settings.target} on:change={e => change('target', +e.currentTarget.value)}>
						{#each targets as n}<option value={n}>{$formatSize(n * 1024)}</option>{/each}
					</select>
				</label>
				{#if result.canSquare}
					<label><input type="checkbox" checked={settings.square} on:change={e => change('square', e.currentTarget.checked)}/>{$_('upscale_addon_icon')}</label>
				{/if}
				{#if availableSizes.length > 1 && (!result.canSquare || !settings.square)}
					<label>{$_('icon_edge')}
						<select value={settings.maxEdge} on:change={e => change('maxEdge', +e.currentTarget.value)}>
							{#each availableSizes as n}<option value={n}>{n ? n + ' px' : $_('icon_auto')}</option>{/each}
						</select>
					</label>
				{/if}
				{#if result.gif}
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
				{:else if result.jpeg}
					<label>{$_('icon_quality')}
						<select value={settings.quality} on:change={e => change('quality', +e.currentTarget.value)}>
							{#each [100, 95, 92, 85, 75, 60] as n}<option value={n}>{n}%</option>{/each}
						</select>
					</label>
				{/if}
				<div class="row">
					{#if result.changed}
						<button type="button" aria-pressed={!!original} on:click={() => {
							if (original) stopComparing();
							else original = URL.createObjectURL(result.file);
						}}>{$_(original ? 'icon_show_result' : 'icon_show_source')}</button>
					{/if}
					<button type="button" on:click={() => prepare(result.file, automatic(result.file))}>{$_('icon_reset')}</button>
				</div>
			</fieldset>
		{/if}
		{#if !result}<p>{$_('icon_optimize_help')}</p>{/if}
	</details>
</div>

<style>
	.optimization { font-size: .8rem; color: var(--text-muted); min-width: 0; }
	summary { cursor: pointer; padding: .4rem 0; color: var(--text); }
	fieldset { margin: 0 0 .5rem; padding: .55rem; border: 1px solid var(--border); border-radius: 5px; min-width: 0; background: var(--bg-raised); }
	label, .row { display: flex; align-items: center; justify-content: space-between; gap: .4rem; flex-wrap: wrap; }
	select { min-width: 6.5rem; }
	label { margin-bottom: .45rem; }
	label:has(input) { justify-content: flex-start; }
	button, select { color: var(--text); background: var(--control); padding: .32rem .45rem; border: 1px solid var(--border); border-radius: 4px; cursor: pointer; font: inherit; max-width: 100%; }
	button:hover, select:hover, button[aria-pressed=true] { background: var(--control-hover); }
	.sizes { display: inline-flex; align-items: center; gap: .3rem; }
	strong { color: var(--text); }
	.error { color: var(--text-error); }
	p { line-height: 1.4; margin: .35rem 0; }
</style>
