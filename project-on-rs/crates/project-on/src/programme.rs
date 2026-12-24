//! Le programme au direct, tel que l'opérateur le suit : le titre est écrit une fois en tête, et
//! chaque slide ne montre que son repère (le verset, le paragraphe, la strophe). Les parties d'un
//! même texte découpé ne répètent pas leur repère. Pur calcul, sans interface.

use po_design::SlideSource;
use po_program::Program;

use crate::rows::short_marker;

/// Ce qui se lit en face d'un slide du programme.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    /// La référence entière, au-dessus du texte : un programme mêlé (une playlist), ou un repère
    /// trop long pour la marge.
    pub heading: String,
    /// Le repère dans la marge ; vide pour la suite d'un texte découpé.
    pub marker: String,
}

/// « … (2/3) » : la référence sans le compteur de parties, et ce compteur.
fn split_part(reference: &str) -> (&str, Option<(usize, usize)>) {
    let none = (reference.trim(), None);
    let Some(open) = reference.rfind(" (") else { return none };
    let Some(inside) = reference[open + 2..].trim_end().strip_suffix(')') else { return none };
    let Some((a, b)) = inside.split_once('/') else { return none };
    match (a.parse(), b.parse()) {
        (Ok(a), Ok(b)) => (reference[..open].trim(), Some((a, b))),
        _ => none,
    }
}

/// Ce qui reste d'une référence une fois le titre du programme retiré, réduit à son repère.
fn marker(source: &SlideSource, title: &str, reference: &str) -> String {
    let rest = match reference.strip_prefix(title) {
        Some(rest) if !title.is_empty() => rest,
        // « Jean 3:16-18 » en titre, « Jean 3:17 » en référence.
        _ if *source == SlideSource::Bible => reference.rsplit(':').next().unwrap_or(reference),
        _ => match reference.rsplit_once(" - ").or_else(|| reference.rsplit_once(" · ")) {
            Some((_, last)) => last,
            None => reference,
        },
    };
    let rest = rest.trim_matches(|c: char| c.is_whitespace() || matches!(c, '-' | ':' | '·' | '—'));
    // « Page 40 §3 » : « 40-3 », comme dans le livre et dans sa page.
    if let Some((page, n)) = rest.strip_prefix("Page ").and_then(|r| r.split_once(" §")) {
        return format!("{page}-{n}");
    }
    short_marker(rest).to_string()
}

/// Le plus long repère qui tient dans la marge (en lettres).
const LONGEST: usize = 9;

/// Ce qui se lit en face du slide `index`.
pub fn row(program: &Program, index: usize) -> Row {
    let Some(slide) = program.slides.get(index) else { return Row::default() };
    let continues = index > 0 && program.slides[index - 1].entry == slide.entry;
    if continues {
        return Row::default();
    }
    let (reference, _) = split_part(&slide.reference);
    let number = (slide.entry + 1).to_string();
    // Des genres mêlés (une playlist) : la référence entière, et le rang dans la liste.
    if !program.kinds.is_empty() {
        return Row { heading: reference.replace('\n', " · "), marker: number };
    }
    let marker = marker(&program.source, &program.title, reference);
    if marker.is_empty() {
        Row { heading: String::new(), marker: number }
    } else if marker.chars().count() > LONGEST {
        // Une image, un titre : la référence se lit au-dessus, le rang dans la marge.
        Row { heading: marker, marker: number }
    } else {
        Row { heading: String::new(), marker }
    }
}

/// Le dernier nombre d'un repère (« E-76 » → 76, « 40-3 » → 3, « 16 » → 16).
fn number_of(marker: &str) -> Option<usize> {
    let digits: String = marker.chars().rev().skip_while(|c| !c.is_ascii_digit()).collect::<String>();
    let tail: String = digits.chars().take_while(char::is_ascii_digit).collect();
    tail.chars().rev().collect::<String>().parse().ok()
}

/// Le slide que désigne un numéro tapé : le verset 16, le paragraphe 12, la strophe 2, ou le rang
/// dans une playlist.
pub fn find(program: &Program, number: usize) -> Option<usize> {
    (0..program.len()).find(|i| {
        let marker = row(program, *i).marker;
        // Un refrain numéroté (« Refrain 2 ») n'est pas la strophe 2.
        !marker.starts_with("Refrain") && number_of(&marker) == Some(number)
    })
}

