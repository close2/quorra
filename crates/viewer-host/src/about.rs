//! *About*: what a document says of itself, as rows that are read and changed in one place (ADR 11314).
//!
//! The title, the author, the subject and the keywords are fields: a press on one, or Enter, puts what it
//! says into a line to type in, and Enter there says it of the document, in both places a file keeps such
//! things (`pdf_model::metadata::stating`). Under them stands what the programs that made the file wrote,
//! and under *All That Is Known About This File* every single thing either place holds, each to be taken
//! out by itself.
//!
//! [`crate::panel::property_rows`] is the same answer to a window that only reads it out.

use std::fmt::Write as _;
use std::path::Path;

use pdf_model::metadata::stating::{self, BothPlaces, TABLE_349};
use pdf_model::metadata::{Information, Trapped};
use pdf_model::xmp::{Value, Xmp, XmpError};
use viewer_core::{Answer, Command, Edit, Query};

use crate::answering::Answering;
use crate::panel::{PanelRow, RowAction, stamp};

/// The four a person changes, by their key, in the order they are read.
const CHANGED_HERE: [&str; 4] = ["Title", "Author", "Subject", "Keywords"];

/// What stands where one of the four says nothing.
pub const SAYS_NOTHING: &str = "nothing yet";

/// The heading over every single thing known about the file.
pub const ALL_THAT_IS_KNOWN: &str = "All That Is Known About This File";

/// Over the two answers where a file gives two.
pub const WHICH_IS_RIGHT: &str = "This file says two things. Which is right?";

/// What an entry or a property is called, in words: the ones people know by theirs, and any other by the
/// name its maker gave it with a space at every new word.
#[must_use]
pub fn spoken(name: &str) -> String {
    match name {
        "Title" | "title" => "Title",
        "Author" | "creator" => "Author",
        "Subject" | "description" => "Subject",
        "Keywords" => "Keywords",
        "Creator" | "CreatorTool" => "Written with",
        "Producer" => "Made into a PDF by",
        "CreationDate" | "CreateDate" => "Made on",
        "ModDate" | "ModifyDate" => "Last changed on",
        "MetadataDate" => "These notes last changed on",
        "Trapped" => "Prepared for overlapping inks",
        "DocumentID" => "The document\u{2019}s number",
        "InstanceID" => "This copy\u{2019}s number",
        "format" => "Kind of file",
        "language" => "Language",
        "rights" => "Rights",
        "subject" => "Subjects",
        "part" => "Archive standard, part",
        "conformance" => "Archive standard, level",
        other => return words_of(other),
    }
    .to_owned()
}

/// `name` with a space before each word its capitals begin, and a capital first.
fn words_of(name: &str) -> String {
    let mut words = String::new();
    let mut before: Option<char> = None;
    for letter in name.chars() {
        match before {
            None => words.extend(letter.to_uppercase()),
            Some(before) => {
                if letter.is_uppercase() && before.is_lowercase() {
                    words.push(' ');
                }
                words.push(if letter == '_' { ' ' } else { letter });
            }
        }
        before = Some(letter);
    }
    crate::untrusted::said(&words, crate::untrusted::SENTENCE_BYTES)
}

/// Whether a title is one nobody gave the document: none, or a file's name a word processor wrote there.
#[must_use]
pub fn needs_a_title(title: Option<&str>) -> bool {
    let Some(title) = title.map(str::trim).filter(|title| !title.is_empty()) else {
        return true;
    };
    let lower = title.to_lowercase();
    lower.starts_with("microsoft word - ")
        || lower.starts_with("untitled")
        || [
            ".doc", ".docx", ".odt", ".rtf", ".txt", ".tex", ".dvi", ".indd", ".qxd", ".ppt",
            ".pptx", ".xls", ".xlsx", ".pdf",
        ]
        .iter()
        .any(|ending| lower.ends_with(ending))
}

/// Whether `command` can change what the document says of itself: what a row of *About* sends, and what
/// takes a change back or does it again.
#[must_use]
pub const fn may_move(command: &Command) -> bool {
    matches!(
        command,
        Command::Edit(Edit::SetInformation { .. } | Edit::TakeOutMetadata { .. })
            | Command::Undo
            | Command::Redo
            | Command::BackTo(_)
            | Command::TakeOut(_)
    )
}

