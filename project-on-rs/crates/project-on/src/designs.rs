//! La page « Designs » : les sous-titres en direct (sorties Web, NDI et HDMI) et la bibliothèque de
//! designs (liste d'aperçus réels par catégorie, « Mes designs » qu'on duplique, personnalise,
//! importe et exporte).
//!
//! Un clic sur un design de salle le pose dans l'**Aperçu** ; « Appliquer au direct » l'envoie au
//! direct. Le direct n'est jamais modifié par un simple clic.
//!
//! **Les sorties ne montrent que les sous-titres** (demande du 18 décembre 2026) : l'écran Web, la
//! source NDI et les sorties HDMI prennent le design de sous-titres choisi, gardé d'un lancement à
//! l'autre. Les bandeaux et lower thirds ne sont plus proposés.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use egui::{Color32, CornerRadius, RichText, Sense, Stroke, Ui, pos2, vec2};
use po_design::full_frame::{FullFrame, GOLDEN_CAMERA};
use po_design::graphics::SubtitleLook;
use po_design::library::{CATEGORIES, Design, DesignBody, MyDesigns};
use po_design::{Align, AnimationKind, Rgba, RoomDesign, SlideSource};
use po_layout::{DisplayList, Fonts, Slide};
use po_render::Renderer;

use crate::overlay::Subtitles;
use crate::theme::*;
use crate::widgets::{self, Tone};

/// Ce que la page demande à la régie.
#[derive(Debug, Clone)]
pub enum DesignAction {
    /// Un design de salle dans l'Aperçu.
    Preview(RoomDesign),
    /// Le design de l'Aperçu au direct.
    ApplyLive,
    /// Le design des sous-titres : celui des sorties Web, NDI et HDMI.
    Subtitles(Design),
    ToggleSubtitles,
    StepSubtitle(i32),
    Ndi(bool),
    Pattern,
    Status(String),
}

/// Le design choisi, gardé d'un lancement à l'autre : les sous-titres.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Choices {
    pub subtitles: Option<String>,
}

impl Choices {
    pub fn load(file: &std::path::Path) -> Choices {
        let value: serde_json::Value = std::fs::read_to_string(file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or(serde_json::Value::Null);
        let id = |key: &str| value.get(key).and_then(serde_json::Value::as_str).map(str::to_string);
        Choices { subtitles: id("sous_titres") }
    }

    pub fn save(&self, file: &std::path::Path) -> std::io::Result<()> {
        let body = serde_json::json!({ "sous_titres": self.subtitles });
        let tmp = file.with_extension("json.tmp");
        std::fs::write(&tmp, body.to_string())?;
        std::fs::rename(&tmp, file)
    }
}

/// La taille des aperçus.
pub const PREVIEW_SIZE: [u32; 2] = [384, 216];

/// Un écran de l'église : son profil est lu dans la section `church` des réglages (du brouillon).
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct ChurchPreview {
    pub(crate) screen: &'static str,
    pub(crate) church: serde_json::Value,
    pub(crate) place: ChurchPlace,
}

/// Où se montre l'écran de l'église d'un aperçu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub(crate) enum ChurchPlace {
    /// Dans la salle.
    Room,
    /// Sur les sorties, à la place des sous-titres.
    Strip,
    /// Sur les sorties, en plein écran.
    Panel,
}

/// La taille des aperçus des écrans de l'église : assez grande pour y lire une adresse.
pub(crate) const CHURCH_PREVIEW_SIZE: [u32; 2] = [768, 432];

/// Ce qu'un aperçu montre : un design, l'habillage plein cadre, ou un écran de l'église.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) enum PreviewBody {
    Design(DesignBody),
    FullFrame(FullFrame),
    Church(ChurchPreview),
}

/// Une demande d'aperçu : identifiant, empreinte, contenu.
pub(crate) type PreviewJob = (String, String, PreviewBody);

/// Les aperçus, rendus dans un fil à part avec le contenu en cours (la page Designs, et l'aperçu
/// de la projection dans les Réglages).
pub(crate) struct Previews {
    pub(crate) jobs: Sender<(Vec<PreviewJob>, Slide)>,
    pub(crate) done: Receiver<(String, String, Vec<u8>)>,
}

