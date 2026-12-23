//! Bible : la traduction, les livres, la grille des chapitres, les versets. Le champ filtre les
//! livres par leur nom (« jea » : Jean, 1 Jean…) et ouvre une référence (« Jean 3:16 », « Ps 23 »,
//! « Jn 3:16-18 ») sur Entrée ; les mots du texte se cherchent dans la recherche globale (Ctrl+K).
//!
//! Une plage de versets prépare ces versets seuls : « Suivant » s'arrête au dernier. Une
//! référence qui n'existe pas dans la traduction (« Jean 3:99 ») ne prépare rien et le dit.

use egui::{RichText, ScrollArea, Ui, vec2};
use po_db::{Database, Translation, TranslationBook};
use po_design::SlideSource;
use po_program::{Cue, Entry, bible_entries, bible_title};
use po_text::{fold, parse_reference_in};

use super::{Action, Columns, Marks, Origin, Prepared, Side, choice_action, entry_menu, scroll_offset};
use crate::rows::{self, Line, Look};
use crate::theme::*;
use crate::widgets;

#[derive(Default)]
pub struct BibleView {
    translations: Vec<Translation>,
    pub translation: Option<i64>,
    books: Vec<TranslationBook>,
    book: Option<i64>,
    chapters: Vec<i64>,
    chapter: Option<i64>,
    entries: Vec<Entry>,
    pub query: String,
    pub focus_search: bool,
    /// Fenêtre étroite : la liste, ou ce qui y est ouvert.
    side: Side,
    scroll_book: Option<usize>,
    scroll_verse: Option<usize>,
    /// « Gérer les Bibles… » demandé.
    pub manage: bool,
    /// Un message pour la barre d'état (une référence introuvable), lu une fois par la régie.
    pub notice: Option<String>,
}

impl BibleView {
    /// Charge les traductions et choisit la première française (au démarrage : la recherche
    /// globale cherche dans cette traduction avant même d'ouvrir la page Bible).
    pub fn ensure_loaded(&mut self, db: &Database) {
        if !self.translations.is_empty() {
            return;
        }
        self.translations = db.list_translations().unwrap_or_default();
        // La première traduction française, sinon la première.
        let first = self
            .translations
            .iter()
            .find(|t| t.lang.as_deref() == Some("fr"))
            .or_else(|| self.translations.first())
            .map(|t| t.id);
        if let Some(id) = first {
            self.set_translation(db, id);
        }
    }

    /// Relit les traductions (une Bible installée ou supprimée) ; la traduction choisie reste si
    /// elle existe encore.
    pub fn reload(&mut self, db: &Database) {
        let keep = self.translation;
        self.translations = db.list_translations().unwrap_or_default();
        match keep.filter(|id| self.translations.iter().any(|t| t.id == *id)) {
            Some(id) => self.set_translation(db, id),
            None => {
                self.translation = None;
                self.books.clear();
                self.translations.clear();
                self.ensure_loaded(db);
            }
        }
    }

    pub fn set_translation(&mut self, db: &Database, id: i64) {
        self.translation = Some(id);
        let previous = self.book;
        self.books = db.list_translation_books(id).unwrap_or_default();
        let book =
            previous.filter(|b| self.books.iter().any(|x| x.id == *b)).or_else(|| self.books.first().map(|b| b.id));
        let chapter = self.chapter;
        if let Some(book) = book {
            self.set_book(db, book);
            if let Some(c) = chapter.filter(|c| self.chapters.contains(c)) {
                self.set_chapter(db, c);
            }
        }
    }

    fn set_book(&mut self, db: &Database, book: i64) {
        let Some(t) = self.translation else { return };
        self.book = Some(book);
        self.chapters = db.list_translation_chapters(t, book).unwrap_or_default();
        if let Some(first) = self.chapters.first().copied() {
            self.set_chapter(db, first);
        }
    }

    fn set_chapter(&mut self, db: &Database, chapter: i64) {
        let (Some(t), Some(book)) = (self.translation, self.book) else { return };
        self.chapter = Some(chapter);
        let verses = db.list_translation_verses(t, book, chapter).unwrap_or_default();
        self.entries = bible_entries(&verses, &self.book_name(), chapter);
        self.scroll_verse = Some(0);
        self.side = Side::Content;
    }

    /// La langue de la traduction choisie (« fr », « en »…), pour ses abréviations.
    fn lang(&self) -> Option<&str> {
        self.translations.iter().find(|t| Some(t.id) == self.translation).and_then(|t| t.lang.as_deref())
    }

