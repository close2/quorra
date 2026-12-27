//! Output-name patterns — RFC 0002 section 4.3 — and the sanitisation its section 8 names as a hazard.
//!
//! Multi-file output names are printf-style patterns, following pdftk `burst`, `pdfseparate` and
//! mutool: `-o 'page-%d.png'`. What each escape means:
//!
//! | escape | expands to |
//! |---|---|
//! | `%d` | the ordinal, counted from 1, zero-padded to the width of the count |
//! | `%03d` | the ordinal at an explicit width |
//! | `%p` | the first source page number of the piece, counted from 1 |
//! | `%l` | that page's §12.4.2 label, sanitised; the page number where the document states none |
//! | `%t` | a title — an outline item's for `split --at-bookmarks`, an embedded file's name for `attachments` — sanitised |
//! | `%%` | a literal `%` |
//!
//! **A pattern without `%d` when more than one file would be written is a usage error, not a
//! silent overwrite** — pdfseparate's rule, and [`Pattern::distinguishes`] is what a verb asks
//! before it writes anything.
//!
//! # Why `%l` and `%t` are sanitised, and how
//!
//! A page label and an outline title are the *document's* text, so a pattern-expanded name is
//! attacker-influenced: a title of `../../.bashrc` must not escape the output directory (RFC
//! 0002 section 8). [`sanitise`] replaces every path separator, every control character, every
//! bidirectional control and every character that is not valid in a file name on the platforms
//! this program runs on with `_`, and a text that comes out empty becomes `_` so it still names
//! something. The rule is stated in `--help`, and
//! the report names every name that was changed by it.

use std::fmt::{self, Write as _};
use std::str::FromStr;

/// A parsed output-name pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    /// The pieces, literal text and escapes alternating in whatever order the user wrote.
    pieces: Vec<Piece>,
}

/// One piece of a pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Piece {
    /// Text copied as it is.
    Literal(String),
    /// `%d` or `%0Nd`.
    Ordinal {
        /// An explicit width, or `None` for the width of the count.
        width: Option<usize>,
    },
    /// `%p`.
    FirstPage,
    /// `%l`.
    Label,
    /// `%t`.
    Title,
}

/// A pattern that could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PatternError {
    /// `%` followed by something that is not an escape.
    #[error("not an output-name escape (`%d`, `%03d`, `%p`, `%l`, `%t`, `%%`): {0:?}")]
    Escape(String),
    /// An empty pattern names nothing.
    #[error("the output name is empty")]
    Empty,
}

/// What a pattern's escapes are filled from, for one output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fill<'a> {
    /// The output's ordinal, counted from 1.
    pub ordinal: usize,
    /// How many outputs there are, which decides `%d`'s default width.
    pub count: usize,
    /// The first source page of this output, counted from 1, where the output comes from a page.
    pub page: Option<usize>,
    /// That page's §12.4.2 label, where the document states one.
    pub label: Option<&'a str>,
    /// The title this output has, where the verb gives it one.
    pub title: Option<&'a str>,
}

/// An expanded name, and whether sanitisation changed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expanded {
    /// The name to open.
    pub name: String,
    /// `true` where a `%l` or `%t` had a byte replaced, so the report can say so.
    pub sanitised: bool,
}

impl Pattern {
    /// Whether the pattern can name `count` outputs distinctly: one output needs nothing, more
    /// need `%d`.
    ///
    /// `%p` and `%l` are deliberately not enough: a selection may name one page twice, and two
    /// pages may carry one label, so only the ordinal is distinct by construction.
    #[must_use]
    pub fn distinguishes(&self, count: usize) -> bool {
        count <= 1
            || self
                .pieces
                .iter()
                .any(|piece| matches!(piece, Piece::Ordinal { .. }))
    }

    /// Whether the pattern uses `%p` or `%l`, which only a page-derived output can fill.
    #[must_use]
    pub fn names_a_page(&self) -> bool {
        self.pieces
            .iter()
            .any(|piece| matches!(piece, Piece::FirstPage | Piece::Label))
    }

