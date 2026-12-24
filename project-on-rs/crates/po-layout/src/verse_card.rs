//! La « Carte verte et or » (modèle fourni par l'utilisateur le 24 décembre 2026) : une carte en
//! dégradé cernée d'un liseré, un médaillon au livre ouvert posé sur son bord du haut, et la
//! référence en capitales dans un ruban incliné posé sur son bord du bas.
//!
//! Tout suit la taille du texte et deux couleurs : celle de la boîte (la carte) et celle de l'accent
//! (le liseré, le médaillon et le ruban).

use po_design::graphics::{Font, SubtitleStyle};
use po_design::{Align, BandPosition, Rgba};

use crate::display::{Anchor as TextAnchor, Item, Step, Stop};
use crate::fonts::Fonts;
use crate::graphics::{Graphic, fit_lines, line, scaled_font};

/// La police du ruban : la même quelle que soit celle du texte.
const RIBBON_FAMILY: &str = "Montserrat";
const RIBBON_WEIGHT: u16 = 800;
/// Le ruban et le médaillon sans couleur d'accent (décochée dans les réglages).
const IVORY: Rgba = Rgba::rgb(0xfa, 0xf8, 0xf2);

/// La couleur assombrie (`f` < 1), son opacité gardée.
fn shade(c: Rgba, f: f32) -> Rgba {
    let [r, g, b, a] = c.0;
    let part = |v: u8| (f32::from(v) * f).round().clamp(0.0, 255.0) as u8;
    Rgba::new(part(r), part(g), part(b), a)
}

/// La couleur éclaircie vers le blanc (`f` de 0 à 1), son opacité gardée.
fn tint(c: Rgba, f: f32) -> Rgba {
    let [r, g, b, a] = c.0;
    let part = |v: u8| (f32::from(v) + (255.0 - f32::from(v)) * f).round() as u8;
    Rgba::new(part(r), part(g), part(b), a)
}

/// La même teinte, plus profonde (l'or tire vers l'orangé, un bleu vers le bleu nuit).
fn deepen(c: Rgba) -> Rgba {
    let [r, g, b, a] = c.0;
    let part = |v: u8| (f32::from(v) * f32::from(v) / 255.0 * 0.92).round() as u8;
    Rgba::new(part(r), part(g), part(b), a)
}

/// Un quart de cercle de rayon `r`, du point `p` (partant vers `a`) à l'arrivée (allant vers `b`).
fn quarter(p: [f32; 2], a: [f32; 2], b: [f32; 2], r: f32) -> (Step, [f32; 2]) {
    let k = 0.552_284_8 * r;
    let end = [p[0] + (a[0] + b[0]) * r, p[1] + (a[1] + b[1]) * r];
    let c1 = [p[0] + a[0] * k, p[1] + a[1] * k];
    let c2 = [end[0] - b[0] * k, end[1] - b[1] * k];
    (Step::Cubic([c1[0], c1[1], c2[0], c2[1], end[0], end[1]]), end)
}

const UP: [f32; 2] = [0.0, -1.0];
const DOWN: [f32; 2] = [0.0, 1.0];
const LEFT: [f32; 2] = [-1.0, 0.0];
const RIGHT: [f32; 2] = [1.0, 0.0];

/// Un rectangle aux coins arrondis.
fn rounded([x, y, w, h]: [f32; 4], r: f32) -> Vec<Step> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    vec![
        Step::Move([x + r, y]),
        Step::Line([x + w - r, y]),
        quarter([x + w - r, y], RIGHT, DOWN, r).0,
        Step::Line([x + w, y + h - r]),
        quarter([x + w, y + h - r], DOWN, LEFT, r).0,
        Step::Line([x + r, y + h]),
        quarter([x + r, y + h], LEFT, UP, r).0,
        Step::Line([x, y + r]),
        quarter([x, y + r], UP, RIGHT, r).0,
        Step::Close,
    ]
}

fn disc([cx, cy]: [f32; 2], r: f32) -> Vec<Step> {
    rounded([cx - r, cy - r, 2.0 * r, 2.0 * r], r)
}

