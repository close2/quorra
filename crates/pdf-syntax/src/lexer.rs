//! Byte-level tokenisation of PDF syntax.
//!
//! # Bytes, not text
//!
//! PDF is a byte format. Names, strings and comments may hold arbitrary bytes, and the
//! specification defines whitespace and delimiters as byte values. Decoding to `str`
//! anywhere in here would either reject valid files or invent replacement characters, so
//! the lexer works on `&[u8]` throughout.
//!
//! # Termination on any input
//!
//! Every method advances the cursor or returns. Malformed input is the normal case — real
//! files are routinely truncated or corrupt — so the lexer never loops waiting for a
//! terminator that may not arrive.

use crate::repair::{self, Repair, RepairClass, SITES_KEPT_PER_CLASS, Site};

/// Byte classification per ISO 32000-2 §7.2.3.
mod class {
    /// Whitespace: null, tab, line feed, form feed, carriage return, space.
    #[must_use]
    pub const fn is_whitespace(byte: u8) -> bool {
        matches!(byte, 0 | b'\t' | b'\n' | 0x0c | b'\r' | b' ')
    }

    /// The eight delimiter characters a byte of PDF syntax can be one of.
    ///
    /// ISO 32000-2 §7.2.3's Table 2 lists ten, and the two it lists beyond these are conditional
    /// rather than general — the clause says so in the sentence that introduces the table:
    ///
    /// > The delimiter characters { and } (LEFT CURLY BRACE (7Bh) and RIGHT CURLY BRACE (7Dh))
    /// > are additional delimiter characters within Type 4 PostScript calculator functions
    /// > (see 7.10.5 "Type 4 (PostScript calculator) functions").
    ///
    /// Errata Collection 3's Issue #365 writes that condition into the table itself, as a
    /// footnote on the `{` and `}` rows saying they are *additional delimiter characters only
    /// within Type 4 PostScript calculator functions* — so outside such a program the two are
    /// **regular** characters, and `/A{B}` is one name rather than a name and three tokens.
    ///
    /// This predicate is therefore the general classification and nothing here lexes a type 4
    /// program: `pdf_model::function::compile_postscript` tokenises one itself, where the two
    /// braces do delimit. `doc/errata-read.md` has the erratum with its rectangles.
    #[must_use]
    pub const fn is_delimiter(byte: u8) -> bool {
        matches!(byte, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'/' | b'%')
    }

    /// Which of the 256 byte values are regular, decided at compile time by the two
    /// predicates above.
    ///
    /// **A table because of what the predicates compile to in a per-byte loop.** The two
    /// `matches!` above are a dozen instructions together: the whitespace set fits one
    /// 64-bit mask, the delimiters straddled 37 to 125 and needed two — and `read_regular_run`
    /// asks the question once per byte of every token. On `doc/todo/44`'s witness, one page
    /// of 141 MiB carrying 20.8 million tokens, that function alone was **15.57%** of
    /// interpreting the page, at about seventeen instructions a byte; against a table it is
    /// a load and a test. ADR 0370 has the A/B, and it was taken when the delimiter set still
    /// held the two braces: dropping those narrows it to 37 through 93, so the predicate this
    /// table replaces is cheaper than the one that was measured. The table stays on the
    /// measurement that exists rather than on an argument about masks.
    ///
    /// The classification is still stated exactly once, in the two predicates: this is
    /// their answer, tabulated, not a second copy of §7.2.3's sets.
    const REGULAR: [bool; 256] = {
        let mut table = [false; 256];
        let mut code = 0_usize;
        while code < 256 {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "the loop condition bounds `code` to 0..256, which is u8's range"
            )]
            let byte = code as u8;
            table[code] = !is_whitespace(byte) && !is_delimiter(byte);
            code = code.saturating_add(1);
        }
        table
    };

    /// A regular character: neither whitespace nor a delimiter.
    #[must_use]
    pub fn is_regular(byte: u8) -> bool {
        // The index is a `u8` widened to `usize`, so it is inside a 256-entry table by
        // construction and the compiler elides the bounds check.
        REGULAR[byte as usize]
    }
}

pub use class::{is_delimiter, is_regular, is_whitespace};

/// A lexical token.
///
/// Numbers are not converted here. `1 0 R` is three tokens, and only the parser knows
/// whether a leading integer begins a reference, so the lexer reports what it saw and
/// lets the parser decide.
///
/// A keyword *borrows* its bytes from the input; names and strings own theirs. The split
/// is not taste but what each variant is: a keyword and a number are spans of the input
/// verbatim, while a name's `#`-escapes and a string's backslash and hexadecimal forms
/// are *decoded*, so their bytes may not exist in the input at all. Borrowing the
/// verbatim spans is what removed a heap allocation per token on a content stream of
/// twenty million tokens, where the allocator was a fifth of the whole interpretation
/// (ADR 0341).
#[derive(Debug, Clone, PartialEq)]
pub enum Token<'a> {
    /// An integer.
    Integer(i64),
    /// A real number.
    Real(f64),
    /// A name, with `#`-escapes already resolved.
    Name(Vec<u8>),
    /// A string, decoded from either literal `(...)` or hexadecimal `<...>` form.
    String(Vec<u8>),
    /// `[`
    ArrayOpen,
    /// `]`
    ArrayClose,
    /// `<<`
    DictOpen,
    /// `>>`
    DictClose,
    /// A bare keyword such as `obj`, `endobj`, `stream`, `true`, `xref`, borrowed from
    /// the input it was lexed from.
    ///
    /// Also every run of regular characters that spells no object at all, which by §7.3.3
    /// includes a run holding no decimal digit — `.` and `-` are keywords here, not zeroes.
    Keyword(&'a [u8]),
}

/// What §7.3.4.3's hexadecimal strings looked like **as written**, which their values do not say.
///
/// > If the final digit of a hexadecimal string is missing -that is, if there is an odd number of
/// > digits -the final digit shall be assumed to be 0.
///
/// A reader obeying that sentence produces the same bytes for `<901FA>` as for `<901FA0>`, and a
/// reader obeying the white-space sentence above it produces the same bytes for `<48 45>` as for
/// `<4845>`. So the *value* of a hexadecimal string cannot answer any question about how it was
/// written, and there are such questions: ISO 19005-2 section 6.1.6 and ISO 19005-4 section 6.1.5
/// forbid the odd count outright, and §7.3.4.3's own first sentence — a hexadecimal string "shall
/// be written as a sequence of hexadecimal digits (0 -9 and A -F or a -f)" — is not satisfied by a
/// string carrying anything else.
///
/// Counted here rather than reconstructed by a second reader, because a second reader would have
/// to re-derive which `<` opens a string and which opens a dictionary, and one of the two would
/// eventually be wrong. Nothing here is derived from the *value*: it is what the bytes said.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HexadecimalStrings {
    /// How many hexadecimal strings this lexer has read.
    pub read: u64,
    /// How many stated an odd number of digits, so that the completion rule above applied.
    pub completed: u64,
    /// Where the first of those began — the offset of its `<`.
    pub first_completed_at: Option<usize>,
    /// How many held a byte that is neither a hexadecimal digit nor a white-space character.
    pub strayed: u64,
    /// Where the first of those began — the offset of its `<`.
    pub first_strayed_at: Option<usize>,
}

/// A number ISO 32000-2 §7.3.3 does not spell, read anyway, and what reading it left out.
///
/// The clause writes both numeric forms as decimal digits with an optional sign and an
/// optional PERIOD, and `Lexer::read_number` reads a run that departs from that — `1.2.3`,
/// `1-2`, `12pt` — as the number the clause's own grammar spells off its front, because a
/// content stream still has to draw. What that costs is recorded here rather than lost: the
/// run as the file wrote it, and the tail the value does not account for. **The tail is never
/// empty**: a run the grammar reads whole is a number the clause spells and leaves no salvage,
/// and a run the grammar reads nothing of — `--5`, `.-1` — is no salvage either but the
/// keyword it lexically is, which is where `salvage_number` says why.
///
/// **The lexer records the tail and does not judge it**, because judging it takes a vocabulary
/// this crate does not have. §7.2.3 makes the whole run one token and §7.3.3 makes it no
/// number, and that is all clause 7 says; whether the tail is a unit a producer appended
/// (`pt`) or an operator the run swallowed (`5f`, where `f` is §8.2 Table 50's fill) is a
/// question about §7.8.2's operators, which is `pdf-model`'s content reader's to ask. It asks
/// it through [`Lexer::salvaged`], and hands the interpreter the whole run as the keyword it
/// lexically is where the answer is an operator — a mark lost, reported — and the salvaged
/// value where it is not — a spelling, read (ADR 1004).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Salvage<'a> {
    /// The whole run of regular characters, as written.
    pub run: &'a [u8],
    /// The bytes of `run` the salvaged value does not account for — `.3` of `1.2.3`, `-2` of
    /// `1-2`, `pt` of `12pt` — never empty, and never the whole run.
    pub dropped: &'a [u8],
}

/// Where a [`Lexer`] stood, taken by [`Lexer::mark`] and given back by [`Lexer::restore`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct Mark<'a> {
    position: usize,
    examined: usize,
    hexadecimal: HexadecimalStrings,
    salvage: Option<Salvage<'a>>,
    wide_integer: Option<&'a [u8]>,
    repairs: usize,
}

/// A cursor over PDF bytes yielding tokens.
#[derive(Debug, Clone)]
pub struct Lexer<'a> {
    input: &'a [u8],
    position: usize,
    /// The furthest byte a rewind gave up, or a lookahead reported; see [`Self::examined`].
    examined: usize,
    /// The furthest position a look-ahead that was taken back came to; see [`Self::furthest`].
    taken_back: usize,
    /// What the hexadecimal strings read so far looked like; see [`HexadecimalStrings`].
    hexadecimal: HexadecimalStrings,
    /// The salvage behind the last token [`Self::next_token`] returned; see [`Self::salvaged`].
    salvage: Option<Salvage<'a>>,
    /// The run behind the last token where it spelled an integer `i64` cannot hold; see
    /// [`Self::integer_out_of_range`].
    wide_integer: Option<&'a [u8]>,
    /// Where the last integer token spelled with a sign or a leading zero ended. Written only
    /// for such a token, so that every other token pays nothing for it; read by the parser for
    /// §7.3.10's spelling of a reference (ADR 3689).
    signed_or_padded_end: usize,
    /// The repairs lexing has needed over this lexer's life; see [`Self::repairs`].
    repairs: Vec<Repair>,
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "cursor arithmetic is saturating throughout and every index is taken with \
              `get`, so no operation can overflow or go out of bounds"
)]
impl<'a> Lexer<'a> {
    /// Creates a lexer over `input`.
    #[must_use]
    pub fn new(input: &'a [u8]) -> Self {
        Self {
            input,
            position: 0,
            examined: 0,
            taken_back: 0,
            hexadecimal: HexadecimalStrings {
                read: 0,
                completed: 0,
                first_completed_at: None,
                strayed: 0,
                first_strayed_at: None,
            },
            salvage: None,
            wide_integer: None,
            signed_or_padded_end: 0,
            repairs: Vec::new(),
        }
    }

