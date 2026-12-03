//! The air/OS Mobile Kit's look drawn with egui: brushed metal bars, glossy buttons, a
//! back button, segmented controls, engraved titles, grouped table rows and sheets.
//!
//! The same module is in each *Craft's touch layout so the family looks and measures alike. The
//! colours are the kit's skin (`BMobileKit::CurrentSkin()`, aluminium on a light panel, graphite
//! on a dark one), handed over by the host; the sizes come from the kit's `TargetSize()`, the
//! smallest a finger can hit. Only egui is used here.

use egui::{Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, epaint, pos2, vec2};

/// The kit's material colours (`BMobileKit::Skin`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    pub dark: bool,
    pub bar_top: Color32,
    pub bar_bottom: Color32,
    pub bar_highlight: Color32,
    pub bar_edge: Color32,
    pub control_top: Color32,
    pub control_bottom: Color32,
    pub control_border: Color32,
    pub control_text: Color32,
    pub control_emboss: Color32,
    pub pressed_top: Color32,
    pub pressed_bottom: Color32,
    pub selected_top: Color32,
    pub selected_bottom: Color32,
    pub selected_text: Color32,
    pub selected_emboss: Color32,
    pub field_background: Color32,
    pub field_border: Color32,
    pub field_text: Color32,
    pub field_placeholder: Color32,
    pub page_top: Color32,
    pub page_bottom: Color32,
    pub page_text: Color32,
    pub page_secondary: Color32,
    pub stage: Color32,
}

/// How many colours [`Skin::from_rgba`] reads: the order the hosts write them in.
pub const SKIN_COLORS: usize = 24;

