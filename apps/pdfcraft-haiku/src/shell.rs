//! The window's event loop on the interface thread: Haiku's input becomes egui's, PdfCraftApp runs
//! its frame, and egui's output goes back to the window and the system (title, cursor,
//! clipboard, links) and, through Vulkan (`gpu`) or the software rasteriser, to the screen.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Theme, ViewportCommand, ViewportEvent, ViewportId, ViewportInfo, pos2, vec2};
use pdfcraft_ui_egui::PdfCraftApp;

use crate::host::{self, RawEvent, WindowCommand, kind, wheel_phase};
use crate::menu::Picks;
use crate::raster::Rasterizer;
use crate::services;
use crate::{keys, save_prefs};

pub struct Shell {
    pub app: PdfCraftApp,
    ctx: egui::Context,
    raster: Rasterizer,
    /// The GPU renderer; `None` draws with `raster` (no hardware Vulkan adapter,
    /// `PDFCRAFT_RENDERER=cpu`, or the device was lost). The rasteriser keeps egui's textures
    /// either way, so it can take over between two frames.
    gpu: Option<crate::gpu::Gpu>,
    start: Instant,
    /// egui's points to device pixels, as of the last frame, and the system's own: the interface
    /// scale (the system font against 12 pt) times the desktop's density.
    ppp: f32,
    native_ppp: f32,
    ui_scale: f32,
    /// Device pixels per logical pixel ([`host::device_scale`]), and when it was last asked.
    dev: f32,
    dev_checked: Instant,
    /// When the main window's last frame started, and the shortest time between two
    /// ([`host::frame_interval`]).
    last_frame: Instant,
    min_interval: Duration,
    buttons: i32,
    modifiers: Modifiers,
    focused: bool,
    events: Vec<Event>,
    /// An input method is composing text (a pre-edit is shown).
    composing: bool,
    /// The caret last reported to the host for input methods (logical pixels).
    ime_caret: Option<[f32; 4]>,
    /// A touchpad gesture's end held back for the next frame (its modifiers), see [`Self::wheel`].
    wheel_end: Option<Modifiers>,
    close_requested: bool,
    quit: bool,
    /// When egui wants the next frame (from this thread's frames).
    repaint_at: Option<Instant>,
    /// When other threads asked for one (`request_repaint` from a worker).
    woken_for: Arc<Mutex<Option<Instant>>>,
    screenshots: Vec<egui::ScreenshotCallback>,
    title: String,
    /// The menu bar items chosen, for the native menu (`menu.rs`) to take each frame.
    picks: Picks,
    /// air/OS Mobile shows the touch layout (the shell's [`kind::MOBILE_VIEW`]); the kit's touch
    /// target in logical pixels.
    mobile: Option<f32>,
}

/// egui's cursor as one of Haiku's `BCursorID`s.
fn cursor_id(icon: egui::CursorIcon) -> i32 {
    use egui::CursorIcon as C;
    match icon {
        C::None => 12,
        C::ContextMenu => 3,
        C::Help => 9,
        C::PointingHand => 6,
        C::Progress | C::Wait => 14,
        C::Cell | C::Crosshair => 5,
        C::Text => 2,
        C::VerticalText => 10,
        C::Alias => 29,
        C::Copy => 4,
        C::Move | C::AllScroll => 11,
        C::NoDrop | C::NotAllowed => 13,
        C::Grab => 7,
        C::Grabbing => 8,
        C::ResizeHorizontal | C::ResizeColumn => 24,
        C::ResizeVertical | C::ResizeRow => 23,
        C::ResizeNeSw => 25,
        C::ResizeNwSe => 26,
        C::ResizeEast => 16,
        C::ResizeSouthEast => 21,
        C::ResizeSouth => 17,
        C::ResizeSouthWest => 22,
        C::ResizeWest => 18,
        C::ResizeNorthWest => 20,
        C::ResizeNorth => 15,
        C::ResizeNorthEast => 19,
        C::ZoomIn => 27,
        C::ZoomOut => 28,
        _ => 1,
    }
}

fn button(bit: i32) -> Option<PointerButton> {
    Some(match bit {
        1 => PointerButton::Primary,
        2 => PointerButton::Secondary,
        4 => PointerButton::Middle,
        8 => PointerButton::Extra1,
        16 => PointerButton::Extra2,
        _ => return None,
    })
}

