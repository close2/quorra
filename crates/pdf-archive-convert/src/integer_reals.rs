//! ISO 19005-2 section 6.1.13, for the integers written inside a content stream: an operand past
//! the part's integer bound written as the real of the same value, its digits followed by a
//! period (ADR 3533).
//!
//! # Why this is not editing the producer's page
//!
//! ISO 32000-2 §7.3.3 makes both of its numeric forms the same kind of thing — "Integer objects
//! represent mathematical integers. Real objects represent mathematical real numbers" — and spells
//! the real form as digits with "a leading, trailing, or embedded PERIOD". So
//! `2366454844678207931159090160467968.` is the number `2366454844678207931159090160467968` names,
//! and a period written after the last digit is a change of form and not of value. The same
//! paragraph admits the change where the operand is a number:
//!
//! > Wherever a real number is expected, an integer may be used instead.
//!
//! Section 6.1.13 bounds the two forms differently, and a value between the integer bound and the
//! real bound is one the part admits in the second form only. Nothing a reader computes changes:
//! no operator is added, removed or respelled, no operand moves, and every byte of the stream that
//! is not one of those periods is the producer's. `doc/pdf-a-conversion-limits.md` section 5.2 is
//! where the fence names it beside `A50`'s spellings, `A978`'s `/I` and ADR 1176's digit.
//!
//! # Where it is written, and where it is not
//!
//! Only as a **direct operand of an operator whose operands are numbers** ([`NUMERIC_OPERATORS`]):
//! the path, matrix, text-position, colour and line-width operators of §8.2's Table 50. An
//! operator that expects an *integer* — `J`, `j`, `Tr` — would be handed a real where §7.3.3 says
//! "\[a] real number shall not be present when an integer is expected", and an integer inside an
//! array or a dictionary is a value whose type this walk does not know. Two arrays are known: `d`'s
//! dash lengths (§8.4.3.6) and `TJ`'s adjustments (§9.4.3) are numbers, and one past the bound there
//! is written the same way ([`ARRAYS_OF_NUMBERS`]).
//!
//! # A part that states no bound
//!
//! ISO 19005-4 has no implementation-limits subclause, and an integer too wide for 64 bits still needs a
//! repair there, which section 5.1 does not admit. The same write answers it, asked of those
//! integers alone ([`Bound::TheReaders`], ADR 11612).
//!
//! # The other values of the row
//!
//! A string a text-showing operator shows is written as the elements of a `TJ` array, whose strings
//! §9.4.3 shows one after another as if they were one: nothing is lost and nothing moves
//! ([`Showing`]). A name past its bound has the spelling the whole file has for it, and a number no form
//! of which the part admits is written as the nearest one, each at the loss of `super::limits` (ADR
//! 10628). What is left — an integer where a real may not stand, a long string in a property list or
//! under an encoding whose codes this walk cannot count — keeps the row's refusal for the whole
//! document. A requirement half answered is a requirement refused.

use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::survey::Survey;
use pdf_model::Pages;
use pdf_syntax::object::{Dictionary, Object, ObjectId};
use pdf_syntax::{Document, Lexer, Token};

use super::content_edits::{ContentEdits, Edit, applied};
use super::decision::Because;
use super::hexadecimal;
use super::limits::Limits;

/// The requirement this answers.
pub(super) const ROW: &str = "implementation-limits/values-written-in-content-streams";

/// The same subclause's row for the integers of the file's objects, which the reader's log also
/// fails where a content stream states an integer too wide for 64 bits (`pdf_archive::repairs`).
pub(super) const INTEGER_VALUES: &str = "implementation-limits/integer-values";

/// The class of the reader's log that names such an integer (`pdf_syntax::repair`).
const LOGGED_WIDE_INTEGER: &str = "syntax/integer-past-i64";

/// The magnitude past which an integer the reader lexed is a real: `i64`'s, so that a page
/// dictionary stating one is told from a page whose content stream did.
const PAST_I64: f64 = 9_223_372_036_854_775_807.0;

/// ISO 19005-2 section 6.1.13's largest integer.
const LARGEST_INTEGER: i128 = 2_147_483_647;
/// ISO 19005-2 section 6.1.13's smallest integer.
const SMALLEST_INTEGER: i128 = -2_147_483_648;
/// ISO 19005-2 section 6.1.13's largest real magnitude.
const LARGEST_REAL: f64 = super::limits::LARGEST_REAL;
/// ISO 19005-2 section 6.1.13's smallest non-zero real magnitude.
const SMALLEST_REAL: f64 = super::limits::SMALLEST_REAL;
/// ISO 19005-2 section 6.1.13's longest string, in bytes.
const LONGEST_STRING: usize = super::limits::LONGEST_STRING;
/// ISO 19005-2 section 6.1.13's longest name, in bytes.
const LONGEST_NAME: usize = super::limits::LONGEST_NAME;

