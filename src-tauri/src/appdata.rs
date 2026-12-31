use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use std::{
	cell::Cell,
	collections::{HashMap, HashSet},
	fs::{self, File, OpenOptions},
	io::{Seek, SeekFrom, Write},
	path::{Path, PathBuf},
	sync::atomic::{AtomicBool, Ordering},
};

use crate::{
	gma::{filename::DEFAULT_METADATA_FILE_NAME, AddonType, ExtractDestination, ExtractionOverwriteMode},
	steam::workshop::WorkshopVisibility,
	RwLockCow,
};

use crate::{steam::translations::Translations, APP_NAME, APP_VERSION, GMOD_APP_ID, NIGHTLY_VERSION};
use parking_lot::{Mutex, RwLock, RwLockReadGuard};
use serde::{Deserialize, Serialize};
use steamworks::PublishedFileId;

static USER_DATA_DIR: std::sync::LazyLock<PathBuf> = std::sync::LazyLock::new(|| {
	dirs::data_dir()
		.unwrap_or_else(|| std::env::current_exe().unwrap_or_else(|_| std::env::temp_dir()))
		.join(APP_NAME)
});
static APP_SETTINGS_PATH: std::sync::LazyLock<PathBuf> = std::sync::LazyLock::new(|| {
	dirs::config_dir()
		.unwrap_or_else(|| dirs::data_dir().unwrap_or_else(|| std::env::current_exe().unwrap_or_else(|_| std::env::temp_dir())))
		.join(APP_NAME)
		.join("settings.json")
});
static LEGACY_APP_SETTINGS_PATH: std::sync::LazyLock<PathBuf> = std::sync::LazyLock::new(|| {
	dirs::config_dir()
		.unwrap_or_else(|| dirs::data_dir().unwrap_or_else(|| std::env::current_exe().unwrap_or_else(|_| std::env::temp_dir())))
		.join("gmpublisher/settings.json")
});
static TEMP_DIR: std::sync::LazyLock<PathBuf> = std::sync::LazyLock::new(|| temp_base_dir().join(APP_NAME));
static DOWNLOADS_DIR: std::sync::LazyLock<Option<PathBuf>> = std::sync::LazyLock::new(dirs::download_dir);
/// Whether nwmpublisher already had settings of its own when it started.
/// Evaluated before anything can write settings, so it stays true for the whole run.
static HAD_SETTINGS_FILE: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| APP_SETTINGS_PATH.is_file());
static SETTINGS_COMMIT: std::sync::LazyLock<Mutex<()>> = std::sync::LazyLock::new(|| Mutex::new(()));
static SETTINGS_RECOVERY: std::sync::LazyLock<RwLock<Option<String>>> = std::sync::LazyLock::new(|| RwLock::new(None));

/// Whether the legacy settings offer has been answered in this run.
/// Importing reloads the webview rather than restarting the process, so without this the
/// offer would keep coming back until the app was closed and opened again.
static MIGRATION_RESOLVED: AtomicBool = AtomicBool::new(false);

// Sandboxed Steam builds (Flatpak, Nix) have a private /tmp, so they cannot read uploads staged there.
#[cfg(target_os = "linux")]
pub(crate) fn temp_base_dir() -> PathBuf {
	dirs::cache_dir().unwrap_or_else(std::env::temp_dir)
}
#[cfg(not(target_os = "linux"))]
pub(crate) fn temp_base_dir() -> PathBuf {
	std::env::temp_dir()
}

pub(crate) fn default_temp_dir() -> &'static Path {
	&TEMP_DIR
}

#[derive(Debug)]
pub struct OpenCount(Cell<u32>);
unsafe impl Send for OpenCount {}
unsafe impl Sync for OpenCount {}
impl OpenCount {
	fn init() -> OpenCount {
		OpenCount(Cell::new(0))
	}

	fn increment(&self) {
		self.0.set(
			(|| -> Result<u32, std::io::Error> {
				let mut count_file = app_data!().user_data_dir().to_owned();
				fs::create_dir_all(&count_file)?;

				count_file.push(".open_count");

				let mut f = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(count_file)?;

				let count = f.read_u32::<LittleEndian>().unwrap_or(0) + 1;

				f.seek(SeekFrom::Start(0))?;
				f.write_u32::<LittleEndian>(count)?;

				Ok(count)
			})()
			.unwrap_or(0),
		);
	}
}
impl serde::Serialize for OpenCount {
	fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
	where
		S: serde::Serializer,
	{
		serializer.serialize_u32(self.0.get())
	}
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum WorkshopUpdateMode {
	Description,
	Package,
}

/// How Git commits are written when inserted into a changelog.
#[derive(Debug, Default, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ChangelogCommitStyle {
	#[default]
	Subjects,
	Hashes,
	Messages,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum PreviewLayout {
	Vertical,
	Horizontal,
}

const PREVIEW_SPLIT_RANGE: std::ops::RangeInclusive<f64> = 0.1..=0.9;

const THREAD_RANGE: std::ops::RangeInclusive<usize> = 1..=64;
const BUFFER_SIZE_KIB_RANGE: std::ops::RangeInclusive<usize> = 8..=16384;
const LZMA_MEMORY_MIB_RANGE: std::ops::RangeInclusive<usize> = 16..=4096;

fn performance_range(key: &str) -> Option<std::ops::RangeInclusive<usize>> {
	match key {
		"worker_threads" | "extraction_jobs" | "extraction_threads" | "download_threads" | "packing_jobs" => Some(THREAD_RANGE),
		"buffer_size_kib" => Some(BUFFER_SIZE_KIB_RANGE),
		"lzma_memory_mib" => Some(LZMA_MEMORY_MIB_RANGE),
		_ => None,
	}
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Performance {
	pub worker_threads: usize,
	pub extraction_jobs: usize,
	pub extraction_threads: usize,
	pub download_threads: usize,
	pub packing_jobs: Option<usize>,
	pub buffer_size_kib: usize,
	pub lzma_memory_mib: usize,
	pub sync_extracted_files: bool,
}
impl Default for Performance {
	fn default() -> Self {
		let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
		Self {
			worker_threads: cpus.saturating_sub(2).max(2),
			extraction_jobs: 2,
			extraction_threads: (cpus / 2).clamp(1, 8),
			download_threads: 2,
			packing_jobs: None,
			buffer_size_kib: 64,
			lzma_memory_mib: 256,
			sync_extracted_files: true,
		}
	}
}
impl Performance {
	pub fn buffer_size(&self) -> usize {
		self.buffer_size_kib * 1024
	}

	pub fn lzma_memory_limit(&self) -> u64 {
		self.lzma_memory_mib as u64 * 1024 * 1024
	}
}

#[derive(Debug, Default, Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum SizeUnit {
	#[default]
	Iec,
	Si,
}

/// The pages in the sidebar, by their names in `NavSidebar.svelte`, or the last one used.
#[derive(Debug, Default, Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum StartPage {
	Last,
	#[default]
	MyWorkshop,
	BrowseWorkshop,
	Collections,
	InstalledAddons,
	Downloader,
	SizeAnalyzer,
	AddonCleaner,
}

#[derive(Debug, Default, Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
	#[default]
	System,
	Dark,
	Light,
}

#[derive(Debug, Default, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ChangelogMode {
	#[default]
	Blank,
	Template,
	LastEntered,
}

#[derive(Debug, Default, Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct ChangelogDefaults {
	pub mode: ChangelogMode,
	pub template: String,
}

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct ChangelogSettings {
	pub defaults: ChangelogDefaults,
	pub addons: HashMap<String, ChangelogDefaults>,
	pub drafts: HashMap<String, String>,
}

#[derive(Serialize)]
pub struct ChangelogEditorState {
	key: String,
	defaults: ChangelogDefaults,
	addon: Option<ChangelogDefaults>,
	mode: ChangelogMode,
	text: String,
}

impl ChangelogSettings {
	fn preferences(&self, key: &str) -> &ChangelogDefaults {
		self.addons.get(key).unwrap_or(&self.defaults)
	}

	fn editor(&self, key: String) -> ChangelogEditorState {
		let preferences = self.preferences(&key);
		let text = match preferences.mode {
			ChangelogMode::Blank => String::new(),
			ChangelogMode::Template => preferences.template.clone(),
			ChangelogMode::LastEntered => self.drafts.get(&key).cloned().unwrap_or_default(),
		};
		ChangelogEditorState {
			addon: self.addons.get(&key).cloned(),
			mode: preferences.mode.clone(),
			defaults: self.defaults.clone(),
			key,
			text,
		}
	}

	fn remember(&mut self, key: String, text: String) -> bool {
		if self.preferences(&key).mode != ChangelogMode::LastEntered {
			return false;
		}
		if self.drafts.get(&key) == Some(&text) {
			return false;
		}
		self.drafts.insert(key, text);
		true
	}

	pub fn published(&mut self, source_key: &str, id: PublishedFileId) {
		let key = format!("workshop:{}", id.0);
		if let Some(preferences) = self.addons.get(source_key).cloned() {
			self.addons.insert(key.clone(), preferences);
		}
		if let Some(draft) = self.drafts.get(source_key).cloned() {
			self.drafts.insert(key, draft);
		}
	}
}

impl Settings {
	/// Drops what was saved for a Workshop addon. Preferences saved for its folder stay with the folder.
	pub fn forget_addon(&mut self, id: PublishedFileId) {
		let key = format!("workshop:{}", id.0);
		self.changelogs.addons.remove(&key);
		self.changelogs.drafts.remove(&key);
		self.translations.remove(&key);
		self.my_workshop_local_paths.remove(&id);
	}
}

pub fn changelog_key(addon_id: Option<PublishedFileId>, content_path: Option<PathBuf>) -> Result<String, String> {
	if let Some(id) = addon_id {
		if id.0 == 0 {
			return Err("Invalid Workshop addon ID".into());
		}
		return Ok(format!("workshop:{}", id.0));
	}
	if let Some(path) = content_path {
		let path = dunce::canonicalize(&path).map_err(|error| format!("Failed to identify addon folder {}: {}", path.display(), error))?;
		if !path.is_dir() {
			return Err(format!("Addon path is not a folder: {}", path.display()));
		}
		return Ok(format!("path:{}", path.to_string_lossy()));
	}
	Ok("new".into())
}

