use crate::{base64, http, transactions::snapshots, util::english, APP_NAME, APP_VERSION, NIGHTLY_VERSION};
use anyhow::{ensure, Context, Result};
use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
	env,
	fs::{self, File},
	io::{self, Read, Seek, Write},
	path::Path,
	process::Command,
	sync::atomic::{AtomicU8, Ordering::SeqCst},
	time::Duration,
};
use tauri::ipc::Channel;
use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};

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

#[derive(Deserialize)]
struct Manifest {
	app: String,
	version: String,
	msi: Package,
	portable: Package,
}

#[derive(Deserialize)]
struct Package {
	name: String,
	size: u64,
	sha256: String,
}

pub fn enabled() -> bool {
	if cfg!(debug_assertions) || KEY.is_none_or(|key| key.trim().is_empty()) {
		return false;
	}
	match env::current_exe().map_err(anyhow::Error::from).and_then(|exe| installed(&exe)) {
		Ok(_) => true,
		Err(error) => {
			wprintln!("Using manual updates because the Windows installation could not be identified: {error:#}");
			false
		}
	}
}

fn installed(exe: &Path) -> Result<bool> {
	let key = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(format!(r"Software\DeisDev\{APP_NAME}"));
	let registered = match key {
		Ok(key) => Some(std::path::PathBuf::from(key.get_value::<std::ffi::OsString, _>("InstallPath")?)),
		Err(error) if error.kind() == io::ErrorKind::NotFound => None,
		Err(error) => return Err(error.into()),
	};
	is_installed_copy(exe, registered.as_deref())
}

fn is_installed_copy(exe: &Path, registered: Option<&Path>) -> Result<bool> {
	ensure!(exe.file_name() == Some(format!("{APP_NAME}.exe").as_ref()), "Unexpected executable name");
	let dir = exe.parent().context("Missing application directory")?;
	if let Some(path) = registered {
		ensure!(path.is_absolute(), "Invalid installation path");
		if dunce::canonicalize(path)? == dunce::canonicalize(dir)? {
			return Ok(true);
		}
	}
	for name in ["steam_api64.dll", "LICENSE"] {
		ensure!(dir.join(name).symlink_metadata()?.is_file(), "Incomplete portable installation");
	}
	Ok(false)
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

fn metadata(agent: &ureq::Agent, root: &str, name: &str) -> Result<Vec<u8>> {
	check_cancelled()?;
	let mut response = agent.get(format!("{root}/{name}")).call()?;
	Ok(response.body_mut().with_config().limit(16384).read_to_vec()?)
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

fn unpack(mut file: File, stage: &Path, exe: &str) -> Result<()> {
	file.rewind()?;
	let mut archive = zip::ZipArchive::new(file)?;
	ensure!(archive.len() == 3, "Unexpected portable package contents");
	for name in [exe, "steam_api64.dll", "LICENSE"] {
		let mut entry = archive.by_name(name)?;
		ensure!(entry.is_file() && entry.size() > 0 && entry.size() <= 512 * 1024 * 1024, "Invalid entry: {name}");
		let mut output = File::create_new(stage.join(name))?;
		ensure!(io::copy(&mut entry, &mut output)? == entry.size(), "Incomplete entry: {name}");
		output.sync_all()?;
	}
	Ok(())
}

fn prepare(tag: &str, progress: Channel<u8>) -> Result<()> {
	ensure!(!cfg!(debug_assertions), "Updates disabled in development builds");
	let key = KEY.context("Missing update key")?;
	let nightly = NIGHTLY_VERSION.is_some();
	let version = if nightly { tag } else { tag.strip_prefix('v').unwrap_or(tag) };
	ensure!(newer(NIGHTLY_VERSION.unwrap_or(APP_VERSION), version, nightly), "Invalid update version");
	ensure!(!snapshots::has_active_jobs(), Busy);
	let exe = dunce::canonicalize(env::current_exe()?)?;
	let msi = installed(&exe)?;
	let root = format!("{RELEASES}/{}", if nightly { "nightly" } else { tag });
	let agent = http::agent(Duration::from_secs(300));
	let bytes = metadata(&agent, &root, "windows-update.json")?;
	let signature = metadata(&agent, &root, "windows-update.json.sig")?;
	verify(key, std::str::from_utf8(&signature)?, &bytes)?;
	let manifest: Manifest = serde_json::from_slice(&bytes)?;
	ensure!(manifest.app == APP_NAME && manifest.version == version, "Release changed. Check for updates again.");
	let mut builder = tempfile::Builder::new();
	builder.prefix("nwm-update-");
	let stage = if msi {
		let stage = builder.tempdir()?;
		let mut file = File::create_new(stage.path().join("update.msi"))?;
		download(&agent, &root, &manifest.msi, &mut file, &progress)?;
		stage
	} else {
		let stage = builder.tempdir_in(exe.parent().unwrap())?;
		let mut file = tempfile::tempfile()?;
		download(&agent, &root, &manifest.portable, &mut file, &progress)?;
		check_cancelled()?;
		unpack(file, stage.path(), &format!("{APP_NAME}.exe"))?;
		stage
	};
	let dir = dirs::data_local_dir().context("Missing LocalAppData")?.join(APP_NAME);
	fs::create_dir_all(&dir)?;
	let mut file = tempfile::NamedTempFile::new_in(&dir)?;
	file.write_all(include_bytes!(concat!(env!("OUT_DIR"), "/update-helper.exe")))?;
	let helper = dir.join("update-helper.exe");
	drop(file.persist(&helper)?);
	ensure!(installed(&exe)? == msi, "Installation changed");
	ensure!(!snapshots::has_active_jobs(), Busy);
	ensure!(STATE.compare_exchange(DOWNLOADING, INSTALLING, SeqCst, SeqCst).is_ok(), "Cancelled");
	Command::new(helper)
		.current_dir(dir)
		.arg(std::process::id().to_string())
		.arg(exe)
		.arg(stage.path())
		.arg(if msi { "msi" } else { "portable" })
		.arg(english::text("update_install_failed"))
		.arg(english::text("update_reboot"))
		.spawn()?;
	let _ = stage.keep();
	Ok(())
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
				eprintln!("Windows update failed: {error:#}");
				return Err(if error.is::<Busy>() { "update_busy" } else { "update_failed" }.into());
			}
		}
	}
	Ok(())
}

