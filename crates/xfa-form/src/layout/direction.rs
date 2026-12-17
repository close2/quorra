//! The direction text flows in (XFA 3.3 pages 56–58, 281–282 and 1219) and the order a line's
//! characters are displayed in, Unicode Standard Annex #9's (ADR 8293).
//!
//! Page 57 makes the paragraph's initial flow direction the locale's, and has the text inside it
//! divided by UAX #9 "into segments, such that within each segment the flow is all in one
//! direction"; page 58 reorders "the layout units within the line ... in accordance with the
//! direction of the segment in which each is embedded". Resolution — rules X1 to X10, W1 to W7, N0
//! to N2, I1 and I2 — is Servo's `unicode-bidi`, the crate `pdf_font`'s shaping already resolves a
//! field's value with (ADR 1413), handed the paragraph's level as UAX #9's higher-level protocol
//! HL1 allows rather than finding it by rules P2 and P3. What depends on where a line ends is
//! done here, because only the layout knows that: rule L1 per line ([`Resolved::line_levels`]) and
//! rule L2 over whatever a line is cut into ([`visual_order`]). Rule L4, the mirrored glyph, is
//! the host's, which chooses the glyphs ([`super::TextRun::right_to_left`]).

use unicode_bidi::{BidiClass, BidiInfo, Level};

/// Whether `locale`, an XFA locale name (page 153: a language, then a country or script, joined
/// by `_`), names a locale in which text "normally flows right-to-left" (page 282).
///
/// The pages name no such locale and no list of them, so this is a choice (ADR 8293): a script
/// subtag decides where the name states one, right to left for the scripts Unicode writes right
/// to left; otherwise the language does, right to left for the languages CLDR's locale data gives
/// a `characterOrder` of `right-to-left`, with `iw` and `ji`, the codes Hebrew and Yiddish had
/// before ISO 639 changed them, read as `he` and `yi` are.
#[must_use]
pub(super) fn right_to_left(locale: &str) -> bool {
    const SCRIPTS: [&str; 9] = [
        "adlm", "arab", "hebr", "mand", "nkoo", "rohg", "samr", "syrc", "thaa",
    ];
    const LANGUAGES: [&str; 17] = [
        "ar", "ckb", "dv", "fa", "he", "iw", "ji", "ks", "lrc", "mzn", "nqo", "ps", "sd", "syr",
        "ug", "ur", "yi",
    ];
    let mut subtags = locale.trim().split(['_', '-']).map(str::to_ascii_lowercase);
    // not a repair: an empty name has an empty language, which names no right-to-left locale.
    let language = subtags.next().unwrap_or_default();
    let script = subtags.find(|tag| tag.len() == 4 && tag.chars().all(|c| c.is_ascii_alphabetic()));
    match script {
        Some(script) => SCRIPTS.contains(&script.as_str()),
        None => LANGUAGES.contains(&language.as_str()),
    }
}

/// Whether `text`, in paragraphs at level 1 where `right_to_left` and 0 otherwise, is displayed in
/// any order but its stored one: the paragraphs flow right to left, or a character in them
/// resolves to a right-to-left level. No ASCII character's class is right to left, so ASCII text
/// in a left-to-right paragraph is answered without a resolution.
pub(super) fn reordered(text: &str, right_to_left: bool) -> bool {
    right_to_left || (!text.is_ascii() && Resolved::new(text, false).is_some())
}

/// One text resolved by UAX #9 at a stated paragraph level: each byte's level, and each byte's
/// original class, which rule L1 reads.
pub(super) struct Resolved {
    levels: Vec<u8>,
    classes: Vec<BidiClass>,
    base: u8,
}

