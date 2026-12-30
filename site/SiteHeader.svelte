<script>
	import { onMount } from 'svelte';
	import { _ } from 'svelte-i18n';
	import { CodeXml, Monitor, Moon, Sun } from '@lucide/svelte';
	import logo from '../public/img/logo.svg';
	import { repositoryUrl } from './downloads.js';
	import { applyTheme, nextTheme, saveTheme, savedTheme } from './theme.js';

	// Relative path to the home page, or empty on the home page itself.
	export let home = '';

	let theme = 'system';

	function changeTheme() {
		theme = nextTheme(theme);
		applyTheme(theme);
		saveTheme(theme);
	}

	onMount(() => {
		theme = savedTheme();
		applyTheme(theme);
	});
</script>

<a class="skip-link" href="#main">{$_('website.skip')}</a>

<header id="top" class="site-header">
	<a class="brand" href={home || '#top'} aria-label="nwmpublisher">
		<img src={logo} alt="" width="36" height="36"/>
		<span>nwmpublisher</span>
	</a>
	<nav aria-label={$_('website.navigation')}>
		<a href={`${home}#features`}>{$_('website.features')}</a>
		<a href={`${home}#downloads`}>{$_('website.downloads')}</a>
		<a href={`${home}guides/`}>{$_('website.guides')}</a>
		<a class="source-link" href={repositoryUrl}><CodeXml size={18}/> <span>{$_('website.source')}</span></a>
	</nav>
	<button type="button" class="theme-toggle" on:click={changeTheme} aria-label={$_(`website.theme_${theme}`)} title={$_(`website.theme_${theme}`)}>
		{#if theme === 'light'}<Sun size={18}/>{:else if theme === 'dark'}<Moon size={18}/>{:else}<Monitor size={18}/>{/if}
	</button>
</header>