/// Runs `f`; a panic inside it (a wgpu validation failure, a driver gone wrong) becomes an
/// error, so the window falls back to the rasteriser instead of losing the open documents.
fn guard<T>(what: &str, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err(format!("{what} failed with an internal error (logged)")))
}

/// The GPU renderer `PDFCRAFT_RENDERER` asks for: `auto` (the default: Vulkan on a hardware
/// adapter, else the rasteriser), `vulkan` (Vulkan or an error) or `cpu`.
fn start_gpu() -> Result<Option<crate::gpu::Gpu>, String> {
    let mode = std::env::var("PDFCRAFT_RENDERER").unwrap_or_else(|_| "auto".into());
    let gpu = match mode.as_str() {
        "cpu" => None,
        "auto" | "vulkan" => match guard("GPU startup", crate::gpu::Gpu::new) {
            Ok(gpu) => Some(gpu),
            Err(e) if mode == "vulkan" => return Err(e),
            Err(e) => {
                log::warn!("GPU startup: {e}; using the software rasteriser");
                None
            }
        },
        _ => return Err("PDFCRAFT_RENDERER must be auto, cpu or vulkan".into()),
    };
    log::info!("air/OS renderer: {}", if gpu.is_some() { "Vulkan" } else { "CPU" });
    Ok(gpu)
}

impl Shell {
    pub fn new(app: PdfCraftApp, ctx: egui::Context, ui_scale: f32, picks: Picks) -> Result<Self, String> {
        let gpu = start_gpu()?;
        let dev = host::device_scale();
        let native_ppp = ui_scale * dev;
        let woken_for: Arc<Mutex<Option<Instant>>> = Arc::default();
        let wake = woken_for.clone();
        ctx.set_request_repaint_callback(move |info| {
            let at = Instant::now() + info.delay;
            if let Ok(mut w) = wake.lock() {
                *w = Some(w.map_or(at, |old| old.min(at)));
            }
            host::wake();
        });
        Ok(Self {
            app,
            ctx,
            raster: Rasterizer::new(),
            gpu,
            start: Instant::now(),
            ppp: native_ppp,
            native_ppp,
            ui_scale,
            dev,
            dev_checked: Instant::now(),
            last_frame: Instant::now(),
            min_interval: host::frame_interval(),
            buttons: 0,
            modifiers: Modifiers::default(),
            focused: true,
            events: Vec::new(),
            wheel_end: None,
            composing: false,
            ime_caret: None,
            close_requested: false,
            quit: false,
            repaint_at: Some(Instant::now()),
            woken_for,
            screenshots: Vec::new(),
            title: String::new(),
            picks,
            mobile: None,
        })
    }

    /// Runs until the app quits.
    pub fn run(&mut self) {
        while !self.quit {
            host::wait(self.timeout());
            let happened = self.drain();
            let due = self.take_due();
            if happened || due {
                // At most one frame a refresh: the input waits in `events` until then.
                let since = self.last_frame.elapsed();
                if since < self.min_interval {
                    self.repaint_at = Some(Instant::now() + (self.min_interval - since));
                } else {
                    self.last_frame = Instant::now();
                    self.frame();
                }
            }
            self.present_chores();
        }
    }

    /// What the presenter does between frames: the last frame again where the window moved on
    /// the screen, and app_server's copy catching up with frames that went straight to the screen.
    fn present_chores(&mut self) {
        let dev = self.dev;
        let Some(gpu) = &mut self.gpu else { return };
        let result = if gpu.wants_present() {
            guard("GPU present", || gpu.present_again(dev))
        } else if gpu.sync_due().is_some_and(|at| at <= Instant::now()) {
            guard("GPU sync", || gpu.sync(dev))
        } else {
            return;
        };
        if let Err(e) = result {
            self.drop_gpu(&e);
        }
    }

    /// Back to the software rasteriser for good: the device failed (`why`). The next frame
    /// draws everything with it.
    fn drop_gpu(&mut self, why: &str) {
        if self.gpu.take().is_some() {
            log::error!("GPU: {why}; switching to the software rasteriser");
            self.raster.invalidate();
            self.repaint_at = Some(Instant::now());
        }
    }

    /// When the next frame is due, if one is.
    fn next_due(&self) -> Option<Instant> {
        let woken = self.woken_for.lock().ok().and_then(|w| *w);
        let sync = self.gpu.as_ref().and_then(|g| g.sync_due());
        [self.repaint_at, woken, sync].into_iter().flatten().min()
    }

