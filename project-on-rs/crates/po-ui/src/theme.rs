//! L'identité visuelle partagée par Project-On et MEDITATION, partie de celle de Pgraphics
//! (ParaTech SARL) : bleu nuit et or, Inter en quatre graisses, cartes et contrôles en relief doux.
//!
//! Origine : `pgraphics-rs/crates/pgraphics/src/theme.rs` (Pgraphics 0.4.0), repris le 2026-11-09 et
//! publié ici sous la licence MIT de Project-On (décision du 9 novembre 2026). Adaptations : les
//! polices viennent du dossier `assets/fonts` de Project-On, la hauteur des contrôles est fixée ici,
//! et le vert / rouge de l'Aperçu et du Direct portent les noms de Project-On.

use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Vec2};

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Une image PNG réduite à `side` pixels (le plus grand côté), en RVBA.
pub fn png_rgba(png: &[u8], side: u32) -> Option<([usize; 2], Vec<u8>)> {
    let image = image::load_from_memory(png).ok()?;
    let small = image.resize(side, side, image::imageops::FilterType::Lanczos3).to_rgba8();
    Some(([small.width() as usize, small.height() as usize], small.into_raw()))
}

/// Une icône de fenêtre (barre de titre, barre des tâches) tirée d'un PNG, en 256 pixels.
pub fn png_icon(png: &[u8]) -> Option<std::sync::Arc<egui::IconData>> {
    let ([w, h], rgba) = png_rgba(png, 256)?;
    Some(std::sync::Arc::new(egui::IconData { rgba, width: w as u32, height: h as u32 }))
}

/// Une image PNG pour l'interface (un logo), décodée une fois et gardée dans le contexte sous `key`.
pub fn png_texture(ctx: &egui::Context, key: &'static str, png: &[u8], side: u32) -> Option<egui::TextureId> {
    let id = egui::Id::unique(key);
    if let Some(handle) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(handle.id());
    }
    let (size, rgba) = png_rgba(png, side)?;
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
    let handle = ctx.load_texture(key, image, egui::TextureOptions::LINEAR);
    let texture = handle.id();
    ctx.data_mut(|d| d.insert_temp(id, handle));
    Some(texture)
}

/// Une image PNG peinte dans `rect` (voir [`png_texture`]).
pub fn paint_png(painter: &egui::Painter, rect: egui::Rect, key: &'static str, png: &[u8]) {
    if let Some(texture) = png_texture(painter.ctx(), key, png, 192) {
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        painter.image(texture, rect, uv, Color32::WHITE);
    }
}

// La 3.0 : bleu nuit et or (choix de l'utilisateur du 12 novembre 2026). Refonte du 15 décembre
// 2026 (façon ProPresenter, validée sur maquette) : nuances ajustées, panneaux plats collés par un
// filet, en-têtes sombres, coins de 3 points, sans dégradé, reflet ni lueur.

