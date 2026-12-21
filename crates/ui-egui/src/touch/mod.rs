//! PdfCraft's touch layout for air/OS Mobile (the Mobile Kit's phone and tablet presentations):
//! a reader first, after the PDF readers of the early iPad. A document list to start from; a
//! metal bar with Documents, the title, Undo, Redo and ⋯ (a native action sheet with the File
//! menu's commands); the pages one under another, fitted to the width, that a finger scrolls;
//! page thumbnails (a column on the left of a tablet, a sheet on a phone); and the Search,
//! Markup and View sheets, which rise from the bottom on a phone and stand in a column on the
//! right on a tablet. A tablet also has the page organiser (the Organize pages grid).
//!
//! The host turns it on and off ([`PdfCraftApp::set_touch`]), hands over the kit's touch target
//! size and skin, and shows the native sheets and toasts this layout asks for
//! ([`PdfCraftApp::touch_requests`], [`PdfCraftApp::touch_sheet_answer`]). The desktop layout's
//! own state (each document's zoom and page display, the tool, the panels) is put back as it was
//! when the touch layout ends.
//!
//! Kept apart from the desktop interface so merges from upstream stay easy.

pub mod chrome;

use std::collections::HashSet;

use egui::{Align2, Color32, CornerRadius, Rect, Sense, Stroke, Ui, pos2, vec2};
use pdfcraft_engine::DocId;

use crate::canvas::Fit;
use crate::comments::{self, CommentTool};
use craft::behavior::canvas::ZoomScheme;
use craft::pages::PageDisplay as PageLayout;

use crate::{PdfCraftApp, QuickTool, RightPanel};
use chrome::{Accessory, BarItem, Button, Edge, Glyph, Metrics, Row, Segment, Skin};

/// What the host knows of the touch layout: the kit's touch target in points, and its skin.
#[derive(Clone, Debug)]
pub struct TouchEnv {
    pub target: f32,
    pub skin: Skin,
}

/// A native action sheet the layout wants shown: its id (the answer names it), title and items
/// (label, destructive).
#[derive(Clone, Debug, PartialEq)]
pub struct SheetRequest {
    pub id: u32,
    pub title: String,
    pub items: Vec<(String, bool)>,
}

/// The tool sheets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Pages,
    Search,
    Markup,
    View,
}

const PHONE_TOOLS: [Tool; 4] = [Tool::Pages, Tool::Search, Tool::Markup, Tool::View];
const TABLET_TOOLS: [Tool; 3] = [Tool::Search, Tool::Markup, Tool::View];

impl Tool {
    fn label(self) -> &'static str {
        match self {
            Tool::Pages => "Pages",
            Tool::Search => "Search",
            Tool::Markup => "Markup",
            Tool::View => "View",
        }
    }
    fn glyph(self) -> Glyph {
        match self {
            Tool::Pages => Glyph::Pages,
            Tool::Search => Glyph::Search,
            Tool::Markup => Glyph::Pen,
            Tool::View => Glyph::ZoomIn,
        }
    }
    fn id(self) -> &'static str {
        match self {
            Tool::Pages => "tool-pages",
            Tool::Search => "tool-search",
            Tool::Markup => "tool-markup",
            Tool::View => "tool-view",
        }
    }
}

/// The markup tools a finger (or a pen) can use, in the Markup sheet's order.
const MARKUP: [(CommentTool, &str); 11] = [
    (CommentTool::Highlight, "Highlight"),
    (CommentTool::Underline, "Underline"),
    (CommentTool::StrikeOut, "Strike"),
    (CommentTool::Note, "Note"),
    (CommentTool::TextBox, "Text Box"),
    (CommentTool::Ink, "Draw"),
    (CommentTool::Rectangle, "Rectangle"),
    (CommentTool::Oval, "Oval"),
    (CommentTool::Arrow, "Arrow"),
    (CommentTool::Line, "Line"),
    (CommentTool::Eraser, "Eraser"),
];

/// The colours the Markup sheet offers (Acrobat's comment colours).
const COLORS: [[f64; 3]; 8] = [
    [1.0, 0.84, 0.0],
    [0.33, 0.85, 0.33],
    [0.25, 0.75, 1.0],
    [1.0, 0.45, 0.75],
    [1.0, 0.2, 0.2],
    [1.0, 0.55, 0.1],
    [0.45, 0.3, 0.95],
    [0.0, 0.0, 0.0],
];

/// Tools a finger drags with: while one is chosen, a finger's drag on the page draws instead of
/// scrolling.
fn drags(tool: CommentTool) -> bool {
    !matches!(tool, CommentTool::Note | CommentTool::TextBox | CommentTool::Callout | CommentTool::Attach | CommentTool::Caret)
}