    /// Creates a lexer positioned at `offset`, clamped to the end of the input.
    ///
    /// Clamped rather than rejected because a cross-reference table pointing past the end
    /// of the file is a common corruption, and the caller recovers by scanning instead.
    #[must_use]
    pub fn at(input: &'a [u8], offset: usize) -> Self {
        Self {
            input,
            position: offset.min(input.len()),
            examined: 0,
            taken_back: 0,
            hexadecimal: HexadecimalStrings {
                read: 0,
                completed: 0,
                first_completed_at: None,
                strayed: 0,
                first_strayed_at: None,
            },
            salvage: None,
            wide_integer: None,
            signed_or_padded_end: 0,
            repairs: Vec::new(),
        }
    }

    /// Returns the current byte offset.
    #[must_use]
    pub fn position(&self) -> usize {
        self.position
    }

    /// The salvage behind the last token [`Self::next_token`] returned, if there was one.
    ///
    /// `Some` exactly when that token is a number read out of a run §7.3.3 does not spell, and
    /// it says what the run was and which of its bytes the value leaves out. `None` for every
    /// other token, including a number the clause's own fixed format read whole — so a caller
    /// that never asks sees exactly what it always saw.
    #[must_use]
    pub const fn salvaged(&self) -> Option<Salvage<'a>> {
        self.salvage
    }

    /// The run behind the last token [`Self::next_token`] returned where that run spells an
    /// integer too large for `i64`, as the file wrote it.
    ///
    /// ISO 32000-2 §7.3.3 makes a run of digits with an optional sign an integer whatever its
    /// length, and `Token::Integer` holds an `i64`; such a run is handed over as the nearest
    /// `Token::Real`, which is what a reader drawing the page needs from it. A validator needs
    /// the other half, that the file wrote an *integer* (ISO 19005's limits on the two kinds
    /// differ), and asks it here (ADR 3393). `None` for every other token.
    #[must_use]
    pub const fn integer_out_of_range(&self) -> Option<&'a [u8]> {
        self.wide_integer
    }

    /// Where the last integer token this lexer read that was written with a sign or a leading
    /// zero (`+1`, `-0`, `01`, `00`) ended, or 0 where none was. Errata Collection issue #379's
    /// grammar for an object or generation number admits neither, so a reference whose numbers
    /// end here is spelled outside it.
    #[must_use]
    pub(crate) const fn signed_or_padded_end(&self) -> usize {
        self.signed_or_padded_end
    }

    /// The repairs lexing has needed so far, each at its offset into this lexer's input (ADR
    /// 3477): a string or a hexadecimal string with no end, a name escape with no digits, a
    /// delimiter that closes nothing, a number the clause does not spell.
    ///
    /// Accumulated over the lexer's life for the reason [`Self::hexadecimal_strings`] is, and
    /// empty — no allocation, one length test for a caller that asks — wherever the input was
    /// well formed. The caller that knows what the input is records them on its document with
    /// [`crate::Document::record_repairs`].
    #[must_use]
    pub fn repairs(&self) -> &[Repair] {
        &self.repairs
    }

    /// Records a repair at `at`, an offset into the input.
    ///
    /// The same repair twice in a row is one: a parser that rewinds lexes a token again. At most
    /// [`SITES_KEPT_PER_CLASS`] are kept, so that a stream of a million unmatched delimiters
    /// costs no more than a log keeps.
    #[cold]
    pub(crate) fn note(&mut self, class: &'static RepairClass, at: usize) {
        let repair = Repair::new(class, Site::Offset(at));
        if self.repairs.len() < SITES_KEPT_PER_CLASS && self.repairs.last() != Some(&repair) {
            self.repairs.push(repair);
        }
    }

    /// What the hexadecimal strings read so far looked like as written.
    ///
    /// Accumulated over this lexer's whole life rather than reset per token, because the caller
    /// that wants it is judging a *span of bytes* — an indirect object, a content stream — and
    /// not a token. A caller wanting one token's answer lexes that token with a lexer of its own.
    #[must_use]
    pub const fn hexadecimal_strings(&self) -> HexadecimalStrings {
        self.hexadecimal
    }

    /// Where this lexer stands, for a look-ahead that may be taken back with [`Self::restore`].
    ///
    /// **A mark rather than a clone of the lexer**, and it is the launch path's: a parser asks
    /// whether `1` is the start of `1 0 R` at every integer it reads, and a clone copies and later
    /// drops the repair log with it, which cost every open on the launch path between 1 and 2 per
    /// cent of its instructions (ADR 3561). A mark is a few words copied; the log is cut back to
    /// its length instead.
    #[must_use]
    pub(crate) const fn mark(&self) -> Mark<'a> {
        Mark {
            position: self.position,
            examined: self.examined,
            hexadecimal: self.hexadecimal,
            salvage: self.salvage,
            wide_integer: self.wide_integer,
            repairs: self.repairs.len(),
        }
    }

    /// Takes back everything lexed since `mark`: the cursor, what was examined, the hexadecimal
    /// strings counted, the last token's salvage and wide integer, and the repairs noted — the
    /// state a clone made at the mark would have had.
    pub(crate) fn restore(&mut self, mark: Mark<'a>) {
        self.taken_back = self.taken_back.max(self.position);
        self.position = mark.position;
        self.examined = mark.examined;
        self.hexadecimal = mark.hexadecimal;
        self.salvage = mark.salvage;
        self.wide_integer = mark.wide_integer;
        self.repairs.truncate(mark.repairs);
    }

    /// Moves the cursor, clamped to the end of the input.
    pub fn seek(&mut self, offset: usize) {
        self.examined = self.examined.max(self.position);
        self.taken_back = self.taken_back.max(self.position);
        self.position = offset.min(self.input.len());
    }

    /// How many bytes of the input, from its start, the tokens read so far depended on.
    ///
    /// The cursor moves backwards only through [`Self::seek`], so the furthest it has been is
    /// the furthest position a seek gave up, or the position now. One more than that, because a
    /// token's *end* is decided by the byte after it — `123` followed by the input's end is a
    /// shorter number than `123` followed by `4` — and `<<`, `>>` and a CR LF pair are read one
    /// byte past the cursor. A parser reading a *window* of a longer file hands this number
    /// back to `crate::FileBytes::parse_from`, which grows the window until nothing at its
    /// end was examined; a parser over a whole file has no use for it. ADR 0809.
    #[must_use]
    pub fn examined(&self) -> usize {
        self.examined.max(self.position).saturating_add(1)
    }

    /// The furthest position the cursor has been at, whether or not it was taken back.
    ///
    /// Every byte before it was read, and a few times at the most: a look-ahead begins at a token
    /// and is two tokens long. [`Self::examined`] is not that, since [`Self::restore`] takes it back
    /// and [`Self::note_examined`] moves it past bytes nobody read.
    pub(crate) fn furthest(&self) -> usize {
        self.taken_back.max(self.position)
    }

    /// Records that bytes up to `upto` decided something, for a look-ahead the cursor did not
    /// make — a search for `endstream`, or a stated length checked against the input's end.
    pub(crate) fn note_examined(&mut self, upto: usize) {
        self.examined = self.examined.max(upto);
    }

    /// Returns the whole input.
    #[must_use]
    pub fn input(&self) -> &'a [u8] {
        self.input
    }

    /// Returns the byte at the cursor without consuming it.
    #[must_use]
    pub fn peek(&self) -> Option<u8> {
        self.input.get(self.position).copied()
    }

    /// Returns `true` when the cursor is at or past the end.
    #[must_use]
    pub fn is_at_end(&self) -> bool {
        self.position >= self.input.len()
    }

    /// Skips whitespace and comments.
    ///
    /// A comment runs from `%` to the next end of line. This is folded in with whitespace
    /// because the specification permits a comment anywhere whitespace is allowed, so
    /// every caller that skips one must skip the other.
    #[inline]
    pub fn skip_whitespace(&mut self) {
        while let Some(byte) = self.peek() {
            if is_whitespace(byte) {
                self.position = self.position.saturating_add(1);
            } else if byte == b'%' {
                while let Some(byte) = self.peek() {
                    if byte == b'\n' || byte == b'\r' {
                        break;
                    }
                    self.position = self.position.saturating_add(1);
                }
            } else {
                break;
            }
        }
    }

    /// Reads the next token, or `None` at end of input.
    ///
    /// Unrecognised bytes are consumed as a keyword rather than raising an error, so the
    /// parser sees `Keyword` and decides. That keeps recovery policy in one place instead
    /// of spread between lexer and parser.
    ///
    /// **Two kinds of token are read in this body and every other in `Self::next_token_at`**,
    /// and the split is a measurement, not a second grammar. A number §7.3.3's fixed format
    /// reads whole and a keyword are what a content stream is made of — 76.9 million of the
    /// 78.2 million tokens on the owner's `demo_heavy_engineering_A1.pdf` — and each is the
    /// first thing `Self::next_token_at`'s own match would have done with its first byte:
    /// a byte that may begin a number goes to the same `Self::fixed_format_token` that
    /// `Self::read_number` asks first, and a regular byte that cannot begin one is that
    /// match's last arm. Anything else, and a number the fixed format declines, takes the
    /// match unchanged. What the split buys is a body of 730 bytes where the whole match, with
    /// its strings and names, was 4 095, on the path almost every token takes. On the witness it
    /// took lexing from 15.33 G to 14.39 G instructions (callgrind, one thread) and the page's
    /// interpretation from 2.180 s to 2.153 s (pinned, the minimum of three interleaved runs).
    /// Inlining the content reader's wrapper into its loop as well cut another 1.09 G and cost
    /// 0.41 s, so it is not done (ADR 1833).
    #[inline]
    pub fn next_token(&mut self) -> Option<Token<'a>> {
        // Cleared before anything is read, so that the answers of [`Self::salvaged`] and
        // [`Self::integer_out_of_range`] are always about the token this call returns and never
        // about an earlier one.
        self.salvage = None;
        self.wide_integer = None;
        self.skip_whitespace();
        self.token_here()
    }

    /// [`Self::next_token`] for a caller that has skipped the white space and comments before the
    /// token itself, with [`Self::skip_whitespace`], to ask something of its first byte.
    ///
    /// Such a caller skips once rather than twice: the content reader asks whether a string begins
    /// there before every operand of a page with no font in force (ADR 1861). The cursor must be
    /// where [`Self::skip_whitespace`] left it — at a byte that begins a token, or at the end; at a
    /// comment's `%` the comment would be read as tokens.
    #[inline]
    pub fn token_at_cursor(&mut self) -> Option<Token<'a>> {
        self.salvage = None;
        self.wide_integer = None;
        self.token_here()
    }

    /// The body [`Self::next_token`] and [`Self::token_at_cursor`] share, from the token's first
    /// byte.
    ///
    /// Always inlined, so that `next_token` is the one function it was before the second entry
    /// existed and every parser that calls it is compiled as it was: with this body an ordinary
    /// `#[inline]` function, `next_token` became the skip and a call, and the object parser took
    /// the skip into itself — 0.2 % more instructions opening ISO 32000-2's first page, and up
    /// to 0.7 % more on the launch documents (ADR 1861).
    #[expect(
        clippy::inline_always,
        reason = "measured: the object parser's inlining of `next_token` depends on its size"
    )]
    #[inline(always)]
    fn token_here(&mut self) -> Option<Token<'a>> {
        let byte = self.peek()?;
        // A number opening on a digit 1 to 9 is split from the rest of its first bytes so that
        // only a sign, a PERIOD or a `0` pays the test §7.3.10's spelling needs (ADR 3689).
        if matches!(byte, b'1'..=b'9') {
            if let Some(token) = self.fixed_format_token::<false>() {
                return Some(token);
            }
        } else if matches!(byte, b'+' | b'-' | b'.' | b'0') {
            if let Some(token) = self.fixed_format_token::<true>() {
                return Some(token);
            }
        } else if is_regular(byte) {
            return Some(Token::Keyword(self.read_regular_run()));
        }
        self.next_token_at(byte)
    }

    /// [`Self::next_token`] for every token but the two its own body reads, from the token's
    /// first byte.
    ///
    /// Out of line so that the reads that allocate — a name, a string — and the delimiters
    /// stay out of the body every token runs; see [`Self::next_token`].
    #[inline(never)]
    fn next_token_at(&mut self, byte: u8) -> Option<Token<'a>> {
        match byte {
            b'[' => {
                self.position = self.position.saturating_add(1);
                Some(Token::ArrayOpen)
            }
            b']' => {
                self.position = self.position.saturating_add(1);
                Some(Token::ArrayClose)
            }
            b'/' => {
                self.position = self.position.saturating_add(1);
                Some(Token::Name(self.read_name()))
            }
            b'(' => {
                self.position = self.position.saturating_add(1);
                Some(Token::String(self.read_literal_string()))
            }
            b'<' => {
                if self.input.get(self.position.saturating_add(1)) == Some(&b'<') {
                    self.position = self.position.saturating_add(2);
                    Some(Token::DictOpen)
                } else {
                    self.position = self.position.saturating_add(1);
                    Some(Token::String(self.read_hex_string()))
                }
            }
            b'>' => {
                if self.input.get(self.position.saturating_add(1)) == Some(&b'>') {
                    self.position = self.position.saturating_add(2);
                    Some(Token::DictClose)
                } else {
                    // A lone `>` is malformed. Consumed so the cursor always advances;
                    // reported as a keyword so the parser can complain about it.
                    self.note(&repair::DELIMITER_UNMATCHED, self.position);
                    self.position = self.position.saturating_add(1);
                    Some(Token::Keyword(b">"))
                }
            }
            b')' => {
                // An unmatched `)`. As above: consume and report.
                self.note(&repair::DELIMITER_UNMATCHED, self.position);
                self.position = self.position.saturating_add(1);
                Some(Token::Keyword(b")"))
            }
            b'+' | b'-' | b'.' | b'0'..=b'9' => Some(self.read_number()),
            _ => {
                let keyword = self.read_regular_run();
                if keyword.is_empty() {
                    // Not whitespace, not a delimiter we handle, yet no regular bytes:
                    // unreachable given the classification above, but consuming one byte
                    // guarantees progress rather than trusting that analysis.
                    self.position = self.position.saturating_add(1);
                    return self.next_token();
                }
                Some(Token::Keyword(keyword))
            }
        }
    }

    /// Consumes a run of regular characters, borrowed from the input.
    ///
    /// Borrowed rather than copied: on the largest content stream any instrument of this
    /// project has printed — 141 MiB carrying 20.8 million tokens, `doc/todo/44` — the
    /// `.to_vec()` this ended in was one short-lived heap allocation per token and put the
    /// allocator at ~20.8% of the whole interpretation (ADR 0341 has the A/B).
    ///
    /// **The `peek` loop stays, and that is a measurement rather than an oversight.** Finding
    /// the run in one pass over the slice instead — a slice iterator carrying its own end, so
    /// the bounds check and the cursor store are paid once rather than per byte — was built
    /// and measured on the same witness at **+2.64%**, this function itself 1.1% worse: LLVM
    /// had already removed what the rewrite was meant to remove, and what it added was a
    /// second cursor to re-fuse. What was costing seventeen instructions a byte here was
    /// [`is_regular`], and that is where it went (ADR 0370).
    fn read_regular_run(&mut self) -> &'a [u8] {
        let start = self.position;
        while self.peek().is_some_and(is_regular) {
            self.position = self.position.saturating_add(1);
        }
        // not a repair: a range of the input by this reader's own cursor, not a value the file
        // states.
        self.input.get(start..self.position).unwrap_or_default()
    }

    /// The number at the cursor where §7.3.3's fixed format reads the whole token, and nothing
    /// otherwise: [`fixed_format_number`] read off the cursor, standing only where the byte it
    /// stopped at also ends the token. [`Self::read_number`] explains the condition, and both
    /// [`Self::next_token`] and it ask this one statement of it.
    ///
    /// `MAY_BE_SIGNED_OR_PADDED` is false where the caller has seen the first byte is a digit 1
    /// to 9, which no sign and no leading zero can be; otherwise an integer opening on a sign or
    /// on a `0` followed by more is marked for [`Self::signed_or_padded_end`].
    #[inline]
    fn fixed_format_token<const MAY_BE_SIGNED_OR_PADDED: bool>(&mut self) -> Option<Token<'a>> {
        // not a repair: a range of the input by this reader's own cursor, not a value the file
        // states.
        let rest = self.input.get(self.position..).unwrap_or_default();
        let (value, taken) = fixed_format_number(rest)?;
        if rest.get(taken).copied().is_some_and(is_regular) {
            return None;
        }
        self.position = self.position.saturating_add(taken);
        Some(match value {
            Fixed::Integer(value) => {
                // A sign or a `0` in front of more digits: the only first bytes below `1` an
                // integer's run can have. Tested here, on bytes already read, so that a
                // reference pays one comparison rather than a re-reading (ADR 3689).
                if MAY_BE_SIGNED_OR_PADDED
                    && taken > 1
                    && rest.first().is_some_and(|first| *first < b'1')
                {
                    self.signed_or_padded_end = self.position;
                }
                Token::Integer(value)
            }
            Fixed::Real(value) => Token::Real(value),
        })
    }

    /// Reads a name body, resolving `#xx` escapes.
    ///
    /// An escape that expands to character code 0, which ISO 32000-2 §7.3.5 excludes from a name,
    /// is read as that byte and logged as `syntax/name-holds-null` (ADR 3689).
    ///
    /// A malformed escape — `#` not followed by two hex digits — is kept literally. Real
    /// files contain them, and dropping the `#` would silently change the name into a
    /// different valid one, which is worse than preserving what was written.
    fn read_name(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        while let Some(byte) = self.peek() {
            if !is_regular(byte) {
                break;
            }
            self.position = self.position.saturating_add(1);

            if byte == b'#' {
                self.read_name_escape(&mut out);
            } else {
                out.push(byte);
            }
        }
        out
    }

    /// Reads one `#xx` escape of a name, the cursor past the NUMBER SIGN, onto `out`.
    ///
    /// Out of line and cold: escapes are rare, and the loop every name runs keeps only the
    /// test for the NUMBER SIGN. Written inline, the `#00` test below cost every name read —
    /// 0.2 % of the instructions an open of WTPDF executes, callgrind (ADR 3689).
    ///
    /// ISO 32000-2 §7.3.5 excludes "null (character code 0)" from a name. An escape writing one
    /// is read as that byte and logged as `syntax/name-holds-null`; dropping the byte would make
    /// the name another valid one. A malformed escape is kept literally, for the same reason.
    #[cold]
    #[inline(never)]
    fn read_name_escape(&mut self, out: &mut Vec<u8>) {
        let at = self.position.saturating_sub(1);
        let high = self.peek().and_then(hex_value);
        let low = self
            .input
            .get(self.position.saturating_add(1))
            .copied()
            .and_then(hex_value);
        let Some((high, low)) = high.zip(low) else {
            self.note(&repair::NAME_ESCAPE_INCOMPLETE, at);
            out.push(b'#');
            return;
        };
        let byte = high.saturating_mul(16).saturating_add(low);
        if byte == 0 {
            self.note(&repair::NAME_HOLDS_NULL, at);
        }
        out.push(byte);
        self.position = self.position.saturating_add(2);
    }

    /// Reads a literal string, having consumed the opening parenthesis.
    ///
    /// Handles nested parentheses, backslash escapes, octal escapes, line continuations and
    /// ISO 32000-2 §7.3.4.2's end-of-line rule. An unterminated string ends at end of input
    /// rather than failing: truncated files are common, and returning what was read lets the
    /// caller salvage the rest of the document.
    ///
    /// > An end-of-line marker appearing within a literal string without a preceding REVERSE
    /// > SOLIDUS shall be treated as a byte value of (0Ah), irrespective of whether the
    /// > end-of-line marker was a CARRIAGE RETURN (0Dh), a LINE FEED (0Ah), or both.
    ///
    /// **That sentence is the one this function did not implement**, and it is a `shall` about
    /// the *bytes* a string object holds rather than about how they are displayed: a literal
    /// string is one of the two forms every byte string may be written in — Errata Collection 3
    /// Issue #276 inserts "\[u]nless otherwise stated in this document, a byte string may be
    /// either a literal string (see 7.3.4.2, "Literal strings") or a hexadecimal string (see
    /// 7.3.4.3, "Hexadecimal strings")" into §7.9.2.4 — so a CARRIAGE RETURN kept as itself is
    /// a `/U`, a `/Perms` or an `/ID` one byte different from what the file states, and inside a
    /// content stream it is a different glyph code. Escaped end-of-line markers are untouched:
    /// Table 3 gives `\r` and `\n` their own byte values, and a REVERSE SOLIDUS immediately
    /// before an end-of-line marker is the line continuation above.
    fn read_literal_string(&mut self) -> Vec<u8> {
        let opened_at = self.position.saturating_sub(1);
        let mut out = Vec::new();
        let mut depth = 1usize;

        while let Some(byte) = self.peek() {
            self.position = self.position.saturating_add(1);
            match byte {
                b'\\' => {
                    let Some(escape) = self.peek() else { break };
                    self.position = self.position.saturating_add(1);
                    match escape {
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'b' => out.push(0x08),
                        b'f' => out.push(0x0c),
                        b'(' => out.push(b'('),
                        b')' => out.push(b')'),
                        b'\\' => out.push(b'\\'),
                        // A backslash before an end of line is a line continuation and
                        // contributes nothing to the string.
                        b'\r' => {
                            if self.peek() == Some(b'\n') {
                                self.position = self.position.saturating_add(1);
                            }
                        }
                        b'\n' => {}
                        b'0'..=b'7' => {
                            // Up to three octal digits, fewer if what follows is not one.
                            let mut value = u16::from(escape - b'0');
                            for _ in 0..2 {
                                match self.peek() {
                                    Some(digit @ b'0'..=b'7') => {
                                        value = value
                                            .saturating_mul(8)
                                            .saturating_add(u16::from(digit - b'0'));
                                        self.position = self.position.saturating_add(1);
                                    }
                                    _ => break,
                                }
                            }
                            // §7.3.4.2 states the truncation itself — "[h]igh-order overflow
                            // shall be ignored" — so the low byte is the clause's answer and
                            // not a convention. Errata Collection 3's Issue #494 retitles
                            // the escape "[b]yte with value ddd in octal" and confirms the
                            // same reading from the other side (ADR 0253).
                            // not a repair: the value is masked to one byte, so the conversion
                            // cannot fail.
                            out.push(u8::try_from(value & 0xff).unwrap_or(0));
                        }
                        // not a repair: §7.3.4.2, "[i]f the character following the REVERSE
                        // SOLIDUS is not one of those shown in Table 3, the REVERSE SOLIDUS shall
                        // be ignored", so any other escaped character stands for itself.
                        other => out.push(other),
                    }
                }
                b'(' => {
                    depth = depth.saturating_add(1);
                    out.push(b'(');
                }
                b')' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        break;
                    }
                    out.push(b')');
                }
                // §7.3.4.2's end-of-line rule, quoted above. A CARRIAGE RETURN followed by a
                // LINE FEED is one marker and therefore one byte; a LINE FEED followed by a
                // CARRIAGE RETURN is two markers and reaches here twice.
                b'\r' => {
                    if self.peek() == Some(b'\n') {
                        self.position = self.position.saturating_add(1);
                    }
                    out.push(b'\n');
                }
                other => out.push(other),
            }
        }

        if depth > 0 {
            self.note(&repair::STRING_UNTERMINATED, opened_at);
        }
        out
    }

    /// Reads a hexadecimal string, having consumed the opening angle bracket.
    ///
    /// ISO 32000-2 §7.3.4.3 requires two things of a reader here: "White-space characters (see
    /// ' Table 1 -White-space characters ' ) shall be ignored", and an odd final digit "shall be
    /// assumed to be 0". Any *other* byte that is not a hexadecimal digit is outside the
    /// clause, which states only what a string "shall be written as"; skipping it is this
    /// reader's recovery rather than a requirement.
    ///
    /// **Both the recovery and the padding are lossy, and what they lose is recorded** in [`HexadecimalStrings`]
    /// rather than thrown away: the value alone cannot say whether the producer wrote an odd
    /// number of digits or a byte that is not a digit at all, and two clauses ask. Nothing is
    /// counted per byte of a well-formed string — the digit count is `out.len()` and the parity
    /// is `pending`, both already held, and the stray test runs only on a byte the hexadecimal
    /// reading already rejected.
    fn read_hex_string(&mut self) -> Vec<u8> {
        let opened_at = self.position.saturating_sub(1);
        let mut out = Vec::new();
        let mut pending: Option<u8> = None;
        let mut strayed = false;

        let mut closed = false;
        while let Some(byte) = self.peek() {
            self.position = self.position.saturating_add(1);
            if byte == b'>' {
                closed = true;
                break;
            }
            let Some(value) = hex_value(byte) else {
                if !is_whitespace(byte) {
                    strayed = true;
                }
                continue;
            };
            match pending.take() {
                Some(high) => out.push(high.saturating_mul(16).saturating_add(value)),
                None => pending = Some(value),
            }
        }

        self.hexadecimal.read = self.hexadecimal.read.saturating_add(1);
        if !closed {
            self.note(&repair::HEXADECIMAL_STRING_UNTERMINATED, opened_at);
        }
        if strayed {
            self.hexadecimal.strayed = self.hexadecimal.strayed.saturating_add(1);
            self.hexadecimal.first_strayed_at.get_or_insert(opened_at);
            self.note(&repair::HEXADECIMAL_STRING_STRAY_BYTE, opened_at);
        }
        // not a repair: §7.3.4.3, the missing final digit "shall be assumed to be 0" — recorded
        // in `hexadecimal` all the same, because ISO 19005's section 6.1.6 asks about it.
        if let Some(high) = pending {
            self.hexadecimal.completed = self.hexadecimal.completed.saturating_add(1);
            self.hexadecimal.first_completed_at.get_or_insert(opened_at);
            out.push(high.saturating_mul(16));
        }
        out
    }

    /// Reads a number, or the keyword a run spelling none lexically is.
    ///
    /// Three readings, tried in order: §7.3.3's own fixed format off the cursor, the standard
    /// library's parse of the whole run (which adds the exponential form the clause forbids a
    /// *writer*), and [`salvage_number`] — the clause's grammar read off the front of a run
    /// it does not spell whole, `1.2.3` as 1.2 and `12pt` as 12. A run the grammar reads
    /// nothing of is no number at all, whether it states a digit somewhere (`.-1`, `--5`) or
    /// nowhere (`.`, `-`), and comes back as the keyword it lexically is; the condition below
    /// and the salvage's doc comment say why.
    fn read_number(&mut self) -> Token<'a> {
        // §7.3.3's fixed format is read **straight off the cursor**, before the run this
        // function used to find first. Both statements are about the same bytes, so finding
        // the run and then parsing it walked every well-formed number twice — and on
        // `doc/todo/44`'s witness 17.65 million of the page's 20.83 million tokens are
        // numbers, so that second walk was most of what [`Self::read_regular_run`] did.
        // Fusing the two passes is worth **5.4%** of interpreting that page — 11 470.9 M
        // instructions to 10 848.7 M, callgrind, A/B in one sitting, with
        // [`Self::read_regular_run`] itself falling from 417.5 M to 16.1 M (ADR 0424).
        //
        // What it costs in clarity is one condition that has to be read beside §7.2.3
        // rather than beside §7.3.3: [`fixed_format_number`] stops at the first byte outside
        // its grammar, and *that byte must also end the token*. Where it does not — `12pt`,
        // `1.2.3`, `5f` — the fixed format has read a prefix of something longer, so the
        // answer is thrown away and the slower path below owns the run exactly as it always
        // did. A delimiter or white space, or the end of the input, means the run is over
        // and the parse stands.
        if let Some(token) = self.fixed_format_token::<true>() {
            return token;
        }

        let run_at = self.position;
        let raw = self.read_regular_run();
        if raw.len() > 1 && raw.first().is_some_and(|first| *first < b'1') {
            self.signed_or_padded_end = self.position;
        }

        // §7.3.3 states both numeric forms in terms of digits. An integer:
        //
        // > An integer shall be written as one or more decimal digits optionally preceded by
        // > a sign.
        //
        // and a real:
        //
        // > A real value shall be written as one or more decimal digits with an optional
        // > sign and a leading, trailing, or embedded PERIOD (2Eh) (decimal point).
        //
        // The readings below follow in the order a run meets them, and the clause decides
        // that order as well as each of them.

        // Almost every number a content stream states is the fixed format the two sentences
        // above define, and the standard library's parser — correct for exponents,
        // subnormals and worst-case roundings a PDF number never uses — was 15.1% of
        // interpreting a dense page (ADR 0341). [`fixed_format_number`], asked above, parses
        // exactly that grammar and nothing else; anything it declines falls through to the
        // two readings here, unchanged.
        //
        // **It is asked before the digit scan, and that is an ordering rather than a rule
        // change**: both forms are "one or more decimal digits", so a run that function
        // accepts is a run that holds one, and the scan below could only have agreed with it.
        // Asking the scan first walked every well-formed number's bytes a second time — three
        // passes over a token that is almost always four characters — and this is the pass
        // that is skipped when the fast path answers (ADR 0370).

        // A run holding no decimal digit is neither form, however many signs and points it
        // carries: `.` is not a numeric object, and neither is `-`. What it *is* is a run of
        // regular characters (§7.2.3) that does not spell an object, which is what `Keyword`
        // is for — and the parser then decides what one means where it stands, an error in a
        // file body and an unrecognised operator in a content stream (§7.8.2).
        //
        // Reading it as zero instead is the plausible fallback trap 5 forbids, and it cost a
        // mark: `/F0 . Tf` set a text font size of nought, so the show that followed drew
        // nothing and nothing was said about it.
        // not a repair: §7.2.3 makes such a run one token, and spelling no number it is the
        // keyword it lexically is, refused or not by whoever reads it next.
        if !raw.iter().any(u8::is_ascii_digit) {
            return Token::Keyword(raw);
        }

        // The run is parsed in place rather than copied into a `String` first — that copy
        // was one heap allocation per numeric token, on top of `read_regular_run`'s own
        // (ADR 0341). `from_utf8` refuses only a run holding a byte above 127, which no
        // numeric form contains; both parses below would refuse such a run anyway, so
        // falling straight through to the salvage is the same answer without the detour.
        //
        // **`str::parse` reads a third form the two sentences above do not have, and that is
        // deliberate.** §7.3.3's last paragraph names it and forbids exactly one party:
        //
        // > A PDF writer shall not use the PostScript language syntax for numbers with
        // > non-decimal radices (such as 16#FFFE) or in exponential format (such as 6.02E23).
        //
        // The `shall not` is the *writer's*, and the clause states nothing at all for a reader
        // that meets one — while naming the syntax and glossing its value in the same breath,
        // so `1e2` is a hundred by the standard's own example rather than by our invention.
        // Reading it is therefore the §7.3.10 answer one clause family along: a producer's
        // spelling of a number is not a question about what the number is, and refusing would
        // lose a mark to a requirement no sentence places on us. It is a *departure* all the
        // same (ADR 0733) — the two blockquotes above are about digits, and this line accepts an
        // exponent. `pdf-model/examples/numeric_form_census` counts the population it decides;
        // `sci-notation.pdf` is the pdf.js corpus's only witness, one run in 964 documents.
        //
        // `inf` and `NaN` are the other two spellings `f64::from_str` has and §7.3.3 does not,
        // and neither reaches here: both hold no decimal digit, so the condition above returns
        // each as the keyword it lexically is (ADR 0303).
        if let Ok(text) = std::str::from_utf8(raw) {
            if !text.contains('.') {
                match text.parse::<i64>() {
                    Ok(value) => return Token::Integer(value),
                    // Only a sign and digits overflow: anything else is `InvalidDigit`. The
                    // run is an integer by §7.3.3, read on as the real nearest it and said so.
                    Err(error)
                        if matches!(
                            error.kind(),
                            std::num::IntErrorKind::PosOverflow
                                | std::num::IntErrorKind::NegOverflow
                        ) =>
                    {
                        self.wide_integer = Some(raw);
                        self.note(&repair::INTEGER_PAST_I64, run_at);
                    }
                    Err(_) => {}
                }
            }
            if let Ok(value) = text.parse::<f64>() {
                // Only a run with an exponent departs from §7.3.3's spelling: a run of digits the
                // fixed format declines for its length is a number the clause spells, read at the
                // nearest value a double holds.
                if raw.iter().any(|byte| matches!(byte, b'e' | b'E')) {
                    self.note(&repair::NUMBER_WITH_AN_EXPONENT, run_at);
                }
                return Token::Real(within_the_representation(value));
            }
        }

        // Salvage the number §7.3.3's grammar spells off the front of the run — `1.2.3`,
        // `12pt`. What the salvage leaves out is recorded beside the token rather than lost;
        // see [`Salvage`] for who reads it and why the lexer itself does not judge it.
        let Some((value, read)) = salvage_number(raw) else {
            // A digit is present — the condition above saw to that — but the grammar reads
            // nothing before it: `.-1`, `--5`, `-x1`. That is the same run as `.` with a digit
            // further along, and it takes the same answer, the keyword §7.2.3 makes it, rather
            // than the zero ADR 0303 took out of the digit-less run (ADR 1011).
            // not a repair: §7.2.3, as above.
            return Token::Keyword(raw);
        };
        self.salvage = Some(Salvage {
            run: raw,
            dropped: raw.get(read..).unwrap_or_default(),
        });
        self.note(&repair::NUMBER_SALVAGED, run_at);
        match value {
            Fixed::Integer(value) => Token::Integer(value),
            Fixed::Real(value) => Token::Real(value),
        }
    }
}

