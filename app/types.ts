import type { Component } from 'svelte';
import type { LucideProps } from '@lucide/svelte';

/* Data returned by the Rust backend. Keep it in step with the structs named above each type. */

/** `WorkshopVisibility` in steam/workshop.rs */
export type Visibility = 'public' | 'friends_only' | 'private' | 'unlisted';

/** `StartPage` in appdata.rs */
export type StartPage = 'last' | 'my_workshop' | 'browse_workshop' | 'collections' | 'installed_addons' | 'downloader' | 'size_analyzer' | 'addon_cleaner';

/** `AddonType` in gma/mod.rs */
export type AddonType = 'gamemode' | 'map' | 'weapon' | 'vehicle' | 'npc' | 'entity' | 'tool' | 'effects' | 'model' | 'ServerContent' | 'other';

/** `WorkshopUpdateMode` in appdata.rs */
export type WorkshopUpdateMode = 'description' | 'package';

/** `ChangelogDefaults` in appdata.rs */
export interface ChangelogDefaults {
	mode: 'blank' | 'template' | 'last_entered';
	template: string;
}

/** `Translation` in steam/translations.rs */
export interface Translation {
	title: string;
	description: string;
}

/** Texts by Steam language code. */
export type Translations = Record<string, Translation>;

/** `TranslationFailure` in steam/translations.rs */
export interface TranslationFailure {
	language: string;
	error: string;
}

/** `AddonJson` in gma/addon_json.rs */
export interface AddonJson {
	title: string | null;
	type: string | null;
	tags: string[];
	ignore: string[];
}

/** `GMAEntry` in gma/mod.rs */
export interface GmaEntry {
	path: string;
	size: number;
	crc: number;
}

/** `PublishResult` in steam/publish_jobs.rs, with what publishing.rs adds to it. */
export interface PublishResult {
	workshopId: number | null;
	cleanupWarnings: string[];
	settingsError?: string | null;
	translationFailures?: TranslationFailure[];
}

/** `FileChanges` in steam/upload_records.rs */
export interface FileChanges {
	changed: number;
	added: number;
	removed: number;
}

/** `ExtractDestination` in gma/extract.rs */
export type ExtractDestination = 'Temp' | 'Downloads' | 'Addons' | { Directory: string } | { NamedDirectory: string };

/** `Performance` in appdata.rs */
export interface Performance {
	worker_threads: number;
	extraction_jobs: number;
	extraction_threads: number;
	download_threads: number;
	packing_jobs: number | null;
	buffer_size_kib: number;
	lzma_memory_mib: number;
	sync_extracted_files: boolean;
}

/** `Settings` in appdata.rs */
export interface Settings {
	temp: string | null;
	gmod: string | null;
	user_data: string | null;
	downloads: string | null;
	logs: string | null;

	sounds: boolean;
	sound_volume: number;
	notify_jobs: boolean;
	check_updates: boolean;
	start_page: StartPage;
	last_page: StartPage;
	discord_rich_presence: boolean;

	window_size: [number, number];
	window_maximized: boolean;

	extract_destination: ExtractDestination;
	destinations: string[];
	create_folder_on_extract: boolean;
	open_folder_after_extract: boolean;
	open_extracted_extensions: string[];
	extract_workshop_title: boolean;
	extract_workshop_metadata: boolean;
	extract_metadata_filename: string;
	extract_workshop_icon: boolean;

	ignore_globs: string[];
	folder_ignore_globs: Record<string, string[]>;
	read_addon_json: boolean;

	my_workshop_local_paths: Record<string, string>;
	my_workshop_visibility: Visibility[];
	my_workshop_sort: string;
	collections_visibility: Visibility[];
	collections_sort: string;
	collections_sync_include_extras: boolean;
	collections_subscribe_on_add: boolean;
	collections_mirrors: string[];
	installed_addons_sort: 'modified' | 'installed' | 'name' | 'size' | 'type';
	installed_addons_types: AddonType[];
	browse_view: 'grid' | 'list';
	browse_columns: string[];
	browse_filters_open: boolean;
	addon_card_size: number;
	animate_previews_on_hover: boolean;
	show_news: boolean;
	news_latest_only: boolean;
	upscale_addon_icon: boolean;
	workshop_update_mode: WorkshopUpdateMode;
	open_workshop_after_publish: boolean;
	open_workshop_pages_in_app: boolean;
	confirm_external_links: boolean;
	trusted_link_hosts: string[];
	github_star_prompt_seen: boolean;
	ignored_update_version: string | null;
	changelogs: { defaults: ChangelogDefaults; addons: Record<string, ChangelogDefaults>; drafts: Record<string, string> };
	changelog_commit_style: 'subjects' | 'hashes' | 'messages';
	translations: Record<string, Translations>;

