//! La mise en page des habillages, sur fond transparent : les **lower thirds** et les
//! **sous-titres** (`po_design::graphics`). Leur entrée et leur sortie (fondu, glissement,
//! révélation, mot à mot) sont des images comme les autres : [`graphic_frame`].

use po_design::full_frame::FullFrame;
use po_design::graphics::{
    Accent, Entrance, Fill, Font, LowerThirdStyle, LowerThirdText, Motion, Side, SubtitleLook, SubtitleStyle,
};
use po_design::{Align, BandPosition, Direction, Rgba, SlideSource};

use crate::display::{Anchor as TextAnchor, Group, Item, Stop, TextLine, TextOutline, TextShadow};
use crate::fit::{FontSpec, balanced_lines};
use crate::fonts::Fonts;
use crate::full_frame::layout_full_frame;
use crate::room::Slide;
use crate::verse_card::layout_verse_card;

/// Un habillage mis en page : la boîte (fond, filet) et les lignes de texte, avec la fin de
/// chaque mot (pour l'entrée mot à mot).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Graphic {
    pub width: f32,
    pub height: f32,
    /// Le rectangle de l'habillage (x, y, largeur, hauteur).
    pub rect: [f32; 4],
    pub backing: Vec<Item>,
    pub lines: Vec<(TextLine, Vec<f32>)>,
}

impl Graphic {
    /// Tous les éléments, sans animation.
    pub fn items(&self) -> Vec<Item> {
        let mut items = self.backing.clone();
        items.extend(self.lines.iter().map(|(line, _)| Item::Text(line.clone())));
        items
    }

    pub fn is_empty(&self) -> bool {
        self.backing.is_empty() && self.lines.is_empty()
    }
}

pub(crate) fn scaled_font(fonts: &mut Fonts, font: &Font, k: f32) -> (String, f32, f32) {
    (fonts.resolve_family(&font.family), (font.size * k).round().max(6.0), font.letter_spacing * k)
}

fn transform(text: &str, font: &Font) -> String {
    if font.uppercase { text.to_uppercase() } else { text.to_string() }
}

/// La fin de chaque mot d'une ligne posée (abscisses absolues, du bord de départ).
fn word_ends(fonts: &mut Fonts, line: &TextLine) -> Vec<f32> {
    let left = match line.anchor {
        TextAnchor::Start => line.x,
        TextAnchor::Middle => line.x - line.width / 2.0,
        TextAnchor::End => line.x - line.width,
    };
    // La largeur du début de la ligne jusqu'au mot.
    let mut ends = Vec::new();
    let mut offset = 0;
    for word in line.text.split(' ') {
        offset += word.len();
        if !word.is_empty() {
            let before = &line.text[..offset];
            ends.push(left + fonts.qt_advance(before, &line.family, line.weight, line.size, line.letter_spacing));
        }
        offset += 1;
    }
    ends
}

/// Une ligne posée, avec les fins de ses mots.
#[allow(clippy::too_many_arguments)]
pub(crate) fn line(
    fonts: &mut Fonts,
    text: &str,
    family: &str,
    font: &Font,
    size: f32,
    spacing: f32,
    x: f32,
    anchor: TextAnchor,
    baseline: f32,
    k: f32,
) -> (TextLine, Vec<f32>) {
    let width = fonts.qt_advance(text, family, font.weight, size, spacing);
    let shadow = font.shadow.map(|(color, blur)| TextShadow { color, blur: blur * k, dx: 0.0, dy: (2.0 * k).round() });
    let outline = font.outline.map(|(color, width)| TextOutline { color, width: (width * k).max(1.0) });
    let line = TextLine {
        text: text.to_string(),
        x,
        baseline,
        anchor,
        size,
        family: family.to_string(),
        weight: font.weight,
        color: font.color,
        width,
        letter_spacing: spacing,
        advance_scale: 1.0,
        shadow,
        outline,
    };
    let ends = word_ends(fonts, &line);
    (line, ends)
}

fn fill_items(fill: Fill, rect: [f32; 4], radius: f32) -> Vec<Item> {
    let [x, y, w, h] = rect;
    match fill {
        Fill::None => Vec::new(),
        Fill::Solid { color } => vec![Item::Rect { x, y, w, h, radius, color }],
        Fill::Gradient { from, to } => {
            // Un dégradé dans une boîte arrondie : les coins sont rognés par un groupe découpé.
            let gradient = Item::LinearGradient {
                x,
                y,
                w,
                h,
                from: [x, y],
                to: [x + w, y],
                stops: vec![Stop { at: 0.0, color: from }, Stop { at: 1.0, color: to }],
            };
            vec![gradient]
        }
    }
}

fn accent_item(accent: &Accent, rect: [f32; 4], k: f32) -> Item {
    let [x, y, w, h] = rect;
    let t = (accent.thickness * k).max(1.0);
    let (ax, ay, aw, ah) = match accent.side {
        Side::Left => (x, y, t, h),
        Side::Top => (x, y, w, t),
        Side::Bottom => (x, y + h - t, w, t),
    };
    Item::Rect { x: ax, y: ay, w: aw, h: ah, radius: 0.0, color: accent.color }
}

