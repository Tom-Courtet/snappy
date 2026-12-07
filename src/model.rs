//! Annotations d'une capture, en pixels de l'image d'origine.
//!
//! Elles sont **non destructives** : l'image d'origine n'est jamais modifiée, les
//! annotations sont enregistrées à côté (`<capture>.json`) et rejouées par
//! [`crate::render`] à chaque ouverture et à chaque export. On peut donc retoucher une
//! capture des semaines plus tard.
//!
//! Compatibilité : les champs ajoutés depuis la première version ont une valeur par
//! défaut, les anciens fichiers se relisent tels quels.

use serde::{Deserialize, Serialize};

/// Point en pixels de l'image.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

impl Pt {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn offset(self, dx: f32, dy: f32) -> Self {
        Self::new(self.x + dx, self.y + dy)
    }

    pub fn dist(self, other: Pt) -> f32 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
    }

    pub fn lerp(self, other: Pt, t: f32) -> Self {
        Self::new(
            self.x + (other.x - self.x) * t,
            self.y + (other.y - self.y) * t,
        )
    }
}

/// Couleur sRGB, alpha non prémultiplié.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgba(pub u8, pub u8, pub u8, pub u8);

impl Rgba {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self(r, g, b, 255)
    }

    /// Luminance relative (WCAG).
    pub fn luminance(self) -> f32 {
        let lin = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(self.0) + 0.7152 * lin(self.1) + 0.0722 * lin(self.2)
    }

    /// Noir ou blanc, selon ce qui se lit le mieux sur cette couleur.
    pub fn contrast(self) -> Self {
        if self.luminance() > 0.35 {
            Self::rgb(0, 0, 0)
        } else {
            Self::rgb(255, 255, 255)
        }
    }

    /// `#RRGGBB`.
    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.0, self.1, self.2)
    }

    /// Lit `#RRGGBB`, `RRGGBB` ou `#RGB` (opaque).
    pub fn from_hex(text: &str) -> Option<Self> {
        let t = text.trim().trim_start_matches('#');
        let byte = |s: &str| u8::from_str_radix(s, 16).ok();
        match t.len() {
            6 => Some(Self::rgb(byte(&t[0..2])?, byte(&t[2..4])?, byte(&t[4..6])?)),
            3 => {
                let d = |i: usize| byte(&t[i..i + 1]).map(|v| v * 17);
                Some(Self::rgb(d(0)?, d(1)?, d(2)?))
            }
            _ => None,
        }
    }
}

/// Palette proposée dans l'éditeur.
pub const PALETTE: [(Rgba, &str); 8] = [
    (Rgba::rgb(0xff, 0x3b, 0x30), "Rouge"),
    (Rgba::rgb(0xff, 0x95, 0x00), "Orange"),
    (Rgba::rgb(0xff, 0xd6, 0x0a), "Jaune"),
    (Rgba::rgb(0xc6, 0xff, 0x34), "Lime"),
    (Rgba::rgb(0x0a, 0x84, 0xff), "Bleu"),
    (Rgba::rgb(0x7f, 0x3a, 0xed), "Violet"),
    (Rgba::rgb(0xff, 0xff, 0xff), "Blanc"),
    (Rgba::rgb(0x00, 0x00, 0x00), "Noir"),
];

/// Forme d'une flèche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArrowStyle {
    /// Trait et pointe pleine.
    #[default]
    Simple,
    /// Pointe aux deux bouts.
    Double,
    /// Grosse flèche pleine, effilée vers la queue.
    Big,
    /// Trait terminé par deux ronds (relier deux éléments).
    Connector,
    /// Cote par l'extérieur : les pointes, posées sur les deux bouts, regardent vers
    /// l'intérieur, et le trait dépasse de chaque côté. Lignes de rappel aux deux
    /// bouts (voir [`Dimension`]).
    Inward,
    /// Cote : pointes aux deux bouts vers l'extérieur, et lignes de rappel. Diffère
    /// de `Double` par ces lignes et parce qu'elle reste droite.
    Dimension,
}

impl ArrowStyle {
    /// Cote (droite, lignes de rappel, poignée du milieu = longueur des rappels).
    pub fn is_dimension(self) -> bool {
        matches!(self, Self::Inward | Self::Dimension)
    }
}

/// Normale d'une cote : le côté où partent ses lignes de rappel par défaut (vers le
/// haut pour une cote tracée de gauche à droite, la pointe désignée en premier).
fn dimension_normal(from: Pt, to: Pt) -> (f32, f32) {
    let d = from.dist(to).max(1e-3);
    let (ux, uy) = ((to.x - from.x) / d, (to.y - from.y) / d);
    (-uy, ux)
}

/// Longueur des lignes de rappel d'une cote, signée (négative : de l'autre côté).
/// `bend` (la poignée du milieu) la donne ; sans elle, une longueur par défaut.
pub fn dimension_reach(from: Pt, to: Pt, bend: Option<Pt>, width: f32) -> f32 {
    match bend {
        Some(b) => {
            let (nx, ny) = dimension_normal(from, to);
            (b.x - from.x) * nx + (b.y - from.y) * ny
        }
        None => dimension_head(width) * 3.0,
    }
}

/// Longueur d'une pointe de cote, pour une épaisseur de trait.
pub fn dimension_head(width: f32) -> f32 {
    (width * 4.0).max(12.0)
}

/// Réglages d'une cote bout par bout, posés par ses poignées : longueur signée de
/// chaque ligne de rappel (bouts `from` puis `to`) et dépassement du trait au-delà
/// de chaque bout (cote par l'extérieur). `None` : rappels de même longueur, réglée
/// par la poignée du milieu, et dépassements par défaut.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct DimensionEnds {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tails: Option<[f32; 2]>,
}

/// Texte d'une cote (D44) : posé sur le trait, orienté comme lui (jamais à
/// l'envers). Le trait s'interrompt dessous. Sa place est relative à la cote : il
/// la suit quand on la déplace ou l'étire.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DimensionLabel {
    pub text: String,
    /// Taille de police, en pixels de l'image.
    pub size: f32,
    /// Centre du texte le long de la cote : 0 au premier bout, 1 au second.
    #[serde(default = "half")]
    pub along: f32,
    /// Décalage du centre de part et d'autre du trait, en pixels (0 : sur le trait).
    #[serde(default)]
    pub across: f32,
    /// Couleur du texte (`None` : celle de la flèche).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgba>,
    /// Angle du texte par rapport à l'image, en degrés, sens horaire (`None` : le
    /// long de la cote, comme avant).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<f32>,
}

fn half() -> f32 {
    0.5
}

impl DimensionLabel {
    /// Texte vide, centré sur le trait.
    pub fn new(size: f32) -> Self {
        Self {
            text: String::new(),
            size,
            along: 0.5,
            across: 0.0,
            color: None,
            angle: None,
        }
    }
}

/// Réglages propres à une partie d'une forme (D45, D51) ; `None` : le réglage par
/// défaut de la partie (en général, celui de la forme).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct PartStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgba>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dash: Option<LineStyle>,
    /// Opacité de la partie, de 0,1 à 1 (en plus de celle de la forme).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    /// Taille de la partie, en pixels : largeur d'une pointe, taille d'un texte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    /// Arrondi des coins (cadre d'une bulle, fond d'un texte, tampon texte).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<f32>,
}

impl PartStyle {
    /// Couleur de la partie (`fallback` si elle n'en a pas), à son opacité.
    pub fn paint(&self, fallback: Rgba) -> Rgba {
        let c = self.color.unwrap_or(fallback);
        let k = self.opacity.unwrap_or(1.0).clamp(0.0, 1.0);
        Rgba(c.0, c.1, c.2, (f32::from(c.3) * k).round() as u8)
    }
}

/// Partie d'une forme composée, réglable à part (D51). Le corps de la forme (cadre
/// d'une bulle, disque d'une pastille, lentille d'une loupe, contour…) garde les
/// réglages de la forme ; [`Piece::Body`] ne porte que ce qu'ils n'ont pas
/// (arrondi, épaisseur d'un cadre).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Piece {
    Body,
    /// Pointe d'une bulle ; pointe, lien ou épingle d'une pastille.
    Pointer,
    /// Texte d'une bulle, d'un texte sur fond, d'un tampon texte ; numéro d'une
    /// pastille.
    Text,
    /// Remplissage d'un rectangle, d'une ellipse, d'un polygone ; fond d'un tampon
    /// texte.
    Fill,
    /// Loupe : repère sur la zone grossie.
    Source,
    /// Loupe : trait entre le repère et la lentille.
    Link,
    /// Bulle et pastille : contour, réglé à part du remplissage (aucun par défaut
    /// sur une bulle, liseré contrasté sur une pastille).
    Outline,
}

/// Place du texte d'une cote : centre, angle (radians, lisible), largeur et hauteur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LabelBox {
    pub center: Pt,
    pub angle: f32,
    pub width: f32,
    pub height: f32,
}

impl LabelBox {
    /// Poignée de rotation : au-dessus du texte (côté haut du texte tourné).
    pub fn knob(&self) -> Pt {
        let gap = (self.height * 0.6).max(14.0);
        let (s, c) = self.angle.sin_cos();
        let up = self.height / 2.0 + gap;
        Pt::new(self.center.x + up * s, self.center.y - up * c)
    }

    /// Coins du texte tourné.
    pub fn corners(&self) -> [Pt; 4] {
        let (s, c) = self.angle.sin_cos();
        let (hw, hh) = (self.width / 2.0, self.height / 2.0);
        [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
            .map(|(x, y)| Pt::new(self.center.x + x * c - y * s, self.center.y + x * s + y * c))
    }

    /// Coin haut gauche du texte avant rotation (autour du centre).
    pub fn top_left(&self) -> Pt {
        self.center.offset(-self.width / 2.0, -self.height / 2.0)
    }

    /// `p` est-il sur le texte (à `tolerance` près) ?
    pub fn contains(&self, p: Pt, tolerance: f32) -> bool {
        let (s, c) = self.angle.sin_cos();
        let (dx, dy) = (p.x - self.center.x, p.y - self.center.y);
        let (x, y) = (dx * c + dy * s, -dx * s + dy * c);
        x.abs() <= self.width / 2.0 + tolerance && y.abs() <= self.height / 2.0 + tolerance
    }
}

/// Angle en degrés (sens horaire, ramené dans ]-180, 180]) qui place la poignée de
/// rotation d'un texte centré en `center` au point `p`.
pub fn knob_angle(center: Pt, p: Pt) -> f32 {
    let a = (p.y - center.y).atan2(p.x - center.x).to_degrees() + 90.0;
    normalize_degrees(a)
}

/// Angle ramené dans ]-180, 180].
pub fn normalize_degrees(a: f32) -> f32 {
    let a = a.rem_euclid(360.0);
    if a > 180.0 { a - 360.0 } else { a }
}

/// Angle d'une cote, ramené pour que son texte se lise (jamais à l'envers) ; une
/// cote verticale se lit de bas en haut, comme sur un plan.
pub fn readable_angle(from: Pt, to: Pt) -> f32 {
    use std::f32::consts::{FRAC_PI_2, PI};
    let a = (to.y - from.y).atan2(to.x - from.x);
    if a > FRAC_PI_2 - 1e-4 {
        a - PI
    } else if a < -FRAC_PI_2 - 1e-4 {
        a + PI
    } else {
        a
    }
}

/// Géométrie d'une cote : trait, lignes de rappel et poignées.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dimension {
    pub from: Pt,
    pub to: Pt,
    /// Longueurs signées des lignes de rappel, aux bouts `from` et `to`.
    pub reach: [f32; 2],
    /// Dépassements du trait au-delà de `from` et de `to` (cote par l'extérieur).
    pub tails: [f32; 2],
    pub head: f32,
}

impl Dimension {
    pub fn new(from: Pt, to: Pt, bend: Option<Pt>, ends: DimensionEnds, width: f32) -> Self {
        let head = dimension_head(width);
        let reach = dimension_reach(from, to, bend, width);
        Self {
            from,
            to,
            reach: ends.reach.unwrap_or([reach; 2]),
            tails: ends.tails.unwrap_or([head * 2.2; 2]),
            head,
        }
    }

    fn dir(&self) -> (f32, f32) {
        let d = self.from.dist(self.to).max(1e-3);
        ((self.to.x - self.from.x) / d, (self.to.y - self.from.y) / d)
    }

    fn end(&self, side: usize) -> Pt {
        if side == 0 { self.from } else { self.to }
    }

    /// Point à `along` le long du trait et `across` sur la normale, depuis `p`.
    fn at(&self, p: Pt, along: f32, across: f32) -> Pt {
        let (ux, uy) = self.dir();
        let (nx, ny) = dimension_normal(self.from, self.to);
        Pt::new(
            p.x + ux * along + nx * across,
            p.y + uy * along + ny * across,
        )
    }

    /// Longueur signée de la ligne de rappel du bout `side` qui irait jusqu'à `p`.
    pub fn reach_toward(&self, side: usize, p: Pt) -> f32 {
        let (nx, ny) = dimension_normal(self.from, self.to);
        let e = self.end(side);
        (p.x - e.x) * nx + (p.y - e.y) * ny
    }

    /// Dépassement du trait au-delà du bout `side` qui irait jusqu'à `p` (au moins
    /// la longueur de la pointe, posée dessus).
    fn tail_toward(&self, side: usize, p: Pt) -> f32 {
        let (ux, uy) = self.dir();
        let e = self.end(side);
        let along = (p.x - e.x) * ux + (p.y - e.y) * uy;
        let out = if side == 0 { -along } else { along };
        out.max(self.head)
    }

    /// Bouts du trait d'une cote par l'extérieur : `from` et `to` prolongés au-delà
    /// des pointes.
    pub fn line(&self) -> [Pt; 2] {
        [
            self.at(self.from, -self.tails[0], 0.0),
            self.at(self.to, self.tails[1], 0.0),
        ]
    }

    /// Lignes de rappel : de chaque bout jusqu'à sa longueur, et un peu au-delà du
    /// trait de l'autre côté.
    pub fn extensions(&self) -> [[Pt; 2]; 2] {
        let ext = |side: usize| {
            let e = self.end(side);
            let reach = self.reach[side];
            let over = -reach.signum() * self.head * 0.5;
            [self.at(e, 0.0, reach), self.at(e, 0.0, over)]
        };
        [ext(0), ext(1)]
    }

    /// Poignée du milieu : à mi-chemin, à la longueur moyenne des rappels.
    pub fn middle(&self) -> Pt {
        let m = self.from.lerp(self.to, 0.5);
        self.at(m, 0.0, (self.reach[0] + self.reach[1]) / 2.0)
    }

    /// Longueur de la cote (entre ses deux bouts).
    pub fn length(&self) -> f32 {
        self.from.dist(self.to)
    }

    /// Centre du texte `label` (voir [`DimensionLabel`]).
    pub fn label_center(&self, label: &DimensionLabel) -> Pt {
        self.at(self.from, label.along * self.length(), label.across)
    }

    /// Réglages du texte (`along`, `across`) qui mettent son centre en `p`.
    pub fn label_toward(&self, p: Pt) -> (f32, f32) {
        let (ux, uy) = self.dir();
        let (nx, ny) = dimension_normal(self.from, self.to);
        let (dx, dy) = (p.x - self.from.x, p.y - self.from.y);
        let along = (dx * ux + dy * uy) / self.length().max(1e-3);
        (along, dx * nx + dy * ny)
    }

    /// Distance de `p` au premier bout, mesurée le long de la cote.
    fn along_of(&self, p: Pt) -> f32 {
        let (ux, uy) = self.dir();
        (p.x - self.from.x) * ux + (p.y - self.from.y) * uy
    }

    /// Morceaux du segment `[a, b]` (sur la droite de la cote) hors de l'intervalle
    /// `gap` (distances depuis le premier bout) : le trait coupé sous le texte.
    pub fn cut(&self, a: Pt, b: Pt, gap: Option<(f32, f32)>) -> Vec<[Pt; 2]> {
        let Some((g0, g1)) = gap else {
            return vec![[a, b]];
        };
        let (sa, sb) = (self.along_of(a), self.along_of(b));
        let (lo, hi, pa, pb) = if sa <= sb {
            (sa, sb, a, b)
        } else {
            (sb, sa, b, a)
        };
        let point = |s: f32| pa.lerp(pb, ((s - lo) / (hi - lo).max(1e-3)).clamp(0.0, 1.0));
        let mut pieces = Vec::new();
        if g0 > lo {
            pieces.push([pa, point(g0.min(hi))]);
        }
        if g1 < hi {
            pieces.push([point(g1.max(lo)), pb]);
        }
        pieces
    }

