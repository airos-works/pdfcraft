//! BFilePanel requests run asynchronously; the UI thread routes replies to picker workers.
use crate::host;
use pdfcraft_ui_egui::native_services::key_store::{KeyStore, Stored};
use pdfcraft_ui_egui::native_services::{self, clipboard::ImageData, file_dialog::AsyncFileDialog};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Mutex, mpsc};

pub const SIGNATURE: &str = "application/x-vnd.storytold-PdfCraft";
static SAVED: Mutex<Vec<(PathBuf, std::time::Instant)>> = Mutex::new(Vec::new());
static NEXT: AtomicI32 = AtomicI32::new(1);
static PENDING: Mutex<Option<(i32, mpsc::Sender<Vec<PathBuf>>)>> = Mutex::new(None);

pub fn claim_document_types() {
    host::claim_types(SIGNATURE, &["application/pdf"]);
}
pub fn answer(id: i32, picked: bool, text: &str) {
    if let Ok(mut pending) = PENDING.lock()
        && pending.as_ref().is_some_and(|(n, _)| *n == id)
        && let Some((_, sender)) = pending.take()
    {
        let paths = if picked { text.lines().filter(|s| !s.is_empty()).map(PathBuf::from).collect() } else { Vec::new() };
        let _ = sender.send(paths);
    }
}

fn pick(dialog: AsyncFileDialog) -> Vec<PathBuf> {
    let (tx, rx) = mpsc::channel();
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut pending) = PENDING.lock() {
        if pending.is_some() {
            return Vec::new();
        }
        *pending = Some((id, tx));
    } else {
        return Vec::new();
    }
    let title = if dialog.title.is_empty() {
        match dialog.mode {
            1 => "Save As",
            2 => "Choose Folder",
            _ => "Open",
        }
    } else {
        &dialog.title
    };
    host::file_panel(id, dialog.mode, &dialog.name, &dialog.directory, &dialog.filters, &format!("PdfCraft: {title}"));
    let paths = rx.recv().unwrap_or_default();
    if dialog.mode == 1
        && let Ok(mut saved) = SAVED.lock()
    {
        saved.extend(paths.iter().cloned().map(|p| (p, std::time::Instant::now())));
    }
    paths
}
/// The clipboard's text: its `text/plain`, else the files on it (copied in Tracker) as their
/// paths, else its `text/uri-list` (files as paths, links as links), as a file manager's copy
/// pastes as text on Linux.
pub fn clipboard_text() -> Option<String> {
    if let Some(text) = host::clipboard_get("text/plain") {
        return Some(String::from_utf8_lossy(&text).trim_end_matches('\0').to_string());
    }
    if let Some(paths) = host::clipboard_paths() {
        return Some(paths);
    }
    let list = host::clipboard_get("text/uri-list")?;
    Some(crate::clip::uri_list_text(&String::from_utf8_lossy(&list))).filter(|t| !t.is_empty())
}
fn clipboard_image() -> Result<ImageData<'static>, String> {
    let bytes = host::clipboard_get("image/png").ok_or("no PNG image on the clipboard")?;
    let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).map_err(|e| e.to_string())?.to_rgba8();
    Ok(ImageData { width: image.width() as usize, height: image.height() as usize, bytes: image.into_raw().into() })
}
fn set_image(data: ImageData<'_>) -> Result<(), String> {
    let w = u32::try_from(data.width).map_err(|e| e.to_string())?;
    let h = u32::try_from(data.height).map_err(|e| e.to_string())?;
    let image = image::RgbaImage::from_raw(w, h, data.bytes.into_owned()).ok_or("invalid clipboard image dimensions")?;
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    if host::clipboard_set_picture("image/png", bytes.get_ref()) { Ok(()) } else { Err("could not set clipboard image".into()) }
}
pub fn install() -> Result<(), &'static str> {
    native_services::install(native_services::Services {
        clipboard: || Box::new(NativeClipboard),
        pick,
        clipboard_text: || clipboard_text().ok_or_else(|| "no text on the clipboard".into()),
        clipboard_image,
        set_image,
        set_files: |paths| host::clipboard_files(paths).then_some(()).ok_or_else(|| "could not copy files".into()),
        key_store: KeyStore {
            list: || Ok(host::keystore_list()?.into_iter().map(|(identifier, name, data)| Stored { identifier, name, data }).collect()),
            add: |s| host::keystore_add(&s.identifier, &s.name, &s.data),
            remove: host::keystore_remove,
        },
        reveal: |path| if host::reveal(path) { Ok(()) } else { Err(format!("Couldn't show {} in Tracker", path.display())) },
    })
}

