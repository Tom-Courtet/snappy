//! Aperçu d'une annotation dessiné par egui, pendant qu'on la trace ou la déplace.
//!
//! Le rendu exact (tiny-skia) recalcule toute l'image : trop lent pour suivre la souris
//! sur une capture Retina. Pendant le geste, l'annotation en cours est donc retirée du
//! rendu exact et dessinée ici, de façon approchée ; le rendu exact reprend au
//! relâchement.

use egui::{
    Align2, Color32, CornerRadius, Painter, Pos2, Rect, Shape as EShape, Stroke, StrokeKind, Vec2,
};

use crate::model::{
    Annotation, ArrowStyle, Bounds, Piece, Pt, Rgba, Shape, arrow_points, bend_control,
    step_radius, text_padding,
};
use crate::render;
use crate::ui::theme;

/// Police egui d'un texte : celle choisie dans les options (D14), sinon Outfit
/// comme avant, à la taille qui donne les mêmes lettres que le rendu exact. Une police de l'ordinateur est ajoutée aux polices d'egui la première
/// fois qu'on en a besoin (Outfit derrière elle pour les caractères qui lui manquent) ;
/// en attendant, une image en Outfit.
pub fn text_font(ctx: &egui::Context, style: &crate::model::TextStyle, size: f32) -> egui::FontId {
    use egui::epaint::text::FontData;
    use egui::{FontFamily, FontId};
    use std::collections::HashSet;
    use std::sync::Mutex;

    static ADDED: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    // Même hauteur de lettres que le rendu exact.
    let size = crate::fonts::egui_size(style, size);
    let fallback = theme::strong(size);
    let Some(family) = style.font.family() else {
        return fallback;
    };
    let key = format!("snappy:{family}:{}:{}", style.bold, style.italic);
    let id = FontFamily::Name(key.as_str().into());
    if ctx.fonts(|f| f.definitions().families.contains_key(&id)) {
        return FontId::new(size, id);
    }
    let mut added = ADDED.lock().unwrap_or_else(|e| e.into_inner());
    if added.get_or_insert_with(HashSet::new).insert(key.clone())
        && let Some((data, index)) = crate::fonts::face_data(style.font, style.bold, style.italic)
    {
        let mut defs = ctx.fonts(|f| f.definitions().clone());
        let mut list = vec![key.clone()];
        if let Some(outfit) = defs.families.get(&fallback.family) {
            list.extend(outfit.iter().cloned());
        }
        defs.font_data.insert(
            key,
            std::sync::Arc::new(FontData::from_blob(std::sync::Arc::new(data), index)),
        );
        defs.families.insert(id, list);
        ctx.set_fonts(defs);
        ctx.request_repaint();
    }
    fallback
}

/// Passage des pixels de l'image aux points de l'écran.
#[derive(Debug, Clone, Copy)]
pub struct View {
    /// Coin haut gauche de l'image à l'écran.
    pub origin: Pos2,
    /// Points d'écran par pixel d'image.
    pub scale: f32,
}

impl View {
    pub fn to_screen(self, p: Pt) -> Pos2 {
        self.origin + Vec2::new(p.x, p.y) * self.scale
    }

    pub fn to_image(self, p: Pos2) -> Pt {
        let v = (p - self.origin) / self.scale;
        Pt::new(v.x, v.y)
    }

    pub fn rect(self, b: Bounds) -> Rect {
        Rect::from_min_max(self.to_screen(b.min), self.to_screen(b.max))
    }
}

pub fn color32(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.0, c.1, c.2, c.3)
}

