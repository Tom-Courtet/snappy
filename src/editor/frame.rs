//! Poignées de cadre et « Options de dessin » (demandés après essai, d'après
//! Screenpresso) : la forme sélectionnée a 8 carrés noirs pour l'étirer, et un carré
//! orange en haut à droite ouvre ses options. Ce carré est aussi le coin haut droit
//! du cadre : un glisser l'étire, un clic ouvre les options.
//!
//! Les poignées de cadre passent par `Drag::Handle`, numérotées à partir de
//! [`FIRST`] pour ne pas se confondre avec les poignées propres aux formes (bouts des
//! flèches, pointes…), qui restent là où il n'y a pas de cadre.

use egui::{Color32, CursorIcon, Pos2, Rect, RichText, Stroke, StrokeKind, Ui, vec2};

use super::Editor;
use super::preview::View;
use super::tools::{is_fillable, is_stroked};
use crate::model::{self, Annotation, Bounds, Pt, Shape};
use crate::render;

/// Numéro de la première poignée de cadre dans `Drag::Handle`.
pub(super) const FIRST: usize = 1000;
/// Poignée de cadre qui porte le carré des options (coin haut droit).
const OPTIONS_HANDLE: usize = 2;
/// Côté d'une poignée de cadre, en points d'écran.
const SIDE: f32 = 7.0;
/// Côté du carré des options.
const OPTIONS_SIDE: f32 = 9.0;
/// Rouge orangé du carré des options.
const OPTIONS_COLOR: Color32 = Color32::from_rgb(0xff, 0x55, 0x1e);
/// Marge autour d'une poignée pour l'attraper.
const GRAB: f32 = 4.0;

/// Partie d'une annotation que règle « Options de dessin » : toute la forme, ou un
/// élément d'une cote, qui a chacun son carré.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Part {
    #[default]
    Whole,
    /// La double flèche d'une cote (couleur, épaisseur, trait, pointes…).
    Arrow,
    /// Ligne de rappel d'une cote : 0 au premier bout, 1 au second.
    Extension(usize),
    /// Texte d'une cote.
    Label,
    /// Partie d'une forme composée (D51) : pointe d'une bulle, numéro d'une
    /// pastille, remplissage…
    Piece(model::Piece),
}

impl Part {
    /// Nom de la partie de `ann` (vide : la forme entière, d'un seul tenant).
    fn name(self, ann: &Annotation) -> &'static str {
        match self {
            Self::Whole if ann.piece_list().is_empty() => "",
            Self::Whole => ann.piece_name(None),
            Self::Arrow => "Flèche",
            Self::Extension(0) => "Ligne de rappel 1",
            Self::Extension(_) => "Ligne de rappel 2",
            Self::Label => "Texte",
            Self::Piece(p) => ann.piece_name(Some(p)),
        }
    }
}

/// Curseur au-dessus d'une poignée (`Drag::Handle`).
pub(super) fn cursor(handle: usize) -> CursorIcon {
    match handle.checked_sub(FIRST) {
        Some(0 | 4) => CursorIcon::ResizeNwSe,
        Some(2 | 6) => CursorIcon::ResizeNeSw,
        Some(1 | 5) => CursorIcon::ResizeVertical,
        Some(_) => CursorIcon::ResizeHorizontal,
        None => CursorIcon::Grab,
    }
}

/// Poignée de cadre sous le point d'écran `p` (la plus proche).
pub(super) fn handle_at(frame: Bounds, p: Pos2, view: View) -> Option<usize> {
    model::frame_handles(frame)
        .iter()
        .enumerate()
        .map(|(k, h)| (k, view.to_screen(*h).distance(p)))
        .filter(|(_, d)| *d <= OPTIONS_SIDE / 2.0 + GRAB)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k)
}

impl Editor {
    /// Cadre de l'annotation `i`, si elle est seule sélectionnée et se règle par son
    /// cadre.
    pub(super) fn frame_of(&self, i: usize) -> Option<Bounds> {
        if self.text.is_some() || self.selection().len() > 1 {
            return None;
        }
        self.doc.annotations.get(i)?.frame(render::text_size)
    }

    /// Carré des options de l'annotation sélectionnée, à l'écran.
    fn options_square(&self, view: View) -> Option<(usize, Rect)> {
        let i = self.selected?;
        if self.text.is_some() || self.selection().len() > 1 {
            return None;
        }
        let ann = self.doc.annotations.get(i)?;
        let corner = match self.frame_of(i) {
            Some(frame) => view.to_screen(model::frame_handles(frame)[OPTIONS_HANDLE]),
            // Coin haut droit du cadre pointillé (voir `preview::selection`).
            None => view
                .rect(ann.bounds(render::text_size))
                .expand(4.0)
                .right_top(),
        };
        Some((
            i,
            Rect::from_center_size(corner, vec2(OPTIONS_SIDE, OPTIONS_SIDE)),
        ))
    }

