<script context="module">

	/** @type {{ name: import('../types').StartPage, component: import('svelte').Component, persist?: boolean, background?: boolean, created?: boolean, jobs?: import('svelte/store').Readable<number>, count?: import('svelte/store').Readable<number | null> }[]} */
	const pagesManifest = [
		{
			name: 'my_workshop',
			component: MyWorkshop,
			persist: true,
			created: true,
			count: myWorkshopCount,
		},
		{
			name: 'browse_workshop',
			component: Browse,
			persist: true,
		},
		{
			name: 'collections',
			component: Collections,
			persist: true,
			count: derived(collections, state => (state.loaded ? state.items.length : null)),
		},
		{
			name: 'installed_addons',
			component: InstalledAddons,
			persist: true,
			count: installedAddonsCount,
		},
		{
			name: 'downloader',
			component: Downloader,
			background: true,
			jobs: downloaderJobs
		},
		{
			name: 'size_analyzer',
			component: AddonSizeAnalyzer,
			persist: true,
		},
		{
			name: 'addon_cleaner',
			component: AddonCleaner,
			persist: true,
		},
		/*
		{
			name: 'subscriptions',
			component: Subscriptions,
		},
		*/
		/*
		{
			name: 'content_generator',
			component: ContentGenerator,
		},
		*/
	];

	export const pages = writable(pagesManifest);

	export const activeItem = writable(0);

	const browse = pagesManifest.findIndex(page => page.component === Browse);

	browseRequest.subscribe(request => {
		if (!request) return;
		const from = get(activeItem);
		if (from !== browse) browseOrigin.set({ name: pagesManifest[from].name, back: () => activeItem.set(from) });
		pages.update(pages => {
			pages[browse].created = true;
			return pages;
		});
		activeItem.set(browse);
	});

	activeItem.subscribe(item => {
		if (item !== browse) browseOrigin.set(null);
	});

	ensureCollections();

	/** Opens the page chosen in Settings and keeps track of the last page used. */
	export function openStartPage() {
		const name = AppSettings.start_page === 'last' ? AppSettings.last_page : AppSettings.start_page;
		const start = pagesManifest.findIndex(page => page.name === name);
		if (start > 0) {
			pages.update(pages => {
				pages[start].created = true;
				return pages;
			});
			activeItem.set(start);
		}
		return activeItem.subscribe(item => {
			const page = pagesManifest[item].name;
			if (AppSettings.start_page !== 'last' || AppSettings.last_page === page) return;
			AppSettings.last_page = page;
			saveSettings({ last_page: page }).catch(() => {});
		});
	}

</script>

<script>
	import { derived, get, writable } from 'svelte/store';
	import { _ } from 'svelte-i18n';
	import Sidebar from './Sidebar.svelte';

	import AddonSizeAnalyzer from '../pages/AddonSizeAnalyzer.svelte';
	import AddonCleaner from '../pages/AddonCleaner.svelte';
	import Downloader, { downloaderJobs } from '../pages/Downloader.svelte';
	import InstalledAddons from '../pages/InstalledAddons.svelte';
	import MyWorkshop from '../pages/MyWorkshop.svelte';
	import Browse from '../pages/Browse.svelte';
	import Collections from '../pages/Collections.svelte';
	//import ContentGenerator from '../pages/ContentGenerator.svelte';
	import SidebarItem from './SidebarItem.svelte';
	import Logo from './Logo.svelte';
	import GitHubStar from './GitHubStar.svelte';
	import ReportProblem from './ReportProblem.svelte';
	import News from './News.svelte';
	import { browseOrigin, browseRequest } from '../browse.js';
	import { collections, ensureCollections } from '../collections.js';
	import { saveSettings, settings } from '../settings.js';
	import { installedAddonsCount, myWorkshopCount } from '../steam';

	function selectPage(page) {
		$pages[page].created = true;
	}
</script>

<Sidebar id="nav-sidebar">
	{#each $pages as choice, i}
		<SidebarItem {activeItem} id={i} click={selectPage} jobs={choice.jobs} count={choice.count}>{$_(choice.name)}</SidebarItem>
	{/each}

	<svelte:fragment slot="footer">
		{#if $settings.show_news}<News/>{/if}
		<div id="credits">
			<div class="identity">
				<Logo/>
				<div>
					<strong>{AppData.name}</strong> <span>v{AppData.version}</span>
					<div>{$_('nav_credit', { values: { author: 'DeisDev "CatSniffer"' } })}</div>
				</div>
			</div>
			<ReportProblem/>
			<GitHubStar/>
		</div>
	</svelte:fragment>
</Sidebar>

<style>
	:global(#nav-sidebar) {
		position: fixed;
		width: 26.04%;
		padding-right: 0;
		height: calc(100% - 70px);
		max-width: 250px;
		top: 70px;
		left: 0;
		z-index: 3;
	}

	#credits {
		display: grid;
		gap: .15rem;
		padding-block-start: .65rem;
		border-block-start: 1px solid var(--border);
		font-size: .8rem;
		line-height: 1.35;
	}

	.identity {
		display: grid;
		grid-template-columns: 1.75rem minmax(0, 1fr);
		align-items: center;
		gap: .5rem;
		padding-block: .2rem .5rem;
		padding-inline-start: .7rem;
		color: var(--text-muted);
		font-size: .75rem;
		overflow-wrap: anywhere;
	}

	.identity strong {
		color: var(--text);
		font-size: .8rem;
	}

	.identity :global(#logo) {
		width: 100%;
		height: auto;
	}

	#credits :global(.sidebar-footer-action) {
		display: grid;
		grid-template-columns: 1rem minmax(0, 1fr);
		align-items: center;
		gap: .55rem;
		width: 100%;
		box-sizing: border-box;
		padding: .4rem .7rem;
		border: 0;
		border-radius: 4px;
		background: transparent;
		color: var(--text-soft);
		font: inherit;
		text-align: start;
		text-decoration: none;
		cursor: pointer;
		transition: background-color .12s, color .12s;
	}

	#credits :global(.sidebar-footer-action:hover),
	#credits :global(.sidebar-footer-action[aria-expanded='true']) {
		background: var(--fill);
		color: var(--text);
	}

	#credits :global(.sidebar-footer-action:focus-visible) {
		outline: 2px solid #127cff;
		outline-offset: 2px;
	}

	@media (prefers-reduced-motion: reduce) {
		#credits :global(.sidebar-footer-action) {
			transition: none;
		}
	}
</style>
