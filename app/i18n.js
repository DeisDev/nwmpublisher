import { _, addMessages, init, getLocaleFromNavigator, locale } from 'svelte-i18n';
import { get } from 'svelte/store';
import en from '../i18n/en.json';

window.APP_LANGUAGES = __NWMPUBLISHER_APP_LANGUAGES__;

// English is the fallback, so it is always there. The others are loaded when used, which keeps startup quick.
const loaders = /** @type {Record<string, () => Promise<typeof en>>} */ (import.meta.glob(['../i18n/*.json', '!../i18n/en.json'], { import: 'default' }));
addMessages('en', en);
init({ fallbackLocale: 'en', initialLocale: 'en' });

const RE_SPLIT_ERROR = /^(.*?)(?::([\s\S]*))?$/;
export function translateError(error, data) {
	const match = String(error).match(RE_SPLIT_ERROR);
	const key = match?.[1] ?? String(error);
	const details = data == null ? match?.[2] : (typeof data === 'string' ? data : JSON.stringify(data, null, 2));
	const message = get(_)(key, { values: { data: details ?? '' } });
	return details && !message.includes(details) ? message + '\n' + details : message;
}

// A locale such as pt-BR also uses the messages of pt.
async function loadMessages(newLocale) {
	const parts = newLocale.split('-');
	await Promise.all(parts.map(async (_, index) => {
		const name = parts.slice(0, index + 1).join('-');
		const path = `../i18n/${name}.json`;
		if (!(path in loaders)) return;
		addMessages(name, await loaders[path]());
	}));
}

let latestSwitch = 0;
export async function switchLanguage(switchLocale) {
	const current = ++latestSwitch;
	const newLocale = switchLocale in window.APP_LANGUAGES ? switchLocale : (getLocaleFromNavigator() ?? 'en');
	try {
		await loadMessages(newLocale);
	} catch (error) {
		console.error('Failed to load language:', newLocale, error);
	}
	if (current !== latestSwitch) return;
	locale.set(newLocale);
	console.report('info', `Switched to locale: ${newLocale}`);
}
