//! La page « Réglages » : la projection (texte, fond, transitions, écran), le découpage des slides,
//! l'habillage (style, police, taille, alignement et couleurs des sous-titres et du plein cadre des
//! sorties Web, NDI et HDMI), la diffusion (couleur de clé HDMI), les raccourcis, le mode PC modeste et l'entretien
//! (sauvegardes, contrôle avant culte). Les réglages sont ceux du `settings.json` de la bêta, écrits
//! avec les mêmes règles que la 2.x (écriture d'un coup, copie `.bak`).

use std::collections::HashMap;

use egui::{Align2, Color32, CornerRadius, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use po_design::church::{ChurchProfile, ChurchScreen};
use po_design::full_frame::FullFrame;
use po_design::graphics::{SubtitleLook, SubtitleStyle};
use po_design::library::DesignBody;
use po_design::tuning::{Tuning, Tunings};
use po_design::{Align, BandPosition, IdentificationStyle, Rgba, VerticalPosition, parse_color};
use po_settings::Settings;
use serde_json::{Map, Value, json};

use crate::designs::PreviewBody;
use crate::icons::Icon;
use crate::maintenance::{Check, Level};
use crate::shortcuts::ACTIONS;
use crate::theme::*;
use crate::widgets::{self, Tone};

/// Ce que la page demande à la régie.
#[derive(Debug, Clone)]
pub enum SettingsAction {
    Save(Box<Settings>),
    Backup,
    Preflight,
    OpenFolder(std::path::PathBuf),
    /// Préparer la restauration d'une sauvegarde (appliquée au prochain démarrage).
    Restore(RestoreChoice),
    /// Renoncer à la restauration préparée.
    CancelRestore,
    /// Fermer Project-On (pour que la restauration se fasse).
    Quit,
    /// Projeter un écran de l'église avec ce profil (celui de l'aperçu, même pas encore enregistré).
    ProjectChurch(ChurchScreen, Box<ChurchProfile>),
    /// Retirer l'écran de l'église : le direct d'avant revient.
    ReturnLive,
    /// Projeter les photos de l'église en diaporama.
    ShowPhotos(Vec<String>),
    /// Relire la liste des scènes d'OBS.
    ObsRefresh,
    /// Créer la source « Project-On » dans cette scène d'OBS.
    ObsCreateSource(String),
    /// Rechercher une mise à jour.
    UpdateCheck,
    /// Télécharger la mise à jour trouvée.
    UpdateDownload,
    /// Lancer l'installateur téléchargé (Project-On se ferme).
    UpdateInstall,
    /// Ouvrir la page de la version (bêta).
    UpdatePage,
}

/// Où en est la mise à jour, pour la page Réglages.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UpdateView {
    pub busy: bool,
    pub status: String,
    /// Une version plus récente trouvée.
    pub available: Option<crate::updater::UpdateInfo>,
    /// L'installateur téléchargé, prêt à lancer.
    pub ready: Option<std::path::PathBuf>,
}

/// Ce qu'on restaure : une sauvegarde de la 3.0, ou une archive complète de la 2.8.
#[derive(Debug, Clone, PartialEq)]
pub enum RestoreChoice {
    Backup(std::path::PathBuf),
    Archive(std::path::PathBuf),
}

impl RestoreChoice {
    pub fn label(&self) -> String {
        let name = |p: &std::path::Path| p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        match self {
            RestoreChoice::Backup(dir) => format!("la sauvegarde du {}", name(dir)),
            RestoreChoice::Archive(file) => format!("l'archive « {} »", name(file)),
        }
    }
}

/// Les réglages propres à la 3.0, rangés à part dans `settings.json` (la 2.x les ignore).
pub const SECTION_3: &str = "refonte_3";

/// Le mode PC modeste : sans transitions ni aperçus de designs.
pub fn low_power(settings: &Settings) -> bool {
    settings.other.get(SECTION_3).and_then(|s| s.get("low_power")).and_then(Value::as_bool).unwrap_or(false)
}

/// L'échelle de l'interface (1 : la taille normale), pour une vue fatiguée ou un écran lointain.
pub fn interface_scale(settings: &Settings) -> f32 {
    let scale = settings.other.get(SECTION_3).and_then(|s| s.get("interface_scale")).and_then(Value::as_f64);
    scale.unwrap_or(1.0).clamp(0.8, 1.6) as f32
}

/// Le style de l'identification de Branham choisi.
pub fn identification_style(settings: &Settings) -> IdentificationStyle {
    match settings.other.get(SECTION_3).and_then(|s| s.get("identification")).and_then(Value::as_str) {
        Some("minimal") => IdentificationStyle::Minimal,
        Some("band") => IdentificationStyle::Band,
        Some("transparent") => IdentificationStyle::Transparent,
        _ => IdentificationStyle::Elegant,
    }
}

pub(crate) fn set_3(settings: &mut Settings, key: &str, value: Value) {
    let section = settings.other.entry(SECTION_3.to_string()).or_insert_with(|| Value::Object(Map::new()));
    if !section.is_object() {
        *section = Value::Object(Map::new());
    }
    if let Some(map) = section.as_object_mut() {
        map.insert(key.into(), value);
    }
}

/// Les rubriques de la page Réglages (menu de gauche).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Tab {
    #[default]
    Projection,
    Slides,
    Dressing,
    Church,
    Outputs,
    Obs,
    Shortcuts,
    Maintenance,
    General,
}

impl Tab {
    pub const ALL: [Tab; 9] = [
        Tab::Projection,
        Tab::Slides,
        Tab::Dressing,
        Tab::Church,
        Tab::Outputs,
        Tab::Obs,
        Tab::Shortcuts,
        Tab::Maintenance,
        Tab::General,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Projection => "Projection",
            Tab::Slides => "Slides",
            Tab::Dressing => "Habillage",
            Tab::Church => "Église",
            Tab::Outputs => "Sorties HDMI",
            Tab::Obs => "OBS",
            Tab::Shortcuts => "Raccourcis",
            Tab::Maintenance => "Entretien",
            Tab::General => "Général",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Tab::Projection => "le texte, le fond, les transitions et l'écran de la salle",
            Tab::Slides => "le découpage des longs textes et des strophes",
            Tab::Dressing => "le style, la police et les couleurs des sous-titres et du plein cadre (Web, NDI, HDMI)",
            Tab::Church => "le logo, les réseaux, les contacts, et les projeter",
            Tab::Outputs => "la couleur de clé, la taille et la position du texte",
            Tab::Obs => "la scène suit le direct et le masquage",
            Tab::Shortcuts => "les touches de la régie",
            Tab::Maintenance => "les sauvegardes, la restauration et le contrôle avant culte",
            Tab::General => "la taille de l'interface, le PC modeste, la mise à jour",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Tab::Projection => Icon::Monitor,
            Tab::Slides => Icon::Presentation,
            Tab::Dressing => Icon::SwatchBook,
            Tab::Church => Icon::Church,
            Tab::Outputs => Icon::Cast,
            Tab::Obs => Icon::ListVideo,
            Tab::Shortcuts => Icon::Play,
            Tab::Maintenance => Icon::Refresh,
            Tab::General => Icon::Settings,
        }
    }
}

/// Le design choisi pour les sous-titres (nom et style) : la rubrique Habillage part de lui.
#[derive(Debug, Clone)]
pub struct Dressing {
    pub subtitles: (String, SubtitleStyle),
}

/// L'aperçu de la projection, puis celui des sous-titres.
const PREVIEW_ROOM: &str = "reglages";
const PREVIEW_SUBTITLES: &str = "habillage-sous-titres";
const PREVIEW_CHURCH: &str = "eglise-salle";
const PREVIEW_CHURCH_OUTPUT: &str = "eglise-sorties";
const PREVIEW_FULL: &str = "habillage-plein-cadre";

/// La page : un brouillon des réglages, enregistré d'un clic.
#[derive(Default)]
pub struct SettingsView {
    pub draft: Option<Settings>,
    pub checks: Vec<Check>,
    pub backups: Vec<crate::maintenance::Backup>,
    /// La restauration à confirmer.
    pub confirm_restore: Option<RestoreChoice>,
    /// La restauration préparée, faite au prochain démarrage.
    pub pending_restore: Option<String>,
    /// La restauration en cours de préparation (une archive avec ses médias peut être longue).
    pub preparing: bool,
    pub families: Vec<String>,
    pub screens: Vec<String>,
    /// La galerie des photos de l'église (et les vignettes de toutes les images de la page).
    pub gallery: crate::gallery::Gallery,
    /// L'écran de l'église montré dans l'aperçu, et celui qui est au direct (donné par la régie).
    pub church_screen: ChurchScreen,
    pub church_live: Option<ChurchScreen>,
    /// Le pilotage d'OBS : état, scènes, dernier message.
    pub obs: (crate::obs::ObsState, Vec<String>, String),
    /// La scène où créer la source « Project-On ».
    pub obs_source_scene: String,
    /// La mise à jour de l'application.
    pub update: UpdateView,
    /// La rubrique affichée.
    pub tab: Tab,
    /// Le dossier des polices (`assets/fonts`) : l'aperçu en a besoin, et les fonds fournis sont
    /// à côté (`assets/backgrounds`).
    pub fonts_dir: Option<std::path::PathBuf>,
    /// Les designs choisis pour l'habillage (donnés par la régie).
    pub dressing: Option<Dressing>,
    preview: Option<crate::designs::Previews>,
    /// La dernière demande faite au fil des aperçus, et l'empreinte de chaque aperçu reçu.
    preview_sent: Vec<(String, String)>,
    preview_have: HashMap<String, String>,
    preview_textures: HashMap<String, egui::TextureHandle>,
    backgrounds: Option<Vec<String>>,
}

/// La largeur du menu des rubriques (avec les libellés, puis les icônes seules).
const NAV_WIDTH: f32 = 156.0;
const NAV_ICONS: f32 = 40.0;

fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    // Une page étroite (fenêtre en moitié d'écran) : le libellé au-dessus de son contrôle.
    if ui.available_width() < 400.0 {
        ui.add(egui::Label::new(RichText::new(label).font(regular(12.0)).color(MUTED)).wrap());
        ui.horizontal_wrapped(add);
        ui.add_space(6.0);
        return;
    }
    let width = (ui.available_width() * 0.36).clamp(130.0, 220.0);
    ui.horizontal(|ui| {
        // Le libellé, aligné à gauche dans sa colonne.
        ui.allocate_ui_with_layout(
            vec2(width, 24.0),
            egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true),
            |ui| {
                ui.set_min_width(width);
                ui.add(egui::Label::new(RichText::new(label).font(regular(12.0)).color(MUTED)).wrap());
            },
        );
        add(ui);
    });
    ui.add_space(3.0);
}

/// Un groupe de réglages : une carte avec son titre et une phrase d'explication.
fn group(ui: &mut Ui, title: &str, note: &str, add: impl FnOnce(&mut Ui)) {
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).font(semibold(14.0)).color(TEXT));
        if !note.is_empty() {
            ui.label(RichText::new(note).font(regular(11.5)).color(FAINT));
        }
        ui.add_space(8.0);
        add(ui);
    });
    ui.add_space(10.0);
}

