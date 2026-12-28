//! The words that are looked for after a removal, and how a text is asked for them
//! (ISO 32000-2 §12.5.6.23, ADR 10698).
//!
//! What a region covered is seldom repeated letter for letter. A person marks a line, "3.2 Contract with
//! Smith.", and the bookmark says "Smith". So the stretch that was marked is not looked for, but **each
//! of its words that tells something**: a number of three digits or more, a word of four letters or
//! more, a shorter one that begins with a capital. Of a stretch that has none of these, the stretch
//! itself is looked for ([`Sought::of`]).
//!
//! Two texts say one word in many ways, and [`Reader`] makes them one: letter case, accents, ligatures
//! and the wide forms of a letter; a hyphen at the end of a line; spaces that are only places on the page
//! ("S E C R E T"); the marks between the groups of a number; a word with an ending of one or two
//! letters; the parts of `Contract2024` and `SmithContract`. Where words are written without spaces, a
//! few characters in a row stand for the word.
//!
//! **The cost is that of the text and not of what was marked**: the words are in one table, each word of a
//! text is looked up in it a fixed number of times, and how much was marked does not come into it.

use std::collections::{BTreeSet, HashMap, VecDeque};

use unicode_normalization::char::{decompose_compatible, is_combining_mark};

/// The fewest letters of a word that tells something however it begins. A shorter one, "Li" or "IBM",
/// begins with a capital.
const LETTERS: usize = 4;

/// The fewest letters, each set apart from the next, that are read as one word.
const SPACED: usize = 3;

/// The fewest digits of a number that tells something by itself.
const DIGITS: usize = 3;

/// The most pieces a word is put together from where spaces stand in it.
const PIECES: usize = 4;

/// The fewest letters that stay of a word when an ending of one or two is taken off.
const STEM: usize = 5;

/// The names that producers give to the parts of any file, in small letters: the structure types of
/// §14.8.4, the tags of §14.6 that the standard states, and what programs call their resources. Each
/// tells what kind of thing it names and nothing of what a person marked.
const ORDINARY_NAMES: [&str; 75] = [
    "annot",
    "art",
    "artifact",
    "aside",
    "background",
    "bibentry",
    "blockquote",
    "body",
    "caption",
    "clip",
    "code",
    "cs",
    "defaultcmyk",
    "defaultgray",
    "defaultrgb",
    "devicecmyk",
    "devicegray",
    "devicergb",
    "div",
    "document",
    "documentfragment",
    "em",
    "extgstate",
    "fenote",
    "figure",
    "fm",
    "font",
    "footer",
    "footnote",
    "form",
    "formula",
    "gs",
    "header",
    "heading",
    "im",
    "image",
    "img",
    "index",
    "inlineshape",
    "lbl",
    "lbody",
    "link",
    "list",
    "mc",
    "nonstruct",
    "normal",
    "note",
    "paragraph",
    "part",
    "pattern",
    "private",
    "quote",
    "reference",
    "reversedchars",
    "ruby",
    "sect",
    "shading",
    "shape",
    "span",
    "strong",
    "sub",
    "table",
    "tbody",
    "td",
    "textbox",
    "tfoot",
    "th",
    "thead",
    "title",
    "toc",
    "toci",
    "tr",
    "tt",
    "warichu",
    "xobject",
];

/// What a piece of a text is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// A word as it stands, a number, or letters set apart from each other.
    Word,
    /// What may be a word: some words without the spaces between them, a part of one, or one without
    /// its ending. It is compared with whole words alone, so that two guesses never make a find.
    Guess,
    /// As many characters as stand for a word where words are written without spaces.
    Gram,
    /// Fewer than that, at any place of such a text.
    Short,
    /// All of such a text, where it is that short.
    Whole,
}

/// How many characters in a row stand for a word in the script of `c`, where that script has no spaces
/// between words; `None` where it has. A Chinese character is most of a word, a Thai letter is little.
fn gram_size(c: char) -> Option<usize> {
    match u32::from(c) {
        // Han with its extensions, and Hangul, whose endings are written on to the word.
        0x3005..=0x3007
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0x20000..=0x3FFFF => Some(2),
        // Katakana, which spells foreign names.
        0x30A1..=0x30FF | 0x31F0..=0x31FF => Some(3),
        // Hiragana, Thai, Lao, Tibetan, Burmese and Khmer.
        0x3041..=0x309F | 0x0E01..=0x0EFF | 0x0F40..=0x0FBC | 0x1000..=0x109F | 0x1780..=0x17FF => {
            Some(4)
        }
        _ => None,
    }
}

