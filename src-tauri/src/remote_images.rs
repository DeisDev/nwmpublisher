use std::{io::Cursor, time::Duration};

use image::{ImageFormat, ImageReader};
use tauri::image::Image;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;

const TIMEOUT: Duration = Duration::from_secs(60);
const MAX_BYTES: u64 = 64 * 1024 * 1024;

fn download(url: &tauri::Url) -> Result<Vec<u8>, String> {
	if url.scheme() != "https" {
		return Err(format!("Only https images can be downloaded: {url}"));
	}
	crate::http::agent(TIMEOUT)
		.get(url.as_str())
		.call()
		.map_err(|error| error.to_string())?
		.into_body()
		.into_with_config()
		.limit(MAX_BYTES)
		.read_to_vec()
		.map_err(|error| error.to_string())
}

fn parse(url: &str) -> Result<tauri::Url, String> {
	tauri::Url::parse(url).map_err(|error| format!("{url}: {error}"))
}

fn extension(bytes: &[u8]) -> Result<&'static str, String> {
	let format = image::guess_format(bytes).map_err(|error| error.to_string())?;
	Ok(match format {
		ImageFormat::Jpeg => "jpg",
		format => format.extensions_str().first().copied().unwrap_or("img"),
	})
}

/// The last part of the address without its extension, limited to characters every file system accepts.
fn file_stem(url: &tauri::Url) -> String {
	let segment = url.path_segments().and_then(|segments| segments.rev().find(|segment| !segment.is_empty())).unwrap_or_default();
	let stem = segment.rsplit_once('.').map_or(segment, |(stem, _)| stem);
	let stem: String = stem.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).take(64).collect();
	if stem.is_empty() {
		"image".into()
	} else {
		stem
	}
}

#[tauri::command]
pub async fn copy_image(app: tauri::AppHandle, url: String) -> Result<(), String> {
	tauri::async_runtime::spawn_blocking(move || {
		let bytes = download(&parse(&url)?)?;
		let pixels = ImageReader::new(Cursor::new(bytes))
			.with_guessed_format()
			.map_err(|error| error.to_string())?
			.decode()
			.map_err(|error| error.to_string())?
			.into_rgba8();
		let (width, height) = pixels.dimensions();
		app.clipboard()
			.write_image(&Image::new_owned(pixels.into_raw(), width, height))
			.map_err(|error| error.to_string())
	})
	.await
	.map_err(|error| error.to_string())?
}

/// Saves the original file and returns whether a location was chosen.
#[tauri::command]
pub async fn save_image(window: tauri::WebviewWindow, url: String) -> Result<bool, String> {
	tauri::async_runtime::spawn_blocking(move || {
		let url = parse(&url)?;
		let bytes = download(&url)?;
		let extension = extension(&bytes)?;
		let Some(path) = window
			.dialog()
			.file()
			.set_parent(&window)
			.set_file_name(format!("{}.{extension}", file_stem(&url)))
			.add_filter(extension.to_uppercase(), &[extension])
			.blocking_save_file()
		else {
			return Ok(false);
		};
		let path = path.into_path().map_err(|error| error.to_string())?;
		std::fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
		Ok(true)
	})
	.await
	.map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn names_files_from_the_address() {
		for (url, expected) in [
			("https://images.steamusercontent.com/ugc/123/ABC4/", "ABC4"),
			("https://example.com/shots/my%20map-1.final.png?x=1", "my20map-1final"),
			("https://example.com/", "image"),
			("https://example.com/..%2F..%2F.png", "2F2F"),
		] {
			assert_eq!(file_stem(&parse(url).unwrap()), expected, "{url}");
		}
	}

	#[test]
	fn only_downloads_https_images() {
		assert!(download(&parse("http://127.0.0.1/a.png").unwrap()).is_err());
		assert!(download(&parse("file:///C:/a.png").unwrap()).is_err());
	}
}
