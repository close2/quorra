//! What a person at a window is told of a removal: what went from each page, what could not go, and
//! where the marked words still stand in the new file (ISO 32000-2 §12.5.6.23, ADR 11452).
//!
//! The report of the command line names objects and clauses, for somebody who can look an object up.
//! This says the same in counts and kinds, and it is asked of the **finished file**: the bytes that go
//! to the sink are opened as a reader opens them, and the words are looked for in what its pages show
//! and in everything else it holds.
//!
//! The removal runs in a process of its own, which has lines of text and nothing else to speak with, so
//! an account is written as lines ([`Account::lines`]) and read back from them ([`Account::read`]). A
//! person at a terminal reads the same ones.

use std::collections::{BTreeMap, BTreeSet};

use pdf_model::{FontCache, Pages};
use pdf_syntax::object::ObjectId;
use pdf_syntax::{Document, Limits};

use super::traces::{self, Crossed};
use super::words::{Held, Sought};
use crate::Protect;

/// The most places an account names. The rest are counted.
const MOST_PLACES: usize = 200;

/// The most bytes of a word an account repeats.
const WORD_BYTES: usize = 60;

/// What went from one page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Taken {
    /// The page, from one.
    pub page: usize,
    /// How many marks were on it.
    pub places: usize,
    /// How many letters went, spaces among them.
    pub letters: usize,
    /// How many pictures lost what was under a mark.
    pub pictures: usize,
    /// How many lines, areas and other drawings were cut or went.
    pub drawings: usize,
    /// How many notes, links and fields went because they stood in a place that was marked.
    pub notes: usize,
}

/// What kept a page from being emptied under its marks for certain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Obstacle {
    /// Letters that cannot be told apart, or that something else is painted through.
    Letters,
    /// A picture.
    Picture,
    /// A drawing, or a colour that runs from one to another.
    Drawing,
    /// A part of the page that is stored by itself.
    Part,
    /// How the page itself is stored, or what its marks say.
    Page,
}

impl Obstacle {
    const ALL: [Self; 5] = [
        Self::Letters,
        Self::Picture,
        Self::Drawing,
        Self::Part,
        Self::Page,
    ];

    const fn word(self) -> &'static str {
        match self {
            Self::Letters => "letters",
            Self::Picture => "a picture",
            Self::Drawing => "a drawing",
            Self::Part => "a part of it",
            Self::Page => "the page itself",
        }
    }

    /// The kind of the reason the removal gives in `detail`, which is written for somebody who reads
    /// the file itself.
    fn of(detail: &str) -> Self {
        /// Each kind by the words its reasons have, those that name one thing alone first.
        const KINDS: [(&str, Obstacle); 14] = [
            ("clipping mode", Obstacle::Letters),
            ("Table 195", Obstacle::Page),
            ("/Kids", Obstacle::Page),
            ("shading", Obstacle::Drawing),
            ("pattern", Obstacle::Drawing),
            ("path", Obstacle::Drawing),
            ("image", Obstacle::Picture),
            ("JPEG", Obstacle::Picture),
            ("sample", Obstacle::Picture),
            ("font", Obstacle::Letters),
            ("glyph", Obstacle::Letters),
            ("code(s)", Obstacle::Letters),
            ("form", Obstacle::Part),
            ("XObject", Obstacle::Part),
        ];
        KINDS
            .iter()
            .find(|(word, _)| detail.contains(word))
            .map_or(Self::Page, |(_, kind)| *kind)
    }
}

/// Where a marked word still stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Where {
    /// On this page, from one, for everybody to read.
    Page(usize),
    /// In what is said of the file: its title, its author, its subject.
    Details,
    /// In the title of a bookmark.
    Bookmarks,
    /// In an attached file, or its name.
    Files,
    /// In a field of the form.
    Fields,
    /// In a note, a link or something else that stands on a page.
    Notes,
    /// In what a screen reader is told of the pages.
    ScreenReader,
    /// In a script.
    Scripts,
    /// In the name of a layer, a place or something else that has one.
    Names,
    /// Somewhere else in the file.
    Elsewhere,
}

