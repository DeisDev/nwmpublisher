use std::time::Duration;

const FEED: &str = "https://gmod.facepunch.com/rss/news";
const TIMEOUT: Duration = Duration::from_secs(15);
const MAX_BYTES: u64 = 2 * 1024 * 1024;

/// The feed sends no CORS headers, so the webview cannot fetch it itself. `app/news.js` parses it.
#[tauri::command]
pub async fn gmod_news() -> Result<String, String> {
	tauri::async_runtime::spawn_blocking(|| {
		crate::http::agent(TIMEOUT)
			.get(FEED)
			.call()
			.map_err(|error| error.to_string())?
			.into_body()
			.into_with_config()
			.limit(MAX_BYTES)
			.read_to_string()
			.map_err(|error| error.to_string())
	})
	.await
	.map_err(|error| error.to_string())?
}
