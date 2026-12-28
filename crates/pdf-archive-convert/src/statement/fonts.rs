//! The statement's entries for the font row: each page this conversion photographed and each face
//! it embedded with a loss, as the report records them (`doc/rfc/0014` section 4,
//! `doc/questions/A717`, `doc/adr/2600`).
//!
//! `fonts/font-programs-embedded` resolves to one `discard` carrying the font bundle, and the
//! report already holds that bundle one record at a time: a [`PhotographedPage`] for each page
//! replaced by a photograph of itself, and a [`SubstitutedFont`] for each face embedded with a
//! loss. The page lists those records and nothing else, so each fact on it is of one of three
//! kinds: computed from the source (a page's number, a font's `/BaseFont` and resource name, an
//! optional content group's `/Name`, how many structure leaves named the page), a constant of this
//! program (the resolution, a requirement's identifier), or this file's fixed line for a loss word.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use pdf_archive::{Target, table};

use super::super::Loss;
use super::super::config::{STATED_FONTS, Statement};
use super::super::fonts::{PhotographedPage, SubstitutedFont};
use super::{MOST_STATED_OBJECTS, MOST_STATEMENT_BYTES, STATEMENT_TOO_LONG, TOO_MANY_STATED};

/// What the font row's statement lists: the report's own records, with what the row says was
/// tried before the loss.
pub(crate) struct FontsStated<'a> {
    /// Every page the conversion photographed, in the report's order.
    pub(crate) pages: &'a [PhotographedPage],
    /// Every face the conversion embedded; those whose embedding lost nothing are not listed.
    pub(crate) faces: &'a [SubstitutedFont],
    /// What the row says was tried before the loss.
    pub(crate) asked: &'a Statement,
}

impl FontsStated<'_> {
    /// The faces the page lists: those whose embedding incurred a loss.
    fn faces_lost(&self) -> impl Iterator<Item = &SubstitutedFont> {
        self.faces.iter().filter(|face| !face.losses.is_empty())
    }

    /// How many entries the page gives the row: one per page photographed and one per face lost.
    pub(crate) fn listed(&self) -> usize {
        self.entries_of_pages()
            .len()
            .saturating_add(self.faces_lost().count())
    }

    /// The photographed pages, one entry for all that lost the same: a book of them is a few
    /// entries, however many pages it has (ADR 9977).
    fn entries_of_pages(&self) -> Vec<Pages<'_>> {
        let mut entries: Vec<Pages<'_>> = Vec::new();
        for page in self.pages {
            let losses = page.losses();
            match entries.iter_mut().find(|entry| entry.losses == losses) {
                Some(entry) => entry.pages.push(page),
                None => entries.push(Pages {
                    losses,
                    pages: vec![page],
                }),
            }
        }
        entries
    }
}

/// The photographed pages that lost the same.
struct Pages<'a> {
    /// What each of them lost.
    losses: Vec<Loss>,
    /// The pages, in the report's order.
    pages: Vec<&'a PhotographedPage>,
}

/// How many names, ranges of pages or lines of one kind an entry writes before it counts the rest,
/// which the run's report names. A page that lists a book's every page lists nothing a reader finds.
const MOST_OF_A_KIND: usize = 64;