/// Un lower third, sur un écran `width` × `height`.
pub fn layout_lower_third(
    fonts: &mut Fonts,
    text: &LowerThirdText,
    style: &LowerThirdStyle,
    width: f32,
    height: f32,
) -> Graphic {
    let mut graphic = Graphic { width, height, ..Graphic::default() };
    if text.is_empty() {
        return graphic;
    }
    let k = height / 1080.0;
    let safe_x = width * style.safe_area / 100.0;
    let safe_y = height * style.safe_area / 100.0;
    let (pad_x, pad_y) = (style.padding.0 * k, style.padding.1 * k);
    let max_inner = if style.width > 0.0 {
        (width * style.width / 100.0).min(width - 2.0 * safe_x) - 2.0 * pad_x
    } else {
        (width * 0.7).min(width - 2.0 * safe_x) - 2.0 * pad_x
    };
    // Les deux champs, dans l'ordre choisi ; chacun sur deux lignes au plus.
    let mut blocks = Vec::new();
    let fields = [(&text.title, &style.title), (&text.subtitle, &style.subtitle)];
    let order: [usize; 2] = if style.subtitle_first { [1, 0] } else { [0, 1] };
    for i in order {
        let (value, font) = fields[i];
        let value = transform(value.trim(), font);
        if value.is_empty() {
            continue;
        }
        let (family, mut size, spacing) = scaled_font(fonts, font, k);
        let mut lines;
        loop {
            let spec = FontSpec { family: &family, weight: font.weight, letter_spacing: spacing };
            lines = balanced_lines(fonts, &value, spec, size, max_inner.max(40.0));
            if lines.len() <= 2 || size <= 10.0 * k {
                break;
            }
            size -= 1.0;
        }
        blocks.push((font, family, size, spacing, lines));
    }
    // Les dimensions du texte.
    let gap = (8.0 * k).round();
    let mut text_w: f32 = 0.0;
    let mut text_h = 0.0;
    for (n, (font, family, size, spacing, lines)) in blocks.iter().enumerate() {
        let m = fonts.qt_metrics(family, font.weight, *size);
        for l in lines {
            text_w = text_w.max(fonts.qt_advance(l, family, font.weight, *size, *spacing));
        }
        text_h += m.height as f32 + m.line_spacing as f32 * font.line_height.max(1.0) * (lines.len() as f32 - 1.0);
        if n + 1 < blocks.len() {
            text_h += gap;
        }
    }
    let box_w = if style.width > 0.0 { max_inner + 2.0 * pad_x } else { text_w + 2.0 * pad_x };
    let accent_w = style.accent.filter(|a| a.side == Side::Left).map_or(0.0, |a| a.thickness * k);
    let box_w = box_w + accent_w;
    let box_h = text_h + 2.0 * pad_y;
    let (fx, fy) = style.anchor.factors();
    let x = safe_x + (width - 2.0 * safe_x - box_w) * fx + style.offset.0 * k;
    let y = safe_y + (height - 2.0 * safe_y - box_h) * fy + style.offset.1 * k;
    let rect = [x, y, box_w, box_h];
    graphic.rect = rect;
    graphic.backing = fill_items(style.fill, rect, style.radius * k);
    if let Some(accent) = &style.accent {
        graphic.backing.push(accent_item(accent, rect, k));
    }
    let (tx, anchor) = match style.align {
        Align::Left => (x + accent_w + pad_x, TextAnchor::Start),
        Align::Center => (x + accent_w + (box_w - accent_w) / 2.0, TextAnchor::Middle),
        Align::Right => (x + box_w - pad_x, TextAnchor::End),
    };
    let mut top = y + pad_y;
    for (font, family, size, spacing, lines) in &blocks {
        let m = fonts.qt_metrics(family, font.weight, *size);
        let step = m.line_spacing as f32 * font.line_height.max(1.0);
        for (i, l) in lines.iter().enumerate() {
            let baseline = top + m.ascent as f32 + i as f32 * step;
            graphic.lines.push(line(fonts, l, family, font, *size, *spacing, tx, anchor, baseline, k));
        }
        top += m.height as f32 + step * (lines.len() as f32 - 1.0) + gap;
    }
    if style.opacity < 1.0 {
        let opacity = style.opacity.clamp(0.0, 1.0);
        let all = graphic.items();
        graphic.backing = vec![Item::Group(Group { opacity, ..Group::plain(all) })];
        graphic.lines.clear();
    }
    graphic
}

/// Le sous-titre d'un slide : **tout son texte**, comme les autres sorties (demande du 12 novembre
/// 2026 : le texte n'est plus coupé en morceaux qu'on fait avancer). `layout_subtitle` ajoute des
/// lignes, puis réduit la taille, pour qu'il tienne en entier.
pub fn subtitle_chunks(_fonts: &mut Fonts, text: &str, style: &SubtitleStyle) -> Vec<String> {
    let text = po_text::py::strip(text);
    if text.is_empty() {
        return Vec::new();
    }
    // Plein écran, les vers d'un cantique gardent leurs lignes, comme en salle.
    if style.look.full_screen() {
        return vec![transform(text, &style.font)];
    }
    vec![po_text::words(&transform(text, &style.font)).join(" ")]
}

/// Les marges intérieures d'un sous-titre (horizontale, verticale) à la taille `size` : elles
/// suivent le texte, pour qu'un grand sous-titre garde une boîte aussi aérée qu'un petit.
fn subtitle_pad(look: SubtitleLook, size: f32) -> (f32, f32) {
    match look {
        SubtitleLook::Translucent | SubtitleLook::Light => (0.8 * size, 0.38 * size),
        SubtitleLook::BoxPerLine | SubtitleLook::Highlight => (0.36 * size, 0.12 * size),
        SubtitleLook::Bar => (0.0, 0.42 * size),
        SubtitleLook::Cinema => (0.0, 0.2 * size),
        SubtitleLook::SideBar => (0.75 * size, 0.36 * size),
        SubtitleLook::Pill => (1.0 * size, 0.32 * size),
        SubtitleLook::Glass | SubtitleLook::Framed => (0.85 * size, 0.4 * size),
        SubtitleLook::Gradient => (0.8 * size, 0.38 * size),
        SubtitleLook::Tag => (0.7 * size, 0.3 * size),
        SubtitleLook::FadedBand => (0.0, 0.42 * size),
        // Le souligné : de la place sous le texte pour son trait.
        SubtitleLook::Underline => (0.0, 0.3 * size),
        SubtitleLook::FullScreen | SubtitleLook::Transparent | SubtitleLook::Outline | SubtitleLook::Neon => (0.0, 0.0),
        // La carte compte ses marges elle-même (`verse_card`).
        SubtitleLook::VerseCard => (0.0, 0.0),
    }
}

/// La taille du texte et ses lignes équilibrées, dans une zone haute de `room` : `inner` est la
/// largeur du texte à une taille donnée, `around` la hauteur de ce qui l'entoure (marges, référence).
/// `start` : la taille de départ, l'espacement des lettres et l'échelle de l'écran.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fit_lines(
    fonts: &mut Fonts,
    text: &str,
    style: &SubtitleStyle,
    family: &str,
    (start, spacing, k): (f32, f32, f32),
    room: f32,
    inner: impl Fn(f32) -> f32,
    around: impl Fn(&mut Fonts, f32) -> f32,
) -> (f32, Vec<String>) {
    let max_lines = style.max_lines.clamp(1, 3);
    // Au-delà de `max_lines` lignes, la taille ne descend pas sous 72 % de la sienne tant que le
    // texte tient dans sa zone : on préfère des lignes de plus à des lettres trop petites.
    let soft_floor = (start * 0.72).max(12.0 * k);
    let mut size = start;
    loop {
        let spec = FontSpec { family, weight: style.font.weight, letter_spacing: spacing };
        let lines = balanced_lines(fonts, text, spec, size, inner(size).max(40.0));
        let m = fonts.qt_metrics(family, style.font.weight, size);
        let step = m.line_spacing as f32 * style.font.line_height.max(1.0);
        let block = m.height as f32 + step * (lines.len() as f32 - 1.0) + around(fonts, size);
        let fits = block <= room;
        if (fits && (lines.len() <= max_lines || size <= soft_floor)) || size <= 12.0 * k {
            return (size, lines);
        }
        size -= 1.0;
    }
}

/// Un sous-titre sur un écran `width` × `height`, en lignes équilibrées. Jusqu'à `style.max_lines`
/// lignes il garde sa taille (ou presque) ; un texte plus long prend plus de lignes, et la taille
/// baisse seulement s'il ne tient pas dans sa zone (la moitié de l'écran, l'écran entier au centre).
pub fn layout_subtitle(fonts: &mut Fonts, text: &str, style: &SubtitleStyle, width: f32, height: f32) -> Graphic {
    layout_subtitle_with_reference(fonts, text, "", style, width, height)
}