impl Previews {
    pub(crate) fn start(fonts_dir: PathBuf, wake: impl Fn() + Send + 'static) -> Option<Previews> {
        let (jobs, incoming) = channel::<(Vec<PreviewJob>, Slide)>();
        let (out, done) = channel();
        std::thread::Builder::new()
            .name("po-apercus".into())
            .spawn(move || {
                let mut fonts = crate::worker::fonts_from(&fonts_dir);
                let mut renderer = Renderer::new();
                while let Ok((mut batch, mut slide)) = incoming.recv() {
                    // Seule la dernière demande compte.
                    while let Ok((b, s)) = incoming.try_recv() {
                        (batch, slide) = (b, s);
                    }
                    for (id, key, body) in batch {
                        let pixels = match &body {
                            PreviewBody::Design(design) => render_preview(&mut fonts, &mut renderer, design, &slide),
                            PreviewBody::FullFrame(style) => full_preview(&mut fonts, &mut renderer, style, &slide),
                            PreviewBody::Church(church) => church_preview(&mut fonts, &mut renderer, church),
                        };
                        if out.send((id, key, pixels)).is_err() {
                            return;
                        }
                        wake();
                    }
                }
            })
            .ok()?;
        Some(Previews { jobs, done })
    }
}

/// Un damier sombre : là où passe la vidéo.
fn checker(list: &mut DisplayList) {
    let cell = 12.0;
    let (w, h) = (list.width, list.height);
    list.background = Rgba::rgb(40, 44, 50);
    let mut items = Vec::new();
    let mut y = 0.0;
    let mut row = 0;
    while y < h {
        let mut x = if row % 2 == 0 { 0.0 } else { cell };
        while x < w {
            items.push(po_layout::Item::Rect { x, y, w: cell, h: cell, radius: 0.0, color: Rgba::rgb(52, 56, 62) });
            x += 2.0 * cell;
        }
        y += cell;
        row += 1;
    }
    list.backdrop = items;
}

/// L'aperçu d'un écran de l'église, dans la salle ou sur les sorties (sur un damier).
fn church_preview(fonts: &mut Fonts, renderer: &mut Renderer, preview: &ChurchPreview) -> Vec<u8> {
    use po_design::church::{ChurchProfile, ChurchScreen};
    let profile = ChurchProfile::from_settings(Some(&preview.church));
    let screen = ChurchScreen::ALL.into_iter().find(|s| s.names().0 == preview.screen).unwrap_or_default();
    let (w, h) = (1920.0, 1080.0);
    let mut list = match preview.place {
        ChurchPlace::Room => po_layout::church::layout_screen(fonts, &profile, screen, w, h),
        ChurchPlace::Strip => po_layout::church::layout_strip(fonts, &profile, screen, w, h),
        ChurchPlace::Panel => po_layout::church::layout_panel(fonts, &profile, screen, w, h),
    };
    if preview.place != ChurchPlace::Room {
        checker(&mut list);
    }
    let [pw, ph] = CHURCH_PREVIEW_SIZE;
    renderer.render(fonts, &list, pw, ph).map(|p| p.data().to_vec()).unwrap_or_default()
}

/// L'aperçu d'un design (384 × 216, RVBA prémultiplié) avec le contenu `slide`.
pub fn render_preview(fonts: &mut Fonts, renderer: &mut Renderer, body: &DesignBody, slide: &Slide) -> Vec<u8> {
    let (w, h) = (1920.0, 1080.0);
    let list = match body {
        DesignBody::Room(design) => {
            let mut probe = |list: &DisplayList, zone: [f32; 4]| renderer.backdrop_luminance(list, zone);
            po_layout::layout_room(fonts, slide, design, w, h, &mut probe)
        }
        // Plus proposés (bandeaux, lower thirds d'avant) : un aperçu vide.
        DesignBody::Band(_) | DesignBody::LowerThird(_) => {
            let mut list = DisplayList::blank(w, h, Rgba::TRANSPARENT);
            checker(&mut list);
            list
        }
        DesignBody::Subtitles(style) => {
            let text =
                po_layout::graphics::subtitle_chunks(fonts, &slide.text, style).into_iter().next().unwrap_or_default();
            let graphic =
                po_layout::graphics::layout_subtitle_with_reference(fonts, &text, &slide.reference, style, w, h);
            let mut list = DisplayList::blank(w, h, Rgba::TRANSPARENT);
            list.items = graphic.items();
            checker(&mut list);
            list
        }
    };
    renderer.render(fonts, &list, PREVIEW_SIZE[0], PREVIEW_SIZE[1]).map(|p| p.data().to_vec()).unwrap_or_default()
}

