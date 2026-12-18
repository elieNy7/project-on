//! Les **sous-titres** du direct (touche S) : le texte du slide, seul habillage des sorties Web, NDI
//! et HDMI (demande du 18 décembre 2026 : plus de bandeau ni de lower third). Un long paragraphe
//! peut être découpé en morceaux que l'on fait avancer avec ← et → ; la salle garde le slide entier.

use po_design::graphics::SubtitleStyle;
use po_layout::Slide;

/// Les sous-titres.
#[derive(Debug, Clone)]
pub struct Subtitles {
    pub id: String,
    pub name: String,
    pub style: SubtitleStyle,
    /// Affichés : d'office (l'écran « sous-titres » montre le direct dès qu'on l'ouvre, demande
    /// du 12 novembre 2026) ; la touche S les masque et les réaffiche.
    pub shown: bool,
    /// Les morceaux du slide au direct, et celui affiché.
    pub chunks: Vec<String>,
    pub index: usize,
    /// Le slide découpé (pour ne le redécouper que s'il change).
    pub cut_for: Option<(String, String)>,
}

impl Subtitles {
    pub fn new(id: &str, name: &str, style: SubtitleStyle) -> Self {
        Subtitles { id: id.into(), name: name.into(), style, shown: true, chunks: Vec::new(), index: 0, cut_for: None }
    }

    /// Le morceau affiché.
    pub fn current(&self) -> Option<&str> {
        self.shown.then(|| self.chunks.get(self.index).map(String::as_str)).flatten()
    }

    /// Avance (`+1`) ou recule (`-1`) d'un morceau ; `false` au bord (le slide change alors).
    pub fn step(&mut self, delta: i32) -> bool {
        if !self.shown {
            return false;
        }
        if delta > 0 && self.index + 1 < self.chunks.len() {
            self.index += 1;
            true
        } else if delta < 0 && self.index > 0 {
            self.index -= 1;
            true
        } else {
            false
        }
    }

    /// Un nouveau slide au direct : ses morceaux, depuis le premier (ou le dernier si l'on recule).
    pub fn cut(&mut self, slide: &Slide, chunks: Vec<String>, from_end: bool) {
        self.cut_for = Some((slide.text.clone(), slide.reference.clone()));
        self.index = if from_end { chunks.len().saturating_sub(1) } else { 0 };
        self.chunks = chunks;
    }

    pub fn needs_cut(&self, slide: &Slide) -> bool {
        self.cut_for.as_ref().is_none_or(|(text, reference)| *text != slide.text || *reference != slide.reference)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use po_design::SlideSource;
    use po_design::graphics::SubtitleLook;

    #[test]
    fn subtitles_step_through_chunks_before_the_slide_changes() {
        let mut st = Subtitles::new("st", "Essai", SubtitleStyle::new(SubtitleLook::Translucent));
        let slide = Slide::new("a b c", "Réf", SlideSource::Custom);
        st.cut(&slide, vec!["a".into(), "b".into(), "c".into()], false);
        assert_eq!(st.current(), Some("a"), "affichés d'office");
        st.shown = false;
        assert_eq!(st.current(), None, "masqués (S)");
        assert!(!st.step(1), "masqués : le slide change");
        st.shown = true;
        assert_eq!(st.current(), Some("a"));
        assert!(st.step(1) && st.step(1));
        assert_eq!(st.current(), Some("c"));
        assert!(!st.step(1), "au dernier morceau, → change de slide");
        assert!(st.step(-1));
        assert!(!st.needs_cut(&slide));
        st.cut(&slide, vec!["x".into(), "y".into()], true);
        assert_eq!(st.current(), Some("y"), "en reculant, on arrive au dernier morceau");
    }
}