/// Le nom de ce que compte un numéro tapé, pour l'opérateur.
pub fn unit(program: &Program) -> &'static str {
    if !program.kinds.is_empty() {
        return "élément";
    }
    match program.source {
        SlideSource::Bible => "verset",
        SlideSource::Hymn => "strophe",
        SlideSource::Sermon | SlideSource::Expose | SlideSource::Brochure | SlideSource::Book => "paragraphe",
        _ => "slide",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use po_program::{Cue, Entry};
    use po_settings::SplitSettings;

    fn program(source: SlideSource, title: &str, entries: &[(&str, &str)]) -> Program {
        let entries = entries.iter().map(|(r, t)| Entry::new(*r, *t)).collect();
        Program::from_cue(&Cue::new(source, title, entries, 0), &SplitSettings::default()).unwrap()
    }

    fn markers(p: &Program) -> Vec<String> {
        (0..p.len()).map(|i| row(p, i).marker).collect()
    }

    #[test]
    fn a_chapter_shows_its_verses_and_a_range_too() {
        let p = program(SlideSource::Bible, "Jean 3", &[("Jean 3:16", "Car Dieu"), ("Jean 3:17", "Dieu")]);
        assert_eq!(markers(&p), ["16", "17"]);
        let p = program(SlideSource::Bible, "Jean 3:16-18", &[("Jean 3:16", "Car Dieu"), ("Jean 3:17", "Dieu")]);
        assert_eq!(markers(&p), ["16", "17"]);
        assert_eq!(find(&p, 17), Some(1));
        assert_eq!(find(&p, 3), None, "le chapitre n'est pas un verset");
    }

    #[test]
    fn sermons_hymns_and_books_show_their_marker() {
        let p = program(
            SlideSource::Sermon,
            "57-1229 - La Foi",
            &[("57-1229 - La Foi - ¶12", "Texte"), ("57-1229 - La Foi - E-13", "Suite")],
        );
        assert_eq!(markers(&p), ["12", "E-13"]);
        assert_eq!(find(&p, 13), Some(1));
        let p = program(
            SlideSource::Hymn,
            "12 - Grâce infinie",
            &[("12 - Grâce infinie - Strophe 1", "Grâce"), ("12 - Grâce infinie - Refrain 2", "Alléluia")],
        );
        assert_eq!(markers(&p), ["1", "Refrain 2"]);
        assert_eq!(find(&p, 2), None, "un refrain n'est pas une strophe");
        let p = program(
            SlideSource::Expose,
            "Exposé des Sept Âges — Éphèse",
            &[("Exposé des Sept Âges — Éphèse · Page 40 §3", "Texte")],
        );
        assert_eq!(markers(&p), ["40-3"]);
    }

    #[test]
    fn the_parts_of_a_long_text_do_not_repeat_the_marker() {
        let long = "Elle prend Dieu au mot et elle s'y tient. ".repeat(40);
        let p = program(SlideSource::Sermon, "La Foi", &[("La Foi - ¶1", &long), ("La Foi - ¶2", "Court.")]);
        assert!(p.len() > 2);
        let all = markers(&p);
        assert_eq!(all[0], "1");
        assert_eq!(all[1], "");
        assert_eq!(all.last().unwrap(), "2");
    }

    #[test]
    fn a_playlist_shows_whole_references() {
        let mut cue = Cue::new(
            SlideSource::Custom,
            "Culte",
            vec![Entry::new("Jean 3:16", "Car Dieu"), Entry::new("12 - Grâce infinie - Strophe 1", "Grâce")],
            0,
        );
        cue.kinds = vec![SlideSource::Bible, SlideSource::Hymn];
        let p = Program::from_cue(&cue, &SplitSettings::default()).unwrap();
        assert_eq!(row(&p, 0), Row { heading: "Jean 3:16".into(), marker: "1".into() });
        assert_eq!(row(&p, 1).heading, "12 - Grâce infinie - Strophe 1");
        assert_eq!(find(&p, 2), Some(1));
        assert_eq!(unit(&p), "élément");
    }

    #[test]
    fn a_long_name_is_read_above_and_the_rank_in_the_margin() {
        let p = program(SlideSource::Custom, "Annonces", &[("Baptême du dimanche", "Texte")]);
        assert_eq!(row(&p, 0), Row { heading: "Baptême du dimanche".into(), marker: "1".into() });
        assert_eq!(split_part("Jean 3:16 (2/3)"), ("Jean 3:16", Some((2, 3))));
        assert_eq!(split_part("Cantique (bis)"), ("Cantique (bis)", None));
    }
}