/// Le menu des rubriques ; `labels` faux : les icônes seules (page étroite), le nom en infobulle.
fn nav(ui: &mut Ui, tab: &mut Tab, labels: bool) {
    for t in Tab::ALL {
        let selected = *tab == t;
        let (rect, r) = widgets::list_row(ui, selected, 32.0, &format!("Réglages · {}", t.label()));
        ui.add_space(2.0);
        let center = if labels { pos2(rect.min.x + 18.0, rect.center().y) } else { rect.center() };
        crate::icons::paint(
            ui.painter(),
            Rect::from_center_size(center, vec2(15.0, 15.0)),
            t.icon(),
            if selected { ACCENT } else { MUTED },
        );
        if labels {
            widgets::paint_text(
                ui,
                pos2(rect.min.x + 34.0, rect.center().y),
                Align2::LEFT_CENTER,
                t.label(),
                medium(12.5),
                if selected { TEXT } else { MUTED },
                rect.width() - 42.0,
            );
        }
        let tip = format!("{} : {}", t.label(), t.hint());
        if r.on_hover_text(tip).clicked() {
            *tab = t;
        }
    }
}

/// Le nom lisible d'un fond fourni : « bg-photo-croix-aube_16x9.png » → « Croix aube ».
fn background_name(path: &str) -> String {
    let stem = std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let stem = stem.strip_prefix("bg-").unwrap_or(&stem);
    let stem = stem.split('_').next().unwrap_or(stem);
    let stem = stem.strip_prefix("photo-").or_else(|| stem.strip_prefix("symbole-")).unwrap_or(stem);
    let words = stem.replace('-', " ");
    let mut chars = words.chars();
    chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}

fn same_file(a: &str, b: &str) -> bool {
    let norm = |p: &str| p.trim().replace('/', "\\").to_lowercase();
    !a.trim().is_empty() && norm(a) == norm(b)
}

/// Les fonds fournis : une liste (une ligne par fond, sa vignette à gauche) ; un clic choisit le
/// fond. Rend vrai au choix.
fn backgrounds_grid(
    ui: &mut Ui,
    gallery: &mut crate::gallery::Gallery,
    backgrounds: &[String],
    value: &mut String,
) -> bool {
    if backgrounds.is_empty() {
        return false;
    }
    gallery.prefetch(ui.ctx(), backgrounds, false);
    let mut picked = false;
    let thumb = vec2(64.0, 36.0);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for path in backgrounds {
            let name = background_name(path);
            let selected = same_file(value, path);
            let (rect, r) = widgets::list_row(ui, selected, thumb.y + 8.0, &format!("Fond : {name}"));
            let painter = ui.painter();
            let image = Rect::from_min_size(pos2(rect.min.x + 10.0, rect.min.y + 4.0), thumb);
            match gallery.thumb(ui.ctx(), path, false) {
                crate::gallery::Thumb::Ready(texture) => {
                    widgets::paint_image_rounded(painter, image, texture.id(), CornerRadius::ZERO)
                }
                _ => {
                    painter.rect_filled(image, CornerRadius::ZERO, WELL);
                }
            }
            painter.rect_stroke(image, CornerRadius::ZERO, Stroke::new(1.0, BORDER), egui::StrokeKind::Outside);
            widgets::paint_text(
                ui,
                pos2(image.max.x + 12.0, rect.center().y),
                Align2::LEFT_CENTER,
                &name,
                if selected { semibold(12.0) } else { regular(12.0) },
                if selected { TEXT } else { MUTED },
                (rect.max.x - image.max.x - 50.0).max(20.0),
            );
            if selected {
                let check = Rect::from_center_size(pos2(rect.max.x - 18.0, rect.center().y), vec2(14.0, 14.0));
                crate::icons::paint(ui.painter(), check, Icon::Check, ACCENT);
            }
            if r.on_hover_text(&name).clicked() {
                *value = path.clone();
                picked = true;
            }
        }
    });
    picked
}

/// Une image choisie par l'opérateur : sa vignette, son nom, « Choisir… » et « Retirer ».
/// `fit` : l'image entière (logo, portrait), sinon recadrée au 16:9 (fond).
fn image_field(ui: &mut Ui, gallery: &mut crate::gallery::Gallery, label: &str, value: &mut String, fit: bool) -> bool {
    let mut changed = false;
    row(ui, label, |ui| {
        let size = if fit { vec2(72.0, 72.0) } else { vec2(128.0, 72.0) };
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let path = value.trim().to_string();
        let thumb = (!path.is_empty()).then(|| gallery.thumb(ui.ctx(), &path, fit));
        let painter = ui.painter();
        let radius = CornerRadius::same(crate::theme::RADIUS);
        painter.rect(rect, radius, WELL, Stroke::new(1.0, BORDER), egui::StrokeKind::Inside);
        let missing = matches!(thumb, Some(crate::gallery::Thumb::Failed));
        match &thumb {
            None => crate::icons::paint(
                painter,
                Rect::from_center_size(rect.center(), vec2(22.0, 22.0)),
                Icon::Image,
                FAINT,
            ),
            Some(crate::gallery::Thumb::Ready(texture)) => {
                if fit {
                    let inner = widgets::fit_in(rect.shrink(5.0), texture.size_vec2());
                    widgets::paint_image_rounded(painter, inner, texture.id(), CornerRadius::same(4));
                } else {
                    widgets::paint_image_rounded(painter, rect.shrink(1.0), texture.id(), radius);
                }
            }
            Some(crate::gallery::Thumb::Loading) => {
                painter.text(rect.center(), Align2::CENTER_CENTER, "…", regular(14.0), FAINT);
            }
            Some(crate::gallery::Thumb::Failed) => {
                crate::icons::paint(
                    painter,
                    Rect::from_center_size(rect.center(), vec2(22.0, 22.0)),
                    Icon::Alert,
                    WARN,
                );
            }
        }
        ui.add_space(10.0);
        ui.vertical(|ui| {
            let file = std::path::Path::new(&path);
            let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if path.is_empty() {
                ui.label(RichText::new("Aucune image").font(medium(12.5)).color(FAINT));
            } else {
                ui.add(egui::Label::new(RichText::new(&name).font(semibold(12.5)).color(TEXT)).truncate());
                let detail = if missing {
                    RichText::new("Fichier introuvable ou illisible").font(regular(11.0)).color(WARN)
                } else {
                    let folder = file.parent().map(|p| p.display().to_string()).unwrap_or_default();
                    RichText::new(folder).font(regular(11.0)).color(FAINT)
                };
                ui.add(egui::Label::new(detail).truncate()).on_hover_text(&path);
            }
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                let choose =
                    widgets::button_at(ui, widgets::Size::Small, Some(Icon::Image), "Choisir…", Tone::Secondary, true)
                        .on_hover_text(format!("Choisir : {label}"));
                if choose.clicked()
                    && let Some(file) = rfd::FileDialog::new()
                        .set_title(label)
                        .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"])
                        .pick_file()
                {
                    *value = file.to_string_lossy().to_string();
                    changed = true;
                }
                if !path.is_empty()
                    && widgets::button_at(ui, widgets::Size::Small, None, "Retirer", Tone::Danger, true).clicked()
                {
                    value.clear();
                    changed = true;
                }
            });
        });
    });
    changed
}

fn color(ui: &mut Ui, value: &mut String) {
    let c = parse_color(value);
    let mut c32 = Color32::from_rgba_unmultiplied(c.0[0], c.0[1], c.0[2], c.0[3]);
    if egui::color_picker::color_edit_button_srgba(ui, &mut c32, egui::color_picker::Alpha::OnlyBlend).changed() {
        let [r, g, b, a] = c32.to_srgba_unmultiplied();
        *value = if a == 255 {
            format!("#{r:02x}{g:02x}{b:02x}")
        } else {
            format!("rgba({r}, {g}, {b}, {:.2})", f32::from(a) / 255.0)
        };
    }
    ui.label(RichText::new(value.as_str()).font(regular(11.5)).color(FAINT));
}

fn choice(ui: &mut Ui, id: &str, value: &mut String, options: &[(&str, &str)]) {
    let shown = options.iter().find(|(v, _)| *v == value.as_str()).map_or(value.clone(), |(_, l)| (*l).to_string());
    egui::ComboBox::from_id_salt(id).selected_text(shown).width(220.0).show_ui(ui, |ui| {
        for (v, l) in options {
            if ui.selectable_label(value == v, *l).clicked() {
                *value = (*v).to_string();
            }
        }
    });
}