fn rgba(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

impl Skin {
    /// The kit's aluminium (light panel).
    pub fn aluminium() -> Self {
        let c = |r, g, b| Color32::from_rgb(r, g, b);
        let a = |r, g, b, a| Color32::from_rgba_unmultiplied(r, g, b, a);
        Skin {
            dark: false,
            bar_top: c(230, 231, 233),
            bar_bottom: c(168, 170, 175),
            bar_highlight: a(255, 255, 255, 210),
            bar_edge: c(82, 83, 87),
            control_top: c(251, 251, 252),
            control_bottom: c(207, 208, 212),
            control_border: c(112, 113, 118),
            control_text: c(62, 64, 69),
            control_emboss: a(255, 255, 255, 190),
            pressed_top: c(160, 162, 168),
            pressed_bottom: c(198, 200, 205),
            selected_top: c(126, 128, 134),
            selected_bottom: c(166, 168, 174),
            selected_text: c(255, 255, 255),
            selected_emboss: a(0, 0, 0, 120),
            field_background: c(255, 255, 255),
            field_border: c(140, 142, 147),
            field_text: c(24, 24, 26),
            field_placeholder: c(150, 151, 155),
            page_top: c(252, 252, 250),
            page_bottom: c(238, 238, 234),
            page_text: c(40, 40, 42),
            page_secondary: c(120, 121, 126),
            stage: c(40, 41, 44),
        }
    }

    /// The kit's graphite (dark panel).
    pub fn graphite() -> Self {
        let c = |r, g, b| Color32::from_rgb(r, g, b);
        let a = |r, g, b, a| Color32::from_rgba_unmultiplied(r, g, b, a);
        Skin {
            dark: true,
            bar_top: c(78, 80, 85),
            bar_bottom: c(38, 39, 43),
            bar_highlight: a(255, 255, 255, 60),
            bar_edge: c(10, 10, 12),
            control_top: c(92, 94, 99),
            control_bottom: c(52, 53, 58),
            control_border: c(18, 18, 21),
            control_text: c(232, 233, 236),
            control_emboss: a(0, 0, 0, 160),
            pressed_top: c(36, 37, 41),
            pressed_bottom: c(62, 64, 69),
            selected_top: c(28, 29, 32),
            selected_bottom: c(50, 52, 56),
            selected_text: c(255, 255, 255),
            selected_emboss: a(0, 0, 0, 180),
            field_background: c(36, 37, 40),
            field_border: c(14, 14, 16),
            field_text: c(236, 236, 238),
            field_placeholder: c(130, 131, 136),
            page_top: c(58, 59, 63),
            page_bottom: c(46, 47, 51),
            page_text: c(232, 232, 235),
            page_secondary: c(160, 161, 166),
            stage: c(14, 14, 16),
        }
    }

    /// The default for a light or dark interface, until the host says otherwise.
    pub fn for_dark(dark: bool) -> Self {
        if dark { Self::graphite() } else { Self::aluminium() }
    }

    /// The skin from the host: [`SKIN_COLORS`] RGBA colours in the field order above (from
    /// `bar_top`), and whether it is the dark one. Too few bytes give the default.
    pub fn from_rgba(bytes: &[u8], dark: bool) -> Self {
        let mut skin = Self::for_dark(dark);
        if bytes.len() < SKIN_COLORS * 4 {
            return skin;
        }
        let col = |i: usize| rgba([bytes[i * 4], bytes[i * 4 + 1], bytes[i * 4 + 2], bytes[i * 4 + 3]]);
        let fields: [&mut Color32; SKIN_COLORS] = [
            &mut skin.bar_top,
            &mut skin.bar_bottom,
            &mut skin.bar_highlight,
            &mut skin.bar_edge,
            &mut skin.control_top,
            &mut skin.control_bottom,
            &mut skin.control_border,
            &mut skin.control_text,
            &mut skin.control_emboss,
            &mut skin.pressed_top,
            &mut skin.pressed_bottom,
            &mut skin.selected_top,
            &mut skin.selected_bottom,
            &mut skin.selected_text,
            &mut skin.selected_emboss,
            &mut skin.field_background,
            &mut skin.field_border,
            &mut skin.field_text,
            &mut skin.field_placeholder,
            &mut skin.page_top,
            &mut skin.page_bottom,
            &mut skin.page_text,
            &mut skin.page_secondary,
            &mut skin.stage,
        ];
        for (i, f) in fields.into_iter().enumerate() {
            *f = col(i);
        }
        skin.dark = dark;
        skin
    }
}

/// Sizes and fonts of the touch layout, in egui points.
#[derive(Clone, Debug, PartialEq)]
pub struct Metrics {
    /// The smallest target a finger hits reliably (`TargetSize()`).
    pub target: f32,
    /// The visible height of a control inside a bar (`ControlHeight()`).
    pub control: f32,
    /// The interface text size (the system's plain font).
    pub text: f32,
    /// The family of bold text (titles, buttons).
    pub bold: FontFamily,
}

impl Metrics {
    /// From the kit's target size in points; text and control heights follow it as the kit's
    /// do (target = font × 3.75, control = font × 2.6).
    pub fn new(target: f32, bold: FontFamily) -> Self {
        let target = target.clamp(24.0, 160.0);
        let text = (target / 3.75).max(9.0);
        Metrics { target, control: (text * 2.6).round(), text, bold }
    }

    /// The window is a phone's (one column, bottom bar): narrower than eighteen targets (810
    /// pixels at the default font).
    /// A 720 px portrait screen at the default 12 pt font is 16 targets wide and still a phone;
    /// a 1024 px one is a tablet.
    pub fn is_phone(&self, width: f32) -> bool {
        width < self.target * 18.0
    }

    pub fn font(&self, scale: f32) -> FontId {
        FontId::proportional((self.text * scale).round())
    }

    pub fn bold_font(&self, scale: f32) -> FontId {
        FontId::new((self.text * scale).round(), self.bold.clone())
    }

    /// The height of a bar: a target plus a little metal above and below.
    pub fn bar(&self) -> f32 {
        (self.target * 1.12).round()
    }
}

/// A vertical gradient filling a rounded rectangle (anti-aliased by its outline, drawn after).
pub fn gradient(painter: &egui::Painter, rect: Rect, radius: f32, top: Color32, bottom: Color32) {
    gradient_polygon(painter, &rounded_outline(rect, radius), rect.y_range(), top, bottom);
}

/// A vertical gradient (`top` at `ys.min`, `bottom` at `ys.max`) filling a convex polygon.
pub fn gradient_polygon(painter: &egui::Painter, points: &[Pos2], ys: egui::Rangef, top: Color32, bottom: Color32) {
    if points.len() < 3 {
        return;
    }
    let mut mesh = epaint::Mesh::default();
    let h = ys.span().max(1.0);
    let colour = |p: Pos2| lerp(top, bottom, (p.y - ys.min) / h);
    let centre = points.iter().fold(egui::Vec2::ZERO, |a, p| a + p.to_vec2()) / points.len() as f32;
    let centre = centre.to_pos2();
    mesh.colored_vertex(centre, colour(centre));
    for p in points {
        mesh.colored_vertex(*p, colour(*p));
    }
    let n = points.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    painter.add(Shape::mesh(mesh));
}

/// The back button's outline: pointed on the left, rounded on the right.
fn back_outline(plate: Rect, point: f32, r: f32) -> Vec<Pos2> {
    let mut v = vec![pos2(plate.min.x, plate.center().y), pos2(plate.min.x + point, plate.min.y)];
    // The rounded corners on the right, from the top edge round to the bottom edge.
    for (cy, start) in [(plate.min.y + r, -90.0_f32), (plate.max.y - r, 0.0)] {
        for k in 0..=8 {
            let a = (start + 90.0 * k as f32 / 8.0).to_radians();
            v.push(pos2(plate.max.x - r + r * a.cos(), cy + r * a.sin()));
        }
    }
    v.push(pos2(plate.min.x + point, plate.max.y));
    v
}

fn rounded_outline(rect: Rect, radius: f32) -> Vec<Pos2> {
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    if r < 0.5 {
        return vec![rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()];
    }
    let mut v = Vec::with_capacity(40);
    let corners = [
        (pos2(rect.max.x - r, rect.min.y + r), -90.0_f32),
        (pos2(rect.max.x - r, rect.max.y - r), 0.0),
        (pos2(rect.min.x + r, rect.max.y - r), 90.0),
        (pos2(rect.min.x + r, rect.min.y + r), 180.0),
    ];
    for (c, start) in corners {
        for k in 0..=8 {
            let a = (start + 90.0 * k as f32 / 8.0).to_radians();
            v.push(pos2(c.x + r * a.cos(), c.y + r * a.sin()));
        }
    }
    v
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
}

/// Text cut into the material: the emboss one point below it.
pub fn engraved(painter: &egui::Painter, pos: Pos2, align: Align2, text: &str, font: FontId, color: Color32, emboss: Color32) {
    painter.text(pos + vec2(0.0, 1.0), align, text, font.clone(), emboss);
    painter.text(pos, align, text, font, color);
}

/// Which edge of the window a bar is on; its dark edge faces the content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
}

