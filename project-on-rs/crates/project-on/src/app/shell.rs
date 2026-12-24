//! L'ossature de la régie : la barre du haut (recherche et état des sorties), le menu des pages, la
//! colonne Aperçu / Direct / programme, la barre d'état, l'aide et les messages passagers.

use egui::{Align, Align2, Color32, CornerRadius, Key, Layout, Margin, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};

use super::{App, Shown, chrono_now};
use crate::icons::{self, Icon};
use crate::library::Page;
use crate::obs::ObsState;
use crate::projector::Projector;
use crate::rows::{self, Line, Look};
use crate::shortcuts::{self, Action as Key2};
use crate::theme::*;
use crate::widgets::{self, Mark, Size, Tone};

/// Les barres du haut et du bas : posées sur le fond, sans carte.
pub(super) fn bar_frame() -> egui::Frame {
    egui::Frame::new().fill(HEADER).inner_margin(Margin::symmetric(10, 0))
}

/// La disposition de la régie selon la taille de la fenêtre : en plein écran, sur un portable, ou
/// dans une moitié d'écran à côté d'un autre logiciel (l'ancrage de Windows 11).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shell {
    /// La largeur de la fenêtre (points d'interface).
    width: f32,
    /// Sa hauteur.
    height: f32,
    /// La largeur du menu des pages, et s'il montre les libellés (sinon les icônes seules).
    pub rail: f32,
    rail_labels: bool,
    /// La largeur de la colonne Aperçu / Direct.
    pub monitors: f32,
}

impl Shell {
    pub const BAR: f32 = 38.0;
    pub const STATUS: f32 = 22.0;
    /// La marge intérieure des panneaux, et celle du menu des pages.
    pub const INNER: f32 = 8.0;
    pub const RAIL_INNER: f32 = 0.0;
    /// L'espace entre les panneaux : un point, où se voit le filet.
    pub const GAP: i8 = 1;
    /// Les deux bandes de la colonne : celle des écrans, celle du programme.
    const HEADERS: f32 = 2.0 * HEADER_HEIGHT;

    pub fn of(size: egui::Vec2) -> Self {
        let (width, height) = (size.x, size.y);
        let rail_labels = width >= 1280.0;
        let rail = if rail_labels { 156.0 } else { 48.0 };
        // L'Aperçu et le Direct côte à côte (façon ProPresenter) : petits, en haut de la colonne ;
        // sous eux, l'envoi au direct, les commandes et le programme. La colonne s'étrécit si la
        // fenêtre est basse, pour garder quelques lignes du programme.
        let column = height - Self::BAR - Self::STATUS - 2.0;
        let around = Self::HEADERS + 2.0 * Self::INNER + 30.0 + 26.0 + 24.0 + 120.0;
        let monitor_h = (column - around).max(60.0);
        let by_height = monitor_h * 16.0 / 9.0 * 2.0 + 8.0 + 2.0 * Self::INNER;
        let by_width = (width * 0.31).clamp(280.0, 500.0);
        // La bibliothèque garde au moins 320 points.
        let room = width - rail - 2.0 * f32::from(Self::GAP) - 320.0;
        let monitors = by_width.min(by_height).min(room).max(240.0);
        Shell { width, height, rail, rail_labels, monitors }
    }

    /// Une fenêtre étroite (moitié d'un écran de portable) : barre réduite à l'essentiel.
    fn narrow(self) -> bool {
        self.width < 1000.0
    }

    /// Une fenêtre basse : boutons du direct moins hauts.
    fn short(self) -> bool {
        self.height < 820.0
    }
}

/// Un message passager : apparu à `since`, plus long et orange si c'est un échec.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Toast {
    text: String,
    warn: bool,
    since: f64,
}

/// Ce que dit déjà l'écran (le Direct, les boutons) ne se répète pas en message passager.
fn already_seen(status: &str) -> bool {
    ["Prêt", "Au direct", "Texte ", "Écran noir", "Écran rallumé", "Sous-titre ", "Projection", "Déroulé"]
        .iter()
        .any(|s| status.starts_with(s))
        || status.ends_with("dans l'Aperçu")
}

/// Un échec, à la forme de la phrase : il reste plus longtemps, en orange.
fn is_failure(status: &str) -> bool {
    let low = status.to_lowercase();
    ["impossible", "n'existe pas", "échou", "introuvable", "non enregistré", "non lancé", "pas de ", "rien à "]
        .iter()
        .any(|s| low.contains(s))
}