/// A number in exactly the fixed format ISO 32000-2 §7.3.3 states.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Fixed {
    /// The clause's integer form.
    Integer(i64),
    /// The clause's real form.
    Real(f64),
}

/// Parses §7.3.3's two numeric forms directly from their bytes, and says how many it read.
///
/// The clause states both forms it accepts, and this function accepts precisely those:
///
/// > An integer shall be written as one or more decimal digits optionally preceded by a
/// > sign.
///
/// > A real value shall be written as one or more decimal digits with an optional sign and
/// > a leading, trailing, or embedded PERIOD (2Eh) (decimal point).
///
/// One optional leading sign, decimal digits, at most one period, nothing else. It *stops*
/// at the first byte outside that grammar rather than refusing the whole input, and the
/// returned length is where it stopped — which is what lets [`Lexer::read_number`] read a
/// number without first finding the run it sits in. **Stopping is not accepting**: the
/// caller decides, and its rule is §7.2.3's, that the byte which stopped the scan must also
/// end the token. Everything else — an exponent, a repeated sign, a second period, a byte
/// that is no digit — therefore still reaches the caller's standing `parse`-then-salvage
/// path, so every malformed form keeps the reading it always had.
///
/// The digit count is refused past fifteen (below), and nothing else is refused: a run of
/// signs and points with no digit in it returns `None`, because both of the clause's forms
/// are "one or more decimal digits".
///
/// # Why the arithmetic is exact rather than approximate
///
/// The digits accumulate into an integer mantissa `m`, refused past 15 digits, and the
/// value is `m / 10^f` for `f` digits after the period. `m < 10^15 < 2^53`, so `m` is
/// exactly representable as an `f64`; so is `10^f` for `f ≤ 15`; and IEEE 754 division
/// rounds its mathematically exact quotient once, to nearest — so the result is the
/// correctly rounded value of the decimal the bytes state, which is the same value
/// `f64::from_str` returns. Bit for bit, which
/// `the_fixed_format_parse_agrees_with_the_standard_library` exercises; the reason it is
/// worth having is the benchmark in ADR 0341, where the library parser's generality was
/// 15.1% of interpreting a dense content stream.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "`digits` is checked against 15 before every multiply, so the mantissa holds \
              at most 15 decimal digits and cannot overflow a u64; `read` is bounded by \
              `body.len()` because the loop ends when `get` returns nothing, `sign` is 0 \
              or 1, and `read - at - 1` is non-negative because `at` indexes a byte the \
              loop consumed before it"
)]
fn fixed_format_number(raw: &[u8]) -> Option<(Fixed, usize)> {
    /// `10^f` for every fractional length the mantissa bound admits; each is a power of
    /// ten below `2^53` and therefore exactly representable.
    const POWERS_OF_TEN: [f64; 16] = [
        1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
    ];

    let (negative, body) = match raw.split_first() {
        Some((b'-', rest)) => (true, rest),
        Some((b'+', rest)) => (false, rest),
        _ => (false, raw),
    };
    let sign = raw.len() - body.len();

    // **Where the period is, rather than how many digits have followed it.** The loop used
    // to carry `fraction: Option<usize>` and increment it inside the digit arm, which is a
    // load, a test and a store on every digit of every number a page states — 104.5 million
    // of them on `doc/todo/44`'s witness. The index of the period says the same thing once,
    // because everything between it and the end of the scan is a digit by construction.
    // Worth 69.8 M instructions of that page, measured against this same loop keeping the
    // accumulator (ADR 0424).
    //
    // **And the loop is indexed rather than iterated, which is not a style choice.** It has
    // to say where it stopped, and a slice iterator cannot: `for &byte in body` with a
    // `read += 1` beside it is two cursors the compiler then has to keep in step, and it
    // does not — the same function, the same arithmetic, spelled that way costs
    // **750 M more instructions** on that page, 6.5% of interpreting it, almost all of it
    // in code with no line of this file to attribute it to. That is ADR 0370's finding
    // arriving from the other side: there a slice iterator replacing an index measured
    // *worse* for the same reason.
    let mut mantissa: u64 = 0;
    let mut digits = 0usize;
    let mut point: Option<usize> = None;
    let mut read = 0usize;
    while let Some(&byte) = body.get(read) {
        match byte {
            b'0'..=b'9' => {
                digits += 1;
                if digits > 15 {
                    return None;
                }
                mantissa = mantissa * 10 + u64::from(byte - b'0');
            }
            b'.' if point.is_none() => point = Some(read),
            // Anything else — a second period included — is where this grammar ends. The
            // caller reads that byte and decides whether the token ended with it.
            _ => break,
        }
        read += 1;
    }
    // "One or more decimal digits" in both forms, so a run stating none is not this
    // function's to read — the caller returns such a run as the keyword it lexically is.
    if digits == 0 {
        return None;
    }
    let taken = sign + read;

    match point {
        // Fits because the mantissa holds at most 15 decimal digits.
        // not a repair: the mantissa holds at most 15 digits, so it fits an i64; a count of this
        // reader's.
        None => i64::try_from(mantissa).ok().map(|magnitude| {
            (
                Fixed::Integer(if negative { -magnitude } else { magnitude }),
                taken,
            )
        }),
        Some(at) => {
            // Every byte after the period and before where the scan stopped is a digit, so
            // this is the count the old accumulator kept.
            let count = read - at - 1;
            #[expect(
                clippy::cast_precision_loss,
                reason = "the mantissa is below 2^53, where every integer is exactly \
                          representable — the doc comment's exactness argument rests on it"
            )]
            let magnitude = mantissa as f64 / POWERS_OF_TEN.get(count).copied()?;
            Some((
                Fixed::Real(if negative { -magnitude } else { magnitude }),
                taken,
            ))
        }
    }
}