/// Whether `c` stands in the middle of a word without being a part of it: a hyphen that shows only at the
/// end of a line, a joiner, a mark of direction, or an accent.
fn is_silent(c: char) -> bool {
    matches!(c, '\u{AD}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}'
        | '\u{FEFF}')
        || is_combining_mark(c)
}

/// What the last character of a word was, for where a new part of it begins.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Letter {
    Small,
    Capital,
    Digit,
}

/// One reading of a text for its pieces, each given to `each` with whether it begins with a capital or
/// has none to begin with.
struct Reader<F: FnMut(&str, Kind, bool)> {
    each: F,
    word: String,
    is_proper: bool,
    last: Letter,
    /// Where each part of the word after the first begins.
    parts: Vec<usize>,
    /// The words before this one, the nearest last.
    before: VecDeque<String>,
    /// How many characters stand between this word and the last, a line's end counting as two.
    gap: usize,
    /// Letters that each stand alone, and whether the first is a capital.
    letters: (String, usize, bool),
    /// The groups of a number, and how many there are.
    number: (String, usize),
    /// The last characters of a script without spaces, and how many there were in a row.
    row: (VecDeque<char>, usize),
}

impl<F: FnMut(&str, Kind, bool)> Reader<F> {
    fn new(each: F) -> Self {
        Self {
            each,
            word: String::new(),
            is_proper: false,
            last: Letter::Small,
            parts: Vec::new(),
            before: VecDeque::new(),
            gap: 0,
            letters: (String::new(), 0, false),
            number: (String::new(), 0),
            row: (VecDeque::new(), 0),
        }
    }

    fn read(mut self, text: &str) {
        for c in text.chars() {
            // A syllable of Hangul would come apart into its letters.
            if c.is_ascii() || matches!(gram_size(c), Some(2)) {
                self.take(c);
            } else {
                decompose_compatible(c, |c| self.take(c));
            }
        }
        self.end_word();
        self.end_row();
        self.end_letters();
        self.end_number();
    }

    fn take(&mut self, c: char) {
        if is_silent(c) {
            return;
        }
        if !c.is_alphanumeric() {
            self.end_word();
            // A number's groups are parted by one mark, and never by a line's end.
            self.gap = self.gap.saturating_add(if c == '\n' { 2 } else { 1 });
            if !c.is_whitespace() {
                self.end_row();
            }
            return;
        }
        if gram_size(c).is_some() {
            self.end_word();
            self.in_a_row(c);
            return;
        }
        self.end_row();
        let letter = if c.is_numeric() {
            Letter::Digit
        } else if c.is_uppercase() {
            Letter::Capital
        } else {
            Letter::Small
        };
        if self.word.is_empty() {
            self.is_proper = !c.is_lowercase();
        } else if (letter == Letter::Digit) != (self.last == Letter::Digit)
            || (letter, self.last) == (Letter::Capital, Letter::Small)
        {
            self.parts.push(self.word.len());
        }
        self.last = letter;
        for small in c.to_lowercase().filter(|small| !is_silent(*small)) {
            match small {
                'ß' => self.word.push_str("ss"),
                'ς' => self.word.push('σ'),
                small => self.word.push(small),
            }
        }
    }

    fn end_word(&mut self) {
        if self.word.is_empty() {
            return;
        }
        let word = std::mem::take(&mut self.word);
        (self.each)(&word, Kind::Word, self.is_proper);
        let mut parts = std::mem::take(&mut self.parts);
        if !parts.is_empty() {
            parts.push(word.len());
            let mut from = 0;
            for to in parts {
                (self.each)(word.get(from..to).unwrap_or_default(), Kind::Guess, false);
                from = to;
            }
        }
        if word.chars().all(char::is_alphabetic) {
            let count = word.chars().count();
            for (at, _) in word.char_indices().rev().take(2) {
                let stays = word.get(..at).unwrap_or_default();
                if count > STEM && stays.chars().count() >= STEM {
                    (self.each)(stays, Kind::Guess, false);
                }
            }
        }
        let mut joined = word.clone();
        for before in self.before.iter().rev() {
            joined.insert_str(0, before);
            (self.each)(&joined, Kind::Guess, false);
        }
        let is_number = word.bytes().all(|byte| byte.is_ascii_digit());
        if is_number && self.gap == 1 && self.number.1 > 0 {
            self.number.0.push_str(&word);
            self.number.1 = self.number.1.saturating_add(1);
        } else {
            self.end_number();
            if is_number {
                self.number = (word.clone(), 1);
            }
        }
        if !is_number && word.chars().nth(1).is_none() {
            if self.letters.1 == 0 {
                self.letters.2 = self.is_proper;
            }
            self.letters.0.push_str(&word);
            self.letters.1 = self.letters.1.saturating_add(1);
        } else {
            self.end_letters();
        }
        self.gap = 0;
        self.before.push_back(word);
        if self.before.len() >= PIECES {
            self.before.pop_front();
        }
    }