pub(crate) fn validate_changelog_key(key: &str) -> Result<(), String> {
	if key == "new"
		|| key.strip_prefix("workshop:").is_some_and(|id| id.parse::<u64>().is_ok_and(|id| id > 0))
		|| key
			.strip_prefix("path:")
			.is_some_and(|path| !path.contains('\0') && std::path::Path::new(path).is_absolute())
	{
		Ok(())
	} else {
		Err("Invalid changelog addon key".into())
	}
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum WorkshopSort {
	UpdatedDesc,
	UpdatedAsc,
	SubscribersDesc,
	SubscribersAsc,
	CreatedDesc,
	CreatedAsc,
	TitleAsc,
	TitleDesc,
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum CollectionsSort {
	UpdatedDesc,
	UpdatedAsc,
	CreatedDesc,
	CreatedAsc,
	TitleAsc,
	TitleDesc,
	ItemsDesc,
	ItemsAsc,
	VisitorsDesc,
	VisitorsAsc,
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum InstalledAddonsSort {
	Modified,
	Installed,
	Name,
	Size,
	Type,
}

/// Minimum width of an addon grid card, in pixels.
const ADDON_CARD_SIZE_DEFAULT: u16 = 200;
const ADDON_CARD_SIZE_MIN: u16 = 140;
const ADDON_CARD_SIZE_MAX: u16 = 300;
const INTERFACE_SCALE_MIN: u16 = 90;
const INTERFACE_SCALE_MAX: u16 = 150;

#[derive(Debug, Default, Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum BrowseView {
	#[default]
	Grid,
	List,
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum BrowseColumn {
	Author,
	Type,
	Tags,
	Size,
	Subscribers,
	Favorites,
	Rating,
	Created,
	Updated,
	Status,
}

impl BrowseColumn {
	pub const DEFAULT: [BrowseColumn; 5] = [BrowseColumn::Author, BrowseColumn::Size, BrowseColumn::Subscribers, BrowseColumn::Rating, BrowseColumn::Updated];
}

#[derive(Debug, Default, Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum AddonDeleteMode {
	#[default]
	Ask,
	Trash,
	Permanent,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
	pub temp: Option<PathBuf>,
	pub gmod: Option<PathBuf>,
	pub user_data: Option<PathBuf>,
	pub downloads: Option<PathBuf>,
	pub logs: Option<PathBuf>,

	pub sounds: bool,
	pub sound_volume: u8,
	pub notify_jobs: bool,
	pub check_updates: bool,
	pub start_page: StartPage,
	pub last_page: StartPage,
	pub discord_rich_presence: bool,

	pub window_size: (f64, f64),
	pub window_maximized: bool,

	pub extract_destination: ExtractDestination,
	pub destinations: Vec<PathBuf>,
	pub create_folder_on_extract: bool,
	pub open_folder_after_extract: bool,
	/// Lowercase, without the dot, on top of the types that always open.
	pub open_extracted_extensions: Vec<String>,
	pub extract_workshop_title: bool,
	pub extract_workshop_metadata: bool,
	pub extract_metadata_filename: String,
	pub extract_workshop_icon: bool,

	pub ignore_globs: Vec<String>,
	/// Patterns for one addon only, by the `changelog_key` of its folder.
	pub folder_ignore_globs: HashMap<String, Vec<String>>,
	pub read_addon_json: bool,

	pub my_workshop_local_paths: HashMap<PublishedFileId, PathBuf>,
	pub my_workshop_visibility: Vec<WorkshopVisibility>,
	pub my_workshop_sort: WorkshopSort,
	pub collections_visibility: Vec<WorkshopVisibility>,
	pub collections_sort: CollectionsSort,
	pub collections_sync_include_extras: bool,
	pub collections_subscribe_on_add: bool,
	pub collections_mirrors: Vec<String>,
	pub installed_addons_sort: InstalledAddonsSort,
	pub installed_addons_types: Vec<AddonType>,
	pub browse_view: BrowseView,
	pub browse_columns: Vec<BrowseColumn>,
	pub browse_filters_open: bool,
	pub addon_card_size: u16,
	pub animate_previews_on_hover: bool,
	pub show_news: bool,
	pub news_latest_only: bool,
	pub upscale_addon_icon: bool,
	pub workshop_update_mode: WorkshopUpdateMode,
	pub open_workshop_after_publish: bool,
	pub open_workshop_pages_in_app: bool,
	pub confirm_external_links: bool,
	pub trusted_link_hosts: Vec<String>,
	pub github_star_prompt_seen: bool,
	pub ignored_update_version: Option<String>,
	pub changelogs: ChangelogSettings,
	pub changelog_commit_style: ChangelogCommitStyle,
	pub translations: HashMap<String, Translations>,

	pub language: Option<String>,
	pub theme: Theme,
	/// Percent of the normal size.
	pub interface_scale: u16,
	pub size_unit: SizeUnit,

	pub extract_overwrite_mode: ExtractionOverwriteMode,
	pub addon_cleaner_permanent_delete: bool,
	pub addon_delete_mode: AddonDeleteMode,
	pub unsubscribe_delete_files: bool,
	pub bbcode_show_preview: bool,
	pub bbcode_preview_layout: PreviewLayout,
	pub bbcode_preview_first: bool,
	pub bbcode_preview_split: f64,
	pub bbcode_sync_scroll: bool,
	pub bbcode_steam_colors: bool,
	pub bbcode_syntax_highlighting: bool,
	pub bbcode_autocomplete: bool,
	pub bbcode_indent: bool,
	pub bbcode_auto_close_tags: bool,
	pub bbcode_wrap_selection: bool,
	pub bbcode_convert_pasted_changelogs: bool,
	pub bbcode_convert_pasted_markdown: bool,

	pub worker_threads: Option<usize>,
	pub extraction_jobs: Option<usize>,
	pub extraction_threads: Option<usize>,
	pub download_threads: Option<usize>,
	pub packing_jobs: Option<usize>,
	pub buffer_size_kib: Option<usize>,
	pub lzma_memory_mib: Option<usize>,
	pub sync_extracted_files: bool,

	pub color_neutral: u32,
	pub color_error: u32,
	pub color_success: u32,
	pub color_warning: u32,
}
impl Default for Settings {
	fn default() -> Self {
		Self {
			temp: None,
			gmod: None,
			user_data: None,
			downloads: None,
			logs: None,

			extract_destination: ExtractDestination::default(),
			sounds: true,
			sound_volume: 100,
			notify_jobs: true,
			check_updates: true,
			start_page: StartPage::MyWorkshop,
			last_page: StartPage::MyWorkshop,
			discord_rich_presence: true,

			window_size: (800., 600.),
			window_maximized: false,

			destinations: Vec::new(),
			create_folder_on_extract: true,
			open_folder_after_extract: true,
			open_extracted_extensions: Vec::new(),
			extract_workshop_title: false,
			extract_workshop_metadata: false,
			extract_metadata_filename: DEFAULT_METADATA_FILE_NAME.to_owned(),
			extract_workshop_icon: false,

			ignore_globs: Vec::new(),
			folder_ignore_globs: HashMap::new(),
			read_addon_json: true,
			my_workshop_local_paths: HashMap::new(),
			my_workshop_visibility: vec![
				WorkshopVisibility::Public,
				WorkshopVisibility::FriendsOnly,
				WorkshopVisibility::Private,
				WorkshopVisibility::Unlisted,
			],
			my_workshop_sort: WorkshopSort::UpdatedDesc,
			collections_visibility: vec![
				WorkshopVisibility::Public,
				WorkshopVisibility::FriendsOnly,
				WorkshopVisibility::Private,
				WorkshopVisibility::Unlisted,
			],
			collections_sort: CollectionsSort::UpdatedDesc,
			collections_sync_include_extras: false,
			collections_subscribe_on_add: false,
			collections_mirrors: Vec::new(),
			installed_addons_sort: InstalledAddonsSort::Modified,
			installed_addons_types: AddonType::ALL.to_vec(),
			browse_view: BrowseView::Grid,
			browse_columns: BrowseColumn::DEFAULT.to_vec(),
			browse_filters_open: true,
			addon_card_size: ADDON_CARD_SIZE_DEFAULT,
			animate_previews_on_hover: false,
			show_news: true,
			news_latest_only: true,
			upscale_addon_icon: true,
			workshop_update_mode: WorkshopUpdateMode::Description,
			open_workshop_after_publish: true,
			open_workshop_pages_in_app: true,
			confirm_external_links: true,
			trusted_link_hosts: Vec::new(),
			github_star_prompt_seen: false,
			ignored_update_version: None,
			changelogs: ChangelogSettings::default(),
			changelog_commit_style: ChangelogCommitStyle::default(),
			translations: HashMap::new(),

			language: None,
			theme: Theme::System,
			interface_scale: 100,
			size_unit: SizeUnit::Iec,

			extract_overwrite_mode: ExtractionOverwriteMode::default(),
			addon_cleaner_permanent_delete: false,
			addon_delete_mode: AddonDeleteMode::Ask,
			unsubscribe_delete_files: false,
			bbcode_show_preview: true,
			bbcode_preview_layout: PreviewLayout::Horizontal,
			bbcode_preview_first: false,
			bbcode_preview_split: 0.5,
			bbcode_sync_scroll: true,
			bbcode_steam_colors: true,
			bbcode_syntax_highlighting: true,
			bbcode_autocomplete: true,
			bbcode_indent: false,
			bbcode_auto_close_tags: false,
			bbcode_wrap_selection: false,
			bbcode_convert_pasted_changelogs: true,
			bbcode_convert_pasted_markdown: true,

			worker_threads: None,
			extraction_jobs: None,
			extraction_threads: None,
			download_threads: None,
			packing_jobs: None,
			buffer_size_kib: None,
			lzma_memory_mib: None,
			sync_extracted_files: true,

			color_neutral: 28103,
			color_error: 11010048,
			color_success: 3188321,
			color_warning: 13206016,
		}
	}
}
impl Settings {
	pub fn init() -> Settings {
		println!("Initializing Settings...");

		std::sync::LazyLock::force(&HAD_SETTINGS_FILE);

		match Settings::load(&APP_SETTINGS_PATH, false) {
			Ok(settings) => settings,
			Err(error) if error.downcast_ref::<std::io::Error>().is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound) => {
				println!("No settings file yet, using defaults");
				Settings::default()
			}
			Err(error) => {
				eprintln!("Could not read settings {}: {}. Using defaults until the user chooses how to recover.", APP_SETTINGS_PATH.display(), error);
				*SETTINGS_RECOVERY.write() = Some(format!("{}: {}", APP_SETTINGS_PATH.display(), error));
				Settings::default()
			}
		}
	}

	pub fn performance(&self) -> Performance {
		let default = Performance::default();
		let threads = |value: Option<usize>| value.filter(|n| THREAD_RANGE.contains(n));
		Performance {
			worker_threads: threads(self.worker_threads).unwrap_or(default.worker_threads),
			extraction_jobs: threads(self.extraction_jobs).unwrap_or(default.extraction_jobs),
			extraction_threads: threads(self.extraction_threads).unwrap_or(default.extraction_threads),
			download_threads: threads(self.download_threads).unwrap_or(default.download_threads),
			packing_jobs: threads(self.packing_jobs),
			buffer_size_kib: self.buffer_size_kib.filter(|n| BUFFER_SIZE_KIB_RANGE.contains(n)).unwrap_or(default.buffer_size_kib),
			lzma_memory_mib: self.lzma_memory_mib.filter(|n| LZMA_MEMORY_MIB_RANGE.contains(n)).unwrap_or(default.lzma_memory_mib),
			sync_extracted_files: self.sync_extracted_files,
		}
	}

	fn logs_dir(&self) -> PathBuf {
		match (&self.logs, &self.user_data) {
			(Some(logs), _) if logs.is_dir() => logs.clone(),
			(_, Some(user_data)) if user_data.is_dir() => user_data.join("logs"),
			_ => USER_DATA_DIR.join("logs"),
		}
	}

	fn load(path: &std::path::Path, sanitize: bool) -> Result<Settings, anyhow::Error> {
		let contents = fs::read_to_string(path)?;
		let mut settings: Settings = serde_json::de::from_str(&contents)?;
		if sanitize {
			settings.sanitize();
		}
		Ok(settings)
	}

	fn save(&self) -> Result<(), anyhow::Error> {
		if SETTINGS_RECOVERY.read().is_some() { anyhow::bail!("ERR_SETTINGS_RECOVERY_REQUIRED"); }
		self.save_to(&APP_SETTINGS_PATH)
	}

	fn save_to(&self, path: &Path) -> Result<(), anyhow::Error> {
		let parent = path.parent().ok_or_else(|| anyhow::anyhow!("Settings path has no parent"))?;
		fs::create_dir_all(parent)?;
		let bytes = serde_json::to_vec(self)?;
		match fs::read(path) {
			Ok(previous) => {
				if previous == bytes { return Ok(()); }
				// Never replace the known-good backup with a damaged file.
				if serde_json::from_slice::<Settings>(&previous).is_ok() {
					atomic_settings_write(&path.with_extension("json.bak"), &previous)?;
				}
			}
			Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
			Err(error) => return Err(error.into()),
		}
		atomic_settings_write(path, &bytes)?;
		Ok(())
	}

	/// The saved patterns that apply to an addon folder. Its addon.json can add more.
	pub fn ignore_for(&self, content_path: &Path) -> Vec<String> {
		let mut ignore = self.ignore_globs.clone();
		// A folder that can't be identified can't be packed either, which reports the error.
		if let Ok(key) = changelog_key(None, Some(content_path.to_owned())) {
			ignore.extend(self.folder_ignore_globs.get(&key).cloned().unwrap_or_default());
		}
		ignore
	}

	fn remember_addon_path(&mut self, id: PublishedFileId, path: Option<PathBuf>) -> Result<(), String> {
		match path {
			Some(path) if path.is_absolute() && path.is_dir() => { self.my_workshop_local_paths.insert(id, path); }
			Some(_) => return Err("ERR_INVALID_CONTENT_PATH".into()),
			None => { self.my_workshop_local_paths.remove(&id); }
		}
		Ok(())
	}

	/// Returns the folder's patterns, and whether they changed.
	fn change_folder_ignore(&mut self, key: String, pattern: String, ignored: bool) -> (Vec<String>, bool) {
		let mut patterns = self.folder_ignore_globs.remove(&key).unwrap_or_default();
		let changed = patterns.contains(&pattern) != ignored;
		if changed && ignored {
			patterns.push(pattern);
		} else if changed {
			patterns.retain(|other| *other != pattern);
		}
		if !patterns.is_empty() {
			self.folder_ignore_globs.insert(key, patterns.clone());
		}
		(patterns, changed)
	}

	fn mark_github_star_prompt_seen(&mut self) -> bool {
		!std::mem::replace(&mut self.github_star_prompt_seen, true)
	}

	pub fn sanitize(&mut self) {
		self.destinations.retain(|dir| dir.is_absolute() && dir.is_dir());
		// Missing folders are kept: the drive may be unplugged, and the publisher says when one can't be found.
		self.my_workshop_local_paths.retain(|_, dir| dir.is_absolute());
		let mut mirrors = HashSet::new();
		self.collections_mirrors.retain(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()) && mirrors.insert(id.clone()));
		let mut hosts = HashSet::new();
		self.trusted_link_hosts.retain(|host| !host.is_empty() && hosts.insert(host.clone()));
		let mut columns = HashSet::new();
		self.browse_columns.retain(|column| columns.insert(*column));
		self.addon_card_size = self.addon_card_size.clamp(ADDON_CARD_SIZE_MIN, ADDON_CARD_SIZE_MAX);
		self.interface_scale = self.interface_scale.clamp(INTERFACE_SCALE_MIN, INTERFACE_SCALE_MAX);
		self.sound_volume = self.sound_volume.min(100);

		match &self.extract_destination {
			ExtractDestination::Directory(path) => {
				if self.create_folder_on_extract || !path.is_dir() {
					self.extract_destination = ExtractDestination::NamedDirectory(path.to_owned());
				}
			}
			ExtractDestination::NamedDirectory(path) => {
				if !self.create_folder_on_extract || !path.is_dir() {
					self.extract_destination = ExtractDestination::Directory(path.to_owned());
				}
			}
			ExtractDestination::Downloads => {
				if app_data!().downloads_dir().is_none() {
					self.extract_destination = ExtractDestination::default();
				}
			}
			ExtractDestination::Addons if app_data!().gmod_dir().is_none() => {
				self.extract_destination = ExtractDestination::default();
			}
			_ => {}
		}

		self.destinations.truncate(20);
		if !crate::gma::filename::valid_metadata_file_name(&self.extract_metadata_filename) {
			self.extract_metadata_filename = DEFAULT_METADATA_FILE_NAME.to_owned();
		}
		if !PREVIEW_SPLIT_RANGE.contains(&self.bbcode_preview_split) {
			self.bbcode_preview_split = Settings::default().bbcode_preview_split;
		}
	}
}

