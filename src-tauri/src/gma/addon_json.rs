use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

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

#[cfg(test)]
mod tests {
	use super::*;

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
