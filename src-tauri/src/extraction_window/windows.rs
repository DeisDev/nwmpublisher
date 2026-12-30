use std::cell::{Cell, RefCell};

use windows::{
	core::{w, Interface, Result, HSTRING, PCWSTR},
	Win32::{
		Foundation::{GlobalFree, COLORREF, E_FAIL, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
		Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME},
		Graphics::{
			Direct2D::{
				Common::{D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F},
				D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_ALIASED, D2D1_DRAW_TEXT_OPTIONS_CLIP,
				D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_ROUNDED_RECT,
			},
			DirectWrite::*,
			Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE},
			Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
			Gdi::{CreateSolidBrush, GetMonitorInfoW, InvalidateRect, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST},
		},
		System::{
			DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
			LibraryLoader::GetModuleHandleW,
			Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
			Ole::CF_UNICODETEXT,
			SystemServices::SS_OWNERDRAW,
		},
		UI::{
			Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_NOFOCUSRECT},
			HiDpi::{AdjustWindowRectExForDpi, GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI},
			Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus},
			WindowsAndMessaging::*,
		},
	},
};

use super::{Job, Message, Palette, Rgb, Step, View, FOCUS_RING, REFRESH_INTERVAL, WHITE};
use crate::APP_NAME;

// Everything below is in 96 DPI units.
const WIDTH: f32 = 460.;
const PADDING: f32 = 20.;
const TITLE_HEIGHT: f32 = 22.;
const BAR_HEIGHT: f32 = 30.;
const BUTTON_HEIGHT: f32 = 34.;
const GAP: f32 = 12.;
const MAX_TEXT_HEIGHT: f32 = 260.;
/// Room inside a button's control for its focus ring.
const RING: f32 = 3.;
const CORNER: f32 = 4.;

// Enter and Escape send these, and so do the title bar's close button and the matching buttons.
const ENTER: i32 = IDOK.0;
const CLOSE: i32 = IDCANCEL.0;
const TITLE: i32 = 100;
const BAR: i32 = 101;
const DETAILS: i32 = 102;
const TEXT: i32 = 103;
const COPY: i32 = 104;
const LOGS: i32 = 105;

/// tauri-build embeds the app icon under this ID.
const ICON: PCWSTR = PCWSTR(32512 as *const u16);

pub fn system_language() -> Option<String> {
	let (mut count, mut length) = (0, 0);
	unsafe {
		GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut length).ok()?;
		let mut names = vec![0; length as usize];
		GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, Some(windows::core::PWSTR(names.as_mut_ptr())), &mut length).ok()?;
		names.split(|&unit| unit == 0).next().map(String::from_utf16_lossy)
	}
}

pub fn system_dark() -> bool {
	winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
		.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
		.and_then(|key| key.get_value::<u32, _>("AppsUseLightTheme"))
		.is_ok_and(|light| light == 0)
}

pub fn show(job: &mut Job, step: Step) -> Result<()> {
	let window = Window {
		view: RefCell::new(job.view()),
		job: RefCell::new(job),
		message: RefCell::new(None),
		palette: Palette::new(),
		drawing: Drawing::new()?,
		hovered: Cell::new(HWND::default()),
		dpi: Cell::new(96),
		hwnd: Cell::new(HWND::default()),
		width: Cell::new(WIDTH),
		controls: Cell::new([HWND::default(); 7]),
	};
	unsafe {
		window.create()?;
		window.handle(step);
		window.layout();
		ShowWindow(window.hwnd.get(), SW_SHOWNORMAL).ok().ok();
		SetForegroundWindow(window.hwnd.get()).ok().ok();
		if SetTimer(Some(window.hwnd.get()), 1, REFRESH_INTERVAL.as_millis() as u32, None) == 0 {
			return Err(windows::core::Error::from_thread());
		}

		let mut message = MSG::default();
		while GetMessageW(&mut message, None, 0, 0).0 > 0 {
			if !IsDialogMessageW(window.hwnd.get(), &message).as_bool() {
				TranslateMessage(&message).ok().ok();
				DispatchMessageW(&message);
			}
		}
		SetWindowLongPtrW(window.hwnd.get(), GWLP_USERDATA, 0);
		DestroyWindow(window.hwnd.get())
	}
}

