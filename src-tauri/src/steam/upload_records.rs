use std::{
	collections::HashMap,
	fs,
	io::{ErrorKind, Read, Write},
	path::{Path, PathBuf},
	sync::{
		atomic::{AtomicU64, Ordering},
		LazyLock,
	},
};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use steamworks::PublishedFileId;

use crate::{
	git::Revision,
	gma::{
		manifest::ContentManifest,
		write::{modified_nanos, PackedFile},
		GMAError,
	},
};

/// What this computer last uploaded for an addon.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct UploadRecord {
	source: PathBuf,
	files: Vec<PackedFile>,
	revision: Option<Revision>,
}

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct FileChanges {
	changed: usize,
	added: usize,
	removed: usize,
}

static RECORDS_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));
static LATEST_CHECK: AtomicU64 = AtomicU64::new(0);

fn directory() -> PathBuf {
	app_data!().user_data_dir().join("uploads")
}

fn path(directory: &Path, id: PublishedFileId) -> PathBuf {
	directory.join(format!("{}.json", id.0))
}

fn load(directory: &Path, id: PublishedFileId) -> Result<Option<UploadRecord>, String> {
	let path = path(directory, id);
	match fs::read(&path) {
		Ok(json) => serde_json::from_slice(&json).map(Some).map_err(|error| format!("{}: {}", path.display(), error)),
		Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
		Err(error) => Err(format!("{}: {}", path.display(), error)),
	}
}

fn save(directory: &Path, id: PublishedFileId, record: &UploadRecord) -> Result<(), String> {
	fs::create_dir_all(directory).map_err(|error| error.to_string())?;
	let mut file = tempfile::NamedTempFile::new_in(directory).map_err(|error| error.to_string())?;
	serde_json::to_writer(std::io::BufWriter::new(&mut file), record).map_err(|error| error.to_string())?;
	file.flush().and_then(|_| file.as_file().sync_all()).map_err(|error| error.to_string())?;
	file.persist(path(directory, id)).map_err(|error| error.error.to_string())?;
	Ok(())
}

pub fn uploaded(id: PublishedFileId, source: &Path, files: Vec<PackedFile>, revision: Option<Revision>) -> Result<(), String> {
	let _guard = RECORDS_LOCK.lock();
	let source = dunce::canonicalize(source).map_err(|error| error.to_string())?;
	save(&directory(), id, &UploadRecord { source, files, revision })
}

/// Drops the record when it may no longer match what is on Steam.
pub fn forget(id: PublishedFileId) {
	let _guard = RECORDS_LOCK.lock();
	let path = path(&directory(), id);
	if let Err(error) = fs::remove_file(&path) {
		if error.kind() != ErrorKind::NotFound {
			eprintln!("Failed to remove the upload record {}: {}", path.display(), error);
		}
	}
}

pub fn revision(id: PublishedFileId) -> Result<Option<Revision>, String> {
	Ok(load(&directory(), id)?.and_then(|record| record.revision))
}

fn checksum(path: &Path, is_cancelled: &impl Fn() -> bool) -> Result<u32, GMAError> {
	let mut file = fs::File::open(path).map_err(|error| GMAError::io("read source file", path, error))?;
	let mut crc = crc32fast::Hasher::new();
	let mut buffer = vec![0; 256 * 1024];
	loop {
		if is_cancelled() {
			return Err(GMAError::Cancelled);
		}
		match file.read(&mut buffer) {
			Ok(0) => return Ok(crc.finalize()),
			Ok(read) => crc.update(&buffer[..read]),
			Err(error) if error.kind() == ErrorKind::Interrupted => continue,
			Err(error) => return Err(GMAError::io("read source file", path, error)),
		}
	}
}

/// Also returns the record with current modified times when the files match but had to be read, so the next check is quick.
fn compare(record: &UploadRecord, source: &Path, manifest: &ContentManifest, is_cancelled: impl Fn() -> bool) -> Result<(FileChanges, Option<UploadRecord>), GMAError> {
	let same_source = record.source == source;
	let mut previous: HashMap<&str, &PackedFile> = record.files.iter().map(|file| (file.path.as_str(), file)).collect();
	let mut changes = FileChanges::default();
	let mut files = Vec::with_capacity(record.files.len());
	let mut refreshed = false;
	for entry in manifest.entries() {
		let Some(file) = previous.remove(entry.archive_path.as_str()) else {
			changes.added += 1;
			continue;
		};
		if file.size != entry.size {
			changes.changed += 1;
			continue;
		}
		let metadata = entry.source_path.metadata().map_err(|error| GMAError::io("read source metadata", &entry.source_path, error))?;
		let modified = modified_nanos(&metadata);
		if !same_source || modified.is_none() || modified != file.modified {
			if checksum(&entry.source_path, &is_cancelled)? != file.crc {
				changes.changed += 1;
				continue;
			}
			refreshed = true;
		}
		files.push(PackedFile { modified, ..file.clone() });
	}
	changes.removed = previous.len();
	let refreshed = (refreshed && changes == FileChanges::default()).then(|| UploadRecord { source: source.to_owned(), files, revision: record.revision.clone() });
	Ok((changes, refreshed))
}

