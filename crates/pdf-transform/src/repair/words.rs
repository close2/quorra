//! What a repair says, in words for a person who does not know how a PDF is made.
//!
//! `pdf_syntax` names some fifty classes of repair, each by its clause. A person is told of eight
//! things: the table of contents, the start of the file, the list of pages, the packages small
//! parts are kept in, parts that could not be read, data whose end or packing was wrong, the
//! protection by password, and small errors of writing. The classes stand beside each in the JSON
//! report.

use pdf_syntax::repair::{self, RepairClass};

use super::{Account, Mended, PageState, Picture, Written};
use crate::json::Value;

/// How many pages one sentence lists before it counts the rest.
const LISTED: usize = 12;

/// What of a file was mended, as a person knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mending {
    /// §7.5.4's cross-reference information and §7.5.5's trailer.
    Contents,
    /// §7.5.2's header.
    Start,
    /// §7.7.3's page tree. No class of `pdf_syntax` is about it: it is mended where it is written
    /// anew.
    PageList,
    /// §7.5.7's object streams.
    Packages,
    /// Objects that do not parse, or lead back to themselves.
    Parts,
    /// A stream's extent and packing, §7.3.8 and §7.4.
    Data,
    /// §7.6's encryption dictionary, and what does not decrypt.
    Encryption,
    /// What is spelled otherwise than §7.2 and §7.3 have it.
    Spelling,
}

impl Mending {
    /// Its name in the JSON report.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Contents => "table-of-contents",
            Self::Start => "start-of-the-file",
            Self::PageList => "list-of-pages",
            Self::Packages => "packages",
            Self::Parts => "parts",
            Self::Data => "data",
            Self::Encryption => "encryption",
            Self::Spelling => "spelling",
        }
    }

    /// What it is of a class of `pdf_syntax`.
    #[must_use]
    pub fn of(class: &RepairClass) -> Self {
        const CONTENTS: [&RepairClass; 15] = [
            // The trailer says which part is the catalog.
            &repair::CATALOG_FOUND_BY_SCAN,
            &repair::XREF_REBUILT,
            &repair::XREF_CHAIN_CUT,
            &repair::XREF_ENTRIES_LOST,
            &repair::XREF_SUBSECTION_REALIGNED,
            &repair::XREF_ENTRY_DUPLICATED,
            &repair::XREF_OFFSET_SEARCHED,
            &repair::TRAILER_ENTRY_INHERITED,
            &repair::XREF_STREAM_HYBRID_POINTER,
            &repair::TRAILER_FOUND_BY_SCAN,
            &repair::TRAILER_UNREADABLE,
            &repair::XREF_STREAM_FIELDS,
            &repair::XREF_STREAM_RECORD,
            &repair::STARTXREF_SEARCHED,
            &repair::OBJECT_STREAM_MEMBERS_ENUMERATED,
        ];
        const PACKAGES: [&RepairClass; 5] = [
            &repair::COMPRESSED_OBJECT_ABSENT,
            &repair::OBJECT_STREAM_HEADER,
            &repair::OBJECT_STREAM_MEMBER_LOST,
            &repair::OBJECT_STREAM_UNREADABLE,
            &repair::OBJECT_STREAM_MEMBER_A_REFERENCE,
        ];
        const PARTS: [&RepairClass; 4] = [
            &repair::OBJECT_UNPARSABLE,
            &repair::REFERENCE_CYCLE,
            &repair::ENDOBJ_MISSING,
            &repair::GENERATION_OUT_OF_RANGE,
        ];
        const DATA: [&RepairClass; 7] = [
            &repair::STREAM_KEYWORD_LINE_ENDING,
            &repair::STREAM_EXTENT_FROM_ENDSTREAM,
            &repair::STREAM_NOT_INDIRECT,
            &repair::ENDSTREAM_MISSING,
            &repair::STREAM_DATA_DAMAGED,
            &repair::STREAM_DATA_UNDECODABLE,
            &repair::DECODE_PARMS_MISMATCHED,
        ];
        const ENCRYPTION: [&RepairClass; 4] = [
            &repair::ENCRYPTION_ID_MISSING,
            &repair::DECRYPTION_FAILED,
            &repair::ENCRYPTION_ENTRY,
            &repair::ENCRYPTION_VERSION_REVISION,
        ];
        let among = |classes: &[&RepairClass]| classes.iter().any(|one| one.name == class.name);
        if among(&CONTENTS) {
            Self::Contents
        } else if among(&PACKAGES) {
            Self::Packages
        } else if among(&PARTS) {
            Self::Parts
        } else if among(&DATA) {
            Self::Data
        } else if among(&ENCRYPTION) {
            Self::Encryption
        } else if class.name == repair::HEADER_MISSING.name {
            Self::Start
        } else {
            Self::Spelling
        }
    }

    /// What was wrong and what was done about it.
    fn sentence(self) -> &'static str {
        match self {
            Self::Contents => {
                "The file's table of contents, which says where each of its parts stands, was \
                 wrong or missing. It was made again from the parts themselves."
            }
            Self::Start => {
                "The start of the file, which says that it is a PDF, was missing. It was written \
                 again."
            }
            Self::PageList => {
                "The list of the file's pages was damaged. It was made again from the pages \
                 themselves."
            }
            Self::Packages => {
                "Some small parts are kept together in packages, and not every package opened \
                 whole. What could be read was taken out."
            }
            Self::Parts => {
                "Some parts could not be read from beginning to end. What could be read was kept."
            }
            Self::Data => {
                "The end of some data was wrong, or its packing was damaged. The data was kept as \
                 far as it could be read."
            }
            Self::Encryption => {
                "Something in the file's protection by password was wrong. What it still opens \
                 was kept."
            }
            Self::Spelling => "Small errors of writing were put right. Nothing was lost by them.",
        }
    }
}

