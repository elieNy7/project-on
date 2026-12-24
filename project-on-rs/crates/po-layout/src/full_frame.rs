//! L'habillage plein cadre : tout le texte du slide et sa référence, aussi grands que possible, au
//! milieu d'une image transparente (le panneau de texte d'une scène de Pgraphics).

use po_design::full_frame::FullFrame;
use po_design::{Align, Rgba, VerticalPosition};

use crate::band::push_lines;
use crate::display::{Anchor, DisplayList, TextOutline, TextShadow};
use crate::fit::{FontSpec, balanced_lines, fit_text_size, largest_unbroken_size, splitlines, wrap_lines};
use crate::fonts::Fonts;
use crate::room::Slide;

/// La plus petite taille du texte, pour 1080 lignes.
const FLOOR: f32 = 14.0;
/// Des vers restent entiers tant que cela ne coûte pas plus que cette part de la taille.
const VERSE_SHARE: f32 = 0.6;

/// Met un slide en page, plein cadre, sur fond transparent, pour un écran `width` × `height`.
pub fn layout_full_frame(fonts: &mut Fonts, slide: &Slide, style: &FullFrame, width: f32, height: f32) -> DisplayList {
    let mut list = DisplayList::blank(width, height, Rgba::TRANSPARENT);
    let style = style.sanitized();
    let text = po_text::py::strip(&slide.text);
    let text = if style.uppercase { text.to_uppercase() } else { text.to_string() };
    let reference = if style.show_reference {
        slide.reference.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" · ")
    } else {
        String::new()
    };
    if text.is_empty() && reference.is_empty() {
        return list;
    }
    let k = height / 1080.0;
    let family = fonts.resolve_family(&style.family);
    let (left, top) = (width * style.margin_x / 100.0, height * style.margin_y / 100.0);
    let (area_w, area_h) = (width - 2.0 * left, height - 2.0 * top);
    let shadow = (style.shadow > 0.0).then(|| TextShadow {
        color: Rgba::new(0, 0, 0, 200),
        blur: style.shadow * k,
        dx: 0.0,
        dy: (2.0 * k).round(),
    });

    // La référence d'abord : le texte prend la place qu'elle laisse.
    let ref_spec = FontSpec { family: &family, weight: 600, letter_spacing: 0.0 };
    let ref_size = (style.reference_size * k).round().max(8.0);
    let ref_lines =
        if reference.is_empty() { Vec::new() } else { wrap_lines(fonts, &reference, ref_spec, ref_size, area_w) };
    let ref_m = fonts.qt_metrics(&family, 600, ref_size);
    let ref_h = ref_m.line_spacing as f32 * ref_lines.len() as f32;
    let gap = if ref_lines.is_empty() || text.is_empty() { 0.0 } else { (44.0 * k).round() };

    // Le texte : la plus grande taille qui tient ; les vers d'un cantique gardent leurs lignes.
    let spacing = style.letter_spacing * k;
    let outline = style.outline.map(|(color, width)| TextOutline { color, width: (width * k).max(1.0) });
    let spec = FontSpec { family: &family, weight: style.weight, letter_spacing: spacing };
    let (mut size, mut lines) = (0.0, Vec::new());
    if !text.is_empty() {
        let box_h = (area_h - ref_h - gap).max(1.0);
        let ceiling = (style.size * k).round().max(8.0) as i32;
        let floor = (FLOOR * k).round().max(6.0) as i32;
        let (best, _) = fit_text_size(fonts, &text, spec, area_w, box_h as i32, ceiling, floor, style.line_height);
        size = best as f32;
        lines = balanced_lines(fonts, &text, spec, size, area_w);
        let verses: Vec<String> = splitlines(&text).iter().map(|l| po_text::py::strip(l).to_string()).collect();
        if verses.len() > 1 && lines.len() > verses.len() {
            let whole = largest_unbroken_size(fonts, &verses, spec, area_w, box_h, best, floor, style.line_height);
            if whole as f32 >= size * VERSE_SHARE {
                size = whole as f32;
                lines = verses;
            }
        }
    }
    let m = fonts.qt_metrics(&family, style.weight, size.max(1.0));
    let step = m.line_spacing as f32 * style.line_height;
    let text_h = if lines.is_empty() { 0.0 } else { m.height as f32 + step * (lines.len() as f32 - 1.0) };

    // Le texte et sa référence forment un bloc, rangé d'un seul tenant dans le cadre.
    let block_h = text_h + gap + ref_h;
    let y = match style.position {
        VerticalPosition::Top => top,
        VerticalPosition::Center => top + (area_h - block_h) / 2.0,
        VerticalPosition::Bottom => top + area_h - block_h,
    };
    list.stage = [left, y, area_w, block_h];
    let (x, anchor) = match style.align {
        Align::Left => (left, Anchor::Start),
        Align::Center => (width / 2.0, Anchor::Middle),
        Align::Right => (width - left, Anchor::End),
    };
    push_lines(
        &mut list,
        fonts,
        &lines,
        &family,
        style.weight,
        size,
        style.line_height,
        spacing,
        style.color,
        x,
        anchor,
        y,
        shadow,
        outline,
    );
    push_lines(
        &mut list,
        fonts,
        &ref_lines,
        &family,
        600,
        ref_size,
        1.0,
        0.0,
        style.reference_color,
        x,
        anchor,
        y + text_h + gap,
        shadow,
        outline,
    );
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use po_design::SlideSource;
    use po_design::full_frame::GOLDEN_CAMERA;

    fn fonts() -> Fonts {
        Fonts::from_dirs(&[crate::bundled_fonts_dir()])
    }

    const PSALM: &str = "L'Éternel est mon berger : je ne manquerai de rien.";

    /// Le bord gauche et le bord droit d'une ligne.
    fn span(l: &crate::TextLine) -> (f32, f32) {
        match l.anchor {
            Anchor::Start => (l.x, l.x + l.width),
            Anchor::Middle => (l.x - l.width / 2.0, l.x + l.width / 2.0),
            Anchor::End => (l.x - l.width, l.x),
        }
    }

    #[test]
    fn the_whole_text_fills_the_frame_and_never_leaves_it_nor_goes_under_the_camera() {
        let mut fonts = fonts();
        let long = "Et il arriva, comme il était en prière en un certain lieu, qu'après qu'il eut cessé, un de \
                    ses disciples lui dit : Seigneur, enseigne-nous à prier. "
            .repeat(12);
        for align in [Align::Left, Align::Center, Align::Right] {
            for position in [VerticalPosition::Top, VerticalPosition::Center, VerticalPosition::Bottom] {
                let style = FullFrame { align, position, ..FullFrame::default() };
                for text in ["Amen", PSALM, long.as_str()] {
                    let slide = Slide::new(text, "Psaume 23:1", SlideSource::Bible);
                    for (w, h) in [(1920.0, 1080.0), (1360.0, 765.0), (1280.0, 720.0), (3840.0, 2160.0)] {
                        let list = layout_full_frame(&mut fonts, &slide, &style, w, h);
                        assert_eq!(list.background, Rgba::TRANSPARENT);
                        assert!(list.backdrop.is_empty() && list.overlay.is_empty(), "le texte seul");
                        let lines: Vec<_> = list.text_lines().collect();
                        let shown: Vec<_> = lines[..lines.len() - 1].iter().map(|l| l.text.as_str()).collect();
                        assert_eq!(po_text::words(&shown.join(" ")), po_text::words(text), "rien ne se perd");
                        assert_eq!(lines.last().unwrap().text, "Psaume 23:1");
                        let [_, y, _, bh] = list.stage;
                        assert!(y >= 0.05 * h && y + bh <= 0.95 * h, "{w}×{h} : {:?}", list.stage);
                        for l in &lines {
                            let (a, b) = span(l);
                            assert!(a >= 0.07 * w && b <= GOLDEN_CAMERA.0 * w, "{} : {a} à {b} sur {w}", l.text);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_short_text_is_large_and_centered_a_long_one_shrinks() {
        let mut fonts = fonts();
        let style = FullFrame::default();
        let mut size = |text: &str| {
            let list = layout_full_frame(&mut fonts, &Slide::new(text, "", SlideSource::Bible), &style, 1920.0, 1080.0);
            let [_, y, _, h] = list.stage;
            assert!((y + h / 2.0 - 540.0).abs() < 1.0, "au milieu : {:?}", list.stage);
            list.text_lines().next().unwrap().size
        };
        assert_eq!(size("Amen"), 120.0, "la taille réglée");
        assert!(size(&PSALM.repeat(12)) < 80.0);
    }

    #[test]
    fn the_verses_of_a_hymn_keep_their_lines_and_an_empty_slide_shows_nothing() {
        let mut fonts = fonts();
        let hymn = "Quel ami fidèle et tendre\nNous avons en Jésus-Christ\nToujours prêt à nous entendre\nÀ répondre à notre cri";
        let style = FullFrame::default();
        let list =
            layout_full_frame(&mut fonts, &Slide::new(hymn, "Cantique 12", SlideSource::Hymn), &style, 1920.0, 1080.0);
        let lines: Vec<_> = list.text_lines().map(|l| l.text.clone()).collect();
        assert_eq!(lines.len(), 5, "{lines:?}");
        assert_eq!(lines[2], "Toujours prêt à nous entendre");

        let quiet = FullFrame { show_reference: false, ..style.clone() };
        let slide = Slide::new("", "Jean 3:16", SlideSource::Bible);
        assert!(layout_full_frame(&mut fonts, &slide, &quiet, 1920.0, 1080.0).items.is_empty());
        let empty = Slide::new("  ", "", SlideSource::Custom);
        assert!(layout_full_frame(&mut fonts, &empty, &style, 1920.0, 1080.0).items.is_empty());
    }
}
