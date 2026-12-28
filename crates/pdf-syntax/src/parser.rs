//! Assembling tokens into objects.
//!
//! # Bounded by construction
//!
//! Rust prevents memory corruption here, but not resource exhaustion: a few hundred bytes
//! of `[[[[[[...` would recurse until the stack ran out, and `<</A 1>>` repeated can ask
//! for unbounded allocation. Every recursive construct is therefore depth-limited and
//! every container length-limited, with the limits in [`Limits`] rather than scattered
//! through the code. See `CLAUDE.md` principle 3.
//!
//! Exceeding a limit is an error naming the limit, not a panic and not a truncated
//! object: silently returning a shortened array would render a wrong page and report
//! success.

use std::sync::Arc;

use crate::error::{SyntaxError, SyntaxResult};
use crate::lexer::{Lexer, Token};
use crate::object::{Dictionary, Name, Object, ObjectId, Stream};
use crate::repair::{self, Repair};
use crate::shared_bytes::SharedBytes;

/// Resource bounds applied while parsing.
///
/// The defaults are far above what any legitimate document needs and far below what
/// exhausts a machine. They exist to convert a hostile file into an error rather than a
/// crash, so they are generous on purpose: rejecting an unusual but valid document would
/// be a worse failure than accepting a large one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Maximum nesting depth of arrays and dictionaries.
    pub max_depth: usize,
    /// Maximum number of elements in one array.
    pub max_array_len: usize,
    /// Maximum number of entries in one dictionary.
    pub max_dict_len: usize,
    /// Maximum length of one string, in bytes.
    pub max_string_len: usize,
    /// Maximum length of one stream, in bytes, raw or decoded.
    ///
    /// **Both, and that is the point of one number rather than two**: §7.3.8.2 makes `/Length`
    /// a statement about the bytes in the file, and a filter turns those into more of them, so
    /// a bound on the first alone bounds nothing a decompression bomb does.
    ///
    /// It is also the bound on a page's whole `/Contents`, because Table 31 says the parts of
    /// the array are one stream — see `pdf_model::Page::content_with_report`.
    pub max_stream_len: usize,
}

impl Limits {
    /// The default bounds.
    pub const DEFAULT: Self = Self {
        // Deeply nested structures do occur — nested arrays in shading functions — but
        // nothing legitimate approaches this.
        max_depth: 256,
        max_array_len: 1 << 20,
        max_dict_len: 1 << 16,
        max_string_len: 1 << 26,
        // **One gibibyte**, rather than two, which would contradict the ceiling the confined
        // worker runs under (ADR 0306); the figure is bounded from both sides rather than
        // chosen:
        //
        // - **From above by the ceiling.** `pdf_sandbox`'s `INTERPRETER_ADDRESS_SPACE_LIMIT` is
        //   4 GiB, of which `MAX_PIXELS` x 4 bytes = 1 GiB is the raster's. Decoding costs
        //   about *twice* the decoded length before the bytes are handed over — the inflate loop
        //   doubles its buffer because it cannot know where the stream ends, and `Arc<[u8]>` is
        //   then a copy of the result. So a bound of L costs about 2L, and 2L has to fit in the
        //   3 GiB the raster leaves. At 2 GiB it did not: one stream could ask for the whole
        //   ceiling and leave nothing to draw with.
        // - **From below by what documents contain.** The largest decoded stream in
        //   **5 047 187 streams over 65 967 crawled documents** is 483.84 MiB, and one stream in
        //   five million passes 256 MiB (`content_budget_census`). A gibibyte is twice the
        //   largest real one and refuses none of them.
        //
        // ADR 0306. **The arithmetic above was right and the code disobeyed it for two rounds**,
        // which is why this comment no longer names `read_to_end` — that adapter left in ADR
        // 0343, and the loop that replaced it grew through `Vec::reserve`, whose amortised
        // `max(2 x capacity, len + additional)` doubled the buffer *past* this number. A decode
        // of L cost up to 3L and a bomb up to 2 x this bound: 1811 MB measured for a 1.85 MB
        // file. ADR 0354 made the code cost what this derivation assumed, and moved no number.
        max_stream_len: 1 << 30,
    };
}

impl Default for Limits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// An indirect object whose dictionary stops being readable part-way through.
///
/// What [`Parser::parse_damaged_dictionary`] answers, and the reason it is a type of its own
/// rather than a bare [`Dictionary`]: a caller holding one cannot forget that the entries are
/// only the ones that were whole. Everything a report needs is here — which object, where the
/// reading stopped, and what stopped it.
#[derive(Debug, Clone, PartialEq)]
pub struct DamagedDictionary {
    /// The object the header named.
    pub id: ObjectId,
    /// The key–value pairs read whole before the damage, each one the producer's own.
    ///
    /// Read by exactly the rules a whole dictionary's entries are read by — §7.3.7's null,
    /// its duplicate key, and [`Limits::max_dict_len`] — because both readings are one function.
    pub entries: Dictionary,
    /// The byte offset in the input at which reading stopped.
    pub stopped_at: usize,
    /// What stopped it, for a report that has to say more than *something was wrong*.
    pub error: SyntaxError,
}

/// Parses objects from PDF bytes.
#[derive(Debug)]
pub struct Parser<'a> {
    lexer: Lexer<'a>,
    limits: Limits,
    depth: usize,
    /// Where the data of the last stream this parser read begins.
    ///
    /// Kept because §7.3.8.2 lets `/Length` be an indirect reference and a parser has no
    /// document to resolve one with, so the *file's* statement of a stream's extent can only be
    /// applied one layer up — and applying it needs the offset the guess was made at. See
    /// [`crate::Document`]'s `with_stated_length`. ADR 0366.
    stream_data_at: Option<usize>,
    /// The spaces and tabs the last stream this parser read wrote between its `stream` keyword
    /// and the end-of-line marker, which a conforming file never writes, and which were
    /// skipped. See [`Self::parse_stream_data`] for the recovery and ADR 1365 for its guard.
    stream_keyword_padding: Option<KeywordPadding>,
    /// The buffer the input is a range of, where the caller holds one: a stream's data is then a
    /// view of it rather than a copy (ISO 32000-2 §7.3.8.1; ADR 4593). See [`Self::sharing`].
    shared: Option<SharedBytes>,
    /// Where a header scan reads a stream's data from, when its tokens are read over a stretch
    /// shorter than the file. See [`Self::delimiting`].
    delimiting: Option<Delimiting<'a>>,
    /// Whether an indirect object that is a stream is to be left at its `stream` keyword, its
    /// data unread. See [`Self::parse_indirect_object_short_of_data`].
    short_of_data: bool,
    /// Whether the object [`Self::short_of_data`] asked about turned out to be a stream.
    stopped_at_data: bool,
    /// See [`Self::defines_no_object`].
    defines_no_object: bool,
    /// The bytes read past the cursor: where a stated `/Length` ends, to see whether `endstream`
    /// stands there, and the data of a stream refused for its length.
    checked: usize,
}

/// The whole file and its `endstream` keywords, for a parser whose tokens are read over a stretch
/// of it (ADR 5605).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Delimiting<'a> {
    /// The file the stretch is the start of: a stream's data is cut from it.
    pub(crate) whole: &'a [u8],
    /// Every `endstream` in `whole`, found once.
    pub(crate) endstreams: &'a EndstreamIndex,
}

