//! Les habillages par-dessus l'image : les **lower thirds** (nom de l'orateur, thème du sermon,
//! référence biblique…) et les **sous-titres**. Chaque style se règle entièrement : texte, boîte,
//! ligne décorative, position (9 ancrages), opacité, durée et animation d'entrée et de sortie.

use serde::{Deserialize, Serialize};

use crate::{Align, BandPosition, Direction, Rgba};

/// Les 9 ancrages d'un habillage dans l'écran (dans la zone de sécurité).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl Anchor {
    pub const ALL: [Anchor; 9] = [
        Anchor::TopLeft,
        Anchor::Top,
        Anchor::TopRight,
        Anchor::Left,
        Anchor::Center,
        Anchor::Right,
        Anchor::BottomLeft,
        Anchor::Bottom,
        Anchor::BottomRight,
    ];

    /// La position (0, ½ ou 1) en largeur et en hauteur.
    pub fn factors(self) -> (f32, f32) {
        let x = match self {
            Anchor::TopLeft | Anchor::Left | Anchor::BottomLeft => 0.0,
            Anchor::Top | Anchor::Center | Anchor::Bottom => 0.5,
            Anchor::TopRight | Anchor::Right | Anchor::BottomRight => 1.0,
        };
        let y = match self {
            Anchor::TopLeft | Anchor::Top | Anchor::TopRight => 0.0,
            Anchor::Left | Anchor::Center | Anchor::Right => 0.5,
            Anchor::BottomLeft | Anchor::Bottom | Anchor::BottomRight => 1.0,
        };
        (x, y)
    }

    pub fn label(self) -> &'static str {
        match self {
            Anchor::TopLeft => "En haut à gauche",
            Anchor::Top => "En haut",
            Anchor::TopRight => "En haut à droite",
            Anchor::Left => "À gauche",
            Anchor::Center => "Au centre",
            Anchor::Right => "À droite",
            Anchor::BottomLeft => "En bas à gauche",
            Anchor::Bottom => "En bas",
            Anchor::BottomRight => "En bas à droite",
        }
    }
}

/// Le style d'une ligne de texte d'habillage. Tailles et épaisseurs pour un écran de 1080 lignes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Font {
    pub family: String,
    pub weight: u16,
    pub size: f32,
    pub color: Rgba,
    pub uppercase: bool,
    pub letter_spacing: f32,
    pub line_height: f32,
    /// Ombre : couleur et flou.
    pub shadow: Option<(Rgba, f32)>,
    /// Contour : couleur et épaisseur.
    pub outline: Option<(Rgba, f32)>,
}

impl Font {
    pub fn new(family: &str, weight: u16, size: f32, color: Rgba) -> Self {
        Font {
            family: family.into(),
            weight,
            size,
            color,
            uppercase: false,
            letter_spacing: 0.0,
            line_height: 1.2,
            shadow: None,
            outline: None,
        }
    }

    fn upper(mut self, spacing: f32) -> Self {
        self.uppercase = true;
        self.letter_spacing = spacing;
        self
    }

    fn shadow(mut self, color: Rgba, blur: f32) -> Self {
        self.shadow = Some((color, blur));
        self
    }
}

/// Le remplissage de la boîte.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Fill {
    None,
    /// Unie ; semi-transparente si la couleur l'est.
    Solid {
        color: Rgba,
    },
    /// Un dégradé de gauche à droite.
    Gradient {
        from: Rgba,
        to: Rgba,
    },
}

/// Le côté de la ligne décorative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Left,
    Top,
    Bottom,
}

/// La ligne décorative d'une boîte.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Accent {
    pub side: Side,
    pub thickness: f32,
    pub color: Rgba,
}

/// L'entrée (ou la sortie) d'un habillage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Entrance {
    None,
    Fade,
    /// Glisse depuis (ou vers) ce côté, en fondu.
    Slide(Direction),
    /// Se dévoile dans ce sens.
    Reveal(Direction),
    /// Le texte apparaît mot à mot, la boîte en fondu.
    WordByWord,
}

impl Entrance {
    pub fn label(self) -> &'static str {
        match self {
            Entrance::None => "Aucune",
            Entrance::Fade => "Fondu",
            Entrance::Slide(_) => "Glissement",
            Entrance::Reveal(_) => "Révélation",
            Entrance::WordByWord => "Mot à mot",
        }
    }
}