impl Where {
    /// Every one but the pages, in the order an account names them.
    const REST: [Self; 9] = [
        Self::Details,
        Self::Bookmarks,
        Self::Files,
        Self::Fields,
        Self::Notes,
        Self::ScreenReader,
        Self::Scripts,
        Self::Names,
        Self::Elsewhere,
    ];

    const fn word(self) -> &'static str {
        match self {
            Self::Page(_) => "page",
            Self::Details => "title and details",
            Self::Bookmarks => "bookmarks",
            Self::Files => "attached files",
            Self::Fields => "form fields",
            Self::Notes => "notes and links",
            Self::ScreenReader => "what a screen reader is told",
            Self::Scripts => "scripts",
            Self::Names => "names",
            Self::Elsewhere => "elsewhere",
        }
    }

    /// The kind of the place the search beside the pages names, which is a path from the catalog.
    fn of(named: &str) -> Self {
        /// Each kind by the key that leads to it, the ones that lie under another first.
        const KEYS: [(&str, Where); 17] = [
            ("trailer /Info", Where::Details),
            ("/EmbeddedFiles", Where::Files),
            ("/EF", Where::Files),
            ("/AF", Where::Files),
            ("/JavaScript", Where::Scripts),
            ("/JS", Where::Scripts),
            ("/Outlines", Where::Bookmarks),
            ("/StructTreeRoot", Where::ScreenReader),
            ("/AcroForm", Where::Fields),
            ("/Annots", Where::Notes),
            ("/OCProperties", Where::Names),
            ("/PageLabels", Where::Names),
            ("/Dests", Where::Names),
            ("/Names", Where::Names),
            ("/Metadata", Where::Details),
            ("the names of", Where::Names),
            ("the content of page", Where::ScreenReader),
        ];
        KEYS.iter()
            .find(|(key, _)| named.contains(key))
            .map_or(Self::Elsewhere, |(_, kind)| *kind)
    }
}

/// The marked words that still stand in one place of the new file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Still {
    /// Where.
    pub place: Where,
    /// Which, as the document wrote them where they were marked.
    pub words: Vec<String>,
}

/// What became of the marks of a document.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Account {
    /// What went, a page each.
    pub taken: Vec<Taken>,
    /// The pages, from one, whose marks could not be carried out for certain, and what is in the way.
    /// Where there is one, no file was written unless a partial one was asked for.
    pub kept: Vec<(usize, Obstacle)>,
    /// How many different words were looked for in the finished file. `None` where nobody looked, and
    /// nought where what went held no word: a picture, or signs.
    pub sought: Option<usize>,
    /// Where some of them still stand.
    pub still: Vec<Still>,
    /// How many attached files, pages and other data could not be looked into.
    pub unread: usize,
}

/// How the lines of an account begin.
const TAKEN: &str = "taken: ";
/// See [`TAKEN`].
const KEPT: &str = "not taken: ";
/// See [`TAKEN`].
const SOUGHT: &str = "words looked for in the new file: ";
/// See [`TAKEN`].
const STILL: &str = "still there: ";
/// See [`TAKEN`].
const UNREAD: &str = "not looked into: ";

/// Between a place and the words that stand there.
const COLON: &str = ": ";
/// Between two words.
const COMMA: &str = ", ";

impl Account {
    /// Notes that `page`, from one, was refused for the reason `detail`.
    pub(super) fn refused(&mut self, page: usize, detail: &str) {
        self.kept.push((page, Obstacle::of(detail)));
    }