/// How far a comment between `stream` and its end-of-line marker is followed, so that a file of
/// streams with no line end in it is not read to its end for each of them.
const MAX_COMMENT_AT_A_STREAM: usize = 1024;

/// How many bytes of `after`, what follows a `stream` keyword, are spaces and tabs, and how many a
/// comment behind them holds.
///
/// A comment there is no data either (ISO 32000-2 §7.2.4), and it runs to the marker. But data may
/// begin with a PERCENT SIGN where no marker was written, so the caller takes a comment for one
/// only where a direct `/Length` then fits, or an indirect one is still to be asked.
fn before_the_marker(after: &[u8]) -> (usize, usize) {
    let blanks = after
        .iter()
        .take_while(|&&byte| byte == b' ' || byte == b'\t')
        .count();
    let comment = match after.get(blanks) {
        Some(b'%') => after
            .iter()
            .skip(blanks)
            .take(MAX_COMMENT_AT_A_STREAM)
            .take_while(|&&byte| byte != b'\r' && byte != b'\n')
            .count(),
        _ => 0,
    };
    (blanks, comment)
}

impl<'a> Parser<'a> {
    /// The repairs parsing has needed so far, each at its offset into this parser's input —
    /// the lexer's and the parser's own: a repeated key, a missing `endobj`, a stream read to
    /// its `endstream` (ADR 3477). See [`Lexer::repairs`].
    #[must_use]
    pub fn repairs(&self) -> &[Repair] {
        self.lexer.repairs()
    }

    /// Creates a parser over `input` with the default limits.
    #[must_use]
    pub fn new(input: &'a [u8]) -> Self {
        Self::with_limits(input, Limits::DEFAULT)
    }

    /// Creates a parser with explicit limits.
    #[must_use]
    pub fn with_limits(input: &'a [u8], limits: Limits) -> Self {
        Self {
            lexer: Lexer::new(input),
            limits,
            depth: 0,
            stream_data_at: None,
            stream_keyword_padding: None,
            shared: None,
            delimiting: None,
            short_of_data: false,
            stopped_at_data: false,
            defines_no_object: false,
            checked: 0,
        }
    }

    /// Creates a parser positioned at `offset`.
    #[must_use]
    pub fn at(input: &'a [u8], offset: usize, limits: Limits) -> Self {
        Self {
            lexer: Lexer::at(input, offset),
            limits,
            depth: 0,
            stream_data_at: None,
            stream_keyword_padding: None,
            shared: None,
            delimiting: None,
            short_of_data: false,
            stopped_at_data: false,
            defines_no_object: false,
            checked: 0,
        }
    }

    /// Reads each stream's data as a view of `buffer` where the input is a range of it, rather
    /// than as a copy (ADR 4593).
    ///
    /// `buffer` is the bytes the input was sliced from — the same memory, which is checked where
    /// each stream is cut, so a buffer that is not the input's own is never viewed and a stream
    /// is then copied as it is without one. A reader that hands a parser a window of a file on
    /// disk has no buffer to give, and its streams are copies of the window.
    #[must_use]
    pub fn sharing(mut self, buffer: SharedBytes) -> Self {
        self.shared = Some(buffer);
        self
    }

    /// Delimits each stream's data over `delimiting.whole`, which the input is the start of, and
    /// answers where an `endstream` is from its index rather than by searching the bytes.
    ///
    /// For the header scans (ADR 5605): each candidate's tokens are read over the stretch up to
    /// the next header, so no token is read twice by two candidates, while a stream's data — which
    /// may hold headers of its own, an attached file's — is still cut where the whole file ends it.
    /// The index makes that cut a lookup, so a thousand candidates whose data ends at one keyword
    /// do not search the bytes between them and it a thousand times.
    #[must_use]
    pub(crate) fn delimiting(mut self, delimiting: Delimiting<'a>) -> Self {
        self.delimiting = Some(delimiting);
        self
    }

    /// Returns the current byte offset.
    #[must_use]
    pub fn position(&self) -> usize {
        self.lexer.position()
    }

    /// Moves to `offset`.
    pub fn seek(&mut self, offset: usize) {
        self.lexer.seek(offset);
    }

