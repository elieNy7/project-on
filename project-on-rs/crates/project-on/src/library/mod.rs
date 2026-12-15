//! Les bibliothèques : Bible, Cantiques, Prédications, Exposé, Livres.
//!
//! Comme dans la 2.8, un clic prépare dans l'Aperçu tout le programme (le chapitre, le sermon, le
//! cantique) à partir de l'entrée cliquée ; un double-clic l'envoie directement au direct. La ligne
//! préparée porte un liseré vert, celle du direct un liseré rouge.

pub mod bible;
pub mod books;
pub mod hymns;
pub mod playlist;
pub mod sermons;

use egui::{Align2, CornerRadius, Rect, Response, Sense, Stroke, Ui, pos2, vec2};
use po_program::{Cue, Entry};

use crate::icons::Icon;
use crate::theme::*;
use crate::widgets;

/// Une page du rail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Bible,
    Hymns,
    Sermons,
    Expose,
    Books,
    Playlist,
    /// La bibliothèque de designs et l'habillage en direct (hors du rail principal).
    Designs,
    /// Les réglages et l'entretien.
    Settings,
    /// Les médias : le diaporama.
    Media,
    /// La recherche globale (Ctrl+K), comme l'onglet Recherche de MEDITATION.
    Search,
}

impl Page {
    pub const ALL: [Page; 6] = [Page::Bible, Page::Hymns, Page::Sermons, Page::Expose, Page::Books, Page::Playlist];

    pub fn label(self) -> &'static str {
        match self {
            Page::Bible => "Bible",
            Page::Hymns => "Cantiques",
            Page::Sermons => "Prédications",
            Page::Expose => "Exposé",
            Page::Books => "Livres",
            Page::Playlist => "Playlist",
            Page::Designs => "Designs",
            Page::Settings => "Réglages",
            Page::Media => "Médias",
            Page::Search => "Recherche",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Page::Bible => Icon::BookOpen,
            Page::Hymns => Icon::Music,
            Page::Sermons => Icon::Mic,
            Page::Expose => Icon::FileText,
            Page::Books => Icon::Library,
            Page::Playlist => Icon::ListVideo,
            Page::Designs => Icon::SwatchBook,
            Page::Settings => Icon::Settings,
            Page::Media => Icon::Image,
            Page::Search => Icon::Search,
        }
    }
}

/// D'où vient un programme : pour retrouver ses lignes dans la bibliothèque.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    Sermon(i64),
    Chapter {
        translation: i64,
        book: i64,
        chapter: i64,
    },
    /// Une plage de versets d'un chapitre (« Jean 3:16-18 ») : `first` est le rang du premier
    /// verset dans le chapitre.
    Verses {
        translation: i64,
        book: i64,
        chapter: i64,
        first: usize,
    },
    Hymn(i64),
    /// Un chapitre d'ouvrage (une ligne de la table `sermon`).
    BookChapter(i64),
    /// Une playlist.
    Playlist(i64),
    /// Un diaporama d'images.
    Slideshow,
    /// Un écran de l'église (accueil, orateur du jour, réseaux sociaux).
    Church,
}

/// Un programme préparé par une bibliothèque, et d'où il vient.
#[derive(Debug, Clone, PartialEq)]
pub struct Prepared {
    pub cue: Cue,
    pub origin: Origin,
}

/// Ce que demande un clic.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Préparer dans l'Aperçu.
    Cue(Prepared),
    /// Envoyer directement au direct (double-clic).
    Take(Prepared),
    /// « Ajouter à la playlist » : des entrées, leur genre pour la playlist (`bible`, `hymn`,
    /// `sermon`, `expose`) et, pour « une plage… », les rangs proposés (début, fin) dans `entries`.
    Add { entries: Vec<Entry>, source: &'static str, range: Option<(usize, usize)> },
}

impl Action {
    /// Un clic (simple ou double) sur une entrée.
    pub fn from_click(response: &Response, prepared: impl FnOnce() -> Prepared) -> Option<Action> {
        if response.double_clicked() {
            Some(Action::Take(prepared()))
        } else if response.clicked() {
            Some(Action::Cue(prepared()))
        } else {
            None
        }
    }
}

