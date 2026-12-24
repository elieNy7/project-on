//! Les captures de la régie à plusieurs tailles de fenêtre (plein écran, portable, moitié
//! d'écran de Windows 11) : chaque page est rendue hors écran et écrite sous
//! `target/captures-regie`. Lancer : `cargo test -p project-on --test captures -- --ignored`.

#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use po_db::{Database, InitOptions};
use po_settings::Settings;
use project_on::library::Page;
use project_on::{App, Boot, Config};

fn fixture(dir: &Path) -> PathBuf {
    let path = dir.join("project_on.db");
    let bibles = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../bible_json");
    Database::open_and_initialize(&path, &InitOptions { bible_json_dir: Some(bibles) }).unwrap();
    path
}

fn until(h: &mut Harness<'static, Boot>, done: impl Fn(&App) -> bool) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        h.step();
        if h.state().get().is_some_and(&done) {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
#[ignore = "écrit des captures (à regarder) sous target/captures-regie"]
fn every_page_at_every_window_size() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    std::fs::create_dir_all(base.join("tmp")).unwrap();
    let dir = tempfile::tempdir_in(base.join("tmp")).unwrap();
    let db = fixture(dir.path());
    let out = base.join("captures-regie");
    std::fs::create_dir_all(&out).unwrap();
    let pages = [
        Page::Bible,
        Page::Hymns,
        Page::Sermons,
        Page::Expose,
        Page::Books,
        Page::Playlist,
        Page::Designs,
        Page::Settings,
        Page::Media,
        Page::Search,
    ];
    let config = Config {
        fonts_dir: po_layout::bundled_fonts_dir(),
        locations: None,
        database: Some(db.clone()),
        settings: Settings::default(),
        windowed_projection: true,
        web_port: None,
    };
    // Une seule fenêtre, redimensionnée : les icônes sont des textures d'un seul contexte.
    let mut harness = Harness::builder()
        .with_size([1600.0, 940.0])
        .with_accessibility_check(false)
        .wgpu()
        .build_ui_state(|ui, boot: &mut Boot| boot.ui(ui), Boot::new(config));
    harness.run_ok();
    harness.state_mut().app().select_sermon(0);
    harness.state_mut().app().cue_sermon_entry(0);
    harness.state_mut().app().take();
    harness.state_mut().app().cue_sermon_entry(1);
    until(&mut harness, |a| a.live_frame().is_some() && a.preview_frame().is_some() && !a.rendering());
    for (w, h) in [(1600.0, 940.0), (1366.0, 728.0), (960.0, 1000.0), (768.0, 820.0), (640.0, 480.0)] {
        harness.set_size(egui::vec2(w, h));
        for page in pages {
            harness.state_mut().app().page = page;
            for _ in 0..6 {
                harness.step();
            }
            let image = harness.render().unwrap();
            let name = format!("{}x{}-{}.png", w as u32, h as u32, page.label().to_lowercase());
            image.save(out.join(name)).unwrap();
        }
    }
    moments(&mut harness, &out);
}

/// Une playlist de culte : un cantique, une lecture, un paragraphe.
fn playlist(harness: &mut Harness<'static, Boot>) {
    let app = harness.state_mut().app();
    app.apply_playlist(vec![project_on::library::playlist::PlaylistAction::CreateFolder("Dimanche matin".into())]);
    let entry = |reference: &str, text: &str| po_program::Entry::new(reference, text);
    app.playlists_add(&[entry("1 - Je veux chanter - Strophe 1", "Je veux chanter un chant d'allégresse")], "hymn");
    let verses = [
        entry("Jean 3:16", "Car Dieu a tant aimé le monde, qu'il a donné son Fils unique, afin que quiconque croit"),
        entry("Jean 3:17", "Car Dieu n'a pas envoyé son Fils dans le monde afin qu'il jugeât le monde"),
    ];
    app.playlists_add(&verses, "bible");
    let paragraph = "Elle prend Dieu au mot et marche comme si la promesse était déjà accomplie.";
    app.playlists_add(&[entry("1953-09-12 - La Foi - 2", paragraph)], "sermon");
    app.page = Page::Playlist;
}

/// Les moments du culte que les pages au repos ne montrent pas : une recherche, l'aide, l'annonce
/// et son retour, le compte à rebours, un sermon ouvert, les réglages changés.
fn moments(harness: &mut Harness<'static, Boot>, out: &Path) {
    use egui::{Key, Modifiers};
    let shot = |h: &mut Harness<'static, Boot>, name: &str| {
        for _ in 0..8 {
            h.step();
        }
        h.render().unwrap().save(out.join(format!("moment-{name}.png"))).unwrap();
    };
    harness.set_size(egui::vec2(1366.0, 768.0));
    harness.state_mut().app().search_everywhere("Jean 3:16");
    until(harness, |a| !a.global_results_now().1 && !a.global_results_now().0.is_empty());
    harness.state_mut().app().open_global(0);
    harness.state_mut().app().take();
    until(harness, |a| a.live_frame().is_some() && !a.rendering());
    shot(harness, "bible-direct");
    // Une ligne survolée : son bouton l'envoie droit au direct.
    harness.hover_at(egui::pos2(640.0, 500.0));
    shot(harness, "ligne-survolee");
    harness.hover_at(egui::pos2(4.0, 4.0));
    // Un verset long, et la fenêtre en quart d'écran.
    harness.state_mut().app().search_everywhere("Esther 8:9");
    until(harness, |a| !a.global_results_now().1 && !a.global_results_now().0.is_empty());
    harness.state_mut().app().open_global(0);
    until(harness, |a| a.preview_frame().is_some() && !a.rendering());
    shot(harness, "verset-long");
    harness.set_size(egui::vec2(640.0, 480.0));
    shot(harness, "etroit-bible");
    harness.state_mut().app().search_everywhere("grâce");
    until(harness, |a| !a.global_results_now().1 && !a.global_results_now().0.is_empty());
    shot(harness, "etroit-recherche");
    harness.set_size(egui::vec2(768.0, 820.0));
    shot(harness, "moitie-recherche");
    harness.state_mut().app().page = Page::Bible;
    shot(harness, "moitie-bible");
    harness.set_size(egui::vec2(640.0, 480.0));
    harness.state_mut().app().page = Page::Hymns;
    harness.state_mut().app().select_hymn(0);
    shot(harness, "etroit-cantique");
    harness.set_size(egui::vec2(1366.0, 768.0));
    shot(harness, "cantique");
    harness.state_mut().app().search_everywhere("grâce");
    until(harness, |a| !a.global_results_now().1 && !a.global_results_now().0.is_empty());
    shot(harness, "recherche");
    playlist(harness);
    shot(harness, "playlist");
    harness.set_size(egui::vec2(640.0, 480.0));
    shot(harness, "etroit-playlist");
    harness.set_size(egui::vec2(1366.0, 768.0));
    harness.ctx.memory_mut(|m| m.stop_text_input());
    harness.key_press(Key::F1);
    shot(harness, "aide");
    harness.key_press(Key::F1);
    harness.step();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::M);
    shot(harness, "annonces");
    harness.state_mut().app().notice.open = false;
    let cue = project_on::notice::message_cue("Annonce", "Le repas fraternel suit le culte, en salle 2.").unwrap();
    harness.state_mut().app().project_message(cue);
    until(harness, |a| a.live_frame().is_some() && !a.rendering());
    harness.state_mut().app().page = Page::Media;
    shot(harness, "message-au-direct");
    let end = project_on::service::now_seconds() + 754.0;
    let countdown = project_on::notice::Countdown::new(end, "Le culte commence dans");
    harness.state_mut().app().start_countdown(countdown);
    until(harness, |a| a.live_frame().is_some() && !a.rendering());
    shot(harness, "compte-a-rebours");
    // Réglages → Habillage : la liste des modèles, puis deux d'entre eux choisis.
    harness.state_mut().app().page = Page::Settings;
    harness.state_mut().app().settings_view.tab = project_on::settings_page::Tab::Dressing;
    harness.run_ok();
    harness.get_by_label("Modèle des sous-titres").click();
    harness.run_ok();
    shot(harness, "habillage-liste");
    for (model, name) in
        [("Carte verte et or", "habillage-carte"), ("Plein écran transparent", "habillage-plein-ecran")]
    {
        harness.get_by_label(model).click();
        for _ in 0..20 {
            harness.step();
            std::thread::sleep(Duration::from_millis(50));
        }
        shot(harness, name);
        if name == "habillage-carte" {
            harness.get_by_label("Modèle des sous-titres").click();
            harness.run_ok();
        }
    }
    harness.get_by_label("Enregistrer").click();
    harness.run_ok();
    // Sa carte dans la page Designs.
    harness.state_mut().app().page = Page::Designs;
    harness.run_ok();
    harness.get_by_label("Sous-titres").click();
    for _ in 0..40 {
        harness.step();
        std::thread::sleep(Duration::from_millis(50));
    }
    shot(harness, "designs-plein-ecran");
    // L'habillage plein cadre, dans une grande fenêtre puis dans la plus petite.
    harness.state_mut().app().page = Page::Settings;
    harness.run_ok();
    for (size, name) in [((1366.0, 768.0), "plein-cadre"), ((640.0, 480.0), "etroit-plein-cadre")] {
        harness.set_size(egui::vec2(size.0, size.1));
        harness.run_ok();
        for (label, part) in [("Plein cadre à part", ""), ("Marge en haut et en bas (%)", "-marges")] {
            harness.get_by_label(label).scroll_to_me();
            // L'aperçu est rendu dans un fil à part.
            for _ in 0..20 {
                harness.step();
                std::thread::sleep(Duration::from_millis(50));
            }
            shot(harness, &format!("{name}{part}"));
        }
    }
}

