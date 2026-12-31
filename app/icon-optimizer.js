// Keep the encoded preview and the upload identical. Never write to the source.
export const ICON_LIMIT = 1024 * 1024;
export const defaults = { maxEdge: 0, target: 1024, colors: 256, loss: 40, quality: 92, square: false, crop: null };

function readUrl(blob) {
	return new Promise((resolve, reject) => {
		const reader = new FileReader();
		reader.onload = () => resolve(reader.result);
		reader.onerror = () => reject(reader.error);
		reader.readAsDataURL(blob);
	});
}

async function loadImage(blob) {
	const image = new Image();
	image.src = URL.createObjectURL(blob);
	try {
		await image.decode();
		if (!image.naturalWidth || !image.naturalHeight || image.naturalWidth * image.naturalHeight > 40000000) {
			throw new Error('icon_source_large');
		}
		return image;
	} finally {
		URL.revokeObjectURL(image.src);
	}
}

let workerUrl;

// Use the pinned wrapper's worker directly so cancelling actually stops the encoder.
async function gifsicle(bytes, options, signal) {
	const { default: engine } = await import('gifsicle-wasm-browser');
	signal.throwIfAborted();
	// The wrapper's worker never replies if its engine fails to load, so report that as a failure.
	workerUrl ??= URL.createObjectURL(new Blob(
		['self.addEventListener("unhandledrejection", () => postMessage(null));', engine.tool.workerLocalUrl],
		{ type: 'text/javascript' }
	));
	const worker = new Worker(workerUrl);
	let abort, timer;
	try {
		return await new Promise((resolve, reject) => {
			abort = () => reject(signal.reason);
			signal.addEventListener('abort', abort);
			timer = setTimeout(() => reject(new Error('icon_timeout')), 45000);
			worker.onerror = () => reject(new Error('icon_failed'));
			worker.onmessage = ({ data }) => {
				const file = data?.[0]?.file;
				if (!file?.byteLength) return reject(new Error('icon_failed'));
				resolve(new Blob([file], { type: 'image/gif' }));
			};
			worker.postMessage({
				data: [{ name: 'input.gif', file: bytes }],
				command: [`-O2 --no-comments ${options} input.gif -o /out/icon.gif`]
			});
		});
	} finally {
		clearTimeout(timer);
		signal.removeEventListener('abort', abort);
		worker.terminate();
	}
}

// Encode every candidate at once, largest first. Stop those that can no longer be the largest that fits.
async function largestFit(candidates, encode, limit, signal) {
	const controllers = candidates.map(() => new AbortController());
	const stop = () => controllers.forEach(controller => controller.abort(signal.reason));
	signal.addEventListener('abort', stop);
	let best = -1, failed = -1, output;
	try {
		await Promise.all(candidates.map(async (candidate, i) => {
			let encoded;
			try {
				encoded = await encode(candidate, controllers[i].signal);
			} catch (error) {
				if (controllers[i].signal.aborted && !signal.aborted) return;
				throw error;
			}
			if (controllers[i].signal.aborted) return;
			if (encoded.size <= limit) {
				best = i;
				output = encoded;
				controllers.slice(i + 1).forEach(controller => controller.abort());
			} else {
				failed = Math.max(failed, i);
				controllers.slice(0, i).forEach(controller => controller.abort());
			}
		}));
	} finally {
		stop();
		signal.removeEventListener('abort', stop);
	}
	signal.throwIfAborted();
	return { best: candidates[best], output, failed: candidates[failed] };
}

// Edge lengths from high to low, evenly spaced by ratio.
function ladder(high, low, count) {
	const edges = Array.from({ length: count }, (_, i) => Math.round(high * (low / high) ** (i / Math.max(1, count - 1))));
	return [...new Set(edges)];
}

