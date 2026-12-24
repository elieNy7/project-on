//! L'habillage **plein cadre** : tout le texte du slide, aussi grand que possible, au milieu d'une
//! image 16:9 transparente. Il se pose sur le panneau de texte d'une scène (le « Cadre doré » de
//! Pgraphics est un panneau 16:9), alors que les sous-titres restent en bas de l'image.
//!
//! Il s'ajoute aux sous-titres sans les changer : son adresse Web est à part, et la source NDI ne
//! le montre que si on le choisit. Rangé dans `settings.json`, section `refonte_3`, clé
//! `plein_cadre` (la 2.x l'ignore).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::graphics::{Font, SubtitleLook, SubtitleStyle};
use crate::{Align, Animation, AnimationKind, BandPosition, Direction, Rgba, VerticalPosition};

/// Les réglages du plein cadre. Les tailles sont pour un écran de 1080 lignes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FullFrame {
    /// La source NDI montre le plein cadre au lieu des sous-titres.
    pub ndi: bool,
    pub family: String,
    pub weight: u16,
    /// La taille la plus grande : un texte long rapetisse jusqu'à tenir dans le cadre.
    pub size: f32,
    pub uppercase: bool,
    pub color: Rgba,
    pub line_height: f32,
    pub align: Align,
    pub position: VerticalPosition,
    /// La marge à gauche et à droite, en pourcentage de la largeur.
    pub margin_x: f32,
    /// La marge en haut et en bas, en pourcentage de la hauteur.
    pub margin_y: f32,
    /// Le flou de l'ombre des lettres (0 : sans ombre).
    pub shadow: f32,
    pub show_reference: bool,
    pub reference_size: f32,
    pub reference_color: Rgba,
    /// Un nouveau slide entre en fondu.
    pub fade: bool,
    /// L'espacement et le contour des lettres : seulement pour le modèle de sous-titres « Plein
    /// écran transparent » ([`FullFrame::of_subtitles`]), qui les règle de son côté.
    #[serde(skip)]
    pub letter_spacing: f32,
    #[serde(skip)]
    pub outline: Option<(Rgba, f32)>,
}

/// L'entrée en fondu d'un nouveau slide plein cadre.
pub const FADE: Animation = Animation { kind: AnimationKind::Fade, duration_ms: 350, direction: Direction::Up };

/// La clé des réglages du plein cadre dans la section `refonte_3`.
pub const KEY: &str = "plein_cadre";

/// Ce que la caméra de la scène « Cadre doré » de Pgraphics cache du panneau de texte, avec son
/// liseré : (à droite de cette part de la largeur, sous cette part de la hauteur).
pub const GOLDEN_CAMERA: (f32, f32) = (0.933, 0.628);

impl Default for FullFrame {
    fn default() -> Self {
        FullFrame {
            ndi: false,
            family: "Montserrat".into(),
            weight: 700,
            size: 120.0,
            uppercase: false,
            color: Rgba::WHITE,
            line_height: 1.1,
            align: Align::Center,
            position: VerticalPosition::Center,
            // La caméra du « Cadre doré » cache les 6,7 % de droite, en bas : à 8 %, le texte
            // centré ne passe jamais dessous.
            margin_x: 8.0,
            margin_y: 8.0,
            shadow: 10.0,
            show_reference: true,
            reference_size: 54.0,
            reference_color: Rgba::rgb(0xf2, 0xd7, 0x8f),
            fade: true,
            letter_spacing: 0.0,
            outline: None,
        }
    }
}

impl FullFrame {
    /// Le modèle de sous-titres « Plein écran transparent », avec ces valeurs.
    pub fn to_subtitles(&self) -> SubtitleStyle {
        let mut font = Font::new(&self.family, self.weight, self.size, self.color);
        font.uppercase = self.uppercase;
        font.letter_spacing = self.letter_spacing;
        font.line_height = self.line_height;
        font.shadow = (self.shadow > 0.0).then_some((Rgba::new(0, 0, 0, 200), self.shadow));
        font.outline = self.outline;
        SubtitleStyle {
            look: SubtitleLook::FullScreen,
            font,
            box_color: Rgba::TRANSPARENT,
            position: match self.position {
                VerticalPosition::Top => BandPosition::Top,
                VerticalPosition::Center => BandPosition::Center,
                VerticalPosition::Bottom => BandPosition::Bottom,
            },
            // Sans effet : le texte prend les lignes qu'il lui faut dans le cadre.
            max_lines: 3,
            width: 100.0 - 2.0 * self.margin_x,
            margin: self.margin_y,
            align: self.align,
            reference_color: Some(self.reference_color),
            reference_scale: self.reference_size / self.size,
            accent: None,
            show_reference: self.show_reference,
            entrance: if self.fade { FADE } else { Animation { kind: AnimationKind::None, ..FADE } },
        }
    }

