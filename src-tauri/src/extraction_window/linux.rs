use std::{cell::RefCell, io::Write, os::unix::ffi::OsStrExt, rc::Rc, time::Duration};

use gtk::{atk::prelude::*, gdk, glib, pango, prelude::*};

use super::{Job, Message, Palette, Rgb, Step, View, FOCUS_RING, REFRESH_INTERVAL, WHITE};
use crate::APP_NAME;

const WIDTH: i32 = 460;
const PADDING: i32 = 20;
const GAP: i32 = 12;
const BAR_HEIGHT: i32 = 30;
const MAX_TEXT_LINES: i32 = 15;

pub fn system_language() -> Option<String> {
	let name = glib::language_names().first()?.split(['.', '@']).next()?.replace('_', "-");
	(name != "C" && name != "POSIX").then_some(name)
}

/// WebKitGTK decides this the same way for the app itself.
pub fn system_dark() -> bool {
	gtk::Settings::default().is_some_and(|settings| {
		settings.is_gtk_application_prefer_dark_theme() || settings.gtk_theme_name().is_some_and(|name| name.to_lowercase().ends_with("-dark"))
	})
}

pub fn show(job: &mut Job, step: Step) -> Result<(), String> {
	// Fontconfig needs the file for as long as text is drawn.
	let font = match add_font() {
		Ok(font) => font,
		Err(error) => {
			wprintln!("Could not load the app font: {error}");
			None
		}
	};
	glib::set_prgname(Some(APP_NAME));
	gtk::init().map_err(|error| error.to_string())?;

	let palette = Palette::new();
	if let Some(settings) = gtk::Settings::default() {
		settings.set_gtk_application_prefer_dark_theme(palette.dark);
	}
	let window = Window::new(&palette)?;
	window.handle(job, step);

	let commands = window.commands.clone();
	while !window.closed.get() {
		// Blocks until something happens, at the latest when the timer below fires.
		gtk::main_iteration();
		for command in commands.take() {
			match command {
				Command::Copy => {
					if let Some(message) = &*window.message.borrow() {
						let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
						clipboard.set_text(&message.clipboard_text());
						// Hands the text to the desktop's clipboard manager, so it outlives this process.
						clipboard.store();
						window.copy.set_label(job.messages.text("diagnostics_copied"));
					}
				}
				Command::Logs => super::open_logs(),
				Command::Close if window.message.borrow().is_some() => window.closed.set(true),
				Command::Close => {
					job.cancel();
					window.handle(job, Step::Running);
				}
				Command::Refresh if window.message.borrow().is_none() => {
					let step = job.wait(Duration::ZERO);
					window.handle(job, step);
				}
				Command::Refresh => {}
			}
		}
	}
	window.timer.remove();
	drop(font);
	Ok(())
}

enum Command {
	Refresh,
	Copy,
	Logs,
	Close,
}

struct Window {
	window: gtk::Window,
	title: gtk::Label,
	bar: gtk::DrawingArea,
	details: gtk::Label,
	addon: gtk::Label,
	text: gtk::Label,
	content: gtk::Box,
	copy: gtk::Button,
	logs: gtk::Button,
	close: gtk::Button,
	view: Rc<RefCell<Option<View>>>,
	commands: Rc<RefCell<Vec<Command>>>,
	message: RefCell<Option<Message>>,
	closed: std::cell::Cell<bool>,
	muted: Rgb,
	timer: glib::SourceId,
}