/// L'écart entre le texte et la référence, à la taille `size` : plus large avec un filet entre
/// les deux.
fn reference_gap(style: &SubtitleStyle, size: f32) -> f32 {
    match style.look {
        SubtitleLook::Tag => 0.18 * size,
        SubtitleLook::Underline => 0.5 * size,
        _ if subtitle_rule(style) => 0.6 * size,
        _ => 0.3 * size,
    }
}

/// Les marges de la boîte à part de la référence (boîtes par ligne, étiquette) ; aucune : la
/// référence est dans la boîte du texte, ou sans boîte.
fn reference_box_pad(look: SubtitleLook, size: f32) -> Option<(f32, f32)> {
    match look {
        SubtitleLook::BoxPerLine | SubtitleLook::Highlight => Some(subtitle_pad(look, size)),
        SubtitleLook::Tag => Some((0.34 * size, 0.1 * size)),
        _ => None,
    }
}

/// Un filet court entre le texte et la référence (la bande pleine largeur l'a en haut, le filet
/// latéral sur le côté ; les boîtes par ligne n'en ont pas).
fn subtitle_rule(style: &SubtitleStyle) -> bool {
    style.accent.is_some()
        && !matches!(
            style.look,
            SubtitleLook::Bar
                | SubtitleLook::BoxPerLine
                | SubtitleLook::Highlight
                | SubtitleLook::SideBar
                | SubtitleLook::Framed
                | SubtitleLook::Gradient
                | SubtitleLook::Underline
                | SubtitleLook::Tag
                | SubtitleLook::VerseCard
        )
}

