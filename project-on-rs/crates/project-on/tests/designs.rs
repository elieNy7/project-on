//! La page Designs et les sous-titres en direct, hors écran (aucune fenêtre) : un design de salle
//! essayé dans l'Aperçu puis appliqué au direct, et les sous-titres (S), seul habillage des sorties
//! Web, NDI et HDMI, qui montrent tout le texte du slide.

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
use project_on::{App, Boot, Config};

fn fixture() -> PathBuf {
    static PATH: OnceLock<(tempfile::TempDir, PathBuf)> = OnceLock::new();
    PATH.get_or_init(|| {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
        std::fs::create_dir_all(&base).unwrap();
        let dir = tempfile::tempdir_in(base).unwrap();
        let path = dir.path().join("project_on.db");
        let bibles = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../bible_json");
        Database::open_and_initialize(&path, &InitOptions { bible_json_dir: Some(bibles) }).unwrap();
        (dir, path)
    })
    .1
    .clone()
}

fn harness() -> Harness<'static, Boot> {
    let config = Config {
        fonts_dir: po_layout::bundled_fonts_dir(),
        locations: None,
        database: Some(fixture()),
        settings: Settings::default(),
        windowed_projection: true,
        web_port: None,
    };
    let mut h = Harness::builder()
        .with_size([1600.0, 940.0])
        .with_accessibility_check(false)
        .wgpu()
        .build_ui_state(|ui, boot: &mut Boot| boot.ui(ui), Boot::new(config));
    h.run_ok();
    h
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
    panic!("délai dépassé");
}

#[test]
fn a_room_design_is_tried_in_the_preview_then_applied_live() {
    let mut h = harness();
    // Un verset au direct, puis la page Designs.
    h.get_by_label("Bible").click();
    h.run_ok();
    h.get_by_label_contains("référence").click();
    h.run_ok();
    h.get_by_label_contains("référence").type_text("Jean 3:16");
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
    h.state_mut().app().take();
    h.ctx.memory_mut(|m| m.stop_text_input());
    until(&mut h, |a| a.live_frame().is_some() && !a.rendering());
    let before = h.state_mut().app().design.clone();

    h.get_by_label("Designs").click();
    h.run_ok();
    h.get_by_label_contains("Sous-titres en direct");
    // « Tout » : les designs de salle viennent en tête.
    h.get_by_label("Nuit profonde").click();
    h.run_ok();
    let app = h.state_mut().app();
    let tried = app.preview_design.clone().expect("le design est dans l'Aperçu");
    assert_eq!(app.design, before, "le direct n'a pas bougé");
    assert_ne!(tried, before);

    h.get_by_label("Appliquer au direct").click();
    h.run_ok();
    let app = h.state_mut().app();
    assert_eq!(app.design, tried);
    assert!(app.preview_design.is_none());
}

#[test]
fn s_shows_the_whole_slide_as_subtitle() {
    let mut h = harness();
    // Un long paragraphe de sermon au direct.
    h.get_by_label("La Foi").click();
    h.run_ok();
    h.get_by_label_contains("Elle prend Dieu au mot").click();
    h.run_ok();
    h.state_mut().app().take();
    until(&mut h, |a| a.live_frame().is_some() && !a.rendering());

    // Les sous-titres sont affichés d'office : tout le texte du slide (plus de morceaux).
    h.state_mut().app().subtitles.cut_for = None;
    assert!(h.state_mut().app().subtitles.shown, "affichés d'office");
    until(&mut h, |a| a.hub.program().context.subtitle.is_some());
    let app = h.state_mut().app();
    assert_eq!(app.subtitles.chunks.len(), 1);
    let live = app.live.as_ref().unwrap().program.slide();
    let shown = app.hub.program().context.subtitle.clone().unwrap().1;
    let words = |t: &str| po_text::words(t).join(" ").to_lowercase();
    assert_eq!(words(&shown), words(&live.text), "tout le texte");
    // Une flèche change de slide (← au dernier slide), et le sous-titre suit.
    let (row, count) = app.live.as_ref().map(|l| (l.program.current(), l.program.len())).unwrap();
    assert!(count > 1);
    let (key, expected) = if row + 1 < count { (Key::ArrowRight, row + 1) } else { (Key::ArrowLeft, row - 1) };
    h.key_press(key);
    h.run_ok();
    until(&mut h, |a| a.hub.program().context.subtitle.as_ref().is_some_and(|s| s.1 != shown));
    let app = h.state_mut().app();
    assert_eq!(app.live.as_ref().unwrap().program.current(), expected, "la flèche change de slide");
    // S : masqués ; S de nouveau : réaffichés.
    h.key_press(Key::S);
    h.run_ok();
    until(&mut h, |a| a.hub.program().context.subtitle.is_none());
    h.key_press(Key::S);
    h.run_ok();
    until(&mut h, |a| a.hub.program().context.subtitle.is_some());
}