    fn book_name(&self) -> String {
        self.books.iter().find(|b| Some(b.id) == self.book).map(|b| b.name.clone()).unwrap_or_default()
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// Le programme du chapitre montré, à partir du verset `index`.
    pub fn prepare(&self, index: usize) -> Option<Prepared> {
        let (t, book, chapter) = (self.translation?, self.book?, self.chapter?);
        let cue = Cue::new(SlideSource::Bible, bible_title(&self.book_name(), chapter), self.entries.clone(), index);
        Some(Prepared { cue, origin: Origin::Chapter { translation: t, book, chapter } })
    }

    /// Ouvre un chapitre (référence tapée ou résultat de recherche), sur le verset demandé. Avec
    /// `verse_end`, seuls les versets `verse` à `verse_end` sont préparés. Un chapitre ou un verset
    /// absent de la traduction ne prépare rien : `notice` le dit à l'opérateur.
    pub fn open(
        &mut self,
        db: &Database,
        translation: i64,
        book: i64,
        chapter: i64,
        verse: Option<i64>,
        verse_end: Option<i64>,
    ) -> Option<Prepared> {
        self.ensure_loaded(db);
        if self.translation != Some(translation) {
            self.set_translation(db, translation);
        }
        self.set_book(db, book);
        if let Some(i) = self.books.iter().position(|b| b.id == book) {
            self.scroll_book = Some(i);
        }
        let name = self.book_name();
        if !self.chapters.contains(&chapter) {
            let last = self.chapters.last().copied().unwrap_or(0);
            self.notice = Some(format!("{name} {chapter} n'existe pas dans cette Bible ({name} a {last} chapitres)"));
            return None;
        }
        self.set_chapter(db, chapter);
        let position = |v: i64| self.entries.iter().position(|e| e.reference.ends_with(&format!(":{v}")));
        let Some(index) = verse.map_or(Some(0), position) else {
            let last = self.entries.len();
            self.notice = Some(format!(
                "{name} {chapter}:{} n'existe pas dans cette Bible ({name} {chapter} a {last} versets)",
                verse.unwrap_or(0)
            ));
            self.scroll_verse = Some(0);
            return None;
        };
        self.scroll_verse = Some(index);
        match verse_end {
            // La plage s'arrête au dernier verset du chapitre si elle va au-delà.
            Some(end) => {
                let last = position(end).unwrap_or(self.entries.len().saturating_sub(1)).max(index);
                self.prepare_range(index, last)
            }
            None => self.prepare(index),
        }
    }

    /// Le programme des versets `first` à `last` (rangs dans le chapitre montré), seuls.
    pub fn prepare_range(&self, first: usize, last: usize) -> Option<Prepared> {
        let (t, book, chapter) = (self.translation?, self.book?, self.chapter?);
        let entries = self.entries.get(first..=last)?.to_vec();
        let verse_of = |i: usize| self.entries.get(i).map(|e| e.reference.rsplit(':').next().unwrap_or("").to_string());
        let title = format!("{}:{}-{}", bible_title(&self.book_name(), chapter), verse_of(first)?, verse_of(last)?);
        let cue = Cue::new(SlideSource::Bible, title, entries, 0);
        Some(Prepared { cue, origin: Origin::Verses { translation: t, book, chapter, first } })
    }

    /// Les livres dont le nom correspond au champ (tous s'il est vide).
    fn shown_books(&self) -> Vec<usize> {
        let filter = book_filter(&self.query);
        (0..self.books.len()).filter(|i| filter.is_empty() || name_matches(&self.books[*i].name, &filter)).collect()
    }

    /// Entrée dans le champ : une référence ouvre son chapitre et le prépare ; sinon le premier
    /// livre trouvé s'ouvre.
    fn submit(&mut self, db: &Database) -> Option<Prepared> {
        let t = self.translation?;
        let books: Vec<po_text::Book> =
            self.books.iter().map(|b| po_text::Book { id: b.id, name: b.name.clone() }).collect();
        if let Some(r) = parse_reference_in(&self.query, &books, self.lang()) {
            self.query.clear();
            return self.open(
                db,
                t,
                r.book_id,
                i64::from(r.chapter),
                r.verse.map(i64::from),
                r.verse_end.map(i64::from),
            );
        }
        let first = self.shown_books().first().map(|i| self.books[*i].id)?;
        self.query.clear();
        self.set_book(db, first);
        if let Some(i) = self.books.iter().position(|b| b.id == first) {
            self.scroll_book = Some(i);
        }
        None
    }

    pub fn ui(&mut self, ui: &mut Ui, db: &Database, marks: &Marks) -> Option<Action> {
        self.ensure_loaded(db);
        let mut action = None;
        if self.focus_search {
            self.side = Side::List;
        }
        let shape = Columns { share: 0.28, min: 170.0, max: 200.0, single: 430.0, back: "Tous les livres" };
        let back = super::columns(ui, shape, self.side, |ui, side| match side {
            Side::Content => {
                if let Some(a) = self.chapter_column(ui, db, marks) {
                    action = Some(a);
                }
            }
            Side::List => {
                let books_w = ui.available_width();
                self.translation_picker(ui, db);
                if ui
                    .add(
                        egui::Button::new(RichText::new("Gérer les Bibles…").font(regular(11.5)).color(MUTED))
                            .frame(false),
                    )
                    .on_hover_text("Installer, télécharger, importer ou supprimer une traduction")
                    .clicked()
                {
                    self.manage = true;
                }
                ui.add_space(4.0);
                let hint = if books_w < 190.0 { "Livre ou Jn 3:16…" } else { "Livre ou référence (Jn 3:16-18)…" };
                let r = widgets::search_field(ui, &mut self.query, hint, books_w);
                if std::mem::take(&mut self.focus_search) {
                    r.request_focus();
                }
                if r.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && let Some(p) = self.submit(db)
                {
                    action = Some(Action::Cue(p));
                }
                ui.add_space(6.0);
                let shown = self.shown_books();
                if shown.is_empty() {
                    ui.label(RichText::new("Aucun livre de ce nom").font(regular(11.5)).color(FAINT));
                }
                let filtered = shown.len() != self.books.len();
                let mut chosen = None;
                let mut area = ScrollArea::vertical().id_salt("livres-bible").auto_shrink([false, false]);
                // Les deux Testaments ont leur titre quand la liste est entière.
                let new = self.books.iter().position(|b| fold(&b.name).starts_with("matt")).filter(|n| *n > 0);
                let mut rows: Vec<Result<usize, &str>> = shown.iter().map(|i| Ok(*i)).collect();
                if let Some(new) = new.filter(|_| !filtered) {
                    rows.insert(new, Err("Nouveau Testament"));
                    rows.insert(0, Err("Ancien Testament"));
                }
                ui.spacing_mut().item_spacing.y = 0.0;
                if let Some(book) = self.scroll_book.take()
                    && !filtered
                    && let Some(row) = rows.iter().position(|r| *r == Ok(book))
                {
                    area = area.vertical_scroll_offset(scroll_offset(ui, row, BOOK_ROW));
                }
                area.show_rows(ui, BOOK_ROW, rows.len(), |ui, range| {
                    for row in range {
                        let i = match rows[row] {
                            Ok(i) => i,
                            Err(title) => {
                                let (rect, _) = ui.allocate_exact_size(vec2(books_w, BOOK_ROW), egui::Sense::hover());
                                widgets::paint_text(
                                    ui,
                                    egui::pos2(rect.min.x + 4.0, rect.max.y - 10.0),
                                    egui::Align2::LEFT_CENTER,
                                    title,
                                    semibold(11.5),
                                    ACCENT,
                                    rect.width() - 8.0,
                                );
                                continue;
                            }
                        };
                        let b = &self.books[i];
                        let (rect, r) = widgets::list_row(ui, Some(b.id) == self.book, BOOK_ROW, &b.name);
                        widgets::paint_text(
                            ui,
                            egui::pos2(rect.min.x + 12.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            &b.name,
                            medium(12.5),
                            TEXT,
                            rect.width() - 20.0,
                        );
                        if r.clicked() {
                            chosen = Some(b.id);
                        }
                    }
                });
                if let Some(b) = chosen {
                    self.set_book(db, b);
                }
            }
        });
        if back {
            self.side = Side::List;
        }
        action
    }

    fn translation_picker(&mut self, ui: &mut Ui, db: &Database) {
        let current = self
            .translations
            .iter()
            .find(|t| Some(t.id) == self.translation)
            .map(|t| t.shortname.clone().or(t.name.clone()).unwrap_or_else(|| t.module.clone()))
            .unwrap_or_default();
        let mut chosen = None;
        egui::ComboBox::from_id_salt("traduction").width(ui.available_width()).selected_text(current).show_ui(
            ui,
            |ui| {
                for t in &self.translations {
                    let label = t.name.clone().unwrap_or_else(|| t.module.clone());
                    if ui.selectable_label(Some(t.id) == self.translation, label).clicked() {
                        chosen = Some(t.id);
                    }
                }
            },
        );
        if let Some(id) = chosen {
            self.set_translation(db, id);
        }
    }

    fn chapter_column(&mut self, ui: &mut Ui, db: &Database, marks: &Marks) -> Option<Action> {
        // La grille des chapitres.
        let mut chosen = None;
        ScrollArea::vertical().id_salt("chapitres").max_height(84.0).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for c in &self.chapters {
                    let selected = Some(*c) == self.chapter;
                    let tone = if selected { widgets::Tone::Primary(ACCENT) } else { widgets::Tone::Secondary };
                    if widgets::button_sized(ui, 32.0, widgets::Size::Small, None, &c.to_string(), tone, true).clicked()
                    {
                        chosen = Some(*c);
                    }
                }
            });
        });
        if let Some(c) = chosen {
            self.set_chapter(db, c);
        }
        ui.add_space(6.0);
        let mut action = None;
        let (Some(t), Some(book), Some(chapter)) = (self.translation, self.book, self.chapter) else {
            super::empty(ui, "Aucune Bible installée.");
            return action;
        };
        let count = self.entries.len();
        rows::title(ui, &bible_title(&self.book_name(), chapter), &rows::count(count, "verset"));
        ui.add_space(6.0);
        let origin = Origin::Chapter { translation: t, book, chapter };
        let mut clicked = None;
        let mut menu = None;
        let goto = self.scroll_verse.take();
        let verse = |i: usize| self.entries[i].reference.rsplit(':').next().unwrap_or("");
        let send = rows::show(
            ui,
            ("versets", t, book, chapter),
            Look::ENTRIES,
            self.entries.len(),
            goto,
            |i| Line {
                marker: verse(i).into(),
                text: self.entries[i].text.as_str().into(),
                note: marks.note(&SlideSource::Bible, &self.entries[i]).into(),
                ..Line::default()
            },
            |i| (format!("{} {}", verse(i), self.entries[i].text), marks.mark(&origin, i)),
            |i, r| {
                let entry = || self.entries[i].clone();
                if let Some(c) = entry_menu(r, i, entry, "Ajouter tout le chapitre", "Ajouter une plage de versets…")
                {
                    menu = Some(c);
                }
                if r.clicked() || r.double_clicked() {
                    clicked = Some((i, r.clone()));
                }
            },
        );
        if let Some(i) = send {
            return self.prepare(i).map(Action::Take);
        }
        if let Some(choice) = menu {
            return choice_action(choice, |i| self.prepare(i), || self.entries.clone(), "bible");
        }
        if let Some((index, response)) = clicked
            && let Some(a) = Action::from_click(&response, || {
                self.prepare(index).unwrap_or(Prepared {
                    cue: Cue::new(SlideSource::Bible, "", Vec::new(), 0),
                    origin: origin.clone(),
                })
            })
        {
            action = Some(a);
        }
        action
    }
}

