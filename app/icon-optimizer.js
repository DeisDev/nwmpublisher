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

// Use the pinned wrapper's worker directly so cancelling actually stops the encoder.
async function gifsicle(bytes, options, signal) {
	const { default: engine } = await import('gifsicle-wasm-browser');
	signal.throwIfAborted();
	const worker = new Worker(engine.tool.worker());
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
	if (source.size > limit || transform) {
		const bytes = gif && await source.arrayBuffer();
		// Skip full-size passes for large animations. Estimate the starting area from the cropped source.
		if (gif && source.size > 2 * limit && !options.maxEdge) {
			const pixels = sourceWidth * sourceHeight * (2 * limit / source.size);
			const estimate = Math.floor(longest * Math.sqrt(pixels / (width * height)));
			edge = Math.min(edge, Math.max(64, estimate));
		}
		if (gif && !transform && edge === longest) {
			progress(edge);
			output = await gifsicle(bytes, '', signal);
		}
		if (transform || output.size > limit) {
			if (!square && !options.maxEdge) edge = Math.min(edge, gif ? 1024 : 2048);
			let upper = edge;
			let best;
			let refinements = 0;
			for (let attempt = 0; attempt < 9; attempt++) {
				signal.throwIfAborted();
				progress(edge);
				const w = square ? edge : Math.max(1, Math.round(width * edge / longest));
				const h = square ? edge : Math.max(1, Math.round(height * edge / longest));
				if (gif) {
					const region = crop ? `--crop ${crop.x},${crop.y}+${crop.size}x${crop.size}` : '';
					const resize = edge < longest ? `--resize ${w}x${h}` : '';
					const palette = options.colors < 256 ? `--colors ${options.colors}` : '';
					const loss = options.loss ? `--lossy=${options.loss}` : '';
					output = await gifsicle(bytes, `${region} ${resize} ${palette} ${loss}`, signal);
				} else {
					output = await photo(image, w, h, source.type, options.quality, crop);
				}
				if (output.size <= limit) best = { edge, output };
				else upper = edge;

				if (!best) {
					if (edge <= 64) break;
					const scale = Math.min(attempt === 0 ? .99 : .9, .99 * Math.sqrt(limit / output.size));
					edge = Math.max(64, Math.floor(edge * scale));
					continue;
				}
				if (upper - best.edge <= 2 || best.output.size >= limit * (gif ? .85 : .97) || refinements >= (gif ? 1 : 2)) break;
				edge = Math.floor((best.edge + upper) / 2);
				refinements++;
			}
			if (best) output = best.output;
		}
	}
	signal.throwIfAborted();
	if (output.size > limit) throw new Error('icon_no_fit');
	const result = output === source ? image : await loadImage(output);
	return {
		dataUrl: await readUrl(output), size: output.size, width: result.naturalWidth, height: result.naturalHeight,
		file: icon.file, options
	};
}