struct Window<'a> {
	job: RefCell<&'a mut Job>,
	view: RefCell<View>,
	message: RefCell<Option<Message>>,
	palette: Palette,
	drawing: Drawing,
	hovered: Cell<HWND>,
	dpi: Cell<u32>,
	hwnd: Cell<HWND>,
	width: Cell<f32>,
	/// The title, bar, details, message text, Copy Error, Open Logs Folder and Cancel or Close controls.
	controls: Cell<[HWND; 7]>,
}

impl Window<'_> {
	unsafe fn create(&self) -> Result<()> {
		// Fails harmlessly if something has already set it.
		SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2).ok();

		let instance: HINSTANCE = GetModuleHandleW(None)?.into();
		let icon = |width, height| LoadImageW(Some(instance), ICON, IMAGE_ICON, GetSystemMetrics(width), GetSystemMetrics(height), LR_SHARED).map(|icon| HICON(icon.0));
		let class = w!("nwmpublisher-extraction");
		let background = self.palette.background;
		let registered = RegisterClassExW(&WNDCLASSEXW {
			cbSize: size_of::<WNDCLASSEXW>() as u32,
			lpfnWndProc: Some(window_procedure),
			hInstance: instance,
			hIcon: icon(SM_CXICON, SM_CYICON).unwrap_or_default(),
			hIconSm: icon(SM_CXSMICON, SM_CYSMICON).unwrap_or_default(),
			hCursor: LoadCursorW(None, IDC_ARROW)?,
			hbrBackground: CreateSolidBrush(COLORREF(u32::from_le_bytes([background.0, background.1, background.2, 0]))),
			lpszClassName: class,
			..Default::default()
		});
		if registered == 0 {
			return Err(windows::core::Error::from_thread());
		}

		// Open on the screen with the file manager.
		let mut cursor = POINT::default();
		GetCursorPos(&mut cursor).ok();
		let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
		let (mut dpi, mut dpi_y) = (96, 96);
		GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y).ok();
		self.dpi.set(dpi);
		let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
		GetMonitorInfoW(monitor, &mut info).ok()?;
		let area = info.rcWork;
		let size = self.outer_size(self.progress_height())?;

		let hwnd = CreateWindowExW(
			WINDOW_EX_STYLE::default(),
			class,
			&HSTRING::from(APP_NAME),
			STYLE,
			(area.left + area.right - size.0) / 2,
			(area.top + area.bottom - size.1) / 2,
			size.0,
			size.1,
			None,
			None,
			Some(instance),
			Some((self as *const Self).cast()),
		)?;
		self.hwnd.set(hwnd);
		let dark = i32::from(self.palette.dark);
		DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), size_of::<i32>() as u32).ok();

		// Standard controls that this window paints itself, so the keyboard and screen readers work as usual.
		let text = WINDOW_STYLE(SS_OWNERDRAW.0);
		let button = WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32);
		let mut controls = [HWND::default(); 7];
		for (control, (id, class, style)) in controls.iter_mut().zip([
			(TITLE, w!("STATIC"), text),
			(BAR, w!("STATIC"), text),
			(DETAILS, w!("STATIC"), text),
			(TEXT, w!("STATIC"), text),
			(COPY, w!("BUTTON"), button),
			(LOGS, w!("BUTTON"), button),
			(CLOSE, w!("BUTTON"), button),
		]) {
			let id = HMENU(id as usize as *mut _);
			*control = CreateWindowExW(WINDOW_EX_STYLE::default(), class, None, WS_CHILD | style, 0, 0, 0, 0, Some(hwnd), Some(id), Some(instance), None)?;
		}
		self.controls.set(controls);
		Ok(())
	}

	fn scale(&self, units: f32) -> i32 {
		(units * self.dpi.get() as f32 / 96.).round() as i32
	}

	unsafe fn outer_size(&self, height: f32) -> Result<(i32, i32)> {
		let mut frame = RECT { right: self.scale(self.width.get()), bottom: self.scale(height), ..Default::default() };
		AdjustWindowRectExForDpi(&mut frame, STYLE, false, WINDOW_EX_STYLE::default(), self.dpi.get())?;
		Ok((frame.right - frame.left, frame.bottom - frame.top))
	}

	fn progress_height(&self) -> f32 {
		PADDING * 2. + TITLE_HEIGHT + BAR_HEIGHT + BUTTON_HEIGHT + GAP * 2.
	}

	/// Places the controls for the current contents and resizes the window to fit.
	unsafe fn layout(&self) {
		let [title, bar, details, text, copy, logs, close] = self.controls.get();
		let message = self.message.borrow().as_ref().map(|_| window_text(text));
		let button_width = |control| (self.drawing.measure(&window_text(control), &self.drawing.centered, f32::MAX).0.ceil() + 28.).max(88.);
		// Some languages need more room for three buttons.
		let buttons = if message.is_some() { [copy, logs, close].map(button_width).iter().sum::<f32>() + GAP * 2. } else { 0. };
		let width = (buttons + PADDING * 2.).max(WIDTH);
		self.width.set(width);
		let content = width - PADDING * 2.;
		let place = |control, x: f32, y: f32, width: f32, height: f32| {
			let (left, top) = (self.scale(x), self.scale(y));
			SetWindowPos(control, None, left, top, self.scale(x + width) - left, self.scale(y + height) - top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW).ok();
			InvalidateRect(Some(control), None, false).ok().ok();
		};
		let button = |control, right: f32, y: f32| {
			let width = button_width(control);
			place(control, right - width - RING, y - RING, width + RING * 2., BUTTON_HEIGHT + RING * 2.);
			right - width
		};

		place(title, PADDING, PADDING, content, TITLE_HEIGHT);
		let mut y = PADDING + TITLE_HEIGHT + GAP;
		let shown = |control, shown: bool| ShowWindow(control, if shown { SW_SHOWNA } else { SW_HIDE }).ok().ok();
		if let Some(message) = &message {
			let height = self.drawing.measure(message, &self.drawing.wrapped, content).1.ceil().min(MAX_TEXT_HEIGHT);
			place(text, PADDING, y, content, height);
			y += height + GAP * 1.5;
			let end = button(close, width - PADDING, y);
			button(logs, end - GAP, y);
			button(copy, PADDING + button_width(copy), y);
		} else {
			place(bar, PADDING, y, content, BAR_HEIGHT);
			y += BAR_HEIGHT + GAP;
			let end = button(close, width - PADDING, y);
			place(details, PADDING, y, end - GAP - PADDING, BUTTON_HEIGHT);
		}
		for (control, in_message) in [(bar, false), (details, false), (text, true), (copy, true), (logs, true)] {
			shown(control, in_message == message.is_some());
		}
		if let Ok((width, height)) = self.outer_size(y + BUTTON_HEIGHT + PADDING) {
			SetWindowPos(self.hwnd.get(), None, 0, 0, width, height, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE).ok();
		}
		InvalidateRect(Some(self.hwnd.get()), None, true).ok().ok();
	}

	unsafe fn handle(&self, step: Step) {
		let [title, bar, details, text, copy, logs, close] = self.controls.get();
		match step {
			// The folder opens in front of this window, which closes right after.
			Step::Running | Step::Extracted => {
				let job = self.job.borrow();
				let view = job.view();
				set_text(title, &job.title);
				set_text(bar, &view.progress);
				set_text(details, &view.details.iter().map(|(label, value)| format!("{label} {value}")).collect::<Vec<_>>().join(", "));
				let relabelled = set_text(close, &view.cancel);
				drop(job);
				EnableWindow(close, view.can_cancel).ok().ok();
				let moved = self.view.replace(view).fraction != self.view.borrow().fraction;
				if moved {
					InvalidateRect(Some(bar), None, false).ok().ok();
				}
				if relabelled {
					self.layout();
				}
			}
			Step::Message(message) => {
				let job = self.job.borrow();
				set_text(title, &message.heading);
				set_text(text, &format!("{}\n\n{}", message.addon, message.text));
				set_text(copy, job.messages.text("extraction_window.copy_error"));
				set_text(logs, job.messages.text("open_logs"));
				set_text(close, job.messages.text("close"));
				drop(job);
				self.message.replace(Some(message));
				EnableWindow(close, true).ok().ok();
				self.layout();
				SetFocus(Some(close)).ok();
			}
			Step::Closed => PostQuitMessage(0),
		}
	}

	unsafe fn tick(&self) {
		if self.message.borrow().is_none() {
			let step = self.job.borrow_mut().wait(std::time::Duration::ZERO);
			self.handle(step);
		}

		let mut cursor = POINT::default();
		GetCursorPos(&mut cursor).ok();
		let hovered = WindowFromPoint(cursor);
		let previous = self.hovered.replace(hovered);
		if previous != hovered {
			for control in self.controls.get().into_iter().filter(|control| [previous, hovered].contains(control)) {
				InvalidateRect(Some(control), None, false).ok().ok();
			}
		}
	}

	unsafe fn command(&self, id: i32) {
		match id {
			ENTER => {
				let focused = GetDlgCtrlID(GetFocus());
				if [COPY, LOGS, CLOSE].contains(&focused) {
					self.command(focused);
				}
			}
			COPY => self.copy(),
			LOGS => super::open_logs(),
			CLOSE if self.message.borrow().is_some() => PostQuitMessage(0),
			CLOSE => {
				self.job.borrow().cancel();
				self.handle(Step::Running);
			}
			_ => {}
		}
	}

	unsafe fn copy(&self) {
		let Some(text) = self.message.borrow().as_ref().map(Message::clipboard_text) else { return };
		let label = match set_clipboard(self.hwnd.get(), &text) {
			Ok(()) => "diagnostics_copied",
			Err(error) => {
				wprintln!("Could not copy the error: {error}");
				"error"
			}
		};
		set_text(self.controls.get()[4], self.job.borrow().messages.text(label));
	}

	unsafe fn draw(&self, item: &DRAWITEMSTRUCT) -> Result<()> {
		let Drawing { target, title, centered, plain, wrapped, .. } = &self.drawing;
		let palette = &self.palette;
		let dpi = self.dpi.get() as f32;
		target.BindDC(item.hDC, &item.rcItem)?;
		target.SetDpi(dpi, dpi);
		target.BeginDraw();
		target.Clear(Some(&color(palette.background)));
		let area = D2D_RECT_F {
			right: (item.rcItem.right - item.rcItem.left) as f32 * 96. / dpi,
			bottom: (item.rcItem.bottom - item.rcItem.top) as f32 * 96. / dpi,
			..Default::default()
		};
		let text = window_text(item.hwndItem);
		match item.CtlID as i32 {
			TITLE => self.text(&text, title, area, palette.text)?,
			TEXT => {
				let units: Vec<u16> = text.encode_utf16().collect();
				let layout = self.drawing.write.CreateTextLayout(&units, wrapped, area.right, area.bottom)?;
				let addon = text.split("\n\n").next().unwrap_or_default().encode_utf16().count() as u32;
				layout.SetDrawingEffect(&self.brush(palette.muted)?, DWRITE_TEXT_RANGE { startPosition: 0, length: addon })?;
				target.DrawTextLayout(Default::default(), &layout, &self.brush(palette.text)?, D2D1_DRAW_TEXT_OPTIONS_CLIP);
			}
			DETAILS => {
				let mut x = 0.;
				for (label, value) in &self.view.borrow().details {
					for (text, color, gap) in [(label, palette.muted, 6.), (value, palette.text, 18.)] {
						self.text(text, plain, D2D_RECT_F { left: x, ..area }, color)?;
						x += self.drawing.measure(text, plain, f32::MAX).0 + gap;
					}
				}
			}
			BAR => {
				let shape = |inset: f32| rounded(area, inset, CORNER - inset);
				target.FillRoundedRectangle(&shape(0.5), &self.brush(palette.track)?);
				self.text(&text, centered, area, palette.text)?;
				let done = D2D_RECT_F { right: area.right * self.view.borrow().fraction as f32, ..area };
				target.PushAxisAlignedClip(&done, D2D1_ANTIALIAS_MODE_ALIASED);
				target.FillRoundedRectangle(&shape(0.5), &self.brush(palette.fill)?);
				self.text(&text, centered, area, WHITE)?;
				target.PopAxisAlignedClip();
				target.DrawRoundedRectangle(&shape(0.5), &self.brush(palette.border)?, 1., None);
			}
			_ => {
				let disabled = item.itemState.0 & ODS_DISABLED.0 != 0;
				let hovered = !disabled && self.hovered.get() == item.hwndItem;
				let face = rounded(area, RING + 0.5, CORNER);
				let faded = |color: Rgb| if disabled { mix(color, palette.background, 0.45) } else { color };
				target.FillRoundedRectangle(&face, &self.brush(faded(if hovered { palette.control_hover } else { palette.control }))?);
				target.DrawRoundedRectangle(&face, &self.brush(faded(palette.control_border))?, 1., None);
				self.text(&text, centered, area, faded(palette.text))?;
				if item.itemState.0 & ODS_FOCUS.0 != 0 && item.itemState.0 & ODS_NOFOCUSRECT.0 == 0 {
					target.DrawRoundedRectangle(&rounded(area, 1., CORNER + 2.), &self.brush(FOCUS_RING)?, 2., None);
				}
			}
		}
		target.EndDraw(None, None)
	}

	unsafe fn brush(&self, rgb: Rgb) -> Result<ID2D1SolidColorBrush> {
		self.drawing.target.CreateSolidColorBrush(&color(rgb), None)
	}

	unsafe fn text(&self, text: &str, format: &IDWriteTextFormat, area: D2D_RECT_F, rgb: Rgb) -> Result<()> {
		let text: Vec<u16> = text.encode_utf16().collect();
		self.drawing.target.DrawText(&text, format, &area, &self.brush(rgb)?, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
		Ok(())
	}
}