#[derive(Debug, Serialize)]
pub struct AppData {
	pub settings: RwLock<Settings>,
	pub name: &'static str,
	pub version: &'static str,
	pub nightly_version: Option<&'static str>,
	#[cfg(any(windows, target_os = "linux"))]
	pub automatic_updates: bool,
	pub package: &'static str,
	pub open_count: OpenCount,
	performance_defaults: Performance,

	#[serde(serialize_with = "serde_temp_dir")]
	temp_dir: PathBuf,
	#[serde(serialize_with = "serde_gmod_dir")]
	gmod_dir: Option<PathBuf>,
	#[serde(serialize_with = "serde_user_data_dir")]
	user_data_dir: PathBuf,
	#[serde(serialize_with = "serde_downloads_dir")]
	downloads_dir: Option<PathBuf>,
	#[serde(serialize_with = "serde_logs_dir")]
	logs_dir: PathBuf,
}
impl AppData {
	pub fn init() -> Self {
		let settings = Settings::init();
		Self {
			settings: RwLock::new(settings),
			name: APP_NAME,
			version: APP_VERSION,
			nightly_version: NIGHTLY_VERSION,
			#[cfg(any(windows, target_os = "linux"))]
			automatic_updates: crate::updater::enabled(),
			#[cfg(any(windows, target_os = "linux"))]
			package: crate::updater::package(),
			#[cfg(not(any(windows, target_os = "linux")))]
			package: std::env::consts::OS,
			open_count: OpenCount::init(),
			performance_defaults: Performance::default(),

			// Placeholders
			temp_dir: PathBuf::new(),
			user_data_dir: PathBuf::new(),
			gmod_dir: None,
			downloads_dir: None,
			logs_dir: PathBuf::new(),
		}
	}

	pub fn send(&'static self) {
		webview_emit!("UpdateAppData", self);
	}

	pub fn gmod_dir(&self) -> Option<PathBuf> {
		println!("Locating Garry's Mod...");

		if let Some(ref gmod) = self.settings.read().gmod {
			if gmod.is_dir() {
				println!("Using user-defined path");
				return Some(gmod.to_owned());
			}
		}

		if !steam!().connected() {
			println!("Steam is not connected, parsing Steam library folders...");
			match steamlocate::locate().and_then(|steam_dir| steam_dir.find_app(GMOD_APP_ID.0)) {
				Ok(Some((app, library))) => {
					println!("Located!");
					return Some(library.resolve_app_dir(&app));
				}
				Ok(None) => println!("Garry's Mod was not found in Steam library folders."),
				Err(error) => eprintln!("Failed to locate Garry's Mod in Steam library folders: {}", error),
			}
			println!("Waiting for Steam...");
			for i in 0..3_u8 {
				sleep!(1);
				if steam!().connected() {
					println!("Steam connected!");
					break;
				} else if i == 2 {
					println!("Gave up.");
					return None;
				}
			}
		}

		println!("Getting Garry's Mod location from Steamworks...");
		let gmod: PathBuf = steam!().client().apps().app_install_dir(GMOD_APP_ID).into();
		if gmod.is_dir() {
			println!("Located!");
			Some(gmod)
		} else {
			println!("Failed.");
			None
		}
	}

	pub fn temp_dir(&self) -> RwLockCow<'_, PathBuf> {
		let lock = self.settings.read();
		if let Some(ref temp) = lock.temp {
			if temp.is_dir() {
				return RwLockCow::Locked(RwLockReadGuard::map(lock, |s| s.temp.as_ref().unwrap()));
			}
		}

		RwLockCow::Borrowed(&*TEMP_DIR)
	}

	pub fn user_data_dir(&self) -> RwLockCow<'_, PathBuf> {
		let lock = self.settings.read();
		if let Some(ref user_data) = lock.user_data {
			if user_data.is_dir() {
				return RwLockCow::Locked(RwLockReadGuard::map(lock, |s| s.user_data.as_ref().unwrap()));
			}
		}

		RwLockCow::Borrowed(&*USER_DATA_DIR)
	}

	pub fn downloads_dir(&self) -> RwLockCow<'_, Option<PathBuf>> {
		let lock = self.settings.read();
		if let Some(ref downloads) = lock.downloads {
			if downloads.is_dir() {
				return RwLockCow::Locked(RwLockReadGuard::map(lock, |s| &s.downloads));
			}
		}

		RwLockCow::Borrowed(&*DOWNLOADS_DIR)
	}

	pub fn logs_dir(&self) -> PathBuf {
		self.settings.read().logs_dir()
	}
}

#[cfg(target_os = "windows")]
const PATH_SEPARATOR: char = '\\';
#[cfg(not(target_os = "windows"))]
const PATH_SEPARATOR: char = '/';