/// The operators of ISO 32000-2 §8.2's Table 50 every one of whose direct operands is a number,
/// so that a real stands wherever an integer does (§7.3.3). `d`'s array is not a direct operand,
/// and `Tf`'s and `scn`'s names are not integers, so neither keeps an operand from this list.
const NUMERIC_OPERATORS: &[&[u8]] = &[
    b"m", b"l", b"c", b"v", b"y", b"re", b"cm", b"w", b"M", b"d", b"i", b"Td", b"TD", b"Tm", b"Tc",
    b"Tw", b"Tz", b"TL", b"Ts", b"Tf", b"d0", b"d1", b"g", b"G", b"rg", b"RG", b"k", b"K", b"sc",
    b"SC", b"scn", b"SCN",
];

/// The operators whose array holds numbers that need not be integers: the lengths of a dash pattern
/// (§8.4.3.6) and the adjustments between the strings of a `TJ` (§9.4.3's Table 107).
const ARRAYS_OF_NUMBERS: &[&[u8]] = &[b"d", b"TJ"];

/// Why a stream whose bytes cannot be written back is not restated.
const STREAM_WILL_NOT_RE_ENCODE: &str = "a content stream stating an integer past ISO 19005-2 \
     section 6.1.13's bound cannot be written back: it will not re-encode, or its /DecodeParms \
     names another object that discarding the parameters would orphan";

/// Which values a walk is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Bound {
    /// Every value past one of section 6.1.13's bounds, for the row that states them.
    TheParts,
    /// The integers too wide for 64 bits alone, for ISO 19005 section 5.1, at a part that states no
    /// bound of its own: each needs the repair the reader's log names (ADR 11612).
    TheReaders,
}

/// What the walk of every content stream found, before the photographs are known.
#[derive(Debug, Default)]
pub(super) struct Walked {
    /// What is written in each stream stating a value past a bound.
    answered: BTreeMap<ObjectId, Answers>,
    /// The streams stating a value past one of the row's bounds that nothing here answers.
    unanswered: BTreeSet<ObjectId>,
    /// Whether the row failed, and not only a name of the file's objects is written anew.
    row_failed: bool,
}

/// The content streams written with each integer past the bound as the real of its value.
#[derive(Debug, Default)]
pub(super) struct Restated {
    /// The stream each object is to carry.
    pub(super) at: BTreeMap<ObjectId, Object>,
    /// How many values of each kind were written, over every stream of `at`.
    counted: Counted,
    /// The numbers written as the nearest one, each with the stream it stands in, as far as
    /// [`super::limits::MOST_NAMED`].
    clamped: Vec<String>,
    /// The pages whose content this answers — one of their streams is in `at`, or a photograph
    /// took their content off — and whose own dictionary states no value the reader could have
    /// lexed from an integer too wide for 64 bits.
    pages: BTreeSet<ObjectId>,
}

impl Restated {
    /// How many integers were written as reals, over every stream.
    pub(super) const fn integers(&self) -> usize {
        self.counted.periods
    }

    /// How many values of each kind were written, over every stream.
    pub(super) const fn counted(&self) -> Counted {
        self.counted
    }

    /// What was written in content streams past the periods, for the report.
    pub(super) fn said(&self) -> Vec<String> {
        let mut out = self.counted.said();
        out.extend(self.clamped_said());
        out
    }

    /// The numbers written as the nearest one the part admits, what each was and where, for the report and the
    /// file's history: a number of a page changed is said in the file itself.
    pub(super) fn clamped_said(&self) -> Option<String> {
        let count = self.counted.clamped;
        (count > 0).then(|| {
            let more = match count.saturating_sub(self.clamped.len()) {
                0 => String::new(),
                more => format!("; and {more} more"),
            };
            format!(
                "{count} numbers of content streams written as the nearest one this part admits: {}{more}",
                self.clamped.join("; ")
            )
        })
    }

    /// Whether the photographs answer the row alone: every stream stating a value past a bound
    /// was on a photographed page, and none is left to write.
    pub(super) fn only_on_photographed_pages(&self) -> bool {
        self.at.is_empty()
    }

    /// Whether every place [`INTEGER_VALUES`] failed at is the reader's log of an integer too
    /// wide for 64 bits, read at a page whose content this answers.
    ///
    /// The log names the page whose content the lexer was reading, so the row that bounds the
    /// file's *objects* fails where only the page's content stream stated the integer. Where the
    /// page's own dictionary states nothing the lexer could have read from such an integer, the
    /// place is the content stream's and the content's answer is the row's; anywhere else the
    /// row keeps its refusal (`doc/adr/3533`).
    pub(super) fn answers_the_log(&self, judgement: &pdf_archive::Judgement) -> bool {
        let pdf_archive::Outcome::Failed { places, total } = &judgement.outcome else {
            return false;
        };
        judgement.id == INTEGER_VALUES
            && *total == places.len()
            && !places.is_empty()
            && places.iter().all(|finding| {
                finding.what.starts_with(LOGGED_WIDE_INTEGER)
                    && finding
                        .place
                        .object
                        .is_some_and(|id| self.pages.contains(&id))
            })
    }
}