/// What stays wrong in a copy, by the class it is mended as when the copy is read.
fn what_stays(class: &RepairClass) -> &'static str {
    if class.name == repair::STREAM_DATA_UNDECODABLE.name {
        "Some data cannot be unpacked. It was kept as it stands, for a program that may still read \
         it."
    } else if class.name == repair::STREAM_DATA_DAMAGED.name {
        "Some data is incomplete or may have been altered. It was kept as it stands, because packed \
         anew it would pass for whole."
    } else {
        "A small fault stands as it was written. It is read all the same."
    }
}

/// `items` in a row, the first [`LISTED`] of them and how many more there are.
fn listed(items: &[usize]) -> String {
    // Three pages or more in a row are said as the first and the last.
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for &item in items {
        match runs.last_mut() {
            Some((_, last)) if last.checked_add(1) == Some(item) => *last = item,
            _ => runs.push((item, item)),
        }
    }
    let more = runs.len().saturating_sub(LISTED);
    let mut out = runs
        .iter()
        .take(LISTED)
        .map(|(first, last)| match last.saturating_sub(*first) {
            0 => first.to_string(),
            1 => format!("{first}, {last}"),
            _ => format!("{first} to {last}"),
        })
        .collect::<Vec<_>>()
        .join(", ");
    if more > 0 {
        out.push_str(" and more");
    }
    out
}

/// *page 3* or *pages 3, 5*.
fn pages(items: &[usize]) -> String {
    format!(
        "page{} {}",
        if items.len() == 1 { "" } else { "s" },
        listed(items)
    )
}

impl Account {
    /// The one line a window shows of the file: how damaged it is, and how many pages are complete.
    #[must_use]
    pub fn headline(&self) -> String {
        if !self.is_damaged() {
            return "No damage was found in this file.".to_owned();
        }
        let complete = self.complete();
        let of = self.pages_there_should_be();
        if of == 0 {
            return "This file is damaged, and it holds no page.".to_owned();
        }
        if self.too_much_to_look_at {
            return "This file is damaged, and it holds too much to say which pages are complete."
                .to_owned();
        }
        if complete == of {
            let which = match of {
                1 => "its page is complete".to_owned(),
                _ => format!("all {of} pages are complete"),
            };
            return if self.mended.iter().all(|one| one.what == Mending::Spelling)
                && self.lost.is_empty()
                && !self.is_cut()
            {
                format!("This file has small errors, and {which}.")
            } else {
                format!("This file is damaged, and {which}.")
            };
        }
        format!("This file is damaged. {complete} of {of} pages are complete.")
    }