/// Réglages → Église avec une église inventée : chaque écran dans l'aperçu, puis les rubriques.
/// `PO_LOGO` : le chemin d'un logo à montrer (sinon un fond fourni).
#[test]
#[ignore = "écrit des captures (à regarder) sous target/captures-regie"]
fn the_church_settings() {
    use po_design::church::ChurchScreen;
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    std::fs::create_dir_all(base.join("tmp")).unwrap();
    let dir = tempfile::tempdir_in(base.join("tmp")).unwrap();
    let out = base.join("captures-regie");
    std::fs::create_dir_all(&out).unwrap();
    let logo = std::env::var("PO_LOGO").unwrap_or_else(|_| {
        po_layout::bundled_backgrounds_dir().join("bg-ardoise_4x3.png").to_string_lossy().to_string()
    });
    let mut settings = Settings::default();
    settings.other.insert(
        "church".into(),
        serde_json::json!({
            "name": "Église de l'Exemple", "motto": "Une maison de prière pour tous", "logo": logo,
            "contact": "12, avenue du Modèle, ville de Démonstration", "contact_qr": "whatsapp",
            "service_times": "Mercredi : 16H00\nDimanche : 9H30", "qr_target": "youtube", "on_outputs": true,
            "socials": {
                "facebook": "@EgliseExemple", "youtube": "@EgliseExemple", "instagram": "@eglise.exemple",
                "whatsapp": "+000 00 000 0000", "phone": "+000 00 000 0001", "email": "contact@eglise.example",
                "website": "www.eglise.example"
            }
        }),
    );
    let config = Config {
        fonts_dir: po_layout::bundled_fonts_dir(),
        locations: None,
        database: Some(fixture(dir.path())),
        settings,
        windowed_projection: true,
        web_port: None,
    };
    let mut h = Harness::builder()
        .with_size([1366.0, 768.0])
        .with_accessibility_check(false)
        .wgpu()
        .build_ui_state(|ui, boot: &mut Boot| boot.ui(ui), Boot::new(config));
    h.run_ok();
    // Les aperçus et les vignettes sont rendus dans des fils à part.
    let shot = |h: &mut Harness<'static, Boot>, name: &str| {
        for _ in 0..30 {
            h.step();
            std::thread::sleep(Duration::from_millis(50));
        }
        h.render().unwrap().save(out.join(format!("eglise-{name}.png"))).unwrap();
    };
    h.state_mut().app().page = Page::Settings;
    h.state_mut().app().settings_view.tab = project_on::settings_page::Tab::Church;
    for screen in ChurchScreen::ALL {
        h.state_mut().app().settings_view.church_screen = screen;
        shot(&mut h, screen.names().0);
    }
    h.state_mut().app().show_church(ChurchScreen::Contacts);
    until(&mut h, |a| a.live_frame().is_some() && !a.rendering());
    h.state_mut().app().settings_view.church_screen = ChurchScreen::Contacts;
    shot(&mut h, "au-direct");
    for (label, name) in [("Champ : Nom de l'église", "identite"), ("Champ : Instagram", "comptes")] {
        h.get_by_label(label).scroll_to_me();
        shot(&mut h, name);
    }
    h.set_size(egui::vec2(640.0, 480.0));
    h.get_by_label("Projeter : Contacts").scroll_to_me();
    shot(&mut h, "etroit");
    h.set_size(egui::vec2(1366.0, 768.0));
    h.state_mut().app().page = Page::Media;
    shot(&mut h, "medias");
}