/// The rows of *About* as `viewer` stands, or `None` where no document is open.
#[must_use]
pub fn rows_of(viewer: &dyn Answering) -> Option<Vec<PanelRow>> {
    let Answer::Properties {
        information,
        metadata,
    } = viewer.query(Query::Properties)
    else {
        return None;
    };
    Some(rows(
        &information,
        metadata.as_ref(),
        title_offered(viewer, &information, metadata.as_ref()).as_deref(),
    ))
}

/// Whether page one is asked for a title: the document has none a person gave it, in either place.
#[must_use]
pub fn asks_page_one(information: &Information, metadata: Option<&Result<Xmp, XmpError>>) -> bool {
    needs_a_title(both(information, metadata, "Title").shown())
}

/// Page one's largest line, where the document has no title a person gave it.
///
/// Asked only then, because it reads the letters of page one.
#[must_use]
pub fn title_offered(
    viewer: &dyn Answering,
    information: &Information,
    metadata: Option<&Result<Xmp, XmpError>>,
) -> Option<String> {
    if !asks_page_one(information, metadata) {
        return None;
    }
    match viewer.query(Query::TitleOnThePage) {
        Answer::Label(line) => Some(line),
        _ => None,
    }
}

/// The rows of *About*; `from_the_page` is the title page one offers ([`title_offered`]).
#[must_use]
pub fn rows(
    information: &Information,
    metadata: Option<&Result<Xmp, XmpError>>,
    from_the_page: Option<&str>,
) -> Vec<PanelRow> {
    let mut out: Vec<PanelRow> = CHANGED_HERE
        .into_iter()
        .map(|key| field(key, &both(information, metadata, key), from_the_page))
        .collect();
    out.extend(
        [
            ("Creator", information.creator.clone()),
            ("Producer", information.producer.clone()),
            (
                "CreationDate",
                stamp(information.created_date(), information.created.as_ref()),
            ),
            (
                "ModDate",
                stamp(information.modified_date(), information.modified.as_ref()),
            ),
        ]
        .into_iter()
        .filter_map(|(key, value)| {
            Some(PanelRow {
                detail: Some(value?),
                ..PanelRow::item(format!("{}:", spoken(key)))
            })
        }),
    );
    if let Some(Err(_)) = metadata {
        out.push(PanelRow::saying(UNREADABLE));
    }
    let known = known(information, metadata);
    if !known.is_empty() {
        let mut children = vec![PanelRow {
            action: RowAction::SaveKnown,
            ..PanelRow::item("Save This List".to_owned())
        }];
        children.extend(known.into_iter().map(|thing| PanelRow {
            detail: Some(thing.says),
            children: vec![PanelRow {
                action: thing.goes,
                ..PanelRow::item("Take This Out".to_owned())
            }],
            ..PanelRow::item(format!("{}:", thing.name))
        }));
        out.push(PanelRow {
            children,
            ..PanelRow::item(ALL_THAT_IS_KNOWN.to_owned())
        });
    }
    out
}

/// Said where the second place a file keeps such things cannot be read.
const UNREADABLE: &str = "Part of what this file says about itself could not be read.";

/// One of the four as a row to type in, with what is asked about it under it.
fn field(key: &str, said: &BothPlaces, from_the_page: Option<&str>) -> PanelRow {
    let value = said.shown().map(str::to_owned);
    let mut children = Vec::new();
    if let (true, Some(one), Some(other)) = (said.differ(), &said.dictionary, &said.packet) {
        children.push(PanelRow::saying(WHICH_IS_RIGHT));
        children.extend([one, other].map(|words| PanelRow {
            action: RowAction::Say {
                key: key.to_owned(),
                value: Some(words.clone()),
            },
            ..PanelRow::item(format!("\u{201c}{words}\u{201d}"))
        }));
    }
    if let (true, Some(line)) = (key == "Title", from_the_page) {
        children.push(PanelRow {
            // In the field and not in the document: the largest line of a page is a guess, and Enter is
            // what says that it is right.
            action: RowAction::Type {
                key: key.to_owned(),
                value: line.to_owned(),
            },
            detail: Some(line.to_owned()),
            ..PanelRow::item("Take the Title from the Page".to_owned())
        });
    }
    PanelRow {
        detail: Some(value.clone().unwrap_or_else(|| SAYS_NOTHING.to_owned())),
        expanded: !children.is_empty(),
        action: RowAction::Type {
            key: key.to_owned(),
            value: value.unwrap_or_default(),
        },
        children,
        ..PanelRow::item(format!("{}:", spoken(key)))
    }
}