/// [`layout_subtitle`], avec la **référence** du slide (« Jean 3:16 », « 47-0412 · E-12 ») en
/// petit sous le texte (demande du 12 novembre 2026). Vide : pas de ligne.
///
/// L'alignement range le texte et sa boîte à gauche, au centre ou à droite de la largeur utile ;
/// la référence prend sa couleur (l'or des modèles à boîte), et un filet peut la séparer du texte.
pub fn layout_subtitle_with_reference(
    fonts: &mut Fonts,
    text: &str,
    reference: &str,
    style: &SubtitleStyle,
    width: f32,
    height: f32,
) -> Graphic {
    let mut graphic = Graphic { width, height, ..Graphic::default() };
    let text = transform(po_text::py::strip(text), &style.font);
    if text.is_empty() {
        return graphic;
    }
    if style.look.full_screen() {
        // La mise en page du plein cadre : tout l'écran, à la plus grande taille qui tient.
        let slide = Slide::new(text, reference, SlideSource::Custom);
        let list = layout_full_frame(fonts, &slide, &FullFrame::of_subtitles(style), width, height);
        graphic.rect = list.stage;
        graphic.lines = list.text_lines().map(|l| (l.clone(), word_ends(fonts, l))).collect();
        return graphic;
    }
    // La référence, sauf si le style la cache.
    let reference = if style.show_reference { po_text::py::strip(reference).to_string() } else { String::new() };
    if style.look == SubtitleLook::VerseCard {
        return layout_verse_card(fonts, &text, &reference, style, width, height);
    }
    let k = height / 1080.0;
    let ref_scale = style.reference_scale.clamp(0.3, 1.0);
    let (family, start, spacing) = scaled_font(fonts, &style.font, k);
    // La zone utile : centrée dans l'écran, `style.width` % de sa largeur.
    let zone_w = (width * style.width.clamp(20.0, 100.0) / 100.0).min(width);
    let zone_x = (width - zone_w) / 2.0;
    let margin = height * style.margin / 100.0;
    let room = match style.position {
        BandPosition::Center => height - 2.0 * margin,
        BandPosition::Top | BandPosition::Bottom => height / 2.0 - margin,
    };
    // La hauteur de la ligne de référence (et de son écart avec le texte) à la taille `size`.
    let reference_h = |fonts: &mut Fonts, size: f32| -> f32 {
        if reference.is_empty() {
            return 0.0;
        }
        let rpy = reference_box_pad(style.look, size).map_or(0.0, |p| p.1);
        let r = fonts.qt_metrics(&family, style.font.weight, (size * ref_scale).max(10.0 * k));
        r.height as f32 + reference_gap(style, size) + 2.0 * rpy
    };
    let (size, lines) = fit_lines(
        fonts,
        &text,
        style,
        &family,
        (start, spacing, k),
        room,
        |size| zone_w - 2.0 * subtitle_pad(style.look, size).0,
        |fonts, size| 2.0 * subtitle_pad(style.look, size).1 + reference_h(fonts, size),
    );
    let (pad_x, pad_y) = subtitle_pad(style.look, size);
    let m = fonts.qt_metrics(&family, style.font.weight, size);
    let step = m.line_spacing as f32 * style.font.line_height.max(1.0);
    let text_h = m.height as f32 + step * (lines.len() as f32 - 1.0);
    let block_h = text_h + 2.0 * pad_y + reference_h(fonts, size);
    let top = match style.position {
        BandPosition::Top => margin,
        BandPosition::Center => (height - block_h) / 2.0,
        BandPosition::Bottom => height - margin - block_h,
    };
    // Le point d'accroche du texte, et le bord gauche d'une boîte de largeur `w` (texte compris).
    let (tx, anchor) = match style.align {
        Align::Left => (zone_x + pad_x, TextAnchor::Start),
        Align::Center => (width / 2.0, TextAnchor::Middle),
        Align::Right => (zone_x + zone_w - pad_x, TextAnchor::End),
    };
    let box_x = |w: f32| match style.align {
        Align::Left => zone_x,
        Align::Center => width / 2.0 - w / 2.0 - pad_x,
        Align::Right => zone_x + zone_w - w - 2.0 * pad_x,
    };
    let widths: Vec<f32> =
        lines.iter().map(|l| fonts.qt_advance(l, &family, style.font.weight, size, spacing)).collect();
    // La référence : même police, plus petite, dans sa couleur, sous le texte.
    let ref_size = (size * ref_scale).max(10.0 * k);
    let ref_spacing = spacing * ref_scale;
    let rm = fonts.qt_metrics(&family, style.font.weight, ref_size);
    let ref_w = if reference.is_empty() {
        0.0
    } else {
        fonts.qt_advance(&reference, &family, style.font.weight, ref_size, ref_spacing)
    };
    let gap = reference_gap(style, size);
    // Une référence dans sa propre boîte commence sous la boîte du texte et sa marge.
    let ref_pad = reference_box_pad(style.look, size);
    let ref_top = top + pad_y + text_h + gap + ref_pad.map_or(0.0, |(_, rpy)| pad_y + rpy);
    // La boîte de la référence : de la largeur de son texte, accrochée comme lui.
    let ref_box = |(rpx, rpy): (f32, f32)| -> [f32; 4] {
        let x = match anchor {
            TextAnchor::Start => tx - rpx,
            TextAnchor::Middle => tx - ref_w / 2.0 - rpx,
            TextAnchor::End => tx - ref_w - rpx,
        };
        [x, ref_top - rpy, ref_w + 2.0 * rpx, rm.height as f32 + 2.0 * rpy]
    };
    let text_widest = widths.iter().copied().fold(0.0, f32::max);
    let widest = widths.iter().copied().fold(ref_w, f32::max);
    graphic.rect = if matches!(style.look, SubtitleLook::Bar | SubtitleLook::FadedBand) {
        [0.0, top, width, block_h]
    } else if style.look == SubtitleLook::Cinema {
        // Le dégradé déborde du texte et rejoint le bord de l'image (en haut ou en bas).
        let fade = 1.6 * size;
        match style.position {
            BandPosition::Bottom => [0.0, top - fade, width, height - (top - fade)],
            BandPosition::Top => [0.0, 0.0, width, top + block_h + fade],
            BandPosition::Center => [0.0, top - fade, width, block_h + 2.0 * fade],
        }
    } else {
        [box_x(widest), top, widest + 2.0 * pad_x, block_h]
    };
    match style.look {
        SubtitleLook::Translucent | SubtitleLook::Light => {
            let [x, y, w, h] = graphic.rect;
            let radius = (0.24 * size).max(4.0 * k);
            graphic.backing.push(Item::Rect { x, y, w, h, radius, color: style.box_color });
        }
        SubtitleLook::Pill => {
            // Des bouts tout ronds à la hauteur d'une ligne (un bloc de plusieurs lignes garde des
            // coins très arrondis, sans devenir un ovale).
            let [x, y, w, h] = graphic.rect;
            let radius = ((m.height as f32 + 2.0 * pad_y) / 2.0).min(h / 2.0);
            graphic.backing.push(Item::Rect { x, y, w, h, radius, color: style.box_color });
        }
        SubtitleLook::SideBar => {
            let [x, y, w, h] = graphic.rect;
            let radius = (0.05 * size).max(2.0 * k);
            graphic.backing.push(Item::Rect { x, y, w, h, radius, color: style.box_color });
            if let Some(color) = style.accent {
                // Le filet du côté du texte (à gauche, sauf aligné à droite).
                let t = (0.1 * size).max(3.0 * k).round();
                let ax = if style.align == Align::Right { x + w - t } else { x };
                graphic.backing.push(Item::Rect { x: ax, y, w: t, h, radius: 0.0, color });
            }
        }
        SubtitleLook::Glass => {
            let [x, y, w, h] = graphic.rect;
            let radius = (0.3 * size).max(6.0 * k);
            graphic.backing.push(Item::Rect { x, y, w, h, radius, color: style.box_color });
            // Le reflet : un voile blanc qui s'efface vers le bas, et un liseré clair en haut,
            // tous deux dans la partie droite du bord (hors des coins arrondis).
            let (sx, sw) = (x + radius, (w - 2.0 * radius).max(0.0));
            let sheen = Item::LinearGradient {
                x: sx,
                y,
                w: sw,
                h: h * 0.55,
                from: [sx, y],
                to: [sx, y + h * 0.55],
                stops: vec![
                    Stop { at: 0.0, color: Rgba::new(255, 255, 255, 34) },
                    Stop { at: 1.0, color: Rgba::new(255, 255, 255, 0) },
                ],
            };
            graphic.backing.push(sheen);
            let t = (1.5 * k).max(1.0).round();
            graphic.backing.push(Item::Rect {
                x: sx,
                y,
                w: sw,
                h: t,
                radius: 0.0,
                color: Rgba::new(255, 255, 255, 80),
            });
        }
        SubtitleLook::Cinema => {
            let [x, y, w, h] = graphic.rect;
            let clear = style.box_color.with_alpha(0.0);
            let half = style.box_color.with_alpha(style.box_color.alpha() * 0.55);
            let stops = match style.position {
                BandPosition::Bottom => vec![
                    Stop { at: 0.0, color: clear },
                    Stop { at: 0.45, color: half },
                    Stop { at: 1.0, color: style.box_color },
                ],
                BandPosition::Top => vec![
                    Stop { at: 0.0, color: style.box_color },
                    Stop { at: 0.55, color: half },
                    Stop { at: 1.0, color: clear },
                ],
                BandPosition::Center => vec![
                    Stop { at: 0.0, color: clear },
                    Stop { at: 0.3, color: style.box_color },
                    Stop { at: 0.7, color: style.box_color },
                    Stop { at: 1.0, color: clear },
                ],
            };
            graphic.backing.push(Item::LinearGradient { x, y, w, h, from: [x, y], to: [x, y + h], stops });
        }
        SubtitleLook::Bar => {
            let [x, y, w, h] = graphic.rect;
            graphic.backing.push(Item::Rect { x, y, w, h, radius: 0.0, color: style.box_color });
            if let Some(color) = style.accent {
                let t = (0.07 * size).max(2.0 * k).round();
                graphic.backing.push(Item::Rect { x, y, w, h: t, radius: 0.0, color });
            }
        }
        SubtitleLook::BoxPerLine | SubtitleLook::Highlight => {
            let radius = if style.look == SubtitleLook::Highlight {
                (0.05 * size).max(2.0 * k)
            } else {
                (0.1 * size).max(3.0 * k)
            };
            for (i, w) in widths.iter().enumerate() {
                let y = top + i as f32 * step + (step - m.height as f32).min(0.0);
                graphic.backing.push(Item::Rect {
                    x: box_x(*w),
                    y,
                    w: w + 2.0 * pad_x,
                    h: m.height as f32 + 2.0 * pad_y,
                    radius,
                    color: style.box_color,
                });
            }
            if !reference.is_empty() {
                graphic.backing.push(Item::Rect {
                    x: box_x(ref_w),
                    y: ref_top - pad_y,
                    w: ref_w + 2.0 * pad_x,
                    h: rm.height as f32 + 2.0 * pad_y,
                    radius,
                    color: style.box_color,
                });
            }
        }
        SubtitleLook::Framed => {
            // Le liseré : la boîte dorée, et la boîte sombre posée dessus, un peu plus petite.
            let [x, y, w, h] = graphic.rect;
            let radius = (0.16 * size).max(4.0 * k);
            let t = (0.05 * size).max(2.0 * k).round();
            if let Some(color) = style.accent {
                graphic.backing.push(Item::Rect { x, y, w, h, radius, color });
            }
            let inner = [x + t, y + t, w - 2.0 * t, h - 2.0 * t];
            graphic.backing.push(Item::Rect {
                x: inner[0],
                y: inner[1],
                w: inner[2],
                h: inner[3],
                radius: (radius - t).max(0.0),
                color: style.box_color,
            });
        }
        SubtitleLook::Gradient => {
            let [x, y, w, h] = graphic.rect;
            let to = style.accent.unwrap_or(style.box_color);
            graphic.backing.push(Item::LinearGradient {
                x,
                y,
                w,
                h,
                from: [x, y],
                to: [x + w, y + h],
                stops: vec![Stop { at: 0.0, color: style.box_color }, Stop { at: 1.0, color: to }],
            });
        }
        SubtitleLook::FadedBand => {
            let [x, y, w, h] = graphic.rect;
            let clear = style.box_color.with_alpha(0.0);
            let stops = vec![
                Stop { at: 0.0, color: clear },
                Stop { at: 0.25, color: style.box_color },
                Stop { at: 0.75, color: style.box_color },
                Stop { at: 1.0, color: clear },
            ];
            graphic.backing.push(Item::LinearGradient { x, y, w, h, from: [x, y], to: [x + w, y], stops });
        }
        SubtitleLook::Tag => {
            // La boîte du texte seul, et l'étiquette de la référence dessous, toute ronde.
            let w = text_widest + 2.0 * pad_x;
            let radius = (0.14 * size).max(4.0 * k);
            graphic.backing.push(Item::Rect {
                x: box_x(text_widest),
                y: top,
                w,
                h: text_h + 2.0 * pad_y,
                radius,
                color: style.box_color,
            });
            if let (Some(pad), false) = (ref_pad, reference.is_empty()) {
                let [x, y, w, h] = ref_box(pad);
                let color = style.accent.unwrap_or(style.box_color);
                graphic.backing.push(Item::Rect { x, y, w, h, radius: h / 2.0, color });
            }
        }
        SubtitleLook::Underline => {
            // Le trait sous le texte, de la largeur de sa plus longue ligne.
            if let Some(color) = style.accent {
                let t = (0.08 * size).max(2.0 * k).round();
                let x = match anchor {
                    TextAnchor::Start => tx,
                    TextAnchor::Middle => tx - text_widest / 2.0,
                    TextAnchor::End => tx - text_widest,
                };
                let y = (top + pad_y + text_h + 0.12 * size).round();
                graphic.backing.push(Item::Rect { x, y, w: text_widest, h: t, radius: t / 2.0, color });
            }
        }
        SubtitleLook::FullScreen | SubtitleLook::Transparent | SubtitleLook::Outline | SubtitleLook::Neon => {}
        // Mise en page à part, plus haut.
        SubtitleLook::VerseCard => {}
    }
    // Le filet court entre le texte et la référence, aligné comme eux.
    if let Some(color) = style.accent.filter(|_| subtitle_rule(style) && !reference.is_empty()) {
        let (w, t) = ((1.2 * size).min(widest), (0.06 * size).max(2.0 * k).round());
        let x = match anchor {
            TextAnchor::Start => tx,
            TextAnchor::Middle => tx - w / 2.0,
            TextAnchor::End => tx - w,
        };
        let y = (top + pad_y + text_h + gap / 2.0 - t / 2.0).round();
        graphic.backing.push(Item::Rect { x, y, w, h: t, radius: t / 2.0, color });
    }
    for (i, l) in lines.iter().enumerate() {
        let baseline = top + pad_y + m.ascent as f32 + i as f32 * step;
        graphic.lines.push(line(fonts, l, &family, &style.font, size, spacing, tx, anchor, baseline, k));
    }
    if !reference.is_empty() {
        let mut font = style.font.clone();
        font.uppercase = false;
        font.color = style.reference_color();
        let baseline = ref_top + rm.ascent as f32;
        graphic.lines.push(line(fonts, &reference, &family, &font, ref_size, ref_spacing, tx, anchor, baseline, k));
    }
    graphic
}