impl SettingsView {
    /// Restaurer : une sauvegarde de la liste, ou une archive de la 2.8 ; confirmation, puis
    /// application au prochain démarrage.
    fn restore_ui(
        ui: &mut Ui,
        backups: &[crate::maintenance::Backup],
        confirm_restore: &mut Option<RestoreChoice>,
        pending_restore: Option<&str>,
        preparing: bool,
        actions: &mut Vec<SettingsAction>,
    ) {
        ui.add_space(6.0);
        if preparing {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Vérification de la sauvegarde…").font(regular(12.0)).color(MUTED));
            });
            return;
        }
        if let Some(label) = pending_restore {
            widgets::card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(format!("Restauration prête : {label}")).font(semibold(13.0)).color(WARN));
                ui.label(
                    RichText::new(
                        "Elle se fera au prochain démarrage de Project-On : la base et les réglages actuels seront d'abord sauvegardés, puis remplacés.",
                    )
                    .font(regular(12.0))
                    .color(MUTED),
                );
                ui.horizontal(|ui| {
                    if widgets::button(ui, None, "Fermer Project-On maintenant", Tone::Primary(WARN)).clicked() {
                        actions.push(SettingsAction::Quit);
                    }
                    if widgets::button(ui, None, "Annuler la restauration", Tone::Secondary).clicked() {
                        actions.push(SettingsAction::CancelRestore);
                    }
                });
            });
            return;
        }
        if let Some(choice) = confirm_restore.clone() {
            widgets::card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(format!("Restaurer {} ?", choice.label())).font(semibold(13.0)).color(TEXT));
                ui.label(
                    RichText::new(
                        "Les playlists, cantiques et réglages reviendront à leur état de cette sauvegarde. Rien ne change avant le prochain démarrage, et la base actuelle sera sauvegardée d'abord : la restauration peut être défaite.",
                    )
                    .font(regular(12.0))
                    .color(MUTED),
                );
                ui.horizontal(|ui| {
                    if widgets::button(ui, None, "Préparer la restauration", Tone::Primary(WARN)).clicked() {
                        actions.push(SettingsAction::Restore(choice.clone()));
                        *confirm_restore = None;
                    }
                    if widgets::button(ui, None, "Annuler", Tone::Secondary).clicked() {
                        *confirm_restore = None;
                    }
                });
            });
            return;
        }
        egui::CollapsingHeader::new(RichText::new("Restaurer une sauvegarde").font(medium(12.5)).color(TEXT))
            .id_salt("restaurer")
            .show(ui, |ui| {
                for b in backups {
                    let name = b.dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [300.0, 22.0],
                            egui::Label::new(
                                RichText::new(format!("{name} · {} Mo", b.bytes / 1_000_000))
                                    .font(regular(12.0))
                                    .color(MUTED),
                            ),
                        );
                        if widgets::button(ui, None, "Restaurer…", Tone::Secondary)
                            .on_hover_text(format!("Restaurer la sauvegarde du {name}"))
                            .clicked()
                        {
                            *confirm_restore = Some(RestoreChoice::Backup(b.dir.clone()));
                        }
                    });
                }
                if widgets::button(ui, None, "Restaurer une archive de la 2.8…", Tone::Secondary)
                    .on_hover_text("Une « sauvegarde complète » de la 2.8 (fichier .zip : base, médias, réglages)")
                    .clicked()
                    && let Some(file) = rfd::FileDialog::new()
                        .set_title("Archive Project-On à restaurer")
                        .add_filter("Archive Project-On", &["zip"])
                        .pick_file()
                {
                    *confirm_restore = Some(RestoreChoice::Archive(file));
                }
            });
    }

    /// Les aperçus voulus (rendus dans un fil à part, comme les designs) : seuls ceux qui manquent
    /// ou ont changé sont demandés. Le fil ne garde que la dernière demande : elle reprend donc
    /// tous les aperçus encore attendus.
    fn want_previews(&mut self, ctx: &egui::Context, bodies: Vec<(&str, PreviewBody)>) {
        if self.preview.is_none() {
            let Some(dir) = self.fonts_dir.clone() else { return };
            let wake = ctx.clone();
            self.preview = crate::designs::Previews::start(dir, move || wake.request_repaint());
        }
        let Some(previews) = &self.preview else { return };
        let missing: Vec<crate::designs::PreviewJob> = bodies
            .into_iter()
            .map(|(id, body)| (id.to_string(), serde_json::to_string(&body).unwrap_or_default(), body))
            .filter(|(id, key, _)| self.preview_have.get(id) != Some(key))
            .collect();
        let wanted: Vec<(String, String)> = missing.iter().map(|(id, key, _)| (id.clone(), key.clone())).collect();
        if !missing.is_empty() && wanted != self.preview_sent {
            self.preview_sent = wanted;
            let _ = previews.jobs.send((missing, crate::designs::sample_slide()));
        }
        while let Ok((id, key, pixels)) = previews.done.try_recv() {
            let [w, h] = match id.as_str() {
                PREVIEW_CHURCH | PREVIEW_CHURCH_OUTPUT => crate::designs::CHURCH_PREVIEW_SIZE,
                _ => crate::designs::PREVIEW_SIZE,
            };
            if pixels.len() != (w * h * 4) as usize {
                continue;
            }
            let image = egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], &pixels);
            match self.preview_textures.get_mut(&id) {
                Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
                None => {
                    let texture = ctx.load_texture(format!("apercu-{id}"), image, egui::TextureOptions::LINEAR);
                    self.preview_textures.insert(id.clone(), texture);
                }
            }
            self.preview_have.insert(id, key);
        }
    }

    /// L'aperçu de la projection avec le brouillon.
    fn refresh_preview(&mut self, ctx: &egui::Context, current: &Settings) {
        let settings = self.draft.as_ref().unwrap_or(current);
        let mut design = po_design::RoomDesign::from_projection(&settings.projection);
        design.identification.style = identification_style(settings);
        self.want_previews(ctx, vec![(PREVIEW_ROOM, PreviewBody::Design(DesignBody::Room(design)))]);
    }

    /// Les aperçus des sous-titres et du plein cadre avec le brouillon.
    fn refresh_dressing_previews(&mut self, ctx: &egui::Context, current: &Settings) {
        let Some(base) = self.dressing.clone() else { return };
        let settings = self.draft.as_ref().unwrap_or(current);
        let section = settings.other.get(SECTION_3);
        let subtitles = Tunings::from_section(section).subtitles.apply_subtitles(&base.subtitles.1);
        let full = FullFrame::from_section(section);
        self.want_previews(
            ctx,
            vec![
                (PREVIEW_SUBTITLES, PreviewBody::Design(DesignBody::Subtitles(subtitles))),
                (PREVIEW_FULL, PreviewBody::FullFrame(full)),
            ],
        );
    }

    /// L'aperçu de l'écran de l'église choisi, avec le brouillon : dans la salle, et sur les sorties
    /// si l'église l'y montre.
    fn refresh_church_preview(&mut self, ctx: &egui::Context, current: &Settings) {
        let settings = self.draft.as_ref().unwrap_or(current);
        let church = settings.other.get("church").cloned().unwrap_or(Value::Null);
        let outputs = ChurchProfile::from_settings(Some(&church)).on_outputs;
        // Les sous-titres « Plein écran transparent » : l'écran de l'église est en plein écran aussi.
        let tuning = Tunings::from_section(settings.other.get(SECTION_3)).subtitles;
        let full = self
            .dressing
            .as_ref()
            .is_some_and(|d| tuning.apply_subtitles(&d.subtitles.1).look == SubtitleLook::FullScreen);
        let screen = self.church_screen.names().0;
        let body = |place| PreviewBody::Church(crate::designs::ChurchPreview { screen, church: church.clone(), place });
        let mut wanted = vec![(PREVIEW_CHURCH, body(crate::designs::ChurchPlace::Room))];
        if outputs {
            let place = if full { crate::designs::ChurchPlace::Panel } else { crate::designs::ChurchPlace::Strip };
            wanted.push((PREVIEW_CHURCH_OUTPUT, body(place)));
        }
        self.want_previews(ctx, wanted);
    }

    /// Les fonds fournis (16:9), à côté des polices : photos, puis symboles, puis couleurs.
    fn background_files(&mut self) -> Vec<String> {
        let fonts_dir = self.fonts_dir.clone();
        self.backgrounds
            .get_or_insert_with(|| {
                let dir = fonts_dir.as_ref().and_then(|f| f.parent()).map(|a| a.join("backgrounds"));
                let mut files: Vec<String> = dir
                    .and_then(|d| std::fs::read_dir(d).ok())
                    .into_iter()
                    .flatten()
                    .filter_map(Result::ok)
                    .map(|e| e.path())
                    .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with("_16x9.png")))
                    .map(|p| p.to_string_lossy().to_string())
                    .collect();
                let rank = |p: &String| {
                    let name = std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().to_string());
                    match name.as_deref() {
                        Some(n) if n.starts_with("bg-photo-") => 0,
                        Some(n) if n.starts_with("bg-symbole-") => 1,
                        _ => 2,
                    }
                };
                files.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.cmp(b)));
                files
            })
            .clone()
    }

    /// La page. `current` : les réglages en vigueur (le brouillon part d'eux).
    pub fn ui(&mut self, ui: &mut Ui, current: &Settings) -> Vec<SettingsAction> {
        let mut actions = Vec::new();
        let backgrounds = if self.tab == Tab::Projection {
            self.refresh_preview(ui.ctx(), current);
            self.background_files()
        } else {
            Vec::new()
        };
        if self.tab == Tab::Dressing {
            self.refresh_dressing_previews(ui.ctx(), current);
        }
        if self.tab == Tab::Church {
            self.refresh_church_preview(ui.ctx(), current);
        }
        let draft = self.draft.get_or_insert_with(|| current.clone());
        let families = self.families.clone();
        let screens = self.screens.clone();
        let changed = draft != current;

        // L'en-tête : le titre, et l'enregistrement toujours à portée de main.
        let narrow = ui.available_width() < 640.0;
        // La rubrique ouverte et ce qu'on y règle.
        let detail =
            if narrow { self.tab.label().to_string() } else { format!("{} : {}", self.tab.label(), self.tab.hint()) };
        page_header(ui, crate::app::Shell::INNER, "Réglages", &detail, |ui| {
            if widgets::button_at(
                ui,
                widgets::Size::Normal,
                Some(Icon::Check),
                "Enregistrer",
                Tone::Primary(ACCENT),
                changed,
            )
            .clicked()
            {
                actions.push(SettingsAction::Save(Box::new(draft.clone())));
            }
            if changed {
                if widgets::button_at(
                    ui,
                    widgets::Size::Normal,
                    None,
                    if narrow { "Annuler" } else { "Annuler les changements" },
                    Tone::Secondary,
                    true,
                )
                .clicked()
                {
                    *draft = current.clone();
                }
                if !narrow {
                    widgets::status_pill(ui, "Non enregistré", WARN);
                }
            }
        });

        let height = ui.available_height();
        let nav_w = if narrow { NAV_ICONS } else { NAV_WIDTH };
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(nav_w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(nav_w);
                nav(ui, &mut self.tab, !narrow);
            });
            ui.add_space(if narrow { 8.0 } else { 12.0 });
            let width = ui.available_width();
            ui.allocate_ui_with_layout(vec2(width, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                // Les deux sens : un contrôle trop large pour une page étroite reste atteignable.
                egui::ScrollArea::both().id_salt(("reglages", self.tab)).auto_shrink([false, false]).show(
                    ui,
                    |ui| {
                        ui.set_width(ui.available_width() - 12.0);
                        ui.add_space(4.0);
                        match self.tab {
                            Tab::Projection => projection_tab(
                                ui,
                                draft,
                                &families,
                                &screens,
                                self.preview_textures.get(PREVIEW_ROOM),
                                &backgrounds,
                                &mut self.gallery,
                            ),
                            Tab::Slides => slides_tab(ui, draft),
                            Tab::Dressing => {
                                dressing_tab(ui, draft, &families, self.dressing.as_ref(), &self.preview_textures)
                            }
                            Tab::Church => {
                                church_projection(
                                    ui,
                                    draft,
                                    &mut self.church_screen,
                                    self.church_live,
                                    &self.preview_textures,
                                    &mut actions,
                                );
                                church_profile(ui, draft, &families, &mut self.gallery, &mut actions);
                            }
                            Tab::Outputs => outputs_tab(ui, draft, &screens),
                            Tab::Obs => group(
                                ui,
                                "Pilotage d'OBS",
                                "Project-On change la scène d'OBS quand un slide passe au direct et quand le texte est masqué.",
                                |ui| obs_section(ui, draft, &self.obs, &mut self.obs_source_scene, &mut actions),
                            ),
                            Tab::Shortcuts => shortcuts_tab(ui, draft),
                            Tab::Maintenance => {
                                group(
                                    ui,
                                    "Sauvegardes",
                                    "Une copie de la base et des réglages ; une sauvegarde se restaure au prochain démarrage.",
                                    |ui| {
                                        ui.horizontal(|ui| {
                                            if widgets::button(ui, None, "Sauvegarder maintenant", Tone::Secondary)
                                                .clicked()
                                            {
                                                actions.push(SettingsAction::Backup);
                                            }
                                            if let Some(dir) = self.backups.first().and_then(|b| b.dir.parent())
                                                && widgets::button(ui, None, "Ouvrir le dossier", Tone::Secondary)
                                                    .clicked()
                                            {
                                                actions.push(SettingsAction::OpenFolder(dir.to_path_buf()));
                                            }
                                        });
                                        ui.add_space(4.0);
                                        match self.backups.first() {
                                            Some(b) => {
                                                let name = b
                                                    .dir
                                                    .file_name()
                                                    .map(|n| n.to_string_lossy().to_string())
                                                    .unwrap_or_default();
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{} sauvegarde(s) ; la dernière : {name} ({} Mo)",
                                                        self.backups.len(),
                                                        b.bytes / 1_000_000
                                                    ))
                                                    .font(regular(12.0))
                                                    .color(MUTED),
                                                );
                                            }
                                            None => {
                                                ui.label(
                                                    RichText::new("Aucune sauvegarde pour l'instant.")
                                                        .font(regular(12.0))
                                                        .color(WARN),
                                                );
                                            }
                                        }
                                        Self::restore_ui(
                                            ui,
                                            &self.backups,
                                            &mut self.confirm_restore,
                                            self.pending_restore.as_deref(),
                                            self.preparing,
                                            &mut actions,
                                        );
                                    },
                                );
                                group(
                                    ui,
                                    "Contrôle avant culte",
                                    "Écrans, base, sauvegarde, sorties : tout est vérifié en un clic.",
                                    |ui| {
                                        if widgets::button(ui, None, "Contrôle avant culte  Ctrl+Maj+D", Tone::Secondary)
                                            .clicked()
                                        {
                                            actions.push(SettingsAction::Preflight);
                                        }
                                        if !self.checks.is_empty() {
                                            ui.add_space(6.0);
                                            checks_list(ui, &self.checks);
                                        }
                                    },
                                );
                            }
                            Tab::General => general_tab(ui, draft, &self.update, &mut actions),
                        }
                        ui.add_space(24.0);
                    },
                );
            });
        });
        actions
    }
}