    /// Carrés des options de l'annotation sélectionnée : un seul, ou un par élément
    /// d'une cote (flèche, chaque ligne de rappel, texte), posé à côté de lui.
    fn option_squares(&self, view: View) -> Vec<(usize, Part, Rect)> {
        let Some((i, whole)) = self.options_square(view) else {
            return Vec::new();
        };
        let Some(ann) = self.doc.annotations.get(i) else {
            return Vec::new();
        };
        let square = |c: Pos2| Rect::from_center_size(c, vec2(OPTIONS_SIDE, OPTIONS_SIDE));
        let Some((d, style)) = ann.dimension() else {
            // Forme composée : le carré de la forme, puis un par partie.
            let mut out = vec![(i, Part::Whole, whole)];
            for piece in ann.piece_list() {
                if let Some(at) = ann.piece_anchor(piece, render::text_size) {
                    out.push((i, Part::Piece(piece), square(view.to_screen(at))));
                }
            }
            // Texte d'une flèche : son carré, à son coin haut droit (tourné).
            if let Some(b) = ann.label_box(render::text_size) {
                let corner = view.to_screen(b.corners()[1]);
                let center = view.to_screen(b.center);
                let dir = (corner - center).normalized();
                out.push((i, Part::Label, square(corner + dir * OPTIONS_SIDE)));
            }
            return out;
        };
        let (a, b) = (view.to_screen(d.from), view.to_screen(d.to));
        let u = (b - a).normalized();
        if !u.is_finite() || u == egui::Vec2::ZERO {
            return vec![(i, Part::Whole, whole)];
        }
        let n = vec2(-u.y, u.x);
        let off = OPTIONS_SIDE * 1.6;
        // La flèche : au quart du trait, du côté opposé aux lignes de rappel.
        let line = if style == model::ArrowStyle::Inward {
            d.line()
        } else {
            [d.from, d.to]
        };
        let shaft = view.to_screen(line[0].lerp(line[1], 0.25));
        let reach = (view.to_screen(d.middle()) - a.lerp(b, 0.5)).dot(n);
        let away = if reach > 0.0 { -n } else { n };
        let mut out = vec![(i, Part::Arrow, square(shaft + away * off))];
        // Chaque ligne de rappel : en son milieu, vers l'extérieur de la cote.
        for (side, [p, q]) in d.extensions().into_iter().enumerate() {
            let mid = view.to_screen(p.lerp(q, 0.5));
            let out_dir = if side == 0 { -u } else { u };
            out.push((i, Part::Extension(side), square(mid + out_dir * off)));
        }
        // Le texte : à son coin haut droit (tourné).
        if let Some(b) = ann.label_box(render::text_size) {
            let corner = view.to_screen(b.corners()[1]);
            let center = view.to_screen(b.center);
            let dir = (corner - center).normalized();
            out.push((i, Part::Label, square(corner + dir * off * 0.6)));
        }
        out
    }

    /// Étire l'annotation `index` : la poignée de cadre `handle` est en `p`. Le
    /// calcul repart toujours de l'annotation au début du glisser.
    pub(super) fn stretch(&mut self, index: usize, handle: usize, p: Pt, shift: bool) {
        let start = match &self.frame_start {
            Some((j, ann)) if *j == index => ann.clone(),
            _ => {
                let Some(ann) = self.doc.annotations.get(index).cloned() else {
                    return;
                };
                self.frame_start = Some((index, ann.clone()));
                ann
            }
        };
        let Some(from) = start.frame(render::text_size) else {
            return;
        };
        // Texte : le cadre agrandit ou rétrécit le texte (taille de police,
        // proportions gardées ; demande de l'utilisateur). ⇧ règle seulement la
        // largeur : le texte passe à la ligne et garde sa taille.
        let wraps = matches!(start.shape, Shape::Text { .. }) && shift;
        // ⇧ : proportions gardées pour toutes les formes.
        let uniform = !wraps && (shift || start.keeps_ratio());
        let to = model::drag_frame(from, handle, p, uniform);
        let mut ann = start;
        if wraps {
            ann.set_text_width(to);
        } else {
            ann.fit(from, to);
        }
        if let Some(slot) = self.doc.annotations.get_mut(index) {
            *slot = ann;
        }
    }

    /// Clic sur le carré des options : ouvre ou ferme « Options de dessin ». Tout
    /// autre clic sur l'image les ferme. `true` : le clic est traité ici.
    pub(super) fn options_click(&mut self, response: &egui::Response, view: View) -> bool {
        if response.clicked()
            && let Some(p) = response.interact_pointer_pos()
            && let Some((i, part, _)) = self
                .option_squares(view)
                .into_iter()
                .find(|(_, _, square)| square.expand(GRAB).contains(p))
        {
            let open = self.drawing_options == Some(i) && self.drawing_part == part;
            self.drawing_options = (!open).then_some(i);
            self.drawing_part = part;
            return true;
        }
        if response.clicked() || response.drag_started() || response.secondary_clicked() {
            self.drawing_options = None;
        }
        false
    }

