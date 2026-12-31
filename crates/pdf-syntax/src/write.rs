//! Objects back to bytes, and ISO 32000-2 §7.5.6's incremental update.
//!
//! # What this is for, and what it is not
//!
//! `CLAUDE.md` excludes *authoring content from nothing* — "\[n]o clause whose subject is
//! deciding what marks a page should contain falls on this project" — and it permits two kinds
//! of writing, not one. This is the first: §7.5.6's incremental update, which appends what a
//! person did to the file they did it to. [`crate::serialize()`] is the second, which derives a
//! new file from documents that already exist.
//!
//! What §7.5.6 states, and what this half writes:
//!
//! > The contents of a PDF file can be updated incrementally without rewriting the entire file.
//! > When updating a PDF file incrementally, changes shall be appended to the end of the file,
//! > leaving its original contents intact.
//!
//! The producer's bytes stay in the file, byte for byte, under whatever was added. That is what
//! makes this the one form of writing that touches a file somebody already has open: nothing
//! here decides how a document should be laid out, only how to say "this object now reads like
//! this".
//!
//! **The exclusion does not cover object-stream packing**: [`crate::serialize()`], in this crate,
//! generates ISO 32000-2 §7.5.7's object streams, and `CLAUDE.md`'s exclusion was redrawn on
//! 2026-09-03 (RFC 0002 section 11.1, ADR 0816). ADR 0989.
//!
//! # The two halves
//!
//! [`object`] writes one object in the syntax clause 7 defines for it. [`incremental_update`]
//! writes the section §7.5.6 describes: the new objects, a cross-reference section covering
//! them, and a trailer whose `/Prev` chains to what was there before.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use sha2::Digest as _;

use crate::file::{FileBytes, Standing};
use crate::object::{Dictionary, Name, Object, ObjectId};
use crate::xref_records::{Record, Records};

/// Why an incremental update could not be written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum UpdateError {
    /// The document's own cross-reference table was rebuilt by scanning.
    ///
    /// §7.5.6 makes an update a *chain*: the new section's `/Prev` names the offset of the one
    /// before it. A file whose table had to be reconstructed has no offset worth chaining to,
    /// and an update that pointed at a broken table would be as unusable as the table.
    #[error(
        "this file's cross-reference table was rebuilt by scanning, so an update has nothing to chain to"
    )]
    Recovered,
    /// The document is encrypted and its own key would not encrypt what is being written.
    ///
    /// §7.6.2 has every string and stream in an encrypted document encrypted with the
    /// document's key, so writing plaintext into one would produce a file whose new objects
    /// decrypt to nonsense. Every document this reader *opened* has that key, so the one
    /// remaining way here is a document opened without one — §7.6.6's file whose body needs
    /// no key and whose attachments do — asked to write an object that needs it.
    #[error("this file's own encryption cannot be applied to what this update writes (§7.6.2)")]
    Encryption,
    /// The document is encrypted under the standard security handler at revision 2, 3 or 4 and
    /// its trailer states no `/ID`, so its key was derived from an empty first identifier.
    ///
    /// §7.6.4.3.2 Algorithm 2 step (e) hashes the first element of the file identifier array, and
    /// the producer and this reader both hashed none. An update states the trailer's `/ID`, and of
    /// its strings ISO 32000-2 §7.5.5, Table 15, says:
    ///
    /// > Each PDF file identifier byte-string shall have a minimum length of 16 bytes.
    ///
    /// Any first identifier that long gives a key that opens nothing the file holds, and the only
    /// one that keeps the key is shorter than the table allows. No update is both openable and
    /// conforming, so the file is left as it is; [`fresh_copy`], a copy written whole with an
    /// identifier of its own and the key derived anew from it, is the save that is (ADRs 4172 and
    /// 4219, `doc/questions/A1223`).
    #[error(
        "this file's encryption key was derived from a file identifier the file does not state \
         (ISO 32000-2 §7.6.4.3.2, Algorithm 2 step e), so no update can state the /ID that \
         Table 15 requires and still be opened; the file is unchanged, and a whole copy \
         encrypted afresh is the save that can be made"
    )]
    UnstatedIdentifier,
    /// A replacement is a stream whose decryption failed, which the reader holds empty.
    ///
    /// §7.6.6: "PDF readers and security handlers shall treat any attempt to access a stream for
    /// which authorization has failed as an error." Writing it back would overwrite the
    /// producer's object with nothing; the whole-file writer refuses the same stream (ADR 3988).
    #[error(
        "object {} {} is a stream whose decryption failed, so its data cannot be written (§7.6.6)",
        object.number,
        object.generation
    )]
    UndecryptedStream {
        /// The replacement's object identifier.
        object: ObjectId,
    },
    /// The file does not end with the `startxref` §7.5.5 requires.
    #[error("this file states no startxref, so there is no cross-reference section to chain to")]
    NoStartxref,
    /// The trailer states no `/Root`, which §7.5.5 makes required.
    #[error("this file's trailer states no /Root")]
    NoRoot,
    /// The process cannot hold the whole file an update was asked for as. [`update_section`] is
    /// the update that holds none of it (ADR 10158).
    #[error("the file cannot be held whole to append to it: {0}")]
    CannotHold(crate::NoRoom),
    /// The file on disk gave fewer bytes than it had when it was opened: it has been cut short
    /// since, or could not be read.
    #[error(
        "the file on disk gave {read} of the {length} bytes it was opened with, so there is no \
         whole file to append to"
    )]
    CutShort {
        /// How many bytes it was opened with.
        length: usize,
        /// How many it gave.
        read: usize,
    },
    /// An offset the update would state does not fit the field its section gives it.
    ///
    /// §7.5.4's entry is "exactly 20 bytes" with "a 10-digit number" of offset, so a table cannot
    /// state one past 9 999 999 999. Writing a wider number would break the entry and a clipped
    /// one would name the wrong byte. A cross-reference stream takes as many bytes as the offset
    /// needs.
    #[error(
        "an object at offset {offset} cannot be stated in this update's cross-reference section"
    )]
    OffsetTooLarge {
        /// The offset, counted from the header, that does not fit.
        offset: u64,
    },
    /// The update changes trailer entries alone, and the file's newest section is a table.
    ///
    /// §7.5.4: "Following this line shall be one or more cross-reference subsections", so a
    /// table section that indexes no object is not one the clause describes, and restating an
    /// entry the update did not change would be writing what nobody asked for (ADR 4021).
    #[error(
        "an update of trailer entries alone cannot be written as a cross-reference table, which \
         has one or more subsections (§7.5.4)"
    )]
    TrailerOnly,
    /// A replacement or a trailer entry the caller supplied holds an infinity or a NaN, which
    /// §7.3.3 has no syntax for ([`object`], ADR 6925).
    #[error(transparent)]
    NonFinite(#[from] NonFinite),
}

/// Writes one object in the syntax of clause 7.
///
/// Not a formatter for a whole file: this is what an indirect object's body looks like, and
/// [`incremental_update`] is what puts `N G obj` … `endobj` around it.
///
/// # Errors
///
/// [`NonFinite`] where the value holds an infinity or a NaN at any depth (ADR 6925). An
/// `Object::Real` the parser built is finite — the lexer holds a literal past `f64`'s range at
/// `±f64::MAX` (ADR 3683) — so this is a value a caller computed, and §7.3.3 has no spelling for
/// it: writing any number in its place would state a value nobody stated. `out` then holds what
/// was written before the refused real, and the caller discards it.
pub fn object(value: &Object, out: &mut Vec<u8>) -> Result<(), NonFinite> {
    match value {
        Object::Null => out.extend_from_slice(b"null"),
        Object::Boolean(true) => out.extend_from_slice(b"true"),
        Object::Boolean(false) => out.extend_from_slice(b"false"),
        Object::Integer(value) => {
            let mut text = String::new();
            let _ = write!(text, "{value}");
            out.extend_from_slice(text.as_bytes());
        }
        Object::Real(value) => out.extend_from_slice(real_number(*value)?.as_bytes()),
        Object::String(bytes) => string(bytes, out),
        Object::Name(name) => write_name(name, out),
        Object::Array(items) => {
            out.push(b'[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(b' ');
                }
                object(item, out)?;
            }
            out.push(b']');
        }
        Object::Dictionary(dict) => dictionary(dict, out)?,
        Object::Stream(stream) => {
            // §7.3.8.2's `/Length` is the count of the bytes between the keywords, and this
            // writer is what puts them there, so it states the count of the bytes it writes —
            // for a stream nested in another value too, which `incremental_update` and
            // `serialize` do not reach as an object of their own (ADR 3690).
            let mut dict = stream.dict.clone();
            dict.insert(
                Name::new(&b"Length"[..]),
                Object::Integer(i64::try_from(stream.data.len()).unwrap_or(i64::MAX)),
            );
            dictionary(&dict, out)?;
            out.extend_from_slice(b"\nstream\n");
            out.extend_from_slice(&stream.data);
            out.extend_from_slice(b"\nendstream");
        }
        Object::Reference(id) => {
            let mut text = String::new();
            let _ = write!(text, "{} {} R", id.number, id.generation);
            out.extend_from_slice(text.as_bytes());
        }
    }
    Ok(())
}

