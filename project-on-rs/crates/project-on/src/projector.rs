//! La projection native : une fenêtre sans bord, au premier plan, posée exactement sur l'écran de
//! la salle (au pixel près, quelle que soit sa mise à l'échelle), qui montre la scène du Direct.
//! Repris de Pgraphics (`projector.rs`).
//!
//! L'écran est celui de la 2.8 (`display_screen`, sinon le plus grand des écrans secondaires).
//! La projection est toujours **plein écran, comme un diaporama PowerPoint**, même avec un seul
//! écran : elle couvre alors tout l'écran, barre des tâches comprise, et se pilote au clavier comme
//! PowerPoint : → ← Page↓ Page↑ Espace pour les slides, Début et Fin pour le premier et le dernier,
//! un numéro puis Entrée pour aller à ce slide, B ou « . » pour l'écran noir, T pour masquer le
//! texte (le fond reste), Échap ou F5 pour revenir à la régie. Un rappel discret des touches
//! s'affiche 3 secondes quand elle couvre la régie.
//!
//! Les réglages « Projection locale » (`refonte_3.projection_locale`) : l'écran de repos quand rien
//! n'est au direct, la zone de sécurité des vidéoprojecteurs qui rognent les bords, le fondu au
//! noir à l'ouverture, à la fermeture et pour l'écran noir, et la veille de Windows empêchée.
//!
//! Plusieurs écrans peuvent projeter en même temps (deux vidéoprojecteurs, un écran de retour) :
//! chaque fenêtre pose les mêmes textures, sans rendu de plus.

use egui::{CentralPanel, Color32, Context, CursorIcon, ViewportBuilder, ViewportId};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use po_web::ScreenKind;

use crate::outputs::Outputs;
use crate::screens::{self, Screen};
use crate::stage::Stage;

/// Le titre de la fenêtre (Windows la retrouve par son titre pour la poser sur l'écran).
pub const TITLE: &str = "Project-On — Projection";

/// La clé des réglages de la projection locale, dans la section 3.0.
pub const KEY: &str = "projection_locale";

/// Ce que montre l'écran de la salle quand rien n'est au direct.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Idle {
    /// Un écran noir.
    #[default]
    Black,
    /// Le fond du design, sans texte.
    Background,
    /// L'écran d'accueil de l'église (son nom et son logo).
    Welcome,
    /// Le logo de l'église, seul avec son nom.
    Logo,
}

impl Idle {
    pub const ALL: [Idle; 4] = [Idle::Black, Idle::Background, Idle::Welcome, Idle::Logo];

    pub fn label(self) -> &'static str {
        match self {
            Idle::Black => "Écran noir",
            Idle::Background => "Fond du design",
            Idle::Welcome => "Accueil de l'église",
            Idle::Logo => "Logo de l'église",
        }
    }
}

/// Les réglages de la projection locale (l'écran de la salle).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalSettings {
    /// L'écran quand rien n'est au direct.
    pub idle: Idle,
    /// La zone de sécurité, en pourcentage de chaque bord (0 à 10).
    pub safe_margin: f32,
    /// La durée du fondu au noir (ouverture, fermeture, écran noir), en secondes (0 à 2).
    pub fade_seconds: f32,
    /// Windows ne se met ni en veille ni en économiseur d'écran pendant la projection.
    pub keep_awake: bool,
    /// Le rappel des touches, 3 secondes, quand la projection couvre la régie.
    pub key_hint: bool,
}

impl Default for LocalSettings {
    fn default() -> Self {
        LocalSettings { idle: Idle::Black, safe_margin: 0.0, fade_seconds: 0.5, keep_awake: true, key_hint: true }
    }
}

impl LocalSettings {
    /// Les réglages rangés dans la section 3.0 ; une valeur absente ou illisible garde celle par défaut.
    pub fn from_section(section: Option<&Value>) -> LocalSettings {
        section
            .and_then(|s| s.get(KEY))
            .and_then(|v| serde_json::from_value::<LocalSettings>(v.clone()).ok())
            .unwrap_or_default()
            .sanitized()
    }

