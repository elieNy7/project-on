//! La projection Web : l'écran Web « Salle » (téléviseurs, salle annexe, OBS en plein écran) reprend
//! toujours le design de la projection de la salle, et ces réglages s'appliquent par-dessus.
//!
//! Un seul réglage à la source : changer la projection de la salle change aussi le Web. Les réglages
//! ci-dessous n'ajustent que ce qui diffère d'un écran à l'autre (taille, marges, fond…). Rangés dans
//! `settings.json`, section `refonte_3`, clé `projection_web` (la 2.x les ignore).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Align, Rgba, RoomDesign, VerticalPosition};

/// Le fond de l'écran Web.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", content = "color", rename_all = "snake_case")]
pub enum WebBackground {
    /// Celui de la projection de la salle (couleur, dégradé ou image).
    Room,
    /// Une couleur unie.
    Color(Rgba),
    /// Transparent : le texte seul, à poser sur une vidéo (source navigateur d'OBS).
    Transparent,
}

/// Un choix qui reprend celui de la salle, ou le remplace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Inherit<T> {
    Room,
    Set(T),
}

impl<T: Copy> Inherit<T> {
    fn or(self, room: T) -> T {
        match self {
            Inherit::Room => room,
            Inherit::Set(value) => value,
        }
    }
}

/// Les réglages de la projection Web.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WebProjection {
    /// La taille du texte et de la référence, en pourcentage de celle de la salle (50 à 200).
    pub text_scale: f32,
    /// La marge ajoutée sur chaque bord, en pixels pour 1080 lignes (0 à 200).
    pub extra_margin: f32,
    pub position: Inherit<VerticalPosition>,
    pub align: Inherit<Align>,
    pub background: WebBackground,
    /// L'assombrissement de l'image de fond, en plus de celui de la salle (0 à 0,85).
    pub dimmer: f32,
    pub show_reference: Inherit<bool>,
    pub uppercase: Inherit<bool>,
    /// L'ombre du texte (utile sur un fond clair ou une vidéo).
    pub shadow: Inherit<bool>,
    /// Les transitions entre deux slides (coupées : changement immédiat, pour un écran lent).
    pub transitions: bool,
}

impl Default for WebProjection {
    fn default() -> Self {
        WebProjection {
            text_scale: 100.0,
            extra_margin: 0.0,
            position: Inherit::Room,
            align: Inherit::Room,
            background: WebBackground::Room,
            dimmer: 0.0,
            show_reference: Inherit::Room,
            uppercase: Inherit::Room,
            shadow: Inherit::Room,
            transitions: true,
        }
    }
}

/// La clé des réglages de la projection Web dans la section `refonte_3`.
pub const KEY: &str = "projection_web";

/// L'ombre posée quand l'écran Web la demande et que la salle n'en a pas.
const DEFAULT_SHADOW: crate::Shadow = crate::Shadow { color: Rgba::new(0, 0, 0, 200), blur: 18.0 };

impl WebProjection {
    /// Les réglages lus de la section `refonte_3` ; illisibles ou absents : ceux de la salle.
    pub fn from_section(section: Option<&Value>) -> WebProjection {
        section
            .and_then(|s| s.get(KEY))
            .and_then(|v| serde_json::from_value::<WebProjection>(v.clone()).ok())
            .unwrap_or_default()
            .sanitized()
    }

    pub fn to_value(&self) -> Value {
        serde_json::to_value(self.sanitized()).unwrap_or(Value::Null)
    }

    /// Les valeurs ramenées dans leurs bornes.
    pub fn sanitized(&self) -> WebProjection {
        let clamp = |v: f32, lo: f32, hi: f32, fallback: f32| if v.is_finite() { v.clamp(lo, hi) } else { fallback };
        WebProjection {
            text_scale: clamp(self.text_scale, 50.0, 200.0, 100.0),
            extra_margin: clamp(self.extra_margin, 0.0, 200.0, 0.0),
            dimmer: clamp(self.dimmer, 0.0, 0.85, 0.0),
            ..self.clone()
        }
    }

    /// Rien de changé : l'écran Web montre exactement la projection de la salle.
    pub fn is_room(&self) -> bool {
        *self == WebProjection::default()
    }