#[test]
fn the_chosen_subtitles_dress_web_ndi_and_hdmi_but_not_the_projection() {
    use po_design::graphics::SubtitleLook;
    use po_design::library::DesignBody;
    let mut h = harness();
    let projection = h.state_mut().app().design.clone();
    h.get_by_label("Designs").click();
    h.run_ok();
    // Plus de bandeau ni de lower third : les slides de la salle et les sous-titres seulement.
    assert!(h.state_mut().app().designs.all().all(|d| d.body.offered()));
    let count = |h: &mut Harness<'static, Boot>| {
        h.state_mut().app().designs.all().filter(|d| matches!(d.body, DesignBody::Subtitles(_))).count()
    };
    assert_eq!(count(&mut h), SubtitleLook::ALL.len());
    h.get_by_label("Sous-titres").click();
    h.run_ok();
    h.get_by_label("Capsule").click();
    h.run_ok();
    h.get_by_label("Utiliser pour Web, NDI, HDMI").click();
    h.run_ok();
    let app = h.state_mut().app();
    assert_eq!(app.subtitles.name, "Capsule");
    assert_eq!(app.design, projection, "la projection garde son design");
    // Les sorties le reçoivent : l'écran Web, la source NDI et les sorties HDMI.
    until(&mut h, |a| a.hub.program().context.subtitle.as_ref().is_none_or(|(s, _)| s.look == SubtitleLook::Pill));
}

#[test]
fn the_chosen_designs_are_kept_between_launches() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    std::fs::create_dir_all(&dir).unwrap();
    let file = tempfile::tempdir_in(dir).unwrap().keep().join("designs-choisis.json");
    let choices = project_on::designs::Choices { subtitles: Some("st-capsule".into()) };
    choices.save(&file).unwrap();
    assert_eq!(project_on::designs::Choices::load(&file), choices);
    assert_eq!(project_on::designs::Choices::load(&file.with_extension("absent")), Default::default());
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}

