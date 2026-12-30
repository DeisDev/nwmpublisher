//! The small window that shows extraction progress when a .gma file is opened from a file manager.
//! It is drawn natively, because starting the webview would take longer than most extractions.

use std::{
	sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender},
	time::{Duration, Instant},
};

use serde_json::Value;

use crate::{
	appdata::{SizeUnit, Theme},
	transactions::{new_extraction, transaction_snapshot, JobState},
	util::english,
	Transaction,
};

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

/// Small addons extract faster than this, and a window that only flashes is worse than none.
const SHOW_DELAY: Duration = Duration::from_millis(400);
const REFRESH_INTERVAL: Duration = Duration::from_millis(50);

const FONT_ASSET: &str = "/fonts/Inter-VariableFont_slnt,wght.ttf";
const FOCUS_RING: Rgb = Rgb(0x12, 0x7c, 0xff);
const WHITE: Rgb = Rgb(0xff, 0xff, 0xff);

pub enum Event {
	Opened { title: Option<String>, size: u64 },
	/// The files are in place. Opening their folder can still take a while.
	Extracted,
	Ended(Outcome),
}

pub enum Outcome {
	Finished,
	Cancelled,
	Failed(String),
	/// The addon was extracted, but something afterwards went wrong.
	Problem(String),
}

/// Runs `work` on another thread and shows its progress, or its error, in a window. Returns whether it finished without an error.
pub fn run(name: String, work: impl FnOnce(&Transaction, &Sender<Event>) -> Outcome + Send + 'static) -> bool {
	let transaction = new_extraction();
	let (sender, events) = channel();
	let mut job = Job::new(name, transaction.clone(), events);
	std::thread::Builder::new()
		.name("extraction".into())
		.spawn(move || {
			let outcome = work(&transaction, &sender);
			drop(transaction);
			crate::ignore! { sender.send(Event::Ended(outcome)) };
		})
		.expect("Could not start the extraction thread");

	let started = Instant::now();
	let step = loop {
		match job.wait(SHOW_DELAY.saturating_sub(started.elapsed())) {
			Step::Running if started.elapsed() < SHOW_DELAY => {}
			Step::Extracted => break job.wait_for_end(),
			step => break step,
		}
	};
	if !matches!(step, Step::Closed) {
		if let Err(error) = platform::show(&mut job, step) {
			// Without a desktop, the terminal and the log still get the result.
			wprintln!("Could not show the extraction window: {error}");
			job.wait_for_end();
		}
	}
	job.succeeded
}

enum Step {
	Running,
	Extracted,
	Closed,
	Message(Message),
}

struct Message {
	heading: String,
	addon: String,
	text: String,
}

impl Message {
	fn clipboard_text(&self) -> String {
		format!("{}\n{}\n\n{}", self.heading, self.addon, self.text)
	}
}

struct View {
	progress: String,
	fraction: f64,
	/// Labels and values, like the Downloader's columns.
	details: Vec<(String, String)>,
	cancel: String,
	can_cancel: bool,
}

struct Job {
	title: String,
	size: u64,
	started: Instant,
	transaction: Transaction,
	events: Receiver<Event>,
	succeeded: bool,
	ended: bool,
	messages: Messages,
	units: SizeUnit,
}

impl Job {
	fn new(title: String, transaction: Transaction, events: Receiver<Event>) -> Self {
		let settings = app_data!().settings.read();
		let messages = Messages::new(settings.language.as_deref());
		Self { title, size: 0, started: Instant::now(), transaction, events, succeeded: false, ended: false, messages, units: settings.size_unit }
	}

	/// Handles the next event, waiting up to `timeout` for it.
	fn wait(&mut self, timeout: Duration) -> Step {
		match self.events.recv_timeout(timeout) {
			Ok(Event::Opened { title, size }) => {
				if let Some(title) = title.filter(|title| !title.trim().is_empty()) {
					self.title = title.split_whitespace().collect::<Vec<_>>().join(" ");
				}
				self.size = size;
				Step::Running
			}
			Ok(Event::Extracted) => Step::Extracted,
			Ok(Event::Ended(outcome)) => self.end(outcome),
			Err(RecvTimeoutError::Timeout) => Step::Running,
			Err(RecvTimeoutError::Disconnected) if self.ended => Step::Closed,
			// The thread panicked, which the panic hook has logged.
			Err(RecvTimeoutError::Disconnected) => self.end(Outcome::Failed("ERR_UNKNOWN".into())),
		}
	}