    fn end_letters(&mut self) {
        let (letters, count, is_proper) = std::mem::take(&mut self.letters);
        if count >= SPACED {
            (self.each)(&letters, Kind::Word, is_proper);
        }
    }

    fn end_number(&mut self) {
        let (number, groups) = std::mem::take(&mut self.number);
        if groups > 1 {
            (self.each)(&number, Kind::Word, true);
        }
    }

    /// Takes a character of a script without spaces: each stretch that ends in it, and is as long as the
    /// script of its first character asks, is a [`Kind::Gram`], and each shorter one a [`Kind::Short`].
    fn in_a_row(&mut self, c: char) {
        const LONGEST: usize = 4;
        let (row, count) = &mut self.row;
        row.push_back(c);
        if row.len() > LONGEST {
            row.pop_front();
        }
        *count = count.saturating_add(1);
        for from in 0..row.len() {
            let length = row.len().saturating_sub(from);
            let size = row
                .get(from)
                .copied()
                .and_then(gram_size)
                .unwrap_or(LONGEST);
            let kind = match length.cmp(&size) {
                std::cmp::Ordering::Equal => Kind::Gram,
                std::cmp::Ordering::Less => Kind::Short,
                std::cmp::Ordering::Greater => continue,
            };
            let gram: String = row.iter().skip(from).collect();
            (self.each)(&gram, kind, true);
        }
    }

    fn end_row(&mut self) {
        let (row, count) = std::mem::take(&mut self.row);
        let size = row.front().copied().and_then(gram_size);
        if count > 0 && size.is_some_and(|size| count < size) {
            let whole: String = row.into_iter().collect();
            (self.each)(&whole, Kind::Whole, true);
        }
    }
}

/// Whether a piece of what was marked tells something by itself, so that it is looked for.
fn tells(word: &str, kind: Kind, is_proper: bool) -> bool {
    let count = word.chars().count();
    let digits = word.chars().filter(|c| c.is_numeric()).count();
    match kind {
        Kind::Gram => true,
        Kind::Short | Kind::Whole => false,
        Kind::Word | Kind::Guess if digits == count => count >= DIGITS,
        Kind::Word if digits > 0 => count >= DIGITS,
        Kind::Word => {
            // Where a script has no capitals, a word of three letters may be a name.
            let has_case = word.chars().any(|c| c.is_lowercase() || c.is_uppercase());
            count >= LETTERS || (is_proper && count >= if has_case { 2 } else { DIGITS })
        }
        Kind::Guess => count >= LETTERS,
    }
}

/// One word that is looked for.
struct Known {
    /// Its number among them.
    at: usize,
    /// Whether it is a word that was marked, and no guess at one.
    is_word: bool,
    /// Whether it is found however it begins, though it is short.
    in_any_case: bool,
}

/// The words that are looked for.
#[derive(Default)]
pub(super) struct Sought {
    words: HashMap<String, Known>,
    /// Whether a stretch too short for its script is among them ([`Kind::Whole`]).
    has_short: bool,
    /// Whether one is of a script without spaces, which UTF-16 may write in bytes that all look like
    /// letters.
    has_grams: bool,
    /// How many words of texts were looked up.
    #[cfg(test)]
    asked: std::cell::Cell<usize>,
}

/// The words found at one place, by their numbers.
pub(super) type Held = BTreeSet<usize>;

