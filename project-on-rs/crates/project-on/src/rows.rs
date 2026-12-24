//! Les lignes à projeter : versets, strophes, paragraphes d'une bibliothèque, slides du programme
//! au direct. Toutes de la même hauteur, pour que l'œil et la souris retrouvent leur place : le
//! repère à gauche, deux lignes de texte pour reconnaître le passage, et à droite le nombre de
//! slides qu'il donnera. La ligne survolée montre un bouton qui l'envoie droit au direct.

use std::borrow::Cow;
use std::hash::Hash;

use egui::{Align2, CornerRadius, Rect, Response, RichText, ScrollArea, Sense, Ui, pos2, vec2};

use crate::icons::{self, Icon};
use crate::theme::*;
use crate::widgets::{self, Mark};

/// Une ligne.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Line<'a> {
    /// Une référence entière au-dessus du texte (les slides d'une playlist) ; vide : aucune.
    pub heading: Cow<'a, str>,
    /// Le repère (« 16 », « 12 », « Refrain ») ; vide : la suite du texte précédent.
    pub marker: Cow<'a, str>,
    pub text: Cow<'a, str>,
    /// À droite, en petit : « 3 slides », « suivant » ; vide : rien.
    pub note: Cow<'a, str>,
}

/// La forme de la liste.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub height: f32,
    /// La largeur de la colonne des repères.
    pub margin: f32,
    /// Le bouton « envoyer au direct » sur la ligne survolée.
    pub send: bool,
}

impl Look {
    /// Les entrées d'une bibliothèque.
    pub const ENTRIES: Look = Look { height: 48.0, margin: 34.0, send: true };
    /// Le programme au direct : un clic y suffit déjà.
    pub const PROGRAMME: Look = Look { height: 44.0, margin: 32.0, send: false };

    pub fn margin(self, margin: f32) -> Look {
        Look { margin, ..self }
    }
}

/// La liste. `goto` : la ligne à amener au tiers de la hauteur. `state` donne, pour une ligne à
/// l'écran, son nom (lecteurs d'écran, essais) et sa marque ; `each` reçoit sa réponse. Rend la
/// ligne à envoyer tout de suite au direct (son bouton).
#[allow(clippy::too_many_arguments)]
pub fn show<'a>(
    ui: &mut Ui,
    salt: impl Hash + std::fmt::Debug,
    look: Look,
    count: usize,
    goto: Option<usize>,
    line: impl Fn(usize) -> Line<'a>,
    state: impl Fn(usize) -> (String, Mark),
    mut each: impl FnMut(usize, &Response),
) -> Option<usize> {
    let mut sent = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut area = ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]);
        if let Some(row) = goto {
            let top = row as f32 * look.height - ui.available_height() / 3.0;
            area = area.vertical_scroll_offset(top.max(0.0));
        }
        area.show_rows(ui, look.height, count, |ui, range| {
            for i in range {
                let (label, mark) = state(i);
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), look.height), Sense::click());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                let line = line(i);
                let over = look.send && mark != Mark::Live && ui.rect_contains_pointer(rect);
                paint(ui, rect, look, &line, mark, &response, over);
                if over && send_button(ui, rect, i, &line.marker).clicked() {
                    sent = Some(i);
                }
                each(i, &response);
            }
        });
    });
    sent
}

/// La largeur gardée à droite pour le nombre de slides et le bouton d'envoi.
const RIGHT: f32 = 58.0;

/// En dessous de cette largeur (fenêtre en moitié d'écran), le texte prend toute la ligne : le
/// bouton d'envoi passe par-dessus au survol.
const NARROW: f32 = 300.0;

