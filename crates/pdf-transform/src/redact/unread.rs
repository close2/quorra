//! What a content stream holds that no operator shows: comments, operands nobody takes, and what
//! marked content states of itself (ISO 32000-2 §7.2.4, §7.8.2, §14.6, §12.5.6.23, ADR 10679).
//!
//! The removal takes what an operator draws. Words may stand in the same stream and be drawn by
//! nothing: a comment, a string before an operator that takes none, a marked-content point's list.
//! Any tool that lists a stream's strings finds them there.
//!
//! - **In a stream the removal writes** they go ([`without`]). A string nobody takes is written as an
//!   empty one, so every operator still has the operands it had, by their number and their places,
//!   and the page is drawn as it was. A comment goes whole: "PDF writers do not need to preserve
//!   comments" (§7.2.4). Of the list of a marked-content point, and of what stands before a word that
//!   is no operator, a program may have a use, so only the strings that hold a removed word go.
//! - **Everywhere else** they are looked for ([`still_says`]), and so is the property list of a
//!   sequence that the region did not reach, which describes what is still shown. So are the names in the
//!   stream, of tags and of resources, and what the dictionary of an inline picture states beyond
//!   Table 91. A name is the program's or a person's, and to take it out would part it from what it
//!   names, so it is said and not changed.

use pdf_model::content::grammar;
use pdf_syntax::Document;
use pdf_syntax::lexer::{Lexer, Token};
use pdf_syntax::object::{Dictionary, Object};
use pdf_syntax::parser::Parser;

use super::words::{Held, Sought};
use super::{MAX_DEPTH, apply_edits};

/// Why a piece of a content stream is shown by nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Why {
    /// It is a comment.
    Comment,
    /// It is an operand that its operator does not take.
    LeftOver,
    /// It stands before `MP` or `DP`, or before a word that is no operator.
    Point,
    /// It stands before `BMC` or `BDC`, or is a word that is no operator, or stands behind a bracket
    /// that nothing closes, so that a reader may take it for more than it is here; or it is in the
    /// dictionary of an inline picture.
    Other,
    /// It is a name that its operator takes: a tag's, or a resource's.
    Name,
}

/// One such piece: where it is, and its words as bytes.
#[derive(Debug)]
struct Piece {
    why: Why,
    from: usize,
    to: usize,
    words: Vec<u8>,
}

/// A string or a name that waits for its operator.
struct Word {
    from: usize,
    to: usize,
    words: Vec<u8>,
    is_name: bool,
    /// Which of the operands it is, or is in.
    operand: usize,
}

/// What an operand is, as far as the operators that show text ask.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Operand {
    Text,
    Array,
    Other,
}

/// One reading of a content stream for its [`Piece`]s.
struct Reading<'a> {
    content: &'a [u8],
    lexer: Lexer<'a>,
    /// Where the last token ended.
    read: usize,
    pieces: Vec<Piece>,
    words: Vec<Word>,
    operands: Vec<Operand>,
    /// Whether every bracket was closed.
    is_whole: bool,
}

impl<'a> Reading<'a> {
    /// The next token and where it begins, the comments before it noted.
    fn token(&mut self) -> Option<(usize, Token<'a>)> {
        self.lexer.skip_whitespace();
        let start = self.lexer.position();
        // Between two tokens there is nothing but white space and comments.
        let mut at = self.read;
        while let Some(gap) = self.content.get(at..start)
            && let Some(percent) = gap.iter().position(|byte| *byte == b'%')
        {
            let from = at.saturating_add(percent);
            let comment = self.content.get(from..start).unwrap_or_default();
            let ends = comment
                .iter()
                .position(|byte| matches!(byte, b'\r' | b'\n'));
            let to = from.saturating_add(ends.unwrap_or(comment.len()));
            self.pieces.push(Piece {
                why: Why::Comment,
                from,
                to,
                words: self.content.get(from..to).unwrap_or_default().to_vec(),
            });
            at = to;
        }
        let token = self.lexer.token_at_cursor()?;
        self.read = self.lexer.position();
        Some((start, token))
    }

    /// Notes a string or a name of the operand being read.
    fn word(&mut self, from: usize, words: Vec<u8>, is_name: bool) {
        self.words.push(Word {
            from,
            to: self.read,
            words,
            is_name,
            operand: self.operands.len(),
        });
    }

