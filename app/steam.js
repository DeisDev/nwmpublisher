import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event';
import { writable } from 'svelte/store';
import { Transaction } from './transactions';

class DeferredPromise {
	constructor(wrapPromise) {
		this._promise = new Promise((resolve, reject) => {
			this.resolve = resolve;
			this.reject = reject;
		});

		this.then = this._promise.then.bind(this._promise);
		this.catch = this._promise.catch.bind(this._promise);

		this[Symbol.toStringTag] = 'Promise';

		if (wrapPromise) wrapPromise.then(this.resolve, this.reject);
	}

	static resolve(data) {
		const promise = new DeferredPromise();
		promise.resolve(data);
		return promise;
	}

	static reject(data) {
		const promise = new DeferredPromise();
		promise.reject(data);
		return promise;
	}
}

/** Steam's own lists can still include an addon for a while after it is deleted. */
export const deletedAddons = new Set();

class Steam {
	constructor() {
		this.Addons = {};
		this.Workshop = {};
		this.workshopRequests = [];
		this.SteamUsers = {};

		this.MyWorkshop = [];
		this.InstalledAddons = {};

		listen("WorkshopItem", ({ payload: { workshop: workshopItem } }) => {
			this.workshopItemReceived(workshopItem);
		});
	}

	workshopItemReceived(workshopItem) {
		if (workshopItem.id in this.Workshop) {
			this.Workshop[workshopItem.id].resolve(workshopItem);
		} else {
			this.Workshop[workshopItem.id] = DeferredPromise.resolve(workshopItem);
		}
	}

	getMyWorkshop(page) {
		if (this.MyWorkshop[page] == null) {
			const pages = this.MyWorkshop;
			pages[page] = invoke("browse_my_workshop", { page }).catch(error => {
				delete pages[page];
				throw error;
			});
		}
		return this.MyWorkshop[page];
	}

	// Filtered pages are not cached, since the query changes with every keystroke.
	getInstalledAddons(page, sort, types, query, onlyIds = null) {
		if (query || onlyIds) return new DeferredPromise(invoke("browse_installed_addons", { page, sort, types, query, onlyIds }));
		const key = JSON.stringify([page, sort, types]);
		if (this.InstalledAddons[key] == null) {
			this.InstalledAddons[key] = new DeferredPromise(invoke("browse_installed_addons", { page, sort, types, query }));
		}
		return this.InstalledAddons[key];
	}

	getSubscribedAddons(page) {
		return new DeferredPromise(invoke("browse_subscribed_addons", { page }))
	}

	getAddon(path) {
		if (this.Addons[path] == null) {
			this.Addons[path] = new DeferredPromise(invoke("get_installed_addon", { path }));
		}
		return this.Addons[path];
	}

	// Pages ask for one item per card, so items asked for together are sent as one request.
	fetchWorkshopAddon(id) {
		if (this.workshopRequests.push(id) > 1) return;
		queueMicrotask(() => invoke("fetch_workshop_items", { items: this.workshopRequests.splice(0) }));
	}

	getWorkshopAddon(id, deadCallback) {
		if (this.Workshop[id] == null) {
			this.fetchWorkshopAddon(id);
			this.Workshop[id] = new DeferredPromise();
		}
		if (deadCallback) {
			this.Workshop[id].then(item => {
				if (item.dead) deadCallback(item);
				return item;
			});
		}
		return this.Workshop[id];
	}

	async lockWorkshopAddons(lock) {
		await invoke("lock_fetch_workshop_items", { lock });
	}

	getSteamUser(steamid64) {
		if (this.SteamUsers[steamid64] == null) {
			this.SteamUsers[steamid64] = new DeferredPromise(invoke("get_steam_user", { steamid64 }));
		}
		return this.SteamUsers[steamid64];
	}
}

function trimPath(path) {
	let n = 0;
	for (let i = path.length-1; i >= 0; i--) {
		if (path[i] === '/' || path[i] === '\\') {
			n++;
		} else {
			break;
		}
	}
	if (n > 0) {
		return path.substr(0, path.length - n);
	} else {
		return path;
	}
}

function getFileIcon(extension) {
	switch(extension) {
		case 'lua':
			return 'script_code.png';

		case 'mp3':
		case 'ogg':
		case 'wav':
		case 'flac':
		case 'm4a':
		case 'aac':
			return 'sound.png';

		case 'png':
		case 'jpg':
		case 'jpeg':
		case 'gif':
		case 'webp':
		case 'bmp':
		case 'ico':
			return 'photo.png';

		case 'mp4':
		case 'webm':
			return 'picture.png';

		case 'bsp':
		case 'nav':
		case 'ain':
		case 'fgd':
			return 'map.png';

		case 'pcf':
			return 'wand.png';

		case 'vcd':
			return 'comments.png';

		case 'ttf':
			return 'font.png';

		case 'txt':
		case 'json':
		case 'cfg':
		case 'csv':
		case 'md':
			return 'page_white_text.png';

		case 'properties':
			return 'page_white_wrench.png';

		case 'vmt':
		case 'vtf':
			return 'picture_link.png';

		case 'mdl':
		case 'vtx':
		case 'phy':
		case 'ani':
		case 'vvd':
			return 'bricks.png';

		default:
			return 'page_white.png';
	}
}

function getFileType(extension) {
	switch(extension) {
		case 'mp3':
		case 'ogg':
		case 'wav':
		case 'flac':
		case 'm4a':
		case 'aac':
			return 'audio';

		case 'png':
		case 'jpg':
		case 'jpeg':
		case 'gif':
		case 'webp':
		case 'bmp':
		case 'ico':
			return 'image';

		case 'mp4':
		case 'webm':
			return 'video';

		case 'json':
		case 'cfg':
		case 'csv':
		case 'md':
			return 'txt';

		case 'bsp':
			return 'map';

		case 'vtf':
		case 'vmt':
		case 'map':
		case 'ain':
		case 'nav':
		case 'ttf':
		case 'vcd':
		case 'fgd':
		case 'pcf':
		case 'lua':
		case 'mdl':
		case 'vtx':
		case 'phy':
		case 'ani':
		case 'vvd':
		case 'txt':
		case 'properties':
			return extension;

		default:
			return 'unknown';
	}
}

const RE_FILE_EXTENSION = /^.*(?:\.(.*?))$/;
function getFileTypeInfo(path) {
	const extension = path.match(RE_FILE_EXTENSION)?.[1].toLowerCase();
	return [getFileIcon(extension), getFileType(extension), extension];
}

const steam = new Steam();
const installedAddonsRevision = writable(0);
const installedAddonsCount = writable(null);
const myWorkshopCount = writable(null);

function countInstalledAddons() {
	invoke('installed_addons_count').then(count => installedAddonsCount.set(count), error => console.error('Installed addons:', error));
}
countInstalledAddons();

listen('InstalledAddonsRefreshed', () => {
	steam.InstalledAddons = {};
	installedAddonsRevision.update(revision => revision + 1);
	countInstalledAddons();
});

invoke('workshop_item_channel').then(transaction_id => {
	const transaction = new Transaction(transaction_id);
	transaction.listen(event => {
		if (event.stream) {
			steam.workshopItemReceived(event.data.workshop);
		}
	});
});

export { steam as Steam, getFileTypeInfo, trimPath, installedAddonsRevision, installedAddonsCount, myWorkshopCount }
