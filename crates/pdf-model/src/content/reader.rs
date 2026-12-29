//! The bytes of a content stream, delivered a window at a time.
//!
//! ISO 32000-2 §7.8.2 describes a content stream as "a sequence of instructions describing the
//! graphical elements to be painted on a page", and §7.7.3.3's Table 31 says how the parts of
//! an array of them fit together, in the `/Contents` row:
//!
//! > The division between streams may occur only at the boundaries between lexical tokens (see
//! > 7.2, "Lexical conventions" ) but shall be unrelated to the page's logical content or
//! > organisation.
//!
//! That sentence is what this module is built on, and it is Table 31's rather than §7.8.2's.
//! Because a part may only end where a token ends, several parts *chain into one reader* rather
//! than being concatenated into one buffer — and because the interpreter reads a content stream
//! once, forwards, and never seeks back, the buffer it reads through need not be larger than the
//! largest token it must hold.
//!
//! # Why a window rather than the whole thing
//!
//! `doc/todo/14` and ADR 0362 are the argument and the measurement. In short: decoding a
//! content stream whole makes a *decompression bomb* an allocation nothing can take back —
//! 1.85 MB of file commanding a gibibyte of resident memory — while a window turns it into
//! time, which the operator bound already stops. The same window takes an honest 141 MiB
//! drawing from 380 MB of peak resident memory to 98 MB, and reads it to the same token.
//!
//! # The two numbers, and where they come from
//!
//! Neither is invented. `examples/token_window_census` measured 225 775 555 content-stream
//! tokens in 39 976 documents: the largest single token in the whole population is 390.16 KiB,
//! **233 pass 4 KiB, 2 pass 64 KiB and none passes 1 MiB**. So [`WINDOW`] is 64 KiB — the size
//! at which refilling stops mattering (2 258 refills and 7 694 re-lexed bytes over 141 MiB,
//! against 36 156 and 120 367 at 4 KiB, at the same peak) — and [`CEILING`] is 1 MiB, above
//! every token any real document has been seen to state.
//!
//! # The two exceptional cases are loud
//!
//! A token longer than [`CEILING`] and an inline image whose data does not fit the lookahead
//! are the two things a bounded buffer cannot do. Neither is silently truncated: the first is
//! [`crate::page::ContentIssue::TokenTooLong`] and the second
//! [`crate::inline_image::InlineImageError::Unbuffered`], and both reach the page's report the
//! way every other refusal does. ADR 0306's lesson is that a clamp which says nothing is worse
//! than a refusal that does.

use std::collections::BTreeSet;
use std::sync::Arc;

use pdf_syntax::{
    BoundClass, Cut, Damage, Dictionary, Document, HexadecimalStrings, Lexer, Name, Object,
    ObjectId, Pumped, Pumping, RepairClass, Site, Stream, StreamRefusal, StreamRole, StreamSource,
    Token,
};

use crate::page::{ContentIssue, Page, filter_names};

/// The window a content stream is read through, in bytes.
///
/// See the module documentation for the census this comes from: 2 of 225 775 555 measured
/// tokens are longer than this, and the buffer grows to [`CEILING`] for those.
pub const WINDOW: usize = 64 * 1024;

/// How far the window grows to hold one token, in bytes.
///
/// The census's own upper bound: no token in 39 976 documents passes this, and the largest
/// anywhere is 390.16 KiB. A token past it is reported rather than cut — see
/// [`crate::page::ContentIssue::TokenTooLong`].
pub const CEILING: usize = 1024 * 1024;

/// How far past the cursor §8.9.7's inline images may be buffered, in bytes.
///
/// An inline image is the one thing in a content stream that is not a token, and the only one
/// whose extent a window cannot know before reading it. §8.9.7 says what an inline image is
/// for, twice, and both sentences are advice rather than a requirement:
///
/// > Because the inline format gives the PDF processor less flexibility in managing the image
/// > data, it should be used only for small images (4096 bytes or less).
///
/// > The value of the Length key should not exceed 4096 bytes.
///
/// A `should` binds nobody, so this is not that number: it is **sixteen mebibytes, which is
/// 1.78 times the largest inline image in the 93 930 that `examples/token_window_census`
/// measured** (9.01 MiB) and four thousand times what the clause recommends. Past it the image
/// is refused by name — [`crate::inline_image::InlineImageError::Unbuffered`] — rather than
/// read short, and the page carries on.
pub const LOOKAHEAD: usize = 16 * 1024 * 1024;

/// How few bytes may stand between the cursor and the end of the buffer before it is refilled.
///
/// The buffer is compacted and refilled when what is left ahead of the cursor falls below
/// this, which is what makes the refill test one comparison per token rather than a second
/// pass over it. A token longer than this is re-lexed once after the refill, and the census
/// says that is 233 tokens in 225 775 555.
const SLACK: usize = 4 * 1024;

/// A keyword's bytes, held inline where they fit.
///
/// [`Token::Keyword`] *borrows* its bytes from the buffer it was lexed out of, which is what
/// removed a heap allocation per token in ADR 0341 — and under a moving window those bytes
/// stop existing at the next refill. [`ContentReader::with_token`] is what makes that safe:
/// the token cannot leave the closure, so the compiler enforces the rule rather than a
/// comment. What the interpreter needs *past* that point is the operator, and this is where it
/// goes: a memcpy of at most fifteen bytes onto the stack, not an allocation, so ADR 0341's
/// finding is kept rather than undone.
///
/// Fifteen bytes is more than any operator Annex A states — the longest are three characters
/// — and more than §7.3.2's `true` and `false`, which a content stream lexes as keywords. A
/// longer run is a malformed stream's, it is never an operator, and it is kept whole because
/// the report that names it prints what the file wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Word {
    /// A keyword that fits inline: the bytes, and how many of them are the keyword.
    Short([u8; 15], u8),
    /// A run too long to hold inline, kept because a report quotes it.
    Long(Vec<u8>),
}

impl Word {
    /// Copies `word`, inline where it fits.
    #[inline]
    #[must_use]
    pub fn new(word: &[u8]) -> Self {
        let mut inline = [0u8; 15];
        match (inline.get_mut(..word.len()), u8::try_from(word.len())) {
            (Some(room), Ok(len)) => {
                room.copy_from_slice(word);
                Self::Short(inline, len)
            }
            _ => Self::Long(word.to_vec()),
        }
    }

    /// The bytes the file wrote.
    #[must_use]
    pub fn as_slice(&self) -> &[u8] {
        match self {
            // not a repair: `len` is this type's own, written by `new` only where the word fit the
            // inline array, so the slice is always within it.
            Self::Short(bytes, len) => bytes.get(..usize::from(*len)).unwrap_or_default(),
            Self::Long(bytes) => bytes,
        }
    }
}

/// One of §7.8.2's other four content streams, ready to be read — once, or several times.
///
/// > Content streams shall also be used to package sequences of instructions as self-contained
/// > graphical elements, such as forms (see 8.10, "Form XObjects"), patterns (8.7, "Patterns"),
/// > certain fonts (9.6.4, "Type 3 fonts"), and annotation appearances (12.5.5, "Appearance
/// > streams").
///
/// **This is a source rather than a buffer, and that is the whole of ADR 0427.** Each of those
/// four is read more than once — §11.6.6's paired runs interpret the same form two and three
/// times, a glyph description once per character, an appearance once per drawing (a tiling
/// pattern's cell is read *once* since ADR 0430, which is what let it join the other three) —
/// so a reader is *made* for each run instead of a decode being handed round. Which of the two
/// shapes it makes is [`Document::nested_content_source`]'s decision and is the decoded-stream
/// memo's own condition: a stream the memo keeps is held here whole, and one it declines is
/// held here as its *encoded* bytes and pumped through a window, so that a bomb inside a form
/// costs the window rather than the gibibyte it used to.
#[derive(Debug, Clone)]
pub struct NestedContent {
    /// Which of §7.8.2's kinds this is and how the page reached it, for the report.
    detail: String,
    /// Where the bytes come from.
    source: Nested,
    /// Which stream object this is, where it is one: see [`Self::identity`].
    identity: Option<usize>,
}

/// The three shapes of [`NestedContent`]. See there.
#[derive(Debug, Clone)]
enum Nested {
    /// Decoded whole, and held by the document's memo, so every read after the first is a
    /// cache read exactly as it was before ADR 0427.
    Whole {
        /// The decoded bytes.
        data: Arc<[u8]>,
        /// Why the decode stopped short, where it did (ADR 0343).
        damage: Option<Damage>,
    },
    /// Still encoded, decoded through a window once per read.
    Windowed {
        /// The encoded bytes, which is what the document already holds: a [`pdf_syntax::Pump`]
        /// takes its input from the stream object rather than copying it.
        data: pdf_syntax::SharedBytes,
        /// Which filter a fresh pump is to run, decided once by the document rather than
        /// re-derived per read.
        pumping: Pumping,
        /// The `/Filter` names it declared, for the report.
        filters: Vec<String>,
        /// `Limits::max_stream_len`, which still bounds this one stream.
        limit: usize,
        /// Which decode the pump is running, so that a run reaching `limit` without producing
        /// one operation can say so to the document. See [`super::Interpreter::run`].
        decoding: pdf_syntax::Decoding,
    },
    /// A window has read this decode to the document's own bound before and found nothing in
    /// it, so this read raises that report and inflates nothing.
    ///
    /// **The same report and the same absence of marks as the read that learnt it**, which is
    /// the condition [`pdf_syntax::Document::window_found_nothing`] only records under: a page
    /// whose marks depended on whether the memo still held an entry would be a page drawn by
    /// the cache.
    Refused {
        /// The bound the window reached, which [`crate::page::ContentIssue::TooLarge`] carries.
        limit: usize,
    },
}

impl NestedContent {
    /// How one of the four is to be read, or why it cannot be.
    ///
    /// `detail` says which kind and which resource, because each of the four costs a different
    /// mark and a report that did not distinguish them could not be acted on.
    ///
    /// # Errors
    ///
    /// [`StreamRefusal`], exactly as [`Document::nested_content_source`] gives it.
    pub fn of(document: &Document, stream: &Stream, detail: String) -> Result<Self, StreamRefusal> {
        let source = match document.nested_content_source(stream)? {
            StreamSource::Whole(decoded) => Nested::Whole {
                data: decoded.data,
                damage: decoded.damage,
            },
            StreamSource::Pumped { pump, decoding } => Nested::Windowed {
                data: stream.data.clone(),
                pumping: pump.pumping(),
                filters: filter_names(document, &stream.dict),
                limit: document.limits().max_stream_len,
                decoding,
            },
            StreamSource::Refused { limit } => Nested::Refused { limit },
        };
        Ok(Self {
            detail,
            source,
            identity: Some(stream.data.as_ptr().addr()),
        })
    }

    /// Bytes held whole, with no single stream object behind them to decode or to be damaged.
    ///
    /// §12.7.4.3's regenerated widget appearance, which is bytes this program spliced rather than
    /// anything the file states.
    #[must_use]
    pub fn constructed(data: Arc<[u8]>, detail: String) -> Self {
        Self {
            detail,
            source: Nested::Whole { data, damage: None },
            identity: None,
        }
    }

    /// The content of a page that §8.10.4 imports: another document's `/Contents`, which Table 31 lets
    /// be "an array of streams" — so what is run is the assembly
    /// [`crate::page::Page::content_with_report`] makes, and the damage it met is reported by that
    /// reader rather than carried here.
    ///
    /// `data` is what the interpretation holds for that page, whichever reference it came by, and so
    /// its address is the page's identity (ADR 11186).
    pub(super) fn of_an_imported_page(data: Arc<[u8]>, detail: String) -> Self {
        Self {
            identity: Some(data.as_ptr().addr()),
            ..Self::constructed(data, detail)
        }
    }

    /// Which stream object these bytes are, as the address of the encoded bytes the document
    /// holds for it, or `None` for bytes this program assembled.
    ///
    /// [`Document::get`] loads an object once and hands out clones of what it cached, so every
    /// route that reaches one stream object shares one view of its data, and two stream objects
    /// share a first byte only where the file places both at the same bytes, which makes them
    /// one stream's content (ADR 4593). That makes the address an identity for the lifetime of the
    /// document without a reference being threaded through the five callers, each of which
    /// reached its stream by a different path. The interpreter asks it whether a stream is inside
    /// itself, to cut the chain where it closes (ADR 10506) and for the sentence of its nesting
    /// bound (ADR 1411).
    #[must_use]
    pub fn identity(&self) -> Option<usize> {
        self.identity
    }

    /// Whether the bytes are inflated through a window rather than held whole.
    ///
    /// **A route decision is not observable from its output**, which is the whole difficulty: the
    /// bytes are the same bytes and the report is the same report either way, so a round that
    /// pointed §8.7.3.1's cell at the wrong constructor would break nothing a gate can see —
    /// which cost 0.24 s → 9.0 s on a document nobody times for as long as that cell was
    /// interpreted once per site (ADR 0427), and which is why the route is asserted rather than
    /// assumed even now that ADR 0430 has made the cell one read like the others. This is what
    /// `tests/nested_content_window.rs` asks — the same reason `inflate_buffer` exists so that a
    /// test can read `std::vec::Vec::capacity` (ADR 0354).
    #[must_use]
    pub fn windowed(&self) -> bool {
        matches!(self.source, Nested::Windowed { .. })
    }

    /// Which of §7.8.2's kinds this is, for the report.
    #[must_use]
    pub fn detail(&self) -> &str {
        &self.detail
    }

    /// A reader over it, from the beginning. One per run.
    #[must_use]
    pub fn reader(&self) -> ContentReader<'_> {
        match &self.source {
            Nested::Whole { data, .. } => ContentReader::over(data),
            Nested::Windowed {
                data,
                pumping,
                filters,
                limit,
                ..
            } => ContentReader {
                held: Held::Window(Box::new(Window::single(
                    pumping.clone(),
                    data.clone(),
                    filters.clone(),
                    *limit,
                ))),
                runs: Runs::Salvaged,
                repairs: Vec::new(),
                cuts: Vec::new(),
                log: None,
                record: None,
            },
            Nested::Refused { limit } => ContentReader {
                held: Held::Window(Box::new(Window::refused(*limit))),
                runs: Runs::Salvaged,
                repairs: Vec::new(),
                cuts: Vec::new(),
                log: None,
                record: None,
            },
        }
    }

    /// Which decode a windowed read is running, for a run that reaches its bound.
    ///
    /// `None` for the other two shapes, and each for its own reason: a stream held whole never
    /// reaches the bound, and one already refused has nothing left to learn.
    #[must_use]
    pub fn decoding(&self) -> Option<&pdf_syntax::Decoding> {
        match &self.source {
            Nested::Windowed { decoding, .. } => Some(decoding),
            Nested::Whole { .. } | Nested::Refused { .. } => None,
        }
    }

    /// Why the decode stopped short, where that is known without reading the stream.
    ///
    /// Always `None` for the windowed shape, which is not a silence: there the damage is met
    /// as the pump reaches it, in the middle of the run, and `Interpreter::run` reports it in
    /// the same words. ADR 0343 requires the report either way and neither route drops it.
    #[must_use]
    pub fn stated_damage(&self) -> Option<(Damage, usize)> {
        match &self.source {
            Nested::Whole { data, damage } => damage.map(|damage| (damage, data.len())),
            // A refusal is not damage — ADR 0365's distinction — so this stays `None` for the
            // same reason the windowed shape does, and the report the reader raises is the
            // bound's rather than the filter's.
            Nested::Windowed { .. } | Nested::Refused { .. } => None,
        }
    }

    /// Why the decode stopped short and how many bytes are on the page, ISO 32000-2 §7.4.1.
    ///
    /// `None` where the stream decodes whole, which is every stream but ADR 0343's. For the
    /// windowed shape the answer costs one pass of the pump and **no allocation past the
    /// window** — which is the point: asking a bomb whether it is damaged may not cost what
    /// reading it costs. §12.5.5's appearance is the one caller, and only where §12.7.4.3's
    /// regeneration has replaced the stream's content with a spliced copy, because that is the
    /// one route on which nothing will read the stream again (ADR 0359, ADR 0723): a stream the
    /// draw runs answers with [`Self::stated_damage`] or with the report the run itself raises,
    /// and paying the pump's pass in front of a run that repeats it was once per decision, per
    /// interpretation.
    #[must_use]
    pub fn damage(&self) -> Option<(Damage, usize)> {
        match &self.source {
            Nested::Whole { data, damage } => damage.map(|damage| (damage, data.len())),
            // Nothing was decoded and nothing can therefore have been cut short.
            Nested::Refused { .. } => None,
            Nested::Windowed { .. } => {
                let mut reader = self.reader();
                loop {
                    let held = reader.lookahead(WINDOW).0.len();
                    if held == 0 {
                        break;
                    }
                    reader.skip(held);
                }
                reader
                    .take_issues()
                    .into_iter()
                    .find_map(|issue| match issue {
                        ContentIssue::Damaged { damage, kept, .. } => Some((damage, kept)),
                        _ => None,
                    })
            }
        }
    }
}

