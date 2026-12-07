//! Polices installées sur l'ordinateur, pour les textes et les bulles (D14).
//!
//! Outfit, embarquée, reste la police par défaut : un texte sans police choisie se
//! dessine exactement comme avant. La liste vient de `fontdb` (dossiers de polices de
//! macOS et de Windows), lue une seule fois : à la demande, ou en tâche de fond dès
//! l'ouverture de l'éditeur ([`warm_up`]). Une police absente (projet ouvert sur un
//! autre ordinateur) retombe sur Outfit.
//!
//! Gras et italique : la vraie graisse ou le vrai italique de la famille quand elle
//! les a, sinon le faux gras et la pente de Snappy (comme pour Outfit).

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::sync::{Arc, LazyLock, Mutex};

use ab_glyph::{Font, FontArc, FontRef, FontVec, PxScale};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::model::TextStyle;

/// Nom d'une famille de polices, interné pour que [`TextStyle`] reste `Copy`.
/// La valeur par défaut est Outfit, la police de Snappy. Écrit dans les fichiers
/// sous la forme du nom de la famille (« Helvetica Neue »).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct FontName(u32);

/// Noms déjà vus ; `FontName(i)` désigne `NAMES[i - 1]`.
static NAMES: Mutex<Vec<Arc<str>>> = Mutex::new(Vec::new());

impl FontName {
    /// La police d'une famille ; un nom vide donne Outfit.
    pub fn new(family: &str) -> Self {
        let family = family.trim();
        if family.is_empty() {
            return Self::default();
        }
        let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
        let i = match names.iter().position(|n| &**n == family) {
            Some(i) => i,
            None => {
                names.push(family.into());
                names.len() - 1
            }
        };
        Self(i as u32 + 1)
    }

    /// Outfit, la police de Snappy.
    pub fn is_default(&self) -> bool {
        self.0 == 0
    }

    /// Nom de la famille, `None` pour Outfit.
    pub fn family(self) -> Option<Arc<str>> {
        let i = (self.0 as usize).checked_sub(1)?;
        NAMES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(i)
            .cloned()
    }

    /// Nom à afficher dans l'interface.
    pub fn label(self) -> String {
        self.family()
            .map_or_else(|| DEFAULT_LABEL.to_owned(), |f| f.to_string())
    }
}

/// Nom affiché pour la police par défaut.
pub const DEFAULT_LABEL: &str = "Outfit (Snappy)";

impl fmt::Debug for FontName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FontName({:?})", self.family().as_deref().unwrap_or(""))
    }
}

impl Serialize for FontName {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.family().as_deref().unwrap_or(""))
    }
}

impl<'de> Deserialize<'de> for FontName {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Self::new(&String::deserialize(d)?))
    }
}

/// Polices de l'ordinateur et noms des familles proposées.
struct Library {
    db: fontdb::Database,
    families: Vec<String>,
}

static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    let mut families = BTreeSet::new();
    let mut skipped = BTreeSet::new();
    for face in db.faces() {
        let Some((family, _)) = face.families.first() else {
            continue;
        };
        // Polices cachées du système (« .SF NS ») et de secours.
        if family.starts_with('.') || family == "LastResort" {
            continue;
        }
        if families.contains(family) || skipped.contains(family) {
            continue;
        }
        // Seulement les polices qui écrivent des lettres latines (pas le braille ni
        // les écritures que le texte de Snappy ne sait pas composer).
        let latin = db
            .with_face_data(face.id, |data, index| {
                FontRef::try_from_slice_and_index(data, index)
                    .is_ok_and(|f| f.glyph_id('a').0 != 0 && f.glyph_id('e').0 != 0)
            })
            .unwrap_or(false);
        if latin {
            families.insert(family.clone());
        } else {
            skipped.insert(family.clone());
        }
    }
    let mut families: Vec<String> = families.into_iter().collect();
    families.sort_by_key(|f| f.to_lowercase());
    Library { db, families }
});