    /// Whether the pattern uses `%t`.
    #[must_use]
    pub fn names_a_title(&self) -> bool {
        self.pieces
            .iter()
            .any(|piece| matches!(piece, Piece::Title))
    }

    /// Whether the document chooses part of every name: `%l` or `%t`, a page label or a title
    /// the file states.
    ///
    /// A name the document chooses never replaces a file (A1413): the operator who wrote the
    /// pattern did not name the file it would land on, so whatever is there is not theirs to
    /// lose by it.
    #[must_use]
    pub fn document_chooses(&self) -> bool {
        self.pieces
            .iter()
            .any(|piece| matches!(piece, Piece::Label | Piece::Title))
    }

    /// The name for one output.
    ///
    /// An escape the fill cannot answer — `%p` for an output that is not a page's, `%t` where
    /// the verb has no title — expands to its ordinal, so a name is always produced; a verb
    /// checks [`Self::names_a_page`] and [`Self::names_a_title`] up front and refuses the
    /// pattern where that matters.
    ///
    /// A last component past `EXPANDED_BYTES` is made to fit by cutting what the document wrote
    /// in it, `%t`'s and `%l`'s text and never the pattern's own or a number, so the name is still
    /// one [`Self::admits`] takes and the ordinal that tells two outputs apart stays. A pattern too
    /// long by itself is left as it was typed: the operator's name is not this program's to change,
    /// and the file system refuses it in its own words.
    #[must_use]
    pub fn expand(&self, fill: &Fill<'_>) -> Expanded {
        let whole = self.expanded(fill, usize::MAX);
        let component = |name: &str| name.rsplit('/').next().unwrap_or(name).len();
        if component(&whole.name) <= EXPANDED_BYTES {
            return whole;
        }
        // The longest text each document-chosen piece may keep, found by halving: a piece shorter
        // than it is left whole, so a short label beside a long title is not cut for the title.
        let (mut fits, mut too_long) = (1_usize, EXPANDED_BYTES);
        while fits.saturating_add(1) < too_long {
            let tried = fits.midpoint(too_long);
            if component(&self.expanded(fill, tried).name) <= EXPANDED_BYTES {
                fits = tried;
            } else {
                too_long = tried;
            }
        }
        let cut = self.expanded(fill, fits);
        if component(&cut.name) <= EXPANDED_BYTES {
            cut
        } else {
            whole
        }
    }

    /// [`Self::expand`], each text the document wrote cut to `room` bytes.
    fn expanded(&self, fill: &Fill<'_>, room: usize) -> Expanded {
        let mut name = String::new();
        let mut sanitised = false;
        for piece in &self.pieces {
            match piece {
                Piece::Literal(text) => name.push_str(text),
                Piece::Ordinal { width } => {
                    let width = width.unwrap_or_else(|| digits(fill.count));
                    // Writing into a `String` cannot fail.
                    let _ = write!(name, "{:0width$}", fill.ordinal);
                }
                Piece::FirstPage => {
                    name.push_str(&fill.page.unwrap_or(fill.ordinal).to_string());
                }
                Piece::Label => match fill.label {
                    Some(label) => {
                        let clean = sanitise(label);
                        let clean = shortened(&clean, room);
                        sanitised |= clean != label;
                        name.push_str(&clean);
                    }
                    None => name.push_str(&fill.page.unwrap_or(fill.ordinal).to_string()),
                },
                Piece::Title => match fill.title {
                    Some(title) => {
                        let clean = sanitise(title);
                        let clean = shortened(&clean, room);
                        sanitised |= clean != title;
                        name.push_str(&clean);
                    }
                    None => name.push_str(&fill.ordinal.to_string()),
                },
            }
        }
        Expanded { name, sanitised }
    }
}