    /// Poignées : les deux bouts, le milieu, le bout de chaque ligne de rappel et,
    /// pour une cote par l'extérieur, le bout de chaque dépassement.
    pub fn handles(&self, inward: bool) -> Vec<Pt> {
        let [e0, e1] = self.extensions();
        let mut h = vec![self.from, self.to, self.middle(), e0[0], e1[0]];
        if inward {
            h.extend(self.line());
        }
        h
    }

    /// Déplace la poignée `index` de [`Self::handles`] au point `p`.
    fn move_handle(
        &self,
        index: usize,
        p: Pt,
        (from, to): (&mut Pt, &mut Pt),
        bend: &mut Option<Pt>,
        ends: &mut DimensionEnds,
    ) {
        match index {
            0 => *from = p,
            1 => *to = p,
            // Milieu : les deux rappels ensemble. Tant qu'aucun n'a été réglé seul,
            // c'est la poignée historique (`bend`).
            2 => match &mut ends.reach {
                Some(r) => {
                    let m = self.from.lerp(self.to, 0.5);
                    let (nx, ny) = dimension_normal(self.from, self.to);
                    let delta = (p.x - m.x) * nx + (p.y - m.y) * ny - (r[0] + r[1]) / 2.0;
                    r[0] += delta;
                    r[1] += delta;
                }
                None => *bend = Some(p),
            },
            3 | 4 => {
                let side = index - 3;
                let mut r = self.reach;
                r[side] = self.reach_toward(side, p);
                ends.reach = Some(r);
            }
            5 | 6 => {
                let side = index - 5;
                let mut t = self.tails;
                t[side] = self.tail_toward(side, p);
                ends.tails = Some(t);
            }
            _ => {}
        }
    }
}

/// Forme d'une annotation. Les rectangles sont donnés par deux coins opposés
/// quelconques (`a`, `b`), tels que tracés à la souris.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Shape {
    /// `bend` : point par lequel passe la flèche courbée (sa poignée du milieu).
    Arrow {
        from: Pt,
        to: Pt,
        #[serde(default)]
        style: ArrowStyle,
        #[serde(default)]
        bend: Option<Pt>,
        /// Cotes : réglages bout par bout (rappels, dépassements).
        #[serde(default, skip_serializing_if = "is_default")]
        ends: DimensionEnds,
    },
    Line {
        from: Pt,
        to: Pt,
    },
    /// `radius` : arrondi des coins (0 : coins carrés).
    Rect {
        a: Pt,
        b: Pt,
        #[serde(default)]
        radius: f32,
    },
    Ellipse {
        a: Pt,
        b: Pt,
    },
    /// Surligneur : rectangle translucide posé en mode « produit », le texte dessous
    /// reste lisible.
    Highlight {
        a: Pt,
        b: Pt,
    },
    /// Projecteur : tout est assombri sauf ce rectangle.
    Spotlight {
        a: Pt,
        b: Pt,
    },
    /// Zone pixelisée (données sensibles).
    Pixelate {
        a: Pt,
        b: Pt,
    },
    /// Zone floutée (données sensibles, ou pour attirer l'œil ailleurs).
    Blur {
        a: Pt,
        b: Pt,
    },
    /// Trait à main levée.
    Pen {
        points: Vec<Pt>,
    },
    /// Texte, `at` = coin haut gauche, `size` = hauteur de police en pixels.
    /// `boxed` : sur un fond de la couleur, texte en noir ou blanc.
    Text {
        at: Pt,
        text: String,
        size: f32,
        #[serde(default)]
        boxed: bool,
    },
    /// Bulle de dialogue : cadre arrondi autour du texte (coin haut gauche `at`) et
    /// pointe vers `tail`.
    Bubble {
        at: Pt,
        text: String,
        size: f32,
        tail: Pt,
    },
    /// Pastille numérotée (tutoriels), centrée sur `at`. `tail` : pointe vers
    /// l'élément désigné.
    Step {
        at: Pt,
        number: u32,
        #[serde(default)]
        tail: Option<Pt>,
    },
    /// Loupe : un disque centré sur `at` qui montre l'image d'origine autour de
    /// `source` (rayon `radius`), grossie `zoom` fois.
    Magnifier {
        source: Pt,
        radius: f32,
        at: Pt,
        zoom: f32,
    },
    /// Tampon : une icône (glyphe de la police Lucide) centrée sur `at`, de côté
    /// `size`.
    Stamp {
        at: Pt,
        icon: String,
        size: f32,
    },
    // --- Lot « Éditeur : annotations » ---------------------------------------
    /// Polygone ou ligne brisée : sommets posés clic après clic. `closed` : le dernier
    /// sommet rejoint le premier. `start` / `end` : forme des bouts d'une ligne ouverte.
    Polygon {
        points: Vec<Pt>,
        #[serde(default)]
        closed: bool,
        #[serde(default)]
        start: EndShape,
        #[serde(default)]
        end: EndShape,
    },
    /// Accolade dans le rectangle (`a`, `b`), pointe du côté `side`.
    Bracket {
        a: Pt,
        b: Pt,
        #[serde(default)]
        side: BracketSide,
    },
    /// Image insérée (tampon personnel, glisser-déposer, collage) étirée dans le
    /// rectangle (`a`, `b`). `file` : nom du fichier dans le dossier `<capture>.assets/`,
    /// jamais l'image elle-même. `ratio` : largeur / hauteur d'origine, gardé au
    /// redimensionnement.
    Image {
        a: Pt,
        b: Pt,
        file: String,
        ratio: f32,
    },
    /// Tampon texte (« APPROUVÉ », « BROUILLON »…) : texte en capitales dans un cadre
    /// arrondi, centré sur `at`.
    Label {
        at: Pt,
        text: String,
        size: f32,
    },
}

/// Une annotation : forme, couleur et épaisseur du trait (pixels de l'image).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Annotation {
    pub shape: Shape,
    pub color: Rgba,
    pub width: f32,
    /// Rectangle et ellipse pleins (masquer, pastille de couleur).
    #[serde(default)]
    pub fill: bool,
    /// Ombre portée douce.
    #[serde(default)]
    pub shadow: bool,
    // --- Lot « Éditeur : annotations » : options de style, toutes facultatives (un
    // fichier qui ne les a pas se relit tel quel, et elles ne sont écrites que si
    // elles diffèrent du rendu d'origine).
    /// Opacité de toute l'annotation, de 0 à 1.
    #[serde(default = "opaque", skip_serializing_if = "is_opaque")]
    pub opacity: f32,
    /// Type de trait (traits, contours, polygones, accolades).
    #[serde(default, skip_serializing_if = "is_default")]
    pub dash: LineStyle,
    /// Rectangle et ellipse : assombrir tout l'extérieur (effet projecteur).
    #[serde(default, skip_serializing_if = "is_default")]
    pub dim_outside: bool,
    /// Rectangle et ellipse : flouter tout l'extérieur.
    #[serde(default, skip_serializing_if = "is_default")]
    pub blur_outside: bool,
    /// Textes et bulles : gras, italique, souligné, alignement, lueur.
    #[serde(default, skip_serializing_if = "is_default")]
    pub text_style: TextStyle,
    /// Bulles : avec pointe (défaut), sans pointe, ou cadre simple.
    #[serde(default, skip_serializing_if = "is_default")]
    pub bubble: BubbleKind,
    /// Pastilles : 1, 2, 3 / A, B, C / i, ii, iii.
    #[serde(default, skip_serializing_if = "is_default")]
    pub step_format: StepFormat,
    /// Pastilles : forme du lien vers l'élément désigné.
    #[serde(default, skip_serializing_if = "is_default")]
    pub step_tail: StepTail,
    /// Pastilles : couleur du numéro (`None` : noir ou blanc selon le fond).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_color: Option<Rgba>,
    /// Rectangle, ellipse, polygone : remplissage de -1 à 1. Positif : l'intérieur,
    /// à cette opacité ; négatif : tout l'extérieur. 0 : `fill` décide (plein ou
    /// vide, comme avant).
    #[serde(default, skip_serializing_if = "is_default")]
    pub fill_level: f32,
    /// Textes : largeur du cadre, en pixels de l'image ; le texte passe à la ligne
    /// pour y tenir. `None` : une ligne par ligne tapée, comme avant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_width: Option<f32>,
    /// Cotes : texte posé sur le trait (D44). `None` : cote sans texte, comme avant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimension_label: Option<DimensionLabel>,
    /// Cotes : couleur, épaisseur et type de trait des lignes de rappel (D45). Par
    /// défaut, ceux de la flèche (rappels fins et pleins, comme avant).
    #[serde(default, skip_serializing_if = "is_default")]
    pub extension_style: PartStyle,
    /// Cotes : réglages propres à la seconde ligne de rappel (celle du second bout).
    /// `None` : comme la première ([`Self::extension_style`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension_end: Option<PartStyle>,
    /// Textes : rotation autour du centre, en degrés, sens horaire. 0 : droit, comme
    /// avant.
    #[serde(default, skip_serializing_if = "is_default")]
    pub rotation: f32,
    /// Formes composées : réglages de leurs parties (D51). Vide : le dessin d'avant.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub pieces: std::collections::BTreeMap<Piece, PartStyle>,
    /// Bulle et pastille : taille choisie à la main, en pixels de l'image (largeur
    /// et hauteur du cadre d'une bulle, jamais plus petit que son texte ; diamètre
    /// d'une pastille). `None` : la taille suit le texte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub box_size: Option<(f32, f32)>,
    /// Bulle : forme de sa pointe (pointe pleine, lien terminé par un point, flèche).
    #[serde(default, skip_serializing_if = "is_default")]
    pub bubble_tail: StepTail,
}

impl Annotation {
    pub fn new(shape: Shape, color: Rgba, width: f32) -> Self {
        Self {
            shape,
            color,
            width,
            fill: false,
            shadow: false,
            opacity: 1.0,
            dash: LineStyle::Solid,
            dim_outside: false,
            blur_outside: false,
            text_style: TextStyle::default(),
            bubble: BubbleKind::Tail,
            step_format: StepFormat::Number,
            step_tail: StepTail::Pointer,
            text_color: None,
            fill_level: 0.0,
            text_width: None,
            dimension_label: None,
            extension_style: PartStyle::default(),
            extension_end: None,
            rotation: 0.0,
            pieces: std::collections::BTreeMap::new(),
            box_size: None,
            bubble_tail: StepTail::Pointer,
        }
    }

    /// Cadre d'une bulle à la taille de son texte (sans la taille choisie).
    fn bubble_auto(&self, text_size: &impl TextSize) -> Option<Bounds> {
        let Shape::Bubble { at, text, size, .. } = &self.shape else {
            return None;
        };
        Some(bubble_box(
            *at,
            text,
            *size,
            &crate::fonts::styled(&self.text_style, text_size),
        ))
    }

    /// Cadre d'une bulle : autour du texte, ou à la taille choisie à la main
    /// ([`Self::box_size`]), centré sur le texte et jamais plus petit que lui.
    pub fn bubble_frame(&self, text_size: impl TextSize) -> Option<Bounds> {
        let auto = self.bubble_auto(&text_size)?;
        Some(match self.box_size {
            Some((w, h)) => {
                // Sur chaque axe : la taille choisie si elle dépasse celle du texte.
                let c = auto.center();
                let (mut b, (hw, hh)) = (auto, (w / 2.0, h / 2.0));
                if w > auto.width() {
                    (b.min.x, b.max.x) = (c.x - hw, c.x + hw);
                }
                if h > auto.height() {
                    (b.min.y, b.max.y) = (c.y - hh, c.y + hh);
                }
                b
            }
            None => auto,
        })
    }

    /// Pastille : rayon du disque et taille du numéro. Sans taille choisie, le
    /// disque grandit pour tenir son numéro (long, ou agrandi dans ses options) ;
    /// à la taille choisie, c'est le numéro qui se réduit pour tenir (sauf taille
    /// de numéro choisie).
    pub fn step_metrics(&self, text_size: impl TextSize) -> Option<(f32, f32)> {
        let Shape::Step { number, .. } = &self.shape else {
            return None;
        };
        let label = step_label(*number, self.step_format);
        let custom = self.piece(Piece::Text).size;
        // Le numéro tient dans 1,6 rayon, en largeur comme en hauteur.
        const FIT: f32 = 1.6;
        Some(match self.box_size {
            None => {
                let base = step_radius(self.width);
                let size = custom.unwrap_or(base * 1.15);
                let (tw, th) = text_size(&label, size);
                (base.max(tw.max(th) / FIT), size)
            }
            Some((d, _)) => {
                let r = (d / 2.0).max(2.0);
                let mut size = custom.unwrap_or(r * 1.15);
                if custom.is_none() {
                    let (tw, th) = text_size(&label, size);
                    let k = (r * FIT / tw.max(1e-3)).min(r * FIT / th.max(1e-3));
                    if k < 1.0 {
                        size *= k;
                    }
                }
                (r, size)
            }
        })
    }

    /// Parties réglables à part de cette forme (sans le corps), dans l'ordre des
    /// carrés. Vide : une forme d'un seul tenant.
    pub fn piece_list(&self) -> Vec<Piece> {
        match &self.shape {
            Shape::Bubble { .. } if self.bubble == BubbleKind::Tail => {
                vec![Piece::Outline, Piece::Pointer, Piece::Text]
            }
            Shape::Bubble { .. } => vec![Piece::Outline, Piece::Text],
            Shape::Step { tail, .. } => {
                let pointer = match self.step_tail {
                    StepTail::Pin => true,
                    StepTail::Hidden => false,
                    _ => tail.is_some(),
                };
                if pointer {
                    vec![Piece::Outline, Piece::Pointer, Piece::Text]
                } else {
                    vec![Piece::Outline, Piece::Text]
                }
            }
            Shape::Magnifier {
                source,
                radius,
                at,
                zoom,
            } => {
                if source.dist(*at) > radius + radius * zoom {
                    vec![Piece::Source, Piece::Link]
                } else {
                    vec![Piece::Source]
                }
            }
            Shape::Rect { .. } | Shape::Ellipse { .. } | Shape::Polygon { .. } => vec![Piece::Fill],
            Shape::Text { boxed: true, .. } => vec![Piece::Text],
            Shape::Label { .. } => vec![Piece::Text, Piece::Fill],
            _ => Vec::new(),
        }
    }

    /// Réglages de la partie `p` (vides si elle n'en a pas).
    pub fn piece(&self, p: Piece) -> PartStyle {
        self.pieces.get(&p).copied().unwrap_or_default()
    }

    /// Réglages modifiables de la partie `p`. Une partie revenue à ses défauts est
    /// retirée par [`Self::tidy_pieces`].
    pub fn piece_mut(&mut self, p: Piece) -> &mut PartStyle {
        self.pieces.entry(p).or_default()
    }

    /// Retire les parties sans réglage propre (le fichier reste celui d'avant).
    pub fn tidy_pieces(&mut self) {
        self.pieces.retain(|_, s| *s != PartStyle::default());
    }

