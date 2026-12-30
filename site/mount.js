import { hydrate, mount } from 'svelte';
import { addMessages, init } from 'svelte-i18n';
import { website } from './i18n/en.json';
import './styles.css';

addMessages('en', { website });
init({ fallbackLocale: 'en', initialLocale: 'en' });

export function mountPage(Page, props = {}) {
	if (import.meta.env.SSR) return;
	const target = document.getElementById('app');
	if (target.hasChildNodes()) hydrate(Page, { target, props });
	else mount(Page, { target, props });
}
