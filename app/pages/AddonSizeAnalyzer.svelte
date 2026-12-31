<script context="module">
	// Kept across visits so the page reopens instantly; the installed addons revision invalidates it.
	const cache = { key: null, analysis: null };
	const workshopItems = new Map();
	const previews = new Map();
	let includeFolders = false;
</script>

<script>
	import { onDestroy, onMount } from 'svelte';
	import { writable } from 'svelte/store';
	import { _, locale } from 'svelte-i18n';
	import { invoke } from '@tauri-apps/api/core';
	import Search from '@lucide/svelte/icons/search';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Folder from '@lucide/svelte/icons/folder';
	import { Transaction } from '../transactions.js';
	import tippy from 'tippy.js';
	import { formatPercent, formatSize } from '../format.js';
	import Loading from '../components/Loading.svelte';
	import Dead from '../components/Dead.svelte';
	import { Steam, installedAddonsRevision } from '../steam';
	import { removedPaths } from '../addon-removal.js';
	import PreviewGMA from '../components/PreviewGMA.svelte';
	import { registerContext } from '../components/ContextMenu.svelte';

	const MIN_TILE_AREA = 196;
	const GROUP_GAP = 6;
	const GROUP_PADDING = 4;
	const GROUP_HEADER = 26;
	const TILE_GAP = 2;
	// Decoding a preview blocks the window, so each frame only decodes for this long.
	const DECODE_BUDGET_MS = 6;

	function tagClass(tag) {
		return tag.toLowerCase();
	}

	let main;
	let sizeRef;
	let searchInput;

	let canvas; let ctx;
	let colors = {};

	let loading = new Promise(() => {});

	let transaction;
	let progressMsg = writable(null);

	let analysis = null;
	let zoomTag = null;
	let query = '';
	let folders = includeFolders;
	let layoutBounds = [0, 0];
	let tiles = [];
	let tilesById = new Map();
	let panels = [];
	let focusedTile = null;

	const DeadSVG = new Image();
	DeadSVG.onload = () => { if (tiles.length) drawAddons(); };
	DeadSVG.src = '/img/dead-canvas.svg';

	function cacheKey() {
		return `${$installedAddonsRevision}:${folders}`;
	}

	function setAnalysis(data, key) {
		analysis = data;
		cache.analysis = data;
		cache.key = key;
	}

	function signature(data) {
		if (!data) return null;
		return JSON.stringify([data.totalSize, data.tags.map(group => [group.tag, group.size, group.items.map(item => itemPath(item))])]);
	}

	function analyze({ silent = false, rescan = false } = {}) {
		transaction?.cancel();
		const key = cacheKey();

		invoke('addon_size_analyzer', { includeFolders: folders, rescan }).then(transactionId => {
			transaction = new Transaction(transactionId);

			const run = new Promise((resolve, reject) => {
				transaction.listen(event => {
					if (event.finished) {
						transaction.progress = 100;
						transaction.setStatus('FS_ANALYZER_RENDERING');
						if (!silent || signature(event.data) !== signature(analysis)) {
							setAnalysis(event.data, key);
						} else {
							cache.key = key;
						}
						resolve();
					} else if (event.error != null) {
						reject(event.error);
					}
					$progressMsg = transaction.status;
					transaction = transaction;
				});
			});

			if (silent) {
				run.catch(() => { loading = run; });
			} else {
				loading = run;
			}
		});
	}

	function refresh() {
		zoomTag = null;
		analyze({ rescan: true });
	}

	function toggleFolders(checked) {
		folders = checked;
		includeFolders = checked;
		zoomTag = null;
		if (cache.analysis && cache.key === cacheKey()) {
			analysis = cache.analysis;
			loading = Promise.resolve();
		} else {
			analyze();
		}
	}

	function itemPath(item) {
		return item.archive?.installed.path ?? item.folder?.path ?? null;
	}

	function removeItems(paths) {
		if (!analysis || !paths?.length) return;
		const removed = new Set(paths);

		let changed = false;
		const tags = [];
		for (const group of analysis.tags) {
			const items = group.items.filter(item => !removed.has(itemPath(item)));
			if (items.length === group.items.length) {
				tags.push(group);
				continue;
			}
			changed = true;
			if (!items.length) continue;
			tags.push({ tag: group.tag, size: items.reduce((sum, item) => sum + Number(item.size), 0), items });
		}
		if (!changed) return;

		tags.sort((a, b) => b.size - a.size);
		if (zoomTag && !tags.some(group => group.tag === zoomTag)) zoomTag = null;
		setAnalysis({ totalSize: tags.reduce((sum, group) => sum + group.size, 0), tags }, cache.key);
	}
	$: removeItems($removedPaths);

	let resizeTimeout;
	onMount(() => {
		const observer = new ResizeObserver(() => {
			// The page stays mounted while another page is shown, where it has no size.
			if (!sizeRef.clientWidth) {
				hideTooltip(true);
				return;
			}
			analyzeIfStale();
			if (!analysis) return;
			if (layoutBounds[0] === sizeRef.clientWidth && layoutBounds[1] === sizeRef.clientHeight) return;
			clearTimeout(resizeTimeout);
			resizeTimeout = setTimeout(render, 100);
		});
		observer.observe(sizeRef);

		const themeObserver = new MutationObserver(() => {
			if (tiles.length) drawAddons();
		});
		themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });

		return () => {
			observer.disconnect();
			themeObserver.disconnect();
			clearTimeout(resizeTimeout);
			cancelAnimationFrame(decodeFrame);
		};
	});

	function worstAspectRatio(area, largest, smallest, side) {
		const areaSquared = area * area;
		const sideSquared = side * side;
		return Math.max((sideSquared * largest) / areaSquared, areaSquared / (sideSquared * smallest));
	}

	// Squarified treemap (Bruls, Huizing & van Wijk): sizes must arrive sorted largest first.
	function squarify(sizes, x, y, w, h) {
		const rects = new Array(sizes.length).fill(null);

		let total = 0;
		for (const size of sizes) if (size > 0) total += size;
		if (!(total > 0) || !(w > 0) || !(h > 0)) return rects;

		const scale = (w * h) / total;
		const items = [];
		for (let i = 0; i < sizes.length; i++) {
			if (sizes[i] > 0) items.push({ index: i, area: sizes[i] * scale });
		}

		let row = [];
		let rowArea = 0;
		let rowLargest = 0;
		let rowSmallest = Infinity;

		function layoutRow() {
			if (w >= h) {
				const columnWidth = rowArea / h;
				let cursor = y;
				for (const item of row) {
					const height = item.area / columnWidth;
					rects[item.index] = { x, y: cursor, w: columnWidth, h: height };
					cursor += height;
				}
				x += columnWidth;
				w = Math.max(w - columnWidth, 0);
			} else {
				const rowHeight = rowArea / w;
				let cursor = x;
				for (const item of row) {
					const width = item.area / rowHeight;
					rects[item.index] = { x: cursor, y, w: width, h: rowHeight };
					cursor += width;
				}
				y += rowHeight;
				h = Math.max(h - rowHeight, 0);
			}

			row = [];
			rowArea = 0;
			rowLargest = 0;
			rowSmallest = Infinity;
		}

		for (const item of items) {
			if (!(w > 0) || !(h > 0)) break;

			const side = Math.min(w, h);
			if (row.length > 0) {
				const current = worstAspectRatio(rowArea, rowLargest, rowSmallest, side);
				const extended = worstAspectRatio(rowArea + item.area, Math.max(rowLargest, item.area), Math.min(rowSmallest, item.area), side);
				if (extended > current) layoutRow();
			}

			row.push(item);
			rowArea += item.area;
			rowLargest = Math.max(rowLargest, item.area);
			rowSmallest = Math.min(rowSmallest, item.area);
		}
		if (row.length > 0) layoutRow();

		return rects;
	}

	// Items too small to see are shown as one tile; they arrive sorted, so they are the tail of the list.
	function groupSmallItems(items, area, totalSize) {
		/** @type {{ size: number, item?: object, group?: object[] }[]} */
		const entries = [];
		const small = [];
		const threshold = area > 0 && totalSize > 0 ? (MIN_TILE_AREA * totalSize) / area : 0;

		for (const item of items) {
			const size = Number(item.size);
			if (size < threshold) small.push(item);
			else entries.push({ size, item });
		}

		if (small.length < 2) {
			for (const item of small) entries.push({ size: Number(item.size), item });
			return entries;
		}

		const group = { size: small.reduce((sum, item) => sum + Number(item.size), 0), group: small };
		let index = entries.findIndex(entry => entry.size < group.size);
		if (index === -1) index = entries.length;
		entries.splice(index, 0, group);
		return entries;
	}

	function tagLabel(tag) {
		return $_('addon_types.' + tag);
	}

	function addonCount(data) {
		return data.tags.reduce((count, group) => count + group.items.length, 0);
	}

	function shareLabel(size, total, selectedLocale) {
		if (!(total > 0)) return '';
		const ratio = size / total;
		return ratio > 0 && ratio < 0.01 ? '<' + formatPercent(0.01, selectedLocale) : formatPercent(ratio, selectedLocale);
	}

	function layout(width, height) {
		tiles = [];
		tilesById = new Map();

		const groups = zoomTag ? analysis.tags.filter(group => group.tag === zoomTag) : analysis.tags;
		// The gaps between panels are cut from their edges, so the area is widened to keep the outer edges flush.
		const inset = zoomTag ? 0 : GROUP_GAP / 2;
		const groupRects = zoomTag ? [{ x: 0, y: 0, w: width, h: height }] : squarify(groups.map(group => Number(group.size)), -inset, -inset, width + GROUP_GAP, height + GROUP_GAP);

		panels = [];
		groups.forEach((group, i) => {
			const rect = groupRects[i];
			if (!rect) return;

			const panel = {
				tag: group.tag,
				size: Number(group.size),
				x: rect.x + inset,
				y: rect.y + inset,
				w: Math.max(rect.w - inset * 2, 0),
				h: Math.max(rect.h - inset * 2, 0),
			};
			panel.header = !zoomTag && panel.w >= 56 && panel.h >= 70;
			panels.push(panel);

			const padding = zoomTag ? 0 : Math.min(GROUP_PADDING, panel.w / 8, panel.h / 8);
			const top = panel.header ? GROUP_HEADER : padding;
			const innerWidth = Math.max(panel.w - padding * 2, 0);
			const innerHeight = Math.max(panel.h - top - padding, 0);
			const entries = groupSmallItems(group.items, innerWidth * innerHeight, Number(group.size));
			const entryRects = squarify(entries.map(entry => entry.size), panel.x + padding, panel.y + top, innerWidth, innerHeight);

			entries.forEach((entry, j) => {
				const entryRect = entryRects[j];
				if (!entryRect) return;

				const gap = Math.min(TILE_GAP, entryRect.w / 4, entryRect.h / 4);
				const tile = {
					item: entry.item ?? null,
					group: entry.group ?? null,
					size: entry.size,
					tag: group.tag,
					x: entryRect.x + gap / 2,
					y: entryRect.y + gap / 2,
					w: entryRect.w - gap,
					h: entryRect.h - gap,
					left: entryRect.x,
					right: entryRect.x + entryRect.w,
					top: entryRect.y,
					bottom: entryRect.y + entryRect.h,
					centerX: entryRect.x + entryRect.w / 2,
					centerY: entryRect.y + entryRect.h / 2,
				};
				tiles.push(tile);
				const id = tileId(tile);
				if (id != null) tilesById.set(id, tile);
			});
		});

		if (focusedTile) {
			const path = tilePath(focusedTile);
			focusedTile = tiles.find(tile => tile.item && tilePath(tile) === path) ?? null;
		}
	}

	function tileId(tile) {
		return tile.item?.archive?.installed.id ?? null;
	}

	function tilePath(tile) {
		return tile.item ? itemPath(tile.item) : null;
	}

	function tileTitle(tile) {
		if (tile.group) return $_('analyzer_small_group', { values: { count: tile.group.length } });
		const archive = tile.item.archive?.installed;
		if (archive) {
			const id = archive.id;
			const item = id != null ? workshopItems.get(id) : null;
			const workshopTitle = item && !item.dead ? item.title : null;
			return workshopTitle ?? archive.title ?? archive.extractedName ?? String(id ?? '');
		}
		return tile.item.folder.title;
	}

	// The canvas unmounts whenever the loading screen shows, so its context must not be drawn to.
	$: if (!canvas) ctx = null;

	function render() {
		if (!analysis || !canvas || !sizeRef) return;

		const width = sizeRef.clientWidth;
		const height = sizeRef.clientHeight;
		if (!(width > 0) || !(height > 0)) return;
		layoutBounds = [width, height];

		hideTooltip(true);
		layout(width, height);

		const scale = window.devicePixelRatio || 1;
		canvas.width = Math.floor(width * scale);
		canvas.height = Math.floor(height * scale);
		ctx = canvas.getContext('2d');
		ctx.setTransform(scale, 0, 0, scale, 0, 0);

		drawAddons();
		if (focusedTile) showTooltip(focusedTile);
	}

	function drawAddons() {
		if (!canvas || !ctx) return;
		const style = window.getComputedStyle(main);
		const color = name => style.getPropertyValue(name).trim();
		colors = { placeholder: color('--bg-content'), text: color('--text'), muted: color('--text-muted'), app: color('--bg-app'), font: style.fontFamily };
		ctx.clearRect(0, 0, canvas.width, canvas.height);
		const words = queryWords(query);
		for (const tile of tiles) drawTile(tile, words);
	}

	function drawTile(tile, words = queryWords(query)) {
		const { x, y, w, h } = tile;
		const id = tileId(tile);
		const preview = id != null ? previews.get(id) : undefined;
		const loaded = preview && preview !== 'loading';

		ctx.save();
		ctx.clearRect(x, y, w, h);
		if (Math.min(w, h) >= 20) {
			ctx.beginPath();
			ctx.roundRect(x, y, w, h, 3);
			ctx.clip();
		}

		if (loaded) {
			refreshPreviewIfSmall(id, preview, tile);
			ctx.drawImage(preview.canvas, x, y, w, h);
		} else {
			if (id != null && !previews.has(id)) requestPreview(id);

			ctx.fillStyle = colors.placeholder;
			ctx.fillRect(x, y, w, h);

			if (tile.group) {
				drawGroupCount(tile);
			} else if (previews.get(id) !== 'loading' && DeadSVG.complete && DeadSVG.naturalWidth > 0) {
				const size = Math.min(w, h) * .4;
				ctx.drawImage(DeadSVG, x + (w - size) / 2, y + (h - size) / 2, size, size);
			}
		}

		if (!tile.group && w >= 100 && h >= 72) drawTileLabel(tile, loaded);

		tile.dimmed = !tileMatches(tile, words);
		if (tile.dimmed) {
			ctx.globalAlpha = .8;
			ctx.fillStyle = colors.app;
			ctx.fillRect(x, y, w, h);
		}
		ctx.restore();
	}

	function drawGroupCount(tile) {
		const text = '+' + tile.group.length;
		const size = Math.min(14, tile.h * .5, tile.w / (text.length * .75));
		if (size < 7) return;
		ctx.textAlign = 'center';
		ctx.textBaseline = 'middle';
		ctx.font = `600 ${size}px ${colors.font}`;
		ctx.fillStyle = colors.muted;
		ctx.fillText(text, tile.centerX, tile.centerY);
	}

	function drawTileLabel(tile, onImage) {
		const { x, y, w, h } = tile;
		const bottom = y + h;
		if (onImage) {
			const shade = ctx.createLinearGradient(0, bottom - 60, 0, bottom);
			shade.addColorStop(0, 'rgba(0, 0, 0, 0)');
			shade.addColorStop(1, 'rgba(0, 0, 0, .85)');
			ctx.fillStyle = shade;
			ctx.fillRect(x, bottom - 60, w, 60);
		}
		ctx.textAlign = 'start';
		ctx.textBaseline = 'alphabetic';
		ctx.direction = 'ltr';
		ctx.font = `600 12px ${colors.font}`;
		ctx.fillStyle = onImage ? '#fff' : colors.text;
		const title = tileTitle(tile);
		if (tile.label?.title !== title) tile.label = { title, text: fitText(title, w - 16) };
		ctx.fillText(tile.label.text, x + 8, bottom - 23);
		ctx.font = `400 11px ${colors.font}`;
		ctx.fillStyle = onImage ? 'rgba(255, 255, 255, .75)' : colors.muted;
		ctx.fillText($formatSize(Number(tile.size)), x + 8, bottom - 8);
	}

	function fitText(text, width) {
		if (ctx.measureText(text).width <= width) return text;
		const characters = [...text];
		let low = 0;
		let high = characters.length;
		while (low < high) {
			const middle = Math.ceil((low + high) / 2);
			if (ctx.measureText(characters.slice(0, middle).join('').trimEnd() + '…').width <= width) low = middle;
			else high = middle - 1;
		}
		return characters.slice(0, low).join('').trimEnd() + '…';
	}

	function redrawText() {
		if (tiles.length) drawAddons();
	}
	$: $locale, $formatSize, redrawText();

	function redrawAddon(id) {
		const tile = tilesById.get(id);
		if (tile && canvas && ctx) drawTile(tile);
	}

	function requestPreview(id) {
		previews.set(id, 'loading');
		Steam.getWorkshopAddon(id).then(item => {
			workshopItems.set(id, item);
			if (item && item.previewUrl) {
				decodePreview(id, item.previewUrl);
			} else {
				previews.set(id, null);
				redrawAddon(id);
			}
		}).catch(() => {
			previews.set(id, null);
			redrawAddon(id);
		});
	}

	function decodePreview(id, url) {
		const image = new Image();
		image.onload = () => {
			decodeQueue.push({ id, url, image });
			decodeFrame ??= requestAnimationFrame(decodeNext);
		};
		image.onerror = () => {
			const current = previews.get(id);
			if (current && current !== 'loading') {
				current.refreshing = false;
				return;
			}
			previews.set(id, null);
			redrawAddon(id);
		};
		image.src = url;
	}

	const decodeQueue = [];
	let decodeFrame = null;
	function decodeNext() {
		const started = performance.now();
		while (decodeQueue.length && performance.now() - started < DECODE_BUDGET_MS) {
			const { id, url, image } = decodeQueue.shift();
			const tile = tilesById.get(id);
			if (!tile) {
				previews.delete(id);
				continue;
			}
			previews.set(id, downscale(image, tile, url));
			redrawAddon(id);
		}
		decodeFrame = decodeQueue.length ? requestAnimationFrame(decodeNext) : null;
	}

	function neededPreviewSize(tile) {
		const scale = window.devicePixelRatio || 1;
		return [Math.max(1, Math.ceil(tile.w * scale)), Math.max(1, Math.ceil(tile.h * scale))];
	}

	function downscale(image, tile, url) {
		const [neededWidth, neededHeight] = neededPreviewSize(tile);
		const width = Math.min(image.naturalWidth, neededWidth);
		const height = Math.min(image.naturalHeight, neededHeight);

		const scaled = document.createElement('canvas');
		scaled.width = width;
		scaled.height = height;
		scaled.getContext('2d').drawImage(image, 0, 0, width, height);

		return { canvas: scaled, width, height, naturalWidth: image.naturalWidth, naturalHeight: image.naturalHeight, url, refreshing: false };
	}

	function refreshPreviewIfSmall(id, preview, tile) {
		if (preview.refreshing) return;
		const [neededWidth, neededHeight] = neededPreviewSize(tile);
		const sharpEnough = (size, needed, natural) => size >= Math.min(needed, natural) / 1.5;
		if (sharpEnough(preview.width, neededWidth, preview.naturalWidth) && sharpEnough(preview.height, neededHeight, preview.naturalHeight)) return;
		preview.refreshing = true;
		decodePreview(id, preview.url);
	}

	function queryWords(text) {
		return text.trim().toLowerCase().split(/\s+/).filter(Boolean);
	}

	function itemHaystack(item) {
		const parts = [];
		const archive = item.archive?.installed;
		if (archive) {
			if (archive.id != null) {
				parts.push(String(archive.id));
				const workshop = workshopItems.get(archive.id);
				if (workshop && !workshop.dead && workshop.title) parts.push(workshop.title);
			}
			if (archive.title) parts.push(archive.title);
			if (archive.extractedName) parts.push(archive.extractedName);
			parts.push(archive.path.split(/[\\/]/).pop() ?? '');
		} else if (item.folder) {
			parts.push(item.folder.title, item.folder.path.split(/[\\/]/).pop() ?? '');
		}
		return parts.join('\n').toLowerCase();
	}

	function itemMatches(item, words) {
		const haystack = itemHaystack(item);
		return words.every(word => haystack.includes(word));
	}

	function tileMatches(tile, words) {
		if (!words.length) return true;
		if (tile.group) return tile.group.some(item => itemMatches(item, words));
		return itemMatches(tile.item, words);
	}

	let matchCount = 0;
	function updateSearch(text) {
		const words = queryWords(text);
		matchCount = words.length && analysis ? analysis.tags.reduce((count, group) => count + group.items.filter(item => itemMatches(item, words)).length, 0) : 0;
		if (!canvas || !ctx) return;
		for (const tile of tiles) {
			if (tile.dimmed === tileMatches(tile, words)) drawTile(tile, words);
		}
	}
	$: analysis, updateSearch(query);

	function findTileAt(offsetX, offsetY) {
		for (const tile of tiles) {
			if (offsetX >= tile.left && offsetX < tile.right && offsetY >= tile.top && offsetY < tile.bottom) return tile;
		}
		return null;
	}

	function findTagAt(offsetX, offsetY) {
		return panels.find(panel => offsetX >= panel.x && offsetX < panel.x + panel.w && offsetY >= panel.y && offsetY < panel.y + panel.h)?.tag ?? null;
	}

	function canvasHover(e) {
		const hovered = findTileAt(e.offsetX, e.offsetY);
		if (hovered) showTooltip(hovered);
		else if (focusedTile) showTooltip(focusedTile);
		else hideTooltip();
	}

	function zoomInto(tag) {
		zoomTag = zoomTag === tag ? null : tag;
		focusedTile = null;
		render();
	}

	function zoomOut() {
		if (!zoomTag) return;
		zoomTag = null;
		focusedTile = null;
		render();
	}

	$: if (analysis && canvas) render();

	onMount(() => {
		if (cache.analysis && cache.key === cacheKey()) {
			analysis = cache.analysis;
			loading = Promise.resolve();
		} else {
			analyze();
		}
	});
	let analyzedRevision = $installedAddonsRevision;
	function analyzeIfStale() {
		if ($installedAddonsRevision === analyzedRevision || !sizeRef?.clientWidth) return;
		analyzedRevision = $installedAddonsRevision;
		analyze({ silent: analysis != null });
	}
	$: $installedAddonsRevision, analyzeIfStale();
	onDestroy(() => transaction?.cancel());

	let popper;
	let popperContent;
	let popperName;
	let popperType;
	let popperSize;
	let popperShare;
	let popperIdRow;
	let popperId;
	let popperPathRow;
	let popperPath;

	let tooltip;
	let activeTile = null;
	let activeRect = null;
	let hideTimeout;

	onMount(() => {
		tooltip = tippy(popper, {
			allowHTML: true,
			arrow: true,
			interactive: false,
			trigger: 'manual',
			hideOnClick: false,
			duration: [120, 80],
			moveTransition: 'transform .12s ease-out',
			// While it glides, new content can reach past the window edge; fixed keeps that from adding scrollbars.
			popperOptions: { strategy: 'fixed' },
			getReferenceClientRect: () => activeRect ?? popper.getBoundingClientRect(),
		});
		return () => {
			clearTimeout(hideTimeout);
			tooltip.destroy();
			tooltip = null;
		};
	});

	function tileClientRect(tile) {
		const bounds = canvas.getBoundingClientRect();
		return new DOMRect(bounds.left + tile.x, bounds.top + tile.y, tile.w, tile.h);
	}

	function fillTooltip(tile, selectedLocale = $locale, sizeFormatter = $formatSize) {
		const archive = tile.item?.archive?.installed;
		popperName.textContent = tileTitle(tile);
		popperType.setAttribute('class', 'tag ' + tagClass(tile.tag));
		popperType.textContent = tagLabel(tile.tag);
		popperSize.textContent = sizeFormatter(Number(tile.size));
		popperShare.textContent = analysis?.totalSize > 0 ? formatPercent(Number(tile.size) / Number(analysis.totalSize), selectedLocale) : '';
		popperIdRow.hidden = archive?.id == null;
		popperId.textContent = archive?.id != null ? String(archive.id) : '';
		const path = tile.item ? itemPath(tile.item) : null;
		popperPathRow.hidden = path == null;
		popperPath.textContent = path ?? '';
		tooltip.setContent(popperContent.innerHTML);
	}
	function relocalizeTooltip(selectedLocale, sizeFormatter) {
		if (activeTile && tooltip) fillTooltip(activeTile, selectedLocale, sizeFormatter);
	}
	$: relocalizeTooltip($locale, $formatSize);

	function showTooltip(tile) {
		clearTimeout(hideTimeout);
		if (!tooltip || !canvas) return;
		popper.style.outlineColor = tile === focusedTile && document.activeElement === canvas ? '#127cff' : 'var(--text)';
		if (tile === activeTile && tooltip.state.isVisible) return;

		const wasActive = activeTile != null;
		activeTile = tile;
		activeRect = tileClientRect(tile);

		fillTooltip(tile);

		// The ring only glides when it moves between tiles, not when it appears.
		if (!wasActive) popper.style.transition = 'none';
		popper.style.left = tile.x + 'px';
		popper.style.top = tile.y + 'px';
		popper.style.width = tile.w + 'px';
		popper.style.height = tile.h + 'px';
		if (!wasActive) {
			void popper.offsetWidth;
			popper.style.transition = '';
		}
		popper.style.opacity = '1';

		tooltip.setProps({ getReferenceClientRect: () => activeRect });
		if (!tooltip.state.isVisible) tooltip.show();
	}

	function hideTooltip(immediately = false) {
		clearTimeout(hideTimeout);
		if (!activeTile) return;
		const hide = () => {
			activeTile = null;
			activeRect = null;
			if (popper) popper.style.opacity = '0';
			tooltip?.hide();
		};
		if (immediately) hide();
		else hideTimeout = setTimeout(hide, 80);
	}

	let previewingGMA = false;
	const promises = writable([new Promise(() => {}), new Promise(() => {})]);
	function openTile(tile) {
		hideTooltip(true);
		if (!tile) return;
		if (tile.group) {
			if (!zoomTag) zoomInto(tile.tag);
			return;
		}
		const archive = tile.item.archive?.installed;
		if (archive) {
			previewingGMA = true;
			$promises = [archive.id != null ? Steam.getWorkshopAddon(archive.id) : null, Promise.resolve(archive)];
		} else {
			invoke('open_file_location', { path: tile.item.folder.path });
		}
	}

	function canvasClicked(e) {
		const tile = findTileAt(e.offsetX, e.offsetY);
		if (tile) {
			openTile(tile);
			return;
		}
		const tag = findTagAt(e.offsetX, e.offsetY);
		if (tag && !zoomTag) zoomInto(tag);
	}

	function neighbour(from, key) {
		let best = null;
		let bestScore = Infinity;
		for (const tile of tiles) {
			if (tile === from) continue;
			let gap;
			let offset;
			switch (key) {
				case 'ArrowRight': gap = tile.left - from.right; offset = Math.max(0, tile.top - from.centerY, from.centerY - tile.bottom); break;
				case 'ArrowLeft': gap = from.left - tile.right; offset = Math.max(0, tile.top - from.centerY, from.centerY - tile.bottom); break;
				case 'ArrowDown': gap = tile.top - from.bottom; offset = Math.max(0, tile.left - from.centerX, from.centerX - tile.right); break;
				case 'ArrowUp': gap = from.top - tile.bottom; offset = Math.max(0, tile.left - from.centerX, from.centerX - tile.right); break;
				default: return null;
			}
			if (gap < -1) continue;
			const score = Math.max(gap, 0) + offset * 2;
			if (score < bestScore) {
				bestScore = score;
				best = tile;
			}
		}
		return best;
	}

	function focusTile(tile) {
		focusedTile = tile;
		if (tile) showTooltip(tile);
		else hideTooltip(true);
	}

	function openContextMenu(tile) {
		const rect = canvas.getBoundingClientRect();
		canvas.dispatchEvent(new MouseEvent('contextmenu', {
			bubbles: true,
			cancelable: true,
			clientX: rect.left + tile.centerX,
			clientY: rect.top + tile.centerY,
		}));
	}

	function canvasKeydown(e) {
		if (!tiles.length) return;
		switch (e.key) {
			case 'ArrowRight':
			case 'ArrowLeft':
			case 'ArrowDown':
			case 'ArrowUp': {
				e.preventDefault();
				const next = focusedTile ? neighbour(focusedTile, e.key) : tiles[0];
				if (next) focusTile(next);
				break;
			}
			case 'Home':
				e.preventDefault();
				focusTile(tiles[0]);
				break;
			case 'End':
				e.preventDefault();
				focusTile(tiles[tiles.length - 1]);
				break;
			case 'Enter':
			case ' ':
				if (!focusedTile) return;
				e.preventDefault();
				openTile(focusedTile);
				break;
			case 'Escape':
				e.preventDefault();
				if (zoomTag) zoomOut();
				else focusTile(null);
				break;
			case 'ContextMenu':
			case 'F10':
				if (e.key === 'F10' && !e.shiftKey) return;
				if (!focusedTile || !focusedTile.item) return;
				e.preventDefault();
				openContextMenu(focusedTile);
				break;
		}
	}

	function windowKeydown(e) {
		if (!main || main.offsetParent === null) return;
		if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 'f' && (e.target === document.body || main?.contains(e.target))) {
			e.preventDefault();
			searchInput?.focus();
			searchInput?.select();
		}
	}

	function searchKeydown(e) {
		if (e.key === 'Escape') {
			e.preventDefault();
			query = '';
		}
	}

	onMount(() => {
		registerContext(main, e => {
			const hovered = findTileAt(e.offsetX, e.offsetY);
			if (!hovered || hovered.group) return;
			const archive = hovered.item.archive?.installed;
			if (archive) {
				return [archive.id != null ? Steam.getWorkshopAddon(archive.id) : null, Promise.resolve(archive), true];
			}
			const path = hovered.item.folder.path;
			return [null, null, true, [{ icon: Folder, label: $_('open_folder'), click: () => invoke('open_file_location', { path }) }]];
		});
	});
