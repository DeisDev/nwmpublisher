use serde::{de::Visitor, Deserialize, Serialize};
use std::{
	fmt::Debug,
	path::{Path, PathBuf},
};
use tauri_plugin_dialog::DialogExt;

pub fn canonicalize(path: PathBuf) -> PathBuf {
	dunce::canonicalize(path.clone()).unwrap_or(path)
}

#[cfg(not(target_os = "windows"))]
pub fn normalize(path: PathBuf) -> PathBuf {
	canonicalize(path)
}

#[cfg(target_os = "windows")]
pub fn normalize(path: PathBuf) -> PathBuf {
	match dunce::canonicalize(&path) {
		Ok(canonicalized) => PathBuf::from(canonicalized.to_string_lossy().to_string().replace('\\', "/")),
		Err(_) => path,
	}
}

#[derive(Clone)]
pub struct NormalizedPathBuf {
	pub normalized: PathBuf,
	path: PathBuf,
}
impl Default for NormalizedPathBuf {
	fn default() -> Self {
		Self::new()
	}
}

impl NormalizedPathBuf {
	pub fn new() -> NormalizedPathBuf {
		NormalizedPathBuf {
			path: PathBuf::new(),
			normalized: PathBuf::new(),
		}
	}
}
impl AsRef<Path> for NormalizedPathBuf {
	fn as_ref(&self) -> &Path {
		self.path.as_ref()
	}
}
impl PartialEq for NormalizedPathBuf {
	fn eq(&self, other: &Self) -> bool {
		self.path.eq(&other.path)
	}
}
impl Eq for NormalizedPathBuf {}
impl PartialOrd for NormalizedPathBuf {
	fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
		Some(self.cmp(other))
	}
}
impl Ord for NormalizedPathBuf {
	fn cmp(&self, other: &Self) -> std::cmp::Ordering {
		self.path.cmp(&other.path)
	}
}
impl std::ops::Deref for NormalizedPathBuf {
	type Target = PathBuf;
	fn deref(&self) -> &Self::Target {
		&self.path
	}
}
impl From<PathBuf> for NormalizedPathBuf {
	fn from(path: PathBuf) -> Self {
		Self {
			path: path.clone(),
			normalized: normalize(path),
		}
	}
}
impl From<&PathBuf> for NormalizedPathBuf {
	fn from(path: &PathBuf) -> Self {
		let path = path.to_owned();
		Self {
			path: path.clone(),
			normalized: normalize(path),
		}
	}
}
impl From<String> for NormalizedPathBuf {
	fn from(path: String) -> Self {
		let path = PathBuf::from(path);
		Self {
			path: path.clone(),
			normalized: normalize(path),
		}
	}
}
impl From<&str> for NormalizedPathBuf {
	fn from(path: &str) -> Self {
		let path = PathBuf::from(path);
		Self {
			path: path.clone(),
			normalized: normalize(path),
		}
	}
}
impl Debug for NormalizedPathBuf {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		self.path.fmt(f)
	}
}

impl Serialize for NormalizedPathBuf {
	fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
	where
		S: serde::Serializer,
	{
		serializer.serialize_str(&self.normalized.to_string_lossy())
	}
}

struct NormalizedPathBufVisitor;
impl<'de> Visitor<'de> for NormalizedPathBufVisitor {
	type Value = String;

	fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
		formatter.write_str("a string")
	}
}
impl<'de> Deserialize<'de> for NormalizedPathBuf {
	fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
	where
		D: serde::Deserializer<'de>,
	{
		Ok(NormalizedPathBuf::from(deserializer.deserialize_string(NormalizedPathBufVisitor)?))
	}
}

#[inline]
pub fn has_extension<P: AsRef<Path>, S: AsRef<str>>(path: P, extension: S) -> bool {
	path.as_ref()
		.extension()
		.map(|x| x.to_str().map(|x| x.eq_ignore_ascii_case(extension.as_ref())).unwrap_or(false))
		.unwrap_or(false)
}