/// Un aperçu 16:9 (ou son attente), au plus `max_width` de large.
fn preview_image(ui: &mut Ui, preview: Option<&egui::TextureHandle>, max_width: f32) {
    let width = ui.available_width().min(max_width);
    let (rect, _) = ui.allocate_exact_size(vec2(width, width * 9.0 / 16.0), Sense::hover());
    let painter = ui.painter();
    let radius = CornerRadius::same(crate::theme::RADIUS);
    match preview {
        Some(texture) => widgets::paint_image_rounded(painter, rect, texture.id(), radius),
        None => {
            painter.rect_filled(rect, radius, WELL);
            painter.text(rect.center(), Align2::CENTER_CENTER, "Aperçu en préparation…", regular(12.0), FAINT);
        }
    }
    painter.rect_stroke(rect, radius, Stroke::new(1.0, BORDER_STRONG), egui::StrokeKind::Inside);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Background {
    Color,
    Gradient,
    Image,
}

/// Projection : l'aperçu, le texte, le fond, les transitions, l'identification de Branham.
fn projection_tab(
    ui: &mut Ui,
    draft: &mut Settings,
    families: &[String],
    screens: &[String],
    preview: Option<&egui::TextureHandle>,
    backgrounds: &[String],
    gallery: &mut crate::gallery::Gallery,
) {
    group(ui, "Aperçu", "Ce que verra l'assemblée avec ces réglages, avant même de les enregistrer.", |ui| {
        preview_image(ui, preview, 560.0);
    });

    let mut style = identification_style(draft);
    let p = &mut draft.projection;
    group(ui, "Le texte", "La police, la taille et les couleurs des paroles et de la référence.", |ui| {
        row(ui, "Police", |ui| {
            egui::ComboBox::from_id_salt("police").selected_text(p.font_family.as_str()).width(220.0).show_ui(
                ui,
                |ui| {
                    for f in families {
                        if ui.selectable_label(p.font_family == *f, f).clicked() {
                            p.font_family = f.clone();
                        }
                    }
                },
            );
        });
        row(ui, "Graisse", |ui| {
            choice(
                ui,
                "graisse",
                &mut p.font_weight,
                &[("normal", "Normale"), ("600", "Demi-grasse"), ("bold", "Grasse")],
            )
        });
        row(ui, "Taille du texte (px en 1080p)", |ui| {
            ui.add(egui::Slider::new(&mut p.text_size, 10..=320));
        });
        row(ui, "Taille minimale", |ui| {
            ui.add(egui::Slider::new(&mut p.min_text_size, 10..=200));
        });
        row(ui, "Capitales", |ui| {
            ui.checkbox(&mut p.uppercase, "Tout en capitales");
        });
        row(ui, "Couleur du texte", |ui| color(ui, &mut p.text_color));
        row(ui, "Ombre du texte", |ui| {
            ui.checkbox(&mut p.text_shadow, "Une ombre douce sous les lettres");
        });
        row(ui, "Alignement", |ui| {
            let mut align = match p.align.as_str() {
                "left" => 0,
                "right" => 2,
                _ => 1,
            };
            if widgets::segmented(ui, &mut align, &[(0, "À gauche"), (1, "Centré"), (2, "À droite")]) {
                p.align = ["left", "center", "right"][align].to_string();
            }
        });
        row(ui, "Référence", |ui| {
            ui.checkbox(&mut p.show_reference, "Afficher");
            let mut top = p.reference_position == "top";
            if widgets::segmented(ui, &mut top, &[(true, "En haut"), (false, "En bas")]) {
                p.reference_position = if top { "top" } else { "bottom" }.to_string();
            }
        });
        row(ui, "Couleur de la référence", |ui| color(ui, &mut p.ref_color));
    });

    group(ui, "Le fond", "Une couleur, un dégradé ou une image derrière le texte.", |ui| {
        let mut mode = if p.bg_mode == "image" {
            Background::Image
        } else if p.bg_gradient_enabled {
            Background::Gradient
        } else {
            Background::Color
        };
        row(ui, "Fond", |ui| {
            if widgets::segmented(
                ui,
                &mut mode,
                &[(Background::Color, "Couleur unie"), (Background::Gradient, "Dégradé"), (Background::Image, "Image")],
            ) {
                match mode {
                    Background::Color => {
                        p.bg_mode = "color".into();
                        p.bg_gradient_enabled = false;
                    }
                    Background::Gradient => {
                        p.bg_mode = "color".into();
                        p.bg_gradient_enabled = true;
                    }
                    Background::Image => p.bg_mode = "image".into(),
                }
            }
        });
        match mode {
            Background::Color => row(ui, "Couleur", |ui| color(ui, &mut p.bg_color)),
            Background::Gradient => {
                row(ui, "Première couleur", |ui| color(ui, &mut p.bg_color));
                row(ui, "Seconde couleur", |ui| color(ui, &mut p.bg_color_2));
            }
            Background::Image => {
                if !backgrounds.is_empty() {
                    ui.label(RichText::new("Fonds fournis avec Project-On").font(medium(12.5)).color(TEXT));
                    ui.add_space(6.0);
                    backgrounds_grid(ui, gallery, backgrounds, &mut p.bg_image);
                    ui.add_space(12.0);
                }
                image_field(ui, gallery, "Image choisie", &mut p.bg_image, false);
                row(ui, "Assombrir l'image", |ui| {
                    ui.add(egui::Slider::new(&mut p.background_dimmer, 0.0..=0.85));
                });
            }
        }
    });

    group(ui, "Transitions et écran", "Le passage d'un slide à l'autre, et l'écran de la salle.", |ui| {
        row(ui, "Transition", |ui| {
            ui.checkbox(&mut p.animation_enabled, "");
            choice(
                ui,
                "anim",
                &mut p.animation_type,
                &[
                    ("fade", "Fondu"),
                    ("slide", "Glissement"),
                    ("scale", "Zoom"),
                    ("blur", "Flou"),
                    ("reveal", "Balayage"),
                ],
            );
        });
        row(ui, "Durée", |ui| {
            ui.add(egui::Slider::new(&mut p.animation_duration, 0..=3000).suffix(" ms"));
        });
        row(ui, "Écran de la salle", |ui| {
            let mut options: Vec<(&str, &str)> = vec![("", "Automatique (le plus grand écran secondaire)")];
            options.extend(screens.iter().map(|s| (s.as_str(), s.as_str())));
            choice(ui, "ecran", &mut p.display_screen, &options);
        });
    });

    group(
        ui,
        "Identification de Branham",
        "Sur les prédications, l'Exposé des Sept Âges et les brochures (jamais sur les biographies).",
        |ui| {
            row(ui, "Style", |ui| {
                let options: Vec<(IdentificationStyle, &str)> =
                    IdentificationStyle::ALL.iter().map(|s| (*s, s.label())).collect();
                widgets::segmented(ui, &mut style, &options);
            });
        },
    );
    if style != identification_style(draft) {
        let key = match style {
            IdentificationStyle::Elegant => "elegant",
            IdentificationStyle::Minimal => "minimal",
            IdentificationStyle::Band => "band",
            IdentificationStyle::Transparent => "transparent",
        };
        set_3(draft, "identification", json!(key));
    }
    local_projection_group(ui, draft);
}

/// Réglages → Projection : l'écran de la salle, comme un diaporama PowerPoint.
fn local_projection_group(ui: &mut Ui, draft: &mut Settings) {
    use crate::projector::{Idle, KEY, LocalSettings};

    let before = LocalSettings::from_section(draft.other.get(SECTION_3));
    let mut local = before.clone();
    group(
        ui,
        "Écran de la salle",
        "La projection est toujours en plein écran, sans bord, comme un diaporama PowerPoint. Dans la \
         projection : B ou « . » écran noir, T masquer le texte, Début / Fin premier et dernier slide, un \
         numéro puis Entrée pour aller à ce slide, Échap pour revenir à la régie.",
        |ui| {
            row(ui, "Quand rien n'est au direct", |ui| {
                let options: Vec<(Idle, &str)> = Idle::ALL.iter().map(|i| (*i, i.label())).collect();
                egui::ComboBox::from_id_salt("ecran-repos").selected_text(local.idle.label()).width(240.0).show_ui(
                    ui,
                    |ui| {
                        for (idle, name) in &options {
                            if ui.selectable_label(local.idle == *idle, *name).clicked() {
                                local.idle = *idle;
                            }
                        }
                    },
                );
            });
            row(ui, "Zone de sécurité", |ui| {
                ui.add(egui::Slider::new(&mut local.safe_margin, 0.0..=10.0).step_by(0.5).suffix(" % des bords"))
                    .on_hover_text("Pour un vidéoprojecteur qui rogne les bords de l'image.");
            });
            row(ui, "Fondu au noir", |ui| {
                ui.add(egui::Slider::new(&mut local.fade_seconds, 0.0..=2.0).step_by(0.1).suffix(" s"))
                    .on_hover_text("À l'ouverture, à la fermeture et pour l'écran noir (0 : sans fondu).");
            });
            row(ui, "Veille de Windows", |ui| {
                ui.checkbox(&mut local.keep_awake, "Empêcher la veille et l'économiseur d'écran pendant la projection");
            });
            row(ui, "Rappel des touches", |ui| {
                ui.checkbox(&mut local.key_hint, "L'afficher 3 secondes à l'ouverture (un seul écran)");
            });
            if local != LocalSettings::default() && ui.button("Valeurs par défaut").clicked() {
                local = LocalSettings::default();
            }
        },
    );
    if local != before {
        set_3(draft, KEY, local.to_value());
    }
}

/// Une couleur avec son opacité : le nuancier, puis « #rrggbb · 80 % ».
fn rgba_alpha_edit(ui: &mut Ui, value: &mut Rgba) -> bool {
    let mut c32 = Color32::from_rgba_unmultiplied(value.0[0], value.0[1], value.0[2], value.0[3]);
    let changed =
        egui::color_picker::color_edit_button_srgba(ui, &mut c32, egui::color_picker::Alpha::OnlyBlend).changed();
    if changed {
        *value = Rgba(c32.to_srgba_unmultiplied());
    }
    let [r, g, b, a] = value.0;
    let text = if a == 255 {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        format!("#{r:02x}{g:02x}{b:02x} · {} %", (f32::from(a) / 2.55).round())
    };
    ui.label(RichText::new(text).font(regular(11.5)).color(FAINT));
    changed
}

/// Une police de la liste ; `same` : une première entrée (« Comme le titre ») qui laisse vide.
fn family_choice(ui: &mut Ui, id: &str, value: &mut String, families: &[String], same: Option<&str>) {
    let shown = match (value.trim().is_empty(), same) {
        (true, Some(label)) => label.to_string(),
        _ => value.clone(),
    };
    egui::ComboBox::from_id_salt(id).selected_text(shown).width(220.0).show_ui(ui, |ui| {
        if let Some(label) = same
            && ui.selectable_label(value.trim().is_empty(), label).clicked()
        {
            value.clear();
        }
        for f in families {
            if ui.selectable_label(value == f, f).clicked() {
                *value = f.clone();
            }
        }
    });
}

const WEIGHTS: [(u16, &str); 6] =
    [(300, "Fine"), (400, "Normale"), (500, "Moyenne"), (600, "Demi-grasse"), (700, "Grasse"), (800, "Extra-grasse")];

fn weight_choice(ui: &mut Ui, id: &str, value: &mut u16) {
    let shown = WEIGHTS.iter().find(|(w, _)| w == value).map_or_else(|| value.to_string(), |(_, l)| (*l).to_string());
    egui::ComboBox::from_id_salt(id).selected_text(shown).width(220.0).show_ui(ui, |ui| {
        for (w, l) in WEIGHTS {
            ui.selectable_value(value, w, l);
        }
    });
}

/// Habillage : les sous-titres, qui partent du design choisi dans la page Designs (« Personnaliser »
/// remplace son style, sa police, sa taille, son alignement et ses couleurs), puis le plein cadre.
fn dressing_tab(
    ui: &mut Ui,
    draft: &mut Settings,
    families: &[String],
    dressing: Option<&Dressing>,
    previews: &HashMap<String, egui::TextureHandle>,
) {
    let Some(base) = dressing else {
        ui.label(RichText::new("Le design choisi se charge…").font(regular(12.5)).color(MUTED));
        return;
    };
    let mut tunings = Tunings::from_section(draft.other.get(SECTION_3));
    let before = tunings.clone();
    group(
        ui,
        "Sous-titres",
        "L'écran Web, la source NDI et les sorties HDMI : tout le texte du slide, la référence en petit dessous.",
        |ui| {
            let preview = previews.get(PREVIEW_SUBTITLES);
            tuning_ui(ui, &mut tunings.subtitles, base, families, preview);
        },
    );
    if tunings != before {
        set_3(draft, po_design::tuning::KEY, tunings.to_value());
    }
    let mut full = FullFrame::from_section(draft.other.get(SECTION_3));
    let before = full.clone();
    group(
        ui,
        "Plein cadre à part",
        "Seulement pour montrer deux choses à la fois : des sous-titres sur une sortie, et le texte en grand sur une autre. Sinon, choisissez plus haut le modèle « Plein écran transparent ».",
        |ui| full_frame_ui(ui, &mut full, families, previews.get(PREVIEW_FULL)),
    );
    if full != before {
        set_3(draft, po_design::full_frame::KEY, full.to_value());
    }
}

/// Le plein cadre : ce que montre la source NDI, puis le texte, la référence et les marges.
fn full_frame_ui(ui: &mut Ui, f: &mut FullFrame, families: &[String], preview: Option<&egui::TextureHandle>) {
    preview_image(ui, preview, 480.0);
    ui.add_space(4.0);
    ui.add(
        egui::Label::new(
            RichText::new("En doré, à droite : la place de la caméra dans la scène « Cadre doré ».")
                .font(regular(11.5))
                .color(MUTED),
        )
        .wrap(),
    );
    ui.add_space(8.0);
    row(ui, "La source NDI montre", |ui| {
        widgets::segmented(ui, &mut f.ndi, &[(false, "Les sous-titres"), (true, "Le plein cadre")]);
    });
    row(ui, "Sur le Web", |ui| {
        ui.label(RichText::new("/ecran/plein-cadre (bouton « Web »)").font(regular(11.5)).color(FAINT));
    });
    ui.add_space(6.0);
    row(ui, "Police", |ui| family_choice(ui, "plein-cadre-police", &mut f.family, families, None));
    row(ui, "Graisse", |ui| weight_choice(ui, "plein-cadre-graisse", &mut f.weight));
    row(ui, "Taille la plus grande (px en 1080p)", |ui| {
        ui.add(egui::Slider::new(&mut f.size, 40.0..=240.0).integer())
            .on_hover_text("Un texte long rapetisse tout seul jusqu'à tenir dans le cadre");
    });
    row(ui, "Capitales", |ui| {
        ui.checkbox(&mut f.uppercase, "Tout en capitales");
    });
    row(ui, "Couleur du texte", |ui| {
        rgba_alpha_edit(ui, &mut f.color);
    });
    row(ui, "Interligne", |ui| {
        ui.add(egui::Slider::new(&mut f.line_height, 0.9..=2.0).step_by(0.05));
    });
    row(ui, "Ombre des lettres (flou, 0 : aucune)", |ui| {
        ui.add(egui::Slider::new(&mut f.shadow, 0.0..=40.0).integer());
    });
    row(ui, "Référence sous le texte", |ui| {
        ui.checkbox(&mut f.show_reference, "Afficher « Jean 3:16 », le cantique ou la prédication");
    });
    if f.show_reference {
        row(ui, "Taille de la référence", |ui| {
            ui.add(egui::Slider::new(&mut f.reference_size, 20.0..=120.0).integer());
        });
        row(ui, "Couleur de la référence", |ui| {
            rgba_alpha_edit(ui, &mut f.reference_color);
        });
    }
    row(ui, "Alignement", |ui| {
        widgets::segmented(
            ui,
            &mut f.align,
            &[(Align::Left, "À gauche"), (Align::Center, "Centré"), (Align::Right, "À droite")],
        );
    });
    row(ui, "Position", |ui| {
        widgets::segmented(
            ui,
            &mut f.position,
            &[
                (VerticalPosition::Top, "En haut"),
                (VerticalPosition::Center, "Au centre"),
                (VerticalPosition::Bottom, "En bas"),
            ],
        );
    });
    row(ui, "Marge à gauche et à droite (%)", |ui| {
        ui.add(egui::Slider::new(&mut f.margin_x, 2.0..=25.0).step_by(0.5));
    });
    if !f.clears_golden_camera() {
        ui.label(
            RichText::new("Sous 7 %, la caméra du « Cadre doré » peut cacher la fin des lignes du bas.")
                .font(regular(11.5))
                .color(WARN),
        );
    }
    row(ui, "Marge en haut et en bas (%)", |ui| {
        ui.add(egui::Slider::new(&mut f.margin_y, 2.0..=25.0).step_by(0.5));
    });
    row(ui, "Nouveau slide", |ui| {
        ui.checkbox(&mut f.fade, "Entrer en fondu");
    });
    ui.add_space(4.0);
    if widgets::button_at(ui, widgets::Size::Small, None, "Reprendre les valeurs d'origine", Tone::Secondary, true)
        .clicked()
    {
        *f = FullFrame { ndi: f.ndi, ..FullFrame::default() };
    }
}

/// Un habillage : son aperçu, « Personnaliser », puis la police, la taille, les couleurs et la place.
fn tuning_ui(
    ui: &mut Ui,
    tuning: &mut Tuning,
    base: &Dressing,
    families: &[String],
    preview: Option<&egui::TextureHandle>,
) {
    let id = |what: &str| format!("habillage-sous-titres-{what}");
    let (name, chosen) = &base.subtitles;
    // Le modèle se choisit directement, sans cocher « Personnaliser » d'abord ; un autre que celui
    // de la page Designs le remplace à l'enregistrement.
    let shown = if tuning.enabled { tuning.look } else { chosen.look };
    let (name, design) =
        if shown == chosen.look { (name.as_str(), chosen.clone()) } else { (shown.label(), SubtitleStyle::new(shown)) };
    preview_image(ui, preview, 480.0);
    ui.add_space(4.0);
    let note = if shown == chosen.look {
        format!("Design choisi : « {name} » (page Designs)")
    } else {
        format!("« {name} » remplacera « {} » à l'enregistrement", base.subtitles.0)
    };
    ui.add(egui::Label::new(RichText::new(note).font(regular(11.5)).color(MUTED)).wrap());
    ui.add_space(8.0);
    row(ui, "Modèle", |ui| {
        let list = egui::ComboBox::from_id_salt(id("style")).selected_text(shown.label()).width(220.0);
        let r = list.height(420.0).show_ui(ui, |ui| {
            for look in SubtitleLook::ALL {
                if ui.selectable_label(shown == look, look.label()).clicked() && shown != look {
                    if !tuning.enabled || *tuning == Tuning::of_subtitles(&design) {
                        // Rien de personnalisé : le modèle tel quel, comme dans la page Designs.
                        *tuning = Tuning::of_subtitles(&SubtitleStyle::new(look));
                    } else {
                        // La boîte, la référence, le contour, l'ombre et l'accent du nouveau modèle ;
                        // la police reste, la taille et la place aussi (sauf plein écran).
                        tuning.set_subtitle_look(look);
                    }
                }
            }
        });
        ui.ctx().accesskit_node_builder(r.response.id, |n| n.set_label("Modèle des sous-titres".to_string()));
    });
    if shown.full_screen() {
        let note = "Tout le texte du slide, en grand, sur fond transparent, sur toutes les sorties. Dans Pgraphics, posez sur le panneau de texte la source NDI « Project-On Diffusion » ou la page Web /ecran/sous-titres.";
        ui.add(egui::Label::new(RichText::new(note).font(regular(11.5)).color(MUTED)).wrap());
        ui.add_space(6.0);
    }
    row(ui, "Personnaliser", |ui| {
        let mut on = tuning.enabled;
        let r = ui.checkbox(&mut on, "Remplacer sa police, sa taille, sa place et ses couleurs");
        let label = "Personnaliser : Sous-titres".to_string();
        ui.ctx().accesskit_node_builder(r.id, |n| n.set_label(label));
        if r.changed() {
            // On part du design : rien ne bouge tant qu'on ne change pas une valeur.
            *tuning = if on { Tuning::of_subtitles(&design) } else { Tuning { enabled: false, ..tuning.clone() } };
        }
    });
    let mut t = if tuning.enabled { tuning.clone() } else { Tuning::of_subtitles(&design) };
    ui.add_enabled_ui(tuning.enabled, |ui| {
        row(ui, "Police", |ui| family_choice(ui, &id("police"), &mut t.family, families, None));
        row(ui, "Graisse", |ui| weight_choice(ui, &id("graisse"), &mut t.weight));
        let full = t.look.full_screen();
        let (label, range) = if full {
            ("Taille la plus grande (px en 1080p)", 40.0..=240.0)
        } else {
            ("Taille du texte (px en 1080p)", 20.0..=120.0)
        };
        row(ui, label, |ui| {
            ui.add(egui::Slider::new(&mut t.size, range).integer());
        });
        row(ui, "Capitales", |ui| {
            ui.checkbox(&mut t.uppercase, "Tout en capitales");
        });
        row(ui, "Couleur du texte", |ui| {
            rgba_alpha_edit(ui, &mut t.color);
        });
        let second = "de la référence";
        row(ui, &format!("Taille {second}"), |ui| {
            let range = if full { 20.0..=120.0 } else { 10.0..=90.0 };
            ui.add(egui::Slider::new(&mut t.second_size, range).integer());
        });
        row(ui, &format!("Couleur {second}"), |ui| {
            rgba_alpha_edit(ui, &mut t.second_color);
        });
        if t.look.has_box() {
            row(ui, "Couleur de la boîte", |ui| {
                let mut color = t.background.unwrap_or(Rgba::new(10, 14, 22, 175));
                if rgba_alpha_edit(ui, &mut color) {
                    t.background = Some(color);
                }
            });
        }
        row(ui, "Alignement", |ui| {
            widgets::segmented(
                ui,
                &mut t.align,
                &[(Align::Left, "À gauche"), (Align::Center, "Centré"), (Align::Right, "À droite")],
            );
        });
        row(ui, "Position", |ui| {
            widgets::segmented(
                ui,
                &mut t.position,
                &[
                    (BandPosition::Top, "En haut"),
                    (BandPosition::Center, "Au centre"),
                    (BandPosition::Bottom, "En bas"),
                ],
            );
        });
        fine_subtitle_settings(ui, &mut t, &design);
    });
    if tuning.enabled {
        if t != *tuning {
            *tuning = t;
        }
        ui.add_space(4.0);
        if widgets::button_at(ui, widgets::Size::Small, None, "Reprendre les valeurs du design", Tone::Secondary, true)
            .on_hover_text(format!("Les valeurs d'origine de « {name} »"))
            .clicked()
        {
            *tuning = Tuning::of_subtitles(&design);
        }
    } else {
        ui.label(
            RichText::new("Le design choisi dans la page Designs s'applique tel quel.")
                .font(regular(11.5))
                .color(FAINT),
        );
    }
}

/// Les réglages fins des sous-titres (place, lignes, lettres, contour, ombre, référence, accent,
/// entrée). Chaque valeur part de celle du design (`design`) tant qu'elle n'est pas réglée.
fn fine_subtitle_settings(ui: &mut Ui, t: &mut Tuning, design: &SubtitleStyle) {
    use po_design::AnimationKind;
    let full = t.look.full_screen();
    let f = &mut t.subtitle;
    let from = po_design::tuning::SubtitleTuning::of(design);
    ui.add_space(6.0);
    ui.label(RichText::new("PLACE ET LIGNES").font(semibold(10.5)).color(FAINT));
    row(ui, "Largeur utile (% de l'écran)", |ui| {
        let mut v = f.width.or(from.width).unwrap_or(80.0);
        // Plein écran : les bornes du cadre (2 à 25 % de marge de chaque côté).
        let range = if full { 50.0..=96.0 } else { 30.0..=100.0 };
        if ui.add(egui::Slider::new(&mut v, range).integer()).changed() {
            f.width = Some(v);
        }
    });
    row(ui, "Marge du bord (% de la hauteur)", |ui| {
        let mut v = f.margin.or(from.margin).unwrap_or(7.0);
        let range = if full { 2.0..=25.0 } else { 0.0..=25.0 };
        if ui.add(egui::Slider::new(&mut v, range).step_by(0.5)).changed() {
            f.margin = Some(v);
        }
    });
    if !full {
        row(ui, "Lignes à pleine taille", |ui| {
            let mut v = f.max_lines.or(from.max_lines).unwrap_or(2);
            if ui.add(egui::Slider::new(&mut v, 1..=3)).changed() {
                f.max_lines = Some(v);
            }
        });
    }
    row(ui, "Interligne", |ui| {
        let mut v = f.line_height.or(from.line_height).unwrap_or(1.25);
        if ui.add(egui::Slider::new(&mut v, 1.0..=2.0).step_by(0.05)).changed() {
            f.line_height = Some(v);
        }
    });
    row(ui, "Espacement des lettres (px)", |ui| {
        let mut v = f.letter_spacing.or(from.letter_spacing).unwrap_or(0.0);
        if ui.add(egui::Slider::new(&mut v, -4.0..=20.0).step_by(0.5)).changed() {
            f.letter_spacing = Some(v);
        }
    });
    ui.add_space(6.0);
    ui.label(RichText::new("LETTRES ET DÉTAILS").font(semibold(10.5)).color(FAINT));
    row(ui, "Contour des lettres (px, 0 : aucun)", |ui| {
        let mut v = f.outline.or(from.outline).unwrap_or(0.0);
        if ui.add(egui::Slider::new(&mut v, 0.0..=12.0).step_by(0.5)).changed() {
            f.outline = Some(v);
        }
    });
    row(ui, "Ombre des lettres (flou, 0 : aucune)", |ui| {
        let mut v = f.shadow.or(from.shadow).unwrap_or(0.0);
        if ui.add(egui::Slider::new(&mut v, 0.0..=40.0).integer()).changed() {
            f.shadow = Some(v);
        }
    });
    row(ui, "Référence sous le texte", |ui| {
        let mut v = f.show_reference.or(from.show_reference).unwrap_or(true);
        if ui.checkbox(&mut v, "Afficher « Jean 3:16 », le cantique ou la prédication").changed() {
            f.show_reference = Some(v);
        }
    });
    if !full {
        row(ui, "Accent (filet, liseré, étiquette, ruban)", |ui| {
            let current = f.accent.or(from.accent).flatten();
            let mut on = current.is_some();
            if ui.checkbox(&mut on, "").changed() {
                f.accent = Some(on.then_some(design.look.default_accent()));
            }
            if let Some(mut color) = current
                && rgba_alpha_edit(ui, &mut color)
            {
                f.accent = Some(Some(color));
            }
        });
    }
    ui.add_space(6.0);
    ui.label(RichText::new("ENTRÉE D'UN NOUVEAU SLIDE").font(semibold(10.5)).color(FAINT));
    row(ui, "Animation", |ui| {
        let mut v = f.entrance.or(from.entrance).unwrap_or(AnimationKind::None);
        let before = v;
        widgets::segmented(
            ui,
            &mut v,
            &[(AnimationKind::None, "Aucune"), (AnimationKind::Fade, "Fondu"), (AnimationKind::Slide, "Glissement")],
        );
        if v != before {
            f.entrance = Some(v);
        }
    });
    row(ui, "Durée de l'entrée (ms)", |ui| {
        let mut v = f.entrance_ms.or(from.entrance_ms).unwrap_or(400);
        if ui.add(egui::Slider::new(&mut v, 100..=2000).step_by(50.0)).changed() {
            f.entrance_ms = Some(v);
        }
    });
}

/// Slides : le découpage des longs textes et des strophes.
fn slides_tab(ui: &mut Ui, draft: &mut Settings) {
    let s = &mut draft.split;
    group(
        ui,
        "Découpage des slides",
        "Un long paragraphe est coupé en fin de phrase, en parties équilibrées ; une strophe longue aussi.",
        |ui| {
            row(ui, "Couper les longs textes", |ui| {
                ui.checkbox(&mut s.text_enabled, "");
                ui.add(egui::DragValue::new(&mut s.max_chars).range(80..=2000).suffix(" caractères"));
            });
            row(ui, "Cantiques", |ui| {
                ui.checkbox(&mut s.hymn_enabled, "Couper les strophes");
                ui.add(egui::DragValue::new(&mut s.hymn_max_lines).range(2..=12).suffix(" lignes"));
            });
            row(ui, "Refrain", |ui| {
                ui.checkbox(&mut s.hymn_repeat_chorus, "Répéter après chaque couplet");
            });
            row(ui, "Compteur « (2/5) »", |ui| {
                ui.checkbox(&mut s.show_part_counter, "Afficher la partie en cours");
            });
        },
    );
}

/// Sorties HDMI : la couleur de clé, la taille et la position du texte, le démarrage.
fn outputs_tab(ui: &mut Ui, draft: &mut Settings, screens: &[String]) {
    group(
        ui,
        "Sorties HDMI",
        "Le texte sur fond de clé chroma, pour un mélangeur (ATEM, Roland). Le design se choisit dans la page Designs : il sert au Web, à NDI et au HDMI.",
        |ui| {
            row(ui, "Couleur de clé", |ui| {
                choice(
                    ui,
                    "cle",
                    &mut draft.hdmi.key_color,
                    &[("green", "Vert"), ("magenta", "Magenta"), ("blue", "Bleu")],
                );
            });
            row(ui, "Marges 16:9 (letterbox)", |ui| {
                ui.checkbox(
                    &mut draft.hdmi.letterbox,
                    "Sur un écran qui n'est pas en 16:9, marges à la couleur de clé",
                );
            });
            row(ui, "Taille du texte", |ui| {
                ui.add(egui::Slider::new(&mut draft.hdmi.text_scale, 60..=180).suffix(" %"));
            });
            row(ui, "Décalage vertical", |ui| {
                ui.add(egui::Slider::new(&mut draft.hdmi.offset_y, -300..=300).suffix(" px (en 1080p)"));
            });
            row(ui, "Rouvrir au démarrage", |ui| {
                let shown = if draft.hdmi.enabled && draft.hdmi.screen != "auto" {
                    draft.hdmi.screen.clone()
                } else {
                    "Non".to_string()
                };
                egui::ComboBox::from_id_salt("hdmi-demarrage").selected_text(shown).width(220.0).show_ui(ui, |ui| {
                    if ui.selectable_label(!draft.hdmi.enabled, "Non").clicked() {
                        draft.hdmi.enabled = false;
                    }
                    for s in screens {
                        let on = draft.hdmi.enabled && draft.hdmi.screen == *s;
                        if ui.selectable_label(on, s).clicked() {
                            draft.hdmi.enabled = true;
                            draft.hdmi.screen = s.clone();
                        }
                    }
                });
            });
        },
    );
}

/// Raccourcis : les touches de chaque commande de la régie.
fn shortcuts_tab(ui: &mut Ui, draft: &mut Settings) {
    let mut keys: Map<String, Value> = draft
        .other
        .get("shortcuts")
        .and_then(|s| s.get("keys"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let before = keys.clone();
    group(
        ui,
        "Raccourcis clavier",
        "Une touche ou une combinaison (Ctrl+Maj+D…) ; vide : la touche par défaut.",
        |ui| {
            for (_, id, label, default) in ACTIONS {
                let mut text = keys.get(id).and_then(Value::as_str).unwrap_or(default).to_string();
                row(ui, label, |ui| {
                    if ui.add(egui::TextEdit::singleline(&mut text).desired_width(140.0)).changed() {
                        keys.insert(id.to_string(), json!(text.trim()));
                    }
                    ui.label(RichText::new(format!("par défaut : {default}")).font(regular(11.0)).color(FAINT));
                });
            }
        },
    );
    if keys != before {
        let section = draft.other.entry("shortcuts".to_string()).or_insert_with(|| json!({}));
        if let Some(map) = section.as_object_mut() {
            map.insert("keys".into(), Value::Object(keys));
        }
    }
}

/// Général : le mode PC modeste, la mise à jour, à propos.
fn general_tab(ui: &mut Ui, draft: &mut Settings, update: &UpdateView, actions: &mut Vec<SettingsAction>) {
    group(
        ui,
        "Taille de l'interface",
        "La projection garde sa taille. Ctrl + et Ctrl − l'essaient aussitôt.",
        |ui| {
            let mut scale = (interface_scale(draft) * 100.0).round() as i32;
            row(ui, "Textes et boutons", |ui| {
                let sizes = [(90, "90 %"), (100, "Normale"), (110, "110 %"), (125, "125 %"), (150, "150 %")];
                if widgets::segmented(ui, &mut scale, &sizes) {
                    set_3(draft, "interface_scale", json!(f64::from(scale) / 100.0));
                }
            });
        },
    );
    group(ui, "Mode PC modeste", "Pour un ordinateur ancien : moins d'effets, la régie reste fluide.", |ui| {
        let mut modest = low_power(draft);
        row(ui, "Moins d'effets", |ui| {
            if ui.checkbox(&mut modest, "Sans transitions ni aperçus de designs (ordinateur ancien)").changed() {
                set_3(draft, "low_power", json!(modest));
            }
        });
    });
    group(ui, "Mise à jour", "Les nouvelles versions gardent vos cantiques, playlists et réglages.", |ui| {
        update_section(ui, draft, update, actions);
    });
    group(ui, "À propos", "", |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
            crate::theme::paint_shadow(
                ui.painter(),
                rect,
                CornerRadius::same(15),
                6,
                18,
                Color32::from_black_alpha(150),
            );
            crate::theme::paint_logo(ui.painter(), rect);
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(format!("Project-On {}", env!("CARGO_PKG_VERSION"))).font(bold(16.0)).color(TEXT),
                );
                ui.label(RichText::new("Projection pour églises · gratuit").font(regular(12.5)).color(MUTED));
                ui.label(RichText::new("ParaTech Sarl, Kinshasa").font(regular(12.0)).color(FAINT));
                ui.hyperlink_to(
                    RichText::new("Site de Project-On").font(medium(12.0)),
                    "https://elieny7.github.io/paratech-web/project-on.html",
                );
            });
        });
    });
}

