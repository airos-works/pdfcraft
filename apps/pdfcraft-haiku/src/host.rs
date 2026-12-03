//! The native host (`native/host.cpp`): safe wrappers over its C functions. The only module with
//! `unsafe` code; every call here is a plain C call with owned or borrowed buffers.
#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_void};

/// An input or window event from the native host. Keep in step with `PcEvent` in `host.cpp`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RawEvent {
    pub kind: i32,
    pub buttons: i32,
    pub clicks: i32,
    pub modifiers: u32,
    pub key: i32,
    pub raw_char: i32,
    pub repeat: i32,
    pub id: i32,
    pub x: f32,
    pub y: f32,
    pub dx: f32,
    pub dy: f32,
    pub text_len: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct RawWindowInfo {
    inner: [f32; 4],
    outer: [f32; 4],
    screen: [f32; 2],
    minimized: i32,
    active: i32,
    zoomed: i32,
    fullscreen: i32,
}

/// `be:wheel_phase` of an air/OS touchpad's scroll gesture (`input_wheel_phase` in `<Input.h>`),
/// a [`kind::WHEEL`] event's `clicks`.
pub mod wheel_phase {
    pub const BEGAN: i32 = 1;
    pub const ENDED: i32 = 3;
}

/// The kinds of [`RawEvent`].
pub mod kind {
    pub const MOUSE_MOVED: i32 = 1;
    pub const MOUSE_DOWN: i32 = 2;
    pub const MOUSE_UP: i32 = 3;
    pub const WHEEL: i32 = 4;
    pub const KEY_DOWN: i32 = 5;
    pub const KEY_UP: i32 = 6;
    pub const RESIZED: i32 = 7;
    pub const FOCUS: i32 = 8;
    pub const CLOSE: i32 = 9;
    pub const OPEN_FILES: i32 = 10;
    pub const DROPPED_FILES: i32 = 11;
    pub const POINTER_GONE: i32 = 12;
    pub const QUIT_REQUESTED: i32 = 13;
    pub const DIALOG_ANSWER: i32 = 14;
    pub const MODIFIERS: i32 = 15;
    pub const MOVED: i32 = 16;
    pub const MINIMIZED: i32 = 17;
    pub const COLORS: i32 = 18;
    /// A menu bar item was chosen; the text is its command's key (`menu.rs`).
    pub const MENU: i32 = 19;
    pub const IME: i32 = 20;
    /// air/OS Mobile: `x` 1 when the window shows its touch layout, 0 for the desktop's; `y`
    /// the kit's touch target size (logical pixels).
    pub const MOBILE_VIEW: i32 = 21;
    /// A native action sheet's answer: `id` the sheet, `x` the item's index or -1.
    pub const SHEET_ANSWER: i32 = 22;
}

/// What an input method's [`kind::IME`] event (its `id`) says: the text being composed (the
/// selected clause from byte `key` to `raw_char`, or -1), the confirmed text, or that the input
/// method stopped.
pub mod ime {
    pub const PREEDIT: i32 = 1;
    pub const COMMIT: i32 = 2;
    pub const STOPPED: i32 = 3;
}