/// L'aperçu du plein cadre, avec la place que prend la caméra du « Cadre doré » de Pgraphics.
fn full_preview(fonts: &mut Fonts, renderer: &mut Renderer, style: &FullFrame, slide: &Slide) -> Vec<u8> {
    let (w, h) = (1920.0, 1080.0);
    let mut list = po_layout::layout_full_frame(fonts, slide, style, w, h);
    checker(&mut list);
    let (x, y) = (w * GOLDEN_CAMERA.0, h * GOLDEN_CAMERA.1);
    list.backdrop.push(po_layout::Item::Rect {
        x,
        y,
        w: w - x,
        h: h - y,
        radius: 0.0,
        color: Rgba::new(0xe7, 0xc0, 0x7e, 150),
    });
    renderer.render(fonts, &list, PREVIEW_SIZE[0], PREVIEW_SIZE[1]).map(|p| p.data().to_vec()).unwrap_or_default()
}

fn fingerprint(body: &DesignBody) -> String {
    serde_json::to_string(body).unwrap_or_default()
}

/// L'état de la page.
pub struct DesignsView {
    fonts_dir: PathBuf,
    mine: Option<MyDesigns>,
    builtin: Vec<Design>,
    my_list: Vec<Design>,
    /// « Tout », une catégorie, ou « Mes designs ».
    pub filter: String,
    pub selected: Option<String>,
    /// Le design de « Mes designs » en cours de personnalisation.
    editing: Option<Design>,
    new_name: String,
    previews: Option<Previews>,
    textures: HashMap<String, (String, egui::TextureHandle)>,
    asked: HashMap<String, String>,
    sample: Option<(String, String)>,
    pub families: Vec<String>,
    /// Les aperçus rendus (non en mode PC modeste).
    pub previews_enabled: bool,
    /// Les sous-titres réglés dans Réglages → Habillage.
    pub tuned: bool,
    /// La source NDI montre le plein cadre (Réglages → Habillage).
    pub ndi_full: bool,
}

impl DesignsView {
    pub fn new(fonts_dir: PathBuf, designs_dir: Option<PathBuf>, room_2x: &RoomDesign) -> Self {
        let mine = designs_dir.map(MyDesigns::new);
        let my_list = mine.as_ref().map(|m| m.load().0).unwrap_or_default();
        DesignsView {
            fonts_dir,
            mine,
            builtin: po_design::library::builtin(room_2x),
            my_list,
            filter: "Tout".into(),
            selected: None,
            editing: None,
            new_name: String::new(),
            previews: None,
            textures: HashMap::new(),
            asked: HashMap::new(),
            sample: None,
            families: Vec::new(),
            previews_enabled: true,
            tuned: false,
            ndi_full: false,
        }
    }

    /// Le dossier des polices (les fonds fournis sont à côté).
    pub fn fonts_dir(&self) -> &std::path::Path {
        &self.fonts_dir
    }

    /// Les designs intégrés suivent les réglages de la 2.x (« Mon design 2.x »).
    pub fn refresh_builtin(&mut self, room_2x: &RoomDesign) {
        self.builtin = po_design::library::builtin(room_2x);
    }

    /// Les designs proposés : les slides de la salle et les sous-titres (un bandeau ou un lower
    /// third d'avant, resté dans « Mes designs », n'apparaît plus).
    pub fn all(&self) -> impl Iterator<Item = &Design> {
        self.builtin.iter().chain(self.my_list.iter()).filter(|d| d.body.offered())
    }

    pub fn find(&self, id: &str) -> Option<&Design> {
        self.all().find(|d| d.id == id)
    }

    fn shown(&self) -> Vec<Design> {
        self.all()
            .filter(|d| match self.filter.as_str() {
                "Tout" => true,
                "Mes designs" => !d.builtin,
                category => d.category == category,
            })
            .cloned()
            .collect()
    }