    fn timeout(&self) -> Option<Duration> {
        self.next_due().map(|at| at.saturating_duration_since(Instant::now()))
    }

    /// Whether a frame is due now; clears what made it due.
    fn take_due(&mut self) -> bool {
        let now = Instant::now();
        let due = self.next_due().is_some_and(|at| at <= now);
        if due {
            self.repaint_at = None;
            if let Ok(mut w) = self.woken_for.lock()
                && w.is_some_and(|at| at <= now)
            {
                *w = None;
            }
        }
        due
    }

    /// The touch layout with the kit's target size (logical pixels) and skin, or the desktop's.
    fn set_mobile(&mut self, target: Option<f32>) {
        if target.is_some() != self.mobile.is_some() {
            log::info!("air/OS Mobile: {} layout", if target.is_some() { "touch" } else { "desktop" });
        }
        self.mobile = target;
        let env = target.map(|t| {
            let (colors, dark) = host::mobile_skin();
            pdfcraft_ui_egui::touch::TouchEnv {
                target: t / self.ui_scale.max(0.5),
                skin: pdfcraft_ui_egui::touch::chrome::Skin::from_rgba(&colors, dark),
            }
        });
        self.app.set_touch(env);
    }

    /// The native sheets and toasts the touch layout asked for.
    fn touch_requests(&mut self) {
        let (sheets, toasts) = self.app.touch_requests();
        for s in sheets {
            host::action_sheet(s.id as i32, &s.title, &s.items);
        }
        for t in toasts {
            host::toast(&t);
        }
    }

    /// A point in the window (logical pixels) in egui's points.
    fn pos(&self, x: f32, y: f32) -> Pos2 {
        pos2(x * self.dev / self.ppp, y * self.dev / self.ppp)
    }

    /// Asks for the desktop's density again (the monitors may have changed).
    fn check_density(&mut self) {
        self.dev_checked = Instant::now();
        let dev = host::device_scale();
        if (dev - self.dev).abs() > f32::EPSILON {
            log::info!("display density {} -> {dev}", self.dev);
            self.dev = dev;
            self.native_ppp = self.ui_scale * dev;
        }
    }

    fn set_modifiers(&mut self, bits: u32) {
        let m = keys::modifiers(bits);
        if m != self.modifiers {
            self.modifiers = m;
            self.events.push(Event::ModifiersChanged(m));
        }
    }