/// What a native sheet's item does.
#[derive(Clone, Debug, PartialEq)]
enum Act {
    Execute(&'static str),
    Open,
    Close,
}

/// A document's view in the desktop layout, put back when the touch layout ends.
#[derive(Clone, Copy, Debug)]
struct ViewState {
    id: DocId,
    fit: Fit,
    zoom: f64,
    layout: PageLayout,
    continuous: bool,
    organize: bool,
}

/// The desktop layout's state the touch layout changes, put back when it ends.
#[derive(Clone, Debug)]
struct Desktop {
    left_open: bool,
    right: Option<RightPanel>,
    quick_tool: QuickTool,
    views: Vec<ViewState>,
}

/// A finger drawing with a markup tool: where it went down and how far it has moved.
#[derive(Clone, Copy, Debug)]
struct Stroke2 {
    origin: egui::Pos2,
    moved: egui::Vec2,
}

pub struct Touch {
    m: Metrics,
    skin: Skin,
    /// The document list is shown over the open documents (Documents).
    home: bool,
    tool: Option<Tool>,
    /// Tablet: the thumbnails column shows.
    thumbs: bool,
    sheets: Vec<SheetRequest>,
    toasts: Vec<String>,
    /// The sheet waiting for its answer, and what its items do.
    asked: Option<(u32, Vec<Act>)>,
    next_sheet: u32,
    desktop: Desktop,
    /// Documents already given the reading view (fitted to the width, continuous).
    fitted: HashSet<DocId>,
    /// The pages' area last frame, where a finger draws with a markup tool.
    pages: Option<Rect>,
    drawing: Option<Stroke2>,
}

impl PdfCraftApp {
    /// Turns the touch layout on (air/OS Mobile; the kit's target size and skin) or off (`None`,
    /// the desktop layout as it was). Calling it again while on updates the target and skin.
    pub fn set_touch(&mut self, env: Option<TouchEnv>) {
        match (env, self.touch.as_mut()) {
            (Some(env), Some(t)) => {
                t.m = Metrics::new(env.target, egui::FontFamily::Proportional);
                t.skin = env.skin;
            }
            (Some(env), None) => {
                let views = self
                    .views
                    .iter()
                    .map(|v| ViewState {
                        id: v.id,
                        fit: v.fit(),
                        zoom: v.zoom(),
                        layout: v.view.display,
                        continuous: v.continuous(),
                        organize: v.organize,
                    })
                    .collect();
                let desktop = Desktop { left_open: self.left_open(), right: self.right(), quick_tool: self.quick_tool, views };
                self.palette_open = false;
                // A search lives in the Search sheet, as in the desktop's Search panel (no find
                // bar over the pages).
                self.set_right(Some(RightPanel::Search));
                self.touch = Some(Touch {
                    m: Metrics::new(env.target, egui::FontFamily::Proportional),
                    skin: env.skin,
                    home: false,
                    tool: None,
                    thumbs: true,
                    sheets: Vec::new(),
                    toasts: Vec::new(),
                    asked: None,
                    next_sheet: 1,
                    desktop,
                    fitted: HashSet::new(),
                    pages: None,
                    drawing: None,
                });
            }
            (None, Some(_)) => {
                if let Some(t) = self.touch.take() {
                    let d = t.desktop;
                    self.set_left_open(d.left_open);
                    self.set_right(d.right);
                    self.quick_tool = d.quick_tool;
                    for s in d.views {
                        if let Some(v) = self.views.iter_mut().find(|v| v.id == s.id) {
                            v.organize = s.organize;
                            v.view.display = s.layout;
                            v.view.continuous = s.continuous;
                            v.view.go_to(v.current());
                            if s.fit == Fit::None {
                                v.view.fit = Fit::None;
                                v.view.zoom = s.zoom;
                            } else {
                                v.view.fit = s.fit;
                            }
                            // The touch layout's search was in its sheet: the find bar is the
                            // desktop's.
                            if let Some(f) = v.find.as_mut() {
                                f.in_panel = d.right == Some(RightPanel::Search);
                            }
                        }
                    }
                }
            }
            (None, None) => {}
        }
    }

    /// The touch layout is on.
    pub fn is_touch(&self) -> bool {
        self.touch.is_some()
    }