const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_CLIPCHILDREN.0);

extern "system" fn window_procedure(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
	unsafe {
		if message == WM_NCCREATE {
			let create = &*(lparam.0 as *const CREATESTRUCTW);
			SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
		}
		let Some(window) = (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Window).as_ref() else {
			return DefWindowProcW(hwnd, message, wparam, lparam);
		};
		match message {
			WM_TIMER => window.tick(),
			WM_COMMAND => window.command((wparam.0 & 0xffff) as i32),
			WM_CLOSE => window.command(CLOSE),
			WM_SETFOCUS => {
				SetFocus(window.controls.get().last().copied()).ok();
			}
			WM_DRAWITEM => {
				let item = &*(lparam.0 as *const DRAWITEMSTRUCT);
				if let Err(error) = window.draw(item) {
					wprintln!("Could not draw the extraction window: {error}");
				}
				return LRESULT(1);
			}
			// Keeps the controls from flashing in the system colours before they are painted.
			WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => return LRESULT(GetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND) as isize),
			WM_DPICHANGED => {
				window.dpi.set((wparam.0 & 0xffff) as u32);
				let area = &*(lparam.0 as *const RECT);
				SetWindowPos(hwnd, None, area.left, area.top, area.right - area.left, area.bottom - area.top, SWP_NOZORDER | SWP_NOACTIVATE).ok();
				window.layout();
			}
			_ => return DefWindowProcW(hwnd, message, wparam, lparam),
		}
		LRESULT(0)
	}
}