impl App {
    /// Un nouveau message de la régie s'affiche aussi au-dessus de la bibliothèque, quelques
    /// secondes : la barre d'état seule passait inaperçue.
    pub(super) fn toast(&mut self, ui: &Ui, now: f64, over: Rect) {
        if self.status != self.told {
            self.told.clone_from(&self.status);
            self.toast = (!already_seen(&self.status)).then(|| Toast {
                text: self.status.clone(),
                warn: is_failure(&self.status),
                since: now,
            });
        }
        let Some(toast) = &self.toast else { return };
        let left = if toast.warn { 7.0 } else { 3.5 } - (now - toast.since);
        if left <= 0.0 {
            self.toast = None;
            return;
        }
        let alpha = (left / 0.25).clamp(0.0, 1.0) as f32;
        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("message")));
        let color = if toast.warn { WARN } else { ACCENT };
        let width = (over.width() - 60.0).clamp(120.0, 460.0);
        let job = egui::text::LayoutJob::simple(toast.text.clone(), medium(12.5), TEXT.gamma_multiply(alpha), width);
        let g = painter.layout_job(job);
        let size = g.size() + vec2(44.0, 18.0);
        let rect = Rect::from_center_size(pos2(over.center().x, over.max.y - 20.0 - size.y / 2.0), size);
        let radius = CornerRadius::same(RADIUS_WINDOW);
        paint_shadow(&painter, rect, radius, 4, 14, Color32::from_black_alpha((130.0 * alpha) as u8));
        painter.rect(
            rect,
            radius,
            RAISED.gamma_multiply(alpha),
            Stroke::new(1.0, color.gamma_multiply(0.6 * alpha)),
            egui::StrokeKind::Inside,
        );
        let glyph = Rect::from_center_size(pos2(rect.min.x + 18.0, rect.center().y), vec2(14.0, 14.0));
        let icon = if toast.warn { Icon::Alert } else { Icon::Check };
        icons::paint(&painter, glyph, icon, color.gamma_multiply(alpha));
        painter.galley(pos2(rect.min.x + 32.0, rect.center().y - g.size().y / 2.0), g, TEXT);
        if left > 0.25 {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left - 0.25));
        } else {
            ui.ctx().request_repaint();
        }
    }

    pub(super) fn command_bar(&mut self, ui: &mut Ui, shell: Shell) {
        ui.horizontal_centered(|ui| {
            let (logo, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            paint_logo(ui.painter(), logo);
            if shell.width >= 1100.0 {
                ui.label(RichText::new("Project-On").font(bold(13.0)).color(TEXT));
            }
            ui.add_space(if shell.narrow() { 2.0 } else { 10.0 });
            // La place laissée à droite : le message, les sorties et l'horloge.
            let right = match shell.width {
                w if w < 760.0 => 236.0,
                w if w < 1000.0 => 330.0,
                w if w < 1280.0 => 470.0,
                _ => 640.0,
            };
            let width = (ui.available_width() - right).clamp(140.0, 440.0);
            let hint = if width < 260.0 { "Rechercher partout" } else { "Rechercher partout…  Ctrl+K" };
            let r = widgets::search_field(ui, &mut self.global.query, hint, width);
            if std::mem::take(&mut self.global.focus) {
                r.request_focus();
            }
            // Taper ici, ou y revenir avec une recherche déjà faite, mène à ses résultats.
            if r.changed() {
                self.global.typed();
            }
            if (r.changed() || r.gained_focus()) && !self.global.query.trim().is_empty() {
                self.page = Page::Search;
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                self.global.search_now();
                self.page = Page::Search;
            }
            self.global.advance(ui.ctx(), self.db_path.as_ref(), self.bible.translation);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if !shell.narrow() {
                    ui.label(RichText::new(chrono_now()).font(semibold(13.0)).color(TEXT));
                    ui.add_space(6.0);
                }
                self.output_chips(ui, shell);
                ui.add_space(6.0);
                let key = self.shortcuts.text(Key2::Message).to_string();
                let label = if shell.width < 760.0 { "" } else { "Message" };
                let r = widgets::button(ui, Some(Icon::Megaphone), label, Tone::Secondary)
                    .on_hover_text(format!("Écrire une annonce et la projeter ({key})"));
                if label.is_empty() {
                    ui.ctx().accesskit_node_builder(r.id, |n| n.set_label("Message"));
                }
                if r.clicked() {
                    self.notice.open = !self.notice.open;
                }
            });
        });
    }

    /// L'état des sorties, de droite à gauche : OBS, NDI, HDMI, Web, puis la salle.
    fn output_chips(&mut self, ui: &mut Ui, shell: Shell) {
        let roomy = shell.width >= 1280.0;
        match self.obs.state() {
            ObsState::Off => {}
            state => {
                let (on, color) = match &state {
                    ObsState::Connected => (true, PREVIEW),
                    ObsState::Connecting => (true, WARN),
                    _ => (true, LIVE),
                };
                let r = widgets::output_chip(ui, "OBS", "", on, color, "État d'OBS").on_hover_text(state.label());
                if r.clicked() {
                    self.settings_view.tab = crate::settings_page::Tab::Obs;
                    self.page = Page::Settings;
                }
            }
        }
        if self.ndi || roomy {
            let receivers = self.outputs.ndi_receivers();
            let (detail, color) = match (self.ndi, self.outputs.ndi_status()) {
                (true, Some(Err(_))) => ("en erreur".to_string(), LIVE),
                (true, _) if receivers > 0 => (format!("{receivers} lecteur{}", plural(receivers as usize)), PREVIEW),
                (true, _) => (String::new(), PREVIEW),
                (false, _) => (String::new(), FAINT),
            };
            let r = widgets::output_chip(ui, "NDI", &detail, self.ndi, color, "Source NDI")
                .on_hover_text("La source NDI « Project-On Diffusion » : les sous-titres, sur fond transparent");
            egui::Popup::menu(&r).width(280.0).show(|ui| {
                ui.set_width(280.0);
                let state = match (self.ndi, self.outputs.ndi_status()) {
                    (true, Some(Err(e))) => e,
                    (true, _) => format!("La source est diffusée. Lecteurs connectés : {receivers}."),
                    (false, _) => "La source est arrêtée.".into(),
                };
                ui.label(RichText::new(state).font(regular(12.0)).color(MUTED));
                ui.add_space(4.0);
                let label = if self.ndi { "Arrêter la source NDI" } else { "Démarrer la source NDI" };
                if widgets::button(ui, None, label, Tone::Secondary).clicked() {
                    self.ndi = !self.ndi;
                    ui.close();
                }
            });
        }
        let hdmi = self.hdmi_outputs();
        if hdmi > 0 {
            let detail = if hdmi > 1 { format!("{hdmi} écrans") } else { String::new() };
            let r = widgets::output_chip(ui, "HDMI", &detail, true, PREVIEW, "Sorties HDMI")
                .on_hover_text("Les sous-titres sur fond de couleur, vers un mélangeur vidéo");
            egui::Popup::menu(&r).width(300.0).show(|ui| self.screens_list(ui));
        }
        if let Some(web) = self.web.as_mut() {
            web.button(ui);
        }
        let on = self.projecting();
        let detail = match self.projectors.iter().filter(|p| p.kind.is_none() && !p.closing()).collect::<Vec<_>>()[..] {
            [] => "fermée".to_string(),
            [p] => p.label().split(" — ").next().unwrap_or_default().to_string(),
            ref many => format!("{} écrans", many.len()),
        };
        let shown = if shell.width < 900.0 { "" } else { detail.as_str() };
        let r = widgets::output_chip(ui, "Projection", shown, on, LIVE, &format!("Projection · {detail}"))
            .on_hover_text("La projection de la salle : choisir les écrans");
        egui::Popup::menu(&r).width(300.0).show(|ui| self.screens_list(ui));
    }

    /// Le choix des écrans : la salle, et les sous-titres vers une sortie HDMI.
    pub(super) fn screens_list(&mut self, ui: &mut Ui) {
        ui.set_width(300.0);
        let key = self.shortcuts.text(Key2::Projection).to_string();
        let (label, tone) = if self.projecting() {
            ("Fermer la projection", Tone::Secondary)
        } else {
            ("Ouvrir la projection", Tone::Primary(ACCENT))
        };
        let width = ui.available_width();
        if widgets::button_sized(ui, width, Size::Normal, None, &format!("{label}   {key}"), tone, true).clicked() {
            self.toggle_projection();
            ui.close();
        }
        ui.add_space(6.0);
        for screen in crate::screens::list() {
            let projector = Projector::on(screen.clone());
            // `None` : rien ; `Some(None)` : la salle ; `Some(Some(genre))` : une sortie HDMI.
            let current = self.projectors.iter().find(|p| **p == projector).map(|p| p.kind);
            ui.label(RichText::new(&screen.label).font(semibold(12.0)).color(TEXT));
            ui.horizontal(|ui| {
                let on = current == Some(None);
                if ui.add(egui::Button::selectable(on, "Salle")).on_hover_text("Projeter en plein écran").clicked() {
                    if let Some(Some(kind)) = current {
                        // Une sortie HDMI redevient la salle : on la ferme, puis on projette.
                        self.toggle_output(screen.clone(), kind);
                    }
                    self.toggle_projector(projector.clone());
                    ui.close();
                }
                let kind = po_web::ScreenKind::Subtitles;
                let on = current == Some(Some(kind));
                if ui
                    .add(egui::Button::selectable(on, "Sous-titres (HDMI)"))
                    .on_hover_text("Les sous-titres sur la couleur de clé, vers un mélangeur vidéo")
                    .clicked()
                {
                    self.toggle_output(screen.clone(), kind);
                    ui.close();
                }
            });
            ui.add_space(4.0);
        }
    }

    pub(super) fn rail(&mut self, ui: &mut Ui, shell: Shell) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let labels = shell.rail_labels;
        // Une fenêtre basse : des lignes plus serrées, pour que toutes les pages tiennent.
        let row = if shell.height < 640.0 { 26.0 } else { 30.0 };
        let groups: [(&str, &[(Page, &str)]); 3] = [
            (
                "Bibliothèque",
                &[
                    (Page::Bible, "Bible (Ctrl+1)"),
                    (Page::Hymns, "Cantiques (Ctrl+2)"),
                    (Page::Sermons, "Prédications (Ctrl+3)"),
                    (Page::Expose, "Exposé (Ctrl+4)"),
                    (Page::Books, "Livres (Ctrl+5)"),
                ],
            ),
            (
                "Culte",
                &[
                    (Page::Playlist, "Playlist et déroulé du culte (Ctrl+6)"),
                    (Page::Media, "Accueil, compte à rebours, annonces, diaporama (Ctrl+9)"),
                ],
            ),
            (
                "Régie",
                &[
                    (Page::Designs, "Designs de la salle et des sous-titres (Ctrl+7)"),
                    (Page::Settings, "Réglages, sauvegardes, contrôle avant culte (Ctrl+8)"),
                ],
            ),
        ];
        for (i, (name, pages)) in groups.into_iter().enumerate() {
            if labels {
                ui.add_space(if i == 0 { 10.0 } else { 14.0 });
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
                let at = pos2(rect.min.x + 12.0, rect.center().y - 1.0);
                widgets::paint_text(ui, at, Align2::LEFT_CENTER, name, medium(11.0), FAINT, rect.width() - 16.0);
            } else {
                ui.add_space(if i == 0 { 4.0 } else { 6.0 });
                if i > 0 {
                    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(line.shrink2(vec2(10.0, 0.0)), CornerRadius::ZERO, BORDER_STRONG);
                    ui.add_space(6.0);
                }
            }
            for (page, tip) in pages {
                if menu_row(ui, self.page == *page, (page.label(), page.icon()), (labels, row), tip) {
                    self.page = *page;
                }
            }
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.add_space(4.0);
            let look = ("Raccourcis", Icon::Keyboard);
            if menu_row(ui, self.help, look, (labels, row), "Les raccourcis clavier (F1)") {
                self.help = !self.help;
            }
        });
    }

    pub(super) fn monitors(&mut self, ui: &mut Ui, now: f64, shell: Shell) {
        let width = ui.available_width();
        // L'Aperçu et le Direct côte à côte ; leur bande dit ce qu'ils montrent.
        let gap = 8.0;
        let half = ((width - gap) / 2.0).floor();
        let height = (half * 9.0 / 16.0).round();
        let left = ui.max_rect().min.x;
        let top = ui.cursor().min.y;
        let middle = left + half + gap / 2.0;
        let band = |x0: f32, x1: f32| Rect::from_min_max(pos2(x0, top), pos2(x1, top + HEADER_HEIGHT));
        monitor_band(ui, band(left - Shell::INNER, middle), "Aperçu", PREVIEW, self.preview.as_ref());
        monitor_band(ui, band(middle, left + width + Shell::INNER), "Direct", LIVE, self.live.as_ref());
        ui.painter().vline(middle, top..=top + HEADER_HEIGHT, Stroke::new(1.0, BORDER));
        ui.allocate_exact_size(vec2(width, HEADER_HEIGHT + 8.0), Sense::hover());
        let (frames, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        // Aperçu.
        let rect = Rect::from_min_size(frames.min, vec2(half, height));
        ui.painter().rect_filled(rect, CornerRadius::ZERO, Color32::BLACK);
        self.preview_stage.paint(ui.painter(), rect, now);
        monitor_border(ui, rect, self.preview.is_some().then_some(PREVIEW));
        if self.preview.is_none() {
            monitor_hint(ui, rect, "Cliquez un verset, une strophe ou un paragraphe");
        }
        // Direct.
        let rect = Rect::from_min_size(pos2(frames.min.x + half + gap, frames.min.y), vec2(half, height));
        ui.painter().rect_filled(rect, CornerRadius::ZERO, Color32::BLACK);
        self.live_stage.paint(ui.painter(), rect, now);
        if let Some(texture) = self.video.as_ref().and_then(|v| v.texture()) {
            crate::video::paint(ui.painter(), rect, texture);
        }
        monitor_border(ui, rect, self.live.is_some().then_some(LIVE));
        // Ce que la salle ne voit pas est dit sur l'image : le texte masqué, l'écran noir.
        let veil = match (self.black(), self.live_stage.hidden()) {
            (true, _) => Some("Écran noir"),
            (false, true) => Some("Texte masqué"),
            _ => None,
        };
        if let Some(text) = veil {
            let strip = Rect::from_min_max(pos2(rect.min.x, rect.max.y - 18.0), rect.max);
            ui.painter().rect_filled(strip, CornerRadius::ZERO, WARN);
            ui.painter().text(strip.center(), Align2::CENTER_CENTER, text, semibold(11.0), on_color(WARN));
        } else if self.live.is_none() {
            monitor_hint(ui, rect, "Rien au direct");
        }
        ui.add_space(8.0);
        self.take_button(ui, width, shell);
        ui.add_space(6.0);
        self.video_controls(ui);
        self.live_controls(ui, width);
        self.announcement_strip(ui, width);
        ui.add_space(8.0);
        self.programme(ui, now);
    }

    /// Pendant une annonce ou un écran de l'église : revenir au texte interrompu, d'un clic.
    fn announcement_strip(&mut self, ui: &mut Ui, width: f32) {
        let Some(before) = self.interrupted_title() else { return };
        ui.add_space(6.0);
        let label = if before.is_empty() {
            "Retirer l'annonce".to_string()
        } else {
            let short: String = before.chars().take(34).collect();
            let cut = if short.len() < before.len() { "…" } else { "" };
            format!("Revenir à « {short}{cut} »")
        };
        let tone = Tone::Primary(ACCENT);
        if widgets::button_sized(ui, width, Size::Normal, Some(Icon::History), &label, tone, true)
            .on_hover_text("Le direct d'avant l'annonce revient, au même slide")
            .clicked()
        {
            self.return_live();
        }
    }

    fn take_button(&mut self, ui: &mut Ui, width: f32, shell: Shell) {
        let key = self.shortcuts.text(Key2::Take);
        let label = if key.is_empty() { "Envoyer au direct".into() } else { format!("Envoyer au direct   {key}") };
        let size = if shell.short() { Size::Large } else { Size::Hero };
        let ready = self.preview.is_some();
        let r = widgets::button_sized(ui, width, size, Some(Icon::Cast), &label, Tone::Primary(LIVE), ready)
            .on_hover_text("L'assemblée voit ce que montre l'Aperçu");
        if r.clicked() {
            self.take();
        }
    }

    /// Les commandes du direct : précédent, masquer, noir, projection, suivant.
    fn live_controls(&mut self, ui: &mut Ui, width: f32) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let live = self.live.is_some();
            let arrow = 34.0;
            let w = ((width - arrow * 2.0 - 20.0) / 3.0).floor().max(30.0);
            if widgets::button_sized(ui, arrow, Size::Large, Some(Icon::ChevronLeft), "", Tone::Secondary, live)
                .on_hover_text("Slide précédent (Page précédente, ←)")
                .clicked()
            {
                self.step(-1);
            }
            let key = |a: Key2| self.shortcuts.text(a).to_string();
            let (hide, black, projection) = (key(Key2::Hide), key(Key2::Black), key(Key2::Projection));
            let hidden = self.live_stage.hidden();
            let icon = if hidden { Icon::EyeOff } else { Icon::Eye };
            if toggle(ui, w, icon, "Masquer", &hide, hidden, WARN)
                .on_hover_text(format!("Masquer ou afficher le texte partout, le fond reste ({hide})"))
                .clicked()
            {
                self.toggle_hidden();
            }
            if toggle(ui, w, Icon::MoonStar, "Noir", &black, self.black(), WARN)
                .on_hover_text(format!("Écran noir dans la salle, ou le rallumer ({black})"))
                .clicked()
            {
                self.toggle_black();
            }
            let r = toggle(ui, w, Icon::Monitor, "Projection", &projection, self.projecting(), LIVE).on_hover_text(
                format!("Ouvrir ou fermer la projection de la salle ({projection}) ; clic droit : choisir les écrans"),
            );
            if r.clicked() {
                self.toggle_projection();
            }
            r.context_menu(|ui| self.screens_list(ui));
            if widgets::button_sized(ui, arrow, Size::Large, Some(Icon::ChevronRight), "", Tone::Secondary, live)
                .on_hover_text("Slide suivant (Page suivante, →)")
                .clicked()
            {
                self.step(1);
            }
        });
    }

    /// Le programme au direct : chaque slide, cliquable, avec son repère dans la marge.
    fn programme(&mut self, ui: &mut Ui, now: f64) {
        let Some(live) = self.live.as_ref() else {
            programme_band(ui, "Programme", MUTED, "", MUTED);
            let hint = "Ce que vous envoyez au direct se déroule ici : un clic sur une ligne l'affiche.";
            ui.add_space(6.0);
            ui.label(RichText::new(hint).font(regular(12.0)).color(FAINT));
            return;
        };
        let program = &live.program;
        let current = program.current();
        // Un numéro tapé remplace le compteur le temps de le finir.
        match self.typed.as_ref() {
            Some((digits, _)) => {
                let text = format!("{} {digits}   Entrée", crate::programme::unit(program));
                programme_band(ui, &program.title, TEXT, &text, ACCENT);
            }
            None => {
                let mut text = format!("{} / {}", current + 1, program.len());
                if let Some((_, since)) = &self.on_air
                    && now - since >= 60.0
                {
                    text = format!("{text}  ·  {} min", ((now - since) / 60.0).floor());
                }
                programme_band(ui, &program.title, TEXT, &text, MUTED);
            }
        }
        // La colonne s'élargit pour les repères longs (« Refrain », « E-76 »).
        let longest = (0..program.len().min(400))
            .map(|i| crate::programme::row(program, i).marker.chars().count())
            .max()
            .unwrap_or(0);
        let look = Look::PROGRAMME.margin((14.0 + longest as f32 * 7.0).clamp(30.0, 66.0));
        let goto = std::mem::take(&mut self.follow_live).then_some(current);
        let mut jump = None;
        rows::show(
            ui,
            "programme-direct",
            look,
            program.len(),
            goto,
            |i| {
                let row = crate::programme::row(program, i);
                let slide = &program.slides[i];
                // Le slide qui viendra au prochain « Suivant » s'annonce.
                let note = if i == current + 1 { "suivant" } else { "" };
                Line {
                    heading: row.heading.into(),
                    marker: row.marker.into(),
                    text: rows::flat(&slide.text),
                    note: note.into(),
                }
            },
            |i| (program.slides[i].reference.clone(), if i == current { Mark::Live } else { Mark::None }),
            |i, r| {
                if r.clicked() {
                    jump = Some(i);
                }
            },
        );
        if let Some(row) = jump {
            self.jump(row);
        }
    }

    pub(super) fn status_bar(&mut self, ui: &mut Ui, shell: Shell) {
        ui.horizontal_centered(|ui| {
            let failed = is_failure(&self.status);
            widgets::dot(
                ui,
                if failed {
                    WARN
                } else if self.live.is_some() {
                    LIVE
                } else {
                    PREVIEW
                },
            );
            let ink = if failed { WARN } else { MUTED };
            let room = ui.available_width() - if shell.narrow() { 130.0 } else { 280.0 };
            ui.allocate_ui_with_layout(vec2(room.max(80.0), 18.0), Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(&self.status).font(medium(11.0)).color(ink)).truncate());
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !shell.narrow() {
                    let version = concat!("Project-On ", env!("CARGO_PKG_VERSION"));
                    let r = ui.label(RichText::new(version).font(regular(10.5)).color(FAINT));
                    if let Some(l) = &self.locations {
                        r.on_hover_text(format!("Les données : {}", l.beta.root().display()));
                    }
                    ui.add_space(8.0);
                }
                let (text, ink) = if self.subtitles.shown {
                    ("Sous-titres affichés", MUTED)
                } else {
                    ("Sous-titres masqués", WARN)
                };
                let label = RichText::new(text).font(medium(11.0)).color(ink);
                let r = ui.add(egui::Button::new(label).frame(false)).on_hover_text(format!(
                    "Les sous-titres des sorties Web, NDI et HDMI : afficher ou masquer ({})",
                    self.shortcuts.text(Key2::Subtitles)
                ));
                if r.clicked() {
                    self.toggle_subtitles();
                }
                // Des réglages changés mais pas enregistrés : ils se rappellent d'une autre page.
                let unsaved = self.settings_view.draft.as_ref().is_some_and(|d| *d != self.settings);
                if unsaved && self.page != Page::Settings {
                    ui.add_space(8.0);
                    let label = RichText::new("Réglages non enregistrés").font(medium(11.0)).color(WARN);
                    if ui
                        .add(egui::Button::new(label).frame(false))
                        .on_hover_text("Revenir aux Réglages pour les enregistrer ou les annuler")
                        .clicked()
                    {
                        self.page = Page::Settings;
                    }
                }
            });
        });
    }

    pub(super) fn help_window(&mut self, ui: &mut Ui) {
        let mut open = self.help;
        let columns = if ui.ctx().content_rect().width() < 760.0 { 1 } else { 2 };
        egui::Window::new("Raccourcis clavier")
            .pivot(egui::Align2::CENTER_TOP)
            .default_pos(crate::theme::dialog_pos(ui.ctx()))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(if columns == 1 { 380.0 } else { 720.0 })
            .show(ui.ctx(), |ui| {
                use Key2 as K;
                let fixed = |label: &str, key: &str| (label.to_string(), key.to_string());
                let own = |action: K| {
                    let label = shortcuts::ACTIONS.iter().find(|a| a.0 == action).map_or("", |a| a.2);
                    (label.to_string(), self.shortcuts.text(action).to_string())
                };
                let groups: [(&str, Vec<(String, String)>); 4] = [
                    (
                        "Pendant le culte",
                        vec![
                            own(K::Take),
                            fixed("Slide suivant, précédent", "→  ←"),
                            own(K::NextSlide),
                            own(K::PrevSlide),
                            fixed("Premier, dernier slide", "Début  Fin"),
                            fixed("Aller au verset, au paragraphe, à la strophe", "16 puis Entrée"),
                            own(K::Hide),
                            own(K::Black),
                            own(K::Projection),
                            own(K::Subtitles),
                            own(K::NextSection),
                        ],
                    ),
                    (
                        "Chercher",
                        vec![
                            own(K::GlobalSearch),
                            own(K::Search),
                            own(K::ParagraphSearch),
                            fixed("Pages, dans l'ordre du menu", "Ctrl+1 à 6, 9, 7, 8"),
                        ],
                    ),
                    (
                        "Écrans tout prêts",
                        vec![
                            own(K::Message),
                            own(K::Countdown),
                            own(K::Welcome),
                            own(K::Pastor),
                            own(K::Socials),
                            own(K::Logo),
                            own(K::Contacts),
                            own(K::Quote),
                        ],
                    ),
                    (
                        "Régie",
                        vec![
                            own(K::Preflight),
                            own(K::History),
                            own(K::HdmiPattern),
                            own(K::Help),
                            fixed("Fermer la projection, depuis son écran", "Échap"),
                        ],
                    ),
                ];
                egui::ScrollArea::vertical().max_height(ui.ctx().content_rect().height() - 120.0).show(ui, |ui| {
                    if columns == 1 {
                        groups.iter().for_each(|g| help_group(ui, g));
                    } else {
                        ui.columns(2, |c| {
                            help_group(&mut c[0], &groups[0]);
                            groups[1..].iter().for_each(|g| help_group(&mut c[1], g));
                        });
                    }
                    ui.label(
                        RichText::new("Ces touches se changent dans Réglages, rubrique Raccourcis.")
                            .font(regular(11.5))
                            .color(FAINT),
                    );
                });
            });
        self.help = open;
    }
}