/// What §7.6.3's ciphers add to one string or stream at most: the initialisation vector of the AES
/// ones, and a whole block of padding.
const CIPHER_ADDS: usize = 32;

/// How many bytes a save writes for `value`: [`object`]'s, with what an encrypted file's cipher
/// may add to each string and stream in it whether or not the file is encrypted.
///
/// For a caller that puts one value in many places and has to know what that comes to **before**
/// it does. The bytes of a string or a stream are shared by every place that holds them and are
/// written out in each, a string's twice over ([`object`] writes it in hexadecimal), so what a
/// value costs in memory says nothing of what it costs in a file (ADR 10226).
///
/// The count stops once it is past `most`, and is then only known to be more: what it costs is the
/// size of `value`, or `most`, and never the bytes of one long name for each place that names it.
#[must_use]
pub fn written_length(value: &Object, most: usize) -> usize {
    let mut length = 0;
    count(value, most, &mut length);
    length
}

/// Adds [`written_length`] of `value` to `length`, stopping past `most`.
fn count(value: &Object, most: usize, length: &mut usize) {
    if *length > most {
        return;
    }
    let mut add = |bytes: usize| *length = length.saturating_add(bytes);
    match value {
        Object::Null | Object::Boolean(true) => add(4),
        Object::Boolean(false) => add(5),
        Object::Integer(value) => add(value.to_string().len()),
        // not a repair: a real with no spelling is refused by [`object`], which writes nothing.
        Object::Real(value) => add(real_number(*value).map_or(0, |text| text.len())),
        Object::String(bytes) => {
            add(bytes
                .len()
                .saturating_add(CIPHER_ADDS)
                .saturating_mul(2)
                .saturating_add(2));
        }
        Object::Name(name) => count_name(name, most, length),
        Object::Array(items) => {
            add(items.len().saturating_add(2));
            for item in items.iter() {
                count(item, most, length);
            }
        }
        Object::Dictionary(dict) => count_dictionary(dict, most, length),
        Object::Stream(stream) => {
            // The keywords with their line ends, and a `/Length` of the writer's own.
            const AROUND: usize = b"\nstream\n\nendstream /Length ".len() + 20;
            add(stream
                .data
                .len()
                .saturating_add(CIPHER_ADDS)
                .saturating_add(AROUND));
            count_dictionary(&stream.dict, most, length);
        }
        Object::Reference(id) => {
            add(format!("{} {} R", id.number, id.generation).len());
        }
    }
}

/// [`count`] for a dictionary, or a stream's.
fn count_dictionary(dict: &Dictionary, most: usize, length: &mut usize) {
    *length = length.saturating_add(b"<< >>".len());
    for (key, value) in dict.iter() {
        *length = length.saturating_add(2);
        count_name(key, most, length);
        count(value, most, length);
    }
}

/// [`count`] for a name, which is read through only where its own bytes still fit.
fn count_name(name: &Name, most: usize, length: &mut usize) {
    let least = name.as_bytes().len().saturating_add(1);
    if length.saturating_add(least) > most {
        *length = length.saturating_add(least);
        return;
    }
    *length = length
        .saturating_add(name.escaped().len())
        .saturating_add(1);
}

/// §7.3.7's dictionary: `<<` key value … `>>`.
fn dictionary(dict: &Dictionary, out: &mut Vec<u8>) -> Result<(), NonFinite> {
    out.extend_from_slice(b"<<");
    for (key, value) in dict.iter() {
        out.push(b' ');
        write_name(key, out);
        out.push(b' ');
        object(value, out)?;
    }
    out.extend_from_slice(b" >>");
    Ok(())
}

/// §7.3.5's name: the SOLIDUS the clause requires, and [`Name::escaped`] for the rest.
///
/// > When writing a name in a PDF file, a SOLIDUS (2Fh) (/) shall be used to introduce a name.
///
/// The escaping itself is [`Name::escaped`] and is not spelled here. It used to be, and the cost
/// of that was §7.3.5 being implemented in one direction only: `pdf_model::variable_text` writes
/// a font name into a content stream, could not reach this function, and wrote the name raw
/// (ADR 0453).
fn write_name(name: &Name, out: &mut Vec<u8>) {
    out.push(b'/');
    out.extend_from_slice(name.escaped().as_bytes());
}

/// §7.3.4.3's hexadecimal string, which needs no escaping rules at all.
///
/// The literal form of §7.3.4.2 is shorter for text and needs three characters escaped, a
/// balanced-parenthesis rule, and a decision about what to do with a byte that is not printable.
/// The hexadecimal form is twice the length and has none of that, and what this writes are form
/// field values: a person's name, not a page of content.
fn string(bytes: &[u8], out: &mut Vec<u8>) {
    out.push(b'<');
    for byte in bytes {
        let _ = write!(HexSink(out), "{byte:02X}");
    }
    out.push(b'>');
}

/// A `fmt::Write` that appends to a byte vector, for the one place a byte is formatted as hex.
struct HexSink<'a>(&'a mut Vec<u8>);

impl std::fmt::Write for HexSink<'_> {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        self.0.extend_from_slice(text.as_bytes());
        Ok(())
    }
}

/// A real value §7.3.3 has no syntax for: an infinity or a NaN.
///
/// §7.3.3 writes a real as "one or more decimal digits optionally preceded by a sign and
/// containing a period", which no infinity and no NaN can be; written as Rust prints them, `inf`
/// and `NaN` would be read back as names or as nothing. A writer that meets one has a value its
/// own arithmetic produced, and says so rather than writing a number nobody stated (ADR 3686).
#[derive(Debug, Clone, Copy, thiserror::Error)]
#[error("§7.3.3 has no syntax for the real value {value}")]
pub struct NonFinite {
    /// The value, as the writer held it.
    pub value: f64,
}

/// Two refusals are equal when they refused the same bits, so that a refusal of a NaN equals
/// itself and an error holding one can still be `Eq` ([`UpdateError`]); IEEE 754's comparison,
/// under which no NaN equals anything, answers a question about numbers, not about refusals.
impl PartialEq for NonFinite {
    fn eq(&self, other: &Self) -> bool {
        self.value.to_bits() == other.value.to_bits()
    }
}

impl Eq for NonFinite {}

/// §7.3.3's real number for an operand or an entry this program builds, written so that it reads
/// back as itself — the one formatter every writer of a number it computed goes through.
///
/// It is also what [`object`] writes for an `Object::Real`.
///
/// Two rules, and both are the clause's:
///
/// > A PDF writer shall not use the PostScript language syntax for numbers with non-decimal
/// > radices (such as 16#FFFE) or in exponential format (such as 6.02E23).
///
/// which rules out `{:e}`; and "\[w]herever a real number is expected, an integer may be used
/// instead", which is why an integral value is written without a fractional part — that is what
/// every producer does and what the type in a dictionary usually is.
///
/// **The fractional case does not write six decimal places, because six is not enough.** Annex C's
/// Table C.1 says that "\[m]odern computers often represent and process real numbers using IEEE
/// Standard for Floating-Point Arithmetic (IEEE 754) single or double precision", and this reader
/// parses one into an `f64`; rounding it to six places on the way out changes the number. A form
/// field's `/Rect` survives the rounding, but a serializer rewrites every dictionary of every
/// object it carries, and a Type 3 font's `/FontMatrix`, a shading's `/Coords` and a function's
/// `/C0` do not. **Seven corpus documents draw differently after `split` under six places** (ADR
/// 0818), all of them off by one antialiasing level on a glyph's edge, which is what six places
/// does to `0.0009765625`.
///
/// What is written instead is the **shortest decimal that reads back as the same double**,
/// which is what Rust's `Display` for `f64` produces and which never uses an exponent — so the
/// clause's prohibition is met by the same formatting that fixes the precision.
///
/// # Errors
///
/// [`NonFinite`] for an infinity or a NaN.
pub fn real_number(value: f64) -> Result<String, NonFinite> {
    if !value.is_finite() {
        return Err(NonFinite { value });
    }
    if value.fract() == 0.0 && value.abs() < 1e15 {
        let mut text = String::new();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "guarded by the fract() and magnitude test immediately above"
        )]
        let integral = value as i64;
        let _ = write!(text, "{integral}");
        // Past 32 bits the period is what tells the real §7.3.3 admits from an integer that many a reader,
        // and ISO 19005-2 section 6.1.13, does not.
        if value.abs() > f64::from(i32::MAX) {
            text.push('.');
        }
        return Ok(text);
    }
    let mut text = format!("{value}");
    if value.fract() == 0.0 {
        text.push('.');
    }
    Ok(text)
}