    /// Returns the input being parsed.
    #[must_use]
    pub fn input(&self) -> &'a [u8] {
        self.lexer.input()
    }

    /// How many bytes of the input, from its start, what has been parsed depended on.
    ///
    /// [`crate::Lexer::examined`]'s count, plus the look-aheads a stream's delimiting makes:
    /// a stated `/Length` checked for the `endstream` after it, or the search for one. What it
    /// is for is `crate::FileBytes::parse_from`, which reads a file on disk a window at a
    /// time and takes a parse only where this is short of the window's end.
    #[must_use]
    pub fn examined(&self) -> usize {
        self.lexer.examined()
    }

    /// How many bytes this parser has read, for a caller that holds what a file's objects cost it to
    /// the file's size: as far as the tokens went, and beside that what was read past them.
    ///
    /// Not as far as the cursor stands: `0 (` is an integer and a look-ahead over a string that may
    /// run to the end of the file, taken back once it is no reference.
    ///
    /// [`Self::examined`] is how far the parse *looked*, and a `/Length` of a gigabyte looks that
    /// far without reading what lies between.
    pub(crate) fn bytes_read(&self) -> usize {
        self.lexer.furthest().saturating_add(self.checked)
    }

    /// Returns the limits in force.
    #[must_use]
    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// Where the data of the last stream this parser read begins, if it read one.
    ///
    /// `None` until a stream is parsed. What it is for is in [`Self::stream_data_at`]'s field
    /// documentation: an indirect `/Length` is a statement only a document can read, and
    /// honouring it needs the offset this parser measured its own guess from.
    #[must_use]
    pub(crate) fn stream_data_at(&self) -> Option<usize> {
        self.stream_data_at
    }

    /// The spaces and tabs the last stream this parser read wrote between its `stream` keyword
    /// and the end-of-line marker, and which were skipped rather than handed on as data.
    ///
    /// `None` for every conforming stream and for every stream this parser has not read. What
    /// it is for is [`crate::Document::padded_stream_keywords`], which reports the recovery on
    /// the document rather than making it in silence, and the indirect `/Length`'s half of the
    /// recovery's guard, which only the document can apply.
    #[must_use]
    pub(crate) fn stream_keyword_padding(&self) -> Option<KeywordPadding> {
        self.stream_keyword_padding
    }

    /// Parses the next object.
    ///
    /// # Errors
    ///
    /// [`SyntaxError::UnexpectedEnd`] at end of input, [`SyntaxError::LimitExceeded`] when
    /// a bound in [`Limits`] is reached, and [`SyntaxError::Unexpected`] for a token that
    /// cannot begin an object.
    pub fn parse_object(&mut self) -> SyntaxResult<Object> {
        let token = self.lexer.next_token().ok_or(SyntaxError::UnexpectedEnd {
            at: self.lexer.position(),
            expected: "an object",
        })?;
        self.parse_object_from(token)
    }

    /// Parses an object whose first token has already been read.
    fn parse_object_from(&mut self, token: Token<'a>) -> SyntaxResult<Object> {
        match token {
            Token::Integer(value) => Ok(self.integer_or_reference(value)),
            Token::Real(value) => Ok(Object::Real(value)),
            Token::Name(bytes) => Ok(Object::Name(Name::new(bytes))),
            Token::String(bytes) => {
                if bytes.len() > self.limits.max_string_len {
                    return Err(SyntaxError::LimitExceeded {
                        at: self.lexer.position(),
                        limit: "max_string_len",
                    });
                }
                Ok(Object::String(Arc::from(bytes.as_slice())))
            }
            Token::ArrayOpen => self.parse_array(),
            Token::DictOpen => self.parse_dictionary_or_stream(),
            Token::Keyword(word) => match word {
                b"true" => Ok(Object::Boolean(true)),
                b"false" => Ok(Object::Boolean(false)),
                b"null" => Ok(Object::Null),
                _ => Err(SyntaxError::Unexpected {
                    at: self.lexer.position(),
                    found: String::from_utf8_lossy(word).into_owned(),
                    expected: "an object",
                }),
            },
            Token::ArrayClose | Token::DictClose => Err(SyntaxError::Unexpected {
                at: self.lexer.position(),
                found: format!("{token:?}"),
                expected: "an object",
            }),
        }
    }

    /// Disambiguates `1`, `1 0 R` and `1 0 obj`.
    ///
    /// Requires lookahead of two tokens, and must restore the cursor when they turn out
    /// not to form a reference — `[1 2 3]` would otherwise lose elements.
    ///
    /// **Three tokens `N G R` are a reference whatever their size.** Errata Collection issue
    /// #379's grammar for the two numbers states no upper bound, so `90 70000 R` is a reference
    /// and not the integer 90 followed by two stray tokens. ISO 32000-2 §7.5.4 bounds what one
    /// can name — "The maximum generation number is 65,535", so no object is ever defined past it
    /// — and an object number that is negative or past `u32` is one this reader holds nothing
    /// under, since [`Self::parse_object_header`] refuses it in a definition. §7.3.10 then gives
    /// the value:
    ///
    /// > An indirect reference to an undefined object shall not be considered an error by a PDF
    /// > processor; it shall be treated as a reference to the null object.
    ///
    /// so the reference reads as the null object, which in a dictionary is an absent entry
    /// (§7.3.7), and the reading is logged because the numbers are outside §7.5.4's range.
    fn integer_or_reference(&mut self, first: i64) -> Object {
        let rewind = self.lexer.position();
        // Looked ahead on the lexer itself and taken back unless it is a reference
        // ([`crate::lexer::Lexer::mark`], ADR 3561).
        let mark = self.lexer.mark();

        if let Some(Token::Integer(generation)) = self.lexer.next_token()
            && let Some(Token::Keyword(b"R")) = self.lexer.next_token()
        {
            if let (Ok(number), Ok(generation)) = (u32::try_from(first), u16::try_from(generation))
            {
                // Errata Collection issue #379's grammar for the two numbers admits no
                // sign, no leading zero and no object number 0. The lexer marks where an
                // integer written with a sign or a leading zero ended, so a reference is
                // outside the grammar where that mark falls on one of its two numbers —
                // one comparison, which every reference an open reads pays (ADR 3689).
                let marked = self.lexer.signed_or_padded_end();
                if number == 0 || (rewind..self.lexer.position()).contains(&marked) {
                    self.spelled_outside_the_grammar(rewind);
                }
                return Object::Reference(ObjectId::new(number, generation));
            }
            self.lexer.note(&repair::REFERENCE_OUT_OF_RANGE, rewind);
            return Object::Null;
        }
        self.lexer.restore(mark);
        self.lexer.seek(rewind);
        Object::Integer(first)
    }

    /// Logs an object identifier written outside Errata Collection issue #379's grammar.
    ///
    /// Out of line and cold, so that the reference path every open runs carries a call it does not
    /// take rather than the log's push (ADR 3689).
    #[cold]
    #[inline(never)]
    fn spelled_outside_the_grammar(&mut self, at: usize) {
        self.lexer.note(&repair::OBJECT_NUMBER_SPELLING, at);
    }

    fn parse_array(&mut self) -> SyntaxResult<Object> {
        self.enter()?;
        let mut items = Vec::new();

        loop {
            let Some(token) = self.lexer.next_token() else {
                // Truncated input. Returning what was collected loses the rest of the
                // document silently, so this is an error.
                self.depth = self.depth.saturating_sub(1);
                return Err(SyntaxError::UnexpectedEnd {
                    at: self.lexer.position(),
                    expected: "']'",
                });
            };
            if token == Token::ArrayClose {
                break;
            }
            if items.len() >= self.limits.max_array_len {
                self.depth = self.depth.saturating_sub(1);
                return Err(SyntaxError::LimitExceeded {
                    at: self.lexer.position(),
                    limit: "max_array_len",
                });
            }
            match self.parse_object_from(token) {
                Ok(object) => items.push(object),
                Err(error) => {
                    self.depth = self.depth.saturating_sub(1);
                    return Err(error);
                }
            }
        }

        self.depth = self.depth.saturating_sub(1);
        Ok(Object::Array(crate::object::shared_items(items)))
    }

    /// Reads the entries of a dictionary whose `<<` has been consumed, keeping what it read.
    ///
    /// The one reading of §7.3.7's body, so that [`Self::parse_dictionary_body`] and
    /// [`Self::parse_damaged_dictionary`] cannot disagree about what an entry is: the null rule,
    /// the duplicate-key choice and [`Limits::max_dict_len`] are all here, once. Which of the
    /// two callers is speaking is what the `Option<SyntaxError>` decides, and nothing else.
    fn read_dictionary_body(&mut self) -> (Dictionary, Option<SyntaxError>) {
        let mut dict = Dictionary::new();
        if let Err(error) = self.enter() {
            return (dict, Some(error));
        }

        let result = loop {
            let Some(token) = self.lexer.next_token() else {
                break Some(SyntaxError::UnexpectedEnd {
                    at: self.lexer.position(),
                    expected: "'>>'",
                });
            };
            match token {
                Token::DictClose => break None,
                Token::Name(bytes) => {
                    if dict.len() >= self.limits.max_dict_len {
                        break Some(SyntaxError::LimitExceeded {
                            at: self.lexer.position(),
                            limit: "max_dict_len",
                        });
                    }
                    match self.parse_object() {
                        Ok(value) => {
                            // ISO 32000-2 §7.3.7:
                            //
                            // > A dictionary entry whose value is null (see 7.3.9, "Null
                            // > object") shall be treated the same as if the entry does not
                            // > exist.
                            //
                            // Dropped here rather than at every reader, because "the same
                            // as" leaves nothing for one to distinguish. `Document::get_key`
                            // already answers `Null` for an absent key and for a reference
                            // that resolves to nothing (§7.3.10), so this closes the one
                            // remaining spelling — a *direct* null, which `Dictionary::get`,
                            // `len` and `iter` would otherwise show.
                            // not a repair: that sentence is the clause's own reading.
                            if matches!(value, Object::Null) {
                                continue;
                            }
                            // A duplicate key is malformed — "[m]ultiple entries in the same
                            // dictionary shall not have the same key" — and the clause
                            // states no recovery. Nor can one be derived: the entries "shall
                            // be unordered even though an arbitrary order may be imposed
                            // upon them when written in a file. That ordering shall be
                            // ignored", so a rule preferring the first or the last would be
                            // reading the very order the clause discards. **This is a
                            // documented choice, not a derivation** (`CLAUDE.md` principle
                            // 5): first wins. poppler agrees, which is evidence that the
                            // choice is unsurprising and is not a reason for it.
                            let key = Name::new(bytes);
                            if dict.get_by_name(&key).is_none() {
                                dict.insert(key, value);
                            } else {
                                self.lexer
                                    .note(&repair::DUPLICATE_KEY, self.lexer.position());
                            }
                        }
                        // Where the reading stops, and it does **not** resynchronise.
                        //
                        // §7.2.3 would let it: the failing token is a run of regular characters,
                        // "[a] sequence of consecutive regular characters comprises a single
                        // token", and §7.3.1's nine types with the introducers §7.3.2 to §7.3.10
                        // state make the set of tokens that may begin a value closed — so a run
                        // that begins none of them has a *stated* extent and is not a value at
                        // all. That much of the case for skipping it is sound.
                        //
                        // What refuses it is the sentence bounding §7.2.3, which says its rules
                        // "apply to all characters in the file except within strings, streams,
                        // and comments". A reader knows it is outside those three only by having
                        // tokenised continuously from the `<<`, and that continuity is what makes
                        // this prefix a *subset* of the producer's entries rather than a guess
                        // (ADR 0784). One byte of damage on a literal string's `(` turns its
                        // contents into entries, and the manufactured one is the very entry
                        // `pdf_model::Pages`' recovery discriminates on. ADR 0787, pinned in
                        // `pdf-model/tests/damaged_page_dictionaries.rs::the_third_door`.
                        Err(error) => break Some(error),
                    }
                }
                // A keyword that ends the object this dictionary is inside. §7.3.10 says an
                // indirect object's definition is
                //
                // > followed by the value of the object bracketed between the keywords obj and
                // > endobj
                //
                // and §7.3.8.1 says a stream is a dictionary followed by zero or more bytes
                //
                // > bracketed between the keywords stream (followed by newline) and endstream
                //
                // so none of the four can stand where a key belongs, and meeting one is proof
                // that the `>>` this body is looking for is not in this object at all.
                // **The skip below is a recovery and this is its guard** (trap 28). The
                // recovery is for a stray *value* between two entries; walking through
                // `endobj` and the next `N 0 obj <<` is not that, and it does not merely lose
                // entries — it takes the following object's. `cairo-85141-0.zip-3.pdf`'s
                // object 76 is a Type 3 `/CharProcs` whose dictionary stops in mid-entry, and
                // this arm read on through `endstream endobj 78 0 obj <<` and answered a
                // *stream* built from 76's entries, 78's `/Length` and `/Filter`, and 78's
                // data — a page drawn from an object no producer wrote, reporting success,
                // which is the one outcome [`Self::parse_dictionary_body`]'s own rule forbids.
                // ADR 0858.
                Token::Keyword(word)
                    if matches!(word, b"obj" | b"endobj" | b"stream" | b"endstream") =>
                {
                    break Some(SyntaxError::Unexpected {
                        at: self.lexer.position(),
                        found: String::from_utf8_lossy(word).into_owned(),
                        expected: "a key or '>>' (§7.3.7); this keyword ends the object",
                    });
                }
                // An array or a dictionary where a key belongs: a stray *value*, skipped whole.
                //
                // §7.3.7 makes an entry "a key which is a name", so the value this opener begins
                // is no entry of this dictionary, and nothing inside it is either. Skipping the
                // opener alone would read the inner `/B 2` of `<< /A 1 [ /B 2 ] /C 3 >>` as an
                // entry no producer wrote, and let an inner `>>` close this body early, losing
                // every entry after it. The value is read by the same reading every value gets,
                // so tokenising stays continuous from the `<<` (ADR 0787's argument), and one that
                // does not read ends this body where it failed, as a failing entry value does.
                Token::ArrayOpen | Token::DictOpen => {
                    let at = self.lexer.position();
                    if let Err(error) = self.parse_object_from(token) {
                        break Some(error);
                    }
                    self.lexer.note(&repair::KEY_NOT_A_NAME, at);
                }
                // Any other non-name where a key belongs is one token whole — a number, a string,
                // a keyword, a stray `]` — and is skipped rather than fatal: files with a stray
                // value between entries are recoverable, and the alternative loses the whole
                // dictionary.
                _ => self
                    .lexer
                    .note(&repair::KEY_NOT_A_NAME, self.lexer.position()),
            }
        };

        self.depth = self.depth.saturating_sub(1);
        (dict, result)
    }

    fn parse_dictionary_or_stream(&mut self) -> SyntaxResult<Object> {
        let dict = self.parse_dictionary_body()?;

        // `stream` may follow a dictionary, making it a stream object.
        let rewind = self.lexer.position();
        let mark = self.lexer.mark();
        if self.lexer.next_token() == Some(Token::Keyword(b"stream")) {
            if self.short_of_data && self.depth == 0 {
                self.stopped_at_data = true;
                return Ok(Object::Dictionary(dict));
            }
            // ISO 32000-2 §7.3.8.1:
            //
            // > All streams shall be indirect objects (see 7.3.10, "Indirect objects") and the
            // > stream dictionary shall be a direct object.
            //
            // A stream met inside an array or a dictionary is read as the value it is written as,
            // since its data is all there, and the reading is logged (ADR 3689).
            if self.depth > 0 {
                self.lexer.note(&repair::STREAM_NOT_INDIRECT, rewind);
            }
            return self.parse_stream_data(dict);
        }
        self.lexer.restore(mark);
        self.lexer.seek(rewind);

        Ok(Object::Dictionary(dict))
    }

    /// A whole dictionary, or the error that stopped it — nothing in between.
    ///
    /// The module's own rule: an error is never a truncated object, because a shortened
    /// dictionary handed back where a whole one was asked for would render a wrong page and
    /// report success. [`Self::parse_damaged_dictionary`] is the door for a caller that wants
    /// the shortened one *and says so*.
    fn parse_dictionary_body(&mut self) -> SyntaxResult<Dictionary> {
        match self.read_dictionary_body() {
            (dict, None) => Ok(dict),
            (_, Some(error)) => Err(error),
        }
    }

    /// Reads stream data, having consumed the `stream` keyword.
    ///
    /// The length comes from `/Length` when it is a direct integer that agrees with the
    /// data, and otherwise from searching for `endstream`. Both paths are needed: an
    /// indirect `/Length` cannot be resolved without the document, and a wrong `/Length`
    /// is one of the most common corruptions in real files.
    fn parse_stream_data(&mut self, dict: Dictionary) -> SyntaxResult<Object> {
        let keyword_end = self.lexer.position();
        // The bytes the data is cut from: the lexer's own, or the whole file a header scan reads
        // its tokens a stretch of (ADR 5605).
        let delimiting = self.delimiting;
        let input = delimiting.map_or(self.lexer.input(), |delimiting| delimiting.whole);
        let follows = |offset: usize| match delimiting {
            Some(delimiting) => {
                let follows = delimiting.endstreams.follows(offset);
                (follows, offset)
            }
            None => endstream_examined(input, offset),
        };

        // ISO 32000-2 §7.3.8.1:
        //
        // > The keyword stream that follows the stream dictionary shall be followed by an
        // > end-ofline marker consisting of either a CARRIAGE RETURN and a LINE FEED or just a
        // > LINE FEED, and not by a CARRIAGE RETURN alone.
        //
        // Two malformations of that sentence are recovered, both because files write them. A
        // CR alone is taken as the marker. And spaces or tabs written between the keyword and
        // the marker are skipped: the clause puts the data after the marker, so bytes before
        // it are not data in any reading of the file, and handing them to a filter corrupts
        // every stream whose filter does not delimit its own data (ADR 1365).
        //
        // **The guard is the claim, trap 28.** The padding is skipped only where it is nothing
        // but spaces and tabs and a CR or LF ends it — so a keyword followed by a space and
        // then data is left as it was — and a direct `/Length` that `endstream` confirms from
        // the keyword's own end, and not from past the marker, wins below: the file's
        // statement of where its data starts is never overruled by this reader's guess.
        // not a repair: `keyword_end` is the lexer's position, inside the input or at its end.
        let after = input.get(keyword_end..).unwrap_or_default();
        let (blanks, comment) = before_the_marker(after);
        let padding = blanks.saturating_add(comment);
        let padded_marker = matches!(
            input.get(keyword_end.saturating_add(padding)),
            Some(b'\r' | b'\n')
        );
        self.lexer
            .note_examined(keyword_end.saturating_add(padding).saturating_add(1));
        let mut skipped = if padded_marker { padding } else { 0 };
        let mut start = past_end_of_line(input, keyword_end.saturating_add(skipped));

        // A `/Length` that is no non-negative integer states no extent, and the data is then cut
        // at `endstream` and logged as `STREAM_EXTENT_FROM_ENDSTREAM` below.
        let declared = dict
            .get("Length")
            .and_then(Object::as_integer)
            .and_then(|value| usize::try_from(value).ok());

        // Trust the declared length only if `endstream` actually follows it. That check is
        // what turns a corrupt length into recovery instead of garbage. Both the check and the
        // search note how far they looked, because over a *window* of a longer file (ADR 0809)
        // a stated end past the window's end is a question the window cannot answer — the
        // note is what has the window grown to where it can, and over a whole file it is moot.
        let mut checked = 0usize;
        let mut confirmed = |from: usize, lexer: &mut Lexer<'a>| {
            declared.and_then(|length| {
                let stated_end = from.saturating_add(length);
                let (follows, looked) = follows(stated_end);
                lexer.note_examined(looked);
                checked = checked.saturating_add(
                    looked
                        .min(input.len())
                        .saturating_sub(stated_end.min(input.len())),
                );
                (stated_end <= input.len() && follows).then_some(stated_end)
            })
        };
        let mut stated = confirmed(start, &mut self.lexer);
        if stated.is_none() && skipped > 0 {
            // The padding's guard: a `/Length` that fits only where the padding is data.
            if let Some(end) = confirmed(keyword_end, &mut self.lexer) {
                start = keyword_end;
                stated = Some(end);
                skipped = 0;
            } else if comment > 0 && !matches!(dict.get("Length"), Some(Object::Reference(_))) {
                start = keyword_end;
                skipped = 0;
            }
        }
        self.checked = self.checked.saturating_add(checked);
        self.stream_keyword_padding = (skipped > 0).then_some(KeywordPadding {
            keyword_end,
            bytes: skipped,
            comment: comment > 0,
        });
        // §7.3.8.1: the keyword "shall be followed by an end-of-line marker consisting of either a
        // CARRIAGE RETURN and a LINE FEED or just a LINE FEED, and not by a CARRIAGE RETURN
        // alone" — padding before it, a CARRIAGE RETURN alone, or no marker at all is read past.
        let marker = input.get(keyword_end..).unwrap_or_default();
        if !(marker.starts_with(b"\r\n") || marker.starts_with(b"\n")) {
            self.lexer
                .note(&repair::STREAM_KEYWORD_LINE_ENDING, keyword_end);
        }
        // An indirect `/Length` is not this parser's to resolve, and the document applies it
        // (`Document::with_stated_length`); a direct one, or none, that does not end the data is
        // a repair here.
        if stated.is_none() && !matches!(dict.get("Length"), Some(Object::Reference(_))) {
            self.lexer
                .note(&repair::STREAM_EXTENT_FROM_ENDSTREAM, start);
        }
        let end = stated.unwrap_or_else(|| {
            let found = match delimiting {
                Some(delimiting) => delimiting.endstreams.find(input, start),
                None => find_endstream(input, start),
            };
            self.lexer
                .note_examined(found.map_or(input.len(), |end| end.saturating_add(ENDSTREAM_SPAN)));
            found.unwrap_or_else(|| {
                self.lexer.note(&repair::ENDSTREAM_MISSING, start);
                input.len()
            })
        });

        let length = end.saturating_sub(start);
        if length > self.limits.max_stream_len {
            // The cursor stays at the keyword, and the data was read past it all the same.
            self.checked = self.checked.saturating_add(length);
            return Err(SyntaxError::LimitExceeded {
                at: start,
                limit: "max_stream_len",
            });
        }

        // not a repair: `start` and `end` are both positions in `input` with `start <= end`, so
        // the default is never taken; it stands where an index would panic.
        let data = input.get(start..end).unwrap_or_default();
        self.stream_data_at = Some(start);
        self.lexer.seek(end);

        self.read_endstream(end, input.len());

        // A view of the caller's buffer where the input is one of its ranges, so that k streams
        // whose extents overlap hold the overlap once (review 2490's N12).
        // not a repair: a copy of the same bytes otherwise.
        let data = self
            .shared
            .as_ref()
            .and_then(|buffer| buffer.view_of(data))
            .unwrap_or_else(|| SharedBytes::from(data));
        Ok(Object::Stream(Arc::new(Stream {
            dict,
            data,
            // Nothing here knows about encryption; `Document` sets this when it decrypts.
            decryption_failed: false,
        })))
    }

    /// Parses `<number> <generation> obj ... endobj` at the cursor.
    ///
    /// # Errors
    ///
    /// [`SyntaxError::Unexpected`] if the header is not an indirect object header, plus
    /// anything [`Self::parse_object`] reports.
    pub fn parse_indirect_object(&mut self) -> SyntaxResult<(ObjectId, Object)> {
        let id = self.parse_object_header()?;
        let object = self.parse_object()?;
        self.read_endobj();
        Ok((id, object))
    }

    /// [`Self::parse_indirect_object`] for a reader that wants no stream's data: a stream is read
    /// only as far as its `stream` keyword and answered as one that holds nothing, so that its data
    /// is neither searched for its end nor held (review 2490's N04, ADR 5606).
    ///
    /// For a pass over every object that looks for dictionaries — the embedded-file scan, which
    /// wants Table 43's file specifications and their `/EF` and `/RF`, all of them dictionaries
    /// and arrays — and for an object that another names for its value (ADR 10090).
    pub(crate) fn parse_indirect_object_short_of_data(
        &mut self,
    ) -> SyntaxResult<(ObjectId, Object)> {
        let id = self.parse_object_header()?;
        self.short_of_data = true;
        let object = self.parse_object();
        self.short_of_data = false;
        let object = object?;
        if std::mem::take(&mut self.stopped_at_data) {
            let Object::Dictionary(dict) = object else {
                return Ok((id, object));
            };
            let stream = Stream {
                dict,
                data: SharedBytes::default(),
                decryption_failed: false,
            };
            return Ok((id, Object::Stream(Arc::new(stream))));
        }
        self.read_endobj();
        Ok((id, object))
    }

    /// Consumes the `endstream` at `end`, in an input of `length` bytes, where there is one. Its
    /// absence is not fatal: the data has already been delimited, and rejecting the object would
    /// lose a page over a missing keyword.
    fn read_endstream(&mut self, end: usize, length: usize) {
        let rewind = self.lexer.position();
        if self.lexer.next_token() != Some(Token::Keyword(b"endstream")) {
            self.lexer.seek(rewind);
            if end < length {
                self.lexer.note(&repair::ENDSTREAM_MISSING, end);
            }
        }
    }

    /// Reads the `endobj` that closes an indirect object, recording its absence.
    fn read_endobj(&mut self) {
        // `endobj` is frequently missing or misplaced. The object is already complete, so
        // its absence is tolerated.
        let rewind = self.lexer.position();
        if self.lexer.next_token() != Some(Token::Keyword(b"endobj")) {
            self.lexer.seek(rewind);
            self.lexer.note(&repair::ENDOBJ_MISSING, rewind);
        }
    }

    /// Whether the header last read states a generation no object has: a negative one, or one past
    /// §7.5.4's "maximum generation number", 65,535.
    ///
    /// ISO 32000-2 §7.3.10 defines an object by its two numbers together, so what stands under such
    /// a header is no object any reference names. It is read all the same, under generation 0, for a
    /// reader that found it by where it is rather than by its name: a cross-reference stream, or an
    /// object stream an entry places (ADR 10533).
    pub(crate) const fn defines_no_object(&self) -> bool {
        self.defines_no_object
    }

    /// Reads `<number> <generation> obj` at the cursor, leaving it on the object's value.
    ///
    /// ISO 32000-2 §7.3.10 is where the three tokens come from:
    ///
    /// > The definition of an indirect object in a PDF file shall consist of its object number
    /// > and generation number (separated by white-space), followed by the value of the object
    /// > bracketed between the keywords obj and endobj
    fn parse_object_header(&mut self) -> SyntaxResult<ObjectId> {
        let at = self.lexer.position();

        let Some(Token::Integer(number)) = self.lexer.next_token() else {
            return Err(SyntaxError::Unexpected {
                at,
                found: "not an object number".to_owned(),
                expected: "an indirect object header",
            });
        };
        let number_end = self.lexer.position();
        let Some(Token::Integer(generation)) = self.lexer.next_token() else {
            return Err(SyntaxError::Unexpected {
                at,
                found: "not a generation number".to_owned(),
                expected: "an indirect object header",
            });
        };
        let generation_end = self.lexer.position();
        if self.lexer.next_token() != Some(Token::Keyword(b"obj")) {
            return Err(SyntaxError::Unexpected {
                at,
                found: "missing 'obj'".to_owned(),
                expected: "an indirect object header",
            });
        }
        // Errata Collection issue #379's grammar for the two numbers: no sign, no leading zero
        // and no object number 0; the lexer marks where an integer with either ended (ADR 3689).
        let marked = self.lexer.signed_or_padded_end();
        if number == 0 || (number_end..=generation_end).contains(&marked) {
            self.lexer.note(&repair::OBJECT_NUMBER_SPELLING, at);
        }

        // A count: `try_from` refuses a number past the type and nothing else, which the
        // refusal and the repair class each name (ADR 6901).
        let generation = u16::try_from(generation).ok();
        self.defines_no_object = generation.is_none();
        Ok(ObjectId::new(
            u32::try_from(number).map_err(|_| SyntaxError::Unexpected {
                at,
                found: format!("object number {number}"),
                expected: "a number within range",
            })?,
            generation.unwrap_or_else(|| {
                self.lexer.note(&repair::GENERATION_OUT_OF_RANGE, at);
                0
            }),
        ))
    }

    /// The entries of a damaged indirect object's dictionary that the file states readably.
    ///
    /// # Why this door exists beside [`Self::parse_indirect_object`], which refuses
    ///
    /// This module's rule is that an error is never a truncated object, and that rule is not
    /// relaxed: `parse_indirect_object` still refuses the whole object, every caller of it still
    /// sees a refusal, and nothing that reads a document through [`crate::Document::get`] reads
    /// a byte more than it did before. What this adds is a *second* answer, which a caller has
    /// to ask for by name and which comes with the offset the reading stopped at, so that no
    /// consumer can mistake it for a whole dictionary.
    ///
    /// # What a prefix of §7.3.7's dictionary is, and what it is not
    ///
    /// The clause makes a dictionary "a sequence of key-value pairs enclosed in double angle
    /// brackets", and says of the pairs:
    ///
    /// > The entries in a dictionary represent an associative table and as such shall be
    /// > unordered even though an arbitrary order may be imposed upon them when written in a
    /// > file. That ordering shall be ignored.
    ///
    /// So the entries this reads whole are **a subset of the dictionary's, every member of it
    /// the producer's own** — and they are *not* "the dictionary", because the clause states no
    /// extent for one beyond its closing `>>` and the order that picked this subset is the very
    /// order it tells a reader to ignore. Which of those two sentences a caller needs is the
    /// caller's business: `Document::get` needs the second and refuses; a recovery reading the
    /// file's own `/Type` declaration needs the first, and takes what is there while saying so.
    /// `doc/traps/parsers-and-streams.md` trap 5, and ADR 0784 for the whole argument.
    ///
    /// Returns `None` where there is no damaged dictionary at the cursor: no object header, an
    /// object whose value does not open with `<<`, or a dictionary that is whole — for which
    /// [`Self::parse_indirect_object`] is the call.
    ///
    /// # It does not resynchronise, and that is a decision rather than an omission
    ///
    /// The prefix stops at the first value that will not parse, even where the bytes past it are
    /// plainly more entries. §7.2.3 states the failing token's extent and §7.3's closed list of
    /// nine types says no object begins there, so skipping it would not be a guess about a
    /// *value's* extent — but the guarantee this whole door rests on is that every entry is the
    /// producer's own, and that comes from tokenising continuously from the `<<` under the same
    /// clause's "except within strings, streams, and comments". A gap ends it: one byte of damage
    /// on a literal string's `(` turns its contents into entries. ADR 0787, and `doc/todo/03` section 36.
    pub fn parse_damaged_dictionary(&mut self) -> Option<DamagedDictionary> {
        // not a repair: a header that does not parse names no damaged dictionary and returns
        // `None`; no value stands in.
        let id = self.parse_object_header().ok()?;
        if self.lexer.next_token() != Some(Token::DictOpen) {
            return None;
        }
        let (entries, failure) = self.read_dictionary_body();
        failure.map(|error| DamagedDictionary {
            id,
            entries,
            stopped_at: self.lexer.position(),
            error,
        })
    }

    /// Increments depth, failing if the limit is reached.
    fn enter(&mut self) -> SyntaxResult<()> {
        self.depth = self.depth.saturating_add(1);
        if self.depth > self.limits.max_depth {
            return Err(SyntaxError::LimitExceeded {
                at: self.lexer.position(),
                limit: "max_depth",
            });
        }
        Ok(())
    }
}