/// What the two places say of `key`.
fn both(
    information: &Information,
    metadata: Option<&Result<Xmp, XmpError>>,
    key: &str,
) -> BothPlaces {
    let entry = match key {
        "Title" => &information.title,
        "Author" => &information.author,
        "Subject" => &information.subject,
        "Keywords" => &information.keywords,
        "Creator" => &information.creator,
        "Producer" => &information.producer,
        _ => &None,
    };
    BothPlaces {
        dictionary: entry.clone().filter(|value| !value.trim().is_empty()),
        packet: metadata
            .and_then(|metadata| metadata.as_ref().ok())
            .and_then(|packet| stating::said_by_the_packet(packet, key)),
    }
}

/// One thing known about the file.
struct Known {
    /// What it is called.
    name: String,
    /// What it says.
    says: String,
    /// What takes it out.
    goes: RowAction,
}

/// Every single thing either place says, once each: one that both say is one row, and goes from both.
fn known(information: &Information, metadata: Option<&Result<Xmp, XmpError>>) -> Vec<Known> {
    let taken = |key: &str| RowAction::Say {
        key: key.to_owned(),
        value: None,
    };
    let trapped = match information.trapped {
        Trapped::Fully => Some("yes".to_owned()),
        Trapped::NotYet => Some("no".to_owned()),
        // What a file that says nothing says.
        Trapped::Unknown => None,
    };
    let dates = [
        (
            "CreationDate",
            stamp(information.created_date(), information.created.as_ref()),
        ),
        (
            "ModDate",
            stamp(information.modified_date(), information.modified.as_ref()),
        ),
        ("Trapped", trapped),
    ];
    let mut out: Vec<Known> = [
        "Title", "Author", "Subject", "Keywords", "Creator", "Producer",
    ]
    .into_iter()
    .filter_map(|key| {
        let said = both(information, metadata, key);
        let says = match (&said.dictionary, &said.packet) {
            (Some(one), Some(other)) if said.differ() => {
                format!("\u{201c}{one}\u{201d} and \u{201c}{other}\u{201d}")
            }
            _ => said.shown()?.to_owned(),
        };
        Some((key, says))
    })
    .chain(
        dates
            .into_iter()
            .filter_map(|(key, says)| Some((key, says?))),
    )
    .map(|(key, says)| Known {
        name: spoken(key),
        says,
        goes: taken(key),
    })
    .collect();
    out.extend(information.own.iter().map(|(key, says)| Known {
        name: spoken(key),
        says: says.clone(),
        goes: taken(key),
    }));
    let Some(Ok(packet)) = metadata else {
        return out;
    };
    out.extend(
        packet
            .properties()
            .iter()
            .filter(|(name, _)| {
                // The rows above are of both places.
                !TABLE_349.iter().any(|(key, namespace, _, local, _)| {
                    *namespace == name.namespace
                        && *local == name.local
                        && out.iter().any(|known| known.goes == taken(key))
                })
            })
            .map(|(name, value)| Known {
                name: spoken(&name.local),
                says: words(value),
                goes: RowAction::TakeOutKnown(name.clone()),
            })
            .collect::<Vec<_>>(),
    );
    out
}

/// A property's value on one line.
fn words(value: &Value) -> String {
    match value {
        Value::Text(text) => text.clone(),
        Value::Alt(texts) => texts
            .iter()
            .map(|(_, text)| text.as_str())
            .collect::<Vec<_>>()
            .join("; "),
        Value::Seq(items) | Value::Bag(items) => items.join("; "),
        Value::Structure => "several things".to_owned(),
    }
}

/// The list as a text to keep: a line for each thing known.
#[must_use]
pub fn written_out(information: &Information, metadata: Option<&Result<Xmp, XmpError>>) -> String {
    let mut text = String::new();
    for thing in known(information, metadata) {
        let says = thing.says.split_whitespace().collect::<Vec<_>>().join(" ");
        // Writing into a string cannot fail.
        let _ = writeln!(text, "{}: {says}", thing.name);
    }
    text
}

/// The list written as a text beside the document at `path`, under a name of its own and over nothing;
/// the sentence that says where, or why not.
#[must_use]
pub fn saved_beside(viewer: &dyn Answering, path: &Path) -> String {
    let Answer::Properties {
        information,
        metadata,
    } = viewer.query(Query::Properties)
    else {
        return crate::answering::NOT_ANSWERED_YET.to_owned();
    };
    let Some(directory) = path.parent() else {
        return "The list was not saved: this document is in no folder.".to_owned();
    };
    // A document of no name of its own is in no folder either.
    let stem = path
        .file_stem()
        .map_or_default(|stem| stem.to_string_lossy().into_owned());
    let text = written_out(&information, metadata.as_ref());
    match crate::saving::write_new(
        directory,
        &format!("{stem} - what is known.txt"),
        text.as_bytes(),
        Some(path),
    ) {
        Ok(to) => format!("The list is in {}.", crate::place::shown(&to)),
        Err(refused) => format!("The list was not saved: {refused}"),
    }
}

