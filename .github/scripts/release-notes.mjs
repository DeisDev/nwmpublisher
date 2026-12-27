import { readFileSync } from 'node:fs';

const version = process.argv[2].replace(/^v/, '');
const sections = readFileSync('CHANGELOG.md', 'utf8').split(/^## /m);
const section = sections.find(text => text.startsWith(`[${version}]`));
if (!section) throw new Error(`Missing CHANGELOG.md section for ${version}`);

const notes = section.split(/\r?\n/).slice(1).join('\n').trim();
if (notes) {
	console.log('## Changelog\n');
	console.log(notes + '\n');
}
console.log('## Installation\n');
