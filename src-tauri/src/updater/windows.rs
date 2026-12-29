use super::Package;
use crate::{util::english, APP_NAME};
use anyhow::{ensure, Context, Result};
use std::{
	env,
	fs::{self, File},
	io::{self, Seek, Write},
	path::{Path, PathBuf},
	process::Command,
};
use tempfile::TempDir;
use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};

#[derive(PartialEq)]
pub struct Installation {
	exe: PathBuf,
	msi: bool,
}

pub struct Staged {
	stage: TempDir,
	helper: PathBuf,
}

impl Installation {
	pub fn current() -> Result<Self> {
		let exe = dunce::canonicalize(env::current_exe()?)?;
		let msi = installed(&exe)?;
		Ok(Self { exe, msi })
	}

	pub fn package(&self) -> &'static str {
		if self.msi { "windows-msi" } else { "windows-portable" }
	}

	pub fn stage(&self, package: &Package, download: impl FnOnce(&Package, &mut File) -> Result<()>) -> Result<Staged> {
		let mut builder = tempfile::Builder::new();
		builder.prefix("nwm-update-");
		let stage = if self.msi {
			let stage = builder.tempdir()?;
			download(package, &mut File::create_new(stage.path().join("update.msi"))?)?;
			stage
		} else {
			let stage = builder.tempdir_in(self.exe.parent().unwrap())?;
			let mut file = tempfile::tempfile()?;
			download(package, &mut file)?;
			super::check_cancelled()?;
			unpack(file, stage.path(), &format!("{APP_NAME}.exe"))?;
			stage
		};
		let dir = dirs::data_local_dir().context("Missing LocalAppData")?.join(APP_NAME);
		fs::create_dir_all(&dir)?;
		let mut file = tempfile::NamedTempFile::new_in(&dir)?;
		file.write_all(include_bytes!(concat!(env!("OUT_DIR"), "/update-helper.exe")))?;
		let helper = dir.join("update-helper.exe");
		drop(file.persist(&helper)?);
		Ok(Staged { stage, helper })
	}

	pub fn install(self, staged: Staged) -> Result<()> {
		Command::new(&staged.helper)
			.current_dir(staged.helper.parent().unwrap())
			.arg(std::process::id().to_string())
			.arg(self.exe)
			.arg(staged.stage.path())
			.arg(if self.msi { "msi" } else { "portable" })
			.arg(english::text("update_install_failed"))
			.arg(english::text("update_reboot"))
			.spawn()?;
		let _ = staged.stage.keep();
		Ok(())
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

#[cfg(test)]
#[path = "../../portable-update.rs"]
mod portable;

#[cfg(test)]
mod tests {
	use super::*;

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
