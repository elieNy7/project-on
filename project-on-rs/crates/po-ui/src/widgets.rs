//! Les composants de l'interface : boutons (à icône, principaux, fantômes), contrôle segmenté,
//! interrupteur, pastilles, lignes de liste et champ de recherche. Dessinés à la main pour une
//! allure homogène.
//!
//! Origine : `pgraphics-rs/crates/pgraphics/src/widgets.rs` (Pgraphics, ParaTech SARL), repris le
//! 2026-11-10 et publié sous la licence MIT de Project-On. Adaptations : pas de traduction, pas de
//! vu-mètre ni de pastille de sortie ; un champ de recherche en plus.

use std::sync::Arc;

use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Galley, Layout, Margin, Rect, Response, RichText, Sense, Stroke, Ui,
    Vec2, pos2, vec2,
};

use crate::icons::{self, Icon};
use crate::theme::*;

/// L'échelle des boutons : compacte comme dans les logiciels de régie.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Small,
    Normal,
    /// Les commandes du direct (Projeter, Masquer).
    Large,
    /// L'envoi au direct : la commande qu'on vise sans regarder.
    Hero,
}

impl Size {
    /// La hauteur, plus basse quand l'interface est compacte ([`crate::theme::set_compact`]).
    pub fn height(self) -> f32 {
        match (self, compact()) {
            (Size::Small, false) => 22.0,
            (Size::Normal, false) => 26.0,
            (Size::Large, false) => 32.0,
            (Size::Hero, false) => 40.0,
            (Size::Small, true) => 20.0,
            (Size::Normal, true) => 24.0,
            (Size::Large, true) => 24.0,
            (Size::Hero, true) => 30.0,
        }
    }

    pub fn font(self) -> FontId {
        match (self, compact()) {
            (Size::Small, false) => medium(11.0),
            (Size::Normal, false) => medium(12.5),
            (Size::Large, false) => semibold(13.0),
            (Size::Hero, false) => bold(14.5),
            (Size::Small, true) => medium(10.5),
            (Size::Normal, true) => medium(12.0),
            (Size::Large, true) => medium(12.0),
            (Size::Hero, true) => semibold(12.5),
        }
    }

    fn glyph(self) -> f32 {
        let side = match self {
            Size::Small => 12.0,
            Size::Normal => 14.0,
            Size::Large => 16.0,
            Size::Hero => 18.0,
        };
        if compact() { side - 1.0 } else { side }
    }

    fn pad(self) -> f32 {
        let pad = match self {
            Size::Small => 8.0,
            Size::Normal => 10.0,
            Size::Large => 12.0,
            Size::Hero => 14.0,
        };
        if compact() { pad - 2.0 } else { pad }
    }

    /// L'arrondi : le même partout depuis la refonte (contrôles plats).
    fn radius(self) -> u8 {
        RADIUS
    }
}

/// La durée du fondu de survol (discret : seuls le survol et l'appui s'animent).
const HOVER_TIME: f32 = 0.12;

/// Le survol, adouci : 0 → 1 en un dixième de seconde.
pub fn hover_t(ui: &Ui, response: &Response, on: bool) -> f32 {
    ui.ctx().animate_bool_with_time(response.id.with("survol"), on, HOVER_TIME)
}

/// Le côté d'un bouton icône seul (celui d'un bouton ordinaire).
pub fn icon_button_side() -> f32 {
    Size::Normal.height()
}
const GAP: f32 = 6.0;

/// Mélange vers le blanc (survol) ou le noir (appui).
fn lift(c: Color32, t: f32) -> Color32 {
    if t >= 0.0 { c.lerp_to_gamma(Color32::WHITE, t) } else { c.lerp_to_gamma(Color32::BLACK, -t) }
}

/// La couleur des en-têtes de section : un or éteint.
const SECTION: Color32 = Color32::from_rgb(0xa8, 0x95, 0x6c);

/// Un en-tête de section : petites capitales espacées, or éteint, suivies d'un filet.
pub fn section(ui: &mut Ui, title: &str) {
    ui.add_space(if compact() { 8.0 } else { 12.0 });
    let r = ui.label(RichText::new(title.to_uppercase()).font(semibold(10.5)).color(SECTION).extra_letter_spacing(1.0));
    let (x0, x1, y) = (r.rect.max.x + 10.0, ui.max_rect().max.x, r.rect.center().y);
    if x1 > x0 + 8.0 {
        ui.painter().hline(x0..=x1, y, Stroke::new(1.0, BORDER));
    }
    ui.add_space(3.0);
}