/// One content stream, read forwards.
///
/// Two shapes, and the difference is only whether the bytes exist all at once:
///
/// - [`ContentReader::over`] reads a buffer that is already whole — a page's `/Contents`
///   assembled by an examiner, or one of §7.8.2's four that the memo keeps.
/// - [`ContentReader::for_page`] reads a page's `/Contents` through a window, and
///   [`NestedContent::reader`] one of the other four whose decode the memo declines.
///
/// **`KEEPS_LEXING` is whether it keeps what lexing finds**, for a validator that would otherwise
/// lex the stream again ([`PartLexing`], ADR 6221), and it is a type rather than a field because a
/// field costs the reader that draws. Asked of a field once a token, the question took ISO 32000-2's
/// page 101 from 1 412.6 M to 1 422.3 M instructions to interpret (+0.69 %), and the owner's
/// 78-million-token `demo_heavy_engineering_A1.pdf` from 74.48 G to 75.06 G (+0.77 %), on the path
/// whose time to first page is a gate; asked of the type, a reader that draws compiles to the
/// reader that keeps nothing, and the default is that one.
#[derive(Debug)]
pub struct ContentReader<'a, const KEEPS_LEXING: bool = false> {
    /// Where the bytes come from.
    held: Held<'a>,
    /// How a run that begins with a number and spells none is handed over.
    runs: Runs,
    /// The classes of repair lexing the stream has needed so far; see
    /// [`ContentReader::lexical_repairs`].
    repairs: Vec<&'static RepairClass>,
    /// Each bound of this reader's that reading the stream ran out of, once, with what was asked
    /// for and the figure; see [`ContentReader::cuts`].
    cuts: Vec<(&'static BoundClass, usize, usize)>,
    /// Where this reader's repairs go as it is dropped: the document it reads a page of, and the
    /// page's content site (ADR 3541). `None` for a reader whose caller records them itself.
    log: Option<(&'a Document, Site)>,
    /// What lexing each part found, for a validator that would otherwise lex it again; `None`
    /// unless `KEEPS_LEXING`, which no reader that draws is (ADR 6221).
    record: Option<Box<Record>>,
}

/// A reader over a page's `/Contents` says what it repaired on the document's one channel, so
/// a viewer drawing the page is not silent about it and a validator walking it reads the same
/// log (ADR 3477, ADR 3541). On drop, because a lexical repair is met where the stream is read,
/// and a reader may be abandoned anywhere in it.
impl<const KEEPS_LEXING: bool> Drop for ContentReader<'_, KEEPS_LEXING> {
    fn drop(&mut self) {
        let Some((document, site)) = self.log else {
            return;
        };
        for class in &self.repairs {
            document.record_repair(class, site);
        }
        for cut in self.cuts(site) {
            document.record_cut(cut);
        }
        if let Held::Window(window) = &self.held {
            log_issues(document, site, &window.issues, &window.parts);
        }
    }
}

/// Logs the class of each issue a page's `/Contents` raised: a part that is not a stream, a bound
/// this reader reached, and a part whose data the window's pump found damaged or refused (ADR
/// 3541).
///
/// The last is logged under `pdf_syntax`'s own class and at the file, which is what a whole decode
/// of the part logs and where (ADR 6357). A part decoded whole is not logged here, because its
/// decoder logged it and told the file's damage from a bound of its own (ADR 3505), which this
/// reader's `Undecodable` cannot: it holds both.
fn log_issues(document: &Document, site: Site, issues: &[ContentIssue], parts: &[Part]) {
    for issue in issues {
        let (class, at) = match issue {
            ContentIssue::Unreachable { .. } | ContentIssue::NotAStream { .. } => (
                &crate::repair::CONTENTS_ENTRY_NOT_A_STREAM,
                match site {
                    Site::Content(Some(id)) => Site::Object(id),
                    other => other,
                },
            ),
            ContentIssue::TokenTooLong { .. } | ContentIssue::TooLarge { .. } => {
                if let Some(cut) = issue_cut(issue, site) {
                    document.record_cut(cut);
                }
                continue;
            }
            ContentIssue::Damaged { .. } | ContentIssue::Undecodable { .. } => {
                match pumped_class(parts, issue) {
                    Some(class) => (class, Site::WholeFile),
                    None => continue,
                }
            }
        };
        document.record_repair(class, at);
    }
}

/// The cut `issue` is, where it is a bound of this reader's rather than damage: a token no buffer
/// holds, or a stream past the bytes one stream decodes to (ADR 9630).
#[must_use]
pub fn issue_cut(issue: &ContentIssue, site: Site) -> Option<Cut> {
    let (bound, limit) = match issue {
        ContentIssue::TokenTooLong { limit } => (&crate::repair::CONTENT_TOKEN_BYTES, *limit),
        ContentIssue::TooLarge { limit, .. } => (&crate::repair::CONTENT_STREAM_BYTES, *limit),
        _ => return None,
    };
    Some(crate::repair::cut(
        bound,
        site,
        limit.saturating_add(1),
        limit,
    ))
}

/// The cut a nested stream's refusal is, where its decode ran past the bytes one stream may hold:
/// [`issue_cut`] for a stream [`NestedContent::of`] refused before a reader began on it.
#[must_use]
pub fn refusal_cut(refusal: &StreamRefusal, site: Site) -> Option<Cut> {
    match refusal {
        StreamRefusal::Filter {
            why: pdf_syntax::FilterRefusal::TooLarge { limit },
            ..
        } => Some(crate::repair::cut(
            &crate::repair::CONTENT_STREAM_BYTES,
            site,
            limit.saturating_add(1),
            *limit,
        )),
        _ => None,
    }
}

/// The class of `pdf_syntax`'s own that `issue` owes the document's log, where it is the damage a
/// pump met in one of `parts` (ADR 6357).
///
/// A whole decode logs `syntax/stream-data-damaged` at the file where its filters stop short and
/// `syntax/stream-data-undecodable` where they refuse the data (`Document::chain_over`). A pump
/// holds no document and logs neither, so the reader holding it logs the class of the issue it
/// raised, which is the page's report: damage where a prefix came out, a refusal where nothing
/// did. That is the whole decode's class wherever the two routes report a part alike; where they
/// do not, each logs what it reported, as for an `ASCII85Decode` group the grammar refuses, whose
/// prefix a window draws and a whole decode refuses (ADR 0587).
fn pumped_class(parts: &[Part], issue: &ContentIssue) -> Option<&'static RepairClass> {
    let (index, class) = match issue {
        ContentIssue::Damaged { index, .. } => (*index, &pdf_syntax::repair::STREAM_DATA_DAMAGED),
        ContentIssue::Undecodable { index, .. } => {
            (*index, &pdf_syntax::repair::STREAM_DATA_UNDECODABLE)
        }
        ContentIssue::TooLarge { .. }
        | ContentIssue::TokenTooLong { .. }
        | ContentIssue::NotAStream { .. }
        | ContentIssue::Unreachable { .. } => return None,
    };
    parts
        .iter()
        .any(|part| part.index == index && matches!(part.source, PartSource::Pumped(_)))
        .then_some(class)
}

/// How a [`ContentReader`] hands over a run of regular characters that opens with a number and
/// spells none under ISO 32000-2 §7.3.3 — `12pt`, `454` followed by a byte above 127.
///
/// §7.2.3 settles what such a run is:
///
/// > A sequence of consecutive regular characters comprises a single token.
///
/// so it is one token, and since it is no number it is a keyword, which §7.8.2 makes an operator:
///
/// > An operator is a PDF keyword specifying some action that shall be performed, such as
/// > painting a graphical shape on the page.
///
/// A reader that draws salvages the number all the same where the rest names no operator
/// (`next_content_token`, ADR 1004), because a unit after a number costs no action. A reader
/// that judges a file against ISO 19005's section 6.2.2 is asking which operators the stream
/// uses, and to it the run is the keyword it is (ADR 2619).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Runs {
    /// The number off the front, unless the rest names an operator: what is drawn.
    Salvaged,
    /// The whole run, as §7.2.3's keyword: what a validator reads. An integer `i64` cannot hold
    /// is handed over as its run too, for the validator to read the digits (ADR 3393).
    AsWritten,
}

/// The two shapes of [`ContentReader`].
#[derive(Debug)]
enum Held<'a> {
    /// A content stream already whole in memory, lexed where it lies.
    Whole {
        /// The bytes.
        bytes: &'a [u8],
        /// How far the cursor has got.
        at: usize,
        /// Where these bytes begin in a page's whole stream and how long that stream is, for a
        /// piece of one (ADR 1880); `None` for a stream that is its own whole.
        of_page: Option<(usize, usize)>,
    },
    /// A page's `/Contents`, pumped into a fixed buffer.
    ///
    /// Boxed because it is much the larger of the two and a `ContentReader` is passed by
    /// reference through the whole interpreter.
    Window(Box<Window>),
}

impl<'a> ContentReader<'a> {
    /// A reader over a content stream that is already whole in memory.
    #[must_use]
    pub fn over(bytes: &'a [u8]) -> Self {
        Self {
            held: Held::Whole {
                bytes,
                at: 0,
                of_page: None,
            },
            runs: Runs::Salvaged,
            repairs: Vec::new(),
            cuts: Vec::new(),
            log: None,
            record: None,
        }
    }

    /// A reader over one piece of a page's stream, `from` bytes into a stream `of` bytes long,
    /// whose progress is the page's (ADR 1880).
    #[must_use]
    pub(super) fn piece(bytes: &'a [u8], from: usize, of: usize) -> Self {
        Self {
            held: Held::Whole {
                bytes,
                at: 0,
                of_page: Some((from, of)),
            },
            runs: Runs::Salvaged,
            repairs: Vec::new(),
            cuts: Vec::new(),
            log: None,
            record: None,
        }
    }

    /// A reader over a page's `/Contents`, ISO 32000-2 §7.7.3.3 Table 31.
    ///
    /// Each part is kept beside the object *as written*, because a `/Contents` the file does
    /// not state and a `/Contents` naming an object this reader could not reach both resolve
    /// to null and are not the same statement — see [`ContentIssue::Unreachable`].
    #[must_use]
    pub fn for_page(document: &'a Document, page: &Page) -> Self {
        // not a repair: Table 31, `/Contents`: "If this entry is absent, the page shall be empty."
        let stated = page.dict.get("Contents").cloned().unwrap_or(Object::Null);
        // Reached as `/Contents`, so the role decides the crypt filter (ADR 3241).
        let listed: Vec<(Object, Object)> =
            match document.resolve_as(&stated, StreamRole::PageContents) {
                Object::Array(items) => items
                    .iter()
                    .map(|item| {
                        (
                            item.clone(),
                            document.resolve_as(item, StreamRole::PageContents),
                        )
                    })
                    .collect(),
                other => vec![(stated, other)],
            };

        let mut window = Window::new(document.limits().max_stream_len);
        for (index, (named, part)) in listed.iter().enumerate() {
            // A `/Contents` that is missing entirely is an empty page, not a defect; one
            // whose entries are not streams is a malformed page and worth saying so.
            let Some(stream) = part.as_stream() else {
                match (named, part) {
                    (Object::Reference(object), Object::Null) => {
                        window.issues.push(ContentIssue::Unreachable {
                            index,
                            object: *object,
                        });
                    }
                    (_, Object::Null) => {}
                    _ => window.issues.push(ContentIssue::NotAStream { index }),
                }
                continue;
            };
            window.push(document, stream, index, named.as_reference());
        }
        Self {
            held: Held::Window(Box::new(window)),
            runs: Runs::Salvaged,
            repairs: Vec::new(),
            cuts: Vec::new(),
            log: Some((document, Site::Content(page.id))),
            record: None,
        }
    }

    /// The same reader, keeping what lexing each part of a page's `/Contents` finds — for a
    /// validator that would otherwise lex those streams again (ADR 6221). [`Self::take_lexing`]
    /// hands it over.
    ///
    /// Only a reader from [`Self::for_page`] has parts that name their objects; any other keeps
    /// nothing here, and [`Self::keeping_lexing_as`] is its form.
    #[must_use]
    pub fn keeping_lexing(self) -> ContentReader<'a, true> {
        let objects: Vec<Option<ObjectId>> = match &self.held {
            Held::Whole { .. } => Vec::new(),
            Held::Window(window) => window.parts.iter().map(|part| part.object).collect(),
        };
        self.keep(Record::over(&objects))
    }

    /// [`Self::keeping_lexing`] for a reader over one stream — one of §7.8.2's other four, from
    /// [`NestedContent::reader`] — which is the object `object`; `None` keeps nothing, for a
    /// caller whose walk is one type of reader whether or not it keeps this stream.
    #[must_use]
    pub fn keeping_lexing_as(self, object: Option<ObjectId>) -> ContentReader<'a, true> {
        let single = match &self.held {
            Held::Whole { of_page, .. } => of_page.is_none(),
            Held::Window(window) => window.parts.len() == 1,
        };
        let objects = if single { vec![object] } else { Vec::new() };
        self.keep(Record::over(&objects))
    }

    /// This reader, keeping `record` (ADR 6221). The fields move across and this one is dropped
    /// empty, so it logs nothing as it goes.
    fn keep(mut self, record: Record) -> ContentReader<'a, true> {
        let held = std::mem::replace(
            &mut self.held,
            Held::Whole {
                bytes: &[],
                at: 0,
                of_page: None,
            },
        );
        ContentReader {
            held,
            runs: self.runs,
            repairs: std::mem::take(&mut self.repairs),
            cuts: std::mem::take(&mut self.cuts),
            log: self.log.take(),
            record: Some(Box::new(record)),
        }
    }
}