    /// Cadre, 8 poignées et carré des options de l'annotation sélectionnée.
    pub(super) fn paint_frame(&self, ctx: &egui::Context, painter: &egui::Painter, view: View) {
        let Some(i) = self.selected else { return };
        if let Some(frame) = self.frame_of(i) {
            let r = view.rect(frame);
            painter.rect_stroke(
                r,
                0.0,
                Stroke::new(1.0, Color32::from_black_alpha(150)),
                StrokeKind::Middle,
            );
            for (k, h) in model::frame_handles(frame).iter().enumerate() {
                if k == OPTIONS_HANDLE {
                    continue;
                }
                let square = Rect::from_center_size(view.to_screen(*h), vec2(SIDE, SIDE));
                painter.rect_filled(square, 0.0, Color32::BLACK);
                painter.rect_stroke(
                    square,
                    0.0,
                    Stroke::new(1.0, Color32::from_white_alpha(200)),
                    StrokeKind::Outside,
                );
            }
        }
        let ann = self.doc.annotations.get(i);
        for (_, part, square) in self.option_squares(view) {
            let open = self.drawing_options.is_some() && self.drawing_part == part;
            let hovered = ctx
                .pointer_hover_pos()
                .is_some_and(|p| square.expand(GRAB).contains(p));
            // Forme à plusieurs parties : le nom de la partie au survol de son carré.
            let name = ann.map_or("", |a| part.name(a));
            if hovered && !name.is_empty() {
                painter.text(
                    square.right_center() + vec2(6.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    name,
                    egui::FontId::proportional(12.0),
                    Color32::WHITE,
                );
            }
            painter.rect_filled(square, 0.0, OPTIONS_COLOR);
            painter.rect_stroke(
                square,
                0.0,
                if open {
                    Stroke::new(1.5, Color32::WHITE)
                } else {
                    Stroke::new(1.0, Color32::BLACK)
                },
                StrokeKind::Outside,
            );
            // Sans cadre, le carré n'est qu'un bouton.
            if self.drag.is_none() && self.frame_of(i).is_none() && hovered {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
        }
    }

    /// Fenêtre « Options de dessin », à côté du carré orange.
    pub(super) fn options_window(&mut self, ctx: &egui::Context, view: View) {
        let Some(i) = self.drawing_options else {
            return;
        };
        let part = self.drawing_part;
        let square = match self
            .option_squares(view)
            .into_iter()
            .find(|(j, p, _)| *j == i && *p == part)
        {
            Some((_, _, square)) => square,
            None => {
                self.drawing_options = None;
                return;
            }
        };
        // La fenêtre suit la forme, sauf pendant qu'on tire un de ses curseurs : la
        // taille qui change déplacerait sinon le curseur sous la souris.
        // Déplacée à la main (glissée par un endroit libre) : elle garde ce décalage
        // tant qu'elle reste ouverte sur la même partie.
        if self.options_offset.0 != Some((i, part)) {
            self.options_offset = (Some((i, part)), egui::Vec2::ZERO);
        }
        let beside = square.right_top() + vec2(10.0, 0.0) + self.options_offset.1;
        let pos = match self.options_pos {
            Some(pos) if self.options_editing => pos,
            _ => beside,
        };
        self.options_pos = Some(pos);
        let area = egui::Area::new(egui::Id::unique("options_de_dessin"))
            .order(egui::Order::Foreground)
            .current_pos(pos)
            .movable(true)
            .constrain(true)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_max_width(460.0);
                    self.options_contents(ui, i);
                });
            });
        let moved = area.response.drag_delta();
        if area.response.dragged() && moved != egui::Vec2::ZERO {
            self.options_offset.1 += moved;
            ctx.request_repaint();
        }
        if area.response.dragged() {
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        } else if area.response.hovered() {
            ctx.set_cursor_icon(CursorIcon::Grab);
        }
        // Un réglage tiré au curseur ne fait qu'un pas d'annulation. Remis à zéro
        // après la fenêtre : à l'image du relâchement, elle n'a pas encore bougé.
        if !ctx.input(|inp| inp.pointer.any_down()) {
            self.options_editing = false;
        }
    }

    fn options_contents(&mut self, ui: &mut Ui, i: usize) {
        let part = self.drawing_part;
        let name = self.doc.annotations.get(i).map_or("", |a| part.name(a));
        ui.horizontal(|ui| {
            let title = if name.is_empty() {
                "Options de dessin".to_owned()
            } else {
                format!("Options de dessin · {name}")
            };
            ui.label(RichText::new(title).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("×").on_hover_text("Fermer").clicked() {
                    self.drawing_options = None;
                }
            });
        });
        ui.separator();
        let Some(ann) = self.doc.annotations.get(i).cloned() else {
            return;
        };
        // Cote : chaque élément a ses options (son carré).
        match part {
            Part::Extension(side) if ann.dimension().is_some() => {
                self.extension_options(ui, i, &ann, side);
                return;
            }
            Part::Label if ann.dimension_label.is_some() => {
                self.label_options(ui, i, &ann);
                return;
            }
            Part::Piece(piece) if ann.piece_list().contains(&piece) => {
                self.piece_options(ui, i, &ann, piece);
                return;
            }
            _ => {}
        }
        egui::Grid::new("options_de_dessin_grille")
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label("Couleur :");
                // Sur une ligne : passée à la ligne, la pipette chevauchait le
                // curseur d'opacité.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    self.color_options(ui);
                });
                ui.end_row();

                let mut pct = (ann.opacity * 100.0).round();
                ui.label("Opacité :");
                if ui
                    .add(
                        egui::Slider::new(&mut pct, 10.0..=100.0)
                            .suffix(" %")
                            .integer(),
                    )
                    .changed()
                {
                    self.style.opacity = pct / 100.0;
                    self.edit_annotation(i, |a| a.opacity = pct / 100.0);
                }
                ui.end_row();

                if is_stroked(&ann.shape) || matches!(ann.shape, Shape::Step { .. }) {
                    let mut width = ann.width.round();
                    ui.label("Épaisseur :");
                    if ui
                        .add(
                            egui::Slider::new(&mut width, 1.0..=40.0)
                                .suffix(" px")
                                .integer(),
                        )
                        .changed()
                    {
                        self.edit_annotation(i, |a| a.width = width);
                        // Gardée par le style courant, donc par un préréglage.
                        self.style.custom_stroke = Some(width / self.density);
                        self.sync_size_seen();
                    }
                    ui.end_row();
                }

                let size = match &ann.shape {
                    Shape::Text { size, .. }
                    | Shape::Bubble { size, .. }
                    | Shape::Label { size, .. } => Some(("Taille du texte :", *size, 6.0..=200.0)),
                    Shape::Stamp { size, .. } => Some(("Taille :", *size, 8.0..=800.0)),
                    _ => None,
                };
                if let Some((label, size, range)) = size {
                    let mut v = size.round();
                    ui.label(label);
                    if ui
                        .add(egui::Slider::new(&mut v, range).suffix(" px").integer())
                        .changed()
                    {
                        self.edit_annotation(i, |a| set_size(a, v));
                        if !matches!(ann.shape, Shape::Stamp { .. }) {
                            self.style.custom_text = Some(v / self.density);
                            self.sync_size_seen();
                        }
                    }
                    ui.end_row();
                }

                if matches!(ann.shape, Shape::Text { .. }) {
                    ui.label("Rotation :");
                    let turned = ann.rotation != 0.0;
                    if let Some(a) = rotation_field(ui, ann.rotation, turned, "Droit") {
                        self.edit_annotation(i, |t| t.rotation = a.unwrap_or(0.0));
                    }
                    ui.end_row();
                }

                if is_fillable(&ann.shape) {
                    let mut v = (ann.fill_amount() * 100.0).round();
                    ui.label("Remplissage :");
                    if ui
                        .add(
                            egui::Slider::new(&mut v, -100.0..=100.0)
                                .suffix(" %")
                                .integer(),
                        )
                        .on_hover_text(
                            "Vers la droite : l'intérieur de la forme. Vers la gauche : \
                             tout l'extérieur.",
                        )
                        .changed()
                    {
                        let level = v / 100.0;
                        self.style.fill_level = level;
                        self.style.fill = level > 0.0;
                        self.edit_annotation(i, |a| {
                            a.fill_level = level;
                            a.fill = level > 0.0;
                        });
                    }
                    ui.end_row();
                }

                self.body_rows(ui, i, &ann);

                if let Shape::Rect { radius, .. } = ann.shape {
                    let mut v = radius.round();
                    ui.label("Coins arrondis :");
                    if ui
                        .add(
                            egui::Slider::new(&mut v, 0.0..=80.0)
                                .suffix(" px")
                                .integer(),
                        )
                        .changed()
                    {
                        self.style.rounded = v > 0.0;
                        self.edit_annotation(i, |a| {
                            if let Shape::Rect { radius, .. } = &mut a.shape {
                                *radius = v;
                            }
                        });
                    }
                    ui.end_row();
                }
            });
        // Les options de la barre pour cette forme (type de trait, plein, ombre…).
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            self.in_drawing_options = true;
            self.shape_options(ui);
            self.extra_options(ui);
            self.in_drawing_options = false;
        });
    }

    /// Ligne de rappel `side` d'une cote : couleur, épaisseur, type de trait, à part
    /// de la flèche et de l'autre ligne (D45). « Comme la flèche » l'y ramène.
    fn extension_options(&mut self, ui: &mut Ui, i: usize, ann: &Annotation, side: usize) {
        use crate::model::LineStyle;
        let (color, width, dash) = ann.extension_paint(side);
        let own = ann.extension_part(side);
        egui::Grid::new(("options_cote_rappel", side))
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label("Couleur :");
                if let Some(c) = part_color(ui, "rappel", color, own.color.is_some()) {
                    self.edit_part(i, |a| a.extension_part_mut(side).color = c);
                }
                ui.end_row();

                let mut w = width.round().max(1.0);
                ui.label("Épaisseur :");
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Slider::new(&mut w, 1.0..=40.0)
                                .suffix(" px")
                                .integer(),
                        )
                        .changed()
                    {
                        self.edit_part(i, |a| a.extension_part_mut(side).width = Some(w));
                    }
                    if own.width.is_some()
                        && ui
                            .small_button("Par défaut")
                            .on_hover_text("Moitié de l'épaisseur de la flèche")
                            .clicked()
                    {
                        self.edit_part(i, |a| a.extension_part_mut(side).width = None);
                    }
                });
                ui.end_row();

                ui.label("Trait :");
                ui.horizontal(|ui| {
                    for (d, label, tip) in [
                        (LineStyle::Solid, "—", "Trait plein"),
                        (LineStyle::Dotted, "···", "Pointillé"),
                        (LineStyle::DashDot, "-·-", "Tiret-point"),
                    ] {
                        if super::bars::choice(ui, dash == d, RichText::new(label))
                            .on_hover_text(tip)
                            .clicked()
                        {
                            self.edit_part(i, |a| a.extension_part_mut(side).dash = Some(d));
                        }
                    }
                });
                ui.end_row();
            });
    }

    /// Texte d'une cote : couleur, taille, rotation, saisie.
    fn label_options(&mut self, ui: &mut Ui, i: usize, ann: &Annotation) {
        let Some(label) = &ann.dimension_label else {
            return;
        };
        egui::Grid::new("options_cote_texte")
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label("Couleur :");
                if let Some(c) = part_color(ui, "texte", ann.label_color(), label.color.is_some()) {
                    self.edit_part(i, |a| {
                        if let Some(l) = &mut a.dimension_label {
                            l.color = c;
                        }
                    });
                }
                ui.end_row();

                let mut v = label.size.round();
                ui.label("Taille du texte :");
                if ui
                    .add(
                        egui::Slider::new(&mut v, 6.0..=200.0)
                            .suffix(" px")
                            .integer(),
                    )
                    .changed()
                {
                    self.edit_part(i, |a| {
                        if let Some(l) = &mut a.dimension_label {
                            l.size = v;
                        }
                    });
                    self.style.custom_text = Some(v / self.density);
                    self.sync_size_seen();
                }
                ui.end_row();

                ui.label("Rotation :");
                let shown = ann
                    .label_box(render::text_size)
                    .map_or(0.0, |b| model::normalize_degrees(b.angle.to_degrees()));
                let custom = label.angle.is_some();
                if let Some(angle) = rotation_field(ui, shown, custom, "Le long de la cote") {
                    self.edit_part(i, |a| {
                        if let Some(l) = &mut a.dimension_label {
                            l.angle = angle;
                        }
                    });
                }
                ui.end_row();

                ui.label("");
                if ui
                    .button("Modifier le texte…")
                    .on_hover_text("Aussi par double-clic sur la cote")
                    .clicked()
                {
                    self.drawing_options = None;
                    self.start_text(Pt::default(), Some(i), super::TextKind::Label);
                }
                ui.end_row();
            });
        // Police, gras, alignement… du texte.
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            self.in_drawing_options = true;
            self.extra_options(ui);
            self.in_drawing_options = false;
        });
    }

    /// Corps d'une forme composée : ce que les options de la forme n'ont pas
    /// (arrondi d'un cadre, épaisseur et trait d'un cadre, trait d'une lentille).
    fn body_rows(&mut self, ui: &mut Ui, i: usize, ann: &Annotation) {
        use model::Piece;
        let body = ann.piece(Piece::Body);
        let corner = match &ann.shape {
            Shape::Bubble { size, .. } if ann.bubble == model::BubbleKind::Simple => {
                Some(size * 0.12)
            }
            Shape::Bubble { size, .. } => Some(size * 0.45),
            Shape::Text {
                size, boxed: true, ..
            }
            | Shape::Label { size, .. } => Some(size * 0.3),
            _ => None,
        };
        if let Some(default) = corner {
            ui.label("Arrondi :");
            if let Some(v) = size_row(ui, body.radius, default, 0.0..=200.0) {
                self.edit_piece(i, Piece::Body, |p| p.radius = v);
            }
            ui.end_row();
        }
        if let Shape::Label { size, .. } = ann.shape {
            ui.label("Cadre :");
            if let Some(v) = size_row(ui, body.width, size * 0.12, 0.0..=40.0) {
                self.edit_piece(i, Piece::Body, |p| p.width = v);
            }
            ui.end_row();
        }
        if matches!(ann.shape, Shape::Label { .. } | Shape::Magnifier { .. }) {
            ui.label("Trait :");
            if let Some(d) = dash_row(ui, body.dash.unwrap_or_default()) {
                self.edit_piece(i, Piece::Body, |p| p.dash = Some(d));
            }
            ui.end_row();
        }
        if matches!(ann.shape, Shape::Bubble { .. } | Shape::Step { .. }) {
            self.box_rows(ui, i, ann);
        }
    }

    /// Bulle et pastille : opacité du remplissage seul, et taille (selon le texte,
    /// ou choisie à la main, aussi par la poignée de taille).
    fn box_rows(&mut self, ui: &mut Ui, i: usize, ann: &Annotation) {
        use model::Piece;
        let body = ann.piece(Piece::Body);
        let mut pct = (body.opacity.unwrap_or(1.0) * 100.0).round();
        ui.label("Remplissage :");
        if ui
            .add(
                egui::Slider::new(&mut pct, 0.0..=100.0)
                    .suffix(" %")
                    .integer(),
            )
            .on_hover_text("Opacité du fond seul (le contour et le texte restent)")
            .changed()
        {
            let v = (pct < 100.0).then_some(pct / 100.0);
            self.edit_piece(i, Piece::Body, |p| p.opacity = v);
        }
        ui.end_row();

        let measure = render::text_size;
        let auto = ann.box_size.is_none();
        ui.label("Taille :");
        ui.horizontal(|ui| {
            if super::bars::choice(ui, auto, RichText::new("Auto"))
                .on_hover_text("Suit le texte")
                .clicked()
                && !auto
            {
                self.edit_part(i, |a| a.box_size = None);
            }
            match &ann.shape {
                Shape::Step { .. } => {
                    let r = ann.step_metrics(measure).map_or(0.0, |m| m.0);
                    let mut d = (2.0 * r).round();
                    if ui
                        .add(
                            egui::DragValue::new(&mut d)
                                .range(8.0..=1000.0)
                                .suffix(" px"),
                        )
                        .on_hover_text("Diamètre")
                        .changed()
                    {
                        self.edit_part(i, |a| a.box_size = Some((d, d)));
                    }
                }
                _ => {
                    if let Some(b) = ann.bubble_frame(measure) {
                        let (mut w, mut h) = (b.width().round(), b.height().round());
                        let wc = ui
                            .add(
                                egui::DragValue::new(&mut w)
                                    .range(8.0..=4000.0)
                                    .suffix(" px"),
                            )
                            .on_hover_text("Largeur (au moins celle du texte)")
                            .changed();
                        ui.label("×");
                        let hc = ui
                            .add(
                                egui::DragValue::new(&mut h)
                                    .range(8.0..=4000.0)
                                    .suffix(" px"),
                            )
                            .on_hover_text("Hauteur (au moins celle du texte)")
                            .changed();
                        if wc || hc {
                            self.edit_part(i, |a| a.box_size = Some((w, h)));
                        }
                    }
                }
            }
        });
        ui.end_row();
    }

    /// Une partie d'une forme composée (D51) : couleur, opacité, et ce qui a du sens
    /// pour elle (largeur d'une pointe, épaisseur et trait d'un lien, taille d'un
    /// texte, niveau d'un remplissage, forme du lien d'une pastille).
    fn piece_options(&mut self, ui: &mut Ui, i: usize, ann: &Annotation, piece: model::Piece) {
        use model::{Piece, StepTail};
        let part = ann.piece(piece);
        let contrast = ann.color.contrast();
        let (default_color, follow, tip) = match (&ann.shape, piece) {
            (Shape::Step { .. }, Piece::Text) => (
                ann.text_color.unwrap_or(contrast),
                "Automatique",
                "Noir ou blanc selon le disque (ou la couleur du numéro choisie)",
            ),
            (Shape::Bubble { .. } | Shape::Text { .. }, Piece::Text) => {
                (contrast, "Automatique", "Noir ou blanc selon le fond")
            }
            (Shape::Bubble { .. } | Shape::Step { .. }, Piece::Outline) => {
                (contrast, "Par défaut", "Noir ou blanc selon le remplissage")
            }
            (Shape::Label { .. }, Piece::Fill) => (
                model::Rgba(255, 255, 255, 150),
                "Par défaut",
                "Blanc translucide",
            ),
            _ => (ann.color, "Comme la forme", "Suit la couleur de la forme"),
        };
        let shown = part.color.unwrap_or(default_color);
        egui::Grid::new(("options_partie", piece))
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label("Couleur :");
                if let Some(c) =
                    part_color_or(ui, "partie", shown, part.color.is_some(), follow, tip)
                {
                    self.edit_piece(i, piece, |p| p.color = c);
                }
                ui.end_row();

                let mut pct = (part.opacity.unwrap_or(1.0) * 100.0).round();
                ui.label("Opacité :");
                if ui
                    .add(
                        egui::Slider::new(&mut pct, 10.0..=100.0)
                            .suffix(" %")
                            .integer(),
                    )
                    .changed()
                {
                    let v = (pct < 100.0).then_some(pct / 100.0);
                    self.edit_piece(i, piece, |p| p.opacity = v);
                }
                ui.end_row();

                match (&ann.shape, piece) {
                    (Shape::Bubble { .. } | Shape::Step { .. }, Piece::Outline) => {
                        let r = ann.step_metrics(render::text_size).map_or(0.0, |m| m.0);
                        let default = match ann.shape {
                            Shape::Step { .. } => (r * 0.12).max(1.5),
                            _ if part.color.is_some() => ann.width.max(2.0),
                            _ => 0.0,
                        };
                        ui.label("Épaisseur :");
                        if let Some(v) = size_row(ui, part.width, default, 0.0..=40.0) {
                            self.edit_piece(i, piece, |p| p.width = v);
                        }
                        ui.end_row();
                        ui.label("");
                        ui.label(
                            RichText::new("0 : pas de contour")
                                .small()
                                .color(crate::ui::theme::TEXT_DIM),
                        );
                        ui.end_row();
                        ui.label("Trait :");
                        if let Some(d) = dash_row(ui, part.dash.unwrap_or_default()) {
                            self.edit_piece(i, piece, |p| p.dash = Some(d));
                        }
                        ui.end_row();
                    }
                    (Shape::Bubble { size, .. }, Piece::Pointer) => {
                        ui.label("Forme :");
                        ui.horizontal(|ui| {
                            for (kind, label) in [
                                (StepTail::Pointer, "Pointe"),
                                (StepTail::Line, "Lien"),
                                (StepTail::Arrow, "Flèche"),
                            ] {
                                if super::bars::choice(
                                    ui,
                                    ann.bubble_tail == kind,
                                    RichText::new(label),
                                )
                                .clicked()
                                {
                                    self.style.bubble_tail = kind;
                                    self.edit_part(i, |a| a.bubble_tail = kind);
                                }
                            }
                        });
                        ui.end_row();
                        match ann.bubble_tail {
                            StepTail::Line | StepTail::Arrow => {
                                ui.label("Épaisseur :");
                                let default = (ann.width * 0.6).max(2.0);
                                if let Some(v) = size_row(ui, part.width, default, 1.0..=40.0) {
                                    self.edit_piece(i, piece, |p| p.width = v);
                                }
                                ui.end_row();
                                ui.label("Trait :");
                                if let Some(d) = dash_row(ui, part.dash.unwrap_or_default()) {
                                    self.edit_piece(i, piece, |p| p.dash = Some(d));
                                }
                                ui.end_row();
                            }
                            _ => {
                                let b = ann.bubble_frame(render::text_size);
                                let default =
                                    (size * 0.9).min(b.map_or(f32::MAX, |b| b.width() / 3.0));
                                ui.label("Largeur :");
                                if let Some(v) = size_row(ui, part.size, default, 2.0..=400.0) {
                                    self.edit_piece(i, piece, |p| p.size = v);
                                }
                                ui.end_row();
                            }
                        }
                    }
                    (Shape::Step { .. }, Piece::Pointer) => {
                        let r = ann.step_metrics(render::text_size).map_or(0.0, |m| m.0);
                        ui.label("Forme :");
                        ui.horizontal(|ui| {
                            for (kind, label) in [
                                (StepTail::Pointer, "Pointe"),
                                (StepTail::Line, "Lien"),
                                (StepTail::Arrow, "Flèche"),
                                (StepTail::Pin, "Épingle"),
                            ] {
                                if super::bars::choice(
                                    ui,
                                    ann.step_tail == kind,
                                    RichText::new(label),
                                )
                                .clicked()
                                {
                                    self.style.step_tail = kind;
                                    self.edit_part(i, |a| a.step_tail = kind);
                                }
                            }
                        });
                        ui.end_row();
                        match ann.step_tail {
                            StepTail::Line | StepTail::Arrow => {
                                ui.label("Épaisseur :");
                                let default = (ann.width * 0.6).max(2.0);
                                if let Some(v) = size_row(ui, part.width, default, 1.0..=40.0) {
                                    self.edit_piece(i, piece, |p| p.width = v);
                                }
                                ui.end_row();
                                ui.label("Trait :");
                                if let Some(d) = dash_row(ui, part.dash.unwrap_or_default()) {
                                    self.edit_piece(i, piece, |p| p.dash = Some(d));
                                }
                                ui.end_row();
                            }
                            kind => {
                                ui.label("Largeur :");
                                let k = if kind == StepTail::Pin { 1.5 } else { 1.1 };
                                if let Some(v) = size_row(ui, part.size, r * k, 2.0..=400.0) {
                                    self.edit_piece(i, piece, |p| p.size = v);
                                }
                                ui.end_row();
                            }
                        }
                    }
                    (Shape::Step { .. }, Piece::Text) => {
                        ui.label("Taille :");
                        let default = ann.step_metrics(render::text_size).map_or(0.0, |m| m.1);
                        if let Some(v) = size_row(ui, part.size, default, 4.0..=400.0) {
                            self.edit_piece(i, piece, |p| p.size = v);
                        }
                        ui.end_row();
                    }
                    (
                        Shape::Bubble { size, .. }
                        | Shape::Text { size, .. }
                        | Shape::Label { size, .. },
                        Piece::Text,
                    ) => {
                        let mut v = size.round();
                        ui.label("Taille du texte :");
                        if ui
                            .add(
                                egui::Slider::new(&mut v, 6.0..=200.0)
                                    .suffix(" px")
                                    .integer(),
                            )
                            .changed()
                        {
                            self.edit_part(i, |a| set_size(a, v));
                            self.style.custom_text = Some(v / self.density);
                            self.sync_size_seen();
                        }
                        ui.end_row();
                    }
                    (
                        Shape::Rect { .. } | Shape::Ellipse { .. } | Shape::Polygon { .. },
                        Piece::Fill,
                    ) => {
                        let mut v = (ann.fill_amount() * 100.0).round();
                        ui.label("Remplissage :");
                        if ui
                            .add(
                                egui::Slider::new(&mut v, -100.0..=100.0)
                                    .suffix(" %")
                                    .integer(),
                            )
                            .on_hover_text(
                                "Vers la droite : l'intérieur de la forme. Vers la gauche : \
                                 tout l'extérieur.",
                            )
                            .changed()
                        {
                            let level = v / 100.0;
                            self.style.fill_level = level;
                            self.style.fill = level > 0.0;
                            self.edit_part(i, |a| {
                                a.fill_level = level;
                                a.fill = level > 0.0;
                            });
                        }
                        ui.end_row();
                    }
                    (_, Piece::Source | Piece::Link) => {
                        ui.label("Épaisseur :");
                        let default = (ann.width * 0.5).max(1.0);
                        if let Some(v) = size_row(ui, part.width, default, 1.0..=40.0) {
                            self.edit_piece(i, piece, |p| p.width = v);
                        }
                        ui.end_row();
                        ui.label("Trait :");
                        if let Some(d) = dash_row(ui, part.dash.unwrap_or_default()) {
                            self.edit_piece(i, piece, |p| p.dash = Some(d));
                        }
                        ui.end_row();
                    }
                    _ => {}
                }
            });
        // Texte d'une bulle ou d'un texte sur fond : police, gras, alignement…
        if piece == Piece::Text && matches!(ann.shape, Shape::Bubble { .. } | Shape::Text { .. }) {
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                self.in_drawing_options = true;
                self.extra_options(ui);
                self.in_drawing_options = false;
            });
        }
    }

    /// Modifie la partie `piece` de l'annotation `i` (le style courant suit).
    fn edit_piece(&mut self, i: usize, piece: model::Piece, f: impl FnOnce(&mut model::PartStyle)) {
        self.edit_part(i, |a| {
            f(a.piece_mut(piece));
            a.tidy_pieces();
        });
    }

    /// Comme [`Self::edit_annotation`], pour un élément d'une cote : le style courant
    /// en garde les réglages (un préréglage enregistre le tout).
    fn edit_part(&mut self, i: usize, f: impl FnOnce(&mut Annotation)) {
        self.edit_annotation(i, f);
        if let Some(ann) = self.doc.annotations.get(i) {
            self.style.adopt_parts(ann);
        }
    }

    /// Modifie l'annotation `i` depuis « Options de dessin ».
    fn edit_annotation(&mut self, i: usize, f: impl FnOnce(&mut Annotation)) {
        if !self.options_editing {
            self.checkpoint();
            self.options_editing = true;
        }
        if let Some(ann) = self.doc.annotations.get_mut(i) {
            f(ann);
        }
        self.changed();
    }
}

