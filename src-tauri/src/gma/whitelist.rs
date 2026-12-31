// https://github.com/garrynewman/bootil/blob/beb4cec8ad29533965491b767b177dc549e62d23/src/3rdParty/globber.cpp
// https://github.com/Facepunch/gmad/blob/master/include/AddonWhiteList.h

use rayon::prelude::*;
use std::{
	collections::HashMap,sync::LazyLock, time::Duration};

const ADDON_WHITELIST_OFFLINE: &[&str] = &[
	"lua/*.lua",
	"scenes/*.vcd",
	"particles/*.pcf",
	"resource/fonts/*.ttf",
	"scripts/vehicles/*.txt",
	"resource/localization/*/*.properties",
	"maps/*.bsp",
	"maps/*.lmp",
	"maps/*.nav",
	"maps/*.ain",
	"maps/thumb/*.png",
	"sound/*.wav",
	"sound/*.mp3",
	"sound/*.ogg",
	"materials/*.vmt",
	"materials/*.vtf",
	"materials/*.png",
	"materials/*.jpg",
	"materials/*.jpeg",
	"materials/colorcorrection/*.raw",
	"models/*.mdl",
	"models/*.phy",
	"models/*.ani",
	"models/*.vvd",
	"models/*.vtx",
	"!models/*.sw.vtx",
	"!models/*.360.vtx",
	"!models/*.xbox.vtx",
	"gamemodes/*/*.txt",
	"!gamemodes/*/*/*.txt",
	"gamemodes/*/*.fgd",
	"!gamemodes/*/*/*.fgd",
	"gamemodes/*/logo.png",
	"gamemodes/*/icon24.png",
	"gamemodes/*/gamemode/*.lua",
	"gamemodes/*/entities/effects/*.lua",
	"gamemodes/*/entities/weapons/*.lua",
	"gamemodes/*/entities/entities/*.lua",
	"gamemodes/*/backgrounds/*.png",
	"gamemodes/*/backgrounds/*.jpg",
	"gamemodes/*/backgrounds/*.jpeg",
	"gamemodes/*/content/models/*.mdl",
	"gamemodes/*/content/models/*.phy",
	"gamemodes/*/content/models/*.ani",
	"gamemodes/*/content/models/*.vvd",
	"gamemodes/*/content/models/*.vtx",
	"!gamemodes/*/content/models/*.sw.vtx",
	"!gamemodes/*/content/models/*.360.vtx",
	"!gamemodes/*/content/models/*.xbox.vtx",
	"gamemodes/*/content/materials/*.vmt",
	"gamemodes/*/content/materials/*.vtf",
	"gamemodes/*/content/materials/*.png",
	"gamemodes/*/content/materials/*.jpg",
	"gamemodes/*/content/materials/*.jpeg",
	"gamemodes/*/content/materials/colorcorrection/*.raw",
	"gamemodes/*/content/scenes/*.vcd",
	"gamemodes/*/content/particles/*.pcf",
	"gamemodes/*/content/resource/fonts/*.ttf",
	"gamemodes/*/content/scripts/vehicles/*.txt",
	"gamemodes/*/content/resource/localization/*/*.properties",
	"gamemodes/*/content/maps/*.bsp",
	"gamemodes/*/content/maps/*.nav",
	"gamemodes/*/content/maps/*.ain",
	"gamemodes/*/content/maps/thumb/*.png",
	"gamemodes/*/content/sound/*.wav",
	"gamemodes/*/content/sound/*.mp3",
	"gamemodes/*/content/sound/*.ogg",
	"data_static/*.txt",
	"data_static/*.dat",
	"data_static/*.json",
	"data_static/*.xml",
	"data_static/*.csv",
	"shaders/fxc/*.vcs",
];