/// La courbe d'une animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Curve {
    Linear,
    /// Douce au départ et à l'arrivée.
    Smooth,
    /// Rapide au départ, douce à l'arrivée.
    Out,
}

impl Curve {
    pub fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Curve::Linear => t,
            Curve::Smooth => t * t * (3.0 - 2.0 * t),
            Curve::Out => 1.0 - (1.0 - t).powi(3),
        }
    }
}

/// L'entrée et la sortie d'un habillage.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Motion {
    pub enter: Entrance,
    pub exit: Entrance,
    pub duration_ms: u32,
    pub curve: Curve,
}

impl Motion {
    pub const fn new(enter: Entrance, exit: Entrance, duration_ms: u32) -> Self {
        Motion { enter, exit, duration_ms, curve: Curve::Out }
    }
}

/// Ce qu'un lower third présente : il décide des noms des deux champs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    Generic,
    Speaker,
    Sermon,
    Bible,
}

impl Purpose {
    /// Les noms des deux champs.
    pub fn fields(self) -> (&'static str, &'static str) {
        match self {
            Purpose::Generic => ("Titre", "Sous-titre"),
            Purpose::Speaker => ("Nom", "Fonction"),
            Purpose::Sermon => ("Thème", "Série ou date"),
            Purpose::Bible => ("Référence", "Version"),
        }
    }
}

/// Le style d'un lower third.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LowerThirdStyle {
    pub purpose: Purpose,
    pub title: Font,
    pub subtitle: Font,
    /// Le sous-titre au-dessus du titre (une référence en surtitre, par exemple).
    pub subtitle_first: bool,
    pub fill: Fill,
    pub radius: f32,
    /// Marges intérieures (horizontale, verticale).
    pub padding: (f32, f32),
    pub accent: Option<Accent>,
    pub anchor: Anchor,
    /// Décalage depuis l'ancrage (x, y).
    pub offset: (f32, f32),
    /// Largeur de la boîte en pourcentage de l'écran ; 0 : celle du texte.
    pub width: f32,
    pub align: Align,
    /// Zone de sécurité, en pourcentage.
    pub safe_area: f32,
    pub opacity: f32,
    /// Durée d'affichage en millisecondes ; 0 : jusqu'au masquage.
    pub hold_ms: u32,
    pub motion: Motion,
}

/// Le contenu d'un lower third.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LowerThirdText {
    pub title: String,
    pub subtitle: String,
}

impl LowerThirdText {
    pub fn new(title: impl Into<String>, subtitle: impl Into<String>) -> Self {
        LowerThirdText { title: title.into(), subtitle: subtitle.into() }
    }

    pub fn is_empty(&self) -> bool {
        self.title.trim().is_empty() && self.subtitle.trim().is_empty()
    }
}

const GOLD: Rgba = Rgba::rgb(0xe7, 0xc0, 0x7e);
const ORANGE: Rgba = Rgba::rgb(0xf2, 0x8c, 0x45);
const WHITE: Rgba = Rgba::WHITE;
const SOFT: Rgba = Rgba::new(255, 255, 255, 200);
const SHADE: Rgba = Rgba::new(0, 0, 0, 150);
/// Le texte foncé des sous-titres clairs (« Clair », « Surligneur »).
const INK: Rgba = Rgba::rgb(0x14, 0x18, 0x22);

impl LowerThirdStyle {
    fn base(purpose: Purpose) -> Self {
        LowerThirdStyle {
            purpose,
            title: Font::new("Inter", 700, 46.0, WHITE),
            subtitle: Font::new("Inter", 500, 30.0, SOFT),
            subtitle_first: false,
            fill: Fill::Solid { color: Rgba::new(10, 14, 22, 215) },
            radius: 10.0,
            padding: (34.0, 20.0),
            accent: None,
            anchor: Anchor::BottomLeft,
            offset: (0.0, 0.0),
            width: 0.0,
            align: Align::Left,
            safe_area: 6.0,
            opacity: 1.0,
            hold_ms: 0,
            motion: Motion::new(Entrance::Slide(Direction::Right), Entrance::Fade, 450),
        }
    }
}