fn plural(n: usize) -> &'static str {
    if n > 1 { "s" } else { "" }
}

/// Un groupe de l'aide : son nom, puis chaque geste et sa touche.
fn help_group(ui: &mut Ui, (name, rows): &(&str, Vec<(String, String)>)) {
    ui.label(RichText::new(*name).font(semibold(13.0)).color(TEXT));
    ui.add_space(3.0);
    for (label, key) in rows {
        ui.horizontal(|ui| {
            let room = (ui.available_width() - 130.0).max(120.0);
            ui.allocate_ui_with_layout(vec2(room, 20.0), Layout::left_to_right(Align::Center), |ui| {
                ui.set_width(room);
                ui.add(egui::Label::new(RichText::new(label).font(regular(12.0)).color(MUTED)).wrap());
            });
            if key.is_empty() {
                ui.label(RichText::new("aucune").font(regular(11.0)).color(FAINT));
            } else {
                widgets::key_cap(ui, &french_key(key));
            }
        });
    }
    ui.add_space(12.0);
}

/// La touche telle qu'elle est écrite sur un clavier français.
pub(super) fn french_key(key: &str) -> String {
    key.replace("Shift", "Maj").replace("PgDown", "Page suiv.").replace("PgUp", "Page préc.")
}

/// La bande au-dessus d'un écran : ce qu'il est (un point de couleur, plein s'il montre quelque
/// chose), le titre de son programme et où il en est.
fn monitor_band(ui: &Ui, rect: Rect, name: &str, color: Color32, shown: Option<&Shown>) {
    let on = shown.is_some();
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::ZERO, if on { HEADER.lerp_to_gamma(color, 0.16) } else { HEADER });
    painter.hline(
        rect.x_range(),
        rect.max.y - 0.5,
        Stroke::new(1.0, if on { color.gamma_multiply(0.6) } else { BORDER }),
    );
    let center = pos2(rect.min.x + 14.0, rect.center().y);
    if on {
        painter.circle_filled(center, 3.5, color);
    } else {
        painter.circle_stroke(center, 3.0, Stroke::new(1.2, FAINT));
    }
    let ink = if on { color } else { MUTED };
    let named = widgets::paint_text(
        ui,
        pos2(rect.min.x + 24.0, rect.center().y),
        Align2::LEFT_CENTER,
        name,
        semibold(12.0),
        ink,
        rect.width() - 30.0,
    );
    let Some(shown) = shown else { return };
    let count = format!("{} / {}", shown.program.current() + 1, shown.program.len());
    let count = widgets::paint_text(
        ui,
        pos2(rect.max.x - 8.0, rect.center().y),
        Align2::RIGHT_CENTER,
        &count,
        medium(11.0),
        TEXT,
        64.0,
    );
    let room = count.min.x - named.max.x - 14.0;
    if room > 30.0 {
        widgets::paint_text(
            ui,
            pos2(named.max.x + 8.0, rect.center().y),
            Align2::LEFT_CENTER,
            &shown.program.title,
            regular(11.0),
            MUTED,
            room,
        );
    }
}

