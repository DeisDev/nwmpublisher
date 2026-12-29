import { writable } from 'svelte/store';

export const collectionUpdateBlocked = writable(false);
export const cleanerBusy = writable(false);

const REPOSITORY = 'https://api.github.com/repos/DeisDev/nwmpublisher';
const RELEASES = REPOSITORY + '/releases';
const RELEASE_PAGES = 'https://github.com/DeisDev/nwmpublisher/releases/tag/';
const RETRY_DELAY_MS = 30000;
const STABLE_VERSION = /^v?(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/;
const NIGHTLY_VERSION = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
const NIGHTLY_TITLE = /^nwmpublisher-nightly (\S+)$/;

function versionParts(version, pattern) {
	if (typeof version !== 'string') return null;
	const match = version.match(pattern);
	if (!match) return null;
	const parts = match.slice(1).map(Number);
	return parts.every(Number.isSafeInteger) ? parts : null;
}

export function isNewerVersion(current, candidate, pattern = STABLE_VERSION) {
	const currentParts = versionParts(current, pattern);
	const candidateParts = versionParts(candidate, pattern);
	if (!currentParts || !candidateParts) return false;

	for (let i = 0; i < currentParts.length; i++) {
		if (currentParts[i] !== candidateParts[i]) {
			return candidateParts[i] > currentParts[i];
		}
	}
	return false;
}

class UpdateCheckError extends Error {
	constructor(status) {
		super(`GitHub returned HTTP ${status}`);
		this.status = status;
	}
}

function changelog(body) {
	if (typeof body !== 'string') return [];
	const notes = body.match(/^## Changelog\r?\n([\s\S]*?)^## Installation\s*$/m)?.[1].trim();
	return sections(notes);
}

function sections(notes) {
	if (!notes) return [];
	return notes.split(/(?=^### )/m).map(section => {
		const lines = section.trim().split(/\r?\n/);
		const title = lines[0].startsWith('### ') ? lines.shift().slice(4) : '';
		const items = lines.join('\n').split(/^- /m).map(item => item.trim()).filter(Boolean);
		return { title, items };
	});
}

function entries(markdown) {
	return markdown.split(/^## /m).slice(1).map(text => {
		const [heading, ...lines] = text.split(/\r?\n/);
		return { version: heading.match(/^\[([^\]]+)\]/)?.[1], notes: sections(lines.join('\n').trim()) };
	});
}

export async function updateHistory(current, update, nightly) {
	const from = versionParts(current, nightly ? NIGHTLY_VERSION : STABLE_VERSION).slice(0, 3);
	const to = versionParts(update.version, nightly ? NIGHTLY_VERSION : STABLE_VERSION).slice(0, 3);
	const installedVersion = from.join('.');
	const targetVersion = to.join('.');
	const latest = { version: update.version, notes: update.notes };
	const releases = [latest];
	const nextPatch = from[0] === to[0] && from[1] === to[1] && from[2] + 1 === to[2];
	if (installedVersion !== targetVersion && (nightly || !nextPatch || !update.notes.length)) {
		const ref = nightly ? 'nightly' : encodeURIComponent(update.version);
		const response = await fetch(REPOSITORY + '/contents/CHANGELOG.md?ref=' + ref, {
			headers: { Accept: 'application/vnd.github.raw+json' },
			signal: AbortSignal.timeout(10000)
		});
		if (!response.ok) throw new UpdateCheckError(response.status);
		const changes = entries(await response.text()).filter(({ version }) =>
			isNewerVersion(installedVersion, version) && !isNewerVersion(targetVersion, version)
		);
		if (changes[0]?.version !== targetVersion) throw new Error('Missing changelog section');
		if (!nightly) {
			const tagged = changes.shift();
			if (!latest.notes.length) latest.notes = tagged.notes;
		}
		releases.push(...changes);
	}
	if (nightly) {
		const installed = entries((await import('../CHANGELOG.md?raw')).default);
		const previous = installed.find(entry => entry.version === 'Unreleased');
		const known = new Set(previous?.notes.flatMap(section => section.items));
		const first = releases.at(-1);
		const notes = first.notes.map(({ title, items }) => ({
			title, items: items.filter(item => !known.has(item))
		})).filter(section => section.items.length);
		if (notes.length || releases.length > 1) first.notes = notes;
		else latest.unchanged = true;
	}
	return releases.filter(release => release.notes.length);
}