/// Une couleur du profil de l'église.
fn rgba_edit(ui: &mut Ui, value: &mut Rgba) -> bool {
    let mut c32 = Color32::from_rgba_unmultiplied(value.0[0], value.0[1], value.0[2], 255);
    let changed =
        egui::color_picker::color_edit_button_srgba(ui, &mut c32, egui::color_picker::Alpha::Opaque).changed();
    if changed {
        let [r, g, b, _] = c32.to_srgba_unmultiplied();
        *value = Rgba::rgb(r, g, b);
    }
    changed
}

fn field(ui: &mut Ui, label: &str, value: &mut String, hint: &str, width: f32) -> bool {
    let mut changed = false;
    row(ui, label, |ui| {
        let width = width.min(ui.available_width());
        let r = ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(width));
        let name = format!("Champ : {label}");
        ui.ctx().accesskit_node_builder(r.id, |n| n.set_label(name));
        changed = r.changed();
    });
    changed
}

/// Une image de l'église (logo, portrait, fond) : celle qu'on choisit est copiée dans les données de
/// Project-On, elle reste utilisable si l'original est déplacé ou sur une clé USB.
fn church_image(ui: &mut Ui, gallery: &mut crate::gallery::Gallery, label: &str, value: &mut String, fit: bool) {
    if image_field(ui, gallery, label, value, fit) && !value.is_empty() {
        let folder = gallery.folder.as_ref().and_then(|f| f.parent()).map(|f| f.join("images"));
        let copied = crate::gallery::copy_photo(std::path::Path::new(value.as_str()), folder.as_deref());
        *value = copied.to_string_lossy().to_string();
    }
}