/// [`real_number`] for a value this program holds as an `f32`: the shortest decimal that reads
/// back as the same `f32`, so that an operand computed in single precision is not written with
/// the seventeen digits its widening to `f64` would show.
///
/// # Errors
///
/// [`NonFinite`] for an infinity or a NaN.
pub fn real_number_f32(value: f32) -> Result<String, NonFinite> {
    if !value.is_finite() {
        return Err(NonFinite {
            value: f64::from(value),
        });
    }
    // `f32`'s `Display` writes an integral value without a fraction and never writes an
    // exponent, which is §7.3.3's syntax as it stands.
    Ok(format!("{value}"))
}

/// Appends ISO 32000-2 §7.5.6's incremental update to a document's own bytes.
///
/// `replacements` are the objects that now read differently. Each is written as an indirect
/// object under the identifier the caller gives it — number and generation both, since the
/// cross-reference table records no generation for an object in use — followed by a
/// cross-reference section covering exactly those objects and a trailer chaining to what was
/// there.
///
/// The result is the **whole file**: the original bytes, unchanged, with the update after them.
/// That is what §7.5.6 describes and it is what makes this safe — the producer's bytes are still
/// there, and a reader that cannot make sense of the update can still read the file that was
/// signed or archived.
///
/// # The cross-reference section's form
///
/// The same kind as the section the update chains to — the newest one, which `startxref` names
/// ([`crate::XrefTable::newest_section_is_classic`]). A document whose newest section is §7.5.8's
/// cross-reference *stream* gets one of those, and one whose newest section is §7.5.4's table
/// gets a table, a hybrid-reference file's included; the merged trailer's `/Type` does not
/// decide it, because an older stream section supplies that key under a newer table. Nothing in the standard
/// requires them to match — a PDF 1.5 reader handles both — but a file whose sections are all one
/// kind is a file whose next reader has one thing to do, and the cost is forty lines.
///
/// # An encrypted document
///
/// `replacements` are always plaintext, whatever the file is: §7.6.2's ciphers are applied here,
/// per object, through the same code that removed them on the way in. Two things stay in the
/// clear and both are the standard's own instruction rather than an omission — §7.5.8.2's "the
/// cross-reference stream shall not be encrypted and strings appearing in the cross-reference
/// stream dictionary shall not be encrypted", and Table 15's `/ID`, whose strings "shall be
/// direct objects and shall be unencrypted" because they are an input to the key that would
/// otherwise decrypt them. Both are built below rather than passed through the encryptor, so
/// neither is a rule this function has to remember.
///
/// # A document that stands with a supplement
///
/// The objects of [`crate::Document::supplement`] are an update not yet written, so they are written
/// here with `replacements` over them: a caller is not asked to remember them, and one freed is
/// written by nobody (ADR 10082).
///
/// # Errors
///
/// [`UpdateError`], which names the updates this refuses: of a file whose table was rebuilt by
/// scanning, one whose encryption cannot be applied to what is written, one with no `startxref`,
/// one whose trailer has no `/Root`, one on disk the process cannot hold whole or that has been
/// cut short since it was opened, and one so large
/// that an offset the update states does not fit its section's field; and an update of trailer
/// entries alone to a file whose newest section is a table.
///
/// # An update of nothing
///
/// With no replacement, nothing freed and no trailer entry, the file is returned as it is once
/// the refusals about the file itself have passed: an `xref` line with no subsection under it is
/// not a section §7.5.4 describes (ADR 4021).
///
/// # Where offsets count from
///
/// ISO 32000-2 §7.5.2: "byte offsets shall be calculated from the PERCENT SIGN (25h)" of the
/// `%PDF-` header, and NOTE 1 allows bytes before it. Every offset this writes — each new
/// object's entry and the new `startxref` — is counted from the header the reader counted the
/// file's own offsets from ([`crate::Document::offset_origin`]), so the update reads back through
/// its own section however many bytes stand in front of the file (ADR 3249).
pub fn incremental_update(
    document: &crate::Document,
    replacements: &BTreeMap<ObjectId, Object>,
) -> Result<Vec<u8>, UpdateError> {
    incremental_update_freeing(document, replacements, &[])
}

/// [`incremental_update`], with objects the update deletes marked free.
///
/// §7.5.6 is a `shall` about what happens to a deleted object — "\[d]eleted objects shall be left
/// unchanged in the PDF file, but shall be marked as deleted by means of their cross-reference
/// entries" — and §7.5.4 says how an entry is marked when its object is deleted:
///
/// > When an indirect object is deleted, its cross-reference entry shall be marked free and it
/// > shall be added to the linked list of free entries.
///
/// So the update restates object 0, the list's head, and each freed entry joins the list under
/// its generation incremented by 1 (ADR 4633). Errata Collection 3's Issue #147 makes a
/// subsection's first object number non-negative, which is what lets an update restate object 0.
/// Each freed id must not also be in `replacements`; the caller decides which an object is.
///
/// # Errors
///
/// [`incremental_update`]'s.
pub fn incremental_update_freeing(
    document: &crate::Document,
    replacements: &BTreeMap<ObjectId, Object>,
    freed: &[ObjectId],
) -> Result<Vec<u8>, UpdateError> {
    incremental_update_extending(document, replacements, freed, &Dictionary::new())
}

/// [`incremental_update_freeing`], with entries the update's own trailer states.
///
/// The one thing an update cannot express without this: a trailer entry the document did not
/// have. `carry_forward` repeats `/Encrypt` and `/Info` where the file already states them,
/// because §7.5.5 makes them properties of the file and a reader stops at the newest section —
/// but a document that states **no** `/Info` and is being given one has nowhere to say so, and
/// §7.5.5's Table 15 makes that entry the trailer's:
///
/// > ( Optional; shall be an indirect reference ) The PDF file's information dictionary.
///
/// So `additions` are written into the section's own trailer dictionary — or, for a file whose
/// last section is §7.5.8's cross-reference stream, into that stream's dictionary, which Table 17
/// says "may contain the entries in Table 15 ... in addition to the entries in Table 18".
///
/// **Five keys are this function's and not the caller's**: `/Size`, `/Root`, `/Prev` and `/ID`
/// are computed from the update being written, and a cross-reference stream's `/Type`, `/W`,
/// `/Index` and `/Length` describe the bytes this writes. An addition naming one of those is
/// overwritten rather than obeyed, because a trailer that disagreed with the section under it
/// would be a file this writer could not read back.
///
/// # Errors
///
/// [`incremental_update`]'s.
pub fn incremental_update_extending(
    document: &crate::Document,
    replacements: &BTreeMap<ObjectId, Object>,
    freed: &[ObjectId],
    additions: &Dictionary,
) -> Result<Vec<u8>, UpdateError> {
    let length = document.bytes().len();
    let mut whole = Vec::new();
    // Asked for at once and before a byte is read, so that a file this process cannot hold is a
    // refusal by name and not an abort (ADR 0809).
    whole.try_reserve_exact(length).map_err(|_| {
        UpdateError::CannotHold(crate::NoRoom {
            // not a repair: a length of this reader's own, widened to the width the notice states.
            length: u64::try_from(length).unwrap_or(u64::MAX),
        })
    })?;
    let section = section_after(document, replacements, freed, additions, |window| {
        whole.extend_from_slice(window);
    })?;
    // Its own length and no more, since growing a vector by itself doubles it.
    whole.try_reserve_exact(section.len()).map_err(|_| {
        UpdateError::CannotHold(crate::NoRoom {
            // not a repair: as above.
            length: u64::try_from(length.saturating_add(section.len())).unwrap_or(u64::MAX),
        })
    })?;
    whole.extend_from_slice(&section);
    Ok(whole)
}