/// Un livre ouvert et ses lignes (d'après l'icône « book-open-text » de Lucide, licence ISC),
/// centré en `center`, dans un carré de `size`.
fn book(center: [f32; 2], size: f32) -> Vec<Step> {
    let u = size / 24.0;
    let at = |x: f32, y: f32| [center[0] + (x - 12.0) * u, center[1] + (y - 12.0) * u];
    let mut steps = vec![Step::Move(at(12.0, 7.0)), Step::Line(at(12.0, 21.0))];
    for (x, y) in [(6.0, 8.0), (6.0, 12.0), (16.0, 8.0), (16.0, 12.0)] {
        steps.extend([Step::Move(at(x, y)), Step::Line(at(x + 2.0, y))]);
    }
    // Les deux pages : (le bout du trait, puis le quart de cercle qui le suit).
    let start = at(3.0, 18.0);
    steps.push(Step::Move(start));
    let turns = [
        (start, LEFT, UP, 1.0),
        (at(2.0, 4.0), UP, RIGHT, 1.0),
        (at(8.0, 3.0), RIGHT, DOWN, 4.0),
        (at(12.0, 7.0), UP, RIGHT, 4.0),
        (at(21.0, 3.0), RIGHT, DOWN, 1.0),
        (at(22.0, 17.0), DOWN, LEFT, 1.0),
        (at(15.0, 18.0), LEFT, DOWN, 3.0),
        (at(12.0, 21.0), UP, LEFT, 3.0),
    ];
    for (corner, a, b, r) in turns {
        steps.extend([Step::Line(corner), quarter(corner, a, b, r * u).0]);
    }
    steps.push(Step::Close);
    steps
}

fn filled(steps: Vec<Step>, from: [f32; 2], to: [f32; 2], colors: &[(f32, Rgba)]) -> Item {
    let stops = colors.iter().map(|(at, color)| Stop { at: *at, color: *color }).collect();
    Item::Shape { steps, from, to, stops, stroke: 0.0 }
}

fn drawn(steps: Vec<Step>, color: Rgba, stroke: f32) -> Item {
    Item::Shape { steps, from: [0.0; 2], to: [1.0, 0.0], stops: vec![Stop { at: 0.0, color }], stroke }
}

/// La carte : son ombre, son dégradé, les reflets et le liseré.
fn card(items: &mut Vec<Item>, rect: [f32; 4], size: f32, style: &SubtitleStyle) {
    let [x, y, w, h] = rect;
    let radius = 0.32 * size;
    // Une ombre douce : des contours de plus en plus larges, à peine visibles chacun.
    for i in (1..=14).rev() {
        let grow = 0.035 * size * i as f32;
        let halo = [x - grow, y - grow + 0.12 * size, w + 2.0 * grow, h + 2.0 * grow];
        items.push(Item::Rect {
            x: halo[0],
            y: halo[1],
            w: halo[2],
            h: halo[3],
            radius: radius + grow,
            color: Rgba::new(0, 0, 0, 5),
        });
    }
    let green = style.box_color;
    let gradient = [(0.0, green), (0.45, shade(green, 0.8)), (0.8, shade(green, 0.6)), (1.0, shade(green, 0.5))];
    items.push(filled(rounded(rect, radius), [x, y], [x + w, y + h], &gradient));
    // Un rayon de lumière oblique qui descend du médaillon, et des lueurs floues dans les coins.
    let clear = Rgba::new(255, 255, 255, 0);
    let (top, low) = (x + 0.47 * w, x + 0.24 * w);
    let beam = vec![
        Step::Move([top - 0.12 * w, y]),
        Step::Line([top + 0.06 * w, y]),
        Step::Line([low + 0.06 * w, y + h]),
        Step::Line([low - 0.12 * w, y + h]),
        Step::Close,
    ];
    // Le dégradé va d'un bord du rayon à l'autre, perpendiculairement à lui.
    let (dx, dy) = (low - top, h);
    let across = 0.18 * w * dy / (dx * dx + dy * dy);
    let from = [top - 0.12 * w, y];
    let to = [from[0] + across * dy, from[1] - across * dx];
    items.push(filled(beam, from, to, &[(0.0, clear), (0.55, Rgba::new(255, 255, 255, 24)), (1.0, clear)]));
    for (cx, cy, r, alpha) in [(0.09, 0.62, 0.42, 30), (0.21, 0.74, 0.3, 26), (0.9, 0.72, 0.36, 14)] {
        let (r, cx) = (r * h.min(6.0 * size), x + cx * w);
        let cy = y + cy * h;
        // La lueur reste dans la carte.
        let (left, right) = ((cx - r).max(x), (cx + r).min(x + w));
        let (up, down) = ((cy - r).max(y), (cy + r).min(y + h));
        items.push(Item::RadialGradient {
            x: left,
            y: up,
            w: right - left,
            h: down - up,
            center: [cx, cy],
            radius: r,
            stops: vec![Stop { at: 0.0, color: Rgba::new(255, 255, 255, alpha) }, Stop { at: 1.0, color: clear }],
        });
    }
    if let Some(gold) = style.accent {
        let color = shade(gold, 0.86).with_alpha(gold.alpha() * 0.9);
        items.push(drawn(rounded(rect, radius), color, (0.075 * size).max(1.0)));
    }
}

