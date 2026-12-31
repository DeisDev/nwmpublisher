use std::{
	collections::HashMap,
	io::Write,
	path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use super::write::{ADDON_TAGS, ADDON_TYPES};
use crate::IoError;

pub const MAX_TAGS: usize = 3;

/// The file gmad reads an addon's details from.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct AddonJson {
	pub title: Option<String>,
	#[serde(rename = "type")]
	pub addon_type: Option<String>,
	#[serde(default)]
	pub tags: Vec<String>,
	#[serde(default)]
	pub ignore: Vec<String>,
}

#[derive(Debug)]
pub enum AddonJsonError {
	Read(IoError),
	Invalid(PathBuf, serde_json::Error),
}

impl AddonJson {
	/// None when the folder has no addon.json.
	pub fn read(folder: &Path) -> Result<Option<Self>, AddonJsonError> {
		let path = folder.join("addon.json");
		match std::fs::read_to_string(&path) {
			Ok(text) => serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(&text)).map(Some).map_err(|error| AddonJsonError::Invalid(path, error)),
			Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
			Err(error) => Err(AddonJsonError::Read(IoError::new("read addon.json", &path, error))),
		}
	}

	/// Drops what the publish form cannot show, so the user picks a replacement there.
	fn supported(self) -> Self {
		let mut tags = Vec::with_capacity(MAX_TAGS);
		for tag in self.tags.iter().filter_map(|tag| canonical(&ADDON_TAGS, tag)) {
			if tags.len() < MAX_TAGS && !tags.contains(&tag) {
				tags.push(tag);
			}
		}
		Self {
			title: self.title.map(|title| title.trim().to_owned()),
			addon_type: self.addon_type.and_then(|addon_type| canonical(&ADDON_TYPES, &addon_type)),
			tags,
			ignore: self.ignore,
		}
	}
}