/// Brushed metal across `rect`, as `BMobileKit::MetalBar`.
pub fn bar(painter: &egui::Painter, rect: Rect, edge: Edge, skin: &Skin) {
    gradient(painter, rect, 0.0, skin.bar_top, skin.bar_bottom);
    // A few faint brush strokes.
    let mut y = rect.min.y + 3.0;
    let mut k = 0u32;
    while y < rect.max.y - 2.0 {
        let a = if k % 3 == 0 { 10 } else { 5 };
        painter.hline(rect.x_range(), y, Stroke::new(1.0, Color32::from_white_alpha(a)));
        y += 3.0;
        k += 1;
    }
    let (light, dark) = match edge {
        Edge::Top => (rect.min.y + 0.5, rect.max.y - 0.5),
        Edge::Bottom => (rect.min.y + 1.5, rect.min.y + 0.5),
    };
    painter.hline(rect.x_range(), light, Stroke::new(1.0, skin.bar_highlight));
    painter.hline(rect.x_range(), dark, Stroke::new(1.0, skin.bar_edge));
}

/// The vector glyphs the touch layouts use (after `BMobileKit::Glyph`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Undo,
    Redo,
    Play,
    More,
    Add,
    Action,
    Grid,
    Close,
    Search,
    ZoomIn,
    ZoomOut,
    Brush,
    Layers,
    Info,
    Pages,
    Chevron,
    Check,
    Folder,
    Pen,
    Back,
}

/// Draws `glyph` in `rect` (a square works best).
pub fn glyph(painter: &egui::Painter, rect: Rect, g: Glyph, color: Color32) {
    let s = rect.width().min(rect.height());
    let c = rect.center();
    let w = (s * 0.09).max(1.5);
    let st = Stroke::new(w, color);
    let p = |x: f32, y: f32| pos2(c.x + x * s, c.y + y * s);
    let line = |pts: Vec<Pos2>| {
        painter.add(Shape::line(pts, st));
    };
    match g {
        Glyph::Undo | Glyph::Redo => {
            // A hook: the arrow along the top, the curve down the right side (mirrored for Redo).
            let fx = if g == Glyph::Redo { -1.0 } else { 1.0 };
            let q = |x: f32, y: f32| p(x * fx, y);
            let mut path = vec![q(-0.3, -0.12), q(0.04, -0.12)];
            path.extend((0..=12).map(|k| {
                let a = (-90.0 + 180.0 * k as f32 / 12.0_f32).to_radians();
                q(0.04 + 0.18 * a.cos(), 0.06 + 0.18 * a.sin())
            }));
            path.push(q(-0.16, 0.24));
            line(path);
            line(vec![q(-0.17, -0.25), q(-0.3, -0.12), q(-0.17, 0.01)]);
        }
        Glyph::Play => {
            painter.add(Shape::convex_polygon(vec![p(-0.22, -0.3), p(0.3, 0.0), p(-0.22, 0.3)], color, Stroke::NONE));
        }
        Glyph::More => {
            for x in [-0.25, 0.0, 0.25] {
                painter.circle_filled(p(x, 0.0), s * 0.065, color);
            }
        }
        Glyph::Add | Glyph::ZoomIn | Glyph::ZoomOut => {
            let r = if g == Glyph::Add { 0.3 } else { 0.22 };
            painter.line_segment([p(-r, 0.0), p(r, 0.0)], st);
            if g != Glyph::ZoomOut {
                painter.line_segment([p(0.0, -r), p(0.0, r)], st);
            }
            if g != Glyph::Add {
                painter.circle_stroke(c, s * 0.38, Stroke::new(w * 0.8, color));
            }
        }
        Glyph::Action => {
            line(vec![p(-0.12, -0.12), p(-0.28, -0.12), p(-0.28, 0.34), p(0.28, 0.34), p(0.28, -0.12), p(0.12, -0.12)]);
            line(vec![p(0.0, 0.14), p(0.0, -0.38)]);
            line(vec![p(-0.13, -0.25), p(0.0, -0.38), p(0.13, -0.25)]);
        }
        Glyph::Pages => {
            // A window with a sidebar of page thumbnails down its left.
            painter.rect_stroke(Rect::from_two_pos(p(-0.34, -0.27), p(0.34, 0.27)), 2.0, Stroke::new(w * 0.8, color), StrokeKind::Middle);
            painter.line_segment([p(-0.1, -0.27), p(-0.1, 0.27)], Stroke::new(w * 0.8, color));
            for y in [-0.13, 0.0, 0.13] {
                painter.line_segment([p(-0.26, y), p(-0.18, y)], Stroke::new(w * 0.8, color));
            }
        }
        Glyph::Grid => {
            let k = 0.3;
            let g2 = 0.04;
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let r = Rect::from_two_pos(p(x * g2, y * g2), p(x * k, y * k * 0.8));
                painter.rect_stroke(r, 1.0, Stroke::new(w * 0.8, color), StrokeKind::Middle);
            }
        }
        Glyph::Close => {
            painter.line_segment([p(-0.22, -0.22), p(0.22, 0.22)], st);
            painter.line_segment([p(0.22, -0.22), p(-0.22, 0.22)], st);
        }
        Glyph::Search => {
            painter.circle_stroke(p(-0.06, -0.06), s * 0.2, st);
            painter.line_segment([p(0.09, 0.09), p(0.3, 0.3)], Stroke::new(w * 1.4, color));
        }
        Glyph::Brush => {
            painter.line_segment([p(0.28, -0.3), p(-0.05, 0.08)], Stroke::new(w * 1.3, color));
            painter.add(Shape::convex_polygon(vec![p(-0.05, 0.02), p(0.02, 0.1), p(-0.12, 0.32), p(-0.3, 0.32), p(-0.2, 0.12)], color, Stroke::NONE));
        }
        Glyph::Layers => {
            for dy in [-0.16, 0.0, 0.16] {
                line(vec![p(-0.3, dy), p(0.0, dy - 0.12), p(0.3, dy), p(0.0, dy + 0.12), p(-0.3, dy)]);
            }
        }
        Glyph::Info => {
            painter.circle_stroke(c, s * 0.34, st);
            painter.circle_filled(p(0.0, -0.15), s * 0.05, color);
            painter.line_segment([p(0.0, -0.04), p(0.0, 0.2)], st);
        }
        Glyph::Chevron => line(vec![p(-0.08, -0.2), p(0.12, 0.0), p(-0.08, 0.2)]),
        Glyph::Back => line(vec![p(0.08, -0.2), p(-0.12, 0.0), p(0.08, 0.2)]),
        Glyph::Check => line(vec![p(-0.24, 0.0), p(-0.06, 0.18), p(0.26, -0.2)]),
        Glyph::Folder => {
            line(vec![p(-0.32, 0.26), p(-0.32, -0.22), p(-0.1, -0.22), p(-0.04, -0.14), p(0.32, -0.14), p(0.32, 0.26), p(-0.32, 0.26)]);
        }
        Glyph::Pen => {
            line(vec![p(-0.26, 0.3), p(-0.3, 0.3), p(-0.3, 0.26), p(0.18, -0.22), p(0.26, -0.14), p(-0.22, 0.34)]);
        }
    }
}