/// The most bytes `endstream` and the end-of-line before it can span: the keyword and CR LF.
const ENDSTREAM_SPAN: usize = b"endstream".len().saturating_add(2);

/// Whether `endstream` appears at `offset`, allowing leading whitespace, beside how many bytes
/// of `input` the answer looked at.
///
/// The second number is for a parser over a window of a longer file: an `offset` past the
/// input, or whitespace that runs to the input's end, is an answer the window could not give,
/// and the count says so by reaching past it. See [`Parser::examined`].
pub(crate) fn endstream_examined(input: &[u8], offset: usize) -> (bool, usize) {
    // not a repair: an offset past the input reads as no bytes, the end of the input, not a value
    // the file states.
    let rest = input.get(offset..).unwrap_or_default();
    let trimmed = rest
        .iter()
        .position(|&byte| !crate::lexer::is_whitespace(byte))
        .unwrap_or(rest.len());
    // not a repair: `trimmed` is at most `rest`'s length, so the slice always exists.
    let follows = rest
        .get(trimmed..)
        .unwrap_or_default()
        .starts_with(b"endstream");
    (
        follows,
        offset
            .saturating_add(trimmed)
            .saturating_add(b"endstream".len()),
    )
}

/// Spaces and tabs, and a comment, a stream wrote between its `stream` keyword and the end-of-line
/// marker, ISO 32000-2 §7.3.8.1, skipped by [`Parser::parse_stream_data`]'s recovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct KeywordPadding {
    /// Where the keyword ends and the padding begins: where the data would begin were the
    /// padding the data's, which is the reading the guard falls back to.
    pub(crate) keyword_end: usize,
    /// How many bytes were skipped.
    pub(crate) bytes: usize,
    /// Whether they end in a comment (§7.2.4), which is padding only where a stated length fits
    /// behind it: data may begin with a PERCENT SIGN too.
    pub(crate) comment: bool,
}

