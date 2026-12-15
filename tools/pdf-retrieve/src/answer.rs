//! Every question the program answers, and the answer as it prints it: **one function, which the
//! confined worker runs and `--in-process` runs**, so that the two routes differ in the process
//! alone and an answer is the same bytes whichever process wrote it (ADRs 7597, 7629).
//!
//! The question is read from the words after the path, in [`Question::parse`], and the broker
//! reads it before any worker starts — a word that names no question is said without one — then
//! hands the same words across, for the worker to read the same way.

use crate::json::Value;
use crate::{Error, Item, Note, PageText, Retrieval, SectionText, Wanted};

/// What the program was asked.
#[derive(Debug, Clone)]
pub enum Question {
    /// A question about what the document says, which [`Retrieval`] answers.
    Read(Reading),
    /// Whether the document conforms to a part and level of ISO 19005, which the validator answers.
    ArchiveCheck(pdf_archive::Target),
}

/// A question [`Retrieval`] answers.
#[derive(Debug, Clone)]
pub enum Reading {
    /// What the file is: its pages, and how much of it is addressable.
    Document,
    /// §12.3.3's outline, as the tree it is.
    Outline,
    /// Every addressable section, flat, with the pages each occupies.
    Sections,
    /// §14.7's structure tree, flat, with the text each element marked.
    Structure,
    /// One page's text.
    Page(usize, Wanted),
    /// Every page's text, in one answer.
    Text(Wanted),
    /// One section's text.
    Section(String, Wanted),
}

/// Why the words name no question.
#[derive(Debug, thiserror::Error)]
pub enum Unasked {
    /// A word in the first position that names no question.
    #[error("no such question: {0:?}")]
    Question(String),
    /// A word that names no PDF/A target.
    #[error("no such PDF/A target: {0:?} — try 2b, 2u, 2a, 4, 4f or 4e")]
    Target(String),
}

/// The one flag that takes a value of its own rather than being a switch.
const VALUED: &str = "--subtype";

impl Question {
    /// The question `command` names, with `rest`, the words after the path.
    ///
    /// # Errors
    ///
    /// [`Unasked`]: the command names no question, or `archive-check`'s word no target.
    pub fn parse(command: &str, rest: &[String]) -> Result<Self, Unasked> {
        let flag = |name: &str| rest.iter().any(|argument| argument == name);
        let value = |name: &str| {
            rest.iter()
                .position(|argument| argument == name)
                .map_or_else(
                    || {
                        rest.iter()
                            .find_map(|argument| argument.strip_prefix(&format!("{name}=")))
                            .map(str::to_owned)
                    },
                    |at| rest.get(at.saturating_add(1)).cloned(),
                )
        };
        // The one positional argument after the path, which is a page number, an address or a
        // target. `--subtype` is the only flag that takes a separate value, so a word right after
        // it is that flag's and not this one's — stated as the one exception rather than as a
        // rule about flags in general, because every other flag here is a bare switch.
        let subject = rest
            .iter()
            .enumerate()
            .filter(|(at, _)| {
                at.checked_sub(1)
                    .and_then(|before| rest.get(before))
                    .is_none_or(|before| before != VALUED)
            })
            .map(|(_, argument)| argument)
            .find(|argument| !argument.starts_with("--"))
            .cloned()
            .unwrap_or_default();
        // `--subtype` implies `--annotations`, which `Wanted::wants_annotations` states once.
        let subtypes: Vec<String> =
            value(VALUED).map_or_default(|list| list.split(',').map(str::to_owned).collect());
        let wanted = Wanted {
            annotations: flag("--annotations"),
            subtypes,
            drop_artifacts: flag("--no-artifacts"),
            logical: flag("--logical"),
        };
        Ok(Self::Read(match command {
            "document" => Reading::Document,
            "outline" => Reading::Outline,
            "sections" => Reading::Sections,
            "structure" => Reading::Structure,
            "page" => Reading::Page(subject.parse().unwrap_or_default(), wanted),
            "text" => Reading::Text(wanted),
            "section" => Reading::Section(subject, wanted),
            "archive-check" => return Ok(Self::ArchiveCheck(target(&subject)?)),
            _ => return Err(Unasked::Question(command.to_owned())),
        }))
    }
}

