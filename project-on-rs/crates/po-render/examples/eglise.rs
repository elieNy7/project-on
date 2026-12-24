//! Les écrans de l'église avec le profil des réglages (lus sans rien écrire), en une planche PNG :
//! la salle, puis la carte des sorties sous-titres, puis le plein cadre.
//! `cargo run -p po-render --example eglise -- <settings.json> <sortie.png>`.

use po_design::church::{ChurchProfile, ChurchScreen};
use po_layout::church::{layout_panel, layout_screen, layout_strip};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(settings), Some(out)) = (args.first(), args.get(1)) else {
        eprintln!("usage : eglise <settings.json> <sortie.png>");
        std::process::exit(2);
    };
    let text = std::fs::read_to_string(settings).unwrap_or_default();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let profile = ChurchProfile::from_settings(value.get("church"));
    let mut fonts = po_layout::Fonts::from_dirs(&[po_layout::bundled_fonts_dir()]);
    let mut renderer = po_render::Renderer::new();
    let (w, h, gap) = (960u32, 540u32, 24u32);
    let columns = ChurchScreen::ALL.len() as u32;
    let Some(mut sheet) = tiny_skia::Pixmap::new(w * columns + gap * (columns + 1), h * 3 + gap * 4) else { return };
    sheet.fill(tiny_skia::Color::from_rgba8(40, 48, 56, 255));
    for (i, screen) in ChurchScreen::ALL.into_iter().enumerate() {
        let lists = [
            layout_screen(&mut fonts, &profile, screen, 1920.0, 1080.0),
            layout_strip(&mut fonts, &profile, screen, 1920.0, 1080.0),
            layout_panel(&mut fonts, &profile, screen, 1920.0, 1080.0),
        ];
        for (j, list) in lists.iter().enumerate() {
            let Ok(tile) = renderer.render(&mut fonts, list, w, h) else { continue };
            sheet.draw_pixmap(
                (gap + i as u32 * (w + gap)) as i32,
                (gap + j as u32 * (h + gap)) as i32,
                tile.as_ref(),
                &tiny_skia::PixmapPaint::default(),
                tiny_skia::Transform::identity(),
                None,
            );
        }
    }
    if let Ok(png) = po_render::encode_png(&sheet) {
        let _ = std::fs::write(out, png);
        println!("planche : {out}");
    }
}