impl<const KEEPS_LEXING: bool> ContentReader<'_, KEEPS_LEXING> {
    /// The same reader, handing a run that opens with a number and spells none over whole, as
    /// the keyword ISO 32000-2 §7.2.3 makes it, where it would otherwise salvage the number
    /// (`Runs`). For a validator's walk, which asks what operators the stream uses rather than
    /// what to draw.
    #[must_use]
    pub fn with_runs_as_written(mut self) -> Self {
        self.runs = Runs::AsWritten;
        self
    }

    /// Skips the white space and comments before the next token and answers where it begins —
    /// `None` for a windowed reader, whose positions are not offsets into one buffer.
    pub(super) fn next_token_start(&mut self) -> Option<usize> {
        match &mut self.held {
            Held::Whole { bytes, at, .. } => {
                let mut lexer = Lexer::at(bytes, *at);
                lexer.skip_whitespace();
                *at = lexer.position();
                Some(*at)
            }
            Held::Window(_) => None,
        }
    }

    /// Where the cursor is, for a reader over bytes already whole.
    pub(super) fn position(&self) -> Option<usize> {
        match &self.held {
            Held::Whole { at, .. } => Some(*at),
            Held::Window(_) => None,
        }
    }

    /// Reads everything that is left into one buffer, unless it comes to more than `most` bytes —
    /// then `None`, and what was read is dropped with the reader's position past it.
    ///
    /// The bound is what keeps a divided read from making a decompression bomb an allocation
    /// (ADR 0362, ADR 1880): the caller sizes it from the bytes the file spent on the stream.
    #[must_use]
    pub(super) fn read_to_end_within(&mut self, most: usize) -> Option<Vec<u8>> {
        if KEEPS_LEXING && let Some(record) = &mut self.record {
            record.spoilt = true;
        }
        match &mut self.held {
            Held::Whole { .. } => {
                let rest = self.read_to_end();
                (rest.len() <= most).then_some(rest)
            }
            Held::Window(window) => window.read_to_end_within(most),
        }
    }

    /// Appends the stream's next bytes to `out` until it holds `upto` bytes or the stream ends,
    /// and answers whether more may follow — the inflate writing in place, with no window between
    /// it and the buffer a piece of a divided read is lexed from (ADR 1888, ADR 1894).
    ///
    /// The bytes are the ones [`Self::read_to_end`] would hand over, in the same order and with
    /// Table 31's separators: the window's own refill writes them, into `out` instead of into the
    /// window, and the window is left empty, so a later read through it goes on from here.
    pub(super) fn extend_within(&mut self, out: &mut Vec<u8>, upto: usize) -> bool {
        if KEEPS_LEXING && let Some(record) = &mut self.record {
            record.spoilt = true;
        }
        match &mut self.held {
            Held::Whole { bytes, at, .. } => {
                let room = upto.saturating_sub(out.len());
                // not a repair: `at` is this reader's cursor into bytes it holds, which `skip`
                // keeps within them; an empty rest is the stream's end, not a value the file
                // stated.
                let rest = bytes.get(*at..).unwrap_or_default();
                let take = rest.len().min(room);
                out.extend_from_slice(rest.get(..take).unwrap_or_default());
                *at = at.saturating_add(take);
                *at < bytes.len()
            }
            Held::Window(window) => window.extend_within(out, upto),
        }
    }

    /// Records that reading this stream needed a repair of `class` — one this crate's inline
    /// object readers make, beside the lexer's own — once per class, as
    /// [`Self::lexical_repairs`] keeps them.
    pub fn note_repair(&mut self, class: &'static RepairClass) {
        if !self.repairs.iter().any(|kept| std::ptr::eq(*kept, class)) {
            self.repairs.push(class);
        }
    }

    /// Keeps that reading this stream ran out of `bound`, `spent` asked for of the `limit` it
    /// has, once a bound: as [`Self::note_repair`] keeps a repair (ADR 9630).
    pub fn note_cut(&mut self, bound: &'static BoundClass, spent: usize, limit: usize) {
        if !self.cuts.iter().any(|(kept, ..)| kept.name == bound.name) {
            self.cuts.push((bound, spent, limit));
        }
    }

    /// Keeps what scanning an inline image of this stream needed: the repairs, and the bound its
    /// dictionary ran out of where it did.
    pub fn note_scan(&mut self, scanned: &crate::inline_image::Scan) {
        for class in &scanned.repairs {
            self.note_repair(class);
        }
        if let Err(crate::inline_image::InlineImageError::PastABound { limit, .. }) = scanned.image
        {
            self.note_cut(
                &crate::repair::INLINE_IMAGE_VALUE,
                limit.saturating_add(1),
                limit,
            );
        }
    }

    /// The cuts reading this stream has made so far, each at `site`: for a caller whose reader
    /// logs nothing of its own, as [`Self::lexical_repairs`] is.
    pub fn cuts(&self, site: Site) -> impl Iterator<Item = Cut> + '_ {
        self.cuts
            .iter()
            .map(move |(bound, spent, limit)| crate::repair::cut(bound, site, *spent, *limit))
    }

    /// Whether a bound of this reader's has kept something of the stream from the caller so far:
    /// one of [`Self::cuts`], or an issue not taken yet that [`issue_cut`] says is one.
    ///
    /// For a caller that must know whether it met all of a stream, and leaves the logging to
    /// whoever does that (ADR 10002).
    #[must_use]
    pub fn was_cut(&self) -> bool {
        let issues = match &self.held {
            Held::Whole { .. } => &[][..],
            Held::Window(window) => window.issues.as_slice(),
        };
        !self.cuts.is_empty()
            || issues
                .iter()
                .any(|issue| issue_cut(issue, Site::WholeFile).is_some())
    }

    /// The classes of repair lexing this stream has needed so far, once each (ADR 3477): a
    /// string with no end, a delimiter that closes nothing, a number the clause does not spell.
    ///
    /// Kept by class rather than by site, because a windowed reader's positions are not offsets
    /// into one buffer; the caller that knows which object the stream is records them on its
    /// document with [`pdf_syntax::Document::record_repair`].
    #[must_use]
    pub fn lexical_repairs(&self) -> &[&'static RepairClass] {
        &self.repairs
    }

    /// The class of `pdf_syntax`'s own that `issue`, taken from this reader, owes the document's
    /// log, where a pump met it rather than a decoder that logs (ADR 6357).
    ///
    /// For the caller of a reader that logs nothing itself, one of §7.8.2's other four from
    /// [`NestedContent::reader`], which records the class at [`Site::WholeFile`], where a whole
    /// decode records it.
    pub(crate) fn pumped_class(&self, issue: &ContentIssue) -> Option<&'static RepairClass> {
        match &self.held {
            Held::Window(window) => pumped_class(&window.parts, issue),
            Held::Whole { .. } => None,
        }
    }

    /// Everything this reader has to say about the stream, taken away.
    ///
    /// Called before interpretation for what building the reader found, and again after it
    /// for what pumping found: a damaged part is met where the damage is, which under a
    /// window is in the middle of the page rather than before it. ADR 0343 requires the
    /// report either way — a page cut short otherwise looks like a page meant to be sparse.
    pub fn take_issues(&mut self) -> Vec<ContentIssue> {
        let issues = match &mut self.held {
            Held::Whole { .. } => Vec::new(),
            Held::Window(window) => std::mem::take(&mut window.issues),
        };
        if KEEPS_LEXING
            && let Some(record) = &mut self.record
            && !issues.is_empty()
        {
            record.spoilt = true;
        }
        if let Some((document, site)) = self.log {
            let parts = match &self.held {
                Held::Window(window) => window.parts.as_slice(),
                Held::Whole { .. } => &[],
            };
            log_issues(document, site, &issues, parts);
        }
        issues
    }

    /// Reads the next token and hands it to `read`, or `None` at the end of the content.
    ///
    /// **The token is lent rather than given, and that is what makes the window safe to move.**
    /// A `Token::Keyword` borrows its bytes from the buffer the lexer read them out of, and a
    /// refill overwrites them. Returning the token instead would leave two ways out and both
    /// cost something: a signature saying `Option<Token<'_>>` cannot express "and do not ask me
    /// for the next one while you hold it" without the borrow checker refusing the caller
    /// outright, so the caller ends up copying every token to get around it — which is the
    /// heap allocation per token that ADR 0341 removed. Confining it to a closure costs
    /// neither: the caller takes what it needs while the borrow is alive, the compiler refuses
    /// anything that keeps it, and `doc/todo/14`'s obligation is discharged by a signature
    /// rather than by a comment.
    #[inline]
    pub fn with_token<T>(&mut self, read: impl FnOnce(Option<Token<'_>>) -> T) -> T {
        self.with_operand(Strings::Read, read)
    }

    /// [`Self::with_token`] for the operand loop, which says whether a string's bytes will be read:
    /// under [`Strings::StepOver`] a string at the cursor is stepped over by the grammar that ends
    /// it and lent as an empty one.
    ///
    /// For §9.4.3's text-showing operators with no font in force, which §9.3.1's Table 103 makes
    /// the file's defect — "they shall be specified explicitly by using Tf before any text is
    /// shown" — and which show nothing: such a show is counted and its string is never looked at.
    /// Reading it anyway cost a growing buffer while the lexer decoded its escapes, the shared
    /// buffer an operand is held in, and both freed — an eighth of the instructions of the `page`
    /// target's slow unit of 16 716 558 such shows (ADR 1521). What is stepped over is exactly what the
    /// lexer would have read: §7.3.4.2's balancing parenthesis, the byte after a REVERSE SOLIDUS
    /// escaped, and §7.3.4.3's `>` — [`LiteralStringEnd`] is the one statement of the first,
    /// shared with `Window::drop_token`. Anything else, and a string whose end the buffer does
    /// not yet hold, takes the ordinary road.
    ///
    /// **The question is asked of the lexer that is about to read the token, once it has skipped
    /// the white space**, and the lexer then reads the token from where it stands
    /// ([`Lexer::token_at_cursor`]), so a token that is not a string pays one test of a byte and
    /// the white space is scanned once. Asked beforehand, of a slice and a scan of its own, the
    /// question cost the owner's `demo_heavy_engineering_A1.pdf` — 78 million tokens, every one an
    /// operand read with no font in force — 42.64 G instructions where this costs 40.79 G, and
    /// its interpretation 2.02 s where this takes 1.93 s (ADR 1861).
    #[inline]
    pub(super) fn with_operand<T>(
        &mut self,
        strings: Strings,
        read: impl FnOnce(Option<Token<'_>>) -> T,
    ) -> T {
        match &mut self.held {
            Held::Whole { bytes, at, .. } => {
                let before = *at;
                let mut lexer = Lexer::at(bytes, *at);
                // A whole stream ends where its bytes do, so a string running to the end is ended
                // there, as the lexer ends it.
                if strings == Strings::StepOver {
                    lexer.skip_whitespace();
                    if let Some(end) = string_end(bytes, lexer.position(), true) {
                        *at = end;
                        if KEEPS_LEXING && let Some(record) = &mut self.record {
                            record.spoilt = true;
                        }
                        return read(Some(Token::String(Vec::new())));
                    }
                    let token = content_token_at_cursor(&mut lexer, self.runs);
                    keep_repairs(&lexer, &mut self.repairs);
                    if KEEPS_LEXING && let Some(record) = &mut self.record {
                        record.fold(bytes, before, &lexer, token.as_ref(), 0, &[]);
                    }
                    *at = lexer.position();
                    return read(token);
                }
                let token = next_content_token(&mut lexer, self.runs);
                keep_repairs(&lexer, &mut self.repairs);
                if KEEPS_LEXING && let Some(record) = &mut self.record {
                    record.fold(bytes, before, &lexer, token.as_ref(), 0, &[]);
                }
                *at = lexer.position();
                read(token)
            }
            Held::Window(window) => window.with_operand::<KEEPS_LEXING, T>(
                strings,
                self.runs,
                &mut self.repairs,
                self.record.as_deref_mut(),
                read,
            ),
        }
    }

    /// The bytes from the cursor onwards, at least `want` of them where the stream has them,
    /// and whether that is everything the stream has left.
    ///
    /// For §8.9.7's inline images, which are the one construction in a content stream that is
    /// not a token: `BI` is followed by data whose length the dictionary need not state, so
    /// where it ends is found by reading it. A caller whose answer depends on bytes it has not
    /// been given must ask again for more — see `Interpreter::inline_image`, and the second
    /// half of the pair is what tells "the stream ends here" from "the buffer does".
    pub fn lookahead(&mut self, want: usize) -> (&[u8], bool) {
        match &mut self.held {
            // not a repair: `at` is this reader's cursor into bytes it holds, kept within them by
            // `skip`.
            Held::Whole { bytes, at, .. } => (bytes.get(*at..).unwrap_or_default(), true),
            Held::Window(window) => window.lookahead(want),
        }
    }

    /// Consumes `count` bytes of what [`Self::lookahead`] returned.
    pub fn skip(&mut self, count: usize) {
        let from = KEEPS_LEXING.then(|| self.offset());
        match &mut self.held {
            Held::Whole { bytes, at, .. } => *at = at.saturating_add(count).min(bytes.len()),
            Held::Window(window) => window.skip(count),
        }
        if let Some(from) = from {
            let to = self.offset();
            let parts = match &self.held {
                Held::Whole { .. } => &[][..],
                Held::Window(window) => &window.parts[..],
            };
            if KEEPS_LEXING && let Some(record) = &mut self.record {
                record.stepped_over(from, to, parts);
            }
        }
    }

    /// How far into the stream the cursor is, counting the white space Table 31 puts between a
    /// page's parts — the coordinates `Record` keeps its places in, and what a caller that reads
    /// one stream many times is charged for a reading of it.
    #[must_use]
    pub fn offset(&self) -> usize {
        match &self.held {
            Held::Whole { at, .. } => *at,
            Held::Window(window) => window.offset(),
        }
    }

    /// Reads the whole content stream into one buffer, as [`Page::content_with_report`] does.
    ///
    /// The route every caller took before the window existed, expressed through the window so
    /// that there is one assembly of `/Contents` and not two. What it costs is the allocation
    /// the window exists to avoid, which is why the interpreter does not call it.
    #[must_use]
    pub fn read_to_end(&mut self) -> Vec<u8> {
        if KEEPS_LEXING && let Some(record) = &mut self.record {
            record.spoilt = true;
        }
        match &mut self.held {
            Held::Whole { bytes, at, .. } => {
                // not a repair: `at` is this reader's cursor into bytes it holds, kept within them
                // by `skip`.
                let rest = bytes.get(*at..).unwrap_or_default().to_vec();
                *at = bytes.len();
                rest
            }
            Held::Window(window) => window.read_to_end(),
        }
    }

    /// How far a page's `/Contents` has been read, as input bytes taken over input bytes held —
    /// or `None` for anything that is not a page's `/Contents`.
    ///
    /// **Input bytes, because they are the only bytes with a known end** (`pdf_syntax::Pump::taken`
    /// says why): a part pumped through a filter counts its encoded bytes, and a part decoded whole
    /// counts the decoded ones it has handed over, which for an unfiltered part are the same bytes.
    /// Table 31's parts are summed, since they "form a single stream". `None` for §7.8.2's other
    /// four, because a window showing how far a *page* has got would otherwise jump back each time
    /// a form or a glyph began — what a form costs is part of the page's wait and not of its
    /// figure (ADR 1811). Asked every few dozen operators, never per token.
    #[must_use]
    pub fn progress(&self) -> Option<(usize, usize)> {
        match &self.held {
            // A piece of a page's stream answers for the page: how far into the whole stream the
            // piece has read, of the whole stream's length (ADR 1880).
            Held::Whole {
                at,
                of_page: Some((from, of)),
                ..
            } => Some((from.saturating_add(*at), *of)),
            Held::Whole { .. } => None,
            Held::Window(window) => window.progress(),
        }
    }
}

/// What lexing one content stream found, kept by a reader that was asked to
/// ([`ContentReader::keeping_lexing`]) for a validator that would otherwise lex the stream again.
///
/// **Why a reader keeps it at all.** A validator of ISO 19005 reads each content stream three
/// times: its content survey walks the operators through this reader, its check of ISO 32000-2
/// §7.3.4.3's hexadecimal strings lexes the stream for [`HexadecimalStrings`], and its exemption of
/// unreferenced resources lexes it for the names it states. The last two read nothing the first
/// has not already lexed, so the first keeps it (ADR 6221). Only a [`ContentReader`] whose type
/// says so keeps it, and no reader that draws is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartLexing {
    /// The stream.
    pub object: ObjectId,
    /// What §7.3.4.3's hexadecimal strings looked like as written, its places offsets into the
    /// stream's decoded bytes — what a [`Lexer`] over those bytes alone counts.
    pub hexadecimal: HexadecimalStrings,
    /// Every name token read, as the lexer hands it over (§7.3.5, its escapes undone).
    pub names: BTreeSet<Vec<u8>>,
    /// Each stretch stepped over without lexing, as offsets into the stream's decoded bytes: from
    /// where a `BI` ended to where the caller resumed — §8.9.7's inline image, its dictionary and
    /// its data. Kept so that a reader that steps over images by a scan of its own can see whether
    /// it resumes where this one's caller did; nothing else is stepped over in a kept stream.
    pub stepped_over: Vec<(usize, usize)>,
}

