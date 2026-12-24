//! Un modèle de sous-titres, comme le reçoivent les sorties : une image PNG de 1920 × 1080,
//! transparente autour :
//! `cargo run -p po-render --example sous_titres -- <sortie.png> <modèle> <référence> <texte> [police]`,
//! où le modèle est son identifiant (`st-carte-verte`, `st-capsule`…).

use po_design::graphics::builtin_subtitles;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [out, model, reference, text, family @ ..] = args.as_slice() else {
        eprintln!("usage : sous_titres <sortie.png> <modèle> <référence> <texte> [police]");
        std::process::exit(2);
    };
    let Some((.., mut style)) = builtin_subtitles().into_iter().find(|(id, ..)| id == model) else {
        eprintln!("modèle inconnu : {model}");
        std::process::exit(2);
    };
    if let Some(family) = family.first() {
        style.font.family.clone_from(family);
    }
    let mut fonts = po_layout::Fonts::from_dirs(&[po_layout::bundled_fonts_dir()]);
    let (w, h) = (1920.0, 1080.0);
    let graphic = po_layout::graphics::layout_subtitle_with_reference(&mut fonts, text, reference, &style, w, h);
    let mut list = po_layout::DisplayList::blank(w, h, po_layout::Rgba::TRANSPARENT);
    list.items = graphic.items();
    match po_render::Renderer::new().render(&mut fonts, &list, 1920, 1080).map(|image| po_render::encode_png(&image)) {
        Ok(Ok(png)) if std::fs::write(out, &png).is_ok() => println!("{model} : {out}"),
        _ => {
            eprintln!("image non écrite : {out}");
            std::process::exit(1);
        }
    }
}
