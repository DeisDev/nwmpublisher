// Usage: node update-metadata.mjs <packages folder> <app name> <version>
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [folder, app, version] = process.argv.slice(2);
const { NWMPUBLISHER_UPDATE_PUBLIC_KEY: publicKey, TAURI_SIGNING_PRIVATE_KEY, TAURI_SIGNING_PRIVATE_KEY_PASSWORD } = process.env;
if (!folder || !app || !version) throw new Error('Missing arguments');
if (!publicKey || !TAURI_SIGNING_PRIVATE_KEY || !TAURI_SIGNING_PRIVATE_KEY_PASSWORD) {
	throw new Error('Missing updater public key or signing secrets');
}

function updatePackage(suffix) {
	const names = readdirSync(folder).filter(name => name.startsWith(`${app}_`) && name.endsWith(suffix));
	if (names.length !== 1) throw new Error(`Expected one ${suffix} package, found ${names.length}`);
	const bytes = readFileSync(join(folder, names[0]));
	return { name: names[0], size: bytes.length, sha256: createHash('sha256').update(bytes).digest('hex') };
}

// Minisign files hold the key ID in bytes 2 to 10 of their second line.
function keyId(encoded) {
	const line = Buffer.from(encoded, 'base64').toString().split('\n')[1];
	return Buffer.from(line, 'base64').toString('hex', 2, 10);
}

function sign(text) {
	const file = join(mkdtempSync(join(tmpdir(), 'update-metadata-')), 'manifest.json');
	writeFileSync(file, text);
	execFileSync(process.execPath, ['node_modules/@tauri-apps/cli/tauri.js', 'signer', 'sign', file], { stdio: ['ignore', 'ignore', 'inherit'] });
	const signature = readFileSync(`${file}.sig`, 'utf8').trim();
	if (keyId(signature) !== keyId(publicKey)) throw new Error('The signing key does not match the updater public key');
	return signature;
}

const manifest = JSON.stringify({
	app,
	version,
	packages: {
		'windows-msi': updatePackage('.msi'),
		'windows-portable': updatePackage('_x64_portable.zip'),
		'linux-appimage': updatePackage('.AppImage')
	}
});
writeFileSync(join(folder, 'update.json'), JSON.stringify({ signature: sign(manifest), manifest }));