/// Reads the number ISO 32000-2 §7.3.3's grammar spells off the front of a run it does not
/// spell whole, and says how many bytes that number covers.
///
/// `1.2.3` yields 1.2 over the first three bytes, `1-2` yields 1 over the first, `12pt` 12
/// over the first two; `--5`, `.-1` and `-x1` yield nothing, because the grammar reads not
/// one byte of any of them before it stops. The count is what lets a caller see the tail the
/// value leaves out — [`Salvage::dropped`] — and is the whole reason this returns a pair.
///
/// # What decides this, and what does not
///
/// **No clause makes a value of any of these runs.** §7.2.3 makes each one token — a run of
/// regular characters ends only at white space or a delimiter — and §7.3.3 makes it no number:
///
/// > An integer shall be written as one or more decimal digits optionally preceded by a sign.
///
/// > A real value shall be written as one or more decimal digits with an optional sign and a
/// > leading, trailing, or embedded PERIOD (2Eh) (decimal point).
///
/// Errata Collection 3's Issue #327 closes both forms with a railroad diagram admitting no
/// other production. A file that writes one of these runs is outside the standard, which
/// describes valid files and says nothing about the rest; so what a reader does here is a
/// **choice**, and this is it, stated as one:
///
/// - **The prefix the clause's grammar spells is read, and the rest is recorded.** One
///   optional sign, decimal digits, at most one PERIOD, stopping at the first byte outside
///   that — the same scan as [`fixed_format_number`] without its digit bound. A content
///   stream that wrote `12pt` still has to draw, and the tail costs no mark where it names no
///   operator; where it does name one, `pdf-model`'s content reader hands the interpreter the
///   whole run as the keyword it is (ADR 1004). That is the leniency ADR 0303 kept, and it is
///   the only one there is.
/// - **A run the grammar reads nothing of is a keyword**, not a number: `--5` is not −5 and
///   `.-1` is not `0`. What another reader makes of them is no reason for a behaviour
///   (`CLAUDE.md` principle 5), and neither value is one the run spells: the grammar's prefix
///   of both is empty, and a value invented for an empty prefix is the plausible fallback trap
///   5 forbids, for a run the file may have meant as anything. Both take the answer `.` and `-`
///   take — the keyword §7.2.3 makes them, which the parser refuses where an object was
///   expected and the interpreter reports as an operator it does not know, dropping the
///   operands before it (ADR 0302's rule) — and the report is what a damaged stream is owed.
///
/// **The population, counted before the choice was believed** (ADR 1011): over every page
/// content stream of `doc/pdf.js`'s 974 documents and `doc/corpora/`'s 275, the repeated-sign
/// shape occurs six times in four documents and the empty-prefix shape 264 times in eleven —
/// every one of them in `format-corpus`'s deliberately damaged govdocs set, in a stream whose
/// surrounding bytes are already garbage, and not once in a file a producer wrote. No file on
/// this disk writes `--5` by prepending a minus to an already-negative value.
// **Kept out of line on a measurement, not a hunch.** Without its `String` this function is small
// enough for the compiler to inline into `read_number` — and that reshapes the register allocation
// of the path every *well-formed* number takes, by a few instructions per token. On
// `Document::open`, which lexes every cross-reference entry and trailer, the launch gate's
// `open_kinstructions` rises from 26 748.8 to 26 773.8 thousand on `Well-Tagged-PDF-WTPDF-1.0.pdf`
// (band top 26 760) and from 185 357.6 to 185 492.1 thousand on `ISO_32000-2_sponsored_EC3.pdf`
// (band top 185 424): 0.04% each, in a figure with no clock in it, run alone (ADR 1011 section 4).
// With this attribute both figures are inside their bands. What it costs is one call on the
// *malformed* path only — a run the grammar cannot read whole, which no conforming file holds — so
// the trade is a few instructions on the salvage against a few on every number.
#[inline(never)]
fn salvage_number(text: &[u8]) -> Option<(Fixed, usize)> {
    let mut read = usize::from(matches!(text.first(), Some(b'-' | b'+')));
    let mut digits = 0usize;
    let mut point = false;
    while let Some(&byte) = text.get(read) {
        match byte {
            b'0'..=b'9' => digits = digits.saturating_add(1),
            b'.' if !point => point = true,
            // A second sign, a second point, a letter, a byte above 127: the grammar ends
            // here, and so does the number.
            _ => break,
        }
        read = read.saturating_add(1);
    }
    if digits == 0 {
        return None;
    }
    // Every byte before `read` is ASCII and spells one sign, digits and at most one point,
    // which `f64::from_str` accepts — so neither step can refuse, and neither is unwrapped.
    // not a repair: a Result of parsing text this function has just checked, not a value the file
    // states.
    let prefix = std::str::from_utf8(text.get(..read)?).ok()?;
    // The prefix's own form is its type: a PERIOD makes it the clause's real, whatever its value,
    // and digits alone an integer, unless they state more than an integer here holds.
    if !point && let Ok(value) = prefix.parse::<i64>() {
        return Some((Fixed::Integer(value), read));
    }
    // not a repair: a sign, digits and one PERIOD at most are a number `f64` reads, and text with
    // no digit was no number above.
    let value = prefix.parse::<f64>().ok()?;
    Some((Fixed::Real(within_the_representation(value)), read))
}

