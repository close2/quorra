//! Marked-content sequences the removal reached: their alternate text, and the identifiers the
//! structure tree reaches them by (ISO 32000-2 §14.6, §14.7.5.2, §14.9.3–§14.9.5, ADR 3725).
//!
//! §14.9.4 lets a sequence's own property list state `/ActualText`, the value that "shall be
//! used as a replacement, not a description, for the content", and §14.9.3 and §14.9.5 let it
//! state `/Alt` and `/E` beside it. All three are written by the producer to stand for what the
//! sequence shows. Where the removal took any of what a sequence shows, those entries stand for
//! content the file no longer holds, and carrying them would carry the removed words in the
//! content stream itself — the "traces of the specified content" §12.5.6.23 requires removed. So
//! an inline property list loses the three, and the sequence's `/MCID` is recorded so that the
//! structure element it belongs to loses its own (`super::traces`).
//!
//! More operands may stand before the operator than it takes. §7.8.2 has an operator's operands
//! "immediately precede that operator", so the first of them are nobody's, and a reader that takes
//! them all the same reads the words. Everything on the line is therefore asked: each dictionary, at
//! any depth, loses the three entries, and a string or an array that stands there by itself, which no
//! sequence has a use for, is written as `0`.
//!
//! A property list named from `/Properties` is a resource other content may use; restating it
//! for this one sequence is a construction this verb does not make, so a sequence the removal
//! reached whose named list states any of the three refuses the page by name, as every other
//! removal that cannot be proven is refused.
//!
//! A sequence of the page's own content whose every mark the removal took — each glyph, each
//! path no piece of which survives the cut, each image whose every sample the region destroys —
//! no longer shows anything its structure element could stand for. It is written again as an
//! artifact (ADR 4429): ISO 14289-2 section 8.9.2.4.17 NOTE 1 says the artifact subtype
//! `Redaction` applies "to redactions themselves (e.g. black boxes resulting from the application
//! of redaction annotations to the document)", which is what an image cleared whole is, and ISO
//! 32000-2 Table 363 lists `Redaction` among the `/Subtype` values "(PDF 2.0)" of a `/Type
//! /Pagination` artifact. Its `/MCID` goes with it, so `super::traces` prunes the content item that
//! named it.

use pdf_syntax::lexer::{Lexer, Token};
use pdf_syntax::object::{Name, Object, ObjectId};

use super::traces::file_names;
use super::{MAX_DEPTH, Operand, Walk, collect_array, skip_dictionary};

/// The property-list entries that describe a sequence's content (§14.9.3, §14.9.4, §14.9.5).
pub(super) const DESCRIBING: [&[u8]; 3] = [b"ActualText", b"Alt", b"E"];

/// How much the walk had removed, counted every way it removes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Tally {
    codes: usize,
    removed: usize,
    others: usize,
    painted: usize,
    painted_gone: usize,
}

/// One open `BDC` or `BMC`: what it states and what the walk had removed when it opened.
pub(super) struct Open {
    /// What stands before the operator and describes the content, as byte ranges of the stream with
    /// what each is written as.
    describing: Vec<(usize, usize, &'static [u8])>,
    /// The `/MCID` its property list states.
    mcid: Option<i64>,
    /// Whether a named property list states a describing entry.
    named_describes: bool,
    /// The files a sequence tagged `/AF` names in `/Properties`, where it is one (§14.13.5).
    files: Vec<String>,
    /// The bytes of the operator that opened it, all that stands before it with it, as a range of the stream.
    operator: (usize, usize),
    before: Tally,
}

/// One marked-content sequence with an identifier that the removal reached (§14.7.5.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Reached {
    /// The form `XObject` whose stream holds it, or `None` for the page's own content.
    pub(super) stream: Option<ObjectId>,
    /// Its `/MCID`.
    pub(super) mcid: i64,
    /// Whether every glyph it showed was removed, rather than part of what it showed.
    pub(super) whole: bool,
    /// Whether every mark it made was removed and the sequence was written again as an artifact,
    /// without its `/MCID`, so that no content item names it any more (ADR 4429).
    pub(super) gone: bool,
    /// Where `stream` is a form this placement drew from a copy — its own, for a form drawn more
    /// than once (ADR 1363), or the page's, for a form the page does not own (ADR 1196) — the
    /// page's form edit that copy is: the sequence is in the copy's stream, not the form's, and
    /// the structure tree reaches it by the copy's number (ADRs 3811, 3849).
    pub(super) copy: Option<usize>,
}

