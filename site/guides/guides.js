import { readdirSync, readFileSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Marked } from 'marked';

const folder = fileURLToPath(new URL('.', import.meta.url));
const fields = ['title', 'description', 'authors', 'published', 'updated'];

export const guideSlugs = readdirSync(folder).filter(file => file.endsWith('.md')).map(file => file.slice(0, -3));
export const guideFile = slug => resolve(folder, slug + '.md');

/** The guide's link preview image, a 1200 by 630 PNG with the same name as the guide, or null. */
export function guideCard(slug) {
	const file = resolve(folder, slug + '.png');
	return existsSync(file) ? file : null;
}

function readGuide(slug) {
	const match = readFileSync(guideFile(slug), 'utf8').replaceAll('\r\n', '\n').match(/^---\n([\s\S]*?)\n---\n([\s\S]*)$/);
	if (!match) throw new Error(`${slug}.md must start with its details between --- lines`);
	const details = Object.fromEntries(match[1].split('\n').map(line => {
		const split = line.indexOf(':');
		return [line.slice(0, split).trim(), line.slice(split + 1).trim()];
	}));
	for (const field of fields) {
		if (!details[field]) throw new Error(`${slug}.md has no ${field}`);
	}
	for (const field of ['published', 'updated']) {
		if (!/^\d{4}-\d{2}-\d{2}$/.test(details[field])) throw new Error(`${slug}.md needs a ${field} date such as 2026-12-30`);
	}
	const authors = details.authors.split(',').map(author => author.trim());
	for (const author of authors) {
		if (!/^[a-z\d](?:-?[a-z\d]){0,38}$/i.test(author)) throw new Error(`${slug}.md needs GitHub usernames as authors, separated by commas: ${author}`);
	}
	return { details: { slug, ...Object.fromEntries(fields.map(field => [field, details[field]])), authors }, markdown: match[2] };
}

/** Every guide's details, newest first. */
export function listGuides() {
	return guideSlugs.map(slug => readGuide(slug).details)
		.sort((a, b) => b.published.localeCompare(a.published) || a.title.localeCompare(b.title));
}

function webpSize(file) {
	const data = readFileSync(file);
	const type = data.toString('latin1', 12, 16);
	if (type === 'VP8X') return [data.readUIntLE(24, 3) + 1, data.readUIntLE(27, 3) + 1];
	if (type === 'VP8 ') return [data.readUInt16LE(26) & 0x3fff, data.readUInt16LE(28) & 0x3fff];
	if (type === 'VP8L') return [(data.readUInt32LE(21) & 0x3fff) + 1, ((data.readUInt32LE(21) >> 14) & 0x3fff) + 1];
	throw new Error(`${file} is not a WebP image`);
}

const escape = text => text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;');

/** Turns a guide into its details, its headings, and parts that are either HTML or a code block. Images become `%IMAGE_n%`. */
export function renderGuide(slug) {
	const { details, markdown } = readGuide(slug);
	const headings = [];
	const images = [];
	const marked = new Marked({
		renderer: {
			html({ text }) {
				throw new Error(`${slug}.md contains HTML, which guides don't support: ${text.trim()}`);
			},
			heading({ tokens, depth, text }) {
				const content = this.parser.parseInline(tokens);
				if (depth === 1) throw new Error(`${slug}.md must use ## for headings; the title is the page's only #`);
				if (depth > 2) return `<h${depth}>${content}</h${depth}>\n`;
				const id = text.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '-').replace(/^-|-$/g, '');
				headings.push({ id, html: content });
				return `<h2 id="${id}">${content}</h2>\n`;
			},
			image({ href, text }) {
				if (!text) throw new Error(`${slug}.md has an image without a description: ${href}`);
				const file = resolve(folder, href);
				const [width, height] = webpSize(file);
				const source = `%IMAGE_${images.push(file) - 1}%`;
				return `<a class="guide-image" href="${source}" target="_blank"><img src="${source}" alt="${escape(text)}" width="${width}" height="${height}" loading="lazy"/></a>`;
			},
			table({ header, rows }) {
				const row = (cells, tag) => `<tr>${cells.map(cell => `<${tag}>${this.parser.parseInline(cell.tokens)}</${tag}>`).join('')}</tr>`;
				return `<div class="guide-table"><table><thead>${row(header, 'th')}</thead><tbody>${rows.map(cells => row(cells, 'td')).join('')}</tbody></table></div>\n`;
			}
		}
	});
	const parts = [];
	for (const token of marked.lexer(markdown)) {
		if (token.type === 'code') {
			parts.push({ code: token.text, copyable: Boolean(token.lang) && token.lang !== 'text' });
			continue;
		}
		const html = marked.parser([token]);
		if (parts.at(-1)?.html) parts.at(-1).html += html;
		else if (html) parts.push({ html });
	}
	return { guide: { ...details, headings, parts }, images };
}
