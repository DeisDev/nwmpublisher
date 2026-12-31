<script>
	import { _ } from 'svelte-i18n';
	import CirclePlus from '@lucide/svelte/icons/circle-plus';
	import Check from '@lucide/svelte/icons/check';
	import Eye from '@lucide/svelte/icons/eye';
	import { Steam } from '../steam';
	import { tippyFollow } from '../tippy';
	import Loading from './Loading.svelte';
	import PreviewImage from './PreviewImage.svelte';
	import Dead from './Dead.svelte';
	import QuickSubscribe from './QuickSubscribe.svelte';
	import { registerContext } from './ContextMenu.svelte';
	import { onMount } from 'svelte';
	import { formatDate, formatSize } from '../format.js';

	export let newAddon = false;
	export let workshopData = null;
	export let installedData = null;
	/** @type {((event: MouseEvent, workshop: Promise<import('../types').WorkshopItem> | null, installed: Promise<import('../types').GmaFile> | null) => unknown) | null} */
	export let onClick = null;
	export let previewing = false;
	export let fallbackName = null;
	export let selectable = false;
	export let selecting = false;
	export let selected = false;
	/** @type {(() => import('../types').MenuItem[]) | null} */
	export let contextItems = null;
	export let badge = null;
	export let details = false;
	export let quickSubscribe = false;

	let workshop = workshopData;
	let installed = installedData;

	if (!newAddon) {
		if (!installed && workshop) {
			if (workshop.localFile) {
				installed = Steam.getAddon(workshop.localFile);
			} else {
				installed = Promise.reject().catch(() => {});
			}
		} else if (installed && !workshop) {
			workshop = new Promise((resolve, reject) => {
				installed.then(installed => {
					if (installed.id) {
						Steam.getWorkshopAddon(installed.id).then(item => {
							item.dead ? reject() : resolve(item);
							return item;
						});
					} else {
						reject();
					}
					return installed;
				}, reject);
			});
		}

		if (!workshop && !installed) {
			throw new Error("workshop && installed == null");
		}
	}

	let addonElement;
	if (!newAddon && !previewing) {
		onMount(() => {
			registerContext(addonElement, () => [workshop, installed, !!installedData, contextItems?.()]);
		});
	}

	let addonPreviewLoading = true;
	let addonPreviewFailed = false;
</script>