/// Les lower thirds intégrés : (identifiant, nom, catégorie, style). Le bandeau de la 2.x s'y ajoute
/// dans la bibliothèque (il vient des réglages). Tous présentent le contenu au direct (référence
/// biblique, cantique, prédication) : plus de lower third d'orateur ni d'annonce.
pub fn builtin_lower_thirds() -> Vec<(&'static str, &'static str, &'static str, LowerThirdStyle)> {
    let mut list = Vec::new();
    // 1. Minimaliste : le texte seul, une ombre légère.
    let mut s = LowerThirdStyle::base(Purpose::Generic);
    s.fill = Fill::None;
    s.title = Font::new("Inter", 600, 44.0, WHITE).shadow(SHADE, 12.0);
    s.subtitle = Font::new("Inter", 400, 28.0, SOFT).shadow(SHADE, 10.0);
    s.motion = Motion::new(Entrance::Fade, Entrance::Fade, 400);
    list.push(("lt-minimaliste", "Minimaliste", "Sobres", s));
    // 2. Moderne élégant : boîte sombre, filet doré à gauche.
    let mut s = LowerThirdStyle::base(Purpose::Generic);
    s.title = Font::new("Playfair Display", 700, 48.0, WHITE);
    s.subtitle = Font::new("Inter", 500, 26.0, GOLD).upper(3.0);
    s.accent = Some(Accent { side: Side::Left, thickness: 6.0, color: GOLD });
    s.radius = 4.0;
    list.push(("lt-moderne", "Moderne élégant", "Prédication", s));
    // 3. Fond transparent : pas de boîte, ombre marquée.
    let mut s = LowerThirdStyle::base(Purpose::Generic);
    s.fill = Fill::None;
    s.title = Font::new("Montserrat", 700, 50.0, WHITE).shadow(Rgba::new(0, 0, 0, 200), 18.0);
    s.subtitle = Font::new("Montserrat", 500, 30.0, WHITE).shadow(Rgba::new(0, 0, 0, 200), 14.0);
    list.push(("lt-transparent", "Fond transparent", "Diffusion", s));
    // 4. Texte seul : une ligne, centrée en bas.
    let mut s = LowerThirdStyle::base(Purpose::Generic);
    s.fill = Fill::None;
    s.anchor = Anchor::Bottom;
    s.align = Align::Center;
    s.title = Font::new("Inter", 700, 52.0, WHITE).shadow(SHADE, 14.0);
    s.subtitle = Font::new("Inter", 500, 30.0, SOFT).shadow(SHADE, 12.0);
    s.motion = Motion::new(Entrance::Slide(Direction::Up), Entrance::Fade, 400);
    list.push(("lt-texte-seul", "Texte seul", "Sobres", s));
    // 5. Ligne décorative : un filet sous le texte, sans boîte.
    let mut s = LowerThirdStyle::base(Purpose::Generic);
    s.fill = Fill::None;
    s.accent = Some(Accent { side: Side::Bottom, thickness: 4.0, color: ORANGE });
    s.title = Font::new("Poppins", 600, 46.0, WHITE).shadow(SHADE, 12.0);
    s.subtitle = Font::new("Poppins", 400, 28.0, SOFT).shadow(SHADE, 10.0);
    s.motion = Motion::new(Entrance::Reveal(Direction::Right), Entrance::Fade, 600);
    list.push(("lt-ligne", "Ligne décorative", "Louange", s));
    // 6. Bandeau semi-transparent : toute la largeur, en bas.
    let mut s = LowerThirdStyle::base(Purpose::Generic);
    s.anchor = Anchor::Bottom;
    s.width = 100.0;
    s.safe_area = 0.0;
    s.offset = (0.0, -60.0);
    s.radius = 0.0;
    s.align = Align::Center;
    s.fill = Fill::Solid { color: Rgba::new(0, 0, 0, 150) };
    s.motion = Motion::new(Entrance::Slide(Direction::Up), Entrance::Slide(Direction::Down), 450);
    list.push(("lt-bandeau", "Bandeau semi-transparent", "Diffusion", s));
    // 7. Animé : dégradé, dévoilé de gauche à droite, texte mot à mot.
    let mut s = LowerThirdStyle::base(Purpose::Generic);
    s.fill = Fill::Gradient { from: Rgba::new(242, 140, 69, 235), to: Rgba::new(155, 123, 247, 235) };
    s.title = Font::new("Outfit", 700, 48.0, WHITE);
    s.subtitle = Font::new("Outfit", 500, 28.0, WHITE);
    s.radius = 14.0;
    s.motion = Motion::new(Entrance::WordByWord, Entrance::Reveal(Direction::Left), 900);
    list.push(("lt-anime", "Animé", "Louange", s));
    // 8. Prédication : le thème en grand, la date et le lieu dessous, filet doré en haut.
    let mut s = LowerThirdStyle::base(Purpose::Sermon);
    s.title = Font::new("Cormorant Garamond", 700, 54.0, WHITE);
    s.subtitle = Font::new("Inter", 500, 26.0, GOLD).upper(2.0);
    s.accent = Some(Accent { side: Side::Top, thickness: 4.0, color: GOLD });
    s.fill = Fill::Solid { color: Rgba::new(12, 16, 24, 225) };
    list.push(("lt-predication", "Prédication", "Prédication", s));
    // 10. Thème du sermon : la série en surtitre.
    let mut s = LowerThirdStyle::base(Purpose::Sermon);
    s.subtitle_first = true;
    s.title = Font::new("Lora", 700, 50.0, WHITE);
    s.subtitle = Font::new("Inter", 600, 22.0, GOLD).upper(3.0);
    s.fill = Fill::Gradient { from: Rgba::new(10, 14, 22, 235), to: Rgba::new(10, 14, 22, 120) };
    list.push(("lt-theme", "Thème du sermon", "Prédication", s));
    // 11. Référence biblique : compacte, en haut à droite.
    let mut s = LowerThirdStyle::base(Purpose::Bible);
    s.anchor = Anchor::TopRight;
    s.align = Align::Right;
    s.title = Font::new("Inter", 700, 40.0, WHITE);
    s.subtitle = Font::new("Inter", 600, 22.0, Rgba::rgb(86, 214, 129)).upper(2.0);
    s.accent = Some(Accent { side: Side::Bottom, thickness: 4.0, color: Rgba::rgb(86, 214, 129) });
    s.motion = Motion::new(Entrance::Slide(Direction::Left), Entrance::Fade, 400);
    list.push(("lt-bible", "Référence biblique", "Bible", s));
    // 13. Sobre : texte gris clair, petite capitale, sans boîte, en haut à gauche.
    let mut s = LowerThirdStyle::base(Purpose::Generic);
    s.anchor = Anchor::TopLeft;
    s.fill = Fill::None;
    s.title = Font::new("Inter", 600, 34.0, WHITE).upper(2.0).shadow(SHADE, 10.0);
    s.subtitle = Font::new("Inter", 400, 24.0, SOFT).shadow(SHADE, 8.0);
    s.motion = Motion::new(Entrance::Fade, Entrance::Fade, 500);
    list.push(("lt-sobre", "Sobre", "Sobres", s));
    list
}