/// Brings a magnitude the file states, and a double cannot hold, inside the representation.
///
/// ISO 32000-2 §7.3.3 anticipates this and says what a processor's answer rests on:
///
/// > The range and precision of numbers may be limited by the internal representations used
/// > in the computer on which the PDF processor is running; Annex C, "Advice on maximising
/// > portability", gives these limits for typical implementations.
///
/// So *having* a limit is the clause's own permission, and what is left to decide is which
/// value the limit is. This returns the largest finite double carrying the sign the file
/// wrote — the nearest value the representation holds to the one stated. Annex C is
/// informative and states no figure: its Table C.1 says only that reals are "often" IEEE 754
/// single or double, which is the representation this bound is of.
///
/// **It does not return zero, and zero is the worst value available** (ADR 0733). It is the
/// smallest magnitude where the largest was written, it inverts the ordering of every comparison
/// the number then takes part in, and — unlike a refusal — it
/// *draws*: a coordinate at the origin, a font size of nought, a width of nothing, in place of
/// a mark the producer put off the sheet. That is the plausible fallback trap 5 forbids and
/// the same shape ADR 0303 took out of the run holding no digit at all, surviving one
/// condition below it because no corpus document exercises it — 964 pdf.js documents and an
/// 8300-document sample of the crawl state over seven hundred million runs in §7.3.3's own two
/// forms and **not one** of them overflows a double
/// (`pdf-model/examples/numeric_form_census`). A refusal is not the
/// alternative here and a `Keyword` would be the wrong one: the run in front of it is often a
/// perfectly conforming number, four hundred decimal digits and no sign of PostScript, and
/// saying "this is not a number" of it would be false.
///
/// A magnitude too *small* for a double is not this case and is not touched: zero is the
/// correctly rounded value of `1e-400` rather than a substitute for it.
fn within_the_representation(value: f64) -> f64 {
    if value.is_finite() {
        return value;
    }
    // An infinity, and never a `NaN`: every caller arrives from a parse of a run holding a
    // decimal digit, and the two spellings that parse to `NaN` hold none — they are returned
    // as keywords one condition earlier. The sign test is still total, so a `NaN` that found a
    // route here would be bounded rather than propagated.
    if value.is_sign_negative() {
        -f64::MAX
    } else {
        f64::MAX
    }
}

