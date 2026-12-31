//! Screenshots, videos, and content labels on an addon's Workshop page.

use std::{
	cell::Cell,
	collections::HashSet,
	ffi::{c_char, CString},
	io::Read,
	path::{Path, PathBuf},
	time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use steamworks::{sys, PublishedFileId, SteamError};

use super::{
	browse::{await_call_while, run_query, with_interfaces, youtube_id, QueryHandle},
	publishing::IconInput,
	workshop::WorkshopVisibility,
};
use crate::GMOD_APP_ID;

// Uploading images can take much longer than other changes, so this only counts time without progress.
const UPLOAD_STALL_TIMEOUT: Duration = Duration::from_secs(120);
const IMAGE_SOURCE_MAX_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
	Image,
	Youtube,
	Other,
}

/// `value` is an image address or a video ID.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Media {
	pub(super) kind: MediaKind,
	pub(super) value: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentLabel {
	Nudity,
	Violence,
	AdultOnly,
	Gratuitous,
	Mature,
}

const LABELS: [(ContentLabel, sys::EUGCContentDescriptorID); 5] = [
	(ContentLabel::Nudity, sys::EUGCContentDescriptorID::k_EUGCContentDescriptor_NudityOrSexualContent),
	(ContentLabel::Violence, sys::EUGCContentDescriptorID::k_EUGCContentDescriptor_FrequentViolenceOrGore),
	(ContentLabel::AdultOnly, sys::EUGCContentDescriptorID::k_EUGCContentDescriptor_AdultOnlySexualContent),
	(ContentLabel::Gratuitous, sys::EUGCContentDescriptorID::k_EUGCContentDescriptor_GratuitousSexualContent),
	(ContentLabel::Mature, sys::EUGCContentDescriptorID::k_EUGCContentDescriptor_AnyMatureContent),
];

impl ContentLabel {
	fn descriptor(self) -> sys::EUGCContentDescriptorID {
		LABELS.iter().find(|(label, _)| *label == self).unwrap().1
	}
}

#[derive(Default)]
pub(super) struct PageExtras {
	pub(super) media: Vec<Media>,
	pub(super) labels: Vec<ContentLabel>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "value")]
pub enum NewMedia {
	Image(String),
	Youtube(String),
}

impl NewMedia {
	fn kind(&self) -> MediaKind {
		match self {
			Self::Image(_) => MediaKind::Image,
			Self::Youtube(_) => MediaKind::Youtube,
		}
	}
}

#[derive(Deserialize)]
pub struct Replacement {
	index: u32,
	media: NewMedia,
}

/// Indexes are positions in `original`, the list these changes were made against.
#[derive(Deserialize)]
pub struct MediaChanges {
	original: Vec<Media>,
	replaced: Vec<Replacement>,
	removed: Vec<u32>,
	added: Vec<NewMedia>,
}

#[derive(Debug, PartialEq)]
enum Staged {
	Image(PathBuf),
	Video(String),
}

#[derive(Default)]
pub(super) struct StagedMedia {
	replaced: Vec<(u32, Staged)>,
	/// Highest index first, so that no removal moves an item that is still to be removed.
	removed: Vec<u32>,
	added: Vec<Staged>,
	directory: Option<tempfile::TempDir>,
}

pub(super) struct PageUpdate {
	pub(super) visibility: Option<WorkshopVisibility>,
	pub(super) media: Option<StagedMedia>,
	pub(super) labels: Vec<(ContentLabel, bool)>,
}

impl PageUpdate {
	pub(super) fn is_empty(&self) -> bool {
		self.visibility.is_none() && self.media.is_none() && self.labels.is_empty()
	}
}

pub(super) fn label_changes(original: &[ContentLabel], desired: &[ContentLabel]) -> Vec<(ContentLabel, bool)> {
	LABELS
		.iter()
		.filter(|(label, _)| original.contains(label) != desired.contains(label))
		.map(|(label, _)| (*label, desired.contains(label)))
		.collect()
}

pub(super) fn same_labels(left: &[ContentLabel], right: &[ContentLabel]) -> bool {
	label_changes(left, right).is_empty()
}

impl MediaChanges {
	/// Steam edits these by position, so any difference could change the wrong item.
	pub(super) fn conflicts_with(&self, current: &[Media]) -> bool {
		self.original != current
	}