    /// The account as lines, one fact each.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        for page in &self.taken {
            out.push(format!(
                "{TAKEN}page {}, {} marks, {} letters, {} pictures, {} drawings, {} notes",
                page.page, page.places, page.letters, page.pictures, page.drawings, page.notes
            ));
        }
        for (page, obstacle) in &self.kept {
            out.push(format!("{KEPT}page {page}, {}", obstacle.word()));
        }
        if let Some(sought) = self.sought {
            out.push(format!("{SOUGHT}{sought}"));
        }
        for still in &self.still {
            let place = match still.place {
                Where::Page(page) => format!("page {page}"),
                other => other.word().to_owned(),
            };
            out.push(format!("{STILL}{place}{COLON}{}", still.words.join(COMMA)));
        }
        if self.unread > 0 {
            out.push(format!("{UNREAD}{}", self.unread));
        }
        out
    }

    /// The account that is among `lines`, which may hold others.
    #[must_use]
    pub fn read<'a>(lines: impl IntoIterator<Item = &'a str>) -> Self {
        let mut out = Self::default();
        for line in lines {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix(TAKEN) {
                out.taken.extend(taken(rest));
            } else if let Some(rest) = line.strip_prefix(KEPT) {
                out.kept.extend(kept(rest));
            } else if let Some(rest) = line.strip_prefix(SOUGHT) {
                out.sought = rest.parse().ok();
            } else if let Some(rest) = line.strip_prefix(STILL) {
                out.still.extend(still(rest));
            } else if let Some(rest) = line.strip_prefix(UNREAD) {
                out.unread = rest.parse().unwrap_or(0);
            }
        }
        out
    }
}

/// The number a part of a line has in it, after the words `before`.
fn number(part: &str, before: &str) -> Option<usize> {
    let part = part.strip_prefix(before)?;
    part.split(' ').next()?.parse().ok()
}

fn taken(rest: &str) -> Option<Taken> {
    let mut parts = rest.split(COMMA);
    let page = number(parts.next()?, "page ")?;
    let mut next = || number(parts.next()?, "");
    Some(Taken {
        page,
        places: next()?,
        letters: next()?,
        pictures: next()?,
        drawings: next()?,
        notes: next()?,
    })
}

fn kept(rest: &str) -> Option<(usize, Obstacle)> {
    let (page, what) = rest.split_once(COMMA)?;
    let obstacle = Obstacle::ALL.into_iter().find(|kind| kind.word() == what)?;
    Some((number(page, "page ")?, obstacle))
}

fn still(rest: &str) -> Option<Still> {
    let (place, words) = rest.split_once(COLON)?;
    let place = match number(place, "page ") {
        Some(page) => Where::Page(page),
        None => Where::REST
            .into_iter()
            .find(|kind| kind.word() == place)
            // not a repair: a place this build has no name for is still a place.
            .unwrap_or(Where::Elsewhere),
    };
    Some(Still {
        place,
        words: words.split(COMMA).map(str::to_owned).collect(),
    })
}

/// Looks through `bytes`, the finished file, for the words of `stretches`, each a stretch of what was
/// taken out, and adds to `account` what is found.
///
/// The pages are read as a reader shows them, its notes and fields among what they show, and the rest
/// of the file as the removal's own search reads it, but from the new file and with nothing known of
/// how it was made.
pub(super) fn look(
    bytes: &[u8],
    protect: Option<&Protect>,
    stretches: &[&str],
    account: &mut Account,
) -> Result<(), String> {
    let sought = Sought::of(stretches.iter().copied());
    let spelled = spelled(stretches, &sought);
    account.sought = Some(spelled.values().collect::<BTreeSet<_>>().len());
    let document = match protect {
        Some(protect) => {
            Document::open_with_password(bytes.to_vec(), Limits::DEFAULT, protect.opens_with())
        }
        None => Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT),
    }
    .map_err(|error| format!("the written file does not open again: {error}"))?;
    let mut found: BTreeMap<Where, Held> = BTreeMap::new();
    let mut unread_pages: usize = 0;
    if !sought.is_empty() {
        let view = pdf_model::view::ViewState::of(&document);
        let fonts = FontCache::new();
        let pages = Pages::new(&document);
        for index in 0..pages.len() {
            let Some(page) = pages.get(index) else {
                unread_pages = unread_pages.saturating_add(1);
                continue;
            };
            let shown =
                pdf_model::content::interpret_with_fonts(&document, &page, &view, &fonts).text;
            let mut held = Held::new();
            sought.read(&shown, false, &mut held);
            if !held.is_empty() {
                found.insert(Where::Page(index.saturating_add(1)), held);
            }
        }
    }
    let root = document
        .trailer()
        .get("Root")
        .and_then(pdf_syntax::object::Object::as_reference)
        .ok_or("the written file has no catalog")?;
    let as_it_stands = |_: ObjectId| Crossed::Unchanged;
    let beside = traces::survivors(&document, root, &as_it_stands, &sought);
    account.unread = beside.unsearched.len().saturating_add(unread_pages);
    for place in beside.places {
        found
            .entry(Where::of(&place.named))
            .or_default()
            .extend(place.held);
    }
    account.still = found
        .into_iter()
        .take(MOST_PLACES)
        .map(|(place, held)| {
            let words: BTreeSet<&String> =
                held.iter().filter_map(|word| spelled.get(word)).collect();
            Still {
                place,
                words: words.into_iter().cloned().collect(),
            }
        })
        .collect();
    Ok(())
}

