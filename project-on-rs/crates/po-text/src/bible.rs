//! Les références bibliques tapées par l'opérateur (« Jean 3:16 », « 1 co 13 », « esaie 53.5 »,
//! « Ps 23 »), lues avec les noms de livres d'une traduction (`app.utils.bible_reference`).
//!
//! Au-delà de la 2.8 : une plage de versets (« Jean 3:16-18 ») et les abréviations usuelles des
//! Bibles françaises et anglaises (« Jn 3:16 », « Mt 5 », « Rm 8:28 », « Es 53 » pour Ésaïe), qui
//! ne sont pas le début du nom du livre.

use std::sync::LazyLock;

use regex::Regex;

use crate::fold::fold;
use crate::py;

/// `<livre> <chapitre>[ :., <verset>[-<dernier verset>]]` ; le livre peut commencer par 1 à 3.
#[allow(clippy::unwrap_used)] // expression fixe, vérifiée par les tests
static REFERENCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^[\s\x1C-\x1F]*(?P<book>(?:[1-3][\s\x1C-\x1F]*)?[^\d\s\x1C-\x1F][^\d]*?)[\s\x1C-\x1F]*(?P<chapter>\d{1,3})(?:[\s\x1C-\x1F]*[:.,\s\x1C-\x1F][\s\x1C-\x1F]*(?P<verse>\d{1,3})(?:[\s\x1C-\x1F]*[-‐‑–—][\s\x1C-\x1F]*(?P<end>\d{1,3}))?)?[\s\x1C-\x1F]*$",
    )
    .unwrap()
});

/// Les abréviations françaises usuelles (Segond, TOB, Darby…) qui ne sont pas le début du nom du
/// livre, ou dont le début désignerait un autre livre (« Es » : Ésaïe, pas Esdras). Numéros des
/// livres dans l'ordre protestant (1 = Genèse … 66 = Apocalypse), ceux des Bibles installées.
#[rustfmt::skip]
const FRENCH: &[(&str, i64)] = &[
    ("gn", 1), ("lv", 3), ("nb", 4), ("dt", 5), ("jg", 7), ("rt", 8), ("1s", 9), ("2s", 10), ("1r", 11), ("2r", 12),
    ("1ch", 13), ("2ch", 14), ("esd", 15), ("ne", 16), ("est", 17), ("jb", 18), ("pr", 20), ("qo", 21), ("ct", 22),
    ("es", 23), ("is", 23), ("jr", 24), ("lm", 25), ("ez", 26), ("dn", 27), ("os", 28), ("jl", 29), ("ab", 31),
    ("mi", 33), ("ml", 39), ("mt", 40), ("mc", 41), ("lc", 42), ("jn", 43), ("ac", 44), ("rm", 45), ("1co", 46),
    ("2co", 47), ("ga", 48), ("ep", 49), ("ph", 50), ("phm", 57), ("1th", 52), ("2th", 53), ("1tm", 54),
    ("2tm", 55), ("tt", 56), ("he", 58), ("jc", 59), ("1p", 60), ("2p", 61), ("1jn", 62), ("2jn", 63), ("3jn", 64),
    ("1j", 62), ("2j", 63), ("3j", 64), ("jude", 65), ("jud", 65), ("ap", 66),
];