pub struct Plugin;
impl<R: tauri::Runtime> tauri::plugin::Plugin<R> for Plugin {
	fn initialization_script(&self) -> Option<String> {
		let mut sanitized = app_data!().settings.read().clone();
		sanitized.sanitize();
		*app_data!().settings.write() = sanitized;

		let mut default_ignore: Vec<String> = crate::gma::DEFAULT_IGNORE.iter().map(|x| x.to_string()).collect();
		default_ignore.sort();

		app_data!().open_count.increment();

		Some(
			include_str!("../../app/plugins/AppData.js")
				.replacen(
					"{$_APP_DATA_$}",
					&crate::escape_single_quoted_json(serde_json::ser::to_string(&*crate::APP_DATA).unwrap()),
					1,
				)
				.replacen(
					"{$_WS_DEAD_$}",
					&crate::escape_single_quoted_json(
						serde_json::ser::to_string(&crate::WorkshopItem::from(steamworks::PublishedFileId(0))).unwrap(),
					),
					1,
				)
				.replacen(
					"{$_DEFAULT_IGNORE_GLOBS_$}",
					&crate::escape_single_quoted_json(serde_json::ser::to_string(&default_ignore).unwrap()),
					1,
				)
				.replacen("{$_PATH_SEPARATOR_$}", &crate::escape_single_quoted_json(serde_json::ser::to_string(&PATH_SEPARATOR).unwrap()), 1),
		)
	}

	fn name(&self) -> &'static str {
		"AppData"
	}
}

fn atomic_settings_write(path: &Path, bytes: &[u8]) -> Result<(), anyhow::Error> {
	let parent = path.parent().ok_or_else(|| anyhow::anyhow!("Settings path has no parent"))?;
	let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
	temporary.write_all(bytes)?;
	temporary.as_file().sync_all()?;
	temporary.persist(path).map_err(|error| error.error)?;
	#[cfg(unix)]
	File::open(parent)?.sync_all()?;
	Ok(())
}

pub fn change_settings<T>(change: impl FnOnce(&mut Settings) -> Result<T, String>) -> Result<T, String> {
	let _commit = SETTINGS_COMMIT.lock();
	let mut next = app_data!().settings.read().clone();
	let result = change(&mut next)?;
	next.save().map_err(|error| {
		eprintln!("Could not save settings: {}", error);
		format!("ERR_SETTINGS_SAVE:{}", error)
	})?;
	*app_data!().settings.write() = next;
	Ok(result)
}

fn patched_settings(settings: &Settings, patch: serde_json::Map<String, serde_json::Value>) -> Result<Settings, String> {
	let mut value = serde_json::to_value(settings).map_err(|error| error.to_string())?;
	let fields = value.as_object_mut().unwrap();
	let metadata_name = patch.contains_key("extract_metadata_filename");
	let preview_split = patch.contains_key("bbcode_preview_split");
	for (key, value) in patch {
		if !fields.contains_key(&key) || matches!(key.as_str(), "window_size" | "window_maximized" | "changelogs" | "translations" | "my_workshop_local_paths" | "folder_ignore_globs" | "github_star_prompt_seen") {
			return Err(format!("ERR_SETTINGS_FIELD:{}", key));
		}
		if let Some(range) = performance_range(&key) {
			if !value.is_null() && !value.as_u64().and_then(|n| usize::try_from(n).ok()).is_some_and(|n| range.contains(&n)) {
				return Err("ERR_SETTINGS_RANGE".into());
			}
		}
		fields.insert(key, value);
	}
	let settings: Settings = serde_json::from_value(value).map_err(|error| error.to_string())?;
	if metadata_name && !crate::gma::filename::valid_metadata_file_name(&settings.extract_metadata_filename) {
		return Err("ERR_METADATA_FILE_NAME".into());
	}
	if preview_split && !PREVIEW_SPLIT_RANGE.contains(&settings.bbcode_preview_split) {
		return Err("ERR_SETTINGS_PREVIEW_SPLIT".into());
	}
	Ok(settings)
}

#[tauri::command]
pub fn update_settings(patch: serde_json::Map<String, serde_json::Value>) -> Result<bool, String> {
	let rediscover_addons = change_settings(|settings| {
		let old_gmod = settings.gmod.clone();
		let old_logs = settings.logs_dir();
		*settings = patched_settings(settings, patch)?;
		settings.sanitize();
		let logs = settings.logs_dir();
		if logs != old_logs {
			crate::logging::relocate(logs).map_err(|error| format!("ERR_LOG_MOVE:{}", error))?;
		}
		Ok(old_gmod != settings.gmod)
	})?;
	if rediscover_addons {
		crate::game_addons::rediscover();
	}
	app_data!().send();
	Ok(true)
}

#[tauri::command]
pub fn claim_github_star_prompt(previously_shown: bool) -> Result<bool, String> {
	let first = change_settings(|settings| Ok(settings.mark_github_star_prompt_seen()))?;
	if first {
		app_data!().send();
	}
	Ok(first && !previously_shown)
}

#[tauri::command]
pub fn settings_recovery() -> Option<(String, bool)> {
	SETTINGS_RECOVERY.read().clone().map(|error| (error, Settings::load(&APP_SETTINGS_PATH.with_extension("json.bak"), false).is_ok()))
}

#[tauri::command]
pub fn recover_settings(use_backup: bool) -> Result<(), String> {
	let _commit = SETTINGS_COMMIT.lock();
	if SETTINGS_RECOVERY.read().is_none() { return Ok(()); }
	let result = (|| -> Result<Settings, anyhow::Error> {
		let settings = if use_backup { Settings::load(&APP_SETTINGS_PATH.with_extension("json.bak"), false)? } else { Settings::default() };
		let parent = APP_SETTINGS_PATH.parent().unwrap();
		let mut damaged = tempfile::Builder::new().prefix("settings-damaged-").suffix(".json").tempfile_in(parent)?;
		std::io::copy(&mut File::open(&*APP_SETTINGS_PATH)?, &mut damaged)?;
		damaged.as_file().sync_all()?;
		damaged.keep().map_err(|error| error.error)?;
		settings.save_to(&APP_SETTINGS_PATH)?;
		Ok(settings)
	})();
	let settings = result.map_err(|error| {
		eprintln!("Could not recover settings: {}", error);
		format!("ERR_SETTINGS_SAVE:{}", error)
	})?;
	println!("Recovered settings {}", if use_backup { "from the backup" } else { "by resetting them" });
	*app_data!().settings.write() = settings;
	*SETTINGS_RECOVERY.write() = None;
	// Failures are logged; recovery itself succeeded.
	crate::logging::relocate(app_data!().logs_dir()).ok();
	Ok(())
}

#[tauri::command]
pub fn get_folder_ignore(content_path: PathBuf) -> Result<Vec<String>, String> {
	let key = changelog_key(None, Some(content_path))?;
	Ok(app_data!().settings.read().folder_ignore_globs.get(&key).cloned().unwrap_or_default())
}

#[tauri::command]
pub fn change_folder_ignore(content_path: PathBuf, pattern: String, ignored: bool) -> Result<(Vec<String>, bool), String> {
	let key = changelog_key(None, Some(content_path))?;
	change_settings(|next| Ok(next.change_folder_ignore(key, pattern, ignored)))
}

#[tauri::command]
pub fn remember_addon_path(addon_id: PublishedFileId, path: Option<PathBuf>) -> Result<(), String> {
	change_settings(|next| next.remember_addon_path(addon_id, path))
}

#[tauri::command]
pub fn get_changelog(addon_id: Option<PublishedFileId>, content_path: Option<PathBuf>) -> Result<ChangelogEditorState, String> {
	let key = changelog_key(addon_id, content_path)?;
	Ok(app_data!().settings.read().changelogs.editor(key))
}

#[tauri::command]
pub fn save_changelog_defaults(key: String, global: bool, preferences: Option<ChangelogDefaults>) -> Result<ChangelogEditorState, String> {
	validate_changelog_key(&key)?;
	change_settings(|next| {
		if global {
			next.changelogs.defaults = preferences.ok_or("Global changelog defaults are required")?;
		} else if key == "new" {
			return Err("Select an addon folder before setting addon defaults".into());
		} else if let Some(preferences) = preferences {
			next.changelogs.addons.insert(key.clone(), preferences);
		} else {
			next.changelogs.addons.remove(&key);
		}
		Ok(next.changelogs.editor(key))
	})
}

#[tauri::command]
pub fn remember_changelog(key: String, text: String) -> Result<(), String> {
	validate_changelog_key(&key)?;
	change_settings(|next| { next.changelogs.remember(key, text); Ok(()) })
}

/// Whether there are settings from an older gmpublisher installation to import.
/// Only true on a first launch, so the user is never asked twice.
#[tauri::command]
pub fn legacy_settings_pending() -> bool {
	!MIGRATION_RESOLVED.load(Ordering::Relaxed) && !*HAD_SETTINGS_FILE && LEGACY_APP_SETTINGS_PATH.is_file()
}

/// Imports the settings left behind by gmpublisher's config directory.
#[tauri::command]
pub fn migrate_legacy_settings() -> Result<(), String> {
	let settings = Settings::load(&LEGACY_APP_SETTINGS_PATH, true).map_err(|error| {
		eprintln!("Could not read gmpublisher settings {}: {}", LEGACY_APP_SETTINGS_PATH.display(), error);
		format!("Failed to read gmpublisher settings: {}", error)
	})?;
	let rediscover_addons = change_settings(|current| {
		let changed = current.gmod != settings.gmod;
		*current = settings;
		Ok(changed)
	})?;
	MIGRATION_RESOLVED.store(true, Ordering::Relaxed);
	println!("Imported gmpublisher settings");
	// Failures are logged; the import itself succeeded.
	crate::logging::relocate(app_data!().logs_dir()).ok();

	if rediscover_addons {
		crate::game_addons::rediscover();
	}

	webview_emit!("UpdateAppData", &*crate::APP_DATA);

	Ok(())
}

/// Keeps the settings nwmpublisher is currently using, writing them out so that
/// the user isn't asked to migrate again on the next launch.
#[tauri::command]
pub fn dismiss_legacy_settings() -> Result<(), String> {
	change_settings(|_| Ok(()))?;
	MIGRATION_RESOLVED.store(true, Ordering::Relaxed);
	Ok(())
}

#[tauri::command]
pub fn validate_gmod(mut path: PathBuf) -> bool {
	path.push("GarrysMod");
	path.push("addons");
	path.is_absolute() && path.is_dir()
}

#[tauri::command]
pub fn window_resized(window: tauri::Window, width: f64, height: f64) -> Result<(), String> {
	// Startup restores this with `set_size`, which leaves out the title bar and borders too.
	let size = window.inner_size().and_then(|size| Ok(size.to_logical(window.scale_factor()?)))
		.map(|size| (size.width, size.height)).map_err(|error| error.to_string())?;
	if !width.is_finite() || !height.is_finite() || width <= 0. || height <= 0. { return Err("ERR_SETTINGS_WINDOW_SIZE".into()); }
	let maximized = window.is_maximized().map_err(|error| error.to_string())?;
	change_settings(|settings| {
		if !maximized { settings.window_size = size; }
		settings.window_maximized = maximized;
		Ok(())
	})
}

