import { hydrate, mount } from 'svelte';
import { addMessages, init } from 'svelte-i18n';
import { website } from './i18n/en.json';
import Site from './Site.svelte';
import './styles.css';

addMessages('en', { website });
init({ fallbackLocale: 'en', initialLocale: 'en' });
if (!import.meta.env.SSR) {
	const target = document.getElementById('app');
	if (target.hasChildNodes()) hydrate(Site, { target });
	else mount(Site, { target });
}

export default Site;