struct Drawing {
	target: ID2D1DCRenderTarget,
	write: IDWriteFactory5,
	title: IDWriteTextFormat,
	centered: IDWriteTextFormat,
	plain: IDWriteTextFormat,
	wrapped: IDWriteTextFormat,
	// DirectWrite reads the font from here.
	_font: Option<Vec<u8>>,
}

impl Drawing {
	fn new() -> Result<Self> {
		unsafe {
			let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
			// Starting a graphics device takes longer than drawing this little in software.
			let target = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
				r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
				pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
				..Default::default()
			})?;
			let write: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
			let font = super::bundled_font();
			let fonts = match font.as_deref().map(|font| load_font(&write, font)).transpose() {
				Ok(fonts) => fonts,
				Err(error) => {
					wprintln!("Could not load the app font: {error}");
					None
				}
			};
			let format = |size, weight, alignment, wrapping| -> Result<IDWriteTextFormat> {
				let family = if fonts.is_some() { w!("Inter") } else { w!("Segoe UI") };
				let format = write.CreateTextFormat(family, fonts.as_ref(), weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!(""))?;
				format.SetTextAlignment(alignment)?;
				format.SetWordWrapping(wrapping)?;
				let paragraph = if wrapping == DWRITE_WORD_WRAPPING_NO_WRAP { DWRITE_PARAGRAPH_ALIGNMENT_CENTER } else { DWRITE_PARAGRAPH_ALIGNMENT_NEAR };
				format.SetParagraphAlignment(paragraph)?;
				let ellipsis = write.CreateEllipsisTrimmingSign(&format)?;
				format.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &ellipsis)?;
				Ok(format)
			};
			let (start, center) = (DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_CENTER);
			Ok(Self {
				title: format(15., DWRITE_FONT_WEIGHT_BOLD, start, DWRITE_WORD_WRAPPING_NO_WRAP)?,
				centered: format(13., DWRITE_FONT_WEIGHT_NORMAL, center, DWRITE_WORD_WRAPPING_NO_WRAP)?,
				plain: format(13., DWRITE_FONT_WEIGHT_NORMAL, start, DWRITE_WORD_WRAPPING_NO_WRAP)?,
				wrapped: format(13., DWRITE_FONT_WEIGHT_NORMAL, start, DWRITE_WORD_WRAPPING_EMERGENCY_BREAK)?,
				target,
				write,
				_font: font,
			})
		}
	}

	fn measure(&self, text: &str, format: &IDWriteTextFormat, width: f32) -> (f32, f32) {
		let text: Vec<u16> = text.encode_utf16().collect();
		let mut metrics = DWRITE_TEXT_METRICS::default();
		unsafe {
			let measured = self.write.CreateTextLayout(&text, format, width.min(10_000.), 10_000.).and_then(|layout| layout.GetMetrics(&mut metrics));
			if let Err(error) = measured {
				wprintln!("Could not measure text: {error}");
			}
		}
		(metrics.width, metrics.height)
	}
}