/// La hauteur d'un livre dans la liste.
const BOOK_ROW: f32 = 29.0;

/// La partie « livre » de ce qui est tapé, pliée : sans le chapitre ni le verset (« jean 3:16 »
/// → « jean », « 1 jn 2 » → « 1 jn »).
fn book_filter(query: &str) -> String {
    let mut words: Vec<&str> = query.split_whitespace().collect();
    while words.len() > 1 && words.last().is_some_and(|w| w.starts_with(|c: char| c.is_ascii_digit())) {
        words.pop();
    }
    fold(&words.join(" "))
}

/// Le nom du livre contient-il le filtre (sans accents, majuscules ni espaces) ?
fn name_matches(name: &str, filter: &str) -> bool {
    let name = fold(name);
    let compact = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    name.contains(filter) || compact(&name).contains(&compact(filter))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filter_keeps_the_book_part_only() {
        assert_eq!(book_filter("Jean 3:16"), "jean");
        assert_eq!(book_filter("1 Jean 2"), "1 jean");
        assert_eq!(book_filter("  Ésaïe "), "esaie");
        assert_eq!(book_filter("1"), "1");
    }

    #[test]
    fn names_match_without_accents_or_spaces() {
        assert!(name_matches("Ésaïe", "esa"));
        assert!(name_matches("1 Jean", "jean"));
        assert!(name_matches("1 Jean", "1jean"));
        assert!(!name_matches("Genèse", "jean"));
    }
}