async function fitGif(bytes, width, height, options, limit, density, lossless, signal, progress) {
	const { crop } = options;
	const longest = Math.max(width, height);
	const cap = Math.min(longest, options.maxEdge || 1024);
	const floor = Math.min(64, cap);
	// Each worker holds several copies of the source.
	const workers = Math.max(2, Math.min(8, Math.floor((navigator.hardwareConcurrency || 4) / 2), Math.floor(128 * ICON_LIMIT / bytes.byteLength)));
	const encode = ({ edge, lossless }, signal) => {
		if (lossless) return gifsicle(bytes, '', signal);
		const w = Math.max(1, Math.round(width * edge / longest));
		const h = Math.max(1, Math.round(height * edge / longest));
		const region = crop ? `--crop ${crop.x},${crop.y}+${crop.size}x${crop.size}` : '';
		const resize = edge < longest ? `--resize ${w}x${h}` : '';
		const palette = options.colors < 256 ? `--colors ${options.colors}` : '';
		const loss = options.loss ? `--lossy=${options.loss}` : '';
		return gifsicle(bytes, `${region} ${resize} ${palette} ${loss}`, signal);
	};
	// Assume at best half the source's bytes per pixel, and search down from there.
	const estimate = Math.floor(longest * Math.sqrt(2 * limit / (density * width * height)));
	const high = Math.max(floor, Math.min(cap, estimate));
	const likely = density * width * height * (cap / longest) ** 2 <= limit;
	let edges = likely ? [cap] : ladder(high, Math.max(floor, Math.floor(high / 2)), workers);
	let best, upper;
	/** @type {Blob | undefined} */
	let output;
	let refined = false;
	while (edges.length) {
		progress(edges[0]);
		/** @type {{ edge: number, lossless?: boolean }[]} */
		const candidates = edges.map(edge => ({ edge }));
		if (lossless && edges[0] === cap && bytes.byteLength <= 2 * limit) candidates.unshift({ edge: longest, lossless });
		const round = await largestFit(candidates, encode, limit, signal);
		if (round.best) ({ best, output } = round);
		if (round.failed) upper = round.failed.edge;
		if (!best) {
			const next = Math.floor(upper * .9);
			edges = upper > floor ? ladder(Math.max(floor, next), Math.max(floor, Math.floor(next / 2)), workers) : [];
		} else if (output.size >= limit * .75) {
			break;
		} else if (!upper && best.edge < cap) {
			const top = Math.min(cap, Math.ceil(best.edge * 1.1 * Math.sqrt(limit / output.size)));
			edges = ladder(top, best.edge, workers + 1).slice(0, -1);
		} else if (upper - best.edge > 2 && !refined) {
			refined = true;
			edges = ladder(upper, best.edge, workers + 2).filter(edge => edge < upper && edge > best.edge);
		} else break;
	}
	return output;
}

function photo(image, width, height, type, quality, crop) {
	const canvas = document.createElement('canvas');
	canvas.width = width;
	canvas.height = height;
	const ctx = canvas.getContext('2d');
	ctx.imageSmoothingQuality = 'high';
	if (crop) ctx.drawImage(image, crop.x, crop.y, crop.size, crop.size, 0, 0, width, height);
	else ctx.drawImage(image, 0, 0, width, height);
	return new Promise((resolve, reject) => canvas.toBlob(blob => {
		canvas.width = canvas.height = 0;
		if (blob?.size && blob.type === type) resolve(blob);
		else reject(new Error('icon_failed'));
	}, type, quality / 100));
}

export async function readIcon(file, signal) {
	if (file.size > 32 * ICON_LIMIT) throw new Error('icon_source_large');
	const extension = file.name.split('.').pop().toLowerCase();
	const type = { gif: 'image/gif', jpg: 'image/jpeg', jpeg: 'image/jpeg', png: 'image/png' }[extension];
	if (typeof type !== 'string') throw new Error('icon_failed');
	const source = file.slice(0, file.size, type);
	const header = new Uint8Array(await source.slice(0, 8).arrayBuffer());
	const signature = {
		'image/gif': [71, 73, 70, 56],
		'image/png': [137, 80, 78, 71, 13, 10, 26, 10],
		'image/jpeg': [255, 216, 255]
	}[type];
	if (!signature.every((value, i) => header[i] === value)) throw new Error('icon_failed');
	signal.throwIfAborted();
	const image = await loadImage(source);
	signal.throwIfAborted();
	const { naturalWidth: sourceWidth, naturalHeight: sourceHeight } = image;
	const gif = type === 'image/gif';
	const jpeg = type === 'image/jpeg';
	const canSquare = !gif && (sourceWidth < 512 || sourceHeight < 512 || sourceWidth !== sourceHeight);
	return { file, source, image, sourceWidth, sourceHeight, gif, jpeg, canSquare };
}