    /// Demande les aperçus manquants (ou périmés) au fil de rendu.
    fn request_previews(&mut self, ctx: &egui::Context, designs: &[Design], slide: &Slide) {
        if !self.previews_enabled {
            return;
        }
        let sample_key = (slide.text.clone(), slide.reference.clone());
        if self.sample.as_ref() != Some(&sample_key) {
            // Le contenu a changé : tous les aperçus sont à refaire.
            self.sample = Some(sample_key);
            self.asked.clear();
        }
        if self.previews.is_none() {
            let wake = ctx.clone();
            self.previews = Previews::start(self.fonts_dir.clone(), move || wake.request_repaint());
        }
        let Some(previews) = &self.previews else { return };
        let mut batch = Vec::new();
        for d in designs {
            let key = fingerprint(&d.body);
            if self.asked.get(&d.id) != Some(&key) {
                self.asked.insert(d.id.clone(), key.clone());
                batch.push((d.id.clone(), key, PreviewBody::Design(d.body.clone())));
            }
        }
        if !batch.is_empty() {
            let _ = previews.jobs.send((batch, slide.clone()));
        }
        while let Ok((id, key, pixels)) = previews.done.try_recv() {
            if pixels.len() != (PREVIEW_SIZE[0] * PREVIEW_SIZE[1] * 4) as usize {
                continue;
            }
            let image = egui::ColorImage::from_rgba_premultiplied(
                [PREVIEW_SIZE[0] as usize, PREVIEW_SIZE[1] as usize],
                &pixels,
            );
            let texture = ctx.load_texture(format!("design-{id}"), image, egui::TextureOptions::LINEAR);
            self.textures.insert(id, (key, texture));
        }
    }