/// How a bar button looks (`BMobileKit::MetalButton` shapes).
#[derive(Clone, Debug, PartialEq)]
pub enum Button<'a> {
    /// A rounded plate with a label.
    Rounded(&'a str),
    /// The back button, pointed on the left, labelled with the page it returns to.
    Back(&'a str),
    /// A glyph cut into the bar, no plate (`B_PLAIN_BUTTON`); `highlighted` keeps it lit.
    Plain(Glyph, bool),
    /// A rounded plate in the selected (dark) colours, for the bar's main action (Done, Play).
    Prominent(&'a str),
}

/// The width a bar button takes.
pub fn button_width(ui: &Ui, m: &Metrics, b: &Button<'_>) -> f32 {
    let text = |s: &str| ui.fonts_mut(|f| f.layout_no_wrap(s.to_owned(), m.bold_font(0.95), Color32::WHITE).size().x);
    match b {
        Button::Rounded(s) | Button::Prominent(s) => (text(s) + m.text * 1.8).max(m.target * 1.2),
        Button::Back(s) => (text(s) + m.text * 2.2).max(m.target * 1.4),
        Button::Plain(..) => m.target,
    }
}

/// A bar button in `rect` (its touch area; the plate is [`Metrics::control`] high in its middle).
pub fn button(ui: &mut Ui, id: egui::Id, rect: Rect, m: &Metrics, skin: &Skin, b: &Button<'_>) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    let label = match b {
        Button::Rounded(s) | Button::Back(s) | Button::Prominent(s) => s.to_string(),
        Button::Plain(g, _) => format!("{g:?}"),
    };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let down = resp.is_pointer_button_down_on();
    let p = ui.painter();
    let plate = Rect::from_center_size(rect.center(), vec2(rect.width() - 4.0, m.control.min(rect.height())));
    match b {
        Button::Plain(g, lit) => {
            let lit = *lit || down;
            let gr = Rect::from_center_size(rect.center(), vec2(m.control * 0.9, m.control * 0.9));
            if lit {
                p.circle_filled(rect.center(), m.control * 0.55, Color32::from_white_alpha(if skin.dark { 30 } else { 90 }));
            }
            glyph(p, gr.translate(vec2(0.0, 1.0)), *g, skin.control_emboss);
            glyph(p, gr, *g, if lit { Color32::from_rgb(40, 120, 230) } else { skin.control_text });
        }
        Button::Rounded(s) | Button::Prominent(s) => {
            let prominent = matches!(b, Button::Prominent(_));
            let (top, bottom, text, emboss) = if down {
                (skin.pressed_top, skin.pressed_bottom, skin.control_text, skin.control_emboss)
            } else if prominent {
                (Color32::from_rgb(98, 146, 222), Color32::from_rgb(40, 92, 190), Color32::WHITE, Color32::from_black_alpha(110))
            } else {
                (skin.control_top, skin.control_bottom, skin.control_text, skin.control_emboss)
            };
            let r = m.control * 0.2;
            gradient(p, plate, r, top, bottom);
            p.rect_stroke(plate, r, Stroke::new(1.0, skin.control_border), StrokeKind::Inside);
            engraved(p, plate.center(), Align2::CENTER_CENTER, s, m.bold_font(0.95), text, emboss);
        }
        Button::Back(s) => {
            let (top, bottom) = if down { (skin.pressed_top, skin.pressed_bottom) } else { (skin.control_top, skin.control_bottom) };
            let point = (plate.height() * 0.42).round();
            let r = m.control * 0.18;
            let outline = back_outline(plate.shrink(0.5), point, r);
            gradient_polygon(p, &outline, plate.y_range(), top, bottom);
            p.add(Shape::closed_line(outline, Stroke::new(1.0, skin.control_border)));
            let body = Rect::from_min_max(pos2(plate.min.x + point * 0.8, plate.min.y), plate.max);
            engraved(p, body.center(), Align2::CENTER_CENTER, s, m.bold_font(0.95), skin.control_text, skin.control_emboss);
        }
    }
    resp
}

/// A segmented control (`BMobileKit::SegmentedControl`) filling `rect`: labels or glyphs,
/// `selected` lit. Returns the segment tapped.
pub fn segmented(
    ui: &mut Ui,
    id: egui::Id,
    rect: Rect,
    m: &Metrics,
    skin: &Skin,
    segments: &[Segment<'_>],
    selected: Option<usize>,
) -> Option<usize> {
    if segments.is_empty() {
        return None;
    }
    let plate = Rect::from_center_size(rect.center(), vec2(rect.width(), m.control.min(rect.height())));
    let w = plate.width() / segments.len() as f32;
    let r = m.control * 0.2;
    let p = ui.painter().clone();
    gradient(&p, plate, r, skin.control_top, skin.control_bottom);
    let mut tapped = None;
    for (i, seg) in segments.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(plate.min.x + w * i as f32, plate.min.y), vec2(w, plate.height()));
        let touch = Rect::from_min_max(pos2(cell.min.x, rect.min.y), pos2(cell.max.x, rect.max.y));
        let resp = ui.interact(touch, id.with(i), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected == Some(i), seg.label));
        let on = selected == Some(i);
        let down = resp.is_pointer_button_down_on();
        if on || down {
            let (top, bottom) = if on { (skin.selected_top, skin.selected_bottom) } else { (skin.pressed_top, skin.pressed_bottom) };
            let rr = CornerRadius {
                nw: if i == 0 { r as u8 } else { 0 },
                sw: if i == 0 { r as u8 } else { 0 },
                ne: if i + 1 == segments.len() { r as u8 } else { 0 },
                se: if i + 1 == segments.len() { r as u8 } else { 0 },
            };
            if rr == CornerRadius::ZERO {
                gradient(&p, cell, 0.0, top, bottom);
            } else {
                // Rounded on the outer side only: a square half and a rounded half.
                gradient(&p, cell, r, top, bottom);
                let half = if i == 0 {
                    Rect::from_min_max(pos2(cell.center().x, cell.min.y), cell.max)
                } else {
                    Rect::from_min_max(cell.min, pos2(cell.center().x, cell.max.y))
                };
                gradient(&p, half, 0.0, top, bottom);
            }
        }
        let (text, emboss) = if on { (skin.selected_text, skin.selected_emboss) } else { (skin.control_text, skin.control_emboss) };
        match seg.glyph {
            Some(g) if seg.label.is_empty() || w < m.target * 1.6 => {
                let gr = Rect::from_center_size(cell.center(), vec2(m.control * 0.8, m.control * 0.8));
                glyph(&p, gr.translate(vec2(0.0, 1.0)), g, emboss);
                glyph(&p, gr, g, text);
            }
            Some(g) => {
                let gw = m.control * 0.62;
                let tw = ui.fonts_mut(|f| f.layout_no_wrap(seg.label.to_owned(), m.bold_font(0.9), text).size().x);
                let x0 = cell.center().x - (gw + 4.0 + tw) / 2.0;
                let gr = Rect::from_min_size(pos2(x0, cell.center().y - gw / 2.0), vec2(gw, gw));
                glyph(&p, gr, g, text);
                engraved(&p, pos2(gr.max.x + 4.0, cell.center().y), Align2::LEFT_CENTER, seg.label, m.bold_font(0.9), text, emboss);
            }
            None => engraved(&p, cell.center(), Align2::CENTER_CENTER, seg.label, m.bold_font(0.9), text, emboss),
        }
        if i > 0 {
            p.vline(cell.min.x, plate.y_range(), Stroke::new(1.0, skin.control_border));
        }
        if resp.clicked() {
            tapped = Some(i);
        }
    }
    p.rect_stroke(plate, r, Stroke::new(1.0, skin.control_border), StrokeKind::Inside);
    tapped
}