    pub fn to_value(&self) -> Value {
        serde_json::to_value(self.clone().sanitized()).unwrap_or(Value::Null)
    }

    /// Les valeurs ramenées dans leurs bornes.
    pub fn sanitized(mut self) -> LocalSettings {
        let clamp = |v: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { lo };
        self.safe_margin = clamp(self.safe_margin, 0.0, 10.0);
        self.fade_seconds = clamp(self.fade_seconds, 0.0, 2.0);
        self
    }

    /// L'opacité du noir d'un fondu commencé à `since` (0 au début, 1 à la fin), au temps `now`.
    fn ramp(&self, since: f64, now: f64) -> f32 {
        if self.fade_seconds <= 0.0 {
            1.0
        } else {
            ((now - since) / f64::from(self.fade_seconds)).clamp(0.0, 1.0) as f32
        }
    }
}

/// L'écran noir (B) : un fondu au noir, puis retour en fondu.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Blackout {
    pub on: bool,
    since: f64,
}

impl Blackout {
    pub fn toggle(&mut self, now: f64, fade: f32) {
        // Repartir de l'opacité actuelle si l'opérateur change d'avis pendant le fondu.
        let left = (f64::from(fade) - (now - self.since)).max(0.0);
        self.on = !self.on;
        self.since = now - left;
    }

    /// L'opacité du noir (1 : écran noir).
    pub fn opacity(&self, settings: &LocalSettings, now: f64) -> f32 {
        let k = settings.ramp(self.since, now);
        if self.on { k } else { 1.0 - k }
    }

    pub fn fading(&self, settings: &LocalSettings, now: f64) -> bool {
        settings.fade_seconds > 0.0 && now - self.since < f64::from(settings.fade_seconds)
    }
}

/// Ce que la régie passe à chaque fenêtre de projection.
pub struct Look<'a> {
    pub settings: &'a LocalSettings,
    pub blackout: Blackout,
    /// L'écran de l'église (accueil ou logo) qui sert d'écran de repos.
    pub welcome: Option<&'a egui::TextureHandle>,
}

/// La zone de l'écran où poser le slide : `margin` % de chaque bord en moins.
pub fn safe_area(area: egui::Rect, margin: f32) -> egui::Rect {
    let m = margin.clamp(0.0, 10.0) / 100.0;
    area.shrink2(egui::vec2(area.width() * m, area.height() * m))
}

/// Le slide demandé au clavier (« 12 » puis Entrée : le douzième), compté à partir de 0.
fn slide_number(typed: &str) -> Option<usize> {
    typed.parse::<usize>().ok().filter(|n| *n > 0).map(|n| n - 1)
}

/// La projection ouverte.
#[derive(Debug, Clone)]
pub struct Projector {
    /// L'écran en plein écran ; `None` : une fenêtre.
    pub screen: Option<Screen>,
    placed: bool,
    /// Le seul écran du poste : la projection couvre la régie.
    alone: bool,
    /// Quand la fenêtre a été montrée la première fois (pour le rappel).
    shown_at: Option<f64>,
    /// Ce que montre l'écran : `None`, la salle (le Direct) ; sinon une sortie HDMI (les
    /// sous-titres sur la couleur de clé).
    pub kind: Option<ScreenKind>,
    /// Quand la fermeture a été demandée (le fondu au noir est en cours).
    closing_at: Option<f64>,
    /// La dernière fois que la place de la fenêtre a été vérifiée.
    checked_at: f64,
    /// Le numéro de slide tapé (« 12 » puis Entrée).
    typed: String,
}

impl PartialEq for Projector {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl Projector {
    fn new(screen: Option<Screen>, placed: bool, alone: bool, kind: Option<ScreenKind>) -> Projector {
        Projector {
            screen,
            placed,
            alone,
            shown_at: None,
            kind,
            closing_at: None,
            checked_at: f64::NEG_INFINITY,
            typed: String::new(),
        }
    }