/// Le fond de l'espace de travail ; entre les panneaux, c'est le filet [`BORDER`] qui se voit.
pub const BG: Color32 = rgb(0x07, 0x0c, 0x18);
/// Gardé pour les écrans d'attente (le fond est désormais uni).
pub const BG_TOP: Color32 = BG;
/// Les panneaux (rail, bibliothèque, sorties) et les barres.
pub const PANEL: Color32 = rgb(0x0c, 0x14, 0x26);
/// Les bandes d'en-tête des panneaux, la barre du haut et la barre d'état.
pub const HEADER: Color32 = rgb(0x0a, 0x11, 0x20);
/// Les cartes posées sur un panneau.
pub const SURFACE: Color32 = rgb(0x11, 0x1b, 0x31);
/// Les contrôles (boutons, champs) et le survol des lignes.
pub const RAISED: Color32 = rgb(0x17, 0x23, 0x3d);
pub const HOVER: Color32 = rgb(0x1f, 0x2d, 0x4c);
/// Le creux des champs de saisie et des pistes.
pub const WELL: Color32 = rgb(0x06, 0x0b, 0x16);
pub const BORDER: Color32 = rgb(0x1b, 0x27, 0x42);
pub const BORDER_STRONG: Color32 = rgb(0x26, 0x36, 0x5a);
pub const TEXT: Color32 = rgb(0xec, 0xe8, 0xde);
pub const MUTED: Color32 = rgb(0x94, 0xa0, 0xba);
/// Le texte d'appoint : encore lisible (4,5 pour 1) sur un panneau.
pub const FAINT: Color32 = rgb(0x7d, 0x89, 0xa5);
/// Le fond d'une ligne choisie : un bleu franc (l'or ne sert qu'au filet, sinon la ligne brunit).
pub const SELECTION: Color32 = rgb(0x1b, 0x2b, 0x4e);
/// L'or de la marque : sélection, actions principales.
pub const ACCENT: Color32 = rgb(0xe8, 0xb5, 0x4f);
pub const PVW: Color32 = rgb(0x3a, 0xd0, 0x8c);
pub const PGM: Color32 = rgb(0xf0, 0x4e, 0x5a);
pub const STREAM: Color32 = rgb(0x9b, 0x7b, 0xf7);
pub const WARN: Color32 = rgb(0xf7, 0xa8, 0x3e);
/// L'arrondi des contrôles, des listes et des cartes.
pub const RADIUS: u8 = 3;
/// L'arrondi des fenêtres et des menus.
pub const RADIUS_WINDOW: u8 = 4;
/// L'arrondi des panneaux principaux (plats, collés : aucun).
pub const CARD_RADIUS: u8 = 0;
/// La hauteur d'une bande d'en-tête de panneau.
pub const HEADER_HEIGHT: f32 = 26.0;
/// L'Aperçu (ce qu'on prépare) et le Direct (ce que voit l'assemblée), sous les noms de Project-On.
pub const PREVIEW: Color32 = PVW;
pub const LIVE: Color32 = PGM;
/// La hauteur des contrôles ordinaires (le bouton « Normal » de Pgraphics).
pub const CONTROL_HEIGHT: f32 = 24.0;