    /// La page entière.
    #[allow(clippy::too_many_arguments)]
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        subtitles: &mut Subtitles,
        ndi: (bool, Option<Result<String, String>>, i32),
        hdmi_count: usize,
        sample: &Slide,
    ) -> Vec<DesignAction> {
        let mut actions = Vec::new();
        // Les deux sens : une page étroite (fenêtre en moitié d'écran) garde tout atteignable.
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            // La largeur de la page, avant que des lignes trop longues ne l'élargissent.
            let page_w = ui.available_width();
            live_card(ui, subtitles, ndi, hdmi_count, (self.tuned, self.ndi_full), &mut actions);
            ui.add_space(14.0);
            widgets::heading(
                ui,
                "Bibliothèque",
                "Un clic essaie un design de slide dans l'Aperçu ; le direct ne change pas.",
            );
            self.filters(ui);
            let designs = self.shown();
            self.request_previews(ui.ctx(), &designs, sample);
            // Le design choisi et ses actions, au-dessus de la grille (toujours à portée de main).
            if let Some(id) = self.selected.clone()
                && let Some(design) = self.find(&id).cloned()
            {
                self.details(ui, &design, &mut actions);
                ui.add_space(10.0);
            }
            self.grid(ui, page_w, &designs, subtitles, &mut actions);
        });
        actions
    }

    fn filters(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for name in ["Tout"].into_iter().chain(CATEGORIES).chain(["Mes designs"]) {
                let on = self.filter == name;
                let tone = if on { Tone::Primary(ACCENT) } else { Tone::Secondary };
                if widgets::button_at(ui, widgets::Size::Small, None, name, tone, true).clicked() {
                    self.filter = name.to_string();
                }
            }
        });
        ui.add_space(8.0);
    }

    fn grid(
        &mut self,
        ui: &mut Ui,
        page_w: f32,
        designs: &[Design],
        subtitles: &Subtitles,
        actions: &mut Vec<DesignAction>,
    ) {
        if designs.is_empty() {
            ui.label(
                RichText::new("Aucun design ici. Dupliquez un design pour le personnaliser.")
                    .font(regular(12.5))
                    .color(MUTED),
            );
            return;
        }
        // Une liste (refonte du 15 décembre 2026) : une ligne par design, son aperçu à gauche.
        // Sur une page large, la liste tient sur deux colonnes : deux fois moins à faire défiler.
        let columns = if page_w > 720.0 { 2 } else { 1 };
        let card_w = ((page_w - 6.0 * (columns - 1) as f32) / columns as f32).floor();
        ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
        for row in designs.chunks(columns) {
            ui.horizontal(|ui| {
                for d in row {
                    let selected = self.selected.as_deref() == Some(d.id.as_str());
                    let in_use = matches!(d.body, DesignBody::Subtitles(_)) && subtitles.id == d.id;
                    let r = self.card(ui, d, card_w, selected, in_use);
                    if r.clicked() {
                        self.selected = Some(d.id.clone());
                        self.editing = None;
                        if let DesignBody::Room(room) = &d.body {
                            actions.push(DesignAction::Preview(room.clone()));
                            actions.push(DesignAction::Status(format!("« {} » dans l'Aperçu", d.name)));
                        }
                    }
                    if r.double_clicked() && matches!(d.body, DesignBody::Subtitles(_)) {
                        actions.push(DesignAction::Subtitles(d.clone()));
                    }
                }
            });
        }
    }

    /// Une ligne de la liste des designs : l'aperçu à gauche, le nom et le type à droite.
    fn card(&self, ui: &mut Ui, d: &Design, width: f32, selected: bool, in_use: bool) -> egui::Response {
        const THUMB: f32 = 96.0;
        let height = THUMB * 9.0 / 16.0 + 10.0;
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
        widgets::paint_tile(ui, rect, &response, if selected { widgets::Mark::Selected } else { widgets::Mark::None });
        let painter = ui.painter();
        let image = egui::Rect::from_min_size(rect.min + vec2(10.0, 5.0), vec2(THUMB, THUMB * 9.0 / 16.0));
        match self.textures.get(&d.id) {
            Some((_, texture)) => {
                painter.image(
                    texture.id(),
                    image,
                    egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            None => {
                painter.rect_filled(image, CornerRadius::same(crate::theme::RADIUS), WELL);
            }
        }
        painter.rect_stroke(image, CornerRadius::ZERO, Stroke::new(1.0, BORDER), egui::StrokeKind::Outside);
        let text_x = image.max.x + 12.0;
        let text_w = (rect.max.x - text_x - 10.0).max(20.0);
        widgets::paint_text(
            ui,
            pos2(text_x, rect.center().y - 9.0),
            egui::Align2::LEFT_CENTER,
            &d.name,
            semibold(12.0),
            TEXT,
            text_w,
        );
        let mut tag = d.body.kind_label().to_string();
        if !d.builtin {
            tag.push_str(" · mon design");
        }
        if in_use {
            tag.push_str(" · utilisé");
        }
        widgets::paint_text(
            ui,
            pos2(text_x, rect.center().y + 9.0),
            egui::Align2::LEFT_CENTER,
            &tag,
            regular(11.0),
            if in_use { PREVIEW } else { MUTED },
            text_w,
        );
        let label = d.name.clone();
        ui.ctx().accesskit_node_builder(response.id, |n| {
            n.set_role(egui::accesskit::Role::Button);
            n.set_label(label);
        });
        response
    }

    fn details(&mut self, ui: &mut Ui, design: &Design, actions: &mut Vec<DesignAction>) {
        widgets::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(&design.name).font(semibold(15.0)).color(TEXT));
                ui.label(
                    RichText::new(format!("{} · {}", design.body.kind_label(), design.category))
                        .font(regular(12.0))
                        .color(MUTED),
                );
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                match &design.body {
                    DesignBody::Room(_) => {
                        if widgets::button(ui, None, "Appliquer au direct", Tone::Primary(LIVE))
                            .on_hover_text("La projection de la salle prend ce design")
                            .clicked()
                        {
                            actions.push(DesignAction::ApplyLive);
                        }
                    }
                    DesignBody::Subtitles(_) => {
                        if widgets::button(ui, None, "Utiliser pour Web, NDI, HDMI", Tone::Primary(ACCENT))
                            .on_hover_text("Les sous-titres de l'écran Web, de la source NDI et des sorties HDMI")
                            .clicked()
                        {
                            actions.push(DesignAction::Subtitles(design.clone()));
                        }
                    }
                    DesignBody::Band(_) | DesignBody::LowerThird(_) => {}
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_name).hint_text("Nom de la copie").desired_width(160.0),
                );
                if widgets::button(ui, None, "Dupliquer", Tone::Secondary).clicked() {
                    let name = if self.new_name.trim().is_empty() {
                        format!("{} (copie)", design.name)
                    } else {
                        self.new_name.trim().to_string()
                    };
                    match self.mine.as_ref().map(|m| m.duplicate(design, &name)) {
                        Some(Ok(copy)) => {
                            actions.push(DesignAction::Status(format!("« {} » ajouté à Mes designs", copy.name)));
                            self.selected = Some(copy.id.clone());
                            self.editing = Some(copy);
                            self.new_name.clear();
                            self.reload();
                        }
                        Some(Err(e)) => actions.push(DesignAction::Status(format!("Copie impossible : {e}"))),
                        None => actions.push(DesignAction::Status("Mes designs : dossier de données absent".into())),
                    }
                }
                if !design.builtin {
                    if widgets::button(ui, None, "Personnaliser", Tone::Secondary).clicked() {
                        self.editing = Some(design.clone());
                    }
                    if widgets::button(ui, None, "Exporter", Tone::Secondary).clicked() {
                        actions.push(DesignAction::Status(self.export(design)));
                    }
                    if widgets::button(ui, None, "Supprimer", Tone::Danger).clicked()
                        && let Some(mine) = &self.mine
                    {
                        let _ = mine.delete(&design.id);
                        self.selected = None;
                        self.editing = None;
                        self.reload();
                        actions.push(DesignAction::Status(format!("« {} » supprimé", design.name)));
                    }
                }
                if widgets::button(ui, None, "Importer…", Tone::Secondary)
                    .on_hover_text("Les designs du dossier « Project-On designs » de vos Documents")
                    .clicked()
                {
                    actions.push(DesignAction::Status(self.import_all()));
                }
            });
        });
        if let Some(mut editing) = self.editing.clone().filter(|e| e.id == design.id) {
            ui.add_space(8.0);
            let changed = widgets::card(ui, |ui| editor(ui, &mut editing, &self.families)).inner;
            if changed {
                if let Some(mine) = &self.mine
                    && let Ok(saved) = mine.save(&editing)
                {
                    editing = saved;
                    self.reload();
                }
                if let DesignBody::Room(room) = &editing.body {
                    actions.push(DesignAction::Preview(room.clone()));
                }
                self.editing = Some(editing);
            } else {
                self.editing = Some(editing);
            }
        }
    }

    fn reload(&mut self) {
        if let Some(mine) = &self.mine {
            self.my_list = mine.load().0;
        }
    }

    /// Le dossier d'échange : « Documents\Project-On designs ».
    fn exchange_dir() -> Option<PathBuf> {
        std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("Documents").join("Project-On designs"))
    }

    fn export(&self, design: &Design) -> String {
        let Some(dir) = Self::exchange_dir() else { return "Dossier Documents introuvable".into() };
        let file = dir.join(format!("{}.json", po_design::library::slug(&design.name)));
        match std::fs::create_dir_all(&dir)
            .map_err(po_design::library::LibraryError::Io)
            .and_then(|()| po_design::library::export(design, &file))
        {
            Ok(()) => format!("Exporté : {}", file.display()),
            Err(e) => format!("Export impossible : {e}"),
        }
    }

    fn import_all(&mut self) -> String {
        let (Some(dir), Some(mine)) = (Self::exchange_dir(), &self.mine) else { return "Import impossible".into() };
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return format!("Déposez des designs exportés dans {}", dir.display());
        };
        let known: Vec<_> = self.my_list.iter().map(|d| (d.name.clone(), fingerprint(&d.body))).collect();
        let (mut added, mut refused) = (0, 0);
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            // Un design déjà là (même nom, même réglage) n'est pas importé deux fois.
            let duplicate = std::fs::read_to_string(&path)
                .ok()
                .and_then(|t| serde_json::from_str::<Design>(&t).ok())
                .is_some_and(|d| known.contains(&(d.name.clone(), fingerprint(&d.body))));
            if duplicate {
                continue;
            }
            match mine.import(&path) {
                Ok(_) => added += 1,
                Err(_) => refused += 1,
            }
        }
        self.reload();
        match (added, refused) {
            (0, 0) => "Aucun nouveau design à importer".into(),
            (a, 0) => format!("{a} design(s) importé(s)"),
            (a, r) => format!("{a} design(s) importé(s), {r} fichier(s) refusé(s)"),
        }
    }
}