    /// Point près duquel se pose le carré des options de la partie `p`.
    pub fn piece_anchor(&self, p: Piece, text_size: impl TextSize) -> Option<Pt> {
        let b = self.bounds(&text_size);
        match (&self.shape, p) {
            (Shape::Bubble { tail, .. }, _) => {
                let bb = self.bubble_frame(&text_size)?;
                match p {
                    Piece::Pointer => Some(bb.center().lerp(*tail, 0.6)),
                    Piece::Outline => Some(Pt::new(bb.center().x, bb.min.y)),
                    _ => Some(Pt::new(bb.min.x, bb.max.y)),
                }
            }
            (Shape::Step { at, tail, .. }, Piece::Pointer) => {
                let (r, _) = self.step_metrics(&text_size)?;
                let tip = if self.step_tail == StepTail::Pin {
                    pin_tip(*at, r)
                } else {
                    (*tail)?
                };
                Some(at.lerp(tip, 0.7))
            }
            (Shape::Step { at, .. }, Piece::Outline) => {
                let (r, _) = self.step_metrics(&text_size)?;
                Some(at.offset(-r * 0.8, -r * 0.8))
            }
            (Shape::Step { at, .. }, _) => {
                let (r, _) = self.step_metrics(&text_size)?;
                Some(at.offset(r * 0.8, r * 0.8))
            }
            (Shape::Magnifier { source, radius, .. }, Piece::Source) => {
                Some(source.offset(radius * 0.8, -radius * 0.8))
            }
            (
                Shape::Magnifier {
                    source,
                    radius,
                    at,
                    zoom,
                },
                _,
            ) => {
                let (a, z) = (source.dist(*at).max(1e-3), radius * zoom);
                let t = (radius + (a - radius - z) / 2.0) / a;
                Some(source.lerp(*at, t))
            }
            (Shape::Label { .. }, Piece::Fill) => Some(Pt::new(b.max.x, b.max.y)),
            (_, Piece::Fill) => Some(b.center()),
            (_, _) => Some(Pt::new(b.min.x, b.max.y)),
        }
    }

    /// Nom du corps d'une forme composée (son carré principal) et d'une partie.
    pub fn piece_name(&self, p: Option<Piece>) -> &'static str {
        match (&self.shape, p) {
            (Shape::Bubble { .. }, None) => "Cadre",
            (Shape::Step { .. }, None) => "Disque",
            (Shape::Magnifier { .. }, None) => "Lentille",
            (Shape::Text { .. }, None) => "Fond",
            (Shape::Label { .. }, None) => "Cadre",
            (_, None) => "Contour",
            (Shape::Step { .. }, Some(Piece::Text)) => "Numéro",
            (Shape::Step { .. }, Some(Piece::Pointer)) => match self.step_tail {
                StepTail::Line | StepTail::Arrow => "Lien",
                StepTail::Pin => "Épingle",
                _ => "Pointe",
            },
            (Shape::Label { .. }, Some(Piece::Fill)) => "Fond",
            (Shape::Bubble { .. }, Some(Piece::Pointer)) => match self.bubble_tail {
                StepTail::Line | StepTail::Arrow => "Lien",
                _ => "Pointe",
            },
            (_, Some(Piece::Outline)) => "Contour",
            (_, Some(Piece::Pointer)) => "Pointe",
            (_, Some(Piece::Text)) => "Texte",
            (_, Some(Piece::Fill)) => "Remplissage",
            (_, Some(Piece::Source)) => "Repère",
            (_, Some(Piece::Link)) => "Liaison",
            (_, Some(Piece::Body)) => "Forme",
        }
    }

    /// Géométrie d'une cote et son style (`None` : pas une cote).
    pub fn dimension(&self) -> Option<(Dimension, ArrowStyle)> {
        match &self.shape {
            Shape::Arrow {
                from,
                to,
                style,
                bend,
                ends,
            } if style.is_dimension() => {
                Some((Dimension::new(*from, *to, *bend, *ends, self.width), *style))
            }
            _ => None,
        }
    }

    /// Droite qui porte le texte d'une flèche : celle de la cote, ou la corde d'une
    /// autre flèche (de `from` à `to`). `None` : pas une flèche.
    pub fn label_line(&self) -> Option<Dimension> {
        match &self.shape {
            Shape::Arrow {
                from,
                to,
                style,
                bend,
                ends,
            } => {
                let bend = if style.is_dimension() { *bend } else { None };
                Some(Dimension::new(*from, *to, bend, *ends, self.width))
            }
            _ => None,
        }
    }

    /// Texte d'une flèche (cote ou non), posé (`None` : pas de texte, ou texte vide).
    pub fn label_box(&self, text_size: impl TextSize) -> Option<LabelBox> {
        let label = self
            .dimension_label
            .as_ref()
            .filter(|l| !l.text.trim().is_empty())?;
        let d = self.label_line()?;
        let measure = crate::fonts::styled(&self.text_style, &text_size);
        let (width, height) = measure(&label.text, label.size);
        Some(LabelBox {
            center: d.label_center(label),
            angle: label
                .angle
                .map_or_else(|| readable_angle(d.from, d.to), f32::to_radians),
            width,
            height,
        })
    }

    /// Bloc d'un texte ([`Shape::Text`]) comme une boîte tournée autour de son
    /// centre (angle [`Self::rotation`]).
    pub fn text_turn(&self, text_size: impl TextSize) -> Option<LabelBox> {
        let Shape::Text { .. } = self.shape else {
            return None;
        };
        let b = self.text_plain_box(&text_size)?;
        Some(LabelBox {
            center: b.center(),
            angle: self.rotation.to_radians(),
            width: b.width(),
            height: b.height(),
        })
    }

    /// Cadre d'un texte avant rotation (fond compris s'il en a un).
    fn text_plain_box(&self, text_size: impl TextSize) -> Option<Bounds> {
        let Shape::Text {
            at,
            text,
            size,
            boxed,
        } = &self.shape
        else {
            return None;
        };
        let measure = crate::fonts::styled(&self.text_style, &text_size);
        let (w, h) = self.text_block(text, *size, &measure);
        let (px, py) = if *boxed {
            text_padding(*size)
        } else {
            (0.0, 0.0)
        };
        Some(Bounds {
            min: at.offset(-px, -py),
            max: at.offset(w + px, h + py),
        })
    }

    /// Texte tourné ?
    pub fn is_turned(&self) -> bool {
        matches!(self.shape, Shape::Text { .. }) && self.rotation != 0.0
    }

    /// La poignée `index` fait-elle tourner un texte (celui d'une cote compris) ?
    pub fn is_rotation_handle(&self, index: usize) -> bool {
        match &self.shape {
            Shape::Text { .. } => index == 0,
            Shape::Arrow { .. } if self.labelled().is_some() => index + 1 == self.handles().len(),
            _ => false,
        }
    }

    /// Arrondit la rotation tirée par la poignée `index` au multiple de `step` degrés.
    pub fn snap_rotation(&mut self, index: usize, step: f32) {
        if !self.is_rotation_handle(index) {
            return;
        }
        let snap = |a: f32| normalize_degrees((a / step).round() * step);
        match &mut self.shape {
            Shape::Text { .. } => self.rotation = snap(self.rotation),
            _ => {
                if let Some(l) = &mut self.dimension_label {
                    l.angle = l.angle.map(snap);
                }
            }
        }
    }

    /// Partie du trait d'une cote coupée sous son texte (distances depuis le premier
    /// bout), quand le texte est posé dessus.
    pub fn label_gap(&self, text_size: impl TextSize) -> Option<(f32, f32)> {
        let b = self.label_box(text_size)?;
        let label = self.dimension_label.as_ref()?;
        let d = self.label_line()?;
        // Demi-étendue du texte (tourné ou non) le long du trait et en travers.
        let delta = b.angle - (d.to.y - d.from.y).atan2(d.to.x - d.from.x);
        let (s, c) = delta.sin_cos();
        let (hw, hh) = (b.width / 2.0, b.height / 2.0);
        let along = (hw * c).abs() + (hh * s).abs();
        let across = (hw * s).abs() + (hh * c).abs();
        if label.across.abs() > across + self.width / 2.0 {
            return None;
        }
        let at = label.along * d.length();
        let pad = label.size * 0.3;
        Some((at - along - pad, at + along + pad))
    }

    /// Couleur, épaisseur et type de trait des lignes de rappel d'une cote.
    pub fn extension_paint(&self, side: usize) -> (Rgba, f32, LineStyle) {
        let s = self.extension_part(side);
        (
            s.color.unwrap_or(self.color),
            s.width.unwrap_or((self.width * 0.5).max(1.0)),
            s.dash.unwrap_or(LineStyle::Solid),
        )
    }

    /// Réglages de la ligne de rappel `side` (0 : premier bout, 1 : second).
    pub fn extension_part(&self, side: usize) -> PartStyle {
        match (side, self.extension_end) {
            (1, Some(end)) => end,
            _ => self.extension_style,
        }
    }

    /// Réglages modifiables de la ligne de rappel `side` seule : l'autre garde les
    /// siens.
    pub fn extension_part_mut(&mut self, side: usize) -> &mut PartStyle {
        let shared = self.extension_style;
        let end = self.extension_end.get_or_insert(shared);
        if side == 1 {
            end
        } else {
            &mut self.extension_style
        }
    }

    /// Texte non vide d'une flèche (cote ou non).
    pub fn labelled(&self) -> Option<&DimensionLabel> {
        self.dimension_label
            .as_ref()
            .filter(|l| !l.text.trim().is_empty() && self.label_line().is_some())
    }

    /// Couleur du texte d'une cote.
    pub fn label_color(&self) -> Rgba {
        self.dimension_label
            .as_ref()
            .and_then(|l| l.color)
            .unwrap_or(self.color)
    }

    /// Texte d'un [`Shape::Text`] tel qu'affiché : avec les retours à la ligne
    /// automatiques de sa largeur ([`Annotation::text_width`]).
    pub fn shown_text<'a>(
        &self,
        text: &'a str,
        size: f32,
        measure: &impl Fn(&str, f32) -> (f32, f32),
    ) -> std::borrow::Cow<'a, str> {
        match self.text_width {
            Some(width) if matches!(self.shape, Shape::Text { .. }) => {
                std::borrow::Cow::Owned(wrap_text(text, size, width, measure))
            }
            _ => std::borrow::Cow::Borrowed(text),
        }
    }

    /// Largeur et hauteur du bloc d'un [`Shape::Text`] : la largeur réglée s'il en
    /// a une (un mot plus large qu'elle l'élargit), sinon celle du texte.
    pub fn text_block(
        &self,
        text: &str,
        size: f32,
        measure: &impl Fn(&str, f32) -> (f32, f32),
    ) -> (f32, f32) {
        let (w, h) = measure(&self.shown_text(text, size, measure), size);
        (self.text_width.map_or(w, |tw| tw.max(w)), h)
    }

    /// Étire un texte jusqu'au cadre `to` : la largeur change (retour à la
    /// ligne), la taille de police non. Le bord gauche suit le cadre.
    pub fn set_text_width(&mut self, to: Bounds) {
        if let Shape::Text {
            at, size, boxed, ..
        } = &mut self.shape
        {
            let pad = if *boxed { text_padding(*size).0 } else { 0.0 };
            at.x = to.min.x + pad;
            self.text_width = Some((to.width() - 2.0 * pad).max(*size));
        }
    }

    /// Remplissage effectif, de -1 (tout l'extérieur) à 1 (tout l'intérieur).
    pub fn fill_amount(&self) -> f32 {
        if !matches!(
            self.shape,
            Shape::Rect { .. } | Shape::Ellipse { .. } | Shape::Polygon { .. }
        ) {
            0.0
        } else if self.fill_level != 0.0 {
            self.fill_level.clamp(-1.0, 1.0)
        } else if self.fill {
            1.0
        } else {
            0.0
        }
    }
}

// --- Lot « Éditeur : annotations » : types des nouvelles options ---------------------

fn opaque() -> f32 {
    1.0
}

fn is_opaque(v: &f32) -> bool {
    *v >= 1.0
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// Type de trait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineStyle {
    #[default]
    Solid,
    /// Pointillé.
    Dotted,
    /// Tiret-point.
    DashDot,
}

/// Alignement des lignes d'un texte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// Lueur autour d'un texte, pour le lire sur n'importe quel fond. Remplace le liseré
/// contrasté du texte simple.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Glow {
    pub color: Rgba,
    /// Épaisseur, en pixels de l'image.
    pub size: f32,
    /// Flou, en pixels de l'image.
    pub blur: f32,
}

/// Options du texte (textes et bulles).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TextStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub align: TextAlign,
    pub glow: Option<Glow>,
    /// Police installée sur l'ordinateur (D14) ; par défaut Outfit, la police de Snappy.
    #[serde(skip_serializing_if = "crate::fonts::FontName::is_default")]
    pub font: crate::fonts::FontName,
    /// Contour de la couleur contrastée autour d'un texte sans fond. `None` : texte
    /// enregistré avant ce réglage, qui garde son contour ; les nouveaux textes
    /// reçoivent `Some(false)` (voir [`TextStyle::has_outline`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outline: Option<bool>,
}

impl TextStyle {
    /// Le texte sans fond est entouré d'un contour (comme tous les textes d'avant
    /// le réglage).
    pub fn has_outline(&self) -> bool {
        self.outline.unwrap_or(true)
    }
}

/// Type de bulle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BubbleKind {
    /// Bulle de dialogue avec sa pointe.
    #[default]
    Tail,
    /// Bulle arrondie sans pointe.
    NoTail,
    /// Cadre simple, coins à peine arrondis, sans pointe.
    Simple,
}

/// Format du numéro d'une pastille.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepFormat {
    /// 1, 2, 3…
    #[default]
    Number,
    /// A, B, C… (puis AA, AB…)
    Letter,
    /// i, ii, iii…
    Roman,
}

/// Lien d'une pastille vers l'élément désigné.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepTail {
    /// Pointe pleine (rendu d'origine).
    #[default]
    Pointer,
    /// Trait terminé par un point.
    Line,
    /// Trait terminé par une pointe de flèche.
    Arrow,
    /// Épingle : la pastille devient une punaise pointée vers le bas.
    Pin,
    /// Aucun lien, même si une pointe a été tirée.
    Hidden,
}

/// Bout d'une ligne brisée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndShape {
    #[default]
    Plain,
    Arrow,
    Round,
}

/// Côté de la pointe d'une accolade : { } ︵ ︶.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BracketSide {
    #[default]
    Left,
    Right,
    Top,
    Bottom,
}

/// Texte du numéro `n` d'une pastille dans ce format.
pub fn step_label(n: u32, format: StepFormat) -> String {
    match format {
        StepFormat::Number => n.to_string(),
        StepFormat::Letter => {
            // 1 → A, 26 → Z, 27 → AA (comme les colonnes d'un tableur).
            let mut n = n.max(1);
            let mut out = Vec::new();
            while n > 0 {
                n -= 1;
                out.push(char::from(b'A' + (n % 26) as u8));
                n /= 26;
            }
            out.iter().rev().collect()
        }
        StepFormat::Roman => {
            const TABLE: [(u32, &str); 13] = [
                (1000, "m"),
                (900, "cm"),
                (500, "d"),
                (400, "cd"),
                (100, "c"),
                (90, "xc"),
                (50, "l"),
                (40, "xl"),
                (10, "x"),
                (9, "ix"),
                (5, "v"),
                (4, "iv"),
                (1, "i"),
            ];
            let mut n = n.clamp(1, 3999);
            let mut out = String::new();
            for (value, digits) in TABLE {
                while n >= value {
                    out.push_str(digits);
                    n -= value;
                }
            }
            out
        }
    }
}

/// Pointe d'une pastille en épingle.
pub fn pin_tip(at: Pt, radius: f32) -> Pt {
    at.offset(0.0, radius * 1.9)
}

/// Cadre d'un tampon texte centré sur `at`.
pub fn label_box(at: Pt, text: &str, size: f32, text_size: &impl TextSize) -> Bounds {
    let (w, h) = text_size(text, size);
    let (px, py) = (size * 0.6, size * 0.3);
    Bounds {
        min: at.offset(-w / 2.0 - px, -h / 2.0 - py),
        max: at.offset(w / 2.0 + px, h / 2.0 + py),
    }
}