unsafe fn load_font(write: &IDWriteFactory5, font: &[u8]) -> Result<IDWriteFontCollection> {
	let loader = write.CreateInMemoryFontFileLoader()?;
	write.RegisterFontFileLoader(&loader)?;
	let file = loader.CreateInMemoryFontFileReference(write, font.as_ptr().cast(), font.len() as u32, None)?;
	let builder = write.CreateFontSetBuilder()?;
	builder.AddFontFile(&file)?;
	let fonts = write.CreateFontCollectionFromFontSet(&builder.CreateFontSet()?)?;
	let (mut index, mut exists) = (0, Default::default());
	fonts.FindFamilyName(w!("Inter"), &mut index, &mut exists)?;
	if !exists.as_bool() {
		return Err(windows::core::Error::new(E_FAIL, "Inter is not in the bundled font"));
	}
	fonts.cast()
}

fn color(rgb: Rgb) -> D2D1_COLOR_F {
	let [r, g, b] = rgb.channels().map(|channel| channel as f32);
	D2D1_COLOR_F { r, g, b, a: 1. }
}

fn mix(color: Rgb, background: Rgb, opacity: f64) -> Rgb {
	let channel = |color: u8, background: u8| (f64::from(color) * opacity + f64::from(background) * (1. - opacity)).round() as u8;
	Rgb(channel(color.0, background.0), channel(color.1, background.1), channel(color.2, background.2))
}

