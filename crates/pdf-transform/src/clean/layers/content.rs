//! One content stream written again without the marks its hidden sections make (ISO 32000-2
//! §8.11.3.2, ADR 11521).
//!
//! §8.11.3.2 hides what a section marks and not what it sets: "the BT and ET operators … shall take
//! effect", and so do a font, a colour, a matrix and a clip, for what follows. So the operators that
//! mark go, the operators that set stay, and three things need more than that:
//!
//! - **a path** goes whole, but for one that also clips, which is ended without paint;
//! - **a shown string** moves the pen, so where more text follows it on its line the distance is
//!   stated in its place as a `TJ` adjustment (§9.4.3);
//! - **a font or a colour** that nothing visible uses any more goes as well, since its name would keep
//!   the font or the pattern of the hidden words in the file.

use std::collections::{BTreeMap, BTreeSet};

use pdf_font::LoadedFont;
use pdf_syntax::object::{Dictionary, Name, Object};
use pdf_syntax::{Document, Lexer, Parser, Token};

use super::Hidden;

/// The most graphics states and marked sequences held open at once; past it the stream is refused.
const MAX_OPEN: usize = 4096;

/// The entries of a property list that stand for what its sequence shows (§14.9.3 to §14.9.5).
const DESCRIBING: [&str; 3] = ["ActualText", "Alt", "E"];

/// What a stream is without its hidden marks.
#[derive(Debug, Default)]
pub(super) struct Written {
    /// The stream, where it is another than it was.
    pub(super) content: Option<Vec<u8>>,
    /// Whether a mark went, here or in a form it draws.
    pub(super) cut: bool,
    /// The `/MCID`s that have nothing left.
    pub(super) whole: BTreeSet<i64>,
    /// The `/MCID`s that have less than they had.
    pub(super) partly: BTreeSet<i64>,
}

/// One instruction: where its operands begin, where its operator does, and where it ends.
#[derive(Debug, Clone, Copy)]
struct At {
    start: usize,
    operator: usize,
    end: usize,
}

/// Calls `found` with every instruction of `content` and its operator.
fn each_instruction(
    document: &Document,
    resources: &Dictionary,
    content: &[u8],
    mut found: impl FnMut(&[u8], At) -> Result<(), String>,
) -> Result<(), String> {
    let mut lexer = Lexer::new(content);
    let mut start = None;
    loop {
        lexer.skip_whitespace();
        let operator = lexer.position();
        let Some(token) = lexer.next_token() else {
            return Ok(());
        };
        let word = match token {
            Token::Keyword(b"true" | b"false" | b"null") => {
                start.get_or_insert(operator);
                continue;
            }
            Token::Keyword(word) => word,
            _ => {
                start.get_or_insert(operator);
                continue;
            }
        };
        let mut end = lexer.position();
        if word == b"BI" {
            let scan = pdf_model::inline_image::scan(document, content, end, resources, true);
            end = scan.resume.max(end);
            lexer.seek(end);
        }
        // not a repair: an instruction without operands begins at its operator.
        let start = start.take().unwrap_or(operator);
        found(
            word,
            At {
                start,
                operator,
                end,
            },
        )?;
    }
}

/// Every name `content` states, those of an inline image's dictionary among them.
pub(super) fn names(
    document: &Document,
    resources: &Dictionary,
    content: &[u8],
) -> BTreeSet<Vec<u8>> {
    let mut names = BTreeSet::new();
    let _ = each_instruction(document, resources, content, |word, at| {
        let stated = if word == b"BI" {
            content.get(at.operator..at.end)
        } else {
            content.get(at.start..at.operator)
        };
        // not a repair: both places are the reader's own, in the content it read.
        let mut lexer = Lexer::new(stated.unwrap_or_default());
        while let Some(token) = lexer.next_token() {
            match token {
                Token::Name(name) => {
                    names.insert(name);
                }
                Token::Keyword(b"ID") => break,
                _ => {}
            }
        }
        Ok(())
    });
    names
}

/// The parameters a shown string moves the pen by (§9.3, §9.4.4).
#[derive(Debug, Clone)]
struct TextState {
    /// The font's name in the resources and its size; `None` where the stream did not state it.
    font: Option<(Vec<u8>, f64)>,
    character: f64,
    word: f64,
    /// `Tz` over 100.
    scale: f64,
    mode: i64,
}