/// Les sous-titres en direct, et les sorties qui les montrent (Web, NDI, HDMI).
fn live_card(
    ui: &mut Ui,
    subtitles: &mut Subtitles,
    (ndi_on, ndi_status, receivers): (bool, Option<Result<String, String>>, i32),
    hdmi_count: usize,
    (tuned, ndi_full): (bool, bool),
    actions: &mut Vec<DesignAction>,
) {
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::heading(
            ui,
            "Sous-titres en direct",
            "Ce que montrent l'écran Web, la source NDI et les sorties HDMI.",
        );
        ui.horizontal_wrapped(|ui| {
            let label = if subtitles.shown { "Masquer les sous-titres  S" } else { "Afficher les sous-titres  S" };
            let tone = if subtitles.shown { Tone::Primary(LIVE) } else { Tone::Secondary };
            if widgets::button(ui, None, label, tone).clicked() {
                actions.push(DesignAction::ToggleSubtitles);
            }
            ui.label(RichText::new(&subtitles.name).font(medium(12.0)).color(MUTED));
            if tuned {
                ui.label(RichText::new("· police et couleurs : Réglages → Habillage").font(regular(11.5)).color(FAINT));
            }
            // Un texte long n'est plus coupé : les flèches ne servent que s'il y a plusieurs parties.
            if subtitles.shown && subtitles.chunks.len() > 1 {
                if widgets::button(ui, None, "◀", Tone::Secondary).clicked() {
                    actions.push(DesignAction::StepSubtitle(-1));
                }
                ui.label(
                    RichText::new(format!("{} / {}", subtitles.index + 1, subtitles.chunks.len()))
                        .font(semibold(12.0))
                        .color(TEXT),
                );
                if widgets::button(ui, None, "▶", Tone::Secondary).clicked() {
                    actions.push(DesignAction::StepSubtitle(1));
                }
                ui.label(RichText::new("← → avancent dans le paragraphe").font(regular(11.5)).color(FAINT));
            }
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            let mut on = ndi_on;
            if ui.checkbox(&mut on, "Source NDI « Project-On Diffusion »").changed() {
                actions.push(DesignAction::Ndi(on));
            }
            if ndi_full {
                ui.label(RichText::new("plein cadre").font(medium(11.5)).color(MUTED))
                    .on_hover_text("La source NDI montre le plein cadre : Réglages → Habillage");
            }
            match (&ndi_status, ndi_on) {
                (Some(Ok(_)), true) => {
                    ui.label(RichText::new(format!("{receivers} récepteur(s)")).font(medium(11.5)).color(PREVIEW));
                }
                (Some(Err(e)), true) => {
                    ui.label(RichText::new(e).font(regular(11.5)).color(WARN));
                }
                _ => {}
            }
            ui.add_space(12.0);
            let hdmi = match hdmi_count {
                0 => "Sortie HDMI : clic droit sur « Projection », puis un écran et « Sous-titres »".to_string(),
                n => format!("{n} sortie(s) HDMI"),
            };
            ui.label(RichText::new(hdmi).font(regular(11.5)).color(MUTED));
            if hdmi_count > 0 && widgets::button(ui, None, "Mire  F8", Tone::Secondary).clicked() {
                actions.push(DesignAction::Pattern);
            }
        });
    });
}