/// Le médaillon doré et son livre.
fn medallion(items: &mut Vec<Item>, [cx, cy]: [f32; 2], r: f32, gold: Rgba, ink: Rgba) {
    let shadow = [cx, cy + 0.08 * r];
    items.push(drawn(disc(shadow, r), Rgba::new(0, 0, 0, 40), 0.12 * r));
    items.push(filled(
        disc([cx, cy], r),
        [cx - 0.6 * r, cy - 0.8 * r],
        [cx + 0.6 * r, cy + 0.8 * r],
        &[(0.0, tint(gold, 0.42)), (0.55, gold), (1.0, deepen(gold))],
    ));
    items.push(drawn(disc([cx, cy], 0.95 * r), tint(gold, 0.6), 0.1 * r));
    items.push(drawn(book([cx, cy], 1.12 * r), ink, 0.1 * r));
}

/// Le ruban incliné de la référence, dans `rect` (ses pointes comprises).
fn ribbon(items: &mut Vec<Item>, [x, y, w, h]: [f32; 4], gold: Rgba) {
    let lean = 0.24 * h;
    let steps = |dy: f32| {
        vec![
            Step::Move([x + lean, y + dy]),
            Step::Line([x + w, y + dy]),
            Step::Line([x + w - lean, y + h + dy]),
            Step::Line([x, y + h + dy]),
            Step::Close,
        ]
    };
    items.push(drawn(steps(0.05 * h), Rgba::new(0, 0, 0, 40), 0.08 * h));
    let gradient = [(0.0, tint(gold, 0.08)), (0.45, gold), (1.0, deepen(gold))];
    items.push(filled(steps(0.0), [x, y], [x, y + h], &gradient));
}

