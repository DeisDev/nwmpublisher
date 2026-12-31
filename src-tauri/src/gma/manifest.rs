use std::{
	collections::{HashMap, HashSet},
	path::{Path, PathBuf},
};

use path_slash::PathExt;
use rayon::prelude::*;
use walkdir::WalkDir;

use super::{whitelist, GMAEntry, GMAError};

#[derive(Debug)]
pub struct ContentManifest {
	entries: Vec<ContentEntry>,
}

#[derive(Debug)]
pub(crate) struct ContentEntry {
	pub source_path: PathBuf,
	pub archive_path: String,
	pub size: u64,
}

/// The source and archive paths of a walked entry. None for anything but files.
fn content_file(root: &Path, entry: Result<walkdir::DirEntry, walkdir::Error>) -> Result<Option<(PathBuf, String)>, GMAError> {
	let entry = entry.map_err(|error| {
		let path = error.path().unwrap_or(root).to_owned();
		GMAError::io("read content directory", &path, error.into())
	})?;
	if !entry.file_type().is_file() {
		return Ok(None);
	}
	let source_path = entry.into_path();
	let archive_path = archive_path(root, &source_path)?;
	Ok(Some((source_path, archive_path)))
}

fn archive_path(root: &Path, path: &Path) -> Result<String, GMAError> {
	Ok(path.strip_prefix(root).map_err(|_| GMAError::InvalidContentPath)?.to_slash_lossy().to_lowercase())
}

/// Leaves out folders where `ignored` is true for the archive path, without reading what is in them.
fn walk(root: &Path, ignored: impl Fn(&str) -> bool) -> impl Iterator<Item = Result<walkdir::DirEntry, walkdir::Error>> {
	let root = root.to_owned();
	WalkDir::new(&root)
		.follow_links(true)
		.into_iter()
		.filter_entry(move |entry| entry.depth() == 0 || !entry.file_type().is_dir() || !archive_path(&root, entry.path()).is_ok_and(|path| ignored(&path)))
}

/// How many files the custom patterns leave out, besides the ones that are always left out.
/// Slower than building a manifest when ignored folders are large, because it has to look inside them.
pub fn count_ignored(root: &Path, ignore: &[String]) -> Result<usize, GMAError> {
	if !root.is_absolute() {
		return Err(GMAError::InvalidContentPath);
	}
	let ignore = whitelist::normalize_ignore(ignore);
	let mut ignored = 0;
	for entry in walk(root, whitelist::is_default_ignored_folder) {
		let Some((_, path)) = content_file(root, entry)? else { continue };
		if whitelist::is_ignored(&path, &ignore) && whitelist::filter_default_ignored(&path) {
			ignored += 1;
		}
	}
	Ok(ignored)
}

/// Only reads file names, so it is much faster than building a manifest.
fn archive_paths(root: &Path) -> Result<Vec<String>, GMAError> {
	if !root.is_absolute() {
		return Err(GMAError::InvalidContentPath);
	}
	let mut paths = Vec::new();
	for entry in WalkDir::new(root).follow_links(true) {
		paths.extend(content_file(root, entry)?.map(|(_, archive_path)| archive_path));
	}
	Ok(paths)
}

#[derive(Debug, serde::Serialize)]
pub struct IgnoredFiles {
	/// The first matches by path. A broad pattern can match more files than a list can show.
	files: Vec<String>,
	total: usize,
}

impl IgnoredFiles {
	const LIMIT: usize = 500;