/// L'apparence des sous-titres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubtitleLook {
    /// Tout le texte du slide, aussi grand que possible, au milieu d'une image transparente : pour
    /// le panneau de texte d'une scène de Pgraphics (demande du 24 décembre 2026).
    FullScreen,
    /// Une carte verte en dégradé cernée d'or, un médaillon au livre ouvert en haut et la référence
    /// dans un ruban doré en bas (modèle de l'utilisateur, 24 décembre 2026).
    VerseCard,
    /// Le texte seul, avec une ombre.
    Transparent,
    /// Une bande semi-transparente derrière toutes les lignes.
    Translucent,
    /// Le texte cerné d'un contour, sans boîte.
    Outline,
    /// Une boîte ajustée derrière chaque ligne (à la télévision).
    BoxPerLine,
    /// Une bande sur toute la largeur de l'image, soulignée d'un filet en haut (comme un bandeau
    /// d'information).
    Bar,
    /// Un dégradé sur toute la largeur, du transparent au sombre vers le bord de l'image (comme
    /// au cinéma) : pas de boîte visible, le texte reste lisible sur une vidéo claire.
    Cinema,
    /// Une boîte sombre aux coins droits, avec un filet vertical sur le côté du texte (comme une
    /// chaîne d'information moderne).
    SideBar,
    /// Une boîte aux bouts tout ronds, comme une pastille.
    Pill,
    /// Une boîte claire et du texte foncé : très lisible sur une vidéo sombre.
    Light,
    /// Une boîte dorée derrière chaque ligne, le texte foncé (comme surligné au marqueur).
    Highlight,
    /// Une boîte de verre fumé, arrondie, avec un reflet en haut.
    Glass,
    /// Le texte seul, auréolé d'une lueur dorée.
    Neon,
    /// Une boîte sombre cernée d'un liseré doré.
    Framed,
    /// Une boîte en dégradé de deux couleurs (bleu vers violet).
    Gradient,
    /// Le texte seul, souligné d'un trait doré de sa largeur.
    Underline,
    /// Une bande sombre qui s'efface vers les deux côtés de l'image.
    FadedBand,
    /// Une boîte sombre pour le texte, et la référence dans une étiquette dorée dessous.
    Tag,
}