/// What a §7.5.6 update is appended to: a file's every byte, as its writer read them.
///
/// The one who holds the file copies it ([`Self::copy`]) rather than being handed it back, and
/// these two facts are what tells that the bytes copied are the ones the update was written over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prefix {
    /// How many bytes, which is the whole file's length.
    pub length: usize,
    /// Their SHA-256.
    pub digest: [u8; 32],
}

/// A §7.5.6 update as the bytes it appends, with what it is appended to ([`update_section`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Appended {
    /// The file the section follows.
    pub prefix: Prefix,
    /// The appended bytes: the new objects, their cross-reference section and its trailer, after a
    /// line break where the file ends with none. Empty for an update of nothing.
    pub section: Vec<u8>,
}

impl Appended {
    /// The update `whole` holds after its own first `length` bytes, for a caller that had to build
    /// the file to go on writing it. A `length` past its end is its end, and the section is empty.
    #[must_use]
    pub fn of(mut whole: Vec<u8>, length: usize) -> Self {
        let section = whole.split_off(length.min(whole.len()));
        Self {
            prefix: Prefix {
                length: whole.len(),
                digest: sha2::Sha256::digest(&whole).into(),
            },
            section,
        }
    }
}

/// Why a file was not copied under an update ([`Prefix::copy`]).
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CopyError {
    /// The file is no longer the one the document was opened from.
    #[error(
        "the document's file has changed on disk since it was opened ({how}), and §7.5.6 makes an \
         update \"appended to the end of the file, leaving its original contents intact\"",
        how = match standing {
            Standing::Longer => "it is longer",
            Standing::Shorter => "it is shorter",
            Standing::Rewritten => "it has been written to",
            Standing::AsOpened | Standing::Unknown => "nothing tells whether it is the same",
        }
    )]
    Changed {
        /// What the file system says of it.
        standing: Standing,
    },
    /// The file does not hold the bytes the update was written over.
    #[error(
        "the document's file does not hold the bytes the update was written over, and §7.5.6 makes \
         an update \"appended to the end of the file, leaving its original contents intact\""
    )]
    Differs,
    /// The file system refused.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl Prefix {
    /// Copies `original` to `out`, where the update's section is to follow, refusing a file that is
    /// not the one the update was written over (ADR 10158).
    ///
    /// Three questions, and each catches what the others cannot. The length, which has to be the
    /// whole file's. The file system's word that nothing has written to the file since it was
    /// opened ([`FileBytes::standing`]), asked before the first byte is copied and again after the
    /// last. And the digest of the very bytes copied, against that of the bytes the writer read.
    ///
    /// On an error what `out` was given is not a file, and the caller discards it.
    ///
    /// # Errors
    ///
    /// [`CopyError`].
    pub fn copy(
        &self,
        original: &FileBytes,
        out: &mut impl std::io::Write,
    ) -> Result<(), CopyError> {
        self.stands_in(original)?;
        let mut digest = sha2::Sha256::new();
        let copied = original.in_windows(|window| {
            digest.update(window);
            out.write_all(window)
        })?;
        if copied != self.length || <[u8; 32]>::from(digest.finalize()) != self.digest {
            return Err(CopyError::Differs);
        }
        self.stands_in(original)
    }

    /// The two of [`Self::copy`]'s questions that read no byte of the file, for a caller that would
    /// rather be refused before it creates anything.
    ///
    /// # Errors
    ///
    /// [`CopyError`].
    pub fn stands_in(&self, original: &FileBytes) -> Result<(), CopyError> {
        if original.len() != self.length {
            return Err(CopyError::Differs);
        }
        match original.standing()? {
            Standing::AsOpened => Ok(()),
            standing => Err(CopyError::Changed { standing }),
        }
    }
}

/// [`incremental_update_extending`]'s update as the section alone, for a caller whose host holds
/// the file and copies it there: nothing of the file is held here but one window at a time
/// (ADR 10158).
///
/// The file is still read once from end to end, because §14.4's second identifier is this writer's
/// digest of the bytes it appends to, and [`Prefix::digest`] is taken over the same reading.
///
/// # Errors
///
/// [`incremental_update`]'s, but for [`UpdateError::CannotHold`].
pub fn update_section(
    document: &crate::Document,
    replacements: &BTreeMap<ObjectId, Object>,
    freed: &[ObjectId],
    additions: &Dictionary,
) -> Result<Appended, UpdateError> {
    let mut digest = sha2::Sha256::new();
    let section = section_after(document, replacements, freed, additions, |window| {
        digest.update(window);
    })?;
    Ok(Appended {
        prefix: Prefix {
            length: document.bytes().len(),
            digest: digest.finalize().into(),
        },
        section,
    })
}

/// The bytes an update appends, and where in the file they will stand.
struct Appending {
    /// The length of what they follow.
    after: usize,
    /// The bytes.
    section: Vec<u8>,
    /// The digest of the file they follow, before any of them.
    before: md5::Md5,
}

impl Appending {
    /// The offset of the next byte, counted from the header at `origin` (§7.5.2).
    fn at(&self, origin: usize) -> usize {
        self.after
            .saturating_add(self.section.len())
            .saturating_sub(origin)
    }

    /// The digest of the file and what has been appended to it.
    fn digest(&self) -> Vec<u8> {
        let mut digest = self.before.clone();
        digest.update(&self.section);
        digest.finalize().to_vec()
    }
}

/// The section §7.5.6 appends to `document`'s file, which `original` is shown in order, once and
/// whole, before the section is written.
///
/// # Errors
///
/// [`incremental_update`]'s, but for [`UpdateError::CannotHold`].
fn section_after(
    document: &crate::Document,
    replacements: &BTreeMap<ObjectId, Object>,
    freed: &[ObjectId],
    additions: &Dictionary,
    mut original: impl FnMut(&[u8]),
) -> Result<Vec<u8>, UpdateError> {
    if document.was_recovered() {
        return Err(UpdateError::Recovered);
    }
    // The reader's own search, so that the section the update chains to is the one the document
    // was opened by, wherever in the file its `startxref` is (ADR 10035).
    let (previous, _) =
        crate::xref::find_startxref(document.bytes()).ok_or(UpdateError::NoStartxref)?;
    let root = document
        .trailer()
        .get("Root")
        .cloned()
        .ok_or(UpdateError::NoRoot)?;
    // §7.5.4: a section's `xref` line is followed by "one or more cross-reference subsections",
    // so an update of nothing is no section at all and the file is returned as it is (ADR 4021).
    // After the refusals above, which are about the file and hold whatever the update holds.
    let supplied = with_supplement(document, replacements, freed);
    let replacements = supplied.as_ref().unwrap_or(replacements);
    let nothing = replacements.is_empty() && freed.is_empty() && additions.is_empty();
    // §7.6.4.3.2 Algorithm 2 step (e) keyed this file on an identifier it does not state, and the
    // `/ID` this update writes would key it on another (ADR 4172, `doc/questions/A1223`).
    if !nothing && document.key_hashed_no_identifier() {
        return Err(UpdateError::UnstatedIdentifier);
    }
    let mut before = md5::Md5::new();
    let mut last = None;
    let length = document.bytes().len();
    let Ok(read) = document.bytes().in_windows(|window| {
        original(window);
        if !nothing {
            before.update(window);
        }
        last = window.last().copied().or(last);
        Ok::<(), std::convert::Infallible>(())
    });
    if read != length {
        return Err(UpdateError::CutShort { length, read });
    }
    if nothing {
        return Ok(Vec::new());
    }

    // §7.5.2's origin: what the reader counted this file's offsets from is what the update's
    // offsets are counted from.
    let origin = document.offset_origin();
    let mut out = Appending {
        after: length,
        section: Vec::new(),
        before,
    };
    // §7.5.6's own requirement on what precedes an update: the file it appends to ends with
    // `%%EOF`, and a file that does not end with a line break would run the first new object
    // into it.
    if !matches!(last, Some(b'\n' | b'\r')) {
        out.section.push(b'\n');
    }

    let metadata = written_metadata(document, replacements, additions);
    let mut offsets: Vec<(ObjectId, usize)> = Vec::new();
    for (id, value) in replacements {
        // §7.6.6: a stream whose decryption failed is held empty, and writing it back would
        // replace the producer's object with nothing (ADR 3988).
        if let Object::Stream(stream) = value
            && stream.decryption_failed
        {
            return Err(UpdateError::UndecryptedStream { object: *id });
        }
        // §7.6.2 on the way out. The caller hands over plaintext — what the person typed,
        // in the object it belongs to — because that is the only form the rest of this tree
        // ever holds; an encrypted document turns it back into what its own key expects
        // here, at the one point where the object's identity is known and §7.6.3.2 step (a)
        // needs it. A document with no `/Encrypt` gets the value back unchanged.
        let value = document
            .encrypt_for_update(*id, value, metadata)
            .ok_or(UpdateError::Encryption)?;
        let value = with_written_length(value);
        offsets.push((*id, out.at(origin)));
        let mut header = String::new();
        let _ = writeln!(header, "{} {} obj", id.number, id.generation);
        out.section.extend_from_slice(header.as_bytes());
        object(&value, &mut out.section)?;
        out.section.extend_from_slice(b"\nendobj\n");
    }

    let highest = offsets
        .iter()
        .map(|(id, _)| id.number)
        .chain(freed.iter().map(|id| id.number))
        .max()
        .unwrap_or_default();
    let size = u64::from(highest)
        .saturating_add(1)
        .max(size_of_document(document));

    // The section `startxref` names decides the form; see the function's doc.
    let stream_form = document.xref().newest_section_is_classic() == Some(false);
    // One list of entries, in object-number order, free ones marked: what both forms of
    // section are written from.
    let mut entries: Vec<Entry> = offsets
        .iter()
        .map(|(id, offset)| Entry {
            number: id.number,
            generation: id.generation,
            state: State::InUse { offset: *offset },
        })
        .chain(free_list_entries(document, freed))
        .collect();
    entries.sort_unstable_by_key(|entry| entry.number);

    let section = Section {
        entries: &entries,
        size,
        previous,
        origin,
        root: &root,
    };
    if stream_form {
        cross_reference_stream(&mut out, &section, document, additions)?;
    } else {
        // A cross-reference stream always lists its own entry; a table of trailer entries alone
        // would have no subsection to follow its `xref` line (§7.5.4, ADR 4021).
        if entries.is_empty() {
            return Err(UpdateError::TrailerOnly);
        }
        cross_reference_table(&mut out, &section, document, additions)?;
    }
    Ok(out.section)
}