    /// The whole account, a line each, for a person.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let mut out = vec![self.headline()];
        if self.is_damaged() {
            self.say_what_was_wrong(&mut out);
        }
        if self.beyond > 0 {
            out.push(format!(
                "Not looked into: {} parts whose data is too large. They are carried as they are.",
                self.beyond
            ));
        }
        self.say_signatures(&mut out);
        self.say_the_copy(&mut out);
        out
    }

    /// The mended, the lost and the pages.
    fn say_what_was_wrong(&self, out: &mut Vec<String>) {
        if let Some((now, was)) = self.cut {
            out.push(format!(
                "The file is cut short: it is {now} bytes long, and it says it was written with \
                 {was}."
            ));
        } else if self.has_no_end {
            out.push(
                "The end of the file is missing, so what stood there may be missing too."
                    .to_owned(),
            );
        }
        if !self.mended.is_empty() {
            out.push("Mended:".to_owned());
        }
        out.extend(self.mended.iter().map(|one| {
            let sentence = match one.what {
                Mending::PageList if self.pages.is_empty() => {
                    "The list of the file's pages was damaged. It could not be made again."
                }
                what => what.sentence(),
            };
            format!("  {sentence}")
        }));
        if let Some(stated) = self.stated.filter(|stated| *stated > self.pages.len()) {
            out.push(format!(
                "The file says it has {}, and {} could be found.",
                match stated {
                    1 => "1 page".to_owned(),
                    many => format!("{many} pages"),
                },
                match self.pages.len() {
                    0 => "none".to_owned(),
                    found => found.to_string(),
                }
            ));
        }
        if self.order_is_a_guess {
            out.push(
                "The order of the pages is a guess, because the file no longer says it. They \
                 stand in the order in which they were numbered inside the file: look whether it \
                 is right."
                    .to_owned(),
            );
        }
        let again = self.numbers(|page| page.found_again);
        if !again.is_empty() {
            out.push(format!(
                "Found again: {}, which the damaged file no longer showed.",
                pages(&again)
            ));
        }
        if self.catalog_was_lost {
            out.push(
                "The part that holds the file together was lost, and with it the bookmarks, the \
                 form and the settings it may have had."
                    .to_owned(),
            );
        }
        self.say_the_pages(out);
        self.say_the_rest(out);
    }

    /// The pages that are not complete, each with what it lacks.
    fn say_the_pages(&self, out: &mut Vec<String>) {
        let mut said = 0_usize;
        for page in self
            .pages
            .iter()
            .filter(|page| page.state != PageState::Complete)
        {
            if said == LISTED {
                let more = self
                    .pages
                    .len()
                    .saturating_sub(self.complete())
                    .saturating_sub(said);
                out.push(format!("And {more} more pages are not complete."));
                break;
            }
            said = said.saturating_add(1);
            let state = match page.state {
                PageState::Empty => "empty",
                _ => "not complete",
            };
            out.push(format!(
                "Page {} is {state}: {}.",
                page.number,
                page.lacks.join("; ")
            ));
        }
    }

    /// What is lost that is on no page.
    fn say_the_rest(&self, out: &mut Vec<String>) {
        let of_no_page: usize = self
            .lost
            .iter()
            .filter(|loss| loss.pages.is_empty())
            .map(|loss| loss.objects.len())
            .fold(0, usize::saturating_add);
        if of_no_page > 0 {
            out.push(format!(
                "Lost besides the pages: {of_no_page} {} of what stands around them, such as \
                 bookmarks, form fields or the file's description.",
                if of_no_page == 1 { "part" } else { "parts" }
            ));
        }
    }

    /// What a new file does to the signatures.
    fn say_signatures(&self, out: &mut Vec<String>) {
        if !self.signatures.is_empty() {
            out.push(format!(
                "A mended copy is a new file, so it is no longer signed. The file has {}: {}.",
                match self.signatures.len() {
                    1 => "a signature".to_owned(),
                    many => format!("{many} signatures"),
                },
                self.signatures.join(", ")
            ));
        }
    }

    /// The copy, and how it compares.
    fn say_the_copy(&self, out: &mut Vec<String>) {
        match &self.written {
            Written::NotAsked if self.is_damaged() => {
                out.push("Nothing was written, because only a check was asked for.".to_owned());
            }
            Written::NotAsked => {}
            Written::NotNeeded => out.push(
                "Nothing was written, because there is nothing to mend. --anyway writes it all \
                 the same."
                    .to_owned(),
            ),
            Written::As(name) => out.push(format!(
                "Written: {name}, {} page{}.",
                self.pages.len(),
                if self.pages.len() == 1 { "" } else { "s" }
            )),
        }
        let Some(left) = &self.left else {
            return;
        };
        out.push(if left.is_empty() {
            "The copy was opened again, and nothing in it has to be mended.".to_owned()
        } else {
            "The copy was opened again, and this is still wrong in it:".to_owned()
        });
        let mut still: Vec<&str> = Vec::new();
        for one in left {
            if one.classes.is_empty() {
                still.push(one.what.sentence());
            }
            still.extend(one.classes.iter().map(|class| what_stays(class)));
        }
        still.dedup();
        out.extend(still.iter().map(|sentence| format!("  {sentence}")));
        let same = self.numbers(|page| page.picture == Picture::Same).len();
        let differ = self.numbers(|page| page.picture == Picture::Differs);
        let undrawn = self.numbers(|page| matches!(page.picture, Picture::NotDrawn(_)));
        let unasked =
            self.numbers(|page| page.picture == Picture::NotCompared && !page.found_again);
        let compared = same.saturating_add(differ.len());
        if compared > 0 {
            out.push(format!(
                "{same} of {compared} pages look the same in the copy as in the damaged file."
            ));
        }
        if !differ.is_empty() {
            out.push(format!("They look different: {}.", pages(&differ)));
        }
        if !undrawn.is_empty() {
            out.push(format!("They could not be drawn: {}.", pages(&undrawn)));
        }
        if !unasked.is_empty() {
            out.push(format!(
                "Not compared, because it would have taken too long: {}.",
                pages(&unasked)
            ));
        }
    }

    /// The numbers of the pages something is true of.
    fn numbers(&self, of: impl Fn(&super::PageDone) -> bool) -> Vec<usize> {
        self.pages
            .iter()
            .filter(|page| of(page))
            .map(|page| page.number)
            .collect()
    }

    /// The same for the JSON report.
    pub(crate) fn to_json(&self) -> Value {
        let left = self.left.as_ref().map_or(Value::Null, |left| {
            Value::Array(left.iter().map(mended_to_json).collect())
        });
        let texts = |items: &[String]| Value::Array(items.iter().map(Value::text).collect());
        Value::Object(vec![
            ("kind".to_owned(), Value::text("repair")),
            ("damaged".to_owned(), Value::Bool(self.is_damaged())),
            ("headline".to_owned(), Value::text(self.headline())),
            ("pages_complete".to_owned(), Value::count(self.complete())),
            (
                "pages_stated".to_owned(),
                Value::optional_count(self.stated),
            ),
            (
                "bytes_stated".to_owned(),
                self.cut.map_or(Value::Null, |(_, was)| Value::bytes(was)),
            ),
            ("end_is_missing".to_owned(), Value::Bool(self.has_no_end)),
            (
                "order_is_a_guess".to_owned(),
                Value::Bool(self.order_is_a_guess),
            ),
            (
                "catalog_was_lost".to_owned(),
                Value::Bool(self.catalog_was_lost),
            ),
            (
                "mended".to_owned(),
                Value::Array(self.mended.iter().map(mended_to_json).collect()),
            ),
            (
                "lost".to_owned(),
                Value::Array(self.lost.iter().map(loss_to_json).collect()),
            ),
            (
                "pages".to_owned(),
                Value::Array(self.pages.iter().map(page_to_json).collect()),
            ),
            ("signatures".to_owned(), texts(&self.signatures)),
            ("not_looked_into".to_owned(), Value::count(self.beyond)),
            (
                "too_much_to_look_at".to_owned(),
                Value::Bool(self.too_much_to_look_at),
            ),
            (
                "written".to_owned(),
                match &self.written {
                    Written::As(name) => Value::text(name),
                    Written::NotAsked | Written::NotNeeded => Value::Null,
                },
            ),
            ("left_in_the_copy".to_owned(), left),
        ])
    }
}