/// What an inline property list states of its sequence.
#[derive(Default)]
struct Stated {
    /// The byte ranges of the describing entries, at any depth, none inside another.
    describing: Vec<(usize, usize)>,
    /// The `/MCID` among its own entries.
    mcid: Option<i64>,
}

/// Reads the inline dictionary whose opening bracket `lexer` is past, `depth` dictionaries and arrays
/// deep in the property list.
fn read_list(lexer: &mut Lexer<'_>, depth: usize, out: &mut Stated) {
    loop {
        lexer.skip_whitespace();
        let start = lexer.position();
        let Some(Token::Name(key)) = lexer.next_token() else {
            break;
        };
        let before = out.describing.len();
        let Some(value) = lexer.next_token() else {
            break;
        };
        let was_read = match value {
            Token::Integer(value) if depth == 0 && key == b"MCID" => {
                out.mcid = Some(value);
                true
            }
            // The integer a real spells, as the reader reads the entry (ADR 9716).
            Token::Real(value) if depth == 0 && key == b"MCID" => {
                out.mcid = Object::Real(value).as_integral();
                true
            }
            value => read_value(lexer, &value, depth, out),
        };
        if !was_read || DESCRIBING.contains(&key.as_slice()) {
            out.describing.truncate(before);
            out.describing.push((start, lexer.position()));
        }
    }
}

/// Reads what is left of the value that `token` begins, and answers whether it was shallow enough
/// to be looked into.
fn read_value(lexer: &mut Lexer<'_>, token: &Token<'_>, depth: usize, out: &mut Stated) -> bool {
    let next = depth.saturating_add(1);
    match token {
        Token::DictOpen if next >= MAX_DEPTH => {
            skip_dictionary(lexer);
            false
        }
        Token::ArrayOpen if next >= MAX_DEPTH => {
            collect_array(lexer);
            false
        }
        Token::DictOpen => {
            read_list(lexer, next, out);
            true
        }
        Token::ArrayOpen => {
            let mut was_read = true;
            while let Some(token) = lexer.next_token() {
                if token == Token::ArrayClose {
                    break;
                }
                was_read &= read_value(lexer, &token, next, out);
            }
            was_read
        }
        _ => true,
    }
}