pub const DEFAULT_IGNORE: &[&str] = &[
	".git/*",
	"*.psd",
	"*.pdn",
	"*.xcf",
	"*.kra",
	"*.svn",
	"*.ini",
	"*.rtf",
	"*.pdf",
	"*.log",
	"*.prt",
	"*.vmf",
	"*.vmx",
	".DS_Store",
	".gitignore",
	".gitmodules",
	".gitattributes",
	".vscode/*",
	".github/*",
	".vs/*",
	".idea/*",
	".svn/*",
	".hg/*",
	".claude/*",
	".codex/*",
	".agents/*",
	".cursor/*",
	".gemini/*",
	".windsurf/*",
	".cursorrules",
	".windsurfrules",
	"*.code-workspace",
	".env",
	".luarc.json",
	".luacheckrc",
	"stylua.toml",
	".stylua.toml",
	"selene.toml",
	".editorconfig",
	"LICENSE",
	"LICENSE.*",
	"license",
	"license.*",
	"README",
	"README.*",
	"readme",
	"readme.*",
	"CHANGELOG",
	"CHANGELOG.*",
	"changelog",
	"changelog.*",
	"*.md",
	"addon.json",
	"addon.txt",
	"addon.jpg",
	"thumbs.db",
	"desktop.ini",
	"*/.DS_Store",
	"*/thumbs.db",
	"*/desktop.ini",
	".gitkeep",
	"*/.gitkeep",
	"*/.gitignore",
	"*.blend",
	"*.blend1",
	"*.smd",
	"*.qc",
	"*.qci",
	"*.dmx",
	"*.fbx",
	"*.tga",
	"*.tmp",
	"models/*.sw.vtx",
	"models/*.360.vtx",
	"models/*.xbox.vtx",
	"gamemodes/*/content/models/*.sw.vtx",
	"gamemodes/*/content/models/*.360.vtx",
	"gamemodes/*/content/models/*.xbox.vtx",
];

pub static ADDON_WHITELIST: LazyLock<&'static [&'static str]> = LazyLock::new(download_addon_whitelist);