/// How many values of each kind were written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Counted {
    /// Integers written as the real of their value.
    pub(super) periods: usize,
    /// Names written in the file's new spelling of them.
    pub(super) names: usize,
    /// Numbers written as the nearest one the part admits.
    pub(super) clamped: usize,
    /// Strings written as several of a `TJ` array.
    pub(super) strings: usize,
}

impl Counted {
    /// Whether anything but the periods was written, which is `super::limits`' to answer for.
    pub(super) const fn past_the_periods(self) -> bool {
        self.names > 0 || self.clamped > 0 || self.strings > 0
    }

    /// The names and the strings written in content streams, for the report.
    fn said(self) -> Vec<String> {
        [
            (
                self.names,
                "names written with that spelling in content streams",
            ),
            (
                self.strings,
                "strings of content streams shown as several of one TJ array, which draws the same",
            ),
        ]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, what)| format!("{count} {what}"))
        .collect()
    }

    /// Both counts together.
    const fn and(self, other: Self) -> Self {
        Self {
            periods: self.periods.saturating_add(other.periods),
            names: self.names.saturating_add(other.names),
            clamped: self.clamped.saturating_add(other.clamped),
            strings: self.strings.saturating_add(other.strings),
        }
    }
}

/// What is written in one stream.
#[derive(Debug, Default, PartialEq, Eq)]
struct Answers {
    /// The edits, in stream order.
    edits: Vec<Edit>,
    /// What they are.
    counted: Counted,
    /// The first numbers written as the nearest one, each with what it was.
    clamped: Vec<String>,
}

/// What one stream's walk found.
#[derive(Debug, PartialEq, Eq)]
enum Found {
    /// Every value past a bound has an answer.
    Answered(Answers),
    /// A value past one of the row's bounds has none: a real or a name past its own where
    /// `super::limits` does not write it, a string past its own outside [`Showing`], a string the stream
    /// ends inside, an integer inside an array or a dictionary, an operand of an operator outside
    /// [`NUMERIC_OPERATORS`] or of none, or an integer past the real bound as well.
    Unanswered,
}

/// Walks every content stream the page tree and the survey reach, each read as `edits` leaves it,
/// for the values the row bounds.
///
/// # Errors
///
/// `refused`, the row's sentence, where no survey was made.
pub(super) fn walk(
    document: &Document,
    survey: Option<&Survey>,
    edits: &ContentEdits,
    (bound, limits): (Bound, Option<&Limits>),
    refused: Because,
) -> Result<Walked, Because> {
    let survey = survey.ok_or(refused)?;
    let pages = Pages::new(document);
    // The streams some page's `/Contents` array continues past: §7.7.3.3 reads the array as one
    // stream, so a string one of these ends inside may run on into the next.
    let mut continued = BTreeSet::new();
    for page in pages.every().into_iter().flatten() {
        let contents = hexadecimal::contents_of(document, &page.dict);
        if let Some((_, before)) = contents.split_last() {
            continued.extend(before.iter().copied());
        }
    }
    let mut out = Walked {
        row_failed: true,
        ..Walked::default()
    };
    for (id, resources) in hexadecimal::streams(document, &pages, Some(survey)) {
        let object = edits.stream(document, id);
        let Some(stream) = object.as_stream() else {
            continue;
        };
        let Some(data) = document.decoded_stream_data(stream) else {
            continue;
        };
        let continued = continued.contains(&id);
        match values_past_a_bound(document, &data, &resources, continued, (bound, limits)) {
            Found::Unanswered => {
                out.unanswered.insert(id);
            }
            Found::Answered(answers) if answers.edits.is_empty() => {}
            Found::Answered(answers) => {
                out.answered.insert(id, answers);
            }
        }
    }
    // An icon follows the names of its resources, and a value past a bound in one that no page shows was never
    // the row's to refuse.
    if let Some(limits) = limits.filter(|limits| limits.renames()) {
        for (id, resources) in hexadecimal::icons(document, &pages) {
            let object = edits.stream(document, id);
            let data = object
                .as_stream()
                .and_then(|stream| document.decoded_stream_data(stream));
            if let Some(data) = data
                && !out.answered.contains_key(&id)
                && !out.unanswered.contains(&id)
                && let Found::Answered(answers) =
                    values_past_a_bound(document, &data, &resources, false, (bound, Some(limits)))
                && !answers.edits.is_empty()
            {
                out.answered.insert(id, answers);
            }
        }
    }
    Ok(out)
}

impl Walked {
    /// Whether the row this answers failed. Where it did not, no stream has to state a value past a bound.
    pub(super) const fn asked_for(mut self, row_failed: bool) -> Self {
        self.row_failed = row_failed;
        self
    }