pub fn open<P: AsRef<Path>>(path: P) {
	let path = path.as_ref();
	if let Err(error) = open_with_default_app(path) {
		let message = format!("Failed to open {}: {}", path.display(), error);
		eprintln!("{message}");
		if *crate::cli::CLI_MODE {
			std::eprintln!("{message}");
			return;
		}
		webview!().window().dialog().message(path.to_string_lossy()).title("File").show(|_| {});
	}
}

// Takes a path or a URL.
#[cfg(not(target_os = "linux"))]
pub fn open_with_default_app(target: impl AsRef<std::ffi::OsStr>) -> std::io::Result<()> {
	opener::open(target).map_err(std::io::Error::other)
}

#[cfg(target_os = "linux")]
pub fn open_with_default_app(target: impl AsRef<std::ffi::OsStr>) -> std::io::Result<()> {
	let status = host_command("xdg-open")
		.arg(target)
		.stdin(std::process::Stdio::null())
		.stdout(std::process::Stdio::null())
		.status()
		.map_err(|error| std::io::Error::new(error.kind(), format!("xdg-open: {error}")))?;
	if status.success() {
		Ok(())
	} else {
		Err(std::io::Error::other(format!("xdg-open {status}")))
	}
}

// A command for a program outside this app's package.
#[cfg(target_os = "linux")]
pub fn host_command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
	let mut command = std::process::Command::new(program);
	without_steam_identity(&mut command);
	if let Ok(appdir) = std::env::var("APPDIR") {
		let environment = std::env::vars_os().filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)));
		for (key, value) in host_environment(environment, &appdir) {
			match value {
				Some(value) => command.env(key, value),
				None => command.env_remove(key),
			};
		}
	}
	command
}

// Steamworks leaves Garry's Mod's app ID in our environment, and clearing it there is unsound on Linux once threads run.
#[cfg(target_os = "linux")]
fn without_steam_identity(command: &mut std::process::Command) -> &mut std::process::Command {
	command.env_remove("SteamAppId").env_remove("SteamGameId")
}

// The AppImage launcher points these at its own tools, libraries and theme, which can stop host programs such as browsers from working.
// It also forces GDK_BACKEND=x11, which would push a browser started on Wayland onto XWayland.
#[cfg(any(test, target_os = "linux"))]
fn host_environment(environment: impl IntoIterator<Item = (String, String)>, appdir: &str) -> Vec<(String, Option<String>)> {
	let appdir = appdir.trim_end_matches('/');
	if appdir.is_empty() {
		return Vec::new();
	}
	let bundled = |entry: &str| entry.strip_prefix(appdir).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
	environment
		.into_iter()
		.filter_map(|(key, value)| {
			if matches!(key.as_str(), "APPDIR" | "APPIMAGE" | "GTK_THEME" | "GDK_BACKEND") {
				return Some((key, None));
			}
			if !value.split(':').any(bundled) {
				return None;
			}
			let host = value.split(':').filter(|entry| !entry.is_empty() && !bundled(entry)).collect::<Vec<_>>();
			Some((key, (!host.is_empty()).then(|| host.join(":"))))
		})
		.collect()
}

#[cfg(not(target_os = "linux"))]
pub fn open_file_location<P: AsRef<Path>>(path: P) {
	let path = dunce::canonicalize(path.as_ref()).unwrap_or_else(|_| path.as_ref().to_path_buf());

	if (|| {
		#[cfg(target_os = "windows")]
		{
			use std::os::windows::process::CommandExt;
			// Explorer splits its arguments on commas, so the path needs its own quotes.
			return std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", path.display())).spawn();
		}

		#[cfg(target_os = "macos")]
		return std::process::Command::new("open").arg("-R").arg(&path).spawn();

		#[allow(unreachable_code)]
		Err(std::io::Error::other("Unsupported OS"))
	})().is_err() {
		show_file_location_dialog(&path);
	}
}

#[cfg(target_os = "linux")]
pub fn open_file_location<P: AsRef<Path>>(path: P) {
	let path = dunce::canonicalize(path.as_ref()).unwrap_or_else(|_| path.as_ref().to_path_buf());

	// Commands run on the main thread, and dbus-send waits for the file manager to reply.
	std::thread::spawn(move || {
		if path.exists() {
			match show_item(&path) {
				Ok(()) => return,
				Err(error) => eprintln!("Failed to show \"{}\" in the file manager: {error}", path.display()),
			}
		}
		if open_with_default_app(path.parent().unwrap_or(&path)).is_err() {
			show_file_location_dialog(&path);
		}
	});
}