/// Why a whole copy of an edited document could not be written ([`fresh_copy`]).
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum FreshCopyError {
    /// The trailer states no `/Root`, which §7.5.5 makes required.
    #[error("this file's trailer states no /Root")]
    NoRoot,
    /// The document's security handler cannot be carried into the copy: it was opened without a
    /// key (§7.6.6's `EFOpen`), or a public-key crypt filter holds a key of its own (Table 27).
    #[error(
        "this file's security handler cannot be carried into a copy: it was opened without a key, \
         or one of its crypt filters holds a key of its own (ISO 32000-2 §7.6.6, Table 27)"
    )]
    Handler,
    /// The encryption dictionary could not be made direct for the copy within its bounds: the
    /// copy states it whole, every value direct, and a dictionary that cannot be is not written
    /// cut short (ADR 8413).
    #[error("this file's encryption dictionary cannot be carried into a copy: {0}")]
    EncryptionDictionary(#[from] Unexpanded),
    /// The randomness source refused the copy's first file identifier.
    #[error("the copy's file identifier could not be drawn, because the randomness source refused")]
    Entropy,
    /// The copy would not hold what it was asked to: nothing the copy's catalog or information
    /// dictionary leads to names these objects, each an object an edit replaces or one the caller
    /// said the copy is to hold (ADR 10327).
    #[error("the copy would be written without {}, which nothing in it leads to", named(.objects))]
    Unreached {
        /// The objects, in the source's numbering and in order.
        objects: Vec<ObjectId>,
    },
    /// The copy's object table could not take an object.
    #[error("the copy could not be assembled: {0}")]
    Assembly(#[from] crate::AssemblyError),
    /// The whole-file writer refused the copy.
    #[error("the copy could not be written: {0}")]
    Serialize(#[from] crate::SerializeError),
}

/// `objects` as a sentence names them.
fn named(objects: &[ObjectId]) -> String {
    let each: Vec<String> = objects
        .iter()
        .map(|id| format!("object {} {}", id.number, id.generation))
        .collect();
    each.join(", ")
}

/// Why [`fresh_copy`] could not make the encryption dictionary direct for the copy (ADR 8413).
///
/// Each is a file the parser admits and opens: nothing at open reads a key Tables 20, 21 and 27
/// do not name, so what such a key holds is met only here.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Unexpanded {
    /// A value names an object whose own value names it again (ISO 32000-2 §7.3.10).
    #[error("object {} {} names itself through its own value", object.number, object.generation)]
    Cycle {
        /// The object named a second time on the way down.
        object: ObjectId,
    },
    /// The dictionary nests deeper than a copy follows it.
    #[error("it nests deeper than {bound} levels")]
    Deeper {
        /// The levels followed.
        bound: usize,
    },
    /// Made direct, the dictionary holds more values than a copy writes.
    #[error("made direct it holds more than {bound} values")]
    Larger {
        /// The values written before the refusal.
        bound: usize,
    },
}

/// How [`fresh_copy`] encrypts the copy: the source's own handler carried, or revision 6 afresh
/// under passwords the person saving chose (ADR 4331, the owner's `doc/questions/A1635`).
#[derive(Clone, Copy)]
pub enum CopyEncryption<'a> {
    /// The source's own handler, keyed anew for the copy's identifier (ADR 4219): the copy opens
    /// with the passwords the source opened with, under the source's cipher
    /// ([`crate::Document::handler_cipher`]). An unencrypted source's copy stays unencrypted.
    Carried,
    /// §7.6.4's standard security handler at `/V` 5 and `/R` 6 with `AESV3`, written as
    /// [`crate::serialize::serialize_encrypted`] writes it (ADR 1161): Algorithms 8, 9 and 10
    /// over these passwords, whichever handler the source had or none.
    Revision6(crate::Protection<'a>),
    /// §7.6.5's public-key handler at `/V` 5 with `AESV3`, written as
    /// [`crate::serialize::serialize_for_recipients`] writes it: the copy opens for the people of
    /// these lists, whichever handler the source had or none (ADR 11543).
    Recipients(&'a crate::serialize::Recipients),
    /// No encryption, whatever the source had: the copy opens for anybody (ADR 11370).
    Removed,
}

impl std::fmt::Debug for CopyEncryption<'_> {
    /// The passwords are left out: a save is traced, and a trace is a file (ADR 0545).
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Carried => "Carried",
            Self::Revision6(_) => "Revision6",
            Self::Recipients(_) => "Recipients",
            Self::Removed => "Removed",
        })
    }
}

/// A whole copy of an edited document, as [`fresh_copy`] wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreshCopy {
    /// The file.
    pub bytes: Vec<u8>,
    /// What the whole-file writer counted while writing it.
    pub written: crate::Written,
    /// The signatures the copy does not state, because each was computed over the source's bytes
    /// and covers none of the copy's (§12.8.1, ADR 4236): every signed field crosses without its
    /// `/V` and the catalog without `/Perms`. [`crate::serialize::Unsigning::leaves_signatures`]
    /// says where one could not be removed.
    pub unsigning: crate::serialize::Unsigning,
}