	pub fn read(root: &Path, pattern: &str, built_in: bool) -> Result<Self, GMAError> {
		let mut files = archive_paths(root)?;
		if built_in {
			let glob = pattern.to_lowercase();
			files.retain(|path| whitelist::globber(&glob, path));
		} else {
			let glob = whitelist::normalize_ignore(&[pattern.to_owned()]).remove(0);
			files.retain(|path| whitelist::matches_ignore(path, &glob));
		}
		let total = files.len();
		files.sort_unstable();
		files.truncate(Self::LIMIT);
		Ok(Self { files, total })
	}
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IgnoredCounts {
	/// In the order of the given patterns
	patterns: Vec<usize>,
	built_in: HashMap<&'static str, usize>,
}

impl IgnoredCounts {
	pub fn read(root: &Path, patterns: &[String]) -> Result<Self, GMAError> {
		let paths = archive_paths(root)?;
		Ok(Self {
			patterns: whitelist::normalize_ignore(patterns)
				.par_iter()
				.map(|glob| paths.iter().filter(|path| whitelist::matches_ignore(path, glob)).count())
				.collect(),
			built_in: whitelist::count_default_ignored(&paths),
		})
	}
}

impl ContentManifest {
	pub fn build(root: &Path, ignore: &[String], mut is_cancelled: impl FnMut() -> bool) -> Result<Self, GMAError> {
		if is_cancelled() {
			return Err(GMAError::Cancelled);
		}
		if !root.is_absolute()
			|| !root
				.metadata()
				.map_err(|error| GMAError::io("read content metadata", root, error))?
				.is_dir()
		{
			return Err(GMAError::InvalidContentPath);
		}
		let ignore = whitelist::normalize_ignore(ignore);
		let walk = walk(root, |path| whitelist::is_default_ignored_folder(path) || whitelist::is_ignored_folder(path, &ignore));
		Self::collect(root, &ignore, is_cancelled, walk)
	}

	/// `ignore` has to be normalized.
	fn collect(
		root: &Path,
		ignore: &[String],
		mut is_cancelled: impl FnMut() -> bool,
		walk: impl IntoIterator<Item = Result<walkdir::DirEntry, walkdir::Error>>,
	) -> Result<Self, GMAError> {
		let mut entries = Vec::new();
		let mut paths = HashSet::new();
		let mut failed = Vec::new();
		let mut failed_extra = false;
		for entry in walk {
			if is_cancelled() {
				return Err(GMAError::Cancelled);
			}
			let Some((source_path, archive_path)) = content_file(root, entry)? else { continue };
			if !whitelist::filter_default_ignored(&archive_path) || whitelist::is_ignored(&archive_path, ignore) {
				continue;
			}
			if !paths.insert(archive_path.clone()) {
				return Err(GMAError::DuplicateEntry(archive_path));
			}
			if !whitelist::check(&archive_path) {
				if failed.len() < 9 {
					failed.push(archive_path);
				} else {
					failed_extra = true;
				}
				// Keep traversing so the diagnostic limit cannot hide directory errors.
				continue;
			}
			let size = source_path
				.metadata()
				.map_err(|error| GMAError::io("read source metadata", &source_path, error))?
				.len();
			entries.push(ContentEntry {
				source_path,
				archive_path,
				size,
			});
		}
		if is_cancelled() {
			return Err(GMAError::Cancelled);
		}
		if !failed.is_empty() {
			failed.sort_unstable();
			if failed_extra {
				failed.push("...".to_owned());
			}
			return Err(GMAError::NotWhitelisted(failed));
		}
		if entries.is_empty() {
			return Err(GMAError::NoEntries);
		}
		entries.sort_unstable_by(|a, b| a.archive_path.cmp(&b.archive_path));
		Ok(Self { entries })
	}

	pub fn into_preview(self) -> (Vec<GMAEntry>, u64) {
		let size = self.entries.iter().map(|entry| entry.size).sum();
		let entries = self
			.entries
			.into_iter()
			.map(|entry| GMAEntry {
				path: entry.archive_path,
				size: entry.size,
				crc: 0,
				index: 0,
			})
			.collect();
		(entries, size)
	}

	pub(crate) fn entries(&self) -> &[ContentEntry] {
		&self.entries
	}

	pub(super) fn into_entries(self) -> Vec<ContentEntry> {
		self.entries
	}
}

#[cfg(test)]
pub(super) mod tests {
	use super::*;
	use std::fs;