	pub(super) fn validate(&self) -> Result<(), String> {
		let mut changed = HashSet::new();
		let kinds = self.replaced.iter().map(|replacement| (replacement.index, Some(replacement.media.kind())));
		for (index, replacement) in kinds.chain(self.removed.iter().map(|index| (*index, None))) {
			let current = self
				.original
				.get(index as usize)
				.ok_or("A screenshot or video is no longer there. Reload before saving.")?;
			if !changed.insert(index) || current.kind == MediaKind::Other || replacement.is_some_and(|kind| kind != current.kind) {
				return Err("A screenshot or video can't be changed that way. Reload before saving.".into());
			}
		}
		let new = self.replaced.iter().map(|replacement| &replacement.media).chain(&self.added);
		for media in new {
			if matches!(media, NewMedia::Youtube(id) if !youtube_id(id)) {
				return Err("Enter a valid YouTube link or video ID.".into());
			}
		}
		Ok(())
	}

	pub(super) fn stage(self, parent: &Path) -> Result<StagedMedia, String> {
		let directory = std::fs::create_dir_all(parent)
			.and_then(|()| tempfile::Builder::new().prefix("nwmpublisher-media-").tempdir_in(parent))
			.map_err(|error| format!("Could not prepare the screenshots in {}: {error}", parent.display()))?;
		let mut count = 0;
		let mut stage = |media| match media {
			NewMedia::Youtube(id) => Ok(Staged::Video(id)),
			NewMedia::Image(data) => {
				count += 1;
				IconInput::Preview { data }
					.stage_as(directory.path(), &format!("screenshot-{count}"))
					.map(Staged::Image)
					.map_err(|error| match error.as_str() {
						"ERR_ICON_TOO_LARGE" | "ERR_ICON_INVALID_FORMAT" => "Screenshots must be JPG, PNG, or GIF images under 1 MB.".to_owned(),
						_ => format!("Could not prepare a screenshot: {error}"),
					})
			}
		};
		let replaced = self
			.replaced
			.into_iter()
			.map(|replacement| Ok((replacement.index, stage(replacement.media)?)))
			.collect::<Result<_, String>>()?;
		let added = self.added.into_iter().map(&mut stage).collect::<Result<_, String>>()?;
		let mut removed = self.removed;
		removed.sort_unstable_by(|left, right| right.cmp(left));
		Ok(StagedMedia {
			replaced,
			removed,
			added,
			directory: Some(directory),
		})
	}
}

/// Every position is read, including kinds the app can't edit, because Steam's edits go by position.
fn read_media(query: &QueryHandle, index: u32) -> Result<Vec<Media>, String> {
	(0..query.preview_count(index))
		.map(|position| {
			let (kind, value) = query.preview(index, position).ok_or("Could not read the addon's screenshots and videos. Try again.")?;
			let kind = match kind {
				0 if value.starts_with("https://") => MediaKind::Image,
				1 if youtube_id(&value) => MediaKind::Youtube,
				_ => MediaKind::Other,
			};
			Ok(Media { kind, value })
		})
		.collect()
}

fn read_labels(query: &QueryHandle, index: u32) -> Vec<ContentLabel> {
	// Read as integers, since Steam may add labels this version doesn't know.
	let mut found = [0i32; 32];
	let count = unsafe { sys::SteamAPI_ISteamUGC_GetQueryUGCContentDescriptors(query.ugc, query.handle, index, found.as_mut_ptr().cast(), found.len() as u32) };
	let found = &found[..(count as usize).min(found.len())];
	LABELS
		.iter()
		.filter(|(_, descriptor)| found.contains(&(*descriptor as i32)))
		.map(|(label, _)| *label)
		.collect()
}

pub(super) fn page_extras(id: PublishedFileId) -> Result<PageExtras, String> {
	let mut ids = [id.0];
	run_query(
		|ugc| unsafe { sys::SteamAPI_ISteamUGC_CreateQueryUGCDetailsRequest(ugc, ids.as_mut_ptr(), 1) },
		|query| unsafe {
			query.option(sys::SteamAPI_ISteamUGC_SetAllowCachedResponse(query.ugc, query.handle, 0), "cache setting")?;
			query.option(sys::SteamAPI_ISteamUGC_SetReturnAdditionalPreviews(query.ugc, query.handle, true), "preview request")
		},
		|query, completed| {
			if completed.m_unNumResultsReturned != 1 {
				return Err(format!("Workshop item {} is unavailable. It may be private or deleted.", id.0));
			}
			Ok(PageExtras {
				media: read_media(query, 0)?,
				labels: read_labels(query, 0),
			})
		},
	)
}