/// What a [`ContentReader`] asked to keep its lexing has found so far.
///
/// Places are offsets into the whole content — a page's parts with Table 31's white space between
/// them, which is what a windowed reader's cursor counts — and are made relative to a part as they
/// are kept.
#[derive(Debug)]
struct Record {
    /// One for each part, in order; `None` for a part that will not be handed over — it names no
    /// object, or something ran into it or out of it.
    parts: Vec<Option<PartLexing>>,
    /// The part the last token was in.
    current: usize,
    /// Whether the reader handed over the end of the content.
    ended: bool,
    /// Whether anything was read without being lexed other than at an inline image, or the reader
    /// raised an issue: then nothing is handed over.
    spoilt: bool,
    /// Where the last `BI` ended, until the stretch after it is stepped over.
    image_at: Option<usize>,
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "offsets into one content stream, which the window's own counts bound"
)]
impl Record {
    /// A record of parts that are `objects`.
    fn over(objects: &[Option<ObjectId>]) -> Self {
        Self {
            parts: objects
                .iter()
                .map(|object| {
                    object.map(|object| PartLexing {
                        object,
                        hexadecimal: HexadecimalStrings::default(),
                        names: BTreeSet::new(),
                        stepped_over: Vec::new(),
                    })
                })
                .collect(),
            current: 0,
            ended: false,
            spoilt: false,
            image_at: None,
        }
    }

    /// Where the current part begins and, once it has, ends, given the window's `parts` (none for a
    /// reader over one whole stream). One byte of white space follows each part (Table 31).
    fn bounds(&self, parts: &[Part]) -> (usize, Option<usize>) {
        let start = match self.current.checked_sub(1) {
            Some(before) => parts
                .get(before)
                .and_then(|part| part.ended_at)
                .map_or(0, |end| end + 1),
            None => 0,
        };
        (
            start,
            parts.get(self.current).and_then(|part| part.ended_at),
        )
    }

    /// The current part will not be handed over.
    fn drop_current(&mut self) {
        if let Some(part) = self.parts.get_mut(self.current) {
            *part = None;
        }
    }

    /// Something read from the current part ran on to `end`, past the part's own end: neither it
    /// nor any part it ran into is what a reader of that part alone would have read, and the
    /// current part becomes the one it ended in.
    fn drop_through(&mut self, end: usize, parts: &[Part]) {
        self.drop_current();
        while let Some(ended) = parts.get(self.current).and_then(|part| part.ended_at)
            && end > ended
        {
            self.current += 1;
            self.drop_current();
        }
    }

    /// Folds in the token `lexer` just read from `input`, having started at `before`; `input`'s
    /// first byte is `base` bytes into the content.
    fn fold(
        &mut self,
        input: &[u8],
        before: usize,
        lexer: &Lexer<'_>,
        token: Option<&Token<'_>>,
        base: usize,
        parts: &[Part],
    ) {
        // A `BI` not followed at once by its image was read past by a caller that did not step
        // over one, where a reader of the part alone would have.
        if self.image_at.take().is_some() {
            self.drop_current();
        }
        let Some(token) = token else {
            self.ended = true;
            return;
        };
        let end = base + lexer.position();
        // Only a string can hold the white space between two parts, so only a string can begin in
        // one and end in the next; any other token begins in the part its last byte is in.
        let start = if matches!(token, Token::String(_)) {
            let mut from = Lexer::at(input, before);
            from.skip_whitespace();
            base + from.position()
        } else {
            end.saturating_sub(1)
        };
        while let Some(ended) = parts.get(self.current).and_then(|part| part.ended_at)
            && start >= ended
        {
            self.current += 1;
        }
        let (part_start, part_end) = self.bounds(parts);
        if part_end.is_some_and(|ended| end > ended) {
            self.drop_through(end, parts);
            return;
        }
        let Some(Some(kept)) = self.parts.get_mut(self.current) else {
            return;
        };
        let strings = lexer.hexadecimal_strings();
        if strings.read > 0 {
            let place = |at: usize| (base + at).saturating_sub(part_start);
            let held = &mut kept.hexadecimal;
            held.read += strings.read;
            held.completed += strings.completed;
            held.strayed += strings.strayed;
            if held.first_completed_at.is_none() {
                held.first_completed_at = strings.first_completed_at.map(place);
            }
            if held.first_strayed_at.is_none() {
                held.first_strayed_at = strings.first_strayed_at.map(place);
            }
        }
        match token {
            Token::Name(name) => {
                if !kept.names.contains(name) {
                    kept.names.insert(name.clone());
                }
            }
            Token::Keyword(b"BI") => self.image_at = Some(end),
            _ => {}
        }
    }

    /// Folds in a stretch stepped over from `from` to `to`, which is kept where it begins where a
    /// `BI` ended and ends in the same part.
    fn stepped_over(&mut self, from: usize, to: usize, parts: &[Part]) {
        if self.image_at.take() != Some(from) {
            self.spoilt = true;
            return;
        }
        let (part_start, part_end) = self.bounds(parts);
        if part_end.is_some_and(|ended| to > ended) {
            self.drop_through(to, parts);
            return;
        }
        if let Some(Some(kept)) = self.parts.get_mut(self.current) {
            kept.stepped_over.push((
                from.saturating_sub(part_start),
                to.saturating_sub(part_start),
            ));
        }
    }
}

impl ContentReader<'_, true> {
    /// What lexing found in each part this reader read exactly as a lexer reading that part
    /// alone would have, taken away; empty unless [`Self::keeping_lexing`] or
    /// [`Self::keeping_lexing_as`] asked.
    ///
    /// **A part is handed over only where the reading of it is the reading of the part alone**
    /// (ADR 6142's four conditions, ADR 6221):
    ///
    /// - the reader reached the end of the content and raised no issue — a part decoded only in
    ///   part, a bound, a token too long to hold — and every byte was lexed or stepped over at an
    ///   inline image, never read in bulk or stepped over as a string;
    /// - no token, and no inline image, runs from one part into the next across the white space
    ///   Table 31 puts between them, which a reader of the part alone would have ended at its end;
    /// - every `BI` was followed at once by a stretch stepped over — the inline image — whose
    ///   places are kept, so that a reader stepping over images by a reading of its own can see
    ///   whether it ends them where this one's caller did.
    ///
    /// Which object is which is the caller's: a part an earlier page listed is read again here.
    pub fn take_lexing(&mut self) -> Vec<PartLexing> {
        let Some(record) = self.record.take() else {
            return Vec::new();
        };
        let issues = match &self.held {
            Held::Whole { .. } => false,
            Held::Window(window) => !window.issues.is_empty(),
        };
        if !record.ended || record.spoilt || issues {
            return Vec::new();
        }
        record.parts.into_iter().flatten().collect()
    }
}

/// How much room [`Window::extend_within`] gives the decoder at a time, in bytes.
const STEP_IN_PLACE: usize = 256 << 10;

/// A page's `/Contents`, pumped into a fixed buffer.
#[derive(Debug)]
struct Window {
    /// The parts, in the order Table 31 states them.
    parts: Vec<Part>,
    /// Which part is being produced.
    index: usize,
    /// The window itself. Grows to [`CEILING`] for one long token, and further only for
    /// [`Window::lookahead`]'s inline images.
    buffer: Vec<u8>,
    /// How much of `buffer` holds content.
    filled: usize,
    /// How far the cursor has got into `buffer`.
    at: usize,
    /// How many decoded bytes the whole `/Contents` has produced, for Table 31's bound.
    total: usize,
    /// `Limits::max_stream_len`, which Table 31 makes the bound on the concatenation as well
    /// as on one part: the array's streams "form a single stream".
    limit: usize,
    /// Whether the newline that follows the part just ended is still owed.
    separator: bool,
    /// Which of the two things §7.8.2 names this window is over.
    shape: Shape,
    /// Set once no further byte can arrive.
    exhausted: bool,
    /// Set where a comment was cut by the end of the buffer, so that the rest of it is
    /// skipped rather than read as content.
    in_comment: bool,
    /// What the assembly and the pumping have found.
    issues: Vec<ContentIssue>,
}

/// Which of the two things §7.8.2 names a [`Window`] is over.
///
/// They differ in one byte and it is Table 31's: the array's parts are concatenated "with at
/// least one white-space character added between the streams' data", and
/// `Page::content_with_report` has always written that byte after every part including the
/// last. One of §7.8.2's other four is not an array, and is handed to the interpreter as the
/// bytes its filter produced and nothing else — the window has to deliver exactly what the
/// whole decode it replaces delivered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// A page's `/Contents`, ISO 32000-2 §7.7.3.3 Table 31.
    Contents,
    /// A form `XObject`, a tiling pattern's cell, a Type 3 glyph description or an
    /// annotation's appearance — §7.8.2's "self-contained graphical elements".
    SelfContained,
}

/// One `/Contents` part.
#[derive(Debug)]
struct Part {
    /// Which part of `/Contents`, counting from zero, for the report.
    index: usize,
    /// Where its bytes come from.
    source: PartSource,
    /// The `/Filter` names it declared, for the report.
    filters: Vec<String>,
    /// How many decoded bytes it has produced, which is [`ContentIssue::Damaged`]'s `kept`.
    kept: usize,
    /// The object `/Contents` names it as, where it names one by reference.
    object: Option<ObjectId>,
    /// Where its bytes end in the whole stream, once they have; see [`ContentReader::offset`].
    ended_at: Option<usize>,
}

/// Where one part's decoded bytes come from.
#[derive(Debug)]
enum PartSource {
    /// Decoded whole, by the route every other caller takes.
    Bytes {
        /// The decoded bytes.
        data: Arc<[u8]>,
        /// How many of them have been handed over.
        at: usize,
    },
    /// Inflated a window at a time.
    Pumped(pdf_syntax::Pump),
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "cursor arithmetic inside one buffer whose length bounds every index, and \
              counters bounded by `limit`; every slice access uses `get` and every step is \
              checked against `buffer.len()` or `filled` before it is taken"
)]
impl Window {
    /// An empty window under `limit`.
    fn new(limit: usize) -> Self {
        Self {
            parts: Vec::new(),
            index: 0,
            buffer: vec![0u8; WINDOW],
            filled: 0,
            at: 0,
            total: 0,
            limit,
            separator: false,
            shape: Shape::Contents,
            exhausted: false,
            in_comment: false,
            issues: Vec::new(),
        }
    }

    /// A window over one of §7.8.2's other four content streams, which has exactly one part.
    ///
    /// The part index is zero because there is one, and `ContentIssue` is Table 31's noun —
    /// so the issues this window raises are translated by the interpreter into the vocabulary
    /// the four are reported in, and never reach a page's own `/Contents` report. See
    /// `Interpreter::run`.
    fn single(
        pumping: Pumping,
        data: pdf_syntax::SharedBytes,
        filters: Vec<String>,
        limit: usize,
    ) -> Self {
        let mut window = Self::new(limit);
        window.shape = Shape::SelfContained;
        window.parts.push(Part {
            index: 0,
            source: PartSource::Pumped(pdf_syntax::Pump::new(pumping, data, limit)),
            filters,
            kept: 0,
            object: None,
            ended_at: None,
        });
        window
    }

    /// A window with no parts, over a decode the document has already read to `limit`.
    ///
    /// **The report is the whole of it.** [`Window::refill`] raises exactly this issue when a
    /// window reaches the bound, so a read served from
    /// [`pdf_syntax::Document::window_found_nothing`]'s memory says what the read that learnt
    /// the fact said, in the same words and with the same number — and produces the same
    /// nothing, because the memory is only recorded for a run that produced nothing.
    fn refused(limit: usize) -> Self {
        let mut window = Self::new(limit);
        window.shape = Shape::SelfContained;
        window.exhausted = true;
        window
            .issues
            .push(ContentIssue::TooLarge { part: None, limit });
        window
    }

    /// Adds one `/Contents` part, or reports why it contributes nothing.
    fn push(
        &mut self,
        document: &Document,
        stream: &Stream,
        index: usize,
        object: Option<ObjectId>,
    ) {
        let source = match document.stream_source(stream) {
            Ok(StreamSource::Whole(decoded)) => {
                // §7.4.1's filter was invoked and stopped short of the end. What it did
                // produce goes on the page; that it is not all of it goes in the report.
                if let Some(damage) = decoded.damage {
                    self.issues.push(ContentIssue::Damaged {
                        index,
                        damage,
                        kept: decoded.data.len(),
                        filters: filter_names(document, &stream.dict),
                    });
                }
                PartSource::Bytes {
                    data: decoded.data,
                    at: 0,
                }
            }
            // The `Decoding` is dropped here rather than kept, and that is the scope of ADR
            // 0646 rather than an omission: Table 31 makes the array's parts "a single stream"
            // and the bound is over the concatenation, so a window that reaches it has not
            // named *which* part outgrew it. A page's `/Contents` is also read once per render
            // rather than once per site, which is the population §7.8.2's other four are in.
            Ok(StreamSource::Pumped { pump, .. }) => PartSource::Pumped(pump),
            // Two ways to reach the same fact, so one arm. The first is a part the document has
            // already read to the bound, which it can only know of one of §7.8.2's other four —
            // a page's own `/Contents` never reaches this half. The second is a bound refusing
            // this part; the filter chain did not fail to work, and saying "undecodable" of a
            // stream this reader can decode perfectly well would put a limit of ours into a
            // sentence about the file.
            Ok(StreamSource::Refused { limit })
            | Err(StreamRefusal::Filter {
                why: pdf_syntax::FilterRefusal::TooLarge { limit },
                ..
            }) => {
                self.issues.push(ContentIssue::TooLarge {
                    part: Some(index),
                    limit,
                });
                return;
            }
            Err(_) => {
                self.issues.push(ContentIssue::Undecodable {
                    index,
                    filters: filter_names(document, &stream.dict),
                });
                return;
            }
        };
        self.parts.push(Part {
            index,
            source,
            filters: filter_names(document, &stream.dict),
            kept: 0,
            object,
            ended_at: None,
        });
    }