const SCREENSHOT_EDGES = [2560, 1920, 1600, 1280, 960];

/** Makes a screenshot small enough for Steam, keeping it as large and sharp as fits. */
export async function shrinkImage(file, signal) {
	const { source, image, sourceWidth, sourceHeight, gif } = await readIcon(file, signal);
	const done = async output => ({ dataUrl: await readUrl(output), size: output.size, originalSize: file.size });
	if (source.size < ICON_LIMIT) return done(source);
	// Shrinking a GIF this way would lose its animation.
	if (gif) throw new Error('media_gif_large');
	const longest = Math.max(sourceWidth, sourceHeight);
	for (const edge of [longest, ...SCREENSHOT_EDGES.filter(edge => edge < longest)]) {
		for (const quality of [92, 85, 78]) {
			signal.throwIfAborted();
			const output = await photo(image, Math.max(1, Math.round(sourceWidth * edge / longest)), Math.max(1, Math.round(sourceHeight * edge / longest)), 'image/jpeg', quality);
			if (output.size < ICON_LIMIT) return done(output);
		}
	}
	throw new Error('icon_failed');
}

export async function optimizeIcon(icon, options, signal, progress) {
	const { source, image, sourceWidth, sourceHeight, gif, jpeg, canSquare } = icon;
	const { crop } = options;
	const width = crop ? crop.size : sourceWidth;
	const height = crop ? crop.size : sourceHeight;
	const square = !crop && canSquare && options.square;
	const limit = Math.min(ICON_LIMIT, options.target * 1024);
	const longest = Math.max(width, height);
	const custom = gif ? options.colors !== 256 || options.loss !== defaults.loss : jpeg && options.quality !== defaults.quality;
	let edge = square ? 512 : Math.min(longest, options.maxEdge || longest);
	let output = source;
	const transform = crop || edge < longest || square || custom;
	if (gif && (source.size > limit || transform)) {
		const density = source.size / (sourceWidth * sourceHeight);
		output = await fitGif(await source.arrayBuffer(), width, height, options, limit, density, !transform, signal, progress);
	} else if (source.size > limit || transform) {
		if (!square && !options.maxEdge) edge = Math.min(edge, 2048);
		let upper = edge;
		let best;
		let refinements = 0;
		for (let attempt = 0; attempt < 9; attempt++) {
			signal.throwIfAborted();
			progress(edge);
			const w = square ? edge : Math.max(1, Math.round(width * edge / longest));
			const h = square ? edge : Math.max(1, Math.round(height * edge / longest));
			output = await photo(image, w, h, source.type, options.quality, crop);
			if (output.size <= limit) best = { edge, output };
			else upper = edge;

			if (!best) {
				if (edge <= 64) break;
				const scale = Math.min(attempt === 0 ? .99 : .9, .99 * Math.sqrt(limit / output.size));
				edge = Math.max(64, Math.floor(edge * scale));
				continue;
			}
			if (upper - best.edge <= 2 || best.output.size >= limit * .97 || refinements >= 2) break;
			edge = Math.floor((best.edge + upper) / 2);
			refinements++;
		}
		if (best) output = best.output;
	}
	signal.throwIfAborted();
	if (!output || output.size > limit) throw new Error('icon_no_fit');
	const result = output === source ? image : await loadImage(output);
	return {
		dataUrl: await readUrl(output), size: output.size, width: result.naturalWidth, height: result.naturalHeight,
		file: icon.file, options
	};
}
