import { createServer, defineConfig, normalizePath } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { resolve } from 'node:path';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import en from './i18n/en.json' with { type: 'json' };
import { releasesUrl, repositoryUrl } from './downloads.js';
import { guideCard, listGuides } from './guides/guides.js';
import { guideInputs, guidesPlugin } from './guides/plugin.js';

const name = 'nwmpublisher';
const siteUrl = 'https://nwmpublisher.catsniffer.com/';
const socialCard = 'social-card.png';
const { website } = en;
const root = fileURLToPath(new URL('.', import.meta.url));
const image = new URL(socialCard, siteUrl).href;
// IndexNow keys are public: search engines read this one from the site root. pages.yml submits with the same key.
const indexNowKey = '269f77ed93524a3bbd545ea4189af0e2';

const structuredData = [
	{ '@context': 'https://schema.org', '@type': 'WebSite', name, url: siteUrl, inLanguage: 'en', mainEntity: { '@id': siteUrl + '#app' } },
	{
		'@context': 'https://schema.org',
		'@type': 'SoftwareApplication',
		'@id': siteUrl + '#app',
		image,
		isAccessibleForFree: true,
		sameAs: repositoryUrl,
		name,
		description: website.description,
		url: siteUrl,
		applicationCategory: 'UtilitiesApplication',
		operatingSystem: ['Windows', 'macOS', 'Linux'],
		offers: { '@type': 'Offer', price: 0, url: releasesUrl },
		downloadUrl: releasesUrl,
		isBasedOn: 'https://github.com/WilliamVenner/gmpublisher'
	}
];

const guides = listGuides();
const guidesUrl = siteUrl + 'guides/';
const breadcrumbs = (...items) => ({
	'@context': 'https://schema.org',
	'@type': 'BreadcrumbList',
	itemListElement: items.map(([name, item], index) => ({ '@type': 'ListItem', position: index + 1, name, item }))
});

const pages = [
	{
		path: '',
		// Set this when the home page's content changes, not on every build.
		updated: '2026-12-31',
		title: website.title,
		description: website.description,
		image,
		imageAlt: website.alt_social_card,
		structuredData
	},
	{
		path: 'guides/',
		updated: guides.map(guide => guide.updated).sort().at(-1),
		title: website.guides_title,
		description: website.guides_description,
		image,
		imageAlt: website.alt_social_card,
		structuredData: [breadcrumbs([name, siteUrl], [website.guides, guidesUrl])]
	},
	...guides.map(guide => {
		const url = guidesUrl + guide.slug + '/';
		const card = guideCard(guide.slug);
		const guideImage = card ? url + socialCard : image;
		return {
			path: `guides/${guide.slug}/`,
			updated: guide.updated,
			published: guide.published,
			authors: guide.authors,
			title: `${guide.title} | ${name}`,
			socialTitle: guide.title,
			description: guide.description,
			card,
			image: guideImage,
			imageAlt: card ? guide.title : website.alt_social_card,
			structuredData: [
				{
					'@context': 'https://schema.org',
					'@type': 'TechArticle',
					headline: guide.title,
					description: guide.description,
					url,
					image: guideImage,
					inLanguage: 'en',
					datePublished: guide.published,
					dateModified: guide.updated,
					author: guide.authors.map(author => ({ '@type': 'Person', name: author, url: 'https://github.com/' + author }))
				},
				breadcrumbs([name, siteUrl], [website.guides, guidesUrl], [guide.title, url])
			]
		};
	})
];

function pageMetadata(page) {
	const url = siteUrl + page.path;
	return [
		{ tag: 'meta', attrs: { name: 'robots', content: 'max-image-preview:large' } },
		{ tag: 'title', children: page.title },
		{ tag: 'meta', attrs: { name: 'description', content: page.description } },
		{ tag: 'link', attrs: { rel: 'canonical', href: url } },
		{ tag: 'meta', attrs: { property: 'og:type', content: page.published ? 'article' : 'website' } },
		{ tag: 'meta', attrs: { property: 'og:url', content: url } },
		{ tag: 'meta', attrs: { property: 'og:site_name', content: name } },
		{ tag: 'meta', attrs: { property: 'og:title', content: page.socialTitle ?? page.title } },
		{ tag: 'meta', attrs: { property: 'og:description', content: page.description } },
		{ tag: 'meta', attrs: { property: 'og:image', content: page.image } },
		{ tag: 'meta', attrs: { property: 'og:image:type', content: 'image/png' } },
		{ tag: 'meta', attrs: { property: 'og:image:width', content: '1200' } },
		{ tag: 'meta', attrs: { property: 'og:image:height', content: '630' } },
		{ tag: 'meta', attrs: { property: 'og:image:alt', content: page.imageAlt } },
		...(page.published ? [
			{ tag: 'meta', attrs: { name: 'author', content: page.authors.join(', ') } },
			{ tag: 'meta', attrs: { property: 'article:published_time', content: page.published } },
			{ tag: 'meta', attrs: { property: 'article:modified_time', content: page.updated } }
		] : []),
		{ tag: 'meta', attrs: { name: 'twitter:card', content: 'summary_large_image' } },
		{ tag: 'script', attrs: { type: 'application/ld+json' }, children: JSON.stringify(page.structuredData).replaceAll('<', '\\u003c') }
	].map(tag => ({ ...tag, injectTo: 'head' }));
}