unsafe extern "C" {
    fn pc_host_init(signature: *const c_char) -> i32;
    fn pc_host_open_window(title: *const c_char, x: f32, y: f32, w: f32, h: f32, min_w: f32, min_h: f32, zoomed: i32, menu_bar: i32) -> i32;
    fn pc_host_run();
    fn pc_host_quit();
    fn pc_host_wait(timeout_us: i64) -> i32;
    fn pc_host_wake();
    fn pc_host_next_event(event: *mut RawEvent) -> i32;
    fn pc_host_event_text() -> *const c_char;
    fn pc_host_present(pixels: *const u32, w: i32, h: i32, x0: i32, y0: i32, x1: i32, y1: i32, scale: f32);
    fn pc_host_present_rects(pixels: *const u32, w: i32, h: i32, rects: *const i32, count: i32, scale: f32);
    fn pc_host_direct_sink(sink: Option<unsafe extern "C" fn(*const RawDirect)>);
    fn pc_host_view_size(w: *mut f32, h: *mut f32);
    fn pc_host_window_info(info: *mut RawWindowInfo);
    fn pc_host_set_title(title: *const c_char);
    fn pc_host_window_command(command: i32, a: f32, b: f32);
    fn pc_host_set_cursor(id: i32);
    fn pc_host_menu_set(spec: *const c_char, len: usize, rebuild: i32);
    fn pc_host_menu_tracking() -> i32;
    fn pc_host_modifiers() -> u32;
    fn pc_host_ui_scale() -> f32;
    fn pc_host_device_scale() -> f32;
    fn pc_host_refresh_rate() -> f32;
    fn pc_host_dark() -> i32;
    fn pc_host_mobile_skin(out: *mut u8) -> i32;
    fn pc_host_action_sheet(id: i32, title: *const c_char, items: *const c_char);
    fn pc_host_toast(text: *const c_char);
    fn pc_host_locale(languages: *mut *mut c_char) -> *mut c_char;
    fn pc_free(data: *mut c_void);
    fn pc_clipboard_get(mime: *const c_char, len: *mut usize) -> *mut c_void;
    fn pc_clipboard_set(text: *const c_char, text_len: usize, html: *const c_char, html_len: usize) -> i32;
    fn pc_clipboard_set_picture(mime: *const c_char, data: *const c_void, len: usize) -> i32;
    fn pc_host_file_panel(id: i32, save: i32, name: *const c_char, directory: *const c_char, filters: *const c_char, title: *const c_char) -> i32;
    fn pc_host_open_url(url: *const c_char) -> i32;
    fn pc_host_reveal(path: *const c_char) -> i32;
    fn pc_host_ime_caret(known: i32, left: f32, top: f32, right: f32, bottom: f32);
    fn pc_host_ime_stop();
    fn pc_host_alert(title: *const c_char, text: *const c_char);
    fn pc_host_type_file(path: *const c_char) -> i32;
    fn pc_host_claim_types(signature: *const c_char, types: *const c_char) -> i32;
}

/// Text for C: interior NULs (never in what we pass) are dropped rather than failing.
fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// Takes a `malloc`'d C string from the host.
fn take_string(p: *mut c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: the host returns NUL-terminated strings from strdup.
    let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
    // SAFETY: allocated by the host's malloc.
    unsafe { pc_free(p.cast()) };
    s
}

/// Takes `malloc`'d bytes from the host.
fn take_bytes(p: *mut c_void, len: usize) -> Option<Vec<u8>> {
    if p.is_null() {
        return None;
    }
    // SAFETY: the host allocated `len` bytes at `p`.
    let v = unsafe { std::slice::from_raw_parts(p.cast::<u8>(), len) }.to_vec();
    // SAFETY: allocated by the host's malloc.
    unsafe { pc_free(p) };
    Some(v)
}

/// How [`init`] went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Launch {
    /// This is the running copy.
    Started,
    /// A copy started from the same file is already running (`B_SINGLE_LAUNCH`); the system
    /// handed it this launch's arguments, and this process only has to end.
    HandedOver,
}

/// Creates the BApplication. Call once, on the main thread, before anything else here.
pub fn init(signature: &str) -> Result<Launch, String> {
    let sig = c(signature);
    // SAFETY: a valid C string.
    match unsafe { pc_host_init(sig.as_ptr()) } {
        0 => Ok(Launch::Started),
        1 => Ok(Launch::HandedOver),
        e => Err(format!("the application couldn't start ({e})")),
    }
}