/// None when this computer has no record of uploading the addon.
#[tauri::command]
pub async fn upload_changes(addon_id: PublishedFileId, content_path: PathBuf, addon_ignore: Vec<String>) -> Result<Option<FileChanges>, String> {
	let check = LATEST_CHECK.fetch_add(1, Ordering::SeqCst) + 1;
	tauri::async_runtime::spawn_blocking(move || {
		let is_cancelled = || LATEST_CHECK.load(Ordering::SeqCst) != check;
		let directory = directory();
		let Some(record) = load(&directory, addon_id)? else { return Ok(None) };
		let source = dunce::canonicalize(&content_path).map_err(|error| error.to_string())?;
		let mut ignore = app_data!().settings.read().ignore_globs.clone();
		ignore.extend(addon_ignore);
		let manifest = ContentManifest::build(&source, &ignore, is_cancelled).map_err(|error| error.to_string())?;
		let (changes, refreshed) = compare(&record, &source, &manifest, is_cancelled).map_err(|error| error.to_string())?;
		if let Some(refreshed) = refreshed {
			let _guard = RECORDS_LOCK.lock();
			// An upload may have finished during the check.
			if load(&directory, addon_id)?.as_ref() == Some(&record) {
				save(&directory, addon_id, &refreshed)?;
			}
		}
		Ok(Some(changes))
	})
	.await
	.map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::time::{Duration, SystemTime};

	fn record(source: &Path) -> UploadRecord {
		let files = manifest(source)
			.entries()
			.iter()
			.map(|entry| PackedFile {
				path: entry.archive_path.clone(),
				size: entry.size,
				modified: modified_nanos(&entry.source_path.metadata().unwrap()),
				crc: checksum(&entry.source_path, &|| false).unwrap(),
			})
			.collect();
		UploadRecord { source: source.to_owned(), files, revision: None }
	}

	fn manifest(source: &Path) -> ContentManifest {
		ContentManifest::build(source, &[], || false).unwrap()
	}

	fn touch(path: &Path) {
		fs::File::options().write(true).open(path).unwrap().set_modified(SystemTime::now() + Duration::from_secs(60)).unwrap();
	}

	#[test]
	fn counts_changed_added_and_removed_files() {
		let root = tempfile::tempdir().unwrap();
		fs::create_dir(root.path().join("lua")).unwrap();
		for name in ["size", "content", "removed", "same"] {
			fs::write(root.path().join(format!("lua/{name}.lua")), "1").unwrap();
		}
		let record = record(root.path());
		fs::write(root.path().join("lua/size.lua"), "22").unwrap();
		fs::write(root.path().join("lua/content.lua"), "2").unwrap();
		touch(&root.path().join("lua/content.lua"));
		fs::rename(root.path().join("lua/removed.lua"), root.path().join("lua/added.lua")).unwrap();

		let (changes, refreshed) = compare(&record, root.path(), &manifest(root.path()), || false).unwrap();
		assert_eq!(changes, FileChanges { changed: 2, added: 1, removed: 1 });
		assert!(refreshed.is_none());
	}

	#[test]
	fn touched_and_moved_files_are_unchanged() {
		let root = tempfile::tempdir().unwrap();
		fs::create_dir(root.path().join("lua")).unwrap();
		let file = root.path().join("lua/one.lua");
		fs::write(&file, "1").unwrap();
		let mut record = record(root.path());
		touch(&file);

		let (changes, refreshed) = compare(&record, root.path(), &manifest(root.path()), || false).unwrap();
		assert_eq!(changes, FileChanges::default());
		let refreshed = refreshed.unwrap();
		assert!(compare(&refreshed, root.path(), &manifest(root.path()), || false).unwrap().1.is_none());

		record.source = root.path().join("elsewhere");
		let (changes, refreshed) = compare(&record, root.path(), &manifest(root.path()), || false).unwrap();
		assert_eq!(changes, FileChanges::default());
		assert_eq!(refreshed.unwrap().source, root.path());
	}

	#[test]
	fn records_are_replaced_and_read_back() {
		let root = tempfile::tempdir().unwrap();
		let id = PublishedFileId(7);
		assert_eq!(load(root.path(), id).unwrap(), None);
		let mut record = UploadRecord { source: root.path().to_owned(), files: Vec::new(), revision: Some(Revision { commit: "a".repeat(40) }) };
		save(root.path(), id, &record).unwrap();
		record.revision = None;
		save(root.path(), id, &record).unwrap();
		assert_eq!(load(root.path(), id).unwrap(), Some(record));
		fs::write(path(root.path(), id), "{").unwrap();
		assert!(load(root.path(), id).is_err());
	}
}
