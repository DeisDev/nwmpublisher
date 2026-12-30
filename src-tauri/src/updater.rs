use crate::{base64, http, transactions::snapshots, APP_NAME, APP_VERSION, NIGHTLY_VERSION};
use anyhow::{ensure, Context, Result};
use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
	collections::HashMap,
	fs::File,
	io::{Read, Write},
	sync::atomic::{AtomicU8, Ordering::SeqCst},
	time::Duration,
};
use tauri::ipc::Channel;

#[cfg_attr(windows, path = "updater/windows.rs")]
#[cfg_attr(target_os = "linux", path = "updater/appimage.rs")]
mod platform;
use platform::Installation;

const KEY: Option<&str> = option_env!("NWMPUBLISHER_UPDATE_PUBLIC_KEY");
const RELEASES: &str = "https://github.com/DeisDev/nwmpublisher/releases/download";
const IDLE: u8 = 0;
const DOWNLOADING: u8 = 1;
const CANCELLED: u8 = 2;
const INSTALLING: u8 = 3;
static STATE: AtomicU8 = AtomicU8::new(IDLE);

#[derive(Debug, thiserror::Error)]
#[error("Active jobs prevent updating")]
struct Busy;

/// `update.json`: the signature covers the exact text of `manifest`.
#[derive(Deserialize)]
struct SignedManifest {
	signature: String,
	manifest: String,
}

#[derive(Deserialize)]
struct Manifest {
	app: String,
	version: String,
	packages: HashMap<String, Package>,
}

#[derive(Deserialize)]
pub struct Package {
	name: String,
	size: u64,
	sha256: String,
}

pub fn enabled() -> bool {
	if cfg!(debug_assertions) || KEY.is_none_or(|key| key.trim().is_empty()) {
		return false;
	}
	match Installation::current() {
		Ok(_) => true,
		Err(error) => {
			wprintln!("Using manual updates because this copy cannot update itself: {error:#}");
			false
		}
	}
}

/// The package type of this copy, or only the platform when it cannot update itself.
pub fn package() -> &'static str {
	Installation::current().map_or(std::env::consts::OS, |installation| installation.package())
}

fn newer(current: &str, candidate: &str, nightly: bool) -> bool {
	let parse = |version: &str| {
		version.split('.').map(|part| {
			let n = part.parse::<u32>().ok()?;
			(n.to_string() == part).then_some(n)
		}).collect::<Option<Vec<_>>>()
	};
	let (Some(old), Some(new)) = (parse(current), parse(candidate)) else { return false };
	let parts = if nightly { 4 } else { 3 };
	old.len() == parts && new.len() == parts && new > old
}

fn verify(key: &str, signature: &str, bytes: &[u8]) -> Result<()> {
	let key = PublicKey::decode(&String::from_utf8(base64::decode(key.trim())?)?)?;
	let signature = Signature::decode(&String::from_utf8(base64::decode(signature.trim())?)?)?;
	key.verify(bytes, &signature, false)?;
	Ok(())
}

fn read_manifest(key: &str, bytes: &[u8], app: &str, version: &str) -> Result<Manifest> {
	let signed: SignedManifest = serde_json::from_slice(bytes)?;
	verify(key, &signed.signature, signed.manifest.as_bytes())?;
	let manifest: Manifest = serde_json::from_str(&signed.manifest)?;
	ensure!(manifest.app == app && manifest.version == version, "Release changed. Check for updates again.");
	Ok(manifest)
}

fn check_cancelled() -> Result<()> {
	ensure!(STATE.load(SeqCst) == DOWNLOADING, "Cancelled");
	Ok(())
}

fn download(agent: &ureq::Agent, root: &str, package: &Package, out: &mut File, progress: &Channel<u8>) -> Result<()> {
	ensure!(package.size > 0 && package.size <= 512 * 1024 * 1024, "Invalid package size");
	ensure!(package.name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b)), "Invalid package name");
	check_cancelled()?;
	let mut response = agent.get(format!("{root}/{}", package.name)).call()?;
	copy_verified(response.body_mut().as_reader(), package, out, progress)
}