fn vector(direction: Direction) -> (f32, f32) {
    match direction {
        Direction::Up => (0.0, -1.0),
        Direction::Down => (0.0, 1.0),
        Direction::Left => (-1.0, 0.0),
        Direction::Right => (1.0, 0.0),
    }
}

/// Le rectangle dévoilé à la part `e` (0 à 1), dans le sens `direction`.
fn revealed(rect: [f32; 4], direction: Direction, e: f32) -> [f32; 4] {
    let [x, y, w, h] = rect;
    match direction {
        Direction::Right => [x, y, w * e, h],
        Direction::Left => [x + w * (1.0 - e), y, w * e, h],
        Direction::Down => [x, y, w, h * e],
        Direction::Up => [x, y + h * (1.0 - e), w, h * e],
    }
}

/// Un habillage à un instant de son entrée (`entering`, `progress` de 0 à 1) ou de sa sortie
/// (`progress` de 0, encore entier, à 1, disparu). Rend les éléments à dessiner.
pub fn graphic_frame(graphic: &Graphic, motion: &Motion, progress: f32, entering: bool) -> Vec<Item> {
    if graphic.is_empty() {
        return Vec::new();
    }
    let p = motion.curve.apply(progress);
    let entrance = if entering { motion.enter } else { motion.exit };
    // `shown` : la part visible (1 = entier).
    let shown = if entering { p } else { 1.0 - p };
    if shown >= 0.999 {
        return graphic.items();
    }
    if shown <= 0.001 {
        return Vec::new();
    }
    let k = graphic.height / 1080.0;
    let [x, y, w, h] = graphic.rect;
    let wrap = |opacity: f32, dx: f32, dy: f32, clip: Option<[f32; 4]>, items: Vec<Item>| {
        Item::Group(Group { opacity, dx, dy, clip, ..Group::plain(items) })
    };
    match entrance {
        Entrance::None => {
            if entering {
                graphic.items()
            } else {
                Vec::new()
            }
        }
        Entrance::Fade => vec![wrap(shown, 0.0, 0.0, None, graphic.items())],
        Entrance::Slide(direction) => {
            let (vx, vy) = vector(direction);
            let distance = if vx != 0.0 { w.min(160.0 * k) } else { h.min(90.0 * k) };
            // Entrée : arrive en allant dans le sens donné ; sortie : repart dans ce sens.
            let travel = if entering { -(1.0 - shown) } else { 1.0 - shown };
            vec![wrap(shown, vx * distance * travel, vy * distance * travel, None, graphic.items())]
        }
        Entrance::Reveal(direction) => {
            let pad = 40.0 * k;
            let outer = [x - pad, y - pad, w + 2.0 * pad, h + 2.0 * pad];
            vec![wrap(1.0, 0.0, 0.0, Some(revealed(outer, direction, shown)), graphic.items())]
        }
        Entrance::WordByWord => {
            if !entering {
                return vec![wrap(shown, 0.0, 0.0, None, graphic.items())];
            }
            // La boîte en fondu sur le premier tiers, puis les mots un à un.
            let mut items = vec![wrap((shown / 0.3).min(1.0), 0.0, 0.0, None, graphic.backing.clone())];
            let total: usize = graphic.lines.iter().map(|(_, ends)| ends.len()).sum();
            let words = if shown <= 0.3 { 0.0 } else { (shown - 0.3) / 0.7 * total as f32 };
            let mut before = 0usize;
            for (text_line, ends) in &graphic.lines {
                let visible = (words - before as f32).clamp(0.0, ends.len() as f32);
                before += ends.len();
                if visible <= 0.0 {
                    continue;
                }
                let full = visible.floor() as usize;
                let left = match text_line.anchor {
                    TextAnchor::Start => text_line.x,
                    TextAnchor::Middle => text_line.x - text_line.width / 2.0,
                    TextAnchor::End => text_line.x - text_line.width,
                };
                let right = if full >= ends.len() {
                    left + text_line.width + 20.0 * k
                } else if full == 0 {
                    left
                } else {
                    ends[full - 1]
                };
                let clip = [left - 20.0 * k, y - h, right - left + 20.0 * k + 6.0 * k, 3.0 * h];
                items.push(wrap(1.0, 0.0, 0.0, Some(clip), vec![Item::Text(text_line.clone())]));
                // Le mot en cours apparaît en fondu.
                let partial = visible - full as f32;
                if full < ends.len() && partial > 0.0 {
                    let next = ends[full];
                    let clip = [right, y - h, next - right + 6.0 * k, 3.0 * h];
                    items.push(wrap(partial, 0.0, 0.0, Some(clip), vec![Item::Text(text_line.clone())]));
                }
            }
            items
        }
    }
}

