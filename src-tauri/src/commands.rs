use std::path::PathBuf;

pub fn invoke_handler() -> impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static {
	let handler: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
		#[cfg(any(windows, target_os = "linux"))]
		crate::updater::install_update,
		#[cfg(any(windows, target_os = "linux"))]
		crate::updater::cancel_update,
		check_dir,
		check_file,
		open,
		open_file_location,
		open_url,
		crate::news::gmod_news,
		crate::notifications::notify_jobs_ended,
		crate::remote_images::copy_image,
		crate::remote_images::save_image,
		file_size,
		crate::webview::reloaded,
		crate::webview::js_error,
		crate::webview::error,
		crate::webview::info,
		crate::webview::warn,
		crate::logging::open_logs,
		crate::logging::read_current_log,
		crate::transactions::snapshots::transaction_snapshot,
		crate::transactions::snapshots::transaction_snapshots,
		crate::transactions::snapshots::transaction_data,
		crate::transactions::snapshots::acknowledge_transaction,
		crate::transactions::cancel_transaction,
		crate::appdata::update_settings,
		crate::appdata::claim_github_star_prompt,
		crate::discord::discord_configured,
		crate::discord::update_discord_presence,
		crate::appdata::settings_recovery,
		crate::appdata::recover_settings,
		crate::appdata::get_folder_ignore,
		crate::appdata::change_folder_ignore,
		crate::appdata::remember_addon_path,
		crate::appdata::get_changelog,
		crate::appdata::save_changelog_defaults,
		crate::appdata::remember_changelog,
		crate::appdata::validate_gmod,
		crate::appdata::window_resized,
		crate::appdata::legacy_settings_pending,
		crate::appdata::migrate_legacy_settings,
		crate::appdata::dismiss_legacy_settings,
		crate::game_addons::browse_installed_addons,
		crate::game_addons::browse_all_installed_addons,
		crate::game_addons::installed_addons_count,
		crate::game_addons::get_installed_addon,
		crate::game_addons::installed_addon_removal,
		crate::game_addons::unsubscribe_installed_addons,
		crate::game_addons::delete_installed_addons,
		crate::game_addons::stop_installed_addon_removal,
		crate::game_addons::installed_addons_by_id,
		crate::game_addons::preview_subscription_sync,
		crate::game_addons::sync_subscriptions,
		crate::game_addons::downloader_extract_gmas,
		crate::game_addons::extract_installed_addons,
		crate::addon_cleaner::scan_addon_cleaner,
		crate::addon_cleaner::addon_cleaner_details,
		crate::addon_cleaner::clean_addons,
		crate::steam::is_steam_connected,
		crate::steam::get_current_user,
		crate::steam::users::get_steam_user,
		crate::steam::workshop::fetch_workshop_items,
		crate::steam::workshop::browse_my_workshop,
		crate::steam::workshop::workshop_item_channel,
		crate::steam::workshop_management::preview_workshop_item,
		crate::steam::workshop_management::workshop_details,
		crate::steam::workshop_management::search_required_addons,
		crate::steam::workshop_management::save_workshop_settings,
		crate::steam::collections::my_collections,
		crate::steam::collections::collection_entries,
		crate::steam::collections::create_collection,
		crate::steam::collections::save_collection,
		crate::steam::collections::apply_collection_changes,
		crate::steam::collections::stop_collection_change,
		crate::steam::collections::set_collections_visibility,
		crate::steam::collections::delete_collections,
		crate::steam::collections::subscribe_collection,
		crate::steam::collections::subscribe_workshop_items,
		crate::steam::collections::unsubscribe_workshop_items,
		crate::steam::workshop_media::read_dropped_image,
		crate::steam::delete_addon::delete_workshop_addon,
		crate::steam::browse::browse_workshop,
		crate::steam::browse::browse_item,
		crate::steam::browse::set_workshop_vote,
		crate::steam::browse::set_workshop_favorite,
		crate::steam::browse::my_favorite_ids,
		crate::steam::browse::get_steam_users,
		crate::steam::downloads::workshop_download,
		crate::git::git_history,
		crate::steam::upload_records::upload_changes,
		crate::steam::upload_records::updated_on_steam,
		crate::steam::publishing::verify_whitelist,
		crate::steam::publishing::total_ignored_files,
		crate::steam::publishing::count_ignored_files,
		crate::steam::publishing::list_ignored_files,
		crate::steam::publishing::read_addon_document,
		crate::steam::publishing::publish,
		crate::steam::publish_jobs::publish_operations,
		crate::steam::publish_jobs::reconcile_publish,
		crate::steam::publish_jobs::review_publish,
		crate::steam::publishing::publish_icon,
		crate::steam::publishing::publish_details,
		crate::steam::translations::workshop_languages,
		crate::steam::translations::get_translations,
		crate::steam::translations::save_translations,
		crate::steam::translations::workshop_translation,
		crate::steam::default_icon::default_workshop_icon,
		crate::steam::subscriptions::browse_subscribed_addons,
		crate::steam::subscriptions::subscription_snapshot,
		crate::steam::subscriptions::local_subscribed_ids,
		crate::addon_size_analyzer::addon_size_analyzer,
		crate::content_generator::get_content_generator_manifests,
		crate::content_generator::update_content_generator_manifest,
		crate::gma::write::package_addon,
		crate::gma::addon_json::read_addon_json,
		crate::gma::addon_json::remove_addon_json_ignore,
		crate::gma::filename::resolve_gma_file_name,
		crate::gma::preview::preview_gma,
		crate::gma::preview::preview_gma_entry,
		crate::gma::preview::preview_folder_entry,
		crate::gma::preview::extract_preview_entry,
		crate::gma::preview::extract_preview_gma,
		crate::gma::extract::extract_gma,
	];

	// This weirdness is needed because when this app was written,
	// commands were sent from another thread. This is no longer the case,
	// and there are many main-thread-not-allowed debug assertions littered
	// all over the codebase, so we just set up a channel and invoke the commands
	// from another thread to work around this.
	let (tx, rx) = std::sync::mpsc::channel::<tauri::ipc::Invoke<tauri::Wry>>();

	std::thread::spawn(move || {
		while let Ok(invoke) = rx.recv() {
			let resolver = invoke.resolver.clone();
			let command = invoke.message.command().to_owned();
			if !handler(invoke) {
				resolver.reject(format!("Command {command} not found"));
			}
		}
	});

	move |invoke| {
		tx.send(invoke).unwrap();
		true
	}
}

