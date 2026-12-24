//! Les captures du site (paratechsarl.com/project-on.html) : la régie rendue hors écran à
//! 1600 × 960 avec la base fournie (data\project_on.db), un contenu au direct et le suivant
//! dans l'aperçu. Écrit sous `target/captures-site`.
//! Lancer : `cargo test --release -p project-on --test captures_site -- --ignored`.

#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use po_db::{Database, InitOptions};
use po_settings::Settings;
use project_on::library::Page;
use project_on::{App, Boot, Config};

fn until(h: &mut Harness<'static, Boot>, done: impl Fn(&App) -> bool) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(30) {
        h.step();
        if h.state().get().is_some_and(&done) {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn ready(h: &mut Harness<'static, Boot>) {
    until(h, |a| a.live_frame().is_some() && a.preview_frame().is_some() && !a.rendering());
    for _ in 0..8 {
        h.step();
    }
}

fn shot(h: &mut Harness<'static, Boot>, out: &Path, name: &str) {
    // Les vignettes et l'aperçu des réglages se dessinent en arrière-plan : laisser le temps.
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(15) {
        h.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    h.render().unwrap().save(out.join(format!("{name}.png"))).unwrap();
}

#[test]
#[ignore = "écrit les captures du site sous target/captures-site"]
fn site_screenshots() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    std::fs::create_dir_all(base.join("tmp")).unwrap();
    let dir = tempfile::tempdir_in(base.join("tmp")).unwrap();
    let db = dir.path().join("project_on.db");
    std::fs::copy(root.join("data/project_on.db"), &db).unwrap();
    {
        let bibles = root.join("bible_json");
        let (mut d, _) = Database::open_and_initialize(&db, &InitOptions { bible_json_dir: Some(bibles) }).unwrap();
        // Un culte du dimanche, pour la page Playlist.
        let folder = d.create_folder("Culte du dimanche").unwrap();
        let items: Vec<(String, String, String)> = [
            ("bible", "Psaumes 23:1", "L'Éternel est mon berger: je ne manquerai de rien."),
            ("hymn", "PNY-001 - Pene Na Yo (1)", "Pene na yo, Nkolo, nazali na esengo"),
            ("bible", "Jean 3:16", "Car Dieu a tant aimé le monde qu'il a donné son Fils unique, afin que quiconque croit en lui ne périsse point, mais qu'il ait la vie éternelle."),
            ("sermon", "47-0412 - La Foi Est une Ferme Assurance - ¶10", "Alors, ce soir, j'aimerais vous parler, prendre un peu de temps pour enseigner la Parole de la foi."),
            ("bible", "Hébreux 11:1", "Or la foi est une ferme assurance des choses qu'on espère, une démonstration de celles qu'on ne voit pas."),
        ]
        .iter()
        .map(|(s, r, t)| ((*s).to_string(), (*r).to_string(), (*t).to_string()))
        .collect();
        let ids = d.add_items(&items, Some(folder)).unwrap();
        d.add_section(folder, "Louange", 20, Some(ids[1])).unwrap();
        d.add_section(folder, "Lecture", 10, Some(ids[2])).unwrap();
        d.add_section(folder, "Prédication", 45, Some(ids[3])).unwrap();
        d.connection().execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
    }
    let out = base.join("captures-site");
    std::fs::create_dir_all(&out).unwrap();
    let config = Config {
        fonts_dir: po_layout::bundled_fonts_dir(),
        locations: None,
        database: Some(db),
        settings: Settings::default(),
        windowed_projection: true,
        web_port: None,
    };
    let mut h = Harness::builder()
        .with_size([1600.0, 960.0])
        .with_accessibility_check(false)
        .wgpu()
        .build_ui_state(|ui, boot: &mut Boot| boot.ui(ui), Boot::new(config));
    h.run_ok();

    // Bible : Jean 3:16 au direct, le verset suivant dans l'aperçu.
    h.state_mut().app().open_bible(2, 43, 3, Some(16));
    ready(&mut h);
    h.state_mut().app().take();
    h.state_mut().app().open_bible(2, 43, 3, Some(17));
    ready(&mut h);
    shot(&mut h, &out, "pc3-bible");

    // Cantiques : un cantique en lingala au direct.
    h.state_mut().app().select_hymn(0);
    h.state_mut().app().cue_hymn_entry(0);
    ready(&mut h);
    h.state_mut().app().take();
    h.state_mut().app().cue_hymn_entry(1);
    ready(&mut h);
    shot(&mut h, &out, "pc3-cantiques");

    // Prédications.
    h.state_mut().app().select_sermon(0);
    h.state_mut().app().cue_sermon_entry(0);
    ready(&mut h);
    h.state_mut().app().take();
    h.state_mut().app().cue_sermon_entry(1);
    ready(&mut h);
    shot(&mut h, &out, "pc3-predications");

    for (page, name) in
        [(Page::Playlist, "pc3-playlist"), (Page::Designs, "pc3-designs"), (Page::Settings, "pc3-reglages")]
    {
        h.state_mut().app().page = page;
        shot(&mut h, &out, name);
    }
}
