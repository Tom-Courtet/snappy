//! Barres de l'éditeur : outils et export (en haut), options du style (en dessous,
//! selon l'outil ou l'annotation sélectionnée), état (en bas).

use std::sync::atomic::{AtomicU32, Ordering};

use egui::{Align, Layout, RichText, Sense, Stroke, Ui, Vec2, vec2};

use super::Editor;
use super::palettes::Anchor;
use super::prefs::Preset;
use super::prefs::ToolbarSide;
use super::preview;
use super::previews::{self, Sample};
use super::tools::{Size, Style, TOOLS, Tool, tool_of};
use crate::history;
use crate::model::{ArrowStyle, PALETTE, Rgba, Shape};
use crate::ui::{icons, keys, theme};

/// Texte d'icône à la taille des barres.
fn icon(s: &str) -> RichText {
    RichText::new(s).size(theme::SIZE_ICON * scale())
}

/// Échelle des barres d'outils et d'options en cours de dessin : 1 pour les barres
/// compactes (la taille d'origine), [`BIG_BARS`] pour les grandes. Posée par
/// [`set_scale`] autour de ces deux barres, à 1 partout ailleurs.
static SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000);

/// Échelle des grandes barres. Moindre sous Windows, où ×1,3 paraissait trop gros
/// (écrans à 100 % ou 125 %, plus denses en points que ceux du Mac).
#[cfg(not(windows))]
pub(super) const BIG_BARS: f32 = 1.3;
/// Échelle des grandes barres. Moindre sous Windows, où ×1,3 paraissait trop gros
/// (écrans à 100 % ou 125 %, plus denses en points que ceux du Mac).
#[cfg(windows)]
pub(super) const BIG_BARS: f32 = 1.1;

pub(super) fn set_scale(k: f32) {
    SCALE.store(k.to_bits(), Ordering::Relaxed);
}

fn scale() -> f32 {
    f32::from_bits(SCALE.load(Ordering::Relaxed))
}

/// Les textes grandissent un peu moins que les icônes et les vignettes.
fn text_scale() -> f32 {
    1.0 + (scale() - 1.0) * 0.6
}

/// Agrandit les textes, boutons et champs d'une barre à l'échelle courante.
fn grow(ui: &mut Ui) {
    let (k, t) = (scale(), text_scale());
    if k == 1.0 {
        return;
    }
    let style = ui.style_mut();
    for font in style.text_styles.values_mut() {
        font.size *= t;
    }
    style.spacing.button_padding *= k;
    style.spacing.interact_size *= k;
    style.spacing.slider_width *= k;
}

/// Taille des vignettes d'options (variantes d'outil, styles de trait).
fn option_tile() -> Vec2 {
    OPTION_TILE * scale()
}

/// Choix sélectionnable : fond lime et texte noir quand il est actif.
pub(super) fn choice(ui: &mut Ui, selected: bool, text: RichText) -> egui::Response {
    let text = if selected {
        text.color(theme::ON_ACCENT_2)
    } else {
        text
    };
    ui.selectable_label(selected, text)
}

/// Icône de l'outil Cote, de côté `size` autour de `c` : deux lignes de rappel et
/// une double flèche entre elles.
fn dimension_icon(painter: &egui::Painter, c: egui::Pos2, size: f32, color: egui::Color32) {
    let h = size * 0.42;
    let w = size * 0.46;
    let stroke = Stroke::new((size / 12.0).max(1.4), color);
    for x in [c.x - w, c.x + w] {
        painter.line_segment([egui::pos2(x, c.y - h), egui::pos2(x, c.y + h)], stroke);
    }
    let (a, b) = (egui::pos2(c.x - w + 1.5, c.y), egui::pos2(c.x + w - 1.5, c.y));
    painter.line_segment([a, b], stroke);
    let head = size * 0.2;
    for (tip, dir) in [(a, 1.0), (b, -1.0)] {
        for dy in [-1.0, 1.0] {
            painter.line_segment(
                [tip, egui::pos2(tip.x + dir * head, tip.y + dy * head * 0.8)],
                stroke,
            );
        }
    }
}

/// Pastille de couleur cliquable.
pub(super) fn swatch(ui: &mut Ui, color: Rgba, selected: bool) -> egui::Response {
    let k = scale();
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(22.0 * k), Sense::click());
    let painter = ui.painter();
    let c = rect.center();
    if selected {
        painter.circle_stroke(c, 10.0 * k, Stroke::new(2.0, theme::ACCENT_2));
    } else if response.hovered() {
        painter.circle_stroke(c, 10.0 * k, Stroke::new(1.0, theme::TEXT_DIM));
    }
    painter.circle_filled(c, 7.0 * k, preview::color32(color));
    painter.circle_stroke(c, 7.0 * k, Stroke::new(1.0, theme::BORDER));
    response
}

impl Editor {
    /// Outil dont on affiche les options : celui de l'annotation sélectionnée,
    /// sinon l'outil courant.
    fn options_tool(&self) -> Tool {
        self.selected
            .and_then(|i| self.doc.annotations.get(i))
            .map_or(self.tool, |a| tool_of(&a.shape))
    }