/// Le point est-il dans le polygone (règle pair-impair) ?
fn inside_polygon(p: Pt, points: &[Pt]) -> bool {
    let mut inside = false;
    let n = points.len();
    for i in 0..n {
        let (a, b) = (points[i], points[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

/// Coin opposé à `fixed` d'un rectangle tiré vers `p` qui garde le rapport largeur /
/// hauteur `ratio`.
pub fn keep_ratio(fixed: Pt, p: Pt, ratio: f32) -> Pt {
    if ratio <= 0.0 || !ratio.is_finite() {
        return p;
    }
    let (dx, dy) = (p.x - fixed.x, p.y - fixed.y);
    let (w, h) = if dx.abs() / ratio > dy.abs() {
        (dx.abs(), dx.abs() / ratio)
    } else {
        (dy.abs() * ratio, dy.abs())
    };
    let sign = |v: f32| if v < 0.0 { -1.0 } else { 1.0 };
    Pt::new(fixed.x + w * sign(dx), fixed.y + h * sign(dy))
}

/// Alignement d'une sélection de plusieurs annotations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
}

/// Décalages (dx, dy) qui alignent chaque boîte sur un bord ou le milieu de leur
/// ensemble.
pub fn align_offsets(boxes: &[Bounds], how: Align) -> Vec<(f32, f32)> {
    let Some(all) = boxes.iter().copied().reduce(Bounds::union) else {
        return Vec::new();
    };
    boxes
        .iter()
        .map(|b| match how {
            Align::Left => (all.min.x - b.min.x, 0.0),
            Align::Center => (all.center().x - b.center().x, 0.0),
            Align::Right => (all.max.x - b.max.x, 0.0),
            Align::Top => (0.0, all.min.y - b.min.y),
            Align::Middle => (0.0, all.center().y - b.center().y),
            Align::Bottom => (0.0, all.max.y - b.max.y),
        })
        .collect()
}

/// Décalages qui répartissent les boîtes avec des écarts égaux, les deux extrêmes
/// restant en place (`horizontal` : de gauche à droite, sinon de haut en bas).
pub fn distribute_offsets(boxes: &[Bounds], horizontal: bool) -> Vec<(f32, f32)> {
    let n = boxes.len();
    let mut out = vec![(0.0, 0.0); n];
    if n < 3 {
        return out;
    }
    let lo = |b: &Bounds| if horizontal { b.min.x } else { b.min.y };
    let size = |b: &Bounds| if horizontal { b.width() } else { b.height() };
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&i, &j| lo(&boxes[i]).total_cmp(&lo(&boxes[j])));
    let first = lo(&boxes[order[0]]);
    let end = boxes
        .iter()
        .map(|b| lo(b) + size(b))
        .fold(f32::MIN, f32::max);
    let total: f32 = boxes.iter().map(size).sum();
    let gap = (end - first - total) / (n - 1) as f32;
    let mut pos = first;
    for &i in &order {
        let d = pos - lo(&boxes[i]);
        out[i] = if horizontal { (d, 0.0) } else { (0.0, d) };
        pos += size(&boxes[i]) + gap;
    }
    out
}

/// Rectangle aligné, `min` en haut à gauche.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: Pt,
    pub max: Pt,
}

impl Bounds {
    pub fn from_corners(a: Pt, b: Pt) -> Self {
        Self {
            min: Pt::new(a.x.min(b.x), a.y.min(b.y)),
            max: Pt::new(a.x.max(b.x), a.y.max(b.y)),
        }
    }

    pub fn from_points(points: impl IntoIterator<Item = Pt>) -> Option<Self> {
        let mut it = points.into_iter();
        let first = it.next()?;
        Some(it.fold(
            Self {
                min: first,
                max: first,
            },
            |b, p| Self {
                min: Pt::new(b.min.x.min(p.x), b.min.y.min(p.y)),
                max: Pt::new(b.max.x.max(p.x), b.max.y.max(p.y)),
            },
        ))
    }

    pub fn union(self, other: Bounds) -> Self {
        Self::from_points([self.min, self.max, other.min, other.max]).unwrap_or(self)
    }

    pub fn width(&self) -> f32 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f32 {
        self.max.y - self.min.y
    }

    pub fn center(&self) -> Pt {
        self.min.lerp(self.max, 0.5)
    }

    pub fn expand(self, by: f32) -> Self {
        Self {
            min: self.min.offset(-by, -by),
            max: self.max.offset(by, by),
        }
    }

    pub fn contains(&self, p: Pt) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }

    /// Les 4 coins, dans l'ordre : haut gauche, haut droit, bas droit, bas gauche.
    pub fn corners(&self) -> [Pt; 4] {
        [
            self.min,
            Pt::new(self.max.x, self.min.y),
            self.max,
            Pt::new(self.min.x, self.max.y),
        ]
    }
}

/// Rayon d'une pastille numérotée pour une épaisseur de trait donnée.
pub fn step_radius(width: f32) -> f32 {
    (width * 3.5).max(14.0)
}

/// Marges intérieures d'un texte sur fond ou d'une bulle, pour une taille de police.
pub fn text_padding(size: f32) -> (f32, f32) {
    (size * 0.45, size * 0.28)
}

/// Point de contrôle de la courbe quadratique qui passe par `bend` à mi-chemin.
pub fn bend_control(from: Pt, to: Pt, bend: Pt) -> Pt {
    let mid = from.lerp(to, 0.5);
    Pt::new(2.0 * bend.x - mid.x, 2.0 * bend.y - mid.y)
}

/// Points le long d'une flèche (droite ou courbée), pour le tracé et la sélection.
pub fn arrow_points(from: Pt, to: Pt, bend: Option<Pt>) -> Vec<Pt> {
    match bend {
        None => vec![from, to],
        Some(b) => {
            let c = bend_control(from, to, b);
            (0..=24)
                .map(|i| {
                    let t = i as f32 / 24.0;
                    let u = 1.0 - t;
                    Pt::new(
                        u * u * from.x + 2.0 * u * t * c.x + t * t * to.x,
                        u * u * from.y + 2.0 * u * t * c.y + t * t * to.y,
                    )
                })
                .collect()
        }
    }
}

/// Position par défaut de la poignée de pointe d'une pastille sans pointe.
pub fn step_tail_handle(at: Pt, radius: f32) -> Pt {
    let r = radius * 1.6;
    at.offset(r, r)
}

/// Distance d'un point à un segment.
fn dist_to_segment(p: Pt, a: Pt, b: Pt) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return p.dist(a);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0);
    p.dist(Pt::new(a.x + t * dx, a.y + t * dy))
}

fn dist_to_polyline(p: Pt, points: &[Pt]) -> f32 {
    match points {
        [] => f32::INFINITY,
        [only] => p.dist(*only),
        _ => points
            .windows(2)
            .map(|w| dist_to_segment(p, w[0], w[1]))
            .fold(f32::INFINITY, f32::min),
    }
}

// --- Lot « Aperçus et tampons » : tampons dessinés plus larges que hauts ------------

/// Préfixe d'un tampon encreur (`tampon:APPROUVÉ`).
pub const RUBBER_PREFIX: &str = "tampon:";
/// Préfixe d'un pointeur avec une étiquette bleue (`pastille:Cliquez ici`).
pub const PILL_PREFIX: &str = "pastille:";
/// Pastille « new » (dessin plus large que haut).
pub const NEW_PILL: &str = "dessin:new-pilule";

/// Cadre d'un tampon centré sur `at`, de hauteur `size`. Carré pour les icônes ;
/// plus large pour les tampons encreurs, les pointeurs à étiquette et la pastille
/// « new ».
pub fn stamp_box(at: Pt, icon: &str, size: f32, text_size: &impl TextSize) -> Bounds {
    let width = if let Some(text) = icon.strip_prefix(RUBBER_PREFIX) {
        text_size(text, size * 0.5).0 + size * 0.8
    } else if let Some(text) = icon.strip_prefix(PILL_PREFIX) {
        size * 0.36 + text_size(text, size * 0.27).0 + size * 0.42
    } else if icon == NEW_PILL {
        size * 1.9
    } else {
        size
    };
    Bounds {
        min: at.offset(-width / 2.0, -size / 2.0),
        max: at.offset(width / 2.0, size / 2.0),
    }
}

/// Mesure d'un texte : `(largeur, hauteur)` pour un texte et une taille de police.
/// Fournie par le moteur de rendu, seul à connaître la police.
pub trait TextSize: Fn(&str, f32) -> (f32, f32) {}
impl<F: Fn(&str, f32) -> (f32, f32)> TextSize for F {}

impl Annotation {
    /// Boîte englobante, sans l'épaisseur du trait.
    pub fn bounds(&self, text_size: impl TextSize) -> Bounds {
        let r = |a: Pt, b: Pt| Bounds::from_corners(a, b);
        match &self.shape {
            Shape::Arrow {
                from,
                to,
                style,
                bend,
                ends,
            } if style.is_dimension() => {
                let d = Dimension::new(*from, *to, *bend, *ends, self.width);
                let [a, b] = if *style == ArrowStyle::Inward {
                    d.line()
                } else {
                    [*from, *to]
                };
                let [e1, e2] = d.extensions();
                let label = self.label_box(&text_size).map(|l| l.corners());
                Bounds::from_points(
                    [a, b, e1[0], e1[1], e2[0], e2[1]]
                        .into_iter()
                        .chain(label.into_iter().flatten()),
                )
                .unwrap_or(r(a, b))
            }
            Shape::Arrow { from, to, bend, .. } => {
                let label = self.label_box(&text_size).map(|l| l.corners());
                Bounds::from_points(
                    arrow_points(*from, *to, *bend)
                        .into_iter()
                        .chain(label.into_iter().flatten()),
                )
                .unwrap_or(r(*from, *to))
            }
            Shape::Line { from, to } => r(*from, *to),
            Shape::Rect { a, b, .. }
            | Shape::Ellipse { a, b }
            | Shape::Highlight { a, b }
            | Shape::Spotlight { a, b }
            | Shape::Pixelate { a, b }
            | Shape::Blur { a, b } => r(*a, *b),
            Shape::Pen { points } => {
                Bounds::from_points(points.iter().copied()).unwrap_or(Bounds {
                    min: Pt::default(),
                    max: Pt::default(),
                })
            }
            Shape::Text { at, .. } => {
                let plain = self.text_plain_box(&text_size).unwrap_or(r(*at, *at));
                match self.text_turn(&text_size) {
                    Some(turn) if self.rotation != 0.0 => {
                        Bounds::from_points(turn.corners()).unwrap_or(plain)
                    }
                    _ => plain,
                }
            }
            Shape::Bubble { at, tail, .. } => {
                let b = self.bubble_frame(&text_size).unwrap_or(r(*at, *at));
                if self.bubble == BubbleKind::Tail {
                    b.union(r(*tail, *tail))
                } else {
                    b
                }
            }
            Shape::Step { at, tail, .. } => {
                let rad = self.step_metrics(&text_size).map_or(0.0, |m| m.0);
                let b = Bounds {
                    min: at.offset(-rad, -rad),
                    max: at.offset(rad, rad),
                };
                match (self.step_tail, tail) {
                    (StepTail::Pin, _) => {
                        let tip = pin_tip(*at, rad);
                        b.union(r(tip, tip))
                    }
                    (StepTail::Hidden, _) | (_, None) => b,
                    (_, Some(t)) => b.union(r(*t, *t)),
                }
            }
            Shape::Polygon { points, .. } => {
                Bounds::from_points(points.iter().copied()).unwrap_or(Bounds {
                    min: Pt::default(),
                    max: Pt::default(),
                })
            }
            Shape::Bracket { a, b, .. } | Shape::Image { a, b, .. } => r(*a, *b),
            Shape::Label { at, text, size } => label_box(*at, text, *size, &text_size),
            Shape::Magnifier {
                source,
                radius,
                at,
                zoom,
            } => {
                let lens = radius * zoom;
                Bounds {
                    min: source.offset(-radius, -radius),
                    max: source.offset(*radius, *radius),
                }
                .union(Bounds {
                    min: at.offset(-lens, -lens),
                    max: at.offset(lens, lens),
                })
            }
            Shape::Stamp { at, icon, size } => stamp_box(*at, icon, *size, &text_size),
        }
    }

    /// Le point `p` touche-t-il l'annotation, à `tolerance` pixels près ?
    /// Les formes pleines se prennent partout, les contours seulement sur le trait.
    pub fn hit(&self, p: Pt, tolerance: f32, text_size: impl TextSize) -> bool {
        let reach = tolerance + self.width / 2.0;
        match &self.shape {
            Shape::Arrow {
                from,
                to,
                bend,
                style,
                ends,
            } => {
                let extra = if *style == ArrowStyle::Big {
                    self.width * 2.0
                } else {
                    0.0
                };
                let d = Dimension::new(*from, *to, *bend, *ends, self.width);
                let line = match style {
                    ArrowStyle::Inward => d.line().to_vec(),
                    ArrowStyle::Dimension => vec![*from, *to],
                    _ => arrow_points(*from, *to, *bend),
                };
                let on_extension = style.is_dimension()
                    && d.extensions()
                        .iter()
                        .any(|[a, b]| dist_to_segment(p, *a, *b) <= tolerance + 1.0);
                let on_label = self
                    .label_box(&text_size)
                    .is_some_and(|l| l.contains(p, tolerance));
                dist_to_polyline(p, &line) <= reach + extra || on_extension || on_label
            }
            Shape::Line { from, to } => dist_to_segment(p, *from, *to) <= reach,
            Shape::Pen { points } => dist_to_polyline(p, points) <= reach,
            Shape::Rect { a, b, .. } if !self.fill => {
                let outer = Bounds::from_corners(*a, *b).expand(reach);
                let inner = Bounds::from_corners(*a, *b).expand(-reach);
                outer.contains(p)
                    && !(inner.width() > 0.0 && inner.height() > 0.0 && inner.contains(p))
            }
            Shape::Ellipse { a, b } => {
                let bounds = Bounds::from_corners(*a, *b);
                let (rx, ry) = (bounds.width() / 2.0, bounds.height() / 2.0);
                if rx <= 0.0 || ry <= 0.0 {
                    return bounds.expand(reach).contains(p);
                }
                let c = bounds.center();
                // Distance approchée au contour : écart radial normalisé.
                let n = (((p.x - c.x) / rx).powi(2) + ((p.y - c.y) / ry).powi(2)).sqrt();
                if self.fill {
                    n <= 1.0 + reach / rx.min(ry)
                } else {
                    (n - 1.0).abs() * rx.min(ry) <= reach
                }
            }
            Shape::Step { at, tail, .. } => {
                let rad = self.step_metrics(&text_size).map_or(0.0, |m| m.0);
                let tail = match self.step_tail {
                    StepTail::Pin => Some(pin_tip(*at, rad)),
                    StepTail::Hidden => None,
                    _ => *tail,
                };
                p.dist(*at) <= rad + tolerance
                    || tail
                        .is_some_and(|t| dist_to_segment(p, *at, t) <= reach.max(tolerance * 2.0))
            }
            Shape::Bubble { at, tail, .. } => {
                let b = self
                    .bubble_frame(&text_size)
                    .unwrap_or(Bounds::from_corners(*at, *at));
                b.expand(tolerance).contains(p)
                    || (self.bubble == BubbleKind::Tail
                        && dist_to_segment(p, b.center(), *tail) <= tolerance * 2.0)
            }
            Shape::Polygon { points, closed, .. } => {
                let mut ring = points.clone();
                if *closed && let Some(first) = points.first() {
                    ring.push(*first);
                }
                dist_to_polyline(p, &ring) <= reach
                    || (self.fill && points.len() >= 3 && inside_polygon(p, points))
            }
            Shape::Bracket { .. } | Shape::Image { .. } | Shape::Label { .. } => {
                self.bounds(text_size).expand(tolerance).contains(p)
            }
            Shape::Magnifier {
                source,
                radius,
                at,
                zoom,
            } => p.dist(*at) <= radius * zoom + tolerance || p.dist(*source) <= radius + tolerance,
            Shape::Rect { .. }
            | Shape::Highlight { .. }
            | Shape::Spotlight { .. }
            | Shape::Pixelate { .. }
            | Shape::Blur { .. }
            | Shape::Text { .. }
            | Shape::Stamp { .. } => match self.text_turn(&text_size) {
                Some(turn) if self.is_turned() => turn.contains(p, tolerance),
                _ => self.bounds(text_size).expand(tolerance).contains(p),
            },
        }
    }

    /// Déplace l'annotation de (`dx`, `dy`) pixels.
    pub fn translate(&mut self, dx: f32, dy: f32) {
        let mv = |p: &mut Pt| *p = p.offset(dx, dy);
        match &mut self.shape {
            Shape::Arrow { from, to, bend, .. } => {
                mv(from);
                mv(to);
                if let Some(b) = bend {
                    mv(b);
                }
            }
            Shape::Line { from, to } => {
                mv(from);
                mv(to);
            }
            Shape::Rect { a, b, .. }
            | Shape::Ellipse { a, b }
            | Shape::Highlight { a, b }
            | Shape::Spotlight { a, b }
            | Shape::Pixelate { a, b }
            | Shape::Blur { a, b } => {
                mv(a);
                mv(b);
            }
            Shape::Pen { points } => points.iter_mut().for_each(mv),
            Shape::Text { at, .. } | Shape::Stamp { at, .. } => mv(at),
            Shape::Bubble { at, tail, .. } => {
                mv(at);
                mv(tail);
            }
            Shape::Step { at, tail, .. } => {
                mv(at);
                if let Some(t) = tail {
                    mv(t);
                }
            }
            Shape::Magnifier { source, at, .. } => {
                mv(source);
                mv(at);
            }
            Shape::Polygon { points, .. } => points.iter_mut().for_each(mv),
            Shape::Bracket { a, b, .. } | Shape::Image { a, b, .. } => {
                mv(a);
                mv(b);
            }
            Shape::Label { at, .. } => mv(at),
        }
    }