/// The other direction: which names a pattern can expand to.
impl Pattern {
    /// Whether [`Pattern::expand`] can produce `name` for some fill.
    ///
    /// **The fence a broker holds a confined worker's output names to** (ADR 2140). A worker
    /// names each output it opens, because the names follow from the document — a page count, a
    /// label, an outline title — and the broker that opens the file checks the name against the
    /// pattern the person typed rather than taking the worker's word for it. So a worker can write
    /// `page-7.png` under `-o 'page-%d.png'` and nothing else: no other directory, no other stem.
    ///
    /// The set is exactly what `expand` writes: a literal piece is itself; `%d` and `%p` are one or
    /// more decimal digits; `%l` and `%t` are one or more characters [`sanitise`] leaves alone,
    /// which takes in the page number they fall back to.
    #[must_use]
    pub fn admits(&self, name: &str) -> bool {
        admits_from(&self.pieces, name)
    }

    /// Whether some name this pattern admits is `stem`, a full stop, and a file extension — text
    /// with neither a full stop nor a separator in it.
    ///
    /// What `images::mask_name` takes off an image's name before it puts the mask's extension on:
    /// a broker admits `img-3.mask.png` under `-o 'img-%d.png'` because `img-3.png` is a name the
    /// pattern admits and `img-3` is that name without its extension.
    #[must_use]
    pub fn admits_stem(&self, stem: &str) -> bool {
        admits_prefix(&self.pieces, &format!("{stem}."))
    }
}

/// Whether `pieces` can expand to `prefix` followed by a tail holding no `.` and no `/`.
fn admits_prefix(pieces: &[Piece], prefix: &str) -> bool {
    if prefix.is_empty() {
        return tail_is_an_extension(pieces);
    }
    let Some((first, rest)) = pieces.split_first() else {
        return false;
    };
    let allowed = match first {
        Piece::Literal(text) => {
            return match prefix.strip_prefix(text.as_str()) {
                Some(after) => admits_prefix(rest, after),
                // The literal runs on past the prefix, and what it runs on with is the tail's.
                None => text
                    .strip_prefix(prefix)
                    .is_some_and(|after| !after.contains(['.', '/']) && tail_is_an_extension(rest)),
            };
        }
        other => piece_writes(other),
    };
    for (index, character) in prefix.char_indices() {
        if !allowed(character) {
            return false;
        }
        let after = index.saturating_add(character.len_utf8());
        match prefix.get(after..) {
            // The piece ends with the prefix, or runs on into the tail with characters it can
            // always write — digits, which an extension may hold.
            Some("") => return tail_is_an_extension(rest),
            Some(tail) if admits_prefix(rest, tail) => return true,
            _ => {}
        }
    }
    false
}

/// Whether `pieces` can write text with no `.` and no `/` in it: every variable piece can, since
/// a digit is such text.
fn tail_is_an_extension(pieces: &[Piece]) -> bool {
    pieces.iter().all(|piece| match piece {
        Piece::Literal(text) => !text.contains(['.', '/']),
        Piece::Ordinal { .. } | Piece::FirstPage | Piece::Label | Piece::Title => true,
    })
}

/// Which characters a variable piece writes: digits for `%d` and `%p`, and for `%l` and `%t`
/// whatever [`sanitise`] leaves alone.
fn piece_writes(piece: &Piece) -> fn(char) -> bool {
    match piece {
        Piece::Literal(_) | Piece::Ordinal { .. } | Piece::FirstPage => {
            |character| character.is_ascii_digit()
        }
        Piece::Label | Piece::Title => {
            |character| sanitise(&character.to_string()).starts_with(character)
        }
    }
}