    /// Le plein cadre d'un style de sous-titres plein écran (son entrée est à part).
    pub fn of_subtitles(style: &SubtitleStyle) -> FullFrame {
        FullFrame {
            ndi: false,
            family: style.font.family.clone(),
            weight: style.font.weight,
            size: style.font.size,
            uppercase: style.font.uppercase,
            color: style.font.color,
            line_height: style.font.line_height,
            align: style.align,
            position: match style.position {
                BandPosition::Top => VerticalPosition::Top,
                BandPosition::Center => VerticalPosition::Center,
                BandPosition::Bottom => VerticalPosition::Bottom,
            },
            margin_x: (100.0 - style.width) / 2.0,
            margin_y: style.margin,
            shadow: style.font.shadow.map_or(0.0, |(_, blur)| blur),
            show_reference: style.show_reference,
            reference_size: style.font.size * style.reference_scale,
            reference_color: style.reference_color(),
            fade: style.entrance.kind != AnimationKind::None,
            letter_spacing: style.font.letter_spacing,
            outline: style.font.outline,
        }
    }

    /// Les réglages lus de la section `refonte_3` ; illisibles ou absents : ceux d'origine.
    pub fn from_section(section: Option<&Value>) -> FullFrame {
        section
            .and_then(|s| s.get(KEY))
            .and_then(|v| serde_json::from_value::<FullFrame>(v.clone()).ok())
            .unwrap_or_default()
            .sanitized()
    }

    pub fn to_value(&self) -> Value {
        serde_json::to_value(self.sanitized()).unwrap_or(Value::Null)
    }

    /// Les valeurs ramenées dans leurs bornes.
    pub fn sanitized(&self) -> FullFrame {
        let d = FullFrame::default();
        let clamp = |v: f32, lo: f32, hi: f32, fallback: f32| if v.is_finite() { v.clamp(lo, hi) } else { fallback };
        FullFrame {
            family: if self.family.trim().is_empty() { d.family } else { self.family.trim().to_string() },
            weight: self.weight.clamp(100, 900),
            size: clamp(self.size, 40.0, 240.0, d.size),
            line_height: clamp(self.line_height, 0.9, 2.0, d.line_height),
            margin_x: clamp(self.margin_x, 2.0, 25.0, d.margin_x),
            margin_y: clamp(self.margin_y, 2.0, 25.0, d.margin_y),
            shadow: clamp(self.shadow, 0.0, 40.0, d.shadow),
            reference_size: clamp(self.reference_size, 20.0, 120.0, d.reference_size),
            ..self.clone()
        }
    }

    /// Le texte reste à côté de la caméra du « Cadre doré », même en bas du panneau.
    pub fn clears_golden_camera(&self) -> bool {
        1.0 - self.margin_x / 100.0 <= GOLDEN_CAMERA.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn older_settings_keep_the_subtitles_on_ndi() {
        for section in [None, Some(json!({})), Some(json!({ KEY: "n'importe quoi" }))] {
            let f = FullFrame::from_section(section.as_ref());
            assert_eq!(f, FullFrame::default());
            assert!(!f.ndi, "la source NDI ne change pas sans qu'on le demande");
        }
        assert!(FullFrame::default().clears_golden_camera());
        assert!(!FullFrame { margin_x: 5.0, ..FullFrame::default() }.clears_golden_camera());
    }

    #[test]
    fn the_full_screen_subtitles_have_the_same_values() {
        let f = FullFrame { size: 100.0, margin_x: 10.0, outline: Some((Rgba::BLACK, 3.0)), ..FullFrame::default() };
        let back = FullFrame::of_subtitles(&f.to_subtitles());
        assert!((back.reference_size - f.reference_size).abs() < 0.01 && (back.margin_x - 10.0).abs() < 0.01);
        assert_eq!(FullFrame { reference_size: f.reference_size, margin_x: 10.0, ..back }, f);
        // À côté de la caméra du « Cadre doré », sans rien régler.
        let model = SubtitleStyle::new(SubtitleLook::FullScreen);
        assert!(FullFrame::of_subtitles(&model).clears_golden_camera());
    }

    #[test]
    fn values_are_kept_in_bounds_and_saved() {
        let f = FullFrame {
            ndi: true,
            family: "  ".into(),
            size: 900.0,
            margin_x: f32::NAN,
            margin_y: -4.0,
            ..FullFrame::default()
        };
        let saved = json!({ KEY: f.to_value() });
        let read = FullFrame::from_section(Some(&saved));
        assert_eq!((read.ndi, read.family.as_str(), read.size), (true, "Montserrat", 240.0));
        assert_eq!((read.margin_x, read.margin_y), (8.0, 2.0));
        // Un réglage incomplet garde les autres valeurs d'origine.
        let partial = FullFrame::from_section(Some(&json!({ KEY: { "ndi": true } })));
        assert_eq!(partial, FullFrame { ndi: true, ..FullFrame::default() });
    }
}