/// Where and how big the window opens: content top-left (`None`: centred) and content size.
pub struct WindowSpec {
    pub title: String,
    pub position: Option<[f32; 2]>,
    pub size: [f32; 2],
    pub min_size: [f32; 2],
    pub zoomed: bool,
    /// A menu bar on top of the canvas (the sizes are the canvas's), filled by [`menu_set`].
    pub menu_bar: bool,
}

pub fn open_window(spec: &WindowSpec) {
    let title = c(&spec.title);
    let [x, y] = spec.position.unwrap_or([-1.0, -1.0]);
    // SAFETY: a valid C string; the host copies it.
    unsafe {
        pc_host_open_window(
            title.as_ptr(),
            x,
            y,
            spec.size[0],
            spec.size[1],
            spec.min_size[0],
            spec.min_size[1],
            i32::from(spec.zoomed),
            i32::from(spec.menu_bar),
        );
    }
}

/// Runs the application's message loop on this (the main) thread until [`quit`].
pub fn run() {
    // SAFETY: called once, after `init`.
    unsafe { pc_host_run() }
}

/// Ends the message loop (the window closes and [`run`] returns).
pub fn quit() {
    // SAFETY: no arguments.
    unsafe { pc_host_quit() }
}

/// Waits for an event, a [`wake`] or the timeout (`None`: no timeout).
pub fn wait(timeout: Option<std::time::Duration>) {
    let us = timeout.map_or(-1, |t| i64::try_from(t.as_micros()).unwrap_or(i64::MAX));
    // SAFETY: no pointers.
    unsafe { pc_host_wait(us) };
}

/// Ends a [`wait`] early; callable from any thread.
pub fn wake() {
    // SAFETY: no arguments.
    unsafe { pc_host_wake() }
}

/// The next queued event and its text.
pub fn next_event() -> Option<(RawEvent, String)> {
    let mut ev = RawEvent::default();
    // SAFETY: `ev` is a valid, writable `PcEvent`.
    if unsafe { pc_host_next_event(&mut ev) } == 0 {
        return None;
    }
    let text = if ev.text_len == 0 {
        String::new()
    } else {
        // SAFETY: the text stays valid until the next `pc_host_next_event`; it holds `text_len` bytes.
        let bytes = unsafe { std::slice::from_raw_parts(pc_host_event_text().cast::<u8>(), ev.text_len as usize) };
        String::from_utf8_lossy(bytes).into_owned()
    };
    Some((ev, text))
}

/// Shows `pixels` (`width` × `height` device pixels, 0xAARRGGBB, `scale` per logical pixel) in
/// the window; only the `dirty` rectangle ([x0, y0, x1, y1), pixels) is copied and redrawn.
pub fn present(pixels: &[u32], width: usize, height: usize, dirty: [usize; 4], scale: f32) {
    if pixels.len() < width.saturating_mul(height) {
        return;
    }
    let to_i32 = |v: usize| i32::try_from(v).unwrap_or(i32::MAX);
    // SAFETY: `pixels` holds width × height values; the host only reads them.
    unsafe {
        pc_host_present(pixels.as_ptr(), to_i32(width), to_i32(height), to_i32(dirty[0]), to_i32(dirty[1]), to_i32(dirty[2]), to_i32(dirty[3]), scale)
    }
}

/// The window's direct connection as `host.cpp` reports it (`PcDirect`): where its content
/// is in the frame buffer, what of it is visible, or `connected` 0 when it may not draw there.
#[repr(C)]
struct RawDirect {
    connected: i32,
    /// Window bounds, frame buffer pixels, edges included.
    bounds: [i32; 4],
    bytes_per_row: u32,
    rect_count: u32,
    rects: *const i32,
}

/// Where the window's direct connection goes (the presenter's link), if anywhere.
static DIRECT_LINK: std::sync::Mutex<Option<std::sync::Arc<crate::present::DirectLink>>> = std::sync::Mutex::new(None);