/// One kind of mending for the JSON report.
fn mended_to_json(mended: &Mended) -> Value {
    Value::Object(vec![
        ("what".to_owned(), Value::text(mended.what.key())),
        ("sentence".to_owned(), Value::text(mended.what.sentence())),
        (
            "classes".to_owned(),
            Value::Array(
                mended
                    .classes
                    .iter()
                    .map(|class| {
                        Value::Object(vec![
                            ("name".to_owned(), Value::text(class.name)),
                            ("clause".to_owned(), Value::text(class.clause)),
                            ("read_instead".to_owned(), Value::text(class.read_instead)),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

/// One loss for the JSON report.
fn loss_to_json(loss: &crate::mend::Loss) -> Value {
    Value::Object(vec![
        ("what".to_owned(), Value::text(loss.kind)),
        ("how".to_owned(), Value::text(loss.how)),
        (
            "objects".to_owned(),
            Value::Array(
                loss.objects
                    .iter()
                    .map(|object| Value::Integer(i64::from(*object)))
                    .collect(),
            ),
        ),
        (
            "pages".to_owned(),
            Value::Array(loss.pages.iter().copied().map(Value::count).collect()),
        ),
    ])
}

/// One page for the JSON report.
fn page_to_json(page: &super::PageDone) -> Value {
    Value::Object(vec![
        ("page".to_owned(), Value::count(page.number)),
        (
            "object".to_owned(),
            page.object
                .map_or(Value::Null, |object| Value::Integer(i64::from(object))),
        ),
        (
            "state".to_owned(),
            Value::text(match page.state {
                PageState::Complete => "complete",
                PageState::Incomplete => "incomplete",
                PageState::Empty => "empty",
            }),
        ),
        (
            "lacks".to_owned(),
            Value::Array(page.lacks.iter().map(Value::text).collect()),
        ),
        ("found_again".to_owned(), Value::Bool(page.found_again)),
        (
            "in_the_copy".to_owned(),
            match &page.picture {
                Picture::Same => Value::text("the same"),
                Picture::Differs => Value::text("different"),
                Picture::NotDrawn(why) => Value::text(format!("not drawn: {why}")),
                Picture::NotCompared => Value::Null,
            },
        ),
    ])
}