<div class="addon" class:previewing={previewing} class:selecting class:selected role="presentation" on:click={e => onClick?.(e, workshop, installed)} bind:this={addonElement} data-preview-host>
	<div id="card">
		<div id="stats">
			{#if newAddon}
				<span id="subscriptions">
					<img src="/img/download.png" alt=""/>
					0
					&nbsp;
				</span>
				<img use:tippyFollow={'0.00%'} id="score" src="/img/0-star.png" alt=""/>
			{:else}
				{#await workshop}
					<span id="subscriptions" class="unknown"><img src="/img/download.png" alt=""/></span>
					<img id="score" class="unknown" src="/img/0-star.png" alt=""/>
				{:then workshop}
					{#if workshop.subscriptions == null && workshop.views != null}
						<span id="subscriptions" use:tippyFollow={$_('workshop_stat_views')}>
							<Eye size="1rem"/>
							{workshop.views}
							&nbsp;
						</span>
					{:else}
						<span id="subscriptions" class:unknown={workshop.subscriptions == null}>
							<img src="/img/download.png" alt=""/>
							{workshop.subscriptions ?? ''}
							&nbsp;
						</span>
					{/if}
					{#if workshop.dead}
						<img id="score" class="unknown" src="/img/0-star.png" alt=""/>
					{:else}
						<img use:tippyFollow={(Math.round((((workshop.score ?? 0) * 100) + Number.EPSILON) * 100) / 100) + '%'} id="score" src="/img/{Math.round(((workshop.score ?? 0) * 10) / 2)}-star.png" alt=""/>
					{/if}
				{:catch}
					<span id="subscriptions" class="unknown"><img src="/img/download.png" alt=""/></span>
					<img id="score" class="unknown" src="/img/0-star.png" alt=""/>
				{/await}
			{/if}
			{#if selectable}
				<span class="select-toggle" data-select-toggle aria-hidden="true"><Check size=".9rem" strokeWidth={3}/></span>
			{/if}
		</div>

		{#if newAddon}
			<div id="preview" class="new">
				<CirclePlus class="icon" size="4rem"/>
			</div>
			<div id="title">{$_('publish_new')}</div>
		{:else}
			{#await workshop}
				<div id="preview" class="dead"><Loading size="2rem"/></div>
			{:then workshop}
				{#if workshop.previewUrl && !addonPreviewFailed}
					<div id="preview" class:loading={addonPreviewLoading}>
						{#if addonPreviewLoading}<Loading size="2rem"/>{/if}
						<PreviewImage src={workshop.previewUrl} alt="Preview" fit="contain" onLoad={() => addonPreviewLoading = false} onError={() => addonPreviewFailed = true}/>
						{#if badge}<span class="badge">{badge}</span>{/if}
						{#if quickSubscribe && !selecting}<QuickSubscribe {workshop} overlay/>{/if}
					</div>
				{:else}
					<div id="preview" class="dead">
						<Dead size="4rem"/>
						{#if quickSubscribe && !selecting}<QuickSubscribe {workshop} overlay/>{/if}
					</div>
				{/if}
			{:catch}
				<div id="preview" class="dead"><Dead size="4rem"/></div>
			{/await}

			{#await workshop}
				{#await installed}
					<div id="title" class="select">{fallbackName ?? '¯\\_(ツ)_/¯'}</div>
				{:then installed}
					<div id="title" class="select">{installed.title || installed.extractedName}</div>
				{:catch}
					<div id="title" class="select">{fallbackName ?? '¯\\_(ツ)_/¯'}</div>
				{/await}
			{:then workshop}
				<div id="title" class="select">{workshop.title}</div>
				{#if details}<div class="details">{#if workshop.fileSize != null}<span>{$formatSize(workshop.fileSize)}</span>{/if}{#if workshop.timeUpdated}<span>{formatDate(workshop.timeUpdated)}</span>{/if}</div>{/if}
			{:catch}
				{#await installed}
					<div id="title" class="select">{fallbackName ?? '¯\\_(ツ)_/¯'}</div>
				{:then installed}
					<div id="title" class="select">{installed.title || installed.extractedName}</div>
				{:catch}
					<div id="title" class="select">{fallbackName ?? '¯\\_(ツ)_/¯'}</div>
				{/await}
			{/await}
		{/if}
		{#if previewing}<div class="summary"><slot/></div>{/if}
	</div>
</div>

<style>
	.addon {
		display: flex;
		flex-direction: column;
		height: 100%;
	}
	.addon:not(.previewing) #card {
		padding: .8rem;
		transition: background-color .1s, box-shadow .1s;
	}
	.addon:not(.previewing) {
		cursor: pointer;
	}
	.addon:not(.previewing):hover #card {
		background-color: var(--bg-card);
		box-shadow: 0px 0px 4px rgb(0 0 0 / 40%);
	}
	.addon #title {
		margin-top: .8rem;
		flex: 1;
		text-align: center;
	}
	.addon .details {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		gap: .1rem .5rem;
		margin-top: .5rem;
		color: var(--text-muted);
		font-size: .75rem;
		white-space: nowrap;
	}
	.addon .badge {
		position: absolute;
		top: .4rem;
		inset-inline-end: .4rem;
		padding: .15rem .5rem;
		border-radius: 3px;
		background: var(--neutral-dark);
		color: #fff;
		font-size: .75rem;
		box-shadow: 0 0 3px rgb(0 0 0 / 60%);
	}
	.addon #stats {
		position: relative;
		display: flex;
		flex-direction: row;
		text-align: center;
		align-items: center;
	}
	.select-toggle {
		position: absolute;
		top: calc(100% + 1.2rem);
		left: .4rem;
		z-index: 1;
		display: flex;
		align-items: center;
		justify-content: center;
		width: 1.5rem;
		height: 1.5rem;
		border: 2px solid #fff;
		border-radius: 4px;
		background-color: rgb(0 0 0 / 45%);
		box-shadow: 0 0 3px rgb(0 0 0 / 60%);
		color: transparent;
		opacity: 0;
		transition: opacity .1s, background-color .1s;
	}
	.addon:hover .select-toggle, .addon.selecting .select-toggle, :global(:focus-visible) > .addon .select-toggle {
		opacity: 1;
	}
	.addon.selected:not(.previewing) #card, .addon.selected:not(.previewing):hover #card {
		background-color: hsl(var(--neutral-custom), var(--neutral-custom-l), .18);
		box-shadow: inset 0 0 0 2px var(--neutral);
	}
	.addon.selected .select-toggle {
		border-color: var(--neutral);
		background-color: var(--neutral);
		color: #fff;
	}
	.addon.selecting :global(.select) {
		user-select: none;
	}
	.addon #stats * {
		vertical-align: middle;
	}
	.addon #subscriptions {
		flex: 1;
		display: flex;
		align-items: center;
		gap: .2rem;
		white-space: nowrap;
	}
	.addon #score {
		display: block;
		min-width: 0;
	}
	.addon #stats .unknown {
		visibility: hidden;
	}
	.addon #subscriptions img, .addon #subscriptions :global(svg) {
		display: block;
		flex-shrink: 0;
	}
	.addon #subscriptions :global(svg) {
		color: var(--text-muted);
	}
	.addon #preview {
		position: relative;
		width: 100%;
		flex: 0;
		margin-top: .8rem;
		box-shadow: 0 0 2px 1px rgba(0, 0, 0, .5);
		background-color: var(--bg-sunken-2);
		aspect-ratio: 1;
		overflow: hidden;
	}
	.addon #preview.loading > :global(.preview-image) {
		position: absolute;
		opacity: 0;
	}
	.addon #preview.dead > :global(svg), .addon #preview.loading > :global(svg), .addon #preview.new > :global(svg) {
		position: absolute;
		margin: auto;
		left: 0;
		top: 0;
		right: 0;
		bottom: 0;
	}
	.addon #preview.dead > :global(svg), .addon #preview.loading > :global(svg) {
		color: var(--preview-icon);
	}
	.addon #preview.new > :global(svg) {
		color: var(--preview-icon-new);
		transition: color .1s;
	}
	.addon:hover #preview.new > :global(svg) {
		color: var(--text);
	}
	.addon.previewing #card {
		display: grid;
		grid-template-columns: 8rem minmax(0, 1fr);
		grid-template-rows: auto auto 1fr;
		gap: .6rem 1.5rem;
		align-items: start;
	}
	.addon.previewing #preview {
		grid-column: 1;
		grid-row: 1 / 4;
		margin: 0;
		border-radius: 4px;
	}
	.addon.previewing #title {
		grid-column: 2;
		grid-row: 1;
		margin: 0;
		font-size: 1.65rem;
		font-weight: 600;
		line-height: 1.25;
		text-align: start;
		overflow-wrap: anywhere;
	}
	.addon.previewing .summary { grid-column: 2; grid-row: 2; min-width: 0; }
	.addon.previewing #stats { grid-column: 2; grid-row: 3; gap: 1rem; font-size: .85rem; }
	.addon.previewing #subscriptions { flex: none; }
	@media (max-width: 600px) {
		.addon.previewing #card { grid-template-columns: 5rem minmax(0, 1fr); gap: .6rem 1rem; }
		.addon.previewing #title { font-size: 1.25rem; }
		.addon.previewing #preview { grid-row: 1 / 3; }
		.addon.previewing #stats { grid-column: 1 / -1; }
	}
	.addon :global(.highlight) {
		background-color: rgba(255, 255, 0, .5);
		border-radius: 4px;
		box-shadow: 0 0 2px rgba(255, 255, 0, .5);
		color: black;
		padding: 2px;
		padding-left: 4px;
		padding-right: 4px;
		margin: -4px;
	}
</style>