    /// Poignées d'édition de l'annotation sélectionnée (extrémités, coins, pointes).
    pub fn handles(&self) -> Vec<Pt> {
        match &self.shape {
            Shape::Arrow {
                from,
                to,
                bend,
                style,
                ends,
            } if style.is_dimension() => {
                let d = Dimension::new(*from, *to, *bend, *ends, self.width);
                let mut h = d.handles(*style == ArrowStyle::Inward);
                // Le texte : sa poignée, puis celle de sa rotation, en dernier.
                if let Some(label) = self.labelled() {
                    h.push(d.label_center(label));
                    if let Some(b) = self.label_box(crate::render::text_size) {
                        h.push(b.knob());
                    }
                }
                h
            }
            Shape::Arrow { from, to, bend, .. } => {
                let mut h = vec![*from, *to, bend.unwrap_or_else(|| from.lerp(*to, 0.5))];
                // Texte de la flèche : sa poignée, puis celle de sa rotation.
                if let (Some(label), Some(d)) = (self.labelled(), self.label_line()) {
                    h.push(d.label_center(label));
                    if let Some(b) = self.label_box(crate::render::text_size) {
                        h.push(b.knob());
                    }
                }
                h
            }
            Shape::Line { from, to } => vec![*from, *to],
            Shape::Rect { a, b, .. }
            | Shape::Ellipse { a, b }
            | Shape::Highlight { a, b }
            | Shape::Spotlight { a, b }
            | Shape::Pixelate { a, b }
            | Shape::Blur { a, b } => Bounds::from_corners(*a, *b).corners().to_vec(),
            // Bulle et pastille : la dernière poignée change leur taille.
            Shape::Bubble { tail, .. } => {
                let mut handles = if self.bubble == BubbleKind::Tail {
                    vec![*tail]
                } else {
                    Vec::new()
                };
                handles.extend(self.bubble_frame(crate::render::text_size).map(|b| b.max));
                handles
            }
            Shape::Step { at, tail, .. } => {
                let r = self
                    .step_metrics(crate::render::text_size)
                    .map_or(0.0, |m| m.0);
                let mut handles = if matches!(self.step_tail, StepTail::Pin | StepTail::Hidden) {
                    Vec::new()
                } else {
                    vec![tail.unwrap_or_else(|| step_tail_handle(*at, r))]
                };
                let k = std::f32::consts::FRAC_1_SQRT_2;
                handles.push(at.offset(-r * k, r * k));
                handles
            }
            Shape::Polygon { points, .. } => points.clone(),
            Shape::Bracket { a, b, .. } | Shape::Image { a, b, .. } => {
                Bounds::from_corners(*a, *b).corners().to_vec()
            }
            Shape::Label { .. } => Vec::new(),
            Shape::Magnifier {
                source,
                radius,
                at,
                zoom,
            } => vec![*source, *at, at.offset(radius * zoom, 0.0)],
            // Texte : la poignée de rotation.
            Shape::Text { .. } => self
                .text_turn(crate::render::text_size)
                .map(|t| vec![t.knob()])
                .unwrap_or_default(),
            Shape::Pen { .. } | Shape::Stamp { .. } => Vec::new(),
        }
    }

    /// Bulle et pastille : taille choisie à la main, d'après la poignée de taille
    /// posée en `p` (la bulle grandit autour de son texte, la pastille autour de son
    /// centre).
    pub fn resize_to(&mut self, p: Pt) {
        match &self.shape {
            Shape::Bubble { .. } => {
                if let Some(auto) = self.bubble_auto(&crate::render::text_size) {
                    let c = auto.center();
                    let w = (2.0 * (p.x - c.x).abs()).max(auto.width());
                    let h = (2.0 * (p.y - c.y).abs()).max(auto.height());
                    self.box_size = Some((w, h));
                }
            }
            Shape::Step { at, .. } => {
                let d = (2.0 * p.dist(*at)).max(8.0);
                self.box_size = Some((d, d));
            }
            _ => {}
        }
    }

    /// Déplace la poignée `index` (voir [`Self::handles`]) au point `p`.
    pub fn move_handle(&mut self, index: usize, p: Pt) {
        let width = self.width;
        // Bulle et pastille : la dernière poignée règle la taille à la main.
        if matches!(self.shape, Shape::Bubble { .. } | Shape::Step { .. })
            && index + 1 == self.handles().len()
        {
            self.resize_to(p);
            return;
        }
        let step_r = self
            .step_metrics(crate::render::text_size)
            .map_or(0.0, |m| m.0);
        match &mut self.shape {
            Shape::Arrow {
                from,
                to,
                bend,
                style,
                ends,
            } if style.is_dimension() => {
                let d = Dimension::new(*from, *to, *bend, *ends, width);
                let label_handle = d.handles(*style == ArrowStyle::Inward).len();
                match &mut self.dimension_label {
                    Some(label) if index == label_handle && !label.text.trim().is_empty() => {
                        (label.along, label.across) = d.label_toward(p);
                    }
                    Some(label) if index == label_handle + 1 && !label.text.trim().is_empty() => {
                        label.angle = Some(knob_angle(d.label_center(label), p));
                    }
                    _ => d.move_handle(index, p, (from, to), bend, ends),
                }
            }
            Shape::Arrow { from, to, bend, .. } if index >= 3 => {
                // Texte de la flèche : 3 le déplace, 4 le tourne.
                let d = Dimension::new(*from, *to, None, DimensionEnds::default(), width);
                if let Some(label) = &mut self.dimension_label {
                    let _ = bend;
                    if index == 3 {
                        (label.along, label.across) = d.label_toward(p);
                    } else {
                        label.angle = Some(knob_angle(d.label_center(label), p));
                    }
                }
            }
            Shape::Arrow { from, to, bend, .. } => match index {
                0 => *from = p,
                1 => *to = p,
                _ => {
                    // Presque alignée : redevient droite.
                    let straight = dist_to_segment(p, *from, *to) < 3.0;
                    *bend = (!straight).then_some(p);
                }
            },
            Shape::Line { from, to } => {
                if index == 0 {
                    *from = p;
                } else {
                    *to = p;
                }
            }
            Shape::Rect { a, b, .. }
            | Shape::Ellipse { a, b }
            | Shape::Highlight { a, b }
            | Shape::Spotlight { a, b }
            | Shape::Pixelate { a, b }
            | Shape::Blur { a, b } => {
                // Le coin opposé reste en place.
                let corners = Bounds::from_corners(*a, *b).corners();
                *a = corners[(index + 2) % 4];
                *b = p;
            }
            Shape::Bubble { tail, .. } => *tail = p,
            Shape::Step { at, tail, .. } => {
                // Ramenée dans la pastille : plus de pointe.
                let inside = p.dist(*at) <= step_r;
                *tail = (!inside).then_some(p);
            }
            Shape::Magnifier {
                source,
                radius,
                at,
                zoom,
            } => match index {
                0 => *source = p,
                1 => *at = p,
                _ => *zoom = (p.dist(*at) / radius.max(1.0)).clamp(1.2, 8.0),
            },
            Shape::Polygon { points, .. } => {
                if let Some(v) = points.get_mut(index) {
                    *v = p;
                }
            }
            Shape::Bracket { a, b, .. } => {
                let corners = Bounds::from_corners(*a, *b).corners();
                *a = corners[(index + 2) % 4];
                *b = p;
            }
            Shape::Image { a, b, ratio, .. } => {
                let corners = Bounds::from_corners(*a, *b).corners();
                *a = corners[(index + 2) % 4];
                *b = keep_ratio(*a, p, *ratio);
            }
            Shape::Text { .. } => {
                if let Some(t) = self.text_turn(crate::render::text_size) {
                    self.rotation = knob_angle(t.center, p);
                }
            }
            Shape::Pen { .. } | Shape::Stamp { .. } | Shape::Label { .. } => {}
        }
    }

    /// Annotation trop petite pour être gardée (simple clic avec un outil de tracé).
    pub fn is_degenerate(&self) -> bool {
        const MIN: f32 = 3.0;
        match &self.shape {
            Shape::Arrow { from, to, .. } | Shape::Line { from, to } => from.dist(*to) < MIN,
            Shape::Rect { a, b, .. }
            | Shape::Ellipse { a, b }
            | Shape::Highlight { a, b }
            | Shape::Spotlight { a, b }
            | Shape::Pixelate { a, b }
            | Shape::Blur { a, b } => {
                let r = Bounds::from_corners(*a, *b);
                r.width() < MIN || r.height() < MIN
            }
            Shape::Pen { points } => points.len() < 2,
            Shape::Text { text, .. } | Shape::Bubble { text, .. } => text.trim().is_empty(),
            Shape::Magnifier { radius, .. } => *radius < MIN,
            Shape::Step { .. } | Shape::Stamp { .. } => false,
            Shape::Polygon { points, .. } => {
                points.len() < 2
                    || Bounds::from_points(points.iter().copied())
                        .is_none_or(|b| b.width().max(b.height()) < MIN)
            }
            Shape::Bracket { a, b, .. } | Shape::Image { a, b, .. } => {
                let r = Bounds::from_corners(*a, *b);
                r.width() < MIN || r.height() < MIN
            }
            Shape::Label { text, .. } => text.trim().is_empty(),
        }
    }

    /// Le rectangle ou l'ellipse a-t-il un effet sur tout l'extérieur ? (Ou la
    /// forme un remplissage de l'extérieur.)
    pub fn affects_outside(&self) -> bool {
        ((self.dim_outside || self.blur_outside)
            && matches!(self.shape, Shape::Rect { .. } | Shape::Ellipse { .. }))
            || self.fill_amount() < 0.0
    }

    /// L'ombre portée a-t-elle un sens pour cette forme ? (Pas pour les effets qui
    /// travaillent sur les pixels.)
    pub fn can_have_shadow(&self) -> bool {
        !matches!(
            self.shape,
            Shape::Highlight { .. }
                | Shape::Spotlight { .. }
                | Shape::Pixelate { .. }
                | Shape::Blur { .. }
        )
    }
}

// --- Poignées de cadre (8 carrés autour de la forme sélectionnée) -------------------

/// Plus petit côté d'un cadre tiré par ses poignées, en pixels de l'image.
const MIN_FRAME: f32 = 4.0;

/// Les 8 poignées d'un cadre : coins et milieux, dans le sens horaire depuis le coin
/// haut gauche (la poignée 2 est le coin haut droit).
pub fn frame_handles(r: Bounds) -> [Pt; 8] {
    let c = r.center();
    [
        r.min,
        Pt::new(c.x, r.min.y),
        Pt::new(r.max.x, r.min.y),
        Pt::new(r.max.x, c.y),
        r.max,
        Pt::new(c.x, r.max.y),
        Pt::new(r.min.x, r.max.y),
        Pt::new(r.min.x, c.y),
    ]
}

/// Nouveau cadre quand la poignée `handle` de `from` est tirée en `p`. Le côté ou le
/// coin opposé reste en place ; on ne passe jamais de l'autre côté. `uniform` : les
/// proportions sont gardées (la poignée d'un bord agrandit dans les deux sens).
pub fn drag_frame(from: Bounds, handle: usize, p: Pt, uniform: bool) -> Bounds {
    let (w, h) = (from.width().max(1.0), from.height().max(1.0));
    if !uniform {
        let (mut min, mut max) = (from.min, from.max);
        if matches!(handle, 0 | 6 | 7) {
            min.x = p.x.min(max.x - MIN_FRAME);
        }
        if matches!(handle, 2..=4) {
            max.x = p.x.max(min.x + MIN_FRAME);
        }
        if matches!(handle, 0..=2) {
            min.y = p.y.min(max.y - MIN_FRAME);
        }
        if matches!(handle, 4..=6) {
            max.y = p.y.max(min.y + MIN_FRAME);
        }
        return Bounds { min, max };
    }
    let anchor = frame_handles(from)[(handle + 4) % 8];
    let (kx, ky) = ((p.x - anchor.x).abs() / w, (p.y - anchor.y).abs() / h);
    let k = match handle {
        1 | 5 => ky,
        3 | 7 => kx,
        _ => kx.max(ky),
    }
    .max(MIN_FRAME / w.min(h));
    let (nw, nh) = (w * k, h * k);
    let c = from.center();
    let x = match handle {
        0 | 6 | 7 => anchor.x - nw,
        2..=4 => anchor.x,
        _ => c.x - nw / 2.0,
    };
    let y = match handle {
        0..=2 => anchor.y - nh,
        4..=6 => anchor.y,
        _ => c.y - nh / 2.0,
    };
    Bounds {
        min: Pt::new(x, y),
        max: Pt::new(x + nw, y + nh),
    }
}

impl Annotation {
    /// Cadre à 8 poignées de la forme, `None` si elle se règle par ses propres points
    /// (flèches, lignes, polygones, bulles, pastilles, loupes).
    pub fn frame(&self, text_size: impl TextSize) -> Option<Bounds> {
        // Texte tourné : pas de cadre à étirer (il tourne par sa poignée).
        if self.is_turned() {
            return None;
        }
        match &self.shape {
            Shape::Rect { .. }
            | Shape::Ellipse { .. }
            | Shape::Highlight { .. }
            | Shape::Spotlight { .. }
            | Shape::Pixelate { .. }
            | Shape::Blur { .. }
            | Shape::Bracket { .. }
            | Shape::Image { .. }
            | Shape::Pen { .. }
            | Shape::Text { .. }
            | Shape::Stamp { .. }
            | Shape::Label { .. } => Some(self.bounds(text_size)),
            _ => None,
        }
    }

    /// La forme garde-t-elle ses proportions quand on tire son cadre ? (Textes,
    /// tampons, images.)
    pub fn keeps_ratio(&self) -> bool {
        matches!(
            self.shape,
            Shape::Text { .. } | Shape::Stamp { .. } | Shape::Label { .. } | Shape::Image { .. }
        )
    }

    /// Étire la forme de son cadre `from` au cadre `to` (voir [`drag_frame`]). Les
    /// textes et tampons changent de taille de police, l'épaisseur du trait ne change
    /// pas.
    pub fn fit(&mut self, from: Bounds, to: Bounds) {
        let ratio = |new: f32, old: f32| if old > 0.01 { new / old } else { 1.0 };
        let (sx, sy) = (
            ratio(to.width(), from.width()),
            ratio(to.height(), from.height()),
        );
        let map = |p: &mut Pt| {
            p.x = to.min.x + (p.x - from.min.x) * sx;
            p.y = to.min.y + (p.y - from.min.y) * sy;
        };
        match &mut self.shape {
            Shape::Rect { a, b, .. }
            | Shape::Ellipse { a, b }
            | Shape::Highlight { a, b }
            | Shape::Spotlight { a, b }
            | Shape::Pixelate { a, b }
            | Shape::Blur { a, b }
            | Shape::Bracket { a, b, .. }
            | Shape::Image { a, b, .. } => {
                map(a);
                map(b);
            }
            Shape::Pen { points } => points.iter_mut().for_each(map),
            Shape::Text { at, size, .. } => {
                map(at);
                let before = *size;
                *size = (*size * sy).max(2.0);
                // Largeur réglée : elle suit, le texte passe à la ligne aux mêmes
                // endroits.
                if let Some(w) = &mut self.text_width {
                    *w *= *size / before.max(0.01);
                }
            }
            Shape::Stamp { at, size, .. } | Shape::Label { at, size, .. } => {
                map(at);
                *size = (*size * sy).max(2.0);
            }
            _ => {}
        }
    }
}