impl Window {
	fn new(palette: &Palette) -> Result<Self, String> {
		let screen = gdk::Screen::default().ok_or("There is no screen")?;
		let provider = gtk::CssProvider::new();
		provider.load_from_data(css(palette).as_bytes()).map_err(|error| error.to_string())?;
		gtk::StyleContext::add_provider_for_screen(&screen, &provider, gtk::STYLE_PROVIDER_PRIORITY_USER);

		let commands = Rc::new(RefCell::new(Vec::new()));
		let send = |command: fn() -> Command| {
			let commands = commands.clone();
			move || commands.borrow_mut().push(command())
		};

		let window = gtk::Window::builder().title(APP_NAME).icon_name(APP_NAME).resizable(false).window_position(gtk::WindowPosition::Center).build();
		window.style_context().add_class("extraction");
		let label = |name: &str| {
			// Long texts wrap or end in an ellipsis instead of widening the window.
			let label = gtk::Label::builder().xalign(0.).max_width_chars(1).build();
			label.set_widget_name(name);
			label
		};
		let title = label("title");
		title.set_ellipsize(pango::EllipsizeMode::End);
		let details = label("details");
		details.set_max_width_chars(-1);
		let addon = label("addon");
		addon.set_ellipsize(pango::EllipsizeMode::End);
		let text = label("text");
		text.set_line_wrap(true);
		text.set_line_wrap_mode(pango::WrapMode::WordChar);
		text.set_selectable(true);
		text.set_can_focus(false);
		text.set_lines(MAX_TEXT_LINES);
		text.set_ellipsize(pango::EllipsizeMode::End);

		let view: Rc<RefCell<Option<View>>> = Rc::default();
		let bar = gtk::DrawingArea::new();
		bar.set_size_request(WIDTH - PADDING * 2, BAR_HEIGHT);
		bar.set_widget_name("bar");
		bar.connect_draw({
			let view = view.clone();
			move |bar, context| {
				if let Some(view) = &*view.borrow() {
					draw_bar(bar, context, view);
				}
				glib::Propagation::Stop
			}
		});

		let [copy, logs, close] = [(); 3].map(|()| gtk::Button::with_label(""));
		copy.connect_clicked({
			let send = send(|| Command::Copy);
			move |_| send()
		});
		logs.connect_clicked({
			let send = send(|| Command::Logs);
			move |_| send()
		});
		close.connect_clicked({
			let send = send(|| Command::Close);
			move |_| send()
		});
		window.connect_delete_event({
			let send = send(|| Command::Close);
			move |_, _| {
				send();
				glib::Propagation::Stop
			}
		});
		window.connect_key_press_event({
			let send = send(|| Command::Close);
			move |_, event| {
				if event.keyval() != gdk::keys::constants::Escape {
					return glib::Propagation::Proceed;
				}
				send();
				glib::Propagation::Stop
			}
		});

		let row = gtk::Box::new(gtk::Orientation::Horizontal, GAP);
		row.pack_start(&copy, false, false, 0);
		row.pack_start(&details, true, true, 0);
		row.pack_end(&close, false, false, 0);
		row.pack_end(&logs, false, false, 0);
		let content = gtk::Box::new(gtk::Orientation::Vertical, GAP);
		content.set_border_width(PADDING as u32);
		content.set_size_request(WIDTH, -1);
		for child in [title.upcast_ref::<gtk::Widget>(), bar.upcast_ref(), addon.upcast_ref(), text.upcast_ref(), row.upcast_ref()] {
			content.pack_start(child, false, false, 0);
		}
		window.add(&content);
		window.set_default_size(WIDTH, -1);

		let timer = glib::timeout_add_local(REFRESH_INTERVAL, {
			let send = send(|| Command::Refresh);
			move || {
				send();
				glib::ControlFlow::Continue
			}
		});
		Ok(Self {
			window, title, bar, details, addon, text, content, copy, logs, close, view, commands, timer,
			muted: palette.muted,
			message: Default::default(),
			closed: Default::default(),
		})
	}

	fn show_parts(&self, message: bool) {
		self.content.show_all();
		self.bar.set_visible(!message);
		for widget in [self.addon.upcast_ref::<gtk::Widget>(), self.text.upcast_ref(), self.copy.upcast_ref(), self.logs.upcast_ref()] {
			widget.set_visible(message);
		}
		// Shown last, because it takes its size from the visible parts.
		self.window.show();
	}

	fn handle(&self, job: &Job, step: Step) {
		match step {
			Step::Running => {
				let view = job.view();
				self.title.set_text(&job.title);
				self.details.set_markup(&self.details_markup(&view));
				self.close.set_label(&view.cancel);
				self.close.set_sensitive(view.can_cancel);
				if let Some(accessible) = self.bar.accessible() {
					accessible.set_name(&view.progress);
				}
				let first = self.view.replace(Some(view)).is_none();
				self.bar.queue_draw();
				if first {
					self.show_parts(false);
				}
			}
			// xdg-open can stay open for as long as the file manager does.
			Step::Extracted => self.window.hide(),
			Step::Message(message) => {
				self.title.set_text(&message.heading);
				self.addon.set_text(&message.addon);
				self.text.set_text(&message.text);
				self.details.set_text("");
				self.copy.set_label(job.messages.text("extraction_window.copy_error"));
				self.logs.set_label(job.messages.text("open_logs"));
				self.close.set_label(job.messages.text("close"));
				self.close.set_sensitive(true);
				self.message.replace(Some(message));
				self.show_parts(true);
				self.close.grab_focus();
				self.window.present();
			}
			Step::Closed => self.closed.set(true),
		}
	}