/// Returns the numeric value of a hexadecimal digit.
#[must_use]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "each arm's range guarantees the subtraction is in range and the sum is at \
              most 15"
)]
fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Lexer, Salvage, Token};

    fn tokens(input: &[u8]) -> Vec<Token<'_>> {
        let mut lexer = Lexer::new(input);
        std::iter::from_fn(|| lexer.next_token()).collect()
    }

    #[test]
    fn integers_and_reals_are_distinguished() {
        assert_eq!(
            tokens(b"0 1 -2 +3"),
            vec![
                Token::Integer(0),
                Token::Integer(1),
                Token::Integer(-2),
                Token::Integer(3)
            ]
        );
        assert_eq!(
            tokens(b"1.5 -0.25 4."),
            vec![Token::Real(1.5), Token::Real(-0.25), Token::Real(4.0)]
        );
    }

    /// `.5` and `-.5` are legal PDF and appear constantly in content streams.
    #[test]
    fn a_leading_decimal_point_is_accepted() {
        assert_eq!(tokens(b".5 -.5"), vec![Token::Real(0.5), Token::Real(-0.5)]);
    }

    /// **A run §7.3.3 does not spell whole is read as far as its grammar reaches, and no
    /// further.** The clause's forms are one optional sign, decimal digits and at most one
    /// PERIOD; the salvage is that grammar off the front of the run, which is the one leniency
    /// [`super::salvage_number`] states and the choice it argues. Nothing here is derived from
    /// what another reader does with these runs, which would be `CLAUDE.md` principle 5's
    /// forbidden direction of inference (ADR 1011).
    #[test]
    fn malformed_numbers_salvage_a_leading_value() {
        assert_eq!(tokens(b"1.2.3"), vec![Token::Real(1.2)]);
        assert_eq!(tokens(b"1-2"), vec![Token::Integer(1)]);
        assert_eq!(tokens(b"1.5-2"), vec![Token::Real(1.5)]);
        assert_eq!(tokens(b"12pt"), vec![Token::Integer(12)]);
        assert_eq!(tokens(b"-.5x"), vec![Token::Real(-0.5)]);
        assert_eq!(tokens(b"+7."), vec![Token::Real(7.0)]);
    }

    /// The part that is read keeps the form §7.3.3 gives it: with a PERIOD "leading, trailing, or
    /// embedded" it is a real, and digits alone are an integer however many they are.
    #[test]
    fn a_salvaged_prefix_keeps_the_form_it_is_written_in() {
        assert_eq!(tokens(b"7.x"), vec![Token::Real(7.0)]);
        assert_eq!(tokens(b"5.0.0"), vec![Token::Real(5.0)]);
        assert_eq!(
            tokens(b"12345678901234567pt"),
            vec![Token::Integer(12_345_678_901_234_567)]
        );
        assert_eq!(tokens(b"-9pt"), vec![Token::Integer(-9)]);
    }

    /// **A run the grammar reads nothing of is the keyword it lexically is, digit or no digit.**
    ///
    /// `--5` is not −5 and `.-1` is not 0, because neither is a value the run spells: the grammar's
    /// prefix of both is empty, exactly as it is for `.` and `-`, which ADR 0303 made keywords. A
    /// second sign before the first digit is not a sign the clause's "optionally preceded by a
    /// sign" admits, so a value read past it is an invention — and an invented value that draws is
    /// the fallback trap 5 forbids. The parser refuses the keyword where an object was expected and
    /// the interpreter reports it as an operator it does not know (ADR 1011).
    #[test]
    fn a_run_the_grammar_reads_nothing_of_is_a_keyword() {
        for run in [
            &b"--5"[..],
            b"-+5",
            b"+-5",
            b"++5",
            b".-1",
            b".+1",
            b"..1",
            b"-x1",
            b"-.-1",
        ] {
            assert_eq!(
                tokens(run),
                vec![Token::Keyword(run)],
                "{} spells no number before its first byte outside the grammar",
                String::from_utf8_lossy(run)
            );
            let mut lexer = Lexer::new(run);
            let _ = lexer.next_token();
            assert_eq!(
                lexer.salvaged(),
                None,
                "a keyword is not a salvage — nothing was read out of {}",
                String::from_utf8_lossy(run)
            );
        }
        // And the same bytes with the clause's own spelling are the numbers they state.
        assert_eq!(tokens(b"-5"), vec![Token::Integer(-5)]);
        assert_eq!(tokens(b"-.1"), vec![Token::Real(-0.1)]);
    }

    /// **A long number states a value, not a different value.**
    ///
    /// [`super::fixed_format_number`]'s accumulator multiplies a `u64` by ten per digit, and
    /// the whole reason it refuses past fifteen digits is that the sixteenth could carry the
    /// mantissa out of the range an `f64` states exactly. A parser that let it run instead —
    /// `wrapping_mul(10)`, which is what `hayro`'s issue 1341 found in theirs — turns a
    /// coordinate into a number modulo 2^64, silently and without any bound on the error.
    ///
    /// CAD drivers emit coordinates at full `f64` precision, so seventeen significant digits
    /// plus the trailing noise of a decimal expansion is an ordinary thing for a content
    /// stream to contain. §7.3.3 states no length limit, and Annex C's figures are
    /// informative, so the only requirement here is the clause's own: the token states a
    /// number and the number is the one written.
    ///
    /// The guard is the *fall-through*, not the fast path — every case below is longer than
    /// fifteen digits and therefore reaches `str::parse`. What is asserted is correct
    /// rounding, which is what `f64::from_str` gives and what wrapping arithmetic cannot.
    /// ISO 32000-2 §7.3.3: "An integer shall be written as one or more decimal digits
    /// optionally preceded by a sign." A run of that shape past `i64` is still an integer, and
    /// the lexer says so beside the real it hands over; a real spelled with a period, however
    /// large, and a run that is no integer leave nothing there (ADR 3393).
    #[test]
    fn an_integer_past_sixty_four_bits_is_said_to_be_one() {
        let thirty_four = b"1234567890123456789012345678901234";
        let mut lexer = Lexer::new(thirty_four);
        assert_eq!(
            lexer.next_token(),
            Some(Token::Real(1.234_567_890_123_456_8e33))
        );
        assert_eq!(lexer.integer_out_of_range(), Some(&thirty_four[..]));
        let mut lexer = Lexer::new(b"-99999999999999999999 7");
        assert!(matches!(lexer.next_token(), Some(Token::Real(_))));
        assert_eq!(
            lexer.integer_out_of_range(),
            Some(&b"-99999999999999999999"[..])
        );
        // The next token answers for itself.
        assert_eq!(lexer.next_token(), Some(Token::Integer(7)));
        assert_eq!(lexer.integer_out_of_range(), None);
        for real in [
            &b"99999999999999999999.0"[..],
            b"1e40",
            b"9223372036854775807",
        ] {
            let mut lexer = Lexer::new(real);
            lexer.next_token();
            assert_eq!(lexer.integer_out_of_range(), None, "{real:?}");
        }
    }

    #[test]
    fn a_number_longer_than_the_fast_path_is_still_the_number_written() {
        // 23 digits. Wrapping a u64 would give 12345678901234567890123 mod 2^64, which is
        // 3479235573345971275 — nowhere near the value and, crucially, not even the same
        // order of magnitude.
        assert_eq!(
            tokens(b"12345678901234567890123"),
            vec![Token::Real(1.234_567_890_123_456_8e22)]
        );
        // u64::MAX exactly: the value a wrapping accumulator lands on last before it starts
        // over, and the one an `as i64` cast turns into -1.
        assert_eq!(
            tokens(b"18446744073709551615"),
            vec![Token::Real(1.844_674_407_370_955_2e19)]
        );
        // 2^64 itself, the first value that wraps to zero.
        assert_eq!(
            tokens(b"18446744073709551616"),
            vec![Token::Real(1.844_674_407_370_955_2e19)]
        );
        // A real whose digits are all fractional: the count includes them, so this refuses
        // the fast path too, and it must come back as the tiny number rather than as 1.
        assert_eq!(tokens(b"0.000000000000000000001"), vec![Token::Real(1e-21)]);
        // Seventeen significant digits either side of the point, the CAD shape.
        assert_eq!(
            tokens(b"123456789012345678901.5"),
            vec![Token::Real(1.234_567_890_123_456_8e20)]
        );
        // An integer that is long but still inside `i64` stays an integer, exactly. This is
        // the boundary the two paths meet at: sixteen digits, past the fast path's fifteen.
        assert_eq!(
            tokens(b"1234567890123456"),
            vec![Token::Integer(1_234_567_890_123_456)]
        );
        assert_eq!(
            tokens(b"-9223372036854775808"),
            vec![Token::Integer(i64::MIN)]
        );
    }

    /// **§7.3.3's exponential format is the writer's `shall not`, and the value is still read.**
    ///
    /// > A PDF writer shall not use the PostScript language syntax for numbers with non-decimal
    /// > radices (such as 16#FFFE) or in exponential format (such as 6.02E23).
    ///
    /// Errata Collection 3's Issue #327 closes the grammar the other way round, with a railroad
    /// diagram of each form above its EXAMPLE: an optional sign, decimal digits, one PERIOD for
    /// the real form, and no other production in either figure. So a run carrying an exponent is
    /// outside both forms and this reader takes it anyway — the clause places its prohibition on
    /// the producer, states nothing for a reader, and glosses the value in the same sentence it
    /// forbids the spelling. `sci-notation.pdf` writes `/F1 1e2 Tf`, which is a font size of a
    /// hundred or nothing at all.
    #[test]
    fn the_exponential_format_is_read_as_the_value_the_clause_glosses() {
        // The clause's own example, and the corpus's.
        assert_eq!(tokens(b"6.02E23"), vec![Token::Real(6.02e23)]);
        assert_eq!(tokens(b"1e2"), vec![Token::Real(100.0)]);
        // Both signs, in both places, and a leading point — the forms `str::parse` composes.
        assert_eq!(tokens(b"-1e-2"), vec![Token::Real(-0.01)]);
        assert_eq!(tokens(b"+1E+2"), vec![Token::Real(100.0)]);
        assert_eq!(tokens(b".5e1"), vec![Token::Real(5.0)]);
        // An exponent with no digits after it is not this form at all: the salvage takes the
        // leading number and drops the rest, which is what it does for every other malformed run.
        assert_eq!(tokens(b"1e"), vec![Token::Integer(1)]);
    }

    /// **A magnitude beyond a double is the representation's limit, never zero.**
    ///
    /// §7.3.3 permits the limit and leaves its value open:
    ///
    /// > The range and precision of numbers may be limited by the internal representations used
    /// > in the computer on which the PDF processor is running; Annex C, "Advice on maximising
    /// > portability", gives these limits for typical implementations.
    ///
    /// Zero is the one answer that is both wrong and quiet — the smallest magnitude in place of
    /// the largest, and a value that draws. The first assertion below is the one that matters
    /// most, because its input is a **conforming** §7.3.3 integer: four hundred decimal digits
    /// with no sign of PostScript in them, which this reader used to hand back as `0`.
    #[test]
    fn a_magnitude_beyond_a_double_is_the_limit_rather_than_zero() {
        let four_hundred_nines = vec![b'9'; 400];
        assert_eq!(tokens(&four_hundred_nines), vec![Token::Real(f64::MAX)]);
        let mut negative = vec![b'-'];
        negative.extend_from_slice(&four_hundred_nines);
        assert_eq!(tokens(&negative), vec![Token::Real(-f64::MAX)]);
        // The same magnitude in the real form, so the `.` route overflows too.
        let mut fractional = four_hundred_nines.clone();
        fractional.extend_from_slice(b".5");
        assert_eq!(tokens(&fractional), vec![Token::Real(f64::MAX)]);
        // And through the exponent, which is how a file would ever reach it in practice.
        assert_eq!(tokens(b"1e400"), vec![Token::Real(f64::MAX)]);
        assert_eq!(tokens(b"-1e400"), vec![Token::Real(-f64::MAX)]);
        // A magnitude too *small* is not the same question: zero is the correctly rounded
        // value of this decimal rather than a substitute for it.
        assert_eq!(tokens(b"1e-400"), vec![Token::Real(0.0)]);
        // The salvage path reaches the same bound: the grammar's prefix of this run stops at
        // the second point, and what it read still overflows.
        let mut salvaged = vec![b'-'];
        salvaged.extend_from_slice(&four_hundred_nines);
        salvaged.extend_from_slice(b".5.5");
        assert_eq!(tokens(&salvaged), vec![Token::Real(-f64::MAX)]);
    }

    /// **`inf` and `NaN` are `str::parse`'s and not §7.3.3's, and they never reach the parse.**
    ///
    /// Both forms of the clause are "one or more decimal digits", so a run holding none is the
    /// keyword it lexically is (ADR 0303) — which is what keeps `f64::from_str`'s two extra
    /// spellings out of the numbers this lexer hands back. The parser refuses such a token where
    /// an object was expected and the interpreter reports it as an operator it does not know.
    #[test]
    fn the_spellings_str_parse_has_and_the_clause_does_not_are_keywords() {
        for spelling in [
            &b"inf"[..],
            b"Inf",
            b"infinity",
            b"-inf",
            b"+inf",
            b"NaN",
            b"nan",
            b"-NaN",
        ] {
            assert_eq!(
                tokens(spelling),
                vec![Token::Keyword(spelling)],
                "{} is not a numeric object",
                String::from_utf8_lossy(spelling)
            );
        }
    }

    /// **§7.2.3's token boundary: a run of regular characters is one token.**
    ///
    /// `f` is a regular character, so `5f` is a single token — not the number 5 followed by
    /// the `f` (fill) operator. `hayro`'s issue 994 is a hand-built content stream that
    /// distinguishes the two readings by whether a red square appears: a lexer that splits
    /// the run fills the rectangle, one that does not draws nothing.
    ///
    /// This tree does not split it, which is what the assertion pins: the whole run is
    /// consumed, so the `f` never reaches the interpreter as an operator and no fill happens.
    /// What it comes back *as* is a salvaged `5` rather than a keyword — [`super::Lexer`]
    /// reads `12pt` as 12 deliberately, and ADR 0303 scoped its correction to runs stating no
    /// digit at all. That leniency is why the second assertion is here: it would be a real
    /// regression for the leading value to be salvaged *and* the trailing letters to be
    /// re-offered as a token.
    ///
    /// What the lexer *does* say about the letters is [`super::Lexer::salvaged`], asserted in
    /// [`what_a_salvage_dropped_is_recorded_beside_the_token`]; whether `f` is an operator is
    /// not this crate's question, and `pdf-model`'s content reader answers it (ADR 1004).
    #[test]
    fn a_digit_run_ending_in_letters_is_one_token() {
        assert_eq!(tokens(b"5f"), vec![Token::Integer(5)]);
        assert_eq!(tokens(b"12pt"), vec![Token::Integer(12)]);
        // The same bytes with the delimiter §7.2.3 asks for are two tokens, and *that* fills.
        assert_eq!(
            tokens(b"5 f"),
            vec![Token::Integer(5), Token::Keyword(b"f")]
        );
    }

    /// **A salvage says what it left out, and a number the clause spells says nothing.**
    ///
    /// §7.3.3's two forms are read whole and leave no salvage; every departure from them that
    /// still yields a number records the run and the tail the value does not cover, which is
    /// what lets a consumer with an operator vocabulary tell `12pt` from `5f` without the lexer
    /// having to know one. The three shapes are where `salvage_number`'s scan can stop: at a
    /// second point, at a sign after the digits, and at a byte that is neither. A run whose
    /// grammar-prefix is empty is a keyword and records nothing —
    /// [`a_run_the_grammar_reads_nothing_of_is_a_keyword`] holds that side.
    #[test]
    fn what_a_salvage_dropped_is_recorded_beside_the_token() {
        let salvage_of = |input: &'static [u8]| {
            let mut lexer = Lexer::new(input);
            let token = lexer.next_token();
            (token, lexer.salvaged())
        };
        for whole in [
            &b"5"[..],
            b"-3.62",
            b"4.",
            b"-.002",
            b"1e5",
            b"/Name",
            b"obj",
            b"(",
        ] {
            let (_, salvage) = salvage_of(whole);
            assert_eq!(
                salvage,
                None,
                "{} departs from nothing, so there is nothing to record",
                String::from_utf8_lossy(whole)
            );
        }
        assert_eq!(
            salvage_of(b"1.5-2"),
            (
                Some(Token::Real(1.5)),
                Some(Salvage {
                    run: b"1.5-2",
                    dropped: b"-2"
                })
            ),
            "a sign after the digits ends the number"
        );
        assert_eq!(
            salvage_of(b"1.2.3"),
            (
                Some(Token::Real(1.2)),
                Some(Salvage {
                    run: b"1.2.3",
                    dropped: b".3"
                })
            )
        );
        assert_eq!(
            salvage_of(b"5f"),
            (
                Some(Token::Integer(5)),
                Some(Salvage {
                    run: b"5f",
                    dropped: b"f"
                })
            )
        );
        assert_eq!(
            salvage_of(b"12pt"),
            (
                Some(Token::Integer(12)),
                Some(Salvage {
                    run: b"12pt",
                    dropped: b"pt"
                })
            )
        );
        // And the record is about the token just returned, never about an earlier one.
        let mut lexer = Lexer::new(b"5f 6");
        assert_eq!(lexer.next_token(), Some(Token::Integer(5)));
        assert!(lexer.salvaged().is_some());
        assert_eq!(lexer.next_token(), Some(Token::Integer(6)));
        assert_eq!(lexer.salvaged(), None);
    }

    /// **A token ends where §7.2.3 says it does, whichever path read it.**
    ///
    /// [`super::Lexer::read_number`] parses §7.3.3's fixed format straight off the cursor,
    /// so that parse stops at the first byte outside *its* grammar — which is not the same
    /// place the token ends. `1e5`, `1,5` and `5f` are each one run of regular characters
    /// (§7.2.3) and therefore one token, and a fast path that took its own stopping point
    /// for the token's would hand the interpreter an `e`, a `,` or an `f` as an operator.
    ///
    /// Asserted over every byte value rather than over a list, because the discriminating
    /// input is exactly "a byte that is regular but is not part of a number", and which
    /// bytes those are is a table this test must not restate. The invariant is the clause's:
    /// after lexing `1<byte>`, either the whole input was consumed as one token, or the byte
    /// is one §7.2.3 classifies as ending a token.
    #[test]
    fn a_number_does_not_end_in_the_middle_of_a_run() {
        for byte in 0u8..=255 {
            let input = [b'1', byte];
            let mut lexer = Lexer::new(&input);
            assert!(lexer.next_token().is_some(), "{byte:#04x} lexed nothing");
            let ended = lexer.position();
            if super::is_regular(byte) {
                assert_eq!(
                    ended,
                    2,
                    "{byte:#04x} is a regular character, so `1{}` is one token",
                    char::from(byte)
                );
            } else {
                assert_eq!(
                    ended, 1,
                    "{byte:#04x} ends a token, so the number is the first of two"
                );
            }
        }
    }

    /// The other side of the rule above: a delimiter needs no white space in front of it,
    /// and the number before one is a whole number rather than a salvaged prefix.
    #[test]
    fn a_number_against_a_delimiter_is_a_whole_number() {
        assert_eq!(
            tokens(b"[1.5]"),
            vec![Token::ArrayOpen, Token::Real(1.5), Token::ArrayClose]
        );
        // And the counter-example that says the rule is §7.2.3's rather than arithmetic:
        // `-` is a regular character, so `1.5-2` is one run and one token, salvaged to its
        // leading value exactly as it was before the fast path read numbers off the cursor.
        assert_eq!(
            tokens(b"[1.5-2]"),
            vec![Token::ArrayOpen, Token::Real(1.5), Token::ArrayClose]
        );
        assert_eq!(
            tokens(b"3(x)"),
            vec![Token::Integer(3), Token::String(b"x".to_vec())]
        );
        assert_eq!(
            tokens(b"4%c\n5"),
            vec![Token::Integer(4), Token::Integer(5)],
            "a comment is a delimiter's business and ends the number before it"
        );
    }

    /// §7.3.3 writes both numeric forms as "one or more decimal digits", so a run stating
    /// none is not a numeric object at all. It is a run of regular characters that does not
    /// spell one, which is a keyword — and the parser refuses it where an object was
    /// expected instead of inventing a zero nobody wrote.
    #[test]
    fn a_run_with_no_digit_is_not_a_number() {
        for run in [&b"."[..], b"-", b"+", b"--", b"-.", b".-"] {
            assert_eq!(
                tokens(run),
                vec![Token::Keyword(run)],
                "{} states no digit and is therefore no number",
                String::from_utf8_lossy(run)
            );
        }
        // The forms §7.3.3's own EXAMPLE 2 prints stay numbers, which is what the condition
        // has to leave alone: each of them states a digit.
        assert_eq!(
            tokens(b"34.5 -3.62 +123.6 4. -.002 0"),
            vec![
                Token::Real(34.5),
                Token::Real(-3.62),
                Token::Real(123.6),
                Token::Real(4.0),
                Token::Real(-0.002),
                Token::Integer(0),
            ]
        );
    }

    /// `fixed_format_number` must agree with the standard library bit for bit.
    ///
    /// The exactness argument is in its doc comment; this is that argument exercised
    /// rather than trusted: every digit string up to five digits, under every sign, with
    /// the decimal point in every position including absent, lexes to the same bits
    /// `str::parse` produces — including the sign of `-0.0`, which `to_bits` sees and
    /// `==` would not.
    ///
    /// # Under Miri it is a sample rather than a sweep, and the sample is the whole change
    ///
    /// Exhaustive is 1.8 million lexes of a freshly allocated string, and the interpreter is
    /// four orders of magnitude slower than the processor — which is most of an hour of the
    /// `nightly` job's ceiling for a test whose *subject* is a value rather than a memory
    /// operation. The sample keeps every shape the sweep has: the first hundred, so that one and
    /// two digits and the zero whose sign `to_bits` sees are all present, and then a prime stride
    /// through the rest for three, four and five — under all three signs, with the point in every
    /// position and absent. What is given up is the exhaustiveness — the claim that *no*
    /// five-digit string disagrees — which is a claim about arithmetic that the interpreter was
    /// never the instrument for, and which the same test makes in full on every other gate.
    /// ADR 0463.
    #[test]
    fn the_fixed_format_parse_agrees_with_the_standard_library() {
        let sampled = |value: &u32| !cfg!(miri) || *value < 100 || value.is_multiple_of(997);
        for value in (0..=99_999u32).filter(sampled) {
            let digits = value.to_string();
            for sign in ["", "-", "+"] {
                for dot in (0..=digits.len()).map(Some).chain([None]) {
                    let text = match dot {
                        Some(at) => format!("{sign}{}.{}", &digits[..at], &digits[at..]),
                        None => format!("{sign}{digits}"),
                    };
                    let lexed = tokens(text.as_bytes());
                    match (dot, lexed.as_slice()) {
                        (Some(_), [Token::Real(actual)]) => {
                            let expected: f64 = text.parse().unwrap();
                            assert_eq!(
                                actual.to_bits(),
                                expected.to_bits(),
                                "{text}: {actual} against the library's {expected}"
                            );
                        }
                        (None, [Token::Integer(actual)]) => {
                            let expected: i64 = text.parse().unwrap();
                            assert_eq!(*actual, expected, "{text}");
                        }
                        (_, other) => panic!("{text} lexed as {other:?}"),
                    }
                }
            }
        }
    }

    #[test]
    fn names_resolve_hash_escapes() {
        assert_eq!(tokens(b"/Name"), vec![Token::Name(b"Name".to_vec())]);
        assert_eq!(tokens(b"/A#20B"), vec![Token::Name(b"A B".to_vec())]);
        assert_eq!(
            tokens(b"/"),
            vec![Token::Name(Vec::new())],
            "the empty name is legal"
        );
    }

    /// Dropping the `#` would turn the name into a different valid name, silently.
    #[test]
    fn a_malformed_hash_escape_is_kept_literally() {
        assert_eq!(tokens(b"/A#ZZ"), vec![Token::Name(b"A#ZZ".to_vec())]);
        assert_eq!(tokens(b"/A#"), vec![Token::Name(b"A#".to_vec())]);
    }

    #[test]
    fn literal_strings_handle_nesting_and_escapes() {
        assert_eq!(tokens(b"(plain)"), vec![Token::String(b"plain".to_vec())]);
        assert_eq!(tokens(b"(a(b)c)"), vec![Token::String(b"a(b)c".to_vec())]);
        assert_eq!(
            tokens(br"(\n\r\t\(\))"),
            vec![Token::String(b"\n\r\t()".to_vec())]
        );
        assert_eq!(
            tokens(br"(\101)"),
            vec![Token::String(b"A".to_vec())],
            "octal escape"
        );
        assert_eq!(
            tokens(b"(a\\\nb)"),
            vec![Token::String(b"ab".to_vec())],
            "a backslash before a newline is a line continuation"
        );
    }

    /// §7.3.4.2's end-of-line rule.
    ///
    /// The clause makes an unescaped end-of-line marker *one byte*, 0Ah, whichever of the three
    /// forms it was written in — so the four cases that matter are a bare CARRIAGE RETURN, a
    /// bare LINE FEED, the pair in that order, and the pair in the other order, which is two
    /// markers rather than one. The escaped forms are the control: Table 3 gives `\r` its own
    /// byte and a REVERSE SOLIDUS before a marker is a continuation, and neither is what this
    /// rule is about.
    #[test]
    fn an_unescaped_end_of_line_in_a_literal_string_is_one_line_feed() {
        assert_eq!(
            tokens(b"(a\rb)"),
            vec![Token::String(b"a\nb".to_vec())],
            "a bare carriage return is a line feed"
        );
        assert_eq!(
            tokens(b"(a\nb)"),
            vec![Token::String(b"a\nb".to_vec())],
            "a bare line feed stays one line feed"
        );
        assert_eq!(
            tokens(b"(a\r\nb)"),
            vec![Token::String(b"a\nb".to_vec())],
            "carriage return and line feed are one marker, so one byte"
        );
        assert_eq!(
            tokens(b"(a\n\rb)"),
            vec![Token::String(b"a\n\nb".to_vec())],
            "line feed then carriage return is two markers, so two bytes"
        );
        assert_eq!(
            tokens(b"(a\\rb)"),
            vec![Token::String(b"a\rb".to_vec())],
            "an escaped carriage return is Table 3's byte and is left alone"
        );
        assert_eq!(
            tokens(b"(a\\\r\nb)"),
            vec![Token::String(b"ab".to_vec())],
            "a backslash before the marker is still the line continuation"
        );
    }

    /// Truncated files are ordinary. Returning what was read lets the rest be salvaged.
    #[test]
    fn an_unterminated_string_ends_at_end_of_input() {
        assert_eq!(tokens(b"(abc"), vec![Token::String(b"abc".to_vec())]);
    }

    #[test]
    fn hex_strings_ignore_junk_and_pad_an_odd_digit() {
        assert_eq!(tokens(b"<4142>"), vec![Token::String(b"AB".to_vec())]);
        assert_eq!(tokens(b"<41 42>"), vec![Token::String(b"AB".to_vec())]);
        assert_eq!(
            tokens(b"<414>"),
            vec![Token::String(vec![0x41, 0x40])],
            "odd digit pads"
        );
        assert_eq!(tokens(b"<>"), vec![Token::String(Vec::new())]);
    }

    /// The two facts §7.3.4.3's completion rule destroys, kept beside the value it produces.
    ///
    /// ISO 19005-2 section 6.1.6 and ISO 19005-4 section 6.1.5 forbid the odd count, and §7.3.4.3's
    /// own first sentence forbids the stray byte — neither is answerable from the string that comes
    /// out.
    #[test]
    fn a_hexadecimal_string_records_how_it_was_written() {
        fn read(input: &[u8]) -> crate::lexer::HexadecimalStrings {
            let mut lexer = Lexer::new(input);
            while lexer.next_token().is_some() {}
            lexer.hexadecimal_strings()
        }

        let even = read(b"<4142>");
        assert_eq!(even.read, 1);
        assert_eq!(even.completed, 0);
        assert_eq!(even.strayed, 0);

        let spaced = read(b"<41\n42>");
        assert_eq!(
            spaced.completed, 0,
            "white space is not a digit and not a stray"
        );
        assert_eq!(spaced.strayed, 0);

        let odd = read(b"(a) <414> /N");
        assert_eq!(odd.read, 1, "a literal string is not a hexadecimal one");
        assert_eq!(odd.completed, 1);
        assert_eq!(odd.first_completed_at, Some(4));

        let strayed = read(b"<41!2>");
        assert_eq!(strayed.strayed, 1);
        assert_eq!(strayed.first_strayed_at, Some(0));
        assert_eq!(
            strayed.completed, 1,
            "the stray byte is not a digit, so three digits remain and the count is odd"
        );

        let dictionary = read(b"<< /A <41> >>");
        assert_eq!(dictionary.read, 1, "`<<` opens a dictionary, not a string");

        let both = read(b"<4>\n<!>");
        assert_eq!(both.read, 2);
        assert_eq!(both.completed, 1);
        assert_eq!(both.strayed, 1);
        assert_eq!(both.first_strayed_at, Some(4));
    }

    #[test]
    fn dictionary_and_array_delimiters_are_recognised() {
        assert_eq!(
            tokens(b"<< >> [ ]"),
            vec![
                Token::DictOpen,
                Token::DictClose,
                Token::ArrayOpen,
                Token::ArrayClose
            ]
        );
    }

    /// §7.2.3's two conditional delimiters, outside the one condition that makes them delimit.
    ///
    /// Table 2 lists ten delimiter characters and the clause's own sentence scopes two of them to
    /// type 4 PostScript calculator functions, which nothing lexed here is — so `{` and `}` are
    /// regular characters and end no token. What that decides is a *name*: `/A{B}` is one name of
    /// four bytes, where a lexer holding Table 2's list unconditionally reads a two-byte name and
    /// three tokens after it, and the two readings disagree about the key a dictionary states.
    #[test]
    fn a_brace_is_a_regular_character_outside_a_type_4_program() {
        assert_eq!(
            tokens(b"/A{B} 1"),
            vec![Token::Name(b"A{B}".to_vec()), Token::Integer(1)]
        );
        // The same bytes a type 4 program is made of, lexed here: one run apiece, because the
        // braces join their neighbours instead of standing alone. `pdf_model::function` splits a
        // program itself and is the only place the other reading is the right one.
        assert_eq!(
            tokens(b"{2 mul}"),
            vec![Token::Keyword(b"{2"), Token::Keyword(b"mul}")]
        );
    }

    #[test]
    fn comments_are_skipped() {
        assert_eq!(
            tokens(b"1 % comment\n2"),
            vec![Token::Integer(1), Token::Integer(2)]
        );
        assert_eq!(tokens(b"% only a comment"), Vec::new());
    }

    #[test]
    fn keywords_are_returned_verbatim() {
        assert_eq!(
            tokens(b"obj endobj"),
            vec![Token::Keyword(b"obj"), Token::Keyword(b"endobj")]
        );
    }

    /// The property fuzzing will lean on: the lexer must terminate and make progress on
    /// anything at all, including bytes that classify as neither whitespace, delimiter
    /// nor regular character.
    #[test]
    fn every_byte_value_terminates() {
        for byte in 0u8..=255 {
            let input = [byte, byte, byte];
            let mut lexer = Lexer::new(&input);
            let mut count = 0;
            while lexer.next_token().is_some() {
                count += 1;
                assert!(
                    count <= input.len(),
                    "byte {byte:#04x} produced too many tokens"
                );
            }
            assert!(
                lexer.is_at_end(),
                "byte {byte:#04x} left the cursor short of the end"
            );
        }
    }

    #[test]
    fn unmatched_closers_are_consumed_rather_than_looping() {
        assert_eq!(tokens(b")"), vec![Token::Keyword(b")")]);
        assert_eq!(tokens(b">"), vec![Token::Keyword(b">")]);
    }
}
