//! Les annonces : un message écrit sur le moment (« La voiture immatriculée… ») et le compte à
//! rebours avant le culte. Les deux prennent le direct ; la régie garde ce qu'ils ont interrompu et
//! y revient d'un clic. Les derniers messages sont gardés (`messages.json`, dans les données).

use std::path::{Path, PathBuf};

use egui::{Key, RichText, Ui, vec2};
use po_design::SlideSource;
use po_program::{Cue, Entry};

use crate::service;
use crate::theme::*;
use crate::widgets::{self, Size, Tone};

/// Le nombre de messages gardés.
const KEPT: usize = 8;

/// Des messages courants, proposés tant qu'il n'y en a pas de récents.
const EXAMPLES: [&str; 3] = [
    "Merci de mettre vos téléphones en mode silencieux.",
    "Les enfants peuvent rejoindre l'école du dimanche.",
    "Une collation est servie après le culte.",
];

/// Ce que la fenêtre demande à la régie.
#[derive(Debug, Clone, PartialEq)]
pub enum NoticeAction {
    /// Préparer le message dans l'Aperçu.
    Cue(Cue),
    /// Le projeter tout de suite.
    Take(Cue),
    /// Lancer le compte à rebours.
    Countdown(Countdown),
    StopCountdown,
}

/// Le compte à rebours : jusqu'à quand (secondes depuis minuit) et ce qu'il annonce.
#[derive(Debug, Clone, PartialEq)]
pub struct Countdown {
    pub until: f64,
    pub title: String,
    /// La dernière seconde montrée (une image par seconde, pas plus).
    pub shown: Option<i64>,
}

impl Countdown {
    pub fn new(until: f64, title: &str) -> Self {
        Countdown { until, title: title.trim().to_string(), shown: None }
    }

    /// Les secondes qui restent (zéro une fois l'heure passée).
    pub fn left(&self, now: f64) -> i64 {
        (self.until - now).ceil().max(0.0) as i64
    }

    /// Ce qui s'affiche : « 9:59 », puis le mot de la fin.
    pub fn text(left: i64) -> String {
        if left > 0 { service::format_duration(left as f64) } else { "C'est l'heure !".into() }
    }

    /// Vrai si la seconde montrée a changé.
    pub fn tick(&mut self, now: f64) -> bool {
        let left = self.left(now);
        let changed = self.shown != Some(left);
        self.shown = Some(left);
        changed
    }

    pub fn cue(&self, now: f64) -> Cue {
        let entry = Entry::new(self.title.clone(), Self::text(self.left(now)));
        let mut cue = Cue::new(SlideSource::Custom, "Compte à rebours", vec![entry], 0);
        cue.split = false;
        cue
    }
}

/// Le programme d'un message : un texte, et son titre en référence. `None` s'il est vide.
pub fn message_cue(title: &str, text: &str) -> Option<Cue> {
    let (title, text) = (title.trim(), text.trim());
    (!text.is_empty()).then(|| Cue::new(SlideSource::Custom, "Message", vec![Entry::new(title, text)], 0))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Message,
    Countdown,
}

/// La fenêtre « Annonces ».
pub struct NoticeWindow {
    pub open: bool,
    pub tab: Tab,
    pub title: String,
    pub text: String,
    /// Les derniers messages projetés, le plus récent d'abord.
    pub recent: Vec<String>,
    /// Le compte à rebours : une durée, ou jusqu'à une heure.
    pub until_hour: bool,
    pub minutes: u32,
    pub hour: String,
    pub countdown_title: String,
    focus: bool,
}

impl Default for NoticeWindow {
    fn default() -> Self {
        NoticeWindow {
            open: false,
            tab: Tab::Message,
            title: String::new(),
            text: String::new(),
            recent: Vec::new(),
            until_hour: false,
            minutes: 10,
            hour: String::new(),
            countdown_title: "Le culte commence dans".into(),
            focus: false,
        }
    }
}

/// Le fichier des derniers messages, dans le dossier de données.
pub fn file(data_dir: &Path) -> PathBuf {
    data_dir.join("messages.json")
}