	fn wait_for_end(&mut self) -> Step {
		loop {
			let step = self.wait(Duration::from_secs(1));
			if matches!(step, Step::Closed | Step::Message(_)) {
				return step;
			}
		}
	}

	fn end(&mut self, outcome: Outcome) -> Step {
		self.ended = true;
		let warnings = transaction_snapshot(self.transaction.id).ok().flatten().map(|snapshot| snapshot.warnings).unwrap_or_default();
		let (heading, errors) = match outcome {
			Outcome::Cancelled => return Step::Closed,
			Outcome::Finished => {
				self.succeeded = true;
				if warnings.is_empty() {
					return Step::Closed;
				}
				("extraction_window.problem", warnings)
			}
			Outcome::Problem(error) => ("extraction_window.problem", warnings.into_iter().chain([error]).collect()),
			Outcome::Failed(error) => ("extraction_window.failed", vec![error]),
		};
		let text = errors.iter().map(|error| self.messages.error(error)).collect::<Vec<_>>().join("\n\n");
		Step::Message(Message { heading: self.messages.text(heading).to_owned(), addon: self.title.clone(), text })
	}

	fn cancel(&self) {
		self.transaction.cancel();
	}

	fn view(&self) -> View {
		let snapshot = transaction_snapshot(self.transaction.id).ok().flatten();
		let (progress, status, state) =
			snapshot.map_or((0, None, JobState::Running), |snapshot| (snapshot.progress, snapshot.status, snapshot.state));
		self.view_of(progress, status.as_deref(), state, self.started.elapsed())
	}

	// Matches the texts and the average speed the app shows for the same job.
	fn view_of(&self, progress: u16, status: Option<&str>, state: JobState, elapsed: Duration) -> View {
		let fraction = f64::from(progress) / 10000.;
		let percent = f64::from(progress) / 100.;
		let messages = &self.messages;
		let text = match status {
			Some("verifying") => messages.format("verifying", &[("progress", &format!("{percent}%"))]),
			_ if progress == 0 => messages.text("extracting").to_owned(),
			_ => messages.format(
				"extracting_progress",
				&[
					("pct", &percent.to_string()),
					("data", &self.size_text(self.size as f64 * fraction)),
					("dataTotal", &self.size_text(self.size as f64)),
				],
			),
		};
		let mut details = Vec::new();
		if self.size > 0 {
			if progress > 0 && !elapsed.is_zero() {
				let speed = self.size as f64 * fraction / elapsed.as_secs_f64();
				details.push((messages.text("speed").to_owned(), format!("{}/s", self.size_text(speed))));
			}
			details.push((messages.text("total_filesize").to_owned(), self.size_text(self.size as f64)));
		}
		let cancelling = matches!(state, JobState::Cancelling | JobState::Cancelled);
		View {
			progress: text,
			fraction,
			details,
			cancel: messages.text(if cancelling { "cancelling" } else { "cancel" }).to_owned(),
			can_cancel: state == JobState::Running,
		}
	}

	fn size_text(&self, bytes: f64) -> String {
		format_size(bytes, self.units, &self.messages.language)
	}
}

/// Matches `formatSize` in app/format.js.
fn format_size(bytes: f64, units: SizeUnit, language: &str) -> String {
	let (base, names) = match units {
		SizeUnit::Iec => (1024., ["B", "KiB", "MiB", "GiB", "TiB"]),
		SizeUnit::Si => (1000., ["B", "kB", "MB", "GB", "TB"]),
	};
	let (mut value, mut unit) = (bytes, 0);
	let rounded = |value: f64, unit: usize| if unit == 0 { value.round() } else { (value * 100.).round() / 100. };
	while rounded(value, unit) >= base && unit < names.len() - 1 {
		value /= base;
		unit += 1;
	}
	let number = rounded(value, unit).to_string();
	let (whole, fraction) = number.split_once('.').map_or((number.as_str(), None), |(whole, fraction)| (whole, Some(fraction)));
	let (decimal, group) = match language {
		"en" | "kr" | "zh-cn" => (".", ","),
		"de" | "nl" | "tr" | "pt-BR" => (",", "."),
		"fr" => (",", "\u{202f}"),
		"ru" | "uk" => (",", "\u{a0}"),
		"es" | "pl" => (",", ""),
		_ => (".", ""),
	};
	let mut text = whole.to_owned();
	if whole.len() > 3 {
		text.insert_str(whole.len() - 3, group);
	}
	if let Some(fraction) = fraction {
		text += decimal;
		text += fraction;
	}
	format!("{text} {}", names[unit])
}