impl SubtitleLook {
    pub const ALL: [SubtitleLook; 19] = [
        SubtitleLook::FullScreen,
        SubtitleLook::VerseCard,
        SubtitleLook::Transparent,
        SubtitleLook::Translucent,
        SubtitleLook::Outline,
        SubtitleLook::BoxPerLine,
        SubtitleLook::Bar,
        SubtitleLook::Cinema,
        SubtitleLook::SideBar,
        SubtitleLook::Pill,
        SubtitleLook::Light,
        SubtitleLook::Highlight,
        SubtitleLook::Glass,
        SubtitleLook::Neon,
        SubtitleLook::Framed,
        SubtitleLook::Gradient,
        SubtitleLook::Underline,
        SubtitleLook::FadedBand,
        SubtitleLook::Tag,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SubtitleLook::FullScreen => "Plein écran transparent",
            SubtitleLook::VerseCard => "Carte verte et or",
            SubtitleLook::Transparent => "Transparent",
            SubtitleLook::Translucent => "Semi-transparent",
            SubtitleLook::Outline => "Contour",
            SubtitleLook::BoxPerLine => "Boîte par ligne",
            SubtitleLook::Bar => "Bande pleine largeur",
            SubtitleLook::Cinema => "Fondu cinéma",
            SubtitleLook::SideBar => "Filet latéral",
            SubtitleLook::Pill => "Capsule",
            SubtitleLook::Light => "Clair",
            SubtitleLook::Highlight => "Surligneur",
            SubtitleLook::Glass => "Verre fumé",
            SubtitleLook::Neon => "Néon",
            SubtitleLook::Framed => "Cadre doré",
            SubtitleLook::Gradient => "Dégradé",
            SubtitleLook::Underline => "Souligné",
            SubtitleLook::FadedBand => "Bande fondue",
            SubtitleLook::Tag => "Étiquette",
        }
    }

    /// Une boîte ou une bande derrière le texte (sa couleur compte).
    pub fn has_box(self) -> bool {
        !matches!(
            self,
            SubtitleLook::FullScreen
                | SubtitleLook::Transparent
                | SubtitleLook::Outline
                | SubtitleLook::Neon
                | SubtitleLook::Underline
        )
    }

    /// Le texte occupe toute l'image, au lieu de quelques lignes au bord : sa taille et sa place ne
    /// vont pas aux autres modèles, ni les leurs à celui-ci.
    pub fn full_screen(self) -> bool {
        self == SubtitleLook::FullScreen
    }

    /// Du texte foncé sur une boîte claire ou colorée : changer d'apparence vers ou depuis
    /// celle-ci change aussi la couleur du texte (sinon il disparaîtrait dans sa boîte).
    pub fn dark_text(self) -> bool {
        matches!(self, SubtitleLook::Light | SubtitleLook::Highlight)
    }

    /// La couleur de l'accent quand on le coche : celle du modèle, ou l'or habituel s'il n'en a pas.
    pub fn default_accent(self) -> Rgba {
        SubtitleStyle::new(self).accent.unwrap_or(GOLD.with_alpha(0.9))
    }
}

fn centered() -> Align {
    Align::Center
}

/// La taille de la référence sous un sous-titre, par rapport au texte.
pub const REFERENCE_SCALE: f32 = 0.56;

fn reference_scale() -> f32 {
    REFERENCE_SCALE
}

fn yes() -> bool {
    true
}

/// L'entrée des sous-titres d'un nouveau slide : aucune par défaut (ils changent d'un coup).
pub fn no_entrance() -> crate::Animation {
    crate::Animation { kind: crate::AnimationKind::None, duration_ms: 400, direction: Direction::Up }
}