    /// The streams stating a value past one of the row's bounds that nothing here answers, which only
    /// a photograph of every page drawing them takes out of the output (`super::fenced`).
    pub(super) const fn unanswered(&self) -> &BTreeSet<ObjectId> {
        &self.unanswered
    }

    /// Writes every value the walk answered, leaving out every stream of
    /// `taken_off` — the streams a photograph of each page of `photographed` takes off its page
    /// (`super::hexadecimal::taken_off_by`), whose values the output no longer states. `edits` is
    /// what [`walk`] read, so that the offsets hold.
    ///
    /// # Errors
    ///
    /// `refused`, the row's sentence, where a stream left on its page states a value
    /// [`Found::Unanswered`] names, or where no stream states a value past a bound at all; the
    /// sentence above where a stream cannot be written.
    pub(super) fn settle(
        self,
        document: &Document,
        (taken_off, photographed): (&BTreeSet<ObjectId>, &BTreeSet<ObjectId>),
        edits: &ContentEdits,
        refused: Because,
    ) -> Result<Restated, Because> {
        if self.unanswered.iter().any(|id| !taken_off.contains(id)) {
            return Err(refused);
        }
        let answered_by_photographs = self
            .unanswered
            .iter()
            .chain(self.answered.keys())
            .any(|id| taken_off.contains(id));
        let mut out = Restated::default();
        let mut clamped: Vec<(ObjectId, Vec<String>)> = Vec::new();
        for (id, answers) in self.answered {
            if taken_off.contains(&id) {
                continue;
            }
            let object = edits.stream(document, id);
            let data = object.as_stream().and_then(|stream| {
                document
                    .decoded_stream_data(stream)
                    .map(|data| (stream, data))
            });
            let Some((stream, data)) = data else {
                return Err(refused);
            };
            let written = applied(&data, &answers.edits);
            let replacement = hexadecimal::repaired(stream, &written)
                .ok_or(Because::NotBuiltYet(STREAM_WILL_NOT_RE_ENCODE))?;
            out.counted = out.counted.and(answers.counted);
            if !answers.clamped.is_empty() {
                clamped.push((id, answers.clamped));
            }
            out.at.insert(id, replacement);
        }
        if self.row_failed && out.at.is_empty() && !answered_by_photographs {
            return Err(refused);
        }
        let mut on_page: BTreeMap<ObjectId, usize> = BTreeMap::new();
        for (index, page) in Pages::new(document).every().into_iter().enumerate() {
            let Some(page) = page else {
                continue;
            };
            if !clamped.is_empty() {
                for stream in hexadecimal::contents_of(document, &page.dict) {
                    on_page.entry(stream).or_insert(index.saturating_add(1));
                }
            }
            let Some(id) = page.id else {
                continue;
            };
            let answered = photographed.contains(&id)
                || hexadecimal::contents_of(document, &page.dict)
                    .iter()
                    .any(|stream| out.at.contains_key(stream));
            if answered
                && !page
                    .dict
                    .iter()
                    .any(|(_, value)| states_a_wide_value(value, 1))
            {
                out.pages.insert(id);
            }
        }
        out.clamped = clamped
            .into_iter()
            .flat_map(|(id, numbers)| {
                let place = on_page
                    .get(&id)
                    .map_or_else(String::new, |page| format!(" of page {page}"));
                numbers.into_iter().map(move |number| {
                    format!(
                        "{number}, in the content stream {} {} R{place}",
                        id.number, id.generation
                    )
                })
            })
            .take(super::limits::MOST_NAMED)
            .collect();
        Ok(out)
    }
}

/// How deep [`states_a_wide_value`] reads a direct value before it says yes.
const MOST_DEPTH: usize = 16;

/// Whether `value`, read through its direct arrays and dictionaries, holds a real as large as an
/// integer too wide for 64 bits — the value the lexer reads such an integer as.
fn states_a_wide_value(value: &Object, depth: usize) -> bool {
    if depth > MOST_DEPTH {
        return true;
    }
    match value {
        Object::Real(number) => number.abs() >= PAST_I64,
        Object::Array(items) => items
            .iter()
            .any(|item| states_a_wide_value(item, depth.saturating_add(1))),
        Object::Dictionary(dict) => dict
            .iter()
            .any(|(_, item)| states_a_wide_value(item, depth.saturating_add(1))),
        _ => false,
    }
}

/// How the strings of a font are cut where one is longer than the part admits.
///
/// ISO 32000-2 §9.4.3 has `TJ` "Show one or more text strings", with nothing between two that stand
/// side by side, so a string is the same as its parts in an array as long as no code is cut in two. The
/// codes of a simple font are a byte each and those of `Identity-H` and `Identity-V` two (§9.7.5.2);
/// every other encoding may mix lengths, and its strings are left alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Showing {
    /// Every code is one byte or two.
    Even,
    /// The codes' lengths are not known here.
    Unknown,
}