	pub(crate) fn link_directory(target: &Path, link: &Path) {
		#[cfg(unix)]
		std::os::unix::fs::symlink(target, link).unwrap();
		#[cfg(windows)]
		{
			// mklink reads forward slashes as switches.
			let (link, target): (PathBuf, PathBuf) = (link.components().collect(), target.components().collect());
			let output = std::process::Command::new("cmd").arg("/C").arg("mklink").arg("/J").arg(&link).arg(&target).output().unwrap();
			assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
		}
	}

	#[test]
	fn normalizes_paths_and_applies_exclusions_before_the_whitelist() {
		let directory = tempfile::tempdir().unwrap();
		let root = directory.path().join("content-É");
		fs::create_dir_all(root.join("LUA/Nested")).unwrap();
		fs::write(root.join("LUA/Nested/Test.LUA"), b"test").unwrap();
		fs::write(root.join("LUA/skip.LUA"), b"ignored").unwrap();
		fs::write(root.join("ignored.exe"), b"ignored").unwrap();
		for path in ["README.md", ".DS_Store", "addon.json"] {
			fs::write(root.join(path), b"default ignored").unwrap();
		}
		let ignore = vec!["lua/skip.lua".to_owned(), "*.exe".to_owned(), "*.md".to_owned()];
		let manifest = ContentManifest::build(&root.join(""), &ignore, || false).unwrap();
		assert_eq!(manifest.entries[0].source_path, root.join("LUA/Nested/Test.LUA"));
		assert_eq!(count_ignored(&root, &ignore).unwrap(), 2);
		let (preview, size) = manifest.into_preview();
		assert_eq!(preview.len(), 1);
		assert_eq!(preview[0].path, "lua/nested/test.lua");
		assert_eq!(preview[0].size, 4);
		assert_eq!(size, 4);
	}

	#[test]
	fn skips_ignored_folders_without_reading_them() {
		let directory = tempfile::tempdir().unwrap();
		let (root, outside) = (directory.path().join("root"), directory.path().join("outside"));
		for path in ["lua/keep.lua", "Reference/Nested/a.exe", "Reference/notes.md", "lua/dev/b.lua", "lua/part/c.lua", ".git/config"] {
			let path = root.join(path);
			fs::create_dir_all(path.parent().unwrap()).unwrap();
			fs::write(path, b"test").unwrap();
		}
		let ignore = ["reference/*", "lua/dev", "part"].map(str::to_owned);
		assert_eq!(count_ignored(&root, &ignore).unwrap(), 2);

		// A broken link fails the scan of any folder that is read.
		fs::create_dir(&outside).unwrap();
		for folder in ["Reference/Nested", "lua/dev", ".git"] {
			link_directory(&outside, &root.join(folder).join("broken"));
		}
		fs::remove_dir(&outside).unwrap();
		let (preview, _) = ContentManifest::build(&root, &ignore, || false).unwrap().into_preview();
		assert_eq!(preview.iter().map(|entry| entry.path.as_str()).collect::<Vec<_>>(), ["lua/keep.lua", "lua/part/c.lua"]);
		assert!(matches!(ContentManifest::build(&root, &ignore[..1], || false), Err(GMAError::IOError(_))));
	}