fn color_edit(ui: &mut Ui, label: &str, color: &mut Rgba) -> bool {
    let mut c = Color32::from_rgba_unmultiplied(color.0[0], color.0[1], color.0[2], color.0[3]);
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).font(regular(12.0)).color(MUTED));
        if egui::color_picker::color_edit_button_srgba(ui, &mut c, egui::color_picker::Alpha::OnlyBlend).changed() {
            *color = Rgba(c.to_srgba_unmultiplied());
            changed = true;
        }
    });
    changed
}

fn family_edit(ui: &mut Ui, label: &str, family: &mut String, families: &[String]) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).font(regular(12.0)).color(MUTED));
        egui::ComboBox::from_id_salt(("famille", label)).selected_text(family.as_str()).width(180.0).show_ui(
            ui,
            |ui| {
                for f in families {
                    if ui.selectable_label(family == f, f).clicked() {
                        *family = f.clone();
                        changed = true;
                    }
                }
            },
        );
    });
    changed
}

fn align_edit(ui: &mut Ui, label: &str, value: &mut Align) -> bool {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).font(regular(12.0)).color(MUTED));
        let mut changed = false;
        for (a, l) in [(Align::Left, "À gauche"), (Align::Center, "Centré"), (Align::Right, "À droite")] {
            changed |= ui.radio_value(value, a, l).changed();
        }
        changed
    })
    .inner
}

fn size_edit(ui: &mut Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) -> bool {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).font(regular(12.0)).color(MUTED));
        ui.add(egui::Slider::new(value, range).integer()).changed()
    })
    .inner
}