/// One open marked-content sequence.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four questions of one sequence, each answered apart from the others"
)]
struct Sequence {
    /// Whether it hides what it encloses, or opened inside one that does: it is not written.
    hidden: bool,
    /// Where its opening stands in what is written.
    opening: (usize, usize),
    /// Its tag.
    tag: Name,
    mcid: Option<i64>,
    /// Whether its list says something that stands for all it shows.
    describes: bool,
    /// Whether a mark inside it went, and whether one stayed.
    cut: bool,
    marks: bool,
}

/// Font and colours set inside a hidden section and not used by anything yet.
#[derive(Debug, Clone, Default)]
struct Waiting {
    font: Vec<u8>,
    fill: Vec<u8>,
    stroke: Vec<u8>,
}

/// A graphics state saved by `q`.
#[derive(Debug)]
struct Saved {
    text: TextState,
    /// What was written before a `q` inside a hidden section, and what waited then. A pair that both
    /// stand inside sets nothing for anybody, so it goes with all it holds.
    hidden: Option<(usize, Waiting)>,
}

/// Writes one stream again.
pub(super) struct Writer<'a> {
    pub(super) document: &'a Document,
    pub(super) resources: &'a Dictionary,
    pub(super) hidden: &'a Hidden,
    /// Whether the `XObject` of that name has marks of its own taken out.
    pub(super) shorter: &'a dyn Fn(&Object) -> bool,
}

impl Writer<'_> {
    /// `content` without its hidden marks.
    ///
    /// # Errors
    ///
    /// Why it cannot be written so that what is visible stays where it is.
    pub(super) fn write(&self, content: &[u8]) -> Result<Written, String> {
        let mut run = Run {
            writer: self,
            content,
            out: Vec::with_capacity(content.len()),
            edits: Vec::new(),
            text: TextState {
                font: None,
                character: 0.0,
                word: 0.0,
                scale: 1.0,
                mode: 0,
            },
            saved: Vec::new(),
            sequences: Vec::new(),
            waiting: Waiting::default(),
            path: None,
            clips: false,
            owed: 0.0,
            fonts: BTreeMap::new(),
            written: Written::default(),
        };
        each_instruction(self.document, self.resources, content, |word, at| {
            run.instruction(word, at)
        })?;
        while !run.sequences.is_empty() {
            run.closes();
        }
        Ok(run.finished())
    }
}

/// The writing of one stream.
struct Run<'a> {
    writer: &'a Writer<'a>,
    content: &'a [u8],
    out: Vec<u8>,
    /// Stretches of [`Self::out`] to be other bytes, found out later than they were written.
    edits: Vec<((usize, usize), Vec<u8>)>,
    text: TextState,
    saved: Vec<Saved>,
    sequences: Vec<Sequence>,
    waiting: Waiting,
    /// Where the path being constructed begins in [`Self::out`].
    path: Option<usize>,
    clips: bool,
    /// How far hidden strings moved the pen along the line, in unscaled text space.
    owed: f64,
    /// The fonts of the hidden strings met, by their names in the resources; `None` for one that says no
    /// distance along a line.
    fonts: BTreeMap<Vec<u8>, Option<LoadedFont>>,
    written: Written,
}