#[test]
fn the_dressing_settings_restyle_the_subtitles() {
    use po_design::tuning::Tunings;
    use po_design::{Align, Rgba};
    let mut h = harness();
    // Un paragraphe de sermon au direct.
    h.get_by_label("La Foi").click();
    h.run_ok();
    h.get_by_label_contains("Elle prend Dieu au mot").click();
    h.run_ok();
    h.state_mut().app().take();
    until(&mut h, |a| a.live_frame().is_some() && !a.rendering());
    until(&mut h, |a| a.hub.program().context.subtitle.is_some());
    let designed = h.state_mut().app().hub.program().context.subtitle.clone().unwrap().0;

    // Réglages → Habillage : les sous-titres seulement, partis de leur design.
    h.get_by_label("Réglages").click();
    h.run_ok();
    assert_eq!(h.query_all_by_label("Réglages · Projection Web").count(), 0, "plus de projection Web");
    h.get_by_label("Réglages · Habillage").click();
    h.run_ok();
    let subtitles = h.state_mut().app().subtitles.name.clone();
    h.get_by_label(&format!("Design choisi : « {subtitles} » (page Designs)"));
    assert_eq!(h.query_all_by_label("Personnaliser : Diffusion").count(), 0);
    assert_eq!(h.query_all_by_label("Personnaliser : Lower third").count(), 0);
    h.get_by_label("Personnaliser : Sous-titres").scroll_to_me();
    h.run_ok();
    h.get_by_label("Personnaliser : Sous-titres").click();
    h.run_ok();
    let tunings = |h: &mut Harness<'static, Boot>| {
        let draft = h.state_mut().app().settings_view.draft.clone().unwrap();
        Tunings::from_section(draft.other.get("refonte_3"))
    };
    let mut t = tunings(&mut h);
    assert!(t.subtitles.enabled);
    // Personnaliser part du design : tant qu'aucune valeur ne change, rien ne bouge.
    assert_eq!(t.subtitles.apply_subtitles(&designed).font, designed.font);
    h.get_by_label("Non enregistré");

    // La police, la taille, l'alignement et la couleur changent, puis « Enregistrer ».
    let gold = Rgba::rgb(0xe7, 0xc0, 0x7e);
    t.subtitles.size = 64.0;
    t.subtitles.align = Align::Left;
    t.subtitles.family = "Montserrat".into();
    t.subtitles.color = gold;
    {
        let app = h.state_mut().app();
        let draft = app.settings_view.draft.as_mut().unwrap();
        let section = draft.other.entry("refonte_3".to_string()).or_insert_with(|| serde_json::json!({}));
        section.as_object_mut().unwrap().insert(po_design::tuning::KEY.into(), t.to_value());
    }
    h.run_ok();
    h.get_by_label("Enregistrer").click();
    h.run_ok();
    until(&mut h, |a| {
        a.hub.program().context.subtitle.as_ref().is_some_and(|(s, _)| s.font.size == 64.0 && s.align == Align::Left)
    });
    let (subtitle, _) = h.state_mut().app().hub.program().context.subtitle.clone().unwrap();
    assert_eq!((subtitle.font.family.as_str(), subtitle.font.color), ("Montserrat", gold));
    assert_eq!(subtitle.look, designed.look, "le style du design reste");
    // Les sous-titres au direct (Web, NDI, HDMI) : le texte à gauche, plus grand.
    let program = h.state_mut().app().hub.program();
    let list = h.state_mut().app().hub.layout(&program, po_web::ScreenKind::Subtitles, 1920.0, 1080.0);
    assert_eq!(list.background, Rgba::TRANSPARENT);
    let first = list.text_lines().next().unwrap();
    assert_eq!(first.anchor, po_layout::Anchor::Start);
    assert!(first.x < 1920.0 * 0.2, "{}", first.x);
    // La page Designs le signale.
    h.get_by_label("Designs").click();
    h.run_ok();
    assert_eq!(h.query_all_by_label("· police et couleurs : Réglages → Habillage").count(), 1);

    // Ne plus personnaliser : le design revient tel quel.
    h.get_by_label("Réglages").click();
    h.run_ok();
    h.get_by_label("Personnaliser : Sous-titres").scroll_to_me();
    h.run_ok();
    h.get_by_label("Personnaliser : Sous-titres").click();
    h.run_ok();
    assert!(!tunings(&mut h).subtitles.enabled);
    h.get_by_label("Enregistrer").click();
    h.run_ok();
    until(&mut h, |a| a.hub.program().context.subtitle.as_ref().is_some_and(|(s, _)| s.font == designed.font));
}