fn download_addon_whitelist() -> &'static [&'static str] {
	if std::env::var_os("ADDON_WHITELIST_OFFLINE").is_some() {
		return ADDON_WHITELIST_OFFLINE;
	}

	crate::http::agent(Duration::from_secs(2))
		.get("https://raw.githubusercontent.com/Facepunch/gmad/master/include/AddonWhiteList.h")
		.call()
		.map_err(std::io::Error::other)
		.and_then(|mut response| response.body_mut().read_to_string().map_err(std::io::Error::other))
		.and_then(|response| {
			let mut wildcard = Vec::new();

			let captures = regex::Regex::new(r#"static +const +char\* +Wildcard\s*\[\s*\]\s*=\s*\{\s*([\s\S]*?)\s*NULL,?\s*};"#)
				.unwrap()
				.captures(response.leak())
				.and_then(|captures| captures.get(1))
				.ok_or_else(|| std::io::Error::other("Failed to parse addon whitelist"))?;

			let line_regex = regex::Regex::new(r#""(.+?)","#).unwrap();

			for line in captures.as_str().lines() {
				let line = line.trim();
				if line.is_empty() {
					continue;
				} else if line == "NULL" {
					break;
				} else if let Some(capture) = line_regex.captures(line) {
					let glob = capture.get(1).unwrap().as_str();
					wildcard.push(&*glob.to_string().leak());
				}
			}

			if wildcard.is_empty() {
				return Err(std::io::Error::other("Failed to parse addon whitelist (empty)"));
			}

			if !wildcard.contains(&"lua/*.lua") {
				// This should definitely be in there, so if it isn't, something has gone wrong. Probably.
				return Err(std::io::Error::other("Failed to parse addon whitelist (missing lua/*.lua)"));
			}

			println!("Downloaded up to date addon whitelist ({} patterns)", wildcard.len());

			Ok(&*wildcard.leak())
		})
		.map_err(|err| {
			wprintln!("Failed to download addon whitelist, using the built-in copy: {}", err);
			err
		})
		.unwrap_or(ADDON_WHITELIST_OFFLINE)
}

const WILD_BYTE: u8 = b'*';
const QUESTION_BYTE: u8 = b'?';
const EXCLAMATION_BYTE: u8 = b'!';

pub(super) fn globber(wild: &str, str: &str) -> bool {
	let wild = wild.as_bytes();
	let path = str.as_bytes();

	let mut w = 0usize;
	let mut s = 0usize;
	let mut star_w: Option<usize> = None;
	let mut star_s = 0usize;

	while s < path.len() {
		if w < wild.len() && wild[w] == WILD_BYTE {
			star_w = Some(w);
			star_s = s;
			w += 1;
		} else if w < wild.len() && (wild[w] == QUESTION_BYTE || wild[w] == path[s]) {
			w += 1;
			s += 1;
		} else if let Some(sw) = star_w {
			w = sw + 1;
			star_s += 1;
			s = star_s;
		} else {
			return false;
		}
	}

	while w < wild.len() && wild[w] == WILD_BYTE {
		w += 1;
	}

	w == wild.len()
}

/// Check if a path is allowed in a GMA file
pub fn check(str: &str) -> bool {
	let mut valid = false;

	for glob in ADDON_WHITELIST.iter() {
		if glob.as_bytes().first() == Some(&EXCLAMATION_BYTE) {
			if globber(&glob[1..], str) {
				valid = false;
			}
		} else if !valid && globber(glob, str) {
			valid = true;
		}
	}

	valid
}

static NORMALIZED_IGNORE: LazyLock<Vec<String>> = LazyLock::new(|| DEFAULT_IGNORE.iter().map(|glob| glob.to_lowercase()).collect());

pub fn filter_default_ignored(str: &str) -> bool {
	let path = str.to_lowercase();
	for glob in NORMALIZED_IGNORE.iter() {
		if globber(glob, &path) {
			return false;
		}
	}

	true
}

/// Puts custom globs in the form archive paths have, lowercase with forward slashes, for `is_ignored`
pub fn normalize_ignore(ignore: &[String]) -> Vec<String> {
	ignore.iter().map(|glob| glob.trim().replace('\\', "/").trim_matches('/').to_lowercase()).collect()
}

/// Check if a path, or a folder it is in, matches a custom glob
pub fn matches_ignore(path: &str, glob: &str) -> bool {
	// A trailing wildcard already covers everything inside a matching folder.
	globber(glob, path) || (!glob.ends_with('*') && path.match_indices('/').any(|(end, _)| globber(glob, &path[..end])))
}

/// Check if a path is ignored by a list of custom globs
pub fn is_ignored(path: &str, ignore: &[String]) -> bool {
	ignore.iter().any(|glob| matches_ignore(path, glob))
}

/// Check if a glob covers everything a folder can contain
fn covers_folder(path: &str, glob: &str) -> bool {
	glob.ends_with('*') && globber(glob, &format!("{path}/"))
}

/// Check if everything in a folder is ignored by a list of custom globs
pub fn is_ignored_folder(path: &str, ignore: &[String]) -> bool {
	ignore.iter().any(|glob| covers_folder(path, glob) || (!glob.ends_with('*') && matches_ignore(path, glob)))
}

/// Check if everything in a folder is ignored by the built-in globs, which only cover folders with a trailing wildcard
pub fn is_default_ignored_folder(path: &str) -> bool {
	NORMALIZED_IGNORE.iter().any(|glob| covers_folder(path, glob))
}

/// How many paths each built-in glob matches, without the ones that match none
pub fn count_default_ignored(paths: &[String]) -> HashMap<&'static str, usize> {
	DEFAULT_IGNORE
		.par_iter()
		.map(|&glob| {
			let normalized = glob.to_lowercase();
			(glob, paths.iter().filter(|path| globber(&normalized, path)).count())
		})
		.filter(|(_, count)| *count > 0)
		.collect()
}

#[test]
fn test_whitelist() {
	let good: &'static [&'static str] = &[
		"lua/test.lua",
		"lua/lol/test.lua",
		"lua/lua/testing.lua",
		"gamemodes/test/something.txt",
		"gamemodes/test/content/sound/lol.wav",
		"materials/lol.jpeg",
		"gamemodes/the_gamemode_name/backgrounds/file_name.jpg",
		"gamemodes/my_base_defence/backgrounds/1.jpg",
	];

	let bad: &'static [&'static str] = &[
		"test.lua",
		"lua/test.exe",
		"lua/lol/test.exe",
		"gamemodes/test",
		"gamemodes/test/something",
		"gamemodes/test/something/something.exe",
		"gamemodes/test/content/sound/lol.vvv",
		"materials/lol.vvv",
	];

	for good in good {
		assert!(check(good), "{}", good);
	}

	for glob in ADDON_WHITELIST.iter().filter(|g| !g.starts_with('!')) {
		let path = glob.replace('*', "test");
		assert!(check(&path), "{}", path);
	}

	for glob in ADDON_WHITELIST.iter().filter(|g| !g.starts_with('!')) {
		let path = glob.replace('*', "a");
		assert!(check(&path), "{}", path);
	}

	for bad in bad {
		assert!(!check(bad));
	}
}

#[test]
fn test_ignore() {
	let ignored: &'static [&'static str] = &[
		".git/index",
		".git/info/exclude",
		".git/logs/head",
		".git/logs/refs/heads/4.0.0",
		".git/logs/refs/heads/master",
		".git/logs/refs/remotes/origin/4.0.0",
		".git/logs/refs/remotes/origin/cracker",
		".git/logs/refs/remotes/origin/cracker-no-minigames",
		".git/logs/refs/remotes/origin/master",
		".git/objects/00/007c75922055623f4177467fd50a7d573c2c86",
		"blah.psd",
		"some/location/blah.psd",
		"some/blah/blah.pdn",
		"hi.xcf",
		"addon.jpg",
		"addon.json",
		"AGENTS.md",
		"docs/notes.md",
		"CHANGELOG",
		"changelog.txt",
		".claude/settings.local.json",
		".codex/config.toml",
		".agents/skills/review/SKILL.md",
		".cursorrules",
		".gitkeep",
		"materials/models/.gitkeep",
		"lua/autorun/.DS_Store",
		"lua/.gitignore",
		".luarc.json",
		"source/model.blend",
		"source/model.qc",
	];

	for ignored in ignored {
		assert!(!filter_default_ignored(ignored));
	}

	let default_ignore: Vec<String> = DEFAULT_IGNORE.iter().cloned().map(|x| x.to_string()).collect();
	for ignored in ignored {
		assert!(is_ignored(ignored, &default_ignore));
	}

	assert!(is_ignored("lol.txt", &["lol.txt".to_string()]));
	assert!(is_ignored("lua/hello.lua", &["lua/*.lua".to_string()]));
	assert!(is_ignored("lua/hello.lua", &["lua/*".to_string()]));
	assert!(!is_ignored("lol.txt", &[]));
}