/// The window's direct daemon thread, with `host.cpp`'s connection lock held.
unsafe extern "C" fn direct_connected(raw: *const RawDirect) {
    let link = DIRECT_LINK.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    let Some(link) = link else { return };
    // SAFETY: host.cpp passes a valid report whose rectangles live for the call.
    let raw = unsafe { &*raw };
    if raw.connected == 0 || raw.rects.is_null() {
        link.connected(None);
        return;
    }
    // SAFETY: `rect_count` rectangles of four values each.
    let flat = unsafe { std::slice::from_raw_parts(raw.rects, raw.rect_count as usize * 4) };
    let rects: Vec<[i32; 4]> = flat.as_chunks::<4>().0.to_vec();
    let [left, top, right, bottom] = raw.bounds;
    let size = [u32::try_from(right - left + 1).unwrap_or(0), u32::try_from(bottom - top + 1).unwrap_or(0)];
    link.connected(Some(crate::present::Connection { origin: [left, top], size, rects: &rects, bytes_per_row: raw.bytes_per_row }));
}

/// The native window for the presenter (`present.rs`).
pub struct Native;

impl crate::present::Native for Native {
    fn show(&self, pixels: &[u32], size: [u32; 2], rects: &[[u32; 4]], scale: f32) {
        let [w, h] = size;
        if pixels.len() < (w as usize).saturating_mul(h as usize) || rects.is_empty() {
            return;
        }
        let flat: Vec<i32> = rects.iter().flatten().map(|&v| i32::try_from(v).unwrap_or(i32::MAX)).collect();
        let n = |v: usize| i32::try_from(v).unwrap_or(i32::MAX);
        // SAFETY: `pixels` holds w × h values and `flat` the rectangles; the host only reads them.
        unsafe { pc_host_present_rects(pixels.as_ptr(), n(w as usize), n(h as usize), flat.as_ptr(), n(rects.len()), scale) }
    }

    fn set_direct_link(&self, link: Option<std::sync::Arc<crate::present::DirectLink>>) {
        // host.cpp calls `direct_connected` with its lock held; take that lock first when
        // unsetting (it waits for a report in progress), and set ours first when setting (the
        // latest report is replayed at once).
        if link.is_some() {
            *DIRECT_LINK.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = link;
            // SAFETY: a function with the expected signature.
            unsafe { pc_host_direct_sink(Some(direct_connected)) }
        } else {
            // SAFETY: unsets it.
            unsafe { pc_host_direct_sink(None) }
            *DIRECT_LINK.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        }
    }

    fn waker(&self) -> fn() {
        wake
    }
}

/// The canvas size in logical pixels.
pub fn view_size() -> (f32, f32) {
    let (mut w, mut h) = (0.0, 0.0);
    // SAFETY: two writable floats.
    unsafe { pc_host_view_size(&mut w, &mut h) };
    (w, h)
}

/// The window's content and frame rectangles (logical screen pixels), the screen size and its
/// state.
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowInfo {
    pub inner: [f32; 4],
    pub outer: [f32; 4],
    pub screen: [f32; 2],
    pub minimized: bool,
    pub active: bool,
    pub fullscreen: bool,
}

pub fn window_info() -> WindowInfo {
    let mut raw = RawWindowInfo::default();
    // SAFETY: a writable `PcWindowInfo`.
    unsafe { pc_host_window_info(&mut raw) };
    WindowInfo {
        inner: raw.inner,
        outer: raw.outer,
        screen: raw.screen,
        minimized: raw.minimized != 0,
        active: raw.active != 0,
        fullscreen: raw.fullscreen != 0,
    }
}

pub fn set_title(title: &str) {
    let t = c(title);
    // SAFETY: a valid C string; the host copies it.
    unsafe { pc_host_set_title(t.as_ptr()) }
}

