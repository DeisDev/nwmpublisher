#![windows_subsystem = "windows"]

#[path = "portable-update.rs"]
mod portable;

use std::{
	os::windows::{ffi::OsStringExt, process::CommandExt},
	env, fs, io,
	path::{Path, PathBuf},
	process::Command,
};

#[link(name = "kernel32")]
extern "system" {
	fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
	fn OpenProcess(access: u32, inherit: i32, id: u32) -> isize;
	fn WaitForSingleObject(process: isize, timeout: u32) -> u32;
	fn CloseHandle(handle: isize) -> i32;
}

#[link(name = "user32")]
extern "system" {
	fn MessageBoxW(window: isize, message: *const u16, title: *const u16, flags: u32) -> i32;
}

fn wait_for_exit(pid: u32) -> io::Result<()> {
	// SYNCHRONIZE only. The parent can already have exited before we start.
	unsafe {
		let process = OpenProcess(0x00100000, 0, pid);
		if process == 0 {
			let error = io::Error::last_os_error();
			return if error.raw_os_error() == Some(87) { Ok(()) } else { Err(error) };
		}
		let status = WaitForSingleObject(process, 30000);
		CloseHandle(process);
		if status != 0 {
			return Err(io::ErrorKind::TimedOut.into());
		}
	}
	Ok(())
}

fn notify(title: &str, message: &str) {
	let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
	unsafe { MessageBoxW(0, wide(message).as_ptr(), wide(title).as_ptr(), 0x10); }
}

fn launch(exe: &Path) -> io::Result<()> {
	Command::new(exe).current_dir(exe.parent().unwrap()).spawn().map(|_| ())
}

fn install_msi(stage: &Path, exe: &Path, reboot: &str) -> io::Result<()> {
	let installer = stage.join("update.msi");
	let mut system = [0u16; 260];
	let len = unsafe { GetSystemDirectoryW(system.as_mut_ptr(), system.len() as u32) } as usize;
	if len == 0 || len >= system.len() { return Err(io::Error::last_os_error()); }
	let system = PathBuf::from(std::ffi::OsString::from_wide(&system[..len]));
	let mut directory = std::ffi::OsString::from("INSTALLDIR=\"");
	directory.push(exe.parent().unwrap());
	directory.push("\"");
	let status = Command::new(system.join("msiexec.exe"))
		.arg("/i").arg(&installer).args(["/passive", "/norestart"]).raw_arg(directory).status()?;
	match status.code() {
		Some(0) => launch(exe)?,
		Some(3010) => notify(&exe.display().to_string(), reboot),
		_ => return Err(io::Error::other(status.to_string())),
	}
	// The update already succeeded, so leftover files must not be reported as a failure.
	let _ = fs::remove_dir_all(stage);
	Ok(())
}

fn main() {
	let mut args = env::args_os().skip(1);
	let Some(pid) = args.next().and_then(|arg| arg.to_str()?.parse().ok()) else { return };
	let (Some(exe), Some(stage), Some(kind), Some(error), Some(reboot)) =
		(args.next(), args.next(), args.next(), args.next(), args.next()) else { return };
	let exe = PathBuf::from(exe);
	let stage = PathBuf::from(stage);
	if !exe.is_absolute() || !stage.is_absolute() || !stage.file_name().is_some_and(|s| s.to_string_lossy().starts_with("nwm-update-")) {
		return;
	}
	let result = wait_for_exit(pid).and_then(|_| {
		if kind == "msi" {
			install_msi(&stage, &exe, &reboot.to_string_lossy())
		} else if kind == "portable" && stage.parent() == exe.parent() {
			portable::replace_portable(&stage, &exe, launch)
		} else {
			Err(io::ErrorKind::InvalidInput.into())
		}
	});
	if let Err(reason) = result {
		notify(&exe.display().to_string(), &format!("{}\n{reason}\n{}", error.to_string_lossy(), stage.display()));
	}
}