/// Les abréviations anglaises usuelles (KJV, BSB…), même principe.
#[rustfmt::skip]
const ENGLISH: &[(&str, i64)] = &[
    ("gn", 1), ("lv", 3), ("nm", 4), ("dt", 5), ("jdg", 7), ("rth", 8), ("1s", 9), ("2s", 10), ("1k", 11),
    ("2k", 12), ("1kgs", 11), ("2kgs", 12), ("1ch", 13), ("2ch", 14), ("ezr", 15), ("est", 17), ("jb", 18),
    ("pss", 19), ("prv", 20), ("ecc", 21), ("sos", 22), ("ss", 22), ("song", 22), ("is", 23), ("isa", 23),
    ("jer", 24), ("lam", 25), ("ezk", 26), ("dn", 27), ("jl", 29), ("ob", 31), ("jnh", 32), ("mic", 33),
    ("zep", 36), ("zec", 38), ("mt", 40), ("mk", 41), ("mrk", 41), ("lk", 42), ("jn", 43), ("jhn", 43), ("rom", 45),
    ("rm", 45), ("1co", 46), ("2co", 47), ("php", 50), ("phm", 57), ("1th", 52), ("2th", 53), ("1tm", 54),
    ("2tm", 55), ("ti", 56), ("heb", 58), ("jas", 59), ("jm", 59), ("1pt", 60), ("2pt", 61), ("1jn", 62),
    ("2jn", 63), ("3jn", 64), ("jud", 65), ("rv", 66), ("re", 66),
];

/// Les abréviations de la langue d'une traduction (« fr », « en », « fra », « eng »…).
fn abbreviations(lang: Option<&str>) -> &'static [(&'static str, i64)] {
    let lang = lang.unwrap_or("").to_ascii_lowercase();
    if lang.starts_with("fr") {
        FRENCH
    } else if lang.starts_with("en") {
        ENGLISH
    } else {
        &[]
    }
}

/// Un livre d'une traduction : son numéro et son nom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Book {
    pub id: i64,
    pub name: String,
}

/// Une référence comprise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BibleReference {
    pub book_id: i64,
    pub book_name: String,
    pub chapter: u32,
    pub verse: Option<u32>,
    /// Le dernier verset d'une plage (« Jean 3:16-18 ») ; toujours après `verse`.
    pub verse_end: Option<u32>,
}

impl BibleReference {
    /// « Jean 3:16 », « Jean 3:16-18 », ou « Psaumes 23 » sans verset.
    pub fn label(&self) -> String {
        match (self.verse, self.verse_end) {
            (Some(verse), Some(end)) => format!("{} {}:{verse}-{end}", self.book_name, self.chapter),
            (Some(verse), None) => format!("{} {}:{verse}", self.book_name, self.chapter),
            _ => format!("{} {}", self.book_name, self.chapter),
        }
    }
}

/// Lettres ASCII et chiffres seulement, sans accents.
fn key(text: &str) -> String {
    fold(text).to_lowercase().chars().filter(|c| c.is_ascii_digit() || c.is_ascii_lowercase()).collect()
}

/// La saisie a la forme d'une référence (« Ps 23 », « Jean 3:16 ») : la recherche plein texte dans
/// les paragraphes n'y trouverait que du bruit (`looks_like_reference` de la 2.8).
pub fn looks_like_reference(query: &str) -> bool {
    REFERENCE.is_match(query)
}

/// Le livre tapé : le nom exact d'abord, puis le premier livre (dans l'ordre canonique) dont le nom
/// commence par ce qui est tapé. Il faut au moins deux lettres.
pub fn match_book<'a>(query: &str, books: &'a [Book]) -> Option<&'a Book> {
    match_book_in(query, books, None)
}

/// [`match_book`], avec les abréviations usuelles de la langue `lang` de la traduction : le nom
/// exact d'abord, puis l'abréviation (« Jn » : Jean), puis le début du nom.
pub fn match_book_in<'a>(query: &str, books: &'a [Book], lang: Option<&str>) -> Option<&'a Book> {
    let wanted = key(query);
    if let Some(book) = books.iter().find(|b| key(&b.name) == wanted) {
        return Some(book);
    }
    let abbreviated = abbreviations(lang)
        .iter()
        .find(|(abbr, _)| *abbr == wanted)
        .and_then(|(_, number)| books.iter().find(|b| b.id == *number));
    if abbreviated.is_some() {
        return abbreviated;
    }
    if wanted.chars().filter(|c| !c.is_ascii_digit()).count() < 2 {
        return None;
    }
    books.iter().find(|b| key(&b.name).starts_with(&wanted))
}

/// La référence tapée, ou `None` si elle ne désigne aucun livre de la traduction.
pub fn parse_reference(query: &str, books: &[Book]) -> Option<BibleReference> {
    parse_reference_in(query, books, None)
}