    pub(super) fn toolbar(&mut self, ui: &mut Ui) {
        if self.toolbar_side == ToolbarSide::Top {
            ui.horizontal(|ui| self.toolbar_items(ui));
        } else {
            // En colonne, sur plusieurs si la fenêtre est trop basse ; au-delà, tout
            // défile.
            let columns = self.toolbar_columns(ui.available_height());
            if columns != self.toolbar_cols {
                self.toolbar_cols = columns;
                ui.ctx().request_repaint();
            }
            // Les lignes en plus de la barre d'options passent par-dessus le haut de
            // la colonne : les outils descendent avec elles (le nombre de colonnes,
            // lui, ne change pas pendant le glissement).
            if self.options_overhang > 0.0 {
                ui.add_space(self.options_overhang);
            }
            egui::ScrollArea::vertical()
                .id_salt("outils")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| self.toolbar_items(ui));
                });
        }
    }

    /// Nombre de colonnes de la barre d'outils posée à gauche ou à droite : une, ou
    /// plus si sa hauteur ne suffit pas pour tous les outils l'un sous l'autre.
    fn toolbar_columns(&self, height: f32) -> usize {
        // Outils, bouton Image et étoile des favoris.
        let rows = TOOLS.len() as f32 + 2.0;
        let needed = rows * (self.tool_cell.y + 3.0) + 30.0;
        ((needed / height.max(1.0)).ceil() as usize).clamp(1, 3)
    }

    /// Largeur de la barre d'outils posée à gauche ou à droite.
    pub(super) fn toolbar_width(&self) -> f32 {
        (self.toolbar_cols as f32 * (self.tool_cell.x + 3.0) + 16.0).round()
    }

    fn tool_button(
        &mut self,
        ui: &mut Ui,
        (tool, glyph, name, key): (Tool, &str, &str, egui::Key),
    ) {
        let side = self.toolbar_side;
        let tip = format!("{name} ({})", key.name());
        let selected = self.tool == tool;
        let response = if glyph.is_empty() {
            // Pas de glyphe (outil Cote) : un bouton de même taille, l'icône
            // dessinée par-dessus.
            let r = choice(ui, selected, icon(icons::RECT).color(egui::Color32::TRANSPARENT));
            let color = if selected {
                theme::ON_ACCENT_2
            } else {
                ui.style().interact_selectable(&r, selected).text_color()
            };
            dimension_icon(ui.painter(), r.rect.center(), theme::SIZE_ICON * scale(), color);
            r
        } else {
            choice(ui, selected, icon(glyph))
        };
        let response = response.on_hover_text(tip);
        self.tool_cell = response.rect.size();
        // Lot « Aperçus et tampons » : un second clic sur l'outil actif ouvre
        // sa palette de préréglages (le panneau des tampons pour le tampon).
        if tool == Tool::Stamp {
            self.stamp_anchor = Anchor::beside(response.rect, side);
        }
        if response.clicked() {
            if self.tool == tool {
                let ctx = ui.ctx().clone();
                let anchor = Anchor::beside(response.rect, side);
                match tool {
                    Tool::Select => {}
                    Tool::Stamp => self.toggle_stamp_panel(&ctx, anchor),
                    _ => self.toggle_palette(&ctx, tool, anchor),
                }
            } else {
                self.set_tool(tool);
            }
        }
    }

    fn toolbar_items(&mut self, ui: &mut Ui) {
        grow(ui);
        if self.toolbar_side == ToolbarSide::Top {
            ui.spacing_mut().item_spacing.x = 3.0;
            for entry in TOOLS {
                self.tool_button(ui, entry);
            }
            ui.separator();
            self.image_button(ui);
            // Favoris : ils défilent dans la place qui reste.
            egui::ScrollArea::horizontal()
                .id_salt("favoris")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal(|ui| self.presets_bar(ui));
                });
            return;
        }
        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
        let columns = self.toolbar_cols;
        egui::Grid::new("outils")
            .spacing([3.0, 3.0])
            .show(ui, |ui| {
                for (n, entry) in TOOLS.into_iter().enumerate() {
                    self.tool_button(ui, entry);
                    if (n + 1) % columns == 0 {
                        ui.end_row();
                    }
                }
            });
        ui.separator();
        self.image_button(ui);
        self.presets_bar(ui);
    }

    /// Dossier, Enregistrer et Copier (dans la barre de titre, à gauche de
    /// « Valider », pour laisser toute la largeur aux outils). À appeler dans une
    /// mise en page de droite à gauche.
    pub(super) fn export_buttons(&mut self, ui: &mut Ui) {
        let copy = egui::Button::new(
            RichText::new(format!("{}  Copier", icons::COPY))
                .size(theme::SIZE_M)
                .color(theme::ON_ACCENT_2),
        )
        .fill(theme::ACCENT_2);
        if ui.add(copy).on_hover_text(keys::cmd(false, "C")).clicked() {
            self.copy();
        }
        if ui
            .button(RichText::new(format!("{}  Enregistrer", icons::SAVE)).size(theme::SIZE_M))
            .on_hover_text(format!(
                "{} : image annotée dans le dossier d'enregistrement",
                keys::cmd(false, "S")
            ))
            .clicked()
        {
            self.save();
        }
        let target = self
            .last_export
            .clone()
            .unwrap_or_else(|| self.path.clone());
        if ui
            .button(icon(icons::FOLDER))
            .on_hover_text(keys::REVEAL)
            .clicked()
        {
            history::reveal(&target);
        }
    }

    /// Barre d'options sur une seule ligne réservée ; les lignes en plus (une forme
    /// sélectionnée, des options longues) passent par-dessus l'image en glissant vers
    /// le bas, au lieu de décaler l'image. `margin` : marge verticale.
    pub(super) fn options_panel(&mut self, ui: &mut Ui, margin: i8) {
        let pad = vec2(12.0, f32::from(margin));
        let reserved = (self.options_row_h + 2.0 * pad.y).max(2.0 * pad.y + 20.0);
        let panel = egui::Panel::top("options")
            .frame(egui::Frame::new().fill(theme::BG))
            .exact_size(reserved)
            .resizable(false)
            .show_separator_line(false)
            .show(ui, |ui| {
                ui.allocate_space(ui.available_size());
            });
        let top = panel.response.rect;
        let ctx = ui.ctx().clone();
        // Glissement : la hauteur montrée rejoint celle du contenu en 0,15 s.
        let full = self.options_full_h.max(top.height());
        let shown = ctx.animate_value_with_time(egui::Id::unique("options_glisse"), full, 0.15);
        self.options_overhang = (shown - top.height()).max(0.0);
        egui::Area::new(egui::Id::unique("barre_options"))
            .fixed_pos(top.min)
            .order(egui::Order::Middle)
            .show(&ctx, |ui| {
                let inner = top.width() - 2.0 * pad.x;
                // La zone n'occupe que la hauteur montrée : l'image reste cliquable
                // dessous. Le contenu est posé dans une sous-zone qui ne compte pas
                // dans la taille de la zone, et coupé à la hauteur montrée (les
                // éléments coupés ne réagissent pas non plus).
                let (shown_rect, _) =
                    ui.allocate_exact_size(vec2(top.width(), shown), Sense::hover());
                let mut content = ui.new_child(egui::UiBuilder::new().max_rect(
                    egui::Rect::from_min_size(shown_rect.min, vec2(top.width(), 4000.0)),
                ));
                content.set_clip_rect(shown_rect.intersect(ui.clip_rect()));
                let frame = egui::Frame::new()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin::symmetric(pad.x as i8, margin))
                    .show(&mut content, |ui| {
                        ui.set_width(inner);
                        self.options_bar(ui)
                    });
                let (first_row, wrapped) = frame.inner;
                let height = frame.response.rect.height();
                self.options_full_h = height;
                // Hauteur réservée : la plus haute ligne seule vue, pour que l'image
                // ne bouge plus au fil des outils et des sélections.
                let row = if wrapped {
                    first_row
                } else {
                    height - 2.0 * pad.y
                };
                if row > self.options_row_h + 0.5 {
                    self.options_row_h = row;
                }
                // Lignes en plus : un liseré les sépare de l'image.
                if shown > top.height() + 1.0 {
                    let y = top.min.y + shown;
                    ui.painter().with_clip_rect(ctx.content_rect()).hline(
                        top.x_range(),
                        y,
                        Stroke::new(1.0, theme::BORDER),
                    );
                }
            });
    }

    /// Contenu de la barre d'options. Rend la hauteur de la première ligne (couleurs
    /// et tailles) et si le contenu passe à la ligne.
    pub(super) fn options_bar(&mut self, ui: &mut Ui) -> (f32, bool) {
        ui.horizontal_wrapped(|ui| {
            grow(ui);
            ui.spacing_mut().item_spacing.x = 4.0;
            let start = ui.cursor().min.y;
            self.color_options(ui);
            ui.separator();
            for (size, label, key) in [
                (Size::S, "S", "1"),
                (Size::M, "M", "2"),
                (Size::L, "L", "3"),
            ] {
                if choice(
                    ui,
                    self.style.size == size && !self.style.has_custom_size(),
                    RichText::new(label).size(theme::SIZE_M * text_scale()),
                )
                .on_hover_text(format!("Épaisseur et taille ({key})"))
                .clicked()
                {
                    self.style.set_size(size);
                    self.force_size = true;
                    self.style_changed();
                }
            }
            let first_bottom = ui.min_rect().max.y;
            ui.separator();
            self.shape_options(ui);
            self.extra_options(ui);
            self.tool_presets_menu(ui);
            ui.separator();
            if ui
                .add_enabled(!self.undo.is_empty(), egui::Button::new(icon(icons::UNDO)))
                .on_hover_text(format!("Annuler ({})", keys::cmd(false, "Z")))
                .clicked()
            {
                self.undo();
            }
            if ui
                .add_enabled(!self.redo.is_empty(), egui::Button::new(icon(icons::REDO)))
                .on_hover_text(format!("Rétablir ({})", keys::cmd(true, "Z")))
                .clicked()
            {
                self.redo();
            }
            if self.selected.is_some() {
                ui.separator();
                self.selection_actions(ui);
                self.multi_actions(ui);
            }
            let first = ui.min_rect().height().min(first_bottom - start);
            (first, ui.cursor().min.y > start + 1.0)
        })
        .inner
    }

    pub(super) fn color_options(&mut self, ui: &mut Ui) {
        for (color, name) in PALETTE {
            if swatch(ui, color, self.style.color == color)
                .on_hover_text(name)
                .clicked()
            {
                self.style.color = color;
                self.style_changed();
            }
        }
        // Couleur personnalisée : sélecteur et code hexadécimal.
        let custom = !PALETTE.iter().any(|(c, _)| *c == self.style.color);
        let mut color = preview::color32(self.style.color);
        let response = ui
            .menu_button(
                RichText::new(icons::PALETTE)
                    .size(theme::SIZE_ICON * scale())
                    .color(if custom { color } else { theme::TEXT }),
                |ui| {
                    ui.set_min_width(220.0);
                    let before = color;
                    egui::color_picker::color_picker_color32(
                        ui,
                        &mut color,
                        egui::color_picker::Alpha::Opaque,
                    );
                    if color != before {
                        self.style.color = Rgba::rgb(color.r(), color.g(), color.b());
                        self.style_changed();
                    }
                    ui.horizontal(|ui| {
                        ui.label("Hexadécimal");
                        let edit = ui.add(
                            egui::TextEdit::singleline(&mut self.hex_input)
                                .desired_width(90.0)
                                .hint_text("#C6FF34"),
                        );
                        // Marqueur de ⌘V (voir `extras.rs`) : jamais dans le champ.
                        self.hex_input.retain(|c| c != super::extras::PASTE_MARKER);
                        if edit.changed()
                            && let Some(c) = Rgba::from_hex(&self.hex_input)
                        {
                            self.style.color = c;
                            let hex = std::mem::take(&mut self.hex_input);
                            self.style_changed();
                            // On garde ce que l'utilisateur tape (minuscules, sans #…).
                            self.hex_input = hex;
                        }
                    });
                },
            )
            .response;
        response.on_hover_text("Couleur personnalisée");
        if choice(ui, self.picking, icon(icons::PIPETTE))
            .on_hover_text("Pipette : prendre une couleur dans l'image (ou Alt+clic)")
            .clicked()
        {
            self.picking = !self.picking;
        }
    }

    /// Options propres à la forme (outil courant ou annotation sélectionnée).
    pub(super) fn shape_options(&mut self, ui: &mut Ui) {
        let tool = self.options_tool();
        let mut changed = false;
        match tool {
            Tool::Arrow => {
                for (style, tip) in [
                    (ArrowStyle::Simple, "Flèche simple"),
                    (ArrowStyle::Double, "Double pointe"),
                    (ArrowStyle::Big, "Grosse flèche"),
                    (ArrowStyle::Connector, "Connecteur (ronds aux bouts)"),
                ] {
                    // Lot « Aperçus et tampons » : la variante rendue.
                    let variant = Style {
                        arrow: style,
                        ..self.style.clone()
                    };
                    if self
                        .variant_tile(ui, Tool::Arrow, &variant, self.style.arrow_kind() == style)
                        .on_hover_text(tip)
                        .clicked()
                    {
                        self.style.arrow = style;
                        changed = true;
                    }
                }
                // Texte sur la flèche : tapé dès la flèche posée, double-clic pour le
                // modifier, poignée du texte pour le déplacer.
                if choice(ui, self.style.arrow_label, icon(icons::TEXT))
                    .on_hover_text(
                        "Flèche avec texte : tapez le texte dès la flèche posée (double-clic \
                         pour le modifier, poignée du texte pour le déplacer)",
                    )
                    .clicked()
                {
                    self.style.arrow_label = !self.style.arrow_label;
                    changed = true;
                }
                ui.label(
                    RichText::new(format!("{} poignée du milieu : courber", icons::CURVE))
                        .color(theme::TEXT_DIM),
                );
            }
            Tool::Dimension => {
                for (style, labelled, tip) in [
                    (
                        ArrowStyle::Dimension,
                        false,
                        "Cote avec lignes de rappel (poignée du milieu : leur longueur)",
                    ),
                    // D44 : la cote posée, on tape son texte ; il se déplace par sa
                    // poignée et se modifie au double-clic.
                    (
                        ArrowStyle::Dimension,
                        true,
                        "Cote avec texte : tapez la mesure dès la cote posée (double-clic \
                         pour la modifier, poignée du texte pour le déplacer)",
                    ),
                    (
                        ArrowStyle::Inward,
                        false,
                        "Cote par l'extérieur, avec lignes de rappel (poignée du milieu : \
                         leur longueur)",
                    ),
                    (
                        ArrowStyle::Inward,
                        true,
                        "Cote par l'extérieur avec texte : tapez la mesure dès la cote posée",
                    ),
                ] {
                    let variant = Style {
                        dimension: style,
                        dim_label: labelled,
                        ..self.style.clone()
                    };
                    let current = self.style.dimension_kind() == style
                        && self.style.dim_label == labelled;
                    if self
                        .variant_tile(ui, Tool::Dimension, &variant, current)
                        .on_hover_text(tip)
                        .clicked()
                    {
                        self.style.dimension = style;
                        self.style.dim_label = labelled;
                        changed = true;
                    }
                }
                ui.label(
                    RichText::new(format!(
                        "{} poignée du milieu : longueur des rappels",
                        icons::CURVE
                    ))
                    .color(theme::TEXT_DIM),
                );
            }
            Tool::Rect | Tool::Ellipse => {
                if tool == Tool::Rect
                    && choice(ui, self.style.rounded, icon(icons::ROUNDED))
                        .on_hover_text("Coins arrondis")
                        .clicked()
                {
                    self.style.rounded = !self.style.rounded;
                    changed = true;
                }
                if choice(ui, self.style.fill, icon(icons::FILL))
                    .on_hover_text("Plein (masquer une zone)")
                    .clicked()
                {
                    self.style.fill = !self.style.fill;
                    // Le bouton « Plein » remet le remplissage à plein ou vide.
                    self.style.fill_level = 0.0;
                    changed = true;
                }
            }
            Tool::Text => {
                if choice(ui, self.style.boxed, icon(icons::FILL))
                    .on_hover_text("Texte sur un fond de la couleur")
                    .clicked()
                {
                    self.style.boxed = !self.style.boxed;
                    changed = true;
                }
            }
            Tool::Magnifier => {
                for zoom in [2.0, 3.0, 4.0] {
                    let selected = (self.style.zoom - zoom).abs() < 0.05;
                    if choice(
                        ui,
                        selected,
                        RichText::new(format!("×{zoom}")).size(theme::SIZE_M * text_scale()),
                    )
                    .on_hover_text("Grossissement")
                    .clicked()
                    {
                        self.style.zoom = zoom;
                        changed = true;
                    }
                }
            }
            Tool::Stamp => {
                // Lot « Aperçus et tampons » : le tampon courant, tel qu'il sera
                // dessiné ; un clic ouvre le panneau des tampons.
                let ctx = ui.ctx().clone();
                let size = vec2(44.0, 28.0) * scale();
                let base = previews::stamp_base(&self.style);
                let stamp = self.style.stamp.clone();
                let tex = self.previews.stamp(&ctx, &stamp, &self.style, base, size);
                let open = self.stamp_panel.is_some();
                let response = previews::tile(ui, Some(tex), None, size, open, theme::SURFACE_HI)
                    .on_hover_text(format!("Choisir le tampon · {}", stamp_label(&stamp)));
                if response.clicked() {
                    self.toggle_stamp_panel(&ctx, Anchor::below(response.rect));
                }
            }
            Tool::Step => {
                ui.label(
                    RichText::new("Glisser : pastille avec une pointe").color(theme::TEXT_DIM),
                );
            }
            Tool::Bubble => {
                ui.label(RichText::new("Poignée : déplacer la pointe").color(theme::TEXT_DIM));
            }
            _ => {}
        }
        let effect = matches!(
            tool,
            Tool::Highlight | Tool::Spotlight | Tool::Blur | Tool::Pixelate
        );
        if !effect
            && choice(ui, self.style.shadow, icon(icons::SHADOW))
                .on_hover_text("Ombre portée")
                .clicked()
        {
            self.style.shadow = !self.style.shadow;
            changed = true;
        }
        if changed {
            self.style_changed();
            // Cote sélectionnée passée à « Cote avec texte » : on tape son texte.
            if let Some(i) = self.selected
                && self
                    .doc
                    .annotations
                    .get(i)
                    .and_then(|a| a.dimension_label.as_ref())
                    .is_some_and(|l| l.text.is_empty())
            {
                self.start_text(crate::model::Pt::default(), Some(i), super::TextKind::Label);
            }
        }
    }

    fn selection_actions(&mut self, ui: &mut Ui) {
        if ui
            .button(icon(icons::DUPLICATE))
            .on_hover_text(format!(
                "Dupliquer ({}, ou Alt+glisser)",
                keys::cmd(false, "D")
            ))
            .clicked()
        {
            self.duplicate_selected();
        }
        if ui
            .button(icon(icons::BRING_FRONT))
            .on_hover_text(format!("Premier plan ({})", keys::cmd(false, "]")))
            .clicked()
        {
            self.reorder_selected(true);
        }
        if ui
            .button(icon(icons::SEND_BACK))
            .on_hover_text(format!("Arrière-plan ({})", keys::cmd(false, "[")))
            .clicked()
        {
            self.reorder_selected(false);
        }
        if ui
            .button(icon(icons::DELETE))
            .on_hover_text(format!("Supprimer ({})", keys::DELETE))
            .clicked()
        {
            self.delete_selected();
        }
    }

    /// Favoris : l'outil et son style en un clic. Clic droit : retirer.
    fn presets_bar(&mut self, ui: &mut Ui) {
        if ui
            .button(icon(icons::STAR))
            .on_hover_text("Garder cet outil et ce style en favori")
            .clicked()
        {
            let preset = Preset {
                tool: self.options_tool(),
                style: self.style.clone(),
            };
            let mut prefs = super::prefs::Prefs {
                presets: std::mem::take(&mut self.presets),
                ..Default::default()
            };
            let added = prefs.add_preset(preset);
            self.presets = prefs.presets;
            self.save_prefs();
            self.say(if added {
                format!("{} Favori ajouté", icons::STAR)
            } else {
                "Déjà dans les favoris".into()
            });
        }
        let mut remove = None;
        for (i, preset) in self.presets.clone().iter().enumerate() {
            // Lot « Aperçus et tampons » : vignette rendue de l'outil à ce style.
            let name = TOOLS
                .iter()
                .find(|t| t.0 == preset.tool)
                .map_or("", |t| t.2);
            let response = self
                .variant_tile(ui, preset.tool, &preset.style, false)
                .on_hover_text(format!("Favori : {name} · clic droit : retirer"));
            if response.clicked() {
                self.set_tool(preset.tool);
                self.style = preset.style.clone();
                self.hex_input = self.style.color.hex();
                self.selected = None;
            }
            if response.secondary_clicked() {
                remove = Some(i);
            }
        }
        if let Some(i) = remove {
            self.presets.remove(i);
            self.save_prefs();
        }
    }

    pub(super) fn status_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let (w, h) = self.base.dimensions();
            ui.label(RichText::new(format!("{w} × {h} px")).color(theme::TEXT_DIM));
            let n = self.doc.annotations.len();
            let plural = if n > 1 { "s" } else { "" };
            ui.label(RichText::new(format!("{n} annotation{plural}")).color(theme::TEXT_DIM));
            if let Some((text, at)) = &self.status {
                if at.elapsed() < super::STATUS_DURATION {
                    ui.label(RichText::new(text).color(theme::ACCENT_2));
                    ui.ctx().request_repaint_after(super::STATUS_DURATION);
                } else {
                    self.status = None;
                }
            } else if self.picking {
                ui.label(
                    RichText::new("Clique dans l'image pour prendre sa couleur")
                        .color(theme::ACCENT_2),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let fit = RichText::new(icons::FIT).size(theme::SIZE_L);
                if ui
                    .selectable_label(self.zoom.is_none(), fit)
                    .on_hover_text(format!("Ajuster ({})", keys::cmd(false, "0")))
                    .clicked()
                {
                    self.zoom = None;
                }
                let actual = self.zoom == Some(1.0 / self.density);
                if ui
                    .selectable_label(actual, "100 %")
                    .on_hover_text(format!("Taille réelle ({})", keys::cmd(false, "1")))
                    .clicked()
                {
                    self.zoom = Some(1.0 / self.density);
                }
                self.zoom_slider(ui);
            });
        });
    }
}