/// Église, en tête : choisir un écran (logo, accueil, réseaux, contacts, orateur), le voir comme
/// l'assemblée le verra, et le projeter d'un clic. Rien ne passe au direct sans ce clic.
fn church_projection(
    ui: &mut Ui,
    draft: &mut Settings,
    screen: &mut ChurchScreen,
    live: Option<ChurchScreen>,
    previews: &HashMap<String, egui::TextureHandle>,
    actions: &mut Vec<SettingsAction>,
) {
    let saved = ChurchProfile::from_settings(draft.other.get("church"));
    let mut on_outputs = saved.on_outputs;
    group(
        ui,
        "Projeter",
        "Choisissez un écran, regardez-le, projetez-le. Le texte au direct est gardé et revient d'un clic.",
        |ui| {
            let options = ChurchScreen::ALL.map(|s| (s, s.names().1));
            // Une page étroite : une liste déroulante, la rangée d'onglets n'y tiendrait pas.
            if ui.available_width() < 350.0 {
                egui::ComboBox::from_id_salt("ecran-eglise").selected_text(screen.names().1).show_ui(ui, |ui| {
                    for (value, label) in options {
                        ui.selectable_value(screen, value, label);
                    }
                });
            } else {
                widgets::segmented(ui, screen, &options);
            }
            ui.add_space(8.0);
            preview_image(ui, previews.get(PREVIEW_CHURCH), 480.0);
            ui.add_space(8.0);
            let missing = saved.missing(*screen);
            ui.horizontal_wrapped(|ui| {
                let label = format!("Projeter : {}", screen.names().1);
                let project = widgets::button_at(
                    ui,
                    widgets::Size::Normal,
                    Some(Icon::Cast),
                    &label,
                    Tone::Primary(ACCENT),
                    missing.is_none(),
                );
                if project.clicked() {
                    actions.push(SettingsAction::ProjectChurch(*screen, Box::new(saved.clone())));
                }
                if live.is_some() && widgets::button(ui, None, "Retirer de l'écran", Tone::Danger).clicked() {
                    actions.push(SettingsAction::ReturnLive);
                }
                match (missing, live) {
                    (_, Some(live)) => {
                        widgets::status_pill(ui, &format!("Au direct : {}", live.names().1), PGM);
                    }
                    (Some(what), None) => {
                        ui.label(RichText::new(what).font(regular(11.5)).color(WARN));
                    }
                    (None, None) => {
                        let action = match *screen {
                            ChurchScreen::Logo => "church_logo",
                            ChurchScreen::Welcome => "welcome",
                            ChurchScreen::Socials => "socials",
                            ChurchScreen::Contacts => "church_contacts",
                            ChurchScreen::Speaker => "pastor",
                        };
                        let shortcuts = crate::shortcuts::Shortcuts::from_settings(draft.other.get("shortcuts"));
                        let key = ACTIONS.iter().find(|a| a.1 == action).map_or("", |a| shortcuts.text(a.0));
                        if !key.is_empty() {
                            widgets::key_cap(ui, &key.replace("Shift", "Maj"));
                        }
                    }
                }
            });
            ui.add_space(8.0);
            row(ui, "Sorties Web, NDI et HDMI", |ui| {
                ui.checkbox(&mut on_outputs, "Montrer aussi cet écran, à la place des sous-titres");
            });
            if on_outputs {
                preview_image(ui, previews.get(PREVIEW_CHURCH_OUTPUT), 360.0);
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Seulement pendant que l'écran est projeté ; les sous-titres reviennent avec le texte.",
                    )
                    .font(regular(11.5))
                    .color(FAINT),
                );
            }
        },
    );
    if on_outputs != saved.on_outputs {
        set_church(draft, |p| p.on_outputs = on_outputs);
    }
}