impl Pages<'_> {
    /// The entry's own lines, after its heading.
    fn write(&self, out: &mut String) -> Result<(), &'static str> {
        // Writing into a `String` cannot fail, so each `write!` result is discarded deliberately.
        let _ = writeln!(
            out,
            "   Page: {}",
            counted(
                &self.ranges(),
                "more, which the report of the conversion names"
            )
        );
        losses(out, self.losses.iter().copied())?;
        named(
            out,
            "Fonts not drawn",
            self.pages.iter().flat_map(|page| &page.fonts),
        )?;
        named(
            out,
            "Content stream requirements answered",
            self.pages.iter().flat_map(|page| &page.requirements),
        )?;
        let unnamed = |as_unknown: bool| {
            self.pages
                .iter()
                .filter(|page| page.unknown_characters == as_unknown)
                .fold(0_usize, |sum, page| sum.saturating_add(page.unnamed_codes))
        };
        for (count, where_they_are) in [
            (unnamed(false), "and so not under the photograph"),
            (
                unnamed(true),
                "each under the photograph as U+FFFD, which says that the character is unknown",
            ),
        ] {
            if count > 0 {
                let _ = writeln!(
                    out,
                    "   Characters shown that the file gives no Unicode value, {where_they_are}: \
                     {count}"
                );
            }
        }
        fonts_of_codes(
            out,
            "Fonts they are shown in",
            self.pages.iter().flat_map(|page| &page.unnamed_in),
        )?;
        self.write_counted_on(out)?;
        let unread = self.pages.iter().filter(|page| page.text_unread).count();
        if unread > 0 {
            let _ = writeln!(
                out,
                "   Pages with text whose character codes were not read, and so not under the \
                 photograph: {unread}"
            );
        }
        let annotations = self.pages.iter().fold(0_usize, |sum, page| {
            sum.saturating_add(page.annotations_drawn)
        });
        if annotations > 0 {
            let _ = writeln!(
                out,
                "   Annotations that stay, drawn into the photograph, with an appearance that draws \
                 nothing: {annotations}"
            );
        }
        let states = self.pages.iter().fold(0_usize, |sum, page| {
            sum.saturating_add(page.states_emptied.len())
        });
        if states > 0 {
            let _ = writeln!(
                out,
                "   Appearance states of theirs that no page shows, which held a fault and draw \
                 nothing any more: {states}"
            );
        }
        let mut lines = 0_usize;
        for page in self.pages.iter().filter(|page| !page.missing.is_empty()) {
            lines = lines.saturating_add(1);
            if lines > MOST_OF_A_KIND {
                continue;
            }
            let label = format!("Not drawn on page {}", page.page);
            named(out, &label, page.missing.iter())?;
        }
        if let Some(more @ 1..) = lines.checked_sub(MOST_OF_A_KIND) {
            let _ = writeln!(out, "   Not drawn in part: {more} more pages");
        }
        let leaves = self.pages.iter().fold(0_usize, |sum, page| {
            sum.saturating_add(page.structure_leaves)
        });
        if leaves > 0 {
            let _ = writeln!(out, "   Structure tree leaves taken out: {leaves}");
        }
        self.write_groups(out)
    }

    /// The characters under the photographs that this viewer counted on to, and their fonts (ADR 10626).
    fn write_counted_on(&self, out: &mut String) -> Result<(), &'static str> {
        let counted = self.pages.iter().fold(0_usize, |sum, page| {
            sum.saturating_add(page.counted_codes())
        });
        if counted > 0 {
            let _ = writeln!(
                out,
                "   Characters under the photograph that this viewer counted on to, past the last code \
                 a range of a ToUnicode map defines: {counted}"
            );
        }
        fonts_of_codes(
            out,
            "Fonts of the characters counted on to",
            self.pages.iter().flat_map(|page| &page.counted_in),
        )
    }

    /// The pages as ranges, each with the resolution its pictures have.
    fn ranges(&self) -> Vec<String> {
        let mut ranges: Vec<(usize, usize, u16)> = Vec::new();
        for page in &self.pages {
            match ranges.last_mut() {
                Some((_, last, dots))
                    if *dots == page.dots_per_inch && last.saturating_add(1) == page.page =>
                {
                    *last = page.page;
                }
                _ => ranges.push((page.page, page.page, page.dots_per_inch)),
            }
        }
        ranges
            .into_iter()
            .map(|(first, last, dots)| {
                let sharp = if dots == 0 {
                    "less than 1 dpi".to_owned()
                } else {
                    format!("{dots} dpi")
                };
                if first == last {
                    format!("{first}, photographed at {sharp}")
                } else {
                    format!("{first} to {last}, photographed at {sharp}")
                }
            })
            .collect()
    }

    /// The optional content groups the pages' content named. A group's state is the document's, so
    /// it is the same on every page and is written once.
    fn write_groups(&self, out: &mut String) -> Result<(), &'static str> {
        let fixed: Vec<_> = self
            .pages
            .iter()
            .filter_map(|page| page.optional_content.as_ref())
            .collect();
        if fixed.is_empty() {
            return Ok(());
        }
        let mut words = Vec::new();
        let mut seen = BTreeSet::new();
        for group in fixed.iter().flat_map(|fixed| &fixed.groups) {
            if !seen.insert((&group.name, group.drawn)) {
                continue;
            }
            within(out, &group.name)?;
            words.push(format!(
                "\"{}\" {}",
                super::escaped(&group.name),
                group.state_word()
            ));
        }
        out.push_str("   Optional content groups fixed as drawn: ");
        if words.is_empty() {
            out.push_str("none named");
        } else {
            out.push_str(&counted(&words, "more"));
        }
        let left_out = fixed.iter().map(|fixed| fixed.left_out).max().unwrap_or(0);
        if left_out > 0 {
            let _ = write!(out, " and {left_out} more");
        }
        out.push('\n');
        Ok(())
    }
}