    /// The next token, refilling and growing the buffer as the stream needs.
    ///
    /// **The first arm is the whole stream but its boundaries**, and it is written out rather
    /// than left to the loop below because this is the hottest path in the program: a token
    /// that ends *before* the end of what is buffered is a token no boundary touched,
    /// whichever kind it is — the lexer stopped because it read the byte that ends it — and a
    /// comment it skipped over ended for the same reason. So an ordinary token costs one
    /// comparison more than lexing a whole buffer did, and the second pass below is paid by
    /// the 2 258 tokens that straddle a refill rather than by the 20 834 587 that do not.
    ///
    /// Under [`Strings::StepOver`] a string the buffer ends is stepped over in the same arm, and for
    /// the same reason: it ends inside what is buffered, so no boundary cut it, and the white space
    /// and comments before it all ended inside the buffer too — moving the cursor past it leaves no
    /// comment open behind it. One the buffer does not end is lexed as any other token.
    #[inline]
    fn with_operand<const KEEPS_LEXING: bool, T>(
        &mut self,
        strings: Strings,
        runs: Runs,
        repairs: &mut Vec<&'static RepairClass>,
        mut record: Option<&mut Record>,
        read: impl FnOnce(Option<Token<'_>>) -> T,
    ) -> T {
        if !self.in_comment && self.filled.saturating_sub(self.at) >= SLACK {
            // not a repair: `filled` is this window's own count of the bytes its buffer holds,
            // never past the buffer.
            let bytes = self.buffer.get(..self.filled).unwrap_or_default();
            let mut lexer = Lexer::at(bytes, self.at);
            if strings == Strings::StepOver {
                lexer.skip_whitespace();
                if let Some(end) = string_end(bytes, lexer.position(), false) {
                    self.at = end;
                    if KEEPS_LEXING && let Some(record) = record {
                        record.spoilt = true;
                    }
                    return read(Some(Token::String(Vec::new())));
                }
            }
            let token = match strings {
                Strings::StepOver => content_token_at_cursor(&mut lexer, runs),
                Strings::Read => next_content_token(&mut lexer, runs),
            };
            let end = lexer.position();
            if end < self.filled {
                keep_repairs(&lexer, repairs);
                if KEEPS_LEXING && let Some(record) = record.as_deref_mut() {
                    let base = self.total - self.filled;
                    record.fold(bytes, self.at, &lexer, token.as_ref(), base, &self.parts);
                }
                self.at = end;
                return read(token);
            }
        }
        self.settle_then::<KEEPS_LEXING, T>(runs, repairs, record, read)
    }

    /// The rest of [`Self::with_operand`]: refilling, growing and the two boundary cases.
    ///
    /// Split out so that the arm above stays a leaf, and cold because it runs once per refill.
    #[cold]
    fn settle_then<const KEEPS_LEXING: bool, T>(
        &mut self,
        runs: Runs,
        repairs: &mut Vec<&'static RepairClass>,
        record: Option<&mut Record>,
        read: impl FnOnce(Option<Token<'_>>) -> T,
    ) -> T {
        loop {
            self.settle();
            // A token that ends exactly where the buffer does may have been cut by the
            // boundary, so where there is more it is lexed again once there is. The token
            // from this pass is deliberately dropped rather than returned: it may be half a
            // string, and only the second pass — over a buffer the refill has completed —
            // knows that it is not.
            let whole = self.exhausted || {
                // not a repair: `filled` is this window's own count of the bytes its buffer holds,
                // never past the buffer.
                let mut lexer =
                    Lexer::at(self.buffer.get(..self.filled).unwrap_or_default(), self.at);
                let seen = lexer.next_token().is_some();
                seen && lexer.position() < self.filled
            };
            if whole {
                break;
            }
            if !self.widen() {
                // Nothing more can be brought in and the token still reaches the end of the
                // buffer: it is longer than [`CEILING`]. Said out loud and stepped over,
                // because a buffer cannot hold it and a silent truncation would put bytes the
                // file never wrote in front of the interpreter (ADR 0306's lesson).
                if self.exhausted {
                    break;
                }
                self.issues
                    .push(ContentIssue::TokenTooLong { limit: CEILING });
                self.drop_token();
            }
        }
        // not a repair: `filled` is this window's own count of the bytes its buffer holds, never
        // past the buffer.
        let bytes = self.buffer.get(..self.filled).unwrap_or_default();
        let mut lexer = Lexer::at(bytes, self.at);
        let token = next_content_token(&mut lexer, runs);
        keep_repairs(&lexer, repairs);
        if KEEPS_LEXING && let Some(record) = record {
            let base = self.total - self.filled;
            record.fold(bytes, self.at, &lexer, token.as_ref(), base, &self.parts);
        }
        self.at = lexer.position();
        read(token)
    }

    /// Steps over a token no buffer of [`CEILING`] bytes can hold.
    ///
    /// A string is stepped over to its own end, by the grammar that ends it: §7.3.4.2's
    /// literal string at the right parenthesis that balances its first — "\[b]alanced pairs of
    /// parentheses within a string require no special treatment" — with a REVERSE SOLIDUS
    /// escaping the byte after it, and §7.3.4.3's hexadecimal string at its `>`. Both hold white
    /// space, so stepping to the next white-space byte instead would read the rest of the string
    /// as content: operators the producer wrote as a string's bytes would draw, and every `(` in
    /// it would open another string this buffer cannot hold — a lex of [`CEILING`] bytes each,
    /// which made a fourteen-kilobyte file a minute's work (ADR 1424). Every other token ends at
    /// white space, which §7.2.3 makes the one thing that ends every kind of token. Either way the
    /// stream is refilled until the end is found or the stream ends, and what is stepped over is
    /// reported by the caller; nothing here is silent.
    fn drop_token(&mut self) {
        match (
            self.buffer.get(self.at).copied(),
            self.buffer.get(self.at.saturating_add(1)).copied(),
        ) {
            (Some(b'('), _) => return self.drop_literal_string(),
            (Some(b'<'), Some(second)) if second != b'<' => return self.drop_hexadecimal_string(),
            _ => {}
        }
        loop {
            let found = self.buffer.get(self.at..self.filled).and_then(|rest| {
                rest.iter()
                    .position(|&byte| pdf_syntax::lexer::is_whitespace(byte))
            });
            if let Some(offset) = found {
                self.at += offset;
                return;
            }
            self.at = self.filled;
            if !self.pull() {
                return;
            }
        }
    }

    /// [`Self::drop_token`] for a literal string: past the right parenthesis that balances the
    /// one at the cursor, or to the end of the stream where none does.
    ///
    /// The depth and a pending escape carry across refills, which is what makes this one pass
    /// over the string however many buffers it spans.
    fn drop_literal_string(&mut self) {
        let mut end = LiteralStringEnd::default();
        loop {
            // not a repair: `at..filled` is this window's cursor and fill, both within its buffer;
            // an empty slice is no bytes held.
            let rest = self.buffer.get(self.at..self.filled).unwrap_or_default();
            if let Some(offset) = end.read(rest) {
                self.at += offset;
                return;
            }
            self.at = self.filled;
            if !self.pull() {
                return;
            }
        }
    }

    /// [`Self::drop_token`] for a hexadecimal string: past its `>`, or to the end of the stream.
    fn drop_hexadecimal_string(&mut self) {
        loop {
            let found = self
                .buffer
                .get(self.at..self.filled)
                .and_then(hexadecimal_string_end);
            if let Some(offset) = found {
                self.at += offset;
                return;
            }
            self.at = self.filled;
            if !self.pull() {
                return;
            }
        }
    }

    /// Puts the cursor on the first byte of a token, refilling across comments and white
    /// space, and leaves [`SLACK`] bytes ahead of it wherever the stream has them.
    fn settle(&mut self) {
        loop {
            if self.in_comment {
                // §7.2.4: a comment runs to the end of the line. One that the buffer cut is
                // still a comment, and reading its tail as content is how a window-fed lexer
                // silently changes a page.
                // not a repair: `at..filled` is this window's cursor and fill, both within its
                // buffer; an empty slice is no bytes held.
                let rest = self.buffer.get(self.at..self.filled).unwrap_or_default();
                if let Some(offset) = rest.iter().position(|&byte| byte == b'\n' || byte == b'\r') {
                    self.at += offset;
                    self.in_comment = false;
                } else {
                    self.at = self.filled;
                    if !self.pull() {
                        return;
                    }
                    continue;
                }
            }

            let before = self.at;
            // not a repair: `filled` is this window's own count of the bytes its buffer holds,
            // never past the buffer.
            let mut lexer = Lexer::at(self.buffer.get(..self.filled).unwrap_or_default(), self.at);
            lexer.skip_whitespace();
            self.at = lexer.position();
            if self.exhausted {
                return;
            }
            if self.at >= self.filled {
                // The run reaches the end of what is buffered, so it may continue past it —
                // and if it ended inside a comment, so does the comment.
                // not a repair: `before..at` are this window's own positions in its buffer, never
                // past it.
                self.in_comment =
                    comment_open(self.buffer.get(before..self.at).unwrap_or_default());
                if !self.pull() {
                    return;
                }
                continue;
            }
            if self.filled - self.at < SLACK && self.pull() {
                continue;
            }
            return;
        }
    }

    /// Compacts what is left and refills, returning whether anything new arrived.
    fn pull(&mut self) -> bool {
        if self.exhausted {
            return false;
        }
        if self.at > 0 {
            self.buffer.copy_within(self.at..self.filled, 0);
            self.filled -= self.at;
            self.at = 0;
        }
        let before = self.filled;
        self.refill();
        self.filled > before
    }

    /// The same, growing the buffer up to [`CEILING`] where compacting freed nothing.
    ///
    /// Returns whether the buffer now holds more than it did.
    fn widen(&mut self) -> bool {
        if self.pull() {
            return true;
        }
        if self.exhausted || self.buffer.len() >= CEILING {
            return false;
        }
        let grown = self.buffer.len().saturating_mul(2).min(CEILING);
        self.buffer.resize(grown, 0);
        let before = self.filled;
        self.refill();
        self.filled > before
    }

    /// Fills the tail of the buffer from the parts.
    fn refill(&mut self) {
        while self.filled < self.buffer.len() && !self.exhausted {
            // Table 31 makes the array of parts "a single stream", so the bound one stream
            // gets is the bound the array gets — and under a window that is the only bound
            // left to apply, because there is no per-part allocation to bound any more. ADR
            // 0362's consequence, carried out.
            let allowed = self.limit.saturating_sub(self.total);
            if allowed == 0 {
                self.issues.push(ContentIssue::TooLarge {
                    part: None,
                    limit: self.limit,
                });
                self.exhausted = true;
                return;
            }
            let room = (self.buffer.len() - self.filled).min(allowed);
            match self.produce(room) {
                Some(wrote) => {
                    self.filled += wrote;
                    self.total += wrote;
                }
                None => return,
            }
        }
    }

    /// Writes at most `room` bytes into the tail of the buffer.
    ///
    /// `None` where this part had nothing more to give and the next one has been started, or
    /// where the content has ended; `Some(0)` where the decoder took input without producing
    /// output, which is progress of a kind the caller must keep asking through.
    fn produce(&mut self, room: usize) -> Option<usize> {
        if self.separator {
            // Table 31: the parts are concatenated "with at least one white-space character
            // added between the streams' data". The byte is written where the part ends
            // rather than where the next one begins, so that a `/Contents` of one part reads
            // exactly as `Page::content_with_report` has always assembled it.
            self.separator = false;
            *self.buffer.get_mut(self.filled)? = b'\n';
            return Some(1);
        }
        // The part, the buffer and the report are three fields of one structure, and the
        // pump writes into the second while reading the first — so they are taken apart here
        // rather than reached through `self`, and what the part *ended* is decided afterwards.
        let Self {
            parts,
            index,
            buffer,
            filled,
            issues,
            shape,
            ..
        } = self;
        let Some(part) = parts.get_mut(*index) else {
            self.exhausted = true;
            return None;
        };
        let out = buffer.get_mut(*filled..filled.saturating_add(room))?;
        let (wrote, ended) = match &mut part.source {
            PartSource::Bytes { data, at } => {
                // not a repair: `at` is this part's own cursor into the bytes it holds; an empty
                // rest is the part's end.
                let left = data.get(*at..).unwrap_or_default();
                let take = left.len().min(out.len());
                out.get_mut(..take)?.copy_from_slice(left.get(..take)?);
                *at += take;
                part.kept += take;
                (take, *at >= data.len())
            }
            PartSource::Pumped(pump) => match pump.pump(out) {
                Pumped::Wrote(wrote) => {
                    part.kept += wrote;
                    (wrote, false)
                }
                Pumped::Ended(wrote) => {
                    part.kept += wrote;
                    (wrote, true)
                }
                Pumped::Damaged(wrote, damage) => {
                    part.kept += wrote;
                    // A part *nothing* came out of is not damage but a refusal: it is the
                    // case `flate` answers with `FilterRefusal::Corrupt`, which
                    // `Page::content_with_report` has always reported as undecodable.
                    issues.push(if part.kept == 0 {
                        ContentIssue::Undecodable {
                            index: part.index,
                            filters: part.filters.clone(),
                        }
                    } else {
                        ContentIssue::Damaged {
                            index: part.index,
                            damage,
                            kept: part.kept,
                            filters: part.filters.clone(),
                        }
                    });
                    (wrote, true)
                }
                // The part's stages together reached the bound before its filter's own end (ADR
                // 9041): the refusal the whole-buffer route names `FilterRefusal::TooLarge`, said
                // as `push` says that one for a page's part, and as the window's own bound says it
                // for one of the other four, whose read has one part.
                Pumped::TooLarge { limit } => {
                    issues.push(ContentIssue::TooLarge {
                        part: (*shape == Shape::Contents).then_some(part.index),
                        limit,
                    });
                    (0, true)
                }
            },
        };
        if ended {
            self.end_part(self.total + wrote);
        }
        Some(wrote)
    }

    /// Moves to the next part, the one before it having ended `at` bytes into the whole stream,
    /// owing the white space Table 31 puts between them.
    fn end_part(&mut self, at: usize) {
        if let Some(part) = self.parts.get_mut(self.index) {
            part.ended_at = Some(at);
        }
        self.index += 1;
        self.separator = self.shape == Shape::Contents;
    }

    /// See [`ContentReader::offset`]: every byte produced, less those still ahead of the cursor.
    fn offset(&self) -> usize {
        self.total - (self.filled - self.at)
    }

    /// See [`ContentReader::lookahead`].
    fn lookahead(&mut self, want: usize) -> (&[u8], bool) {
        while self.filled - self.at < want && !self.exhausted {
            if self.at > 0 {
                self.buffer.copy_within(self.at..self.filled, 0);
                self.filled -= self.at;
                self.at = 0;
            }
            if self.filled >= self.buffer.len() {
                if self.buffer.len() >= want {
                    break;
                }
                self.buffer.resize(want, 0);
            }
            let before = self.filled;
            self.refill();
            if self.filled == before {
                break;
            }
        }
        let held = self.filled - self.at;
        // not a repair: `at..end` is this window's cursor and fill, both within its buffer.
        let end = self.filled.min(self.at.saturating_add(want));
        (
            self.buffer.get(self.at..end).unwrap_or_default(),
            self.exhausted && held <= want,
        )
    }

    /// See [`ContentReader::skip`].
    fn skip(&mut self, count: usize) {
        let mut left = count;
        while left > 0 {
            let here = (self.filled - self.at).min(left);
            self.at += here;
            left -= here;
            if left > 0 && !self.pull() {
                return;
            }
        }
        // A buffer grown for one inline image is not kept: the window is what the rest of
        // the stream is read through.
        if self.buffer.len() > CEILING {
            self.buffer.copy_within(self.at..self.filled, 0);
            self.filled -= self.at;
            self.at = 0;
            self.buffer.truncate(self.filled.max(WINDOW));
            self.buffer.shrink_to_fit();
        }
    }

    /// See [`ContentReader::read_to_end`].
    fn read_to_end_within(&mut self, most: usize) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        loop {
            // not a repair: `at..filled` is this window's cursor and fill, both within its buffer.
            out.extend_from_slice(self.buffer.get(self.at..self.filled).unwrap_or_default());
            self.at = self.filled;
            if out.len() > most {
                return None;
            }
            if !self.pull() {
                return Some(out);
            }
        }
    }

    fn read_to_end(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        loop {
            // not a repair: `at..filled` is this window's cursor and fill, both within its buffer.
            out.extend_from_slice(self.buffer.get(self.at..self.filled).unwrap_or_default());
            self.at = self.filled;
            if !self.pull() {
                return out;
            }
        }
    }

    /// See [`ContentReader::extend_within`].
    ///
    /// The window's buffer and `out` change places for the refill, so the decoder writes straight
    /// into `out`'s tail; what the window held before is moved across first.
    fn extend_within(&mut self, out: &mut Vec<u8>, upto: usize) -> bool {
        // not a repair: `at..filled` is this window's cursor and fill, and `take` is no longer than
        // what they hold.
        let held = self.buffer.get(self.at..self.filled).unwrap_or_default();
        let take = held.len().min(upto.saturating_sub(out.len()));
        out.extend_from_slice(held.get(..take).unwrap_or_default());
        self.at += take;
        if self.at < self.filled {
            return true;
        }
        self.at = 0;
        self.filled = 0;
        if out.len() >= upto {
            return !self.exhausted;
        }
        std::mem::swap(&mut self.buffer, out);
        self.filled = self.buffer.len();
        // The room is zeroed a step at a time rather than all at once, so the decoder writes over
        // bytes that are still in the cache: the zeroing is what safe code pays for handing a
        // decoder room, and a step keeps it from being a second pass over memory.
        while self.filled < upto && !self.exhausted {
            let step = upto.min(self.filled.saturating_add(STEP_IN_PLACE));
            self.buffer.resize(step, 0);
            let before = self.filled;
            self.refill();
            // A refill returns short only where the stream has ended or reached its bound.
            if self.filled == before {
                break;
            }
        }
        self.buffer.truncate(self.filled);
        std::mem::swap(&mut self.buffer, out);
        self.filled = 0;
        self.at = 0;
        !self.exhausted
    }

    /// See [`ContentReader::progress`].
    fn progress(&self) -> Option<(usize, usize)> {
        if self.shape != Shape::Contents {
            return None;
        }
        Some(self.parts.iter().fold((0, 0), |(taken, held), part| {
            let (more, of) = match &part.source {
                PartSource::Bytes { data, at } => (*at, data.len()),
                PartSource::Pumped(pump) => pump.taken(),
            };
            (taken.saturating_add(more), held.saturating_add(of))
        }))
    }
}

/// §7.3.4.2's end of a literal string, found over one slice or several.
///
/// "Balanced pairs of parentheses within a string require no special treatment", and a REVERSE
/// SOLIDUS makes the byte after it part of the string whatever it is — which is everything the
/// lexer's own reading decides the end by: its octal digits and line continuations are bytes
/// that are never a parenthesis. The depth and a pending escape carry from one slice to the
/// next, so a string spanning refills is one pass.
#[derive(Debug, Default)]
struct LiteralStringEnd {
    depth: usize,
    escaped: bool,
}

impl LiteralStringEnd {
    /// Reads `bytes`, the first of which is the string's opening parenthesis where this is the
    /// first slice, and returns the offset just past the parenthesis that balances it.
    fn read(&mut self, bytes: &[u8]) -> Option<usize> {
        for (offset, &byte) in bytes.iter().enumerate() {
            if self.escaped {
                self.escaped = false;
                continue;
            }
            match byte {
                b'\\' => self.escaped = true,
                b'(' => self.depth = self.depth.saturating_add(1),
                b')' => {
                    self.depth = self.depth.saturating_sub(1);
                    if self.depth == 0 {
                        return Some(offset.saturating_add(1));
                    }
                }
                _ => {}
            }
        }
        None
    }
}

/// The offset just past §7.3.4.3's closing `>` in `bytes`, which begin at or after the opening
/// one: the lexer ends a hexadecimal string at the first `>` whatever precedes it.
fn hexadecimal_string_end(bytes: &[u8]) -> Option<usize> {
    bytes
        .iter()
        .position(|&byte| byte == b'>')
        .map(|offset| offset.saturating_add(1))
}

/// Whether the operand loop will read the bytes of the strings it is lent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Strings {
    /// Every string is lexed and lent whole.
    Read,
    /// A string is stepped over and lent empty, because nothing that could take it will read it.
    StepOver,
}