pub fn free_caches() {
	crate::game_addons::free_caches();
	crate::steam::workshop::free_caches();
}

#[tauri::command]
pub fn check_file(path: PathBuf, extension: Option<String>) -> bool {
	path.is_absolute()
		&& path.is_file()
		&& match extension {
			Some(extension) => {
				if let Some(picked_extension) = path.extension() {
					extension.eq_ignore_ascii_case(&picked_extension.to_string_lossy())
				} else {
					false
				}
			}
			None => true,
		}
}

#[tauri::command]
pub fn check_dir(path: PathBuf) -> bool {
	path.is_absolute() && path.is_dir()
}

// Sync commands run on the main thread, and xdg-open can block until the opened program exits.
#[tauri::command]
pub async fn open(path: PathBuf) {
	tauri::async_runtime::spawn_blocking(move || crate::path::open(path)).await.ok();
}

#[tauri::command]
pub fn open_file_location(path: PathBuf) {
	crate::path::open_file_location(path);
}

#[tauri::command]
pub async fn open_url(url: String) -> Result<(), String> {
	let url = tauri::Url::parse(&url).map_err(|error| format!("{url}: {error}"))?;
	if !matches!(url.scheme(), "http" | "https") {
		return Err(format!("Only web links can be opened: {url}"));
	}
	tauri::async_runtime::spawn_blocking(move || crate::path::open_with_default_app(url.as_str()))
		.await
		.map_err(|error| error.to_string())?
		.map_err(|error| error.to_string())
}

#[tauri::command]
pub fn file_size(path: PathBuf) -> Option<u64> {
	path.metadata().ok().map(|metadata| metadata.len())
}