    /// While a markup tool that drags is chosen, a finger's drag on the page draws with it: the
    /// shell sends a finger's movement as a touchpad's scroll gesture, which becomes a press,
    /// moves and a release here. Call this with each frame's input before the frame.
    pub fn touch_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if self.touch.is_some() {
            // The shell's finger scroll comes as wheel lines of about 100 pixels, which the host
            // turns into points at the wheel speed chosen in Preferences: put the finger's own
            // distance back, so the pages and a stroke follow it whatever that speed is.
            let finger = 100.0 / ctx.options(|o| o.input_options.line_scroll_speed).max(1.0);
            for e in &mut raw.events {
                if let egui::Event::MouseWheel { source: egui::MouseWheelSource::Trackpad, delta, .. } = e {
                    *delta *= finger;
                }
            }
        }
        let draws = matches!(self.quick_tool, QuickTool::Comment(tool) if drags(tool));
        let Some(t) = self.touch.as_mut() else { return };
        if !draws || t.home {
            t.drawing = None;
            return;
        }
        let pages = t.pages;
        let pointer = ctx.input(|i| i.pointer.latest_pos());
        let mut out = Vec::with_capacity(raw.events.len());
        for e in std::mem::take(&mut raw.events) {
            let egui::Event::MouseWheel { source: egui::MouseWheelSource::Trackpad, phase, delta, modifiers, .. } = e else {
                out.push(e);
                continue;
            };
            match phase {
                egui::TouchPhase::Start => {
                    let Some(at) = pointer.filter(|p| pages.is_some_and(|r| r.contains(*p))) else {
                        out.push(e);
                        continue;
                    };
                    t.drawing = Some(Stroke2 { origin: at, moved: egui::Vec2::ZERO });
                    out.push(egui::Event::PointerMoved(at));
                    out.push(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers });
                }
                egui::TouchPhase::Move => match t.drawing.as_mut() {
                    Some(s) => {
                        s.moved += delta;
                        out.push(egui::Event::PointerMoved(s.origin + s.moved));
                    }
                    None => out.push(e),
                },
                egui::TouchPhase::End | egui::TouchPhase::Cancel => match t.drawing.take() {
                    Some(s) => {
                        let at = s.origin + s.moved;
                        out.push(egui::Event::PointerMoved(at));
                        out.push(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers });
                    }
                    None => out.push(e),
                },
            }
        }
        raw.events = out;
    }

    /// The native sheets and toasts the touch layout asked for since the last call.
    pub fn touch_requests(&mut self) -> (Vec<SheetRequest>, Vec<String>) {
        match self.touch.as_mut() {
            Some(t) => (std::mem::take(&mut t.sheets), std::mem::take(&mut t.toasts)),
            None => (Vec::new(), Vec::new()),
        }
    }

    /// A native sheet's answer: the item chosen, or `None` when it was dismissed.
    pub fn touch_sheet_answer(&mut self, ctx: &egui::Context, id: u32, index: Option<usize>) {
        let Some(t) = self.touch.as_mut() else { return };
        let Some((asked, acts)) = t.asked.take() else { return };
        if asked != id {
            t.asked = Some((asked, acts));
            return;
        }
        let Some(act) = index.and_then(|i| acts.get(i).cloned()) else { return };
        match act {
            Act::Execute(cmd) => {
                self.execute(ctx, cmd);
            }
            Act::Open => self.open_dialog(),
            Act::Close => {
                if let Some(i) = self.active {
                    self.request_close_tab(ctx, i);
                }
            }
        }
    }
}

impl Touch {
    fn ask(&mut self, title: &str, items: Vec<(&str, bool, Act)>) {
        let id = self.next_sheet;
        self.next_sheet = self.next_sheet.wrapping_add(1).max(1);
        self.sheets.push(SheetRequest { id, title: title.to_owned(), items: items.iter().map(|(l, d, _)| ((*l).to_owned(), *d)).collect() });
        self.asked = Some((id, items.into_iter().map(|(_, _, a)| a).collect()));
    }
}

fn child(ui: &mut Ui, rect: Rect, salt: &str) -> Ui {
    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt(salt).layout(egui::Layout::top_down(egui::Align::Min)));
    c.set_clip_rect(rect.intersect(ui.clip_rect()));
    c
}

/// The whole window in the touch layout.
pub(crate) fn ui(app: &mut PdfCraftApp, ui: &mut Ui) {
    let Some(t) = app.touch.as_mut() else { return };
    // Documents opened here read as on a tablet: one page across, fitted to the width.
    for v in &mut app.views {
        if t.fitted.insert(v.id) {
            v.organize = false;
            v.view.display = PageLayout::Single;
            v.view.continuous = true;
            v.view.go_to(v.current());
            v.view.fit = Fit::Width;
        }
        // Search is the sheet's: no find bar over the pages.
        if let Some(f) = v.find.as_mut() {
            f.in_panel = true;
        }
    }
    let (m, skin, home) = (t.m.clone(), t.skin, t.home);
    let full = ui.max_rect();
    let phone = m.is_phone(full.width());
    ui.painter().rect_filled(full, 0.0, ui.visuals().panel_fill);
    match app.active {
        Some(index) if !home && index < app.views.len() => reader(app, ui, index, full, &m, &skin, phone),
        _ => start_screen(app, ui, full, &m, &skin),
    }
}

// ---------------------------------------------------------------- the document list

