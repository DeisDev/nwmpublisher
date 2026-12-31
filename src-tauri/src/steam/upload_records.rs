use std::{
	collections::HashMap,
	fs,
	io::{ErrorKind, Read, Write},
	path::{Path, PathBuf},
	sync::{
		atomic::{AtomicU64, Ordering},
		mpsc, LazyLock,
	},
	time::Duration,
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
	/// When Steam last updated the addon, as of this computer's last change to it. Missing in records from older versions,
	/// and when Steam didn't say.
	#[serde(default)]
	steam_updated: Option<u32>,
}

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct FileChanges {
	changed: usize,
	added: usize,
	removed: usize,
}

static RECORDS_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));
static LATEST_CHECK: AtomicU64 = AtomicU64::new(0);
const STEAM_TIMEOUT: Duration = Duration::from_secs(5);
// Steam may answer with the old time right after a change.
const READ_ATTEMPTS: usize = 3;
const READ_GAP: Duration = Duration::from_millis(500);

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
	save(&directory(), id, &UploadRecord { source, files, revision, steam_updated: None })
}

/// When Steam last updated the addon, never from a cache. None when Steam can't be reached or doesn't show the addon.
pub fn steam_updated(id: PublishedFileId) -> Option<u32> {
	if !steam!().connected() {
		return None;
	}
	let (sender, receiver) = mpsc::sync_channel(1);
	steam!().client().ugc().query_item(id).ok()?.allow_cached_response(0).fetch(move |result| {
		let _ = sender.send(result.ok().and_then(|results| results.get(0)).map(|item| item.time_updated));
	});
	receiver.recv_timeout(STEAM_TIMEOUT).ok().flatten().filter(|updated| *updated > 0)
}

/// Reads the time until it differs from `before`. None when Steam stops answering, `before` when it never differs.
fn updated_after(before: Option<u32>, mut read: impl FnMut() -> Option<u32>, gap: Duration) -> Option<u32> {
	for attempt in 0..READ_ATTEMPTS {
		if attempt > 0 {
			std::thread::sleep(gap);
		}
		let updated = read()?;
		if Some(updated) != before {
			return Some(updated);
		}
	}
	before
}

/// None when it isn't known whether someone else updated the addon.
fn is_outdated(saved: Option<u32>, steam: Option<u32>) -> Option<bool> {
	Some(steam? > saved?)
}

/// Saves when Steam updated the addon, once everything of an upload has been sent. `before` is the time from before the upload.
pub fn upload_finished(id: PublishedFileId, before: Option<u32>) -> Result<(), String> {
	// Still the old time means Steam hasn't shown the upload yet, and saving that would later look like someone else's update.
	let updated = updated_after(before, || steam_updated(id), READ_GAP).filter(|updated| Some(*updated) != before);
	let _guard = RECORDS_LOCK.lock();
	let Some(record) = load(&directory(), id)? else { return Ok(()) };
	save(&directory(), id, &UploadRecord { steam_updated: updated, ..record })
}

/// A change by this app to an addon's Workshop page, which also changes its update time.
pub struct PageEdit {
	id: PublishedFileId,
	/// The saved time, if nobody else had updated the addon before the change.
	current: Option<u32>,
}

impl PageEdit {
	/// Call before sending the change. `steam` is the addon's update time right now.
	pub fn begin(id: PublishedFileId, steam: Option<u32>) -> Self {
		let saved = load(&directory(), id).ok().flatten().and_then(|record| record.steam_updated);
		Self { id, current: current_time(saved, steam) }
	}

	/// `confirmed` is false when Steam didn't say whether the change was made.
	pub fn finish(self, confirmed: bool) {
		let Some(saved) = self.current else { return };
		let updated = time_after_edit(saved, updated_after(Some(saved), || steam_updated(self.id), READ_GAP), confirmed);
		if updated == Some(saved) {
			return;
		}
		if let Err(error) = replace_time(&directory(), self.id, saved, updated) {
			eprintln!("Could not save the update time of Workshop item {}: {}", self.id.0, error);
		}
	}
}

fn current_time(saved: Option<u32>, steam: Option<u32>) -> Option<u32> {
	saved.filter(|_| is_outdated(saved, steam) == Some(false))
}

/// The time to save after a change to an addon that was current before it.
fn time_after_edit(saved: u32, steam: Option<u32>, confirmed: bool) -> Option<u32> {
	steam.filter(|updated| confirmed || *updated == saved)
}