	#[test]
	fn counts_the_files_each_pattern_matches() {
		let directory = tempfile::tempdir().unwrap();
		let root = directory.path();
		fs::create_dir_all(root.join("Dev/Nested")).unwrap();
		for path in ["Dev/a.txt", "Dev/Nested/b.TXT", "c.txt", "README.md"] {
			fs::write(root.join(path), b"test").unwrap();
		}
		let patterns = ["dev", "*.txt", "Readme.md", "missing/*"].map(str::to_owned);
		let counts = IgnoredCounts::read(root, &patterns).unwrap();
		assert_eq!(counts.patterns, [2, 3, 1, 0]);
		assert_eq!(counts.built_in.get("*.md"), Some(&1));
		assert!(!counts.built_in.contains_key("*.psd"));
		assert!(IgnoredCounts::read(&root.join("missing"), &patterns).is_err());

		let files = IgnoredFiles::read(root, "Dev", false).unwrap();
		assert_eq!((files.files, files.total), (vec!["dev/a.txt".to_owned(), "dev/nested/b.txt".to_owned()], 2));
		assert_eq!(IgnoredFiles::read(root, "README.*", true).unwrap().files, ["readme.md"]);
		// Built-in patterns don't cover folders.
		assert_eq!(IgnoredFiles::read(root, "dev", true).unwrap().total, 0);
		for i in 0..IgnoredFiles::LIMIT {
			fs::write(root.join(format!("{i}.log")), b"").unwrap();
		}
		let files = IgnoredFiles::read(root, "*", false).unwrap();
		assert_eq!((files.files.len(), files.total), (IgnoredFiles::LIMIT, IgnoredFiles::LIMIT + 4));
	}

	// macOS volumes usually treat these names as one file.
	#[cfg(not(target_os = "macos"))]
	#[test]
	fn rejects_duplicate_normalized_paths() {
		let directory = tempfile::tempdir().unwrap();
		fs::create_dir(directory.path().join("lua")).unwrap();
		// These distinct filenames lowercase identically even on case-insensitive Windows volumes.
		fs::write(directory.path().join("lua/İ.lua"), b"first").unwrap();
		fs::write(directory.path().join("lua/i\u{307}.lua"), b"second").unwrap();
		let error = ContentManifest::build(directory.path(), &[], || false).unwrap_err();
		assert!(matches!(error, GMAError::DuplicateEntry(ref path) if path == "lua/i\u{307}.lua"));
		assert_eq!(serde_json::to_value(&error).unwrap(), error.to_string());
	}

	#[cfg(target_os = "linux")]
	#[test]
	fn rejects_ascii_case_collisions() {
		let directory = tempfile::tempdir().unwrap();
		let root = directory.path();
		fs::create_dir(root.join("lua")).unwrap();
		fs::write(root.join("lua/test.lua"), b"test").unwrap();
		fs::write(root.join("lua/Test.lua"), b"duplicate").unwrap();
		assert!(matches!(ContentManifest::build(root, &[], || false), Err(GMAError::DuplicateEntry(path)) if path == "lua/test.lua"));
	}

	#[test]
	fn follows_linked_folders_and_rejects_broken_links_and_loops() {
		let directory = tempfile::tempdir().unwrap();
		let (root, outside) = (directory.path().join("root"), directory.path().join("outside"));
		fs::create_dir_all(root.join("lua")).unwrap();
		fs::create_dir_all(outside.join("Nested")).unwrap();
		fs::write(outside.join("Nested/Test.lua"), b"linked").unwrap();
		let linked = root.join("lua/linked");
		link_directory(&outside, &linked);
		let manifest = ContentManifest::build(&root, &[], || false).unwrap();
		assert_eq!(manifest.entries[0].source_path, linked.join("Nested/Test.lua"));
		let (preview, size) = manifest.into_preview();
		assert_eq!((preview.len(), preview[0].path.as_str(), size), (1, "lua/linked/nested/test.lua", 6));

		link_directory(&root, &outside.join("loop"));
		assert!(matches!(ContentManifest::build(&root, &[], || false), Err(GMAError::IOError(details)) if details.path == linked.join("loop")));
		fs::remove_dir_all(&outside).unwrap();
		assert!(matches!(ContentManifest::build(&root, &[], || false), Err(GMAError::IOError(details)) if details.path == linked));
	}

	#[cfg(unix)]
	#[test]
	fn follows_linked_files() {
		let directory = tempfile::tempdir().unwrap();
		let root = directory.path().join("root");
		fs::create_dir_all(root.join("lua")).unwrap();
		fs::write(directory.path().join("outside.lua"), b"outside").unwrap();
		std::os::unix::fs::symlink(directory.path().join("outside.lua"), root.join("lua/test.lua")).unwrap();
		let (preview, size) = ContentManifest::build(&root, &[], || false).unwrap().into_preview();
		assert_eq!((preview.len(), preview[0].path.as_str(), size), (1, "lua/test.lua", 7));
		std::os::unix::fs::symlink(directory.path().join("missing.lua"), root.join("lua/broken.lua")).unwrap();
		assert!(matches!(ContentManifest::build(&root, &[], || false), Err(GMAError::IOError(details)) if details.path == root.join("lua/broken.lua")));
	}