/// La mire d'une sortie HDMI (F8) : des barres de couleur, un dégradé de gris, un cadre de 5 % et
/// la définition, pour régler le mélangeur ou le vidéoprojecteur.
pub fn test_pattern(width: f32, height: f32) -> crate::display::DisplayList {
    let mut list = crate::display::DisplayList::blank(width, height, Rgba::BLACK);
    let bars = [
        Rgba::rgb(192, 192, 192),
        Rgba::rgb(192, 192, 0),
        Rgba::rgb(0, 192, 192),
        Rgba::rgb(0, 192, 0),
        Rgba::rgb(192, 0, 192),
        Rgba::rgb(192, 0, 0),
        Rgba::rgb(0, 0, 192),
    ];
    let bar_w = width / bars.len() as f32;
    for (i, color) in bars.iter().enumerate() {
        list.items.push(Item::Rect {
            x: i as f32 * bar_w,
            y: 0.0,
            w: bar_w + 1.0,
            h: height * 0.67,
            radius: 0.0,
            color: *color,
        });
    }
    list.items.push(Item::LinearGradient {
        x: 0.0,
        y: height * 0.67,
        w: width,
        h: height * 0.13,
        from: [0.0, 0.0],
        to: [width, 0.0],
        stops: vec![Stop { at: 0.0, color: Rgba::BLACK }, Stop { at: 1.0, color: Rgba::WHITE }],
    });
    // Le cadre de la zone de sécurité (5 %).
    let (mx, my) = (width * 0.05, height * 0.05);
    let t = (height / 540.0).max(1.0);
    for (x, y, w, h) in [
        (mx, my, width - 2.0 * mx, t),
        (mx, height - my - t, width - 2.0 * mx, t),
        (mx, my, t, height - 2.0 * my),
        (width - mx - t, my, t, height - 2.0 * my),
    ] {
        list.items.push(Item::Rect { x, y, w, h, radius: 0.0, color: Rgba::WHITE });
    }
    let k = height / 1080.0;
    let size = (40.0 * k).round();
    let text = format!("Project-On · sortie HDMI · {} × {}", width.round(), height.round());
    list.items.push(Item::Text(TextLine {
        text,
        x: width / 2.0,
        baseline: height * 0.9,
        anchor: TextAnchor::Middle,
        size,
        family: "Inter".into(),
        weight: 600,
        color: Rgba::WHITE,
        width: 0.0,
        letter_spacing: 0.0,
        advance_scale: 1.0,
        shadow: None,
        outline: None,
    }));
    list
}