static COMPACT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// L'interface compacte (Project-On) : boutons, textes et espacements plus petits, pour tenir dans
/// une moitié d'écran à côté d'un autre logiciel. À choisir avant [`install`] ; MEDITATION garde
/// l'échelle d'origine.
pub fn set_compact(on: bool) {
    COMPACT.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Vrai si l'interface est compacte (voir [`set_compact`]).
pub fn compact() -> bool {
    COMPACT.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// Les polices de l'interface : Inter en quatre graisses, et les symboles de Windows.
pub fn font_definitions(fonts_dir: &std::path::Path) -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    let inter = fonts_dir.join("Inter");
    let data = std::fs::read_dir(&inter)
        .ok()
        .and_then(|d| d.filter_map(Result::ok).find(|e| e.path().extension().is_some_and(|x| x == "ttf")))
        .and_then(|file| std::fs::read(file.path()).ok());
    if let Some(data) = data {
        let data = std::sync::Arc::new(data);
        for (name, weight) in
            [("Inter", 430.0), ("Inter-Medium", 520.0), ("Inter-SemiBold", 610.0), ("Inter-Bold", 720.0)]
        {
            let tweak = egui::FontTweak {
                coords: egui::epaint::text::VariationCoords::new([(b"wght", weight)]),
                ..Default::default()
            };
            fonts.font_data.insert(
                name.into(),
                std::sync::Arc::new(egui::FontData::from_owned(data.as_ref().clone()).tweak(tweak)),
            );
        }
        let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
            list.insert(0, "Inter".into());
        }
        for (family, font) in [("medium", "Inter-Medium"), ("semibold", "Inter-SemiBold"), ("bold", "Inter-Bold")] {
            let mut list = vec![font.to_string()];
            list.extend(fallback.iter().cloned());
            fonts.families.insert(FontFamily::Name(family.into()), list);
        }
    } else {
        for family in ["medium", "semibold", "bold"] {
            let list = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
            fonts.families.insert(FontFamily::Name(family.into()), list);
        }
    }
    // Les symboles qu'Inter n'a pas (flèches, ◀ ▶, coches…) : la police de symboles de Windows, en
    // dernier recours ; sans elle, ils s'affichaient en carrés.
    if let Some(windir) = std::env::var_os("WINDIR")
        && let Ok(bytes) = std::fs::read(std::path::Path::new(&windir).join("Fonts").join("seguisym.ttf"))
    {
        fonts.font_data.insert("symboles".into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
        for list in fonts.families.values_mut() {
            list.push("symboles".into());
        }
    }
    fonts
}

/// La couleur du texte posé sur un fond plein : sombre sur l'or, blanc sur le rouge ou le vert foncé.
pub fn on_color(fill: Color32) -> Color32 {
    let luma = 0.299 * f32::from(fill.r()) + 0.587 * f32::from(fill.g()) + 0.114 * f32::from(fill.b());
    if luma > 150.0 { rgb(0x16, 0x12, 0x08) } else { Color32::WHITE }
}

/// Un dégradé vertical de 64 pixels (blanc opaque en haut, transparent en bas, ou l'inverse),
/// gardé dans le contexte : teinté, il donne le reflet du haut d'un relief ou l'ombre du bas.
fn gradient(ctx: &egui::Context, downward: bool) -> egui::TextureId {
    let id = egui::Id::unique(("po-degrade", downward));
    if let Some(handle) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return handle.id();
    }
    let pixels: Vec<Color32> = (0..64u32)
        .map(|y| {
            let t = y as f32 / 63.0;
            let a = if downward { 1.0 - t } else { t };
            // Une courbe douce : le reflet se concentre près du bord.
            Color32::from_white_alpha((a * a * 255.0).round() as u8)
        })
        .collect();
    let image = egui::ColorImage::new([1, 64], pixels);
    let handle = ctx.load_texture("po-degrade", image, egui::TextureOptions::LINEAR);
    let texture = handle.id();
    ctx.data_mut(|d| d.insert_temp(id, handle));
    texture
}

fn gradient_shape(
    ctx: &egui::Context,
    rect: egui::Rect,
    radius: CornerRadius,
    tint: Color32,
    top: bool,
) -> egui::Shape {
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    egui::epaint::RectShape::filled(rect, radius, tint).with_texture(gradient(ctx, top), uv).into()
}

/// Le relief d'une surface : un reflet clair en haut et une ombre légère en bas. L'interface est
/// plate depuis la refonte du 15 décembre 2026 ; gardé pour les aperçus qui imitent un rendu.
pub fn paint_relief(painter: &egui::Painter, rect: egui::Rect, radius: CornerRadius, strength: f32) {
    let ctx = painter.ctx();
    let light = Color32::from_white_alpha((20.0 * strength).round().clamp(0.0, 255.0) as u8);
    let dark = Color32::from_black_alpha((55.0 * strength).round().clamp(0.0, 255.0) as u8);
    painter.add(gradient_shape(ctx, rect, radius, light, true));
    painter.add(gradient_shape(ctx, rect, radius, dark, false));
}

/// Une ombre portée douce sous `rect`.
pub fn paint_shadow(
    painter: &egui::Painter,
    rect: egui::Rect,
    radius: CornerRadius,
    offset: i8,
    blur: u8,
    color: Color32,
) {
    let shadow = Shadow { offset: [0, offset], blur, spread: 0, color };
    painter.add(shadow.as_shape(rect, radius));
}

/// Une lueur colorée autour de `rect` (l'Aperçu en vert, le Direct en rouge, l'or d'une sélection).
pub fn paint_glow(painter: &egui::Painter, rect: egui::Rect, radius: CornerRadius, color: Color32, strength: f32) {
    let alpha = (strength * 255.0).round().clamp(0.0, 255.0) as u8;
    let shadow = Shadow { offset: [0, 0], blur: 22, spread: 1, color: color.gamma_multiply_u8(alpha) };
    painter.add(shadow.as_shape(rect, radius));
}