fn serde_gmod_dir<S>(_: &Option<PathBuf>, serializer: S) -> Result<S::Ok, S::Error>
where
	S: serde::Serializer,
{
	app_data!().gmod_dir().serialize(serializer)
}

fn serde_temp_dir<S>(_: &PathBuf, serializer: S) -> Result<S::Ok, S::Error>
where
	S: serde::Serializer,
{
	app_data!().temp_dir().serialize(serializer)
}

fn serde_user_data_dir<S>(_: &PathBuf, serializer: S) -> Result<S::Ok, S::Error>
where
	S: serde::Serializer,
{
	app_data!().user_data_dir().serialize(serializer)
}

fn serde_downloads_dir<S>(_: &Option<PathBuf>, serializer: S) -> Result<S::Ok, S::Error>
where
	S: serde::Serializer,
{
	app_data!().downloads_dir().serialize(serializer)
}

fn serde_logs_dir<S>(_: &PathBuf, serializer: S) -> Result<S::Ok, S::Error>
where
	S: serde::Serializer,
{
	app_data!().logs_dir().serialize(serializer)
}

pub fn write_tauri_settings() -> Option<()> {
	use serde_json::Value as JsonValue;
	use std::io::{BufReader, BufWriter};

	let mut settings_path = dirs::config_dir()?;
	settings_path.push(APP_NAME);

	fs::create_dir_all(&settings_path).ok()?;

	settings_path.push(".tauri-settings.json");

	if settings_path.exists() {
		let stored = {
			let mut stored: HashMap<String, JsonValue> = serde_json::from_reader(BufReader::new(File::open(&settings_path).ok()?)).ok()?;
			stored.insert("allow_notification".to_string(), JsonValue::Bool(true));
			stored
		};
		serde_json::to_writer(BufWriter::new(File::create(settings_path).ok()?), &stored).ok()?;
	} else {
		fs::write(settings_path, r#"{"allow_notification":true}"#).ok()?;
	}

	Some(())
}

#[cfg(test)]
mod tests {
	#[test]
	fn discord_presence_defaults_on_and_preserves_opt_out() {
		let settings: Settings = serde_json::from_str("{}").unwrap();
		assert!(settings.discord_rich_presence);
		let patch = serde_json::json!({ "discord_rich_presence": false }).as_object().unwrap().clone();
		let settings = super::patched_settings(&settings, patch).unwrap();
		let restored: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
		assert!(!restored.discord_rich_presence);
	}

	#[test]
	fn atomic_saves_keep_a_valid_backup_and_preserve_the_live_file_on_failure() {
		let root = tempfile::tempdir().unwrap();
		let path = root.path().join("settings.json");
		let mut settings = super::Settings::default();
		settings.save_to(&path).unwrap();
		let original = std::fs::read(&path).unwrap();
		settings.sounds = false;
		settings.save_to(&path).unwrap();
		assert_eq!(std::fs::read(path.with_extension("json.bak")).unwrap(), original);
		let current = std::fs::read(&path).unwrap();
		std::fs::remove_file(path.with_extension("json.bak")).unwrap();
		std::fs::create_dir(path.with_extension("json.bak")).unwrap();
		settings.sounds = true;
		assert!(settings.save_to(&path).is_err());
		assert_eq!(std::fs::read(&path).unwrap(), current);
	}

	#[test]
	fn field_patches_preserve_newer_window_state_paths_and_drafts() {
		let mut settings = super::Settings { window_size: (1280., 720.), ..Default::default() };
		settings.my_workshop_local_paths.insert(steamworks::PublishedFileId(7), std::path::PathBuf::from("source"));
		settings.changelogs.drafts.insert("workshop:7".into(), "draft".into());
		let patch = serde_json::json!({ "sounds": false }).as_object().unwrap().clone();
		let result = super::patched_settings(&settings, patch).unwrap();
		assert!(!result.sounds);
		assert_eq!(result.window_size, settings.window_size);
		assert_eq!(result.my_workshop_local_paths, settings.my_workshop_local_paths);
		assert_eq!(result.changelogs.drafts, settings.changelogs.drafts);
		let patch = serde_json::json!({ "my_workshop_local_paths": {} }).as_object().unwrap().clone();
		assert!(super::patched_settings(&settings, patch).is_err());
	}
	use super::{
		changelog_key, validate_changelog_key, BrowseColumn, BrowseView, ChangelogDefaults, ChangelogMode, ChangelogSettings, CollectionsSort, InstalledAddonsSort, Settings, StartPage, WorkshopSort,
		WorkshopUpdateMode, WorkshopVisibility,
	};
	use crate::gma::AddonType;
	use std::fs::{self, File};
	use steamworks::PublishedFileId;

	#[test]
	fn workshop_browsing_defaults_preserve_existing_settings() {
		let settings: Settings = serde_json::from_str(r#"{"sounds":false,"ignore_globs":["*.bak"]}"#).unwrap();
		assert_eq!(settings.my_workshop_sort, WorkshopSort::UpdatedDesc);
		assert_eq!(settings.collections_sort, CollectionsSort::UpdatedDesc);
		assert_eq!(settings.collections_visibility, settings.my_workshop_visibility);
		assert_eq!(
			settings.my_workshop_visibility,
			vec![
				WorkshopVisibility::Public,
				WorkshopVisibility::FriendsOnly,
				WorkshopVisibility::Private,
				WorkshopVisibility::Unlisted,
			]
		);
		assert!(!settings.sounds);
		assert_eq!(settings.ignore_globs, vec!["*.bak"]);
	}

	#[test]
	fn workshop_browsing_preferences_round_trip_including_no_visibility() {
		let visibility_options = ["public", "friends_only", "private", "unlisted"];
		for sort in [
			"updated_desc",
			"updated_asc",
			"subscribers_desc",
			"subscribers_asc",
			"created_desc",
			"created_asc",
			"title_asc",
			"title_desc",
		] {
			for mask in 0..16 {
				let visibility: Vec<_> = visibility_options
					.iter()
					.enumerate()
					.filter_map(|(index, value)| (mask & (1 << index) != 0).then_some(*value))
					.collect();
				let settings: Settings = serde_json::from_value(serde_json::json!({
					"my_workshop_visibility": visibility,
					"my_workshop_sort": sort,
					"sounds": false,
				}))
				.unwrap();
				let saved = serde_json::to_value(&settings).unwrap();
				assert_eq!(saved["my_workshop_visibility"], serde_json::json!(visibility));
				assert_eq!(saved["my_workshop_sort"], sort);
				let loaded: Settings = serde_json::from_value(saved).unwrap();
				assert_eq!(loaded.my_workshop_visibility, settings.my_workshop_visibility);
				assert_eq!(loaded.my_workshop_sort, settings.my_workshop_sort);
				assert!(!loaded.sounds);
			}
		}
	}

	#[test]
	fn workshop_browsing_preferences_reject_invalid_values() {
		assert!(serde_json::from_value::<Settings>(serde_json::json!({"my_workshop_sort": "invalid"})).is_err());
		assert!(serde_json::from_value::<Settings>(serde_json::json!({"my_workshop_visibility": ["invalid"]})).is_err());
		assert!(serde_json::from_value::<Settings>(serde_json::json!({"collections_sort": "invalid"})).is_err());
		assert!(serde_json::from_value::<Settings>(serde_json::json!({"collections_visibility": ["invalid"]})).is_err());
	}

	#[test]
	fn collections_preferences_round_trip() {
		for sort in ["updated_desc", "updated_asc", "created_desc", "created_asc", "title_asc", "title_desc", "items_desc", "items_asc", "visitors_desc", "visitors_asc"] {
			let settings: Settings = serde_json::from_value(serde_json::json!({
				"collections_visibility": ["unlisted"],
				"collections_sort": sort,
			}))
			.unwrap();
			let saved = serde_json::to_value(&settings).unwrap();
			assert_eq!(saved["collections_sort"], sort);
			assert_eq!(saved["collections_visibility"], serde_json::json!(["unlisted"]));
			let loaded: Settings = serde_json::from_value(saved).unwrap();
			assert_eq!(loaded.collections_sort, settings.collections_sort);
			assert_eq!(loaded.collections_visibility, vec![WorkshopVisibility::Unlisted]);
		}
	}

	#[test]
	fn collection_sync_preferences_default_round_trip_and_drop_invalid_mirrors() {
		let defaults: Settings = serde_json::from_str(r#"{"sounds":false}"#).unwrap();
		assert!(!defaults.collections_sync_include_extras);
		assert!(!defaults.collections_subscribe_on_add);
		assert!(defaults.collections_mirrors.is_empty());
		let patch = serde_json::json!({"collections_sync_include_extras": true, "collections_subscribe_on_add": true, "collections_mirrors": ["123", "abc", "", "123", "456"]});
		let mut settings = super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap();
		settings.sanitize();
		let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
		assert!(loaded.collections_sync_include_extras);
		assert!(loaded.collections_subscribe_on_add);
		assert_eq!(loaded.collections_mirrors, ["123", "456"]);
		assert!(super::patched_settings(&defaults, serde_json::from_value(serde_json::json!({"collections_mirrors": [123]})).unwrap()).is_err());
	}

	#[test]
	fn installed_addons_preferences_default_round_trip_and_reject_invalid_values() {
		let defaults: Settings = serde_json::from_str(r#"{"sounds":false}"#).unwrap();
		assert_eq!(defaults.installed_addons_sort, InstalledAddonsSort::Modified);
		assert_eq!(defaults.installed_addons_types, AddonType::ALL.to_vec());
		assert!(!defaults.extract_workshop_icon);
		let patch = serde_json::json!({"installed_addons_sort": "type", "installed_addons_types": ["map", "ServerContent", "other"], "extract_workshop_icon": true});
		let settings = super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap();
		let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
		assert_eq!(loaded.installed_addons_sort, InstalledAddonsSort::Type);
		for (value, sort) in [("installed", InstalledAddonsSort::Installed), ("name", InstalledAddonsSort::Name), ("size", InstalledAddonsSort::Size)] {
			let settings = super::patched_settings(&defaults, serde_json::from_value(serde_json::json!({ "installed_addons_sort": value })).unwrap()).unwrap();
			assert_eq!(settings.installed_addons_sort, sort);
		}
		assert_eq!(loaded.installed_addons_types, [AddonType::Map, AddonType::ServerContent, AddonType::Other]);
		assert!(loaded.extract_workshop_icon && !loaded.sounds);
		for patch in [serde_json::json!({"installed_addons_sort": "invalid"}), serde_json::json!({"installed_addons_types": ["Map"]})] {
			assert!(super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).is_err());
		}
	}

	#[test]
	fn browse_preferences_default_round_trip_and_reject_invalid_values() {
		let defaults: Settings = serde_json::from_str(r#"{"sounds":false}"#).unwrap();
		assert_eq!(defaults.browse_view, BrowseView::Grid);
		assert_eq!(defaults.browse_columns, BrowseColumn::DEFAULT.to_vec());
		assert!(defaults.browse_filters_open);
		assert_eq!(defaults.addon_card_size, 200);
		let patch = serde_json::json!({"browse_view": "list", "browse_columns": ["tags", "status", "tags"], "browse_filters_open": false, "addon_card_size": 20});
		let mut settings = super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap();
		settings.sanitize();
		let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
		assert_eq!(loaded.browse_view, BrowseView::List);
		assert_eq!(loaded.browse_columns, [BrowseColumn::Tags, BrowseColumn::Status]);
		assert!(!loaded.browse_filters_open);
		assert_eq!(loaded.addon_card_size, 140);
		for patch in [
			serde_json::json!({"browse_view": "table"}),
			serde_json::json!({"browse_columns": ["title"]}),
			serde_json::json!({"browse_filters_open": "yes"}),
			serde_json::json!({"addon_card_size": "large"}),
		] {
			assert!(super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).is_err());
		}
	}

	#[test]
	fn automatic_open_preferences_preserve_legacy_settings() {
		let settings: Settings = serde_json::from_str(r#"{"sounds":false,"ignore_globs":["*.bak"],"create_folder_on_extract":false}"#).unwrap();
		assert!(settings.open_workshop_after_publish);
		assert!(settings.open_workshop_pages_in_app);
		assert!(settings.open_folder_after_extract);
		assert!(!settings.addon_cleaner_permanent_delete);
		assert!(!settings.sounds);
		assert!(!settings.create_folder_on_extract);
		assert_eq!(settings.ignore_globs, vec!["*.bak"]);
	}

	#[test]
	fn news_shows_only_the_latest_post_by_default_and_preserves_choices() {
		let defaults: Settings = serde_json::from_str(r#"{"sounds":false}"#).unwrap();
		assert!(defaults.show_news && defaults.news_latest_only);
		let settings = super::patched_settings(&defaults, serde_json::from_value(serde_json::json!({"show_news": false, "news_latest_only": false})).unwrap()).unwrap();
		let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
		assert!(!loaded.show_news && !loaded.news_latest_only);
	}

	#[test]
	fn startup_sound_and_size_preferences_default_validate_and_round_trip() {
		let defaults: Settings = serde_json::from_str(r#"{"sounds":false}"#).unwrap();
		assert_eq!((defaults.start_page, defaults.interface_scale, defaults.sound_volume), (StartPage::MyWorkshop, 100, 100));
		assert!(defaults.notify_jobs && defaults.check_updates);
		let patch = serde_json::json!({"start_page": "last", "last_page": "addon_cleaner", "interface_scale": 400, "sound_volume": 150, "notify_jobs": false, "check_updates": false});
		let mut settings = super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap();
		settings.sanitize();
		let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
		assert_eq!((loaded.start_page, loaded.last_page), (StartPage::Last, StartPage::AddonCleaner));
		assert_eq!((loaded.interface_scale, loaded.sound_volume), (150, 100));
		assert!(!loaded.notify_jobs && !loaded.check_updates);
		for patch in [serde_json::json!({"start_page": "home"}), serde_json::json!({"interface_scale": "125"}), serde_json::json!({"sound_volume": -1})] {
			assert!(super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).is_err());
		}
	}

	#[test]
	fn extra_file_types_to_open_default_to_none_and_round_trip() {
		let defaults: Settings = serde_json::from_str(r#"{"sounds":false}"#).unwrap();
		assert!(defaults.open_extracted_extensions.is_empty());
		let patch = serde_json::json!({"open_extracted_extensions": ["lua", "vmf"]});
		let settings = super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap();
		let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
		assert_eq!(loaded.open_extracted_extensions, ["lua", "vmf"]);
	}

	#[test]
	fn unknown_links_ask_by_default_and_trusted_sites_round_trip() {
		let defaults: Settings = serde_json::from_str(r#"{"sounds":false}"#).unwrap();
		assert!(defaults.confirm_external_links);
		assert!(defaults.trusted_link_hosts.is_empty());
		let patch = serde_json::json!({"confirm_external_links": false, "trusted_link_hosts": ["example.com", "", "example.com"]});
		let mut settings = super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap();
		settings.sanitize();
		let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
		assert!(!loaded.confirm_external_links);
		assert_eq!(loaded.trusted_link_hosts, ["example.com"]);
	}

	#[test]
	fn addon_cleaner_preference_round_trips() {
		let defaults: Settings = serde_json::from_str("{}").unwrap();
		assert!(!defaults.addon_cleaner_permanent_delete);
		let settings = super::patched_settings(&defaults, serde_json::from_value(serde_json::json!({"addon_cleaner_permanent_delete": true})).unwrap()).unwrap();
		let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
		assert!(loaded.addon_cleaner_permanent_delete);
	}

	#[test]
	fn addon_removal_preferences_ask_by_default_and_round_trip() {
		let defaults: Settings = serde_json::from_str(r#"{"sounds":false}"#).unwrap();
		assert_eq!(defaults.addon_delete_mode, super::AddonDeleteMode::Ask);
		assert!(!defaults.unsubscribe_delete_files);
		let settings = super::patched_settings(&defaults, serde_json::from_value(serde_json::json!({"unsubscribe_delete_files": true})).unwrap()).unwrap();
		assert!(serde_json::from_value::<Settings>(serde_json::to_value(settings).unwrap()).unwrap().unsubscribe_delete_files);
		for (value, mode) in [("trash", super::AddonDeleteMode::Trash), ("permanent", super::AddonDeleteMode::Permanent), ("ask", super::AddonDeleteMode::Ask)] {
			let settings = super::patched_settings(&defaults, serde_json::from_value(serde_json::json!({"addon_delete_mode": value})).unwrap()).unwrap();
			let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
			assert_eq!(loaded.addon_delete_mode, mode);
		}
		assert!(super::patched_settings(&defaults, serde_json::from_value(serde_json::json!({"addon_delete_mode": "Trash"})).unwrap()).is_err());
	}

	#[test]
	fn performance_settings_default_validate_and_round_trip() {
		let defaults: Settings = serde_json::from_str(r#"{"sounds":false}"#).unwrap();
		let automatic = super::Performance::default();
		let performance = defaults.performance();
		assert_eq!((performance.worker_threads, performance.extraction_jobs, performance.download_threads), (automatic.worker_threads, 2, 2));
		assert_eq!(performance.extraction_threads, automatic.extraction_threads);
		assert_eq!(performance.packing_jobs, None);
		assert_eq!((performance.buffer_size(), performance.lzma_memory_limit()), (64 * 1024, 256 * 1024 * 1024));
		assert!(performance.sync_extracted_files);

		let patch = serde_json::json!({"extraction_threads": 3, "packing_jobs": 1, "buffer_size_kib": 1024, "lzma_memory_mib": 512, "sync_extracted_files": false});
		let settings = super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap();
		let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
		let performance = loaded.performance();
		assert_eq!((performance.extraction_threads, performance.packing_jobs, performance.buffer_size(), performance.lzma_memory_mib), (3, Some(1), 1024 * 1024, 512));
		assert!(!performance.sync_extracted_files);
		assert!(!loaded.sounds);
		let reset = super::patched_settings(&loaded, serde_json::from_value(serde_json::json!({"packing_jobs": null})).unwrap()).unwrap();
		assert_eq!(reset.performance().packing_jobs, None);

		for (key, value) in [
			("worker_threads", serde_json::json!(0)),
			("download_threads", serde_json::json!(65)),
			("extraction_jobs", serde_json::json!(-1)),
			("packing_jobs", serde_json::json!(1.5)),
			("extraction_threads", serde_json::json!("2")),
			("buffer_size_kib", serde_json::json!(4)),
			("lzma_memory_mib", serde_json::json!(8)),
		] {
			let patch = serde_json::Map::from_iter([(key.to_owned(), value)]);
			assert_eq!(super::patched_settings(&defaults, patch).unwrap_err(), "ERR_SETTINGS_RANGE", "{key}");
		}
		let damaged: Settings = serde_json::from_str(r#"{"worker_threads":1000,"buffer_size_kib":1}"#).unwrap();
		assert_eq!((damaged.performance().worker_threads, damaged.performance().buffer_size_kib), (automatic.worker_threads, 64));
		assert!(super::patched_settings(&damaged, serde_json::from_value(serde_json::json!({"sounds": true})).unwrap()).is_ok());
	}

	#[test]
	fn preview_layout_preserves_existing_settings_and_round_trips() {
		let settings: Settings = serde_json::from_value(serde_json::json!({"sounds": false})).unwrap();
		assert_eq!(settings.bbcode_preview_layout, super::PreviewLayout::Horizontal);
		assert!(!settings.sounds);
		let saved: Settings = serde_json::from_value(serde_json::to_value(Settings { bbcode_preview_layout: super::PreviewLayout::Vertical, ..Settings::default() }).unwrap()).unwrap();
		assert_eq!(saved.bbcode_preview_layout, super::PreviewLayout::Vertical);
		for layout in ["vertical", "horizontal"] {
			let settings: Settings = serde_json::from_value(serde_json::json!({"bbcode_preview_layout": layout})).unwrap();
			assert_eq!(serde_json::to_value(settings).unwrap()["bbcode_preview_layout"], layout);
		}
		assert!(serde_json::from_value::<Settings>(serde_json::json!({"bbcode_preview_layout": "invalid"})).is_err());
	}

	#[test]
	fn preview_scroll_sync_preserves_settings_and_round_trips() {
		let defaults: Settings = serde_json::from_str(r#"{"sounds":false,"bbcode_preview_layout":"horizontal"}"#).unwrap();
		assert!(defaults.bbcode_sync_scroll);
		for enabled in [false, true] {
			let patch = serde_json::json!({"bbcode_sync_scroll": enabled});
			let settings = super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap();
			let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
			assert_eq!(loaded.bbcode_sync_scroll, enabled);
			assert_eq!(loaded.bbcode_preview_layout, super::PreviewLayout::Horizontal);
			assert!(!loaded.sounds);
		}
		assert!(super::patched_settings(&defaults, serde_json::from_value(serde_json::json!({"bbcode_sync_scroll": "yes"})).unwrap()).is_err());
	}

	#[test]
	fn show_preview_defaults_on_and_round_trips() {
		let defaults: Settings = serde_json::from_str(r#"{"sounds":false}"#).unwrap();
		assert!(defaults.bbcode_show_preview);
		let patch = serde_json::json!({"bbcode_show_preview": false});
		let settings = super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap();
		let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
		assert!(!loaded.bbcode_show_preview);
		assert!(!loaded.sounds);
	}

	#[test]
	fn preview_steam_colors_default_on_and_round_trip() {
		let defaults: Settings = serde_json::from_str(r#"{"sounds":false}"#).unwrap();
		assert!(defaults.bbcode_steam_colors);
		for enabled in [false, true] {
			let patch = serde_json::json!({"bbcode_steam_colors": enabled});
			let settings = super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap();
			let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
			assert_eq!(loaded.bbcode_steam_colors, enabled);
			assert!(!loaded.sounds);
		}
	}

	#[test]
	fn ignored_update_version_survives_reloading_settings() {
		let defaults: Settings = serde_json::from_str("{}").unwrap();
		assert!(defaults.ignored_update_version.is_none());
		let patch = serde_json::json!({"ignored_update_version": "3.9.2.123"});
		let settings = super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap();
		let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
		assert_eq!(loaded.ignored_update_version.as_deref(), Some("3.9.2.123"));
	}

	#[test]
	fn github_star_prompt_seen_survives_reloading_settings() {
		let root = tempfile::tempdir().unwrap();
		let path = root.path().join("settings.json");
		std::fs::write(&path, r#"{"sounds":false}"#).unwrap();
		let mut settings = Settings::load(&path, false).unwrap();
		assert!(!settings.github_star_prompt_seen);

		assert!(settings.mark_github_star_prompt_seen());
		settings.save_to(&path).unwrap();
		let mut reloaded = Settings::load(&path, false).unwrap();
		assert!(!reloaded.mark_github_star_prompt_seen());
		assert!(!reloaded.sounds);
	}

	#[test]
	fn preview_split_and_side_validate_and_round_trip() {
		let defaults: Settings = serde_json::from_str(r#"{"sounds":false}"#).unwrap();
		assert!(!defaults.bbcode_preview_first);
		assert_eq!(defaults.bbcode_preview_split, 0.5);
		let patch = serde_json::json!({"bbcode_preview_first": true, "bbcode_preview_split": 0.25});
		let settings = super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap();
		let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
		assert!(loaded.bbcode_preview_first);
		assert_eq!(loaded.bbcode_preview_split, 0.25);
		assert!(!loaded.sounds);
		for split in [0.05, 0.95, -1.0, 2.0] {
			let patch = serde_json::json!({"bbcode_preview_split": split});
			assert_eq!(super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap_err(), "ERR_SETTINGS_PREVIEW_SPLIT", "{split}");
		}
		assert!(super::patched_settings(&defaults, serde_json::from_value(serde_json::json!({"bbcode_preview_split": "wide"})).unwrap()).is_err());
		let mut damaged: Settings = serde_json::from_str(r#"{"bbcode_preview_split":4,"bbcode_preview_first":true}"#).unwrap();
		damaged.sanitize();
		assert_eq!(damaged.bbcode_preview_split, 0.5);
		assert!(damaged.bbcode_preview_first);
		let unrelated = super::patched_settings(&damaged, serde_json::from_value(serde_json::json!({"sounds": true})).unwrap());
		assert!(unrelated.is_ok());
	}

	#[test]
	fn bbcode_editor_preferences_default_off_and_round_trip_independently() {
		let defaults: Settings = serde_json::from_str("{}").unwrap();
		assert!(!defaults.bbcode_auto_close_tags);
		assert!(!defaults.bbcode_wrap_selection);
		for (close, wrap) in [(true, false), (false, true)] {
			let patch = serde_json::json!({"bbcode_auto_close_tags": close, "bbcode_wrap_selection": wrap});
			let settings = super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap();
			let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
			assert_eq!((loaded.bbcode_auto_close_tags, loaded.bbcode_wrap_selection), (close, wrap));
		}
	}

	#[test]
	fn editor_tools_preserve_old_settings_and_round_trip_independently() {
		let defaults: Settings = serde_json::from_str(r#"{"sounds":false,"bbcode_auto_close_tags":true}"#).unwrap();
		assert!(defaults.bbcode_syntax_highlighting);
		assert!(defaults.bbcode_autocomplete);
		assert!(!defaults.bbcode_indent);
		for highlight in [false, true] {
			for complete in [false, true] {
				for indent in [false, true] {
					let patch = serde_json::json!({"bbcode_syntax_highlighting": highlight, "bbcode_autocomplete": complete, "bbcode_indent": indent});
					let settings = super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap();
					let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
					assert_eq!((loaded.bbcode_syntax_highlighting, loaded.bbcode_autocomplete, loaded.bbcode_indent), (highlight, complete, indent));
					assert!(!loaded.sounds);
					assert!(loaded.bbcode_auto_close_tags);
				}
			}
		}
		assert!(super::patched_settings(&defaults, serde_json::from_value(serde_json::json!({"bbcode_autocomplete": "yes"})).unwrap()).is_err());
	}

	#[test]
	fn paste_conversions_default_on_and_can_be_disabled_independently() {
		let defaults: Settings = serde_json::from_str("{}").unwrap();
		assert!(defaults.bbcode_convert_pasted_changelogs);
		assert!(defaults.bbcode_convert_pasted_markdown);
		for (changelogs, markdown) in [(false, true), (true, false)] {
			let patch = serde_json::json!({"bbcode_convert_pasted_changelogs": changelogs, "bbcode_convert_pasted_markdown": markdown});
			let settings = super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap();
			let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
			assert_eq!((loaded.bbcode_convert_pasted_changelogs, loaded.bbcode_convert_pasted_markdown), (changelogs, markdown));
		}
	}

	#[test]
	fn reading_addon_json_defaults_on_and_can_be_disabled() {
		let defaults: Settings = serde_json::from_str("{}").unwrap();
		assert!(defaults.read_addon_json);
		let settings = super::patched_settings(&defaults, serde_json::from_value(serde_json::json!({"read_addon_json": false})).unwrap()).unwrap();
		let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
		assert!(!loaded.read_addon_json);
	}

	#[test]
	fn theme_defaults_to_system_and_round_trips() {
		let defaults: Settings = serde_json::from_str("{}").unwrap();
		assert_eq!(defaults.theme, super::Theme::System);
		let settings = super::patched_settings(&defaults, serde_json::from_value(serde_json::json!({"theme": "light"})).unwrap()).unwrap();
		let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
		assert_eq!(loaded.theme, super::Theme::Light);
	}

	#[test]
	fn size_unit_defaults_to_iec_and_round_trips() {
		let defaults: Settings = serde_json::from_str("{}").unwrap();
		assert_eq!(defaults.size_unit, super::SizeUnit::Iec);
		let settings = super::patched_settings(&defaults, serde_json::from_value(serde_json::json!({"size_unit": "si"})).unwrap()).unwrap();
		let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
		assert_eq!(loaded.size_unit, super::SizeUnit::Si);
		assert!(serde_json::from_str::<Settings>(r#"{"size_unit":"unknown"}"#).is_err());
	}

	#[test]
	fn logs_default_to_user_data_and_use_an_existing_custom_folder() {
		let folder = tempfile::tempdir().unwrap();
		assert_eq!(serde_json::from_str::<Settings>("{}").unwrap().logs, None);
		let mut settings = Settings { user_data: Some(folder.path().to_owned()), ..Settings::default() };
		assert_eq!(settings.logs_dir(), folder.path().join("logs"));
		settings.logs = Some(folder.path().join("missing"));
		assert_eq!(settings.logs_dir(), folder.path().join("logs"));
		settings.logs = Some(folder.path().to_owned());
		assert_eq!(settings.logs_dir(), folder.path());
		let loaded: Settings = serde_json::from_value(serde_json::to_value(&settings).unwrap()).unwrap();
		assert_eq!(loaded.logs, settings.logs);
	}

	#[test]
	fn automatic_open_preferences_round_trip_independently() {
		for publish in [false, true] {
			for extract in [false, true] {
				let settings = Settings {
					open_workshop_after_publish: publish,
					open_folder_after_extract: extract,
					..Settings::default()
				};
				let saved = serde_json::to_value(&settings).unwrap();
				assert_eq!(saved["open_workshop_after_publish"], publish);
				assert_eq!(saved["open_folder_after_extract"], extract);
				let loaded: Settings = serde_json::from_value(saved).unwrap();
				assert_eq!(loaded.open_workshop_after_publish, publish);
				assert_eq!(loaded.open_folder_after_extract, extract);
			}
		}
	}

	#[test]
	fn missing_automatic_open_preference_does_not_reset_the_other() {
		let settings: Settings = serde_json::from_str(r#"{"open_workshop_after_publish":false}"#).unwrap();
		assert!(!settings.open_workshop_after_publish);
		assert!(settings.open_folder_after_extract);
		let settings: Settings = serde_json::from_str(r#"{"open_folder_after_extract":false}"#).unwrap();
		assert!(settings.open_workshop_after_publish);
		assert!(!settings.open_folder_after_extract);
	}

	#[test]
	fn workshop_extraction_preferences_default_off_validate_and_round_trip() {
		let defaults: Settings = serde_json::from_str(r#"{"sounds":false,"open_folder_after_extract":false}"#).unwrap();
		assert!(!defaults.extract_workshop_title);
		assert!(!defaults.extract_workshop_metadata);
		assert_eq!(defaults.extract_metadata_filename, "workshop.txt");
		assert!(!defaults.open_folder_after_extract);
		let patch = serde_json::json!({"extract_workshop_title": true, "extract_workshop_metadata": true, "extract_metadata_filename": "Info 模型.TXT"});
		let settings = super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap();
		let loaded: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
		assert!(loaded.extract_workshop_title && loaded.extract_workshop_metadata);
		assert_eq!(loaded.extract_metadata_filename, "Info 模型.TXT");
		assert!(!loaded.sounds);
		for name in ["", "workshop", "../workshop.txt", "CON.txt", "a:b.txt", "workshop.txt "] {
			let patch = serde_json::json!({"extract_metadata_filename": name});
			assert_eq!(super::patched_settings(&defaults, serde_json::from_value(patch).unwrap()).unwrap_err(), "ERR_METADATA_FILE_NAME", "{name:?}");
		}
		assert!(super::patched_settings(&defaults, serde_json::from_value(serde_json::json!({"extract_metadata_filename": null})).unwrap()).is_err());
		let mut damaged: Settings = serde_json::from_str(r#"{"extract_metadata_filename":"a/b.txt","extract_workshop_metadata":true}"#).unwrap();
		damaged.sanitize();
		assert_eq!(damaged.extract_metadata_filename, "workshop.txt");
		assert!(damaged.extract_workshop_metadata);
	}

	#[test]
	fn workshop_update_mode_defaults_without_resetting_existing_settings() {
		let settings: Settings = serde_json::from_str(r#"{"sounds":false,"ignore_globs":["*.bak"]}"#).unwrap();
		assert_eq!(settings.workshop_update_mode, WorkshopUpdateMode::Description);
		assert!(!settings.sounds);
		assert_eq!(settings.ignore_globs, vec!["*.bak"]);
	}

	#[test]
	fn changelog_commit_style_defaults_and_is_preserved_in_settings() {
		let settings: Settings = serde_json::from_str("{}").unwrap();
		assert_eq!(serde_json::to_value(&settings).unwrap()["changelog_commit_style"], "subjects");
		for style in ["subjects", "hashes", "messages"] {
			let settings: Settings = serde_json::from_value(serde_json::json!({"changelog_commit_style": style})).unwrap();
			assert_eq!(serde_json::to_value(&settings).unwrap()["changelog_commit_style"], style);
		}
	}

	#[test]
	fn workshop_update_mode_is_preserved_in_settings() {
		for mode in ["description", "package"] {
			let settings: Settings = serde_json::from_value(serde_json::json!({"workshop_update_mode": mode})).unwrap();
			let saved = serde_json::to_value(&settings).unwrap();
			assert_eq!(saved["workshop_update_mode"], mode);
			let loaded: Settings = serde_json::from_value(saved).unwrap();
			assert_eq!(loaded.workshop_update_mode, settings.workshop_update_mode);
		}
		assert!(serde_json::from_value::<Settings>(serde_json::json!({"workshop_update_mode": "invalid"})).is_err());
	}

	#[test]
	fn changelog_defaults_preserve_existing_settings() {
		let settings: Settings = serde_json::from_str(r#"{"sounds":false,"ignore_globs":["*.bak"]}"#).unwrap();
		assert!(!settings.sounds);
		assert_eq!(settings.ignore_globs, vec!["*.bak"]);
		assert_eq!(settings.changelogs.defaults.mode, ChangelogMode::Blank);
		assert!(settings.changelogs.editor("workshop:1".into()).text.is_empty());
		assert!(settings.changelogs.addons.is_empty());
		assert!(settings.changelogs.drafts.is_empty());
	}

	#[test]
	fn changelog_addon_modes_override_global_defaults() {
		let mut settings = ChangelogSettings {
			defaults: ChangelogDefaults {
				mode: ChangelogMode::Template,
				template: "[b]Global[/b]\n".into(),
			},
			..ChangelogSettings::default()
		};
		let key = "workshop:1".to_owned();
		assert_eq!(settings.editor(key.clone()).text, "[b]Global[/b]\n");
		settings.addons.insert(key.clone(), ChangelogDefaults::default());
		assert!(settings.editor(key.clone()).text.is_empty());
		settings.addons.insert(
			key.clone(),
			ChangelogDefaults {
				mode: ChangelogMode::Template,
				template: "Addon template".into(),
			},
		);
		assert_eq!(settings.editor(key.clone()).text, "Addon template");
		assert_eq!(settings.editor("workshop:2".into()).text, "[b]Global[/b]\n");
		settings.addons.remove(&key);
		assert_eq!(settings.editor(key).text, "[b]Global[/b]\n");
	}

	#[test]
	fn changelog_drafts_are_opt_in_and_isolated_including_empty_text() {
		let mut settings = ChangelogSettings::default();
		let key = "workshop:1".to_owned();
		assert!(!settings.remember(key.clone(), "Not remembered".into()));
		settings.defaults.mode = ChangelogMode::LastEntered;
		assert!(settings.editor(key.clone()).text.is_empty());
		assert!(settings.remember(key.clone(), "[b]Unpublished draft[/b]\n".into()));
		assert_eq!(settings.editor(key.clone()).text, "[b]Unpublished draft[/b]\n");
		assert!(settings.editor("workshop:2".into()).text.is_empty());
		assert!(settings.remember(key.clone(), String::new()));
		assert!(settings.editor(key.clone()).text.is_empty());
		assert!(!settings.remember(key, String::new()));
	}

	#[test]
	fn changelog_mode_changes_keep_templates_separate_from_drafts() {
		let mut settings = ChangelogSettings {
			defaults: ChangelogDefaults {
				mode: ChangelogMode::LastEntered,
				template: "Template".into(),
			},
			..ChangelogSettings::default()
		};
		let key = "workshop:1".to_owned();
		settings.remember(key.clone(), "Draft".into());
		settings.defaults.mode = ChangelogMode::Template;
		assert_eq!(settings.editor(key.clone()).text, "Template");
		assert!(!settings.remember(key.clone(), "Template edit".into()));
		settings.defaults.mode = ChangelogMode::LastEntered;
		assert_eq!(settings.editor(key).text, "Draft");
	}

	#[test]
	fn folder_ignore_patterns_apply_to_one_folder() {
		let (folder, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
		let key = changelog_key(None, Some(folder.path().to_owned())).unwrap();
		let mut settings = Settings { ignore_globs: vec!["*.bak".into()], ..Default::default() };
		assert_eq!(settings.change_folder_ignore(key.clone(), "dev".into(), true), (vec!["dev".into()], true));
		assert!(!settings.change_folder_ignore(key.clone(), "dev".into(), true).1);
		let settings_file = folder.path().join("settings.json");
		settings.save_to(&settings_file).unwrap();
		let mut settings = Settings::load(&settings_file, false).unwrap();
		assert_eq!(settings.ignore_for(&folder.path().join(".")), ["*.bak", "dev"]);
		assert_eq!(settings.ignore_for(other.path()), ["*.bak"]);
		assert_eq!(settings.ignore_for(&folder.path().join("missing")), ["*.bak"]);
		let patch = serde_json::json!({ "folder_ignore_globs": {} }).as_object().unwrap().clone();
		assert!(super::patched_settings(&settings, patch).is_err());
		assert_eq!(settings.change_folder_ignore(key.clone(), "dev".into(), false), (vec![], true));
		assert!(settings.folder_ignore_globs.is_empty());
	}

	#[test]
	fn changelog_settings_survive_reload_and_first_publish() {
		let folder = tempfile::tempdir().unwrap();
		let key = changelog_key(None, Some(folder.path().to_owned())).unwrap();
		let mut settings = Settings::default();
		settings.changelogs.addons.insert(
			key.clone(),
			ChangelogDefaults {
				mode: ChangelogMode::LastEntered,
				template: "[h1]Changes[/h1]\n".into(),
			},
		);
		settings.changelogs.remember(key.clone(), "Draft with Unicode: café\n".into());
		settings.changelogs.published(&key, PublishedFileId(123));
		let file = folder.path().join("settings.json");
		serde_json::to_writer(File::create(&file).unwrap(), &settings).unwrap();
		let loaded = Settings::load(&file, false).unwrap();
		for key in [key, "workshop:123".into()] {
			assert_eq!(loaded.changelogs.editor(key.clone()).text, "Draft with Unicode: café\n");
			assert_eq!(loaded.changelogs.preferences(&key).template, "[h1]Changes[/h1]\n");
		}
		assert!(loaded.changelogs.editor("workshop:456".into()).text.is_empty());
	}

	#[test]
	fn forgetting_an_addon_keeps_its_folder_preferences_and_other_addons() {
		let id = PublishedFileId(123);
		let mut settings = Settings::default();
		for key in ["workshop:123", "workshop:456", "path:source"] {
			settings.changelogs.addons.insert(key.into(), ChangelogDefaults::default());
			settings.changelogs.drafts.insert(key.into(), "Draft".into());
			settings.translations.insert(key.into(), Default::default());
		}
		settings.folder_ignore_globs.insert("path:source".into(), vec!["*.psd".into()]);
		settings.my_workshop_local_paths.insert(id, "source".into());
		settings.my_workshop_local_paths.insert(PublishedFileId(456), "other".into());

		settings.forget_addon(id);
		assert!(!settings.changelogs.addons.contains_key("workshop:123"));
		assert!(!settings.changelogs.drafts.contains_key("workshop:123"));
		assert!(!settings.translations.contains_key("workshop:123"));
		assert_eq!(settings.my_workshop_local_paths.into_keys().collect::<Vec<_>>(), [PublishedFileId(456)]);
		assert_eq!((settings.changelogs.addons.len(), settings.changelogs.drafts.len(), settings.translations.len()), (2, 2, 2));
		assert_eq!(settings.folder_ignore_globs.len(), 1);
	}

	#[test]
	fn addon_paths_are_remembered_replaced_and_cleared() {
		let id = PublishedFileId(123);
		let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
		let mut settings = Settings::default();
		settings.remember_addon_path(id, Some(first.path().into())).unwrap();
		settings.remember_addon_path(id, Some(second.path().into())).unwrap();
		assert!(settings.remember_addon_path(id, Some("relative".into())).is_err());
		assert!(settings.remember_addon_path(id, Some(second.path().join("missing"))).is_err());
		assert_eq!(settings.my_workshop_local_paths[&id], second.path());
		drop(second);
		settings.sanitize();
		assert!(settings.my_workshop_local_paths.contains_key(&id));
		settings.remember_addon_path(id, None).unwrap();
		assert!(settings.my_workshop_local_paths.is_empty());
	}

	#[test]
	fn changelog_first_publish_keeps_global_inheritance() {
		let mut settings = ChangelogSettings::default();
		settings.defaults.mode = ChangelogMode::LastEntered;
		settings.remember("source".into(), "Draft".into());
		settings.published("source", PublishedFileId(123));
		assert!(settings.addons.is_empty());
		assert_eq!(settings.editor("workshop:123".into()).text, "Draft");
		settings.defaults.mode = ChangelogMode::Template;
		settings.defaults.template = "New default".into();
		assert_eq!(settings.editor("workshop:123".into()).text, "New default");
	}

	#[test]
	fn changelog_rejects_invalid_modes_keys_and_paths() {
		assert!(serde_json::from_value::<Settings>(serde_json::json!({"changelogs": {"defaults": {"mode": "invalid"}}})).is_err());
		for key in ["", "workshop:0", "workshop:no", "path:relative"] {
			assert!(validate_changelog_key(key).is_err());
		}
		assert!(validate_changelog_key("workshop:123").is_ok());
		assert_eq!(changelog_key(None, None).unwrap(), "new");
		assert!(changelog_key(Some(PublishedFileId(0)), None).is_err());
		let folder = tempfile::tempdir().unwrap();
		assert!(changelog_key(None, Some(folder.path().join("missing"))).is_err());
		let file = folder.path().join("file");
		fs::write(&file, "").unwrap();
		assert!(changelog_key(None, Some(file)).is_err());
		let key = changelog_key(None, Some(folder.path().join("."))).unwrap();
		assert_eq!(key, changelog_key(None, Some(folder.path().to_owned())).unwrap());
		assert!(validate_changelog_key(&key).is_ok());
	}
}