const siteRoot = '%SITE_ROOT%/';

async function createRenderer(bundle) {
	const assets = new Map();
	for (const asset of Object.values(bundle)) {
		if (asset.type !== 'asset') continue;
		for (const source of asset.originalFileNames) {
			assets.set(normalizePath(resolve(root, source)), siteRoot + asset.fileName);
		}
	}
	const server = await createServer({
		root,
		configFile: false,
		mode: 'production',
		publicDir: false,
		server: { middlewareMode: true, hmr: false, watch: null },
		optimizeDeps: { noDiscovery: true },
		plugins: [
			svelte(),
			guidesPlugin(),
			{
				name: 'site-render-assets',
				enforce: 'pre',
				load(id) {
					if (assets.has(id)) return 'export default ' + JSON.stringify(assets.get(id));
				}
			}
		]
	});
	return {
		async render(page) {
			const { default: Page, props } = await server.ssrLoadModule(`/${page.path}main.js`);
			const { render } = await server.ssrLoadModule('svelte/server');
			const { body } = render(Page, { props });
			if (body.includes('/@fs/')) throw new Error(`Unresolved asset in ${page.path || 'the home page'}`);
			return body.replaceAll(siteRoot, '../'.repeat(page.path.split('/').length - 1) || './');
		},
		close: () => server.close()
	};
}

let renderer;

export default defineConfig({
	root,
	base: './',
	publicDir: false,
	plugins: [
		svelte(),
		guidesPlugin(),
		{
			name: 'site-metadata',
			async transformIndexHtml(html, { bundle, path }) {
				const page = pages.find(page => path === `/${page.path}index.html`);
				if (!page && bundle) throw new Error(`No metadata for ${path}`);
				if (!page) return;
				const metadata = pageMetadata(page);
				if (!bundle) return metadata;
				renderer ??= createRenderer(bundle);
				const body = await (await renderer).render(page);
				return { html: html.replace('<div id="app"></div>', () => '<div id="app">' + body + '</div>'), tags: metadata };
			},
			async closeBundle() {
				await (await renderer)?.close();
				renderer = undefined;
			},
			generateBundle() {
				for (const { path, card } of pages) {
					if (card) this.emitFile({ type: 'asset', fileName: path + socialCard, source: readFileSync(card) });
				}
				this.emitFile({
					type: 'asset',
					fileName: 'sitemap.xml',
					source: `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${pages.map(page => `	<url><loc>${siteUrl}${page.path}</loc><lastmod>${page.updated}</lastmod></url>`).join('\n')}
</urlset>
`
				});
				this.emitFile({
					type: 'asset',
					fileName: 'robots.txt',
					source: `User-agent: *\nAllow: /\nSitemap: ${siteUrl}sitemap.xml\n`
				});
				this.emitFile({ type: 'asset', fileName: `${indexNowKey}.txt`, source: indexNowKey });
				this.emitFile({
					type: 'asset',
					fileName: socialCard,
					source: readFileSync(new URL('../public/img/social-card.png', import.meta.url))
				});
			}
		}
	],
	build: {
		outDir: 'dist',
		assetsInlineLimit: 0,
		rolldownOptions: {
			input: [resolve(root, 'index.html'), resolve(root, 'guides/index.html'), ...guideInputs],
			// Google wants a favicon address that does not change between builds.
			output: { assetFileNames: ({ names }) => names.includes('favicon.png') ? 'favicon.png' : 'assets/[name]-[hash][extname]' }
		}
	}
});