/// Le fond de la fenêtre, uni.
pub fn paint_backdrop(painter: &egui::Painter, rect: egui::Rect) {
    painter.rect_filled(rect, CornerRadius::ZERO, BG);
}

/// Le fond de la régie : la couleur des filets, qui se voit dans l'espace d'un point laissé entre
/// les panneaux.
pub fn paint_seams(painter: &egui::Painter, rect: egui::Rect) {
    painter.rect_filled(rect, CornerRadius::ZERO, BORDER);
}

/// Un panneau principal de la régie : plat, collé à ses voisins par un filet (l'espace `outer`
/// laisse voir le fond peint par [`paint_seams`]). `inner` : la marge intérieure, sous l'en-tête.
pub fn card_frame(inner: i8, outer: Margin) -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(Margin { left: inner, right: inner, top: 0, bottom: inner })
        .outer_margin(outer)
}

/// La bande d'en-tête d'un panneau principal (façon ProPresenter) : un titre en petites capitales
/// sur une bande sombre de toute la largeur, et ce que `right` ajoute à droite. `inner` : la marge
/// intérieure du panneau (la bande la déborde). À appeler en premier dans le panneau.
pub fn panel_header(ui: &mut egui::Ui, inner: f32, title: &str, right: impl FnOnce(&mut egui::Ui)) {
    let full = ui.max_rect().expand2(egui::vec2(inner, 0.0));
    let top = egui::pos2(full.min.x, ui.cursor().min.y);
    let band = egui::Rect::from_min_size(top, egui::vec2(full.width(), HEADER_HEIGHT));
    ui.painter().rect_filled(band, CornerRadius::ZERO, HEADER);
    ui.painter().hline(band.x_range(), band.max.y - 0.5, Stroke::new(1.0, BORDER));
    let (row, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), HEADER_HEIGHT), egui::Sense::hover());
    let mut child =
        ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
    child.label(egui::RichText::new(title.to_uppercase()).font(semibold(10.5)).color(MUTED).extra_letter_spacing(0.6));
    child.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    ui.add_space(8.0);
}

/// La hauteur de l'en-tête d'une page ([`page_header`]).
pub const PAGE_HEADER: f32 = 32.0;

/// L'en-tête d'une page de travail : son nom en clair, un détail discret, et ce que `right` ajoute à
/// droite (ses commandes). Plus haut que la bande d'un panneau, sans capitales : c'est le titre de la
/// page, écrit une seule fois. `inner` : la marge intérieure du panneau (la bande la déborde).
pub fn page_header(ui: &mut egui::Ui, inner: f32, title: &str, detail: &str, right: impl FnOnce(&mut egui::Ui)) {
    let full = ui.max_rect().expand2(egui::vec2(inner, 0.0));
    let top = egui::pos2(full.min.x, ui.cursor().min.y);
    let band = egui::Rect::from_min_size(top, egui::vec2(full.width(), PAGE_HEADER));
    ui.painter().rect_filled(band, CornerRadius::ZERO, HEADER);
    ui.painter().hline(band.x_range(), band.max.y - 0.5, Stroke::new(1.0, BORDER));
    let (row, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), PAGE_HEADER), egui::Sense::hover());
    let mut child =
        ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
    child.spacing_mut().item_spacing.x = 8.0;
    child.add(egui::Label::new(egui::RichText::new(title).font(semibold(13.5)).color(TEXT)).selectable(false));
    child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        right(ui);
        if !detail.is_empty() {
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let text = egui::RichText::new(detail).font(regular(11.5)).color(MUTED);
                ui.add(egui::Label::new(text).truncate().selectable(false));
            });
        }
    });
    ui.add_space(8.0);
}

/// Où s'ouvre une fenêtre de l'application (son bord haut, au milieu) : sous la barre du haut.
pub fn dialog_pos(ctx: &egui::Context) -> egui::Pos2 {
    let r = ctx.content_rect();
    egui::pos2(r.center().x, r.min.y + (r.height() * 0.12).min(90.0))
}