#[cfg(test)]
#[path = "../portable-update.rs"]
mod portable;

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
	fn detects_installed_and_portable_copies_side_by_side() {
		let installed = tempfile::tempdir().unwrap();
		let portable = tempfile::tempdir().unwrap();
		let name = format!("{APP_NAME}.exe");
		let exe = portable.path().join(&name);
		let registered = Some(installed.path());
		assert!(is_installed_copy(&installed.path().join(&name), registered).unwrap());
		assert!(is_installed_copy(&exe, None).is_err());
		for file in ["steam_api64.dll", "LICENSE"] {
			File::create(portable.path().join(file)).unwrap();
		}
		assert!(!is_installed_copy(&exe, registered).unwrap());
		assert!(!is_installed_copy(&exe, None).unwrap());
		assert!(is_installed_copy(&exe, Some(Path::new("relative"))).is_err());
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

	#[test]
	fn portable_update_keeps_other_files_and_rolls_back_failed_replacements_and_launches() {
		for failure in ["none", "replace", "launch"] {
			let dir = tempfile::tempdir().unwrap();
			let stage = dir.path().join("staging");
			fs::create_dir(&stage).unwrap();
			let files = ["app.exe", "steam_api64.dll", "LICENSE"];
			let mut zip = zip::ZipWriter::new(tempfile::tempfile().unwrap());
			for name in files {
				fs::write(dir.path().join(name), "old").unwrap();
				zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
				zip.write_all(b"new").unwrap();
			}
			unpack(zip.finish().unwrap(), &stage, "app.exe").unwrap();
			let other = dir.path().join("notes.txt");
			fs::write(&other, "untouched").unwrap();
			if failure == "replace" {
				fs::rename(stage.join("LICENSE"), stage.join("missing")).unwrap();
			}
			let result = portable::replace_portable(&stage, &dir.path().join("app.exe"), |_| {
				if failure == "launch" { Err(io::ErrorKind::PermissionDenied.into()) } else { Ok(()) }
			});
			assert_eq!(result.is_ok(), failure == "none");
			for name in files {
				assert_eq!(fs::read_to_string(dir.path().join(name)).unwrap(), if result.is_ok() { "new" } else { "old" });
			}
			assert_eq!(fs::read_to_string(other).unwrap(), "untouched");
		}
	}
}