/// Taille de police (textes, bulles, tampons texte) ou côté (tampons).
fn set_size(ann: &mut Annotation, v: f32) {
    match &mut ann.shape {
        Shape::Text { size, .. }
        | Shape::Bubble { size, .. }
        | Shape::Label { size, .. }
        | Shape::Stamp { size, .. } => *size = v,
        _ => {}
    }
}

/// Taille d'une partie en pixels : curseur (la valeur par défaut tant qu'elle n'est
/// pas réglée) et « Par défaut ». Rend `Some(Some(v))` pour une valeur choisie,
/// `Some(None)` pour revenir au défaut.
fn size_row(
    ui: &mut Ui,
    own: Option<f32>,
    default: f32,
    range: std::ops::RangeInclusive<f32>,
) -> Option<Option<f32>> {
    let mut out = None;
    ui.horizontal(|ui| {
        let mut v = own.unwrap_or(default).round();
        if ui
            .add(egui::Slider::new(&mut v, range).suffix(" px").integer())
            .changed()
        {
            out = Some(Some(v));
        }
        if own.is_some() && ui.small_button("Par défaut").clicked() {
            out = Some(None);
        }
    });
    out
}

/// Type de trait : plein, pointillé, tiret-point.
fn dash_row(ui: &mut Ui, current: model::LineStyle) -> Option<model::LineStyle> {
    use model::LineStyle;
    let mut out = None;
    ui.horizontal(|ui| {
        for (d, label, tip) in [
            (LineStyle::Solid, "—", "Trait plein"),
            (LineStyle::Dotted, "···", "Pointillé"),
            (LineStyle::DashDot, "-·-", "Tiret-point"),
        ] {
            if super::bars::choice(ui, current == d, RichText::new(label))
                .on_hover_text(tip)
                .clicked()
            {
                out = Some(d);
            }
        }
    });
    out
}