/// The PDF/A target a word names; no word is part 4 with no flavour, `archive-check`'s default.
fn target(word: &str) -> Result<pdf_archive::Target, Unasked> {
    if word.is_empty() {
        return Ok(pdf_archive::Target::Four(pdf_archive::Flavour::Plain));
    }
    pdf_archive::Target::parse(word).ok_or_else(|| Unasked::Target(word.to_owned()))
}

/// The answer to `question` about `document`, as the program prints it.
///
/// # Errors
///
/// [`Error::NoSuchPage`] and [`Error::NoSuchSection`]: the question addresses what the document
/// does not hold.
pub fn answer(document: pdf_syntax::Document, question: &Question) -> Result<String, Error> {
    match question {
        Question::ArchiveCheck(target) => Ok(archive(&document, *target)),
        Question::Read(reading) => retrieved(&Retrieval::over(document), reading),
    }
}

/// The answer to a question [`Retrieval`] answers.
fn retrieved(retrieval: &Retrieval, reading: &Reading) -> Result<String, Error> {
    let answer = match reading {
        Reading::Document => document(retrieval),
        Reading::Outline => outline(retrieval),
        Reading::Sections => sections(retrieval),
        Reading::Structure => structure(retrieval),
        Reading::Page(index, wanted) => page(&retrieval.page(*index, wanted)?),
        Reading::Text(wanted) => Value::Array(
            (0..retrieval.page_count())
                .map(|index| {
                    retrieval
                        .page(index, wanted)
                        .map_or(Value::Null, |read| page(&read))
                })
                .collect(),
        ),
        Reading::Section(address, wanted) => section(&retrieval.section(address, wanted)?),
    };
    Ok(answer.render())
}
/// Whether a document conforms to a part and level of ISO 19005, and what the answer covers, as
/// [`pdf_archive::Report::to_json`] writes it: schema `pdf-archive-report/1`.
///
/// # Why the answer is not a boolean
///
/// ISO 19005-2 section 6.6.4 and ISO 19005-4 section 6.7.3 both close by saying that the `pdfaid`
/// properties do not themselves determine conformance — the determination is made against clause 5.
/// So this reports what was *checked*, what failed and where, and **which requirements were not
/// checked at all**, which `doc/questions/Q20` makes the discipline this crate lives by: a clean
/// verdict that did not say what it was clean over would be indistinguishable from a complete one.
///
/// # Why the validator writes it
///
/// One report, one schema: the validator's own writer carries every judgement, the cut where a
/// bound stopped the reading, and the ecosystem's tolerance of each failed place (ADR 7509), and a
/// test in `pdf-archive` holds it to the text report. A second shape here would have to follow
/// each of those by hand (ADR 7565).
///
/// A non-conforming document is an answer rather than an error, so the exit status stays zero
/// and the verdict is in the JSON, whatever tolerance a failed place carries. A caller wanting a
/// shell test reads `verdict`.
fn archive(document: &pdf_syntax::Document, target: pdf_archive::Target) -> String {
    let mut answer = pdf_archive::check(document, target).to_json();
    // A line of its own, as every other answer is printed.
    answer.push('\n');
    answer
}

/// What the file is, and how much of it can be addressed.
fn document(retrieval: &Retrieval) -> Value {
    let sections = retrieval.sections();
    Value::Object(vec![
        ("pages".to_owned(), Value::count(retrieval.page_count())),
        (
            "outline_items".to_owned(),
            Value::count(retrieval.outline().visible_count()),
        ),
        ("sections".to_owned(), Value::count(sections.len())),
        (
            "numbered_sections".to_owned(),
            Value::count(
                sections
                    .iter()
                    .filter(|section| section.number.is_some())
                    .count(),
            ),
        ),
        (
            "first_page_label".to_owned(),
            Value::optional(retrieval.label(0)),
        ),
    ])
}

