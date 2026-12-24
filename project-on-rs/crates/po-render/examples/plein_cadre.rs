//! L'habillage plein cadre, comme le reçoit Pgraphics (NDI ou Web) : une image PNG de 1920 × 1080,
//! transparente autour du texte :
//! `cargo run -p po-render --example plein_cadre -- <sortie.png> <référence> <texte>`.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [out, reference, text] = args.as_slice() else {
        eprintln!("usage : plein_cadre <sortie.png> <référence> <texte>");
        std::process::exit(2);
    };
    let mut fonts = po_layout::Fonts::from_dirs(&[po_layout::bundled_fonts_dir()]);
    let slide = po_layout::Slide::new(text.as_str(), reference.as_str(), po_design::SlideSource::Bible);
    let style = po_design::full_frame::FullFrame::default();
    let list = po_layout::layout_full_frame(&mut fonts, &slide, &style, 1920.0, 1080.0);
    match po_render::Renderer::new().render(&mut fonts, &list, 1920, 1080).map(|image| po_render::encode_png(&image)) {
        Ok(Ok(png)) if std::fs::write(out, &png).is_ok() => println!("plein cadre : {out}"),
        _ => {
            eprintln!("image non écrite : {out}");
            std::process::exit(1);
        }
    }
}