</script>

<svelte:window on:keydown={windowKeydown}/>

<PreviewGMA active={previewingGMA} {promises} cancel={() => previewingGMA = false}/>

<div id="popper-content" bind:this={popperContent}>
	<div class="popper-content">
		<div class="name" bind:this={popperName}></div>

		<div>{$_('addon_type')}</div>
		<div><div bind:this={popperType}></div></div>

		<div>{$_('size')}</div>
		<div bind:this={popperSize}></div>

		<div>{$_('analyzer_share')}</div>
		<div bind:this={popperShare}></div>

		<div class="row" bind:this={popperIdRow}>
			<div>{$_('analyzer_workshop_id')}</div>
			<div bind:this={popperId}></div>
		</div>

		<div class="row" bind:this={popperPathRow}>
			<div>{$_('analyzer_path')}</div>
			<div class="path" bind:this={popperPath}></div>
		</div>
	</div>
</div>

<section bind:this={main}>
	<div class="page-toolbar">
		<div class="heading">
			{#if analysis}
				{#if zoomTag}
					<button type="button" class="plain" on:click={zoomOut}>
						<span class="total">{$formatSize(Number(analysis.totalSize))}</span>
						<span class="count">{$_('analyzer_count', { values: { count: addonCount(analysis) } })}</span>
					</button>
					<ChevronRight size="1rem"/>
					<span class="tag {tagClass(zoomTag)}">{tagLabel(zoomTag)}</span>
				{:else}
					<span class="total">{$formatSize(Number(analysis.totalSize))}</span>
					<span class="count">{$_('analyzer_count', { values: { count: addonCount(analysis) } })}</span>
				{/if}
				{#if queryWords(query).length}
					<span class="count">· {$_('analyzer_matches', { values: { count: matchCount } })}</span>
				{/if}
			{:else}
				<span class="total">{$_('size_analyzer')}</span>
			{/if}
		</div>
		<div class="toolbar-controls">
			<div class="toolbar-search">
				<Search size="1rem"/>
				<input type="search" bind:value={query} bind:this={searchInput} placeholder={$_('analyzer_search')} aria-label={$_('analyzer_search')} on:keydown={searchKeydown}/>
			</div>
			<label class="folders">
				<input type="checkbox" checked={folders} on:change={e => toggleFolders(e.currentTarget.checked)}/>
				{$_('analyzer_include_folders')}
			</label>
			<button type="button" class="toolbar-button" on:click={refresh} title={$_('analyzer_refresh')} aria-label={$_('analyzer_refresh')}>
				<RefreshCw size="1rem"/>
			</button>
		</div>
	</div>

	{#if analysis}
		<div class="legend">
			{#each analysis.tags as group (group.tag)}
				<button type="button" class="tag-chip" class:include={zoomTag === group.tag} data-tag={tagClass(group.tag)} aria-pressed={zoomTag === group.tag} title={$formatSize(Number(group.size))} on:click={() => zoomInto(group.tag)}>
					<span>{tagLabel(group.tag)}</span>
					<span class="share">{shareLabel(Number(group.size), Number(analysis.totalSize), $locale)}</span>
				</button>
			{/each}
		</div>
	{/if}

	<main>
		<div bind:this={sizeRef} id="size-ref"></div>

		<div id="popper" bind:this={popper}></div>

		{#await loading}
			<div id="loading" role="status">
				<Loading size="2rem"/>
				<span>{$_($progressMsg ?? 'FS_ANALYZER_DISCOVERING')}</span>
				<progress max="100" value={transaction?.progress ?? 0} aria-label={$_('size_analyzer')}></progress>
			</div>
		{:then}
			<div id="panels" aria-hidden="true">
				{#each zoomTag ? [] : panels as panel (panel.tag)}
					<div class="panel" data-tag={tagClass(panel.tag)} style="left: {panel.x}px; top: {panel.y}px; width: {panel.w}px; height: {panel.h}px">
						{#if panel.header}
							<div class="panel-header">
								<span class="panel-name">{$_('addon_types.' + panel.tag)}</span>
								<span class="panel-size">{$formatSize(panel.size)}</span>
							</div>
						{/if}
					</div>
				{/each}
			</div>
			<canvas bind:this={canvas}
				tabindex="0"
				aria-label={$_('size_analyzer')}
				on:mousemove={canvasHover}
				on:mouseleave={() => focusedTile ? showTooltip(focusedTile) : hideTooltip()}
				on:click={canvasClicked}
				on:keydown={canvasKeydown}
				on:focus={() => activeTile && showTooltip(activeTile)}
				on:blur={() => activeTile && showTooltip(activeTile)}
			></canvas>
		{:catch error}
			<Dead size="2rem"/>
			<div id="error">{$_(typeof error === 'string' ? error : 'ERR_NO_ADDONS_FOUND')}</div>
		{/await}
	</main>
</section>

<style>
	section {
		display: flex;
		flex-direction: column;
		height: 100%;
		min-height: 0;
	}

	.heading { display: flex; align-items: center; gap: .4rem; min-inline-size: 0; max-inline-size: 45%; white-space: nowrap; }
	.page-toolbar button {
		display: inline-flex;
		align-items: center;
		gap: .4rem;
		border: 1px solid var(--border-strong);
		border-radius: 4px;
		padding: .6rem .75rem;
		background: var(--control);
		color: var(--text);
		font: inherit;
		cursor: pointer;
	}
	.page-toolbar button:hover {
		background: var(--control-hover);
	}
	.page-toolbar button.plain {
		margin-inline-start: -.75rem;
		border-color: transparent;
		background: none;
	}
	.page-toolbar button.plain:hover {
		background: var(--control);
	}
	.page-toolbar .plain { min-inline-size: 0; }
	.folders {
		display: flex;
		align-items: center;
		gap: .5rem;
		padding-inline: .25rem;
		cursor: pointer;
	}
	.page-toolbar button:focus-visible, .folders input:focus-visible {
		outline: 2px solid var(--text);
		outline-offset: 2px;
	}

	.total {
		font-weight: 600;
	}
	.count { color: var(--text-muted); min-inline-size: 0; overflow: hidden; text-overflow: ellipsis; }

	.legend {
		display: flex;
		flex-wrap: wrap;
		gap: .4rem;
		padding: .5rem 1.5rem 0;
	}
	.legend .tag-chip {
		cursor: pointer;
	}
	.legend .tag-chip:not(.include):hover {
		background: color-mix(in srgb, var(--tag-shade) 32%, transparent);
	}
	.legend .tag-chip:focus-visible {
		outline: 2px solid var(--text);
		outline-offset: 2px;
	}
	.share {
		opacity: .65;
	}

	/* Matches the canvas exactly, so tile coordinates are CSS pixels. */
	#size-ref {
		position: absolute;
		grid-row: 1 / 2;
		grid-column: 1 / 2;
		width: 100%;
		height: 100%;
		pointer-events: none;
		-webkit-pointer-events: none;
		opacity: 0;
	}

	main {
		background-color: var(--bg-app);
		border-radius: .3rem;
		box-shadow: 0 0 0 #000 inset;

		flex: 1;
		min-height: 0;
		width: 100%;
		padding: 1.5rem;

		display: grid;
		grid-template-columns: 100%;
		grid-template-rows: 100%;

		position: relative;
	}
	#panels {
		position: relative;
		grid-row: 1;
		grid-column: 1;
	}
	.panel {
		position: absolute;
		overflow: hidden;
		border-radius: 6px;
		background: color-mix(in srgb, var(--tag, #6b7280) 22%, var(--bg-panel));
		box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--tag, #6b7280) 45%, transparent);
	}
	/* The size wraps out of view when it doesn't fit beside the name. */
	.panel-header {
		display: flex;
		flex-wrap: wrap;
		gap: .4rem;
		height: 26px;
		padding: 0 8px;
		overflow: hidden;
		font-size: .8rem;
		line-height: 26px;
		white-space: nowrap;
	}
	.panel-name {
		max-width: 100%;
		font-weight: 600;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.panel-size {
		color: var(--text-soft);
		font-size: .75rem;
	}
	main > canvas {
		position: relative;
		grid-row: 1;
		grid-column: 1;
		width: 100%;
		height: 100%;
		cursor: pointer;
	}
	main > canvas:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: -2px;
	}

	#popper {
		position: absolute;
		width: 0;
		height: 0;
		left: 0;
		top: 0;
		opacity: 0;
		z-index: 1;
		border-radius: 3px;
		outline: 2px solid var(--text);
		pointer-events: none;
		-webkit-pointer-events: none;

		margin-left: 1.5rem;
		margin-top: 1.5rem;

		transition: opacity .12s, width .12s, height .12s, top .12s, left .12s;
	}
	#popper-content {
		display: none;
	}
	:global(.popper-content) {
		text-align: left;
		display: grid;
		grid-gap: .5rem;
		max-width: 100%;
		word-break: break-word;
		width: 100%;
		min-width: 0;
		grid-template-columns: max-content 1fr;
	}
	:global(.popper-content .name) {
		grid-column: 1 / -1;
		font-weight: 600;
	}
	:global(.popper-content > div:not(.name, .row):nth-of-type(even)), :global(.popper-content .row > div:first-child) {
		opacity: .65;
	}
	:global(.popper-content .row) {
		display: contents;
	}
	:global(.popper-content .row[hidden]) {
		display: none;
	}
	:global(.popper-content .path) {
		font-size: .85em;
		opacity: .8;
	}

	#loading {
		grid-row: 1;
		grid-column: 1;
		width: 100%;
		height: 100%;
		display: flex;
		flex-direction: column;
		justify-content: center;
		align-items: center;
		gap: .8rem;
		color: var(--text-soft);
	}
	:global(#loading > .loading) { margin: 0 !important }
	progress {
		width: min(16rem, 100%);
		height: .5rem;
		accent-color: var(--neutral);
	}
</style>