fn start_screen(app: &mut PdfCraftApp, ui: &mut Ui, full: Rect, m: &Metrics, skin: &Skin) {
    let bar = Rect::from_min_size(full.min, vec2(full.width(), m.bar()));
    let left: Vec<BarItem<'_>> = if app.active.is_some() { vec![BarItem::new("reader", Button::Back("Reader"))] } else { vec![] };
    let right = [BarItem::new("open", Button::Plain(Glyph::Folder, false))];
    match chrome::title_bar(ui, bar, Edge::Top, m, skin, "Documents", &left, &right) {
        Some("reader") => set_home(app, false),
        Some("open") => {
            app.open_dialog();
            set_home(app, false);
        }
        _ => {}
    }
    let body = Rect::from_min_max(pos2(full.min.x, bar.max.y), full.max);
    chrome::table_background(ui.painter(), body, ui.visuals().dark_mode);
    let mut c = child(ui, body, "touch-start");
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut c, |ui| {
        let w = ui.available_width();
        let col = (m.target * 14.0).min(w - m.text * 2.0);
        let side = ((w - col) / 2.0).max(m.text);
        ui.add_space(m.text);
        centred(ui, side, |ui| {
            ui.set_max_width(col);
            let docs: Vec<(String, String)> = app
                .views
                .iter()
                .filter_map(|v| app.session.get(v.id))
                .map(|d| {
                    let pages = d.info.pages.len();
                    let where_ = d.path.clone().unwrap_or_else(|| "Not saved".into());
                    let what = if pages == 1 { "1 page".to_owned() } else { format!("{pages} pages") };
                    (d.display_name(), if d.dirty { format!("Edited · {what} · {where_}") } else { format!("{what} · {where_}") })
                })
                .collect();
            if !docs.is_empty() {
                chrome::table_header(ui, m, "Open");
                let rows: Vec<Row<'_>> = docs.iter().map(|(t, d)| Row::new(t).detail(d).glyph(Glyph::Pages)).collect();
                if let Some(i) = chrome::table_group(ui, ui.scope_id().with("open-docs"), m, &rows) {
                    app.active = Some(i);
                    set_home(app, false);
                }
                ui.add_space(m.text);
            }
            chrome::table_header(ui, m, "Create");
            let rows = [Row::new("Open…").glyph(Glyph::Folder), Row::new("Blank Page").glyph(Glyph::Add)];
            match chrome::table_group(ui, ui.scope_id().with("create"), m, &rows) {
                Some(0) => {
                    app.open_dialog();
                    set_home(app, false);
                }
                Some(1) => {
                    app.execute(ui.ctx(), "create.blank");
                    set_home(app, false);
                }
                _ => {}
            }
            let recent: Vec<(String, String, String)> = app
                .recent
                .iter()
                .take(app.recent_limit.min(12))
                .map(|r| {
                    let dir = std::path::Path::new(&r.path).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
                    let pages = if r.pages == 1 { "1 page".to_owned() } else { format!("{} pages", r.pages) };
                    (r.name.clone(), format!("{pages} · {dir}"), r.path.clone())
                })
                .collect();
            if !recent.is_empty() {
                ui.add_space(m.text);
                chrome::table_header(ui, m, "Recent");
                let rows: Vec<Row<'_>> = recent.iter().map(|(n, d, _)| Row::new(n).detail(d)).collect();
                if let Some(i) = chrome::table_group(ui, ui.scope_id().with("recent"), m, &rows)
                    && let Some((_, _, path)) = recent.get(i)
                {
                    app.open_recent(path);
                    set_home(app, false);
                }
            }
            ui.add_space(m.target);
        });
    });
}

fn set_home(app: &mut PdfCraftApp, home: bool) {
    if let Some(t) = app.touch.as_mut() {
        t.home = home;
        if home {
            t.tool = None;
        }
    }
}

// ---------------------------------------------------------------- the reader