#[test]
fn the_full_screen_model_is_listed_in_designs_and_in_the_settings() {
    use po_design::graphics::SubtitleLook;
    use po_design::tuning::Tunings;
    let mut h = harness();
    h.get_by_label("La Foi").click();
    h.run_ok();
    h.get_by_label_contains("Elle prend Dieu au mot").click();
    h.run_ok();
    h.state_mut().app().take();
    until(&mut h, |a| a.live_frame().is_some() && !a.rendering());
    let look = |a: &App| a.hub.program().context.subtitle.as_ref().map(|(s, _)| s.look);

    // Réglages → Habillage : la liste des modèles, sans cocher « Personnaliser » d'abord.
    h.get_by_label("Réglages").click();
    h.run_ok();
    h.get_by_label("Réglages · Habillage").click();
    h.run_ok();
    h.get_by_label("Modèle des sous-titres").scroll_to_me();
    h.run_ok();
    h.get_by_label("Modèle des sous-titres").click();
    h.run_ok();
    h.get_by_label("Plein écran transparent").click();
    h.run_ok();
    h.get_by_label("Enregistrer").click();
    h.run_ok();
    until(&mut h, |a| look(a) == Some(SubtitleLook::FullScreen));
    // Les deux pages parlent du même modèle, et rien n'est personnalisé à tort.
    let app = h.state_mut().app();
    assert_eq!((app.subtitles.id.as_str(), app.subtitles.name.as_str()), ("st-plein-ecran", "Plein écran transparent"));
    assert!(!app.tunings.subtitles.enabled);
    assert_eq!(app.subtitle_style(), po_design::graphics::SubtitleStyle::new(SubtitleLook::FullScreen));
    // La sortie des sous-titres (Web, NDI, HDMI) : le texte en grand, au milieu, rien derrière.
    let program = app.hub.program();
    // Une fois le fondu d'entrée fini.
    let later = program.at + Duration::from_secs(5);
    let (list, _) = app.hub.layout_at(&program, po_web::ScreenKind::Subtitles, 1920.0, 1080.0, later);
    assert_eq!(list.background, po_design::Rgba::TRANSPARENT);
    assert!(!list.items.is_empty() && list.text_lines().count() == list.items.len(), "le texte seul");
    let [_, y, _, height] = list.stage;
    assert!((y + height / 2.0 - 540.0).abs() < 1.0, "{:?}", list.stage);

    // Page Designs : un autre modèle s'applique même si l'habillage est personnalisé…
    h.get_by_label("Personnaliser : Sous-titres").scroll_to_me();
    h.run_ok();
    h.get_by_label("Personnaliser : Sous-titres").click();
    h.run_ok();
    {
        let draft = h.state_mut().app().settings_view.draft.as_mut().unwrap();
        let mut tunings = Tunings::from_section(draft.other.get("refonte_3"));
        assert_eq!((tunings.subtitles.enabled, tunings.subtitles.size), (true, 120.0));
        tunings.subtitles.size = 150.0;
        tunings.subtitles.family = "Lora".into();
        draft.other["refonte_3"][po_design::tuning::KEY] = tunings.to_value();
    }
    h.run_ok();
    h.get_by_label("Enregistrer").click();
    h.run_ok();
    until(&mut h, |a| a.subtitle_style().font.size == 150.0);
    h.get_by_label("Designs").click();
    h.run_ok();
    h.get_by_label("Sous-titres").click();
    h.run_ok();
    let choose = |h: &mut Harness<'static, Boot>, name: &str| {
        h.get_by_label(name).scroll_to_me();
        h.run_ok();
        h.get_by_label(name).click();
        h.run_ok();
        h.get_by_label("Utiliser pour Web, NDI, HDMI").click();
        h.run_ok();
    };
    choose(&mut h, "Capsule");
    until(&mut h, |a| look(a) == Some(SubtitleLook::Pill));
    let app = h.state_mut().app();
    let style = app.subtitle_style();
    assert_eq!(style.font.size, 48.0, "la taille d'un sous-titre, pas celle du plein écran");
    assert_eq!(style.font.family, "Lora", "la police réglée reste");
    let saved = Tunings::from_section(app.settings.other.get("refonte_3")).subtitles;
    assert!(saved.enabled && saved.look == SubtitleLook::Pill);
    // … et le plein écran y est aussi.
    choose(&mut h, "Plein écran transparent");
    until(&mut h, |a| look(a) == Some(SubtitleLook::FullScreen));
}