/// The command that says `value` of the document under `key`, or takes the entry out. Words that are
/// none take it out too: a field emptied says nothing.
#[must_use]
pub fn say(key: &str, value: Option<&str>) -> Command {
    Command::Edit(Edit::SetInformation {
        key: key.to_owned(),
        value: value
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned),
    })
}

/// The command a press on a row of *About* sends, where a command is all it takes.
#[must_use]
pub fn command(action: &RowAction) -> Option<Command> {
    match action {
        RowAction::Say { key, value } => Some(say(key, value.as_deref())),
        RowAction::TakeOutKnown(name) => {
            Some(Command::Edit(Edit::TakeOutMetadata { name: name.clone() }))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use pdf_model::xmp::Name;

    use super::*;

    fn packet(properties: &[(&str, &str, Value)]) -> Xmp {
        Xmp::from_properties(
            properties
                .iter()
                .map(|(namespace, local, value)| {
                    let name = Name {
                        namespace: (*namespace).to_owned(),
                        local: (*local).to_owned(),
                    };
                    (name, value.clone())
                })
                .collect(),
        )
    }

    const DC: &str = "http://purl.org/dc/elements/1.1/";

    /// The four stand there whether the file says them or not, and a file that says one thing twice in
    /// two ways is asked about.
    #[test]
    fn the_four_are_fields_and_two_answers_are_asked_about() {
        let information = Information {
            title: Some("The old one".to_owned()),
            author: Some("A. One, B. Two".to_owned()),
            ..Information::default()
        };
        let metadata = Ok(packet(&[
            (
                DC,
                "title",
                Value::Alt(vec![(None, "The new one".to_owned())]),
            ),
            (
                DC,
                "creator",
                Value::Seq(vec!["A. One".to_owned(), "B. Two".to_owned()]),
            ),
        ]));
        let rows = rows(&information, Some(&metadata), None);
        let labels: Vec<_> = rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Title:",
                "Author:",
                "Subject:",
                "Keywords:",
                ALL_THAT_IS_KNOWN
            ]
        );
        assert_eq!(rows[0].children.len(), 3, "the question and two answers");
        assert!(rows[0].expanded);
        assert_eq!(
            rows[0].children[2].action,
            RowAction::Say {
                key: "Title".to_owned(),
                value: Some("The new one".to_owned())
            }
        );
        assert!(
            rows[1].children.is_empty(),
            "two spellings of one list of names"
        );
        assert_eq!(rows[2].detail.as_deref(), Some(SAYS_NOTHING));
        assert!(
            !rows[4].expanded,
            "all that is known is opened by whoever asks"
        );
    }

    /// The page's largest line is put into the field, and not into the document.
    #[test]
    fn a_title_nobody_gave_is_offered_from_the_page() {
        for title in [
            None,
            Some(""),
            Some("Microsoft Word - Document1"),
            Some("letter.doc"),
        ] {
            assert!(needs_a_title(title), "{title:?}");
        }
        assert!(!needs_a_title(Some("A Letter to the Doctor")));
        let rows = rows(&Information::default(), None, Some("A Letter"));
        assert_eq!(
            rows[0].children[0].action,
            RowAction::Type {
                key: "Title".to_owned(),
                value: "A Letter".to_owned()
            }
        );
    }

    /// Every thing either place holds is one row, one both hold is one row too, and none is named as the
    /// format names it.
    #[test]
    fn everything_known_is_listed_once_in_words() {
        let information = Information {
            title: Some("One".to_owned()),
            producer: Some("A printer".to_owned()),
            own: vec![("PTEX_Fullbanner".to_owned(), "pdfTeX".to_owned())],
            ..Information::default()
        };
        let metadata = Ok(packet(&[
            (DC, "title", Value::Alt(vec![(None, "One".to_owned())])),
            (DC, "publisher", Value::Bag(vec!["A house".to_owned()])),
        ]));
        let text = written_out(&information, Some(&metadata));
        assert_eq!(
            text,
            "Title: One\nMade into a PDF by: A printer\nPTEX Fullbanner: pdfTeX\nPublisher: A house\n"
        );
    }
}