/// Un en-tête de section avec des actions alignées à droite.
pub fn section_with(ui: &mut Ui, title: &str, actions: impl FnOnce(&mut Ui)) {
    ui.add_space(if compact() { 5.0 } else { 8.0 });
    ui.horizontal(|ui| {
        ui.label(RichText::new(title.to_uppercase()).font(semibold(10.5)).color(SECTION).extra_letter_spacing(1.0));
        ui.with_layout(Layout::right_to_left(Align::Center), actions);
    });
}

/// Une carte : surface plate, bordure fine, petits coins.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    egui::Frame::NONE
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(Margin::same(if compact() { 10 } else { 14 }))
        .show(ui, add)
}

/// Un bouton icône seul, discret (il s'éclaire au survol).
pub fn icon_button(ui: &mut Ui, icon: Icon, tip: &str) -> Response {
    icon_button_sized(ui, icon, tip, icon_button_side(), MUTED)
}

pub fn icon_button_sized(ui: &mut Ui, icon: Icon, tip: &str, size: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let t = hover_t(ui, &response, response.hovered());
    if t > 0.0 {
        ui.painter().rect_filled(rect, CornerRadius::same(RADIUS), HOVER.gamma_multiply(t));
    }
    let inset = (size * 0.22).round();
    icons::paint(ui.painter(), rect.shrink(inset), icon, color.lerp_to_gamma(TEXT, t));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    response.on_hover_text(tip)
}

/// Un bouton icône à deux états.
pub fn icon_toggle(ui: &mut Ui, icon: Icon, on: bool, color: Color32, tip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(icon_button_side()), Sense::click());
    let t = hover_t(ui, &response, response.hovered());
    let painter = ui.painter();
    if on {
        painter.rect_filled(rect, CornerRadius::same(RADIUS), color.gamma_multiply(0.18));
        painter.rect_stroke(
            rect,
            CornerRadius::same(RADIUS),
            Stroke::new(1.0, color.gamma_multiply(0.45)),
            egui::StrokeKind::Inside,
        );
    } else if t > 0.0 {
        painter.rect_filled(rect, CornerRadius::same(RADIUS), HOVER.gamma_multiply(t));
    }
    let tint = if on {
        color
    } else if response.hovered() {
        TEXT
    } else {
        MUTED
    };
    icons::paint(painter, rect.shrink(6.0), icon, tint);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, tip));
    response.on_hover_text(tip)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    /// Rempli d'une couleur (action principale).
    Primary(Color32),
    /// Bouton ordinaire : un fond plus clair que son panneau, sans bordure.
    Secondary,
    /// Fantôme qui rougit au survol.
    Danger,
}

fn galley(ui: &Ui, text: &str, font: FontId) -> Arc<Galley> {
    ui.painter().layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER)
}

/// Un bouton ordinaire : icône facultative, texte, ton ; sa largeur suit le texte.
pub fn button(ui: &mut Ui, icon: Option<Icon>, text: &str, tone: Tone) -> Response {
    button_at(ui, Size::Normal, icon, text, tone, true)
}

/// Un bouton à une taille de l'échelle, sa largeur suivant le texte.
pub fn button_at(ui: &mut Ui, size: Size, icon: Option<Icon>, text: &str, tone: Tone, enabled: bool) -> Response {
    let g = (!text.is_empty()).then(|| galley(ui, text, size.font()));
    let content = icon.map_or(0.0, |_| size.glyph()) + g.as_ref().map_or(0.0, |g| g.size().x);
    let gap = if icon.is_some() && g.is_some() { GAP } else { 0.0 };
    let width = (content + gap + size.pad() * 2.0).max(size.height());
    button_sized(ui, width, size, icon, text, tone, enabled)
}

/// Un bouton de largeur imposée, le contenu centré.
pub fn button_sized(
    ui: &mut Ui,
    width: f32,
    size: Size,
    icon: Option<Icon>,
    text: &str,
    tone: Tone,
    enabled: bool,
) -> Response {
    let g = (!text.is_empty()).then(|| galley(ui, text, size.font()));
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(width, size.height()), sense);
    paint_button(ui, rect, &response, icon, g, tone, size, enabled);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    response
}