struct Messages {
	language: String,
	table: Value,
}

impl Messages {
	fn new(language: Option<&str>) -> Self {
		let mut languages: Value = serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/extraction-window.json"))).expect("build.rs writes valid JSON");
		// The app also looks for "de" when the system uses "de-DE", and falls back to English.
		let system = platform::system_language();
		let language = [language, system.as_deref(), system.as_deref().and_then(|system| system.split('-').next())]
			.into_iter()
			.flatten()
			.find(|language| languages.get(language).is_some())
			.unwrap_or("en")
			.to_owned();
		Self { table: languages[&language].take(), language }
	}

	fn text<'a>(&'a self, key: &'a str) -> &'a str {
		key.split('.').try_fold(&self.table, |value, part| value.get(part)).and_then(Value::as_str).unwrap_or_else(|| english::text(key))
	}

	fn format(&self, key: &str, values: &[(&str, &str)]) -> String {
		values.iter().fold(self.text(key).to_owned(), |text, (name, value)| text.replace(&format!("{{{name}}}"), value))
	}

	fn error(&self, error: &str) -> String {
		english::message_from(|key| self.text(key), error)
	}
}

fn open_logs() {
	crate::logging::flush();
	std::thread::spawn(crate::logging::open_directory);
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rgb(u8, u8, u8);

impl Rgb {
	fn channels(self) -> [f64; 3] {
		[self.0, self.1, self.2].map(|channel| f64::from(channel) / 255.)
	}

	/// Scales the HSL lightness, like the `-dark` tokens in public/global.css.
	fn scale_lightness(self, scale: f64) -> Self {
		let channels = self.channels();
		let (max, min) = (channels.iter().copied().fold(0., f64::max), channels.iter().copied().fold(1., f64::min));
		let lightness = (max + min) / 2.;
		let scaled = lightness * scale;
		let chroma = |lightness: f64| 1. - (2. * lightness - 1.).abs();
		let ratio = if chroma(lightness) > 0. { chroma(scaled) / chroma(lightness) } else { 0. };
		let [red, green, blue] = channels.map(|channel| ((scaled + (channel - lightness) * ratio) * 255.).round() as u8);
		Self(red, green, blue)
	}
}

/// The theme tokens this window uses from public/global.css.
#[derive(Clone, Copy)]
struct Palette {
	dark: bool,
	background: Rgb,
	text: Rgb,
	muted: Rgb,
	track: Rgb,
	border: Rgb,
	control: Rgb,
	control_hover: Rgb,
	control_border: Rgb,
	fill: Rgb,
}

impl Palette {
	fn new() -> Self {
		let settings = app_data!().settings.read();
		let color = settings.color_success;
		let fill = Rgb((color >> 16) as u8, (color >> 8) as u8, color as u8).scale_lightness(0.75);
		let dark = match settings.theme {
			Theme::Dark => true,
			Theme::Light => false,
			Theme::System => platform::system_dark(),
		};
		if dark {
			Self {
				dark,
				background: Rgb(0x1a, 0x1a, 0x1a),
				text: WHITE,
				muted: Rgb(0xaa, 0xaa, 0xaa),
				track: Rgb(0x13, 0x13, 0x13),
				border: Rgb(0x41, 0x41, 0x41),
				control: Rgb(0x31, 0x31, 0x31),
				control_hover: Rgb(0x41, 0x41, 0x41),
				control_border: Rgb(0x48, 0x48, 0x48),
				fill,
			}
		} else {
			Self {
				dark,
				background: Rgb(0xee, 0xf0, 0xf3),
				text: Rgb(0x1d, 0x1d, 0x1f),
				muted: Rgb(0x5f, 0x63, 0x68),
				track: WHITE,
				border: Rgb(0xd0, 0xd4, 0xda),
				control: Rgb(0xe3, 0xe6, 0xea),
				control_hover: Rgb(0xd3, 0xd7, 0xdd),
				control_border: Rgb(0xc4, 0xc9, 0xd0),
				fill,
			}
		}
	}
}

/// The app's own font. Development builds load the interface from Vite and have no bundled copy.
fn bundled_font() -> Option<Vec<u8>> {
	crate::app_context().assets().get(&FONT_ASSET.into()).map(|font| font.into_owned())
}

#[cfg(test)]
mod tests {
	use super::*;

	fn job(units: SizeUnit, language: &str) -> Job {
		let mut job = Job::new("addon.gma".into(), new_extraction(), channel().1);
		job.messages = Messages::new(Some(language));
		(job.units, job.size) = (units, 100 * 1024 * 1024);
		job
	}

	#[test]
	fn views_show_the_same_progress_as_the_app() {
		let job = job(SizeUnit::Iec, "en");
		let view = job.view_of(0, None, JobState::Running, Duration::from_secs(1));
		assert_eq!((view.progress.as_str(), view.details.len(), view.can_cancel), ("Extracting", 1, true));
		assert_eq!(job.view_of(2512, Some("verifying"), JobState::Running, Duration::from_secs(1)).progress, "Verifying 25.12%");
		let view = job.view_of(5000, Some("extracting"), JobState::Running, Duration::from_secs(2));
		assert_eq!(view.progress, "Extracting 50% (50 MiB / 100 MiB)");
		assert_eq!(view.details, [("Speed".to_owned(), "25 MiB/s".to_owned()), ("Total".to_owned(), "100 MiB".to_owned())]);
		assert!(!job.view_of(10000, Some("extracting"), JobState::Committing, Duration::from_secs(2)).can_cancel);
		let view = job.view_of(5000, Some("extracting"), JobState::Cancelling, Duration::from_secs(2));
		assert_eq!((view.cancel.as_str(), view.can_cancel), ("Cancelling…", false));
		job.transaction.finished(());
	}

	#[test]
	fn sizes_match_the_app_formatting() {
		for (bytes, units, language, expected) in [
			(0., SizeUnit::Iec, "en", "0 B"),
			(1023., SizeUnit::Iec, "en", "1,023 B"),
			(1536., SizeUnit::Iec, "en", "1.5 KiB"),
			(1536., SizeUnit::Si, "en", "1.54 kB"),
			(1048575., SizeUnit::Iec, "en", "1 MiB"),
			(1023.5 * 1024. * 1024., SizeUnit::Iec, "de", "1.023,5 MiB"),
			(999_999_999., SizeUnit::Si, "fr", "1 GB"),
		] {
			assert_eq!(format_size(bytes, units, language), expected);
		}
	}

	#[test]
	fn outcomes_close_the_window_or_explain_the_error() {
		let mut finished = job(SizeUnit::Iec, "en");
		assert!(matches!(finished.end(Outcome::Finished), Step::Closed));
		assert!(finished.succeeded);
		finished.transaction.finished(());

		let mut warned = job(SizeUnit::Iec, "en");
		warned.transaction.warning("ERR_RECYCLE_RETAINED:C:/previous".into());
		let Step::Message(message) = warned.end(Outcome::Finished) else { panic!("The warning is not shown") };
		assert_eq!(message.heading, "Extracted, with a problem");
		assert!(message.text.ends_with("\nC:/previous"));
		assert!(warned.succeeded);
		warned.transaction.finished(());

		let mut failed = job(SizeUnit::Iec, "de");
		let Step::Message(message) = failed.end(Outcome::Failed("ERR_GMA_INVALID_HEADER".into())) else { panic!("The error is not shown") };
		assert_eq!(message.heading, "Dieses Addon konnte nicht entpackt werden");
		assert!(!message.text.starts_with("ERR_"));
		assert_eq!(message.clipboard_text(), format!("{}\naddon.gma\n\n{}", message.heading, message.text));
		assert!(!failed.succeeded);
		failed.transaction.finished(());
	}

	#[test]
	fn darker_colors_keep_their_hue() {
		assert_eq!(Rgb(0x30, 0xa6, 0x61).scale_lightness(0.75), Rgb(0x24, 0x7d, 0x49));
		assert_eq!(WHITE.scale_lightness(0.75), Rgb(0xbf, 0xbf, 0xbf));
	}
}