#[test]
fn custom_ignore_covers_folders_and_ignores_case() {
	let ignore = |glob: &str| normalize_ignore(&[glob.to_string()]);
	for (glob, path) in [
		("README.md", "readme.md"),
		("Steam", "steam/icon.png"),
		("dev", "dev/nested/notes.txt"),
		("/Source\\Maps/", "source/maps/test.vmf"),
		("*/dev", "lua/dev/test.lua"),
	] {
		assert!(is_ignored(path, &ignore(glob)), "{} {}", glob, path);
	}
	for (glob, path) in [("dev", "developer/test.lua"), ("dev", "lua/dev/test.lua"), ("dev", "dev.lua"), ("", "lua/test.lua"), ("/", "lua/test.lua")] {
		assert!(!is_ignored(path, &ignore(glob)), "{} {}", glob, path);
	}
}

#[test]
fn ignored_folders_have_no_files_to_keep() {
	let folder = |path: &str, glob: &str| is_ignored_folder(path, &normalize_ignore(&[glob.to_string()]));
	for (glob, path) in [("reference/*", "reference"), ("reference/*", "reference/nested"), ("dev", "dev"), ("*/dev", "lua/dev"), ("*", "lua"), ("lua/a*", "lua/abc")] {
		assert!(folder(path, glob), "{} {}", glob, path);
	}
	for (glob, path) in [("reference/*", "lua/reference"), ("dev/a*", "dev"), ("dev/*.txt", "dev"), ("*.gitkeep", "lua"), ("lua/?*", "lua"), ("", "lua")] {
		assert!(!folder(path, glob), "{} {}", glob, path);
	}
	assert!(is_default_ignored_folder(".git"));
	assert!(!is_default_ignored_folder("license"));
	assert!(!is_default_ignored_folder("models"));
}

#[test]
fn default_ignore_keeps_addon_content() {
	for path in ["lua/autorun/changelog.lua", "lua/agents/init.lua", "materials/readme.vmt", "lua/claude/sh_init.lua", "materials/.claude.png"] {
		assert!(filter_default_ignored(path), "{}", path);
		assert!(check(path), "{}", path);
	}
}

#[test]
fn test_exclusions() {
	assert!(check("models/player.vtx"));
	assert!(check("models/weapons/gun.vtx"));

	assert!(!check("models/player.sw.vtx"));
	assert!(!check("models/player.360.vtx"));
	assert!(!check("models/player.xbox.vtx"));
	assert!(!check("models/weapons/gun.sw.vtx"));

	assert!(check("gamemodes/test/content/models/player.vtx"));
	assert!(!check("gamemodes/test/content/models/player.sw.vtx"));
	assert!(!check("gamemodes/test/content/models/player.360.vtx"));
	assert!(!check("gamemodes/test/content/models/player.xbox.vtx"));

	assert!(check("gamemodes/sandbox/info.txt"));
	assert!(check("gamemodes/sandbox/sandbox.fgd"));
	assert!(!check("gamemodes/sandbox/nested/info.txt"));
	assert!(!check("gamemodes/sandbox/entities/weapons/info.txt"));
}

#[test]
fn test_globber_no_oob() {
	assert!(!globber("LICENSE", "LICENSE.bak"));
	assert!(!globber(".gitignore", ".gitignore.bak"));
	assert!(!globber("addon.json", "addon.json.bak"));
	assert!(!globber("a", "abcdef"));
	assert!(globber("LICENSE", "LICENSE"));

	assert!(filter_default_ignored(".gitignore.bak"));
	assert!(filter_default_ignored("thumbs.db.bak"));
	assert!(!filter_default_ignored(".gitignore"));
	assert!(!filter_default_ignored("thumbs.db"));

	assert!(!is_ignored("LICENSE.bak", &["LICENSE".to_string()]));
	assert!(is_ignored("LICENSE", &["LICENSE".to_string()]));
}
