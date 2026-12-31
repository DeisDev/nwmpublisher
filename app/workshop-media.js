import { bbcodeWidget } from './bbcode.js';

let nextKey = 0;

/** A new image or video, as it is sent to Steam, with details for display. */
export function newItem(media) {
	return { key: 'new:' + nextKey++, index: null, kind: media.kind, removed: false, media };
}

/** `index` is the item's position on Steam, which is how Steam finds it when it is changed. */
export function existingItems(current) {
	const seen = {};
	return current.map(({ kind, value }, index) => {
		const id = kind + ':' + value;
		seen[id] = (seen[id] ?? 0) + 1;
		return { key: id + ':' + seen[id], index, kind, value, removed: false, media: null };
	});
}

const isPending = item => item.index === null || item.removed || item.media !== null;

/** Puts unsaved changes on top of a newer list from Steam. */
export function rebaseItems(items, current) {
	const fresh = existingItems(current);
	for (const item of items) {
		if (item.index === null || !isPending(item)) continue;
		const target = fresh.find(({ key }) => key === item.key);
		if (target) Object.assign(target, { removed: item.removed, media: item.media });
	}
	const added = items.filter(item => item.index === null && !(item.kind === 'youtube' && hasVideo(fresh, item.media.value)));
	return [...fresh, ...added];
}

export const pendingCount = items => items.filter(isPending).length;

export const hasVideo = (items, id) => items.some(item => item.kind === 'youtube' && !item.removed && (item.media ?? item).value === id);

/** The request for the backend, or null when nothing changed. */
export function mediaChanges(items, original) {
	if (!pendingCount(items)) return null;
	const send = ({ kind, value }) => ({ kind, value });
	return {
		original,
		replaced: items.filter(item => item.index !== null && item.media && !item.removed).map(item => ({ index: item.index, media: send(item.media) })),
		removed: items.filter(item => item.index !== null && item.removed).map(item => item.index),
		added: items.filter(item => item.index === null).map(item => send(item.media)),
	};
}

/** The ID in a YouTube link, or a bare ID. Null for anything else. */
export function youtubeId(text) {
	const value = text.trim();
	if (/^[\w-]{11}$/.test(value)) return value;
	const link = /^https?:\/\//i.test(value) ? value : 'https://' + value;
	const widget = bbcodeWidget(link);
	if (widget?.type === 'youtube') return new URL(widget.src).pathname.split('/').pop();
	return /^https?:\/\/(?:www\.|m\.)?youtube\.com\/(?:shorts|live|embed)\/([\w-]{11})(?:[/?#]|$)/i.exec(link)?.[1] ?? null;
}