// --- Lot « Éditeur : annotations » : options en plus --------------------------------

/// Nom d'un tampon (infobulle) : jamais un émoji, qui ne passe pas par le texte
/// d'egui.
fn stamp_label(stamp: &str) -> String {
    super::palettes::stamp_name(stamp)
}

/// Lot « Aperçus et tampons » : vignette d'une variante d'option.
const OPTION_TILE: Vec2 = vec2(44.0, 30.0);

/// Petit libellé de choix, à la taille des barres.
fn word(text: &str) -> RichText {
    RichText::new(text).size(theme::SIZE_M * text_scale())
}

impl Editor {
    /// Options ajoutées par ce lot, selon l'outil : type de trait, opacité, extérieur
    /// des formes, style du texte, bulles, pastilles, polygones, accolades.
    pub(super) fn extra_options(&mut self, ui: &mut Ui) {
        use crate::model::{BracketSide, BubbleKind, EndShape, LineStyle, StepFormat, StepTail};
        let tool = self.options_tool();
        let mut changed = false;
        let stroked = matches!(
            tool,
            Tool::Arrow
                | Tool::Dimension
                | Tool::Line
                | Tool::Rect
                | Tool::Ellipse
                | Tool::Pen
                | Tool::Polygon
                | Tool::Bracket
        );
        if stroked {
            for (dash, label, tip) in [
                (LineStyle::Solid, "—", "Trait plein"),
                (LineStyle::Dotted, "···", "Pointillé"),
                (LineStyle::DashDot, "-·-", "Tiret-point"),
            ] {
                let _ = label;
                let variant = Style {
                    dash,
                    ..self.style.clone()
                };
                if self
                    .variant_tile(ui, tool, &variant, self.style.dash == dash)
                    .on_hover_text(tip)
                    .clicked()
                {
                    self.style.dash = dash;
                    changed = true;
                }
            }
        }
        match tool {
            Tool::Rect | Tool::Ellipse => {
                if choice(ui, self.style.dim_outside, icon(icons::SPOTLIGHT))
                    .on_hover_text("Assombrir l'extérieur (projecteur)")
                    .clicked()
                {
                    self.style.dim_outside = !self.style.dim_outside;
                    changed = true;
                }
                if choice(ui, self.style.blur_outside, icon(icons::BLUR))
                    .on_hover_text("Flouter l'extérieur")
                    .clicked()
                {
                    self.style.blur_outside = !self.style.blur_outside;
                    changed = true;
                }
            }
            Tool::Text | Tool::Bubble => {
                let outline = tool == Tool::Text && !self.style.boxed;
                changed |= self.text_style_options(ui, outline);
            }
            // Texte d'une flèche ou d'une cote : police, gras, contour… comme un
            // texte.
            Tool::Arrow if self.style.arrow_label => {
                changed |= self.text_style_options(ui, true);
            }
            Tool::Dimension if self.style.dim_label => {
                changed |= self.text_style_options(ui, true);
            }
            Tool::Step => {
                for (format, label, tip) in [
                    (StepFormat::Number, "1", "1, 2, 3…"),
                    (StepFormat::Letter, "A", "A, B, C…"),
                    (StepFormat::Roman, "i", "i, ii, iii…"),
                ] {
                    let _ = label;
                    let variant = Style {
                        step_format: format,
                        step_tail: StepTail::Hidden,
                        ..self.style.clone()
                    };
                    if self
                        .variant_tile(ui, Tool::Step, &variant, self.style.step_format == format)
                        .on_hover_text(tip)
                        .clicked()
                    {
                        self.style.step_format = format;
                        changed = true;
                    }
                }
                let tails = [
                    (StepTail::Pointer, "Pointe"),
                    (StepTail::Line, "Trait"),
                    (StepTail::Arrow, "Flèche"),
                    (StepTail::Pin, "Épingle"),
                    (StepTail::Hidden, "Sans lien"),
                ];
                let current = tails
                    .iter()
                    .find(|t| t.0 == self.style.step_tail)
                    .map_or("Pointe", |t| t.1);
                let shown: Vec<_> = tails
                    .iter()
                    .map(|(tail, _)| {
                        self.variant_texture(
                            ui,
                            Tool::Step,
                            &Style {
                                step_tail: *tail,
                                ..self.style.clone()
                            },
                        )
                    })
                    .collect();
                egui::ComboBox::from_id_salt("lien_pastille")
                    .selected_text(current)
                    .width(90.0)
                    .show_ui(ui, |ui| {
                        for ((tail, label), (tex, bg)) in tails.into_iter().zip(&shown) {
                            ui.horizontal(|ui| {
                                let selected = self.style.step_tail == tail;
                                let tile = previews::tile(
                                    ui,
                                    Some(*tex),
                                    None,
                                    option_tile(),
                                    selected,
                                    *bg,
                                );
                                if tile.clicked()
                                    | ui.selectable_value(&mut self.style.step_tail, tail, label)
                                        .changed()
                                {
                                    self.style.step_tail = tail;
                                    changed = true;
                                }
                            });
                        }
                    })
                    .response
                    .on_hover_text("Lien vers l'élément désigné (glisser depuis la pastille)");
                let ink = self
                    .style
                    .step_text
                    .unwrap_or_else(|| self.style.color.contrast());
                ui.menu_button(RichText::new("Aa").color(preview::color32(ink)), |ui| {
                    if ui
                        .selectable_label(self.style.step_text.is_none(), "Automatique")
                        .clicked()
                    {
                        self.style.step_text = None;
                        changed = true;
                    }
                    ui.horizontal(|ui| {
                        for (color, name) in PALETTE {
                            if swatch(ui, color, self.style.step_text == Some(color))
                                .on_hover_text(name)
                                .clicked()
                            {
                                self.style.step_text = Some(color);
                                changed = true;
                            }
                        }
                    });
                })
                .response
                .on_hover_text("Couleur du numéro");
                self.step_numbers(ui);
            }
            Tool::Polygon => {
                if choice(ui, self.style.poly_closed, word("Fermé"))
                    .on_hover_text("Forme fermée (ou clic sur le premier point)")
                    .clicked()
                {
                    self.style.poly_closed = !self.style.poly_closed;
                    changed = true;
                }
                if choice(ui, self.style.fill, icon(icons::FILL))
                    .on_hover_text("Plein")
                    .clicked()
                {
                    self.style.fill = !self.style.fill;
                    // Le bouton « Plein » remet le remplissage à plein ou vide.
                    self.style.fill_level = 0.0;
                    changed = true;
                }
                let ends = [
                    (EndShape::Plain, "Aucun"),
                    (EndShape::Arrow, "Flèche"),
                    (EndShape::Round, "Rond"),
                ];
                // Aperçus : une ligne ouverte avec ce bout au départ, ou à la fin.
                let mut shown = Vec::new();
                for start in [true, false] {
                    for (end, _) in ends {
                        let variant = Style {
                            poly_closed: false,
                            poly_start: if start { end } else { EndShape::Plain },
                            poly_end: if start { EndShape::Plain } else { end },
                            ..self.style.clone()
                        };
                        shown.push(self.variant_texture(ui, Tool::Polygon, &variant));
                    }
                }
                for (n, (id, label, value)) in [
                    ("depart_polygone", "Départ", &mut self.style.poly_start),
                    ("fin_polygone", "Fin", &mut self.style.poly_end),
                ]
                .into_iter()
                .enumerate()
                {
                    let current = ends.iter().find(|e| e.0 == *value).map_or("", |e| e.1);
                    egui::ComboBox::from_id_salt(id)
                        .selected_text(format!("{label} : {current}"))
                        .width(110.0)
                        .show_ui(ui, |ui| {
                            for (k, (shape, name)) in ends.into_iter().enumerate() {
                                let (tex, bg) = shown[n * ends.len() + k];
                                ui.horizontal(|ui| {
                                    let tile = previews::tile(
                                        ui,
                                        Some(tex),
                                        None,
                                        option_tile(),
                                        *value == shape,
                                        bg,
                                    );
                                    if tile.clicked()
                                        | ui.selectable_value(value, shape, name).changed()
                                    {
                                        *value = shape;
                                        changed = true;
                                    }
                                });
                            }
                        });
                }
            }
            Tool::Bracket => {
                for (side, label, tip) in [
                    (BracketSide::Left, "{", "Pointe à gauche"),
                    (BracketSide::Right, "}", "Pointe à droite"),
                    (BracketSide::Top, "Haut", "Pointe en haut"),
                    (BracketSide::Bottom, "Bas", "Pointe en bas"),
                ] {
                    let _ = label;
                    let variant = Style {
                        bracket: side,
                        ..self.style.clone()
                    };
                    if self
                        .variant_tile(ui, Tool::Bracket, &variant, self.style.bracket == side)
                        .on_hover_text(tip)
                        .clicked()
                    {
                        self.style.bracket = side;
                        changed = true;
                    }
                }
            }
            _ => {}
        }
        // Bulle : son type, en plus des options du texte.
        if tool == Tool::Bubble {
            for (kind, label, tip) in [
                (BubbleKind::Tail, "Pointe", "Bulle avec pointe"),
                (BubbleKind::NoTail, "Sans pointe", "Bulle sans pointe"),
                (BubbleKind::Simple, "Simple", "Cadre simple"),
            ] {
                let _ = label;
                let variant = Style {
                    bubble: kind,
                    ..self.style.clone()
                };
                if self
                    .variant_tile(ui, Tool::Bubble, &variant, self.style.bubble == kind)
                    .on_hover_text(tip)
                    .clicked()
                {
                    self.style.bubble = kind;
                    changed = true;
                }
            }
        }
        let mut pct = (self.style.opacity * 100.0).round();
        // Dans « Options de dessin », l'opacité a son curseur.
        if !self.in_drawing_options
            && ui
                .add(
                    egui::DragValue::new(&mut pct)
                        .range(10.0..=100.0)
                        .speed(1.0)
                        .suffix(" %"),
                )
                .on_hover_text("Opacité")
                .changed()
        {
            self.style.opacity = pct / 100.0;
            changed = true;
        }
        if changed {
            self.style_changed();
        }
    }

