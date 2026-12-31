use std::{
	collections::HashMap,
	fmt::Display,
	fs::File,
	io::{BufReader, SeekFrom},
	path::{Path, PathBuf},
	time::SystemTime,
};

use byteorder::ReadBytesExt;

use serde::{Deserialize, Serialize};
use steamworks::PublishedFileId;
use thiserror::Error;

use crate::{game_addons::GameAddons, ArcBytes};

const GMA_HEADER: &[u8; 4] = b"GMAD";

#[derive(Debug, Clone, Error)]
pub enum GMAError {
	IOError(#[source] crate::IoError),
	MetadataError(String),
	FormatError,
	InvalidHeader,
	EntryNotFound,
	LZMA(String),
	Cancelled,
	NotWhitelisted(Vec<String>),
	NoEntries,
	DuplicateEntry(String),
	InvalidContentPath,
	InvalidPackageMetadata,
	InvalidPackageDestination,
	InvalidPackageFileName,
	PackageInsideSource,
	SourceChanged(PathBuf),
	UnsafeEntry(String),
	Checksum(String),
	LimitExceeded(String),
	NoSafeDestination(PathBuf),
}
impl Display for GMAError {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		use GMAError::*;
		match self {
			IOError(error) => write!(f, "ERR_IO_ERROR:{}", error),
			MetadataError(error) => write!(f, "ERR_GMA_FORMAT_ERROR:{}", error),
			FormatError => write!(f, "ERR_GMA_FORMAT_ERROR"),
			InvalidHeader => write!(f, "ERR_GMA_INVALID_HEADER"),
			EntryNotFound => write!(f, "ERR_GMA_ENTRY_NOT_FOUND"),
			LZMA(error) => write!(f, "ERR_LZMA:{}", error),
			Cancelled => write!(f, "ERR_CANCELLED"),
			NotWhitelisted(paths) => write!(f, "ERR_WHITELIST:{}", paths.join("\n")),
			NoEntries => write!(f, "ERR_NO_ENTRIES"),
			DuplicateEntry(path) => write!(f, "ERR_DUPLICATE_ENTRIES:{}", path),
			InvalidContentPath => write!(f, "ERR_INVALID_CONTENT_PATH"),
			InvalidPackageMetadata => write!(f, "ERR_PACKAGE_METADATA"),
			InvalidPackageDestination => write!(f, "ERR_PACKAGE_DESTINATION"),
			InvalidPackageFileName => write!(f, "ERR_PACKAGE_FILE_NAME"),
			PackageInsideSource => write!(f, "ERR_PACKAGE_INSIDE_SOURCE"),
			SourceChanged(path) => write!(f, "ERR_SOURCE_CHANGED:{}", path.display()),
			UnsafeEntry(path) => write!(f, "ERR_UNSAFE_ENTRY:{}", path),
			Checksum(path) => write!(f, "ERR_GMA_CHECKSUM:{}", path),
			LimitExceeded(limit) => write!(f, "ERR_ARCHIVE_LIMIT:{}", limit),
			NoSafeDestination(path) => write!(f, "ERR_NO_SAFE_DESTINATION:{}", path.display()),
		}
	}
}
impl GMAError {
	pub fn io(operation: &'static str, path: &Path, error: std::io::Error) -> Self {
		Self::IOError(crate::IoError::new(operation, path, error))
	}
}
impl Serialize for GMAError {
	fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
		serializer.serialize_str(&self.to_string())
	}
}

#[derive(Debug, Clone, Default)]
pub struct GMAFilePointers {
	metadata: u64,
	entries: u64,
	entries_list: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum GMAMetadata {
	Standard {
		#[serde(default)]
		title: String,
		#[serde(default)]
		#[serde(rename = "type")]
		addon_type: String,
		#[serde(default)]
		tags: Vec<String>,
		#[serde(default)]
		ignore: Vec<String>,
	},
	Legacy {
		title: String,
		description: String,
	},
}
impl GMAMetadata {
	pub fn title(&self) -> &str {
		match &self {
			GMAMetadata::Standard { title, .. } => title,
			GMAMetadata::Legacy { title, .. } => title,
		}
		.as_str()
	}

	pub fn addon_type(&self) -> Option<&str> {
		match &self {
			GMAMetadata::Standard { addon_type, .. } => Some(addon_type.as_str()),
			_ => None,
		}
	}

	pub fn tags(&self) -> Option<&Vec<String>> {
		match &self {
			GMAMetadata::Standard { tags, .. } => Some(tags),
			_ => None,
		}
	}
}

/// Variant order is the order of the "Type" sort, following gmad's type list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AddonType {
	Gamemode,
	Map,
	Weapon,
	Vehicle,
	Npc,
	Entity,
	Tool,
	Effects,
	Model,
	#[serde(rename = "ServerContent")]
	ServerContent,
	Other,
}
impl AddonType {
	pub const ALL: [AddonType; 11] = [
		Self::Gamemode,
		Self::Map,
		Self::Weapon,
		Self::Vehicle,
		Self::Npc,
		Self::Entity,
		Self::Tool,
		Self::Effects,
		Self::Model,
		Self::ServerContent,
		Self::Other,
	];