/// Lit la liste des polices en tâche de fond, pour que le premier choix soit immédiat.
pub fn warm_up() {
    std::thread::spawn(|| LazyLock::force(&LIBRARY));
}

/// Familles proposées, triées par nom (sans Outfit, la police par défaut).
pub fn families() -> &'static [String] {
    &LIBRARY.families
}

/// Une police chargée, et ce qu'il faut simuler parce que la famille ne l'a pas.
pub struct Face {
    pub font: FontArc,
    /// Pas de graisse grasse dans la famille : faux gras.
    pub fake_bold: bool,
    /// Pas d'italique dans la famille : pente.
    pub fake_italic: bool,
}

type FaceKey = (FontName, bool, bool);
static FACES: LazyLock<Mutex<HashMap<FaceKey, Option<Arc<Face>>>>> =
    LazyLock::new(Default::default);

/// La police d'une famille, en gras ou en italique ; `None` pour Outfit ou une
/// famille absente de l'ordinateur.
pub fn face(name: FontName, bold: bool, italic: bool) -> Option<Arc<Face>> {
    let family = name.family()?;
    let key = (name, bold, italic);
    if let Some(found) = FACES.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return found.clone();
    }
    let found = find(&family, bold, italic).and_then(|(id, fake_bold, fake_italic)| {
        let font = LIBRARY.db.with_face_data(id, |data, index| {
            FontVec::try_from_vec_and_index(data.to_vec(), index).ok()
        })??;
        Some(Arc::new(Face {
            font: FontArc::new(font),
            fake_bold,
            fake_italic,
        }))
    });
    FACES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(key, found.clone());
    found
}

/// La police de `style`, `None` pour Outfit.
pub fn face_of(style: &TextStyle) -> Option<Arc<Face>> {
    face(style.font, style.bold, style.italic)
}

/// Fichier le plus proche dans la famille, et ce qui reste à simuler.
fn find(family: &str, bold: bool, italic: bool) -> Option<(fontdb::ID, bool, bool)> {
    let db = &LIBRARY.db;
    let id = db.query(&fontdb::Query {
        families: &[fontdb::Family::Name(family)],
        weight: if bold {
            fontdb::Weight::BOLD
        } else {
            fontdb::Weight::NORMAL
        },
        stretch: fontdb::Stretch::Normal,
        style: if italic {
            fontdb::Style::Italic
        } else {
            fontdb::Style::Normal
        },
    })?;
    let info = db.face(id)?;
    let fake_bold = bold && info.weight.0 < fontdb::Weight::SEMIBOLD.0;
    let fake_italic = italic && info.style == fontdb::Style::Normal;
    Some((id, fake_bold, fake_italic))
}

/// Données brutes d'une police (pour l'afficher aussi dans l'interface egui pendant
/// la saisie) et son numéro dans une collection `.ttc`.
pub fn face_data(name: FontName, bold: bool, italic: bool) -> Option<(Vec<u8>, u32)> {
    let family = name.family()?;
    let (id, _, _) = find(&family, bold, italic)?;
    LIBRARY
        .db
        .with_face_data(id, |data, index| (data.to_vec(), index))
}

/// Largeur et hauteur d'un texte dans une police (même interligne qu'Outfit).
pub fn measure(font: &FontArc, text: &str, size: f32) -> (f32, f32) {
    let scaled = font.as_scaled(PxScale::from(size));
    let lines: Vec<&str> = text.split('\n').collect();
    let width = lines
        .iter()
        .map(|line| crate::render::line_width(&scaled, line))
        .fold(0.0, f32::max);
    (
        width,
        lines.len() as f32 * size * crate::render::LINE_HEIGHT,
    )
}