fn paint_button(
    ui: &Ui,
    rect: Rect,
    response: &Response,
    icon: Option<Icon>,
    text: Option<Arc<Galley>>,
    tone: Tone,
    size: Size,
    enabled: bool,
) {
    let pressed = enabled && response.is_pointer_button_down_on();
    let t = hover_t(ui, response, enabled && response.hovered());
    let radius = CornerRadius::same(size.radius());
    let icon_size = size.glyph();
    let alpha = if enabled { 1.0 } else { 0.4 };
    let painter = ui.painter();
    let fg = match tone {
        Tone::Primary(_) if !enabled => {
            // Désactivé : un ton neutre (l'or ou le rouge éteints paraissaient sales).
            painter.rect_filled(rect, radius, RAISED.gamma_multiply(0.7));
            painter.rect_stroke(rect, radius, Stroke::new(1.0, BORDER), egui::StrokeKind::Inside);
            FAINT
        }
        Tone::Primary(c) => {
            // Plat : la couleur pleine, un peu plus claire au survol, plus sombre à l'appui.
            let fill = if pressed { lift(c, -0.14) } else { lift(c, 0.10 * t) };
            painter.rect_filled(rect, radius, fill.gamma_multiply(alpha));
            crate::theme::on_color(c)
        }
        Tone::Secondary => {
            let fill = if pressed { RAISED.lerp_to_gamma(WELL, 0.35) } else { RAISED.lerp_to_gamma(HOVER, t) };
            painter.rect_filled(rect, radius, fill.gamma_multiply(alpha));
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(1.0, BORDER_STRONG.lerp_to_gamma(ACCENT, 0.35 * t).gamma_multiply(alpha)),
                egui::StrokeKind::Inside,
            );
            TEXT
        }
        Tone::Danger => {
            if t > 0.0 {
                painter.rect_filled(rect, radius, PGM.gamma_multiply(0.14 * t));
            }
            MUTED.lerp_to_gamma(PGM, t)
        }
    };
    // Le texte : déjà neutre sur un bouton principal désactivé, estompé ailleurs.
    let ink = if !enabled && matches!(tone, Tone::Primary(_)) { fg } else { fg.gamma_multiply(alpha) };
    let gap = if icon.is_some() && text.is_some() { GAP } else { 0.0 };
    let content_w = icon.map_or(0.0, |_| icon_size) + gap + text.as_ref().map_or(0.0, |g| g.size().x);
    // À l'appui, le contenu s'enfonce d'un pixel.
    let dy = if pressed { 1.0 } else { 0.0 };
    let mut x = rect.center().x - content_w / 2.0;
    if let Some(icon) = icon {
        let r = Rect::from_center_size(pos2(x + icon_size / 2.0, rect.center().y + dy), Vec2::splat(icon_size));
        icons::paint(painter, r, icon, ink);
        x += icon_size + gap;
    }
    if let Some(g) = text {
        let pos = pos2(x, rect.center().y - g.size().y / 2.0 + dy);
        painter.galley(pos, g, ink);
    }
}

/// Un contrôle segmenté : renvoie vrai si la valeur a changé.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let size = Size::Small;
    let (height, pad) = (size.height(), size.pad());
    let inset = 2.0;
    let segments: Vec<(T, &str, Arc<Galley>, f32)> = options
        .iter()
        .map(|(v, text)| {
            let g = galley(ui, text, size.font());
            let w = g.size().x + pad * 2.0;
            (*v, *text, g, w)
        })
        .collect();
    let total: f32 = segments.iter().map(|s| s.3).sum::<f32>() + inset * 2.0;
    // Chaque contrôle a ses propres identifiants (plusieurs peuvent partager une page).
    let (outer, base) = ui.allocate_exact_size(vec2(total, height + inset * 2.0), Sense::hover());
    let radius = size.radius();
    ui.painter().rect(outer, CornerRadius::same(radius + 1), WELL, Stroke::new(1.0, BORDER), egui::StrokeKind::Inside);
    let mut x = outer.min.x + inset;
    let mut changed = false;
    for (i, (v, label, g, w)) in segments.into_iter().enumerate() {
        let rect = Rect::from_min_size(pos2(x, outer.min.y + inset), vec2(w, height));
        let response = ui.interact(rect, base.id.with(("segment", i)), Sense::click());
        let selected = *value == v;
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, label));
        let t = hover_t(ui, &response, response.hovered());
        let painter = ui.painter();
        let r = CornerRadius::same(radius);
        if selected {
            painter.rect_filled(rect, r, HOVER);
            painter.rect_stroke(rect, r, Stroke::new(1.0, ACCENT.gamma_multiply(0.55)), egui::StrokeKind::Inside);
        } else if t > 0.0 {
            painter.rect_filled(rect, r, SURFACE.gamma_multiply(t));
        }
        let color = if selected { TEXT } else { MUTED.lerp_to_gamma(TEXT, t * 0.6) };
        painter.galley(pos2(rect.min.x + pad, rect.center().y - g.size().y / 2.0), g, color);
        if response.clicked() && !selected {
            *value = v;
            changed = true;
        }
        x += w;
    }
    changed
}