impl Walk<'_> {
    fn tally(&self) -> Tally {
        Tally {
            codes: self.code_index,
            removed: self.removed,
            others: self
                .paths_cut
                .saturating_add(self.images_cut)
                .saturating_add(self.inline_cleared)
                .saturating_add(self.form_edits.len())
                .saturating_add(self.located.len()),
            painted: self.painted,
            painted_gone: self.painted_gone,
        }
    }

    /// Counts, of a mark painted other than a glyph, whether the removal took it whole: a
    /// path whose cut left no piece (its replacement holds no marks), an image the region holds.
    pub(super) fn took_whole(&mut self, whole: bool) {
        self.painted_gone = self.painted_gone.saturating_add(usize::from(whole));
    }

    /// `BDC` or `BMC` opens a sequence. `operands` are all that stand before it, the last `own` of
    /// them the operator's ([`super::own_operands`]).
    pub(super) fn open_sequence(
        &mut self,
        content: &[u8],
        (operands, own): (&[(Operand, usize)], usize),
        keyword_start: usize,
    ) {
        let mut open = Open {
            describing: Vec::new(),
            mcid: None,
            named_describes: false,
            files: Vec::new(),
            operator: (
                operands.first().map_or(keyword_start, |(_, start)| *start),
                keyword_start.saturating_add(3),
            ),
            before: self.tally(),
        };
        let takes = match content.get(keyword_start..) {
            Some(rest) if rest.starts_with(b"BMC") => 1,
            _ => 2,
        };
        // The tag is the first of the operands. Where there are more or fewer than there should be,
        // any name may be read as the list's, so each is looked up.
        let tag = (operands.len() == takes && own == takes).then_some(0);
        let is_files = |(operand, _): &(Operand, usize)| matches!(operand, Operand::Name(name) if name == b"AF");
        let names_files = operands.iter().any(is_files);
        let ends = operands.iter().skip(1).map(|(_, start)| *start);
        let ends = ends.chain(std::iter::once(keyword_start));
        for (at, ((operand, start), end)) in operands.iter().zip(ends).enumerate() {
            match operand {
                Operand::Other => {
                    let mut lexer = Lexer::at(content, *start);
                    if lexer.next_token() != Some(Token::DictOpen) {
                        continue;
                    }
                    let mut stated = Stated::default();
                    read_list(&mut lexer, 0, &mut stated);
                    // The operator's own list is the last, and speaks before a left-over one.
                    open.mcid = stated.mcid.or(open.mcid);
                    let entries = stated.describing.into_iter();
                    open.describing
                        .extend(entries.map(|(from, to)| (from, to, &b""[..])));
                }
                Operand::Name(name) if tag != Some(at) => {
                    self.open_named(&mut open, name, names_files);
                }
                Operand::Str(_) | Operand::Array(_) => {
                    open.describing.push((*start, end, b"0 "));
                }
                Operand::Name(_) | Operand::Number(_) => {}
            }
        }
        self.sequences.push(open);
    }

    /// Reads into `open` the property list `name` stands for in `/Properties` (§14.6.2), and the
    /// files it is where the sequence `names_files`.
    fn open_named(&self, open: &mut Open, name: &[u8], names_files: bool) {
        let properties = self.document.get_key(&self.resources, "Properties");
        let stated = properties
            .as_dict()
            .and_then(|table| table.get_by_name(&Name::new(name)));
        let Some(stated) = stated else {
            return;
        };
        if names_files {
            open.files.push(file_names(self.document, stated));
        }
        let list = self.document.resolve(stated);
        if let Some(list) = list.as_dict() {
            open.mcid = self.document.integer_key(list, "MCID").or(open.mcid);
            open.named_describes |= list
                .iter()
                .any(|(key, value)| DESCRIBING.contains(&key.as_bytes()) && *value != Object::Null);
        }
    }

    /// `EMC` closes the innermost sequence this stream opened; one closing nothing this stream
    /// opened is left to the interpreter, which reads it.
    pub(super) fn close_sequence(&mut self) -> Result<(), String> {
        if self.sequences.len() <= self.sequence_floor {
            return Ok(());
        }
        let Some(open) = self.sequences.pop() else {
            return Ok(());
        };
        let now = self.tally();
        if now.removed == open.before.removed && now.others == open.before.others {
            return Ok(());
        }
        if open.named_describes {
            return Err(
                "§14.9: a marked-content sequence the removal reached states its alternate or \
                 actual text in a named property list, which this verb does not restate for one \
                 sequence; the page is refused rather than written with that text"
                    .to_owned(),
            );
        }
        for files in open.files {
            let sequence = format!(
                "a marked-content sequence tagged /AF, part or all of which the removal took, names \
                 {files}"
            );
            if !self.associated.contains(&sequence) {
                self.associated.push(sequence);
            }
        }
        if !open.describing.is_empty() {
            self.described = self.described.saturating_add(1);
        }
        let codes = now.codes.saturating_sub(open.before.codes);
        let removed = now.removed.saturating_sub(open.before.removed);
        let painted = now.painted.saturating_sub(open.before.painted);
        let painted_gone = now.painted_gone.saturating_sub(open.before.painted_gone);
        // Only a sequence of the page's own content is written again: a form's stream is drawn
        // by other placements too (ADR 1363). And not one inside another that a structure element
        // names, which would put an artifact inside real content.
        let gone = open.mcid.is_some()
            && !self.reading_back
            && self.forms_open.is_empty()
            && self.sequences.iter().all(|outer| outer.mcid.is_none())
            && (codes > 0 || painted > 0)
            && removed == codes
            && painted_gone == painted;
        if gone {
            // The property list goes whole with the operator, its describing entries among it.
            let (from, to) = open.operator;
            self.edits
                .push((from, to, redaction_artifact(self.document).to_vec()));
        } else {
            for (from, to, instead) in open.describing {
                self.edits.push((from, to, instead.to_vec()));
            }
        }
        if let Some(mcid) = open.mcid {
            self.reached.push(Reached {
                stream: self.forms_open.last().copied(),
                mcid,
                whole: codes > 0 && removed == codes,
                gone,
                copy: None,
            });
        }
        Ok(())
    }

    /// Closes every sequence the stream left open at its end, as §14.6's nesting would have.
    pub(super) fn close_every_sequence(&mut self) -> Result<(), String> {
        while self.sequences.len() > self.sequence_floor {
            self.close_sequence()?;
        }
        Ok(())
    }
}

/// The operator that opens a sequence the removal emptied, written as an artifact: in a PDF 2.0
/// file a `/Pagination` artifact of ISO 32000-2 Table 363's subtype `Redaction` "(PDF 2.0)", and in
/// an earlier one, which that subtype is not defined for, an artifact with no property list.
pub(super) fn redaction_artifact(document: &pdf_syntax::Document) -> &'static [u8] {
    if document.version().is_some_and(|version| version.major >= 2) {
        b"/Artifact <</Type /Pagination /Subtype /Redaction>> BDC"
    } else {
        b"/Artifact BMC"
    }
}