/// What [`window_command`] does.
#[derive(Clone, Copy, Debug)]
pub enum WindowCommand {
    /// Frame's top-left corner to (x, y).
    MoveTo(f32, f32),
    /// Content size.
    ResizeTo(f32, f32),
    Minimize(bool),
    Zoom,
    Activate,
    MinSize(f32, f32),
    Fullscreen(bool),
}

pub fn window_command(cmd: WindowCommand) {
    let (id, a, b) = match cmd {
        WindowCommand::MoveTo(x, y) => (1, x, y),
        WindowCommand::ResizeTo(w, h) => (2, w, h),
        WindowCommand::Minimize(m) => (3, if m { 1.0 } else { 0.0 }, 0.0),
        WindowCommand::Zoom => (4, 1.0, 0.0),
        WindowCommand::Activate => (5, 0.0, 0.0),
        WindowCommand::MinSize(w, h) => (6, w, h),
        WindowCommand::Fullscreen(on) => (7, f32::from(u8::from(on)), 0.0),
    };
    // SAFETY: no pointers.
    unsafe { pc_host_window_command(id, a, b) }
}

/// One of Haiku's `BCursorID`s.
pub fn set_cursor(id: i32) {
    // SAFETY: no pointers; unknown ids fall back to the default cursor.
    unsafe { pc_host_set_cursor(id) }
}

/// Brings the window's menu bar in step with a description (`menu.rs`); rebuilt when
/// `rebuild`, else updated in place. Waits while a menu is open.
pub fn menu_set(spec: &str, rebuild: bool) {
    // SAFETY: the pointer and length describe a live buffer the host copies.
    unsafe { pc_host_menu_set(spec.as_ptr().cast(), spec.len(), i32::from(rebuild)) }
}

/// Whether one of the menu bar's menus is open.
pub fn menu_tracking() -> bool {
    // SAFETY: no arguments.
    unsafe { pc_host_menu_tracking() != 0 }
}

/// Haiku's modifier key bits (`modifiers()`).
pub fn modifiers() -> u32 {
    // SAFETY: no arguments.
    unsafe { pc_host_modifiers() }
}

/// The interface scale: the system font size against 12 pt.
pub fn ui_scale() -> f32 {
    // SAFETY: no arguments.
    unsafe { pc_host_ui_scale() }
}

/// The shortest time between two frames of a window: one refresh of the main screen (60 Hz
/// when it isn't known; `PDFCRAFT_MAX_FPS` sets another rate, 0 none). Haiku has no vertical
/// sync for a window's bitmap, and egui asks for the next frame as soon as the last is out
/// while something moves (an animation, a playing movie), which can draw hundreds of frames a
/// second, each no different on the screen.
pub fn frame_interval() -> std::time::Duration {
    let fps = match std::env::var("PDFCRAFT_MAX_FPS").ok().and_then(|v| v.trim().parse::<f32>().ok()).filter(|f| f.is_finite() && *f >= 0.0) {
        Some(fps) => fps,
        None => {
            // SAFETY: no arguments.
            let hz = unsafe { pc_host_refresh_rate() };
            if hz.is_finite() && (24.0..=500.0).contains(&hz) { hz } else { 60.0 }
        }
    };
    if fps < 1.0 { std::time::Duration::ZERO } else { std::time::Duration::from_secs_f32(1.0 / fps.min(1000.0)) }
}

/// Frame buffer pixels per logical pixel: air/OS draws the desktop at its monitors' density
/// (2 at 200 %); 1 elsewhere. `PDFCRAFT_DEVICE_SCALE` overrides it.
pub fn device_scale() -> f32 {
    if let Some(s) = std::env::var("PDFCRAFT_DEVICE_SCALE").ok().and_then(|s| s.parse::<f32>().ok()).filter(|s| (0.5..=4.0).contains(s)) {
        return s;
    }
    // SAFETY: no arguments.
    let s = unsafe { pc_host_device_scale() };
    if s.is_finite() && (1.0..=4.0).contains(&s) { s } else { 1.0 }
}

