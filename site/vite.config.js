import { createServer, defineConfig, normalizePath } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { resolve } from 'node:path';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import en from './i18n/en.json' with { type: 'json' };
import { releasesUrl, repositoryUrl } from './downloads.js';

const name = 'nwmpublisher';
const siteUrl = 'https://nwmpublisher.catsniffer.com/';
const socialCard = 'social-card.png';
const { website } = en;
const root = fileURLToPath(new URL('.', import.meta.url));
const image = new URL(socialCard, siteUrl).href;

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

const metadata = [
	{ tag: 'meta', attrs: { name: 'robots', content: 'max-image-preview:large' } },
	{ tag: 'title', children: website.title },
	{ tag: 'meta', attrs: { name: 'description', content: website.description } },
	{ tag: 'link', attrs: { rel: 'canonical', href: siteUrl } },
	{ tag: 'meta', attrs: { property: 'og:type', content: 'website' } },
	{ tag: 'meta', attrs: { property: 'og:url', content: siteUrl } },
	{ tag: 'meta', attrs: { property: 'og:site_name', content: name } },
	{ tag: 'meta', attrs: { property: 'og:title', content: website.title } },
	{ tag: 'meta', attrs: { property: 'og:description', content: website.description } },
	{ tag: 'meta', attrs: { property: 'og:image', content: image } },
	{ tag: 'meta', attrs: { property: 'og:image:type', content: 'image/png' } },
	{ tag: 'meta', attrs: { property: 'og:image:width', content: '1200' } },
	{ tag: 'meta', attrs: { property: 'og:image:height', content: '630' } },
	{ tag: 'meta', attrs: { property: 'og:image:alt', content: website.alt_social_card } },
	{ tag: 'meta', attrs: { name: 'twitter:card', content: 'summary_large_image' } },
	{ tag: 'script', attrs: { type: 'application/ld+json' }, children: JSON.stringify(structuredData).replaceAll('<', '\\u003c') }
].map(tag => ({ ...tag, injectTo: 'head' }));

async function prerender(bundle) {
	const assets = new Map();
	for (const asset of Object.values(bundle)) {
		if (asset.type !== 'asset') continue;
		for (const source of asset.originalFileNames) {
			assets.set(normalizePath(resolve(root, source)), './' + asset.fileName);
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
			{
				name: 'site-render-assets',
				enforce: 'pre',
				load(id) {
					if (assets.has(id)) return 'export default ' + JSON.stringify(assets.get(id));
				}
			}
		]
	});
	try {
		const { default: Site } = await server.ssrLoadModule('/main.js');
		const { render } = await server.ssrLoadModule('svelte/server');
		const { body } = render(Site);
		if (body.includes('/@fs/')) throw new Error('Unresolved asset in rendered site');
		return body;
	} finally {
		await server.close();
	}
}

export default defineConfig({
	root,
	base: './',
	publicDir: false,
	plugins: [
		svelte(),
		{
			name: 'site-metadata',
			async transformIndexHtml(html, { bundle }) {
				if (!bundle) return metadata;
				const body = await prerender(bundle);
				return { html: html.replace('<div id="app"></div>', () => '<div id="app">' + body + '</div>'), tags: metadata };
			},
			generateBundle() {
				this.emitFile({
					type: 'asset',
					fileName: 'sitemap.xml',
					source: `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
	<url><loc>${siteUrl}</loc></url>
</urlset>
`
				});
				this.emitFile({
					type: 'asset',
					fileName: 'robots.txt',
					source: `User-agent: *\nAllow: /\nSitemap: ${siteUrl}sitemap.xml\n`
				});
				this.emitFile({
					type: 'asset',
					fileName: socialCard,
					source: readFileSync(new URL('../public/img/social-card.png', import.meta.url))
				});
			}
		}
	],
	build: { outDir: 'dist', assetsInlineLimit: 0 }
});