pub fn paint(painter: &Painter, view: View, ann: &Annotation) {
    let color = color32(ann.color);
    let s = view.scale;
    let stroke = Stroke::new((ann.width * s).max(1.0), color);
    let rect = |a: Pt, b: Pt| view.rect(Bounds::from_corners(a, b));
    match &ann.shape {
        Shape::Line { from, to } => {
            painter.line_segment([view.to_screen(*from), view.to_screen(*to)], stroke);
        }
        Shape::Arrow { style, .. } if style.is_dimension() => dimension(painter, view, ann),
        Shape::Arrow {
            from,
            to,
            style,
            bend,
            ..
        } => {
            arrow(painter, view, *from, *to, *style, *bend, ann.width, color);
            arrow_label(painter, view, ann);
        }
        Shape::Rect { a, b, radius } => {
            let r = rect(*a, *b);
            let corner = CornerRadius::same((radius * s).min(255.0) as u8);
            let level = ann.fill_amount();
            if level > 0.0 {
                painter.rect_filled(r, corner, color.gamma_multiply(level));
            } else if level < 0.0 {
                outside_bands(painter, r, color.gamma_multiply(-level));
            }
            painter.rect_stroke(r, corner, stroke, StrokeKind::Middle);
        }
        Shape::Ellipse { a, b } => {
            let r = rect(*a, *b);
            let level = ann.fill_amount();
            let fill = if level > 0.0 {
                color.gamma_multiply(level)
            } else {
                if level < 0.0 {
                    // Aperçu : l'extérieur du cadre (le rendu exact suit l'ellipse).
                    outside_bands(painter, r, color.gamma_multiply(-level));
                }
                Color32::TRANSPARENT
            };
            painter.add(EShape::ellipse_filled(r.center(), r.size() / 2.0, fill));
            painter.add(EShape::ellipse_stroke(r.center(), r.size() / 2.0, stroke));
        }
        Shape::Highlight { a, b } => {
            painter.rect_filled(rect(*a, *b), 0.0, color.gamma_multiply(0.45));
        }
        Shape::Spotlight { a, b } => {
            let r = rect(*a, *b);
            outside_bands(painter, r, Color32::from_black_alpha(150));
        }
        Shape::Pixelate { a, b } | Shape::Blur { a, b } => {
            let r = rect(*a, *b);
            painter.rect_filled(r, 0.0, Color32::from_gray(128).gamma_multiply(0.6));
            painter.rect_stroke(
                r,
                0.0,
                Stroke::new(1.0, theme::TEXT_DIM),
                StrokeKind::Inside,
            );
        }
        Shape::Pen { points } => {
            let pts: Vec<Pos2> = points.iter().map(|p| view.to_screen(*p)).collect();
            painter.add(EShape::line(pts, stroke));
        }
        Shape::Text {
            at,
            text,
            size,
            boxed,
        } => {
            let measure = crate::fonts::styled(&ann.text_style, &render::text_size);
            let shown = ann.shown_text(text, *size, &measure);
            if let Some(turn) = ann.text_turn(render::text_size).filter(|_| ann.is_turned()) {
                // Texte tourné : fond en polygone (sans arrondi), texte tourné.
                let text_color = if *boxed {
                    let corners: Vec<Pos2> =
                        turn.corners().iter().map(|p| view.to_screen(*p)).collect();
                    painter.add(EShape::convex_polygon(corners, color, Stroke::NONE));
                    color32(ann.color.contrast())
                } else {
                    color
                };
                let galley = painter.layout_no_wrap(
                    shown.into_owned(),
                    text_font(painter.ctx(), &ann.text_style, size * s),
                    text_color,
                );
                let (sin, cos) = turn.angle.sin_cos();
                // Coin haut gauche du texte (dans le fond, s'il y en a un), tourné.
                let pad = if *boxed {
                    text_padding(*size)
                } else {
                    (0.0, 0.0)
                };
                let (dx, dy) = (
                    (-turn.width / 2.0 + pad.0) * s,
                    (-turn.height / 2.0 + pad.1) * s,
                );
                let pos = view.to_screen(turn.center)
                    + Vec2::new(dx * cos - dy * sin, dx * sin + dy * cos);
                painter.add(
                    egui::epaint::TextShape::new(pos, galley, text_color).with_angle(turn.angle),
                );
                return;
            }
            let text_color = if *boxed {
                let (w, h) = ann.text_block(text, *size, &measure);
                let (px, py) = text_padding(*size);
                let b = Bounds {
                    min: at.offset(-px, -py),
                    max: at.offset(w + px, h + py),
                };
                painter.rect_filled(
                    view.rect(b),
                    CornerRadius::same((size * 0.3 * s) as u8),
                    color,
                );
                color32(ann.color.contrast())
            } else {
                color
            };
            painter.text(
                view.to_screen(*at),
                Align2::LEFT_TOP,
                &*shown,
                text_font(painter.ctx(), &ann.text_style, size * s),
                text_color,
            );
        }
        Shape::Bubble {
            at,
            text,
            size,
            tail,
        } => {
            use crate::model::StepTail;
            let b = ann
                .bubble_frame(render::text_size)
                .unwrap_or_else(|| crate::model::bubble_box(*at, text, *size, &render::text_size));
            let tail_part = ann.piece(Piece::Pointer);
            if ann.bubble == crate::model::BubbleKind::Tail {
                let tail_color = color32(tail_part.paint(ann.color));
                match ann.bubble_tail {
                    StepTail::Line | StepTail::Arrow => {
                        let w = tail_part.width.unwrap_or((ann.width * 0.6).max(2.0));
                        painter.line_segment(
                            [view.to_screen(b.center()), view.to_screen(*tail)],
                            Stroke::new((w * s).max(1.0), tail_color),
                        );
                    }
                    _ => {
                        let width = tail_part.size.unwrap_or((size * 0.9).min(b.width() / 3.0));
                        // Sans réglage, la pointe suit le fond (opacité comprise).
                        let tail_color = if tail_part.color.is_none() && tail_part.opacity.is_none()
                        {
                            color32(ann.piece(Piece::Body).paint(ann.color))
                        } else {
                            tail_color
                        };
                        pointer(painter, view, b.center(), *tail, width, tail_color);
                    }
                }
            }
            let corner = ann.piece(Piece::Body).radius.unwrap_or(size * 0.45);
            let radius = CornerRadius::same((corner * s).min(255.0) as u8);
            let fill = color32(ann.piece(Piece::Body).paint(ann.color));
            painter.rect_filled(view.rect(b), radius, fill);
            let outline = ann.piece(Piece::Outline);
            let ow = outline.width.unwrap_or(if outline.color.is_some() {
                ann.width.max(2.0)
            } else {
                0.0
            });
            if ow > 0.0 {
                painter.rect_stroke(
                    view.rect(b),
                    radius,
                    Stroke::new(ow * s, color32(outline.paint(ann.color.contrast()))),
                    StrokeKind::Outside,
                );
            }
            let text_color = color32(ann.piece(Piece::Text).paint(ann.color.contrast()));
            painter.text(
                view.to_screen(*at),
                Align2::LEFT_TOP,
                text,
                text_font(painter.ctx(), &ann.text_style, size * s),
                text_color,
            );
        }
        Shape::Step { at, number, tail } => {
            use crate::model::StepTail;
            let (r, number_size) = ann
                .step_metrics(render::text_size)
                .unwrap_or((step_radius(ann.width), step_radius(ann.width) * 1.15));
            let disc = color32(ann.piece(Piece::Body).paint(ann.color));
            let color = color32(ann.piece(Piece::Pointer).paint(ann.color));
            match (ann.step_tail, tail) {
                (StepTail::Pin, _) => pointer(
                    painter,
                    view,
                    *at,
                    crate::model::pin_tip(*at, r),
                    r * 1.5,
                    color,
                ),
                (StepTail::Hidden, _) | (_, None) => {}
                (StepTail::Pointer, Some(t)) => pointer(painter, view, *at, *t, r * 1.1, color),
                (_, Some(t)) => {
                    painter.line_segment(
                        [view.to_screen(*at), view.to_screen(*t)],
                        Stroke::new(((ann.width * 0.6).max(2.0) * s).max(1.0), color),
                    );
                }
            }
            let c = view.to_screen(*at);
            painter.circle_filled(c, r * s, disc);
            let outline = ann.piece(Piece::Outline);
            let ow = outline.width.unwrap_or((r * 0.12).max(1.5));
            if ow > 0.0 {
                let ring = ann.color.contrast();
                let ring = outline.paint(
                    outline
                        .color
                        .unwrap_or(crate::model::Rgba(ring.0, ring.1, ring.2, 200)),
                );
                painter.circle_stroke(c, r * s, Stroke::new(ow * s, color32(ring)));
            }
            painter.text(
                c,
                Align2::CENTER_CENTER,
                crate::model::step_label(*number, ann.step_format),
                theme::strong(number_size * s),
                color32(
                    ann.piece(Piece::Text)
                        .paint(ann.text_color.unwrap_or_else(|| ann.color.contrast())),
                ),
            );
        }
        Shape::Magnifier {
            source,
            radius,
            at,
            zoom,
        } => {
            let thin = Stroke::new((ann.width * s * 0.5).max(1.0), color);
            painter.circle_stroke(view.to_screen(*source), radius * s, thin);
            painter.line_segment([view.to_screen(*source), view.to_screen(*at)], thin);
            let lens = view.to_screen(*at);
            painter.circle_filled(lens, radius * zoom * s, Color32::from_black_alpha(90));
            painter.circle_stroke(lens, radius * zoom * s, stroke);
        }
        // Lot « Aperçus et tampons » : émojis et souris ne sont pas des glyphes de la
        // police d'icônes, ni les dessins (un émoji ne passe jamais par le texte d'egui) :
        // un cadre.
        Shape::Stamp { at, icon, size } if !super::tools::is_icon_glyph(icon) => {
            let b = crate::model::stamp_box(*at, icon, *size, &render::text_size);
            painter.rect_stroke(
                view.rect(b),
                CornerRadius::same((size * s * 0.2).min(255.0) as u8),
                stroke,
                StrokeKind::Middle,
            );
        }
        Shape::Stamp { at, icon, size } => {
            painter.text(
                view.to_screen(*at),
                Align2::CENTER_CENTER,
                icon,
                egui::FontId::new(size * s, egui::FontFamily::Name(theme::ICONS.into())),
                color,
            );
        }
        // --- Lot « Éditeur : annotations »
        Shape::Polygon { points, closed, .. } => {
            let mut pts: Vec<Pos2> = points.iter().map(|p| view.to_screen(*p)).collect();
            if ann.fill_amount() > 0.0 && pts.len() >= 3 {
                painter.add(EShape::convex_polygon(
                    pts.clone(),
                    color.gamma_multiply(0.5),
                    Stroke::NONE,
                ));
            }
            if *closed && let Some(first) = pts.first().copied() {
                pts.push(first);
            }
            painter.add(EShape::line(pts, stroke));
        }
        Shape::Bracket { a, b, side } => {
            // L'accolade elle-même, en petits segments.
            let pts: Vec<Pos2> = render::bracket_points(Bounds::from_corners(*a, *b), *side)
                .into_iter()
                .map(|p| view.to_screen(p))
                .collect();
            if pts.len() >= 2 {
                painter.add(EShape::line(pts, stroke));
            }
        }
        Shape::Image { a, b, .. } => {
            let r = rect(*a, *b);
            painter.rect_filled(r, 0.0, Color32::from_gray(128).gamma_multiply(0.5));
            painter.rect_stroke(
                r,
                0.0,
                Stroke::new(1.0, theme::TEXT_DIM),
                StrokeKind::Inside,
            );
        }
        Shape::Label { at, text, size } => {
            let b = crate::model::label_box(*at, text, *size, &render::text_size);
            painter.rect_stroke(
                view.rect(b),
                CornerRadius::same((size * 0.3 * s).min(255.0) as u8),
                Stroke::new((size * 0.12 * s).max(1.0), color),
                StrokeKind::Middle,
            );
            painter.text(
                view.to_screen(*at),
                Align2::CENTER_CENTER,
                text,
                theme::strong(size * s),
                color,
            );
        }
    }
}