    /// Turns the queued native events into egui's, starting with those that came while a file
    /// panel was open. Whether there were any.
    fn drain(&mut self) -> bool {
        let mut any = false;
        if let Some(modifiers) = self.wheel_end.take() {
            any = true;
            self.events.push(Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::Vec2::ZERO,
                phase: egui::TouchPhase::End,
                source: egui::MouseWheelSource::Trackpad,
                modifiers,
            });
        }
        while let Some((ev, text)) = host::next_event() {
            any = true;
            self.event(ev, text);
        }
        any
    }

    fn event(&mut self, ev: RawEvent, text: String) {
        match ev.kind {
            kind::MOUSE_MOVED | kind::MOUSE_DOWN | kind::MOUSE_UP => {
                self.set_modifiers(ev.modifiers);
                let pos = self.pos(ev.x, ev.y);
                self.events.push(Event::PointerMoved(pos));
                let changed = ev.buttons ^ self.buttons;
                for bit in [1, 2, 4, 8, 16] {
                    if changed & bit != 0
                        && let Some(b) = button(bit)
                    {
                        self.events.push(Event::PointerButton { pos, button: b, pressed: ev.buttons & bit != 0, modifiers: self.modifiers });
                    }
                }
                self.buttons = ev.buttons;
            }
            kind::POINTER_GONE => self.events.push(Event::PointerGone),
            kind::WHEEL => {
                self.set_modifiers(ev.modifiers);
                self.wheel(&ev);
            }
            kind::KEY_DOWN | kind::KEY_UP => self.key(ev.kind == kind::KEY_DOWN, ev.key, ev.raw_char, ev.modifiers, &text),
            kind::MODIFIERS => self.set_modifiers(host::modifiers()),
            kind::FOCUS => {
                self.focused = ev.x != 0.0;
                self.events.push(Event::WindowFocused(self.focused));
                if !self.focused {
                    // Keys released elsewhere never come back up.
                    self.set_modifiers(0);
                }
            }
            // The window's close button and Quit (Command+Q, the Deskbar's) alike: the one
            // window holds every document as a tab, and upstream's close guard (`guard_quit`)
            // asks about each one with unsaved changes in turn before the app quits.
            kind::CLOSE | kind::QUIT_REQUESTED => self.close_requested = true,
            // Tracker's Open, Open With and drops on the icon, the documents of a later
            // launch (one copy runs: B_SINGLE_LAUNCH), and files dropped on the window: they
            // open as tabs, as the desktop app opens what another launch or Finder hands it
            // (`OsEvent::Open`), and the window comes forward.
            kind::OPEN_FILES | kind::DROPPED_FILES => {
                for path in text.lines().filter(|l| !l.is_empty()) {
                    self.app.open_path(path);
                }
                host::window_command(WindowCommand::Activate);
            }
            kind::DIALOG_ANSWER => services::answer(ev.id, ev.x != 0.0, &text),
            kind::IME => self.input_method(&ev, text),
            // Run by the app at the next frame, as an in-window menu click is.
            kind::MENU => self.picks.push(text),
            kind::COLORS => {
                self.check_density();
                // The kit's skin follows the panel colour.
                if let Some(target) = self.mobile {
                    self.set_mobile(Some(target));
                }
            }
            // air/OS Mobile: the touch layout, or the desktop's again.
            kind::MOBILE_VIEW => self.set_mobile((ev.x != 0.0).then_some(ev.y)),
            kind::SHEET_ANSWER => self.app.touch_sheet_answer(&self.ctx, ev.id as u32, (ev.x >= 0.0).then_some(ev.x as usize)),
            // The next frame picks up the new size, position or state.
            kind::RESIZED | kind::MOVED | kind::MINIMIZED => {}
            // A panel's answer after its caller stopped waiting has nobody to go to.
            _ => {}
        }
    }

    /// A wheel turn, or a step of an air/OS touchpad's scroll gesture: its precise deltas (wheel
    /// steps, unrounded) become points at egui's line scroll speed, with the gesture's phases,
    /// so the page follows the fingers, single-page view turns one page per swipe and egui's
    /// scroll areas treat it as a trackpad. A wheel's whole steps stay lines.
    fn wheel(&mut self, ev: &RawEvent) {
        use egui::{MouseWheelSource, MouseWheelUnit, TouchPhase};
        let modifiers = self.modifiers;
        // `repeat`: precise deltas (`be:wheel_precise_delta_*`), `clicks`: `be:wheel_phase`.
        if ev.repeat == 0 {
            // A mouse wheel (B_MOUSE_POINTING_DEVICE), or a system without touchpad gestures.
            self.events.push(Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta: vec2(-ev.dx, -ev.dy),
                phase: TouchPhase::Move,
                source: MouseWheelSource::Wheel,
                modifiers,
            });
            return;
        }
        let event = |unit, delta, phase| Event::MouseWheel { unit, delta, phase, source: MouseWheelSource::Trackpad, modifiers };
        let line = self.ctx.options(|o| o.input_options.line_scroll_speed);
        let delta = vec2(-ev.dx, -ev.dy) * line;
        let delta = if delta.is_finite() { delta } else { egui::Vec2::ZERO };
        match ev.clicks {
            wheel_phase::BEGAN => {
                self.events.push(event(MouseWheelUnit::Point, egui::Vec2::ZERO, TouchPhase::Start));
            }
            wheel_phase::ENDED => {
                // egui drops a gesture's unapplied deltas at its end: one that ends in the same
                // frame as its last movement ends in the next.
                let moved =
                    self.events.iter().any(|e| matches!(e, Event::MouseWheel { source: MouseWheelSource::Trackpad, phase: TouchPhase::Move, .. }));
                if moved {
                    self.wheel_end = Some(modifiers);
                } else {
                    self.events.push(event(MouseWheelUnit::Point, egui::Vec2::ZERO, TouchPhase::End));
                }
                return;
            }
            _ => {}
        }
        if delta != egui::Vec2::ZERO {
            self.events.push(event(MouseWheelUnit::Point, delta, TouchPhase::Move));
        }
    }

    /// An input method's composition (Japanese, Chinese, Korean…) as egui's IME events: the text
    /// being composed is shown as a pre-edit at the caret of the focused field (a form field, an
    /// annotation's text, Find…), the confirmed text is typed.
    fn input_method(&mut self, ev: &RawEvent, text: String) {
        use egui::ImeEvent;
        match ev.id {
            host::ime::PREEDIT => {
                // The clause being converted, from bytes to characters.
                let chars = |b: i32| usize::try_from(b).ok().and_then(|b| text.get(..b)).map(|s| s.chars().count());
                let active_range_chars = match (chars(ev.key), chars(ev.raw_char)) {
                    (Some(start), Some(end)) if start <= end => Some(start..end),
                    _ => None,
                };
                self.composing = !text.is_empty();
                self.events.push(Event::Ime(ImeEvent::Preedit { text, active_range_chars }));
            }
            host::ime::COMMIT => {
                self.composing = false;
                self.events.push(Event::Ime(ImeEvent::Commit(text)));
            }
            host::ime::STOPPED => {
                // Stopped without confirming: the pre-edit goes.
                let composing = std::mem::take(&mut self.composing);
                if composing {
                    self.events.push(Event::Ime(ImeEvent::Preedit { text: String::new(), active_range_chars: None }));
                }
            }
            _ => {}
        }
    }

    fn key(&mut self, pressed: bool, code: i32, raw_char: i32, bits: u32, text: &str) {
        self.set_modifiers(bits);
        let (logical, physical) = keys::key(code, raw_char, text.as_bytes());
        log::debug!(
            "key {} code {code:#x} raw {raw_char:#x} modifiers {bits:#x} {text:?}: {logical:?} / {physical:?}",
            if pressed { "down" } else { "up" }
        );
        let m = self.modifiers;
        if let Some(active) = logical.or(physical) {
            if pressed {
                // As egui's own integrations do: the clipboard shortcuts become clipboard events.
                if m.command && active == Key::X || m.shift && active == Key::Delete {
                    self.events.push(Event::Cut);
                    return;
                }
                if m.command && (active == Key::C || active == Key::Insert) {
                    self.events.push(Event::Copy);
                    return;
                }
                if m.command && active == Key::V || m.shift && active == Key::Insert {
                    if let Some(t) = services::clipboard_text().map(|t| t.replace("\r\n", "\n")) {
                        self.events.push(Event::Paste(t));
                    }
                    return;
                }
            }
            self.events.push(Event::Key { key: active, physical_key: physical, pressed, repeat: false, modifiers: m });
        }
        if pressed && let Some(t) = keys::text(bits, text) {
            self.events.push(Event::Text(t.to_string()));
        }
    }

    /// Tells the input method where the caret is, and ends its composition when the field
    /// interrupts it or nothing takes typing any more.
    fn input_method_output(&mut self, ime: Option<&egui::output::IMEOutput>) {
        // egui's points are the canvas's, which starts under the menu bar: the host converts
        // from the canvas view.
        let k = self.ppp / self.dev;
        let caret = ime.map(|o| o.cursor_rect).filter(|r| r.is_finite()).map(|r| [r.min.x * k, r.min.y * k, r.max.x * k, r.max.y * k]);
        if caret != self.ime_caret {
            self.ime_caret = caret;
            host::ime_caret(caret);
        }
        if ime.is_none_or(|o| o.should_interrupt_composition) {
            host::ime_stop();
            if std::mem::take(&mut self.composing) {
                self.events.push(Event::Ime(egui::ImeEvent::Preedit { text: String::new(), active_range_chars: None }));
            }
        }
    }

    fn viewport_info(&self, close: bool) -> ViewportInfo {
        let w = host::window_info();
        let k = self.dev / self.ppp;
        let rect = |r: [f32; 4]| egui::Rect::from_min_max(pos2(r[0], r[1]) * k, pos2(r[2], r[3]) * k);
        ViewportInfo {
            title: Some(self.title.clone()),
            events: if close { vec![ViewportEvent::Close] } else { Vec::new() },
            native_pixels_per_point: Some(self.native_ppp),
            monitor_size: (w.screen[0] > 0.0).then(|| vec2(w.screen[0], w.screen[1]) * k),
            inner_rect: Some(rect(w.inner)),
            outer_rect: Some(rect(w.outer)),
            minimized: Some(w.minimized),
            maximized: Some(false),
            fullscreen: Some(w.fullscreen),
            focused: Some(w.active),
            ..Default::default()
        }
    }

    /// The desktop app's per-frame logic (`apps/pdfcraft`): the app's own, and the window's
    /// close button, which waits for a print job being handed over.
    fn logic(&mut self, ctx: &egui::Context) {
        self.app.logic(ctx);
    }

    fn frame(&mut self) {
        if self.gpu.as_ref().is_some_and(|g| g.faulted()) {
            self.drop_gpu("the device was lost or failed");
        }
        if self.dev_checked.elapsed() > Duration::from_secs(2) {
            self.check_density();
        }
        let (lw, lh) = host::view_size();
        let (w, h) = ((lw * self.dev).round(), (lh * self.dev).round());
        if w < 1.0 || h < 1.0 {
            self.repaint_at = Some(Instant::now() + Duration::from_millis(50));
            return;
        }
        let close = std::mem::take(&mut self.close_requested);
        let raw = egui::RawInput {
            viewport_id: ViewportId::ROOT,
            viewports: std::iter::once((ViewportId::ROOT, self.viewport_info(close))).collect(),
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(w, h) / self.ppp)),
            max_texture_side: Some(self.gpu.as_ref().map_or(8192, |g| g.max_texture_side().min(16384))),
            time: Some(self.start.elapsed().as_secs_f64()),
            predicted_dt: 1.0 / 60.0,
            events: std::mem::take(&mut self.events),
            focused: self.focused,
            system_theme: Some(if host::dark() { Theme::Dark } else { Theme::Light }),
            ..Default::default()
        };
        let mut raw = raw;
        self.app.raw_input_hook(&self.ctx, &mut raw);
        self.app.touch_input(&self.ctx, &mut raw);
        let ctx = self.ctx.clone();
        let t0 = Instant::now();
        let mut out = ctx.run_ui(raw, |ui| {
            let ctx = ui.ctx().clone();
            self.logic(&ctx);
            self.app.ui(ui);
        });
        self.touch_requests();

        // The system side of egui's output.
        host::set_cursor(cursor_id(out.platform_output.cursor_icon));
        self.input_method_output(out.platform_output.ime.as_ref());
        for cmd in &out.platform_output.commands {
            log::debug!("output {cmd:?}");
            match cmd {
                egui::OutputCommand::CopyText(t) => {
                    if !host::clipboard_set(t, None) {
                        log::warn!("clipboard: couldn't copy");
                    }
                }
                egui::OutputCommand::CopyImage(img) => copy_image(img),
                // X11's PRIMARY selection; Haiku has only the clipboard.
                egui::OutputCommand::TextSelectionSettled(_) => {}
                egui::OutputCommand::OpenUrl(u) => {
                    if !host::open_url(&u.url) {
                        log::warn!("couldn't open {}", u.url);
                    }
                }
            }
        }
        let mut delay = Duration::MAX;
        if let Some(vp) = out.viewport_output.get(&ViewportId::ROOT) {
            delay = vp.repaint_delay;
            if let Some(t) = &vp.builder.title
                && *t != self.title
            {
                self.title.clone_from(t);
                host::set_title(t);
            }
            // Honor the editor's unsaved-changes prompt before accepting a native close.
            if close && !vp.commands.iter().any(|c| matches!(c, ViewportCommand::CancelClose)) {
                self.quit = true;
            }
            // The app asking to close (File ▸ Quit, craft-quit's) is a close request for the next
            // frame, as in egui-winit: the prompt can still hold the window open.
            if vp.commands.iter().any(|c| matches!(c, ViewportCommand::Close)) {
                self.close_requested = true;
                delay = Duration::ZERO;
            }
            for cmd in &vp.commands {
                self.command(cmd);
            }
        }

        // Draw.
        let ppp = out.pixels_per_point;
        self.raster.set_textures(&out.textures_delta);
        let minimized = host::window_info().minimized;
        if !minimized {
            let t1 = Instant::now();
            let prims = ctx.tessellate(out.shapes, ppp);
            let t2 = Instant::now();
            let clear = ctx.global_style().visuals.panel_fill;
            let (pw, ph) = (w as usize, h as usize);
            let dev = self.dev;
            // The presenter shows GPU frames itself; the rasteriser's are shown below.
            let mut failed = None;
            let dirty = match &mut self.gpu {
                Some(gpu) => {
                    let size = [u32::try_from(pw).unwrap_or(u32::MAX), u32::try_from(ph).unwrap_or(u32::MAX)];
                    if let Err(e) = guard("GPU frame", || gpu.render(size, &prims, &out.textures_delta, ppp, clear, dev)) {
                        failed = Some(e);
                    }
                    None
                }
                None => self.raster.render([pw, ph], &prims, ppp, clear),
            };
            if let Some(e) = failed {
                self.drop_gpu(&e);
            }
            let t3 = Instant::now();
            if let Some(dirty) = dirty {
                host::present(self.raster.pixels(), pw, ph, dirty, self.dev);
            }
            log::debug!(
                "frame {pw}x{ph}: ui {:.1} ms, tessellate {:.1} ms, raster {:.1} ms, present {:.1} ms, dirty {dirty:?}",
                (t1 - t0).as_secs_f64() * 1e3,
                (t2 - t1).as_secs_f64() * 1e3,
                (t3 - t2).as_secs_f64() * 1e3,
                t3.elapsed().as_secs_f64() * 1e3
            );
        }
        self.raster.free_textures(&out.textures_delta);
        // Applied: epaint checks (in debug builds) that no texture update is dropped unhandled.
        out.textures_delta.clear();
        for screenshot in std::mem::take(&mut self.screenshots) {
            let image = match self.gpu.as_mut() {
                Some(gpu) => gpu.image().unwrap_or_else(|e| {
                    log::warn!("screenshot: {e}");
                    egui::ColorImage::default()
                }),
                None => self.raster.image(),
            };
            screenshot.complete(Arc::new(image));
            delay = Duration::ZERO;
        }
        if (ppp - self.ppp).abs() > f32::EPSILON {
            self.ppp = ppp;
            delay = Duration::ZERO;
        }
        if !self.events.is_empty() || self.wheel_end.is_some() {
            delay = Duration::ZERO;
        }
        if services::type_saved() {
            delay = delay.min(Duration::from_millis(250));
        }
        self.repaint_at = (delay < Duration::from_secs(3600)).then(|| Instant::now() + delay);
    }

    fn command(&mut self, cmd: &ViewportCommand) {
        // Points to logical pixels.
        let ppp = self.ppp / self.dev;
        match cmd {
            ViewportCommand::Title(t) => {
                if *t != self.title {
                    self.title.clone_from(t);
                    host::set_title(t);
                }
            }
            ViewportCommand::InnerSize(s) => host::window_command(WindowCommand::ResizeTo(s.x * ppp, s.y * ppp)),
            ViewportCommand::MinInnerSize(s) => host::window_command(WindowCommand::MinSize(s.x * ppp, s.y * ppp)),
            ViewportCommand::OuterPosition(p) => host::window_command(WindowCommand::MoveTo(p.x * ppp, p.y * ppp)),
            ViewportCommand::Minimized(m) => host::window_command(WindowCommand::Minimize(*m)),
            ViewportCommand::Maximized(true) => host::window_command(WindowCommand::Zoom),
            ViewportCommand::Fullscreen(on) => host::window_command(WindowCommand::Fullscreen(*on)),
            ViewportCommand::Focus => host::window_command(WindowCommand::Activate),
            ViewportCommand::Screenshot(data) => self.screenshots.push(data.clone()),
            ViewportCommand::RequestCut => self.events.push(Event::Cut),
            ViewportCommand::RequestCopy => self.events.push(Event::Copy),
            ViewportCommand::RequestPaste => {
                if let Some(t) = services::clipboard_text() {
                    self.events.push(Event::Paste(t.replace("\r\n", "\n")));
                }
            }
            _ => {}
        }
    }

    /// What quitting does besides closing the window (`on_exit` in the desktop app).
    pub fn finish(&mut self) {
        // The desktop layout's settings, not the touch layout's.
        self.app.set_touch(None);
        save_prefs(&mut self.app);
        self.app.shutdown_recovery();
    }
}

/// egui's image copy, as PNG.
fn copy_image(img: &egui::ColorImage) {
    let [w, h] = img.size;
    let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
    let mut png = Vec::new();
    let encoded = image::RgbaImage::from_raw(w as u32, h as u32, rgba)
        .ok_or_else(|| "bad size".to_string())
        .and_then(|i| i.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).map_err(|e| e.to_string()));
    match encoded {
        Ok(()) => {
            if !host::clipboard_set_picture("image/png", &png) {
                log::warn!("clipboard: couldn't copy the picture");
            }
        }
        Err(e) => log::warn!("clipboard picture: {e}"),
    }
}