    /// Police, gras, italique, souligné, alignement, contour (`outline` : texte sans
    /// fond), lueur, et A− / A+ sur le texte sélectionné.
    fn text_style_options(&mut self, ui: &mut Ui, outline: bool) -> bool {
        use crate::model::{Glow, Rgba, TextAlign};
        let mut changed = false;
        let density = self.density;
        let filter = &mut self.font_filter;
        let t = &mut self.style.text_style;
        changed |= font_choice(ui, &mut t.font, filter);
        for (on, text, tip) in [
            (&mut t.bold, word("G").strong(), "Gras"),
            (&mut t.italic, word("I").italics(), "Italique"),
            (&mut t.underline, word("S").underline(), "Souligné"),
        ] {
            if choice(ui, *on, text).on_hover_text(tip).clicked() {
                *on = !*on;
                changed = true;
            }
        }
        let aligns = [
            (TextAlign::Left, "À gauche"),
            (TextAlign::Center, "Centré"),
            (TextAlign::Right, "À droite"),
        ];
        let current = aligns.iter().find(|a| a.0 == t.align).map_or("", |a| a.1);
        egui::ComboBox::from_id_salt("alignement_texte")
            .selected_text(current)
            .width(80.0)
            .show_ui(ui, |ui| {
                for (align, label) in aligns {
                    changed |= ui.selectable_value(&mut t.align, align, label).changed();
                }
            })
            .response
            .on_hover_text("Alignement des lignes");
        if outline {
            // Sans réglage (`None`) : un texte d'avant garde son contour, un nouveau
            // texte n'en a pas.
            let existing = self.selected.is_some();
            let on = t.outline.unwrap_or(existing);
            if choice(ui, on, word("Contour"))
                .on_hover_text("Contour clair ou foncé autour du texte")
                .clicked()
            {
                t.outline = Some(!on);
                changed = true;
            }
        }
        let glowing = t.glow.is_some();
        ui.menu_button(
            word("Lueur").color(if glowing {
                theme::ACCENT_2
            } else {
                theme::TEXT
            }),
            |ui| {
                let mut on = t.glow.is_some();
                if ui
                    .checkbox(&mut on, "Lueur autour du texte (lisible sur tout fond)")
                    .changed()
                {
                    t.glow = on.then_some(Glow {
                        color: Rgba::rgb(255, 255, 255),
                        size: 3.0 * density,
                        blur: 4.0 * density,
                    });
                    changed = true;
                }
                if let Some(glow) = &mut t.glow {
                    ui.horizontal(|ui| {
                        for (color, name) in PALETTE {
                            if swatch(ui, color, glow.color == color)
                                .on_hover_text(name)
                                .clicked()
                            {
                                glow.color = color;
                                changed = true;
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Taille");
                        changed |= ui
                            .add(egui::DragValue::new(&mut glow.size).range(0.0..=40.0))
                            .changed();
                        ui.label("Flou");
                        changed |= ui
                            .add(egui::DragValue::new(&mut glow.blur).range(0.0..=40.0))
                            .changed();
                    });
                }
            },
        )
        .response
        .on_hover_text("Lueur (couleur, taille, flou)");
        // Taille du texte sélectionné, en plus de S / M / L. (⌘+ / ⌘− agrandissent
        // déjà toute l'interface, réglage d'egui : non repris ici.)
        let target = self.selected.filter(|&i| {
            matches!(
                self.doc.annotations.get(i).map(|a| &a.shape),
                Some(Shape::Text { .. } | Shape::Bubble { .. })
            )
        });
        if let Some(i) = target {
            for (label, factor, tip) in [
                ("A−", 1.0 / 1.15, "Texte plus petit"),
                ("A+", 1.15, "Texte plus grand"),
            ] {
                if ui.button(word(label)).on_hover_text(tip).clicked() {
                    self.checkpoint();
                    if let Some(Shape::Text { size, .. } | Shape::Bubble { size, .. }) =
                        self.doc.annotations.get_mut(i).map(|a| &mut a.shape)
                    {
                        *size = (*size * factor).clamp(6.0, 600.0);
                    }
                    self.changed();
                }
            }
        }
        changed
    }

    /// Prochain numéro (« continuer la numérotation depuis cette valeur »), numéro de
    /// la pastille sélectionnée, renumérotation.
    fn step_numbers(&mut self, ui: &mut Ui) {
        let mut next = self.peek_step();
        let r = ui
            .add(
                egui::DragValue::new(&mut next)
                    .range(1..=9999)
                    .prefix("Suivante : "),
            )
            .on_hover_text("Continuer la numérotation depuis cette valeur");
        if r.changed() {
            self.step_from = Some(next);
        }
        let selected = self.selected.filter(|&i| {
            matches!(
                self.doc.annotations.get(i).map(|a| &a.shape),
                Some(Shape::Step { .. })
            )
        });
        if let Some(i) = selected
            && let Some(Shape::Step { number, .. }) = self.doc.annotations.get(i).map(|a| &a.shape)
        {
            let mut n = *number;
            let r = ui
                .add(
                    egui::DragValue::new(&mut n)
                        .range(1..=9999)
                        .prefix("Valeur : "),
                )
                .on_hover_text("Numéro de la pastille sélectionnée");
            if r.drag_started() || r.gained_focus() {
                self.checkpoint();
            }
            if r.changed()
                && let Some(Shape::Step { number, .. }) =
                    self.doc.annotations.get_mut(i).map(|a| &mut a.shape)
            {
                *number = n;
                self.changed();
            }
        }
        if ui
            .button(word("Renuméroter"))
            .on_hover_text("1, 2, 3… dans l'ordre où les pastilles ont été posées")
            .clicked()
        {
            self.renumber_steps();
        }
    }

    /// Préréglages numérotés de l'outil (en plus des favoris ★) : le bouton ouvre la
    /// palette des vignettes (lot « Aperçus et tampons », voir `palettes.rs`).
    fn tool_presets_menu(&mut self, ui: &mut Ui) {
        let tool = self.options_tool();
        let n = self.tool_presets.get(&tool).map_or(0, Vec::len);
        let label = if n == 0 {
            "Préréglages".to_owned()
        } else {
            format!("Préréglages ({n})")
        };
        let open = self.palette.is_some_and(|(t, _)| t == tool);
        let response = choice(ui, open, word(&label)).on_hover_text(
            "Préréglages de cet outil (ou second clic sur l'outil) : vignettes à appliquer",
        );
        if response.clicked() {
            let ctx = ui.ctx().clone();
            self.toggle_palette(&ctx, tool, Anchor::below(response.rect));
        }
    }

    /// Plusieurs annotations sélectionnées : aligner, répartir.
    fn multi_actions(&mut self, ui: &mut Ui) {
        let n = self.selection().len();
        if n < 2 {
            return;
        }
        ui.label(RichText::new(format!("{n} sélectionnées")).color(theme::TEXT_DIM));
        ui.menu_button(word("Aligner"), |ui| {
            for (how, label) in super::extras::ALIGNMENTS {
                if ui.button(label).clicked() {
                    self.align_selection(how);
                    ui.close();
                }
            }
        });
        ui.add_enabled_ui(n >= 3, |ui| {
            ui.menu_button(word("Répartir"), |ui| {
                if ui.button("Horizontalement").clicked() {
                    self.distribute_selection(true);
                    ui.close();
                }
                if ui.button("Verticalement").clicked() {
                    self.distribute_selection(false);
                    ui.close();
                }
            })
            .response
            .on_disabled_hover_text("Au moins 3 annotations");
        });
    }

    /// Texture et fond de la vignette d'un outil à ce style.
    fn variant_texture(
        &mut self,
        ui: &Ui,
        tool: Tool,
        style: &Style,
    ) -> (egui::TextureId, egui::Color32) {
        let ctx = ui.ctx().clone();
        let assets = self.user_stamps_dir();
        let tex = self
            .previews
            .tool(&ctx, tool, style, option_tile(), Some(&assets));
        (tex, previews::tile_paper(Sample::Tool(tool), style))
    }

    /// Vignette cliquable d'un outil à ce style (variantes d'option, favoris).
    fn variant_tile(
        &mut self,
        ui: &mut Ui,
        tool: Tool,
        style: &Style,
        selected: bool,
    ) -> egui::Response {
        let (tex, bg) = self.variant_texture(ui, tool, style);
        previews::tile(ui, Some(tex), None, option_tile(), selected, bg)
    }

    /// Curseur de zoom (en % de la taille réelle).
    fn zoom_slider(&mut self, ui: &mut Ui) {
        let mut pct = self.shown_scale * self.density * 100.0;
        let response = ui
            .add(
                egui::Slider::new(&mut pct, 10.0..=400.0)
                    .logarithmic(true)
                    .suffix(" %")
                    .fixed_decimals(0),
            )
            .on_hover_text("Zoom");
        if response.changed() {
            self.zoom = Some(pct / 100.0 / self.density);
        }
    }
}

/// Liste « Police » des options du texte (D14) : Outfit, la police de Snappy, puis
/// les polices de l'ordinateur, avec une recherche. Vrai si la police a changé.
fn font_choice(ui: &mut Ui, font: &mut crate::fonts::FontName, filter: &mut String) -> bool {
    use crate::fonts::{self, FontName};
    let mut changed = false;
    let current = font.label();
    let response = egui::ComboBox::from_id_salt("police_texte")
        .selected_text(&current)
        .width(130.0 * scale())
        .height(360.0)
        // Un clic dans la recherche ne doit pas refermer la liste.
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(filter)
                    .hint_text("Rechercher une police")
                    .desired_width(200.0),
            );
            if ui
                .selectable_label(font.is_default(), fonts::DEFAULT_LABEL)
                .clicked()
            {
                *font = FontName::default();
                changed = true;
                ui.close();
            }
            ui.separator();
            let wanted = filter.trim().to_lowercase();
            let selected = font.family();
            for family in fonts::families() {
                if !wanted.is_empty() && !family.to_lowercase().contains(&wanted) {
                    continue;
                }
                let on = selected.as_deref() == Some(family.as_str());
                if ui.selectable_label(on, family).clicked() {
                    *font = FontName::new(family);
                    changed = true;
                    ui.close();
                }
            }
        })
        .response;
    let missing = !font.is_default() && fonts::face(*font, false, false).is_none();
    response.on_hover_text(if missing {
        "Police absente de cet ordinateur : le texte s'affiche en Outfit"
    } else {
        "Police du texte"
    });
    changed
}