/// Coupe `text` en lignes d'au plus `width` pixels (à la taille `size`) : aux
/// espaces, et à l'intérieur d'un mot plus large que la ligne. Les retours à la
/// ligne tapés sont gardés.
pub fn wrap_text(
    text: &str,
    size: f32,
    width: f32,
    measure: &impl Fn(&str, f32) -> (f32, f32),
) -> String {
    let fits = |s: &str| measure(s, size).0 <= width;
    let mut lines: Vec<String> = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split(' ') {
            let candidate = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if fits(&candidate) {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            // Mot trop large pour une ligne entière : coupé entre deux lettres.
            for c in word.chars() {
                let mut longer = line.clone();
                longer.push(c);
                if !line.is_empty() && !fits(&longer) {
                    lines.push(std::mem::take(&mut line));
                    line.push(c);
                } else {
                    line = longer;
                }
            }
        }
        lines.push(line);
    }
    lines.join("\n")
}

/// Cadre d'une bulle : le texte et ses marges.
pub fn bubble_box(at: Pt, text: &str, size: f32, text_size: &impl TextSize) -> Bounds {
    let (w, h) = text_size(text, size);
    let (px, py) = text_padding(size);
    Bounds {
        min: at.offset(-px, -py),
        max: at.offset(w + px, h + py),
    }
}

/// Annotations d'une capture, telles qu'enregistrées à côté de l'image.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Doc {
    pub annotations: Vec<Annotation>,
    // --- Lot « Capture » ---
    /// Contexte de la capture (§ 3.1 « Save capture context ») : application et
    /// fenêtre d'origine. Seulement si le réglage est activé ; absent des fichiers
    /// sinon (format inchangé).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<CaptureContext>,
    // --- Lot « Éditeur : image et effets » (voir `crate::effects`) ---
    /// Retouches de l'image d'origine (recadrage, rotation…), rejouées dans l'ordre.
    /// Les annotations sont en pixels de l'image retouchée.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<crate::effects::ImageEdit>,
    /// Bordure et effets, appliqués à l'export après les annotations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<crate::effects::BorderEffects>,
    /// Zone de travail automatique : à l'export, l'image s'agrandit (sur ce fond)
    /// pour contenir les annotations qui dépassent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canvas_auto: Option<crate::effects::Background>,
    /// Résolution écrite dans le PNG exporté (métadonnée seule).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dpi: Option<f32>,
    // --- Lot « Éditeur : annotations » : propriétés de l'image (bandeau titre et
    // description au-dessus de l'image, seulement si `show_properties`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub show_properties: bool,
}

// --- Lot « Capture » ---

/// D'où vient une capture : application, titre de la fenêtre, date.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CaptureContext {
    pub app: String,
    pub title: String,
    /// Date et heure locales de la capture, ISO 8601 (`2026-11-24T10:02:37+01:00`).
    pub date: String,
}

impl CaptureContext {
    /// Contexte daté de maintenant.
    pub fn now(app: &str, title: &str) -> Self {
        Self {
            app: app.trim().to_owned(),
            title: title.trim().to_owned(),
            date: jiff::ZonedDateTime::now()
                .strftime("%Y-%m-%dT%H:%M:%S%:z")
                .to_string(),
        }
    }
}

impl Doc {
    /// Le bandeau des propriétés est-il à dessiner ?
    pub fn has_banner(&self) -> bool {
        self.show_properties
            && !(self.title.trim().is_empty() && self.description.trim().is_empty())
    }

    /// Renumérote les pastilles dans l'ordre des annotations (de la plus ancienne à la
    /// plus récente), à partir du plus petit numéro présent. `true` si quelque chose a
    /// changé.
    pub fn renumber_steps(&mut self) -> bool {
        let start = self
            .annotations
            .iter()
            .filter_map(|a| match a.shape {
                Shape::Step { number, .. } => Some(number),
                _ => None,
            })
            .min()
            .unwrap_or(1);
        let mut next = start;
        let mut changed = false;
        for ann in &mut self.annotations {
            if let Shape::Step { number, .. } = &mut ann.shape {
                changed |= *number != next;
                *number = next;
                next += 1;
            }
        }
        changed
    }

