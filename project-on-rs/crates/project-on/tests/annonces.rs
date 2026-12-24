//! Les annonces (message, compte à rebours), le retour au texte interrompu, l'aller à un numéro et
//! les textes récents, rendus hors écran : aucune fenêtre ne s'ouvre.

// Un essai qui échoue s'arrête : `unwrap` y est permis, aussi dans les fonctions d'aide.
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use po_db::{Database, InitOptions};
use po_settings::Settings;
use project_on::data::Locations;
use project_on::library::{Origin, Page};
use project_on::notice::Countdown;
use project_on::{App, Boot, Config};

fn scratch() -> tempfile::TempDir {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    std::fs::create_dir_all(&base).unwrap();
    tempfile::tempdir_in(base).unwrap()
}

/// Une base neuve avec les Bibles du dépôt, créée une fois pour tous les essais.
fn fixture() -> PathBuf {
    static PATH: OnceLock<(tempfile::TempDir, PathBuf)> = OnceLock::new();
    PATH.get_or_init(|| {
        let dir = scratch();
        let path = dir.path().join("project_on.db");
        let bibles = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../bible_json");
        Database::open_and_initialize(&path, &InitOptions { bible_json_dir: Some(bibles) }).unwrap();
        (dir, path)
    })
    .1
    .clone()
}

fn config(database: Option<PathBuf>, locations: Option<Locations>) -> Config {
    Config {
        fonts_dir: po_layout::bundled_fonts_dir(),
        locations,
        database,
        settings: Settings::default(),
        windowed_projection: true,
        web_port: None,
    }
}

fn harness(config: Config) -> Harness<'static, Boot> {
    let mut h = Harness::builder()
        .with_size([1600.0, 940.0])
        .with_accessibility_check(false)
        .wgpu()
        .build_ui_state(|ui, boot: &mut Boot| boot.ui(ui), Boot::new(config));
    h.run_ok();
    h
}

/// Fait tourner l'interface jusqu'à `done` (au plus 20 s).
fn until(h: &mut Harness<'static, Boot>, done: impl Fn(&App) -> bool) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        h.step();
        if h.state().get().is_some_and(&done) {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("délai dépassé");
}

fn press(h: &mut Harness<'static, Boot>, key: Key) {
    h.key_press(key);
    h.step();
}

/// « Jean 3 » au direct, à partir du verset 16 ; plus aucun champ n'a le clavier.
fn john_3_live(h: &mut Harness<'static, Boot>) {
    john_3_cued(h);
    h.state_mut().app().take();
    h.ctx.memory_mut(|m| m.stop_text_input());
    until(h, |a| a.live_frame().is_some() && !a.rendering());
}

fn live_reference(h: &mut Harness<'static, Boot>) -> String {
    h.state_mut().app().live.as_ref().unwrap().program.slide().reference
}

fn type_number(h: &mut Harness<'static, Boot>, digits: &str) {
    for d in digits.chars() {
        h.event(egui::Event::Text(d.to_string()));
        h.step();
    }
    press(h, Key::Enter);
    h.run_ok();
}

#[test]
fn a_message_interrupts_the_live_then_gives_it_back() {
    let mut h = harness(config(Some(fixture()), None));
    john_3_live(&mut h);
    let before = live_reference(&mut h);
    until(&mut h, |a| a.hub.program().context.subtitle.is_some());

    // Ctrl+M : la fenêtre des annonces ; le message part au direct.
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::M);
    h.run_ok();
    h.get_by_label("Texte du message").click();
    h.run_ok();
    h.get_by_label("Texte du message").type_text("Les enfants sont attendus en salle 2");
    h.run_ok();
    h.get_by_label("Projeter le message").click();
    h.run_ok();
    until(&mut h, |a| a.live.as_ref().is_some_and(|l| l.origin == Origin::Notice) && !a.rendering());
    let app = h.state_mut().app();
    assert_eq!(app.live.as_ref().unwrap().program.slide().text, "Les enfants sont attendus en salle 2");
    assert_eq!(app.interrupted_title().as_deref(), Some("Jean 3"));
    // L'annonce est pour la salle : les sorties Web, NDI et HDMI n'ont que des sous-titres.
    until(&mut h, |a| a.hub.program().context.subtitle.is_none());

    let program = h.state_mut().app().hub.program();
    let full = h.state_mut().app().hub.layout(&program, po_web::ScreenKind::FullFrame, 1920.0, 1080.0);
    assert!(full.items.is_empty(), "le plein cadre non plus");

    // « Revenir » : le même verset, et ses sous-titres.
    h.get_by_label_contains("Revenir à « Jean 3").click();
    h.run_ok();
    until(&mut h, |a| a.live.as_ref().is_some_and(|l| l.origin != Origin::Notice) && !a.rendering());
    assert_eq!(live_reference(&mut h), before);
    assert!(h.state_mut().app().interrupted_title().is_none());
    until(&mut h, |a| a.hub.program().context.subtitle.is_some());
}