impl Resolved {
    /// `text` resolved with its paragraphs at level 1 where `right_to_left`, 0 otherwise. `None`
    /// where the paragraphs are left to right and every character resolves to level 0, the case
    /// in which the display order is the stored order.
    pub(super) fn new(text: &str, right_to_left: bool) -> Option<Self> {
        let base = if right_to_left {
            Level::rtl()
        } else {
            Level::ltr()
        };
        let info = BidiInfo::new(text, Some(base));
        if !right_to_left && !info.has_rtl() {
            return None;
        }
        Some(Self {
            levels: info.levels.iter().map(Level::number).collect(),
            classes: info.original_classes,
            base: base.number(),
        })
    }

    /// Whether the paragraph level is 1, right to left.
    pub(super) fn right_to_left(&self) -> bool {
        self.base % 2 == 1
    }

    /// The levels of the bytes `range` of the text, one line of it, after rule L1, which on each
    /// line sets back to the paragraph's level the segment and paragraph separators, and any
    /// sequence of white space and isolate formatting characters before one of them or at the
    /// line's end. A character rule X9 removes (BN and the explicit embeddings) neither ends nor
    /// breaks such a sequence, as the rule's note on X9 asks. A range past the text is cut to it.
    pub(super) fn line_levels(&self, range: std::ops::Range<usize>) -> Vec<u8> {
        let end = range.end.min(self.levels.len());
        let start = range.start.min(end);
        // not a repair: `start..end` is clamped to the levels just above; the levels are this
        //   resolution's, not a value a file states.
        let mut levels = self.levels.get(start..end).unwrap_or_default().to_vec();
        let classes = self.classes.get(start..end).unwrap_or_default();
        let mut trailing = true;
        for (level, class) in levels.iter_mut().zip(classes).rev() {
            match class {
                BidiClass::S | BidiClass::B => {
                    *level = self.base;
                    trailing = true;
                }
                BidiClass::WS
                | BidiClass::FSI
                | BidiClass::LRI
                | BidiClass::RLI
                | BidiClass::PDI
                | BidiClass::BN
                | BidiClass::LRE
                | BidiClass::RLE
                | BidiClass::LRO
                | BidiClass::RLO
                | BidiClass::PDF
                    if trailing =>
                {
                    *level = self.base;
                }
                _ => trailing = false,
            }
        }
        levels
    }
}

/// `text`, one line, cut where its level changes, the pieces in display order with their
/// levels: resolved in a paragraph of its own, right to left where `right_to_left`.
pub(super) fn display_runs(text: &str, right_to_left: bool) -> Vec<(std::ops::Range<usize>, u8)> {
    let Some(resolved) = Resolved::new(text, right_to_left) else {
        return vec![(0..text.len(), 0)];
    };
    let levels = resolved.line_levels(0..text.len());
    let mut runs: Vec<(std::ops::Range<usize>, u8)> = Vec::new();
    for (at, &level) in levels.iter().enumerate() {
        match runs.last_mut() {
            Some((range, last)) if *last == level => range.end = at.saturating_add(1),
            _ => runs.push((at..at.saturating_add(1), level)),
        }
    }
    let order = visual_order(&runs.iter().map(|(_, level)| *level).collect::<Vec<_>>());
    order
        .into_iter()
        .filter_map(|at| runs.get(at).cloned())
        .collect()
}

/// Rule L2 over `levels`, each the level of one piece of a line in stored order: the order to
/// display the pieces in, as indices into `levels`. "From the highest level found in the text to
/// the lowest odd level on each line, including intermediate levels not actually present in the
/// text, reverse any contiguous sequence of characters that are at that level or higher." The
/// pieces may be characters or runs; the rule is the same over any sequence carrying a level.
pub(super) fn visual_order(levels: &[u8]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..levels.len()).collect();
    // not a repair: no pieces have no level to reverse at; the order is the empty one.
    let highest = levels.iter().copied().max().unwrap_or(0);
    let lowest_odd = levels
        .iter()
        .copied()
        .filter(|level| level % 2 == 1)
        .min()
        // not a repair: with no odd level the rule reverses nothing, so the lowest is past the
        //   highest.
        .unwrap_or(highest.saturating_add(1));
    let mut at = highest;
    while at >= lowest_odd && at > 0 {
        let mut run_start = None;
        for index in 0..=order.len() {
            let inside = order
                .get(index)
                .and_then(|&piece| levels.get(piece))
                .is_some_and(|&level| level >= at);
            match (inside, run_start) {
                (true, None) => run_start = Some(index),
                (false, Some(from)) => {
                    if let Some(run) = order.get_mut(from..index) {
                        run.reverse();
                    }
                    run_start = None;
                }
                _ => {}
            }
        }
        at = at.saturating_sub(1);
    }
    order
}