// Most important first.
const NOTICE_LEVELS = ['critical', 'warning', 'info', 'success'];
// A notice with any other field is skipped, so a filter added later can't show it to the wrong people here.
const NOTICE_FIELDS = new Set(['version', 'level', 'text', 'platform', 'from', 'channel', 'expires', 'manual']);

function matchesVersion(version, rule) {
	const [, operator, limit] = rule.match(/^(<=|<)?(\d+\.\d+\.\d+)$/) ?? [];
	if (!limit) return false;
	if (operator === '<') return isNewerVersion(version, limit);
	if (operator === '<=') return !isNewerVersion(limit, version);
	return version === limit;
}

/** Splits a notice into plain, bold and link parts. The text is a string or an object of texts by language. */
export function noticeParts(text, language) {
	const message = typeof text === 'string' ? text : text[language] ?? text.en;
	return message.split(/(\*\*.+?\*\*|\[[^\]]+\]\(https:\/\/[^)\s]+\))/).filter(Boolean).map(part => {
		const link = part.match(/^\[([^\]]+)\]\((https:\/\/[^)\s]+)\)$/);
		if (link) return { text: link[1], url: link[2] };
		const bold = part.match(/^\*\*(.+)\*\*$/);
		return bold ? { text: bold[1], bold: true } : { text: part };
	});
}

/** Notices from `notices.json` for the versions this update passes through, on this package type. */
export async function updateNotices(current, update, nightly, packageType) {
	const pattern = nightly ? NIGHTLY_VERSION : STABLE_VERSION;
	const installed = versionParts(current, pattern).slice(0, 3).join('.');
	const target = versionParts(update.version, pattern).slice(0, 3).join('.');
	// Read from master so notices can change after a release.
	const response = await fetch(REPOSITORY + '/contents/notices.json?ref=master', {
		headers: { Accept: 'application/vnd.github.raw+json' },
		signal: AbortSignal.timeout(10000)
	});
	if (!response.ok) throw new UpdateCheckError(response.status);
	return (await response.json())
		.filter(notice => Object.keys(notice).every(field => NOTICE_FIELDS.has(field)))
		.filter(({ version, level, text, platform, from, channel, expires }) => NOTICE_LEVELS.includes(level)
			&& typeof (text?.en ?? text) === 'string'
			&& isNewerVersion(installed, version) && !isNewerVersion(target, version)
			&& (!platform || [platform].flat().some(name => packageType === name || packageType.startsWith(name + '-')))
			&& (!from || matchesVersion(installed, from))
			&& (!channel || channel === (nightly ? 'nightly' : 'stable'))
			&& (!expires || Date.now() < Date.parse(expires)))
		.sort((a, b) => NOTICE_LEVELS.indexOf(a.level) - NOTICE_LEVELS.indexOf(b.level));
}

async function fetchUpdate(current, nightly, fetchRelease) {
	const response = await fetchRelease(`${RELEASES}/${nightly ? 'tags/nightly' : 'latest'}`);
	if (!response.ok) throw new UpdateCheckError(response.status);
	const release = await response.json();
	if (!release || release.draft) return null;

	if (nightly) {
		if (release.tag_name !== 'nightly' || !release.prerelease || typeof release.name !== 'string') return null;
		const version = release.name.match(NIGHTLY_TITLE)?.[1];
		return isNewerVersion(current, version, NIGHTLY_VERSION) ? { version, notes: changelog(release.body), url: RELEASE_PAGES + 'nightly' } : null;
	}
	if (release.prerelease) return null;
	return isNewerVersion(current, release.tag_name) ? { version: release.tag_name, notes: changelog(release.body), url: RELEASE_PAGES + encodeURIComponent(release.tag_name) } : null;
}

/** The latest check: a promise for the update or null, or null before the first check. */
export const updateCheck = writable(null);

export function checkForUpdate(options) {
	const check = getUpdate(AppData.nightly_version ?? AppData.version, { ...options, nightly: AppData.nightly_version != null }).catch(error => {
		console.warn('Could not check for updates', error);
		throw error;
	});
	updateCheck.set(check);
	return check;
}

// GitHub asks clients not to retry rate-limited requests (403/429) before the limit resets.
export async function getUpdate(current, { nightly = false, retry = true, fetchRelease = globalThis.fetch } = {}) {
	try {
		return await fetchUpdate(current, nightly, fetchRelease);
	} catch (error) {
		const rateLimited = error instanceof UpdateCheckError && (error.status === 403 || error.status === 429);
		if (!retry || rateLimited) throw error;
		await new Promise(resolve => setTimeout(resolve, RETRY_DELAY_MS));
		return fetchUpdate(current, nightly, fetchRelease);
	}
}