impl Sought {
    /// What is looked for of `stretches`, each a stretch of what was marked.
    pub(super) fn of<'a>(stretches: impl IntoIterator<Item = &'a str>) -> Self {
        let mut out = Self::default();
        for stretch in stretches {
            let mut telling: Vec<(String, bool)> = Vec::new();
            let mut plain = String::new();
            let mut count = 0usize;
            let mut has_word = false;
            Reader::new(|word, kind, is_proper| {
                if tells(word, kind, is_proper) {
                    has_word |= kind != Kind::Guess;
                    telling.push((word.to_owned(), kind != Kind::Guess));
                    out.has_grams |= kind == Kind::Gram;
                } else if matches!(kind, Kind::Word | Kind::Whole) && count < PIECES {
                    plain.push_str(word);
                    count = count.saturating_add(1);
                }
            })
            .read(stretch);
            for (word, is_word) in telling {
                out.add(word, is_word, false);
            }
            if !has_word && !plain.is_empty() {
                let is_grams = plain.chars().any(|c| gram_size(c).is_some());
                out.has_short |= is_grams;
                out.has_grams |= is_grams;
                out.add(plain, true, true);
            }
        }
        out
    }

    fn add(&mut self, word: String, is_word: bool, in_any_case: bool) {
        let at = self.words.len();
        let known = self.words.entry(word).or_insert(Known {
            at,
            is_word,
            in_any_case,
        });
        known.is_word |= is_word;
        known.in_any_case |= in_any_case;
    }

    /// Whether nothing is looked for.
    pub(super) fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Adds to `held` the words that `text` holds. Data that are no text (`is_data`) hold every short
    /// word somewhere by chance, so none is looked for in them.
    pub(super) fn read(&self, text: &str, is_data: bool, held: &mut Held) {
        if self.is_empty() {
            return;
        }
        Reader::new(|word, kind, is_proper| {
            if kind == Kind::Whole || (kind == Kind::Short && !self.has_short) {
                return;
            }
            #[cfg(test)]
            self.asked.set(self.asked.get().saturating_add(1));
            let Some(known) = self.words.get(word) else {
                return;
            };
            let is_short = || {
                matches!(kind, Kind::Word | Kind::Guess)
                    && word.chars().nth(LETTERS.saturating_sub(1)).is_none()
            };
            let is_other = kind == Kind::Guess && !known.is_word;
            let is_cased = |c: char| c.is_alphabetic();
            let is_common = !known.in_any_case && !is_proper && word.chars().all(is_cased);
            if !is_other && !(is_short() && (is_data || is_common)) {
                held.insert(known.at);
            }
        })
        .read(text);
    }

    /// Adds to `held` the words that `bytes` hold, read every way a PDF writes text: as §7.9.2.2 text, as
    /// Latin-1, as UTF-8, and as UTF-16 of either byte order.
    pub(super) fn read_bytes(&self, bytes: &[u8], is_data: bool, held: &mut Held) {
        if self.is_empty() {
            return;
        }
        for text in self.readings(bytes) {
            self.read(&text, is_data, held);
        }
    }

    /// The texts `bytes` may be, each once.
    pub(super) fn readings(&self, bytes: &[u8]) -> Vec<String> {
        let mut out = vec![pdf_syntax::text_string(bytes)];
        let mut add = |text: String| {
            if !out.contains(&text) {
                out.push(text);
            }
        };
        if !bytes.is_ascii() {
            add(bytes.iter().copied().map(char::from).collect());
            add(String::from_utf8_lossy(bytes).into_owned());
        }
        // Letters of an alphabet have a zero in one byte, or a byte past ASCII, in UTF-16.
        if self.has_grams || !bytes.is_ascii() || bytes.contains(&0) {
            for read in [u16::from_be_bytes, u16::from_le_bytes] {
                let units: Vec<u16> = bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|two| read(*two))
                    .collect();
                add(String::from_utf16_lossy(&units));
            }
        }
        out
    }

    /// Whether `bytes`, a string, hold a word that is looked for.
    pub(super) fn is_in(&self, bytes: &[u8]) -> bool {
        let mut held = Held::new();
        self.read_bytes(bytes, false, &mut held);
        !held.is_empty()
    }

    /// Adds to `held` the words of the name `name`, where it is not one that producers give to the parts
    /// of any file ([`ORDINARY_NAMES`]).
    pub(super) fn read_name(&self, name: &[u8], held: &mut Held) {
        let letters: String = name
            .iter()
            .filter(|byte| byte.is_ascii_alphabetic() || !byte.is_ascii())
            .map(|byte| char::from(byte.to_ascii_lowercase()))
            .collect();
        if ORDINARY_NAMES.binary_search(&letters.as_str()).is_err() {
            self.read_bytes(name, false, held);
        }
    }
}

/// Whether `c` is a letter or a digit that a word of its line may go on in, on the other side of a
/// region's edge.
pub(super) fn is_in_a_word(c: char) -> bool {
    c.is_alphanumeric() && gram_size(c).is_none()
}