impl Showing {
    /// The font the resource name `font` selects.
    fn of(document: &Document, resources: &Dictionary, font: &[u8]) -> Self {
        let Object::Dictionary(fonts) = document.get_key(resources, "Font") else {
            return Self::Unknown;
        };
        let font = fonts
            .get_bytes(font)
            .map_or(Object::Null, |font| document.resolve(font));
        let Some(font) = font.as_dict() else {
            return Self::Unknown;
        };
        let subtype = document.get_key(font, "Subtype");
        match subtype.as_name().map(pdf_syntax::object::Name::as_bytes) {
            Some(b"Type0") => match document.get_key(font, "Encoding") {
                Object::Name(name) if matches!(name.as_bytes(), b"Identity-H" | b"Identity-V") => {
                    Self::Even
                }
                _ => Self::Unknown,
            },
            Some(_) => Self::Even,
            None => Self::Unknown,
        }
    }
}

/// The parts of `string`, each within the bound and of an even length but the last, as §7.3.4.3 has them
/// written.
fn parts(string: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(string.len().saturating_mul(2).saturating_add(8));
    for part in string.chunks(LONGEST_STRING.saturating_sub(1)) {
        out.push(b'<');
        for byte in part {
            for digit in [byte >> 4, byte & 0xF] {
                out.push(char::from_digit(u32::from(digit), 16).map_or(b'0', |digit| digit as u8));
            }
        }
        out.push(b'>');
    }
    out
}

/// The walk of one stream for [`values_past_a_bound`].
struct Reading<'a> {
    /// The document, for the fonts the stream selects.
    document: &'a Document,
    /// The stream's resources.
    resources: &'a Dictionary,
    /// Which values are asked for.
    bound: Bound,
    /// The new spellings and whether a number may be clamped.
    limits: Option<&'a Limits>,
    /// What is written so far.
    answers: Answers,
    /// The offsets just past each integer that waits for the operator it is an operand of.
    pending: Vec<usize>,
    /// The offsets just past each integer that waits for the operator its array is an operand of.
    in_an_array: Vec<usize>,
    /// The long strings that wait for their operator, with where each stands.
    strings: Vec<(usize, usize, Vec<u8>)>,
    /// The last name read, which `Tf` takes for a font.
    named: Vec<u8>,
    /// How the current font's strings are cut, and what `q` put aside.
    showing: (Showing, Vec<Showing>),
}

impl Reading<'_> {
    /// Takes an edit and the kind it is counted as.
    fn write(&mut self, start: usize, end: usize, with: Vec<u8>, counted: Counted) {
        self.answers.edits.push(Edit { start, end, with });
        self.answers.counted = self.answers.counted.and(counted);
    }

    /// The operator at `start..end`, outside every array and dictionary; `None` where an operand that
    /// waits for it has no answer under it.
    fn operator(&mut self, operator: &[u8], start: usize, end: usize) -> Option<()> {
        if !self.pending.is_empty() || !self.in_an_array.is_empty() {
            if (!self.pending.is_empty() && !NUMERIC_OPERATORS.contains(&operator))
                || (!self.in_an_array.is_empty() && !ARRAYS_OF_NUMBERS.contains(&operator))
            {
                return None;
            }
            let mut waiting = std::mem::take(&mut self.pending);
            waiting.append(&mut self.in_an_array);
            for at in waiting {
                self.write(
                    at,
                    at,
                    b".".to_vec(),
                    Counted {
                        periods: 1,
                        ..Counted::default()
                    },
                );
            }
        }
        for (from, to, string) in std::mem::take(&mut self.strings) {
            if self.showing.0 == Showing::Unknown {
                return None;
            }
            let one = Counted {
                strings: 1,
                ..Counted::default()
            };
            let mut with = parts(&string);
            if operator == b"TJ" {
                self.write(from, to, with, one);
                continue;
            }
            with.insert(0, b'[');
            with.push(b']');
            match operator {
                b"Tj" => {}
                // Table 107 gives `'` as `T*` and `Tj`.
                b"'" => {
                    with.splice(0..0, b"T* ".iter().copied());
                }
                _ => return None,
            }
            self.write(from, to, with, one);
            self.write(start, end, b"TJ".to_vec(), Counted::default());
        }
        match operator {
            b"Tf" => {
                self.showing.0 = Showing::of(self.document, self.resources, &self.named);
            }
            // Table 57's `/Font` may select another one.
            b"gs" => self.showing.0 = Showing::Unknown,
            b"q" => self.showing.1.push(self.showing.0),
            b"Q" => self.showing.0 = self.showing.1.pop().unwrap_or(Showing::Unknown),
            _ => {}
        }
        Some(())
    }

    /// The name `bytes` at `start..end`; `None` where it is past the bound and has no new spelling.
    fn name(&mut self, bytes: Vec<u8>, start: usize, end: usize) -> Option<()> {
        match self.limits.and_then(|limits| limits.content_name(&bytes)) {
            Some(new) => self.write(
                start,
                end,
                new,
                Counted {
                    names: 1,
                    ..Counted::default()
                },
            ),
            None if bytes.len() > LONGEST_NAME => return None,
            None => {}
        }
        self.named = bytes;
        Some(())
    }

    /// The number `value` at `start..end`, past every form the part admits; `None` where it stays.
    fn clamp(&mut self, value: f64, start: usize, end: usize) -> Option<()> {
        self.limits.filter(|limits| limits.clamps_content())?;
        let nearest = super::limits::within_the_reals(value)?;
        let mut with = pdf_syntax::write::real_number(nearest).ok()?.into_bytes();
        if nearest != 0.0 && !with.contains(&b'.') {
            with.push(b'.');
        }
        if self.answers.clamped.len() < super::limits::MOST_NAMED {
            self.answers.clamped.push(format!(
                "{} is {}",
                super::limits::spelled(&Object::Real(value)),
                super::limits::spelled(&Object::Real(nearest))
            ));
        }
        self.write(
            start,
            end,
            with,
            Counted {
                clamped: 1,
                ..Counted::default()
            },
        );
        Some(())
    }
}