	#[test]
	fn rebuilding_revalidates_changed_files_and_exclusions() {
		let directory = tempfile::tempdir().unwrap();
		let root = directory.path();
		fs::create_dir(root.join("lua")).unwrap();
		fs::write(root.join("lua/test.lua"), b"test").unwrap();
		assert!(ContentManifest::build(root, &[], || false).is_ok());
		fs::write(root.join("new.exe"), b"invalid").unwrap();
		assert!(matches!(ContentManifest::build(root, &[], || false), Err(GMAError::NotWhitelisted(paths)) if paths == ["new.exe"]));
		assert!(ContentManifest::build(root, &["*.exe".to_owned()], || false).is_ok());
		assert!(matches!(
			ContentManifest::build(root, &["*".to_owned()], || false),
			Err(GMAError::NoEntries)
		));
		fs::remove_file(root.join("new.exe")).unwrap();
		fs::remove_file(root.join("lua/test.lua")).unwrap();
		assert!(matches!(ContentManifest::build(root, &[], || false), Err(GMAError::NoEntries)));
	}

	#[test]
	fn rejects_invalid_roots_and_propagates_traversal_errors() {
		let directory = tempfile::tempdir().unwrap();
		let root = directory.path().join("source");
		assert!(matches!(
			ContentManifest::build(Path::new("relative"), &[], || false),
			Err(GMAError::InvalidContentPath)
		));
		assert!(matches!(ContentManifest::build(&root, &[], || false), Err(GMAError::IOError(_))));
		fs::write(&root, b"file").unwrap();
		assert!(matches!(ContentManifest::build(&root, &[], || false), Err(GMAError::InvalidContentPath)));
		fs::remove_file(&root).unwrap();
		fs::create_dir(&root).unwrap();
		for i in 0..12 {
			fs::write(root.join(format!("{i}.exe")), b"invalid").unwrap();
		}
		let missing = root.join("missing");
		let entries = WalkDir::new(&root).into_iter().chain(WalkDir::new(&missing));
		let error = ContentManifest::collect(&root, &[], || false, entries).unwrap_err();
		assert!(matches!(error, GMAError::IOError(ref details) if details.operation == "read content directory"));
		assert!(error.to_string().contains(missing.to_str().unwrap()));
		let error = ContentManifest::build(&root, &[], || false).unwrap_err();
		assert!(matches!(error, GMAError::NotWhitelisted(paths) if paths.len() == 10 && paths[9] == "..."));
	}

	#[test]
	fn propagates_metadata_errors_for_enumerated_files() {
		let directory = tempfile::tempdir().unwrap();
		let root = directory.path();
		fs::create_dir(root.join("lua")).unwrap();
		let source = root.join("lua/test.lua");
		fs::write(&source, b"test").unwrap();
		let entries: Vec<_> = WalkDir::new(root).into_iter().collect();
		fs::remove_file(&source).unwrap();
		let error = ContentManifest::collect(root, &[], || false, entries).unwrap_err();
		assert!(matches!(error, GMAError::IOError(ref details) if details.operation == "read source metadata" && details.path == source));
	}

	#[test]
	fn manifest_scan_can_be_cancelled() {
		let directory = tempfile::tempdir().unwrap();
		assert!(matches!(ContentManifest::build(directory.path(), &[], || true), Err(GMAError::Cancelled)));
		let mut checks = 0;
		assert!(matches!(
			ContentManifest::build(directory.path(), &[], || {
				checks += 1;
				checks > 1
			}),
			Err(GMAError::Cancelled)
		));
	}
}