/// Les entrées montrées dans l'Aperçu et au direct, pour un programme d'origine donnée.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Marks {
    pub preview: Option<(Origin, usize)>,
    pub live: Option<(Origin, usize)>,
}

impl Marks {
    /// L'état de l'entrée `index` d'un programme venu de `origin`.
    pub fn of(&self, origin: &Origin, index: usize) -> (bool, bool) {
        let hit = |m: &Option<(Origin, usize)>| {
            m.as_ref().is_some_and(|(o, i)| match (o, origin) {
                // Une plage de versets se marque dans son chapitre.
                (
                    Origin::Verses { translation, book, chapter, first },
                    Origin::Chapter { translation: t, book: b, chapter: c },
                ) => (translation, book, chapter) == (t, b, c) && first + i == index,
                _ => o == origin && *i == index,
            })
        };
        (hit(&self.preview), hit(&self.live))
    }
}

/// La hauteur d'une ligne d'élément (sermon, cantique, chapitre) et d'une ligne d'entrée.
pub const ITEM_ROW: f32 = 42.0;
pub const ENTRY_ROW: f32 = 52.0;

/// Une ligne d'élément : titre, sous-titre, pastille à droite.
pub fn item_row(ui: &mut Ui, selected: bool, title: &str, subtitle: &str, chip: Option<&str>) -> Response {
    let (rect, response) = widgets::list_row(ui, selected, ITEM_ROW - 2.0, title);
    ui.add_space(2.0);
    let chip_w = if let Some(chip) = chip {
        let g = ui.painter().layout_no_wrap(chip.to_string(), semibold(10.0), MUTED);
        let w = g.size().x + 12.0;
        let r = Rect::from_min_size(pos2(rect.max.x - w - 8.0, rect.center().y - 9.0), vec2(w, 18.0));
        ui.painter().rect(
            r,
            CornerRadius::same(crate::theme::RADIUS),
            RAISED,
            Stroke::new(1.0, BORDER),
            egui::StrokeKind::Inside,
        );
        ui.painter().galley(pos2(r.min.x + 6.0, r.center().y - g.size().y / 2.0), g, MUTED);
        w + 12.0
    } else {
        0.0
    };
    let width = rect.width() - 24.0 - chip_w;
    widgets::paint_text(
        ui,
        pos2(rect.min.x + 12.0, rect.min.y + 5.0),
        Align2::LEFT_TOP,
        title,
        semibold(12.5),
        if selected { TEXT } else { TEXT.gamma_multiply(0.92) },
        width,
    );
    widgets::paint_text(
        ui,
        pos2(rect.min.x + 12.0, rect.min.y + 22.0),
        Align2::LEFT_TOP,
        subtitle,
        regular(11.5),
        MUTED,
        width,
    );
    response
}

/// Une ligne d'entrée (verset, strophe, paragraphe) : repère, deux lignes de texte, liseré de
/// l'Aperçu (vert) ou du direct (rouge).
pub fn entry_row(ui: &mut Ui, marker: &str, text: &str, preview: bool, live: bool) -> Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, ENTRY_ROW - 4.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{marker} {text}")));
    ui.add_space(4.0);
    let mark = if live {
        widgets::Mark::Live
    } else if preview {
        widgets::Mark::Preview
    } else {
        widgets::Mark::None
    };
    widgets::paint_tile(ui, rect, &response, mark);
    let marker_w = if width < 360.0 { 40.0 } else { 50.0 };
    widgets::paint_text(
        ui,
        pos2(rect.min.x + 12.0, rect.min.y + 7.0),
        Align2::LEFT_TOP,
        marker,
        semibold(11.5),
        ACCENT,
        marker_w - 8.0,
    );
    widgets::paint_wrapped(
        ui,
        pos2(rect.min.x + 12.0 + marker_w, rect.min.y + 6.0),
        &text.replace('\n', " "),
        regular(12.5),
        TEXT.gamma_multiply(0.94),
        rect.width() - marker_w - 24.0,
        2,
    );
    response
}