/// §12.3.3's outline as a tree, each item with the page it goes to.
fn outline(retrieval: &Retrieval) -> Value {
    // The flat sections carry the resolved page, so the tree is drawn from them by depth: an
    // item deeper than the one before it is that item's child. Rebuilding the nesting here
    // rather than re-resolving every destination is the same arithmetic `Outline::section_at`
    // avoids, one level up.
    Value::Array(
        retrieval
            .sections()
            .iter()
            .map(|section| {
                Value::Object(vec![
                    ("depth".to_owned(), Value::count(section.depth)),
                    ("number".to_owned(), Value::optional(section.number.clone())),
                    ("title".to_owned(), Value::text(section.title.clone())),
                    ("page".to_owned(), Value::count(section.first_page)),
                ])
            })
            .collect(),
    )
}

/// Every addressable section, with the pages it occupies.
fn sections(retrieval: &Retrieval) -> Value {
    Value::Array(
        retrieval
            .sections()
            .iter()
            .map(|section| {
                Value::Object(vec![
                    ("number".to_owned(), Value::optional(section.number.clone())),
                    ("title".to_owned(), Value::text(section.title.clone())),
                    ("depth".to_owned(), Value::count(section.depth)),
                    ("first_page".to_owned(), Value::count(section.first_page)),
                    ("last_page".to_owned(), Value::count(section.last_page)),
                    (
                        "ends_at".to_owned(),
                        Value::optional(section.ends_at.clone()),
                    ),
                ])
            })
            .collect(),
    )
}

/// §14.7's structure tree, with the text under each element.
///
/// A document that states no tree answers with `null` rather than with an empty array: §14.7.1
/// makes tagging optional, and "this document says nothing about its own structure" and "this
/// document's structure is empty" are different facts about a file.
fn structure(retrieval: &Retrieval) -> Value {
    let Some(structure) = retrieval.structure() else {
        return Value::Null;
    };
    Value::Object(vec![
        ("truncated".to_owned(), Value::Bool(structure.truncated)),
        (
            "items".to_owned(),
            Value::Array(
                structure
                    .items
                    .iter()
                    .map(|item| match item {
                        Item::Element {
                            depth,
                            kind,
                            stated,
                            page,
                        } => Value::Object(vec![
                            ("depth".to_owned(), Value::count(*depth)),
                            ("type".to_owned(), Value::optional(kind.clone())),
                            ("stated".to_owned(), Value::optional(stated.clone())),
                            ("page".to_owned(), page.map_or(Value::Null, Value::count)),
                        ]),
                        Item::Text { depth, page, text } => Value::Object(vec![
                            ("depth".to_owned(), Value::count(*depth)),
                            ("page".to_owned(), Value::count(*page)),
                            ("text".to_owned(), Value::text(text.clone())),
                        ]),
                    })
                    .collect(),
            ),
        ),
    ])
}

/// One page.
fn page(read: &PageText) -> Value {
    Value::Object(vec![
        ("page".to_owned(), Value::count(read.index)),
        ("label".to_owned(), Value::optional(read.label.clone())),
        ("order".to_owned(), Value::text(read.order.as_str())),
        ("complete".to_owned(), Value::Bool(read.complete)),
        (
            "unsupported".to_owned(),
            Value::Array(read.unsupported.iter().cloned().map(Value::Text).collect()),
        ),
        ("readback".to_owned(), shortfall(read.shortfall)),
        ("text".to_owned(), Value::text(read.text.clone())),
        ("annotations".to_owned(), notes(&read.annotations)),
    ])
}