/// Pointe pleine (bulles, pastilles).
fn pointer(painter: &Painter, view: View, from: Pt, to: Pt, width: f32, color: Color32) {
    let len = from.dist(to);
    if len < 1.0 {
        return;
    }
    let (ux, uy) = ((to.x - from.x) / len, (to.y - from.y) / len);
    let half = width / 2.0;
    let pts = [
        Pt::new(from.x - uy * half, from.y + ux * half),
        to,
        Pt::new(from.x + uy * half, from.y - ux * half),
    ];
    let pts = pts.iter().map(|p| view.to_screen(*p)).collect();
    painter.add(EShape::convex_polygon(pts, color, Stroke::NONE));
}

#[allow(clippy::too_many_arguments)]
fn arrow(
    painter: &Painter,
    view: View,
    from: Pt,
    to: Pt,
    style: ArrowStyle,
    bend: Option<Pt>,
    width: f32,
    color: Color32,
) {
    let len = from.dist(to);
    if len < 0.5 {
        return;
    }
    let bend = if style == ArrowStyle::Big { None } else { bend };
    let line_width = if style == ArrowStyle::Big {
        width * 2.2
    } else {
        width
    };
    let pts: Vec<Pos2> = arrow_points(from, to, bend)
        .into_iter()
        .map(|p| view.to_screen(p))
        .collect();
    painter.add(EShape::line(
        pts,
        Stroke::new((line_width * view.scale).max(1.0), color),
    ));
    let control = bend.map(|b| bend_control(from, to, b));
    let head = (width * if style == ArrowStyle::Big { 5.0 } else { 4.0 })
        .max(12.0)
        .min(len * 0.5);
    let tip = |tip: Pt, back: Pt| {
        let d = tip.dist(back).max(1e-3);
        let (ux, uy) = ((tip.x - back.x) / d, (tip.y - back.y) / d);
        let half = head * 0.6;
        let base = Pt::new(tip.x - ux * head, tip.y - uy * head);
        let pts = [
            tip,
            Pt::new(base.x - uy * half, base.y + ux * half),
            Pt::new(base.x + uy * half, base.y - ux * half),
        ];
        let pts = pts.iter().map(|p| view.to_screen(*p)).collect();
        painter.add(EShape::convex_polygon(pts, color, Stroke::NONE));
    };
    match style {
        ArrowStyle::Simple | ArrowStyle::Big => tip(to, control.unwrap_or(from)),
        ArrowStyle::Double => {
            tip(to, control.unwrap_or(from));
            tip(from, control.unwrap_or(to));
        }
        ArrowStyle::Inward | ArrowStyle::Dimension => {}
        ArrowStyle::Connector => {
            let r = (width * 1.4).max(4.0) * view.scale;
            painter.circle_filled(view.to_screen(from), r, color);
            painter.circle_filled(view.to_screen(to), r, color);
        }
    }
}