/// Angle en degrés, avec un bouton `reset` qui le ramène à son défaut quand
/// `custom` (texte droit, ou texte de cote le long du trait). Rend `Some(Some(a))`
/// pour un nouvel angle, `Some(None)` pour le défaut.
fn rotation_field(ui: &mut Ui, angle: f32, custom: bool, reset: &str) -> Option<Option<f32>> {
    let mut out = None;
    ui.horizontal(|ui| {
        let mut v = angle.round();
        if ui
            .add(
                egui::DragValue::new(&mut v)
                    .range(-180.0..=180.0)
                    .speed(1.0)
                    .suffix(" °"),
            )
            .on_hover_text(
                "Aussi à la souris : la poignée ronde au-dessus du texte (Maj : par 15°)",
            )
            .changed()
        {
            out = Some(Some(v));
        }
        if custom && ui.small_button(reset).clicked() {
            out = Some(None);
        }
    });
    out
}

/// Couleur d'une partie de cote : palette, couleur libre et « Comme la flèche ».
/// `Some(None)` : suivre la flèche ; `Some(Some(c))` : la couleur `c`.
fn part_color(
    ui: &mut Ui,
    id: &str,
    current: crate::model::Rgba,
    own: bool,
) -> Option<Option<crate::model::Rgba>> {
    part_color_or(
        ui,
        id,
        current,
        own,
        "Comme la flèche",
        "Suit la couleur de la flèche",
    )
}

