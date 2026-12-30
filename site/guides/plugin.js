import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { normalizePath } from 'vite';
import { guideFile, guideSlugs, listGuides, renderGuide } from './guides.js';

const root = fileURLToPath(new URL('..', import.meta.url));
const listId = 'virtual:guides';
const guidePrefix = 'virtual:guide/';
const pageFile = (slug, file) => normalizePath(resolve(root, 'guides', slug, file));
const pages = new Map(guideSlugs.flatMap(slug => ['index.html', 'main.js'].map(file => [pageFile(slug, file), { slug, file }])));

export const guideInputs = guideSlugs.map(slug => pageFile(slug, 'index.html'));

// Guide pages share the guide list's HTML, one folder deeper.
const pageHtml = () => readFileSync(resolve(root, 'guides/index.html'), 'utf8').replace('../favicon.png', '../../favicon.png');

/** Gives every Markdown file in this folder a page at /guides/<file name>/. */
export function guidesPlugin() {
	return {
		name: 'site-guides',
		enforce: 'pre',
		resolveId(source, importer) {
			if (source === listId || source.startsWith(guidePrefix)) return '\0' + source;
			const candidates = [normalizePath(source), normalizePath(resolve(root, '.' + source))];
			if (importer && source.startsWith('.')) candidates.push(normalizePath(resolve(dirname(importer), source)));
			return candidates.find(id => pages.has(id));
		},
		load(id) {
			if (id === '\0' + listId) {
				guideSlugs.forEach(slug => this.addWatchFile(guideFile(slug)));
				const imports = [];
				const guides = listGuides().map(guide => {
					// The first image doubles as the guide's thumbnail.
					const [image] = renderGuide(guide.slug).images;
					if (!image) return JSON.stringify(guide);
					const name = `image${imports.length}`;
					imports.push(`import ${name} from ${JSON.stringify(normalizePath(image))};`);
					return `{ ...${JSON.stringify(guide)}, image: ${name} }`;
				});
				return `${imports.join('\n')}\nexport default [${guides.join(', ')}];`;
			}
			if (id.startsWith('\0' + guidePrefix)) {
				const slug = id.slice(guidePrefix.length + 1);
				this.addWatchFile(guideFile(slug));
				const { guide, images } = renderGuide(slug);
				const imports = images.map((file, index) => `import image${index} from ${JSON.stringify(normalizePath(file))};`);
				const data = JSON.stringify(guide).replace(/%IMAGE_(\d+)%/g, '" + image$1 + "');
				return `${imports.join('\n')}\nexport default ${data};`;
			}
			const page = pages.get(id);
			if (!page) return;
			if (page.file === 'index.html') return pageHtml();
			return `import { mountPage } from '/mount.js';
import GuidePage from '/guides/GuidePage.svelte';
import guide from '${guidePrefix}${page.slug}';

export const props = { guide };
export default GuidePage;
mountPage(GuidePage, props);
`;
		},
		configureServer(server) {
			server.middlewares.use(async (request, response, next) => {
				const slug = request.url.match(/^\/guides\/([^/?#]+)\/(?:index\.html)?(?:[?#]|$)/)?.[1];
				if (!guideSlugs.includes(slug)) return next();
				try {
					const html = await server.transformIndexHtml(`/guides/${slug}/index.html`, pageHtml());
					response.setHeader('Content-Type', 'text/html');
					response.end(html);
				} catch (error) {
					next(error);
				}
			});
		}
	};
}