/// Cote : lignes de rappel à leurs réglages, trait coupé sous le texte, pointes et
/// texte orienté comme la cote (voir `render::draw_dimension`).
fn dimension(painter: &Painter, view: View, ann: &Annotation) {
    let Some((dim, style)) = ann.dimension() else {
        return;
    };
    let (from, to, width) = (dim.from, dim.to, ann.width);
    let color = color32(ann.color);
    let len = from.dist(to);
    if len < 0.5 {
        return;
    }
    for (side, [a, b]) in dim.extensions().into_iter().enumerate() {
        let (lines_color, lines_width, _) = ann.extension_paint(side);
        let thin = Stroke::new((lines_width * view.scale).max(1.0), color32(lines_color));
        painter.line_segment([view.to_screen(a), view.to_screen(b)], thin);
    }
    let gap = ann.label_gap(render::text_size);
    let shaft = Stroke::new((width * view.scale).max(1.0), color);
    let (ux, uy) = ((to.x - from.x) / len, (to.y - from.y) / len);
    let tip = |tip: Pt, (ux, uy): (f32, f32), head: f32| {
        let half = head * 0.6;
        let base = Pt::new(tip.x - ux * head, tip.y - uy * head);
        let pts = [
            tip,
            Pt::new(base.x - uy * half, base.y + ux * half),
            Pt::new(base.x + uy * half, base.y - ux * half),
        ];
        let pts = pts.iter().map(|p| view.to_screen(*p)).collect();
        painter.add(EShape::convex_polygon(pts, color, Stroke::NONE));
    };
    let (line, head, dirs) = if style == ArrowStyle::Dimension {
        // Comme une double pointe, toujours droite.
        let head = (width * 4.0).max(12.0).min(len * 0.5);
        ([from, to], head, [(-ux, -uy), (ux, uy)])
    } else {
        // Cote par l'extérieur : trait prolongé, pointes vers l'intérieur.
        (dim.line(), dim.head, [(ux, uy), (-ux, -uy)])
    };
    for [a, b] in dim.cut(line[0], line[1], gap) {
        painter.line_segment([view.to_screen(a), view.to_screen(b)], shaft);
    }
    tip(from, dirs[0], head);
    tip(to, dirs[1], head);
    arrow_label(painter, view, ann);
}

