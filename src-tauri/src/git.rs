use std::{
	collections::HashSet,
	ffi::OsStr,
	path::{Path, PathBuf},
	process::{Command, Output, Stdio},
};

use serde::{Deserialize, Serialize};
use steamworks::PublishedFileId;

use crate::{gma::manifest::ContentManifest, steam::upload_records};

const COMMIT_LIMIT: &str = "--max-count=200";

/// The commit an addon was uploaded from.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Revision {
	pub commit: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Commit {
	commit: String,
	short: String,
	time: i64,
	tags: Vec<String>,
	subject: String,
	body: String,
	is_new: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct History {
	commits: Vec<Commit>,
	/// Whether the last upload's commit is known and in the current history. A rebase or another branch loses it.
	since_upload: bool,
	/// Files that would be uploaded and differ from the latest commit. None if that could not be checked safely.
	uncommitted: Option<usize>,
}

// Addon folders can come from strangers, and a repository's own config can name programs for Git to run.
// Everything here only reads, with those options off and all network access refused.
fn git(directory: &Path) -> Command {
	#[cfg(target_os = "linux")]
	let mut command = crate::path::host_command("git");
	#[cfg(not(target_os = "linux"))]
	let mut command = Command::new("git");
	#[cfg(windows)]
	{
		use std::os::windows::process::CommandExt;
		const CREATE_NO_WINDOW: u32 = 0x0800_0000;
		command.creation_flags(CREATE_NO_WINDOW);
	}
	command
		.args(["--no-pager", "--no-optional-locks", "--literal-pathspecs", "-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null", "-C"])
		.arg(directory)
		.env("GIT_ALLOW_PROTOCOL", "none")
		.env("GIT_NO_LAZY_FETCH", "1")
		.env("GIT_TERMINAL_PROMPT", "0")
		.env_remove("GIT_DIR")
		.env_remove("GIT_WORK_TREE")
		.env_remove("GIT_INDEX_FILE")
		.stdin(Stdio::null());
	command
}

fn output(directory: &Path, args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Option<Output> {
	git(directory).args(args).output().ok()
}

fn read(directory: &Path, args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Option<String> {
	let output = output(directory, args)?;
	output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

// Avoids starting Git for folders that are not in a repository.
fn in_repository(directory: &Path) -> bool {
	directory.ancestors().any(|ancestor| ancestor.join(".git").exists())
}

fn head(directory: &Path) -> Option<String> {
	if !in_repository(directory) {
		return None;
	}
	let commit = read(directory, ["rev-parse", "--verify", "--quiet", "HEAD^{commit}"])?.trim().to_owned();
	is_commit_id(&commit).then_some(commit)
}

fn is_commit_id(value: &str) -> bool {
	matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

// Checking file contents runs the configured filters, so only the user's own (such as Git LFS) are trusted.
fn has_repository_filters(directory: &Path) -> bool {
	let Some(output) = output(directory, ["config", "--show-scope", "--name-only", "--get-regexp", r"^filter\."]) else {
		return true;
	};
	match output.status.code() {
		Some(0) => String::from_utf8_lossy(&output.stdout).lines().any(|line| !line.starts_with("system\t") && !line.starts_with("global\t")),
		// No matching config
		Some(1) => false,
		_ => true,
	}
}

fn uncommitted(directory: &Path, manifest: &ContentManifest) -> Option<usize> {
	if has_repository_filters(directory) {
		return None;
	}
	let prefix = read(directory, ["rev-parse", "--show-prefix"])?;
	let prefix = prefix.trim_end_matches(['\r', '\n']);
	let status = read(directory, ["status", "--porcelain=v1", "-z", "--untracked-files=all", "--ignore-submodules=all", "--no-renames", "--", "."])?;
	let uploaded: HashSet<&str> = manifest.entries().iter().map(|entry| entry.archive_path.as_str()).collect();
	Some(
		status
			.split('\0')
			.filter_map(|entry| entry.get(3..)?.strip_prefix(prefix))
			.filter(|path| uploaded.contains(path.to_lowercase().as_str()))
			.count(),
	)
}

pub fn revision(directory: &Path) -> Option<Revision> {
	let directory = dunce::canonicalize(directory).ok()?;
	Some(Revision { commit: head(&directory)? })
}

fn commits(directory: &Path) -> Option<Vec<Commit>> {
	let log = read(
		directory,
		["log", "--no-merges", "--no-show-signature", "--no-color", "--encoding=UTF-8", "--decorate-refs=refs/tags", COMMIT_LIMIT, "--format=%H%x1f%h%x1f%ct%x1f%D%x1f%s%x1f%b%x1e", "HEAD", "--", "."],
	)?;
	Some(
		log.split('\x1e')
			.filter_map(|entry| {
				let mut fields = entry.trim_start().splitn(6, '\x1f');
				Some(Commit {
					commit: fields.next().filter(|commit| !commit.is_empty())?.to_owned(),
					short: fields.next()?.to_owned(),
					time: fields.next()?.parse().ok()?,
					tags: fields.next()?.split(", ").filter_map(|name| name.strip_prefix("tag: ")).map(str::to_owned).collect(),
					subject: fields.next()?.to_owned(),
					body: fields.next()?.trim().replace("\r\n", "\n"),
					is_new: false,
				})
			})
			.collect(),
	)
}

/// None when the commit is not in the current history.
fn commits_since(directory: &Path, commit: &str) -> Option<HashSet<String>> {
	if !is_commit_id(commit) || !output(directory, ["merge-base", "--is-ancestor", commit, "HEAD"])?.status.success() {
		return None;
	}
	Some(read(directory, ["rev-list".to_owned(), format!("{commit}..HEAD")])?.lines().map(str::to_owned).collect())
}

fn history(directory: &Path, last_upload: Option<Revision>, ignore: &[String]) -> Option<History> {
	// Starting Git is slow on Windows, so the independent questions are asked at the same time.
	let (commits, since, uncommitted) = std::thread::scope(|scope| {
		let commits = scope.spawn(|| commits(directory));
		let since = scope.spawn(|| commits_since(directory, &last_upload?.commit));
		let uncommitted = ContentManifest::build(directory, ignore, || false).ok().and_then(|manifest| uncommitted(directory, &manifest));
		(commits.join().unwrap(), since.join().unwrap(), uncommitted)
	});
	let mut commits = commits?;
	if let Some(since) = &since {
		for commit in &mut commits {
			commit.is_new = since.contains(&commit.commit);
		}
	}
	Some(History { commits, since_upload: since.is_some(), uncommitted })
}

/// None when the folder is not in a repository or Git is not available.
#[tauri::command]
pub async fn git_history(content_path: PathBuf, addon_id: Option<PublishedFileId>, addon_ignore: Vec<String>) -> Result<Option<History>, String> {
	tauri::async_runtime::spawn_blocking(move || {
		let Ok(directory) = dunce::canonicalize(&content_path) else { return Ok(None) };
		if !in_repository(&directory) {
			return Ok(None);
		}
		let last_upload = addon_id.map(upload_records::revision).transpose()?.flatten();
		let mut ignore = app_data!().settings.read().ignore_for(&directory);
		ignore.extend(addon_ignore);
		Ok(history(&directory, last_upload, &ignore))
	})
	.await
	.map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::fs;

	fn run(directory: &Path, args: &[&str]) {
		let output = Command::new("git")
			.args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false", "-C"])
			.arg(directory)
			.args(args)
			.output()
			.unwrap();
		assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
	}

	fn repository() -> (tempfile::TempDir, PathBuf) {
		let root = tempfile::tempdir().unwrap();
		let addon = root.path().join("My Addon");
		fs::create_dir_all(addon.join("lua")).unwrap();
		fs::write(addon.join("lua/One.lua"), "1").unwrap();
		run(root.path(), &["init", "-q"]);
		run(root.path(), &["add", "."]);
		run(root.path(), &["commit", "-q", "-m", "First"]);
		(root, dunce::canonicalize(addon).unwrap())
	}

	#[test]
	fn marks_commits_to_the_addon_folder_since_the_last_upload() {
		let (root, addon) = repository();
		let first = revision(&addon).unwrap();
		run(root.path(), &["tag", "-a", "v1", "-m", "Release"]);
		fs::write(root.path().join("other.txt"), "x").unwrap();
		run(root.path(), &["add", "."]);
		run(root.path(), &["commit", "-q", "-m", "Outside the addon"]);
		fs::write(addon.join("lua/One.lua"), "22").unwrap();
		run(root.path(), &["commit", "-q", "-a", "-m", "Fix doors", "-m", "They were stuck."]);

		let known = history(&addon, Some(first), &[]).unwrap();
		assert!(known.since_upload);
		let summary: Vec<_> = known.commits.iter().map(|commit| (commit.subject.as_str(), commit.body.as_str(), commit.tags.join(","), commit.is_new)).collect();
		assert_eq!(summary, [("Fix doors", "They were stuck.", String::new(), true), ("First", "", "v1".to_owned(), false)]);

		for last_upload in [None, Some(Revision { commit: "0".repeat(40) }), Some(Revision { commit: "--all".into() })] {
			let unknown = history(&addon, last_upload, &[]).unwrap();
			assert!(!unknown.since_upload && unknown.commits.iter().all(|commit| !commit.is_new));
		}
	}

	#[test]
	fn counts_only_uncommitted_files_that_are_uploaded() {
		let (_root, addon) = repository();
		let count = |ignore: &[String]| uncommitted(&addon, &ContentManifest::build(&addon, ignore, || false).unwrap());
		assert_eq!(count(&[]), Some(0));
		fs::write(addon.join("lua/One.lua"), "22").unwrap();
		fs::write(addon.join("lua/two.lua"), "2").unwrap();
		fs::write(addon.join("lua/skip.lua"), "3").unwrap();
		assert_eq!(count(&["lua/skip.lua".into()]), Some(2));
	}

	#[test]
	fn never_runs_programs_named_by_the_repository() {
		let (root, addon) = repository();
		let marker = root.path().join("ran");
		let program = format!("echo ran > '{}'", marker.display().to_string().replace('\\', "/"));
		fs::write(root.path().join(".gitattributes"), "* filter=evil\n").unwrap();
		run(root.path(), &["config", "filter.evil.clean", &program]);
		run(root.path(), &["config", "core.fsmonitor", &program]);
		fs::write(addon.join("lua/One.lua"), "9").unwrap();

		let history = history(&addon, None, &[]).unwrap();
		assert_eq!(history.uncommitted, None);
		assert_eq!(history.commits.len(), 1);
		assert!(!marker.exists());
	}

	#[test]
	fn folders_outside_a_repository_have_no_history() {
		let root = tempfile::tempdir().unwrap();
		assert!(head(root.path()).is_none());
	}
}