/// The values past one of the row's bounds in one decoded content stream, as [`Found`] says.
///
/// **The lexer decides where a token ends**, as in `super::hexadecimal`: a run is an integer by
/// §7.3.3 where its bytes are a sign and digits, whichever of the two tokens the lexer returned it
/// as — one past `i64` comes back as the real nearest it (ADR 3393), and its spelling is still
/// §7.3.3's integer form.
fn values_past_a_bound(
    document: &Document,
    data: &[u8],
    resources: &Dictionary,
    continued: bool,
    (bound, limits): (Bound, Option<&Limits>),
) -> Found {
    let mut reading = Reading {
        document,
        resources,
        bound,
        limits,
        answers: Answers::default(),
        pending: Vec::new(),
        in_an_array: Vec::new(),
        strings: Vec::new(),
        named: Vec::new(),
        showing: (Showing::Unknown, Vec::new()),
    };
    match read(&mut reading, data, continued) {
        Some(())
            if reading.pending.is_empty()
                && reading.in_an_array.is_empty()
                && reading.strings.is_empty() =>
        {
            // An integer waits for its operator while a name after it is written at once.
            reading.answers.edits.sort_by_key(|edit| edit.start);
            Found::Answered(reading.answers)
        }
        _ => Found::Unanswered,
    }
}

/// Reads `data` to its end; `None` at the first value that has no answer.
fn read(reading: &mut Reading<'_>, data: &[u8], continued: bool) -> Option<()> {
    let mut lexer = Lexer::new(data);
    let mut depth = 0_usize;
    // Whether the outermost of the `depth` things open is an array.
    let mut array = false;
    // Whether the tokens are those of an inline image's dictionary, and where it began.
    let mut image: Option<usize> = None;
    loop {
        lexer.skip_whitespace();
        let start = lexer.position();
        let Some(token) = lexer.next_token() else {
            return Some(());
        };
        let end = lexer.position();
        match token {
            Token::Keyword(b"BI") if image.is_none() => {
                if !reading.pending.is_empty() || !reading.strings.is_empty() {
                    return None;
                }
                image = Some(end);
            }
            // §8.9.7's inline image data is not a program: what follows it is found by the reader
            // of such images, from where its dictionary began.
            Token::Keyword(b"ID") if image.is_some() => {
                let scan = pdf_model::inline_image::scan(
                    reading.document,
                    data,
                    image.take().unwrap_or(end),
                    reading.resources,
                    true,
                );
                lexer.seek(scan.resume.max(end));
            }
            // Its dictionary's values are integers where Table 91 expects them: none is an operand
            // here, and one past a bound there is not one this writes.
            Token::Integer(_) | Token::Real(_) | Token::Keyword(_) | Token::String(_)
                if image.is_some() => {}
            Token::Keyword(operator) if depth == 0 => reading.operator(operator, start, end)?,
            Token::Keyword(_) => {}
            Token::ArrayOpen | Token::DictOpen => {
                if depth == 0 {
                    array = matches!(token, Token::ArrayOpen);
                }
                depth = depth.saturating_add(1);
            }
            Token::ArrayClose | Token::DictClose => depth = depth.saturating_sub(1),
            Token::Integer(_) | Token::Real(_) => {
                let spelling = data.get(start..end).unwrap_or_default();
                if reading.bound == Bound::TheReaders {
                    if !is_past_64_bits(spelling) {
                        continue;
                    }
                    match depth {
                        0 => reading.pending.push(end),
                        1 if array => reading.in_an_array.push(end),
                        _ => return None,
                    }
                    continue;
                }
                match (spelled(spelling), token) {
                    (Some(Spelled::PastEither), Token::Real(value)) if depth == 0 => {
                        reading.clamp(value, start, end)?;
                    }
                    (Some(Spelled::PastEither), _) => return None,
                    (Some(Spelled::Restatable), _) if depth == 1 && array => {
                        reading.in_an_array.push(end);
                    }
                    (Some(Spelled::Restatable), _) if depth > 0 => return None,
                    (Some(Spelled::Restatable), _) => reading.pending.push(end),
                    // A real is past its bound as the lexer read it, `±f64::MAX` included
                    // (ADR 0733), and zero is no magnitude the lower bound speaks of.
                    (None, Token::Real(value))
                        if value.abs() > LARGEST_REAL
                            || (value != 0.0 && value.abs() < SMALLEST_REAL) =>
                    {
                        reading.clamp(value, start, end)?;
                    }
                    (Some(Spelled::Within) | None, _) => {}
                }
            }
            Token::String(_) | Token::Name(_) if reading.bound == Bound::TheReaders => {}
            Token::String(bytes) => {
                // A string the stream ends inside runs to the stream's last byte, and where the
                // page's `/Contents` goes on, §7.7.3.3's concatenation may continue it into the
                // next stream, past what this walk reads.
                if continued && end >= data.len() {
                    return None;
                }
                if bytes.len() > LONGEST_STRING {
                    reading.strings.push((start, end, bytes));
                }
            }
            Token::Name(bytes) => reading.name(bytes, start, end)?,
        }
    }
}