fn reader(app: &mut PdfCraftApp, ui: &mut Ui, index: usize, full: Rect, m: &Metrics, skin: &Skin, phone: bool) {
    let Some(doc) = app.session.get(app.views[index].id) else { return };
    let title = doc.display_name();
    let organize = app.views[index].organize;
    let (tool, thumbs) = app.touch.as_ref().map_or((None, false), |t| (t.tool, t.thumbs));
    // The top bar.
    let bar = Rect::from_min_size(full.min, vec2(full.width(), m.bar()));
    let left = [BarItem::new("documents", Button::Back("Documents"))];
    let mut right = vec![BarItem::new("more", Button::Plain(Glyph::More, false))];
    if !phone {
        for t in TABLET_TOOLS.iter().rev() {
            right.push(BarItem::new(t.id(), Button::Plain(t.glyph(), tool == Some(*t))));
        }
        right.push(BarItem::new("organize", Button::Plain(Glyph::Grid, organize)));
        right.push(BarItem::new("thumbs", Button::Plain(Glyph::Pages, thumbs)));
    }
    right.push(BarItem::new("redo", Button::Plain(Glyph::Redo, false)));
    right.push(BarItem::new("undo", Button::Plain(Glyph::Undo, false)));
    match chrome::title_bar(ui, bar, Edge::Top, m, skin, &title, &left, &right) {
        Some("documents") => set_home(app, true),
        Some("more") => more_sheet(app),
        Some("undo") => app.undo(ui.ctx()),
        Some("redo") => app.redo(ui.ctx()),
        Some("organize") => {
            let v = &mut app.views[index];
            if v.organize {
                v.organize = false;
            } else {
                v.open_organize();
            }
        }
        Some("thumbs") => {
            if let Some(t) = app.touch.as_mut() {
                t.thumbs = !t.thumbs;
            }
        }
        Some(id) => {
            if let Some(t) = TABLET_TOOLS.iter().find(|t| t.id() == id) {
                toggle_tool(app, index, *t);
            }
        }
        None => {}
    }
    let mut content = Rect::from_min_max(pos2(full.min.x, bar.max.y), full.max);
    // The bottom bar (phone): the tools as segments.
    if phone {
        let bottom = Rect::from_min_max(pos2(full.min.x, full.max.y - m.bar()), full.max);
        content.max.y = bottom.min.y;
        chrome::bar(ui.painter(), bottom, Edge::Bottom, skin);
        let segs: Vec<Segment<'_>> = PHONE_TOOLS.iter().map(|t| Segment::glyph(t.label(), t.glyph())).collect();
        let sel = tool.and_then(|t| PHONE_TOOLS.iter().position(|x| *x == t));
        if let Some(i) = chrome::segmented(ui, ui.scope_id().with("tools"), bottom.shrink2(vec2(m.text * 0.6, 0.0)), m, skin, &segs, sel) {
            toggle_tool(app, index, PHONE_TOOLS[i]);
        }
    }
    let tool = app.touch.as_ref().and_then(|t| t.tool);
    if phone {
        // The pages; a tool's sheet covers the lower part (the thumbnails most of it).
        let share = if tool == Some(Tool::Pages) { 0.72 } else { 0.5 };
        let pages_bottom = if tool.is_some() { content.max.y - (content.height() * share).round() } else { content.max.y };
        pages(app, ui, index, Rect::from_min_max(content.min, pos2(content.max.x, pages_bottom)), m);
        if let Some(tool) = tool {
            tool_sheet(app, ui, index, Rect::from_min_max(pos2(content.min.x, pages_bottom), content.max), m, skin, tool, true);
        }
    } else {
        // Thumbnails | pages | tool column.
        let mut area = content;
        if thumbs && !organize {
            let w = (full.width() * 0.14).clamp(m.target * 2.6, m.target * 4.0).round();
            let column = Rect::from_min_max(content.min, pos2(content.min.x + w, content.max.y));
            thumbnails(app, ui, index, column, m, false);
            area.min.x = column.max.x;
        }
        if let Some(tool) = tool {
            let w = (full.width() * 0.32).clamp(m.target * 7.0, m.target * 10.0).round();
            let column = Rect::from_min_max(pos2(content.max.x - w, content.min.y), content.max);
            area.max.x = column.min.x;
            pages(app, ui, index, area, m);
            tool_sheet(app, ui, index, column, m, skin, tool, false);
        } else {
            pages(app, ui, index, area, m);
        }
    }
}

fn toggle_tool(app: &mut PdfCraftApp, index: usize, tool: Tool) {
    let Some(t) = app.touch.as_mut() else { return };
    t.tool = if t.tool == Some(tool) { None } else { Some(tool) };
    if t.tool == Some(Tool::Search) && app.views[index].find.is_none() {
        app.views[index].open_find();
    }
}

/// ⋯: the File menu's commands in a native sheet.
fn more_sheet(app: &mut PdfCraftApp) {
    let Some(t) = app.touch.as_mut() else { return };
    t.ask(
        "Document",
        vec![
            ("Open…", false, Act::Open),
            ("Save", false, Act::Execute("file.save")),
            ("Save As…", false, Act::Execute("file.save_as")),
            ("Print…", false, Act::Execute("print.dialog")),
            ("Export to Word…", false, Act::Execute("export.docx")),
            ("Export to Text…", false, Act::Execute("export.text")),
            ("Export to Images…", false, Act::Execute("export.image")),
            ("Document Properties…", false, Act::Execute("file.properties")),
            ("Preferences…", false, Act::Execute("app.preferences")),
            ("Close Document", true, Act::Close),
        ],
    );
}

/// The pages, as the desktop draws them (continuous, fitted to the width unless zoomed), with
/// the page number over them. A finger scrolls; a markup tool draws (see `touch_input`).
fn pages(app: &mut PdfCraftApp, ui: &mut Ui, index: usize, rect: Rect, m: &Metrics) {
    ui.painter().rect_filled(rect, 0.0, ui.visuals().extreme_bg_color);
    if let Some(touch) = app.touch.as_mut() {
        touch.pages = Some(rect);
    }
    let mut c = child(ui, rect, "touch-pages");
    crate::canvas::document_area(app, index, &mut c);
    // The page number, in a pill at the bottom.
    let v = &app.views[index];
    if v.organize {
        return;
    }
    let n = v.page_count();
    if n == 0 {
        return;
    }
    let text = format!("{} of {}", v.current() + 1, n);
    let font = m.font(0.85);
    let galley = ui.painter().layout_no_wrap(text, font, Color32::WHITE);
    let size = galley.size() + vec2(m.text * 1.4, m.text * 0.6);
    let pill = Rect::from_center_size(pos2(rect.center().x, rect.max.y - m.text * 0.6 - size.y / 2.0), size);
    let p = ui.painter().with_clip_rect(rect);
    p.rect_filled(pill, CornerRadius::same((size.y / 2.0) as u8), Color32::from_black_alpha(150));
    p.galley(pill.center() - galley.size() / 2.0, galley, Color32::WHITE);
}

// ---------------------------------------------------------------- thumbnails