/// The offset past one end-of-line marker at `at`: CR LF, LF, or the CR alone §7.3.8.1 forbids
/// and files write. `at` itself where no marker begins there.
fn past_end_of_line(input: &[u8], at: usize) -> usize {
    match input.get(at) {
        Some(b'\r') if input.get(at.saturating_add(1)) == Some(&b'\n') => at.saturating_add(2),
        Some(b'\r' | b'\n') => at.saturating_add(1),
        _ => at,
    }
}

/// Finds the offset of the `endstream` keyword at or after `from`.
///
/// Returns the offset of the data end, excluding the end-of-line that precedes the
/// keyword — that byte belongs to the delimiter, not the data, and including it corrupts
/// every stream recovered this way.
///
/// # Why it looks for one byte before comparing nine
///
/// This search is not an error path. Table 5 makes `/Length` "shall be an indirect
/// reference" for a producer that does not know the length until the data is written, and a
/// parser cannot follow one (see [`Document::with_stated_length`]) — so on such a file this
/// runs on the launch path, from the stream's first byte to wherever `endstream` is.
///
/// `windows(9).position(..)` compares nine bytes at every offset and measured **five
/// instructions a byte**: 446 M of the 11 471 M it takes to interpret page one of
/// `doc/todo/44`'s witness, whose page content is one 49.7 MB stream with an indirect
/// length. Looking for `e` and comparing the other eight only where one is found is the
/// same answer for a fraction of the work, because compressed stream data holds about one
/// `e` in 256. ADR 0424 has the A/B.
///
/// [`Document::with_stated_length`]: crate::Document
fn find_endstream(input: &[u8], from: usize) -> Option<usize> {
    const NEEDLE: &[u8] = b"endstream";
    let haystack = input.get(from..)?;

    let mut at = 0usize;
    let found = loop {
        let hit = haystack
            .get(at..)?
            .iter()
            .position(|&byte| byte == b'e')?
            .saturating_add(at);
        if haystack
            .get(hit..)
            .is_some_and(|tail| tail.starts_with(NEEDLE))
        {
            break hit;
        }
        // Past the `e` that did not begin one, so the search always advances.
        at = hit.saturating_add(1);
    };

    Some(data_end(input, from, from.saturating_add(found)))
}