    /// Numéro de la prochaine pastille : un de plus que la plus grande.
    pub fn next_step(&self) -> u32 {
        self.annotations
            .iter()
            .filter_map(|a| match a.shape {
                Shape::Step { number, .. } => Some(number),
                _ => None,
            })
            .max()
            .unwrap_or(0)
            + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_text(_: &str, _: f32) -> (f32, f32) {
        (0.0, 0.0)
    }

    fn ann(shape: Shape) -> Annotation {
        Annotation::new(shape, PALETTE[0].0, 4.0)
    }

    #[test]
    fn plain_arrows_carry_a_movable_text() {
        let measure = |t: &str, s: f32| (t.chars().count() as f32 * s * 0.5, s);
        let mut a = ann(arrow(Pt::new(0.0, 0.0), Pt::new(200.0, 0.0)));
        assert_eq!(a.handles().len(), 3);
        let mut label = DimensionLabel::new(20.0);
        label.text = "Titre".into();
        a.dimension_label = Some(label);
        // Texte au milieu du trait, avec ses poignées (déplacer, tourner).
        let b = a.label_box(measure).unwrap();
        assert_eq!((b.center.x, b.center.y), (100.0, 0.0));
        assert_eq!(a.handles().len(), 5);
        assert!(a.is_rotation_handle(4));
        assert!(a.label_gap(measure).is_some());
        a.move_handle(3, Pt::new(50.0, -30.0));
        let b = a.label_box(measure).unwrap();
        assert!((b.center.x - 50.0).abs() < 0.01 && (b.center.y + 30.0).abs() < 0.01);
        // À côté du trait : plus de coupure, et la boîte englobe le texte.
        assert!(a.label_gap(measure).is_none());
        assert!(a.bounds(measure).min.y < -30.0);
        assert!(a.hit(Pt::new(50.0, -30.0), 1.0, measure));
    }

    fn arrow(from: Pt, to: Pt) -> Shape {
        Shape::Arrow {
            from,
            to,
            style: ArrowStyle::Simple,
            bend: None,
            ends: DimensionEnds::default(),
        }
    }

    fn rect(a: Pt, b: Pt) -> Shape {
        Shape::Rect { a, b, radius: 0.0 }
    }

    #[test]
    fn rect_is_hit_on_its_border_only_unless_filled() {
        let mut r = ann(rect(Pt::new(100.0, 100.0), Pt::new(10.0, 10.0)));
        assert!(r.hit(Pt::new(10.0, 50.0), 2.0, no_text));
        assert!(r.hit(Pt::new(55.0, 101.0), 2.0, no_text));
        assert!(!r.hit(Pt::new(55.0, 55.0), 2.0, no_text));
        assert!(!r.hit(Pt::new(150.0, 55.0), 2.0, no_text));
        r.fill = true;
        assert!(r.hit(Pt::new(55.0, 55.0), 2.0, no_text));
    }

    #[test]
    fn ellipse_is_hit_near_its_outline() {
        let e = ann(Shape::Ellipse {
            a: Pt::new(0.0, 0.0),
            b: Pt::new(200.0, 100.0),
        });
        assert!(e.hit(Pt::new(100.0, 1.0), 2.0, no_text));
        assert!(e.hit(Pt::new(199.0, 50.0), 2.0, no_text));
        assert!(!e.hit(Pt::new(100.0, 50.0), 2.0, no_text));
    }

    #[test]
    fn arrow_and_pen_are_hit_along_the_stroke() {
        let a = ann(arrow(Pt::new(0.0, 0.0), Pt::new(100.0, 0.0)));
        assert!(a.hit(Pt::new(50.0, 3.0), 2.0, no_text));
        assert!(!a.hit(Pt::new(50.0, 10.0), 2.0, no_text));
        let p = ann(Shape::Pen {
            points: vec![
                Pt::new(0.0, 0.0),
                Pt::new(0.0, 100.0),
                Pt::new(100.0, 100.0),
            ],
        });
        assert!(p.hit(Pt::new(50.0, 99.0), 2.0, no_text));
        assert!(!p.hit(Pt::new(50.0, 50.0), 2.0, no_text));
    }

    #[test]
    fn a_bent_arrow_passes_through_its_middle_handle() {
        let mut a = ann(arrow(Pt::new(0.0, 0.0), Pt::new(100.0, 0.0)));
        a.move_handle(2, Pt::new(50.0, 40.0));
        let Shape::Arrow { from, to, bend, .. } = &a.shape else {
            unreachable!()
        };
        let pts = arrow_points(*from, *to, *bend);
        assert!(pts.iter().any(|p| p.dist(Pt::new(50.0, 40.0)) < 0.5));
        assert!(a.hit(Pt::new(50.0, 40.0), 2.0, no_text));
        assert!(!a.hit(Pt::new(50.0, 0.0), 2.0, no_text), "plus droite");
        // Ramenée sur la ligne : redevient droite.
        a.move_handle(2, Pt::new(50.0, 1.0));
        assert!(matches!(a.shape, Shape::Arrow { bend: None, .. }));
    }

    #[test]
    fn corner_handles_resize_from_the_opposite_corner() {
        let mut r = ann(rect(Pt::new(10.0, 10.0), Pt::new(50.0, 40.0)));
        assert_eq!(r.handles().len(), 4);
        r.move_handle(2, Pt::new(80.0, 90.0)); // coin bas droit
        let b = r.bounds(no_text);
        assert_eq!((b.min, b.max), (Pt::new(10.0, 10.0), Pt::new(80.0, 90.0)));
        r.move_handle(0, Pt::new(0.0, 5.0)); // coin haut gauche
        let b = r.bounds(no_text);
        assert_eq!((b.min, b.max), (Pt::new(0.0, 5.0), Pt::new(80.0, 90.0)));
    }

    #[test]
    fn frame_handles_stretch_from_the_opposite_side() {
        let r = Bounds::from_corners(Pt::new(10.0, 10.0), Pt::new(50.0, 30.0));
        // Bord droit : seule la largeur change.
        let b = drag_frame(r, 3, Pt::new(90.0, 0.0), false);
        assert_eq!((b.min, b.max), (r.min, Pt::new(90.0, 30.0)));
        // Coin haut gauche : le coin bas droit reste.
        let b = drag_frame(r, 0, Pt::new(0.0, 5.0), false);
        assert_eq!((b.min, b.max), (Pt::new(0.0, 5.0), r.max));
        // Jamais de l'autre côté.
        let b = drag_frame(r, 3, Pt::new(-100.0, 0.0), false);
        assert!(b.width() >= 4.0 && b.min == r.min);
        // Proportions gardées : 40×20 devient 80×40, ancré en haut à gauche.
        let b = drag_frame(r, 4, Pt::new(90.0, 20.0), true);
        assert_eq!((b.min, b.max), (r.min, Pt::new(90.0, 50.0)));
        // Bord du haut, proportions gardées : centré horizontalement.
        let b = drag_frame(r, 1, Pt::new(0.0, -10.0), true);
        assert_eq!((b.min, b.max), (Pt::new(-10.0, -10.0), Pt::new(70.0, 30.0)));
    }

    /// Mesure factice : 10 px par caractère, 12 px par ligne.
    fn mono(text: &str, _: f32) -> (f32, f32) {
        let lines: Vec<&str> = text.split('\n').collect();
        let w = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
        (w as f32 * 10.0, lines.len() as f32 * 12.0)
    }

    #[test]
    fn text_wraps_at_spaces_and_inside_long_words() {
        assert_eq!(
            wrap_text("un deux trois", 10.0, 70.0, &mono),
            "un deux\ntrois"
        );
        assert_eq!(wrap_text("abcdefgh", 10.0, 30.0, &mono), "abc\ndef\ngh");
        // Retours tapés gardés ; texte qui tient : inchangé.
        assert_eq!(wrap_text("a b\nc", 10.0, 200.0, &mono), "a b\nc");
    }

    #[test]
    fn resizing_a_text_frame_scales_the_text() {
        let mut a = ann(Shape::Text {
            at: Pt::new(10.0, 10.0),
            text: "un deux trois".into(),
            size: 10.0,
            boxed: false,
        });
        a.text_width = Some(70.0);
        let from = a.frame(mono).unwrap();
        // Coin bas droit tiré : deux fois plus grand, proportions gardées.
        let to = drag_frame(
            from,
            4,
            Pt::new(from.min.x + from.width() * 2.0, from.max.y),
            true,
        );
        a.fit(from, to);
        let Shape::Text { size, .. } = a.shape else {
            unreachable!()
        };
        assert_eq!(size, 20.0);
        assert_eq!(a.text_width, Some(140.0));
        // Mêmes retours à la ligne (mesure proportionnelle à la taille).
        let scaled = |t: &str, s: f32| {
            let (w, h) = mono(t, s);
            (w * s / 10.0, h * s / 10.0)
        };
        assert_eq!(a.shown_text("un deux trois", 20.0, &scaled), "un deux\ntrois");
        // Et rétréci.
        let from = a.frame(mono).unwrap();
        let to = drag_frame(
            from,
            4,
            Pt::new(
                from.min.x + from.width() / 4.0,
                from.min.y + from.height() / 4.0,
            ),
            true,
        );
        a.fit(from, to);
        let Shape::Text { size, .. } = a.shape else {
            unreachable!()
        };
        assert!(size < 10.0, "{size}");
        // La largeur suit la taille.
        let w = a.text_width.unwrap();
        assert!((w / size - 7.0).abs() < 0.01, "{w} / {size}");
    }

    #[test]
    fn stretching_a_text_sets_its_width_and_keeps_its_size() {
        let mut a = ann(Shape::Text {
            at: Pt::new(10.0, 10.0),
            text: "un deux trois".into(),
            size: 10.0,
            boxed: false,
        });
        // Sans largeur : une seule ligne, comme avant.
        assert_eq!(a.bounds(mono).width(), 130.0);
        let from = a.frame(mono).unwrap();
        a.set_text_width(Bounds::from_corners(from.min, Pt::new(80.0, from.max.y)));
        assert_eq!(a.text_width, Some(70.0));
        let Shape::Text { size, .. } = a.shape else {
            unreachable!()
        };
        assert_eq!(size, 10.0);
        // Deux lignes, cadre de la largeur réglée.
        let b = a.bounds(mono);
        assert_eq!((b.width(), b.height()), (70.0, 24.0));
        assert_eq!(a.shown_text("un deux trois", 10.0, &mono), "un deux\ntrois");
        // Enregistré, puis relu à l'identique ; absent pour un texte sans largeur.
        let json = serde_json::to_string(&a).unwrap();
        assert!(json.contains("text_width"));
        assert_eq!(serde_json::from_str::<Annotation>(&json).unwrap(), a);
        let plain = ann(rect(Pt::new(0.0, 0.0), Pt::new(1.0, 1.0)));
        assert!(
            !serde_json::to_string(&plain)
                .unwrap()
                .contains("text_width")
        );
    }

    #[test]
    fn older_texts_keep_their_outline() {
        // Fichier d'avant le réglage : pas de champ, le contour reste.
        let old: TextStyle = serde_json::from_str("{}").unwrap();
        assert!(old.has_outline());
        let off = TextStyle {
            outline: Some(false),
            ..TextStyle::default()
        };
        assert!(!off.has_outline());
        let back: TextStyle = serde_json::from_str(&serde_json::to_string(&off).unwrap()).unwrap();
        assert_eq!(back, off);
    }

    #[test]
    fn fitting_a_frame_moves_points_and_scales_text() {
        let mut a = ann(rect(Pt::new(10.0, 10.0), Pt::new(50.0, 30.0)));
        let from = a.frame(no_text).unwrap();
        a.fit(
            from,
            Bounds::from_corners(Pt::new(10.0, 10.0), Pt::new(90.0, 30.0)),
        );
        assert_eq!(a.bounds(no_text).max, Pt::new(90.0, 30.0));
        let mut s = ann(Shape::Stamp {
            at: Pt::new(20.0, 20.0),
            icon: "x".into(),
            size: 20.0,
        });
        let from = s.frame(no_text).unwrap();
        assert!(s.keeps_ratio());
        let to = drag_frame(from, 4, Pt::new(50.0, 50.0), true);
        s.fit(from, to);
        assert_eq!(
            s.shape,
            Shape::Stamp {
                at: Pt::new(30.0, 30.0),
                icon: "x".into(),
                size: 40.0,
            }
        );
        // Les flèches gardent leurs poignées à elles.
        assert!(
            ann(arrow(Pt::new(0.0, 0.0), Pt::new(5.0, 5.0)))
                .frame(no_text)
                .is_none()
        );
    }

    #[test]
    fn dimension_handle_sets_the_extension_lines() {
        let mut a = ann(Shape::Arrow {
            from: Pt::new(100.0, 50.0),
            to: Pt::new(0.0, 50.0),
            style: ArrowStyle::Dimension,
            bend: None,
            ends: DimensionEnds::default(),
        });
        let dim = |a: &Annotation| {
            let Shape::Arrow {
                from,
                to,
                bend,
                ends,
                ..
            } = a.shape
            else {
                unreachable!()
            };
            Dimension::new(from, to, bend, ends, 4.0)
        };
        // Tracée de droite à gauche (pointe désignée à gauche) : rappels vers le haut.
        let [e, _] = dim(&a).extensions();
        assert!(e[0].y < 50.0 && e[1].y > 50.0);
        let h = a.handles()[2];
        assert_eq!(h.x, 50.0);
        assert!(h.y < 50.0);
        // La poignée tirée de l'autre côté : rappels vers le bas, de cette longueur.
        a.move_handle(2, Pt::new(70.0, 130.0));
        let [e, f] = dim(&a).extensions();
        assert_eq!(e[0], Pt::new(100.0, 130.0));
        assert_eq!(f[0], Pt::new(0.0, 130.0));
        assert!(a.hit(Pt::new(100.0, 110.0), 3.0, no_text));
        assert!(a.bounds(no_text).max.y >= 130.0);

        // Chaque rappel se règle seul par le bout de sa ligne (poignées 3 et 4)…
        assert_eq!(a.handles().len(), 5);
        a.move_handle(4, Pt::new(-5.0, 90.0));
        let [e, f] = dim(&a).extensions();
        assert_eq!(e[0], Pt::new(100.0, 130.0));
        assert_eq!(f[0], Pt::new(0.0, 90.0));
        // … et la poignée du milieu les décale ensuite ensemble, écart gardé.
        assert_eq!(a.handles()[2], Pt::new(50.0, 110.0));
        a.move_handle(2, Pt::new(50.0, 120.0));
        let [e, f] = dim(&a).extensions();
        assert_eq!((e[0].y, f[0].y), (140.0, 100.0));
        // Le rappel passé de l'autre côté du trait change de côté, seul.
        a.move_handle(3, Pt::new(100.0, 20.0));
        let [e, f] = dim(&a).extensions();
        assert!(e[0].y == 20.0 && e[1].y > 50.0);
        assert_eq!(f[0].y, 100.0);
    }

    #[test]
    fn inward_dimension_tails_have_their_own_handles() {
        let mut a = ann(Shape::Arrow {
            from: Pt::new(100.0, 50.0),
            to: Pt::new(200.0, 50.0),
            style: ArrowStyle::Inward,
            bend: None,
            ends: DimensionEnds::default(),
        });
        let h = a.handles();
        assert_eq!(h.len(), 7);
        assert!(h[5].x < 100.0 && h[6].x > 200.0);
        // Le dépassement de gauche s'allonge, celui de droite reste.
        a.move_handle(5, Pt::new(30.0, 60.0));
        let h = a.handles();
        assert_eq!(h[5], Pt::new(30.0, 50.0));
        assert!(a.hit(Pt::new(35.0, 50.0), 2.0, no_text));
        assert!(a.bounds(no_text).min.x <= 30.0);
        // Jamais plus court que la pointe, qui reste posée sur le trait.
        a.move_handle(6, Pt::new(150.0, 50.0));
        assert_eq!(a.handles()[6].x, 200.0 + dimension_head(4.0));
        let json = serde_json::to_string(&a).unwrap();
        assert!(json.contains("tails"), "{json}");
        // Une cote sans réglage bout par bout s'enregistre comme avant.
        let plain = ann(Shape::Arrow {
            from: Pt::new(0.0, 0.0),
            to: Pt::new(9.0, 0.0),
            style: ArrowStyle::Inward,
            bend: None,
            ends: DimensionEnds::default(),
        });
        assert!(!serde_json::to_string(&plain).unwrap().contains("ends"));
    }

    #[test]
    fn step_tail_appears_and_disappears() {
        let mut s = ann(Shape::Step {
            at: Pt::new(50.0, 50.0),
            number: 1,
            tail: None,
        });
        s.move_handle(0, Pt::new(150.0, 50.0));
        assert!(matches!(s.shape, Shape::Step { tail: Some(_), .. }));
        assert!(s.hit(Pt::new(120.0, 51.0), 2.0, no_text));
        s.move_handle(0, Pt::new(52.0, 50.0));
        assert!(matches!(s.shape, Shape::Step { tail: None, .. }));
    }

    #[test]
    fn translate_moves_every_point() {
        let mut p = ann(Shape::Pen {
            points: vec![Pt::new(1.0, 2.0), Pt::new(3.0, 4.0)],
        });
        p.translate(10.0, -1.0);
        assert_eq!(
            p.shape,
            Shape::Pen {
                points: vec![Pt::new(11.0, 1.0), Pt::new(13.0, 3.0)]
            }
        );
        let mut m = ann(Shape::Magnifier {
            source: Pt::new(0.0, 0.0),
            radius: 10.0,
            at: Pt::new(50.0, 0.0),
            zoom: 2.0,
        });
        m.translate(1.0, 1.0);
        assert!(matches!(m.shape, Shape::Magnifier { source, at, .. }
            if source == Pt::new(1.0, 1.0) && at == Pt::new(51.0, 1.0)));
    }

    #[test]
    fn clicks_without_drag_are_dropped() {
        let p = Pt::new(5.0, 5.0);
        assert!(ann(rect(p, p.offset(1.0, 40.0))).is_degenerate());
        assert!(ann(arrow(p, p)).is_degenerate());
        assert!(
            !ann(Shape::Step {
                at: p,
                number: 1,
                tail: None
            })
            .is_degenerate()
        );
        assert!(
            ann(Shape::Text {
                at: p,
                text: "  ".into(),
                size: 20.0,
                boxed: false,
            })
            .is_degenerate()
        );
    }

    #[test]
    fn steps_count_up_from_the_highest() {
        let mut doc = Doc::default();
        assert_eq!(doc.next_step(), 1);
        for number in [4, 2] {
            doc.annotations.push(ann(Shape::Step {
                at: Pt::default(),
                number,
                tail: None,
            }));
        }
        assert_eq!(doc.next_step(), 5);
    }

    #[test]
    fn doc_round_trips_as_tagged_json() {
        let doc = Doc {
            annotations: vec![ann(Shape::Bubble {
                at: Pt::new(1.0, 2.0),
                text: "Clique ici".into(),
                size: 24.0,
                tail: Pt::new(0.0, 80.0),
            })],
            ..Default::default()
        };
        let json = serde_json::to_string(&doc).unwrap();
        assert!(json.contains(r#""kind":"bubble""#), "{json}");
        assert_eq!(serde_json::from_str::<Doc>(&json).unwrap(), doc);
    }

    #[test]
    fn first_version_files_still_load() {
        let json = r#"{"annotations":[
            {"shape":{"kind":"arrow","from":{"x":0,"y":0},"to":{"x":9,"y":9}},"color":[255,0,0,255],"width":4},
            {"shape":{"kind":"rect","a":{"x":0,"y":0},"b":{"x":9,"y":9}},"color":[255,0,0,255],"width":4},
            {"shape":{"kind":"step","at":{"x":0,"y":0},"number":3},"color":[255,0,0,255],"width":4},
            {"shape":{"kind":"text","at":{"x":0,"y":0},"text":"a","size":20},"color":[255,0,0,255],"width":4}
        ]}"#;
        let doc: Doc = serde_json::from_str(json).unwrap();
        assert_eq!(doc.annotations.len(), 4);
        assert!(matches!(
            doc.annotations[0].shape,
            Shape::Arrow {
                style: ArrowStyle::Simple,
                bend: None,
                ..
            }
        ));
        assert!(!doc.annotations[1].fill && !doc.annotations[1].shadow);
    }

    // --- Lot « Éditeur : annotations » -----------------------------------------------

    /// Fichier écrit par la version actuelle (avant ce lot), toutes formes et options
    /// confondues : il se relit, et se réécrit à l'identique (aucun champ nouveau
    /// n'apparaît tant qu'on ne s'en sert pas).
    #[test]
    fn current_version_files_still_load_and_rewrite_identically() {
        let json = r#"{"annotations":[{"shape":{"kind":"arrow","from":{"x":0.0,"y":0.0},"to":{"x":9.0,"y":9.0},"style":"big","bend":{"x":4.0,"y":1.0}},"color":[255,0,0,255],"width":4.0,"fill":false,"shadow":true},{"shape":{"kind":"line","from":{"x":0.0,"y":0.0},"to":{"x":9.0,"y":9.0}},"color":[0,0,0,255],"width":2.0,"fill":false,"shadow":false},{"shape":{"kind":"rect","a":{"x":0.0,"y":0.0},"b":{"x":9.0,"y":9.0},"radius":12.0},"color":[255,0,0,255],"width":4.0,"fill":true,"shadow":false},{"shape":{"kind":"ellipse","a":{"x":0.0,"y":0.0},"b":{"x":9.0,"y":9.0}},"color":[255,0,0,255],"width":4.0,"fill":false,"shadow":false},{"shape":{"kind":"highlight","a":{"x":0.0,"y":0.0},"b":{"x":9.0,"y":9.0}},"color":[255,214,10,255],"width":4.0,"fill":false,"shadow":false},{"shape":{"kind":"spotlight","a":{"x":0.0,"y":0.0},"b":{"x":9.0,"y":9.0}},"color":[255,0,0,255],"width":4.0,"fill":false,"shadow":false},{"shape":{"kind":"pixelate","a":{"x":0.0,"y":0.0},"b":{"x":9.0,"y":9.0}},"color":[255,0,0,255],"width":4.0,"fill":false,"shadow":false},{"shape":{"kind":"blur","a":{"x":0.0,"y":0.0},"b":{"x":9.0,"y":9.0}},"color":[255,0,0,255],"width":4.0,"fill":false,"shadow":false},{"shape":{"kind":"pen","points":[{"x":0.0,"y":0.0},{"x":3.0,"y":4.0}]},"color":[255,0,0,255],"width":4.0,"fill":false,"shadow":false},{"shape":{"kind":"text","at":{"x":0.0,"y":0.0},"text":"a\nb","size":40.0,"boxed":true},"color":[255,0,0,255],"width":4.0,"fill":false,"shadow":false},{"shape":{"kind":"bubble","at":{"x":1.0,"y":2.0},"text":"Clique","size":24.0,"tail":{"x":0.0,"y":80.0}},"color":[255,0,0,255],"width":4.0,"fill":false,"shadow":false},{"shape":{"kind":"step","at":{"x":0.0,"y":0.0},"number":3,"tail":{"x":40.0,"y":40.0}},"color":[255,0,0,255],"width":4.0,"fill":false,"shadow":false},{"shape":{"kind":"magnifier","source":{"x":10.0,"y":10.0},"radius":20.0,"at":{"x":90.0,"y":10.0},"zoom":2.0},"color":[255,0,0,255],"width":4.0,"fill":false,"shadow":false},{"shape":{"kind":"stamp","at":{"x":10.0,"y":10.0},"icon":"\u{e1c3}","size":80.0},"color":[255,0,0,255],"width":4.0,"fill":false,"shadow":false}]}"#;
        let json = json.replace("\\u{e1c3}", "\u{e1c3}");
        let doc: Doc = serde_json::from_str(&json).unwrap();
        assert_eq!(doc.annotations.len(), 14);
        for a in &doc.annotations {
            assert_eq!(a.opacity, 1.0);
            assert_eq!(a.dash, LineStyle::Solid);
            assert_eq!(a.bubble, BubbleKind::Tail);
            assert_eq!(a.step_tail, StepTail::Pointer);
            assert_eq!(a.text_style, TextStyle::default());
        }
        assert!(!doc.show_properties && doc.title.is_empty());
        assert_eq!(serde_json::to_string(&doc).unwrap(), json);
    }

    #[test]
    fn new_options_and_shapes_round_trip() {
        let mut a = ann(Shape::Polygon {
            points: vec![Pt::new(0.0, 0.0), Pt::new(50.0, 0.0), Pt::new(0.0, 50.0)],
            closed: true,
            start: EndShape::Round,
            end: EndShape::Arrow,
        });
        a.opacity = 0.5;
        a.dash = LineStyle::DashDot;
        a.text_style = TextStyle {
            bold: true,
            italic: true,
            underline: true,
            align: TextAlign::Center,
            glow: Some(Glow {
                color: Rgba::rgb(255, 255, 255),
                size: 4.0,
                blur: 2.0,
            }),
            font: crate::fonts::FontName::new("Georgia"),
            outline: Some(false),
        };
        a.step_format = StepFormat::Roman;
        a.step_tail = StepTail::Pin;
        a.text_color = Some(Rgba::rgb(1, 2, 3));
        let doc = Doc {
            annotations: vec![
                a,
                ann(Shape::Bracket {
                    a: Pt::new(0.0, 0.0),
                    b: Pt::new(10.0, 40.0),
                    side: BracketSide::Bottom,
                }),
                ann(Shape::Image {
                    a: Pt::new(0.0, 0.0),
                    b: Pt::new(20.0, 10.0),
                    file: "image.png".into(),
                    ratio: 2.0,
                }),
                ann(Shape::Label {
                    at: Pt::new(5.0, 5.0),
                    text: "BROUILLON".into(),
                    size: 30.0,
                }),
            ],
            title: "Titre".into(),
            description: "Description".into(),
            show_properties: true,
            ..Doc::default()
        };
        let json = serde_json::to_string(&doc).unwrap();
        assert!(json.contains(r#""file":"image.png""#), "{json}");
        assert!(!json.contains("base64"));
        assert_eq!(serde_json::from_str::<Doc>(&json).unwrap(), doc);
        assert!(doc.has_banner());
    }

    #[test]
    fn step_labels_follow_their_format() {
        let label = |n, f| step_label(n, f);
        assert_eq!(label(12, StepFormat::Number), "12");
        assert_eq!(label(1, StepFormat::Letter), "A");
        assert_eq!(label(26, StepFormat::Letter), "Z");
        assert_eq!(label(28, StepFormat::Letter), "AB");
        assert_eq!(label(4, StepFormat::Roman), "iv");
        assert_eq!(label(14, StepFormat::Roman), "xiv");
    }

    #[test]
    fn renumbering_counts_from_the_lowest_in_order() {
        let mut doc = Doc::default();
        for number in [5, 9, 2] {
            doc.annotations.push(ann(Shape::Step {
                at: Pt::default(),
                number,
                tail: None,
            }));
        }
        doc.annotations
            .insert(1, ann(rect(Pt::default(), Pt::new(9.0, 9.0))));
        assert!(doc.renumber_steps());
        let numbers: Vec<u32> = doc
            .annotations
            .iter()
            .filter_map(|a| match a.shape {
                Shape::Step { number, .. } => Some(number),
                _ => None,
            })
            .collect();
        assert_eq!(numbers, [2, 3, 4]);
        assert!(!doc.renumber_steps());
    }

    #[test]
    fn polygons_are_hit_on_edges_and_inside_when_filled() {
        let mut p = ann(Shape::Polygon {
            points: vec![
                Pt::new(0.0, 0.0),
                Pt::new(100.0, 0.0),
                Pt::new(100.0, 100.0),
            ],
            closed: false,
            start: EndShape::Plain,
            end: EndShape::Plain,
        });
        assert!(p.hit(Pt::new(50.0, 1.0), 2.0, no_text));
        assert!(
            !p.hit(Pt::new(50.0, 50.0), 2.0, no_text),
            "côté fermant absent"
        );
        if let Shape::Polygon { closed, .. } = &mut p.shape {
            *closed = true;
        }
        assert!(p.hit(Pt::new(50.0, 50.0), 2.0, no_text), "côté fermant");
        assert!(!p.hit(Pt::new(80.0, 30.0), 2.0, no_text));
        p.fill = true;
        assert!(p.hit(Pt::new(80.0, 30.0), 2.0, no_text), "intérieur plein");
        p.move_handle(1, Pt::new(120.0, 0.0));
        assert_eq!(p.handles()[1], Pt::new(120.0, 0.0));
    }

    #[test]
    fn images_keep_their_ratio_when_resized() {
        let mut img = ann(Shape::Image {
            a: Pt::new(0.0, 0.0),
            b: Pt::new(40.0, 20.0),
            file: "x.png".into(),
            ratio: 2.0,
        });
        img.move_handle(2, Pt::new(100.0, 30.0));
        let b = img.bounds(no_text);
        assert_eq!((b.min, b.max), (Pt::new(0.0, 0.0), Pt::new(100.0, 50.0)));
        assert_eq!(
            keep_ratio(Pt::new(0.0, 0.0), Pt::new(-10.0, -80.0), 0.5),
            Pt::new(-40.0, -80.0)
        );
    }

    #[test]
    fn tails_follow_the_bubble_and_step_options() {
        let mut b = ann(Shape::Bubble {
            at: Pt::new(0.0, 0.0),
            text: "x".into(),
            size: 10.0,
            tail: Pt::new(0.0, 200.0),
        });
        // La pointe, puis la poignée de taille.
        assert_eq!(b.handles().len(), 2);
        b.bubble = BubbleKind::NoTail;
        assert_eq!(b.handles().len(), 1);
        assert!(b.bounds(no_text).max.y < 100.0, "la pointe ne compte plus");
        let mut s = ann(Shape::Step {
            at: Pt::new(50.0, 50.0),
            number: 1,
            tail: None,
        });
        s.step_tail = StepTail::Pin;
        assert!(s.bounds(no_text).max.y > 50.0 + step_radius(4.0) * 1.5);
        assert_eq!(s.handles().len(), 1, "seule la poignée de taille");
    }

    #[test]
    fn bubbles_follow_their_text_or_a_chosen_size() {
        let measure = |t: &str, s: f32| (t.chars().count() as f32 * s * 0.5, s);
        let mut b = ann(Shape::Bubble {
            at: Pt::new(0.0, 0.0),
            text: "abcd".into(),
            size: 20.0,
            tail: Pt::new(0.0, 200.0),
        });
        let auto = b.bubble_frame(measure).unwrap();
        assert_eq!(auto.width(), 40.0 + 2.0 * text_padding(20.0).0);
        // Agrandie à la main : autour du même centre.
        b.box_size = Some((200.0, 100.0));
        let big = b.bubble_frame(measure).unwrap();
        assert_eq!((big.width(), big.height()), (200.0, 100.0));
        assert!(big.center().dist(auto.center()) < 1e-3);
        // Jamais plus petite que son texte.
        b.box_size = Some((5.0, 5.0));
        assert_eq!(b.bubble_frame(measure).unwrap(), auto);
        // La poignée de taille (la dernière) la règle.
        b.box_size = None;
        let last = b.handles().len() - 1;
        let c = b.bubble_frame(crate::render::text_size).unwrap().center();
        b.move_handle(last, c.offset(150.0, 60.0));
        assert_eq!(b.box_size, Some((300.0, 120.0)));
        assert!(matches!(b.shape, Shape::Bubble { tail, .. } if tail == Pt::new(0.0, 200.0)));
    }

    #[test]
    fn steps_grow_with_their_number_or_take_a_chosen_size() {
        let measure = |t: &str, s: f32| (t.chars().count() as f32 * s * 0.6, s);
        let mut s = ann(Shape::Step {
            at: Pt::new(50.0, 50.0),
            number: 1,
            tail: None,
        });
        let base = step_radius(s.width);
        assert_eq!(
            s.step_metrics(measure).unwrap().0,
            base,
            "un chiffre : comme avant"
        );
        if let Shape::Step { number, .. } = &mut s.shape {
            *number = 12345;
        }
        let (r, size) = s.step_metrics(measure).unwrap();
        assert!(r > base, "le disque grandit pour son numéro");
        assert!(measure("12345", size).0 <= r * 1.6 + 1e-3);
        // Taille choisie : le disque la garde, le numéro se réduit pour tenir.
        s.box_size = Some((20.0, 20.0));
        let (r, size) = s.step_metrics(measure).unwrap();
        assert_eq!(r, 10.0);
        assert!(measure("12345", size).0 <= r * 1.6 + 1e-3);
        // Par la poignée de taille, depuis le centre.
        let last = s.handles().len() - 1;
        s.move_handle(last, Pt::new(80.0, 50.0));
        assert_eq!(s.box_size, Some((60.0, 60.0)));
    }

    #[test]
    fn align_and_distribute_move_the_right_boxes() {
        let boxes = [
            Bounds::from_corners(Pt::new(0.0, 0.0), Pt::new(10.0, 10.0)),
            Bounds::from_corners(Pt::new(30.0, 40.0), Pt::new(50.0, 50.0)),
            Bounds::from_corners(Pt::new(100.0, 5.0), Pt::new(110.0, 15.0)),
        ];
        assert_eq!(
            align_offsets(&boxes, Align::Left),
            [(0.0, 0.0), (-30.0, 0.0), (-100.0, 0.0)]
        );
        assert_eq!(
            align_offsets(&boxes, Align::Bottom),
            [(0.0, 40.0), (0.0, 0.0), (0.0, 35.0)]
        );
        assert_eq!(align_offsets(&boxes, Align::Center)[0], (50.0, 0.0));
        // Largeurs 10 + 20 + 10 sur 110 : écarts de 35.
        let d = distribute_offsets(&boxes, true);
        assert_eq!(d, [(0.0, 0.0), (15.0, 0.0), (0.0, 0.0)]);
        assert_eq!(distribute_offsets(&boxes[..2], true), [(0.0, 0.0); 2]);
    }

    #[test]
    fn colors_read_and_write_hex() {
        assert_eq!(Rgba::from_hex("#C6FF34"), Some(Rgba::rgb(0xc6, 0xff, 0x34)));
        assert_eq!(Rgba::from_hex("0a84ff"), Some(Rgba::rgb(0x0a, 0x84, 0xff)));
        assert_eq!(Rgba::from_hex("#f00"), Some(Rgba::rgb(255, 0, 0)));
        assert_eq!(Rgba::from_hex("#12345"), None);
        assert_eq!(Rgba::from_hex("zzzzzz"), None);
        assert_eq!(Rgba::rgb(0x7f, 0x3a, 0xed).hex(), "#7F3AED");
    }

    #[test]
    fn contrast_picks_a_readable_color() {
        assert_eq!(Rgba::rgb(0xc6, 0xff, 0x34).contrast(), Rgba::rgb(0, 0, 0));
        assert_eq!(
            Rgba::rgb(0x7f, 0x3a, 0xed).contrast(),
            Rgba::rgb(255, 255, 255)
        );
    }

    fn labelled(from: Pt, to: Pt, text: &str) -> Annotation {
        let mut a = ann(Shape::Arrow {
            from,
            to,
            style: ArrowStyle::Dimension,
            bend: None,
            ends: DimensionEnds::default(),
        });
        let mut label = DimensionLabel::new(12.0);
        label.text = text.into();
        a.dimension_label = Some(label);
        a
    }

    #[test]
    fn dimension_label_sits_on_the_line_and_moves_by_its_handle() {
        let mut a = labelled(Pt::new(0.0, 50.0), Pt::new(100.0, 50.0), "12 mm");
        let b = a.label_box(mono).unwrap();
        assert_eq!(b.center, Pt::new(50.0, 50.0));
        assert_eq!(b.angle, 0.0);
        assert_eq!((b.width, b.height), (50.0, 12.0));
        // Posé sur le trait : le trait est coupé sous le texte (plus une marge).
        let (g0, g1) = a.label_gap(mono).unwrap();
        assert!(g0 < 25.0 && g1 > 75.0 && g0 > 15.0 && g1 < 85.0);
        // Sa poignée, avant celle de sa rotation, le déplace ; écarté du trait, le
        // trait est entier.
        let last = a.handles().len() - 2;
        assert_eq!(a.handles()[last], b.center);
        assert!(a.is_rotation_handle(last + 1) && !a.is_rotation_handle(last));
        a.move_handle(last, Pt::new(30.0, 20.0));
        let moved = a.label_box(mono).unwrap();
        assert!(moved.center.dist(Pt::new(30.0, 20.0)) < 1e-3);
        assert!(a.label_gap(mono).is_none());
        // Il suit la cote quand on la déplace ou qu'on en étire un bout.
        a.translate(10.0, 5.0);
        assert!(a.label_box(mono).unwrap().center.dist(Pt::new(40.0, 25.0)) < 1e-3);
        a.move_handle(1, Pt::new(210.0, 55.0));
        assert!(a.label_box(mono).unwrap().center.dist(Pt::new(70.0, 25.0)) < 1e-3);
        // On le touche, il compte dans le cadre.
        assert!(a.hit(Pt::new(70.0, 25.0), 1.0, mono));
        assert!(a.bounds(mono).min.y <= 25.0 - 6.0);
    }

    #[test]
    fn dimension_label_turns_by_its_knob_relative_to_the_image() {
        let mut a = labelled(Pt::new(0.0, 50.0), Pt::new(100.0, 50.0), "12 mm");
        let knob = a.handles().len() - 1;
        // Poignée tirée à droite du centre : le haut du texte regarde à droite, 90°.
        a.move_handle(knob, Pt::new(90.0, 50.0));
        assert_eq!(a.dimension_label.as_ref().unwrap().angle, Some(90.0));
        let b = a.label_box(mono).unwrap();
        assert!((b.angle - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
        // Tourné en travers, le texte coupe le trait sur sa hauteur, pas sa largeur.
        let (g0, g1) = a.label_gap(mono).unwrap();
        assert!(g1 - g0 < 20.0, "{g0}..{g1}");
        // L'angle est par rapport à l'image : la cote tournée ne le change pas.
        a.move_handle(1, Pt::new(0.0, 150.0));
        assert_eq!(a.dimension_label.as_ref().unwrap().angle, Some(90.0));
        // Maj : par pas de 15°.
        a.move_handle(knob, Pt::new(70.0, 37.0));
        a.snap_rotation(knob, 15.0);
        let angle = a.dimension_label.as_ref().unwrap().angle.unwrap();
        assert_eq!(angle % 15.0, 0.0);
    }

    #[test]
    fn text_turns_around_its_center() {
        let mut t = ann(Shape::Text {
            at: Pt::new(10.0, 10.0),
            text: "abcd".into(),
            size: 10.0,
            boxed: false,
        });
        let straight = t.bounds(mono);
        assert_eq!(t.handles().len(), 1, "la poignée de rotation");
        assert!(t.frame(mono).is_some());
        // Poignée tirée sous le centre : texte à l'envers (180°).
        let c = straight.center();
        // La poignée mesure le texte avec la vraie police.
        let real = t.text_turn(crate::render::text_size).unwrap().center;
        t.move_handle(0, real.offset(0.0, 40.0));
        assert_eq!(t.rotation, 180.0);
        t.move_handle(0, real.offset(40.0, 0.0));
        assert_eq!(t.rotation, 90.0);
        // Tourné d'un quart : le cadre devient haut et étroit, autour du même centre.
        let turned = t.bounds(mono);
        assert!((turned.width() - straight.height()).abs() < 1e-3);
        assert!((turned.height() - straight.width()).abs() < 1e-3);
        assert!(turned.center().dist(c) < 1e-3);
        assert!(t.hit(c.offset(0.0, straight.width() / 2.0 - 1.0), 0.5, mono));
        assert!(!t.hit(c.offset(straight.width() / 2.0 - 1.0, 0.0), 0.5, mono));
        // Pas de cadre à étirer, et la rotation est enregistrée.
        assert!(t.frame(mono).is_none());
        let json = serde_json::to_string(&t).unwrap();
        assert_eq!(serde_json::from_str::<Annotation>(&json).unwrap(), t);
        t.rotation = 0.0;
        assert!(!serde_json::to_string(&t).unwrap().contains("rotation"));
    }

    #[test]
    fn empty_dimension_label_draws_nothing() {
        let a = labelled(Pt::new(0.0, 50.0), Pt::new(100.0, 50.0), "  ");
        assert!(a.label_box(mono).is_none());
        assert!(a.label_gap(mono).is_none());
        // Pas de poignée de texte : celles d'une cote ordinaire.
        assert_eq!(a.handles().len(), 5);
    }

    #[test]
    fn dimension_label_is_never_upside_down() {
        use std::f32::consts::FRAC_PI_2;
        let o = Pt::new(0.0, 0.0);
        assert_eq!(readable_angle(o, Pt::new(100.0, 0.0)), 0.0);
        assert!(readable_angle(o, Pt::new(-100.0, 0.0)).abs() < 1e-4);
        // Verticale, dans un sens ou dans l'autre : se lit de bas en haut.
        assert!((readable_angle(o, Pt::new(0.0, -100.0)) + FRAC_PI_2).abs() < 1e-4);
        assert!((readable_angle(o, Pt::new(0.0, 100.0)) + FRAC_PI_2).abs() < 1e-4);
        let a = labelled(Pt::new(100.0, 0.0), Pt::new(0.0, 100.0), "x");
        let b = a.label_box(mono).unwrap();
        assert!((b.angle + std::f32::consts::FRAC_PI_4).abs() < 1e-4);
        // Le texte tourné : touché le long de la cote, pas à côté.
        assert!(b.contains(Pt::new(53.0, 47.0), 0.0));
        assert!(!b.contains(Pt::new(58.0, 58.0), 0.0));
    }

    #[test]
    fn dimension_cut_leaves_the_pieces_outside_the_gap() {
        let a = labelled(Pt::new(0.0, 0.0), Pt::new(100.0, 0.0), "x");
        let (d, _) = a.dimension().unwrap();
        let (p, q) = (Pt::new(0.0, 0.0), Pt::new(100.0, 0.0));
        let xs = |pieces: Vec<[Pt; 2]>| -> Vec<[i32; 2]> {
            pieces
                .iter()
                .map(|[a, b]| [a.x.round() as i32, b.x.round() as i32])
                .collect()
        };
        assert_eq!(xs(d.cut(p, q, None)), vec![[0, 100]]);
        assert_eq!(
            xs(d.cut(p, q, Some((40.0, 60.0)))),
            vec![[0, 40], [60, 100]]
        );
        // Segment pris à l'envers, trou au bout, trou qui couvre tout.
        assert_eq!(xs(d.cut(q, p, Some((90.0, 120.0)))), vec![[0, 90]]);
        assert!(d.cut(p, q, Some((-10.0, 110.0))).is_empty());
    }

    #[test]
    fn dimension_parts_follow_the_arrow_unless_set() {
        let mut a = labelled(Pt::new(0.0, 0.0), Pt::new(100.0, 0.0), "x");
        assert_eq!(a.extension_paint(0), (a.color, 2.0, LineStyle::Solid));
        assert_eq!(a.label_color(), a.color);
        let blue = Rgba::rgb(0, 0, 255);
        a.extension_style = PartStyle {
            color: Some(blue),
            width: Some(5.0),
            dash: Some(LineStyle::Dotted),
            ..PartStyle::default()
        };
        a.dimension_label.as_mut().unwrap().color = Some(blue);
        assert_eq!(a.extension_paint(0), (blue, 5.0, LineStyle::Dotted));
        assert_eq!(a.extension_paint(1), (blue, 5.0, LineStyle::Dotted));
        // Le second rappel réglé seul : le premier ne bouge pas.
        a.extension_part_mut(1).color = Some(Rgba::rgb(0, 255, 0));
        assert_eq!(a.extension_paint(1).0, Rgba::rgb(0, 255, 0));
        assert_eq!(a.extension_paint(0).0, blue);
        a.extension_part_mut(0).width = Some(9.0);
        assert_eq!((a.extension_paint(0).1, a.extension_paint(1).1), (9.0, 5.0));
        assert_eq!(a.label_color(), blue);
        // Enregistrée puis relue à l'identique ; une cote d'avant n'a aucun des champs.
        let json = serde_json::to_string(&a).unwrap();
        assert_eq!(serde_json::from_str::<Annotation>(&json).unwrap(), a);
        let plain = ann(arrow(Pt::new(0.0, 0.0), Pt::new(1.0, 1.0)));
        let json = serde_json::to_string(&plain).unwrap();
        assert!(!json.contains("dimension_label") && !json.contains("extension_style"));
    }
}