/// Change le profil de l'église du brouillon.
fn set_church(draft: &mut Settings, change: impl FnOnce(&mut ChurchProfile)) {
    let mut p = ChurchProfile::from_draft(draft.other.get("church"));
    change(&mut p);
    let section = draft.other.entry("church".to_string()).or_insert_with(|| json!({}));
    if !section.is_object() {
        *section = json!({});
    }
    if let Some(map) = section.as_object_mut() {
        p.write_into(map);
    }
}

/// Les champs de ces comptes (réseaux ou contacts).
fn social_fields(ui: &mut Ui, p: &mut ChurchProfile, keys: &[&str]) {
    for platform in keys.iter().filter_map(|k| po_design::church::platform(k)) {
        let mut value = p.social(platform.key).unwrap_or("").to_string();
        if field(ui, platform.label, &mut value, platform.placeholder, 320.0) {
            p.set_social(platform.key, &value);
        }
    }
}

/// Le compte vers lequel pointe un QR code, parmi ceux que l'église a remplis.
fn qr_choice(ui: &mut Ui, label: &str, id: &str, p: &ChurchProfile, keys: &[&str], value: &mut String) {
    row(ui, label, |ui| {
        let shown = po_design::church::platform(value).map_or("Aucun", |q| q.label);
        egui::ComboBox::from_id_salt(id).selected_text(shown).show_ui(ui, |ui| {
            ui.selectable_value(value, String::new(), "Aucun");
            for (platform, _) in p.items_of(keys) {
                ui.selectable_value(value, platform.key.to_string(), platform.label);
            }
        });
    });
}

