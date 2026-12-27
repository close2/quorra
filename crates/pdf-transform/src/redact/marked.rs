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
use super::{Operand, Walk, collect_array, skip_dictionary};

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
    /// The top-level entries of an inline property list that describe the content, as byte
    /// ranges of the stream to delete.
    describing: Vec<(usize, usize)>,
    /// The `/MCID` its property list states.
    mcid: Option<i64>,
    /// Whether a named property list states a describing entry.
    named_describes: bool,
    /// The files a sequence tagged `/AF` names in `/Properties`, where it is one (§14.13.5).
    files: Option<String>,
    /// Whether it is optional content (§8.11.3.2), which a reader's settings may hide.
    pub(super) is_optional: bool,
    /// The bytes of the operator that opened it, its operands with it, as a range of the stream.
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

/// The top-level entries of the inline dictionary that starts at `start`: each key, its byte
/// range, and its value where that is an integer or spells one.
fn entries(content: &[u8], start: usize) -> Vec<(Vec<u8>, usize, usize, Option<i64>)> {
    let mut lexer = Lexer::at(content, start);
    if lexer.next_token() != Some(Token::DictOpen) {
        return Vec::new();
    }
    let mut out = Vec::new();
    loop {
        lexer.skip_whitespace();
        let key_start = lexer.position();
        let Some(Token::Name(key)) = lexer.next_token() else {
            break;
        };
        lexer.skip_whitespace();
        let integer = match lexer.next_token() {
            Some(Token::Integer(value)) => Some(value),
            // The integer a real spells, as the reader reads the entry (ADR 9716).
            Some(Token::Real(value)) => Object::Real(value).as_integral(),
            Some(Token::ArrayOpen) => {
                collect_array(&mut lexer);
                None
            }
            Some(Token::DictOpen) => {
                skip_dictionary(&mut lexer);
                None
            }
            Some(_) => None,
            None => break,
        };
        out.push((key, key_start, lexer.position(), integer));
    }
    out
}

impl Walk<'_> {
    fn tally(&self) -> Tally {
        Tally {
            codes: self.code_index,
            removed: self.removed,
            others: self
                .paths_cut
                .saturating_add(self.clears.len())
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

    /// `BDC` or `BMC` opens a sequence; `operands` are the operator's.
    pub(super) fn open_sequence(
        &mut self,
        content: &[u8],
        operands: &[(Operand, usize)],
        keyword_start: usize,
    ) {
        let mut open = Open {
            describing: Vec::new(),
            mcid: None,
            named_describes: false,
            files: None,
            is_optional: matches!(operands.first(), Some((Operand::Name(tag), _)) if tag == b"OC"),
            operator: (
                operands.first().map_or(keyword_start, |(_, start)| *start),
                keyword_start.saturating_add(3),
            ),
            before: self.tally(),
        };
        match operands.get(1) {
            Some((Operand::Other, start)) => {
                for (key, from, to, integer) in entries(content, *start) {
                    if key == b"MCID" {
                        open.mcid = integer;
                    }
                    if DESCRIBING.contains(&key.as_slice()) {
                        open.describing.push((from, to));
                    }
                }
            }
            Some((Operand::Name(name), _)) => {
                let properties = self.document.get_key(&self.resources, "Properties");
                if matches!(operands.first(), Some((Operand::Name(tag), _)) if tag == b"AF") {
                    open.files = properties
                        .as_dict()
                        .and_then(|table| table.get_by_name(&Name::new(name.as_slice())))
                        .map(|files| file_names(self.document, files));
                }
                let list = properties
                    .as_dict()
                    .map(|table| self.document.get_key(table, &String::from_utf8_lossy(name)));
                if let Some(list) = list.as_ref().and_then(Object::as_dict) {
                    open.mcid = self.document.integer_key(list, "MCID");
                    open.named_describes = list.iter().any(|(key, value)| {
                        DESCRIBING.contains(&key.as_bytes()) && *value != Object::Null
                    });
                }
            }
            _ => {}
        }
        self.sequences.push(open);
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
        if let Some(files) = open.files {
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
            for (from, to) in open.describing {
                self.edits.push((from, to, Vec::new()));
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