/// Le style des sous-titres. Les champs ajoutés après la 3.0.1 ont une valeur par défaut : les
/// designs enregistrés avant (« Mes designs ») se lisent toujours, avec leur apparence d'alors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubtitleStyle {
    pub look: SubtitleLook,
    pub font: Font,
    /// La couleur de la bande ou des boîtes.
    pub box_color: Rgba,
    pub position: BandPosition,
    /// De 1 à 3 lignes, équilibrées.
    pub max_lines: usize,
    /// Largeur utile, en pourcentage de l'écran.
    pub width: f32,
    /// Marge depuis le bord (haut ou bas), en pourcentage.
    pub margin: f32,
    /// L'alignement du texte ; le bloc se range du même côté de sa zone.
    #[serde(default = "centered")]
    pub align: Align,
    /// La couleur de la référence sous le texte ; aucune : celle du texte, un peu estompée.
    #[serde(default)]
    pub reference_color: Option<Rgba>,
    /// La taille de la référence par rapport au texte.
    #[serde(default = "reference_scale")]
    pub reference_scale: f32,
    /// Le filet : entre le texte et la référence, ou en haut de la bande pleine largeur.
    #[serde(default)]
    pub accent: Option<Rgba>,
    /// La référence du slide (« Jean 3:16 ») en petit sous le texte.
    #[serde(default = "yes")]
    pub show_reference: bool,
    /// L'entrée des sous-titres quand un slide passe au direct : aucune, fondu ou glissement.
    #[serde(default = "no_entrance")]
    pub entrance: crate::Animation,
}

impl SubtitleStyle {
    pub fn new(look: SubtitleLook) -> Self {
        if look.full_screen() {
            return crate::full_frame::FullFrame::default().to_subtitles();
        }
        let mut font = Font::new("Inter", 600, 48.0, WHITE);
        font.line_height = 1.25;
        match look {
            // Rendu plus haut.
            SubtitleLook::FullScreen => {}
            SubtitleLook::VerseCard => {
                // Une lettre fine, donc plus grande que celle des autres modèles.
                font = Font::new("EB Garamond", 700, 56.0, WHITE);
                font.line_height = 1.0;
                font.shadow = Some((Rgba::new(0, 0, 0, 110), 6.0));
            }
            SubtitleLook::Transparent => font.shadow = Some((Rgba::new(0, 0, 0, 220), 10.0)),
            SubtitleLook::Outline => font.outline = Some((Rgba::BLACK, 3.0)),
            // Le dégradé laisse passer la vidéo en haut : une ombre douce aide les lettres.
            SubtitleLook::Cinema => font.shadow = Some((Rgba::new(0, 0, 0, 170), 8.0)),
            SubtitleLook::Glass => font.shadow = Some((Rgba::new(0, 0, 0, 120), 6.0)),
            SubtitleLook::Light | SubtitleLook::Highlight => font.color = INK,
            SubtitleLook::Translucent | SubtitleLook::BoxPerLine | SubtitleLook::Bar => {}
            // La lueur : l'ombre du texte, dorée et large.
            SubtitleLook::Neon => font.shadow = Some((GOLD.with_alpha(0.85), 18.0)),
            SubtitleLook::Underline => font.shadow = Some((Rgba::new(0, 0, 0, 200), 10.0)),
            SubtitleLook::SideBar | SubtitleLook::Pill => {}
            SubtitleLook::Framed | SubtitleLook::Gradient | SubtitleLook::FadedBand | SubtitleLook::Tag => {}
        }
        // Le bleu nuit et l'or de Project-On : une boîte sombre et douce, la référence et le filet
        // dorés. Sans boîte, la référence reste blanche (plus lisible sur la vidéo).
        let box_color = match look {
            SubtitleLook::VerseCard => Rgba::rgb(0x15, 0x82, 0x57),
            SubtitleLook::BoxPerLine => Rgba::new(0, 0, 0, 200),
            SubtitleLook::Bar | SubtitleLook::SideBar => Rgba::new(10, 14, 22, 215),
            SubtitleLook::Cinema => Rgba::new(0, 0, 0, 200),
            SubtitleLook::Pill => Rgba::new(14, 20, 36, 205),
            SubtitleLook::Light => Rgba::new(250, 248, 242, 240),
            SubtitleLook::Highlight => GOLD.with_alpha(0.96),
            SubtitleLook::Glass => Rgba::new(24, 32, 56, 150),
            SubtitleLook::Framed => Rgba::new(12, 16, 26, 238),
            SubtitleLook::Gradient => Rgba::new(30, 58, 138, 230),
            SubtitleLook::FadedBand => Rgba::new(6, 10, 18, 215),
            SubtitleLook::Tag => Rgba::new(10, 14, 22, 215),
            _ => Rgba::new(10, 14, 22, 175),
        };
        let reference_color = match look {
            // Le vert foncé du ruban et du livre.
            SubtitleLook::VerseCard => Some(Rgba::rgb(0x14, 0x46, 0x2c)),
            SubtitleLook::Light => Some(Rgba::rgb(0x8a, 0x64, 0x1c)),
            SubtitleLook::Highlight => Some(INK),
            SubtitleLook::Cinema | SubtitleLook::Underline => None,
            SubtitleLook::Neon => Some(GOLD),
            SubtitleLook::Gradient => Some(Rgba::new(255, 255, 255, 225)),
            SubtitleLook::Tag => Some(INK),
            _ => look.has_box().then_some(GOLD),
        };
        let accent = match look {
            SubtitleLook::Translucent | SubtitleLook::Bar | SubtitleLook::SideBar | SubtitleLook::Glass => {
                Some(GOLD.with_alpha(0.9))
            }
            SubtitleLook::Light => Some(Rgba::rgb(0xc8, 0x95, 0x3a)),
            // Le liseré du cadre, le trait souligné, l'étiquette de la référence.
            SubtitleLook::Framed | SubtitleLook::Underline | SubtitleLook::Tag => Some(GOLD),
            // Le liseré, le médaillon et le ruban.
            SubtitleLook::VerseCard => Some(Rgba::rgb(0xfc, 0xc6, 0x2e)),
            // La seconde couleur du dégradé.
            SubtitleLook::Gradient => Some(Rgba::new(124, 58, 237, 230)),
            _ => None,
        };
        SubtitleStyle {
            look,
            font,
            box_color,
            position: BandPosition::Bottom,
            max_lines: 2,
            width: if look == SubtitleLook::VerseCard { 68.0 } else { 80.0 },
            margin: if look == SubtitleLook::Cinema { 6.0 } else { 7.0 },
            // Le filet latéral se lit mieux le texte collé à lui, à gauche.
            align: if look == SubtitleLook::SideBar { Align::Left } else { Align::Center },
            reference_color,
            reference_scale: REFERENCE_SCALE,
            accent,
            show_reference: true,
            entrance: no_entrance(),
        }
    }