/// La carte et son texte (`text`, en entier), sur un écran `width` × `height`. Sans référence : pas
/// de ruban.
pub(crate) fn layout_verse_card(
    fonts: &mut Fonts,
    text: &str,
    reference: &str,
    style: &SubtitleStyle,
    width: f32,
    height: f32,
) -> Graphic {
    let mut graphic = Graphic { width, height, ..Graphic::default() };
    let k = height / 1080.0;
    let (family, start, spacing) = scaled_font(fonts, &style.font, k);
    let zone_w = (width * style.width.clamp(20.0, 100.0) / 100.0).min(width);
    let zone_x = (width - zone_w) / 2.0;
    let margin = height * style.margin / 100.0;
    let room = match style.position {
        BandPosition::Center => height - 2.0 * margin,
        BandPosition::Top | BandPosition::Bottom => height / 2.0 - margin,
    };
    let ref_scale = style.reference_scale.clamp(0.3, 1.0);
    let ref_size = |size: f32| (size * ref_scale).max(10.0 * k);
    let badge = style.accent;
    // Tout se compte en tailles de texte : la marge autour du texte, le demi-médaillon au-dessus de la
    // carte et le demi-ruban au-dessous.
    let pad_x = |size: f32| 1.9 * size;
    let radius = |size: f32| if badge.is_some() { 1.08 * size } else { 0.0 };
    let ribbon_h = |size: f32| if reference.is_empty() { 0.0 } else { 1.72 * ref_size(size) };
    let pad_top = |size: f32| if badge.is_some() { 1.0 * size } else { 0.6 * size };
    let pad_bottom = |size: f32| 0.5 * ribbon_h(size) + if reference.is_empty() { 0.6 * size } else { 0.2 * size };
    let (size, lines) = fit_lines(
        fonts,
        text,
        style,
        &family,
        (start, spacing, k),
        room,
        |size| zone_w - 2.0 * pad_x(size),
        |_, size| radius(size) + pad_top(size) + pad_bottom(size) + ribbon_h(size) / 2.0,
    );
    let m = fonts.qt_metrics(&family, style.font.weight, size);
    let step = m.line_spacing as f32 * style.font.line_height.max(1.0);
    let text_h = m.height as f32 + step * (lines.len() as f32 - 1.0);
    let widest =
        lines.iter().map(|l| fonts.qt_advance(l, &family, style.font.weight, size, spacing)).fold(0.0, f32::max);

    // Le ruban : la référence en capitales, plus petite s'il le faut pour tenir dans la carte.
    let label = reference.to_uppercase();
    let ribbon_family = fonts.resolve_family(RIBBON_FAMILY);
    let ribbon_pad = 0.75 * ref_size(size);
    let widest_label = zone_w - 2.0 * (pad_x(size) + ribbon_pad);
    let mut label_size = ref_size(size);
    let mut label_w = fonts.qt_advance(&label, &ribbon_family, RIBBON_WEIGHT, label_size, 0.0);
    while label_w > widest_label && label_size > 8.0 * k {
        label_size -= 1.0;
        label_w = fonts.qt_advance(&label, &ribbon_family, RIBBON_WEIGHT, label_size, 0.0);
    }
    let ribbon_w = if label.is_empty() { 0.0 } else { label_w + 2.0 * ribbon_pad };

    // La carte ne se resserre pas sur un mot : le médaillon et le ruban y gardent leur place.
    let least = (11.0 * size).max(ribbon_w + 2.4 * size).min(zone_w);
    let card_w = (widest + 2.0 * pad_x(size)).clamp(least, zone_w.max(least));
    let card_h = pad_top(size) + text_h + pad_bottom(size);
    let block_h = radius(size) + card_h + ribbon_h(size) / 2.0;
    let top = match style.position {
        BandPosition::Top => margin,
        BandPosition::Center => (height - block_h) / 2.0,
        BandPosition::Bottom => height - margin - block_h,
    };
    let x = match style.align {
        Align::Left => zone_x,
        Align::Center => (width - card_w) / 2.0,
        Align::Right => zone_x + zone_w - card_w,
    };
    let y = top + radius(size);
    let middle = x + card_w / 2.0;
    graphic.rect = [x, top, card_w, block_h];
    card(&mut graphic.backing, [x, y, card_w, card_h], size, style);
    let ink = style.reference_color();
    if let Some(gold) = badge {
        medallion(&mut graphic.backing, [middle, y], radius(size), gold, ink);
    }

    let (tx, anchor) = match style.align {
        Align::Left => (x + pad_x(size), TextAnchor::Start),
        Align::Center => (middle, TextAnchor::Middle),
        Align::Right => (x + card_w - pad_x(size), TextAnchor::End),
    };
    for (i, l) in lines.iter().enumerate() {
        let baseline = y + pad_top(size) + m.ascent as f32 + i as f32 * step;
        graphic.lines.push(line(fonts, l, &family, &style.font, size, spacing, tx, anchor, baseline, k));
    }
    if !label.is_empty() {
        let h = ribbon_h(size);
        let rect = [middle - ribbon_w / 2.0, y + card_h - h / 2.0, ribbon_w, h];
        ribbon(&mut graphic.backing, rect, badge.unwrap_or(IVORY));
        let font = Font::new(RIBBON_FAMILY, RIBBON_WEIGHT, label_size, ink);
        // Les capitales de Montserrat montent à 70 % de sa taille : au milieu du ruban.
        let baseline = rect[1] + h / 2.0 + 0.35 * label_size;
        let anchor = TextAnchor::Middle;
        graphic.lines.push(line(fonts, &label, &ribbon_family, &font, label_size, 0.0, middle, anchor, baseline, k));
    }
    graphic
}

#[cfg(test)]
mod tests {
    use super::*;
    use po_design::graphics::SubtitleLook;