/// Une petite pastille de texte (traduction, état).
pub fn chip(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let g = galley(ui, text, semibold(10.0));
    let size = vec2(g.size().x + 10.0, 16.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(RADIUS), color.gamma_multiply(0.16));
    painter.rect_stroke(
        rect,
        CornerRadius::same(RADIUS),
        Stroke::new(1.0, color.gamma_multiply(0.35)),
        egui::StrokeKind::Inside,
    );
    painter.galley(pos2(rect.min.x + 5.0, rect.center().y - g.size().y / 2.0), g, color);
    response
}

/// Une étiquette d'état pleine (« APERÇU » en vert, « DIRECT » en rouge), façon ProPresenter.
pub fn status_pill(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let g = ui.painter().layout_no_wrap(text.to_string(), bold(10.0), crate::theme::on_color(color));
    let size = vec2(g.size().x + 10.0, 16.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(2), color);
    painter.galley(pos2(rect.min.x + 5.0, rect.center().y - g.size().y / 2.0), g, crate::theme::on_color(color));
    response
}

/// Ce que montre une tuile de liste : rien, la sélection (or), l'Aperçu (vert) ou le direct (rouge).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    None,
    Selected,
    Preview,
    Live,
}

impl Mark {
    pub fn color(self) -> Option<Color32> {
        match self {
            Mark::None => None,
            Mark::Selected => Some(ACCENT),
            Mark::Preview => Some(PREVIEW),
            Mark::Live => Some(LIVE),
        }
    }
}

/// Le fond d'une tuile de liste (verset, strophe, paragraphe, slide de playlist) : relief léger,
/// survol adouci, teinte et liseré lumineux de sa marque.
pub fn paint_tile(ui: &Ui, rect: Rect, response: &Response, mark: Mark) {
    let t = hover_t(ui, response, response.hovered());
    let painter = ui.painter();
    let radius = CornerRadius::same(RADIUS);
    match mark.color() {
        // Marquée : un fond teinté de sa couleur et un filet plein à gauche.
        Some(c) => {
            let fill = if mark == Mark::Selected { SELECTION } else { PANEL.lerp_to_gamma(c, 0.12) };
            painter.rect_filled(rect, radius, fill.lerp_to_gamma(HOVER, 0.35 * t));
            let bar = Rect::from_min_size(rect.min, vec2(3.0, rect.height()));
            painter.rect_filled(bar, CornerRadius { nw: RADIUS, sw: RADIUS, ne: 0, se: 0 }, c);
        }
        // Ordinaire : une ligne de liste, séparée de la suivante par un filet ; survol éclairé.
        None => {
            if t > 0.0 {
                painter.rect_filled(rect, radius, SURFACE.gamma_multiply(t));
            }
            painter.hline(rect.x_range(), rect.max.y - 0.5, Stroke::new(1.0, BORDER.gamma_multiply(0.7)));
        }
    }
}

/// L'état d'une sortie (Salle, Web, NDI…) dans une barre : un point, un nom et, s'il y en a un, un
/// détail. Le point est plein et coloré quand elle marche, creux quand elle est arrêtée : l'état se
/// lit sans la couleur. `label` nomme le bouton pour les lecteurs d'écran.
pub fn output_chip(ui: &mut Ui, name: &str, detail: &str, on: bool, color: Color32, label: &str) -> Response {
    let g = galley(ui, name, medium(11.5));
    let d = (!detail.is_empty()).then(|| galley(ui, detail, regular(11.0)));
    let detail_w = d.as_ref().map_or(0.0, |d| d.size().x + 6.0);
    let size = vec2(8.0 + 8.0 + 6.0 + g.size().x + detail_w + 9.0, Size::Normal.height());
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    let t = hover_t(ui, &response, response.hovered());
    let painter = ui.painter();
    let radius = CornerRadius::same(RADIUS);
    let fill = if on { PANEL.lerp_to_gamma(color, 0.14) } else { Color32::TRANSPARENT };
    painter.rect_filled(rect, radius, fill.lerp_to_gamma(HOVER, 0.6 * t));
    let border = if on { color.gamma_multiply(0.5) } else { BORDER.lerp_to_gamma(BORDER_STRONG, t) };
    painter.rect_stroke(rect, radius, Stroke::new(1.0, border), egui::StrokeKind::Inside);
    let center = pos2(rect.min.x + 12.0, rect.center().y);
    if on {
        painter.circle_filled(center, 3.5, color);
    } else {
        painter.circle_stroke(center, 3.0, Stroke::new(1.2, FAINT));
    }
    let x = rect.min.x + 22.0;
    let width = g.size().x;
    let ink = if on { TEXT } else { MUTED.lerp_to_gamma(TEXT, t) };
    painter.galley(pos2(x, rect.center().y - g.size().y / 2.0), g, ink);
    if let Some(d) = d {
        painter.galley(pos2(x + width + 6.0, rect.center().y - d.size().y / 2.0), d, MUTED);
    }
    response
}