/// One segment: a label, a glyph or both.
#[derive(Clone, Copy, Debug)]
pub struct Segment<'a> {
    pub label: &'a str,
    pub glyph: Option<Glyph>,
}

impl<'a> Segment<'a> {
    pub fn text(label: &'a str) -> Self {
        Segment { label, glyph: None }
    }
    pub fn glyph(label: &'a str, g: Glyph) -> Self {
        Segment { label, glyph: Some(g) }
    }
}

/// What a bar holds, from the left and from the right, with a title between.
pub struct BarItem<'a> {
    pub id: &'static str,
    pub button: Button<'a>,
}

impl<'a> BarItem<'a> {
    pub fn new(id: &'static str, button: Button<'a>) -> Self {
        BarItem { id, button }
    }
}

/// A metal bar along `rect` with buttons from the left and the right and an engraved title in
/// the middle (`TitleView`). Returns the id of the button tapped.
pub fn title_bar(
    ui: &mut Ui,
    rect: Rect,
    edge: Edge,
    m: &Metrics,
    skin: &Skin,
    title: &str,
    left: &[BarItem<'_>],
    right: &[BarItem<'_>],
) -> Option<&'static str> {
    bar(ui.painter(), rect, edge, skin);
    let pad = (m.text * 0.5).round();
    let mut tapped = None;
    let mut x = rect.min.x + pad;
    for item in left {
        let w = button_width(ui, m, &item.button);
        let r = Rect::from_min_size(pos2(x, rect.min.y), vec2(w, rect.height()));
        if button(ui, ui.scope_id().with(("bar", item.id)), r, m, skin, &item.button).clicked() {
            tapped = Some(item.id);
        }
        x += w + pad * 0.5;
    }
    let left_edge = x;
    let mut x = rect.max.x - pad;
    for item in right {
        let w = button_width(ui, m, &item.button);
        let r = Rect::from_min_size(pos2(x - w, rect.min.y), vec2(w, rect.height()));
        if button(ui, ui.scope_id().with(("bar", item.id)), r, m, skin, &item.button).clicked() {
            tapped = Some(item.id);
        }
        x -= w + pad * 0.5;
    }
    let right_edge = x;
    if !title.is_empty() && right_edge - left_edge > m.target {
        // Centred in the bar when it fits there, else between the buttons; long titles end in …
        let room = right_edge - left_edge - pad * 2.0;
        let font = m.bold_font(1.15);
        let shown = elide(ui, title, &font, room);
        let tw = ui.fonts_mut(|f| f.layout_no_wrap(shown.clone(), font.clone(), Color32::WHITE).size().x);
        let mut cx = rect.center().x;
        if cx - tw / 2.0 < left_edge + pad {
            cx = left_edge + pad + tw / 2.0;
        }
        if cx + tw / 2.0 > right_edge - pad {
            cx = right_edge - pad - tw / 2.0;
        }
        engraved(ui.painter(), pos2(cx, rect.center().y), Align2::CENTER_CENTER, &shown, font, skin.control_text, skin.control_emboss);
    }
    tapped
}

/// `text` shortened with … to fit `width`.
pub fn elide(ui: &Ui, text: &str, font: &FontId, width: f32) -> String {
    let measure = |s: &str| ui.fonts_mut(|f| f.layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE).size().x);
    if measure(text) <= width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let s: String = chars[..mid].iter().collect::<String>() + "…";
        if measure(&s) <= width { lo = mid } else { hi = mid - 1 }
    }
    chars[..lo].iter().collect::<String>() + "…"
}