/// Whether the system's panel colour is dark.
pub fn dark() -> bool {
    // SAFETY: no arguments.
    unsafe { pc_host_dark() != 0 }
}

/// The system's formatting conventions (`en_US`) and preferred languages (`en`, `de`…).
pub fn locale() -> (String, Vec<String>) {
    let mut langs: *mut c_char = std::ptr::null_mut();
    // SAFETY: a writable pointer; both strings come back from strdup.
    let id = take_string(unsafe { pc_host_locale(&mut langs) });
    let langs = take_string(langs).lines().map(str::to_string).filter(|l| !l.is_empty()).collect();
    (id, langs)
}

/// Sets the locale variables the interface reads (`LANG`, `LC_*`) from the system's settings,
/// where the environment doesn't have them (an app launched from Tracker or the Deskbar).
/// Call before any other thread starts.
pub fn export_locale() {
    if std::env::var_os("LANG").is_some() || std::env::var_os("LC_ALL").is_some() {
        return;
    }
    let (conventions, languages) = locale();
    let safe = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '@');
    let lang = languages.first().filter(|l| safe(l)).map(|l| l.replace('-', "_"));
    let lang = match (lang, safe(&conventions)) {
        // "de" with conventions "de_CH": de_CH; otherwise the language alone.
        (Some(l), true) if conventions.starts_with(&format!("{l}_")) => conventions.clone(),
        (Some(l), _) => l,
        (None, true) => conventions.clone(),
        (None, false) => return,
    };
    // SAFETY: called from `main` before any thread is spawned, so nothing reads the environment
    // concurrently.
    unsafe {
        std::env::set_var("LANG", format!("{lang}.UTF-8"));
        if safe(&conventions) {
            for var in ["LC_NUMERIC", "LC_MONETARY", "LC_PAPER", "LC_MEASUREMENT", "LC_TIME"] {
                if std::env::var_os(var).is_none() {
                    std::env::set_var(var, format!("{conventions}.UTF-8"));
                }
            }
        }
        if languages.len() > 1 && std::env::var_os("LANGUAGE").is_none() {
            std::env::set_var("LANGUAGE", languages.iter().filter(|l| safe(l)).map(|l| l.replace('-', "_")).collect::<Vec<_>>().join(":"));
        }
    }
}

/// The clipboard's data of a MIME type.
pub fn clipboard_get(mime: &str) -> Option<Vec<u8>> {
    let m = c(mime);
    let mut len = 0usize;
    // SAFETY: a valid C string and a writable length.
    let p = unsafe { pc_clipboard_get(m.as_ptr(), &mut len) };
    take_bytes(p, len)
}

/// Replaces the clipboard with `text` and, if given, its HTML.
pub fn clipboard_set(text: &str, html: Option<&str>) -> bool {
    let (h, hl) = html.map_or((std::ptr::null(), 0), |h| (h.as_ptr().cast::<c_char>(), h.len()));
    // SAFETY: the pointers and lengths describe live buffers the host copies.
    unsafe { pc_clipboard_set(text.as_ptr().cast(), text.len(), h, hl) == 0 }
}

/// Replaces the clipboard with an encoded picture.
pub fn clipboard_set_picture(mime: &str, data: &[u8]) -> bool {
    let m = c(mime);
    // SAFETY: valid buffers the host copies.
    unsafe { pc_clipboard_set_picture(m.as_ptr(), data.as_ptr().cast(), data.len()) == 0 }
}

/// Shows an Open panel or a Save panel (suggesting `name`), in `directory` unless that is empty,
/// with `filters` (label and extensions, `*` for any file; the first one shows) in a menu to
/// switch between them; the answer comes back as a [`kind::DIALOG_ANSWER`] event with `id`.
pub fn file_panel(id: i32, mode: i32, name: &str, directory: &str, filters: &[(String, Vec<String>)], title: &str) {
    let (n, d, e, t) = (c(name), c(directory), c(&crate::menu::filter_spec(filters)), c(title));
    // SAFETY: valid C strings; the host copies them.
    unsafe { pc_host_file_panel(id, mode, n.as_ptr(), d.as_ptr(), e.as_ptr(), t.as_ptr()) };
}