/// Taille egui équivalente à une taille Snappy. Snappy compte la taille de police
/// en hauteur ascendante + descendante (ab_glyph), egui en « em » : sans
/// conversion, le texte affiché pendant la saisie était ~25 % plus gros que le
/// rendu.
pub fn egui_size(style: &TextStyle, size: f32) -> f32 {
    let face = face_of(style);
    let font = face.as_ref().map_or(crate::render::outfit(), |f| &f.font);
    let em = font.units_per_em().unwrap_or(1000.0);
    let height = font.height_unscaled();
    if height > 0.0 {
        size * em / height
    } else {
        size
    }
}

/// Mesure d'un texte dans la police de `style`, ou avec `text_size` (Outfit) quand il
/// n'en a pas ou qu'elle manque sur cet ordinateur.
pub fn styled<'a>(
    style: &TextStyle,
    text_size: &'a impl Fn(&str, f32) -> (f32, f32),
) -> impl Fn(&str, f32) -> (f32, f32) + 'a {
    let face = face_of(style);
    move |text, size| match &face {
        Some(face) => measure(&face.font, text, size),
        None => text_size(text, size),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_names_round_trip_and_default_is_outfit() {
        assert!(FontName::default().is_default());
        assert_eq!(FontName::new("  "), FontName::default());
        let a = FontName::new("Helvetica Neue");
        assert_eq!(a, FontName::new("Helvetica Neue"));
        assert_ne!(a, FontName::new("Courier"));
        assert_eq!(a.family().as_deref(), Some("Helvetica Neue"));
        let json = serde_json::to_string(&a).unwrap();
        assert_eq!(json, "\"Helvetica Neue\"");
        assert_eq!(serde_json::from_str::<FontName>(&json).unwrap(), a);
    }

    #[test]
    fn a_missing_font_falls_back_to_outfit() {
        let style = TextStyle {
            font: FontName::new("Police qui n'existe nulle part 42"),
            ..TextStyle::default()
        };
        assert!(face_of(&style).is_none());
        let outfit = |t: &str, s: f32| crate::render::text_size(t, s);
        assert_eq!(styled(&style, &outfit)("abc", 20.0), outfit("abc", 20.0));
    }

    #[test]
    fn system_fonts_are_listed_and_change_the_width() {
        // Un ordinateur de test sans polices (CI Linux minimal) n'a rien à vérifier.
        let Some(family) = families().first().cloned() else {
            return;
        };
        assert!(!families().iter().any(|f| f.starts_with('.')));
        let style = TextStyle {
            font: FontName::new(&family),
            ..TextStyle::default()
        };
        let face = face_of(&style).expect("famille listée chargeable");
        let (w, h) = measure(&face.font, "Snappy", 30.0);
        assert!(w > 0.0 && h > 0.0);
    }

    #[test]
    fn a_text_in_a_system_font_is_drawn_and_measured_with_it() {
        use crate::model::{Annotation, Pt, Rgba, Shape};
        // Une police à chasse fixe se distingue nettement d'Outfit.
        let Some(family) = ["Courier New", "Courier", "Menlo", "Consolas"]
            .into_iter()
            .find(|f| families().iter().any(|g| g == f))
        else {
            return;
        };
        let text = |font: FontName| {
            let mut a = Annotation::new(
                Shape::Text {
                    at: Pt::new(10.0, 10.0),
                    text: "iiiii".into(),
                    size: 30.0,
                    boxed: false,
                },
                Rgba::rgb(220, 30, 30),
                4.0,
            );
            a.text_style.font = font;
            a
        };
        let outfit = text(FontName::default());
        let mono = text(FontName::new(family));
        let w = |a: &Annotation| a.bounds(crate::render::text_size).width();
        assert!(
            w(&mono) > w(&outfit) * 1.3,
            "« iiiii » plus large en chasse fixe"
        );
        let base = image::RgbaImage::from_pixel(300, 80, image::Rgba([255, 255, 255, 255]));
        let a = crate::render::render(&base, &[outfit]);
        let b = crate::render::render(&base, &[mono]);
        assert_ne!(a, b, "dessiné avec la police choisie");
    }
}