fn monitor_border(ui: &Ui, rect: Rect, color: Option<Color32>) {
    let stroke = Stroke::new(if color.is_some() { 1.5 } else { 1.0 }, color.unwrap_or(BORDER_STRONG));
    ui.painter().rect_stroke(rect, CornerRadius::ZERO, stroke, egui::StrokeKind::Outside);
}

/// Un mot au centre d'un écran vide.
fn monitor_hint(ui: &Ui, rect: Rect, text: &str) {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), regular(11.5), FAINT, rect.width() - 20.0);
    job.halign = Align::Center;
    let g = ui.painter().layout_job(job);
    ui.painter().galley(pos2(rect.center().x, rect.center().y - g.size().y / 2.0), g, FAINT);
}

/// La bande du programme : son titre, et la place dans le programme.
fn programme_band(ui: &mut Ui, title: &str, ink: Color32, right: &str, right_ink: Color32) {
    let full = ui.max_rect().expand2(vec2(Shell::INNER, 0.0));
    let band = Rect::from_min_size(pos2(full.min.x, ui.cursor().min.y), vec2(full.width(), HEADER_HEIGHT));
    ui.allocate_exact_size(vec2(ui.available_width(), HEADER_HEIGHT), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(band, CornerRadius::ZERO, HEADER);
    painter.hline(band.x_range(), band.min.y + 0.5, Stroke::new(1.0, BORDER));
    painter.hline(band.x_range(), band.max.y - 0.5, Stroke::new(1.0, BORDER));
    let y = band.center().y;
    let mut room = band.width() - 24.0;
    if !right.is_empty() {
        let at = pos2(band.max.x - 10.0, y);
        let r = widgets::paint_text(ui, at, Align2::RIGHT_CENTER, right, semibold(11.5), right_ink, room * 0.6);
        room -= r.width() + 10.0;
    }
    widgets::paint_text(ui, pos2(band.min.x + 10.0, y), Align2::LEFT_CENTER, title, semibold(12.0), ink, room);
    ui.add_space(4.0);
}

/// Une commande à deux états (Masquer, Noir, Projection) : son nom ne change pas, son fond dit si
/// elle est en vigueur.
fn toggle(ui: &mut Ui, width: f32, icon: Icon, name: &str, key: &str, on: bool, color: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click());
    let label = format!("Direct · {name}");
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &label));
    let t = widgets::hover_t(ui, &response, response.hovered());
    let fill = if on { PANEL.lerp_to_gamma(color, 0.30 + 0.08 * t) } else { RAISED.lerp_to_gamma(HOVER, t) };
    let border = if on { color } else { BORDER };
    let painter = ui.painter();
    painter.rect(rect, CornerRadius::same(RADIUS), fill, Stroke::new(1.0, border), egui::StrokeKind::Inside);
    let ink = if on { TEXT } else { TEXT.gamma_multiply(0.92) };
    let glyph = if on { color } else { MUTED };
    let g = painter.layout_no_wrap(name.to_string(), medium(12.0), ink);
    let key = painter.layout_no_wrap(key.to_string(), regular(11.0), if on { TEXT } else { FAINT });
    let (icon_w, key_w) = (19.0, if key.size().x > 0.0 { key.size().x + 7.0 } else { 0.0 });
    // Selon la place : icône, nom et touche ; icône et nom ; nom seul ; icône seule.
    let room = rect.width() - 12.0;
    let (with_icon, with_name, with_key) = match g.size().x {
        n if icon_w + n + key_w <= room => (true, true, true),
        n if icon_w + n <= room => (true, true, false),
        n if n <= room => (false, true, false),
        _ => (true, false, false),
    };
    let total = if with_icon { if with_name { icon_w } else { 14.0 } } else { 0.0 }
        + if with_name { g.size().x } else { 0.0 }
        + if with_key { key_w } else { 0.0 };
    let mut x = rect.center().x - total / 2.0;
    let y = rect.center().y;
    if with_icon {
        icons::paint(painter, Rect::from_center_size(pos2(x + 7.0, y), vec2(14.0, 14.0)), icon, glyph);
        x += icon_w;
    }
    if with_name {
        let w = g.size().x;
        painter.galley(pos2(x, y - g.size().y / 2.0), g, ink);
        x += w + 7.0;
    }
    if with_key {
        painter.galley(pos2(x, y - key.size().y / 2.0), key, FAINT);
    }
    response
}