/// Where the string that begins at `start` ends, or `None` where no string begins there or the
/// bytes do not hold its end and more may arrive.
///
/// The lexer's own reading of §7.3.4: a `(` opens a literal string and a `<` that is not half of
/// `<<` a hexadecimal one. A string the bytes do not end is ended at their end where `whole` says
/// they are all there is, which is where the lexer ends it.
#[inline]
fn string_end(bytes: &[u8], start: usize, whole: bool) -> Option<usize> {
    // not a repair: `start` is the caller's offset into the bytes it holds; past their end no
    // string begins, which the match answers with `None`.
    let rest = bytes.get(start..).unwrap_or_default();
    let end = match rest {
        [b'(', ..] => LiteralStringEnd::default().read(rest),
        [b'<', second, ..] if *second != b'<' => hexadecimal_string_end(rest),
        [b'<'] => hexadecimal_string_end(rest),
        _ => return None,
    };
    match end {
        Some(offset) => Some(start.saturating_add(offset)),
        None if whole => Some(bytes.len()),
        None => None,
    }
}

/// Keeps the classes of the repairs `lexer` made, once each.
///
/// One length test per token where the token was well formed, which is every token of every
/// stream but a damaged one; the rest is out of line.
#[inline]
fn keep_repairs(lexer: &Lexer<'_>, into: &mut Vec<&'static RepairClass>) {
    if !lexer.repairs().is_empty() {
        keep_each_repair(lexer, into);
    }
}

/// The out-of-line half of [`keep_repairs`].
#[cold]
fn keep_each_repair(lexer: &Lexer<'_>, into: &mut Vec<&'static RepairClass>) {
    for repair in lexer.repairs() {
        if !into.iter().any(|kept| std::ptr::eq(*kept, repair.class)) {
            into.push(repair.class);
        }
    }
}

/// The next token of a content stream: the lexer's, except where a salvage swallowed an operator.
///
/// `5f` is one token under ISO 32000-2 §7.2.3 — `f` is a regular character and a token ends
/// only at a delimiter or white space — and under §7.3.3 it spells no number. The lexer reads
/// it as `5` all the same and records what it dropped ([`pdf_syntax::lexer::Salvage`]), because
/// `12pt` has the same shape and a content stream that writes a unit after a number still has
/// to draw. So far the two are indistinguishable, and clause 7 offers nothing to tell them
/// apart: both are runs of regular characters that spell no object.
///
/// **What separates them is §7.8.2, and it is what the dropped tail *is*.** The clause defines
/// an operator as "a PDF keyword specifying some action that shall be performed", and says of
/// one a reader meets and does not recognise that "an error shall occur". A tail that is one of
/// §8.2 Table 50's operator names is an action the producer wrote and the salvage threw away:
/// `5f` was a fill, `0g` a colour, `2w` a line width, and reading the number while dropping the
/// action paints less than the producer specified and says nothing — the silence trap 5 forbids.
/// A tail that names no operator — `pt`, `e`, `.3`, `-2` — is a spelling, and dropping it costs
/// no action; the salvage stands, as ADR 0303 left it.
///
/// So where the tail names an operator, the interpreter is handed the whole run as the keyword
/// §7.2.3 makes it, and its own dispatch reports `Unsupported::Operator` for `5f` exactly as it
/// does for any other keyword it does not know. The number is not offered beside it: §7.3.3 does
/// not spell `5f`, and an operand rescued from a run that also lost an operator would be half of
/// a statement whose other half was refused. ADR 1004 has the calibration in both directions.
///
/// The vocabulary is the standard's, not this interpreter's: a run that swallowed an operator
/// this tree does not implement has still swallowed one, and the report names the run either
/// way. Under [`Runs::AsWritten`] every salvaged run is handed over whole, whatever its tail.
fn next_content_token<'b>(lexer: &mut Lexer<'b>, runs: Runs) -> Option<Token<'b>> {
    let token = lexer.next_token()?;
    Some(unsalvaged(lexer, token, runs))
}

/// `next_content_token` where the white space and comments before the token are already
/// skipped: see [`Lexer::token_at_cursor`].
fn content_token_at_cursor<'b>(lexer: &mut Lexer<'b>, runs: Runs) -> Option<Token<'b>> {
    let token = lexer.token_at_cursor()?;
    Some(unsalvaged(lexer, token, runs))
}

/// The token just read, or the whole run where `next_content_token`'s rule, or `runs`, says
/// the salvage does not stand. The mode is asked only of a salvaged token, so a number §7.3.3
/// spells pays nothing for it.
///
/// Under [`Runs::AsWritten`] an integer too large for `i64` is handed over whole as well
/// ([`Lexer::integer_out_of_range`]): a reader that draws takes the nearest real, and a validator
/// needs to know the file wrote an integer, which ISO 19005's limits bound differently from a
/// real (ADR 3393).
fn unsalvaged<'b>(lexer: &Lexer<'b>, token: Token<'b>, runs: Runs) -> Token<'b> {
    match lexer.salvaged() {
        Some(salvage) if runs == Runs::AsWritten || !draws_the_salvage(salvage) => {
            Token::Keyword(salvage.run)
        }
        None if runs == Runs::AsWritten => {
            lexer.integer_out_of_range().map_or(token, Token::Keyword)
        }
        _ => token,
    }
}

/// Whether a reader that draws reads `salvage` as the number the lexer read off its front.
///
/// `next_content_token`'s rule, asked by one more caller: an archival conversion that writes
/// the number this reader draws in place of the run (`pdf_transform`'s `content-as-drawn`, ADR
/// 2638) has to write exactly the runs this reader salvages and no other, so it asks here rather
/// than restating which tails are ISO 32000-2 §8.2 Table 50's operators.
#[must_use]
pub fn draws_the_salvage(salvage: pdf_syntax::lexer::Salvage<'_>) -> bool {
    !names_an_operator(salvage.dropped)
}

/// Whether `word` is one of the operators ISO 32000-2 §8.2 Table 50 catalogues.
///
/// The compatibility pair `BX`/`EX` counts because a run that swallowed one has lost a *section
/// boundary*, which is worse than losing a mark.
fn names_an_operator(word: &[u8]) -> bool {
    Operator::of(word).is_some()
}