/// `words` with commas between, the ones past [`MOST_OF_A_KIND`] counted.
fn counted(words: &[String], rest: &str) -> String {
    let mut out = words
        .iter()
        .take(MOST_OF_A_KIND)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    if let Some(more @ 1..) = words.len().checked_sub(MOST_OF_A_KIND) {
        let _ = write!(out, " and {more} {rest}");
    }
    out
}

/// Why a loss the font row's page has no line for is not stated.
const NOT_A_FONT_LOSS: &str = "the statement of what this conversion removed was asked to list a \
     loss the font row's page has no line for, so no statement page is composed";

/// The one line each loss of the font bundle is described by on the page.
///
/// Fixed here rather than taken from [`Loss::describe`], whose sentences speak to the person
/// running a conversion; the page speaks to a reader of the archive, about the page or the font in
/// front of it.
const fn line(loss: Loss) -> Option<&'static str> {
    Some(match loss {
        Loss::TextAsImage => {
            "the page is a photograph of itself as this viewer drew it, and the text of a font no \
             reader can name is blank as this viewer left it"
        }
        Loss::PageAsImage => {
            "the page is a photograph of itself as this viewer drew it, so its letters and lines \
             are pixels; its text lies at its place under the photograph, invisible"
        }
        Loss::TaggingOfPhotographedPages => {
            "the structure tree's leaves that named the page were taken out of the tree with the \
             page's content"
        }
        Loss::OptionalContentOfPhotographedPages => {
            "the page was drawn in the configuration this viewer shows, so each optional content \
             group its content named is fixed in the state it was drawn in"
        }
        Loss::PictureIncomplete => {
            "this viewer could not draw everything the page asks for, and the photograph lacks what \
             it could not"
        }
        Loss::MachineFace => {
            "the font is drawn in the shapes of a face this program ships, at the widths the file \
             states, where this viewer drew it from a face of its own machine"
        }
        Loss::SubstituteStretch => {
            "the font is drawn in the face embedded for it at that face's own widths, where this \
             viewer narrowed it to the widths the file states"
        }
        Loss::GlyphsFromToUnicode => {
            "the font's codes are drawn with the glyphs a face holds for the characters its \
             ToUnicode map states, the face this program ships or the face of this machine's \
             the viewer drew it from"
        }
        Loss::UnknownCharacter => {
            "no character was found for some of the codes shown in the font, and its \
             ToUnicode map holds U+FFFD for each of them, which says that the character is unknown"
        }
        Loss::CountedCharacter => {
            "some of the codes shown in the font lie past the last one a range of its ToUnicode map \
             defines, and the character this viewer counted on to is written for each of them"
        }
        Loss::LayoutFromThisViewer => {
            "the file states no widths for the font, and the widths written are the layout this \
             viewer drew it with"
        }
        Loss::UnreadableProgram => {
            "the file's program for the font could not be read and no substitute face could be \
             reached, so this viewer drew its text as nothing, and the program written draws that \
             nothing at the widths the file states"
        }
        Loss::RefusedMapAsDrawn => {
            "the font named its glyphs through a CIDToGIDMap the standard does not admit, so this \
             viewer drew its text as nothing, and the program written draws that nothing at the \
             widths the file states"
        }
        _ => return None,
    })
}