/// What one numeric token's spelling states against ISO 19005-2 section 6.1.13's bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spelled {
    /// §7.3.3's integer form, within the integer bound.
    Within,
    /// §7.3.3's integer form past the integer bound and within the real bound, which a period
    /// after the last digit answers.
    Restatable,
    /// §7.3.3's integer form past the real bound as well, which no period answers.
    PastEither,
}

/// Whether `spelling` is §7.3.3's integer form of a value no 64-bit integer holds, which the lexer
/// reads as the real nearest it and logs (ADR 3393).
fn is_past_64_bits(spelling: &[u8]) -> bool {
    let digits = spelling
        .strip_prefix(b"+")
        .or_else(|| spelling.strip_prefix(b"-"))
        .unwrap_or(spelling);
    !digits.is_empty()
        && digits.iter().all(u8::is_ascii_digit)
        && std::str::from_utf8(spelling).is_ok_and(|text| text.parse::<i64>().is_err())
}

/// What `spelling` states, where it is §7.3.3's integer form: a sign and digits. `None` for any
/// other spelling, which this module leaves alone.
fn spelled(spelling: &[u8]) -> Option<Spelled> {
    let digits = match spelling.first() {
        Some(b'+' | b'-') => spelling.get(1..)?,
        _ => spelling,
    };
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let text = std::str::from_utf8(spelling).ok()?;
    if text
        .parse::<i128>()
        .is_ok_and(|value| (SMALLEST_INTEGER..=LARGEST_INTEGER).contains(&value))
    {
        return Some(Spelled::Within);
    }
    // Past `i128` the parse fails, and the value is past the integer bound all the same; the
    // real nearest it is what the real bound is read against.
    let magnitude = text.parse::<f64>().ok()?.abs();
    Some(if magnitude <= LARGEST_REAL {
        Spelled::Restatable
    } else {
        Spelled::PastEither
    })
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    fn document() -> Document {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
        ];
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let at = out.len();
        let _ = write!(out, "xref\n0 3\n0000000000 65535 f \n");
        for offset in offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size 3 /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
        );
        Document::open(out.into_bytes()).expect("the fixture opens")
    }

    fn found(data: &[u8]) -> Found {
        values_past_a_bound(
            &document(),
            data,
            &Dictionary::new(),
            true,
            (Bound::TheParts, None),
        )
    }

    /// `475121`'s own shape: thirty-four digits as `m` and `l` operands, which §7.3.3 makes the
    /// integer form and section 6.1.13 bounds; the period after each is the only byte added.
    #[test]
    fn a_wide_path_operand_gains_a_period_and_no_other_byte_moves() {
        let data: &[u8] =
            b"q -2366213136885537460660416106463232 2366454844678207931159090160467968\n\
                            m 2147483647 -2147483648 l 0.5 1 l\nS Q";
        let Found::Answered(answers) = found(data) else {
            panic!("both wide operands are answered");
        };
        let periods: Vec<usize> = answers.edits.iter().map(|edit| edit.start).collect();
        assert_eq!(periods.len(), 2, "the bound itself is within the bound");
        let written = applied(data, &answers.edits);
        assert_eq!(written.len(), data.len().saturating_add(2));
        let without: Vec<u8> = written
            .iter()
            .enumerate()
            .filter(|(at, _)| {
                !periods
                    .iter()
                    .enumerate()
                    .any(|(n, p)| p.saturating_add(n) == *at)
            })
            .map(|(_, byte)| *byte)
            .collect();
        assert_eq!(
            without, data,
            "every byte but the periods is the producer's"
        );
        let text = String::from_utf8(written).expect("ASCII");
        assert!(text.contains(
            "-2366213136885537460660416106463232. 2366454844678207931159090160467968.\nm"
        ));
    }

    /// §7.3.3: "A real number shall not be present when an integer is expected" — so `Tr`'s
    /// operand, an array element and a dictionary value are left to the refusal.
    #[test]
    fn an_integer_operand_an_array_element_and_a_dictionary_value_are_not_written() {
        assert_eq!(found(b"3000000000 Tr"), Found::Unanswered);
        assert_eq!(found(b"[3000000000] /X sh"), Found::Unanswered);
        assert_eq!(found(b"<< /A [3000000000] >> 0 d"), Found::Unanswered);
        assert_eq!(
            found(b"/Span << /MCID 3000000000 >> BDC EMC"),
            Found::Unanswered
        );
        assert_eq!(
            found(b"0 0 m 3000000000"),
            Found::Unanswered,
            "an operand of no operator"
        );
    }

    /// A value past the real bound as well stays refused: the period would leave it past the bound.
    #[test]
    fn a_value_past_the_real_bound_too_is_not_written() {
        let forty = [b'9'; 40];
        let mut data = forty.to_vec();
        data.extend_from_slice(b" 0 m");
        assert_eq!(found(&data), Found::Unanswered);
        assert_eq!(
            spelled(b"340282366920938463463374607431768211456"),
            Some(Spelled::Restatable)
        );
    }

    #[test]
    fn only_the_integer_form_is_read() {
        assert_eq!(spelled(b"3000000000.5"), None);
        assert_eq!(spelled(b"1e40"), None);
        assert_eq!(spelled(b"+2147483648"), Some(Spelled::Restatable));
        assert_eq!(spelled(b"-2147483648"), Some(Spelled::Within));
        assert_eq!(
            found(b"1 0 0 1 0 0 cm 0 0 m"),
            Found::Answered(Answers::default())
        );
    }

    /// The other values the row bounds, which no period answers: each keeps the refusal for its
    /// stream, and a string the stream ends inside is read as possibly longer than it looks.
    #[test]
    fn a_real_a_string_and_a_name_past_their_bounds_are_unanswered() {
        // A real spelled as §7.3.3's grammar allows (digits and a period, no exponent) whose
        // value, 4 × 10³⁸, is past the real bound of 3.403 × 10³⁸.
        assert_eq!(
            found(b"400000000000000000000000000000000000000.0 0 m"),
            Found::Unanswered
        );
        assert_eq!(
            found(b"0.00000000000000000000000000000000000000001 w"),
            Found::Unanswered
        );
        assert_eq!(
            found(b"0 w 0.0 0 m"),
            Found::Answered(Answers::default()),
            "zero is within"
        );
        let mut long = b"/".to_vec();
        long.extend_from_slice(&[b'a'; 128]);
        long.extend_from_slice(b" gs");
        assert_eq!(found(&long), Found::Unanswered);
        assert_eq!(found(b"BT (abc) Tj ET (unclosed"), Found::Unanswered);
        assert_eq!(
            found(b"BT (abc) Tj ET"),
            Found::Answered(Answers::default())
        );
        // `d`'s array and `TJ`'s hold numbers (§8.4.3.6, §9.4.3).
        for (data, at) in [
            (&b"[3000000000 1] 0 d"[..], 11),
            (b"[(a) -3000000000 (b)] TJ", 16),
        ] {
            let Found::Answered(answers) = found(data) else {
                panic!("{data:?}: an array of numbers takes a real");
            };
            assert_eq!(
                answers.edits,
                [Edit {
                    start: at,
                    end: at,
                    with: b".".to_vec()
                }]
            );
        }
        // At a part with no bound of its own only what 64 bits do not hold is written.
        let read_only = |data: &[u8]| {
            values_past_a_bound(
                &document(),
                data,
                &Dictionary::new(),
                true,
                (Bound::TheReaders, None),
            )
        };
        assert_eq!(
            read_only(b"3000000000 Tr (unclosed"),
            Found::Answered(Answers::default())
        );
        assert_eq!(read_only(b"30000000000000000000 Tr"), Found::Unanswered);
        assert!(matches!(
            read_only(b"0 30000000000000000000 m"),
            Found::Answered(answers) if answers.counted.periods == 1
        ));
        // The last stream of its page has nothing to continue a cut string into.
        assert_eq!(
            values_past_a_bound(
                &document(),
                b"BT (unclosed",
                &Dictionary::new(),
                false,
                (Bound::TheParts, None)
            ),
            Found::Answered(Answers::default())
        );
    }
}
