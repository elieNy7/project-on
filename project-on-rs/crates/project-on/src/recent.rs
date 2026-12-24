//! Les textes passés récemment au direct : un chapitre, un cantique, un sermon se retrouvent d'un
//! clic, sans les rechercher. Gardés d'un culte à l'autre (`recents.json`, dans les données).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::library::Origin;

/// Le nombre de textes gardés.
const KEPT: usize = 14;

/// Un texte passé au direct.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recent {
    pub title: String,
    pub origin: Origin,
}

/// Les textes récents, le dernier d'abord.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Recents {
    pub list: Vec<Recent>,
    path: Option<PathBuf>,
}

impl Recents {
    /// Ceux gardés dans le dossier de données (aucun si le fichier manque ou ne se lit pas).
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("recents.json");
        let list = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Recents { list, path: Some(path) }
    }

    /// Se retrouve-t-il dans une bibliothèque ? (Ni une playlist, ni une image, ni un message.)
    pub fn keeps(origin: &Origin) -> bool {
        matches!(
            origin,
            Origin::Sermon(_)
                | Origin::Chapter { .. }
                | Origin::Verses { .. }
                | Origin::Hymn(_)
                | Origin::BookChapter(_)
        )
    }

    /// Un texte passe au direct : il va en tête.
    pub fn push(&mut self, title: &str, origin: &Origin) {
        if !Self::keeps(origin) || self.list.first().is_some_and(|r| r.origin == *origin) {
            return;
        }
        self.list.retain(|r| r.origin != *origin);
        self.list.insert(0, Recent { title: title.to_string(), origin: origin.clone() });
        self.list.truncate(KEPT);
        if let Some(path) = &self.path
            && let Err(e) = serde_json::to_string_pretty(&self.list)
                .map_err(std::io::Error::other)
                .and_then(|json| std::fs::write(path, json))
        {
            po_core::journal::line(&format!("récents : non enregistrés ({e})"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_text_is_first_and_once() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
        std::fs::create_dir_all(&dir).unwrap();
        let dir = tempfile::tempdir_in(dir).unwrap();
        let mut r = Recents::load(dir.path());
        r.push("La Foi", &Origin::Sermon(1));
        r.push("Grâce infinie", &Origin::Hymn(4));
        r.push("La Foi", &Origin::Sermon(1));
        r.push("Annonces", &Origin::Slideshow);
        let titles: Vec<&str> = r.list.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["La Foi", "Grâce infinie"], "ni doublon, ni image");
        assert_eq!(Recents::load(dir.path()).list, r.list, "gardés d'un lancement à l'autre");
        for i in 0..40 {
            r.push("x", &Origin::Hymn(100 + i));
        }
        assert_eq!(r.list.len(), KEPT);
    }
}
