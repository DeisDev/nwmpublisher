<script>
	import { _ } from 'svelte-i18n';
	import { CodeXml } from '@lucide/svelte';
	import logo from '../public/img/logo.svg';
	import { repositoryUrl } from './downloads.js';
</script>

<footer class="site-footer">
	<div class="footer-brand"><img src={logo} alt="" width="25" height="25"/><span>nwmpublisher</span></div>
	<p><a href="https://github.com/DeisDev">{$_('website.maintained')}</a><br/><a href="https://github.com/WilliamVenner/gmpublisher">{$_('website.credits')}</a></p>
	<a class="text-link" href={repositoryUrl}><CodeXml size={17}/>{$_('website.source')}</a>
</footer>