fn paint(ui: &Ui, rect: Rect, look: Look, line: &Line<'_>, mark: Mark, response: &Response, over: bool) {
    let row = rect.shrink2(vec2(0.0, 1.0));
    widgets::paint_tile(ui, row, response, mark);
    if response.has_focus() {
        let stroke = egui::Stroke::new(1.0, ACCENT.gamma_multiply(0.7));
        ui.painter().rect_stroke(row, CornerRadius::same(RADIUS), stroke, egui::StrokeKind::Inside);
    }
    let gold = match mark {
        Mark::Live => LIVE,
        Mark::Preview => PREVIEW,
        _ => ACCENT,
    };
    let x = rect.min.x + 10.0 + look.margin;
    let wide = look.send && rect.width() >= NARROW;
    let right = if wide || !line.note.is_empty() { RIGHT } else { 8.0 };
    let width = (rect.max.x - right - x).max(40.0);
    // Une ligne seule est centrée ; une référence prend la première des deux.
    let mut lines = 2;
    let mut y = rect.min.y + 7.0;
    if !line.heading.is_empty() {
        widgets::paint_text(ui, pos2(x, y), Align2::LEFT_TOP, &line.heading, semibold(11.5), TEXT, width);
        y += 16.0;
        lines = 1;
    }
    if !line.marker.is_empty() {
        let at = pos2(rect.min.x + 10.0, rect.min.y + 7.0);
        widgets::paint_text(ui, at, Align2::LEFT_TOP, &line.marker, semibold(12.5), gold, look.margin - 6.0);
    }
    if !line.text.is_empty() {
        let ink = TEXT.gamma_multiply(0.94);
        widgets::paint_wrapped(ui, pos2(x, y), &line.text, regular(12.5), ink, width, lines);
    }
    if !line.note.is_empty() && !over {
        let at = pos2(rect.max.x - 10.0, rect.center().y);
        widgets::paint_text(ui, at, Align2::RIGHT_CENTER, &line.note, regular(10.5), MUTED, right - 12.0);
    }
}

/// Le bouton rouge de la ligne survolée : au direct sans passer par l'Aperçu.
pub fn send_button(ui: &mut Ui, row: Rect, index: usize, marker: &str) -> Response {
    let rect = Rect::from_center_size(pos2(row.max.x - 26.0, row.center().y), vec2(34.0, 26.0));
    let response = ui.interact(rect, ui.scope_id().with(("envoyer", index)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Envoyer {marker} au direct")));
    let t = widgets::hover_t(ui, &response, response.hovered());
    ui.painter().rect_filled(rect, CornerRadius::same(RADIUS), RAISED.lerp_to_gamma(LIVE, 0.35 + 0.65 * t));
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(15.0, 15.0)), Icon::Cast, TEXT);
    response.on_hover_text("Envoyer au direct tout de suite (ou double-clic sur la ligne)")
}

/// Un texte sur une seule coulée (les vers d'une strophe, les alinéas d'un paragraphe).
pub fn flat(text: &str) -> Cow<'_, str> {
    if text.contains('\n') { text.replace('\n', " ").into() } else { text.into() }
}

/// Le titre de ce qui est ouvert (« Jean 3 », le cantique, le sermon) et son détail : à la suite
/// quand la place le permet, sinon dessous.
pub fn title(ui: &mut Ui, title: &str, detail: &str) {
    let width = |text: &str, font| ui.painter().layout_no_wrap(text.to_string(), font, TEXT).size().x;
    let one_line = width(title, semibold(15.0)) + 8.0 + width(detail, regular(11.5)) <= ui.available_width();
    let add = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 1.0);
        ui.add(egui::Label::new(RichText::new(title).font(semibold(15.0)).color(TEXT)).truncate());
        if !detail.is_empty() {
            ui.add(egui::Label::new(RichText::new(detail).font(regular(11.5)).color(MUTED)).truncate());
        }
    };
    if one_line {
        ui.horizontal(add)
    } else {
        ui.vertical(add)
    };
}

/// « 1 verset », « 31 versets ».
pub fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n > 1 { "s" } else { "" })
}

/// Le repère tel qu'il s'écrit à gauche : le numéro seul quand le mot ne dit rien de plus
/// (« Strophe 1 » → « 1 », « ¶12 » → « 12 »), sinon tel quel (« Refrain », « E-76 »).
pub fn short_marker(marker: &str) -> &str {
    let marker = marker.trim();
    for prefix in ["Strophe ", "Couplet ", "Paragraphe ", "¶", "§"] {
        if let Some(rest) = marker.strip_prefix(prefix)
            && rest.trim().starts_with(|c: char| c.is_ascii_digit())
        {
            return rest.trim();
        }
    }
    marker
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_are_short() {
        assert_eq!(short_marker("Strophe 1"), "1");
        assert_eq!(short_marker("Couplet 12"), "12");
        assert_eq!(short_marker("¶12"), "12");
        assert_eq!(short_marker("Refrain"), "Refrain");
        assert_eq!(short_marker("E-76"), "E-76");
        assert_eq!(short_marker("p. 40"), "p. 40");
        assert_eq!(short_marker("Strophe finale"), "Strophe finale");
    }
}