/// Where data that starts at `from` ends when the `endstream` keyword is at `keyword_at`: one
/// end-of-line sequence before the keyword belongs to the delimiter, not the data.
fn data_end(input: &[u8], from: usize, keyword_at: usize) -> usize {
    let mut end = keyword_at;
    if end > from && input.get(end.saturating_sub(1)) == Some(&b'\n') {
        end = end.saturating_sub(1);
    }
    if end > from && input.get(end.saturating_sub(1)) == Some(&b'\r') {
        end = end.saturating_sub(1);
    }
    end
}

/// Every `endstream` keyword of one input, found in one pass, for the header scans (ADR 5605).
///
/// A scan parses every `N G obj` candidate, and a candidate that is a stream asks where its data
/// ends. Searched from each candidate, that is a pass over the rest of the file per candidate —
/// review 2490's N02, a megabyte of `1 0 obj<<>>stream` repeated with no `endstream` costing tens
/// of gigabytes. Here the search is made once, and each question is a binary search.
///
/// Each keyword is kept beside where the white-space run before it begins, so that "does
/// `endstream` follow this offset, past white-space" is answered without walking the run: the
/// question [`endstream_examined`] answers for one stream, asked once per candidate.
#[derive(Debug)]
pub(crate) struct EndstreamIndex {
    /// `(where the white-space before the keyword begins, where the keyword begins)`, in order.
    keywords: Vec<(usize, usize)>,
}