#[cfg(target_os = "linux")]
fn show_item(path: &Path) -> std::io::Result<()> {
	let status = without_steam_identity(&mut std::process::Command::new("dbus-send"))
		.args([
			"--session",
			"--print-reply",
			"--dest=org.freedesktop.FileManager1",
			"--type=method_call",
			"/org/freedesktop/FileManager1",
			"org.freedesktop.FileManager1.ShowItems",
		])
		.arg(format!("array:string:{}", file_uri(path)))
		.arg("string:")
		.stdin(std::process::Stdio::null())
		.stdout(std::process::Stdio::null())
		.status()?;
	if status.success() {
		Ok(())
	} else {
		Err(std::io::Error::other(format!("dbus-send {status}")))
	}
}

// dbus-send splits array values on commas, so encode everything outside RFC 3986's unreserved set.
#[cfg(target_os = "linux")]
fn file_uri(path: &Path) -> String {
	use std::os::unix::ffi::OsStrExt;

	let mut uri = String::from("file://");
	for &byte in path.as_os_str().as_bytes() {
		if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
			uri.push(char::from(byte));
		} else {
			uri.push_str(&format!("%{byte:02X}"));
		}
	}
	uri
}

fn show_file_location_dialog(path: &Path) {
	webview!().window().dialog().message(path.display().to_string()).title("File Location").show(|_| {});
}

#[cfg(test)]
mod tests {
	#[test]
	fn host_environment_drops_appimage_entries() {
		let environment = [
			("PATH", "/tmp/.mount_nwm/usr/bin/:/tmp/.mount_nwm/usr/sbin/:/usr/local/bin:/usr/bin"),
			("LD_LIBRARY_PATH", "/tmp/.mount_nwm/usr/lib/:/tmp/.mount_nwm/usr/lib64/:"),
			("XDG_DATA_DIRS", "/tmp/.mount_nwm/usr/share:/usr/share:/tmp/.mount_nwm/usr/share/"),
			("GTK_DATA_PREFIX", "/tmp/.mount_nwm"),
			("GTK_THEME", "Adwaita:dark"),
			("GDK_BACKEND", "x11"),
			("APPIMAGE", "/home/user/nwmpublisher.AppImage"),
			("GIO_MODULE_DIR", "/tmp/.mount_nwm/usr/lib/gio/modules"),
			("HOME", "/home/user"),
			("OTHER", "/tmp/.mount_nwm-other/bin"),
		]
		.map(|(key, value)| (key.to_string(), value.to_string()));
		let changes = super::host_environment(environment, "/tmp/.mount_nwm/");
		let expected = [
			("PATH", Some("/usr/local/bin:/usr/bin")),
			("LD_LIBRARY_PATH", None),
			("XDG_DATA_DIRS", Some("/usr/share")),
			("GTK_DATA_PREFIX", None),
			("GTK_THEME", None),
			("GDK_BACKEND", None),
			("APPIMAGE", None),
			("GIO_MODULE_DIR", None),
		]
		.map(|(key, value)| (key.to_string(), value.map(str::to_string)));
		assert_eq!(changes, expected);
	}

	#[test]
	fn host_environment_ignores_root_appdir() {
		assert!(super::host_environment([("PATH".to_string(), "/usr/bin".to_string())], "/").is_empty());
	}

	#[cfg(target_os = "linux")]
	#[test]
	fn file_uri_percent_encodes_reserved_and_non_utf8_bytes() {
		use std::{ffi::OsStr, os::unix::ffi::OsStrExt, path::Path};

		let path = Path::new(OsStr::from_bytes(b"/tmp/100% #1, \"a\"\\b/caf\xC3\xA9/\xFF~x-y_z.gma"));
		assert_eq!(super::file_uri(path), "file:///tmp/100%25%20%231%2C%20%22a%22%5Cb/caf%C3%A9/%FF~x-y_z.gma");
	}
}