/// Les messages gardés (aucun si le fichier manque ou ne se lit pas).
pub fn load(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

impl NoticeWindow {
    pub fn show_tab(&mut self, tab: Tab) {
        self.open = true;
        self.tab = tab;
        self.focus = true;
    }

    /// Un message projeté passe en tête des derniers ; enregistré si `path` est donné.
    pub fn remember(&mut self, text: &str, path: Option<&Path>) -> std::io::Result<()> {
        let text = text.trim().to_string();
        self.recent.retain(|t| *t != text);
        self.recent.insert(0, text);
        self.recent.truncate(KEPT);
        match path {
            Some(path) => {
                std::fs::write(path, serde_json::to_string_pretty(&self.recent).map_err(std::io::Error::other)?)
            }
            None => Ok(()),
        }
    }

    /// L'heure de fin choisie (secondes depuis minuit) ; `None` : l'heure tapée ne se lit pas, ou
    /// elle est déjà passée.
    pub fn until(&self, now: f64) -> Option<f64> {
        if !self.until_hour {
            return (self.minutes > 0).then(|| now + f64::from(self.minutes) * 60.0);
        }
        let (h, m) = service::parse_start_time(&self.hour)?;
        let at = f64::from(h * 3600 + m * 60);
        (at > now).then_some(at)
    }

    pub fn show(&mut self, ctx: &egui::Context, now: f64, running: Option<&Countdown>) -> Option<NoticeAction> {
        if !self.open {
            return None;
        }
        let mut open = true;
        let mut action = None;
        egui::Window::new("Annonces")
            .pivot(egui::Align2::CENTER_TOP)
            .default_pos(crate::theme::dialog_pos(ctx))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(440.0)
            .show(ctx, |ui| {
                ui.set_width(440.0_f32.min(ctx.content_rect().width() - 40.0));
                widgets::segmented(
                    ui,
                    &mut self.tab,
                    &[(Tab::Message, "Message"), (Tab::Countdown, "Compte à rebours")],
                );
                ui.add_space(8.0);
                action = match self.tab {
                    Tab::Message => self.message(ui),
                    Tab::Countdown => self.countdown(ui, now, running),
                };
            });
        self.open = open && !matches!(action, Some(NoticeAction::Take(_) | NoticeAction::Countdown(_)));
        action
    }

    fn message(&mut self, ui: &mut Ui) -> Option<NoticeAction> {
        let field = egui::TextEdit::multiline(&mut self.text)
            .hint_text("Le texte que lira l'assemblée")
            .font(medium(15.0))
            .desired_rows(3)
            .desired_width(f32::INFINITY);
        let r = ui.add(field);
        ui.ctx().accesskit_node_builder(r.id, |n| n.set_label("Texte du message"));
        if std::mem::take(&mut self.focus) {
            r.request_focus();
        }
        // Ctrl+Entrée projette sans quitter le clavier.
        let send = r.has_focus() && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::Enter));
        ui.add_space(4.0);
        let r = ui.add(
            egui::TextEdit::singleline(&mut self.title)
                .hint_text("Titre, sous le texte (facultatif)")
                .desired_width(f32::INFINITY),
        );
        ui.ctx().accesskit_node_builder(r.id, |n| n.set_label("Titre du message"));
        ui.add_space(8.0);
        let ready = !self.text.trim().is_empty();
        let mut action = None;
        ui.horizontal(|ui| {
            let r = widgets::button_at(ui, Size::Normal, None, "Projeter le message", Tone::Primary(LIVE), ready)
                .on_hover_text("L'assemblée le voit tout de suite (Ctrl+Entrée)");
            if (r.clicked() || send) && ready {
                action = message_cue(&self.title, &self.text).map(NoticeAction::Take);
            }
            if widgets::button_at(ui, Size::Normal, None, "Préparer dans l'Aperçu", Tone::Secondary, ready).clicked()
            {
                action = message_cue(&self.title, &self.text).map(NoticeAction::Cue);
            }
        });
        ui.add_space(10.0);
        let (name, list): (&str, Vec<String>) = if self.recent.is_empty() {
            ("Exemples", EXAMPLES.iter().map(|t| (*t).to_string()).collect())
        } else {
            ("Derniers messages", self.recent.clone())
        };
        ui.label(RichText::new(name).font(medium(11.5)).color(MUTED));
        for text in list {
            let one = text.replace('\n', " ");
            let (rect, r) = widgets::list_row(ui, false, 26.0, &one);
            let at = egui::pos2(rect.min.x + 8.0, rect.center().y);
            widgets::paint_text(ui, at, egui::Align2::LEFT_CENTER, &one, regular(12.5), TEXT, rect.width() - 16.0);
            if r.on_hover_text("Reprendre ce texte").clicked() {
                self.text = text;
            }
        }
        action
    }

    fn countdown(&mut self, ui: &mut Ui, now: f64, running: Option<&Countdown>) -> Option<NoticeAction> {
        if let Some(c) = running {
            let left = c.left(now);
            ui.label(RichText::new(Countdown::text(left)).font(bold(38.0)).color(TEXT));
            ui.label(RichText::new(&c.title).font(regular(12.0)).color(MUTED));
            ui.add_space(8.0);
            return widgets::button(ui, None, "Arrêter le compte à rebours", Tone::Primary(LIVE))
                .clicked()
                .then_some(NoticeAction::StopCountdown);
        }
        ui.horizontal(|ui| {
            widgets::segmented(ui, &mut self.until_hour, &[(false, "Une durée"), (true, "Jusqu'à une heure")]);
        });
        ui.add_space(6.0);
        if self.until_hour {
            let r = ui.add(egui::TextEdit::singleline(&mut self.hour).hint_text("10:00").desired_width(80.0));
            ui.ctx().accesskit_node_builder(r.id, |n| n.set_label("Heure de fin"));
        } else {
            ui.horizontal(|ui| {
                for m in [5, 10, 15, 30] {
                    let tone = if self.minutes == m { Tone::Primary(ACCENT) } else { Tone::Secondary };
                    let size = vec2(56.0, Size::Normal.height());
                    if widgets::button_sized(ui, size.x, Size::Normal, None, &format!("{m} min"), tone, true).clicked()
                    {
                        self.minutes = m;
                    }
                }
                ui.add(egui::DragValue::new(&mut self.minutes).range(1..=180).suffix(" min"));
            });
        }
        ui.add_space(6.0);
        let r = ui.add(
            egui::TextEdit::singleline(&mut self.countdown_title)
                .hint_text("Le culte commence dans")
                .desired_width(f32::INFINITY),
        );
        ui.ctx().accesskit_node_builder(r.id, |n| n.set_label("Titre du compte à rebours"));
        ui.add_space(8.0);
        let until = self.until(now);
        let mut action = None;
        ui.horizontal(|ui| {
            let label = "Lancer le compte à rebours";
            let go = widgets::button_at(ui, Size::Normal, None, label, Tone::Primary(LIVE), until.is_some());
            if go.clicked()
                && let Some(until) = until
            {
                action = Some(NoticeAction::Countdown(Countdown::new(until, &self.countdown_title)));
            }
            if self.until_hour && until.is_none() && !self.hour.trim().is_empty() {
                let text = "Écrivez une heure à venir, comme 10:00 ou 9h30.";
                ui.label(RichText::new(text).font(regular(11.5)).color(WARN));
            }
        });
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_countdown_shows_each_second_once_then_the_hour() {
        let mut c = Countdown::new(1000.0, " Le culte commence dans ");
        assert_eq!(c.title, "Le culte commence dans");
        assert!(c.tick(400.2));
        assert_eq!((c.left(400.2), Countdown::text(c.left(400.2))), (600, "10:00".into()));
        assert!(!c.tick(400.9), "la même seconde");
        assert!(c.tick(401.1));
        assert_eq!(c.left(1500.0), 0);
        assert_eq!(c.cue(1500.0).entries[0].text, "C'est l'heure !");
    }

    #[test]
    fn it_ends_after_a_duration_or_at_an_hour() {
        let mut w = NoticeWindow { minutes: 5, ..Default::default() };
        assert_eq!(w.until(100.0), Some(400.0));
        w.until_hour = true;
        assert_eq!(w.until(100.0), None, "aucune heure tapée");
        w.hour = "9h30".into();
        assert_eq!(w.until(9.0 * 3600.0), Some(9.5 * 3600.0));
        assert_eq!(w.until(10.0 * 3600.0), None, "déjà passée");
    }

    #[test]
    fn the_last_messages_are_kept_once_each() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
        std::fs::create_dir_all(&dir).unwrap();
        let dir = tempfile::tempdir_in(dir).unwrap();
        let path = file(dir.path());
        assert!(load(&path).is_empty());
        let mut w = NoticeWindow::default();
        for i in 0..10 {
            w.remember(&format!("Message {i}"), Some(&path)).unwrap();
        }
        w.remember("Message 5", Some(&path)).unwrap();
        assert_eq!(w.recent.len(), KEPT);
        assert_eq!(w.recent[0], "Message 5");
        assert_eq!(load(&path), w.recent);
        assert!(message_cue("", "  ").is_none());
    }
}