    /// Le fond est transparent (la page Web l'est aussi).
    pub fn transparent(&self) -> bool {
        self.background == WebBackground::Transparent
    }

    /// Le design de l'écran Web : celui de la salle, ajusté par ces réglages.
    pub fn apply(&self, room: &RoomDesign) -> RoomDesign {
        let web = self.sanitized();
        let mut d = room.clone();
        let k = web.text_scale / 100.0;
        d.text.size = (d.text.size * k).round();
        d.text.min_size = (d.text.min_size * k).round().max(10.0);
        d.reference.size = (d.reference.size * k).round();
        d.safe_margin = (d.safe_margin + web.extra_margin).min(240.0);
        d.position = web.position.or(d.position);
        d.align = web.align.or(d.align);
        d.reference.show = web.show_reference.or(d.reference.show);
        d.text.uppercase = web.uppercase.or(d.text.uppercase);
        match web.shadow {
            Inherit::Room => {}
            Inherit::Set(false) => d.shadow = None,
            Inherit::Set(true) => d.shadow = d.shadow.or(Some(DEFAULT_SHADOW)),
        }
        match web.background {
            WebBackground::Room => {}
            WebBackground::Color(color) => {
                d.background.color = color;
                d.background.gradient = None;
                d.background.image = None;
            }
            WebBackground::Transparent => {
                d.background.color = Rgba::TRANSPARENT;
                d.background.gradient = None;
                d.background.image = None;
            }
        }
        d.background.dimmer = (d.background.dimmer + web.dimmer).min(0.85);
        if !web.transitions {
            d.animation.kind = crate::AnimationKind::None;
        }
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn by_default_the_web_shows_exactly_the_room() {
        let room = RoomDesign::default();
        let web = WebProjection::default();
        assert!(web.is_room() && !web.transparent());
        assert_eq!(web.apply(&room), room);
        // Absents ou illisibles : la salle.
        assert_eq!(WebProjection::from_section(None), web);
        assert_eq!(WebProjection::from_section(Some(&json!({ KEY: "n'importe quoi" }))), web);
    }

    #[test]
    fn the_web_settings_adjust_the_room_design() {
        let room = RoomDesign::default();
        let web = WebProjection {
            text_scale: 150.0,
            extra_margin: 40.0,
            position: Inherit::Set(VerticalPosition::Bottom),
            align: Inherit::Set(Align::Left),
            background: WebBackground::Transparent,
            show_reference: Inherit::Set(false),
            uppercase: Inherit::Set(true),
            shadow: Inherit::Set(true),
            transitions: false,
            ..WebProjection::default()
        };
        let d = web.apply(&room);
        assert_eq!(d.text.size, (room.text.size * 1.5).round());
        assert_eq!(d.safe_margin, room.safe_margin + 40.0);
        assert_eq!((d.position, d.align), (VerticalPosition::Bottom, Align::Left));
        assert!(!d.reference.show && d.text.uppercase && d.shadow.is_some());
        assert_eq!(d.background.color, Rgba::TRANSPARENT);
        assert!(d.background.image.is_none() && d.background.gradient.is_none());
        assert_eq!(d.animation.kind, crate::AnimationKind::None);
        // Un changement de la salle passe au Web : un seul réglage à la source.
        let mut room2 = room.clone();
        room2.text.family = "Lora".into();
        assert_eq!(web.apply(&room2).text.family, "Lora");
    }

    #[test]
    fn values_are_kept_in_bounds_and_saved() {
        let web = WebProjection { text_scale: 900.0, extra_margin: -5.0, dimmer: 3.0, ..WebProjection::default() };
        let s = web.sanitized();
        assert_eq!((s.text_scale, s.extra_margin, s.dimmer), (200.0, 0.0, 0.85));
        let saved = json!({ KEY: web.to_value() });
        assert_eq!(WebProjection::from_section(Some(&saved)), s);
        let colored =
            WebProjection { background: WebBackground::Color(Rgba::rgb(1, 2, 3)), ..WebProjection::default() };
        let saved = json!({ KEY: colored.to_value() });
        assert_eq!(WebProjection::from_section(Some(&saved)).background, WebBackground::Color(Rgba::rgb(1, 2, 3)));
    }
}