/// Whether `pieces` can expand to exactly `name`, trying every split of a variable piece.
fn admits_from(pieces: &[Piece], name: &str) -> bool {
    let Some((first, rest)) = pieces.split_first() else {
        return name.is_empty();
    };
    let allowed = match first {
        Piece::Literal(text) => {
            return name
                .strip_prefix(text.as_str())
                .is_some_and(|after| admits_from(rest, after));
        }
        other => piece_writes(other),
    };
    // One or more characters the piece can write, then the rest of the pattern after them.
    for (index, character) in name.char_indices() {
        if !allowed(character) {
            return false;
        }
        let after = index.saturating_add(character.len_utf8());
        if name
            .get(after..)
            .is_some_and(|tail| admits_from(rest, tail))
        {
            return true;
        }
    }
    false
}

/// How many decimal digits `count` has, at least 1.
fn digits(count: usize) -> usize {
    let mut digits: usize = 1;
    let mut rest = count / 10;
    while rest > 0 {
        digits = digits.saturating_add(1);
        rest /= 10;
    }
    digits
}

/// A document's text made safe as one file-name component.
///
/// Replaced with `_`: `/` and `\` (both, whatever the platform, because an output written on one
/// may be read on another), every character of the hosts' escaped set — general category `Cc`,
/// U+007F included, and Unicode's `Bidi_Control` characters, which make a file manager show
/// `invoice\u{202E}fdp.exe` as `invoiceexe.pdf` (ADR 4040, review 2501-I04) — and the characters
/// Windows forbids in a name (`<>:"|?*`) so a name this program writes on Linux is one it could
/// have written anywhere. A component that comes out empty is `_`. Nothing else is touched:
/// spaces, the rest of Unicode and a leading `.` are the document's business.
#[must_use]
pub fn sanitise(text: &str) -> String {
    let clean: String = text
        .chars()
        .map(|character| match character {
            '/' | '\\' | '<' | '>' | ':' | '"' | '|' | '?' | '*' => '_',
            escaped if pdf_sandbox::untrusted::escaped(escaped) => '_',
            other => other,
        })
        .collect();
    if clean.is_empty() {
        "_".to_owned()
    } else {
        clean
    }
}

/// The longest file name this project writes, in bytes: the most ext4, XFS and Btrfs take in one
/// component, and under the 255 UTF-16 units NTFS and APFS take, so a name written on one system
/// is one it could have written on the others (ADR 9049).
pub const COMPONENT_BYTES: usize = 255;

/// The longest name [`Pattern::expand`] makes out of a document's text: [`COMPONENT_BYTES`] less
/// the most `crate::images::mask_name` puts in a mask's name beyond its image's, which is the whole
/// ending where the operator's pattern gave the image no extension for it to replace.
const EXPANDED_BYTES: usize = COMPONENT_BYTES.saturating_sub(".mask.png".len());

/// The longest extension [`split_extension`] calls one, in bytes with its full stop; a longer
/// one is part of the name rather than a type.
const EXTENSION_BYTES: usize = 16;

/// `stem` and `ending` as one file name of at most [`COMPONENT_BYTES`], the stem cut on a
/// character where the two are longer and the ending kept whole — what a file manager opens the
/// file by, or the ordinal that tells it from its neighbour. **Every name this project makes out
/// of another one is made here** (ADR 10550).
///
/// An ending that leaves no room for a stem is cut itself, so that the answer always fits.
#[must_use]
pub fn fitted(stem: &str, ending: &str) -> String {
    let ending = cut_to(ending, COMPONENT_BYTES);
    let room = COMPONENT_BYTES.saturating_sub(ending.len());
    let kept = cut_to(stem, room);
    if ending.is_empty() && kept.len() < stem.len() {
        // Windows drops a trailing full stop or space, so a cut may not leave one last.
        return kept.trim_end_matches(['.', ' ']).to_owned();
    }
    format!("{kept}{ending}")
}

/// `text` in at most `room` bytes, its extension kept where there is room for one: `%t` is an
/// embedded file's whole name where the verb takes attachments out.
fn shortened(text: &str, room: usize) -> String {
    if text.len() <= room {
        return text.to_owned();
    }
    let (stem, extension) = split_extension(text);
    match room.checked_sub(extension.len()) {
        Some(left) if left > 0 => format!("{}{extension}", cut_to(stem, left)),
        _ => cut_to(text, room).to_owned(),
    }
}