/// Where the caret is (canvas coordinates, logical pixels: left, top, right, bottom) for an
/// input method's candidate window, or `None` when nothing takes typing.
pub fn ime_caret(rect: Option<[f32; 4]>) {
    let [l, t, r, b] = rect.unwrap_or_default();
    // SAFETY: no pointers.
    unsafe { pc_host_ime_caret(i32::from(rect.is_some()), l, t, r, b) }
}

/// Ends the input method's composition, if one is going on.
pub fn ime_stop() {
    // SAFETY: no arguments.
    unsafe { pc_host_ime_stop() }
}

/// Shows `path` in Tracker: a folder opens, a file is selected in its folder.
pub fn reveal(path: &std::path::Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(p) = CString::new(path.as_os_str().as_bytes()) else { return false };
    // SAFETY: a valid C string.
    unsafe { pc_host_reveal(p.as_ptr()) == 0 }
}

/// Opens a URL with its preferred application.
pub fn open_url(url: &str) -> bool {
    let u = c(url);
    // SAFETY: a valid C string.
    unsafe { pc_host_open_url(u.as_ptr()) == 0 }
}

/// Sets a saved file's MIME type (`BEOS:TYPE`) from its extension and content, if it has none.
pub fn type_file(path: &std::path::Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(p) = CString::new(path.as_os_str().as_bytes()) else { return false };
    // SAFETY: a valid C string.
    unsafe { pc_host_type_file(p.as_ptr()) == 0 }
}

/// Makes `signature` the preferred application of those of the MIME types that have none;
/// how many it claimed.
pub fn claim_types(signature: &str, types: &[&str]) -> i32 {
    let (s, t) = (c(signature), c(&types.join("\n")));
    // SAFETY: valid C strings.
    unsafe { pc_host_claim_types(s.as_ptr(), t.as_ptr()) }
}

/// A modal error alert.
pub fn alert(title: &str, text: &str) {
    let (t, x) = (c(title), c(text));
    // SAFETY: valid C strings; the alert copies them.
    unsafe { pc_host_alert(t.as_ptr(), x.as_ptr()) }
}

unsafe extern "C" {
    fn pc_clipboard_files(paths: *const c_char, uris: *const c_char) -> i32;
    fn pc_clipboard_paths() -> *mut c_char;
}

/// Copies files the ways air/OS programs paste them: as Tracker copies them (so a paste in a
/// Tracker window copies them there), as `refs`, as `text/uri-list` and as their paths.
pub fn clipboard_files(paths: &[std::path::PathBuf]) -> bool {
    let joined = c(&paths.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("\n"));
    let uris = c(&crate::clip::uri_list(paths));
    // SAFETY: the native call copies the NUL-terminated lists before returning.
    unsafe { pc_clipboard_files(joined.as_ptr(), uris.as_ptr()) == 0 }
}

/// The paths of the files on the clipboard (copied in Tracker, or as `refs`), one per line.
pub fn clipboard_paths() -> Option<String> {
    // SAFETY: no arguments; the text comes back from strdup, or NULL.
    let p = unsafe { pc_clipboard_paths() };
    (!p.is_null()).then(|| take_string(p))
}

unsafe extern "C" {
    fn pc_keystore_list(len: *mut usize, status: *mut i32) -> *mut c_void;
    fn pc_keystore_add(identifier: *const c_char, name: *const c_char, data: *const c_void, len: usize) -> i32;
    fn pc_keystore_remove(identifier: *const c_char) -> i32;
    fn pc_error_string(status: i32) -> *const c_char;
}