/// Sends everything as one update, so Steam applies all of it or none of it.
pub(super) fn update_page(id: PublishedFileId, update: PageUpdate) -> Result<(), String> {
	let mut media = update.media.unwrap_or_default();
	let stalled = Cell::new(false);
	let result = with_interfaces(|ugc, utils| unsafe {
		let handle = sys::SteamAPI_ISteamUGC_StartItemUpdate(ugc, GMOD_APP_ID.0, id.0);
		if handle == sys::k_UGCUpdateHandleInvalid {
			return Err("Steam could not start the update.".into());
		}
		let accept = |accepted: bool, what: &str| if accepted { Ok(()) } else { Err(format!("Steam did not accept the {what}.")) };
		if let Some(visibility) = update.visibility {
			let visibility = steamworks::PublishedFileVisibility::from(visibility).into();
			accept(sys::SteamAPI_ISteamUGC_SetItemVisibility(ugc, handle, visibility), "visibility")?;
		}
		for (label, on) in &update.labels {
			let accepted = if *on {
				sys::SteamAPI_ISteamUGC_AddContentDescriptor(ugc, handle, label.descriptor())
			} else {
				sys::SteamAPI_ISteamUGC_RemoveContentDescriptor(ugc, handle, label.descriptor())
			};
			accept(accepted, "content labels")?;
		}
		for (index, new) in &media.replaced {
			let text = steam_text(new)?;
			let accepted = match new {
				Staged::Image(_) => sys::SteamAPI_ISteamUGC_UpdateItemPreviewFile(ugc, handle, *index, text.as_ptr()),
				Staged::Video(_) => sys::SteamAPI_ISteamUGC_UpdateItemPreviewVideo(ugc, handle, *index, text.as_ptr()),
			};
			accept(accepted, "replaced screenshot or video")?;
		}
		for index in &media.removed {
			accept(sys::SteamAPI_ISteamUGC_RemoveItemPreview(ugc, handle, *index), "removed screenshot or video")?;
		}
		for new in &media.added {
			let text = steam_text(new)?;
			let accepted = match new {
				Staged::Image(_) => {
					sys::SteamAPI_ISteamUGC_AddItemPreviewFile(ugc, handle, text.as_ptr(), sys::EItemPreviewType::k_EItemPreviewType_Image)
				}
				Staged::Video(_) => sys::SteamAPI_ISteamUGC_AddItemPreviewVideo(ugc, handle, text.as_ptr()),
			};
			accept(accepted, "new screenshot or video")?;
		}

		let call = sys::SteamAPI_ISteamUGC_SubmitItemUpdate(ugc, handle, std::ptr::null::<c_char>());
		let mut last = None;
		let mut changed = Instant::now();
		let completed: sys::SubmitItemUpdateResult_t = await_call_while(utils, call, sys::SubmitItemUpdateResult_t_k_iCallback as i32, || {
			let (mut processed, mut total) = (0, 0);
			let status = sys::SteamAPI_ISteamUGC_GetItemUpdateProgress(ugc, handle, &mut processed, &mut total);
			if last != Some((status, processed)) {
				last = Some((status, processed));
				changed = Instant::now();
			}
			if changed.elapsed() < UPLOAD_STALL_TIMEOUT {
				return Ok(());
			}
			stalled.set(true);
			Err("Steam stopped responding. The changes may still go through; reload before trying again.".into())
		})?;
		if completed.m_eResult != sys::EResult::k_EResultOK {
			return Err(SteamError::from(completed.m_eResult).to_string());
		}
		Ok(completed.m_bUserNeedsToAcceptWorkshopLegalAgreement)
	});
	if stalled.get() {
		// Steam may still be reading the images. The startup sweep removes them later.
		if let Some(directory) = media.directory.take() {
			let _ = directory.keep();
		}
	}
	if result? {
		crate::path::open("https://steamcommunity.com/workshop/workshoplegalagreement");
	}
	Ok(())
}

fn steam_text(media: &Staged) -> Result<CString, String> {
	let text = match media {
		Staged::Image(path) => path.to_string_lossy().into_owned(),
		Staged::Video(id) => id.clone(),
	};
	CString::new(text).map_err(|_| "Text sent to Steam cannot contain null characters.".to_string())
}