    /// La couleur de la référence : la sienne, sinon celle du texte, un peu estompée.
    pub fn reference_color(&self) -> Rgba {
        self.reference_color.unwrap_or_else(|| {
            let mut c = self.font.color;
            c.0[3] = (f32::from(c.0[3]) * 0.85).round() as u8;
            c
        })
    }

    /// Change d'apparence en reprenant l'ombre, le contour, la boîte, la référence et le filet
    /// de la nouvelle (la police, la taille, la couleur du texte et la place restent, sauf entre le
    /// plein écran et les autres).
    pub fn set_look(&mut self, look: SubtitleLook) {
        let fresh = SubtitleStyle::new(look);
        if self.look.full_screen() != look.full_screen() {
            self.font.size = fresh.font.size;
            self.font.line_height = fresh.font.line_height;
            self.position = fresh.position;
            self.align = fresh.align;
            self.max_lines = fresh.max_lines;
            self.width = fresh.width;
            self.margin = fresh.margin;
            self.reference_scale = fresh.reference_scale;
            self.entrance = fresh.entrance;
        }
        if self.look.dark_text() != look.dark_text() {
            self.font.color = fresh.font.color;
        }
        self.look = look;
        self.font.shadow = fresh.font.shadow;
        self.font.outline = fresh.font.outline;
        self.box_color = fresh.box_color;
        self.reference_color = fresh.reference_color;
        self.accent = fresh.accent;
    }
}