/// Each word that is looked for as it was written where it was marked: the search has it in small
/// letters and without its accents, and a person looks for it as they know it.
fn spelled(stretches: &[&str], sought: &Sought) -> BTreeMap<usize, String> {
    let mut out = BTreeMap::new();
    let mut name = |word: &str, held: &Held| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        if word.is_empty() || word.len() > WORD_BYTES || word.contains(COMMA.trim()) {
            return;
        }
        for at in held {
            out.entry(*at).or_insert_with(|| word.to_owned());
        }
    };
    for stretch in stretches {
        for word in stretch.split_whitespace() {
            let mut held = Held::new();
            sought.read(word, false, &mut held);
            name(word, &held);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Account, Obstacle, Sought, Still, Taken, Where, spelled};

    fn everything() -> Account {
        Account {
            taken: vec![Taken {
                page: 3,
                places: 2,
                letters: 14,
                pictures: 1,
                drawings: 4,
                notes: 5,
            }],
            kept: Obstacle::ALL
                .into_iter()
                .zip(1..)
                .map(|(kind, page)| (page, kind))
                .collect(),
            sought: Some(2),
            still: [Where::Page(4)]
                .into_iter()
                .chain(Where::REST)
                .map(|place| Still {
                    place,
                    words: vec!["Miller".to_owned(), "O'Neill".to_owned()],
                })
                .collect(),
            unread: 1,
        }
    }

    #[test]
    fn an_account_is_read_from_its_lines_as_it_was_written() {
        let account = everything();
        let lines = account.lines();
        let mut among = vec!["wrote copy.pdf"];
        among.extend(lines.iter().map(String::as_str));
        assert_eq!(Account::read(among), account);
        assert_eq!(Account::read([]), Account::default());
    }

    /// The reasons are the removal's own sentences, shortened to what tells their kind.
    #[test]
    fn a_reason_is_of_one_kind() {
        for (detail, kind) in [
            (
                "§9.3.6: text shown in a clipping mode meets the region",
                Obstacle::Letters,
            ),
            (
                "the image /Im0 is a direct object rather than an indirect reference",
                Obstacle::Picture,
            ),
            ("§8.10.1: the form /Fm0 draws itself", Obstacle::Part),
            (
                "Table 195: the /Redact annotation states no region",
                Obstacle::Page,
            ),
            ("a mesh shading that does not decode", Obstacle::Drawing),
            ("something nobody thought of", Obstacle::Page),
        ] {
            assert_eq!(Obstacle::of(detail), kind, "{detail}");
        }
    }

    #[test]
    fn a_place_is_named_by_the_key_that_leads_to_it() {
        for (named, place) in [
            (
                "the information dictionary at trailer /Info",
                Where::Details,
            ),
            ("object 9 at /Outlines /First /Next", Where::Bookmarks),
            (
                "object 9 at /Pages /Kids[] /Annots[] /A /JS",
                Where::Scripts,
            ),
            ("object 9 at /Pages /Kids[] /Annots[]", Where::Notes),
            ("the stream object 3 at /Metadata", Where::Details),
            ("object 4 at /PieceInfo", Where::Elsewhere),
        ] {
            assert_eq!(Where::of(named), place, "{named}");
        }
    }

    /// The words are said as they were written, and a place that holds one is said with it.
    #[test]
    fn a_word_is_said_as_it_was_written() {
        let stretches = ["Dear Mr. Müller,"];
        let sought = Sought::of(stretches);
        let words: Vec<String> = spelled(&stretches, &sought).into_values().collect();
        assert!(words.contains(&"Müller".to_owned()), "{words:?}");
    }
}