fn replace_time(directory: &Path, id: PublishedFileId, saved: u32, updated: Option<u32>) -> Result<(), String> {
	let _guard = RECORDS_LOCK.lock();
	match load(directory, id)? {
		// An upload may have replaced the record in the meantime.
		Some(record) if record.steam_updated == Some(saved) => save(directory, id, &UploadRecord { steam_updated: updated, ..record }),
		_ => Ok(()),
	}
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

/// The last uploaded commit. None when someone else has updated the addon since, because their upload may include newer commits.
pub fn revision(id: PublishedFileId) -> Result<Option<Revision>, String> {
	let Some(UploadRecord { revision: Some(revision), steam_updated: saved, .. }) = load(&directory(), id)? else { return Ok(None) };
	Ok(uploaded_revision(revision, saved, || steam_updated(id)))
}

fn uploaded_revision(revision: Revision, saved: Option<u32>, steam: impl FnOnce() -> Option<u32>) -> Option<Revision> {
	let outdated = saved.is_some() && is_outdated(saved, steam()) == Some(true);
	(!outdated).then_some(revision)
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
	let refreshed = (refreshed && changes == FileChanges::default()).then(|| UploadRecord { source: source.to_owned(), files, revision: record.revision.clone(), steam_updated: record.steam_updated });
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
		let mut ignore = app_data!().settings.read().ignore_for(&source);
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

/// Whether the addon was updated on Steam since the last upload from this computer. None when that isn't known.
#[tauri::command]
pub async fn updated_on_steam(addon_id: PublishedFileId) -> Result<Option<bool>, String> {
	tauri::async_runtime::spawn_blocking(move || {
		let Some(saved) = load(&directory(), addon_id)?.and_then(|record| record.steam_updated) else { return Ok(None) };
		Ok(is_outdated(Some(saved), steam_updated(addon_id)))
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
		UploadRecord { source: source.to_owned(), files, revision: None, steam_updated: Some(100) }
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
		assert_eq!(refreshed.steam_updated, Some(100));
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
		let mut record = UploadRecord { source: root.path().to_owned(), files: Vec::new(), revision: Some(Revision { commit: "a".repeat(40) }), steam_updated: Some(100) };
		save(root.path(), id, &record).unwrap();
		record.revision = None;
		save(root.path(), id, &record).unwrap();
		assert_eq!(load(root.path(), id).unwrap(), Some(record));
		fs::write(path(root.path(), id), "{").unwrap();
		assert!(load(root.path(), id).is_err());
	}

	fn commit() -> Revision {
		Revision { commit: "a".repeat(40) }
	}

	#[test]
	fn matching_times_are_current() {
		assert_eq!(is_outdated(Some(100), Some(100)), Some(false));
		assert_eq!(uploaded_revision(commit(), Some(100), || Some(100)), Some(commit()));
	}

	#[test]
	fn newer_time_on_steam_means_someone_else_updated_the_addon() {
		assert_eq!(is_outdated(Some(100), Some(101)), Some(true));
		assert_eq!(uploaded_revision(commit(), Some(100), || Some(101)), None);
	}

	#[test]
	fn records_without_an_update_time_still_work() {
		let root = tempfile::tempdir().unwrap();
		let id = PublishedFileId(7);
		fs::write(path(root.path(), id), r#"{"source":"addon","files":[],"revision":null}"#).unwrap();
		let record = load(root.path(), id).unwrap().unwrap();
		assert_eq!(record, UploadRecord { source: "addon".into(), files: Vec::new(), revision: None, steam_updated: None });
		assert_eq!(is_outdated(record.steam_updated, Some(101)), None);
		assert_eq!(uploaded_revision(commit(), None, || unreachable!()), Some(commit()));
	}

	#[test]
	fn nothing_is_known_when_steam_does_not_answer() {
		assert_eq!(is_outdated(Some(100), None), None);
		assert_eq!(uploaded_revision(commit(), Some(100), || None), Some(commit()));
		assert_eq!(updated_after(Some(100), || None, Duration::ZERO), None);
		// The change is known to be ours, but not when Steam made it.
		assert_eq!(time_after_edit(100, None, true), None);
	}

	#[test]
	fn waits_for_steam_to_show_the_change() {
		let mut answers = [100, 100, 105].into_iter();
		assert_eq!(updated_after(Some(100), || answers.next(), Duration::ZERO), Some(105));
		assert_eq!(updated_after(Some(100), || Some(100), Duration::ZERO), Some(100));
		assert_eq!(updated_after(None, || Some(100), Duration::ZERO), Some(100));
	}

	#[test]
	fn edits_only_refresh_a_current_record() {
		let root = tempfile::tempdir().unwrap();
		let id = PublishedFileId(7);
		let time = || load(root.path(), id).unwrap().unwrap().steam_updated;
		save(root.path(), id, &UploadRecord { source: root.path().to_owned(), files: Vec::new(), revision: None, steam_updated: Some(100) }).unwrap();

		let saved = current_time(Some(100), Some(100)).unwrap();
		replace_time(root.path(), id, saved, time_after_edit(saved, Some(110), true)).unwrap();
		assert_eq!(time(), Some(110));

		// Someone else updated the addon at 120, so an edit at 130 must not hide that.
		assert_eq!(current_time(time(), Some(120)), None);
		assert_eq!(is_outdated(time(), Some(130)), Some(true));

		// The record was replaced while the edit was running.
		replace_time(root.path(), id, 100, Some(140)).unwrap();
		assert_eq!(time(), Some(110));
	}

	#[test]
	fn unconfirmed_edits_never_take_over_a_new_time() {
		assert_eq!(time_after_edit(100, Some(110), false), None);
		assert_eq!(time_after_edit(100, Some(100), false), Some(100));
	}
}