/// Save continuations may write on a later frame. Register their MIME types once present.
pub fn type_saved() -> bool {
    let Ok(mut saved) = SAVED.lock() else { return false };
    saved.retain(|(path, started)| {
        if path.is_file() {
            host::type_file(path);
            false
        } else {
            started.elapsed() < std::time::Duration::from_secs(10)
        }
    });
    !saved.is_empty()
}

use craft::platform::clipboard::{BITMAP, ClipboardBackend, ClipboardError, ClipboardImage, Flavor, HTML, TEXT};
pub struct NativeClipboard;

impl ClipboardBackend for NativeClipboard {
    fn write(&mut self, flavors: &[Flavor]) -> Result<usize, ClipboardError> {
        let text = |mime: &str| flavors.iter().find(|f| f.mime == mime).and_then(|f| std::str::from_utf8(&f.data).ok());
        for (i, f) in flavors.iter().enumerate() {
            if matches!(f.mime.as_ref(), TEXT | HTML) && host::clipboard_set(text(TEXT).unwrap_or_default(), text(HTML)) {
                return Ok(i);
            }
            if let Some(image) = f.rgba8_image() {
                use image::ImageEncoder;
                let mut png = Vec::new();
                image::codecs::png::PngEncoder::new(&mut png)
                    .write_image(&image.rgba, image.width, image.height, image::ExtendedColorType::Rgba8)
                    .map_err(|_| ClipboardError::Unavailable)?;
                if host::clipboard_set_picture("image/png", &png) {
                    return Ok(i);
                }
            } else if f.mime.starts_with("image/") && host::clipboard_set_picture(&f.mime, &f.data) {
                return Ok(i);
            }
        }
        if flavors.is_empty() && host::clipboard_set("", None) {
            return Ok(0);
        }
        Err(ClipboardError::Unavailable)
    }

    fn read(&mut self, mimes: &[&str], limit: u64) -> Result<Option<Flavor>, ClipboardError> {
        for &mime in mimes {
            if mime == BITMAP {
                if let Some(image) = self.read_image(limit)? {
                    return Ok(Some(Flavor::rgba8(&image)));
                }
            } else if let Some(bytes) = host::clipboard_get(mime) {
                if bytes.len() as u64 > limit {
                    return Err(ClipboardError::TooLarge { limit });
                }
                return Ok(Some(Flavor::new(mime.to_owned(), bytes)));
            }
        }
        Ok(None)
    }

    fn read_image(&mut self, limit: u64) -> Result<Option<ClipboardImage>, ClipboardError> {
        for mime in ["image/png", "image/jpeg", "image/gif", "image/webp", "image/bmp"] {
            if let Some(bytes) = host::clipboard_get(mime) {
                if bytes.len() as u64 > limit {
                    return Err(ClipboardError::TooLarge { limit });
                }
                let mut reader =
                    image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|_| ClipboardError::Unavailable)?;
                let mut limits = image::Limits::default();
                limits.max_alloc = Some(limit);
                reader.limits(limits);
                if let Ok(img) = reader.decode() {
                    if u64::from(img.width()) * u64::from(img.height()) > limit / 4 {
                        return Err(ClipboardError::TooLarge { limit });
                    }
                    return Ok(Some(ClipboardImage { width: img.width(), height: img.height(), rgba: img.into_rgba8().into_raw() }));
                }
            }
        }
        Ok(None)
    }

    fn read_files(&mut self, limit: usize) -> Result<Option<Vec<std::path::PathBuf>>, ClipboardError> {
        let Some(paths) = host::clipboard_paths() else { return Ok(None) };
        let paths: Vec<_> = paths.lines().filter(|s| !s.is_empty()).map(PathBuf::from).collect();
        if paths.len() > limit {
            return Err(ClipboardError::TooLarge { limit: limit as u64 });
        }
        Ok(Some(paths))
    }

    fn has(&mut self, mimes: &[&str]) -> bool {
        mimes.iter().any(|&m| host::clipboard_get(if m == BITMAP { "image/png" } else { m }).is_some())
    }
}