fn read_image(path: &Path) -> Result<Vec<u8>, String> {
	let extension = path.extension().map(|extension| extension.to_string_lossy().to_ascii_lowercase());
	if !path.is_absolute() || !matches!(extension.as_deref(), Some("png" | "jpg" | "jpeg" | "gif")) {
		return Err("icon_failed".into());
	}
	let read = || {
		let mut bytes = Vec::new();
		std::fs::File::open(path)?.take(IMAGE_SOURCE_MAX_BYTES + 1).read_to_end(&mut bytes)?;
		Ok(bytes)
	};
	let bytes = read().map_err(|error| crate::IoError::new("read image", path, error).to_string())?;
	if bytes.len() as u64 > IMAGE_SOURCE_MAX_BYTES {
		return Err("icon_source_large".into());
	}
	match image::guess_format(&bytes) {
		Ok(image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::Gif) => Ok(bytes),
		_ => Err("icon_failed".into()),
	}
}

/// Reads an image dropped on the window, which only gives the page its path.
#[tauri::command]
pub async fn read_dropped_image(path: PathBuf) -> Result<tauri::ipc::Response, String> {
	tauri::async_runtime::spawn_blocking(move || read_image(&path).map(tauri::ipc::Response::new))
		.await
		.map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
	use super::*;

	const GIF: &str = "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw==";

	fn changes(value: serde_json::Value) -> MediaChanges {
		let mut request = serde_json::json!({
			"original": [
				{ "kind": "image", "value": "https://example.com/0" },
				{ "kind": "youtube", "value": "jHgZh4GV9G0" },
				{ "kind": "other", "value": "model" },
				{ "kind": "image", "value": "https://example.com/3" },
			],
			"replaced": [], "removed": [], "added": [],
		});
		request.as_object_mut().unwrap().extend(value.as_object().unwrap().clone());
		serde_json::from_value(request).unwrap()
	}

	#[test]
	fn media_changes_reject_wrong_positions_and_kinds() {
		for invalid in [
			serde_json::json!({ "removed": [4] }),
			serde_json::json!({ "removed": [2] }),
			serde_json::json!({ "removed": [0, 0] }),
			serde_json::json!({ "removed": [0], "replaced": [{ "index": 0, "media": { "kind": "image", "value": GIF } }] }),
			serde_json::json!({ "replaced": [{ "index": 1, "media": { "kind": "image", "value": GIF } }] }),
			serde_json::json!({ "added": [{ "kind": "youtube", "value": "not a video" }] }),
		] {
			assert!(changes(invalid.clone()).validate().is_err(), "{invalid}");
		}
		assert!(changes(serde_json::json!({ "removed": [0, 1, 3] })).validate().is_ok());
	}

	#[test]
	fn media_changes_conflict_when_the_order_changed() {
		let changes = changes(serde_json::json!({}));
		let mut current = changes.original.clone();
		assert!(!changes.conflicts_with(&current));
		current.swap(0, 3);
		assert!(changes.conflicts_with(&current));
	}

	#[test]
	fn staged_media_gets_its_own_files_and_is_removed_from_the_end() {
		let parent = tempfile::tempdir().unwrap();
		let staged = changes(serde_json::json!({
			"removed": [0, 3],
			"added": [{ "kind": "image", "value": GIF }, { "kind": "youtube", "value": "jHgZh4GV9G0" }, { "kind": "image", "value": GIF }],
		}))
		.stage(parent.path())
		.unwrap();
		assert_eq!(staged.removed, [3, 0]);
		let [Staged::Image(first), Staged::Video(video), Staged::Image(second)] = &staged.added[..] else { panic!() };
		assert_eq!(video, "jHgZh4GV9G0");
		assert!(first != second && first.is_file() && second.is_file());
		drop(staged);
		assert_eq!(std::fs::read_dir(parent.path()).unwrap().count(), 0);
	}

	#[test]
	fn only_changed_labels_are_sent() {
		use ContentLabel::*;
		assert_eq!(label_changes(&[Nudity, Violence], &[Violence, Mature]), [(Nudity, false), (Mature, true)]);
		assert!(same_labels(&[Nudity, Violence], &[Violence, Nudity]));
	}

	#[test]
	fn dropped_files_must_be_images() {
		let directory = tempfile::tempdir().unwrap();
		let fake = directory.path().join("notes.png");
		std::fs::write(&fake, b"secret text").unwrap();
		assert_eq!(read_image(&fake).unwrap_err(), "icon_failed");
		assert_eq!(read_image(&directory.path().join("notes.txt")).unwrap_err(), "icon_failed");
		assert_eq!(read_image(Path::new("image.png")).unwrap_err(), "icon_failed");
	}
}