/// L'éditeur d'un design de « Mes designs ». Rend `true` si quelque chose a changé.
fn editor(ui: &mut Ui, design: &mut Design, families: &[String]) -> bool {
    let mut changed = false;
    widgets::heading(ui, "Personnaliser", "Chaque changement est gardé aussitôt dans « Mes designs ».");
    ui.horizontal(|ui| {
        ui.label(RichText::new("Nom").font(regular(12.0)).color(MUTED));
        changed |= ui.add(egui::TextEdit::singleline(&mut design.name).desired_width(220.0)).lost_focus();
        egui::ComboBox::from_id_salt("categorie").selected_text(design.category.as_str()).show_ui(ui, |ui| {
            for c in CATEGORIES {
                if ui.selectable_label(design.category == c, c).clicked() {
                    design.category = c.to_string();
                    changed = true;
                }
            }
        });
    });
    match &mut design.body {
        DesignBody::Room(d) => {
            changed |= family_edit(ui, "Police", &mut d.text.family, families);
            changed |= size_edit(ui, "Taille", &mut d.text.size, 20.0..=160.0);
            changed |= ui.checkbox(&mut d.text.uppercase, "Capitales").changed();
            changed |= color_edit(ui, "Texte", &mut d.text.color);
            changed |= color_edit(ui, "Fond", &mut d.background.color);
            let mut gradient = d.background.gradient.is_some();
            if ui.checkbox(&mut gradient, "Dégradé").changed() {
                d.background.gradient = gradient.then_some((d.background.color, 135.0));
                changed = true;
            }
            if let Some((color, _)) = &mut d.background.gradient {
                changed |= color_edit(ui, "Seconde couleur", color);
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new("Transition").font(regular(12.0)).color(MUTED));
                for (kind, label) in [
                    (AnimationKind::None, "Aucune"),
                    (AnimationKind::Fade, "Fondu"),
                    (AnimationKind::Slide, "Glissement"),
                    (AnimationKind::Scale, "Zoom"),
                    (AnimationKind::Blur, "Flou"),
                    (AnimationKind::Reveal, "Balayage"),
                ] {
                    changed |= ui.radio_value(&mut d.animation.kind, kind, label).changed();
                }
            });
        }
        // Plus proposés : rien à personnaliser.
        DesignBody::Band(_) | DesignBody::LowerThird(_) => {}
        DesignBody::Subtitles(s) => {
            ui.horizontal_wrapped(|ui| {
                let mut look = s.look;
                for l in SubtitleLook::ALL {
                    ui.radio_value(&mut look, l, l.label());
                }
                if look != s.look {
                    s.set_look(look);
                    changed = true;
                }
            });
            changed |= family_edit(ui, "Police", &mut s.font.family, families);
            let sizes = if s.look.full_screen() { 40.0..=240.0 } else { 20.0..=100.0 };
            changed |= size_edit(ui, "Taille", &mut s.font.size, sizes);
            changed |= color_edit(ui, "Texte", &mut s.font.color);
            if s.look.has_box() {
                changed |= color_edit(ui, "Boîte", &mut s.box_color);
            }
            let mut reference = s.reference_color();
            if color_edit(ui, "Référence", &mut reference) {
                s.reference_color = Some(reference);
                changed = true;
            }
            // Plein écran : pas de filet, et autant de lignes qu'il en faut.
            if !s.look.full_screen() {
                let mut accent = s.accent.is_some();
                if ui.checkbox(&mut accent, "Accent (filet, liseré, étiquette, ruban)").changed() {
                    s.accent = accent.then_some(s.look.default_accent());
                    changed = true;
                }
                if let Some(color) = &mut s.accent {
                    changed |= color_edit(ui, "Couleur de l'accent", color);
                }
                let mut lines = s.max_lines as f32;
                if size_edit(ui, "Lignes à pleine taille", &mut lines, 1.0..=3.0) {
                    s.max_lines = lines as usize;
                    changed = true;
                }
            }
            changed |= align_edit(ui, "Alignement", &mut s.align);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Position").font(regular(12.0)).color(MUTED));
                changed |= ui.radio_value(&mut s.position, po_design::BandPosition::Bottom, "En bas").changed();
                changed |= ui.radio_value(&mut s.position, po_design::BandPosition::Center, "Au centre").changed();
                changed |= ui.radio_value(&mut s.position, po_design::BandPosition::Top, "En haut").changed();
            });
        }
    }
    changed
}

/// Un slide d'exemple pour les aperçus, quand rien n'est au direct.
pub fn sample_slide() -> Slide {
    Slide::new(
        "Car Dieu a tant aimé le monde qu'il a donné son Fils unique, afin que quiconque croit en lui ne périsse point.",
        "Jean 3:16",
        SlideSource::Bible,
    )
}