#[test]
fn a_countdown_runs_on_an_empty_screen_and_leaves_it_empty() {
    let mut h = harness(config(Some(fixture()), None));
    let now = project_on::service::now_seconds();
    h.state_mut().app().start_countdown(Countdown::new(now + 65.0, "Le culte commence dans"));
    until(&mut h, |a| a.live_frame().is_some() && !a.rendering());
    let shown = h.state_mut().app().live.as_ref().unwrap().program.slide();
    assert!(shown.text.starts_with("1:0"), "{}", shown.text);
    // Il avance tout seul.
    let first = shown.text.clone();
    until(&mut h, |a| a.live.as_ref().is_some_and(|l| l.program.slide().text != first));
    assert_eq!(h.state_mut().app().interrupted_title().as_deref(), Some(""));
    h.state_mut().app().return_live();
    h.run_ok();
    let app = h.state_mut().app();
    assert!(app.live.is_none() && app.countdown.is_none(), "le direct redevient vide");
}

#[test]
fn a_typed_number_goes_to_that_verse() {
    let mut h = harness(config(Some(fixture()), None));
    john_3_live(&mut h);
    type_number(&mut h, "3");
    assert!(live_reference(&mut h).starts_with("Jean 3:3"), "{}", live_reference(&mut h));
    type_number(&mut h, "16");
    assert!(live_reference(&mut h).starts_with("Jean 3:16"), "{}", live_reference(&mut h));
    // Un verset qui n'existe pas : rien ne bouge, et la régie le dit.
    type_number(&mut h, "99");
    assert!(live_reference(&mut h).starts_with("Jean 3:16"));
    let status = h.state_mut().app().status().to_string();
    assert!(status.contains("Pas de verset 99"), "{status}");
}

/// « Jean 3 » ouvert et préparé au verset 16, rien au direct.
fn john_3_cued(h: &mut Harness<'static, Boot>) {
    h.get_by_label("Bible").click();
    h.run_ok();
    h.get_by_label_contains("référence").click();
    h.run_ok();
    h.get_by_label_contains("référence").type_text("Jean 3:16");
    h.run_ok();
    press(h, Key::Enter);
    h.run_ok();
}

#[test]
fn the_button_of_the_hovered_line_sends_it_live() {
    let mut h = harness(config(Some(fixture()), None));
    john_3_cued(&mut h);
    assert!(h.state_mut().app().live.is_none());
    assert_eq!(h.query_all_by_label("Envoyer 18 au direct").count(), 0, "le bouton attend le survol");
    h.get_by_label_contains("18 Celui qui croit en lui").hover();
    h.run_ok();
    h.get_by_label("Envoyer 18 au direct").click();
    h.run_ok();
    assert!(live_reference(&mut h).starts_with("Jean 3:18"), "{}", live_reference(&mut h));
}

#[test]
fn a_narrow_window_shows_the_verses_or_the_books() {
    let mut h = harness(config(Some(fixture()), None));
    john_3_cued(&mut h);
    assert_eq!(h.query_all_by_label("Tous les livres").count(), 0, "deux colonnes dans une grande fenêtre");
    h.set_size(egui::vec2(768.0, 820.0));
    h.run_ok();
    h.get_by_label_contains("16 Car Dieu a tant aimé");
    assert_eq!(h.query_all_by_label("Luc").count(), 0, "les versets seuls");
    h.get_by_label("Tous les livres").click();
    h.run_ok();
    assert_eq!(h.query_all_by_label_contains("16 Car Dieu a tant aimé").count(), 0, "les livres seuls");
    h.get_by_label("Luc").click();
    h.run_ok();
    h.get_by_label("Luc 1");
    h.get_by_label("Tous les livres");
}

#[test]
fn the_recent_texts_come_back() {
    let mut h = harness(config(Some(fixture()), None));
    john_3_live(&mut h);
    h.get_by_label("Récents").click();
    h.run_ok();
    h.get_by_label("Récent : Jean 3");
    let recent = h.state_mut().app().recents.list[0].clone();
    let app = h.state_mut().app();
    app.preview = None;
    app.page = Page::Sermons;
    app.open_recent(&recent);
    let app = h.state_mut().app();
    assert_eq!(app.page, Page::Bible);
    assert_eq!(app.preview.as_ref().unwrap().program.title, "Jean 3");
}

#[test]
fn a_hymn_is_found_everywhere_and_opens_at_its_stanza() {
    use project_on::global_search::Source;
    let path = {
        // Une base à soi : un cantique de plus que la démonstration.
        let dir = scratch().keep();
        let path = dir.join("project_on.db");
        std::fs::copy(fixture(), &path).unwrap();
        let mut db = Database::open(&path, po_db::Mode::ReadWrite).unwrap();
        let stanzas = ["Quand l'orage gronde", "Tu restes ma forteresse"].map(|t| (t.to_string(), false));
        db.save_hymn(None, "Mon refuge", &stanzas, Some("812"), "fr").unwrap();
        path
    };
    let mut h = harness(config(Some(path), None));
    h.state_mut().app().search_everywhere("forteresse");
    h.step();
    until(&mut h, |a| !a.global_results_now().1 && !a.global_results_now().0.is_empty());
    let app = h.state_mut().app();
    let at = app.global_results_now().0.iter().position(|r| r.source == Source::Hymns).expect("le cantique");
    app.open_global(at);
    assert_eq!(app.page, Page::Hymns);
    let slide = app.preview.as_ref().unwrap().program.slide();
    assert!(slide.text.contains("Tu restes ma forteresse"), "{}", slide.text);
}