/// The pages' thumbnails: a column (tablet) or a grid (the phone's Pages sheet). A tap goes to
/// the page.
fn thumbnails(app: &mut PdfCraftApp, ui: &mut Ui, index: usize, rect: Rect, m: &Metrics, grid: bool) -> bool {
    use craft::pages::ui::{PageThumbnails, ThumbnailEvent};
    use craft::ui::style::DataColor;
    let view = &mut app.views[index];
    let source = crate::canvas::pictures::DocPages::new(&app.session, view.id).rotated(view.view.rotation);
    let cur = view.current();
    let mut c = child(ui, rect, if grid { "touch-thumb-grid" } else { "touch-thumbs" });
    let key = c.scope_id().with("scrolled-to");
    let reveal = c.data_mut(|d| {
        let last = d.get_temp::<usize>(key);
        d.insert_temp(key, cur);
        (last != Some(cur)).then_some(cur)
    });
    let mut zoom = if grid { 1.0 } else { (rect.width() / (m.target * 3.0)).clamp(0.5, 1.5) as f64 };
    let output = PageThumbnails::new("Pages", &source, &mut view.selected, cur, DataColor::new(Color32::WHITE))
        .editable(false)
        .reveal(reveal)
        .size(&mut zoom)
        .show(&mut c);
    for event in output.events {
        if let ThumbnailEvent::Go(i) = event {
            view.go_to_page(i);
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------- tool sheets

#[allow(clippy::too_many_arguments)]
fn tool_sheet(app: &mut PdfCraftApp, ui: &mut Ui, index: usize, rect: Rect, m: &Metrics, skin: &Skin, tool: Tool, phone: bool) {
    let (body, done) = chrome::sheet(ui, rect, phone, m, skin, tool.label());
    if done {
        if let Some(t) = app.touch.as_mut() {
            t.tool = None;
        }
        return;
    }
    let mut c = child(ui, body, "touch-sheet");
    chrome::touch_spacing(&mut c, m);
    match tool {
        Tool::Pages => {
            // A page chosen: the sheet goes away and the page shows.
            if thumbnails(app, &mut c, index, body, m, true)
                && let Some(t) = app.touch.as_mut()
            {
                t.tool = None;
            }
        }
        Tool::Search => search_sheet(app, &mut c, index, m, skin),
        Tool::Markup => markup_sheet(app, &mut c, m, skin),
        Tool::View => view_sheet(app, &mut c, index, m, skin),
    }
}

/// A row of segments `rect` high at the top of the sheet, with padding.
fn segment_row(ui: &mut Ui, m: &Metrics) -> Rect {
    let w = ui.available_width();
    let pad = m.text * 0.8;
    let row = Rect::from_min_size(ui.cursor().min + vec2(pad, pad * 0.6), vec2(w - pad * 2.0, m.control.max(m.target * 0.8)));
    ui.allocate_rect(Rect::from_min_size(ui.cursor().min, vec2(w, row.height() + pad * 1.2)), Sense::hover());
    row
}

/// Search: the field, the previous and next match, and the matches with their context.
fn search_sheet(app: &mut PdfCraftApp, ui: &mut Ui, index: usize, m: &Metrics, skin: &Skin) {
    const CONTEXT: usize = 30;
    let pages = app.views[index].page_count();
    let view = &mut app.views[index];
    if view.find.is_none() {
        view.open_find();
    }
    let searched = view.session.texts.len() + view.session.text_failed.len();
    let pad = m.text * 0.8;
    let w = ui.available_width();
    // The field.
    let field = Rect::from_min_size(ui.cursor().min + vec2(pad, pad * 0.6), vec2(w - pad * 2.0, m.control.max(m.target * 0.8)));
    ui.allocate_rect(Rect::from_min_size(ui.cursor().min, vec2(w, field.height() + pad * 1.2)), Sense::hover());
    let Some(find) = view.find.as_mut() else { return };
    find.in_panel = true;
    let mut fc = ui.new_child(egui::UiBuilder::new().max_rect(field));
    let edit = egui::TextEdit::singleline(&mut find.query)
        .id(egui::Id::unique("touch-search-field"))
        .hint_text("Search")
        .font(m.font(1.0))
        .margin(egui::Margin::symmetric((m.text * 0.6) as i8, ((field.height() - m.text * 1.3) / 2.0).max(2.0) as i8))
        .desired_width(field.width());
    let resp = fc.add(edit);
    if fc.data_mut(|d| d.get_temp::<bool>(resp.id.with("focused")).is_none()) {
        resp.request_focus();
        fc.data_mut(|d| d.insert_temp(resp.id.with("focused"), true));
    }
    if find.query != find.case_query {
        view.rerun_find();
    }
    let Some(find) = view.find.as_ref() else { return };
    let count = find.matches.len();
    // Previous / next, and how many.
    let row = segment_row(ui, m);
    let status = if find.query.trim().is_empty() {
        String::new()
    } else if count == 0 && searched < pages {
        format!("Searching… {searched} of {pages} pages")
    } else {
        match (count, find.matches.current()) {
            (0, _) => "No matches".to_owned(),
            (n, Some(c)) => format!("{} of {n}", c + 1),
            (1, None) => "1 match".to_owned(),
            (n, None) => format!("{n} matches"),
        }
    };
    let half = (row.width() * 0.5).round();
    let segs = [Segment::text("Previous"), Segment::text("Next")];
    let seg_rect = Rect::from_min_size(row.min, vec2(half, row.height()));
    let step = chrome::segmented(ui, ui.scope_id().with("find-step"), seg_rect, m, skin, &segs, None);
    ui.painter().text(pos2(seg_rect.max.x + m.text, row.center().y), Align2::LEFT_CENTER, status, m.bold_font(0.9), ui.visuals().strong_text_color());
    if count > 0
        && let Some(forward) = step.map(|i| i == 1)
    {
        view.find_step(forward);
    }
    // The matches.
    let Some(find) = view.find.as_ref() else { return };
    let mut rows: Vec<(String, String)> = Vec::new();
    for (p, range) in find.matches.matches().iter().map(|m| (&m.page, &m.range)).take(300) {
        let excerpt = match view.session.texts.get(p) {
            Some(text) => {
                let n = text.glyphs.len();
                let flat = |s: String| s.split_whitespace().collect::<Vec<_>>().join(" ");
                let before = flat(text.text_of(range.start.saturating_sub(CONTEXT)..range.start.min(n)));
                let hit = flat(text.text_of(range.start.min(n)..range.end.min(n)));
                let after = flat(text.text_of(range.end.min(n)..(range.end + CONTEXT).min(n)));
                format!("…{before} {hit} {after}…")
            }
            None => String::new(),
        };
        rows.push((format!("Page {}", p + 1), excerpt));
    }
    let current = find.matches.current();
    let dark = ui.visuals().dark_mode;
    chrome::table_background(ui.painter(), Rect::from_min_max(ui.cursor().min, ui.max_rect().max), dark);
    let mut go = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric((m.text * 0.8) as i8, (m.text * 0.5) as i8)).show(ui, |ui| {
            if rows.is_empty() {
                return;
            }
            let table: Vec<Row<'_>> = rows
                .iter()
                .enumerate()
                .map(|(i, (t, d))| Row::new(t).detail(d).accessory(if current == Some(i) { Accessory::Check } else { Accessory::None }))
                .collect();
            go = chrome::table_group(ui, ui.scope_id().with("matches"), m, &table);
        });
    });
    if let Some(i) = go {
        view.go_to_match(i);
    }
}