/// What a page's or a section's codes cost the text beside it.
///
/// A count and never a refusal: ISO 32000-2 §9.10.2's own closing sentence is that where its
/// methods fail "there is no way to determine what the character code represents", so a code in
/// `unnamed` is an answer the standard gives rather than something this program failed to do — it
/// may not join `unsupported`, and a caller quoting the text still has to be able to see it.
/// `missing_glyphs` is the other direction and *is* a loss on the page; `blank_glyphs` is not one
/// at all, because a glyph the program describes as empty is how every font stores a space
/// (ADR 0270). ADR 0422.
///
/// `upright_vertical_forms` is a fourth thing again and is about the *shape* rather than about the
/// text: the character is there and reads back correctly, and the substituted face drew it
/// standing up where §9.7.5.1's NOTE says the producer's CID asked for a vertical form. A caller
/// extracting text is unaffected by it, which is exactly why it is reported here as its own
/// number rather than folded into either of the two above (ADR 0764).
fn shortfall(counts: pdf_model::content::Shortfall) -> Value {
    let pdf_model::content::Shortfall {
        unnamed,
        without_a_glyph,
        reaching_a_blank_glyph,
        without_a_vertical_form,
    } = counts;
    Value::Object(vec![
        ("unnamed".to_owned(), Value::count(unnamed.total())),
        (
            "unnamed_by_method".to_owned(),
            Value::Object(vec![
                (
                    "empty_mapping".to_owned(),
                    Value::count(unnamed.empty_mapping),
                ),
                (
                    "incomplete_to_unicode".to_owned(),
                    Value::count(unnamed.incomplete_to_unicode),
                ),
                (
                    "unlisted_name".to_owned(),
                    Value::count(unnamed.unlisted_name),
                ),
                ("unnamed_cid".to_owned(), Value::count(unnamed.unnamed_cid)),
                (
                    "unaddressable_cid".to_owned(),
                    Value::count(unnamed.unaddressable_cid),
                ),
                (
                    "unnamed_glyph".to_owned(),
                    Value::count(unnamed.unnamed_glyph),
                ),
            ]),
        ),
        ("missing_glyphs".to_owned(), Value::count(without_a_glyph)),
        (
            "blank_glyphs".to_owned(),
            Value::count(reaching_a_blank_glyph),
        ),
        (
            "upright_vertical_forms".to_owned(),
            Value::count(without_a_vertical_form),
        ),
    ])
}

/// One section.
fn section(read: &SectionText) -> Value {
    Value::Object(vec![
        (
            "number".to_owned(),
            Value::optional(read.section.number.clone()),
        ),
        ("title".to_owned(), Value::text(read.section.title.clone())),
        (
            "pages".to_owned(),
            Value::Array(read.pages.iter().copied().map(Value::count).collect()),
        ),
        (
            "ends_at".to_owned(),
            Value::optional(read.section.ends_at.clone()),
        ),
        ("order".to_owned(), Value::text(read.order.as_str())),
        ("trimmed_start".to_owned(), Value::Bool(read.trimmed_start)),
        ("trimmed_end".to_owned(), Value::Bool(read.trimmed_end)),
        ("complete".to_owned(), Value::Bool(read.complete)),
        (
            "unsupported".to_owned(),
            Value::Array(read.unsupported.iter().cloned().map(Value::Text).collect()),
        ),
        ("readback".to_owned(), shortfall(read.shortfall)),
        (
            "words".to_owned(),
            Value::count(read.text.split_whitespace().count()),
        ),
        ("text".to_owned(), Value::text(read.text.clone())),
        ("annotations".to_owned(), notes(&read.annotations)),
    ])
}

/// A list of annotations.
fn notes(notes: &[Note]) -> Value {
    Value::Array(
        notes
            .iter()
            .map(|note| {
                Value::Object(vec![
                    ("page".to_owned(), Value::count(note.page)),
                    ("subtype".to_owned(), Value::text(note.subtype.clone())),
                    ("title".to_owned(), Value::optional(note.title.clone())),
                    ("subject".to_owned(), Value::optional(note.subject.clone())),
                    ("created".to_owned(), Value::optional(note.created.clone())),
                    ("covers".to_owned(), Value::optional(note.covers.clone())),
                    (
                        "contents".to_owned(),
                        Value::optional(note.contents.clone()),
                    ),
                ])
            })
            .collect(),
    )
}