/// Une ligne du menu des pages : l'icône, et le libellé si la place le permet (sinon en infobulle).
/// Vrai si elle est cliquée.
fn menu_row(ui: &mut Ui, selected: bool, (name, icon): (&str, Icon), (labels, height): (bool, f32), tip: &str) -> bool {
    let (rect, r) = widgets::list_row(ui, selected, height, name);
    let center = if labels { pos2(rect.min.x + 19.0, rect.center().y) } else { rect.center() };
    let glyph = Rect::from_center_size(center, vec2(15.0, 15.0));
    icons::paint(ui.painter(), glyph, icon, if selected { ACCENT } else { MUTED });
    if labels {
        widgets::paint_text(
            ui,
            pos2(rect.min.x + 36.0, rect.center().y),
            Align2::LEFT_CENTER,
            name,
            if selected { semibold(12.5) } else { regular(12.5) },
            if selected { TEXT } else { TEXT.gamma_multiply(0.82) },
            rect.width() - 44.0,
        );
    }
    r.on_hover_text(tip).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_that_the_screen_already_shows_are_not_repeated() {
        for quiet in ["Au direct", "Texte masqué", "Écran noir", "« Nuit » dans l'Aperçu", "Projection fermée"] {
            assert!(already_seen(quiet), "{quiet}");
        }
        for said in ["Réglages enregistrés", "Jean 3:99 n'existe pas", "Cantique supprimé"] {
            assert!(!already_seen(said), "{said}");
        }
        assert!(is_failure("Export impossible : accès refusé") && is_failure("Jean 3:99 n'existe pas."));
        assert!(!is_failure("Sauvegarde faite"));
    }

    #[test]
    fn the_columns_fit_every_window() {
        for (w, h) in
            [(1920.0, 1080.0), (1600.0, 940.0), (1366.0, 728.0), (960.0, 1000.0), (768.0, 820.0), (640.0, 480.0)]
        {
            let s = Shell::of(vec2(w, h));
            let library = w - s.rail - s.monitors - 2.0;
            assert!(library >= 320.0, "{w} × {h} : la bibliothèque garde {library}");
            assert!(s.monitors >= 240.0);
        }
    }

    #[test]
    fn keys_are_named_like_a_french_keyboard() {
        assert_eq!(french_key("Ctrl+Shift+W"), "Ctrl+Maj+W");
        assert_eq!(french_key("PgDown"), "Page suiv.");
    }
}