/// Texte d'une flèche (cote ou non), orienté comme elle.
fn arrow_label(painter: &Painter, view: View, ann: &Annotation) {
    if let (Some(label), Some(b)) = (ann.labelled(), ann.label_box(render::text_size)) {
        let font = text_font(painter.ctx(), &ann.text_style, label.size * view.scale);
        let galley = painter.layout_no_wrap(label.text.clone(), font, color32(ann.label_color()));
        let (hx, hy) = (galley.size().x / 2.0, galley.size().y / 2.0);
        let (sin, cos) = b.angle.sin_cos();
        let pos = view.to_screen(b.center) + Vec2::new(-hx * cos + hy * sin, -hx * sin - hy * cos);
        painter.add(
            egui::epaint::TextShape::new(pos, galley, color32(ann.label_color()))
                .with_angle(b.angle),
        );
    }
}

/// Cadre pointillé autour de l'annotation sélectionnée.
pub fn selection(painter: &Painter, rect: Rect) {
    let r = rect.expand(4.0);
    let stroke = Stroke::new(1.5, theme::ACCENT_2);
    let corners = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    painter.extend(EShape::dashed_line(&corners, stroke, 6.0, 4.0));
}

/// Tout ce qui est autour du rectangle `r` (dans la zone de dessin), de cette
/// couleur : projecteur, remplissage de l'extérieur.
fn outside_bands(painter: &Painter, r: Rect, color: Color32) {
    let all = painter.clip_rect();
    for band in [
        Rect::from_min_max(all.min, Pos2::new(all.max.x, r.min.y)),
        Rect::from_min_max(Pos2::new(all.min.x, r.max.y), all.max),
        Rect::from_min_max(Pos2::new(all.min.x, r.min.y), Pos2::new(r.min.x, r.max.y)),
        Rect::from_min_max(Pos2::new(r.max.x, r.min.y), Pos2::new(all.max.x, r.max.y)),
    ] {
        if band.is_positive() {
            painter.rect_filled(band, 0.0, color);
        }
    }
}