/// La couleur d'un fond de clé (sortie HDMI vers un mélangeur).
pub fn key_color(name: &str) -> Rgba {
    match name.trim().to_lowercase().as_str() {
        "magenta" => Rgba::rgb(255, 0, 255),
        "blue" | "bleu" => Rgba::rgb(0, 0, 255),
        _ => Rgba::rgb(0, 255, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use po_design::graphics::{builtin_lower_thirds, builtin_subtitles};

    fn fonts() -> Fonts {
        Fonts::from_dirs(&[crate::bundled_fonts_dir()])
    }

    #[test]
    fn every_lower_third_stays_on_screen() {
        let mut fonts = fonts();
        let text = LowerThirdText::new("Frère Jean-Baptiste Mukendi", "Pasteur de l'assemblée de Lubumbashi");
        for (id, _, _, style) in builtin_lower_thirds() {
            for (w, h) in [(1920.0, 1080.0), (1280.0, 720.0)] {
                let g = layout_lower_third(&mut fonts, &text, &style, w, h);
                let [x, y, bw, bh] = g.rect;
                assert!(
                    x >= -0.5 && y >= -0.5 && x + bw <= w + 0.5 && y + bh <= h + 0.5,
                    "{id} hors écran : {:?}",
                    g.rect
                );
                let items = g.items();
                assert!(!items.is_empty(), "{id} vide");
                // Le titre et le sous-titre sont là, dans la boîte.
                for (l, _) in &g.lines {
                    assert!(l.baseline > y && l.baseline < y + bh + 1.0, "{id} : {} hors de la boîte", l.text);
                }
            }
        }
        let empty =
            layout_lower_third(&mut fonts, &LowerThirdText::default(), &builtin_lower_thirds()[0].3, 1920.0, 1080.0);
        assert!(empty.is_empty());
    }

    #[test]
    fn a_subtitle_shows_the_whole_text_of_the_slide() {
        let mut fonts = fonts();
        let text = "Et il arriva, comme il était en prière en un certain lieu, qu'après qu'il eut cessé, \
                    un de ses disciples lui dit : Seigneur, enseigne-nous à prier, comme aussi Jean l'a \
                    enseigné à ses disciples. Et il leur dit : Quand vous priez, dites : Père, que ton nom \
                    soit sanctifié ; que ton règne vienne.";
        for (_, _, style) in builtin_subtitles() {
            let chunks = subtitle_chunks(&mut fonts, text, &style);
            // Un seul sous-titre : tout le texte, rien ne se perd.
            assert_eq!(chunks.len(), 1, "{chunks:?}");
            let g = layout_subtitle(&mut fonts, &chunks[0], &style, 1920.0, 1080.0);
            let shown: Vec<String> = g.lines.iter().map(|(l, _)| l.text.clone()).collect();
            assert_eq!(
                po_text::words(&shown.join(" ")).join(" ").to_lowercase(),
                po_text::words(text).join(" ").to_lowercase()
            );
            assert!(g.lines.len() > style.max_lines, "un long texte prend des lignes de plus");
            assert!(g.rect[1] >= 0.0 && g.rect[1] + g.rect[3] <= 1080.0, "{:?}", g.rect);
            // Un texte court garde sa taille et ses lignes.
            let short = layout_subtitle(&mut fonts, "Que ton règne vienne", &style, 1920.0, 1080.0);
            assert_eq!(short.lines.len(), 1);
            // La référence, en petit sous le texte, dans le cadre du sous-titre.
            let with = layout_subtitle_with_reference(
                &mut fonts,
                "Que ton règne vienne",
                "Matthieu 6:10",
                &style,
                1920.0,
                1080.0,
            );
            assert_eq!(with.lines.len(), 2);
            let (text_line, reference) = (&with.lines[0].0, &with.lines[1].0);
            let card = style.look == SubtitleLook::VerseCard;
            assert_eq!(reference.text, if card { "MATTHIEU 6:10" } else { "Matthieu 6:10" });
            assert!(reference.baseline > text_line.baseline, "sous le texte");
            assert!(reference.size < text_line.size, "plus petite");
            assert!(with.rect[1] + with.rect[3] <= 1080.0 && with.rect[3] > short.rect[3]);
        }
        assert!(subtitle_chunks(&mut fonts, "  ", &builtin_subtitles()[0].2).is_empty());
    }

    #[test]
    fn boxes_follow_the_look() {
        let mut fonts = fonts();
        let text = "Que ton règne vienne, que ta volonté soit faite sur la terre comme au ciel.";
        let mut lay = |look: SubtitleLook| layout_subtitle(&mut fonts, text, &SubtitleStyle::new(look), 1920.0, 1080.0);
        let transparent = lay(SubtitleLook::Transparent);
        assert!(transparent.backing.is_empty() && transparent.lines[0].0.shadow.is_some());
        assert_eq!(lay(SubtitleLook::Translucent).backing.len(), 1, "une bande");
        let outline = lay(SubtitleLook::Outline);
        assert!(outline.backing.is_empty() && outline.lines[0].0.outline.is_some());
        let per_line = lay(SubtitleLook::BoxPerLine);
        assert_eq!(per_line.backing.len(), per_line.lines.len(), "une boîte par ligne");
        let bar = lay(SubtitleLook::Bar);
        assert_eq!(bar.backing.len(), 2, "la bande et son filet");
        assert_eq!((bar.rect[0], bar.rect[2]), (0.0, 1920.0), "toute la largeur");
    }

    #[test]
    fn the_full_screen_model_fills_a_transparent_image_and_keeps_the_verses() {
        let mut fonts = fonts();
        let style = SubtitleStyle::new(SubtitleLook::FullScreen);
        let hymn = "Quel ami fidèle et tendre\nNous avons en Jésus-Christ\nToujours prêt à nous entendre";
        let chunk = subtitle_chunks(&mut fonts, hymn, &style).remove(0);
        assert_eq!(chunk, hymn, "les vers restent");
        let g = layout_subtitle_with_reference(&mut fonts, &chunk, "Cantique 12", &style, 1920.0, 1080.0);
        assert!(g.backing.is_empty(), "le texte seul, rien derrière");
        let shown: Vec<_> = g.lines.iter().map(|(l, _)| l.text.as_str()).collect();
        assert_eq!(shown, [hymn.lines().collect::<Vec<_>>(), vec!["Cantique 12"]].concat());
        let [_, y, _, h] = g.rect;
        assert!((y + h / 2.0 - 540.0).abs() < 1.0, "au milieu : {:?}", g.rect);
        let usual = layout_subtitle(&mut fonts, hymn, &SubtitleStyle::new(SubtitleLook::Transparent), 1920.0, 1080.0);
        assert!(g.lines[0].0.size > 1.8 * usual.lines[0].0.size, "bien plus grand que des sous-titres");
        // Le contour et l'espacement réglés s'appliquent aussi.
        let mut drawn = style.clone();
        drawn.font.outline = Some((Rgba::BLACK, 4.0));
        drawn.font.letter_spacing = 3.0;
        let line = &layout_subtitle(&mut fonts, "Amen", &drawn, 1920.0, 1080.0).lines[0].0;
        assert!(line.outline.is_some() && line.letter_spacing == 3.0);
    }

    #[test]
    fn the_new_subtitle_designs_draw_their_shapes() {
        let mut fonts = fonts();
        let text = "Que ton règne vienne, que ta volonté soit faite sur la terre comme au ciel.";
        let mut lay = |look: SubtitleLook| layout_subtitle(&mut fonts, text, &SubtitleStyle::new(look), 1920.0, 1080.0);
        // Fondu cinéma : un dégradé de toute la largeur qui rejoint le bas de l'image.
        let cinema = lay(SubtitleLook::Cinema);
        assert!(matches!(cinema.backing[..], [Item::LinearGradient { .. }]));
        assert_eq!((cinema.rect[0], cinema.rect[2]), (0.0, 1920.0));
        assert!((cinema.rect[1] + cinema.rect[3] - 1080.0).abs() < 0.5, "jusqu'au bord : {:?}", cinema.rect);
        assert!(cinema.rect[1] < cinema.lines[0].0.baseline - cinema.lines[0].0.size, "le fondu commence au-dessus");
        // Filet latéral : la boîte et le filet à gauche, sur toute sa hauteur.
        let side = lay(SubtitleLook::SideBar);
        let Item::Rect { x, h, w, .. } = side.backing[1] else { panic!("un filet") };
        assert_eq!((x, h), (side.rect[0], side.rect[3]));
        assert!(w < 12.0);
        // Capsule : des bouts ronds.
        let pill = lay(SubtitleLook::Pill);
        let Item::Rect { radius, .. } = pill.backing[0] else { panic!("une boîte") };
        assert!(radius > 30.0, "{radius}");
        // Clair et surligneur : texte foncé sur boîte claire ou dorée.
        let light = lay(SubtitleLook::Light);
        assert!(light.lines[0].0.color.0[0] < 60 && !light.backing.is_empty());
        let marker = lay(SubtitleLook::Highlight);
        assert_eq!(marker.backing.len(), marker.lines.len(), "une boîte par ligne");
        assert!(marker.lines[0].0.color.0[0] < 60);
        // Verre fumé : la boîte, le voile et le liseré.
        let glass = lay(SubtitleLook::Glass);
        assert_eq!(glass.backing.len(), 3);
        assert!(matches!(glass.backing[1], Item::LinearGradient { .. }));
        // Néon : le texte seul, auréolé d'or.
        let neon = lay(SubtitleLook::Neon);
        assert!(neon.backing.is_empty() && neon.lines[0].0.shadow.is_some_and(|s| s.color.0[0] > 200));
        // Cadre doré : le liseré, puis la boîte posée dessus.
        let framed = lay(SubtitleLook::Framed);
        let (Item::Rect { w: outer, .. }, Item::Rect { w: inner, .. }) = (&framed.backing[0], &framed.backing[1])
        else {
            panic!("deux boîtes")
        };
        assert!(inner < outer);
        // Dégradé et bande fondue : des dégradés, la bande sur toute la largeur.
        assert!(matches!(lay(SubtitleLook::Gradient).backing[..], [Item::LinearGradient { .. }]));
        let faded = lay(SubtitleLook::FadedBand);
        assert!(matches!(faded.backing[..], [Item::LinearGradient { .. }]));
        assert_eq!((faded.rect[0], faded.rect[2]), (0.0, 1920.0));
        // Souligné : un trait sous la dernière ligne.
        let under = lay(SubtitleLook::Underline);
        let Item::Rect { y, .. } = under.backing[0] else { panic!("un trait") };
        assert!(y > under.lines.last().unwrap().0.baseline);
        // Étiquette : la boîte du texte, et l'étiquette de la référence sous elle.
        let tagged = layout_subtitle_with_reference(
            &mut fonts,
            text,
            "Matthieu 6:10",
            &SubtitleStyle::new(SubtitleLook::Tag),
            1920.0,
            1080.0,
        );
        let (Item::Rect { y: box_y, h: box_h, .. }, Item::Rect { y: tag_y, .. }) =
            (&tagged.backing[0], &tagged.backing[1])
        else {
            panic!("deux boîtes")
        };
        assert!(tag_y > &(box_y + box_h), "l'étiquette sous la boîte");
        // La référence peut être cachée.
        let mut hidden_reference = SubtitleStyle::new(SubtitleLook::Translucent);
        hidden_reference.show_reference = false;
        let g = layout_subtitle_with_reference(&mut fonts, text, "Jean 3:16", &hidden_reference, 1920.0, 1080.0);
        assert!(g.lines.iter().all(|(l, _)| l.text != "Jean 3:16"));
        // En haut, le fondu cinéma part du haut de l'image.
        let mut top = SubtitleStyle::new(SubtitleLook::Cinema);
        top.position = BandPosition::Top;
        let g = layout_subtitle(&mut fonts, text, &top, 1920.0, 1080.0);
        assert_eq!(g.rect[1], 0.0);
    }

    #[test]
    fn subtitles_follow_their_alignment_and_show_the_reference_in_its_color() {
        let mut fonts = fonts();
        let (text, reference) = ("Que ton règne vienne", "Matthieu 6:10");
        for look in SubtitleLook::ALL {
            let mut style = SubtitleStyle::new(look);
            let mut at = |align: Align| {
                style.align = align;
                layout_subtitle_with_reference(&mut fonts, text, reference, &style, 1920.0, 1080.0)
            };
            let (left, center, right) = (at(Align::Left), at(Align::Center), at(Align::Right));
            for (g, anchor) in [(&left, TextAnchor::Start), (&center, TextAnchor::Middle), (&right, TextAnchor::End)] {
                // Le texte et la référence, accrochés du même côté, au même point ; le ruban de la
                // carte reste au milieu d'elle.
                let (first, under) = (&g.lines[0].0, &g.lines[1].0);
                assert_eq!(first.anchor, anchor, "{look:?}");
                let (under_anchor, x) = if look == SubtitleLook::VerseCard {
                    (TextAnchor::Middle, g.rect[0] + g.rect[2] / 2.0)
                } else {
                    (anchor, first.x)
                };
                assert_eq!(under.anchor, under_anchor, "{look:?}");
                assert!((under.x - x).abs() < 0.01, "{look:?}");
                let [x, _, w, _] = g.rect;
                assert!(x >= -0.5 && x + w <= 1920.5, "{look:?} hors écran : {:?}", g.rect);
            }
            assert!(left.lines[0].0.x < 1920.0 * 0.25 && right.lines[0].0.x > 1920.0 * 0.75, "{look:?}");
            if !matches!(
                look,
                SubtitleLook::Bar | SubtitleLook::Cinema | SubtitleLook::FadedBand | SubtitleLook::FullScreen
            ) {
                assert!(left.rect[0] < center.rect[0] && center.rect[0] < right.rect[0], "{look:?}");
            }
            assert_eq!(center.lines[1].0.color, SubtitleStyle::new(look).reference_color(), "{look:?}");
        }
        // Le modèle semi-transparent : la boîte, et un filet doré entre le texte et la référence.
        let style = SubtitleStyle::new(SubtitleLook::Translucent);
        let g = layout_subtitle_with_reference(&mut fonts, text, reference, &style, 1920.0, 1080.0);
        assert_eq!(g.backing.len(), 2);
        let Item::Rect { y, color, .. } = g.backing[1] else { panic!("un filet") };
        assert_eq!(Some(color), style.accent);
        assert!(y > g.lines[0].0.baseline && y < g.lines[1].0.baseline, "entre le texte et la référence");
        // Une taille plus grande : une boîte plus grande, aussi aérée.
        let mut big = style.clone();
        big.font.size = 72.0;
        let large = layout_subtitle_with_reference(&mut fonts, text, reference, &big, 1920.0, 1080.0);
        assert!(large.rect[3] > g.rect[3] && large.lines[0].0.size > g.lines[0].0.size);
    }

    #[test]
    fn entrances_and_exits() {
        let mut fonts = fonts();
        let text = LowerThirdText::new("Le thème du jour", "Série : la foi");
        for (id, _, _, style) in builtin_lower_thirds() {
            let g = layout_lower_third(&mut fonts, &text, &style, 1920.0, 1080.0);
            let full = g.items();
            // Fin de l'entrée : entier ; début : rien ; fin de la sortie : rien.
            assert_eq!(graphic_frame(&g, &style.motion, 1.0, true), full, "{id}");
            assert!(graphic_frame(&g, &style.motion, 0.0, true).is_empty(), "{id}");
            assert_eq!(graphic_frame(&g, &style.motion, 0.0, false), full, "{id}");
            assert!(graphic_frame(&g, &style.motion, 1.0, false).is_empty(), "{id}");
            // À mi-chemin : quelque chose, mais pas tout.
            let mid = graphic_frame(&g, &style.motion, 0.5, true);
            assert!(!mid.is_empty() && mid != full, "{id}");
        }
        // Mot à mot : le nombre de mots visibles croît.
        let style = builtin_lower_thirds().into_iter().find(|(id, ..)| *id == "lt-anime").unwrap().3;
        let g = layout_lower_third(&mut fonts, &text, &style, 1920.0, 1080.0);
        // Les groupes de texte visibles : aucun tant que la boîte apparaît, puis de plus en plus.
        let words = |p: f32| {
            graphic_frame(&g, &style.motion, p, true)
                .iter()
                .filter(|i| matches!(i, Item::Group(group) if group.items.iter().any(|x| matches!(x, Item::Text(_)))))
                .count()
        };
        assert_eq!(words(0.1), 0);
        assert!(words(0.2) > 0 && words(0.2) <= words(0.4), "{} {}", words(0.2), words(0.4));
    }
}