/// Le reflet du haut d'une carte principale : sans effet depuis la refonte (panneaux plats).
pub fn card_sheen(_ui: &egui::Ui, _inner: f32) {}

/// Les polices (Inter en quatre graisses) et le style de toute l'interface.
pub fn install(ctx: &egui::Context, fonts_dir: &std::path::Path) {
    ctx.set_fonts(font_definitions(fonts_dir));

    let radius = CornerRadius::same(RADIUS);
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = SURFACE;
    v.window_stroke = Stroke::new(1.0, BORDER_STRONG);
    v.window_corner_radius = CornerRadius::same(RADIUS_WINDOW);
    v.window_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(140) };
    v.popup_shadow = Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha(120) };
    v.menu_corner_radius = CornerRadius::same(RADIUS_WINDOW);
    v.extreme_bg_color = WELL;
    v.faint_bg_color = SURFACE;
    v.code_bg_color = WELL;
    v.hyperlink_color = ACCENT;
    v.warn_fg_color = WARN;
    v.error_fg_color = PGM;
    v.selection.bg_fill = ACCENT.gamma_multiply(0.22);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.text_cursor.stroke = Stroke::new(2.0, ACCENT);
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;
    v.striped = false;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = PANEL;
    w.noninteractive.weak_bg_fill = PANEL;
    w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    w.noninteractive.corner_radius = radius;

    w.inactive.bg_fill = RAISED;
    w.inactive.weak_bg_fill = RAISED;
    w.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    w.inactive.corner_radius = radius;
    w.inactive.expansion = 0.0;

    w.hovered.bg_fill = HOVER;
    w.hovered.weak_bg_fill = HOVER;
    w.hovered.bg_stroke = Stroke::new(1.0, BORDER_STRONG);
    w.hovered.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    w.hovered.corner_radius = radius;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = rgb(0x26, 0x36, 0x5a);
    w.active.weak_bg_fill = rgb(0x26, 0x36, 0x5a);
    w.active.bg_stroke = Stroke::new(1.0, ACCENT);
    w.active.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    w.active.corner_radius = radius;
    w.active.expansion = 0.0;

    w.open = w.hovered;

    // Un seul thème, sombre, quel que soit celui de Windows : une régie se lit dans le noir.
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.visuals = v.clone();
        let c = compact();
        let pick = |normal: f32, small: f32| if c { small } else { normal };
        s.text_styles = [
            (TextStyle::Small, regular(pick(11.5, 11.0))),
            (TextStyle::Body, regular(pick(13.5, 12.0))),
            (TextStyle::Button, medium(pick(13.0, 12.0))),
            (TextStyle::Heading, semibold(pick(17.0, 14.5))),
            (TextStyle::Monospace, FontId::monospace(pick(12.5, 12.0))),
        ]
        .into();
        let sp = &mut s.spacing;
        sp.item_spacing = Vec2::new(pick(8.0, 6.0), pick(6.0, 4.0));
        // Les contrôles d'egui (listes, champs, valeurs) à la hauteur du bouton ordinaire (`widgets::Size`).
        sp.button_padding = Vec2::new(pick(10.0, 8.0), pick(4.0, 3.0));
        sp.interact_size = Vec2::new(pick(36.0, 32.0), pick(26.0, CONTROL_HEIGHT));
        sp.slider_width = pick(150.0, 130.0);
        sp.slider_rail_height = 4.0;
        sp.combo_width = pick(160.0, 140.0);
        sp.icon_width = pick(16.0, 15.0);
        sp.icon_width_inner = pick(9.0, 8.0);
        sp.icon_spacing = pick(6.0, 5.0);
        sp.menu_margin = Margin::same(if c { 5 } else { 6 });
        sp.window_margin = Margin::same(if c { 10 } else { 12 });
        sp.indent = pick(16.0, 14.0);
        sp.scroll.bar_width = 6.0;
        sp.scroll.floating = true;
        s.interaction.tooltip_delay = 0.35;
    });
}