	pub fn of(metadata: Option<&GMAMetadata>) -> Self {
		match metadata.and_then(GMAMetadata::addon_type).map(str::to_ascii_lowercase).as_deref() {
			Some("gamemode") => Self::Gamemode,
			Some("map") => Self::Map,
			Some("weapon") => Self::Weapon,
			Some("vehicle") => Self::Vehicle,
			Some("npc") => Self::Npc,
			Some("entity") => Self::Entity,
			Some("tool") => Self::Tool,
			Some("effects") => Self::Effects,
			Some("model") => Self::Model,
			Some("servercontent") => Self::ServerContent,
			_ => Self::Other,
		}
	}
}

#[derive(Debug, Clone, Serialize)]
pub struct GMAEntry {
	pub path: String,
	pub size: u64,
	pub crc: u32,

	#[serde(skip)]
	pub index: u64,
}

pub(super) struct ByteProgress<'a> {
	pub transaction: &'a crate::Transaction,
	pub total: u64,
	done: parking_lot::Mutex<u64>,
}
impl<'a> ByteProgress<'a> {
	pub fn new(transaction: &'a crate::Transaction, total: u64) -> Self {
		Self { transaction, total, done: parking_lot::Mutex::new(0) }
	}

	pub fn advance(&self, bytes: usize) {
		// Reporting under the lock keeps progress from going backwards when several threads write.
		let mut done = self.done.lock();
		*done += bytes as u64;
		self.transaction.progress(*done as f64 / self.total.max(1) as f64);
	}
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GMAFile {
	#[serde(serialize_with = "serde_canonicalize")]
	pub path: PathBuf,
	pub size: u64,

	pub id: Option<PublishedFileId>,

	#[serde(flatten)]
	pub metadata: Option<GMAMetadata>,

	pub entries: Option<HashMap<String, GMAEntry>>,

	#[serde(skip)]
	pub pointers: GMAFilePointers,

	#[serde(skip)]
	pub version: u8,

	pub extracted_name: String,

	#[serde(skip)]
	pub modified: Option<u64>,

	/// Set for installed addons only.
	#[serde(skip)]
	pub installed: Option<u64>,

	#[serde(skip)]
	pub membuffer: Option<ArcBytes>,

	#[serde(skip)]
	pub spool: Option<std::sync::Arc<tempfile::NamedTempFile>>,
}
impl std::fmt::Debug for GMAFile {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("GMAFile")
			.field("path", &self.path)
			.field("size", &self.size)
			.field("id", &self.id)
			.field("metadata", &self.metadata)
			.field("entries", &self.entries)
			.field("pointers", &self.pointers)
			.field("version", &self.version)
			.field("extracted_name", &self.extracted_name)
			.field("modified", &self.modified)
			.finish()
	}
}
impl PartialEq for GMAFile {
	fn eq(&self, other: &Self) -> bool {
		self.path == other.path
	}
}
impl Eq for GMAFile {}
impl PartialOrd for GMAFile {
	fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
		Some(self.cmp(other))
	}
}
impl Ord for GMAFile {
	fn cmp(&self, other: &Self) -> std::cmp::Ordering {
		self.modified.cmp(&other.modified).reverse()
	}
}

impl GMAFile {
	fn read_header<P: AsRef<Path>>(mut f: GMAReader, path: P) -> Result<GMAFile, GMAError> {
		let mut gma = GMAFile {
			size: crate::stream_len(&mut *f).map_err(|error| GMAError::io("measure archive", path.as_ref(), error))?,
			path: path.as_ref().to_owned(),
			id: None,
			metadata: None,
			entries: None,
			pointers: GMAFilePointers::default(),
			version: 0,
			extracted_name: String::new(),
			modified: None,
			installed: None,
			membuffer: None,
			spool: None,
		};

		let mut header_buf = [0; 4];
		f.read_exact(&mut header_buf)
			.map_err(|error| GMAError::io("read header", &gma.path, error))?;
		if &header_buf != GMA_HEADER {
			return Err(GMAError::InvalidHeader);
		}

		gma.version = f.read_u8().map_err(|error| GMAError::io("read version", &gma.path, error))?;
		if gma.version > 3 { return Err(GMAError::FormatError); }

		gma.pointers.metadata = f
			.seek(SeekFrom::Current(0))
			.map_err(|error| GMAError::io("seek metadata", &gma.path, error))?;

		gma.compute_extracted_name();

		if let GMAReader::MemBuffer(buf) = f {
			gma.membuffer = Some(buf.into_inner());
		}

		Ok(gma)
	}

	pub fn open<P: AsRef<Path>>(path: P) -> Result<GMAFile, GMAError> {
		main_thread_forbidden!();
		let file = File::open(path.as_ref()).map_err(|error| GMAError::io("open archive", path.as_ref(), error))?;
		GMAFile::read_header(GMAReader::Disk(BufReader::new(file)), path)
	}