fn copy_verified(mut input: impl Read, package: &Package, out: &mut File, progress: &Channel<u8>) -> Result<()> {
	let mut hash = Sha256::new();
	let mut buffer = vec![0; 128 * 1024];
	let mut downloaded = 0;
	let mut last = 0;
	loop {
		check_cancelled()?;
		let count = input.read(&mut buffer)?;
		if count == 0 { break; }
		downloaded += count as u64;
		ensure!(downloaded <= package.size, "Package too large");
		out.write_all(&buffer[..count])?;
		hash.update(&buffer[..count]);
		let percent = (100 * downloaded / package.size) as u8;
		if percent != last {
			progress.send(percent)?;
			last = percent;
		}
	}
	ensure!(downloaded == package.size && hex::encode(hash.finalize()) == package.sha256, "Package verification failed");
	out.sync_all()?;
	Ok(())
}

fn prepare(tag: &str, progress: Channel<u8>) -> Result<()> {
	ensure!(!cfg!(debug_assertions), "Updates disabled in development builds");
	let key = KEY.context("Missing update key")?;
	let nightly = NIGHTLY_VERSION.is_some();
	let version = if nightly { tag } else { tag.strip_prefix('v').unwrap_or(tag) };
	ensure!(newer(NIGHTLY_VERSION.unwrap_or(APP_VERSION), version, nightly), "Invalid update version");
	ensure!(!snapshots::has_active_jobs(), Busy);
	let installation = Installation::current()?;
	let root = format!("{RELEASES}/{}", if nightly { "nightly" } else { tag });
	let agent = http::agent(Duration::from_secs(300));
	check_cancelled()?;
	let bytes = agent.get(format!("{root}/update.json")).call()?.body_mut().with_config().limit(65536).read_to_vec()?;
	let manifest = read_manifest(key, &bytes, APP_NAME, version)?;
	let package = manifest.packages.get(installation.package()).context("No update for this package type")?;
	let staged = installation.stage(package, |package, out| download(&agent, &root, package, out, &progress))?;
	ensure!(Installation::current()? == installation, "Installation changed");
	ensure!(!snapshots::has_active_jobs(), Busy);
	ensure!(STATE.compare_exchange(DOWNLOADING, INSTALLING, SeqCst, SeqCst).is_ok(), "Cancelled");
	installation.install(staged)
}

#[tauri::command]
pub fn cancel_update() -> bool {
	STATE.compare_exchange(DOWNLOADING, CANCELLED, SeqCst, SeqCst).is_ok()
}

