import { writable } from 'svelte/store';
import { saveSettings, settings } from './settings.js';

// These sites and their subdomains open without asking. Being listed means a site is well known, not that every page on it is safe.
const KNOWN_SITES = [
	// Steam and Valve
	'steamcommunity.com', 'steampowered.com', 'steamusercontent.com', 'steamstatic.com', 'steamgames.com', 'valvesoftware.com', 's.team',
	'steamdb.info', 'steamcharts.com', 'steamid.io', 'fixsteamcommunity.com',
	// Garry's Mod and modding
	'garrysmod.com', 'facepunch.com', 'sbox.game', 'gmodstore.com', 'gamebanana.com', 'moddb.com', 'nexusmods.com',
	// Code
	'github.com', 'gitlab.com', 'codeberg.org', 'bitbucket.org',
	// Video, chat and social
	'youtube.com', 'youtu.be', 'twitch.tv', 'vimeo.com', 'discord.com', 'discord.gg', 'twitter.com', 'x.com', 'bsky.app', 'reddit.com', 'redd.it',
	'instagram.com', 'tiktok.com',
	// Art and music
	'deviantart.com', 'artstation.com', 'pixiv.net', 'sketchfab.com', 'soundcloud.com', 'spotify.com', 'bandcamp.com',
	// Images and text
	'imgur.com', 'gyazo.com', 'ibb.co', 'imgbb.com', 'postimg.cc', 'postimages.org', 'giphy.com', 'tenor.com', 'pastebin.com',
	// Support pages
	'patreon.com', 'ko-fi.com', 'buymeacoffee.com', 'boosty.to', 'paypal.com', 'paypal.me',
	// My personal sites
	'catsniffer.com',
	// Reference
	'wikipedia.org', 'fandom.com', 'creativecommons.org',
];
// These host any kind of file, so only their images open without asking.
const IMAGE_SITES = ['catbox.moe', 'discordapp.com', 'discordapp.net', 'githubusercontent.com'];
const IMAGE = /\.(?:avif|gif|jpe?g|png|webp)$/i;
// A short link can lead anywhere, so these cannot be remembered.
const SHORTENERS = [
	'bit.ly', 'tinyurl.com', 't.co', 'goo.gl', 'is.gd', 'v.gd', 'ow.ly', 'buff.ly', 'cutt.ly', 'rb.gy', 'rebrand.ly', 'shorturl.at', 't.ly', 'tiny.cc',
	'adf.ly', 'linkvertise.com', 'clck.ru',
];

/** The open link prompt as `{ url, host, rememberable, short, answer }`, or null. */
export const linkPrompt = writable(null);

const belongsTo = (hostname, sites) => sites.some(site => hostname === site || hostname.endsWith('.' + site));
const siteName = hostname => hostname.replace(/^www\./, '');

function isKnown(url) {
	// A web server on an unusual port need not belong to the site's owner.
	if (url.port) return false;
	return belongsTo(url.hostname, KNOWN_SITES)
		|| (belongsTo(url.hostname, IMAGE_SITES) && IMAGE.test(url.pathname))
		|| AppSettings.trusted_link_hosts.includes(siteName(url.hostname));
}

function saveTrustedHosts(hosts) {
	AppSettings.trusted_link_hosts = hosts;
	settings.set(AppSettings);
	saveSettings({ trusted_link_hosts: hosts }).catch(() => {});
}

export function forgetLinkHost(host) {
	saveTrustedHosts(AppSettings.trusted_link_hosts.filter(trusted => trusted !== host));
}

/** Resolves to whether a link from user-written text may open, asking first when its site is not known. */
export async function confirmLink(href) {
	const url = new URL(href);
	if (!AppSettings.confirm_external_links || isKnown(url)) return true;
	const host = siteName(url.hostname);
	const { open, trust } = await new Promise(resolve => {
		linkPrompt.set({
			url,
			host,
			rememberable: !url.port && !belongsTo(url.hostname, SHORTENERS),
			short: belongsTo(url.hostname, SHORTENERS),
			answer(open, trust = false) {
				linkPrompt.set(null);
				resolve({ open, trust });
			},
		});
	});
	if (open && trust) saveTrustedHosts([...AppSettings.trusted_link_hosts, host]);
	return open;
}