	fn details_markup(&self, view: &View) -> String {
		let parts = view.details.iter().map(|(label, value)| {
			format!("<span foreground=\"{}\">{}</span>  {}", hex(self.muted), glib::markup_escape_text(label), glib::markup_escape_text(value))
		});
		parts.collect::<Vec<_>>().join("     ")
	}
}

fn draw_bar(bar: &gtk::DrawingArea, context: &gtk::cairo::Context, view: &View) {
	let (width, height) = (f64::from(bar.allocated_width()), f64::from(bar.allocated_height()));
	let style = bar.style_context();
	let layout = bar.create_pango_layout(Some(&view.progress));
	let (text_width, text_height) = layout.pixel_size();
	let (x, y) = ((width - f64::from(text_width)) / 2., (height - f64::from(text_height)) / 2.);
	gtk::render_background(&style, context, 0., 0., width, height);
	gtk::render_layout(&style, context, x, y, &layout);
	context.save().ok();
	context.rectangle(0., 0., (width * view.fraction).round(), height);
	context.clip();
	style.save();
	style.add_class("done");
	gtk::render_background(&style, context, 0., 0., width, height);
	gtk::render_layout(&style, context, x, y, &layout);
	style.restore();
	context.restore().ok();
	gtk::render_frame(&style, context, 0., 0., width, height);
}

fn hex(Rgb(red, green, blue): Rgb) -> String {
	format!("#{red:02x}{green:02x}{blue:02x}")
}

fn css(palette: &Palette) -> String {
	let [background, text, muted, track, border, control, control_hover, control_border, fill, white, focus] = [
		palette.background, palette.text, palette.muted, palette.track, palette.border, palette.control, palette.control_hover,
		palette.control_border, palette.fill, WHITE, FOCUS_RING,
	]
	.map(hex);
	format!(
		"window.extraction {{ background: {background}; color: {text}; font: 13px Inter, sans-serif; }}
		.extraction label {{ color: inherit; font: inherit; background: none; text-shadow: none; }}
		.extraction #title {{ font-size: 15px; font-weight: bold; }}
		.extraction #addon {{ color: {muted}; }}
		.extraction #bar {{ background: {track}; border: 1px solid {border}; border-radius: 4px; color: {text}; }}
		.extraction #bar.done {{ background: {fill}; color: {white}; }}
		.extraction button {{ min-height: 32px; min-width: 60px; padding: 0 14px; border: 1px solid {control_border}; border-radius: 4px;
			background: {control}; color: {text}; box-shadow: none; text-shadow: none; -gtk-icon-shadow: none; outline: none; }}
		.extraction button:hover {{ background: {control_hover}; }}
		.extraction button:disabled {{ opacity: .45; }}
		.extraction button:focus {{ box-shadow: 0 0 0 2px {focus}; }}
		.extraction titlebar button, .extraction headerbar button {{ min-height: 0; min-width: 0; padding: 4px; border: none; background: none; }}"
	)
}

#[link(name = "fontconfig")]
extern "C" {
	fn FcConfigAppFontAddFile(config: *mut libc::c_void, file: *const libc::c_char) -> libc::c_int;
}

fn add_font() -> std::io::Result<Option<tempfile::NamedTempFile>> {
	let Some(font) = super::bundled_font() else { return Ok(None) };
	let mut file = tempfile::Builder::new().prefix("nwmpublisher-font-").suffix(".ttf").tempfile()?;
	file.write_all(&font)?;
	let path = std::ffi::CString::new(file.path().as_os_str().as_bytes())?;
	// A null configuration is the one GTK uses.
	if unsafe { FcConfigAppFontAddFile(std::ptr::null_mut(), path.as_ptr()) } == 0 {
		return Err(std::io::Error::other("fontconfig rejected the font"));
	}
	Ok(Some(file))
}