/// A file name's stem and its extension with the full stop, `("report", ".pdf")`; the extension is
/// empty where the only full stop is the first character or what follows the last one is too long
/// to be a type.
#[must_use]
pub fn split_extension(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(at) if at > 0 && name.len().saturating_sub(at) <= EXTENSION_BYTES => name.split_at(at),
        _ => (name, ""),
    }
}

/// The first `room` bytes of `text`, fewer where that would end inside a character.
fn cut_to(text: &str, room: usize) -> &str {
    let mut end = room.min(text.len());
    while !text.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    text.get(..end).unwrap_or("")
}

impl FromStr for Pattern {
    type Err = PatternError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text.is_empty() {
            return Err(PatternError::Empty);
        }
        let mut pieces = Vec::new();
        let mut literal = String::new();
        let mut chars = text.chars().peekable();
        while let Some(character) = chars.next() {
            if character != '%' {
                literal.push(character);
                continue;
            }
            // An escape. Collect an optional `0N` width, then the letter.
            let mut width_digits = String::new();
            while let Some(digit) = chars.peek().copied().filter(char::is_ascii_digit) {
                width_digits.push(digit);
                chars.next();
            }
            let letter = chars.next();
            let piece = match (letter, width_digits.as_str()) {
                (Some('%'), "") => {
                    literal.push('%');
                    continue;
                }
                (Some('d'), "") => Piece::Ordinal { width: None },
                (Some('d'), digits) => Piece::Ordinal {
                    width: Some(
                        digits
                            .parse()
                            .map_err(|_overflow| PatternError::Escape(format!("%{digits}d")))?,
                    ),
                },
                (Some('p'), "") => Piece::FirstPage,
                (Some('l'), "") => Piece::Label,
                (Some('t'), "") => Piece::Title,
                (found, digits) => {
                    let mut shown = format!("%{digits}");
                    if let Some(found) = found {
                        shown.push(found);
                    }
                    return Err(PatternError::Escape(shown));
                }
            };
            if !literal.is_empty() {
                pieces.push(Piece::Literal(std::mem::take(&mut literal)));
            }
            pieces.push(piece);
        }
        if !literal.is_empty() {
            pieces.push(Piece::Literal(literal));
        }
        Ok(Self { pieces })
    }
}