    /// Le rectangle qui contient une forme (les courbes restent entre leurs points).
    fn bounds(item: &Item) -> [f32; 4] {
        let Item::Shape { steps, .. } = item else { panic!("une forme : {item:?}") };
        let points = steps.iter().flat_map(|s| match *s {
            Step::Move(p) | Step::Line(p) => vec![p],
            Step::Cubic([x1, y1, x2, y2, x, y]) => vec![[x1, y1], [x2, y2], [x, y]],
            Step::Close => vec![],
        });
        points.fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |[l, t, r, b], [x, y]| {
            [l.min(x), t.min(y), r.max(x), b.max(y)]
        })
    }

    /// Les formes remplies, dans l'ordre : la carte, le rayon de lumière, le médaillon, le ruban.
    fn filled_shapes(g: &Graphic) -> Vec<[f32; 4]> {
        g.backing.iter().filter(|i| matches!(i, Item::Shape { stroke, .. } if *stroke == 0.0)).map(bounds).collect()
    }

    fn lay(fonts: &mut Fonts, text: &str, reference: &str, style: &SubtitleStyle) -> Graphic {
        crate::graphics::layout_subtitle_with_reference(fonts, text, reference, style, 1920.0, 1080.0)
    }

    #[test]
    fn the_badge_and_the_ribbon_straddle_the_edges_of_the_card() {
        let mut fonts = Fonts::from_dirs(&[crate::bundled_fonts_dir()]);
        let style = SubtitleStyle::new(SubtitleLook::VerseCard);
        let g = lay(&mut fonts, "L'Éternel est mon berger : je ne manquerai de rien.", "Psaumes 23:1", &style);
        let [card, _, badge, ribbon] = filled_shapes(&g)[..] else { panic!("carte, rayon, médaillon, ruban") };
        let middle = |[l, _, r, _]: [f32; 4]| f32::midpoint(l, r);
        assert!((middle(badge) - 960.0).abs() < 0.5 && (middle(ribbon) - 960.0).abs() < 0.5, "au milieu");
        assert!((f32::midpoint(badge[1], badge[3]) - card[1]).abs() < 0.5, "à cheval sur le bord du haut");
        assert!((f32::midpoint(ribbon[1], ribbon[3]) - card[3]).abs() < 0.5, "à cheval sur le bord du bas");
        assert!((1080.0 * 0.93 - ribbon[3]).abs() < 0.5, "la marge se compte sous le ruban");
        assert!(ribbon[0] > card[0] && ribbon[2] < card[2] && badge[1] > 540.0);
        // Le texte entre les deux, sans les toucher ; la référence dans le ruban, en capitales.
        let (last, first) = (&g.lines[g.lines.len() - 1].0, &g.lines[0].0);
        assert!(first.baseline - 0.7 * first.size > badge[3], "sous le médaillon");
        assert!(g.lines[g.lines.len() - 2].0.baseline + 0.2 * first.size < ribbon[1], "au-dessus du ruban");
        assert_eq!(
            (last.text.as_str(), last.family.as_str(), last.color),
            ("PSAUMES 23:1", "Montserrat", style.reference_color())
        );
        assert!(last.width < ribbon[2] - ribbon[0] && last.baseline > ribbon[1] && last.baseline < ribbon[3]);
    }

    #[test]
    fn the_card_follows_its_settings_and_its_text() {
        let mut fonts = Fonts::from_dirs(&[crate::bundled_fonts_dir()]);
        let style = SubtitleStyle::new(SubtitleLook::VerseCard);
        // Sans référence : pas de ruban. Sans accent : ni liseré ni médaillon, un ruban ivoire.
        assert_eq!(filled_shapes(&lay(&mut fonts, "Amen", "", &style)).len(), 3);
        let mut plain = style.clone();
        plain.accent = None;
        let g = lay(&mut fonts, "Amen", "Jean 3:16", &plain);
        assert_eq!(filled_shapes(&g).len(), 3);
        // Un seul mot : la carte reste plus large que le ruban et le médaillon.
        let [card, _, ribbon] = filled_shapes(&g)[..] else { panic!("carte, rayon, ruban") };
        assert!(ribbon[0] > card[0] + 40.0 && ribbon[2] < card[2] - 40.0);
        // Une très longue référence se réduit pour tenir dans la carte.
        let long = "47-0412 - La Foi Est une Ferme Assurance des Choses qu'on Espère, une Démonstration - E-10";
        let shapes = filled_shapes(&lay(&mut fonts, "Amen", long, &style));
        assert!(shapes[3][0] > shapes[0][0] && shapes[3][2] < shapes[0][2], "{shapes:?}");
        // La carte suit la couleur de la boîte ; à gauche ou à droite, elle garde son médaillon au milieu.
        let mut blue = style.clone();
        blue.box_color = Rgba::rgb(20, 60, 160);
        blue.align = Align::Left;
        let g = lay(&mut fonts, "Amen", "Jean 3:16", &blue);
        assert!(g.backing.iter().any(|i| matches!(i, Item::Shape { stops, .. } if stops[0].color == blue.box_color)));
        let shapes = filled_shapes(&g);
        assert!((shapes[2][0] + shapes[2][2] - shapes[0][0] - shapes[0][2]).abs() < 1.0 && shapes[0][0] < 400.0);
    }
}