    /// Reads an array or a dictionary whose opening is read, its strings noted. A dictionary is read
    /// to the end that [`super::skip_dictionary`] finds, and an array to [`super::collect_array`]'s.
    fn nested(&mut self, is_dictionary: bool) {
        let mut depth = 1usize;
        while depth > 0 {
            let Some((start, token)) = self.token() else {
                self.is_whole = false;
                return;
            };
            match token {
                Token::String(words) => self.word(start, words, false),
                Token::DictOpen if is_dictionary => depth = depth.saturating_add(1),
                Token::DictClose if is_dictionary => depth = depth.saturating_sub(1),
                Token::DictOpen => self.nested(true),
                Token::ArrayOpen if !is_dictionary => depth = depth.saturating_add(1),
                Token::ArrayClose if !is_dictionary => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }

    /// Settles the words before the operator `keyword`, or before the end of the stream: which of them
    /// nothing takes.
    fn settle(&mut self, keyword: &[u8]) {
        let count = self.operands.len();
        let shows = matches!(keyword, b"Tj" | b"'" | b"\"");
        let last_array = self
            .operands
            .iter()
            .rposition(|operand| *operand == Operand::Array);
        let known = grammar::signature(keyword);
        let is_word = known.is_none() && !keyword.is_empty();
        let takes = known.and_then(|known| known.operand_count());
        for word in self.words.drain(..) {
            let is_last = word.operand.saturating_add(1) == count;
            let is_its_own = match keyword {
                _ if shows => is_last && self.operands.last() == Some(&Operand::Text),
                b"TJ" => Some(word.operand) == last_array,
                _ => false,
            };
            let why = match keyword {
                b"BDC" | b"BMC" | b"DP" | b"MP" if word.is_name => Why::Name,
                b"BDC" | b"BMC" => Why::Other,
                b"DP" | b"MP" => Why::Point,
                // An operator that takes a list of no fixed length is given every name before it.
                _ if word.is_name
                    && takes.is_none_or(|takes| word.operand.saturating_add(takes) >= count) =>
                {
                    Why::Name
                }
                _ if is_its_own && !word.is_name => continue,
                _ if is_word => Why::Point,
                _ => Why::LeftOver,
            };
            let why = if self.is_whole || why == Why::Name {
                why
            } else {
                Why::Other
            };
            self.pieces.push(Piece {
                why,
                from: word.from,
                to: word.to,
                words: word.words,
            });
        }
        self.operands.clear();
    }

    /// Skips the inline image whose `BI` is read.
    fn skip_image(&mut self, document: &Document, resources: &Dictionary) {
        let from = self.lexer.position();
        let scan = pdf_model::inline_image::scan(document, self.content, from, resources, true);
        self.lexer.seek(scan.resume.max(from));
        self.read = self.lexer.position();
        // The scan leaves out what no reader takes, so the entries are read here as they are written.
        let mut lexer = Lexer::at(self.content, from);
        let mut words = Vec::new();
        while let Some(Token::Name(key)) = lexer.next_token() {
            let mut parser = Parser::at(self.content, lexer.position(), document.limits());
            let Ok(value) = parser.parse_object() else {
                break;
            };
            lexer.seek(parser.position());
            if !is_of_an_inline_image(&key) {
                words.push(key);
                words_of(&value, &mut words, 0);
            }
        }
        self.pieces.extend(words.into_iter().map(|words| Piece {
            why: Why::Other,
            from,
            to: self.read,
            words,
        }));
    }
}

/// Whether Table 91 or §8.9.7 gives an inline picture's dictionary the entry `key`, by its whole name or
/// its short one.
fn is_of_an_inline_image(key: &[u8]) -> bool {
    matches!(
        key,
        b"BitsPerComponent"
            | b"BPC"
            | b"ColorSpace"
            | b"CS"
            | b"Decode"
            | b"D"
            | b"DecodeParms"
            | b"DP"
            | b"Filter"
            | b"F"
            | b"Height"
            | b"H"
            | b"ImageMask"
            | b"IM"
            | b"Intent"
            | b"Interpolate"
            | b"I"
            | b"Length"
            | b"L"
            | b"Subtype"
            | b"Type"
            | b"Width"
            | b"W"
    )
}

/// Adds the strings and the names that `value` holds to `words`.
fn words_of(value: &Object, words: &mut Vec<Vec<u8>>, depth: usize) {
    if depth >= MAX_DEPTH {
        return;
    }
    let next = depth.saturating_add(1);
    match value {
        Object::String(bytes) => words.push(bytes.to_vec()),
        Object::Name(name) => words.push(name.as_bytes().to_vec()),
        Object::Array(items) => {
            for item in items.iter() {
                words_of(item, words, next);
            }
        }
        Object::Dictionary(dict) => {
            for (key, value) in dict.iter() {
                words.push(key.as_bytes().to_vec());
                words_of(value, words, next);
            }
        }
        _ => {}
    }
}

/// Every piece of `content` that no operator shows, its names looked up in `resources`.
fn pieces(document: &Document, content: &[u8], resources: &Dictionary) -> Vec<Piece> {
    let mut reading = Reading {
        content,
        lexer: Lexer::at(content, 0),
        read: 0,
        pieces: Vec::new(),
        words: Vec::new(),
        operands: Vec::new(),
        is_whole: true,
    };
    while let Some((start, token)) = reading.token() {
        let operand = match token {
            Token::Integer(_) | Token::Real(_) | Token::Keyword(b"true" | b"false" | b"null") => {
                Operand::Other
            }
            Token::Name(name) => {
                reading.word(start, name, true);
                Operand::Other
            }
            Token::String(words) => {
                reading.word(start, words, false);
                Operand::Text
            }
            Token::ArrayOpen => {
                reading.nested(false);
                Operand::Array
            }
            Token::DictOpen => {
                reading.nested(true);
                Operand::Other
            }
            Token::ArrayClose | Token::DictClose => continue,
            Token::Keyword(keyword) => {
                reading.settle(keyword);
                if keyword == b"BI" {
                    reading.skip_image(document, resources);
                } else if grammar::signature(keyword).is_none() {
                    reading.pieces.push(Piece {
                        why: Why::Other,
                        from: start,
                        to: reading.read,
                        words: keyword.to_vec(),
                    });
                }
                continue;
            }
        };
        reading.operands.push(operand);
    }
    reading.settle(b"");
    reading.pieces
}

/// `content`, a stream the removal writes, without what no operator shows, and how many strings and
/// comments that is; `None` where that is what it is already. `sought` are the words the removal took,
/// and `is_cut` whether it took anything of this stream: of one it did not, only what holds those words
/// goes.
pub(super) fn without(
    document: &Document,
    (content, resources): (&[u8], &Dictionary),
    sought: &Sought,
    is_cut: bool,
) -> Option<(Vec<u8>, usize)> {
    let edits: Vec<(usize, usize, Vec<u8>)> = pieces(document, content, resources)
        .into_iter()
        .filter(|piece| match piece.why {
            Why::Comment | Why::LeftOver => is_cut || sought.is_in(&piece.words),
            Why::Point => sought.is_in(&piece.words),
            Why::Other | Why::Name => false,
        })
        .map(|piece| {
            let instead = if piece.why == Why::Comment {
                Vec::new()
            } else {
                b"()".to_vec()
            };
            (piece.from, piece.to, instead)
        })
        .collect();
    let count = edits.len();
    (count > 0).then(|| (apply_edits(content, edits), count))
}

/// The words of `sought` that `content` holds where no operator shows them.
pub(super) fn still_says(
    document: &Document,
    (content, resources): (&[u8], &Dictionary),
    sought: &Sought,
) -> Held {
    let mut held = Held::new();
    if sought.is_empty() {
        return held;
    }
    for piece in pieces(document, content, resources) {
        if piece.why == Why::Name {
            sought.read_name(&piece.words, &mut held);
        } else {
            sought.read_bytes(&piece.words, false, &mut held);
        }
    }
    held
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::expect_used,
        reason = "a file these tests write that does not open must fail loudly"
    )]