/// The document and its edits written whole: the copy §7.5.6's update cannot be (ADR 4219).
///
/// Takes what [`incremental_update_extending`] takes — `replacements` and new objects in the
/// source's numbering, `freed` objects, `additions` to the trailer — and writes the object
/// closure of the catalog and of the information dictionary, each edit standing in for the object
/// it replaces ([`crate::serialize::copy_closure_with`]). A freed object is written by no one,
/// and a reference to it is §7.3.10's null. A `/Root` in `additions` is the copy's catalog in
/// place of the one the source's trailer names.
///
/// **Nothing asked for is left out in silence** (ADR 10327). A copy holds what its catalog leads
/// to, and an update holds every object it is given, so the same edits can be in one and not in
/// the other. An object `replacements` states in place of one the source defines, and every object
/// in `held`, is in the copy or the copy is [`FreshCopyError::Unreached`]. A *new* object nothing
/// refers to is left out without a word unless `held` names it: an edit made over an earlier one
/// leaves such objects behind.
///
/// **Under [`CopyEncryption::Carried`] an encrypted document stays encrypted, under its own
/// handler**, and the copy states a new
/// `/ID`: its first string is the source's where the source states one of Table 15's sixteen
/// bytes, and sixteen bytes `entropy` draws where it does not — the file ADR 4172 refuses to
/// update. Algorithm 2 step (e) then derives the file encryption key anew from that identifier
/// at revisions 2, 3 and 4, and Algorithm 5 the `/U` that checks it; Algorithm 3's `/O` reads no
/// identifier and is kept, so both passwords open the copy. Revisions 5 and 6 and the public-key
/// handler read no identifier and keep their key. Every string and stream is encrypted under the
/// object number it is written at, the vectors from `entropy`.
///
/// **Under [`CopyEncryption::Revision6`] the copy is encrypted afresh** at §7.6.4's revision 6
/// with the passwords given, the file encryption key, salts and vectors drawn from `entropy`
/// (ADR 4331). Nothing of the source's handler crosses: a stream's §7.4.10 `/Crypt` stage, which
/// names one of the source's crypt filters, is dropped and the stream takes the copy's `/StmF`
/// ([`crate::serialize::carried_stream_dictionary`]). **Under [`CopyEncryption::Recipients`]** the
/// same holds of §7.6.5's handler: its key and its lists are the ones given, and nothing of the
/// source's crosses.
///
/// Every producer stream crosses as the bytes the source holds after decryption, still encoded by
/// whatever filter its producer chose, and a §7.4.10 `/Crypt` stage that names one of the source's
/// crypt filters still names it under [`CopyEncryption::Carried`]: the copy's `/CF` is the
/// source's, and the stream is encrypted under that filter again, or left in the clear under
/// `Identity` (ADR 4235).
///
/// **A signed document's copy states no signature** ([`crate::serialize::Unsigning`], ADR 4236):
/// §12.8.1's byte range cannot cover a file written whole, so every signed field crosses without
/// its `/V`, the catalog without `/Perms`, and Table 225's bit 2 is cleared where none is left.
/// [`FreshCopy::unsigning`] says what went.
///
/// # Errors
///
/// [`FreshCopyError`].
pub fn fresh_copy(
    document: &crate::Document,
    replacements: &BTreeMap<ObjectId, Object>,
    freed: &[ObjectId],
    held: &[ObjectId],
    additions: &Dictionary,
    encryption: CopyEncryption<'_>,
    entropy: &mut dyn crate::Entropy,
) -> Result<FreshCopy, FreshCopyError> {
    let options = crate::serialize::Options::new(crate::serialize::Form::of(document));
    let edited = Edited {
        replacements,
        freed,
        held,
        additions,
    };
    copy_of(document, &edited, options, encryption, entropy)
}

/// `document` as it stands, supplement and all ([`crate::Document::supplemented`]), written whole
/// by `options`: [`fresh_copy`] for a caller whose changes are in the document it hands over and
/// who chooses how the file is packed (ADR 11329).
///
/// The copy is one file with one end, and it holds what its catalog and its information
/// dictionary lead to and nothing else. `additions` are entries of the trailer in place of the
/// document's, as [`fresh_copy`] takes them.
///
/// # Errors
///
/// [`FreshCopyError`].
pub fn standing_copy(
    document: &crate::Document,
    additions: &Dictionary,
    options: crate::serialize::Options,
    encryption: CopyEncryption<'_>,
    entropy: &mut dyn crate::Entropy,
) -> Result<FreshCopy, FreshCopyError> {
    let edited = Edited {
        replacements: &BTreeMap::new(),
        freed: &[],
        held: &[],
        additions,
    };
    copy_of(document, &edited, options, encryption, entropy)
}

/// What a copy holds beside the document it is of: [`fresh_copy`]'s arguments.
struct Edited<'a> {
    /// The objects that stand in place of the document's, and the new ones.
    replacements: &'a BTreeMap<ObjectId, Object>,
    /// The objects no longer in it.
    freed: &'a [ObjectId],
    /// The objects the copy has to hold.
    held: &'a [ObjectId],
    /// What the trailer states beside the document's.
    additions: &'a Dictionary,
}

/// The one writer of a whole copy.
fn copy_of(
    document: &crate::Document,
    edited: &Edited<'_>,
    options: crate::serialize::Options,
    encryption: CopyEncryption<'_>,
    entropy: &mut dyn crate::Entropy,
) -> Result<FreshCopy, FreshCopyError> {
    use crate::serialize::{Assembly, Protected, Unsigning, copy_closure_with, place_edits};

    let Edited {
        replacements,
        freed,
        held,
        additions,
    } = *edited;
    let root = additions
        .get("Root")
        .or_else(|| document.trailer().get("Root"))
        .and_then(Object::as_reference)
        .ok_or(FreshCopyError::NoRoot)?;
    let mut edits = replacements.clone();
    for id in freed {
        edits.insert(*id, Object::Null);
    }
    // §12.8.1: no signature covers a file written whole, so the copy states none (ADR 4236).
    // Read through the edits, so that a reader's edit to the catalog or a field is kept under
    // the removal.
    let unsigning = Unsigning::of_edited(document, &edits);
    let unsigned = unsigning.unsigned_objects(document, root, &edits);
    let detached = unsigning.detached(document, root, &edits);
    edits.extend(unsigned);

    let mut assembly = Assembly::new(vec![document]);
    if matches!(encryption, CopyEncryption::Carried) {
        // The copy's encryption dictionary is the source's, so every crypt filter a stream names
        // is defined there under the same name (ADR 4235).
        assembly.carry_crypt_filters_of(0);
    }
    let catalog = copy_closure_with(&mut assembly, document, root, true, None, &edits)?;
    assembly.set_root(catalog);
    // §14.3.3's information dictionary is the trailer's second root, which nothing in the
    // catalog reaches; the update's own trailer may name one the source did not have.
    let info = additions
        .get("Info")
        .or_else(|| document.trailer().get("Info"))
        .cloned();
    match info {
        Some(Object::Reference(id)) => {
            let placed = copy_closure_with(&mut assembly, document, id, true, None, &edits)?;
            assembly.set_info(Some(placed));
        }
        // Table 15 makes `/Info` an indirect reference; one stated directly is given its own
        // number here, which is what the entry asks for.
        Some(Object::Dictionary(dict)) => {
            let value = Object::Dictionary(dict);
            crate::serialize::copy_references_of(&mut assembly, document, &value, &edits)?;
            let restated = crate::serialize::in_output_numbering(&assembly, &value, 0);
            let placed = assembly.add(restated)?;
            assembly.set_info(Some(placed));
        }
        _ => {}
    }
    // A freed object, and one replaced by null, is written by no one, and what the unsigning
    // detached is left out on purpose.
    let written = replacements.keys().filter(|id| {
        edits.get(*id) != Some(&Object::Null)
            && document.get(**id) != Object::Null
            && !detached.contains(id)
    });
    nothing_left_out(&assembly, written.chain(held))?;
    place_edits(&mut assembly, &edits)?;

    let first = match crate::serialize::permanent_identifier(document) {
        Some(stated) if stated.len() >= 16 => stated,
        _ => {
            let mut drawn = vec![0u8; 16];
            if !entropy.fill(&mut drawn) {
                return Err(FreshCopyError::Entropy);
            }
            drawn
        }
    };
    assembly.set_permanent_identifier(Some(first.clone()));

    let version = document
        .version()
        .unwrap_or(crate::Version { major: 1, minor: 7 });
    let mut handler = match encryption {
        CopyEncryption::Revision6(protection) => Some(Protected::new(&protection, entropy)?),
        CopyEncryption::Recipients(recipients) => {
            Some(Protected::for_recipients(recipients, entropy))
        }
        CopyEncryption::Carried if document.is_encrypted() => {
            let (encryption, dictionary) = document
                .fresh_handler(&first)?
                .ok_or(FreshCopyError::Handler)?;
            Some(Protected::carried(encryption, dictionary, entropy))
        }
        CopyEncryption::Carried | CopyEncryption::Removed => None,
    };
    let mut bytes = Vec::new();
    let written =
        crate::serialize::write_file(&assembly, version, options, handler.as_mut(), &mut bytes)?;
    Ok(FreshCopy {
        bytes,
        written,
        unsigning,
    })
}

/// Whether the copy in `assembly` has each of `wanted`, or the error that names those it lacks.
fn nothing_left_out<'a>(
    assembly: &crate::serialize::Assembly<'_>,
    wanted: impl Iterator<Item = &'a ObjectId>,
) -> Result<(), FreshCopyError> {
    let lacking: std::collections::BTreeSet<ObjectId> = wanted
        .filter(|id| assembly.copied(0, **id).is_none())
        .copied()
        .collect();
    if lacking.is_empty() {
        return Ok(());
    }
    Err(FreshCopyError::Unreached {
        objects: lacking.into_iter().collect(),
    })
}

