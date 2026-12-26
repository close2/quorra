//! The date of a file made of this document's bytes, and whose word it is.
//!
//! ISO 32000-2 §14.13.2 dates an associated file by "the latest modification date of the source
//! file", and for bytes taken out of this document the source file is this document. Three places
//! are asked, in this order (ADRs 10225 and 10286):
//!
//! 1. the document information dictionary's `/ModDate`, Table 349's own entry for it;
//! 2. the metadata stream's `xmp:ModifyDate`, the other place the date is written;
//! 3. when the file system says the source was last written.
//!
//! ISO 32000-2 §14.3.3 names the second beside the first, in Table 349:
//!
//! > NOTE 8 The xmp:ModifyDate entry in the document's metadata stream can be used to represent
//! > the date and time the document was most recently modified.
//!
//! **A date the entry cannot hold exactly is taken for what it does say.** §7.9.4's form has no
//! fraction of a second, and reads a date without a zone as Greenwich time where ISO 16684-1 leaves
//! the zone unknown. The date without either is nearer to the document's statement than the time its
//! copy was written to a disk. What was left behind is said beside the date, in the source's own
//! spelling, and where neither place can be read that is said
//! too: "the source states no modification date" is written only of a source that states none.

use std::time::SystemTime;

use pdf_model::attachment::filing::pdf_date;
use pdf_syntax::object::Object;
use pdf_syntax::{Date, Document};

use super::super::prepare::{xmp_date, xmp_date_to_the_second};
use super::super::statement::escaped;

/// The most characters of a date the source spells that are repeated beside the one written. The
/// longest form of either grammar has some thirty.
const MOST_REPEATED: usize = 48;

/// The date of a kept file.
pub(super) struct Dated {
    /// The date its stream states.
    pub(super) date: Date,
    /// Whether it is the file system's word and not the document's.
    pub(super) by_the_file_system: bool,
    /// What is said of the date in the report and the file's history: nothing where it is one the
    /// document states and the entry holds whole.
    pub(super) note: Option<String>,
}

/// What one of the document's two places states.
enum Stated {
    /// Nothing: the entry is not there.
    Nothing,
    /// Something that is no date this reader can read, as a clause saying what.
    Unread(String),
    /// A date.
    Date {
        /// The date, as far as the entry holds it.
        date: Date,
        /// As the source spells it.
        spelled: String,
        /// What the date written does not say of it.
        remarks: Vec<&'static str>,
    },
}

/// What is said of a date whose fraction is left behind.
const NO_FRACTION: &str = "without its fraction of a second, which the entry has no room for";

/// What is said of a date without a zone.
const NO_ZONE: &str = "it names no time zone, and an entry without one is read as Greenwich time \
     (ISO 32000-2, 7.9.4)";

/// The date of a file made of `document`'s bytes; `None` where nobody states one.
pub(super) fn of(document: &Document, source_modified: Option<SystemTime>) -> Option<Dated> {
    let mut unread = Vec::new();
    for (place, stated) in [
        ("/ModDate", of_the_dictionary as fn(&Document) -> Stated),
        ("xmp:ModifyDate", of_the_packet),
    ] {
        match stated(document) {
            Stated::Nothing => {}
            Stated::Unread(what) => unread.push(what),
            Stated::Date {
                date,
                spelled,
                remarks,
            } => {
                let remarks: Vec<&str> = remarks
                    .into_iter()
                    .chain(unread.iter().map(String::as_str))
                    .collect();
                let note = (!remarks.is_empty()).then(|| {
                    format!(
                        "dated {date}, as the source's {place} \"{spelled}\" states it ({})",
                        remarks.join("; ")
                    )
                });
                return Some(Dated {
                    date,
                    by_the_file_system: false,
                    note,
                });
            }
        }
    }
    let date = file_system_date(source_modified?)?;
    let but = if unread.is_empty() {
        String::new()
    } else {
        format!(" that can be read: {}", unread.join(", and "))
    };
    Some(Dated {
        date,
        by_the_file_system: true,
        note: Some(format!(
            "dated {date}, when the file system says the source was last written, because the \
             source states no modification date{but}"
        )),
    })
}

/// The date `modified` is, in Greenwich time.
pub(in super::super) fn file_system_date(modified: SystemTime) -> Option<Date> {
    xmp_date(&pdf_model::xmp::instant(modified)?)
}

/// The document information dictionary's `/ModDate`, the text string §7.9.4 makes it in whichever of
/// §7.9.2.2's encodings it is written (`doc/adr/2358`).
///
/// A string in no form of the clause's is not read as the date it may have meant: `doc/questions/A48`
/// has this converter state what the standard defines and decide nothing else.
fn of_the_dictionary(document: &Document) -> Stated {
    let information = document.get_key(document.trailer(), "Info");
    let Some(information) = information.as_dict() else {
        return Stated::Nothing;
    };
    let text = match document.get_key(information, "ModDate") {
        Object::Null => return Stated::Nothing,
        Object::String(text) => pdf_syntax::text_string::text_string(&text),
        _ => return Stated::Unread("its /ModDate is no string".to_owned()),
    };
    match Date::parse(&text) {
        Some(date) => stated(date, &text, Vec::new()),
        None => Stated::Unread(format!("its /ModDate \"{}\" is no date", repeated(&text))),
    }
}

/// The document-level packet's `xmp:ModifyDate`.
fn of_the_packet(document: &Document) -> Stated {
    // not a repair: what a packet that cannot be read states is not known, and the note says so.
    let packet = match pdf_model::xmp::Xmp::document(document) {
        None => return Stated::Nothing,
        Some(Err(_)) => return Stated::Unread("its metadata packet cannot be read".to_owned()),
        Some(Ok(packet)) => packet,
    };
    let Some(text) = packet.modified().map(str::trim).filter(|it| !it.is_empty()) else {
        return Stated::Nothing;
    };
    match in_xmps_form(text) {
        Some((date, remarks)) => stated(date, text, remarks),
        None => Stated::Unread(format!(
            "its xmp:ModifyDate \"{}\" is no date",
            repeated(text)
        )),
    }
}

/// `text` as an XMP date, with what §7.9.4's form does not say of it.
fn in_xmps_form(text: &str) -> Option<(Date, Vec<&'static str>)> {
    let (date, fraction) = xmp_date_to_the_second(text)?;
    // A day its month does not have is no date (§7.9.4), and what is written has to read as one.
    let date = Date::parse(&pdf_date(date))?;
    let remarks = [
        fraction.then_some(NO_FRACTION),
        date.offset.is_none().then_some(NO_ZONE),
    ];
    Some((date, remarks.into_iter().flatten().collect()))
}

/// A date the source spells as `text`.
fn stated(date: Date, text: &str, remarks: Vec<&'static str>) -> Stated {
    Stated::Date {
        date,
        spelled: repeated(text),
        remarks,
    }
}

/// `text` in printable characters, as far as [`MOST_REPEATED`].
fn repeated(text: &str) -> String {
    let mut out = escaped(&text.chars().take(MOST_REPEATED).collect::<String>());
    if text.chars().nth(MOST_REPEATED).is_some() {
        out.push_str("...");
    }
    out
}