/// Markup: the tools (a tap picks one, again puts it down), and the colour of the one chosen.
fn markup_sheet(app: &mut PdfCraftApp, ui: &mut Ui, m: &Metrics, skin: &Skin) {
    let chosen = match app.quick_tool {
        QuickTool::Comment(t) => Some(t),
        _ => None,
    };
    let pad = (m.text * 0.8).round();
    let w = ui.available_width();
    let cols = ((w - pad) / (m.target * 2.2)).floor().clamp(3.0, 6.0) as usize;
    let tile_w = ((w - pad) / cols as f32 - pad).floor();
    let tile_h = (m.target * 1.25).round();
    let rows = MARKUP.len().div_ceil(cols);
    let mut pick = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let (all, _) = ui.allocate_exact_size(vec2(w, rows as f32 * (tile_h + pad) + pad), Sense::hover());
        for (i, (tool, label)) in MARKUP.iter().enumerate() {
            let r = Rect::from_min_size(
                all.min + vec2(pad + (i % cols) as f32 * (tile_w + pad), pad + (i / cols) as f32 * (tile_h + pad)),
                vec2(tile_w, tile_h),
            );
            let resp = ui.interact(r, ui.scope_id().with(("markup", i)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen == Some(*tool), *label));
            let on = chosen == Some(*tool);
            let (top, bottom, ink) = if on {
                (skin.selected_top, skin.selected_bottom, skin.selected_text)
            } else if resp.is_pointer_button_down_on() {
                (skin.pressed_top, skin.pressed_bottom, skin.control_text)
            } else {
                (skin.control_top, skin.control_bottom, skin.control_text)
            };
            let p = ui.painter();
            chrome::gradient(p, r, 8.0, top, bottom);
            p.rect_stroke(r, 8.0, Stroke::new(1.0, skin.control_border), egui::StrokeKind::Inside);
            let color = comments::color32(app.comment_prefs.style(*tool).color);
            p.circle_filled(pos2(r.center().x, r.min.y + tile_h * 0.33), m.text * 0.45, color);
            p.circle_stroke(pos2(r.center().x, r.min.y + tile_h * 0.33), m.text * 0.45, Stroke::new(1.0, Color32::from_black_alpha(90)));
            p.text(pos2(r.center().x, r.max.y - tile_h * 0.12), Align2::CENTER_BOTTOM, *label, m.bold_font(0.8), ink);
            if resp.clicked() {
                pick = Some(*tool);
            }
        }
        // The colour of the tool chosen.
        if let Some(tool) = chosen {
            ui.add_space(pad * 0.5);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.label(egui::RichText::new("Colour").font(m.bold_font(0.9)));
            });
            let d = (m.target * 0.8).round();
            let (strip, _) = ui.allocate_exact_size(vec2(w, d + pad), Sense::hover());
            let current = app.comment_prefs.style(tool).color;
            for (i, c) in COLORS.iter().enumerate() {
                let centre = pos2(strip.min.x + pad + d / 2.0 + i as f32 * (d + pad * 0.6), strip.center().y);
                if centre.x + d / 2.0 > strip.max.x {
                    break;
                }
                let r = Rect::from_center_size(centre, vec2(d, d));
                let resp = ui.interact(r, ui.scope_id().with(("colour", i)), Sense::click());
                let p = ui.painter();
                p.circle_filled(centre, d * 0.42, comments::color32(*c));
                let same = current.iter().zip(c).all(|(a, b)| (a - b).abs() < 0.02);
                p.circle_stroke(
                    centre,
                    d * 0.42,
                    Stroke::new(if same { 3.0 } else { 1.0 }, if same { skin.selected_top } else { Color32::from_black_alpha(90) }),
                );
                if resp.clicked() {
                    app.comment_prefs.set_color(tool, *c);
                }
            }
            ui.add_space(pad);
            ui.horizontal_wrapped(|ui| {
                ui.add_space(pad);
                let how = if drags(tool) { "Drag a finger over the page to mark it up." } else { "Tap the page where it goes." };
                ui.label(egui::RichText::new(how).font(m.font(0.85)).weak());
            });
        }
    });
    if let Some(tool) = pick {
        if chosen == Some(tool) {
            app.quick_tool = QuickTool::Select;
        } else {
            // The Comments panel is the desktop's; the touch layout has none to open.
            let closed = app.comments_panel_closed;
            app.comments_panel_closed = true;
            app.execute(ui.ctx(), tool.command());
            app.comments_panel_closed = closed;
        }
    }
}