/// A row of a grouped table (`BMobileKit::TableRow`).
pub struct Row<'a> {
    pub title: &'a str,
    pub detail: Option<&'a str>,
    pub glyph: Option<Glyph>,
    pub accessory: Accessory,
    pub destructive: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accessory {
    None,
    Chevron,
    Check,
    Switch(bool),
}

impl<'a> Row<'a> {
    pub fn new(title: &'a str) -> Self {
        Row { title, detail: None, glyph: None, accessory: Accessory::Chevron, destructive: false }
    }
    pub fn detail(mut self, d: &'a str) -> Self {
        self.detail = Some(d);
        self
    }
    pub fn glyph(mut self, g: Glyph) -> Self {
        self.glyph = Some(g);
        self
    }
    pub fn accessory(mut self, a: Accessory) -> Self {
        self.accessory = a;
        self
    }
}

/// The colours of the grouped table's background and cells, from the egui theme so they follow
/// dark mode.
fn table_colors(ui: &Ui) -> (Color32, Color32, Color32, Color32, Color32) {
    let v = ui.visuals();
    let dark = v.dark_mode;
    let cell = if dark { Color32::from_gray(44) } else { Color32::WHITE };
    let border = if dark { Color32::from_gray(24) } else { Color32::from_gray(200) };
    let text = v.strong_text_color();
    let dim = v.weak_text_color();
    let sel = Color32::from_rgb(40, 110, 225);
    (cell, border, text, dim, sel)
}

/// The background behind grouped tables: pinstripes, as the early iPad's settings.
pub fn table_background(painter: &egui::Painter, rect: Rect, dark: bool) {
    let (a, b) =
        if dark { (Color32::from_gray(28), Color32::from_gray(33)) } else { (Color32::from_rgb(197, 204, 212), Color32::from_rgb(203, 210, 218)) };
    painter.rect_filled(rect, 0.0, a);
    let mut x = rect.min.x + 4.0;
    while x < rect.max.x {
        painter.rect_filled(Rect::from_min_max(pos2(x, rect.min.y), pos2(x + 3.0, rect.max.y)), 0.0, b);
        x += 7.0;
    }
}

