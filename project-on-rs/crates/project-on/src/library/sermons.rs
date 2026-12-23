//! Prédications : la liste des sermons (titre, traduction), les paragraphes du sermon choisi
//! (filtre « §12 » ou un mot), et la recherche dans les paragraphes de tous les sermons (Ctrl+G).

use egui::{Align, Layout, RichText, ScrollArea, Ui};
use po_db::{Database, ParagraphHit, Sermon, SermonFilter};
use po_design::SlideSource;
use po_program::{Cue, Entry, find_entry, program_title, sermon_entries};
use po_text::fold;

use super::{
    Action, Columns, ITEM_ROW, Marks, Origin, Prepared, Side, choice_action, entry_menu, item_row, scroll_offset,
};
use crate::rows::{self, Line, Look};
use crate::search::{Request, SearchThread};
use crate::theme::*;
use crate::widgets;

/// Le filtre de traduction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Translator {
    All,
    Vgr,
    Shp,
    Bss,
}

impl Translator {
    fn code(self) -> Option<&'static str> {
        match self {
            Translator::All => None,
            Translator::Vgr => Some("VGR"),
            Translator::Shp => Some("SHP"),
            Translator::Bss => Some("BSS"),
        }
    }
}

/// Le repère d'une entrée : le dernier morceau de sa référence (« ¶12 », « E-76 »).
pub fn marker_of(reference: &str) -> &str {
    reference.rsplit(" - ").next().unwrap_or(reference)
}

/// Le filtre des paragraphes : « §12 » ou « 12 » cherche le repère, sinon un mot du texte.
pub fn matches_filter(entry: &Entry, filter: &str) -> bool {
    let f = filter.trim();
    if f.is_empty() {
        return true;
    }
    let digits = f.trim_start_matches(['§', '¶', 'E', 'e', '-', ' ']);
    if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
        let marker: String = marker_of(&entry.reference).chars().filter(char::is_ascii_digit).collect();
        return marker == digits;
    }
    fold(&entry.text).to_lowercase().contains(&fold(f).to_lowercase())
}

#[derive(Default)]
pub struct SermonsView {
    pub query: String,
    loaded: Option<(String, Option<&'static str>)>,
    translator: Option<Translator>,
    sermons: Vec<Sermon>,
    selected: Option<Sermon>,
    entries: Vec<Entry>,
    pub filter: String,
    /// La recherche dans les paragraphes de tous les sermons (Ctrl+G).
    pub search_mode: bool,
    pub paragraph_query: String,
    asked: String,
    hits: Vec<ParagraphHit>,
    searching: bool,
    pub focus_search: bool,
    /// Fenêtre étroite : la liste, ou ce qui y est ouvert.
    side: Side,
    scroll_list: Option<usize>,
    scroll_entry: Option<usize>,
}

impl SermonsView {
    fn translator(&self) -> Translator {
        self.translator.unwrap_or(Translator::All)
    }