    use super::{Dictionary, Document, Sought, without};

    fn cleaned(content: &str, runs: &[&str]) -> String {
        let document = Document::open(
            b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n"
                .to_vec(),
        )
        .expect("the document opens");
        let sought = Sought::of(runs.iter().copied());
        let stream = (content.as_bytes(), &Dictionary::new());
        without(&document, stream, &sought, true).map_or_else(
            || content.to_owned(),
            |(bytes, _)| String::from_utf8_lossy(&bytes).into_owned(),
        )
    }

    /// What an operator takes stays where it is, and what stands before it and is not taken is an
    /// empty string, so that each operand keeps its place (§7.8.2).
    #[test]
    fn only_what_nothing_takes_goes() {
        for (content, instead) in [
            ("(a) (b) Tj", "() (b) Tj"),
            ("(a) 1 2 (b) \"", "() 1 2 (b) \""),
            ("[(a)] [(b) -20 (c)] TJ", "[()] [(b) -20 (c)] TJ"),
            ("(a) 5 Tj", "() 5 Tj"),
            ("(a) 0 g", "() 0 g"),
            ("(a) 0 0 scn", "() 0 0 scn"),
            ("/P1 0.5 /P2 scn", "/P1 0.5 /P2 scn"),
            ("/a /Im Do", "() /Im Do"),
            ("<< /X [(a)] >> 0 0 m", "<< /X [()] >> 0 0 m"),
            ("q (a)", "q ()"),
            ("q % a\nQ % b", "q \nQ "),
            ("[(a) % x\n(b)] TJ", "[(a) \n(b)] TJ"),
            ("(% no) Tj", "(% no) Tj"),
            ("(a) unknown", "(a) unknown"),
            // What a sequence states is the sequence's.
            ("/S << /X (a) >> 5 BDC", "/S << /X (a) >> 5 BDC"),
            // Behind a bracket nothing closes a reader may see operators.
            ("[ 1 (a) Tj", "[ 1 (a) Tj"),
        ] {
            assert_eq!(cleaned(content, &[]), instead, "{content}");
        }
    }

    /// A marked-content point keeps the strings that hold none of the words removed (§14.6).
    #[test]
    fn a_point_loses_the_words_that_were_removed() {
        let point = "/P << /A (the word) /B (another) >> DP /Q MP";
        assert_eq!(cleaned(point, &[]), point);
        let instead = "/P << /A () /B (another) >> DP /Q MP";
        assert_eq!(cleaned(point, &["word"]), instead);
    }

    /// The data of an inline image are no operands (§8.9.7).
    #[test]
    fn the_data_of_an_inline_image_are_left() {
        let image = "BI /W 1 /H 1 /BPC 8 /CS /G ID % EI q";
        assert_eq!(cleaned(image, &[]), image);
    }
}