/// An operator of ISO 32000-2's Table 50, recognised once from the bytes the file wrote.
///
/// Table 50 ("Operator categories") lists every operator a content stream can state, and
/// [`Operator::of`] is the one place their spellings are matched. Everything the loop asks
/// about an operator afterwards — how many operands its table gives it
/// ([`Operator::operand_count`]), whether §8.6.8's intercept drops it ([`Operator::is_colour`]),
/// and which arm of the dispatch runs it — reads this value rather than the bytes again.
///
/// **Why a value rather than the bytes, and what it costs to read.** A value asked three times
/// an operator — the operand count twice and the dispatch once — is one match, where the bytes
/// were a copy into a [`Word`] and three: on the owner's `demo_heavy_engineering_A1.pdf`, whose
/// 28 992 212 operators are most of a 278-megabyte stream, those were 2.24 G of the page's 44.68 G
/// instructions (ADR 1849). The cost to a reader is one name per operator,
/// and each variant's documentation names the operator it is and the table that defines it, so
/// "what does `B*` do" is found by its spelling in [`Operator::of`] and then its arm.
///
/// Two of the table's entries are not as it prints them. Its shading row reads `Sh`, and the
/// operator §8.7.4.4 Table 76 defines is `sh` — Errata Collection 3's Issue #80 strikes the
/// capital, and every content stream in the world agrees with the erratum; and its marked-content
/// row points at Table 351, a data dictionary's entries, where the operators are Table 352's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Operator {
    /// `q`, Table 56: save the graphics state.
    Save,
    /// `Q`, Table 56: restore the graphics state.
    Restore,
    /// `cm`, Table 56: concatenate a matrix to the current transformation matrix.
    Concatenate,
    /// `gs`, Table 56: set parameters from a graphics state parameter dictionary.
    ExtGState,
    /// `w`, Table 56: set the line width.
    LineWidth,
    /// `J`, Table 56: set the line cap style.
    LineCap,
    /// `j`, Table 56: set the line join style.
    LineJoin,
    /// `M`, Table 56: set the miter limit.
    MiterLimit,
    /// `d`, Table 56: set the line dash pattern.
    Dash,
    /// `ri`, Table 56: set the colour rendering intent.
    RenderingIntent,
    /// `i`, Table 56: set the flatness tolerance.
    Flatness,
    /// `m`, Table 58: begin a new subpath.
    MoveTo,
    /// `l`, Table 58: append a straight line segment.
    LineTo,
    /// `c`, Table 58: append a curved segment with two control points.
    CurveTo,
    /// `v`, Table 58: append a curved segment whose first control point is the current point.
    CurveInitialReplicated,
    /// `y`, Table 58: append a curved segment whose second control point is its final point.
    CurveFinalReplicated,
    /// `h`, Table 58: close the current subpath.
    ClosePath,
    /// `re`, Table 58: append a rectangle as a complete subpath.
    Rectangle,
    /// `S`, Table 59: stroke the path.
    Stroke,
    /// `s`, Table 59: close and stroke the path.
    CloseStroke,
    /// `f`, Table 59: fill the path by the nonzero winding number rule.
    Fill,
    /// `F`, Table 59: fill the path by the nonzero winding number rule, the obsolete spelling of f.
    FillObsolete,
    /// `f*`, Table 59: fill the path by the even-odd rule.
    FillEvenOdd,
    /// `B`, Table 59: fill by the nonzero winding number rule, then stroke.
    FillStroke,
    /// `B*`, Table 59: fill by the even-odd rule, then stroke.
    FillStrokeEvenOdd,
    /// `b`, Table 59: close, fill by the nonzero winding number rule, then stroke.
    CloseFillStroke,
    /// `b*`, Table 59: close, fill by the even-odd rule, then stroke.
    CloseFillStrokeEvenOdd,
    /// `n`, Table 59: end the path without filling or stroking it.
    EndPath,
    /// `W`, Table 60: clip by the nonzero winding number rule.
    Clip,
    /// `W*`, Table 60: clip by the even-odd rule.
    ClipEvenOdd,
    /// `BT`, Table 105: begin a text object.
    BeginText,
    /// `ET`, Table 105: end a text object.
    EndText,
    /// `Tc`, Table 103: set the character spacing.
    CharSpacing,
    /// `Tw`, Table 103: set the word spacing.
    WordSpacing,
    /// `Tz`, Table 103: set the horizontal scaling.
    HorizontalScaling,
    /// `TL`, Table 103: set the text leading.
    Leading,
    /// `Tf`, Table 103: set the text font and size.
    Font,
    /// `Tr`, Table 103: set the text rendering mode.
    RenderMode,
    /// `Ts`, Table 103: set the text rise.
    Rise,
    /// `Td`, Table 106: move to the start of the next line.
    MoveText,
    /// `TD`, Table 106: move to the start of the next line and set the leading.
    MoveTextSetLeading,
    /// `Tm`, Table 106: set the text matrix and the text line matrix.
    TextMatrix,
    /// `T*`, Table 106: move to the start of the next line by the leading.
    NextLine,
    /// `Tj`, Table 107: show a string.
    ShowText,
    /// `TJ`, Table 107: show strings with individual glyph positioning.
    ShowTextAdjusted,
    /// `'`, Table 107: move to the next line and show a string.
    NextLineShowText,
    /// `"`, Table 107: set word and character spacing, move to the next line and show a string.
    NextLineShowTextSpaced,
    /// `d0`, Table 111: set a Type 3 glyph's width.
    GlyphWidth,
    /// `d1`, Table 111: set a Type 3 glyph's width and bounding box, and declare it uncoloured.
    GlyphWidthAndBox,
    /// `CS`, Table 73: set the stroking colour space.
    StrokeColourSpace,
    /// `cs`, Table 73: set the nonstroking colour space.
    FillColourSpace,
    /// `SC`, Table 73: set the stroking colour.
    StrokeColour,
    /// `SCN`, Table 73: set the stroking colour, in any colour space.
    StrokeColourN,
    /// `sc`, Table 73: set the nonstroking colour.
    FillColour,
    /// `scn`, Table 73: set the nonstroking colour, in any colour space.
    FillColourN,
    /// `G`, Table 73: set the stroking colour space to `DeviceGray` and the colour.
    StrokeGray,
    /// `g`, Table 73: set the nonstroking colour space to `DeviceGray` and the colour.
    FillGray,
    /// `RG`, Table 73: set the stroking colour space to `DeviceRGB` and the colour.
    StrokeRgb,
    /// `rg`, Table 73: set the nonstroking colour space to `DeviceRGB` and the colour.
    FillRgb,
    /// `K`, Table 73: set the stroking colour space to `DeviceCMYK` and the colour.
    StrokeCmyk,
    /// `k`, Table 73: set the nonstroking colour space to `DeviceCMYK` and the colour.
    FillCmyk,
    /// `sh`, Table 76: paint an area defined by a shading pattern.
    Shade,
    /// `BI`, Table 90: begin an inline image object.
    BeginImage,
    /// `ID`, Table 90: begin the data of an inline image.
    ImageData,
    /// `EI`, Table 90: end an inline image object.
    EndImage,
    /// `Do`, Table 86: invoke a named `XObject`.
    XObject,
    /// `MP`, Table 352: define a marked-content point.
    MarkPoint,
    /// `DP`, Table 352: define a marked-content point with a property list.
    MarkPointProperties,
    /// `BMC`, Table 352: begin a marked-content sequence.
    BeginMarked,
    /// `BDC`, Table 352: begin a marked-content sequence with a property list.
    BeginMarkedProperties,
    /// `EMC`, Table 352: end a marked-content sequence.
    EndMarked,
    /// `BX`, Table 33: begin a compatibility section.
    BeginCompatibility,
    /// `EX`, Table 33: end a compatibility section.
    EndCompatibility,
}

impl Operator {
    /// Every operator Table 50 lists, in its order.
    #[cfg(test)]
    pub(super) const ALL: [Self; 73] = [
        Self::Save,
        Self::Restore,
        Self::Concatenate,
        Self::ExtGState,
        Self::LineWidth,
        Self::LineCap,
        Self::LineJoin,
        Self::MiterLimit,
        Self::Dash,
        Self::RenderingIntent,
        Self::Flatness,
        Self::MoveTo,
        Self::LineTo,
        Self::CurveTo,
        Self::CurveInitialReplicated,
        Self::CurveFinalReplicated,
        Self::ClosePath,
        Self::Rectangle,
        Self::Stroke,
        Self::CloseStroke,
        Self::Fill,
        Self::FillObsolete,
        Self::FillEvenOdd,
        Self::FillStroke,
        Self::FillStrokeEvenOdd,
        Self::CloseFillStroke,
        Self::CloseFillStrokeEvenOdd,
        Self::EndPath,
        Self::Clip,
        Self::ClipEvenOdd,
        Self::BeginText,
        Self::EndText,
        Self::CharSpacing,
        Self::WordSpacing,
        Self::HorizontalScaling,
        Self::Leading,
        Self::Font,
        Self::RenderMode,
        Self::Rise,
        Self::MoveText,
        Self::MoveTextSetLeading,
        Self::TextMatrix,
        Self::NextLine,
        Self::ShowText,
        Self::ShowTextAdjusted,
        Self::NextLineShowText,
        Self::NextLineShowTextSpaced,
        Self::GlyphWidth,
        Self::GlyphWidthAndBox,
        Self::StrokeColourSpace,
        Self::FillColourSpace,
        Self::StrokeColour,
        Self::StrokeColourN,
        Self::FillColour,
        Self::FillColourN,
        Self::StrokeGray,
        Self::FillGray,
        Self::StrokeRgb,
        Self::FillRgb,
        Self::StrokeCmyk,
        Self::FillCmyk,
        Self::Shade,
        Self::BeginImage,
        Self::ImageData,
        Self::EndImage,
        Self::XObject,
        Self::MarkPoint,
        Self::MarkPointProperties,
        Self::BeginMarked,
        Self::BeginMarkedProperties,
        Self::EndMarked,
        Self::BeginCompatibility,
        Self::EndCompatibility,
    ];

    /// The operator a keyword spells, or [`None`] where Table 50 lists no such operator.
    ///
    /// The one match over an operator's bytes. Inlined into the operand loop's closure, which
    /// is where the keyword is still borrowed from the lexer's buffer, so that a known operator
    /// leaves the closure as one byte rather than as a copy of its spelling.
    #[inline]
    pub(super) const fn of(word: &[u8]) -> Option<Self> {
        Some(match word {
            b"q" => Self::Save,
            b"Q" => Self::Restore,
            b"cm" => Self::Concatenate,
            b"gs" => Self::ExtGState,
            b"w" => Self::LineWidth,
            b"J" => Self::LineCap,
            b"j" => Self::LineJoin,
            b"M" => Self::MiterLimit,
            b"d" => Self::Dash,
            b"ri" => Self::RenderingIntent,
            b"i" => Self::Flatness,
            b"m" => Self::MoveTo,
            b"l" => Self::LineTo,
            b"c" => Self::CurveTo,
            b"v" => Self::CurveInitialReplicated,
            b"y" => Self::CurveFinalReplicated,
            b"h" => Self::ClosePath,
            b"re" => Self::Rectangle,
            b"S" => Self::Stroke,
            b"s" => Self::CloseStroke,
            b"f" => Self::Fill,
            b"F" => Self::FillObsolete,
            b"f*" => Self::FillEvenOdd,
            b"B" => Self::FillStroke,
            b"B*" => Self::FillStrokeEvenOdd,
            b"b" => Self::CloseFillStroke,
            b"b*" => Self::CloseFillStrokeEvenOdd,
            b"n" => Self::EndPath,
            b"W" => Self::Clip,
            b"W*" => Self::ClipEvenOdd,
            b"BT" => Self::BeginText,
            b"ET" => Self::EndText,
            b"Tc" => Self::CharSpacing,
            b"Tw" => Self::WordSpacing,
            b"Tz" => Self::HorizontalScaling,
            b"TL" => Self::Leading,
            b"Tf" => Self::Font,
            b"Tr" => Self::RenderMode,
            b"Ts" => Self::Rise,
            b"Td" => Self::MoveText,
            b"TD" => Self::MoveTextSetLeading,
            b"Tm" => Self::TextMatrix,
            b"T*" => Self::NextLine,
            b"Tj" => Self::ShowText,
            b"TJ" => Self::ShowTextAdjusted,
            b"'" => Self::NextLineShowText,
            b"\"" => Self::NextLineShowTextSpaced,
            b"d0" => Self::GlyphWidth,
            b"d1" => Self::GlyphWidthAndBox,
            b"CS" => Self::StrokeColourSpace,
            b"cs" => Self::FillColourSpace,
            b"SC" => Self::StrokeColour,
            b"SCN" => Self::StrokeColourN,
            b"sc" => Self::FillColour,
            b"scn" => Self::FillColourN,
            b"G" => Self::StrokeGray,
            b"g" => Self::FillGray,
            b"RG" => Self::StrokeRgb,
            b"rg" => Self::FillRgb,
            b"K" => Self::StrokeCmyk,
            b"k" => Self::FillCmyk,
            b"sh" => Self::Shade,
            b"BI" => Self::BeginImage,
            b"ID" => Self::ImageData,
            b"EI" => Self::EndImage,
            b"Do" => Self::XObject,
            b"MP" => Self::MarkPoint,
            b"DP" => Self::MarkPointProperties,
            b"BMC" => Self::BeginMarked,
            b"BDC" => Self::BeginMarkedProperties,
            b"EMC" => Self::EndMarked,
            b"BX" => Self::BeginCompatibility,
            b"EX" => Self::EndCompatibility,
            _ => return None,
        })
    }

    /// The operator's spelling, which is what a report and the selection ledger quote.
    pub(super) const fn name(self) -> &'static [u8] {
        match self {
            Self::Save => b"q",
            Self::Restore => b"Q",
            Self::Concatenate => b"cm",
            Self::ExtGState => b"gs",
            Self::LineWidth => b"w",
            Self::LineCap => b"J",
            Self::LineJoin => b"j",
            Self::MiterLimit => b"M",
            Self::Dash => b"d",
            Self::RenderingIntent => b"ri",
            Self::Flatness => b"i",
            Self::MoveTo => b"m",
            Self::LineTo => b"l",
            Self::CurveTo => b"c",
            Self::CurveInitialReplicated => b"v",
            Self::CurveFinalReplicated => b"y",
            Self::ClosePath => b"h",
            Self::Rectangle => b"re",
            Self::Stroke => b"S",
            Self::CloseStroke => b"s",
            Self::Fill => b"f",
            Self::FillObsolete => b"F",
            Self::FillEvenOdd => b"f*",
            Self::FillStroke => b"B",
            Self::FillStrokeEvenOdd => b"B*",
            Self::CloseFillStroke => b"b",
            Self::CloseFillStrokeEvenOdd => b"b*",
            Self::EndPath => b"n",
            Self::Clip => b"W",
            Self::ClipEvenOdd => b"W*",
            Self::BeginText => b"BT",
            Self::EndText => b"ET",
            Self::CharSpacing => b"Tc",
            Self::WordSpacing => b"Tw",
            Self::HorizontalScaling => b"Tz",
            Self::Leading => b"TL",
            Self::Font => b"Tf",
            Self::RenderMode => b"Tr",
            Self::Rise => b"Ts",
            Self::MoveText => b"Td",
            Self::MoveTextSetLeading => b"TD",
            Self::TextMatrix => b"Tm",
            Self::NextLine => b"T*",
            Self::ShowText => b"Tj",
            Self::ShowTextAdjusted => b"TJ",
            Self::NextLineShowText => b"'",
            Self::NextLineShowTextSpaced => b"\"",
            Self::GlyphWidth => b"d0",
            Self::GlyphWidthAndBox => b"d1",
            Self::StrokeColourSpace => b"CS",
            Self::FillColourSpace => b"cs",
            Self::StrokeColour => b"SC",
            Self::StrokeColourN => b"SCN",
            Self::FillColour => b"sc",
            Self::FillColourN => b"scn",
            Self::StrokeGray => b"G",
            Self::FillGray => b"g",
            Self::StrokeRgb => b"RG",
            Self::FillRgb => b"rg",
            Self::StrokeCmyk => b"K",
            Self::FillCmyk => b"k",
            Self::Shade => b"sh",
            Self::BeginImage => b"BI",
            Self::ImageData => b"ID",
            Self::EndImage => b"EI",
            Self::XObject => b"Do",
            Self::MarkPoint => b"MP",
            Self::MarkPointProperties => b"DP",
            Self::BeginMarked => b"BMC",
            Self::BeginMarkedProperties => b"BDC",
            Self::EndMarked => b"EMC",
            Self::BeginCompatibility => b"BX",
            Self::EndCompatibility => b"EX",
        }
    }
}

/// Whether a run of white space and comments ends inside a comment.
///
/// §7.2.4 ends a comment at "an EOL marker", so a `%` with no end of line after it is a
/// comment the buffer cut rather than one that finished.
fn comment_open(run: &[u8]) -> bool {
    for &byte in run.iter().rev() {
        if byte == b'\n' || byte == b'\r' {
            return false;
        }
        if byte == b'%' {
            return true;
        }
    }
    false
}

/// What one value of an inline dictionary or array is, out of the token's borrow.
///
/// The interpreter's step counterpart for the two constructions §14.6.2 writes inside a content
/// stream. The two that need the reader again are named rather than built here, for the reason
/// [`ContentReader::with_token`] gives: the token is lent, and the reader cannot be asked for
/// the next one while it is still alive.
#[derive(Debug)]
enum Value {
    /// A direct object, already built.
    Object(Object),
    /// `<<` — a dictionary nested inside this one.
    Dictionary,
    /// `[` — an array.
    Array,
    /// The construction's own closer, or the end of the stream.
    End,
    /// A keyword that is no object — not §7.3.2's `true` or `false`, nor §7.3.9's `null` — where
    /// a value belongs, read as null (ADR 3541).
    NoObject,
}

/// What a keyword is where an inline dictionary's or array's value belongs: §7.3.2's booleans and
/// §7.3.9's null lex as keywords inside a content stream, and are objects wherever an object
/// belongs; any other keyword is no object.
fn keyword_value(word: &[u8]) -> Value {
    match word {
        b"true" => Value::Object(Object::Boolean(true)),
        b"false" => Value::Object(Object::Boolean(false)),
        b"null" => Value::Object(Object::Null),
        _ => Value::NoObject,
    }
}