/// What a Haiku status code means.
fn error_text(status: i32) -> String {
    // SAFETY: strerror's text is static and NUL-terminated.
    let text = unsafe { CStr::from_ptr(pc_error_string(status)) }.to_string_lossy().into_owned();
    format!("{text} ({status:#x})")
}

/// A secret in the Key Store's "Digital IDs" keyring: identifier, secondary identifier (the
/// name people see) and data.
pub type KeyStoreEntry = (String, String, Vec<u8>);

/// The keyring's entries. The Key Store asks the user first when an application reads the
/// keyring for the first time, and this waits for the answer.
pub fn keystore_list() -> Result<Vec<KeyStoreEntry>, String> {
    let (mut len, mut status) = (0usize, 0i32);
    // SAFETY: two writable values; the buffer comes back from malloc.
    let p = unsafe { pc_keystore_list(&mut len, &mut status) };
    if status != 0 {
        return Err(error_text(status));
    }
    let bytes = take_bytes(p, len).unwrap_or_default();
    // Each field: a native-endian u32 length and its bytes.
    let mut rest = bytes.as_slice();
    let mut field = || -> Option<Vec<u8>> {
        let (n, tail) = rest.split_first_chunk::<4>()?;
        let n = usize::try_from(u32::from_ne_bytes(*n)).ok()?;
        let (value, tail) = (tail.get(..n)?, tail.get(n..)?);
        rest = tail;
        Some(value.to_vec())
    };
    let mut out = Vec::new();
    while let Some(identifier) = field() {
        let (Some(name), Some(data)) = (field(), field()) else { break };
        out.push((String::from_utf8_lossy(&identifier).into_owned(), String::from_utf8_lossy(&name).into_owned(), data));
    }
    Ok(out)
}

/// Keeps a secret in the keyring, replacing one with the same identifier.
pub fn keystore_add(identifier: &str, name: &str, data: &[u8]) -> Result<(), String> {
    let (i, n) = (c(identifier), c(name));
    // SAFETY: valid C strings and a live buffer; the host copies them.
    match unsafe { pc_keystore_add(i.as_ptr(), n.as_ptr(), data.as_ptr().cast(), data.len()) } {
        0 => Ok(()),
        e => Err(error_text(e)),
    }
}

pub fn keystore_remove(identifier: &str) -> Result<(), String> {
    let i = c(identifier);
    // SAFETY: a valid C string.
    match unsafe { pc_keystore_remove(i.as_ptr()) } {
        0 => Ok(()),
        e => Err(error_text(e)),
    }
}

/// air/OS Mobile: the kit's skin colours (RGBA, in `touch::chrome::Skin`'s order) and whether
/// it is the dark one.
pub fn mobile_skin() -> (Vec<u8>, bool) {
    let mut out = vec![0u8; pdfcraft_ui_egui::touch::chrome::SKIN_COLORS * 4];
    // SAFETY: `out` has room for the SKIN_COLORS colours the host writes.
    let dark = unsafe { pc_host_mobile_skin(out.as_mut_ptr()) } != 0;
    (out, dark)
}

/// A native action sheet over the window; its answer comes as a [`kind::SHEET_ANSWER`] event.
pub fn action_sheet(id: i32, title: &str, items: &[(String, bool)]) {
    let lines: Vec<String> = items.iter().map(|(label, red)| format!("{}{}", if *red { "!" } else { "" }, label.replace('\n', " "))).collect();
    let (t, x) = (c(title), c(&lines.join("\n")));
    // SAFETY: valid C strings; the sheet copies them.
    unsafe { pc_host_action_sheet(id, t.as_ptr(), x.as_ptr()) }
}

/// The Mobile Kit's toast over the window.
pub fn toast(text: &str) {
    let t = c(text);
    // SAFETY: a valid C string; the toast copies it.
    unsafe { pc_host_toast(t.as_ptr()) }
}