/// Whether `c` is a hyphen, which parts a word at the end of a line.
pub(super) const fn is_hyphen(c: char) -> bool {
    matches!(c, '-' | '\u{AD}' | '\u{2010}' | '\u{2011}' | '¬')
}

#[cfg(test)]
mod tests {
    use super::{Held, ORDINARY_NAMES, Sought};

    fn finds(marked: &str, text: &str) -> bool {
        let mut held = Held::new();
        Sought::of([marked]).read(text, false, &mut held);
        !held.is_empty()
    }

    /// A word that was marked is found however another text writes it.
    #[test]
    fn a_word_is_found_however_it_is_written() {
        for (marked, text) in [
            ("3.2 Contract with SECRET.", "Secret"),
            ("SECRET", "The secret, and more"),
            ("Contract with SECRET", "contracts"),
            ("Meiers", "Meier"),
            ("Müller", "MULLER"),
            ("Straße", "STRASSE"),
            ("o\u{FB03}ce", "Office"),
            ("SEC-\nRET", "Secret"),
            ("SECRET", "SEC-\nRET"),
            ("S E C R E T", "secret"),
            ("SECRET", "S E C R E T plan"),
            ("SE CR ET", "secret"),
            ("se\u{AD}cret", "secret"),
            ("SECRET", "SecretPlan2024.docx"),
            ("Plan2024", "plan"),
            ("EUR 1,234,567.89", "1234567.89"),
            ("1234567", "1 234 567"),
            ("Mr Li", "Li's file"),
            ("IBM", "ibm IBM"),
            // Without spaces between words, and with none at all of its script's length.
            ("極秘計画書", "この計画は"),
            ("秘", "極秘計画"),
            ("แผนลับสุดยอด", "ลับสุด"),
            ("김철수", "김철수는"),
            // A stretch that tells nothing by its words is looked for as it is.
            ("7", "file 7"),
            ("yes", "Yes"),
            ("of the", "out of the way"),
        ] {
            assert!(finds(marked, text), "{marked:?} in {text:?}");
        }
    }

    /// Words that every text has are not looked for, nor is a part of a word that is none.
    #[test]
    fn a_common_word_is_not_looked_for() {
        for (marked, text) in [
            ("The end of the Contract", "of the"),
            ("in 12 Contracts", "12 in"),
            ("Mr Li", "li"),
            ("SECRET", "secretary"),
            ("Contract", "contraction"),
            ("SECRET", "sec, ret"),
            ("the plan", "thep lan"),
        ] {
            let found = finds(marked, text);
            // Letters that only spaces part are read as one word.
            assert_eq!(
                found,
                marked == "SECRET" && text == "sec, ret",
                "{marked:?} in {text:?}"
            );
        }
    }

    /// Text in UTF-16 with no mark of it, and data that are no text.
    #[test]
    fn bytes_are_read_every_way() {
        let sought = Sought::of(["SECRET", "Li"]);
        let wide: Vec<u8> = "SECRET".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert!(sought.is_in(&wide));
        let mut held = Held::new();
        sought.read_bytes(b"\x01\x02 Li \x03", true, &mut held);
        assert!(held.is_empty());
        sought.read_bytes(b"\x01\x02 Li \x03", false, &mut held);
        assert_eq!(held.len(), 1);
    }

    /// The work is the text's: a hundred times as much marked asks nothing more of it (ADR 10698).
    #[test]
    fn what_was_marked_costs_a_text_nothing() {
        let asked = |stretches: usize| {
            let marked: Vec<String> = (0..stretches)
                .map(|at| format!("Marked{at} Name{at}"))
                .collect();
            let sought = Sought::of(marked.iter().map(String::as_str));
            let mut held = Held::new();
            for at in 0..1_000 {
                sought.read_bytes(format!("word{at}").as_bytes(), false, &mut held);
            }
            assert!(held.is_empty());
            sought.asked.get()
        };
        assert_eq!(asked(10), asked(1_000));
        assert!(asked(1_000) < 10_000);
    }

    /// The list is searched by halves.
    #[test]
    fn the_ordinary_names_are_in_order() {
        assert!(ORDINARY_NAMES.is_sorted());
        let mut held = Held::new();
        let sought = Sought::of(["Table SECRET Image"]);
        sought.read_name(b"Table", &mut held);
        sought.read_name(b"Image12", &mut held);
        assert!(held.is_empty());
        sought.read_name(b"SECRET1", &mut held);
        assert_eq!(held.len(), 1);
    }
}