#[tauri::command]
pub async fn install_update(app: tauri::AppHandle, version: String, progress: Channel<u8>) -> Result<(), String> {
	STATE.compare_exchange(IDLE, DOWNLOADING, SeqCst, SeqCst).map_err(|_| "update_busy")?;
	let result = tauri::async_runtime::spawn_blocking(move || prepare(&version, progress)).await;
	match result.map_err(anyhow::Error::from).and_then(|result| result) {
		Ok(()) => app.exit(0),
		Err(error) => {
			if STATE.swap(IDLE, SeqCst) != CANCELLED {
				eprintln!("Update failed: {error:#}");
				return Err(if error.is::<Busy>() { "update_busy" } else { "update_failed" }.into());
			}
		}
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_newer_versions_in_the_same_channel_are_accepted() {
		assert!(newer("3.9.2", "3.10.0", false));
		assert!(newer("3.9.2.9", "3.9.2.10", true));
		for candidate in ["3.9.2", "3.9.1", "3.9.2.10", "4.0.0/other", "4.00.0"] {
			assert!(!newer("3.9.2", candidate, false));
		}
		assert!(!newer("3.9.2.9", "3.10.0", true));
	}

	#[test]
	fn verifies_tauri_cli_signature_before_accepting_metadata() {
		let key = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEIzMkQ5NEY0RjkyRDg0NzAKUldSd2hDMzU5SlF0czdIZ0RpUVVmc3R0Vi9HZzNGUWs0bllnUzE3WHVRYkhHcEpSWlQ0NGxXRVMK";
		let signature = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVSd2hDMzU5SlF0czk4RHVzNHRPdG5xeEFMU1A2S2hSNVlZcEpFZ2J1bHJNWGN2YXd2QmQxbkJlajBWSUZMaHNlNWtuRVZZU3hUaDY4TDhZTlBrdU9jK0NySjdIQS9XdUF3PQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4NDA3NzQ3CWZpbGU6MGEwMWZiYWYtZDM0OC00NDA5LTlmMjktZDNjZjNjNmQ4YTU4Lmpzb24KOGlsUHgxREFrNnJmaG04S2Rrc09hdE9ZS3BMUGh2M2pUelBWbTZCeHVOZml6UkJwK2JzcFNGeTBMU3dZb3ZkOUhlbS92a0dYUGtGN3d4SnVnZW1zQkE9PQo=";
		verify(key, signature, br#"{"version":"3.10.0"}"#).unwrap();
		assert!(verify(key, signature, br#"{"version":"3.10.1"}"#).is_err());
		assert!(verify(key, "invalid", b"").is_err());
	}

	#[test]
	fn reads_only_signed_manifests_for_the_requested_version() {
		let key = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDBBMzUyQzY5NTc1NDZDMTkKUldRWmJGUlhhU3cxQ28wUCs0OWhHSmN6aHJ5U0JjSmU0MC92Rks0WndINFh4VVJ2UHp4c0F2ZksK";
		let signature = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVRWmJGUlhhU3cxQ3ZobUlJeUhQVnIveXZwK1lZdTJudk8wSzlwdDhUZnQyc3M4NWJFbG05dHRjL2MvOUtseEVEVlg4NWVPSFVEZDI4ZVMwVUtYNWFHTHY2aFlPTEdqekF3PQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4NTMwMDY5CWZpbGU6ZnguanNvbgpjUmFSeVVyalN3dHJQUm5rVDVnM1QvdU1TdTl6RWRGdndZWkt2UjQ2S3AxcVJmZDhIa2tkMDZaNEp0RGxrU2VZSzNhWklyMlR6bEdFZmVnT3o1dE1Cdz09Cg==";
		let manifest = r#"{"app":"nwmpublisher","version":"3.11.0","packages":{"linux-appimage":{"name":"a.AppImage","size":3,"sha256":"00"}}}"#;
		let file = |manifest: &str| serde_json::to_vec(&serde_json::json!({ "signature": signature, "manifest": manifest })).unwrap();
		assert_eq!(read_manifest(key, &file(manifest), "nwmpublisher", "3.11.0").unwrap().packages["linux-appimage"].size, 3);
		assert!(read_manifest(key, &file(manifest), "nwmpublisher", "3.12.0").is_err());
		assert!(read_manifest(key, &file(manifest), "nwmpublisher-nightly", "3.11.0").is_err());
		assert!(read_manifest(key, &file(&manifest.replace("a.AppImage", "b.AppImage")), "nwmpublisher", "3.11.0").is_err());
	}

	#[test]
	fn rejects_corrupt_truncated_oversized_and_cancelled_downloads() {
		let package = Package { name: "test.msi".into(), size: 3, sha256: hex::encode(Sha256::digest(b"abc")) };
		let channel = Channel::new(|_| Ok(()));
		let copy = |input: &[u8]| copy_verified(input, &package, &mut tempfile::tempfile().unwrap(), &channel);
		STATE.store(DOWNLOADING, SeqCst);
		copy(b"abc").unwrap();
		for bytes in [b"xyz".as_slice(), b"ab", b"abcd"] {
			assert!(copy(bytes).is_err());
		}
		assert!(cancel_update());
		assert!(copy(b"abc").is_err());
		STATE.store(IDLE, SeqCst);
	}
}