/// Le titre d'un bloc de réglages ou d'une carte : une phrase, sans capitales forcées.
pub fn heading(ui: &mut Ui, title: &str, hint: &str) {
    ui.label(RichText::new(title).font(semibold(13.0)).color(TEXT));
    if !hint.is_empty() {
        ui.label(RichText::new(hint).font(regular(11.5)).color(MUTED));
    }
    ui.add_space(4.0);
}

/// Ce que montre une carte d'action ([`action_card`]) : une icône, un titre, ce qu'elle fait et son
/// raccourci (vide : aucun).
#[derive(Clone, Copy, Debug)]
pub struct Card<'a> {
    pub icon: Icon,
    pub title: &'a str,
    pub text: &'a str,
    pub key: &'a str,
}

/// Une carte d'action, cliquable en entier. `on` : ce qu'elle commande est au direct.
pub fn action_card(ui: &mut Ui, size: Vec2, card: Card, on: bool, enabled: bool) -> Response {
    let Card { icon, title, text, key } = card;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, title));
    let t = hover_t(ui, &response, enabled && response.hovered());
    let radius = CornerRadius::same(RADIUS);
    let fill = if on { PANEL.lerp_to_gamma(LIVE, 0.12) } else { SURFACE.lerp_to_gamma(RAISED, t) };
    let border = if on { LIVE.gamma_multiply(0.7) } else { BORDER.lerp_to_gamma(BORDER_STRONG, t) };
    ui.painter().rect(rect, radius, fill, Stroke::new(1.0, border), egui::StrokeKind::Inside);
    let alpha = if enabled { 1.0 } else { 0.45 };
    let tint = if on { LIVE } else { ACCENT };
    let glyph = Rect::from_min_size(rect.min + vec2(12.0, 12.0), Vec2::splat(18.0));
    icons::paint(ui.painter(), glyph, icon, tint.gamma_multiply(alpha));
    let mut room = rect.width() - 52.0;
    if !key.is_empty() {
        let r = paint_text(
            ui,
            pos2(rect.max.x - 10.0, rect.min.y + 13.0),
            Align2::RIGHT_TOP,
            key,
            regular(10.5),
            FAINT,
            rect.width() * 0.45,
        );
        room -= r.width() + 8.0;
    }
    let x = rect.min.x + 40.0;
    paint_text(
        ui,
        pos2(x, rect.min.y + 12.0),
        Align2::LEFT_TOP,
        title,
        semibold(12.5),
        TEXT.gamma_multiply(alpha),
        room,
    );
    let rows = (((rect.height() - 40.0) / 15.0).floor() as usize).max(1);
    paint_wrapped(
        ui,
        pos2(x, rect.min.y + 31.0),
        text,
        regular(11.5),
        MUTED.gamma_multiply(alpha),
        rect.width() - 52.0,
        rows,
    );
    response
}

/// Une touche du clavier, dessinée comme une touche.
pub fn key_cap(ui: &mut Ui, text: &str) -> Response {
    let g = galley(ui, text, medium(11.0));
    let (rect, response) = ui.allocate_exact_size(vec2(g.size().x + 12.0, 18.0), Sense::hover());
    let painter = ui.painter();
    let radius = CornerRadius::same(RADIUS);
    painter.rect(rect, radius, RAISED, Stroke::new(1.0, BORDER_STRONG), egui::StrokeKind::Inside);
    painter.galley(pos2(rect.min.x + 6.0, rect.center().y - g.size().y / 2.0), g, TEXT);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    response
}

/// Un point d'état.
pub fn dot(ui: &mut Ui, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
    response
}