    /// Demande la fermeture : la projection plein écran part en fondu au noir ; celle en fenêtre
    /// (essais) se ferme tout de suite.
    pub fn close(&mut self, now: f64) {
        if self.closing_at.is_none() {
            self.closing_at = Some(if self.screen.is_some() { now } else { f64::NEG_INFINITY });
        }
    }

    pub fn closing(&self) -> bool {
        self.closing_at.is_some()
    }

    /// La fermeture est finie (le fondu au noir est passé).
    pub fn closed(&self, settings: &LocalSettings, now: f64) -> bool {
        self.closing_at.is_some_and(|at| settings.ramp(at, now) >= 1.0)
    }

    /// L'opacité du noir des fondus d'ouverture et de fermeture.
    fn curtain(&self, settings: &LocalSettings, now: f64) -> f32 {
        if self.screen.is_none() {
            return 0.0;
        }
        let opening = self.shown_at.map_or(1.0, |at| 1.0 - settings.ramp(at, now));
        let closing = self.closing_at.map_or(0.0, |at| settings.ramp(at, now));
        opening.max(closing)
    }

    /// Ouvre la projection sur l'écran choisi par les réglages (`display_screen`).
    pub fn open(preferred: &str) -> Projector {
        let all = screens::list();
        let screen = screens::choose(&all, preferred).cloned();
        Projector::new(screen, false, all.len() < 2, None)
    }

    /// Dans une fenêtre (un seul écran, ou essais).
    pub fn windowed() -> Projector {
        Projector::new(None, true, false, None)
    }

    /// En plein écran sur `screen`.
    pub fn on(screen: Screen) -> Projector {
        let alone = screens::list().len() < 2;
        Projector::new(Some(screen), false, alone, None)
    }

    /// Une sortie HDMI de ce genre sur `screen`.
    pub fn output(screen: Screen, kind: ScreenKind) -> Projector {
        Projector::new(Some(screen), false, false, Some(kind))
    }

    /// Plein écran sur le seul écran du poste : la projection couvre la régie.
    pub fn covers_regie(&self) -> bool {
        self.alone && self.screen.is_some()
    }

    /// Ce qui distingue deux projections : le nom Windows de l'écran, ou « fenêtre ».
    pub fn key(&self) -> &str {
        self.screen.as_ref().map_or("fenêtre", |s| s.device.as_str())
    }

    /// Le titre de la fenêtre, propre à chaque écran (Windows la retrouve par lui).
    fn title(&self) -> String {
        format!("{TITLE} — {}", self.label())
    }

    /// La taille de rendu des slides : celle de l'écran (bornée à 2560 de large : au-delà, la
    /// carte graphique agrandit), sinon 1920 × 1080.
    pub fn render_size(&self) -> (u32, u32) {
        match &self.screen {
            Some(s) if s.width > 0 && s.height > 0 => {
                if s.width > 2560 {
                    (2560, (2560.0 * s.height as f32 / s.width as f32).round() as u32)
                } else {
                    (s.width, s.height)
                }
            }
            _ => (1920, 1080),
        }
    }

    /// Ce que l'opérateur lit dans la barre : « Écran 2 — 1920 × 1080 » ou « Fenêtre ».
    pub fn label(&self) -> String {
        let place = self.screen.as_ref().map_or_else(|| "Fenêtre".into(), |s| s.label.clone());
        match self.kind {
            None => place,
            Some(kind) => format!("{place} · {}", kind.label()),
        }
    }

