use super::Package;
use crate::util::path::host_command;
use anyhow::{ensure, Context, Result};
use std::{
	env,
	fs::{self, File},
	io::Read,
	os::unix::{ffi::OsStrExt, fs::PermissionsExt, process::CommandExt},
	path::{Path, PathBuf},
	process::{Command, Stdio},
	time::{Duration, Instant},
};
use tempfile::TempPath;

#[derive(PartialEq)]
pub struct Installation {
	appimage: PathBuf,
}

impl Installation {
	pub fn current() -> Result<Self> {
		let appimage = env::var_os("APPIMAGE").context("Not running from an AppImage")?;
		let appdir = env::var_os("APPDIR").context("Missing AppImage directory")?;
		Self::from_paths(Path::new(&appimage), Path::new(&appdir), &env::current_exe()?)
	}

	fn from_paths(appimage: &Path, appdir: &Path, exe: &Path) -> Result<Self> {
		// Programs started by another AppImage inherit its variables.
		ensure!(exe.starts_with(dunce::canonicalize(appdir)?), "Not running from this AppImage");
		let appimage = dunce::canonicalize(appimage)?;
		let mut magic = [0; 11];
		File::open(&appimage)?.read_exact(&mut magic)?;
		ensure!(magic.starts_with(b"\x7fELF") && magic.ends_with(b"AI\x02"), "Not an AppImage");
		let dir = std::ffi::CString::new(appimage.parent().context("Missing AppImage folder")?.as_os_str().as_bytes())?;
		ensure!(unsafe { libc::access(dir.as_ptr(), libc::W_OK | libc::X_OK) } == 0, "The AppImage folder is read-only");
		Ok(Self { appimage })
	}

	pub fn package(&self) -> &'static str {
		"linux-appimage"
	}

	pub fn stage(&self, package: &Package, download: impl FnOnce(&Package, &mut File) -> Result<()>) -> Result<TempPath> {
		// Staging beside the AppImage lets the final rename replace it in one step.
		let mut file = tempfile::Builder::new().prefix(".nwm-update-").tempfile_in(self.appimage.parent().unwrap())?;
		download(package, file.as_file_mut())?;
		file.as_file().set_permissions(fs::Permissions::from_mode(fs::metadata(&self.appimage)?.permissions().mode() | 0o100))?;
		let staged = file.into_temp_path();
		ensure!(starts(&staged)?, "The new version does not start on this system");
		Ok(staged)
	}

	pub fn install(self, staged: TempPath) -> Result<()> {
		let mut restart = restart(&self.appimage, std::process::id()).spawn()?;
		if let Err(error) = staged.persist(&self.appimage) {
			let _ = restart.kill();
			return Err(error.into());
		}
		Ok(())
	}
}

fn starts(appimage: &Path) -> Result<bool> {
	let mut child = host_command(appimage).arg("--version").stdin(Stdio::null()).stdout(Stdio::null()).process_group(0).spawn()?;
	let deadline = Instant::now() + Duration::from_secs(60);
	loop {
		if let Some(status) = child.try_wait()? {
			return Ok(status.success());
		}
		if Instant::now() > deadline || super::check_cancelled().is_err() {
			unsafe { libc::killpg(child.id() as i32, libc::SIGKILL) };
			child.wait()?;
			super::check_cancelled()?;
			return Ok(false);
		}
		std::thread::sleep(Duration::from_millis(50));
	}
}

// A new instance started before this one exits would only focus the old window.
fn restart(appimage: &Path, pid: u32) -> Command {
	let mut command = host_command("/bin/sh");
	command
		.args(["-c", r#"n=0; while kill -0 "$1" 2>/dev/null && [ $n -lt 300 ]; do sleep 0.1; n=$((n+1)); done; exec "$2""#, "sh"])
		.arg(pid.to_string())
		.arg(appimage)
		.current_dir(appimage.parent().unwrap())
		.stdin(Stdio::null())
		.process_group(0);
	// The AppImage runtime keeps the old version mounted while any process holds the file it left open.
	unsafe {
		command.pre_exec(|| {
			libc::syscall(libc::SYS_close_range, 3, u32::MAX, libc::CLOSE_RANGE_CLOEXEC);
			Ok(())
		});
	}
	command
}

#[cfg(test)]
mod tests {
	use super::*;

	fn script(path: &Path, text: &str) {
		fs::write(path, text).unwrap();
		fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
	}

	#[test]
	fn accepts_only_the_appimage_this_process_runs_from() {
		let dir = tempfile::tempdir().unwrap();
		let root = dunce::canonicalize(dir.path()).unwrap();
		let appimage = root.join("app.AppImage");
		let appdir = root.join("mount");
		fs::create_dir(&appdir).unwrap();
		fs::write(&appimage, b"\x7fELF\x02\x01\x01\x00AI\x02rest").unwrap();
		let exe = appdir.join("usr/bin/app");
		assert!(Installation::from_paths(&appimage, &appdir, &exe).unwrap().appimage == appimage);
		assert!(Installation::from_paths(&appimage, &appdir, Path::new("/usr/bin/app")).is_err());
		fs::write(&appimage, b"\x7fELF\x02\x01\x01\x00\x00\x00\x00rest").unwrap();
		assert!(Installation::from_paths(&appimage, &appdir, &exe).is_err());
	}

	#[test]
	fn replaces_the_appimage_and_starts_it_after_the_old_process_exits() {
		let dir = tempfile::tempdir().unwrap();
		let appimage = dir.path().join("my app.AppImage");
		let staged = tempfile::Builder::new().tempfile_in(dir.path()).unwrap().into_temp_path();
		script(&appimage, "old");
		script(&staged, "#!/bin/sh\necho started > result\n");
		let mut old = Command::new("sleep").arg("1").spawn().unwrap();
		let mut waiting = restart(&appimage, old.id()).spawn().unwrap();
		staged.persist(&appimage).unwrap();
		std::thread::sleep(Duration::from_millis(300));
		assert!(!dir.path().join("result").exists());
		old.wait().unwrap();
		assert!(waiting.wait().unwrap().success());
		assert_eq!(fs::read_to_string(dir.path().join("result")).unwrap(), "started\n");
	}
}
