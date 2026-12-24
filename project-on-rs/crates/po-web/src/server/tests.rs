//! Les essais du serveur, avec de vrais clients WebSocket et HTTP.

use super::*;
use crate::screens::ScreenState;
use std::time::Instant;
use tokio_tungstenite::tungstenite::Message as WsMessage;

type Socket = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

fn hub() -> Arc<Hub> {
    let dir = po_layout::bundled_fonts_dir();
    Hub::new(Fonts::from_files(&[dir.join("Passion One/PassionOne-Bold.ttf")]))
}

/// Le prochain message utile (sans les pings).
async fn next_message(stream: &mut Socket) -> ServerMessage {
    loop {
        let msg = tokio::time::timeout(Duration::from_secs(10), stream.next()).await.unwrap().unwrap().unwrap();
        if let WsMessage::Text(text) = msg {
            let parsed: ServerMessage = serde_json::from_str(&text).unwrap();
            if parsed != ServerMessage::Ping {
                return parsed;
            }
        }
    }
}

struct Frame {
    seq: u64,
    list: DisplayList,
    animation: Option<Animation>,
    hidden: bool,
}

async fn next_frame(stream: &mut Socket) -> Frame {
    loop {
        if let ServerMessage::Frame { seq, list, animation, hidden, .. } = next_message(stream).await {
            return Frame { seq, list, animation, hidden };
        }
    }
}

/// Rien d'autre qu'un ping pendant `wait`.
async fn quiet(stream: &mut Socket, wait: Duration) -> bool {
    let deadline = tokio::time::Instant::now() + wait;
    loop {
        match tokio::time::timeout_at(deadline, stream.next()).await {
            Err(_) => return true,
            Ok(Some(Ok(WsMessage::Text(text)))) => {
                if serde_json::from_str::<ServerMessage>(&text).unwrap() != ServerMessage::Ping {
                    return false;
                }
            }
            Ok(_) => {}
        }
    }
}