	language: string | null;
	theme: 'system' | 'dark' | 'light';
	interface_scale: number;
	size_unit: 'iec' | 'si';

	extract_overwrite_mode: 'Overwrite' | 'Recycle' | 'Delete';
	addon_cleaner_permanent_delete: boolean;
	addon_delete_mode: 'ask' | 'trash' | 'permanent';
	unsubscribe_delete_files: boolean;
	bbcode_show_preview: boolean;
	bbcode_preview_layout: 'vertical' | 'horizontal';
	bbcode_preview_first: boolean;
	bbcode_preview_split: number;
	bbcode_sync_scroll: boolean;
	bbcode_steam_colors: boolean;
	bbcode_syntax_highlighting: boolean;
	bbcode_autocomplete: boolean;
	bbcode_indent: boolean;
	bbcode_auto_close_tags: boolean;
	bbcode_wrap_selection: boolean;
	bbcode_convert_pasted_changelogs: boolean;
	bbcode_convert_pasted_markdown: boolean;

	worker_threads: number | null;
	extraction_jobs: number | null;
	extraction_threads: number | null;
	download_threads: number | null;
	packing_jobs: number | null;
	buffer_size_kib: number | null;
	lzma_memory_mib: number | null;
	sync_extracted_files: boolean;

	color_neutral: number;
	color_error: number;
	color_success: number;
	color_warning: number;
}

/** `AppData` in appdata.rs, without the settings, which become `AppSettings`. */
export interface AppInfo {
	name: string;
	version: string;
	nightly_version: string | null;
	/** Missing on macOS. */
	automatic_updates?: boolean;
	package: string;
	open_count: number;
	performance_defaults: Performance;
	temp_dir: string;
	gmod_dir: string | null;
	user_data_dir: string;
	downloads_dir: string | null;
	logs_dir: string;
}

/** `SteamUser` in steam/users.rs */
export interface SteamUser {
	steamid: string;
	name: string;
	avatar: string | null;
}

/** `WorkshopItem` in steam/workshop.rs */
export interface WorkshopItem {
	id: number;
	title: string;
	owner: SteamUser | null;
	timeCreated: number;
	timeUpdated: number;
	visibility: Visibility | null;
	description: string | null;
	score: number;
	tags: string[];
	previewUrl: string | null;
	subscriptions: number | null;
	banned: boolean | null;
	fileSize: number | null;
	fileName: string | null;
	upvotes: number | null;
	downvotes: number | null;
	favorites: number | null;
	views: number | null;
	comments: number | null;
	kind?: string;
	numChildren?: number;
	localFile: string | null;
	steamid64: string | null;
	dead: boolean;
}

/** `GMAFile` in gma/mod.rs */
export interface GmaFile {
	path: string;
	size: number;
	id: number | null;
	title?: string;
	type?: string;
	tags?: string[];
	extractedName: string;
}

/** `Addon` in webview.rs */
export interface Addon {
	installed?: GmaFile;
	workshop?: WorkshopItem;
}

/** The icon chosen in IconOptimizer.svelte. */
export interface OptimizedIcon {
	file: File;
	dataUrl: string;
}

/** `CollectionEntry` in steam/collections.rs */
export interface CollectionEntry {
	id: string;
	title: string | null;
	previewUrl: string | null;
	fileSize: number | null;
	timeUpdated: number | null;
	status: 'available' | 'unavailable' | 'banned' | 'unsupported';
	kind: string;
	dependencies: string[];
}

/** An entry in a context menu. Only the first property of a divider is set. */
export interface MenuItem {
	divider?: boolean;
	icon?: Component<LucideProps>;
	label?: string;
	click?: () => unknown;
	disabled?: boolean;
}

/** `JobSnapshot` in transactions/snapshots.rs */
export interface JobSnapshot {
	id: number;
	revision: number;
	state: string;
	progress: number;
	status: string | null;
	result: unknown;
	error: [string, unknown] | null;
	data: [number, unknown][];
	dataMore: boolean;
	context: Record<string, unknown> | null;
	warnings: string[];
}