/// Les modèles de sous-titres intégrés : (identifiant, nom, style).
pub fn builtin_subtitles() -> Vec<(&'static str, &'static str, SubtitleStyle)> {
    SubtitleLook::ALL
        .into_iter()
        .map(|look| {
            let id = match look {
                SubtitleLook::FullScreen => "st-plein-ecran",
                SubtitleLook::VerseCard => "st-carte-verte",
                SubtitleLook::Transparent => "st-transparent",
                SubtitleLook::Translucent => "st-semi-transparent",
                SubtitleLook::Outline => "st-contour",
                SubtitleLook::BoxPerLine => "st-boite-par-ligne",
                SubtitleLook::Bar => "st-bande",
                SubtitleLook::Cinema => "st-fondu-cinema",
                SubtitleLook::SideBar => "st-filet-lateral",
                SubtitleLook::Pill => "st-capsule",
                SubtitleLook::Light => "st-clair",
                SubtitleLook::Highlight => "st-surligneur",
                SubtitleLook::Glass => "st-verre-fume",
                SubtitleLook::Neon => "st-neon",
                SubtitleLook::Framed => "st-cadre-dore",
                SubtitleLook::Gradient => "st-degrade",
                SubtitleLook::Underline => "st-souligne",
                SubtitleLook::FadedBand => "st-bande-fondue",
                SubtitleLook::Tag => "st-etiquette",
            };
            (id, look.label(), SubtitleStyle::new(look))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lower_thirds_present_scripture_hymns_and_sermons_only() {
        let list = builtin_lower_thirds();
        assert!(list.len() >= 10, "{} styles", list.len());
        let mut ids: Vec<_> = list.iter().map(|(id, ..)| *id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), list.len());
        // La Bible et les prédications ont leur style ; plus d'orateur ni d'annonce.
        for purpose in [Purpose::Sermon, Purpose::Bible] {
            assert!(list.iter().any(|(.., s)| s.purpose == purpose));
        }
        assert!(list.iter().all(|(id, _, category, s)| s.purpose != Purpose::Speaker
            && !["lt-orateur", "lt-annonce"].contains(id)
            && *category != "Annonces"));
        // Un style passe en JSON et revient tel quel.
        for (.., style) in &list {
            let json = serde_json::to_string(style).unwrap();
            assert_eq!(&serde_json::from_str::<LowerThirdStyle>(&json).unwrap(), style);
        }
    }

    #[test]
    fn anchors_and_curves() {
        assert_eq!(Anchor::BottomRight.factors(), (1.0, 1.0));
        assert_eq!(Anchor::Center.factors(), (0.5, 0.5));
        for curve in [Curve::Linear, Curve::Smooth, Curve::Out] {
            assert_eq!(curve.apply(0.0), 0.0);
            assert_eq!(curve.apply(1.0), 1.0);
            assert!(curve.apply(0.5) > 0.0 && curve.apply(0.5) < 1.0);
        }
        assert_eq!(builtin_subtitles().len(), SubtitleLook::ALL.len());
        assert!(SubtitleStyle::new(SubtitleLook::Outline).font.outline.is_some());
    }

    #[test]
    fn subtitle_designs_saved_before_the_new_fields_still_load() {
        // Un design de « Mes designs » de la 3.0.1 : sans alignement, référence ni filet.
        let old = r#"{"look":"translucent","font":{"family":"Inter","weight":600,"size":48.0,
            "color":[255,255,255,255],"uppercase":false,"letter_spacing":0.0,"line_height":1.25,
            "shadow":null,"outline":null},"box_color":[0,0,0,150],"position":"bottom",
            "max_lines":2,"width":80.0,"margin":7.0}"#;
        let style: SubtitleStyle = serde_json::from_str(old).unwrap();
        assert_eq!((style.align, style.reference_color, style.accent), (Align::Center, None, None));
        assert_eq!(style.reference_scale, REFERENCE_SCALE);
        // Sans couleur propre, la référence prend celle du texte, estompée.
        assert_eq!(style.reference_color(), Rgba::new(255, 255, 255, 217));
        // Changer d'apparence reprend la boîte et le filet de la nouvelle, pas la police.
        let mut style = style;
        style.font.size = 60.0;
        style.set_look(SubtitleLook::Bar);
        assert_eq!((style.look, style.font.size), (SubtitleLook::Bar, 60.0));
        assert!(style.accent.is_some() && style.look.has_box());
        style.set_look(SubtitleLook::Outline);
        assert!(style.font.outline.is_some() && style.accent.is_none() && !style.look.has_box());
        // Vers une boîte claire, le texte devient foncé ; et redevient clair en repartant.
        style.set_look(SubtitleLook::Light);
        assert_eq!(style.font.color, INK);
        style.set_look(SubtitleLook::Highlight);
        assert_eq!(style.font.color, INK);
        style.set_look(SubtitleLook::Glass);
        assert_eq!(style.font.color, WHITE);
        // Vers le plein écran, la taille et la place suivent ; et reviennent en repartant.
        style.font.family = "Lora".into();
        style.set_look(SubtitleLook::FullScreen);
        assert_eq!((style.font.size, style.position, style.width), (120.0, BandPosition::Center, 84.0));
        assert_eq!(style.font.family, "Lora", "la police reste");
        style.set_look(SubtitleLook::Transparent);
        assert_eq!((style.font.size, style.position, style.width), (48.0, BandPosition::Bottom, 80.0));
        // Les modèles : un par apparence, aux identifiants uniques.
        let mut ids: Vec<_> = builtin_subtitles().iter().map(|(id, ..)| *id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), SubtitleLook::ALL.len());
    }
}