/// The fonts `codes` are counted in, under `what`, each with how many of them over every page.
fn fonts_of_codes<'a>(
    out: &mut String,
    what: &str,
    codes: impl Iterator<Item = &'a (String, usize)>,
) -> Result<(), &'static str> {
    let mut sums: BTreeMap<&String, usize> = BTreeMap::new();
    for (font, shown) in codes {
        let sum = sums.entry(font).or_default();
        *sum = sum.saturating_add(*shown);
    }
    let fonts: Vec<String> = sums
        .into_iter()
        .map(|(font, shown)| format!("{font} ({shown})"))
        .collect();
    named(out, what, fonts.iter())
}

/// Writes the font row's entries after the `listed_before` the statement already holds, numbered
/// on from them, or returns the bound the text would pass.
///
/// Each `/BaseFont`, resource name and group name is the file's bytes, written under the
/// statement's `<U+XXXX>` rule ([`super::escaped`]), and each is held to
/// [`MOST_STATEMENT_BYTES`] before it is written.
pub(crate) fn entries(
    out: &mut String,
    target: Target,
    stated: &FontsStated<'_>,
    listed_before: usize,
) -> Result<(), &'static str> {
    if listed_before.saturating_add(stated.listed()) > MOST_STATED_OBJECTS {
        return Err(TOO_MANY_STATED);
    }
    let requirement = table::requirements().find(|requirement| requirement.id == STATED_FONTS);
    let citation = requirement
        .and_then(|requirement| requirement.clauses.citation(target))
        .unwrap_or_default();
    let asks = requirement.map_or("", |requirement| requirement.asks);
    let mut index = listed_before;
    for pages in stated.entries_of_pages() {
        index = index.saturating_add(1);
        heading(out, index, &citation, asks)?;
        pages.write(out)?;
        tried(out, stated.asked);
    }
    for face in stated.faces_lost() {
        index = index.saturating_add(1);
        heading(out, index, &citation, asks)?;
        within(out, &face.requested)?;
        within(out, &face.resource)?;
        let _ = writeln!(
            out,
            "   Font: {} (resource {})",
            super::escaped(&face.requested),
            super::escaped(&face.resource)
        );
        losses(out, face.losses.iter())?;
        if let Some(left) = &face.machine_face_left {
            let _ = writeln!(out, "   {}", super::escaped(&left.describe()));
        }
        tried(out, stated.asked);
    }
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    Ok(())
}

/// An entry's number, requirement and `asks` sentence, once the text so far is within its bound.
fn heading(out: &mut String, index: usize, citation: &str, asks: &str) -> Result<(), &'static str> {
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    let _ = write!(
        out,
        "\n{index}. Requirement: {STATED_FONTS} ({citation})\n   Asks: {asks}\n"
    );
    Ok(())
}

/// One `Loss:` line per loss, each its word and this file's line for it.
fn losses(out: &mut String, losses: impl Iterator<Item = Loss>) -> Result<(), &'static str> {
    for loss in losses {
        let line = line(loss).ok_or(NOT_A_FONT_LOSS)?;
        let _ = writeln!(out, "   Loss: {}, {line}", loss.word());
    }
    Ok(())
}

/// A labelled list of the file's names, each once, written only where it names any.
fn named<'a>(
    out: &mut String,
    label: &str,
    names: impl Iterator<Item = &'a String>,
) -> Result<(), &'static str> {
    let mut seen = BTreeSet::new();
    let mut words = Vec::new();
    for name in names {
        if seen.insert(name) {
            within(out, name)?;
            words.push(super::escaped(name));
        }
    }
    if !words.is_empty() {
        let _ = writeln!(out, "   {label}: {}", counted(&words, "more"));
    }
    Ok(())
}

/// What the row says was tried before the loss, as the embedded-file entry states it.
fn tried(out: &mut String, asked: &Statement) {
    match &asked.before {
        Some(step) => {
            let _ = writeln!(out, "   Tried before: {step}");
        }
        None => out.push_str("   Tried before: no step\n"),
    }
    for (step, why) in &asked.skipped {
        let _ = writeln!(out, "   Not admitted at this target: {step}, because {why}");
    }
}

/// Whether the text so far and one more of the file's names, whose escaped form is at most eight
/// bytes a byte, still fit the statement's bound.
fn within(out: &str, name: &str) -> Result<(), &'static str> {
    if out.len() > MOST_STATEMENT_BYTES || name.len() > MOST_STATEMENT_BYTES / 8 {
        return Err(STATEMENT_TOO_LONG);
    }
    Ok(())
}