impl Run<'_> {
    fn is_hidden(&self) -> bool {
        self.sequences.last().is_some_and(|open| open.hidden)
    }

    fn operands(&self, at: At) -> Vec<Object> {
        // not a repair: both places are the reader's own, in the content it read.
        let stated = self.content.get(at.start..at.operator).unwrap_or_default();
        let mut parser = Parser::new(stated);
        let mut operands = Vec::new();
        while parser.position() < stated.len() {
            let Ok(object) = parser.parse_object() else {
                break;
            };
            operands.push(object);
        }
        operands
    }

    /// The instruction as it stands.
    fn keep(&mut self, at: At) {
        // not a repair: both places are the reader's own, in the content it read.
        let stated = self.content.get(at.start..at.end).unwrap_or_default();
        self.out.extend_from_slice(stated);
        self.out.push(b'\n');
    }

    fn put(&mut self, words: &str) {
        self.out.extend_from_slice(words.as_bytes());
        self.out.push(b'\n');
    }

    /// A mark went.
    fn took(&mut self) {
        self.written.cut = true;
        for open in &mut self.sequences {
            open.cut = true;
        }
    }

    /// A mark stayed.
    fn marked(&mut self) {
        for open in &mut self.sequences {
            open.marks = true;
        }
    }

    /// Writes the font and the colours that wait, before something that may use them.
    fn settle(&mut self) {
        let Waiting { font, fill, stroke } = std::mem::take(&mut self.waiting);
        for stated in [font, fill, stroke] {
            self.out.extend_from_slice(&stated);
        }
    }

    fn instruction(&mut self, word: &[u8], at: At) -> Result<(), String> {
        match word {
            b"BMC" | b"BDC" => return self.opens(word, at),
            b"EMC" => {
                self.closes();
                return Ok(());
            }
            b"q" => return self.saves(at),
            b"Q" => {
                self.restores(at);
                return Ok(());
            }
            _ => {}
        }
        self.track(word, at);
        if self.is_hidden() {
            self.hidden(word, at)
        } else {
            self.visible(word, at)
        }
    }

    /// Follows what a string's distance is worked out from.
    fn track(&mut self, word: &[u8], at: At) {
        match word {
            b"BT" | b"Tm" | b"Td" | b"TD" | b"T*" | b"'" | b"\"" => self.owed = 0.0,
            _ => {}
        }
        if !matches!(word, b"Tf" | b"Tc" | b"Tw" | b"Tz" | b"Tr" | b"\"" | b"gs") {
            return;
        }
        let operands = self.operands(at);
        let number = |index: usize| operands.get(index).and_then(Object::as_number);
        // An operator without its operands sets nothing.
        match word {
            b"Tf" => {
                self.text.font = operands
                    .first()
                    .and_then(Object::as_name)
                    .zip(number(1))
                    .map(|(name, size)| (name.as_bytes().to_vec(), size));
            }
            b"Tc" => self.text.character = number(0).unwrap_or(self.text.character),
            b"Tw" => self.text.word = number(0).unwrap_or(self.text.word),
            b"Tz" => self.text.scale = number(0).map_or(self.text.scale, |scale| scale / 100.0),
            b"Tr" => {
                let mode = operands.first().and_then(Object::as_integral);
                self.text.mode = mode.unwrap_or(self.text.mode);
            }
            b"\"" => {
                self.text.word = number(0).unwrap_or(self.text.word);
                self.text.character = number(1).unwrap_or(self.text.character);
            }
            _ => {
                let state = operands
                    .first()
                    .map(|name| self.resource("ExtGState", name));
                if state
                    .and_then(|state| self.writer.document.resolve(&state).as_dict().cloned())
                    .is_some_and(|state| state.get("Font").is_some())
                {
                    self.text.font = None;
                }
            }
        }
    }

    fn resource(&self, category: &str, name: &Object) -> Object {
        let document = self.writer.document;
        let entries = document.get_key(self.writer.resources, category);
        name.as_name()
            .and_then(|name| entries.as_dict()?.get_by_name(name).cloned())
            .unwrap_or(Object::Null) // not a repair: a name nobody defines names nothing (§7.3.10).
    }

    fn visible(&mut self, word: &[u8], at: At) -> Result<(), String> {
        match word {
            b"Tf" => self.waiting.font.clear(),
            b"g" | b"rg" | b"k" | b"cs" => self.waiting.fill.clear(),
            b"G" | b"RG" | b"K" | b"CS" => self.waiting.stroke.clear(),
            b"BT" | b"ET" | b"MP" | b"DP" | b"Tm" | b"Td" | b"TD" | b"T*" | b"Tc" | b"Tw"
            | b"Tz" | b"TL" | b"Tr" | b"Ts" | b"w" | b"J" | b"j" | b"M" | b"d" | b"ri" | b"i"
            | b"cm" => {}
            b"l" | b"c" | b"v" | b"y" | b"h" | b"W" | b"W*" | b"n" | b"f" | b"F" | b"f*" | b"S"
            | b"s" | b"B" | b"B*" | b"b" | b"b*"
                if self.path.is_some() => {}
            _ => self.settle(),
        }
        match word {
            b"m" | b"l" | b"c" | b"v" | b"y" | b"h" | b"re" | b"W" | b"W*" => {
                self.path.get_or_insert(self.out.len());
            }
            b"f" | b"F" | b"f*" | b"S" | b"s" | b"B" | b"B*" | b"b" | b"b*" => {
                self.path = None;
                self.marked();
            }
            b"n" => self.path = None,
            b"Do" => {
                let operands = self.operands(at);
                let stated = operands.first().map(|name| self.resource("XObject", name));
                if let Some(stated) = stated {
                    if self.writer.hidden.object(self.writer.document, &stated) {
                        self.took();
                        return Ok(());
                    }
                    if (self.writer.shorter)(&stated) {
                        self.took();
                    }
                }
                self.marked();
            }
            b"sh" | b"BI" => self.marked(),
            b"Tj" | b"TJ" | b"'" | b"\"" => {
                if self.owed != 0.0 {
                    self.moves_the_pen()?;
                }
                self.marked();
            }
            _ => {}
        }
        self.keep(at);
        Ok(())
    }

    /// States in one `TJ` how far the hidden strings before this one moved the pen.
    fn moves_the_pen(&mut self) -> Result<(), String> {
        let size = self.text.font.as_ref().map(|(_, size)| *size);
        let per_unit = size.ok_or_else(unread)? * self.text.scale;
        let adjustment = -1000.0 * std::mem::take(&mut self.owed) / per_unit;
        if !adjustment.is_finite() {
            return Err(unread());
        }
        self.put(&format!("[{adjustment:.4}] TJ"));
        Ok(())
    }

    fn hidden(&mut self, word: &[u8], at: At) -> Result<(), String> {
        let mut stated = |to: fn(&mut Waiting) -> &mut Vec<u8>, anew: bool| {
            let waits = to(&mut self.waiting);
            if anew {
                waits.clear();
            }
            // not a repair: both places are the reader's own, in the content it read.
            waits.extend_from_slice(self.content.get(at.start..at.end).unwrap_or_default());
            waits.push(b'\n');
        };
        match word {
            b"Tf" => stated(|waits| &mut waits.font, true),
            b"g" | b"rg" | b"k" | b"cs" => stated(|waits| &mut waits.fill, true),
            b"sc" | b"scn" => stated(|waits| &mut waits.fill, false),
            b"G" | b"RG" | b"K" | b"CS" => stated(|waits| &mut waits.stroke, true),
            b"SC" | b"SCN" => stated(|waits| &mut waits.stroke, false),
            b"m" | b"l" | b"c" | b"v" | b"y" | b"h" | b"re" | b"W" | b"W*" => {
                self.path.get_or_insert(self.out.len());
                self.clips |= word.first() == Some(&b'W');
                self.keep(at);
            }
            b"f" | b"F" | b"f*" | b"S" | b"s" | b"B" | b"B*" | b"b" | b"b*" | b"n" => {
                let begun = self.path.take();
                if std::mem::take(&mut self.clips) {
                    self.put("n");
                } else if let Some(begun) = begun {
                    self.out.truncate(begun);
                }
                if word != b"n" {
                    self.took();
                }
            }
            b"Do" | b"sh" | b"BI" => self.took(),
            b"MP" | b"DP" => {}
            b"Tj" | b"TJ" | b"'" | b"\"" => self.string_goes(word, at)?,
            _ => self.keep(at),
        }
        Ok(())
    }

    /// A hidden string: its codes go, and what else its operator does stays.
    fn string_goes(&mut self, word: &[u8], at: At) -> Result<(), String> {
        let operands = self.operands(at);
        if self.text.mode >= 4 {
            return Err("hidden words cut the shape of what is shown after them".to_owned());
        }
        if word == b"\"" {
            self.put(&format!("{} Tw {} Tc", self.text.word, self.text.character));
        }
        if matches!(word, b"'" | b"\"") {
            self.put("T*");
        }
        self.owed += self.distance(operands.last());
        self.took();
        Ok(())
    }

    /// How far showing `shown` moves the pen, by §9.4.4's equation; not a number where the font does
    /// not say, which is refused only where something is shown after it on its line.
    fn distance(&mut self, shown: Option<&Object>) -> f64 {
        let Some((name, size)) = self.text.font.clone() else {
            return f64::NAN;
        };
        if !self.fonts.contains_key(&name) {
            let document = self.writer.document;
            let named = Object::Name(Name::new(name.as_slice()));
            let font = document
                .resolve(&self.resource("Font", &named))
                .as_dict()
                .and_then(|font| LoadedFont::load(document, font, "hidden").ok())
                .filter(|font| !font.is_vertical());
            self.fonts.insert(name.clone(), font);
        }
        let Some(Some(font)) = self.fonts.get(&name) else {
            return f64::NAN;
        };
        let parts: &[Object] = match shown {
            Some(Object::Array(parts)) => parts,
            Some(one) => std::slice::from_ref(one),
            None => &[],
        };
        let mut distance = 0.0;
        for part in parts {
            if let Some(string) = part.as_string() {
                for code in font.decode(string) {
                    let word = if code.takes_word_spacing() {
                        self.text.word
                    } else {
                        0.0
                    };
                    distance += f64::from(font.advance(code)) * size + self.text.character + word;
                }
            } else if let Some(adjustment) = part.as_number() {
                distance -= adjustment / 1000.0 * size;
            }
        }
        distance * self.text.scale
    }

    fn saves(&mut self, at: At) -> Result<(), String> {
        if self.saved.len() >= MAX_OPEN {
            return Err(unread());
        }
        let hidden = self
            .is_hidden()
            .then(|| (self.out.len(), self.waiting.clone()));
        self.settle();
        self.saved.push(Saved {
            text: self.text.clone(),
            hidden,
        });
        self.keep(at);
        Ok(())
    }

    fn restores(&mut self, at: At) {
        let inside = self.is_hidden();
        if let Some(saved) = self.saved.pop() {
            self.text = saved.text;
            if let Some((before, waited)) = saved.hidden.filter(|_| inside) {
                self.out.truncate(before);
                self.waiting = waited;
                self.path = None;
                self.clips = false;
                return;
            }
        }
        self.waiting = Waiting::default();
        self.keep(at);
    }

    fn opens(&mut self, word: &[u8], at: At) -> Result<(), String> {
        if self.sequences.len() >= MAX_OPEN {
            return Err(unread());
        }
        let operands = self.operands(at);
        let tag = operands.first().and_then(Object::as_name).cloned();
        // not a repair: a sequence without a tag is of no kind (§14.6.1).
        let tag = tag.unwrap_or_else(|| Name::new(&b""[..]));
        let list = operands.get(1).filter(|_| word == b"BDC").map(|list| {
            if list.as_name().is_some() {
                self.resource("Properties", list)
            } else {
                list.clone()
            }
        });
        let document = self.writer.document;
        let hides = tag == "OC"
            && list
                .as_ref()
                .is_some_and(|list| self.writer.hidden.hides(document, list));
        let list = list.map(|list| document.resolve(&list));
        let list = list.as_ref().and_then(Object::as_dict);
        let hidden = hides || self.is_hidden();
        let begun = self.out.len();
        if !hidden {
            self.keep(at);
        }
        self.sequences.push(Sequence {
            hidden,
            opening: (begun, self.out.len()),
            tag,
            mcid: list.and_then(|list| document.get_key(list, "MCID").as_integer()),
            describes: list
                .is_some_and(|list| DESCRIBING.iter().any(|key| list.get(key).is_some())),
            cut: false,
            marks: false,
        });
        Ok(())
    }

    fn closes(&mut self) {
        let Some(open) = self.sequences.pop() else {
            return;
        };
        let goes = open.hidden || (open.cut && !open.marks);
        if let Some(mcid) = open.mcid {
            if goes {
                self.written.whole.insert(mcid);
            } else if open.cut {
                self.written.partly.insert(mcid);
            }
        }
        if open.hidden {
            self.written.cut = true;
            return;
        }
        if goes {
            self.edits.push((open.opening, Vec::new()));
            return;
        }
        if open.cut && open.describes {
            let mut tag = String::new();
            for byte in open.tag.as_bytes() {
                use std::fmt::Write as _;
                let _ = if byte.is_ascii_alphanumeric() {
                    write!(tag, "{}", char::from(*byte))
                } else {
                    write!(tag, "#{byte:02X}")
                };
            }
            let opening = match open.mcid {
                Some(mcid) => format!("/{tag} << /MCID {mcid} >> BDC\n"),
                None => format!("/{tag} BMC\n"),
            };
            self.edits.push((open.opening, opening.into_bytes()));
        }
        self.put("EMC");
    }

    fn finished(mut self) -> Written {
        if !self.written.cut {
            return self.written;
        }
        self.edits.sort_by_key(|((begin, _), _)| *begin);
        let mut content = Vec::with_capacity(self.out.len());
        let mut from = 0;
        for ((begin, end), instead) in &self.edits {
            // not a repair: each stretch is one this writer wrote, in its order.
            content.extend_from_slice(self.out.get(from..*begin).unwrap_or_default());
            content.extend_from_slice(instead);
            from = *end;
        }
        // not a repair: as above.
        content.extend_from_slice(self.out.get(from..).unwrap_or_default());
        self.written.content = Some(content);
        self.written
    }
}

/// What is said of content whose text cannot be followed.
fn unread() -> String {
    "the place of the words after a hidden part cannot be worked out".to_owned()
}