/// [`part_color`], avec le nom et l'aide du bouton qui rend la couleur par défaut.
fn part_color_or(
    ui: &mut Ui,
    id: &str,
    current: crate::model::Rgba,
    own: bool,
    follow: &str,
    follow_tip: &str,
) -> Option<Option<crate::model::Rgba>> {
    use crate::model::{PALETTE, Rgba};
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (color, name) in PALETTE {
            if super::bars::swatch(ui, color, own && current == color)
                .on_hover_text(name)
                .clicked()
            {
                picked = Some(Some(color));
            }
        }
        let mut c = super::preview::color32(current);
        let before = c;
        ui.push_id(id, |ui| {
            egui::color_picker::color_edit_button_srgba(
                ui,
                &mut c,
                egui::color_picker::Alpha::Opaque,
            )
            .on_hover_text("Autre couleur");
        });
        if c != before {
            picked = Some(Some(Rgba::rgb(c.r(), c.g(), c.b())));
        }
        if super::bars::choice(ui, !own, RichText::new(follow))
            .on_hover_text(follow_tip)
            .clicked()
        {
            picked = Some(None);
        }
    });
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_frame_handle_is_grabbed() {
        let view = View {
            origin: Pos2::ZERO,
            scale: 1.0,
        };
        let frame = Bounds::from_corners(Pt::new(0.0, 0.0), Pt::new(100.0, 50.0));
        assert_eq!(handle_at(frame, Pos2::new(101.0, -1.0), view), Some(2));
        assert_eq!(handle_at(frame, Pos2::new(50.0, 52.0), view), Some(5));
        assert_eq!(handle_at(frame, Pos2::new(50.0, 25.0), view), None);
        assert_eq!(cursor(FIRST + 3), CursorIcon::ResizeHorizontal);
        assert_eq!(cursor(1), CursorIcon::Grab);
    }
}