/// Converts a content-stream token into an operand.
pub(super) fn token_to_object(token: Token<'_>) -> Object {
    match token {
        Token::Integer(value) => Object::Integer(value),
        Token::Real(value) => Object::Real(value),
        Token::Name(bytes) => Object::Name(Name::new(bytes)),
        Token::String(bytes) => Object::String(bytes.into()),
        // Arrays and dictionaries appear as operands to `d`, `TJ` and `BDC`. Recognising
        // the brackets is enough for the operators this interpreter implements; a full
        // re-parse would duplicate the object parser for no present gain.
        _ => Object::Null,
    }
}

/// Assembles an inline dictionary from a content stream's tokens, after its `<<`.
///
/// The content lexer yields tokens and not objects, so a dictionary written inside a content
/// stream — which only `BDC` and the inline-image operators use — has to be put together here.
///
/// Array values are read, not only their brackets: §14.8.2.2's artifacts carry Table 363's
/// `/BBox` and `/Attached`, both arrays, and a parser that recognised the brackets without
/// reading between them would hand both back empty — trap 8, met from the inside (ADR 0073).
///
/// An unterminated dictionary ends with the stream, which is what a truncated content stream
/// leaves behind; the entries read before it are still the ones the file stated.
///
/// **Public because a second reader of the same construction is the thing to avoid.** The
/// interpreter is not the only caller that needs §14.6.2's property list: `pdf-archive`'s content
/// survey reads a `BDC` operand for §14.9.4's replacement text, §14.7.5.4's `/MCID` and §14.9.2's
/// `/Lang`, and a parser of its own would be ninety lines that drift from this one. Nothing on
/// the viewer's open path changed to make it so: this is the same function, in the module whose
/// reader it needs, with `pub` in front of it.
#[must_use]
pub fn inline_dictionary<const KEEPS_LEXING: bool>(
    reader: &mut ContentReader<'_, KEEPS_LEXING>,
) -> Dictionary {
    dictionary_at(reader, 0)
}

/// How deep dictionaries and arrays nest inside one property list of a content stream, counted
/// together.
///
/// A property list is one level in every use the standard defines, with arrays of numbers or names
/// inside; this bounds a hostile stream that opens constructions and never closes them. One count
/// serves both kinds because each may hold the other, and a count that began again at either would
/// bound neither.
pub(super) const INLINE_OBJECT_DEPTH: usize = 8;

/// Steps past a construction nested deeper than [`INLINE_OBJECT_DEPTH`], after its `opener`, to
/// the `closer` that is its own.
///
/// Its bytes are nothing this reader will use, and the tokens after it still have to be read where
/// they stand: stopping short would hand what is left of it to the construction around it, and then
/// to the operator loop. Counted rather than recursed, since the depth is what was refused.
fn step_past<const KEEPS_LEXING: bool>(
    reader: &mut ContentReader<'_, KEEPS_LEXING>,
    opener: &Token<'_>,
    closer: &Token<'_>,
) {
    let mut open = 1_usize;
    while open > 0 {
        open = reader.with_token(|token| match token {
            // The stream ends inside the construction, which closes all of it.
            None => 0,
            Some(token) if token == *opener => open.saturating_add(1),
            Some(token) if token == *closer => open.saturating_sub(1),
            Some(_) => open,
        });
    }
}

/// [`inline_dictionary`] at a stated nesting depth, which is how it bounds itself.
fn dictionary_at<const KEEPS_LEXING: bool>(
    reader: &mut ContentReader<'_, KEEPS_LEXING>,
    depth: usize,
) -> Dictionary {
    let mut dict = Dictionary::new();
    if depth > INLINE_OBJECT_DEPTH {
        reader.note_cut(
            &crate::repair::CONTENT_OBJECT_DEPTH,
            depth,
            INLINE_OBJECT_DEPTH,
        );
        step_past(reader, &Token::DictOpen, &Token::DictClose);
        return dict;
    }
    loop {
        let key = reader.with_token(|token| match token {
            Some(Token::DictClose) | None => None,
            Some(Token::Name(bytes)) => Some(Some(Name::new(bytes))),
            // Anything that is not a name where a key belongs is a malformed dictionary;
            // skipping the token keeps the rest of the entries readable.
            Some(_) => Some(None),
        });
        let Some(key) = key else { break };
        let Some(key) = key else {
            reader.note_repair(&crate::repair::INLINE_OBJECT_MALFORMED);
            continue;
        };

        let value = reader.with_token(|token| match token {
            Some(Token::DictOpen) => Value::Dictionary,
            Some(Token::ArrayOpen) => Value::Array,
            Some(Token::DictClose) | None => Value::End,
            // `true`, `false` and `null` lex as keywords in a content stream, which is why
            // two corpus documents used to report them as unknown *operators*: an inline
            // property list's booleans were reaching the operator dispatch one token at a
            // time. §7.3.2 makes them objects wherever an object belongs.
            Some(Token::Keyword(word)) => keyword_value(word),
            Some(other) => Value::Object(token_to_object(other)),
        });
        let value = match value {
            Value::End => break,
            Value::Dictionary => Object::Dictionary(dictionary_at(reader, depth.saturating_add(1))),
            Value::Array => Object::Array(inline_array(reader, depth.saturating_add(1)).into()),
            Value::Object(object) => object,
            Value::NoObject => {
                reader.note_repair(&crate::repair::INLINE_OBJECT_MALFORMED);
                Object::Null
            }
        };
        dict.insert(key, value);
    }
    dict
}

/// Assembles an array from a content stream's tokens, after its `[`.
///
/// Bounded in both directions a hostile stream can grow: the nesting, by the count it shares with
/// [`dictionary_at`], and the number of elements — a property list is a handful of
/// numbers or names, and an array of a million of them is a file making a reader work.
fn inline_array<const KEEPS_LEXING: bool>(
    reader: &mut ContentReader<'_, KEEPS_LEXING>,
    depth: usize,
) -> Vec<Object> {
    /// Most elements read from one array written inside a content stream.
    const MAX_ELEMENTS: usize = 65_536;

    let mut out = Vec::new();
    if depth > INLINE_OBJECT_DEPTH {
        reader.note_cut(
            &crate::repair::CONTENT_OBJECT_DEPTH,
            depth,
            INLINE_OBJECT_DEPTH,
        );
        step_past(reader, &Token::ArrayOpen, &Token::ArrayClose);
        return out;
    }
    loop {
        let step = reader.with_token(|token| match token {
            None | Some(Token::ArrayClose) => Value::End,
            Some(Token::ArrayOpen) => Value::Array,
            Some(Token::DictOpen) => Value::Dictionary,
            // As in a dictionary's values: §7.3.2's booleans and §7.3.9's null lex as
            // keywords inside a content stream.
            Some(Token::Keyword(word)) => keyword_value(word),
            Some(other) => Value::Object(token_to_object(other)),
        });
        let value = match step {
            Value::End => break,
            Value::Array => Object::Array(inline_array(reader, depth.saturating_add(1)).into()),
            Value::Dictionary => Object::Dictionary(dictionary_at(reader, depth.saturating_add(1))),
            Value::Object(object) => object,
            Value::NoObject => {
                reader.note_repair(&crate::repair::INLINE_OBJECT_MALFORMED);
                Object::Null
            }
        };
        if out.len() < MAX_ELEMENTS {
            out.push(value);
        } else {
            reader.note_cut(
                &crate::repair::CONTENT_ARRAY_ELEMENTS,
                MAX_ELEMENTS.saturating_add(1),
                MAX_ELEMENTS,
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use pdf_syntax::Token;

    use super::{ContentReader, names_an_operator};

    /// Every token of `content`, through the whole-buffer reader.
    fn tokens(content: &[u8]) -> Vec<Token<'static>> {
        read_all(content, false)
    }

    /// The same, with every string read as [`ContentReader::with_operand`] reads it under
    /// [`super::Strings::StepOver`] where
    /// `unread` says so.
    fn read_all(content: &[u8], unread: bool) -> Vec<Token<'static>> {
        let mut reader = ContentReader::over(content);
        let mut out = Vec::new();
        let copy = |token: Option<Token<'_>>| {
            token.map(|token| match token {
                // A keyword borrows from the buffer the closure lends; copied out into a
                // static so the test can compare a whole stream's worth at once.
                Token::Keyword(word) => Token::Keyword(Box::leak(word.to_vec().into_boxed_slice())),
                Token::Integer(value) => Token::Integer(value),
                Token::Real(value) => Token::Real(value),
                Token::Name(name) => Token::Name(name),
                Token::String(bytes) => Token::String(bytes),
                Token::ArrayOpen => Token::ArrayOpen,
                Token::ArrayClose => Token::ArrayClose,
                Token::DictOpen => Token::DictOpen,
                Token::DictClose => Token::DictClose,
            })
        };
        let strings = if unread {
            super::Strings::StepOver
        } else {
            super::Strings::Read
        };
        while let Some(token) = reader.with_operand(strings, copy) {
            out.push(token);
        }
        out
    }

    /// What is nested past [`super::INLINE_OBJECT_DEPTH`] is stepped over to its own closer, so
    /// the token after the property list is the operator that takes it (§14.6.2), whichever of the
    /// two constructions is the deep one and whichever holds it.
    #[test]
    fn a_property_list_nested_past_the_bound_ends_at_its_own_closer() {
        for (opens, closes) in [("<< /K ", " >>"), ("[ ", " ]"), ("<< /K [ ", " ] >>")] {
            let content = format!(
                "<< /First {}7{} /Last 1 >> BDC",
                opens.repeat(12),
                closes.repeat(12)
            );
            let mut reader = ContentReader::over(content.as_bytes());
            assert!(reader.with_token(|token| token == Some(Token::DictOpen)));
            let dict = super::inline_dictionary(&mut reader);
            assert!(
                matches!(dict.get("Last"), Some(pdf_syntax::Object::Integer(1))),
                "the entry after the deep one is read: {dict:?}"
            );
            assert!(
                reader.with_token(|token| token == Some(Token::Keyword(b"BDC"))),
                "the operator follows the property list written with {opens:?}"
            );
            assert_eq!(
                reader
                    .cuts(pdf_syntax::Site::WholeFile)
                    .map(|cut| cut.bound.name)
                    .collect::<Vec<_>>(),
                [crate::repair::CONTENT_OBJECT_DEPTH.name]
            );
        }
    }

    /// **A string stepped over ends where the lexer's reading of it ends**, which is the whole of
    /// what makes stepping over it safe (ADR 1521): every other token comes out the same, and each
    /// string comes out empty.
    ///
    /// The streams are the shapes §7.3.4 makes hard to end: a balanced pair inside a literal
    /// string, an escaped parenthesis, an escaped REVERSE SOLIDUS before the closing one, an
    /// octal escape, a line continuation, a `%` that §7.2.4 makes a comment everywhere but inside
    /// a string, a hexadecimal string with white space and a stray byte in it, an empty one, a
    /// dictionary opener beside it, a comment between operands, and both kinds left unterminated
    /// at the end of the stream, which the lexer ends there.
    #[test]
    fn a_string_stepped_over_ends_where_the_lexer_ends_it() {
        for content in [
            &b"(a(b)c) Tj"[..],
            b"(a\\) Tj) 5 w",
            b"(a\\\\) Tj (b) Tj",
            b"(\\101\\05x) Tj",
            b"(line\\\ncontinued) Tj",
            b"(not % a comment) Tj % but this is\n(x) Tj",
            b"<41 42\n4z3> Tj <> Tj <</A 1>> BDC",
            b"[(a) -250 (b(c)) 120 <4142>] TJ",
            b"1 0 0 1 0 0 Tm % a comment\n (s) ' 1 2 (t) \"",
            b"(never closed ) Tj",
            b"<4142 never closed",
            b"<",
        ] {
            let read = tokens(content);
            let stepped = read_all(content, true);
            let emptied: Vec<Token<'static>> = read
                .into_iter()
                .map(|token| match token {
                    Token::String(_) => Token::String(Vec::new()),
                    other => other,
                })
                .collect();
            assert_eq!(stepped, emptied, "{}", String::from_utf8_lossy(content));
        }
    }

    /// **The line between a unit a producer appended and an operator a run swallowed.**
    ///
    /// Both halves are asserted, because the rule is only as good as the side it leaves alone
    /// (trap 13): a digit run whose tail names one of Table 50's operators reaches the
    /// interpreter as the keyword §7.2.3 makes it, and one whose tail names nothing is the
    /// number ADR 0303 left it. The delimited spelling is the control — `5 f` is two tokens
    /// and always was.
    #[test]
    fn a_digit_run_that_swallowed_an_operator_is_the_keyword_it_lexically_is() {
        assert_eq!(tokens(b"5f"), vec![Token::Keyword(b"5f")]);
        assert_eq!(tokens(b"0g"), vec![Token::Keyword(b"0g")]);
        assert_eq!(tokens(b"2w"), vec![Token::Keyword(b"2w")]);
        assert_eq!(tokens(b"1.5re"), vec![Token::Keyword(b"1.5re")]);
        assert_eq!(tokens(b"3T*"), vec![Token::Keyword(b"3T*")]);
        assert_eq!(
            tokens(b"5 f"),
            vec![Token::Integer(5), Token::Keyword(b"f")],
            "the delimited form is two tokens, and the second is the operator"
        );
    }

    /// The other side of the line: a salvage whose tail is not an operator stands.
    ///
    /// `--5` and `.-1` are not on either side of it: the lexer reads nothing off the front of
    /// either and hands them over as the keywords §7.2.3 makes them, with no salvage to ask about
    /// (ADR 1011). They are here so that the reader's answer for them is pinned too — the keyword,
    /// and no number beside it.
    #[test]
    fn a_digit_run_with_a_unit_or_a_second_point_is_still_salvaged() {
        assert_eq!(tokens(b"12pt"), vec![Token::Integer(12)]);
        assert_eq!(tokens(b"1.2.3"), vec![Token::Real(1.2)]);
        assert_eq!(tokens(b"--5"), vec![Token::Keyword(b"--5")]);
        assert_eq!(tokens(b"1.5-2"), vec![Token::Real(1.5)]);
        assert_eq!(tokens(b".-1"), vec![Token::Keyword(b".-1")]);
        // A tail that *contains* an operator's letters is not that operator: `fq` names nothing.
        assert_eq!(tokens(b"5fq"), vec![Token::Integer(5)]);
    }

    /// The vocabulary is Table 50's, with the one spelling Issue #80 corrects.
    #[test]
    fn the_operator_vocabulary_is_table_fifties() {
        for operator in [
            &b"w"[..],
            b"cm",
            b"re",
            b"f*",
            b"W*",
            b"BT",
            b"Tf",
            b"T*",
            b"'",
            b"\"",
            b"d1",
            b"scn",
            b"sh",
            b"EI",
            b"Do",
            b"BDC",
            b"EX",
        ] {
            assert!(
                names_an_operator(operator),
                "{} is in Table 50",
                String::from_utf8_lossy(operator)
            );
        }
        for not_one in [&b"Sh"[..], b"pt", b"e", b"", b"fq", b"ff", b"tf"] {
            assert!(
                !names_an_operator(not_one),
                "{} is not an operator",
                String::from_utf8_lossy(not_one)
            );
        }
    }
}