impl fmt::Display for Pattern {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for piece in &self.pieces {
            match piece {
                Piece::Literal(text) => formatter.write_str(&text.replace('%', "%%"))?,
                Piece::Ordinal { width: None } => formatter.write_str("%d")?,
                Piece::Ordinal { width: Some(width) } => write!(formatter, "%0{width}d")?,
                Piece::FirstPage => formatter.write_str("%p")?,
                Piece::Label => formatter.write_str("%l")?,
                Piece::Title => formatter.write_str("%t")?,
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {

    /// A broker admits what a pattern expands to and nothing beside it (ADR 2140).
    #[test]
    fn a_pattern_admits_its_own_expansions_and_no_other_name() {
        let pattern: Pattern = "out/page-%03d-%t.png".parse().expect("a pattern");
        let fill = Fill {
            ordinal: 7,
            count: 12,
            page: Some(7),
            label: None,
            title: Some("A/B: notes"),
        };
        let expanded = pattern.expand(&fill);
        assert!(pattern.admits(&expanded.name), "{}", expanded.name);
        assert!(pattern.admits("out/page-007-7.png"));
        for refused in [
            "out/page-.png",
            "out/page-007-.png",
            "out/page-007-a/b.png",
            "elsewhere/page-007-x.png",
            "out/page-x07-x.png",
            "out/page-007-x.png.sh",
        ] {
            assert!(!pattern.admits(refused), "{refused}");
        }
        let image: Pattern = "img-%d.png".parse().expect("a pattern");
        assert!(image.admits_stem("img-3"));
        assert!(!image.admits_stem("img"));
        assert!(!image.admits_stem("other-3"));
        let bare: Pattern = "img-%d".parse().expect("a pattern");
        assert!(!bare.admits_stem("img-3"));
        assert!(
            !bare.admits_stem("img"),
            "img-3 has no extension to take off"
        );
        let literal: Pattern = "report.pdf".parse().expect("a pattern");
        assert!(literal.admits("report.pdf"));
        assert!(!literal.admits("report.pdf2"));
    }
    use super::{
        COMPONENT_BYTES, EXPANDED_BYTES, Fill, Pattern, PatternError, fitted, sanitise,
        split_extension,
    };

    fn fill(ordinal: usize, count: usize, label: Option<&str>) -> Fill<'_> {
        Fill {
            ordinal,
            count,
            page: Some(ordinal.saturating_add(6)),
            label,
            title: None,
        }
    }

    /// `%d` pads to the width of the count, and `%03d` to what it says.
    #[test]
    fn the_ordinal_pads_to_the_count() {
        let pattern: Pattern = "page-%d.png".parse().expect("parses");
        assert_eq!(pattern.expand(&fill(3, 9, None)).name, "page-3.png");
        assert_eq!(pattern.expand(&fill(3, 10, None)).name, "page-03.png");
        assert_eq!(pattern.expand(&fill(3, 1234, None)).name, "page-0003.png");
        let wide: Pattern = "p%05d".parse().expect("parses");
        assert_eq!(wide.expand(&fill(3, 9, None)).name, "p00003");
    }

    /// `%p` is the source page, `%l` its label, `%%` a percent.
    #[test]
    fn page_label_and_percent() {
        let pattern: Pattern = "%p-%l-100%%.png".parse().expect("parses");
        assert_eq!(
            pattern.expand(&fill(1, 1, Some("iv"))).name,
            "7-iv-100%.png"
        );
        assert_eq!(pattern.expand(&fill(1, 1, None)).name, "7-7-100%.png");
    }

    /// The hazard RFC 0002 section 8 names, by name.
    #[test]
    fn a_label_cannot_escape_the_directory() {
        let pattern: Pattern = "out/%l.png".parse().expect("parses");
        let expanded = pattern.expand(&fill(1, 1, Some("../../.bashrc")));
        assert_eq!(expanded.name, "out/.._.._.bashrc.png");
        assert!(expanded.sanitised);
        assert_eq!(sanitise("a\u{0}b\tc"), "a_b_c");
        assert_eq!(sanitise(""), "_");
        assert_eq!(sanitise("C:\\x|y"), "C__x_y");
        assert_eq!(sanitise("plain name.txt"), "plain name.txt");
    }

    /// pdfseparate's rule: more than one output needs `%d`.
    #[test]
    fn more_than_one_output_needs_the_ordinal() {
        let without: Pattern = "page-%p.png".parse().expect("parses");
        assert!(without.distinguishes(1));
        assert!(!without.distinguishes(2));
        let with: Pattern = "page-%d.png".parse().expect("parses");
        assert!(with.distinguishes(2));
    }

    /// Bad escapes are named.
    #[test]
    fn bad_escapes() {
        assert_eq!(
            "a%q".parse::<Pattern>(),
            Err(PatternError::Escape("%q".to_owned()))
        );
        assert_eq!(
            "a%".parse::<Pattern>(),
            Err(PatternError::Escape("%".to_owned()))
        );
        assert_eq!(
            "a%03p".parse::<Pattern>(),
            Err(PatternError::Escape("%03p".to_owned()))
        );
        assert_eq!("".parse::<Pattern>(), Err(PatternError::Empty));
    }

    /// Display writes what parses.
    #[test]
    fn display_round_trips() {
        for text in ["page-%d.png", "%03d-%p-%l-%t", "100%%"] {
            let pattern: Pattern = text.parse().expect("parses");
            assert_eq!(pattern.to_string(), text);
        }
    }

    #[test]
    fn a_name_made_of_two_parts_fits_and_keeps_its_ending() {
        assert_eq!(fitted("form", ".edited.pdf"), "form.edited.pdf");
        for letter in ["a", "é", "€", "𝔸"] {
            let made = fitted(&letter.repeat(300), " (1000).pdf");
            assert!(made.len() <= COMPONENT_BYTES, "{}", made.len());
            assert!(made.len() > COMPONENT_BYTES - 4, "{}", made.len());
            assert!(made.ends_with(&format!("{letter} (1000).pdf")), "{made}");
        }
        // An ending of 400 bytes is cut to 254, the last whole character inside 255, and one byte
        // is left for the stem.
        assert_eq!(
            fitted("a", &"é".repeat(200)),
            format!("a{}", "é".repeat(127))
        );
        assert_eq!(split_extension("a.b.pdf"), ("a.b", ".pdf"));
        assert_eq!(split_extension(".profile"), (".profile", ""));
        assert_eq!(
            split_extension("a.an ending no type has"),
            ("a.an ending no type has", "")
        );
    }

    /// A mask's name is its image's with an ending more, and where the operator's pattern states no
    /// extension the whole ending comes on top: it fits too (review 3419's C06).
    #[test]
    fn a_masks_name_fits_beside_the_longest_image() {
        use crate::{images::mask_name, render::ImageFormat};
        let label = "a".repeat(300);
        for (text, format) in [
            ("out/%l", ImageFormat::Png),
            ("out/%l", ImageFormat::Pgm),
            ("out/%l.png", ImageFormat::Png),
        ] {
            let pattern: Pattern = text.parse().expect("a pattern");
            let image = pattern.expand(&fill(1, 1, Some(&label))).name;
            let mask = mask_name(&image, format);
            let component = mask.strip_prefix("out/").expect("the directory");
            assert!(
                component.len() <= COMPONENT_BYTES,
                "{text}: {}",
                component.len()
            );
        }
    }

    /// 3206-W08 where the name is a title's: what the document wrote is cut, and the ordinal and
    /// the extension the operator typed stay, so a broker still admits the name.
    #[test]
    fn a_long_title_is_cut_and_the_rest_of_the_name_is_not() {
        let pattern: Pattern = "out/%t-%l-%d.pdf".parse().expect("a pattern");
        let title = "é".repeat(400);
        let made = pattern.expand(&Fill {
            ordinal: 7,
            count: 12,
            page: Some(3),
            label: Some("iii"),
            title: Some(&title),
        });
        let component = made.name.strip_prefix("out/").expect("the directory");
        assert!(component.len() <= EXPANDED_BYTES, "{}", component.len());
        assert!(component.len() + 2 > EXPANDED_BYTES, "{}", component.len());
        assert!(component.ends_with("é-iii-07.pdf"), "{component}");
        assert!(made.sanitised, "the caller is told the title was changed");
        assert!(pattern.admits(&made.name));

        // An attachment's name is the title, and what opens it is its extension.
        let pattern: Pattern = "%t".parse().expect("a pattern");
        let made = pattern.expand(&Fill {
            ordinal: 1,
            count: 1,
            page: None,
            label: None,
            title: Some(&format!("{}.xlsx", "€".repeat(200))),
        });
        assert!(made.name.ends_with("€.xlsx"), "{}", made.name);
        assert!(made.name.len() <= EXPANDED_BYTES);

        let typed = format!("{}-%t", "x".repeat(300));
        let pattern: Pattern = typed.parse().expect("a pattern");
        let fill = Fill {
            ordinal: 1,
            count: 1,
            page: None,
            label: None,
            title: Some("one"),
        };
        assert_eq!(
            pattern.expand(&fill).name,
            format!("{}-one", "x".repeat(300))
        );
    }
}