/// A section heading above a group of rows.
pub fn table_header(ui: &mut Ui, m: &Metrics, text: &str) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, m.target * 0.75), Sense::hover());
    let dark = ui.visuals().dark_mode;
    let (col, emb) = if dark {
        (Color32::from_gray(170), Color32::from_black_alpha(160))
    } else {
        (Color32::from_rgb(76, 86, 108), Color32::from_white_alpha(200))
    };
    engraved(ui.painter(), pos2(r.min.x + m.text, r.max.y - m.text * 0.5), Align2::LEFT_BOTTOM, text, m.bold_font(1.0), col, emb);
}

/// A group of rows on a rounded white card; returns the index of the row tapped.
pub fn table_group(ui: &mut Ui, id: egui::Id, m: &Metrics, rows: &[Row<'_>]) -> Option<usize> {
    if rows.is_empty() {
        return None;
    }
    let (cell, border, text, dim, sel) = table_colors(ui);
    let w = ui.available_width();
    let row_h = if rows.iter().any(|r| r.detail.is_some()) { (m.target * 1.25).round() } else { m.target };
    let (all, _) = ui.allocate_exact_size(vec2(w, row_h * rows.len() as f32), Sense::hover());
    let radius = (m.text * 0.7).round();
    let p = ui.painter().clone();
    p.rect_filled(all.translate(vec2(0.0, 1.0)), radius, Color32::from_white_alpha(if ui.visuals().dark_mode { 10 } else { 140 }));
    p.rect_filled(all, radius, cell);
    let mut tapped = None;
    for (i, row) in rows.iter().enumerate() {
        let r = Rect::from_min_size(pos2(all.min.x, all.min.y + row_h * i as f32), vec2(w, row_h));
        let resp = ui.interact(r, id.with(i), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, row.title));
        let down = resp.is_pointer_button_down_on();
        let (fg, dfg) = if down {
            (Color32::WHITE, Color32::from_white_alpha(220))
        } else {
            (if row.destructive { Color32::from_rgb(200, 40, 40) } else { text }, dim)
        };
        if down {
            let rr = CornerRadius {
                nw: if i == 0 { radius as u8 } else { 0 },
                ne: if i == 0 { radius as u8 } else { 0 },
                sw: if i + 1 == rows.len() { radius as u8 } else { 0 },
                se: if i + 1 == rows.len() { radius as u8 } else { 0 },
            };
            p.rect_filled(r, rr, sel);
        }
        if i > 0 {
            p.hline(r.x_range(), r.min.y, Stroke::new(1.0, border));
        }
        let mut x = r.min.x + m.text;
        if let Some(g) = row.glyph {
            let gr = Rect::from_min_size(pos2(x, r.center().y - m.control * 0.4), vec2(m.control * 0.8, m.control * 0.8));
            glyph(&p, gr, g, if down { Color32::WHITE } else { Color32::from_rgb(60, 110, 200) });
            x = gr.max.x + m.text * 0.6;
        }
        let acc_w = match row.accessory {
            Accessory::None => 0.0,
            Accessory::Chevron | Accessory::Check => m.target * 0.6,
            Accessory::Switch(_) => m.target * 1.9,
        };
        let room = r.max.x - x - acc_w - m.text;
        if row.destructive {
            p.text(r.center(), Align2::CENTER_CENTER, row.title, m.bold_font(1.0), fg);
        } else if let Some(d) = row.detail {
            let t = elide(ui, row.title, &m.bold_font(1.0), room);
            p.text(pos2(x, r.center().y - m.text * 0.15), Align2::LEFT_BOTTOM, t, m.bold_font(1.0), fg);
            let d = elide(ui, d, &m.font(0.85), room);
            p.text(pos2(x, r.center().y + m.text * 0.15), Align2::LEFT_TOP, d, m.font(0.85), dfg);
        } else {
            let t = elide(ui, row.title, &m.bold_font(1.0), room);
            p.text(pos2(x, r.center().y), Align2::LEFT_CENTER, t, m.bold_font(1.0), fg);
        }
        let ax = r.max.x - m.text * 0.6;
        match row.accessory {
            Accessory::None => {}
            Accessory::Chevron => glyph(
                &p,
                Rect::from_center_size(pos2(ax - m.target * 0.2, r.center().y), vec2(m.text * 1.4, m.text * 1.4)),
                Glyph::Chevron,
                if down { Color32::WHITE } else { dim },
            ),
            Accessory::Check => glyph(
                &p,
                Rect::from_center_size(pos2(ax - m.target * 0.25, r.center().y), vec2(m.text * 1.6, m.text * 1.6)),
                Glyph::Check,
                if down { Color32::WHITE } else { sel },
            ),
            Accessory::Switch(on) => switch(
                &p,
                Rect::from_min_max(pos2(ax - m.target * 1.7, r.center().y - m.control * 0.42), pos2(ax, r.center().y + m.control * 0.42)),
                on,
                m,
            ),
        }
        if resp.clicked() {
            tapped = Some(i);
        }
    }
    p.rect_stroke(all, radius, Stroke::new(1.0, border), StrokeKind::Inside);
    tapped
}