pub fn canonical(values: &[&'static str], value: &str) -> Option<String> {
	values.iter().find(|candidate| candidate.eq_ignore_ascii_case(value.trim())).map(|candidate| (*candidate).to_owned())
}

#[tauri::command]
pub fn read_addon_json(content_path: PathBuf) -> Result<Option<AddonJson>, String> {
	match AddonJson::read(&content_path) {
		Ok(json) => Ok(json.map(AddonJson::supported)),
		Err(AddonJsonError::Read(error)) => Err(error.to_string()),
		Err(AddonJsonError::Invalid(_, error)) => Err(error.to_string()),
	}
}

/// Cuts a pattern out of the ignore list and leaves the rest of the text exactly as it was.
fn without_ignore(text: &str, pattern: &str) -> Result<String, serde_json::Error> {
	let mut text = text.to_owned();
	loop {
		let json = text.strip_prefix('\u{feff}').unwrap_or(&text);
		let fields: HashMap<String, &RawValue> = serde_json::from_str(json)?;
		let Some(list) = fields.get("ignore") else { return Ok(text) };
		let entries: Vec<&RawValue> = serde_json::from_str(list.get())?;
		let patterns: Vec<String> = serde_json::from_str(list.get())?;
		let Some(index) = patterns.iter().position(|other| other == pattern) else { return Ok(text) };

		// Raw values borrow from the text, so their addresses give their positions.
		let start = |value: &RawValue| value.get().as_ptr() as usize - text.as_ptr() as usize;
		let end = |value: &RawValue| start(value) + value.get().len();
		let cut = if let Some(next) = entries.get(index + 1) {
			start(entries[index])..start(next)
		} else if index > 0 {
			end(entries[index - 1])..end(entries[index])
		} else {
			start(list) + 1..end(list) - 1
		};
		text.replace_range(cut, "");
	}
}

/// Removes a pattern from the folder's addon.json and returns the patterns left in it.
#[tauri::command]
pub fn remove_addon_json_ignore(content_path: PathBuf, pattern: String) -> Result<Vec<String>, String> {
	let path = content_path.join("addon.json");
	// Replacing a link would leave the file it points to unchanged.
	let path = dunce::canonicalize(&path).map_err(|error| IoError::new("open addon.json", &path, error).to_string())?;
	let text = std::fs::read_to_string(&path).map_err(|error| IoError::new("read addon.json", &path, error).to_string())?;
	let changed = without_ignore(&text, &pattern).map_err(|error| error.to_string())?;
	if changed != text {
		let write = || -> std::io::Result<()> {
			let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(&content_path))?;
			file.write_all(changed.as_bytes())?;
			file.as_file().set_permissions(path.metadata()?.permissions())?;
			file.as_file().sync_all()?;
			file.persist(&path)?;
			Ok(())
		};
		write().map_err(|error| IoError::new("save addon.json", &path, error).to_string())?;
	}
	Ok(read_addon_json(content_path)?.map(|json| json.ignore).unwrap_or_default())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn removing_a_pattern_keeps_the_rest_of_the_file() {
		let folder = tempfile::tempdir().unwrap();
		let path = folder.path().join("addon.json");
		let remove = |pattern: &str| remove_addon_json_ignore(folder.path().to_owned(), pattern.to_owned());
		let before = "\u{feff}{\r\n\t\"custom\": {\"ignore\": [\"dev\"]},\r\n\t\"ignore\": [\r\n\t\t\"d\\u0065v\",\r\n\t\t\"Café [1], *\",\r\n\t\t\"*.psd\",\r\n\t\t\"dev\"\r\n\t],\r\n\t\"title\" : \"Mine\"\r\n}\r\n";
		std::fs::write(&path, before).unwrap();

		assert_eq!(remove("missing").unwrap().len(), 4);
		assert_eq!(std::fs::read_to_string(&path).unwrap(), before);

		assert_eq!(remove("dev").unwrap(), ["Café [1], *", "*.psd"]);
		let after = before.replace("\"d\\u0065v\",\r\n\t\t", "").replace(",\r\n\t\t\"dev\"", "");
		assert_eq!(std::fs::read_to_string(&path).unwrap(), after);

		remove("*.psd").unwrap();
		assert!(remove("Café [1], *").unwrap().is_empty());
		assert_eq!(std::fs::read_to_string(&path).unwrap(), "\u{feff}{\r\n\t\"custom\": {\"ignore\": [\"dev\"]},\r\n\t\"ignore\": [],\r\n\t\"title\" : \"Mine\"\r\n}\r\n");
		assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);

		std::fs::write(&path, "{\"ignore\": [\"dev\"").unwrap();
		assert!(remove("dev").is_err());
		assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"ignore\": [\"dev\"");
		std::fs::remove_file(&path).unwrap();
		assert!(remove("dev").is_err());
	}

	#[test]
	fn form_details_keep_only_supported_values() {
		let folder = tempfile::tempdir().unwrap();
		let read = || read_addon_json(folder.path().to_owned());
		assert!(read().unwrap().is_none());

		std::fs::write(folder.path().join("addon.json"), "\u{feff}{\"title\":\" My Addon \",\"type\":\"servercontent\",\"tags\":[\"Fun\",\"cars\",\"fun\",\"build\",\"water\",\"comic\"],\"ignore\":[\"*.psd\"]}").unwrap();
		let json = read().unwrap().unwrap();
		assert_eq!((json.title.as_deref(), json.addon_type.as_deref()), (Some("My Addon"), Some("ServerContent")));
		assert_eq!((json.tags, json.ignore), (vec!["fun".to_owned(), "build".to_owned(), "water".to_owned()], vec!["*.psd".to_owned()]));

		std::fs::write(folder.path().join("addon.json"), "{\"type\":\"weapons\"}").unwrap();
		let json = read().unwrap().unwrap();
		assert!(json.title.is_none() && json.addon_type.is_none() && json.tags.is_empty() && json.ignore.is_empty());

		std::fs::write(folder.path().join("addon.json"), "{").unwrap();
		assert!(read().is_err());
	}
}