/// `replacements` over the objects `document` stands with beside its file, less those `freed`;
/// `None` where it stands with none, and `replacements` are the whole of the update.
fn with_supplement(
    document: &crate::Document,
    replacements: &BTreeMap<ObjectId, Object>,
    freed: &[ObjectId],
) -> Option<BTreeMap<ObjectId, Object>> {
    let mut objects = document.supplement()?.objects().clone();
    for id in freed {
        objects.remove(id);
    }
    objects.extend(
        replacements
            .iter()
            .map(|(id, object)| (*id, object.clone())),
    );
    Some(objects)
}

/// §14.3.2's document-level metadata stream as the updated file names it: the `/Metadata` of
/// the catalog the update writes where it replaces the catalog (or names another from its
/// trailer), and the source's otherwise.
///
/// §7.6.4.2's Table 21 `/EncryptMetadata` exempts "the document-level metadata stream (see 14.3.2,
/// "Metadata streams")", and the reader of the updated file finds that stream from the catalog it
/// reads — so an update that creates a packet, or names another, is encrypted against the catalog
/// it writes rather than the one it read (ADR 3718).
fn written_metadata(
    document: &crate::Document,
    replacements: &BTreeMap<ObjectId, Object>,
    additions: &Dictionary,
) -> Option<ObjectId> {
    let root = additions
        .get("Root")
        .or_else(|| document.trailer().get("Root"))
        .and_then(Object::as_reference)?;
    // Each at the object that holds the value, since that is the one the encryption passes over.
    let place = |id| {
        crate::place_of(id, |id| {
            // not a repair: an object this update does not write is the file's.
            replacements
                .get(&id)
                .cloned()
                .unwrap_or_else(|| document.get(id))
        })
    };
    let named = place(root)
        .1
        .as_dict()
        .and_then(|catalog| catalog.get("Metadata"))
        .and_then(Object::as_reference)?;
    Some(place(named).0)
}

/// A stream whose `/Length` is the number of bytes [`object`] writes for it; any other value
/// passes through unchanged.
///
/// ISO 32000-2 §7.3.8.2:
///
/// > Every stream dictionary shall have a Length entry that indicates how many bytes of the PDF
/// > file are used for the stream's data.
///
/// and Table 5 counts them "from the beginning of the line following the keyword stream to the
/// last byte just before the keyword endstream" — a statement about the bytes this update writes,
/// which only this function sees. **The entry is the writer's, as `/Size` and `/Prev` are, and is
/// overwritten rather than obeyed** (ADR 3681): a caller's dictionary can carry a count that
/// was never about these bytes — a stream the reader found by `endstream` past a `/Length` too
/// short (logged then, as `STREAM_EXTENT_FROM_ENDSTREAM`), a stream carried out of an encrypted
/// document whose `/Length` counted the ciphertext, or an indirect `/Length` whose object this
/// update does not rewrite. Nothing is counted here, because the reader already named the first
/// and the other two are not defects of anything. `serialize` and `linearize` re-derive the entry
/// the same way.
fn with_written_length(value: Object) -> Object {
    let Object::Stream(stream) = &value else {
        return value;
    };
    let written = i64::try_from(stream.data.len()).unwrap_or(i64::MAX);
    if stream.dict.get("Length").and_then(Object::as_integer) == Some(written) {
        return value;
    }
    let mut dict = stream.dict.clone();
    dict.insert(Name::new(&b"Length"[..]), Object::Integer(written));
    Object::Stream(std::sync::Arc::new(crate::object::Stream {
        dict,
        data: stream.data.clone(),
        decryption_failed: stream.decryption_failed,
    }))
}

/// §7.5.4's generation for object 0, and the one past which an entry "shall never be reused".
const FREE_FOREVER: u16 = 65_535;

/// The entries that add `freed` to §7.5.4's free list: object 0 restated as its head, and each
/// freed object under its next generation (ADR 4633).
///
/// > When an indirect object is deleted, its cross-reference entry shall be marked free and it
/// > shall be added to the linked list of free entries. The entry's generation number shall be
/// > incremented by 1 to indicate the generation number to be used the next time an object with
/// > that object number is created.
///
/// The freed objects go in at the head, in ascending order, and the last links to the object the
/// file's newest statement of object 0 named, which is Annex H.7.4's stage 3 where that is 0. At
/// the head, because every earlier link stands in a section the update does not rewrite and still
/// says what it said. An object already at 65,535 has no next generation and keeps 65,535, the
/// number §7.5.4 says "shall never be reused"; it joins the list all the same, because the
/// clause's "shall be added" names no exception.
///
/// Empty where nothing is freed: an update that deletes nothing has no reason to restate object 0.
fn free_list_entries(document: &crate::Document, freed: &[ObjectId]) -> Vec<Entry> {
    let mut numbered: Vec<ObjectId> = freed.to_vec();
    numbered.sort_unstable_by_key(|id| id.number);
    numbered.dedup_by_key(|id| id.number);
    let Some(first) = numbered.first().map(|id| id.number) else {
        return Vec::new();
    };
    let stated = crate::xref::sections(document.bytes(), document.limits())
        .iter()
        .find_map(|section| section.free_list_head)
        // not a repair: a chain no section of which states object 0 states an empty list, and
        // the update's own object 0 is then the list's first statement.
        .unwrap_or(0);
    // A head that names an object freed again here would close the list on itself; the rest of
    // the old list is then behind a link this update replaces, and the tail ends at 0.
    let tail = if numbered.iter().any(|id| id.number == stated) {
        0
    } else {
        stated
    };
    let mut entries = Vec::with_capacity(numbered.len().saturating_add(1));
    entries.push(Entry {
        number: 0,
        generation: FREE_FOREVER,
        state: State::Free { next: first },
    });
    let links = numbered
        .iter()
        .skip(1)
        .map(|id| id.number)
        .chain(std::iter::once(tail));
    for (id, next) in numbered.iter().zip(links) {
        entries.push(Entry {
            number: id.number,
            generation: id.generation.saturating_add(1),
            state: State::Free { next },
        });
    }
    entries
}

/// One cross-reference entry the update writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry {
    /// The object number.
    number: u32,
    /// The generation: the object's own for one in use, the next for one freed, and
    /// [`FREE_FOREVER`] for object 0.
    generation: u16,
    /// In use at an offset, or free.
    state: State,
}

/// Whether an entry names bytes or the absence of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// `n`, at this offset into the file.
    InUse {
        /// Where the object was written.
        offset: usize,
    },
    /// `f`, a member of §7.5.4's free list.
    Free {
        /// The next free object's number: 0 at the list's tail.
        next: u32,
    },
}

/// The `/Size` the update may only raise: one past the highest number the file states anywhere.
///
/// Table 15's `/Size` "shall be 1 greater than the highest object number defined in the PDF
/// file", and a file can state less than that while its sections state more (review 2363 W01).
/// The trailer's number alone would then hand the update's cross-reference stream the number of
/// an object in use, and the newest section would name the stream where the object was; so the
/// number comes from [`crate::xref::XrefTable::past_every_stated_number`] (ADR 2362, ADR 4020).
/// What the file only names is not defined in it, and does not raise the entry.
fn size_of_document(document: &crate::Document) -> u64 {
    u64::from(document.xref().past_every_stated_number())
}

/// What both forms of section are written from.
struct Section<'a> {
    /// The update's entries, in object-number order.
    entries: &'a [Entry],
    /// The trailer's `/Size`.
    size: u64,
    /// The `/Prev` offset: the `startxref` the file already states.
    previous: usize,
    /// Where in the output the header stands that offsets are counted from (§7.5.2).
    origin: usize,
    /// The trailer's `/Root`.
    root: &'a Object,
}

/// §7.5.4's largest offset: "a 10-digit number".
const MAX_TABLE_OFFSET: usize = 9_999_999_999;

/// §7.5.4's cross-reference table, in subsections of consecutive object numbers.
fn cross_reference_table(
    out: &mut Appending,
    section: &Section<'_>,
    document: &crate::Document,
    additions: &Dictionary,
) -> Result<(), UpdateError> {
    let at = out.at(section.origin);
    let mut text = String::from("xref\n");
    for run in runs(section.entries) {
        let _ = writeln!(text, "{} {}", run[0].number, run.len());
        for entry in run {
            // §7.5.4's entry is exactly twenty bytes, and the clause spells out both halves:
            // ten digits of offset, five of generation, `n` for an in-use object, and a
            // two-character end-of-line marker. A free entry's first field is "the 10-digit
            // object number of the next free object".
            match entry.state {
                State::InUse { offset } => {
                    if offset > MAX_TABLE_OFFSET {
                        return Err(too_large(offset));
                    }
                    let _ = writeln!(text, "{offset:010} {:05} n ", entry.generation);
                }
                State::Free { next } => {
                    let _ = writeln!(text, "{next:010} {:05} f ", entry.generation);
                }
            }
        }
    }
    out.section.extend_from_slice(text.as_bytes());

    let mut trailer = Dictionary::new();
    trailer.insert(
        Name::new(&b"Size"[..]),
        Object::Integer(as_integer(section.size)),
    );
    trailer.insert(Name::new(&b"Root"[..]), section.root.clone());
    trailer.insert(
        Name::new(&b"Prev"[..]),
        Object::Integer(as_integer(section.previous as u64)),
    );
    carry_forward(document, &mut trailer);
    extend(additions, &mut trailer);
    identify(document, &mut trailer, out);

    out.section.extend_from_slice(b"trailer\n");
    object(&Object::Dictionary(trailer), &mut out.section)?;
    let mut tail = String::new();
    let _ = write!(tail, "\nstartxref\n{at}\n%%EOF\n");
    out.section.extend_from_slice(tail.as_bytes());
    Ok(())
}