/// La largeur de la colonne de gauche d'une page en deux colonnes (liste | contenu) : `share` de
/// la largeur entre `min` et `max`, mais moins quand la page est étroite (fenêtre en moitié
/// d'écran), pour que le contenu garde sa place.
pub fn left_column(width: f32, share: f32, min: f32, max: f32) -> f32 {
    if width < min * 2.4 { (width * 0.40).max(120.0) } else { (width * share).clamp(min, max) }
}

/// Le menu contextuel d'une entrée : projeter, préparer, ajouter à la playlist (seule, en plage,
/// ou toutes les entrées). `all` nomme « tout le chapitre » / « tout le cantique » (aucun si vide).
pub fn entry_menu(
    response: &Response,
    index: usize,
    entry: impl FnOnce() -> Entry,
    all_label: &str,
    range_label: &str,
) -> Option<EntryChoice> {
    let mut choice = None;
    response.context_menu(|ui| {
        ui.set_min_width(250.0);
        if ui.button("Projeter à partir d'ici").clicked() {
            choice = Some(EntryChoice::Take(index));
            ui.close();
        }
        if ui.button("Préparer dans l'Aperçu").clicked() {
            choice = Some(EntryChoice::Cue(index));
            ui.close();
        }
        ui.separator();
        if ui.button("Ajouter à la playlist…").clicked() {
            choice = Some(EntryChoice::Add(entry()));
            ui.close();
        }
        if !range_label.is_empty() && ui.button(range_label).clicked() {
            choice = Some(EntryChoice::Range(index));
            ui.close();
        }
        if !all_label.is_empty() && ui.button(all_label).clicked() {
            choice = Some(EntryChoice::All);
            ui.close();
        }
    });
    choice
}

/// L'action d'un choix du menu d'une entrée : `prepare` fait le programme à partir d'une entrée,
/// `all` donne les entrées à ajouter à la playlist (dans leur forme de playlist).
pub fn choice_action(
    choice: EntryChoice,
    prepare: impl Fn(usize) -> Option<Prepared>,
    all: impl FnOnce() -> Vec<Entry>,
    source: &'static str,
) -> Option<Action> {
    Some(match choice {
        EntryChoice::Take(i) => Action::Take(prepare(i)?),
        EntryChoice::Cue(i) => Action::Cue(prepare(i)?),
        EntryChoice::Add(entry) => Action::Add { entries: vec![entry], source, range: None },
        EntryChoice::Range(i) => Action::Add { entries: all(), source, range: Some((i, i)) },
        EntryChoice::All => Action::Add { entries: all(), source, range: None },
    })
}

/// Le choix fait dans le menu d'une entrée.
#[derive(Debug, Clone, PartialEq)]
pub enum EntryChoice {
    Take(usize),
    Cue(usize),
    Add(Entry),
    Range(usize),
    All,
}

/// Un message centré dans une zone vide (« Choisissez un sermon »).
pub fn empty(ui: &mut Ui, text: &str) {
    ui.add_space(40.0);
    ui.vertical_centered(|ui| {
        ui.label(egui::RichText::new(text).font(regular(13.0)).color(FAINT));
    });
}

/// Le décalage qui montre la ligne `row` d'une liste à lignes de hauteur fixe (`show_rows`), au
/// tiers de la hauteur visible. Chaque ligne occupe sa hauteur plus l'espacement d'egui.
pub fn scroll_offset(ui: &Ui, row: usize, row_height: f32) -> f32 {
    let step = row_height + ui.spacing().item_spacing.y;
    (row as f32 * step - ui.available_height() / 3.0).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_verse_range_is_marked_in_its_chapter() {
        let chapter = Origin::Chapter { translation: 1, book: 43, chapter: 3 };
        let range = Origin::Verses { translation: 1, book: 43, chapter: 3, first: 15 };
        // Le deuxième verset de la plage 16-18 (rang 16 du chapitre) est au direct.
        let marks = Marks { preview: None, live: Some((range, 1)) };
        assert_eq!(marks.of(&chapter, 16), (false, true));
        assert_eq!(marks.of(&chapter, 1), (false, false));
        assert_eq!(marks.of(&Origin::Chapter { translation: 1, book: 43, chapter: 4 }, 16), (false, false));
    }
}