fn rounded(area: D2D_RECT_F, inset: f32, radius: f32) -> D2D1_ROUNDED_RECT {
	let rect = D2D_RECT_F { left: area.left + inset, top: area.top + inset, right: area.right - inset, bottom: area.bottom - inset };
	D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius }
}

unsafe fn set_clipboard(owner: HWND, text: &str) -> Result<()> {
	let text: Vec<u16> = text.replace('\n', "\r\n").encode_utf16().chain([0]).collect();
	let memory = GlobalAlloc(GMEM_MOVEABLE, size_of_val(text.as_slice()))?;
	let target = GlobalLock(memory).cast::<u16>();
	if target.is_null() {
		return Err(windows::core::Error::from_thread());
	}
	target.copy_from_nonoverlapping(text.as_ptr(), text.len());
	GlobalUnlock(memory).ok();
	OpenClipboard(Some(owner))?;
	let copied = EmptyClipboard().and_then(|()| SetClipboardData(CF_UNICODETEXT.0.into(), Some(HANDLE(memory.0))));
	CloseClipboard().ok();
	if copied.is_err() {
		// The clipboard only owns the memory once it has accepted it.
		GlobalFree(Some(memory)).ok();
	}
	copied.map(|_| ())
}

unsafe fn window_text(control: HWND) -> String {
	let mut text = vec![0; GetWindowTextLengthW(control) as usize + 1];
	let length = GetWindowTextW(control, &mut text);
	String::from_utf16_lossy(&text[..length as usize])
}

/// Returns whether the text was different.
unsafe fn set_text(control: HWND, text: &str) -> bool {
	if window_text(control) == text {
		return false;
	}
	SetWindowTextW(control, &HSTRING::from(text)).ok();
	InvalidateRect(Some(control), None, false).ok().ok();
	true
}
