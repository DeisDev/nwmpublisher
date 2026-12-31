//! Permanent deletion of a published addon, and of what the app saved for it.

use std::sync::mpsc;

use steamworks::PublishedFileId;

use super::{
	publish_jobs, upload_records,
	workshop_management::{parse_id, query_item, query_items, SAVE_LOCK, STEAM_TIMEOUT},
};

fn same_title(typed: &str, current: &str) -> bool {
	!current.trim().is_empty() && typed.trim() == current.trim()
}

/// Never touches the addon's own folder, only the app's link to it.
fn forget(id: PublishedFileId) -> Result<(), String> {
	upload_records::forget(id);
	let jobs = publish_jobs::forget_addon(id);
	let settings = crate::appdata::change_settings(|settings| {
		settings.forget_addon(id);
		Ok(())
	});
	app_data!().send();
	jobs.and(settings)
}

fn delete(id: PublishedFileId, title: &str) -> Result<Option<String>, String> {
	let _saving = SAVE_LOCK.try_lock().ok_or("Workshop settings are still being saved. Try again when that finishes.")?;
	if publish_jobs::is_running(id)? {
		return Err("An upload of this addon hasn't finished. Try again when it has.".into());
	}
	let current = query_item(id)?;
	if !current.is_addon || current.owner != steam!().client().steam_id {
		return Err("Only the owner can delete this Garry's Mod addon.".into());
	}
	if !same_title(title, &current.item.title) {
		return Err(format!("The addon's title on Steam is now \"{}\". Refresh the Workshop details and try again.", current.item.title));
	}
	let (sender, receiver) = mpsc::sync_channel(1);
	steam!().client().ugc().delete_item(id, move |result| {
		let _ = sender.send(result);
	});
	match receiver.recv_timeout(STEAM_TIMEOUT) {
		Ok(Ok(())) => {}
		Ok(Err(error)) => return Err(format!("Steam could not delete the addon: {error}")),
		// Without a reply, only a missing item proves that it was deleted.
		Err(_) => match query_items(vec![id], false).as_deref() {
			Ok([None]) => {}
			_ => return Err("Steam did not confirm the deletion. It may still go through, so check the addon's Workshop page before trying again.".into()),
		},
	}
	Ok(forget(id).err())
}

/// Returns what went wrong while cleaning up, if anything. The addon is deleted either way.
#[tauri::command]
pub async fn delete_workshop_addon(addon_id: String, title: String) -> Result<Option<String>, String> {
	let id = parse_id(&addon_id)?;
	let result = tauri::async_runtime::spawn_blocking(move || delete(id, &title))
		.await
		.map_err(|error| error.to_string())
		.and_then(std::convert::identity);
	match &result {
		Ok(None) => println!("Deleted Workshop addon {}", id.0),
		Ok(Some(error)) => wprintln!("Deleted Workshop addon {}, but could not clean up everything saved for it: {}", id.0, error),
		Err(error) => eprintln!("Could not delete Workshop addon {}: {}", id.0, error),
	}
	result
}

#[cfg(test)]
mod tests {
	use super::same_title;

	#[test]
	fn deletion_needs_the_exact_title() {
		assert!(same_title("My Addon ", "My Addon"));
		assert!(!same_title("my addon", "My Addon"));
		assert!(!same_title("My  Addon", "My Addon"));
		assert!(!same_title("", ""));
	}
}