/// View: the zoom, fitting, page display and rotation.
fn view_sheet(app: &mut PdfCraftApp, ui: &mut Ui, index: usize, m: &Metrics, skin: &Skin) {
    let view = &mut app.views[index];
    let row = segment_row(ui, m);
    let segs = [Segment::text("Fit Width"), Segment::text("Fit Page")];
    let sel = match view.fit() {
        Fit::Width => Some(0),
        Fit::Page => Some(1),
        _ => None,
    };
    match chrome::segmented(ui, ui.scope_id().with("fit"), row, m, skin, &segs, sel) {
        Some(0) => view.view.fit = Fit::Width,
        Some(1) => view.view.fit = Fit::Page,
        _ => {}
    }
    let row = segment_row(ui, m);
    let pct = format!("{:.0}%", view.zoom() * 100.0);
    let segs = [Segment::glyph("Smaller", Glyph::ZoomOut), Segment::text(&pct), Segment::glyph("Larger", Glyph::ZoomIn)];
    match chrome::segmented(ui, ui.scope_id().with("zoom"), row, m, skin, &segs, None) {
        Some(0) => view.view.zoom_step(false, &ZoomScheme::PHOTOSHOP),
        Some(1) => {
            view.view.fit = Fit::None;
            view.view.zoom = 1.0;
        }
        Some(2) => view.view.zoom_step(true, &ZoomScheme::PHOTOSHOP),
        _ => {}
    }
    let two = view.view.display == PageLayout::TwoUp;
    let continuous = view.continuous();
    let dark = ui.visuals().dark_mode;
    chrome::table_background(ui.painter(), Rect::from_min_max(ui.cursor().min, ui.max_rect().max), dark);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric((m.text * 0.8) as i8, (m.text * 0.5) as i8)).show(ui, |ui| {
            chrome::table_header(ui, m, "Pages");
            let rows = [Row::new("Two Pages").accessory(Accessory::Switch(two)), Row::new("Continuous").accessory(Accessory::Switch(continuous))];
            match chrome::table_group(ui, ui.scope_id().with("display"), m, &rows) {
                Some(0) => {
                    view.view.display = if two { PageLayout::Single } else { PageLayout::TwoUp };
                    view.view.go_to(view.current());
                }
                Some(1) => {
                    view.view.continuous = !continuous;
                    view.view.go_to(view.current());
                }
                _ => {}
            }
            ui.add_space(m.text);
            chrome::table_header(ui, m, "Rotate View");
            let rows = [Row::new("Rotate Left").accessory(Accessory::None), Row::new("Rotate Right").accessory(Accessory::None)];
            match chrome::table_group(ui, ui.scope_id().with("rotate"), m, &rows) {
                Some(0) => view.view.rotation = (view.view.rotation + 270) % 360,
                Some(1) => view.view.rotation = (view.view.rotation + 90) % 360,
                _ => {}
            }
        });
    });
}

/// Lays `add` out `side` points in from the left (a margin wider than `egui::Margin`'s 127).
fn centred<R>(ui: &mut Ui, side: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal_top(|ui| {
        ui.add_space(side);
        ui.vertical(add).inner
    })
    .inner
}
