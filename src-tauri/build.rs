fn main() {
	if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
		// Support both development binaries and the private library directory in Linux packages.
		println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN:$ORIGIN/../lib/nwmpublisher");
	}

	if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
		build_update_helper();
	}
	write_extraction_window_messages();
	set_release_channel();
	tauri_build::build()
}

/// Collects the few messages the extraction window shows, so the app doesn't carry every translation twice.
fn write_extraction_window_messages() {
	const KEYS: [&str; 11] = [
		"cancel", "cancelling", "close", "diagnostics_copied", "error", "extracting", "extracting_progress", "speed",
		"total_filesize", "verifying", "extraction_window",
	];
	println!("cargo:rerun-if-changed=../i18n");
	let mut languages = serde_json::Map::new();
	for file in std::fs::read_dir("../i18n").expect("Could not list the translations") {
		let path = file.unwrap().path();
		if path.extension().is_none_or(|extension| extension != "json") {
			continue;
		}
		let messages: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
		let mut kept: serde_json::Map<_, _> =
			messages.as_object().unwrap().iter().filter(|(key, _)| KEYS.contains(&key.as_str()) || key.starts_with("ERR_")).map(|(key, value)| (key.clone(), value.clone())).collect();
		kept.insert("open_logs".into(), messages["settings"]["paths"]["open_logs"].clone());
		languages.insert(path.file_stem().unwrap().to_str().unwrap().to_owned(), kept.into());
	}
	let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("extraction-window.json");
	std::fs::write(output, serde_json::to_vec(&languages).unwrap()).unwrap();
}

fn set_release_channel() {
	println!("cargo:rerun-if-env-changed=NWMPUBLISHER_NIGHTLY");
	println!("cargo:rerun-if-env-changed=NWMPUBLISHER_COMMIT");
	let version = std::env::var("CARGO_PKG_VERSION").unwrap();
	// The build workflows pass an empty value for stable builds.
	let nightly = std::env::var("NWMPUBLISHER_NIGHTLY").unwrap_or_default();
	if nightly.is_empty() {
		println!("cargo:rustc-env=NWMPUBLISHER_NAME=nwmpublisher");
		println!("cargo:rustc-env=NWMPUBLISHER_VERSION={version}");
		return;
	}

	let build = nightly.strip_prefix(&format!("{version}.")).unwrap_or_default();
	if build.is_empty() || !build.bytes().all(|byte| byte.is_ascii_digit()) || build.parse::<u16>().is_err() {
		panic!("NWMPUBLISHER_NIGHTLY must be {version}.<build> with a build number up to 65535, not {nightly:?}");
	}
	let commit = std::env::var("NWMPUBLISHER_COMMIT").unwrap_or_default();
	if !(7..=40).contains(&commit.len()) || !commit.bytes().all(|byte| byte.is_ascii_hexdigit()) {
		panic!("NWMPUBLISHER_COMMIT must be the nightly build's Git commit hash, not {commit:?}");
	}
	println!("cargo:rustc-env=NWMPUBLISHER_NAME=nwmpublisher-nightly");
	println!("cargo:rustc-env=NWMPUBLISHER_VERSION={nightly} ({})", &commit[..7]);
	println!("cargo:rustc-env=NWMPUBLISHER_NIGHTLY_VERSION={nightly}");
}

fn build_update_helper() {
	println!("cargo:rerun-if-changed=update-helper.rs");
	println!("cargo:rerun-if-changed=portable-update.rs");
	let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("update-helper.exe");
	let status = std::process::Command::new(std::env::var_os("RUSTC").unwrap())
		.args(["update-helper.rs", "--edition=2021", "-Copt-level=s", "-Ctarget-feature=+crt-static", "--target"])
		.arg(std::env::var_os("TARGET").unwrap())
		.arg("-o")
		.arg(output)
		.status()
		.expect("Could not build the Windows update helper");
	assert!(status.success(), "Windows update helper build failed");
}