/// Rayon d'une poignée d'édition, en points.
pub const HANDLE_RADIUS: f32 = 5.5;

/// Poignées d'édition de l'annotation sélectionnée.
pub fn handles(painter: &Painter, points: &[Pos2]) {
    for p in points {
        painter.circle_filled(*p, HANDLE_RADIUS, theme::ACCENT_2);
        painter.circle_stroke(*p, HANDLE_RADIUS, Stroke::new(1.5, Color32::BLACK));
    }
}

/// Couleur des poignées de rotation (bleu), distincte des autres poignées.
pub const ROTATION_COLOR: Color32 = Color32::from_rgb(0x0A, 0x84, 0xFF);

/// Poignée de rotation : rond bleu, un peu plus grand, marqué d'une flèche
/// circulaire blanche.
pub fn rotation_handle(painter: &Painter, c: Pos2) {
    let r = HANDLE_RADIUS + 2.5;
    painter.circle_filled(c, r, ROTATION_COLOR);
    painter.circle_stroke(c, r, Stroke::new(1.5, Color32::BLACK));
    // Arc de trois quarts de tour, sens horaire, pointe au bout.
    let arc = r * 0.55;
    let stroke = Stroke::new(1.6, Color32::WHITE);
    let start = -std::f32::consts::FRAC_PI_2 + 0.5;
    let end = start + std::f32::consts::PI * 1.5;
    let at = |a: f32| c + Vec2::new(a.cos(), a.sin()) * arc;
    let points: Vec<Pos2> = (0..=16)
        .map(|k| at(start + (end - start) * k as f32 / 16.0))
        .collect();
    painter.add(EShape::line(points, stroke));
    // Pointe : tangente à la fin de l'arc (sens horaire).
    let tip = at(end);
    let tangent = Vec2::new(-end.sin(), end.cos());
    let normal = Vec2::new(end.cos(), end.sin());
    let head = r * 0.45;
    painter.line_segment([tip, tip - tangent * head + normal * head * 0.7], stroke);
    painter.line_segment([tip, tip - tangent * head - normal * head * 0.7], stroke);
}

// --- Lot « Éditeur : annotations » -----------------------------------------------------

/// Rectangle de sélection tiré à la souris (outil Sélection, dans le vide).
pub fn marquee(painter: &Painter, rect: Rect) {
    painter.rect_filled(rect, 0.0, theme::ACCENT_2.gamma_multiply(0.08));
    selection(painter, rect.shrink(4.0));
}