async fn open(addr: SocketAddr, screen: &str, width: u32, height: u32) -> (Socket, ServerMessage) {
    let (mut socket, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws/{screen}")).await.unwrap();
    let hello = next_message(&mut socket).await;
    socket
        .send(WsMessage::Text(format!(r#"{{"type":"hello","width":{width},"height":{height}}}"#).into()))
        .await
        .unwrap();
    (socket, hello)
}

async fn get(addr: SocketAddr, path: &str, cookie: Option<&str>) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
    let cookie = cookie.map(|c| format!("Cookie: {c}\r\n")).unwrap_or_default();
    s.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\n{cookie}Connection: close\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).await.unwrap();
    String::from_utf8_lossy(&out).to_string()
}

fn context() -> Context {
    Context::default()
}

/// Le contexte avec un sous-titre affiché.
fn subtitled(text: &str) -> Context {
    use po_design::graphics::{SubtitleLook, SubtitleStyle};
    Context { subtitle: Some((SubtitleStyle::new(SubtitleLook::Translucent), text.into())), ..context() }
}

fn scripture() -> Slide {
    Slide::new("Car Dieu a tant aimé le monde qu'il a donné son Fils unique.", "Jean 3:16", SlideSource::Bible)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn screens_receive_the_live_slide_at_their_own_size_and_after_reconnecting() {
    let hub = hub();
    let server = start(hub.clone(), "127.0.0.1:0".parse().unwrap()).unwrap();
    hub.update(Some(Slide::new("Premier", "", SlideSource::Custom)), subtitled("Premier"));

    // Deux écrans de tailles différentes ; l'ancienne adresse de la salle mène aux sous-titres.
    let (mut wide, hello) = open(server.addr, "salle", 1920, 1080).await;
    assert_eq!(
        hello,
        ServerMessage::Hello {
            version: PROTOCOL_VERSION,
            screen: "salle".into(),
            kind: "sous-titres".into(),
            transparent: true
        }
    );
    let (mut square, _) = open(server.addr, "sous-titres", 1024, 768).await;
    let frame = next_frame(&mut wide).await;
    assert_eq!((frame.seq, frame.list.width, frame.list.height), (1, 1920.0, 1080.0));
    let frame = next_frame(&mut square).await;
    assert_eq!((frame.list.width, frame.list.height), (1024.0, 768.0));
    assert_eq!(hub.connected(), 2);

    // Un changement du direct arrive vite chez les deux.
    let sent = Instant::now();
    let seq = hub.update(Some(scripture()), subtitled("Car Dieu a tant aimé le monde"));
    let frame = next_frame(&mut wide).await;
    assert_eq!(frame.seq, seq);
    assert!(frame.list.text_lines().any(|l| l.text.contains("Dieu")));
    assert_eq!(frame.animation, None, "les sous-titres changent sans transition");
    assert_eq!(next_frame(&mut square).await.seq, seq);
    assert!(sent.elapsed() < Duration::from_millis(500));

    // Les accusés de réception remontent dans le registre.
    wide.send(WsMessage::Text(format!(r#"{{"type":"ack","seq":{seq}}}"#).into())).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let screens = hub.screens();
    assert_eq!(screens.len(), 2);
    let wide_info = screens.iter().find(|s| s.width == 1920.0).unwrap();
    assert_eq!((wide_info.acked, wide_info.kind, wide_info.state), (seq, ScreenKind::Subtitles, ScreenState::Ok));
    assert!(wide_info.local());

    // Coupure : l'écran reste une minute dans la régie, en « déconnecté ».
    drop(square);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(hub.connected(), 1);
    assert!(hub.screens().iter().any(|s| s.state == ScreenState::Dropped));
    // Reprise : l'état courant revient aussitôt, et la trace orange disparaît.
    let (mut again, _) = open(server.addr, "sous-titres", 800, 600).await;
    assert_eq!(next_frame(&mut again).await.seq, seq);
    assert!(hub.screens().iter().all(|s| s.state != ScreenState::Dropped));

    // Une « commande » envoyée par un écran ne change rien.
    again.send(WsMessage::Text(r#"{"type":"take"}"#.into())).await.unwrap();
    hub.publish(Slide::new("Troisième", "", SlideSource::Custom));
    assert_eq!(next_frame(&mut again).await.seq, seq + 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_screen_shows_the_subtitles() {
    let hub = hub();
    let server = start(hub.clone(), "127.0.0.1:0".parse().unwrap()).unwrap();
    hub.update(Some(scripture()), subtitled("Car Dieu a tant aimé le monde"));

    // Les anciennes adresses (salle, diffusion, retour) : les mêmes sous-titres, sur fond transparent.
    for name in ["salle", "diffusion", "retour", "sous-titres"] {
        let (mut screen, hello) = open(server.addr, name, 1920, 1080).await;
        assert!(matches!(hello, ServerMessage::Hello { transparent: true, ref kind, .. } if kind == "sous-titres"));
        let subs = next_frame(&mut screen).await;
        assert_eq!(subs.list.background.alpha(), 0.0, "{name}");
        assert!(subs.list.text_lines().any(|l| l.text.contains("Dieu")), "{name}");
        assert!(subs.list.text_lines().any(|l| l.text == "Jean 3:16"), "{name} : la référence sous le texte");
    }
    drop(server);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hidden_text_hides_the_subtitles() {
    let hub = hub();
    let server = start(hub.clone(), "127.0.0.1:0".parse().unwrap()).unwrap();
    let words = "Car Dieu a tant aimé le monde";
    let seq = hub.update(Some(scripture()), subtitled(words));
    let (mut subtitles, _) = open(server.addr, "sous-titres", 1280, 720).await;
    assert!(next_frame(&mut subtitles).await.list.text_lines().any(|l| l.text.contains("Dieu")));

    // La même mise à jour deux fois : rien n'est renvoyé.
    hub.update(None, subtitled(words));
    assert!(quiet(&mut subtitles, Duration::from_millis(300)).await);

    // Texte masqué : les sous-titres disparaissent, sans nouveau slide.
    hub.update(None, Context { hidden: true, ..subtitled(words) });
    let frame = next_frame(&mut subtitles).await;
    assert!(frame.list.items.is_empty() && frame.seq == seq && !frame.hidden, "vides, sans voile");
    drop(server);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_restarted_server_on_the_same_port_gets_its_screens_back() {
    let hub = hub();
    let server = start(hub.clone(), "127.0.0.1:0".parse().unwrap()).unwrap();
    let addr = server.addr;
    let seq = hub.publish(scripture());
    let (mut screen, _) = open(addr, "salle", 1920, 1080).await;
    assert_eq!(next_frame(&mut screen).await.seq, seq);

    // Arrêt (fermeture de la régie, changement d'accès) : l'écran est prévenu, la connexion se ferme.
    drop(server);
    let closed = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match screen.next().await {
                Some(Ok(WsMessage::Close(frame))) => return frame.map(|f| u16::from(f.code)),
                Some(Ok(_)) => {}
                _ => return None,
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(closed, Some(1012));
    assert!(tokio_tungstenite::connect_async(format!("ws://{addr}/ws/salle")).await.is_err());

    // Même port, nouveau serveur : l'écran revient et reçoit le direct, qui a changé entre-temps.
    let seq =
        hub.update(Some(Slide::new("Pendant la coupure", "", SlideSource::Custom)), subtitled("Pendant la coupure"));
    let _server = start(hub.clone(), addr).unwrap();
    let (mut screen, _) = open(addr, "salle", 1920, 1080).await;
    let frame = next_frame(&mut screen).await;
    assert_eq!(frame.seq, seq);
    assert!(frame.list.text_lines().any(|l| l.text.contains("coupure")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn network_screens_need_the_token() {
    let hub = hub();
    // Le poste lui-même n'est pas dispensé ici : c'est lui qui joue l'appareil du réseau.
    hub.set_access(Access { token: Some("jeton123".into()), loopback_trusted: false });
    let server = start(hub.clone(), "127.0.0.1:0".parse().unwrap()).unwrap();
    let addr = server.addr;
    assert!(get(addr, "/ecran/salle", None).await.starts_with("HTTP/1.1 403"));
    assert!(get(addr, "/polices.css", None).await.starts_with("HTTP/1.1 403"));
    assert!(tokio_tungstenite::connect_async(format!("ws://{addr}/ws/salle")).await.is_err());
    assert!(tokio_tungstenite::connect_async(format!("ws://{addr}/ws/salle?t=faux")).await.is_err());

    // L'adresse du QR code : la page passe et dépose le jeton en cookie.
    let page = get(addr, "/ecran/salle?t=jeton123", None).await;
    assert!(page.starts_with("HTTP/1.1 200"));
    assert!(page.to_lowercase().contains("set-cookie: po_t=jeton123"));
    assert!(get(addr, "/polices.css", Some("po_t=jeton123")).await.starts_with("HTTP/1.1 200"));
    let (mut socket, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws/salle?t=jeton123")).await.unwrap();
    assert!(matches!(next_message(&mut socket).await, ServerMessage::Hello { .. }));

    // Le poste de la régie (OBS) entre sans jeton quand il est dispensé.
    hub.set_access(Access::lan("jeton123"));
    assert!(get(addr, "/ecran/diffusion", None).await.starts_with("HTTP/1.1 200"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_2x_addresses_still_work() {
    let hub = hub();
    let server = start(hub.clone(), "127.0.0.1:0".parse().unwrap()).unwrap();
    let addr = server.addr;
    for path in ["/obs", "/obs.html", "/presentation/obs", "/presentation/obs.html"] {
        let response = get(addr, path, None).await;
        assert!(response.starts_with("HTTP/1.1 307"), "{path} : {response}");
        assert!(response.to_lowercase().contains("location: /ecran/sous-titres\r\n"), "{response}");
    }
    let response = get(addr, "/obs?scene=principale", None).await;
    assert!(response.to_lowercase().contains("location: /ecran/sous-titres?scene=principale"));

    // `/slide.json` : le slide au direct, avec les champs de la 2.8.
    assert!(get(addr, "/slide.json", None).await.contains("\"hidden\":true"), "rien au direct");
    hub.publish(scripture());
    let json = get(addr, "/presentation/slide.json", None).await;
    let body: serde_json::Value = serde_json::from_str(json.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(body["reference"], "Jean 3:16");
    assert_eq!(body["source"], "bible");
    assert_eq!(body["hidden"], false);

    // Les pages : les sous-titres sont transparents (anciennes adresses comprises) ; l'accueil
    // liste l'écran.
    assert!(get(addr, "/ecran/sous-titres", None).await.contains("<body class=\"transparent\">"));
    assert!(get(addr, "/ecran/diffusion", None).await.contains("<body class=\"transparent\">"));
    assert!(get(addr, "/ecran/retour", None).await.contains("<body class=\"transparent\">"));
    let js = get(addr, "/ecran.js", None).await;
    assert!(js.contains(&format!("const PROTOCOL = {PROTOCOL_VERSION};")));
    let index = get(addr, "/", None).await;
    for (name, _, _, _) in PRESETS {
        assert!(index.contains(&format!("/ecran/{name}")), "{name} absent de l'accueil");
    }
    let (_screen, _) = open(addr, "hall", 1280, 720).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let index = get(addr, "/", None).await;
    assert!(index.contains("/ecran/hall") && index.contains("1 connecté"));
    let css = get(addr, "/polices.css", None).await;
    assert!(css.contains("font-family:\"Passion One\"") && css.contains("font-weight:700 700"), "{css}");
    assert!(get(addr, "/polices/0", None).await.starts_with("HTTP/1.1 200"));
    assert!(get(addr, "/polices/99", None).await.starts_with("HTTP/1.1 404"));
}

#[test]
fn a_busy_port_moves_to_the_next_one() {
    let hub = hub();
    let first = start(hub.clone(), "127.0.0.1:0".parse().unwrap()).unwrap();
    let port = first.addr.port();
    let second = start_near(hub, "127.0.0.1".parse().unwrap(), port).unwrap();
    assert_ne!(second.addr.port(), port);
    assert!(second.addr.port() > port && second.addr.port() < port + 10);
}

/// Les transitions du navigateur sont celles du vidéoprojecteur : le code JavaScript de `ecran.js`
/// (exécuté par Node, s'il est installé) donne les mêmes couches que `po_layout::transition::plan`.
#[test]
fn the_browser_transitions_are_the_projector_ones() {
    use po_design::{AnimationKind, Direction};
    use po_layout::transition::{Layer, plan};
    // Le dossier temporaire de Windows est fermé aux exécutables d'essai : `target/tmp`.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join(format!("po-web-plan-{}.js", std::process::id()));
    let js = include_str!("../../web/ecran.js");
    let (Some(start), Some(end)) = (js.find("  function ease(t)"), js.find("  // Un support animé")) else {
        panic!("fonctions de transition introuvables dans ecran.js");
    };
    let kinds = [
        (AnimationKind::None, "none"),
        (AnimationKind::Fade, "fade"),
        (AnimationKind::Slide, "slide"),
        (AnimationKind::Scale, "scale"),
        (AnimationKind::Blur, "blur"),
        (AnimationKind::Reveal, "reveal"),
    ];
    let directions =
        [(Direction::Up, "up"), (Direction::Down, "down"), (Direction::Left, "left"), (Direction::Right, "right")];
    let times = [0.0f32, 0.1, 0.25, 0.4, 0.5, 0.6, 0.75, 0.9, 1.0];
    let stage = [100.0f32, 80.0, 1720.0, 920.0];
    let mut cases = Vec::new();
    let mut expected = Vec::new();
    for (kind, kind_name) in kinds {
        for (direction, direction_name) in directions {
            for t in times {
                let animation = Animation { kind, duration_ms: 700, direction };
                cases.push(
                    serde_json::json!({"kind": kind_name, "direction": direction_name, "duration_ms": 700, "t": t}),
                );
                expected.push(plan(stage, 1920.0, 1080.0, &animation, t));
            }
        }
    }
    let program = format!(
        "let transparent = false;\n{}\nconst cases = {};\nconsole.log(JSON.stringify(cases.map(c => plan({:?}, 1920, 1080, c, c.t))));\n",
        &js[start..end],
        serde_json::to_string(&cases).unwrap(),
        stage,
    );
    std::fs::write(&script, program).unwrap();
    let output = std::process::Command::new("node").arg(&script).output();
    let _ = std::fs::remove_file(&script);
    let Ok(output) = output else {
        eprintln!("Node absent : comparaison des transitions sautée");
        return;
    };
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let got: Vec<Vec<serde_json::Value>> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(got.len(), expected.len());
    // Le navigateur calcule en f64, la projection en f32 : à un centième de pixel près.
    let close = |a: f64, b: f32| (a - f64::from(b)).abs() < 1e-2 + 1e-5 * f64::from(b).abs();
    for ((case, js), rust) in cases.iter().zip(&got).zip(&expected) {
        assert_eq!(js.len(), rust.len(), "{case} : {js:?} / {rust:?}");
        for (j, r) in js.iter().zip(rust) {
            let layer = if r.layer == Layer::From { "from" } else { "to" };
            assert_eq!(j["layer"], layer, "{case}");
            for (key, value) in
                [("opacity", r.opacity), ("dx", r.dx), ("dy", r.dy), ("scale", r.scale), ("blur", r.blur)]
            {
                assert!(close(j[key].as_f64().unwrap(), value), "{case} {key} : {} / {value}", j[key]);
            }
            for i in 0..2 {
                assert!(close(j["origin"][i].as_f64().unwrap(), r.origin[i]), "{case} origine");
            }
            match r.clip {
                None => assert!(j["clip"].is_null(), "{case} découpe"),
                Some(clip) => {
                    for i in 0..4 {
                        assert!(close(j["clip"][i].as_f64().unwrap(), clip[i]), "{case} découpe");
                    }
                }
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn subtitles_show_the_current_chunk_and_nothing_when_hidden() {
    use po_design::graphics::{SubtitleLook, SubtitleStyle};
    let hub = hub();
    let server = start(hub.clone(), "127.0.0.1:0".parse().unwrap()).unwrap();
    hub.update(Some(scripture()), context());
    let (mut subtitles, _) = open(server.addr, "sous-titres", 1920, 1080).await;
    let frame = next_frame(&mut subtitles).await;
    assert!(frame.list.items.is_empty() && frame.list.background.alpha() == 0.0, "masqués : rien");
    let style = SubtitleStyle::new(SubtitleLook::BoxPerLine);
    hub.update(None, Context { subtitle: Some((style.clone(), "Que ton règne vienne".into())), ..context() });
    let frame = next_frame(&mut subtitles).await;
    assert!(frame.list.text_lines().any(|l| l.text.contains("règne")));
    assert!(frame.list.items.iter().any(|i| matches!(i, Item::Rect { .. })), "une boîte par ligne");
    assert_eq!(frame.animation, None);
    hub.update(None, Context { subtitle: Some((style, "Que ta volonté soit faite".into())), ..context() });
    assert!(next_frame(&mut subtitles).await.list.text_lines().any(|l| l.text.contains("volonté")));
    // La carte verte et or : ses formes arrivent telles quelles, et `ecran.js` sait les dessiner.
    let style = SubtitleStyle::new(SubtitleLook::VerseCard);
    hub.update(None, Context { subtitle: Some((style, "Que ton nom soit sanctifié".into())), ..context() });
    let list = next_frame(&mut subtitles).await.list;
    let expected = hub.layout(&hub.program(), ScreenKind::Subtitles, 1920.0, 1080.0);
    assert_eq!(list, expected);
    let shape = list.items.iter().find(|i| matches!(i, Item::Shape { .. })).expect("la carte");
    let json = serde_json::to_value(shape).unwrap();
    assert_eq!(json["kind"], "shape");
    let steps = json["steps"].as_array().unwrap();
    assert!(steps[0]["move"].is_array() && steps.iter().any(|s| s["cubic"].as_array().is_some_and(|c| c.len() == 6)));
    assert_eq!(steps.last().unwrap(), "close");
}

#[test]
fn outputs_render_on_a_key_color_or_show_the_test_pattern() {
    let hub = hub();
    hub.update(Some(scripture()), subtitled("Car Dieu a tant aimé le monde"));
    let program = hub.program();
    let green = Rgba::rgb(0, 255, 0);
    let (pixels, next) = hub.render_rgba(&program, ScreenKind::Subtitles, 320, 180, Some(green), false);
    assert_eq!(pixels.len(), 320 * 180 * 4);
    assert_eq!(&pixels[..4], &[0, 255, 0, 255], "le coin est de la couleur de clé");
    assert_eq!(next, None);
    let (transparent, _) = hub.render_rgba(&program, ScreenKind::Subtitles, 320, 180, None, false);
    assert_eq!(transparent[3], 0, "NDI : le fond reste transparent");
    let (pattern, _) = hub.render_rgba(&program, ScreenKind::Subtitles, 320, 180, Some(green), true);
    // La première barre de la mire : gris 75 %.
    assert_eq!(&pattern[(20 * 320 + 10) * 4..(20 * 320 + 10) * 4 + 3], &[192, 192, 192]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_hidden_window_gets_a_16_9_layout_instead_of_a_tiny_one() {
    let hub = hub();
    let server = start(hub.clone(), "127.0.0.1:0".parse().unwrap()).unwrap();
    hub.publish(scripture());
    let (mut socket, _) = open(server.addr, "sous-titres", 0, 0).await;
    let frame = next_frame(&mut socket).await;
    assert_eq!((frame.list.width, frame.list.height), (1920.0, 1080.0));
}

#[test]
fn an_hdmi_output_can_enlarge_and_move_the_subtitles() {
    let hub = hub();
    hub.update(Some(scripture()), subtitled("Car Dieu a tant aimé le monde qu'il a donné son Fils unique."));
    let program = hub.program();
    let key = Some(Rgba::rgb(0, 255, 0));
    // La plus haute ligne de pixels qui n'est pas de la couleur de clé.
    let top_of_text =
        |pixels: &[u8]| pixels.as_chunks::<4>().0.iter().position(|p| p[..3] != [0, 255, 0]).map(|i| i / 640).unwrap();
    let (plain, _) = hub.render_rgba(&program, ScreenKind::Subtitles, 640, 360, key, false);
    let bigger = Adjust::from_settings(150, 0);
    let (large, _) = hub.render_rgba_adjusted(&program, ScreenKind::Subtitles, 640, 360, key, false, bigger);
    assert!(top_of_text(&large) < top_of_text(&plain), "le texte agrandi monte depuis le bas");
    // Les sous-titres restent en bas : rien ne déborde sous l'image.
    let bottom_row = &large[(359 * 640) * 4..];
    assert!(bottom_row.as_chunks::<4>().0.iter().all(|p| p[..3] == [0, 255, 0]));
    let lower = Adjust::from_settings(100, -100);
    let (moved, _) = hub.render_rgba_adjusted(&program, ScreenKind::Subtitles, 640, 360, key, false, lower);
    assert!(top_of_text(&moved) + 25 < top_of_text(&plain), "décalé vers le haut");
    assert_eq!(Adjust::from_settings(500, -900), Adjust { scale: 1.8, offset_y: -300.0 });
}

#[test]
fn the_subtitles_fade_in_then_stay_still() {
    use po_design::AnimationKind;
    use po_design::graphics::{SubtitleLook, SubtitleStyle};
    let hub = hub();
    let mut style = SubtitleStyle::new(SubtitleLook::Translucent);
    style.entrance.kind = AnimationKind::Slide;
    style.entrance.duration_ms = 400;
    let context = Context { subtitle: Some((style, "Que ton règne vienne".into())), ..context() };
    hub.update(Some(scripture()), context);
    let program = hub.program();
    // Au début : un groupe à moitié transparent, un peu plus bas, redessiné à 30 images par seconde.
    let (list, next) = hub.layout_at(&program, ScreenKind::Subtitles, 1920.0, 1080.0, program.at);
    let Some(Item::Group(group)) = list.items.first() else { panic!("un groupe pendant l'entrée") };
    assert!(group.opacity < 0.1 && group.dy > 0.0);
    assert_eq!(next, Some(Duration::from_millis(33)));
    // Après l'entrée : les sous-titres immobiles, plus rien à redessiner.
    let later = program.at + Duration::from_millis(500);
    let (list, next) = hub.layout_at(&program, ScreenKind::Subtitles, 1920.0, 1080.0, later);
    assert!(list.text_lines().any(|l| l.text.contains("règne")));
    assert!(!list.items.iter().any(|i| matches!(i, Item::Group(_))));
    assert_eq!(next, None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_full_frame_screen_shows_the_whole_slide_beside_the_subtitles() {
    let hub = hub();
    let server = start(hub.clone(), "127.0.0.1:0".parse().unwrap()).unwrap();
    let (mut full, hello) = open(server.addr, "plein-cadre", 1920, 1080).await;
    assert!(matches!(hello, ServerMessage::Hello { transparent: true, ref kind, .. } if kind == "plein-cadre"));
    let (mut subtitles, _) = open(server.addr, "sous-titres", 1920, 1080).await;
    let still = FullFrame { fade: false, ..FullFrame::default() };
    let context = Context { full: still.clone(), ..subtitled("Car Dieu a tant aimé") };
    hub.update(Some(scripture()), context.clone());
    let shown = |list: &DisplayList| list.text_lines().map(|l| l.text.clone()).collect::<Vec<_>>().join(" ");
    let mut frame = next_frame(&mut full).await;
    while frame.seq == 0 {
        frame = next_frame(&mut full).await;
    }
    assert_eq!(frame.list.background, Rgba::TRANSPARENT);
    // Tout le slide, même quand les sous-titres n'en montrent qu'un morceau.
    assert_eq!(shown(&frame.list), "Car Dieu a tant aimé le monde qu'il a donné son Fils unique. Jean 3:16");
    let mut frame = next_frame(&mut subtitles).await;
    while frame.seq == 0 {
        frame = next_frame(&mut subtitles).await;
    }
    assert!(!shown(&frame.list).contains("le monde"));

    // Un réglage du plein cadre ne renvoie rien à l'écran des sous-titres.
    let left = FullFrame { align: po_design::Align::Left, ..still };
    hub.update(None, Context { full: left.clone(), ..context.clone() });
    let list = next_frame(&mut full).await.list;
    assert_eq!(list.text_lines().next().unwrap().anchor, po_layout::Anchor::Start);
    assert!(quiet(&mut subtitles, Duration::from_millis(300)).await);

    // Les sous-titres masqués (S) : le plein cadre reste ; le texte masqué (B) : il disparaît.
    hub.update(None, Context { subtitle: None, full: left.clone(), ..context.clone() });
    assert!(quiet(&mut full, Duration::from_millis(300)).await);
    hub.update(None, Context { hidden: true, full: left, ..context });
    assert!(next_frame(&mut full).await.list.items.is_empty());
}

#[test]
fn the_full_frame_fades_in_and_its_image_is_transparent_around_the_text() {
    let hub = hub();
    hub.update(Some(scripture()), subtitled("Car Dieu"));
    let program = hub.program();
    let at =
        |ms| hub.layout_at(&program, ScreenKind::FullFrame, 1920.0, 1080.0, program.at + Duration::from_millis(ms));
    let (list, next) = at(100);
    assert!(next.is_some() && matches!(&list.items[0], Item::Group(g) if g.opacity > 0.0 && g.opacity < 1.0));
    let (list, next) = at(400);
    assert!(next.is_none() && matches!(list.items[0], Item::Text(_)));
    // L'image de la source NDI : du texte au milieu, rien dans les coins.
    let still = Context { full: FullFrame { fade: false, ..FullFrame::default() }, ..Context::default() };
    hub.update(None, still);
    let (pixels, _) = hub.render_rgba(&hub.program(), ScreenKind::FullFrame, 640, 360, None, false);
    let alpha = |x: usize, y: usize| pixels[(y * 640 + x) * 4 + 3];
    for (x, y) in [(2, 2), (637, 2), (2, 357), (637, 357), (610, 300)] {
        assert_eq!(alpha(x, y), 0, "{x}, {y}");
    }
    assert!(pixels.chunks(4).any(|p| p[3] == 255), "du texte opaque");
}

#[test]
fn a_church_screen_reaches_the_outputs_only_if_the_church_wants_it() {
    use po_design::church::{ChurchProfile, ChurchScreen, ChurchView};
    let hub = hub();
    let church = serde_json::json!({ "name": "Église de l'Exemple", "socials": { "phone": "+000 00 000 0001" } });
    let mut profile = ChurchProfile::from_settings(Some(&church));
    let view = |profile: &ChurchProfile| {
        Some(Arc::new(ChurchView { screen: ChurchScreen::Contacts, profile: profile.clone() }))
    };
    // Une image au direct porte son nom comme référence : il ne doit pas s'écrire sur les sorties.
    let image = Slide::new("", "Contacts", SlideSource::Custom);
    hub.update(Some(image), Context { church: view(&profile), ..Context::default() });
    let late = Duration::from_secs(5);
    let at = |kind| {
        let program = hub.program();
        hub.layout_at(&program, kind, 1920.0, 1080.0, program.at + late).0
    };
    assert!(at(ScreenKind::Subtitles).items.is_empty(), "par défaut, rien de nouveau sur les sorties");
    assert!(at(ScreenKind::FullFrame).items.is_empty());

    profile.on_outputs = true;
    let context = Context { church: view(&profile), ..Context::default() };
    hub.update(None, context.clone());
    let shown = |list: &DisplayList| list.text_lines().map(|l| l.text.clone()).collect::<Vec<_>>().join(" | ");
    let strip = at(ScreenKind::Subtitles);
    assert!(shown(&strip).contains("+000 00 000 0001"), "{}", shown(&strip));
    assert!(strip.stage[1] > 700.0, "une carte en bas de l'image : {:?}", strip.stage);
    let panel = at(ScreenKind::FullFrame);
    assert!(shown(&panel).contains("Nous contacter") && panel.background == Rgba::TRANSPARENT);
    // Avec des sous-titres en plein écran, l'écran de l'église l'est aussi.
    hub.update(None, Context { church_full: true, ..context.clone() });
    assert!(shown(&at(ScreenKind::Subtitles)).contains("Nous contacter"));
    // Le texte masqué (B) masque aussi l'écran de l'église.
    hub.update(None, Context { hidden: true, ..context });
    assert!(at(ScreenKind::Subtitles).items.is_empty());
}