impl EndstreamIndex {
    /// Finds every `endstream` in `input`, exactly the positions [`find_endstream`] would find.
    pub(crate) fn of(input: &[u8]) -> Self {
        const NEEDLE: &[u8] = b"endstream";
        let mut keywords = Vec::new();
        let mut at = 0usize;
        // Where the last keyword ended: a white-space run is walked back no further, so the walks
        // together read each byte at most once.
        let mut previous_end = 0usize;
        while let Some(hit) = input
            .get(at..)
            .and_then(|rest| rest.iter().position(|&byte| byte == b'e'))
        {
            let keyword_at = at.saturating_add(hit);
            at = keyword_at.saturating_add(1);
            if !input
                .get(keyword_at..)
                .is_some_and(|tail| tail.starts_with(NEEDLE))
            {
                continue;
            }
            let mut space_from = keyword_at;
            while space_from > previous_end
                && input
                    .get(space_from.saturating_sub(1))
                    .is_some_and(|&byte| crate::lexer::is_whitespace(byte))
            {
                space_from = space_from.saturating_sub(1);
            }
            keywords.push((space_from, keyword_at));
            previous_end = keyword_at.saturating_add(NEEDLE.len());
            at = previous_end;
        }
        Self { keywords }
    }

    /// The first keyword at or after `from`, as [`find_endstream`] answers it.
    fn first_from(&self, from: usize) -> Option<(usize, usize)> {
        let index = self
            .keywords
            .partition_point(|&(_, keyword_at)| keyword_at < from);
        self.keywords.get(index).copied()
    }

    /// [`find_endstream`]'s answer for data that starts at `from` in `input`, the input this
    /// index was built over.
    pub(crate) fn find(&self, input: &[u8], from: usize) -> Option<usize> {
        let (_, keyword_at) = self.first_from(from)?;
        Some(data_end(input, from, keyword_at))
    }

    /// [`endstream_examined`]'s first answer: whether `endstream` follows `offset`, past
    /// white-space. It does exactly where the first keyword at or after `offset` has nothing but
    /// white-space between `offset` and it.
    pub(crate) fn follows(&self, offset: usize) -> bool {
        self.first_from(offset)
            .is_some_and(|(space_from, _)| space_from <= offset)
    }
}