    pub fn sermon_count(&self) -> usize {
        self.sermons.len()
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn selected(&self) -> Option<&Sermon> {
        self.selected.as_ref()
    }

    fn refresh(&mut self, db: &Database) {
        let key = (self.query.trim().to_string(), self.translator().code());
        if self.loaded.as_ref() == Some(&key) {
            return;
        }
        let filter = SermonFilter {
            language: Some("fr"),
            title: (!key.0.is_empty()).then_some(key.0.as_str()),
            translator: key.1,
            ..Default::default()
        };
        self.sermons = db.list_sermons(&filter).unwrap_or_default();
        self.loaded = Some(key);
    }

    /// Choisit un sermon de la liste (par son rang).
    pub fn select(&mut self, db: &Database, index: usize) {
        self.refresh(db);
        if let Some(sermon) = self.sermons.get(index).cloned() {
            self.load(db, sermon);
        }
    }

    fn load(&mut self, db: &Database, sermon: Sermon) {
        let paragraphs = db.paragraphs(sermon.id).unwrap_or_default();
        self.entries = sermon_entries(&paragraphs, sermon.date.as_deref().unwrap_or(""), &sermon.title);
        self.filter.clear();
        self.scroll_entry = Some(0);
        self.selected = Some(sermon);
        self.side = Side::Content;
    }

    /// Le programme du sermon choisi, à partir de l'entrée `index`.
    pub fn prepare(&self, index: usize) -> Option<Prepared> {
        let sermon = self.selected.as_ref()?;
        let date = sermon.date.as_deref().unwrap_or("");
        let cue = Cue::new(
            SlideSource::of_sermon_date(date),
            program_title(date, &sermon.title),
            self.entries.clone(),
            index,
        );
        Some(Prepared { cue, origin: Origin::Sermon(sermon.id) })
    }

    /// Ouvre un sermon (résultat de recherche) sur le paragraphe `reference`.
    pub fn open(&mut self, db: &Database, sermon_id: i64, reference: Option<&str>) -> Option<Prepared> {
        let sermon = db.sermon(sermon_id).ok().flatten()?;
        self.load(db, sermon);
        if let Some(i) = self.sermons.iter().position(|s| s.id == sermon_id) {
            self.scroll_list = Some(i);
        }
        let index = reference.map_or(0, |r| find_entry(&self.entries, r));
        self.scroll_entry = Some(index);
        self.prepare(index)
    }

    /// Les résultats de Ctrl+G arrivés du fil de recherche.
    pub fn receive(&mut self, query: String, hits: Vec<ParagraphHit>) {
        if query == self.asked {
            self.hits = hits;
            self.searching = false;
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, db: &Database, marks: &Marks, search: Option<&SearchThread>) -> Option<Action> {
        self.refresh(db);
        let mut action = None;
        if self.focus_search {
            self.side = Side::List;
        }
        let shape = Columns { share: 0.38, min: 230.0, max: 360.0, single: 380.0, back: "Tous les sermons" };
        let back = super::columns(ui, shape, self.side, |ui, side| {
            let asked = match side {
                Side::List if self.search_mode => self.search_column(ui, db, search),
                Side::List => {
                    self.list_column(ui, db);
                    None
                }
                Side::Content => self.paragraph_column(ui, marks),
            };
            if asked.is_some() {
                action = asked;
            }
        });
        if back {
            self.side = Side::List;
        }
        action
    }

    fn list_column(&mut self, ui: &mut Ui, db: &Database) {
        // Une colonne étroite : le bouton « Paragraphes » passe sous le champ.
        let stacked = ui.available_width() < 250.0;
        // Entrée dans le champ : le premier sermon trouvé (« 63-0317M ») s'ouvre.
        let mut open_first = false;
        let header = |ui: &mut Ui| {
            let room = if stacked { ui.available_width() } else { ui.available_width() - 100.0 };
            let r = widgets::search_field(ui, &mut self.query, "Rechercher un sermon…", room.max(60.0))
                .on_hover_text("Titre, code de date (63-0317M, 1963-03-17) ou lieu ; Entrée ouvre le premier");
            if std::mem::take(&mut self.focus_search) {
                r.request_focus();
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                open_first = true;
            }
            if widgets::button(ui, None, "Paragraphes", widgets::Tone::Secondary)
                .on_hover_text("Chercher dans les paragraphes de tous les sermons (Ctrl+G)")
                .clicked()
            {
                self.search_mode = true;
                self.focus_search = true;
            }
        };
        if stacked {
            ui.vertical(header);
        } else {
            ui.horizontal(header);
        }
        if open_first {
            self.refresh(db);
            if let Some(first) = self.sermons.first().cloned() {
                self.scroll_list = Some(0);
                self.load(db, first);
            }
        }
        ui.add_space(6.0);
        let mut t = self.translator();
        if widgets::segmented(
            ui,
            &mut t,
            &[
                (Translator::All, "Toutes"),
                (Translator::Vgr, "VGR"),
                (Translator::Shp, "SHP"),
                (Translator::Bss, "BSS"),
            ],
        ) {
            self.translator = Some(t);
            self.refresh(db);
        }
        ui.add_space(4.0);
        ui.label(RichText::new(rows::count(self.sermons.len(), "sermon")).font(regular(11.5)).color(FAINT));
        ui.add_space(4.0);
        let mut chosen = None;
        let selected_id = self.selected.as_ref().map(|s| s.id);
        let mut area = ScrollArea::vertical().id_salt("liste-sermons").auto_shrink([false, false]);
        if let Some(row) = self.scroll_list.take() {
            area = area.vertical_scroll_offset(scroll_offset(ui, row, ITEM_ROW));
        }
        area.show_rows(ui, ITEM_ROW, self.sermons.len(), |ui, range| {
            for i in range {
                let s = &self.sermons[i];
                let date = s.date.as_deref().unwrap_or("");
                let subtitle =
                    if s.location.is_empty() { date.to_string() } else { format!("{date} · {}", s.location) };
                if item_row(ui, selected_id == Some(s.id), &s.title, &subtitle, Some(&s.tradition)).clicked() {
                    chosen = Some(s.clone());
                }
            }
        });
        if let Some(sermon) = chosen {
            self.load(db, sermon);
        }
    }

    fn search_column(&mut self, ui: &mut Ui, db: &Database, search: Option<&SearchThread>) -> Option<Action> {
        ui.horizontal(|ui| {
            let r = widgets::search_field(
                ui,
                &mut self.paragraph_query,
                "Mots d'un paragraphe…",
                (ui.available_width() - 80.0).max(60.0),
            );
            if std::mem::take(&mut self.focus_search) {
                r.request_focus();
            }
            if widgets::button(ui, None, "Sermons", widgets::Tone::Secondary).clicked() {
                self.search_mode = false;
            }
        });
        let q = self.paragraph_query.trim().to_string();
        if q != self.asked {
            self.asked = q.clone();
            self.hits.clear();
            if q.chars().count() >= crate::search::MIN_TEXT_QUERY
                && let Some(search) = search
            {
                search.ask(Request::Paragraphs { query: q, translator: self.translator().code().map(str::to_string) });
                self.searching = true;
            } else {
                self.searching = false;
            }
        }
        ui.add_space(6.0);
        let status = if self.searching {
            "Recherche…".to_string()
        } else if self.asked.chars().count() < crate::search::MIN_TEXT_QUERY {
            "Au moins trois lettres".to_string()
        } else {
            rows::count(self.hits.len(), "paragraphe")
        };
        ui.label(RichText::new(status).font(regular(11.5)).color(FAINT));
        ui.add_space(4.0);
        let mut opened = None;
        ScrollArea::vertical().id_salt("resultats-paragraphes").auto_shrink([false, false]).show_rows(
            ui,
            ITEM_ROW,
            self.hits.len(),
            |ui, range| {
                for i in range {
                    let hit = &self.hits[i];
                    let title = format!("{} {}", hit.sermon_title, hit.marker);
                    let r = item_row(ui, false, &title, &hit.text.replace('\n', " "), Some(&hit.sermon_tradition));
                    if r.clicked() || r.double_clicked() {
                        opened = Some((hit.sermon_id, hit.reference.clone(), r.double_clicked()));
                    }
                }
            },
        );
        let (id, reference, take) = opened?;
        let prepared = self.open(db, id, Some(&reference))?;
        Some(if take { Action::Take(prepared) } else { Action::Cue(prepared) })
    }

    fn paragraph_column(&mut self, ui: &mut Ui, marks: &Marks) -> Option<Action> {
        let Some(sermon) = self.selected.clone() else {
            super::empty(ui, "Choisissez un sermon dans la liste.");
            return None;
        };
        let info = [sermon.date.as_deref().unwrap_or(""), sermon.location.as_str(), sermon.tradition.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        const FILTER: &str = "Filtrer (§12 ou mot)…";
        // Dans une colonne étroite, le filtre passe sous le titre.
        if ui.available_width() < super::NARROW_TITLE {
            rows::title(ui, &sermon.title, &info);
            ui.add_space(4.0);
            let w = ui.available_width();
            widgets::search_field(ui, &mut self.filter, FILTER, w);
        } else {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let w = (ui.available_width() * 0.45).clamp(90.0, 200.0);
                    widgets::search_field(ui, &mut self.filter, FILTER, w);
                    ui.add_space(4.0);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| rows::title(ui, &sermon.title, &info));
                });
            });
        }
        ui.add_space(6.0);
        let origin = Origin::Sermon(sermon.id);
        let visible: Vec<usize> =
            (0..self.entries.len()).filter(|&i| matches_filter(&self.entries[i], &self.filter)).collect();
        let mut clicked = None;
        let mut menu = None;
        let goto = self.scroll_entry.take().and_then(|entry| visible.iter().position(|&i| i == entry));
        let marker = |row: usize| marker_of(&self.entries[visible[row]].reference);
        let send = rows::show(
            ui,
            ("paragraphes", sermon.id),
            Look::ENTRIES,
            visible.len(),
            goto,
            |row| Line {
                marker: rows::short_marker(marker(row)).into(),
                text: rows::flat(&self.entries[visible[row]].text),
                note: marks.note(&SlideSource::Sermon, &self.entries[visible[row]]).into(),
                ..Line::default()
            },
            |row| {
                let i = visible[row];
                (format!("{} {}", marker(row), self.entries[i].text), marks.mark(&origin, i))
            },
            |row, r| {
                let i = visible[row];
                // « Ajouter à la playlist » prend le paragraphe entier (ses alinéas, un par ligne).
                let entry = || self.entries[i].clone();
                if let Some(c) = entry_menu(r, i, entry, "", "Ajouter une plage de paragraphes…") {
                    menu = Some(c);
                }
                if r.clicked() || r.double_clicked() {
                    clicked = Some((i, r.clone()));
                }
            },
        );
        if visible.is_empty() && !self.entries.is_empty() {
            ui.label(RichText::new("Aucun paragraphe pour ce filtre.").font(regular(12.0)).color(MUTED));
        }
        if let Some(i) = send.map(|row| visible[row]) {
            return self.prepare(i).map(Action::Take);
        }
        if let Some(choice) = menu {
            return choice_action(choice, |i| self.prepare(i), || self.entries.clone(), "sermon");
        }
        let (index, response) = clicked?;
        Action::from_click(&response, || self.prepare(index).unwrap_or_else(|| unreachable_prepared(&origin)))
    }
}

/// Un sermon est toujours choisi quand ses paragraphes sont montrés.
fn unreachable_prepared(origin: &Origin) -> Prepared {
    Prepared { cue: Cue::new(SlideSource::Sermon, "", Vec::new(), 0), origin: origin.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraph_filter() {
        let e = Entry::new("63-0317M - Titre - ¶12", "La grâce de Dieu.");
        assert!(matches_filter(&e, "§12"));
        assert!(matches_filter(&e, "12"));
        assert!(!matches_filter(&e, "§1"));
        assert!(matches_filter(&e, "grace"));
        assert!(matches_filter(&e, "GRÂCE"));
        assert!(!matches_filter(&e, "colère"));
        let shp = Entry::new("47-1123 - Titre - E-76", "Texte");
        assert!(matches_filter(&shp, "E-76") && matches_filter(&shp, "76"));
    }
}
