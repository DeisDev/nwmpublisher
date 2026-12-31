import { switchLanguage } from './i18n.js';
import { applyTheme } from './theme.js';
import App from './App.svelte';
import { applyCardSize, applyInterfaceScale, settings } from './settings.js';
import { openInBrowse } from './browse.js';
import './job-notifications.js';
import { mount } from 'svelte';
import { invoke } from '@tauri-apps/api/core';

function rgbToHsl(r, g, b) {
	r /= 255, g /= 255, b /= 255;

	var max = Math.max(r, g, b), min = Math.min(r, g, b);
	var h, s, l = (max + min) / 2;

	if (max == min) {
		h = s = 0; // achromatic
	} else {
		var d = max - min;
		s = l > 0.5 ? d / (2 - max - min) : d / (max + min);

		switch (max) {
			case r: h = (g - b) / d + (g < b ? 6 : 0); break;
			case g: h = (b - r) / d + 2; break;
			case b: h = (r - g) / d + 4; break;
		}

		h /= 6;
	}

	return [ h, s, l ];
}

window.updateCustomColor = function(name, colorInt) {
	const root = document.documentElement;
	const varName = `--${name}-custom`;

	let h, s, l;
	{
		colorInt >>>= 0;
		const b = colorInt & 0xFF,
			  g = (colorInt & 0xFF00) >>> 8,
			  r = (colorInt & 0xFF0000) >>> 16;

		[h, s, l] = rgbToHsl(r, g, b);
	}

	root.style.setProperty(varName, `${h * 360}, ${s * 100}%`);
	root.style.setProperty(varName + '-l', (l * 100) + '%');
}

if (import.meta.env.PROD) {
	document.addEventListener('contextmenu', e => {
		const target = /** @type {HTMLElement} */ (e.target);
		if (!target.closest('input, textarea') && !target.isContentEditable) e.preventDefault();
	});
}

function openExternalLink(e) {
	if (e.type === 'auxclick' && e.button !== 1) return;
	const link = e.target.closest?.('a[target="_blank"][href]');
	if (e.defaultPrevented || !link || !/^https?:/i.test(link.href)) return;
	e.preventDefault();
	const invert = e.type === 'auxclick' || e.ctrlKey || e.metaKey;
	if (!('external' in link.dataset) && openInBrowse(link.href, link, invert)) return;
	invoke('open_url', { url: link.href }).catch(error => console.error('Failed to open link:', link.href, error));
}
document.addEventListener('click', openExternalLink);
document.addEventListener('auxclick', openExternalLink);

let languageReady;

__NWMPUBLISHER__(() => {
	settings.set(AppSettings);
	languageReady = switchLanguage(AppSettings.language);
	applyTheme(AppSettings.theme);
	applyCardSize(AppSettings.addon_card_size);
	applyInterfaceScale(AppSettings.interface_scale);

	updateCustomColor('neutral', AppSettings.color_neutral);
	updateCustomColor('success', AppSettings.color_success);
	updateCustomColor('warning', AppSettings.color_warning);
	updateCustomColor('error', AppSettings.color_error);
}).then(() => languageReady).then(() => {
	mount(App, { target: document.body });
}).catch(error => {
	console.error('Failed to initialize nwmpublisher:', error);
	document.body.textContent = `Failed to load application settings: ${error}`;
});
