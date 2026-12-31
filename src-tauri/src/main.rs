#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

use tauri::Manager;

#[macro_use]
extern crate turbonone;

#[macro_use]
mod logging;

#[macro_use]
pub mod globals;
pub use globals::*;

#[macro_use]
pub mod util;
pub use util::*;

#[macro_use]
pub mod transactions;
pub use transactions::Transaction;

pub mod base64;
pub mod base64_image;
pub mod http;
pub use base64_image::Base64Image;

pub mod appdata;
pub use appdata::AppData;

pub mod game_addons;
pub mod addon_cleaner;
pub use game_addons::GameAddons;

pub mod addon_size_analyzer;
pub use addon_size_analyzer::AddonSizeAnalyzer;

pub mod gma;
pub use gma::{GMAError, GMAFile, GMAMetadata};

pub mod steam;
pub use steam::workshop::WorkshopItem;

pub mod octopus;
pub use octopus::*;

pub mod content_generator;
pub mod webview;

mod cli;
mod commands;
mod discord;
#[cfg(any(windows, target_os = "linux"))]
mod extraction_window;
mod git;
mod news;
mod notifications;
mod remote_images;
#[cfg(any(windows, target_os = "linux"))]
mod updater;

#[cfg(debug_assertions)]
fn deadlock_watchdog() {
	std::thread::spawn(move || loop {
		sleep!(10);

		let deadlocks = parking_lot::deadlock::check_deadlock();
		if deadlocks.is_empty() {
			continue;
		}

		println!("{} deadlocks detected", deadlocks.len());
		for (i, threads) in deadlocks.iter().enumerate() {
			println!("Deadlock #{}", i);
			for t in threads {
				println!("Thread Id {:#?}", t.thread_id());
				println!("{:#?}", t.backtrace());
			}
		}
	});
}

fn app_context() -> tauri::Context {
	tauri::generate_context!()
}

fn main() -> std::process::ExitCode {
	std::panic::set_hook(Box::new(logging::panic));

	rayon::ThreadPoolBuilder::new().num_threads(app_data!().settings.read().performance().worker_threads).build_global().unwrap();

	if let Some(exit_code) = cli::stdin() {
		return exit_code;
	}

	logging::init(logging::Mode::Desktop);

	#[cfg(debug_assertions)]
	deadlock_watchdog();

	//ignore! { app_data::write_tauri_settings() };

	globals::init_globals();

	println!("Starting GUI...");

	tauri::Builder::default()
		.plugin(tauri_plugin_single_instance::init(|app, _, _| notifications::focus_window(app)))
		.plugin(tauri_plugin_dialog::init())
		.plugin(tauri_plugin_notification::init())
		.plugin(tauri_plugin_clipboard_manager::init())
		.setup(|app| {
			discord::start();
			notifications::init(app.handle())?;
			let settings = APP_DATA.settings.read();

			let window = app.get_webview_window("nwmpublisher").unwrap();

			window.set_title(&format!("{APP_NAME} v{APP_VERSION}")).ok();

			window
				.set_size(tauri::Size::Logical(tauri::LogicalSize {
					width: settings.window_size.0.max(800.),
					height: settings.window_size.1.max(600.),
				}))
				.ok();

			if !cfg!(debug_assertions) && settings.window_maximized {
				window.maximize().ok();
			}

			#[cfg(windows)]
			hide_webview_while_minimized(&window);

			webview!().init(window);

			Ok(())
		})
		.plugin(webview::ErrorReporter)
		.plugin(appdata::Plugin)
		.invoke_handler(commands::invoke_handler())
		.build(app_context())
		.unwrap()
		.run(|_, event| {
			if matches!(event, tauri::RunEvent::Exit) {
				discord::stop();
				println!("Goodbye!");
				logging::flush();
			}
		});

	std::process::ExitCode::SUCCESS
}

// WebView2 keeps rendering while its window is minimized unless the host hides it.
#[cfg(windows)]
fn hide_webview_while_minimized(window: &tauri::WebviewWindow) {
	let handle = window.clone();
	window.on_window_event(move |event| {
		if !matches!(event, tauri::WindowEvent::Resized(_)) {
			return;
		}
		let visible = match handle.is_minimized() {
			Ok(minimized) => !minimized,
			Err(error) => return eprintln!("Couldn't read the window state: {error}"),
		};
		let result = handle.with_webview(move |webview| {
			if let Err(error) = unsafe { webview.controller().SetIsVisible(visible) } {
				eprintln!("Couldn't change the webview visibility: {error}");
			}
		});
		if let Err(error) = result {
			eprintln!("Couldn't reach the webview: {error}");
		}
	});
}
