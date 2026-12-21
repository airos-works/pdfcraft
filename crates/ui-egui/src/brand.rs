//! The native air/OS application icon.

use craft::ui::contract::Show as _;
use craft::ui::display::{Picture, PictureSize};

const MARK: &[u8] = include_bytes!("../../../apps/pdfcraft-haiku/resources/PdfCraft.svg");

/// The square PdfCraft mark at `size`.
pub(crate) fn mark(ui: &mut egui::Ui, size: PictureSize) {
    let _ = Picture::svg("PdfCraft".to_string(), MARK).extent(size).show(ui);
}