#[cfg(test)]
mod tests {
    use super::{Resolved, right_to_left, visual_order};

    #[test]
    fn a_locale_flows_right_to_left_by_its_script_or_else_its_language() {
        for locale in [
            "ar_SA",
            "he_IL",
            "iw_IL",
            "fa_IR",
            "ur-PK",
            "yi",
            "az_Arab_IR",
        ] {
            assert!(right_to_left(locale), "{locale}");
        }
        for locale in [
            "en_US",
            "de_DE",
            "ja_JP",
            "az_Latn_AZ",
            "ku_TR",
            "",
            "ar_Latn",
        ] {
            assert!(!right_to_left(locale), "{locale}");
        }
    }

    #[test]
    fn a_left_to_right_paragraph_of_latin_text_needs_no_resolution() {
        assert!(Resolved::new("To be, or not to be", false).is_none());
        assert!(Resolved::new("To be", true).is_some());
    }

    /// Page 57's paragraph: Arabic text, so a right-to-left paragraph, holding an English phrase
    /// that flows left to right. The phrase stays in its own order, at level 2, and the line is
    /// displayed from its last Arabic word to its first.
    #[test]
    fn an_english_phrase_in_an_arabic_paragraph_keeps_its_order() {
        let text = "\u{627}\u{628} to be \u{62C}\u{62F}";
        let resolved = Resolved::new(text, true).expect("a right-to-left paragraph");
        let levels = resolved.line_levels(0..text.len());
        let alif = levels.first().copied();
        let t = text.find('t').and_then(|at| levels.get(at)).copied();
        assert_eq!((alif, t), (Some(1), Some(2)));
        // Per character: two Arabic letters, the phrase (with the spaces inside it), two more.
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        let char_levels: Vec<u8> = chars
            .iter()
            .map(|&(at, _)| levels.get(at).copied().unwrap_or(0))
            .collect();
        let shown: String = visual_order(&char_levels)
            .into_iter()
            .filter_map(|index| chars.get(index).map(|&(_, c)| c))
            .collect();
        assert_eq!(shown, "\u{62F}\u{62C} to be \u{628}\u{627}");
    }

    /// Rule L1: the white space a line ends in takes the paragraph's level, whatever it resolved
    /// to between the characters around it.
    #[test]
    fn trailing_white_space_takes_the_paragraph_level() {
        let text = "abc  ";
        let resolved = Resolved::new(text, true).expect("a right-to-left paragraph");
        assert_eq!(resolved.line_levels(0..text.len()), vec![2, 2, 2, 1, 1]);
        assert_eq!(resolved.line_levels(0..4), vec![2, 2, 2, 1]);
    }

    #[test]
    fn rule_l2_reverses_from_the_highest_level_down() {
        // A left-to-right run inside a right-to-left one inside a left-to-right line.
        assert_eq!(
            visual_order(&[0, 0, 1, 1, 2, 2, 1, 0]),
            vec![0, 1, 6, 4, 5, 3, 2, 7]
        );
        assert_eq!(visual_order(&[0, 0, 0]), vec![0, 1, 2]);
        assert_eq!(visual_order(&[1, 1, 1]), vec![2, 1, 0]);
    }
}