    /// Montre la fenêtre de projection, et rend ce que l'opérateur y a demandé au clavier.
    pub fn show(
        &mut self,
        ctx: &Context,
        stage: &Stage,
        outputs: &Outputs,
        video: Option<&egui::TextureHandle>,
        look: &Look<'_>,
        now: f64,
    ) -> Keys {
        let full = self.screen.is_some();
        let title = self.title();
        let mut builder = ViewportBuilder::default().with_title(&title).with_min_inner_size([320.0, 180.0]);
        if let Some(icon) = crate::theme::window_icon() {
            builder = builder.with_icon(icon);
        }
        builder = if let Some(screen) = &self.screen {
            // Toujours plein écran, sans bord ni barre des tâches ; la fenêtre naît déjà sur l'écran
            // de la salle (Windows la pose ensuite au pixel près).
            builder
                .with_decorations(false)
                .with_always_on_top()
                .with_taskbar(false)
                .with_resizable(false)
                .with_position([screen.x as f32, screen.y as f32])
        } else {
            builder.with_inner_size([960.0, 540.0])
        };
        let settings = look.settings;
        let mut keys = Keys { keep: true, ..Keys::default() };
        let shown_at = *self.shown_at.get_or_insert(now);
        let hint = full && self.alone && settings.key_hint && now - shown_at < 3.0 && self.closing_at.is_none();
        let curtain = self.curtain(settings, now).max(if self.kind.is_none() {
            look.blackout.opacity(settings, now)
        } else {
            0.0
        });
        let fading = full
            && (self.curtain(settings, now) > 0.0 && self.curtain(settings, now) < 1.0
                || look.blackout.fading(settings, now));
        // Windows peut déplacer la fenêtre (écran rebranché, résolution changée, barre des tâches) :
        // sa place est vérifiée toutes les deux secondes.
        let check = full && (!self.placed || now - self.checked_at >= 2.0);
        if check {
            self.checked_at = now;
        }
        let id = ViewportId::from_hash_of(("projection", self.key()));
        let closing = self.closing_at.is_some();
        let typed = &mut self.typed;
        let first = !self.placed;
        let placed = &mut self.placed;
        let screen = self.screen.clone();
        let kind = self.kind;
        ctx.show_viewport_immediate(id, builder, |ui, _| {
            let ctx = ui.ctx().clone();
            if let Some(screen) = &screen
                && check
            {
                *placed = screens::place(&title, screen, first);
            }
            // Les touches d'un diaporama PowerPoint.
            ctx.input(|i| {
                use egui::Key;
                if i.viewport().close_requested() || i.key_pressed(Key::Escape) || i.key_pressed(Key::F5) {
                    keys.keep = false;
                }
                if full && i.viewport().close_requested() {
                    // Alt+F4 : la fenêtre reste le temps du fondu au noir, puis la régie la ferme.
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
                for event in &i.events {
                    if let egui::Event::Text(text) = event {
                        for c in text.chars().filter(char::is_ascii_digit) {
                            if typed.len() < 4 {
                                typed.push(c);
                            }
                        }
                    }
                }
                if i.key_pressed(Key::Enter) {
                    match slide_number(typed) {
                        Some(row) => keys.goto = Some(row),
                        None => keys.step += 1,
                    }
                    typed.clear();
                }
                if [Key::ArrowRight, Key::ArrowDown, Key::PageDown, Key::Space].iter().any(|k| i.key_pressed(*k)) {
                    keys.step += 1;
                    typed.clear();
                }
                if [Key::ArrowLeft, Key::ArrowUp, Key::PageUp, Key::Backspace].iter().any(|k| i.key_pressed(*k)) {
                    keys.step -= 1;
                    typed.clear();
                }
                if i.key_pressed(Key::Home) {
                    keys.edge = Some(true);
                }
                if i.key_pressed(Key::End) {
                    keys.edge = Some(false);
                }
                if i.key_pressed(Key::B) || i.key_pressed(Key::Period) {
                    keys.black = true;
                }
                if i.key_pressed(Key::T) {
                    keys.hide = true;
                }
            });
            CentralPanel::no_frame().show(ui, |ui| {
                let area = ui.max_rect();
                if kind.is_none() {
                    ui.painter().rect_filled(area, 0.0, Color32::BLACK);
                    let inner = safe_area(area, settings.safe_margin);
                    if stage.idle() && video.is_none() {
                        match settings.idle {
                            Idle::Black => {}
                            Idle::Background => stage.paint_resting(ui.painter(), inner),
                            Idle::Welcome | Idle::Logo => {
                                if let Some(texture) = look.welcome {
                                    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                                    let rect = fit(inner, texture.size_vec2());
                                    ui.painter().image(texture.id(), rect, uv, Color32::WHITE);
                                }
                            }
                        }
                    } else {
                        stage.paint(ui.painter(), inner, now);
                    }
                    if let Some(texture) = video {
                        crate::video::paint(ui.painter(), inner, texture);
                    }
                } else if let Some(kind) = kind
                    && let Some(texture) = outputs.texture(kind)
                {
                    // Une image 16:9 sur un écran qui ne l'est pas (letterbox) : les marges sont à la
                    // couleur de clé, que le mélangeur efface.
                    let fill = match outputs.wanted().key {
                        Some(key) if kind.transparent() => Color32::from_rgb(key.0[0], key.0[1], key.0[2]),
                        _ => Color32::BLACK,
                    };
                    ui.painter().rect_filled(area, 0.0, fill);
                    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                    ui.painter().image(texture.id(), fit(area, texture.size_vec2()), uv, Color32::WHITE);
                }
                if curtain > 0.0 {
                    let a = (curtain.clamp(0.0, 1.0) * 255.0).round() as u8;
                    ui.painter().rect_filled(area, 0.0, Color32::from_black_alpha(a));
                }
                if full && ui.rect_contains_pointer(area) {
                    // Pas de flèche sur l'écran de la salle.
                    ctx.set_cursor_icon(CursorIcon::None);
                }
                if hint {
                    let text =
                        "Échap : revenir à la régie   ·   ← → : slides   ·   B : écran noir   ·   T : masquer le texte";
                    let font = egui::FontId::proportional(15.0);
                    let galley = ui.painter().layout_no_wrap(text.into(), font, Color32::WHITE);
                    let pos = egui::pos2(area.center().x - galley.size().x / 2.0, area.max.y - 56.0);
                    let back = egui::Rect::from_min_size(pos, galley.size()).expand2(egui::vec2(14.0, 8.0));
                    ui.painter().rect_filled(back, 8.0, Color32::from_black_alpha(170));
                    ui.painter().galley(pos, galley, Color32::WHITE);
                    ctx.request_repaint_after(std::time::Duration::from_millis(500));
                }
                if fading {
                    ctx.request_repaint();
                }
            });
        });
        if closing {
            keys.keep = true;
        }
        keys
    }
}

/// Le plus grand rectangle de proportions `size`, centré dans `area`.
pub fn fit(area: egui::Rect, size: egui::Vec2) -> egui::Rect {
    if size.x <= 0.0 || size.y <= 0.0 {
        return area;
    }
    let scale = (area.width() / size.x).min(area.height() / size.y);
    egui::Rect::from_center_size(area.center(), size * scale)
}

/// La taille de rendu d'une sortie HDMI : celle de l'écran, ou du 16:9 qui y tient (letterbox).
pub fn hdmi_size((w, h): (u32, u32), letterbox: bool) -> (u32, u32) {
    if !letterbox || w == 0 || h == 0 || w * 9 == h * 16 {
        return (w, h);
    }
    if w * 9 > h * 16 { (h * 16 / 9, h) } else { (w, w * 9 / 16) }
}

/// Ce que l'opérateur a demandé dans la fenêtre de projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Keys {
    /// Faux : la projection se ferme (Échap, F5, fermeture).
    pub keep: bool,
    /// Slides suivants (positif) ou précédents (négatif).
    pub step: i32,
    /// T : masquer ou afficher le texte.
    pub hide: bool,
    /// B ou « . » : écran noir, ou retour.
    pub black: bool,
    /// Début (vrai) ou Fin (faux) : le premier ou le dernier slide.
    pub edge: Option<bool>,
    /// Un numéro puis Entrée : ce slide (compté à partir de 0).
    pub goto: Option<usize>,
}

#[cfg(test)]
mod tests {
    #[test]
    fn hdmi_outputs_keep_16_9_on_other_screens() {
        assert_eq!(hdmi_size((1920, 1200), true), (1920, 1080));
        assert_eq!(hdmi_size((1920, 1200), false), (1920, 1200));
        assert_eq!(hdmi_size((1440, 1080), true), (1440, 810));
        assert_eq!(hdmi_size((1920, 1080), true), (1920, 1080));
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1920.0, 1200.0));
        let r = fit(area, egui::vec2(1920.0, 1080.0));
        assert_eq!((r.min.y, r.max.y), (60.0, 1140.0));
    }

    use super::*;

    #[test]
    fn render_size_follows_the_screen() {
        let screen =
            |w, h| Screen { device: "x".into(), label: "x".into(), x: 0, y: 0, width: w, height: h, primary: false };
        let p = Projector::on(screen(1280, 720));
        assert_eq!(p.render_size(), (1280, 720));
        let p = Projector::on(screen(3840, 2160));
        assert_eq!(p.render_size(), (2560, 1440));
        assert_eq!(Projector::windowed().render_size(), (1920, 1080));
    }

    #[test]
    fn the_local_settings_are_read_kept_in_bounds_and_default_to_a_quiet_black_screen() {
        let defaults = LocalSettings::default();
        assert_eq!((defaults.idle, defaults.keep_awake, defaults.key_hint), (Idle::Black, true, true));
        assert_eq!(LocalSettings::from_section(None), defaults);
        let section = serde_json::json!({ KEY: { "idle": "welcome", "safe_margin": 40.0, "fade_seconds": -1.0 } });
        let read = LocalSettings::from_section(Some(&section));
        assert_eq!((read.idle, read.safe_margin, read.fade_seconds), (Idle::Welcome, 10.0, 0.0));
        assert!(read.keep_awake, "une valeur absente garde celle par défaut");
        let round = serde_json::json!({ KEY: read.to_value() });
        assert_eq!(LocalSettings::from_section(Some(&round)), read);
    }

    #[test]
    fn the_black_screen_and_the_closing_fade_like_powerpoint() {
        let settings = LocalSettings { fade_seconds: 0.5, ..LocalSettings::default() };
        let mut black = Blackout::default();
        assert_eq!(black.opacity(&settings, 10.0), 0.0);
        black.toggle(10.0, settings.fade_seconds);
        assert!((black.opacity(&settings, 10.25) - 0.5).abs() < 1e-3, "à mi-fondu");
        assert_eq!(black.opacity(&settings, 11.0), 1.0);
        black.toggle(11.0, settings.fade_seconds);
        assert_eq!(black.opacity(&settings, 12.0), 0.0);

        let screen =
            Screen { device: "x".into(), label: "x".into(), x: 0, y: 0, width: 1920, height: 1080, primary: false };
        let mut full = Projector::on(screen);
        full.close(20.0);
        assert!(full.closing() && !full.closed(&settings, 20.2), "le fondu au noir avant de fermer");
        assert!(full.closed(&settings, 20.5));
        let instant = LocalSettings { fade_seconds: 0.0, ..settings.clone() };
        let mut window = Projector::windowed();
        window.close(20.0);
        assert!(window.closed(&settings, 20.0) && window.closed(&instant, 20.0), "une fenêtre se ferme tout de suite");
    }

    #[test]
    fn the_safe_area_and_the_slide_number() {
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1920.0, 1080.0));
        let inner = safe_area(area, 5.0);
        assert_eq!((inner.min.x, inner.min.y, inner.max.x, inner.max.y), (96.0, 54.0, 1824.0, 1026.0));
        assert_eq!(safe_area(area, 0.0), area);
        assert_eq!(slide_number("12"), Some(11));
        assert_eq!((slide_number("0"), slide_number("")), (None, None));
    }
}