/// §7.5.8's cross-reference stream, uncompressed, with the three-field entries of Table 18.
fn cross_reference_stream(
    out: &mut Appending,
    section: &Section<'_>,
    document: &crate::Document,
    additions: &Dictionary,
) -> Result<(), UpdateError> {
    // The stream is itself an object, and its own entry has to be in it — so it takes a number that
    // neither the file nor this update states or names (§7.3.10, ADRs 10334 and 10363), and its
    // offset is where it is about to be written.
    let written: Vec<u32> = section.entries.iter().map(|entry| entry.number).collect();
    let stream_number = document.next_object_number_beside(&written);
    let at = out.at(section.origin);

    let mut entries = section.entries.to_vec();
    entries.push(Entry {
        number: stream_number,
        generation: 0,
        state: State::InUse { offset: at },
    });
    entries.sort_unstable_by_key(|entry| entry.number);

    let mut index = Vec::new();
    let mut rows = Vec::with_capacity(entries.len());
    for entry in &entries {
        rows.push(match entry.state {
            State::InUse { offset } => Record::At {
                offset: u64::try_from(offset).map_err(|_| too_large(offset))?,
                generation: entry.generation,
            },
            // The object number of the next free object, and the generation to use if this number
            // is used again: the list `free_list_entries` threads.
            State::Free { next } => Record::Free {
                next,
                generation: entry.generation,
            },
        });
    }
    let records = Records::of(rows.iter().copied());
    for run in runs(&entries) {
        index.push(Object::Integer(as_integer(u64::from(run[0].number))));
        index.push(Object::Integer(as_integer(run.len() as u64)));
    }

    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"XRef"[..])),
    );
    dict.insert(
        Name::new(&b"Size"[..]),
        Object::Integer(as_integer(
            u64::from(stream_number).saturating_add(1).max(section.size),
        )),
    );
    dict.insert(Name::new(&b"W"[..]), records.widths());
    dict.insert(Name::new(&b"Index"[..]), Object::Array(index.into()));
    dict.insert(Name::new(&b"Root"[..]), section.root.clone());
    dict.insert(
        Name::new(&b"Prev"[..]),
        Object::Integer(as_integer(section.previous as u64)),
    );
    dict.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(as_integer(records.data.len() as u64)),
    );
    carry_forward(document, &mut dict);
    extend(additions, &mut dict);
    identify(document, &mut dict, out);

    let mut header = String::new();
    let _ = writeln!(header, "{stream_number} 0 obj");
    out.section.extend_from_slice(header.as_bytes());
    object(
        &Object::Stream(std::sync::Arc::new(crate::object::Stream {
            dict,
            data: records.data.into(),
            decryption_failed: false,
        })),
        &mut out.section,
    )?;
    let mut tail = String::new();
    let _ = write!(tail, "\nendobj\nstartxref\n{at}\n%%EOF\n");
    out.section.extend_from_slice(tail.as_bytes());
    Ok(())
}

/// [`UpdateError::OffsetTooLarge`] for an offset into memory, which `usize` holds and `u64`
/// holds whole on every target this builds for.
fn too_large(offset: usize) -> UpdateError {
    UpdateError::OffsetTooLarge {
        offset: u64::try_from(offset).unwrap_or(u64::MAX),
    }
}

/// §14.4's file identifier, updated as the clause requires.
///
/// > The first byte string shall be a permanent identifier
///
/// Errata Collection 3's Issue #328 (published on pdf-issues.pdfa.org) writes the rest as
/// *based on the PDF file at the time it was originally created and shall not change when the
/// PDF file is updated*, and the second identifier as *based on the PDF file at the time it was
/// last updated*: both are loosened from the printed *contents of the PDF file*, because §14.4's
/// own suggested computation was never a function of the contents (it names the time, the
/// location and the size).
///
/// So the first element is carried through unchanged, read through the references the trailer may
/// state it by ([`crate::serialize::permanent_identifier`], ADR 10531), and the second is derived from the bytes
/// this update is appending to — a choice the amended sentence still contains, since the bytes
/// are the file at the time it was last updated, and one that keeps the answer the same every
/// time the same edit is saved. That determinism is deliberate: rule 3 says this crate has no
/// clock, and a test that saves twice and compares is worth more than a timestamp. The digest
/// is this writer's own choice too — §14.4 suggested MD5 by name until Issue #691 struck the
/// example, and uniqueness rather than collision resistance is all the entry asks of it.
///
/// **It survives only in an unencrypted file.** §7.6.3.1 requires a fresh random initialisation
/// vector in front of every AES string and stream, so an encrypted document's update differs from
/// one save to the next by construction, and the second identifier — a digest of the bytes so
/// far — differs with it. That is the clause's requirement rather than this function's choice,
/// and the tests for an encrypted save read the file back instead of comparing it.
fn identify(document: &crate::Document, trailer: &mut Dictionary, so_far: &Appending) {
    let permanent = crate::serialize::permanent_identifier(document)
        .map(|stated| Object::String(stated.into()));
    let changing = Object::String(so_far.digest().into());
    trailer.insert(
        Name::new(&b"ID"[..]),
        Object::Array(vec![permanent.unwrap_or_else(|| changing.clone()), changing].into()),
    );
}

/// The caller's own trailer entries, written over whatever was carried forward.
///
/// Over, deliberately: the caller is stating what the file says now, and a `/Info` it is
/// replacing is exactly the entry [`carry_forward`] just copied from the section before.
fn extend(additions: &Dictionary, trailer: &mut Dictionary) {
    for (key, value) in additions.iter() {
        trailer.insert(key.clone(), value.clone());
    }
}

/// The trailer entries an update must repeat because a reader stops at the first section.
///
/// ISO 32000-2 §7.5.6:
///
/// > The added trailer shall contain all the entries except the Prev entry (if present) from the
/// > previous trailer, whether modified or not.
///
/// So every entry is copied — `/Encrypt`, `/Info`, and a second-class or extension name (Annex
/// E.2) alike — except the ones that describe the *section* rather than the file: `/Prev`,
/// `/Size`, `/Root` and `/ID`, which the caller computes; `/XRefStm`, which names the previous
/// hybrid section's own stream (§7.5.8.4); and a cross-reference stream's own stream keys
/// (Table 5 and Table 17), which belong to the stream they were read from.
fn carry_forward(document: &crate::Document, trailer: &mut Dictionary) {
    const THE_SECTIONS_OWN: [&[u8]; 15] = [
        b"Prev",
        b"Size",
        b"Root",
        b"ID",
        b"XRefStm",
        b"Type",
        b"W",
        b"Index",
        b"Length",
        b"Filter",
        b"DecodeParms",
        b"F",
        b"FFilter",
        b"FDecodeParms",
        b"DL",
    ];
    for (key, value) in document.trailer().iter() {
        if THE_SECTIONS_OWN.contains(&key.as_bytes()) {
            continue;
        }
        trailer.insert(key.clone(), value.clone());
    }
}

/// Consecutive object numbers, which is what a cross-reference subsection is — and what
/// §7.5.8's `/Index` pairs describe.
fn runs(entries: &[Entry]) -> Vec<&[Entry]> {
    let mut out: Vec<&[Entry]> = Vec::new();
    let mut start = 0;
    for index in 1..entries.len() {
        if entries[index].number != entries[index.saturating_sub(1)].number.saturating_add(1) {
            out.push(&entries[start..index]);
            start = index;
        }
    }
    if start < entries.len() {
        out.push(&entries[start..]);
    }
    out
}

/// A count as the integer a dictionary holds, saturating rather than wrapping.
fn as_integer(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}