#[test]
fn the_green_and_gold_card_is_listed_in_designs_and_in_the_settings() {
    use po_design::graphics::{SubtitleLook, SubtitleStyle};
    let mut h = harness();
    h.get_by_label("La Foi").click();
    h.run_ok();
    h.get_by_label_contains("Elle prend Dieu au mot").click();
    h.run_ok();
    h.state_mut().app().take();
    until(&mut h, |a| a.live_frame().is_some() && !a.rendering());
    let look = |a: &App| a.hub.program().context.subtitle.as_ref().map(|(s, _)| s.look);

    // Réglages → Habillage.
    h.get_by_label("Réglages").click();
    h.run_ok();
    h.get_by_label("Réglages · Habillage").click();
    h.run_ok();
    h.get_by_label("Modèle des sous-titres").scroll_to_me();
    h.run_ok();
    h.get_by_label("Modèle des sous-titres").click();
    h.run_ok();
    h.get_by_label("Carte verte et or").click();
    h.run_ok();
    h.get_by_label("Enregistrer").click();
    h.run_ok();
    until(&mut h, |a| look(a) == Some(SubtitleLook::VerseCard));
    let app = h.state_mut().app();
    assert_eq!(app.subtitle_style(), SubtitleStyle::new(SubtitleLook::VerseCard));
    // Les sorties : la carte, et la référence de la prédication dans son ruban.
    let program = app.hub.program();
    let later = program.at + Duration::from_secs(5);
    let (list, _) = app.hub.layout_at(&program, po_web::ScreenKind::Subtitles, 1920.0, 1080.0, later);
    assert!(list.items.iter().any(|i| matches!(i, po_layout::Item::Shape { .. })));
    let ribbon = list.text_lines().last().unwrap();
    assert!(ribbon.family == "Montserrat" && ribbon.text.contains("LA FOI"), "{}", ribbon.text);

    // Page Designs : la même carte, choisie, à côté des autres.
    h.get_by_label("Designs").click();
    h.run_ok();
    h.get_by_label("Sous-titres").click();
    h.run_ok();
    for (name, wanted) in [("Capsule", SubtitleLook::Pill), ("Carte verte et or", SubtitleLook::VerseCard)] {
        h.get_by_label(name).scroll_to_me();
        h.run_ok();
        h.get_by_label(name).click();
        h.run_ok();
        h.get_by_label("Utiliser pour Web, NDI, HDMI").click();
        h.run_ok();
        until(&mut h, |a| look(a) == Some(wanted));
    }
}

#[test]
fn the_full_frame_dressing_goes_to_ndi_only_when_chosen() {
    use po_design::full_frame::{FullFrame, KEY};
    let mut h = harness();
    h.get_by_label("Réglages").click();
    h.run_ok();
    h.get_by_label("Réglages · Habillage").click();
    h.run_ok();
    assert!(!h.state_mut().app().outputs.wanted().ndi_full, "les sous-titres, comme avant");
    h.get_by_label("Le plein cadre").scroll_to_me();
    h.run_ok();
    h.get_by_label("Le plein cadre").click();
    h.run_ok();
    h.get_by_label("Enregistrer").click();
    h.run_ok();
    until(&mut h, |a| a.outputs.wanted().ndi_full);
    let app = h.state_mut().app();
    let saved = FullFrame::from_section(app.settings.other.get("refonte_3"));
    assert_eq!(saved, FullFrame { ndi: true, ..FullFrame::default() });
    assert!(app.settings.other["refonte_3"].get(KEY).is_some());
    assert_eq!(app.hub.program().context.full, saved);
}