/// ISO 32000-2 §7.3.7's dictionary, on the two rules a reader can get wrong.
#[cfg(test)]
mod tests {
    use super::Parser;
    use crate::{Limits, Object};

    fn dictionary(source: &str) -> crate::Dictionary {
        let mut parser = Parser::at(source.as_bytes(), 0, Limits::default());
        match parser.parse_object() {
            Ok(Object::Dictionary(dict)) => dict,
            other => panic!("expected a dictionary, got {other:?}"),
        }
    }

    /// §7.3.3 admits no object spelled `.`, so nothing may be parsed from one.
    ///
    /// Both numeric forms are stated as "one or more decimal digits", so a run of regular
    /// characters holding none is not a numeric object; the lexer returns it as the keyword
    /// it is and this is what the parser then does with it. The pair is the point (trap 8):
    /// the two dictionaries differ in one character, and the conforming half has to read as
    /// a number for the refusal of the other half to mean anything.
    ///
    /// Reading `.` as zero is what a fallback would do, and in a `/MediaBox` or a `/Matrix`
    /// that is a page the wrong size rather than a file the reader complained about.
    #[test]
    fn a_number_with_no_digit_is_refused_rather_than_read_as_zero() {
        let conforming = dictionary("<< /Rotate 0 >>");
        assert_eq!(conforming.get("Rotate"), Some(&Object::Integer(0)));

        let mut parser = Parser::at(b"<< /Rotate . >>", 0, Limits::default());
        let refused = parser.parse_object();
        assert!(
            matches!(refused, Err(crate::SyntaxError::Unexpected { ref found, .. }) if found == "."),
            "`.` is no object and has to be said so, not read as zero: {refused:?}"
        );
    }

    /// §7.3.7: "Multiple entries in the same dictionary shall not have the same key."
    ///
    /// A requirement on the *file*, with no recovery stated, so keeping the first is a
    /// decision. It is pinned here because the alternative is equally defensible and a
    /// silent change of mind would move pixels in files nobody would think to re-check.
    #[test]
    fn a_repeated_key_keeps_the_first_value() {
        let dict = dictionary("<< /Type /Page /Type /Pages >>");

        assert_eq!(
            dict.get("Type"),
            Some(&Object::Name(crate::Name::new(*b"Page")))
        );
    }

    /// §7.3.7:
    ///
    /// > A dictionary entry whose value is null … shall be treated the same as if the entry
    /// > does not exist.
    ///
    /// This used to be asserted through `Document::get_key`, which answers `Null` for an
    /// absent key — so the assertion was the implementation restated and passed while
    /// `Dictionary::get` still handed back `Some(Null)`, `len` still counted the entry and
    /// `iter` still yielded it. "The same as if the entry does not exist" is a statement
    /// about the *dictionary*, so it is asserted about the dictionary.
    #[test]
    fn a_null_value_reads_the_same_as_an_absent_key() {
        let present = dictionary("<< /Mask null >>");
        let absent = dictionary("<< >>");

        assert_eq!(present, absent);
        assert_eq!(present.get("Mask"), None);
        assert_eq!(present.len(), 0);
    }

    /// The same rule, and the one place it could still be seen: §8.9.7's inline images
    /// decide between an abbreviated key and its full spelling by *presence*, so a
    /// `/Filter null` would have made a dictionary that both has and has not got a filter.
    #[test]
    fn a_null_value_does_not_survive_beside_a_real_one() {
        let dict = dictionary("<< /F null /Filter /FlateDecode >>");

        assert_eq!(dict.get("F"), None);
        assert_eq!(dict.len(), 1);
    }

    /// Parses `source` as one object and names every repair class the reading logged.
    fn parsed(source: &str) -> (crate::SyntaxResult<Object>, Vec<&'static str>) {
        let mut parser = Parser::at(source.as_bytes(), 0, Limits::default());
        let object = parser.parse_object();
        let logged = parser
            .repairs()
            .iter()
            .map(|repair| repair.class.name)
            .collect();
        (object, logged)
    }

    /// §7.3.7: an array or a dictionary where a key belongs is a stray value, and nothing inside
    /// it is an entry of the dictionary around it.
    ///
    /// The pair is the point (trap 8): the same entries with the stray value taken out read as
    /// the two entries, and with it in they still read as those two — never as the inner `/B`,
    /// and never cut short at the inner `>>`.
    #[test]
    fn a_value_where_a_key_belongs_is_skipped_whole() {
        let clean = dictionary("<< /A 1 /C 3 >>");
        assert_eq!(clean.len(), 2);

        for source in ["<< /A 1 [ /B 2 ] /C 3 >>", "<< /A 1 << /B 2 >> /C 3 >>"] {
            let (object, logged) = parsed(source);
            let Ok(Object::Dictionary(dict)) = object else {
                panic!("{source}: expected a dictionary, got {object:?}");
            };
            assert_eq!(dict, clean, "{source}: the stray value's /B is no entry");
            assert_eq!(logged, ["syntax/key-not-a-name"], "{source}");
        }
    }

    /// A stray value that does not itself read ends the dictionary where it failed, as a failing
    /// entry value does: the reading does not resynchronise (ADR 0787).
    #[test]
    fn a_stray_value_that_does_not_read_refuses_the_dictionary() {
        let (object, _) = parsed("<< /A 1 [ /B . ] /C 3 >>");
        assert!(object.is_err(), "{object:?}");
    }

    /// §7.5.4's "maximum generation number is 65,535" and §7.3.10's "treated as a reference to the
    /// null object": `90 70000 R` is a reference that names nothing, so it is null — an absent entry
    /// in a dictionary (§7.3.7) and a null element in an array — and never the integer 90.
    ///
    /// The conforming half reads the same three tokens with the generation in range as the
    /// reference it is.
    #[test]
    fn a_reference_past_the_range_reads_as_null_and_not_as_its_object_number() {
        let (conforming, logged) = parsed("<< /Rotate 90 65535 R /B 1 >>");
        let Ok(Object::Dictionary(conforming)) = conforming else {
            panic!("{conforming:?}");
        };
        assert_eq!(
            conforming.get("Rotate"),
            Some(&Object::Reference(crate::ObjectId::new(90, 65_535)))
        );
        assert!(logged.is_empty(), "{logged:?}");

        let (object, logged) = parsed("<< /Rotate 90 70000 R /B 1 >>");
        let Ok(Object::Dictionary(dict)) = object else {
            panic!("{object:?}");
        };
        assert_eq!(dict.get("Rotate"), None);
        assert_eq!(dict.get("B"), Some(&Object::Integer(1)));
        assert_eq!(dict.len(), 1);
        assert_eq!(logged, ["syntax/reference-out-of-range"]);

        for source in ["[90 70000 R 4]", "[4294967296 0 R 4]", "[-1 0 R 4]"] {
            let (object, logged) = parsed(source);
            let Ok(Object::Array(items)) = object else {
                panic!("{source}: {object:?}");
            };
            assert_eq!(
                items.to_vec(),
                [Object::Null, Object::Integer(4)],
                "{source}"
            );
            assert_eq!(logged, ["syntax/reference-out-of-range"], "{source}");
        }
    }
}