	pub fn set_ws_id(&mut self, id: PublishedFileId) {
		let compute = self.id.is_some() || self.metadata.is_some();

		self.id = Some(id);

		if compute {
			self.compute_extracted_name();
		} else {
			self.extracted_name.push('_');
			self.extracted_name.push_str(&id.0.to_string());
		}
	}

	fn compute_extracted_name(&mut self) {
		let mut extracted_name = String::new();
		let mut underscored = false;

		{
			let name = match self.metadata {
				Some(ref metadata) => match metadata {
					GMAMetadata::Legacy { title, .. } | GMAMetadata::Standard { title, .. } => title.to_lowercase(),
				},
				None => match self.path.file_name() {
					Some(file_name) => file_name.to_string_lossy().to_lowercase(),
					None => match SystemTime::now().duration_since(SystemTime::UNIX_EPOCH) {
						Ok(unix) => format!("nwmpublisher_extracted_{}", unix.as_secs()),
						Err(_) => "nwmpublisher_extracted".into(),
					},
				},
			};

			extracted_name.reserve(name.len());

			let mut first = true;
			for char in name.chars() {
				if char.is_alphanumeric() {
					underscored = false;
					extracted_name.push(char);
				} else if !underscored && !first {
					underscored = true;
					extracted_name.push('_');
				}
				first = false;
			}
		}

		if self.id.is_none() {
			if let Some(file_name) = self.path.file_name() {
				let _file_name = file_name.to_string_lossy().to_lowercase();
				let file_name = _file_name.strip_suffix(".gma").unwrap_or(&_file_name);
				let found_id = GameAddons::get_ws_id(file_name);
				if found_id.is_some() {
					self.id = found_id;
				}
			}
		}

		if let Some(id) = self.id {
			let id_str = id.0.to_string();
			if !underscored {
				extracted_name.reserve(id_str.len() + 1);
				extracted_name.push('_');
				extracted_name.push_str(&id_str);
			} else {
				extracted_name.reserve(id_str.len());
				extracted_name.push_str(&id_str);
			}
		} else if underscored {
			extracted_name.pop();
		}

		if extracted_name.is_empty() {
			extracted_name = match SystemTime::now().duration_since(SystemTime::UNIX_EPOCH) {
				Ok(unix) => format!("nwmpublisher_extracted_{}", unix.as_secs()),
				Err(_) => "nwmpublisher_extracted".into(),
			};
		}

		self.extracted_name = extracted_name;
	}
}

fn serde_canonicalize<S>(path: &PathBuf, serializer: S) -> Result<S::Ok, S::Error>
where
	S: serde::Serializer,
{
	match dunce::canonicalize(path) {
		Ok(path) => path.serialize(serializer),
		Err(_) => path.serialize(serializer),
	}
}

pub mod whitelist;
pub use whitelist::*;

mod output;
mod staging;
pub mod extract;
pub use extract::*;

pub mod read;
pub use read::*;

pub mod write;
pub mod filename;
pub mod addon_json;
pub mod workshop;

pub mod manifest;

mod vtf;

pub mod preview;

#[cfg(test)]
mod tests {
	use super::*;
	use std::{error::Error, io};

	#[test]
	fn addon_types_are_read_from_metadata_ignoring_case() {
		let standard = |addon_type: &str| GMAMetadata::Standard { title: String::new(), addon_type: addon_type.into(), tags: Vec::new(), ignore: Vec::new() };
		assert_eq!(AddonType::of(Some(&standard("Weapon"))), AddonType::Weapon);
		assert_eq!(AddonType::of(Some(&standard("servercontent"))), AddonType::ServerContent);
		assert_eq!(AddonType::of(Some(&standard("unknown"))), AddonType::Other);
		assert_eq!(AddonType::of(Some(&GMAMetadata::Legacy { title: String::new(), description: String::new() })), AddonType::Other);
		assert_eq!(AddonType::of(None), AddonType::Other);
		assert_eq!(serde_json::to_value(AddonType::ALL).unwrap(), serde_json::json!(["gamemode", "map", "weapon", "vehicle", "npc", "entity", "tool", "effects", "model", "ServerContent", "other"]));
	}

	#[test]
	fn io_errors_preserve_context_source_and_wire_message() {
		let path = Path::new("C:/addons/test.gma");
		let error = GMAError::io("read archive", path, io::Error::new(io::ErrorKind::PermissionDenied, "access denied"));
		assert_eq!(error.to_string(), "ERR_IO_ERROR:read archive \"C:/addons/test.gma\": access denied");
		assert!(error.source().unwrap().source().is_some());
		assert_eq!(serde_json::to_value(error.clone()).unwrap(), error.to_string());
	}

	#[test]
	fn truncated_headers_retain_the_read_failure() {
		let error = GMAFile::read_header(GMAReader::MemBuffer(std::io::Cursor::new(vec![b'G'].into())), "test.gma").unwrap_err();
		assert!(
			matches!(error, GMAError::IOError(ref details) if details.operation == "read header" && details.source.kind() == io::ErrorKind::UnexpectedEof)
		);
	}
}
