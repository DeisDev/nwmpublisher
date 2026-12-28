import { invoke } from '@tauri-apps/api/core';

export const NEWS_PAGE = 'https://gmod.facepunch.com/news/';

function webUrl(value) {
	return /^https:\/\//i.test(value ?? '') ? value : null;
}

/** Reads the feed's items; each description is a small piece of HTML with an optional image and a summary. */
export function parseNews(xml) {
	const parser = new DOMParser();
	const feed = parser.parseFromString(xml.replace(/^\uFEFF/, ''), 'text/xml');
	if (feed.querySelector('parsererror') || !feed.querySelector('channel')) throw new Error('Invalid news feed');
	return [...feed.querySelectorAll('item')].flatMap(item => {
		const text = tag => item.querySelector(tag)?.textContent.trim() ?? '';
		const url = webUrl(text('link'));
		const title = text('title');
		if (!url || !title) return [];
		const description = parser.parseFromString(text('description'), 'text/html');
		const published = Date.parse(text('pubDate').replace(/ Z$/, ' GMT'));
		return [{
			url,
			title,
			image: webUrl(description.querySelector('img')?.getAttribute('src')),
			summary: description.body.textContent.trim(),
			published: Number.isNaN(published) ? null : published / 1000,
		}];
	});
}

export async function fetchNews() {
	return parseNews(await invoke('gmod_news'));
}