/// Le profil de l'église (section `church` des réglages, au format de la 2.x) : il sert à ses
/// écrans (logo, accueil, réseaux, contacts, orateur du jour) et aux images de citation.
fn church_profile(
    ui: &mut Ui,
    draft: &mut Settings,
    families: &[String],
    gallery: &mut crate::gallery::Gallery,
    actions: &mut Vec<SettingsAction>,
) {
    use po_design::church::{ChurchBackground, NETWORK_KEYS, SOCIAL_PLATFORMS};
    let mut p = ChurchProfile::from_draft(draft.other.get("church"));
    let before = p.clone();
    group(ui, "Identité", "Le logo, le nom et les couleurs de l'église, sur ses écrans et ses images.", |ui| {
        church_image(ui, gallery, "Logo", &mut p.logo, true);
        row(ui, "Logo sombre", |ui| {
            ui.checkbox(&mut p.logo_plate, "Poser le logo sur une plaque blanche");
        });
        field(ui, "Nom de l'église", &mut p.name, "Assemblée de…", 360.0);
        field(ui, "Devise ou verset", &mut p.motto, "", 480.0);
        row(ui, "Couleurs (fond, accent, texte)", |ui| {
            rgba_edit(ui, &mut p.primary_color);
            rgba_edit(ui, &mut p.accent_color);
            rgba_edit(ui, &mut p.text_color);
        });
        row(ui, "Police", |ui| {
            egui::ComboBox::from_id_salt("police-eglise").selected_text(p.font_family.as_str()).width(220.0).show_ui(
                ui,
                |ui| {
                    for f in families {
                        if ui.selectable_label(p.font_family == *f, f).clicked() {
                            p.font_family = f.clone();
                        }
                    }
                },
            );
        });
    });
    group(ui, "Contacts", "L'écran « Contacts » (Ctrl+Maj+A) : ce qui est vide n'y paraît pas.", |ui| {
        field(ui, "Adresse", &mut p.contact, "12, avenue…, quartier, ville", 480.0);
        social_fields(ui, &mut p, &po_design::church::CONTACT_KEYS);
        row(ui, "Horaires des cultes (un par ligne)", |ui| {
            let width = ui.available_width().min(360.0);
            ui.add(
                egui::TextEdit::multiline(&mut p.service_times)
                    .hint_text("Dimanche : 9H30")
                    .desired_rows(3)
                    .desired_width(width),
            );
        });
        let mut qr = p.contact_qr.clone();
        qr_choice(ui, "QR code des contacts vers", "qr-contacts", &p, &po_design::church::CONTACT_KEYS, &mut qr);
        p.contact_qr = qr;
    });
    group(
        ui,
        "Réseaux sociaux",
        "L'écran « Réseaux sociaux » (Ctrl+Maj+R), l'accueil et les images de citation. WhatsApp et le site viennent des contacts.",
        |ui| {
            let networks: Vec<&str> =
                NETWORK_KEYS.into_iter().filter(|k| !po_design::church::CONTACT_KEYS.contains(k)).collect();
            social_fields(ui, &mut p, &networks);
            let mut qr = p.qr_target.clone();
            qr_choice(ui, "QR code vers", "qr-eglise", &p, &SOCIAL_PLATFORMS.map(|q| q.key), &mut qr);
            p.qr_target = qr;
            row(ui, "Sur l'écran d'accueil", |ui| {
                ui.checkbox(&mut p.show_socials_welcome, "Afficher les réseaux");
            });
            row(ui, "Sur les images de citation", |ui| {
                ui.checkbox(&mut p.show_socials_quotes, "Afficher les réseaux");
            });
        },
    );
    group(ui, "Accueil et fond", "Le titre de l'accueil (Ctrl+Maj+W) et le fond de tous ces écrans.", |ui| {
        field(ui, "Titre d'accueil", &mut p.welcome_title, "Bienvenue", 240.0);
        row(ui, "Fond des écrans", |ui| {
            widgets::segmented(
                ui,
                &mut p.background,
                &[
                    (ChurchBackground::Gradient, "Dégradé"),
                    (ChurchBackground::Solid, "Uni"),
                    (ChurchBackground::Image, "Image"),
                ],
            );
        });
        if p.background == ChurchBackground::Image {
            church_image(ui, gallery, "Image de fond", &mut p.background_image, false);
            row(ui, "Assombrir l'image", |ui| {
                ui.add(egui::Slider::new(&mut p.background_dim, 0..=85).suffix(" %"));
            });
        }
    });
    group(
        ui,
        "Pasteur et orateur du jour",
        "L'écran « orateur du jour » (Ctrl+Maj+P) montre l'invité, sinon le pasteur.",
        |ui| {
            field(ui, "Titre du pasteur", &mut p.pastor_title, "Pasteur", 200.0);
            field(ui, "Nom du pasteur", &mut p.pastor_name, "", 300.0);
            church_image(ui, gallery, "Photo du pasteur (PNG sans fond)", &mut p.pastor_photo, true);
            ui.add_space(6.0);
            field(ui, "Orateur invité : titre", &mut p.speaker_title, "Frère", 200.0);
            field(ui, "Orateur invité : nom (vide : le pasteur)", &mut p.speaker_name, "", 300.0);
            church_image(ui, gallery, "Orateur invité : photo", &mut p.speaker_photo, true);
            field(ui, "Message du jour", &mut p.speaker_message, "", 480.0);
        },
    );
    group(
        ui,
        "Photos de l'église",
        "Le fond du modèle « Photo » des images de citation ; projetables en diaporama.",
        |ui| {
            let mut wanted = Vec::new();
            gallery.ui(ui, &mut p.photos, &mut wanted);
            for crate::gallery::GalleryAction::Project(photos) in wanted {
                actions.push(SettingsAction::ShowPhotos(photos));
            }
        },
    );
    if p != before {
        set_church(draft, |profile| *profile = p);
    }
}

/// Le pilotage d'OBS (obs-websocket 5) : connexion, scènes du direct et du texte masqué, source
/// navigateur. Les réglages sont ceux de la 2.x (`obs.remote`), le mot de passe chiffré.
fn obs_section(
    ui: &mut Ui,
    draft: &mut Settings,
    (state, scenes, message): &(crate::obs::ObsState, Vec<String>, String),
    source_scene: &mut String,
    actions: &mut Vec<SettingsAction>,
) {
    let mut o = crate::obs::ObsSettings::from_settings(draft);
    let before = o.clone();
    row(ui, "Piloter OBS", |ui| {
        ui.checkbox(&mut o.enabled, "Changer de scène au direct et au masquage (obs-websocket, OBS 28 ou plus)");
    });
    if o.enabled {
        field(ui, "Adresse d'OBS", &mut o.host, "127.0.0.1", 200.0);
        row(ui, "Port", |ui| {
            ui.add(egui::DragValue::new(&mut o.port).range(1..=65535));
        });
        row(ui, "Mot de passe (OBS → Outils → Paramètres WebSocket)", |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut o.password).password(true).desired_width(220.0));
            ui.ctx().accesskit_node_builder(r.id, |n| n.set_label("Champ : mot de passe d'OBS"));
        });
        row(ui, "État", |ui| {
            let color = match state {
                crate::obs::ObsState::Connected => PREVIEW,
                crate::obs::ObsState::Failed(_) => WARN,
                _ => MUTED,
            };
            ui.label(RichText::new(state.label()).font(medium(12.0)).color(color));
            if *state == crate::obs::ObsState::Connected
                && widgets::button(ui, None, "Actualiser les scènes", Tone::Secondary).clicked()
            {
                actions.push(SettingsAction::ObsRefresh);
            }
        });
        let scene_choice = |ui: &mut Ui, id: &str, value: &mut String| {
            let shown = if value.is_empty() { "Ne pas changer".to_string() } else { value.clone() };
            egui::ComboBox::from_id_salt(id).selected_text(shown).width(220.0).show_ui(ui, |ui| {
                ui.selectable_value(value, String::new(), "Ne pas changer");
                for s in scenes {
                    ui.selectable_value(value, s.clone(), s);
                }
            });
        };
        row(ui, "Scène quand un slide passe au direct", |ui| scene_choice(ui, "obs-direct", &mut o.scene_on_live));
        row(ui, "Scène quand le texte est masqué", |ui| scene_choice(ui, "obs-masque", &mut o.scene_on_hide));
        if !scenes.is_empty() {
            row(ui, "Source « Project-On » (écran des sous-titres)", |ui| {
                if source_scene.is_empty() || !scenes.contains(source_scene) {
                    *source_scene = scenes[0].clone();
                }
                egui::ComboBox::from_id_salt("obs-source").selected_text(source_scene.as_str()).width(180.0).show_ui(
                    ui,
                    |ui| {
                        for s in scenes {
                            ui.selectable_value(source_scene, s.clone(), s);
                        }
                    },
                );
                if widgets::button(ui, None, "Créer dans OBS", Tone::Secondary).clicked() {
                    actions.push(SettingsAction::ObsCreateSource(source_scene.clone()));
                }
            });
        }
        if !message.is_empty() {
            ui.label(RichText::new(message).font(regular(11.5)).color(MUTED));
        }
        ui.label(
            RichText::new(
                "Le mot de passe est chiffré pour ce compte Windows, comme dans la 2.8. Enregistrez pour appliquer.",
            )
            .font(regular(11.5))
            .color(FAINT),
        );
    }
    if o != before {
        o.write_into(draft);
    }
}

/// La mise à jour (`UpdateDialog` de la 2.8) : rechercher, télécharger, installer.
fn update_section(ui: &mut Ui, draft: &mut Settings, update: &UpdateView, actions: &mut Vec<SettingsAction>) {
    row(ui, "Au démarrage", |ui| {
        ui.checkbox(
            &mut draft.appearance.check_updates,
            "Rechercher une nouvelle version (si Internet est disponible)",
        );
    });
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("Version installée : {}", env!("CARGO_PKG_VERSION")))
                .font(regular(12.0))
                .color(MUTED),
        );
        if widgets::button_at(
            ui,
            widgets::Size::Normal,
            None,
            "Rechercher une mise à jour",
            Tone::Secondary,
            !update.busy,
        )
        .clicked()
        {
            actions.push(SettingsAction::UpdateCheck);
        }
        if update.busy {
            ui.spinner();
        }
    });
    if !update.status.is_empty() {
        ui.label(RichText::new(&update.status).font(medium(12.0)).color(if update.available.is_some() {
            PREVIEW
        } else {
            MUTED
        }));
    }
    if let Some(path) = &update.ready {
        ui.horizontal(|ui| {
            if widgets::button(ui, None, "Installer maintenant (Project-On se ferme)", Tone::Primary(ACCENT)).clicked()
            {
                actions.push(SettingsAction::UpdateInstall);
            }
            ui.label(RichText::new(path.display().to_string()).font(regular(11.0)).color(FAINT));
        });
    } else if update.available.is_some() && !update.busy {
        ui.horizontal(|ui| {
            if cfg!(feature = "bascule") {
                if widgets::button(ui, None, "Télécharger la mise à jour", Tone::Primary(ACCENT)).clicked() {
                    actions.push(SettingsAction::UpdateDownload);
                }
            } else if widgets::button(ui, None, "Ouvrir la page de la version", Tone::Secondary).clicked() {
                actions.push(SettingsAction::UpdatePage);
            }
            ui.label(
                RichText::new("L'installation garde vos cantiques, playlists et réglages.")
                    .font(regular(11.5))
                    .color(FAINT),
            );
        });
    }
}

/// La liste des vérifications du contrôle avant culte.
pub fn checks_list(ui: &mut Ui, checks: &[Check]) {
    for c in checks {
        ui.horizontal(|ui| {
            let color = match c.level {
                Level::Ok => PREVIEW,
                Level::Warning => WARN,
                Level::Problem => LIVE,
            };
            widgets::dot(ui, color);
            ui.label(RichText::new(&c.title).font(semibold(12.5)).color(TEXT));
            ui.label(RichText::new(&c.detail).font(regular(12.0)).color(MUTED));
        });
    }
}

/// La couleur de clé lue des réglages (pour l'aperçu).
pub fn key_color(settings: &Settings) -> Rgba {
    po_layout::graphics::key_color(&settings.hdmi.key_color)
}