/// [`parse_reference`], avec les abréviations usuelles de la langue `lang` de la traduction.
pub fn parse_reference_in(query: &str, books: &[Book], lang: Option<&str>) -> Option<BibleReference> {
    let caps = REFERENCE.captures(query)?;
    let book = match_book_in(&caps["book"], books, lang)?;
    // Les chiffres non ASCII, que Python accepte, ne se tapent pas dans Project-On.
    let chapter = py::ascii_int(&caps["chapter"])?;
    let verse = match caps.name("verse") {
        Some(verse) => Some(py::ascii_int(verse.as_str())?),
        None => None,
    };
    if chapter < 1 || verse == Some(0) {
        return None;
    }
    // Une plage à l'envers ou d'un seul verset reste le premier verset.
    let verse_end = match (verse, caps.name("end")) {
        (Some(first), Some(end)) => py::ascii_int(end.as_str()).filter(|end| *end > first),
        _ => None,
    };
    Some(BibleReference { book_id: book.id, book_name: py::strip(&book.name).to_string(), chapter, verse, verse_end })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn books() -> Vec<Book> {
        ["Genèse", "Exode", "Psaumes", "Ésaïe", "Jean", "1 Corinthiens", "2 Corinthiens", "1 Jean"]
            .iter()
            .enumerate()
            .map(|(i, name)| Book { id: i as i64 + 1, name: name.to_string() })
            .collect()
    }

    // Valeurs attendues données par la 2.8.
    #[test]
    fn references_are_understood() {
        let books = books();
        let label = |q: &str| parse_reference(q, &books).map(|r| r.label());
        assert_eq!(label("Jean 3:16").as_deref(), Some("Jean 3:16"));
        assert_eq!(label("1 co 13").as_deref(), Some("1 Corinthiens 13"));
        assert_eq!(label("esaie 53.5").as_deref(), Some("Ésaïe 53:5"));
        assert_eq!(label("Ps 23").as_deref(), Some("Psaumes 23"));
        assert_eq!(label("1jean 1 9").as_deref(), Some("1 Jean 1:9"));
        assert_eq!(label("J 3"), None);
        assert_eq!(label("Jean 0"), None);
        assert_eq!(label("Apocalypse 1"), None);
        assert_eq!(label("Jean"), None);
    }

    /// Les 66 livres, numérotés comme les Bibles installées.
    fn french_bible() -> Vec<Book> {
        let names = [
            "Genèse",
            "Exode",
            "Lévitique",
            "Nombres",
            "Deutéronome",
            "Josué",
            "Juges",
            "Ruth",
            "1 Samuel",
            "2 Samuel",
            "1 Rois",
            "2 Rois",
            "1 Chroniques",
            "2 Chroniques",
            "Esdras",
            "Néhémie",
            "Esther",
            "Job",
            "Psaumes",
            "Proverbes",
            "Ecclésiaste",
            "Cantique des Cantiques",
            "Ésaïe",
            "Jérémie",
            "Lamentations",
            "Ézéchiel",
            "Daniel",
            "Osée",
            "Joël",
            "Amos",
            "Abdias",
            "Jonas",
            "Michée",
            "Nahum",
            "Habacuc",
            "Sophonie",
            "Aggée",
            "Zacharie",
            "Malachie",
            "Matthieu",
            "Marc",
            "Luc",
            "Jean",
            "Actes",
            "Romains",
            "1 Corinthiens",
            "2 Corinthiens",
            "Galates",
            "Éphésiens",
            "Philippiens",
            "Colossiens",
            "1 Thessaloniciens",
            "2 Thessaloniciens",
            "1 Timothée",
            "2 Timothée",
            "Tite",
            "Philémon",
            "Hébreux",
            "Jacques",
            "1 Pierre",
            "2 Pierre",
            "1 Jean",
            "2 Jean",
            "3 Jean",
            "Jude",
            "Apocalypse",
        ];
        names.iter().enumerate().map(|(i, name)| Book { id: i as i64 + 1, name: name.to_string() }).collect()
    }

    #[test]
    fn french_abbreviations() {
        let books = french_bible();
        let label = |q: &str| parse_reference_in(q, &books, Some("fr")).map(|r| r.label());
        assert_eq!(label("Jn 3:16").as_deref(), Some("Jean 3:16"));
        assert_eq!(label("Mt 5").as_deref(), Some("Matthieu 5"));
        assert_eq!(label("Mc 16:15").as_deref(), Some("Marc 16:15"));
        assert_eq!(label("Lc 2.11").as_deref(), Some("Luc 2:11"));
        assert_eq!(label("Rm 8:28").as_deref(), Some("Romains 8:28"));
        assert_eq!(label("Gn 1:1").as_deref(), Some("Genèse 1:1"));
        assert_eq!(label("Es 53:5").as_deref(), Some("Ésaïe 53:5"));
        assert_eq!(label("Esd 7").as_deref(), Some("Esdras 7"));
        assert_eq!(label("1 Jn 1:9").as_deref(), Some("1 Jean 1:9"));
        assert_eq!(label("1 P 2:9").as_deref(), Some("1 Pierre 2:9"));
        assert_eq!(label("He 11:1").as_deref(), Some("Hébreux 11:1"));
        assert_eq!(label("Ap 22").as_deref(), Some("Apocalypse 22"));
        // Le nom entier et son début marchent toujours.
        assert_eq!(label("Jean 3:16").as_deref(), Some("Jean 3:16"));
        assert_eq!(label("phil 4:13").as_deref(), Some("Philippiens 4:13"));
        assert_eq!(label("Job 19:25").as_deref(), Some("Job 19:25"));
        // Sans langue, comme la 2.8 : pas d'abréviation.
        assert_eq!(parse_reference("Jn 3:16", &books), None);
    }

    #[test]
    fn english_abbreviations() {
        let names = ["Genesis", "Exodus"].iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let mut books: Vec<Book> =
            names.into_iter().enumerate().map(|(i, name)| Book { id: i as i64 + 1, name }).collect();
        books.push(Book { id: 23, name: "Isaiah".into() });
        books.push(Book { id: 40, name: "Matthew".into() });
        books.push(Book { id: 43, name: "John".into() });
        let label = |q: &str| parse_reference_in(q, &books, Some("en")).map(|r| r.label());
        assert_eq!(label("Jn 3:16").as_deref(), Some("John 3:16"));
        assert_eq!(label("Mt 5").as_deref(), Some("Matthew 5"));
        assert_eq!(label("Isa 53").as_deref(), Some("Isaiah 53"));
        assert_eq!(label("Gen 1:1").as_deref(), Some("Genesis 1:1"));
        // Un livre absent de la traduction n'est jamais choisi par son abréviation.
        assert_eq!(label("Rm 8"), None);
    }

    #[test]
    fn verse_ranges() {
        let books = french_bible();
        let parse = |q: &str| parse_reference_in(q, &books, Some("fr"));
        let r = parse("Jean 3:16-18").unwrap();
        assert_eq!((r.chapter, r.verse, r.verse_end), (3, Some(16), Some(18)));
        assert_eq!(r.label(), "Jean 3:16-18");
        assert_eq!(parse("Jn 3.16 – 18").unwrap().label(), "Jean 3:16-18");
        assert_eq!(parse("Ps 23 1-6").unwrap().label(), "Psaumes 23:1-6");
        // Une plage à l'envers ou d'un seul verset : le premier verset.
        assert_eq!(parse("Jean 3:18-16").unwrap().label(), "Jean 3:18");
        assert_eq!(parse("Jean 3:16-16").unwrap().label(), "Jean 3:16");
        // Verset 0 : rien.
        assert_eq!(parse("Jean 3:0"), None);
        // Une plage ressemble à une référence : la recherche plein texte ne s'en mêle pas.
        assert!(looks_like_reference("Jean 3:16-18"));
    }
}