/// The kit's ON/OFF switch.
pub fn switch(p: &egui::Painter, r: Rect, on: bool, m: &Metrics) {
    let rad = r.height() / 2.0;
    if on {
        gradient(p, r, rad, Color32::from_rgb(40, 100, 210), Color32::from_rgb(90, 150, 240));
    } else {
        gradient(p, r, rad, Color32::from_gray(225), Color32::from_gray(250));
    }
    p.rect_stroke(r, rad, Stroke::new(1.0, Color32::from_gray(120)), StrokeKind::Inside);
    let label = if on { "ON" } else { "OFF" };
    let knob_x = if on { r.max.x - rad } else { r.min.x + rad };
    let text_x = if on { r.min.x + (r.width() - rad * 2.0) / 2.0 } else { r.max.x - (r.width() - rad * 2.0) / 2.0 };
    p.text(pos2(text_x, r.center().y), Align2::CENTER_CENTER, label, m.bold_font(0.85), if on { Color32::WHITE } else { Color32::from_gray(110) });
    let knob = Rect::from_center_size(pos2(knob_x, r.center().y), vec2(rad * 2.0, rad * 2.0));
    gradient(p, knob, rad, Color32::from_gray(250), Color32::from_gray(205));
    p.circle_stroke(knob.center(), rad - 0.5, Stroke::new(1.0, Color32::from_gray(140)));
}

/// A sheet over the content: on a phone it rises from the bottom (`rect` is the area it can
/// cover); on a tablet it is a column at the right edge. Draws its frame and title bar with a
/// Done button and returns the area for its contents and whether Done was tapped.
pub fn sheet(ui: &mut Ui, rect: Rect, phone: bool, m: &Metrics, skin: &Skin, title: &str) -> (Rect, bool) {
    let dark = ui.visuals().dark_mode;
    let body_fill = if dark { Color32::from_gray(36) } else { Color32::from_gray(244) };
    let p = ui.painter().clone();
    let frame = rect;
    // A shadow along the edge it rises from.
    if phone {
        for k in 1..=6 {
            p.hline(frame.x_range(), frame.min.y - k as f32, Stroke::new(1.0, Color32::from_black_alpha((60 / k) as u8)));
        }
    } else {
        for k in 1..=6 {
            p.vline(frame.min.x - k as f32, frame.y_range(), Stroke::new(1.0, Color32::from_black_alpha((60 / k) as u8)));
        }
    }
    p.rect_filled(frame, 0.0, body_fill);
    // Swallow touches on the sheet's empty parts so they don't reach what is below.
    let _ = ui.interact(frame, ui.scope_id().with(("sheet-back", title)), Sense::click_and_drag());
    let head = Rect::from_min_size(frame.min, vec2(frame.width(), m.bar()));
    let done = title_bar(ui, head, Edge::Top, m, skin, title, &[], &[BarItem::new("done", Button::Prominent("Done"))]) == Some("done");
    (Rect::from_min_max(pos2(frame.min.x, head.max.y), frame.max), done)
}

/// Spacing for touch inside `ui`: buttons, sliders and fields at least a target high, with room
/// between them.
pub fn touch_spacing(ui: &mut Ui, m: &Metrics) {
    let s = ui.spacing_mut();
    s.interact_size = vec2(m.target, (m.target * 0.8).round());
    s.button_padding = vec2((m.text * 0.8).round(), (m.text * 0.45).round());
    s.item_spacing = vec2((m.text * 0.6).round(), (m.text * 0.5).round());
    s.slider_width = (m.target * 4.0).round();
    s.combo_width = (m.target * 3.0).round();
    s.icon_width = (m.text * 1.4).round();
    s.icon_width_inner = (m.text * 0.8).round();
    s.scroll.bar_width = (m.text * 0.4).max(4.0);
}

/// A large round button drawn on the content (a floating action), e.g. Play over a canvas.
pub fn round_button(ui: &mut Ui, id: egui::Id, center: Pos2, m: &Metrics, skin: &Skin, g: Glyph) -> Response {
    let r = Rect::from_center_size(center, vec2(m.target, m.target));
    let resp = ui.interact(r, id, Sense::click());
    let p = ui.painter();
    let (top, bottom) =
        if resp.is_pointer_button_down_on() { (skin.pressed_top, skin.pressed_bottom) } else { (skin.control_top, skin.control_bottom) };
    p.circle_filled(center + vec2(0.0, 2.0), m.target * 0.46, Color32::from_black_alpha(60));
    gradient(p, r.shrink(m.target * 0.04), m.target, top, bottom);
    p.circle_stroke(center, m.target * 0.46, Stroke::new(1.0, skin.control_border));
    glyph(p, Rect::from_center_size(center, vec2(m.control * 0.8, m.control * 0.8)), g, skin.control_text);
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skin_from_host_bytes() {
        let mut bytes = vec![0u8; SKIN_COLORS * 4];
        bytes[0..4].copy_from_slice(&[1, 2, 3, 255]);
        bytes[(SKIN_COLORS - 1) * 4..].copy_from_slice(&[9, 8, 7, 255]);
        let s = Skin::from_rgba(&bytes, true);
        assert_eq!(s.bar_top, Color32::from_rgb(1, 2, 3));
        assert_eq!(s.stage, Color32::from_rgb(9, 8, 7));
        assert!(s.dark);
        assert_eq!(Skin::from_rgba(&[1, 2], false), Skin::aluminium());
    }

    #[test]
    fn phone_below_eighteen_targets() {
        let m = Metrics::new(45.0, FontFamily::Proportional);
        assert!(m.is_phone(576.0));
        assert!(m.is_phone(720.0));
        assert!(m.is_phone(800.0));
        assert!(!m.is_phone(1024.0));
        assert_eq!(m.control, 31.0);
    }
}
