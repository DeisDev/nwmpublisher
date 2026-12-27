use std::{fs, io, path::Path};

pub fn replace_portable(stage: &Path, exe: &Path, start: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
	let dir = exe.parent().unwrap();
	let files = [std::ffi::OsStr::new("steam_api64.dll"), std::ffi::OsStr::new("LICENSE"), exe.file_name().unwrap()];
	let backup = stage.join("previous");
	fs::create_dir(&backup)?;
	let mut saved = 0;
	let result = (|| {
		for file in files {
			let target = dir.join(file);
			fs::rename(&target, backup.join(file))?;
			saved += 1;
			fs::rename(stage.join(file), target)?;
		}
		start(exe)
	})();
	if let Err(error) = result {
		let mut failure = error;
		for file in files[..saved].iter().rev() {
			if let Err(error) = fs::rename(backup.join(file), dir.join(file)) {
				failure = io::Error::other(format!("{failure}\n{}: {error}", backup.display()));
			}
		}
		return Err(failure);
	}
	// The update already succeeded, so leftover files must not be reported as a failure.
	let _ = fs::remove_dir_all(stage);
	Ok(())
}