/// Une ligne de liste sélectionnable : survol, sélection avec un liseré ambre.
pub fn list_row(ui: &mut Ui, selected: bool, height: f32, label: &str) -> (Rect, Response) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, selected, label));
    let t = hover_t(ui, &response, response.hovered() && !selected);
    let painter = ui.painter();
    let radius = CornerRadius::same(RADIUS);
    if selected {
        painter.rect_filled(rect, radius, SELECTION);
        let bar = Rect::from_min_size(rect.min, vec2(2.0, rect.height()));
        painter.rect_filled(bar, CornerRadius { nw: RADIUS, sw: RADIUS, ne: 0, se: 0 }, ACCENT);
    } else if t > 0.0 {
        painter.rect_filled(rect, radius, SURFACE.gamma_multiply(t));
    }
    (rect, response)
}

/// Une image aux coins arrondis, remplissant `rect`.
pub fn paint_image_rounded(painter: &egui::Painter, rect: Rect, texture: egui::TextureId, radius: CornerRadius) {
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    painter.add(egui::epaint::RectShape::filled(rect, radius, Color32::WHITE).with_texture(texture, uv));
}

/// Le plus grand rectangle aux proportions de `size` tenant dans `outer`, centré.
pub fn fit_in(outer: Rect, size: Vec2) -> Rect {
    if size.x <= 0.0 || size.y <= 0.0 {
        return outer;
    }
    let scale = (outer.width() / size.x).min(outer.height() / size.y);
    Rect::from_center_size(outer.center(), size * scale)
}

/// Un texte peint, tronqué à `max_width`.
pub fn paint_text(
    ui: &Ui,
    pos: egui::Pos2,
    anchor: Align2,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> Rect {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width.max(10.0));
    let g = ui.painter().layout_job(job);
    let rect = anchor.anchor_size(pos, g.size());
    ui.painter().galley(rect.min, g, color);
    rect
}

/// Un texte peint sur plusieurs lignes (au plus `max_rows`), dans `width`.
pub fn paint_wrapped(
    ui: &Ui,
    pos: egui::Pos2,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    max_rows: usize,
) -> Rect {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), font, color, width.max(10.0));
    job.wrap.max_rows = max_rows;
    let g = ui.painter().layout_job(job);
    let rect = Rect::from_min_size(pos, g.size());
    ui.painter().galley(rect.min, g, color);
    rect
}

/// Un champ de recherche : loupe, texte, croix pour effacer. Rend la réponse du champ.
pub fn search_field(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let height = Size::Normal.height();
    let (outer, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    // Le contour devient or quand le champ a le clavier (l'état de l'image précédente).
    let focus_id = ui.scope_id().with(("champ-recherche", hint));
    let focused = ui.ctx().memory(|m| m.focused()).is_some_and(|f| f == focus_id);
    let t = ui.ctx().animate_bool_with_time(focus_id.with("focus"), focused, HOVER_TIME);
    let radius = CornerRadius::same(RADIUS);
    ui.painter().rect(
        outer,
        radius,
        WELL,
        Stroke::new(1.0, BORDER_STRONG.lerp_to_gamma(ACCENT, 0.7 * t)),
        egui::StrokeKind::Inside,
    );
    let glyph = Rect::from_center_size(pos2(outer.min.x + 14.0, outer.center().y), Vec2::splat(13.0));
    icons::paint(ui.painter(), glyph, Icon::Search, FAINT.lerp_to_gamma(ACCENT, t));
    let clear = !text.is_empty();
    let edit_rect = Rect::from_min_max(
        pos2(outer.min.x + 26.0, outer.min.y + 1.0),
        pos2(outer.max.x - if clear { 26.0 } else { 8.0 }, outer.max.y - 1.0),
    );
    let response = ui.put(
        edit_rect,
        egui::TextEdit::singleline(text)
            .id(focus_id)
            .hint_text(RichText::new(hint).color(FAINT))
            .frame(egui::Frame::NONE)
            .align(Align2::LEFT_CENTER)
            .font(regular(12.0)),
    );
    // Le nom du champ pour les lecteurs d'écran (et les essais) : son invite.
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(hint));
    if clear {
        let x = Rect::from_center_size(pos2(outer.max.x - 13.0, outer.center().y), Vec2::splat(18.0));
        let r = ui.interact(x, response.id.with("effacer"), Sense::click());
        icons::paint(ui.painter(), x.shrink(4.0), Icon::X, if r.hovered() { TEXT } else { FAINT });
        if r.clicked() {
            text.clear();
            response.request_focus();
        }
    }
    response
}
