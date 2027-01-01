//! A page whose `Adobe-Identity` text no reader can name, photographed as the window draws it
//! (owner answer A570's second remedy, ADR 2394).
//!
//! # What is missing, and why no font answers it
//!
//! ISO 32000-2 §9.7.5.2:
//!
//! > The Identity-H and Identity-V CMaps shall not be used with a non-embedded font.
//!
//! Under `Identity` ordering a CID indexes the glyphs of the program that defined it (§9.7.4.2), and
//! that program is not in the file. Re-keying (`super::rekeyed`) answers the half whose `/ToUnicode`
//! states a character for every code; this module is the other half — no map, or a map that names
//! nothing the page shows. **It chooses no font**, because the font is not the missing piece: the
//! per-CID correspondence is, and assigning glyphs to the numbers without it would invent which
//! character each number names. So the page is photographed instead: the window's own rendering,
//! the marks it cannot draw left blank exactly as the window leaves them (ADR 0270), written as one
//! image covering the page. Its worth is salvage — the graphics, the images and every other mark
//! the window draws survive as pixels, where a refusal archives nothing.
//!
//! # The owner's gate, and how it is decided
//!
//! A570: without any wider permission the picture is taken only where the page's text was never
//! machine-readable. The page is interpreted once, with its annotations left out, because they stay
//! annotations and keep whatever they carry; that one interpretation is the evidence for the gate,
//! the picture and the text under it, so what was judged is what was drawn. The page is refused by
//! name where:
//!
//! - **its readback names any character** — §9.10.2's mapping, §14.9.4's replacement text, any font
//!   on the page: its letters would become pixels;
//! - **the interpreter reports anything but the fonts it could not draw**, unless the profile
//!   authorised [`crate::Loss::PictureIncomplete`] (below);
//! - **the document states a structure tree** (§14.7), whose content items would be left pointing
//!   at marked content no longer on the page, unless the profile authorised
//!   [`crate::Loss::TaggingOfPhotographedPages`] (below), **or optional content** (§8.11),
//!   whose other configurations a photograph of one would discard, unless the profile authorised
//!   [`crate::Loss::OptionalContentOfPhotographedPages`] (below).
//!
//! # The wider gate (A694 item 1)
//!
//! Where the profile authorises [`crate::Loss::PageAsImage`], the first condition is lifted and two
//! populations join the pages photographed: a page showing a font that any route of this program
//! refused to embed a face into, and a page holding a fault of its content stream the target refuses
//! (`super::super::fenced`).
//!
//! # A page drawn in part (ADR 9980)
//!
//! A mark this viewer could not draw is one another reader might, and the picture fixes its absence
//! into the file. That is a loss of its own, [`crate::Loss::PictureIncomplete`]: where the profile
//! accepts it, the page is kept as far as it is drawn, and each thing missing is named. What is
//! missing is decided once, by [`missing_from`]; the report, the history, the statement page and the
//! refusal of a profile that does not take the loss all read that one answer (ADR 10058).
//!
//! # The text under the picture (ADR 9981)
//!
//! Every character the page shows that states a Unicode value lies under the picture at its own
//! place, invisible ([`text_layer`]), so the page is still searched, copied and read aloud. It is
//! the producer's own text as §9.10 reads it: nothing is recognised in the picture, and a code that
//! names no character is counted in the report and left out.
//!
//! # A tagged document (A707)
//!
//! Where the profile also authorises [`crate::Loss::TaggingOfPhotographedPages`], a
//! document that states a structure tree is photographed too, and the tree's leaves that name a
//! photographed page are taken out of it (`super::untagged`): the loss is then exactly the pages
//! the photograph already turned into pixels, and every other page keeps its tags.
//!
//! # A document with optional content (A717)
//!
//! Where the profile also authorises
//! [`crate::Loss::OptionalContentOfPhotographedPages`], a document that states optional
//! content is photographed too, and the photograph bakes in the configuration this viewer shows:
//! the page is interpreted under `pdf_model::view::ViewState::of`, the state the window opens the
//! document in, which is §8.11.4.3's default configuration as §8.11.4.5 applies it for viewing,
//! and never under §8.11.4.4's `Print` usage, because the archive shows what the screen shows (A694
//! item 2). What the photograph discards is each group's other state on that page, so every group
//! the page's content names (`pdf_model::optional_content::groups_referenced_by_content`) is
//! recorded by its `/Name` with the state it was drawn in. The annotations stay annotations with
//! their own `/OC`, the other pages keep their optional content, and `/OCProperties` stays.
//!
//! # Where it is offered
//!
//! At every target but Level A of ISO 19005-2, whose section 6.7 asks a structure tree to describe
//! what a page shows. Level U asks a Unicode value of every character (section 6.2.11.7.2), so there a
//! page is photographed only where each code it shows names one, and the refusal says that Level B
//! asks none.
//!
//! # The picture
//!
//! At [`DOTS_PER_INCH`], over §8.3.2.3's 72 units to the inch — a documented choice, since no clause
//! states a resolution for this, made so that a ten-point line of the text that does draw stays
//! legible on paper. The samples are the oracle backend's, composited onto white by §11.4.7 before
//! they leave it, and are written as `ICCBased` over the shipped sRGB profile: the colour the
//! window showed, which `super::super::default_rgb` explains is what that profile states on this
//! reader. No count of pages and no size stops it: a large page is several images side by side
//! ([`pictures`]), and each page's are encoded as it is drawn. They are placed by the inverse of the page's own transform from default user space
//! (`pdf_model::content::base_transform`), so `/Rotate`, the crop box's origin and `/UserUnit` stay
//! the page's and the annotations keep their places over it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use pdf_archive::survey::SelectedFont;
use pdf_archive::{Level, Target};
use pdf_model::Pages;
use pdf_model::content::ledger::{Ledger, Outcome, ShownFont, Undrawn};
use pdf_model::content::{Interpretation, Unsupported};
use pdf_model::optional_content::{
    OptionalContent, groups_referenced_by, groups_referenced_by_content,
};
use pdf_model::page::ContentIssue;
use pdf_render::{Point, Transform};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::super::decision::{Authorisations, Because, Loss};
use super::super::prepare::{SRGB, Spare, profile_stream};
use super::super::to_unicode::unknown::Counting;
use super::Substitutes;

mod kept;
mod pictures;
mod pieces;
mod text_layer;
mod whole;

use kept::Asked;
pub(in super::super) use kept::Pictures;
use pictures::{Picture, Resolution};
pub(in super::super) use whole::every_page;

/// The resolution a page is photographed at, in dots per inch, unless the document's pictures
/// together would make no file anybody could use (ADR 9979).
pub const DOTS_PER_INCH: u16 = 300;

/// The name the first image goes under in the photographed page's resources; the parts after it
/// are numbered.
const IMAGE: &str = "Photograph";

/// A font the window cannot draw, held until the pages that show it are known.
#[derive(Debug)]
pub(super) struct Deferred {
    /// How a content stream's lookup finds it: its object, or its dictionary as a direct entry.
    asked: super::Asked,
    /// The `/BaseFont` the document states, for the report.
    requested: String,
    /// The refusal the font keeps where no page that shows it can be photographed.
    refusal: Because,
    /// Whether the font states a `/ToUnicode` stream, so that re-keying was tried and refused.
    ///
    /// Such a font's map names characters for some codes as a rule, and where those make the
    /// page's text extractable the re-keying route's own sentence says more than the gate's.
    mapped: bool,
    /// Whether the font is held by the wider gate: some route refused it, and it is photographed
    /// around only where the profile authorised [`crate::Loss::PageAsImage`].
    anywhere: bool,
    /// Whether the blank the font leaves is the loss [`crate::Loss::TextAsImage`] itself: a composite
    /// font held by the narrow gate, whose codes choose glyphs of the program that is missing (ISO
    /// 32000-2 §9.7.4.2), so that no face could stand for it. A simple font's blank is a mark that is
    /// missing, whichever gate holds the font.
    names_no_glyph: bool,
}

/// One page this conversion photographed: what the report and the file's history name.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "a record for the report, which says each of them by itself"
)]
pub struct PhotographedPage {
    /// The page's number, from one.
    pub page: usize,
    /// The fonts on it the window could not draw, by the `/BaseFont` each states.
    pub fonts: Vec<String>,
    /// Those of them this program looked for no face for, because the document shows more refused fonts
    /// than are tried one after another: a face might have gone in.
    pub fonts_not_tried: Vec<String>,
    /// The resolution it was photographed at: [`DOTS_PER_INCH`], or fewer where the pictures of
    /// the document would together have made too large a file.
    pub dots_per_inch: u16,
    /// How many images the picture is written as: one, or the parts of a large page.
    pub parts: usize,
    /// How many of the page's character codes name no character. Every other code's characters lie
    /// invisible under the picture; these are only in it, or lie there as U+FFFD
    /// ([`Self::unknown_characters`]).
    pub unnamed_codes: usize,
    /// How many of those are shown in each font, by its `/BaseFont`, or its resource name where it
    /// states none.
    pub unnamed_in: Vec<(String, usize)>,
    /// Whether the page shows a string none of whose codes this reader read, so that what it says is
    /// not known and is not under the picture.
    pub text_unread: bool,
    /// The codes the page shows whose character under the picture is the one this reader counted on to,
    /// past the last code a range of the font's `/ToUnicode` defines, by the font's name: the loss
    /// [`crate::Loss::CountedCharacter`].
    pub counted_in: Vec<(String, usize)>,
    /// How many characters of the page's text lie off the page, are clipped away or have no size, so that neither
    /// the picture shows them nor the text under it holds them.
    pub unseen_characters: usize,
    /// How many characters of the page's text stand for content this reader could not draw, where
    /// nothing says where on the page that content is, so that the text has no place either.
    pub unplaced_characters: usize,
    /// Whether any of the page's text lies under the picture.
    pub text_laid: bool,
    /// Whether the target asks a character of every code shown and this page has one that names
    /// none, or a string that was not read: the loss [`crate::Loss::UnknownCharacter`], U+FFFD lying
    /// under the picture for each such code.
    pub unknown_characters: bool,
    /// What the picture does not show although the page asks for it, because this reader could not
    /// draw it, as far as [`MAX_MISSING_NAMED`]: the loss [`crate::Loss::PictureIncomplete`].
    pub missing: Vec<String>,
    /// How many more such things there are than [`Self::missing`] names.
    pub missing_left_out: usize,
    /// The picture's width in pixels.
    pub width: u32,
    /// Its height in pixels.
    pub height: u32,
    /// The bytes its images take in the file.
    pub bytes: u64,
    /// The text the page showed, with its white space collapsed, as far as [`MAX_TEXT_CHARS`] and
    /// no further: what the photograph turned into pixels. Empty for a page that showed none.
    pub text: String,
    /// How many characters of the page's text [`Self::text`] does not repeat.
    pub text_elided: usize,
    /// The requirements whose failure on this page the photograph answers, besides the fonts.
    pub requirements: Vec<String>,
    /// Whether the wider gate admitted the page, which the narrow one would have refused; the
    /// loss [`crate::Loss::PageAsImage`] is incurred then, beside [`crate::Loss::TextAsImage`].
    pub anywhere: bool,
    /// How many annotations that stay on the page have their marks in the picture and an appearance
    /// that draws nothing, because theirs held a fault or lay under one that did (ADR 9980).
    pub annotations_drawn: usize,
    /// The appearance states of those annotations that the page does not show and that held a fault:
    /// they draw nothing any more, and the picture does not hold their marks (ADR 10063).
    pub states_emptied: Vec<String>,
    /// How many leaves of the document's structure tree named this page and were taken out of the
    /// tree with its content (ISO 32000-2 section 14.7.5): the loss
    /// [`crate::Loss::TaggingOfPhotographedPages`] where it is not zero.
    pub structure_leaves: usize,
    /// The optional content groups the page's content named, each in the state the photograph
    /// drew it in, where the document states optional content (ISO 32000-2 section 8.11): the
    /// loss [`crate::Loss::OptionalContentOfPhotographedPages`] where it is `Some`, even
    /// with no group listed, since the page was drawn in one configuration all the same.
    pub optional_content: Option<FixedGroups>,
}

/// The optional content groups one photographed page's content named, as far as
/// [`MAX_GROUPS_NAMED`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FixedGroups {
    /// Each group, in the order of its object number.
    pub groups: Vec<FixedGroup>,
    /// How many more groups the content named than [`Self::groups`] lists.
    pub left_out: usize,
}

/// One optional content group a photograph fixed in the state it was drawn in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedGroup {
    /// The group's `/Name` (ISO 32000-2 section 8.11.2.1's Table 96), or its object number where
    /// it states none.
    pub name: String,
    /// The state it was drawn in: `Some(true)` on, `Some(false)` off, and `None` for a group the
    /// configuration's `/Intent` does not consider, which decided nothing (section 8.11.2.3).
    pub drawn: Option<bool>,
}

impl FixedGroup {
    /// The state drawn, as the report and the history name it.
    #[must_use]
    pub const fn state_word(&self) -> &'static str {
        match self.drawn {
            Some(true) => "on",
            Some(false) => "off",
            None => "not considered",
        }
    }
}

impl FixedGroups {
    /// The groups as a clause for the report and the history: each name in quotation marks with
    /// its state, or a sentence saying the page's content named none.
    #[must_use]
    pub fn named(&self) -> String {
        if self.groups.is_empty() {
            return "its content's resources name no optional content group".to_owned();
        }
        let listed: Vec<String> = self
            .groups
            .iter()
            .map(|group| format!("\"{}\" {}", group.name, group.state_word()))
            .collect();
        let more = if self.left_out == 0 {
            String::new()
        } else {
            format!(" and {} more", self.left_out)
        };
        format!(
            "the optional content groups it was drawn with, fixed as drawn: {}{more}",
            listed.join(", ")
        )
    }
}

impl PhotographedPage {
    /// Notes the annotations drawn into the picture that the output keeps, and what those lost.
    fn took_along(
        &mut self,
        along: Option<&BTreeSet<ObjectId>>,
        fenced: &super::super::fenced::Fenced,
    ) {
        let staying = along
            .into_iter()
            .flatten()
            .filter_map(|id| fenced.staying.get(id));
        for unshown in staying {
            self.annotations_drawn = self.annotations_drawn.saturating_add(1);
            self.states_emptied.extend(unshown.lost.iter().cloned());
        }
    }

    /// The resolution, and where it is not [`DOTS_PER_INCH`] why.
    #[must_use]
    pub fn resolution_named(&self) -> String {
        let sharp = match self.dots_per_inch {
            0 => "less than 1 dpi".to_owned(),
            dots => format!("{dots} dpi"),
        };
        if self.dots_per_inch < DOTS_PER_INCH {
            format!(
                "{sharp} rather than {DOTS_PER_INCH}, because the document's pictures together \
                 would make a file few programs open"
            )
        } else {
            sharp
        }
    }

    /// The losses this page incurred, in the order the report names them.
    #[must_use]
    pub fn losses(&self) -> Vec<Loss> {
        let mut losses = vec![Loss::TextAsImage];
        if self.anywhere {
            losses.push(Loss::PageAsImage);
        }
        if self.structure_leaves > 0 {
            losses.push(Loss::TaggingOfPhotographedPages);
        }
        if self.optional_content.is_some() {
            losses.push(Loss::OptionalContentOfPhotographedPages);
        }
        if !self.missing.is_empty() {
            losses.push(Loss::PictureIncomplete);
        }
        if self.unknown_characters {
            losses.push(Loss::UnknownCharacter);
        }
        if !self.counted_in.is_empty() {
            losses.push(Loss::CountedCharacter);
        }
        losses
    }

    /// What became of the page's text, for the report and the file's history: nothing for a page
    /// that showed none.
    #[must_use]
    pub fn text_layer_named(&self) -> String {
        let fonts = self.unnamed_in_named();
        let mut named = match (self.text_laid, self.unnamed_codes) {
            (false, 0) if self.text.is_empty() => String::new(),
            (false, 0) => "no text lies under the picture".to_owned(),
            (false, codes) => format!(
                "{codes} character codes on it name no character{fonts}, so its text is only in the \
                 picture"
            ),
            (true, 0) => "its text lies invisible under the picture".to_owned(),
            (true, codes) if self.unknown_characters => format!(
                "its text lies invisible under the picture, U+FFFD standing in it for each of \
                 {codes} character codes that name no character{fonts}"
            ),
            (true, codes) => format!(
                "its text lies invisible under the picture but for {codes} character codes that \
                 name no character{fonts}"
            ),
        };
        if !self.counted_in.is_empty() {
            let _ = write!(
                named,
                "; for character codes past the last one a range of the font's ToUnicode map defines, \
                 the text holds the character this converter counted on to ({}; loss {})",
                codes_by_font(&self.counted_in),
                Loss::CountedCharacter.word()
            );
        }
        if self.text_unread {
            if !named.is_empty() {
                named.push_str("; ");
            }
            named.push_str(
                "it shows text whose character codes were not read, for want of a font this reader \
                 could load, and that text is not under the picture",
            );
        }
        for (count, because) in [
            (
                self.unseen_characters,
                "the page does not show them: they lie off it, are clipped away or have no size",
            ),
            (
                self.unplaced_characters,
                "they stand for content this reader could not draw, and nothing says where on the \
                 page that is",
            ),
        ] {
            if count > 0 {
                let _ = write!(
                    named,
                    "; {count} characters of its text are left out, because {because}"
                );
            }
        }
        named
    }

    /// How many of the page's codes lie under the picture as a character this reader counted on to.
    #[must_use]
    pub fn counted_codes(&self) -> usize {
        self.counted_in
            .iter()
            .fold(0, |sum, (_, codes)| sum.saturating_add(*codes))
    }

    /// The fonts of the codes that name no character, as an aside; nothing where none is known.
    fn unnamed_in_named(&self) -> String {
        if self.unnamed_in.is_empty() {
            return String::new();
        }
        format!(" ({})", codes_by_font(&self.unnamed_in))
    }

    /// What became of the annotations drawn into the picture that stay on the page, as a clause;
    /// nothing where there are none.
    #[must_use]
    pub fn annotations_named(&self) -> String {
        if self.annotations_drawn == 0 {
            return String::new();
        }
        let lost = if self.states_emptied.is_empty() {
            String::new()
        } else {
            let named: Vec<&str> = self
                .states_emptied
                .iter()
                .take(MAX_MISSING_NAMED)
                .map(String::as_str)
                .collect();
            let more = match self.states_emptied.len().saturating_sub(MAX_MISSING_NAMED) {
                0 => String::new(),
                more => format!(" and {more} more"),
            };
            format!(
                "; appearance states the page does not show held a fault too, are in no picture \
                 and draw nothing any more: {}{more}",
                named.join(", ")
            )
        };
        format!(
            "the marks of {} annotation(s) that stay on it are in the picture, because an \
             appearance held the fault, and each keeps all it states but the appearance shown, \
             which draws nothing{lost}",
            self.annotations_drawn
        )
    }

    /// The fonts no face was looked for, as a clause; nothing where each was tried.
    #[must_use]
    pub fn not_tried_named(&self) -> String {
        if self.fonts_not_tried.is_empty() {
            return String::new();
        }
        let named: Vec<&str> = self
            .fonts_not_tried
            .iter()
            .take(MAX_MISSING_NAMED)
            .map(String::as_str)
            .collect();
        let more = match self.fonts_not_tried.len().saturating_sub(MAX_MISSING_NAMED) {
            0 => String::new(),
            more => format!(" and {more} more"),
        };
        format!(
            "no face was looked for here for {}{more}, because the document shows more fonts that no \
             face goes in for than this program tries one after another",
            named.join(", ")
        )
    }

    /// What the picture does not show, as a clause; nothing where it shows the whole page.
    #[must_use]
    pub fn missing_named(&self) -> String {
        if self.missing.is_empty() {
            return String::new();
        }
        let more = if self.missing_left_out == 0 {
            String::new()
        } else {
            format!("; and {} more", self.missing_left_out)
        };
        format!(
            "the picture does not show what this viewer could not draw: {}{more}",
            self.missing.join("; ")
        )
    }

    /// [`Self::losses`] as the words a caller authorises them by, joined for a sentence.
    #[must_use]
    pub fn loss_words(&self) -> String {
        let words: Vec<&str> = self.losses().into_iter().map(Loss::word).collect();
        match words.split_last() {
            Some((last, [])) => (*last).to_owned(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
            None => String::new(),
        }
    }
}

/// What a photographed page's dictionary is given in place of its content.
#[derive(Debug)]
pub(in super::super) struct Photograph {
    /// The content stream that paints the image.
    pub(in super::super) contents: ObjectId,
    /// The resource dictionary naming the image and nothing else.
    pub(in super::super) resources: Dictionary,
    /// Whether the document's structure tree was pruned of this page's leaves, so that the page's
    /// `/StructParents` (ISO 32000-2 section 14.7.5.4), which named the marked content that is
    /// gone, goes with them.
    pub(in super::super) untagged: bool,
}

/// Whether a target admits a photographed page (the module comment's *Where it is offered*): every
/// one but Level A of ISO 19005-2, whose section 6.7 asks a structure tree to describe what the page
/// shows.
pub(super) const fn offered(target: Target) -> bool {
    !matches!(target, Target::Two(Level::A))
}

/// Whether `target` asks a character of every code shown, so that a page is photographed only where
/// its text can lie under the picture whole: ISO 19005-2 section 6.2.11.7.2 at Level U.
const fn asks_every_character(target: Target) -> bool {
    matches!(target, Target::Two(Level::U | Level::A))
}

/// How many things a picture does not show the report and the history name; the rest are counted.
pub const MAX_MISSING_NAMED: usize = 16;

/// How many characters of a photographed page's text the report and the history name; the rest is
/// counted, so that a page of a book does not become a megabyte of report.
pub const MAX_TEXT_CHARS: usize = 1_000;

/// How many optional content groups the report and the history name for one photographed page;
/// the rest are counted, so that a page naming a document's thousand layers does not become a
/// thousand names in every entry.
pub const MAX_GROUPS_NAMED: usize = 64;

/// How many characters of one group's `/Name` the report and the history repeat.
pub const MAX_GROUP_NAME_CHARS: usize = 200;

/// What decides whether pages are photographed beyond the narrow gate.
#[derive(Debug, Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four answers independent of one another, two of the target's and two of the profile's"
)]
pub(in super::super) struct Gate<'a> {
    /// Whether the target admits a photographed page ([`offered`]).
    pub(in super::super) offered: bool,
    /// Whether it admits one only where every code shown names a character
    /// ([`asks_every_character`]).
    every_character: bool,
    /// Whether [`crate::Loss::UnknownCharacter`] is accepted, so that a code naming none is laid
    /// under the picture as U+FFFD instead (ADR 10021).
    unknown: bool,
    /// What becomes of a code this reader counted on to a character for (ADR 10626).
    counting: Counting,
    /// Whether [`crate::Loss::PictureIncomplete`] is accepted, so that a page this reader draws in
    /// part is kept as far as it is drawn, with what is missing named (ADR 9980).
    pub(in super::super) incomplete: bool,
    /// The pictures drawn so far.
    pub(in super::super) pictures: &'a Pictures,
    /// Whether the font row admits [`crate::Loss::PageAsImage`], so that a page is photographed
    /// whatever text it shows and the fonts the other routes refused are photographed around.
    pub(in super::super) anywhere: bool,
    /// The pages (zero-based) that hold a fault whose site keeps the page as a picture, with the
    /// requirements, each photographed whatever text it shows (`super::super::fenced::pages`).
    pub(in super::super) fenced: &'a super::super::fenced::Fenced,
    /// What a photograph may take from a document that states more than its pages.
    pub(in super::super) beyond: Beyond,
}

/// The losses a photographed page carries in a document that states a structure tree or optional
/// content, each authorised only at a target that offers a photograph.
#[derive(Debug, Clone, Copy)]
pub(in super::super) struct Beyond {
    /// Whether a site that keeps a page as a picture admits
    /// [`crate::Loss::TaggingOfPhotographedPages`], so
    /// that a document stating a structure tree is photographed and the tree's leaves that name a
    /// photographed page are taken out of it.
    pub(in super::super) untags: bool,
    /// Whether such a site admits [`crate::Loss::OptionalContentOfPhotographedPages`],
    /// so that a document stating optional content is photographed in the configuration this
    /// viewer shows.
    pub(in super::super) layers: bool,
}

impl<'a> Gate<'a> {
    /// The gate for `target`: the wider gate only where the target offers a photographed page at
    /// all, and nothing fenced is photographed where it does not.
    pub(in super::super) fn new(
        target: Target,
        (anywhere, untags, layers, incomplete): (bool, bool, bool, bool),
        fenced: &'a super::super::fenced::Fenced,
        pictures: &'a Pictures,
    ) -> Self {
        Self {
            offered: offered(target),
            every_character: asks_every_character(target),
            unknown: false,
            counting: Counting::under_a_picture(Authorisations::default(), target),
            incomplete,
            pictures,
            anywhere: anywhere && offered(target),
            fenced,
            beyond: Beyond {
                untags: untags && offered(target),
                layers: layers && offered(target),
            },
        }
    }

    /// The gate with what is `accepted` of a code the file states no character for.
    pub(in super::super) const fn with_characters(
        mut self,
        accepted: Authorisations,
        target: Target,
    ) -> Self {
        self.unknown = accepted.grants(Loss::UnknownCharacter);
        self.counting = Counting::under_a_picture(accepted, target);
        self
    }

    /// Whether `target` offers a photographed page.
    pub(in super::super) const fn admits(target: Target) -> bool {
        offered(target)
    }
}

/// The one sRGB profile every photograph of this document names, written at the first.
fn srgb_profile(
    document: &Document,
    spare: &mut Spare,
    substitutes: &mut Substitutes,
    profile: &mut Option<ObjectId>,
) -> Result<ObjectId, Because> {
    if let Some(icc) = *profile {
        return Ok(icc);
    }
    let at = spare
        .take(document)
        .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
    substitutes.written.insert(
        at,
        profile_stream(SRGB, pdf_archive::survey::DeviceFamily::Rgb),
    );
    *profile = Some(at);
    Ok(at)
}

/// Holds a font whose glyphs no face can be keyed to until its pages are known.
///
/// Nothing is refused here: the decision is [`photograph`]'s, once every font is in.
pub(super) fn defer(
    document: &Document,
    (used, asked): (&SelectedFont, super::Asked),
    refusal: Because,
    anywhere: bool,
    substitutes: &mut Substitutes,
) {
    substitutes.deferred.push(Deferred {
        asked,
        requested: super::base_font(document, &used.dict),
        refusal,
        mapped: matches!(document.get_key(&used.dict, "ToUnicode"), Object::Stream(_)),
        anywhere,
        names_no_glyph: !anywhere
            && super::name_of(document, &used.dict, "Subtype").as_deref() == Some("Type0"),
    });
}

/// A page that is to be photographed, read once: everything but its picture.
struct Seen {
    /// The page's object.
    id: ObjectId,
    /// The page as its picture is drawn ([`content_to_draw`]).
    content: pdf_model::Page,
    /// What decides how it looks.
    key: kept::Key,
    /// The annotations it is drawn with.
    along: BTreeSet<ObjectId>,
    /// Its size in the display list's space.
    size: pdf_render::Size,
    /// The display list's space to the default user space its content is written in.
    into_user: Transform,
    /// Its text, laid under the picture.
    text: text_layer::Layer,
    /// What the report and the history name, but for the picture's own size.
    record: PhotographedPage,
}

/// Photographs every page that shows a deferred font or holds a fenced fault, or refuses the first
/// that may not be.
///
/// `gate.offered` is whether the target admits a photographed page at all (the module comment's
/// *Where it is offered*); where it does not, the first deferred font's own refusal stands.
///
/// **Which pages first, and their pictures after**: the resolution of each depends on how large
/// they are together (ADR 9979). Where the pages' boxes already say that all of them are drawn at
/// [`DOTS_PER_INCH`], each is drawn as it is read, so that it is interpreted once.
///
/// # Errors
///
/// The gate's sentence for a page it refuses, a deferred font's own refusal where no page's content
/// shows it, and a sentence for a page that cannot be drawn.
pub(super) fn photograph(
    document: &Document,
    gate: Gate<'_>,
    spare: &mut Spare,
    substitutes: &mut Substitutes,
) -> Result<(), Because> {
    if substitutes.deferred.is_empty() && gate.fenced.pages.is_empty() {
        return Ok(());
    }
    if !gate.offered {
        return match substitutes.deferred.first() {
            Some(first) => Err(first.refusal.clone()),
            None => Err(Because::NotBuiltYet(NOT_OFFERED)),
        };
    }
    let stated = what_the_document_states(document, gate)?;
    let mut fonts = text_layer::Fonts::default();
    let seen = pages_to_photograph(document, gate, &stated, (spare, &mut fonts), substitutes)?;
    let asked: Vec<Asked<'_>> = seen
        .iter()
        .map(|page| Asked {
            key: page.key.clone(),
            size: page.size,
            list: Box::new(|| {
                pdf_model::content::interpret_ledgered(document, &page.content)
                    .0
                    .display_list
            }),
        })
        .collect();
    let drawn = gate.pictures.of(&asked)?;
    drop(asked);
    let mut icc = None;
    // Each page photographed here, by its object and its place in `substitutes.photographed`.
    let mut taken_here: Vec<(ObjectId, usize)> = Vec::new();
    let mut emptied = BTreeMap::new();
    for (page, picture) in seen.into_iter().zip(&drawn) {
        let colours = srgb_profile(document, spare, substitutes, &mut icc)?;
        let photograph = written(document, (&page, picture), colours, spare, substitutes)?;
        substitutes.photographs.insert(page.id, photograph);
        for id in &page.along {
            if let Some(unshown) = gate.fenced.staying.get(id) {
                emptied.insert(*id, unshown.clone());
            }
        }
        substitutes.along.extend(page.along);
        taken_here.push((page.id, substitutes.photographed.len()));
        substitutes.photographed.push(PhotographedPage {
            dots_per_inch: picture.resolution.dots_per_inch(),
            width: picture.width,
            height: picture.height,
            bytes: picture.bytes,
            parts: picture.parts.len(),
            ..page.record
        });
    }
    substitutes.written.extend(fonts.written(document, spare)?);
    if !emptied.is_empty() {
        let nothing = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        substitutes
            .written
            .insert(nothing, super::super::fenced::staying::draws_nothing());
        substitutes.emptied = Some((emptied, nothing));
    }
    if stated.structured && !taken_here.is_empty() {
        untag(document, &taken_here, substitutes)?;
    }
    // A substituted font only the photographed content selected went with that content, so the
    // report and the file's history name only the fonts the output still holds (`doc/adr/2454`).
    if !substitutes.photographs.is_empty() {
        substitutes.inherited_by_none = inherited_by_none(document, &substitutes.photographs);
        let fonts: BTreeSet<&Outcome> = substitutes.done.iter().map(|font| &font.font).collect();
        let held = still_held(document, substitutes, &fonts);
        substitutes.done.retain(|font| held.contains(&font.font));
        substitutes.said.retain(|(font, _)| held.contains(font));
        substitutes.unknown.retain(|(font, _)| held.contains(font));
    }
    Ok(())
}

/// The pages to photograph, each interpreted and held to the gate.
fn pages_to_photograph(
    document: &Document,
    gate: Gate<'_>,
    stated: &Stated,
    (spare, fonts): (&mut Spare, &mut text_layer::Fonts),
    substitutes: &Substitutes,
) -> Result<Vec<Seen>, Because> {
    let every = Pages::new(document).every();
    // Which pages show a deferred font is not known before they are read, so with one every page
    // counts.
    let at_full = gate.pictures.all_at_full(
        every
            .iter()
            .enumerate()
            .filter(|(index, _)| {
                !substitutes.deferred.is_empty() || gate.fenced.pages.contains_key(index)
            })
            .filter_map(|(_, page)| page.as_ref().map(size_of_the_box)),
    );
    let mut waiting = gate.pictures.reading();
    let mut reached = vec![false; substitutes.deferred.len()];
    let mut seen = Vec::new();
    for (index, page) in every.into_iter().enumerate() {
        let Some(page) = page else {
            continue;
        };
        let fenced = gate.fenced.pages.get(&index);
        if fenced.is_none() && substitutes.deferred.is_empty() {
            continue;
        }
        let along = gate.fenced.along.get(&index);
        let content = content_to_draw(document, &page, along);
        let (read, ledger) = pdf_model::content::interpret_ledgered(document, &content);
        let shown = shown_here(&ledger, &substitutes.deferred);
        // A page naming more resources than the ledger keeps may show any of the fonts, so it is
        // photographed as if it showed them all (ADR 9980).
        let any = ledger.truncated() && !substitutes.deferred.is_empty();
        if shown.is_empty() && fenced.is_none() && !any {
            continue;
        }
        // A page another site's fault asks a picture of is photographed whatever text it shows,
        // which that site answered (ADR 9870).
        let page_gate = Gate {
            anywhere: gate.anywhere || fenced.is_some(),
            ..gate
        };
        let missing = admitted((&read, &ledger), &shown, &substitutes.deferred, page_gate)?;
        let id = page.id.ok_or(Because::NotBuiltYet(PAGE_NOT_AN_OBJECT))?;
        let into_user = pdf_model::content::base_transform(&content)
            .invert()
            .ok_or(Because::NotBuiltYet(PAGE_NOT_DRAWN))?;
        let (text, unknown) =
            text_under(document, gate, (&read, &ledger), into_user, (spare, fonts))?;
        for (font, reached) in reached.iter_mut().enumerate() {
            *reached |= any || shown.contains(&font);
        }
        let key = kept::Key {
            page: index,
            annotations: along.map_or_else(BTreeSet::new, |along| {
                places_of(document, &page.dict, along)
            }),
            redrawn: gate.pictures.redrawn_among(fonts_shown(&ledger).as_ref()),
        };
        let mut record = photographed_page(
            index,
            &read.text,
            (&shown, fenced),
            &substitutes.deferred,
            (&text, &missing),
        );
        record.unknown_characters = unknown;
        record.unnamed_in = by_font_name(document, &text.unnamed_in);
        record.counted_in = by_font_name(document, &text.counted_in);
        record.text_unread = ledger.text_unread();
        record.took_along(along, gate.fenced);
        record.optional_content = stated.layered.then(|| {
            fixed_groups(
                document,
                &page,
                along.map(|_| &content),
                stated.configuration.as_ref(),
            )
        });
        let size = read.display_list.page_size;
        if at_full
            && !gate.pictures.known_at_full(&key, &mut waiting)
            && waiting.with(key.clone(), Resolution::full(), read.display_list)
        {
            gate.pictures.draw(&mut waiting)?;
        }
        seen.push(Seen {
            id,
            content,
            key,
            along: along.cloned().unwrap_or_default(),
            size,
            into_user,
            text,
            record,
        });
    }
    // A font no page's content showed was reached some other way — an annotation's appearance is
    // the one the content-only interpretation leaves out — and a photograph of a page cannot take
    // it out of the file, so it keeps the refusal it had.
    if let Some((font, _)) = substitutes
        .deferred
        .iter()
        .zip(&reached)
        .find(|(_, reached)| !**reached)
    {
        return Err(font.refusal.clone());
    }
    gate.pictures.draw(&mut waiting)?;
    Ok(seen)
}

/// The text laid under the picture of the page `read` was interpreted from, and whether the target asks
/// a character of a code it shows that names none (ADR 10021).
///
/// # Errors
///
/// [`TEXT_HAS_NO_CHARACTER`] where it does and [`Gate::unknown`] is not accepted.
fn text_under(
    document: &Document,
    gate: Gate<'_>,
    (read, ledger): (&Interpretation, &Ledger),
    into_user: Transform,
    (spare, fonts): (&mut Spare, &mut text_layer::Fonts),
) -> Result<(text_layer::Layer, bool), Because> {
    let text = fonts.layer(
        document,
        spare,
        (read, ledger),
        into_user,
        (gate.every_character && gate.unknown, gate.counting),
    )?;
    let unknown = gate.every_character && (text.unnamed > 0 || ledger.text_unread());
    if unknown && !gate.unknown {
        return Err(Because::NotBuiltYet(TEXT_HAS_NO_CHARACTER));
    }
    Ok((text, unknown))
}

/// The codes counted in each of `fonts`, as the report names them.
fn codes_by_font(fonts: &[(String, usize)]) -> String {
    let named: Vec<String> = fonts
        .iter()
        .take(MAX_MISSING_NAMED)
        .map(|(font, codes)| format!("{codes} in {font}"))
        .collect();
    let more = match fonts.len().saturating_sub(MAX_MISSING_NAMED) {
        0 => String::new(),
        more => format!(" and more in {more} other fonts"),
    };
    format!("{}{more}", named.join(", "))
}

/// How many codes `in_each` counts in each font, by the name the report gives a font. Two fonts of one
/// name are one line.
fn by_font_name(document: &Document, in_each: &BTreeMap<ShownFont, usize>) -> Vec<(String, usize)> {
    let mut out: BTreeMap<String, usize> = BTreeMap::new();
    for (font, codes) in in_each {
        let dict = font.font.map(|id| document.get(id));
        let name = dict.as_ref().and_then(Object::as_dict).map_or_else(
            || font.name.clone(),
            |dict| crate::to_unicode::unknown::font_name(document, dict, &font.name),
        );
        let counted = out.entry(name).or_default();
        *counted = counted.saturating_add(*codes);
    }
    out.into_iter().collect()
}

/// The places in a page's `/Annots` of the annotations of `along`.
fn places_of(
    document: &Document,
    page: &Dictionary,
    along: &BTreeSet<ObjectId>,
) -> BTreeSet<usize> {
    let annotations = document.get_key(page, "Annots");
    annotations
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter(|(_, one)| one.as_reference().is_some_and(|id| along.contains(&id)))
        .map(|(place, _)| place)
        .collect()
}

/// The font objects a page selects, or `None` where it names more than the ledger keeps.
fn fonts_shown(ledger: &Ledger) -> Option<BTreeSet<ObjectId>> {
    (!ledger.truncated()).then(|| {
        ledger
            .selections()
            .filter(|(selection, _)| selection.category == "Font")
            .filter_map(|(selection, _)| match selection.outcome {
                Outcome::Reference(id) => Some(id),
                _ => None,
            })
            .collect()
    })
}

/// The size of a page's display box, from which [`Pictures::all_at_full`] knows how large its
/// picture will be. A page turned by a quarter has as many pixels the other way round.
fn size_of_the_box(page: &pdf_model::Page) -> pdf_render::Size {
    let [x0, y0, x1, y1] = page.display_box;
    pdf_render::Size::new((x1 - x0).abs(), (y1 - y0).abs())
}

/// `page` as its picture is drawn: its content alone, with the annotations of `along` where no other
/// step keeps their marks (ADR 9871).
fn content_to_draw(
    document: &Document,
    page: &pdf_model::Page,
    along: Option<&BTreeSet<ObjectId>>,
) -> pdf_model::Page {
    let mut content = pdf_transform::render::page_to_draw(page, None, along.is_some());
    if let Some(along) = along {
        content.dict = super::super::fenced::page_with_annotations(document, &page.dict, |id| {
            along.contains(&id)
        });
    }
    content
}

/// What the gate's two conditions on the document as a whole found.
struct Stated {
    /// Whether it states a structure tree, whose leaves are taken out for each page photographed.
    structured: bool,
    /// Whether it states `/OCProperties`, so that each page photographed incurs
    /// [`crate::Loss::OptionalContentOfPhotographedPages`].
    layered: bool,
    /// The configuration the pages are photographed in, `None` where §8.11.4.2's dictionary is not
    /// one the interpreter reads, so that no group decided anything.
    configuration: Option<OptionalContent>,
}

/// [`Stated`], or the gate's sentence for a document it may not photograph.
fn what_the_document_states(document: &Document, gate: Gate<'_>) -> Result<Stated, Because> {
    let catalog = document.catalog().unwrap_or_default();
    let structured = catalog.get("StructTreeRoot").is_some();
    if structured && !gate.beyond.untags {
        return Err(Because::NotBuiltYet(STRUCTURED));
    }
    let layered = catalog.get("OCProperties").is_some();
    if layered && !gate.beyond.layers {
        return Err(Because::NotBuiltYet(LAYERED));
    }
    Ok(Stated {
        structured,
        layered,
        // The configuration `interpret_ledgered` draws under, read as `ViewState::of` reads it.
        configuration: if layered {
            OptionalContent::read(document)
        } else {
            None
        },
    })
}

/// The optional content groups a photographed page's content names, and where it is drawn
/// `with_annotations` the ones of every annotation that page holds, whose own `/OC` puts it in a
/// layer too, each with the state the photograph drew it in (`doc/questions/A717`): its other state is what the photograph discards.
///
/// The walk is `pdf_model`'s, bounded by its form depth and its visited set; what is kept of it is
/// bounded by [`MAX_GROUPS_NAMED`] names of at most [`MAX_GROUP_NAME_CHARS`] characters each.
fn fixed_groups(
    document: &Document,
    page: &pdf_model::Page,
    with_annotations: Option<&pdf_model::Page>,
    configuration: Option<&OptionalContent>,
) -> FixedGroups {
    let named = with_annotations.map_or_else(
        || groups_referenced_by_content(document, page),
        |drawn| groups_referenced_by(document, drawn),
    );
    let left_out = named.len().saturating_sub(MAX_GROUPS_NAMED);
    let groups = named
        .into_iter()
        .take(MAX_GROUPS_NAMED)
        .map(|group| FixedGroup {
            name: group_name(document, group),
            drawn: configuration.and_then(|configuration| configuration.state(group)),
        })
        .collect();
    FixedGroups { groups, left_out }
}

/// A group's `/Name` as far as [`MAX_GROUP_NAME_CHARS`], or its object number where it states
/// none.
fn group_name(document: &Document, group: ObjectId) -> String {
    let stated =
        document
            .get(group)
            .as_dict()
            .and_then(|dict| match document.get_key(dict, "Name") {
                Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
                _ => None,
            });
    let Some(stated) = stated else {
        return format!("object {} {}", group.number, group.generation);
    };
    let mut name: String = stated.chars().take(MAX_GROUP_NAME_CHARS).collect();
    if stated.chars().nth(MAX_GROUP_NAME_CHARS).is_some() {
        name.push_str(" ...");
    }
    name
}

/// Takes the structure tree's leaves that name a photographed page out of the tree, writing each
/// element that lost one under its own object number, and counts them on the page
/// (`doc/questions/A707`).
fn untag(
    document: &Document,
    taken_here: &[(ObjectId, usize)],
    substitutes: &mut Substitutes,
) -> Result<(), Because> {
    let pages: BTreeSet<ObjectId> = taken_here.iter().map(|(id, _)| *id).collect();
    let untagged = super::untagged::untag(document, &pages)?;
    for (id, element) in untagged.written {
        substitutes.untagged_elements.insert(id);
        substitutes.written.insert(id, element);
    }
    for (id, at) in taken_here {
        let leaves = untagged.leaves.get(id).copied().unwrap_or(0);
        if let Some(page) = substitutes.photographed.get_mut(*at) {
            page.structure_leaves = leaves;
        }
        if let Some(photograph) = substitutes.photographs.get_mut(id) {
            photograph.untagged = true;
        }
    }
    Ok(())
}

/// What the report and the history name of one page just photographed.
fn photographed_page(
    index: usize,
    text: &str,
    (shown, fenced): (&[usize], Option<&BTreeSet<&'static str>>),
    deferred: &[Deferred],
    (layer, missing): (&text_layer::Layer, &[Missing<'_>]),
) -> PhotographedPage {
    let (text, text_elided) = named_text(text);
    let requirements: Vec<String> = fenced
        .into_iter()
        .flatten()
        .map(|row| (*row).to_owned())
        .collect();
    let fonts: Vec<&Deferred> = shown
        .iter()
        .filter_map(|&font| deferred.get(font))
        .collect();
    let anywhere =
        !requirements.is_empty() || !text.is_empty() || fonts.iter().any(|font| font.anywhere);
    PhotographedPage {
        page: index.saturating_add(1),
        fonts: fonts.iter().map(|font| font.requested.clone()).collect(),
        fonts_not_tried: fonts
            .iter()
            .filter(|font| font.refusal == Because::NotBuiltYet(super::PAST_THE_FONTS_HELD))
            .map(|font| font.requested.clone())
            .collect(),
        dots_per_inch: DOTS_PER_INCH,
        width: 0,
        height: 0,
        bytes: 0,
        parts: 0,
        unnamed_codes: layer.unnamed,
        unnamed_in: Vec::new(),
        counted_in: Vec::new(),
        text_unread: false,
        unseen_characters: layer.unseen,
        unplaced_characters: layer.unplaced,
        text_laid: !layer.operators.is_empty(),
        unknown_characters: false,
        missing: missing
            .iter()
            .take(MAX_MISSING_NAMED)
            .map(Missing::named)
            .collect(),
        missing_left_out: missing.len().saturating_sub(MAX_MISSING_NAMED),
        text,
        text_elided,
        requirements,
        anywhere,
        annotations_drawn: 0,
        states_emptied: Vec::new(),
        structure_leaves: 0,
        optional_content: None,
    }
}

/// The keys a photographed page's dictionary loses, whose values the output therefore does not
/// reach through it: what [`Photograph`] replaces, and the group `rewrite` removes with them.
pub(super) const PHOTOGRAPHED_AWAY: [&str; 3] = ["Contents", "Resources", "Group"];

/// The page tree nodes that state `/Resources` and whose every page is photographed, so that no
/// page inherits the entry any longer: ISO 32000-2 §7.7.3.4 makes a page's own `/Resources` the
/// one it uses, and each photograph states its own (`doc/adr/3193`).
///
/// Each page's `/Parent` chain is climbed once, marking every node above a page that keeps its
/// content; a node reached only from photographed pages is the answer. A page tree the model
/// cannot read whole answers nothing, because a page it could not read may inherit from any node.
fn inherited_by_none(
    document: &Document,
    photographs: &BTreeMap<ObjectId, Photograph>,
) -> BTreeSet<ObjectId> {
    if photographs.is_empty() {
        return BTreeSet::new();
    }
    let Some(pages) = Pages::new(document)
        .every()
        .into_iter()
        .map(|page| page.and_then(|page| page.id))
        .collect::<Option<Vec<ObjectId>>>()
    else {
        return BTreeSet::new();
    };
    let mut above_photographs = BTreeSet::new();
    let mut above_others = BTreeSet::new();
    for page in pages {
        let marked = if photographs.contains_key(&page) {
            &mut above_photographs
        } else {
            &mut above_others
        };
        let mut climbed = BTreeSet::new();
        let mut at = page;
        while let Some(parent) = dictionary_at(document, at)
            .get("Parent")
            .and_then(Object::as_reference)
        {
            // §7.7.3.2 makes the tree a tree; a `/Parent` cycle is the file's fault, climbed once.
            if !climbed.insert(parent) {
                break;
            }
            marked.insert(parent);
            at = parent;
        }
    }
    above_photographs
        .difference(&above_others)
        .copied()
        .filter(|node| dictionary_at(document, *node).get("Resources").is_some())
        .collect()
}

/// The dictionary object `id` is, or an empty one.
fn dictionary_at(document: &Document, id: ObjectId) -> Dictionary {
    match document.get(id) {
        Object::Dictionary(dict) => dict,
        _ => Dictionary::new(),
    }
}

/// The font objects of `fonts` that no object of the output holds, once every photographed page
/// has lost its content and its resources: [`still_held`]'s complement.
///
/// A font a photograph took out of the file is bound by no requirement of ISO 19005 any longer,
/// because the standard's rows are about what the file holds; the font rows the photograph answers
/// read this rather than restating a font nothing will write (`doc/adr/3193`).
pub(in super::super) fn taken_away(
    document: &Document,
    substitutes: &Substitutes,
    fonts: impl IntoIterator<Item = ObjectId>,
) -> BTreeSet<ObjectId> {
    if substitutes.photographs.is_empty() {
        return BTreeSet::new();
    }
    let fonts: BTreeSet<Outcome> = fonts.into_iter().map(Outcome::Reference).collect();
    let held = still_held(document, substitutes, &fonts.iter().collect());
    fonts
        .into_iter()
        .filter(|font| !held.contains(font))
        .filter_map(|font| match font {
            Outcome::Reference(id) => Some(id),
            _ => None,
        })
        .collect()
}

/// Which of `fonts` an object the output holds still names, once every photographed page has
/// lost its content and its resources.
///
/// **Reached, the way the writer reaches what it copies**: `super::super::rewrite::convert` writes
/// what the catalog and the information dictionary lead to, so a font whose every route ran
/// through a photographed page's own resources is in no object of the output, while one an
/// annotation's appearance, another page or an inherited resource dictionary names is still
/// there, its face with it. The walk is over the source's objects, each read once, with an
/// explicit stack rather than recursion, because a document's graph is the file's to shape.
fn still_held(
    document: &Document,
    substitutes: &Substitutes,
    wanted: &BTreeSet<&Outcome>,
) -> BTreeSet<Outcome> {
    let direct: BTreeSet<&String> = wanted
        .iter()
        .filter_map(|font| match font {
            Outcome::Direct(spelled) => Some(spelled),
            _ => None,
        })
        .collect();
    let trailer = document.trailer();
    let mut pending: Vec<Object> = ["Root", "Info"]
        .into_iter()
        .filter_map(|key| trailer.get(key).cloned())
        .collect();
    // An annotation drawn into a photograph is on no page of the output.
    let mut seen = substitutes.along.clone();
    let mut held = BTreeSet::new();
    while let Some(object) = pending.pop() {
        match object {
            Object::Reference(id) => {
                if !seen.insert(id) {
                    continue;
                }
                let reached = Outcome::Reference(id);
                if wanted.contains(&reached) {
                    held.insert(reached);
                }
                let mut value = document.get(id);
                if let Object::Dictionary(dict) = &mut value {
                    for key in substitutes.keys_away(id) {
                        dict.remove(key);
                    }
                }
                pending.push(value);
            }
            Object::Dictionary(dict) => {
                // A direct font has no identity but its value (`Outcome::Direct`), so a dictionary
                // that could be one is spelled out only while a direct font is still looked for.
                if !direct.is_empty() && dict.get("Subtype").is_some() {
                    let spelled = format!("{:?}", Object::Dictionary(dict.clone()));
                    if direct.contains(&spelled) {
                        held.insert(Outcome::Direct(spelled));
                    }
                }
                pending.extend(dict.iter().map(|(_, value)| value.clone()));
            }
            Object::Array(items) => pending.extend(items.iter().cloned()),
            Object::Stream(stream) => pending.push(Object::Dictionary(stream.dict.clone())),
            _ => {}
        }
    }
    held
}

/// The owner's gate over one page's content-only interpretation: nothing a reader can extract
/// (unless `anywhere`, the wider gate), and what the window left undrawn besides the fonts it could
/// not draw, which is what the picture will not show and is refused where nobody accepted that loss.
fn admitted<'a>(
    (interpretation, ledger): (&'a Interpretation, &'a Ledger),
    shown: &[usize],
    deferred: &[Deferred],
    gate: Gate<'_>,
) -> Result<Vec<Missing<'a>>, Because> {
    if !gate.anywhere && interpretation.text.chars().any(|c| !c.is_whitespace()) {
        let keyed = shown
            .iter()
            .filter_map(|&font| deferred.get(font))
            .find(|font| font.mapped);
        return Err(
            keyed.map_or(Because::NotBuiltYet(TEXT_IS_READABLE), |font| {
                font.refusal.clone()
            }),
        );
    }
    let missing = missing_from(&interpretation.unsupported, ledger, deferred, gate);
    match missing.first() {
        Some(first) if !gate.incomplete => Err(Because::NotBuiltYet(first.refusal())),
        _ => Ok(missing),
    }
}

/// One thing the page asks for and its picture does not show.
enum Missing<'a> {
    /// What the interpreter reports that is no font's.
    Report(&'a Unsupported),
    /// Text, by the font it is shown through.
    Text(&'a Undrawn),
}

impl Missing<'_> {
    /// The thing as the report, the history and the statement page name it.
    fn named(&self) -> String {
        match self {
            // The words `pdf_transform` gives the same reports.
            Self::Report(report) => format!("{report:?}"),
            Self::Text(text) => text.detail.clone(),
        }
    }

    /// The gate's sentence where nobody accepted `picture-incomplete`.
    fn refusal(&self) -> &'static str {
        match self {
            Self::Report(report) => not_drawn_whole(report),
            Self::Text(_) => NOT_DRAWN_TEXT,
        }
    }
}

/// Everything the page asks for that its picture does not show, and that no other loss names.
///
/// What is unusual about a font is not here unless a mark is missing for it: the interpreter's
/// ledger tells the two apart ([`Ledger::undrawn`]). The text of a composite font no face could stand
/// for is not here either ([`Deferred::names_no_glyph`]), because [`crate::Loss::TextAsImage`] is that
/// very loss and the report and the history name each such font ([`PhotographedPage::fonts`]). A font
/// that merely took no face, or that passed every row about fonts, is named here where text through it
/// is missing.
fn missing_from<'a>(
    reports: &'a [Unsupported],
    ledger: &'a Ledger,
    deferred: &[Deferred],
    gate: Gate<'_>,
) -> Vec<Missing<'a>> {
    let array_left_open = gate.anywhere && an_array_left_open_by_damage(reports);
    let left_blank: BTreeSet<&Outcome> = deferred
        .iter()
        .filter(|font| font.names_no_glyph)
        .filter_map(|font| match &font.asked {
            super::Asked::Defined(selected) => Some(selected),
            super::Asked::Undefined(_) => None,
        })
        .collect();
    let is_left_blank = |text: &Undrawn| match text.font {
        Some(id) => left_blank.contains(&Outcome::Reference(id)),
        // A font stated directly is no object: it is the one the page selects by that name.
        None => ledger.selections().any(|(selection, _)| {
            selection.category == "Font"
                && selection.name == text.name.as_bytes()
                && matches!(selection.outcome, Outcome::Direct(_))
                && left_blank.contains(&selection.outcome)
        }),
    };
    reports
        .iter()
        .filter(|report| {
            leaves_the_page_undrawn(report, gate)
                && !(array_left_open && is_the_operand_cap(report))
        })
        .map(Missing::Report)
        .chain(
            ledger
                .undrawn()
                .iter()
                .filter(|text| !is_left_blank(text))
                .map(Missing::Text),
        )
        .collect()
}

/// Whether `report` is the interpreter's operand cap, which is also where it stops believing an
/// array the stream opened (`pdf_model::content`'s `MAX_OPERANDS`).
fn is_the_operand_cap(report: &Unsupported) -> bool {
    matches!(
        report,
        Unsupported::LimitReached {
            limit: "MAX_OPERANDS"
        }
    )
}

/// Whether a page's reports show the operand cap reached because the page's own damaged bytes
/// left an array open (`doc/adr/3267`): a part of its `/Contents` failed its own decode, and a
/// keyword stood where only an array's objects may.
///
/// The interpreter keeps an array's elements as operands until its `]`, and believes an array
/// one cap's worth of tokens far. ISO 32000-2 §7.3.6 admits only objects into an array, so an
/// array still open when a keyword arrives was not closed where the stream meant it to be; and a
/// stream that fails its own check value is the file's damage, not this reader's gap (ADR 2759).
/// With both on the page, the operands piled up behind the cap are the open array's, the stream's
/// own fault the wider gate bakes in as the window drew it (ADR 2618). A page whose bytes decode
/// whole reaches the cap only by stating that many objects before one operator, which neither
/// condition describes, and it stays refused by the bound's sentence.
fn an_array_left_open_by_damage(reports: &[Unsupported]) -> bool {
    let damaged = reports.iter().any(|report| {
        matches!(
            report,
            Unsupported::DamagedContentStream { .. }
                | Unsupported::Content {
                    issue: ContentIssue::Damaged { .. }
                }
        )
    });
    let keyword_in_an_array = reports.iter().any(|report| {
        report.stream_syntax_fault()
            == Some(pdf_model::content::StreamSyntaxFault::KeywordInsideAnArray)
    });
    damaged && keyword_in_an_array && reports.iter().any(is_the_operand_cap)
}

/// Whether a report leaves the page one the gate does not photograph: anything but what is said of
/// a font or of text, which the ledger answers for by the marks it cost ([`missing_from`]), and under the wide gate the operators the fence names and the faults of
/// the document's own stream ([`is_a_fault_of_the_documents_own_stream`]).
fn leaves_the_page_undrawn(report: &Unsupported, gate: Gate<'_>) -> bool {
    match report {
        Unsupported::Font { .. } | Unsupported::Text { .. } => false,
        // An operator no standard defines is the fault the photograph answers, and no reader
        // draws anything for it (`super::super::fenced`).
        Unsupported::Operator { operator } if report.stream_syntax_fault().is_none() => {
            !(gate.anywhere && gate.fenced.operators.contains(operator))
        }
        other => !(gate.anywhere && is_a_fault_of_the_documents_own_stream(other)),
    }
}

/// Whether a report states a fault in the page's own content stream, which the wide gate bakes in
/// as the window shows it (A694 item 3: "we will just bake something into the pdf representing the
/// state we currently show the pdf").
///
/// The faults are an operator short of its operands (§7.8.2), a colour operator given operands its
/// space does not take (§8.6.8), a name no resource dictionary defines (§7.8.3), an inline image
/// not bracketed as §8.9.7 writes one, a stream damaged part-way (§7.8.2), the page's own
/// `/Contents` among them, a path painted with no current point (§8.5), a matrix that cannot be
/// inverted, and a soft mask dictionary §11.6.5.1 does not describe: the document asked for nothing
/// the window could draw there. The second and fourth, with `sh`'s undefined name and a `Do` with no
/// name, are how a stream whose bytes fail their own check value reaches the window most often, and
/// the interpreter names them as the stream's own (ADR 2759). A stream that ends inside a text object and a keyword inside an array (§7.3.6) are the
/// same kind of fault: the window acts on the stream's objects in order as §7.8.2 has it, so a
/// glyph shown before the end is painted and the clip §9.3.6 makes at `ET` is never made, and a
/// keyword that is no object of the array draws nothing while the objects around it are the
/// stream's own. ADR 2618 has the reading kind by kind.
///
/// Everything else stays refused, because the window's picture is then missing or approximating
/// something a well-formed document asked for, and the photograph would record this reader's gap
/// as the document's own loss: an image or a shading it cannot build, a stream it cannot decode, an
/// annotation, optional content, a page box or dictionary it does not read, a drawing stopped at a
/// bound, and the constructions §9.3.8, §11.4, §11.6.2 and §11.7.4 define that this reader composites
/// otherwise (`TextKnockout`, `TransparencyGroup`, `CompositedInParts`, `Overprint`). So are the
/// parts of `/Contents` the window drew nothing of: where nothing decoded or a bound of this reader
/// stopped the read, nothing tells the file's fault from this reader's gap, and where the entry
/// names no stream the file holds, a photograph would carry content the producer named and the
/// file lost with no loss of its own to name it. ADR 2516, ADR 2618.
///
/// An image is the stream's own fault where the reader can say so: a filter it runs found the
/// image's bytes not in that filter's format, or the bytes stop short of the grid §7.3.8.2 infers,
/// the samples carried drawn (`Unsupported::is_a_fault_of_the_images_own_bytes`). The window then
/// draws what the file's bytes give, which is the state A694 item 3 has the photograph keep; a
/// filter or codec this reader does not run stays refused (ADR 3325).
fn is_a_fault_of_the_documents_own_stream(report: &Unsupported) -> bool {
    report.stream_syntax_fault().is_some()
        || report.is_a_fault_of_the_images_own_bytes()
        || matches!(
            report,
            Unsupported::SoftMask { .. }
                | Unsupported::UndefinedCurrentPoint { .. }
                | Unsupported::OperandShortfall { .. }
                | Unsupported::ColourOperands { .. }
                | Unsupported::MalformedInlineImage { .. }
                | Unsupported::NoninvertibleMatrix { .. }
                | Unsupported::MissingResource { .. }
                | Unsupported::DamagedContentStream { .. }
                | Unsupported::Content {
                    issue: ContentIssue::Damaged { .. }
                }
        )
}

/// A page's text as the report names it: white space collapsed to single spaces, cut at
/// [`MAX_TEXT_CHARS`] characters, and the count of those left out.
fn named_text(text: &str) -> (String, usize) {
    let mut words = text.split_whitespace();
    let mut named = String::new();
    let mut kept = 0_usize;
    let mut total = 0_usize;
    for word in words.by_ref() {
        let separator = usize::from(!named.is_empty());
        let length = word.chars().count();
        total = total.saturating_add(separator).saturating_add(length);
        if kept.saturating_add(separator).saturating_add(length) <= MAX_TEXT_CHARS {
            if separator == 1 {
                named.push(' ');
            }
            named.push_str(word);
            kept = kept.saturating_add(separator).saturating_add(length);
        }
    }
    (named, total.saturating_sub(kept))
}

/// The deferred fonts a page's content selected, by their place in the list.
fn shown_here(ledger: &Ledger, deferred: &[Deferred]) -> Vec<usize> {
    deferred
        .iter()
        .enumerate()
        .filter(|(_, font)| {
            ledger
                .selections()
                .any(|(selection, _)| font.asked.is_selected_by(selection))
        })
        .map(|(index, _)| index)
        .collect()
}

/// The page's text and the images of its picture, written as new objects, and the resources that
/// name them.
fn written(
    document: &Document,
    (page, picture): (&Seen, &Picture),
    colours: ObjectId,
    spare: &mut Spare,
    substitutes: &mut Substitutes,
) -> Result<Photograph, Because> {
    let mut take = || {
        spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))
    };
    // The text is painted first, so that the picture lies over it.
    let mut content = if page.text.operators.is_empty() {
        String::new()
    } else {
        format!("q\n{}Q\n", page.text.operators)
    };
    let mut images = Dictionary::new();
    for (at, part) in picture.parts.iter().enumerate() {
        let name = if at == 0 {
            IMAGE.to_owned()
        } else {
            format!("{IMAGE}{at}")
        };
        let placed = placement(page, picture, part)?;
        let mut operands = Vec::new();
        for value in [placed.a, placed.b, placed.c, placed.d, placed.e, placed.f] {
            operands.push(super::super::operand(value)?);
        }
        let _ = writeln!(content, "q {} cm /{name} Do Q", operands.join(" "));
        let image = take()?;
        substitutes.written.insert(image, part.image(colours));
        images.insert(Name::new(name.as_bytes()), Object::Reference(image));
    }
    let contents = take()?;
    substitutes.written.insert(
        contents,
        super::super::to_unicode::stream_object(content.into_bytes()),
    );
    let mut resources = Dictionary::new();
    resources.insert(Name::new(&b"XObject"[..]), Object::Dictionary(images));
    if !page.text.operators.is_empty() {
        resources.insert(
            Name::new(&b"Font"[..]),
            Object::Dictionary(page.text.fonts.clone()),
        );
    }
    Ok(Photograph {
        contents,
        resources,
        untagged: false,
    })
}

/// The matrix that puts a part's unit square where its pixels were, in default user space.
///
/// `TargetSpec::for_page` anchors the grid at the top-left corner of the display list's page and
/// lets the fraction of a pixel it rounds up to fall off the right and the bottom edges, so a part
/// of `w` by `h` pixels is `w / scale` by `h / scale` units of the list's space, its upper edge as
/// far under the page's as its first row is: §8.9.4's image space then reaches the list through
/// `[w 0 0 h x y]`, and default user space through the inverse of the page's own transform.
fn placement(page: &Seen, picture: &Picture, part: &pictures::Part) -> Result<Transform, Because> {
    let scale = picture.resolution.scale();
    #[expect(
        clippy::cast_precision_loss,
        reason = "a side of a picture is far inside f32's exact integers"
    )]
    let units = |pixels: u32| pixels as f32 / scale;
    let (across, down) = (units(part.size.0), units(part.size.1));
    let left = units(part.at.0);
    let low = page.size.height - units(part.at.1.saturating_add(part.size.1));
    let placed = Transform::new(across, 0.0, 0.0, down, left, low).then(page.into_user);
    // A quarter turn's inverse is exact in principle and a few ulps off in `f32`; the corner is
    // checked to be finite so that no NaN reaches the content stream.
    let corner = placed.apply(Point::new(1.0, 1.0));
    if corner.x.is_finite() && corner.y.is_finite() {
        Ok(placed)
    } else {
        Err(Because::NotBuiltYet(PAGE_NOT_DRAWN))
    }
}

/// How many photographed pages' texts the file's history repeats: a book of such pages would make
/// the metadata packet longer than its text, and the run's report names them all.
const MOST_TEXTS_RECORDED: usize = 32;

/// Every photographed page, as the file's `xmpMM:History` states it.
pub(in super::super) fn recorded(pages: &[PhotographedPage]) -> String {
    // Pages of which the same is said, one after another, are one entry: a book of them is named in
    // a line.
    let mut entries: Vec<(usize, usize, String)> = Vec::new();
    for (at, page) in pages.iter().enumerate() {
        let said = said_of(at, page);
        match entries.last_mut() {
            Some((_, last, before)) if last.saturating_add(1) == page.page && *before == said => {
                *last = page.page;
            }
            _ => entries.push((page.page, page.page, said)),
        }
    }
    entries
        .into_iter()
        .map(|(first, last, said)| {
            if first == last {
                format!("page {first} was {said}")
            } else {
                format!("pages {first} to {last} were each {said}")
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// What the history says of the page at `at` of those photographed, after its number.
fn said_of(at: usize, page: &PhotographedPage) -> String {
    let untagged = format!(
        "{}{}",
        leaves_named(page.structure_leaves),
        groups_fixed(page.optional_content.as_ref())
    );
    if !page.anywhere {
        let mut left = String::new();
        for clause in [page.not_tried_named(), page.missing_named()] {
            if !clause.is_empty() {
                left.push_str(", and ");
                left.push_str(&clause);
            }
        }
        return format!(
            "replaced by a photograph of itself at {}, the text of {} \
                     that no reader can name left blank as this viewer drew it, losing {}{untagged}{left}",
            page.resolution_named(),
            page.fonts.join(", "),
            page.loss_words(),
        );
    }
    let mut reasons = Vec::new();
    if !page.fonts.is_empty() {
        reasons.push(format!("for the font {}", page.fonts.join(", ")));
    }
    let (marks, content): (Vec<&str>, Vec<&str>) = page
        .requirements
        .iter()
        .map(String::as_str)
        .partition(|row| super::super::prepare::SUBTYPE_REQUIREMENTS.contains(row));
    if !content.is_empty() {
        reasons.push(format!("for the content stream's {}", content.join(", ")));
    }
    if !marks.is_empty() {
        reasons.push(format!(
            "for the marks of an annotation {} takes off the page",
            marks.join(", ")
        ));
    }
    // Where the whole text lies under the picture the file still says it, and the history
    // says only that.
    reasons.push(match (page.text.is_empty(), page.unnamed_codes) {
        (true, 0) if !page.text_unread => "the page showing no text".to_owned(),
        (true, _) => page.text_layer_named(),
        (false, 0) => format!("and {}", page.text_layer_named()),
        (false, _) if at < MOST_TEXTS_RECORDED => format!(
            "and {}, which was \"{}\"{}",
            page.text_layer_named(),
            page.text,
            elided(page.text_elided),
        ),
        (false, _) => format!("and {}", page.text_layer_named()),
    });
    for clause in [
        page.not_tried_named(),
        page.annotations_named(),
        page.missing_named(),
    ] {
        if !clause.is_empty() {
            reasons.push(clause);
        }
    }
    format!(
        "replaced by a photograph of itself at {}, losing {}, {}{untagged}",
        page.resolution_named(),
        page.loss_words(),
        reasons.join(", "),
    )
}

/// What follows a page's history entry when the structure tree lost leaves that named it.
pub(in super::super) fn leaves_named(leaves: usize) -> String {
    if leaves == 0 {
        String::new()
    } else {
        format!(", and {leaves} leaves of the structure tree that named the page")
    }
}

/// What follows a page's history entry and its report line when the page fixed optional content.
fn groups_fixed(groups: Option<&FixedGroups>) -> String {
    groups.map_or_else(String::new, |groups| format!(", and {}", groups.named()))
}

/// What follows a page's named text when characters of it are not repeated.
pub(in super::super) fn elided(left_out: usize) -> String {
    if left_out == 0 {
        String::new()
    } else {
        format!(" and {left_out} more characters")
    }
}

/// The wider gate was not authorised and no deferred font is held.
const NOT_OFFERED: &str = "a page of this document holds a fault of its content stream that the \
     target refuses, and PDF/A-2a asks a structure tree to describe what each page shows, which it \
     cannot do for a picture of a page. PDF/A-2u keeps such a page as a picture over its text, and \
     PDF/A-2b keeps it whatever its text is";

/// A target that asks a character of every code, and a page that has not one for each.
const TEXT_HAS_NO_CHARACTER: &str = "a page that would be kept as a picture shows text this reader \
     can name no character for, so that text cannot be laid under the picture, and PDF/A-2u asks a \
     Unicode value of every character (ISO 19005-2 section 6.2.11.7.2). PDF/A-2b does not, and would \
     convert this document";

/// The gate: a page whose text a reader can already extract.
const TEXT_IS_READABLE: &str = "this document renders an Adobe-Identity composite font it does not \
     embed, whose codes no ToUnicode CMap names, on a page that also shows text a reader can \
     extract; a photograph of the page would turn that text into pixels, so the page is not \
     photographed. Name the producer's font program with --font to keep the page as text";

/// The gate: a page the window does not draw whole where nobody accepted
/// `picture-incomplete`, by what it did not draw (ADR 2759), so that a
/// census line counts one cause.
fn not_drawn_whole(report: &Unsupported) -> &'static str {
    match report {
        Unsupported::LimitReached { .. }
        | Unsupported::ListBytes { .. }
        | Unsupported::ResidentBytes { .. }
        | Unsupported::Content {
            issue: ContentIssue::TooLarge { .. } | ContentIssue::TokenTooLong { .. },
        } => NOT_DRAWN_PAST_A_BOUND,
        Unsupported::Image { .. }
        | Unsupported::Shading { .. }
        | Unsupported::ShadingBackground { .. } => NOT_DRAWN_AN_IMAGE_OR_SHADING,
        Unsupported::Content {
            issue:
                ContentIssue::Undecodable { .. }
                | ContentIssue::NotAStream { .. }
                | ContentIssue::Unreachable { .. },
        } => NOT_DRAWN_A_PART_OF_CONTENTS,
        _ => NOT_DRAWN_WHOLE,
    }
}

/// [`not_drawn_whole`] for any other report.
const NOT_DRAWN_WHOLE: &str = "a page that would be photographed has content this reader does not \
     draw whole; a photograph would fix what the window could not draw into the file, so the page \
     is not photographed unless picture-incomplete is authorised";

/// [`not_drawn_whole`] for a bound this reader sets.
const NOT_DRAWN_PAST_A_BOUND: &str = "a page that would be photographed has content this reader \
     does not draw whole: a bound this reader sets stopped its drawing, and a photograph would fix \
     what the bound left out into the file, so the page is not \
     photographed unless picture-incomplete is authorised";

/// [`not_drawn_whole`] for an image or a shading.
const NOT_DRAWN_AN_IMAGE_OR_SHADING: &str = "a page that would be photographed has content this \
     reader does not draw whole: an image or a shading this reader could not build from the \
     file's bytes, and a photograph would fix its absence into the file, so the page is not \
     photographed unless picture-incomplete is authorised";

/// [`not_drawn_whole`] for a part of `/Contents` drawn of nothing.
const NOT_DRAWN_A_PART_OF_CONTENTS: &str = "a page that would be photographed has content this \
     reader does not draw whole: a part of its /Contents the window drew nothing of, and a \
     photograph would carry content the producer named with no loss to name it, so the page is not \
     photographed unless picture-incomplete is authorised";

/// The gate: text a font this reader cannot draw, or not whole, was to show.
const NOT_DRAWN_TEXT: &str = "a page that would be photographed shows text this reader does not \
     draw, or not every letter of, because of the font it is shown through; a photograph would fix \
     its absence into the file, so the page is not photographed unless picture-incomplete is \
     authorised";

/// The gate: a structure tree a photograph would leave pointing at nothing, where the profile did
/// not authorise taking the page's leaves out of it.
const STRUCTURED: &str = "this document has a page that would be photographed, and states a \
     structure tree (ISO 32000-2 section 14.7) whose content items a photographed page would \
     leave pointing at marked content no longer on it; authorise tagging-of-photographed-pages \
     to take that page's leaves out of the tree";

/// The gate: optional content a photograph of one configuration would discard.
const LAYERED: &str = "this document has a page that would be photographed, and states optional \
     content (ISO 32000-2 section 8.11), whose other configurations a photograph of the one this \
     viewer shows would discard; authorise optional-content-of-photographed-pages to photograph \
     the page in that configuration and name the groups it fixes";

/// The page has no object to give new content to.
const PAGE_NOT_AN_OBJECT: &str = "a page that would be photographed is one this reader recovered \
     rather than one the page tree states as an object, so there is no page object to give the \
     photograph to";

/// The pictures pass what one file holds at every resolution tried.
const PICTURES_TOO_LARGE: &str = "the pictures of the pages that would be photographed take more \
     bytes together than one file this conversion writes is let hold, at every resolution they were \
     drawn at";

/// The backend refused the page, or its transform has no inverse.
const PAGE_NOT_DRAWN: &str = "a page that would be photographed could not be drawn to be \
     photographed: the oracle backend refused it, or the page's own \
     transform from user space has no inverse";

/// No object number was free.
const NO_SPARE_OBJECT: &str = "no unused object number could be found for the photograph of a page \
     this conversion would have written";

#[cfg(test)]
mod tests {
    use super::*;

    /// A placement goes through §7.3.3's one formatter (`doc/adr/3699`): written as the value it
    /// is, and refused, not written as `NaN`, where it is not finite.
    #[test]
    fn a_placement_is_written_as_its_value_and_refused_where_not_finite() {
        use super::super::super::{NUMBER_NOT_FINITE, operand};
        assert_eq!(operand(612.0).as_deref(), Ok("612"));
        assert_eq!(operand(-0.25).as_deref(), Ok("-0.25"));
        assert_eq!(operand(-0.000_01).as_deref(), Ok("-0.00001"));
        assert!(matches!(
            operand(f32::NAN),
            Err(Because::NotBuiltYet(why)) if why == NUMBER_NOT_FINITE
        ));
    }

    #[test]
    fn a_construction_this_reader_composites_otherwise_leaves_the_page_refused() {
        let fenced = super::super::super::fenced::Fenced::default();
        let pictures = Pictures::default();
        let wide = Gate::new(
            Target::Two(Level::B),
            (true, false, false, false),
            &fenced,
            &pictures,
        );
        // §9.3.8, §11.4, §11.6.2 and §11.7.4 define these; a photograph would record this reader's
        // shortfall as the document's loss.
        for gap in [
            Unsupported::TextKnockout { glyphs: 2 },
            Unsupported::TransparencyGroup {
                detail: String::new(),
            },
            Unsupported::CompositedInParts { detail: "a path" },
            Unsupported::Overprint {
                detail: String::new(),
            },
        ] {
            assert!(leaves_the_page_undrawn(&gap, wide), "{gap:?}");
        }
        // A fault of the document's own stream is baked in under the wide gate and only there.
        let fault = Unsupported::OperandShortfall {
            operator: String::from("re"),
            given: 1,
            takes: 4,
        };
        assert!(!leaves_the_page_undrawn(&fault, wide));
        let narrow = Gate::new(
            Target::Two(Level::B),
            (false, false, false, false),
            &fenced,
            &pictures,
        );
        assert!(leaves_the_page_undrawn(&fault, narrow));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one table of what a page may report, each line with the clause that decides it"
    )]
    fn a_fault_of_the_page_s_own_bytes_is_baked_in_and_a_part_the_window_drew_nothing_of_is_not() {
        let fenced = super::super::super::fenced::Fenced::default();
        let pictures = Pictures::default();
        let wide = Gate::new(
            Target::Two(Level::B),
            (true, false, false, false),
            &fenced,
            &pictures,
        );
        let narrow = Gate::new(
            Target::Two(Level::B),
            (false, false, false, false),
            &fenced,
            &pictures,
        );
        let damaged = |damage| Unsupported::Content {
            issue: ContentIssue::Damaged {
                index: 0,
                damage,
                kept: 10,
                filters: vec![String::from("FlateDecode")],
            },
        };
        let operator = |operator: &str| Unsupported::Operator {
            operator: operator.to_owned(),
        };
        // What the window drew is every object the stream's bytes state, acted on in order
        // (ISO 32000-2 section 7.8.2): baked in under the wide gate, and only there (ADR 2618).
        for fault in [
            damaged(pdf_syntax::Damage::Truncated),
            damaged(pdf_syntax::Damage::Corrupt),
            damaged(pdf_syntax::Damage::CheckValue),
            damaged(pdf_syntax::Damage::ForeignCharacter),
            operator("BT without ET"),
            operator("Tj inside an array, which §7.3.6 admits only objects into"),
            // ISO 32000-2 Table 73 gives `sc` as many operands as the space has components,
            // §8.9.7 brackets an inline image's key-value pairs between `BI` and `ID`, §7.8.3
            // has `sh` name a resource and Table 86 gives `Do` a name (ADR 2759).
            Unsupported::ColourOperands {
                stroking: false,
                given: 27,
                takes: 3,
            },
            Unsupported::MalformedInlineImage {
                detail: String::from("Integer(1) where a key was expected"),
            },
            Unsupported::MissingResource {
                category: "Shading",
                detail: String::from("/ is not in /Shading"),
            },
            operator("Do with no name operand"),
            operator("W without a path-painting operator after it"),
            operator("EI outside an inline image, which §8.9.7 admits it only inside"),
            // An image whose own bytes a filter this reader runs refuses, or whose samples stop
            // short of its grid, is the stream's fault (ADR 3325).
            Unsupported::Image {
                name: format!(
                    "R73: malformed image: {}",
                    pdf_model::image::NOT_WHAT_ITS_FILTER_ADMITS
                ),
            },
            Unsupported::Image {
                name: format!(
                    "<inline>: its samples stop at 427 bytes where 143x1 at 8 bits and 3 \
                     component(s) needs 429 (§7.3.8.2 infers the extent from the dictionary){}",
                    pdf_model::image::DRAWN_SHORT_OF_ITS_GRID
                ),
            },
        ] {
            assert!(!leaves_the_page_undrawn(&fault, wide), "{fault:?}");
            assert!(leaves_the_page_undrawn(&fault, narrow), "{fault:?}");
        }
        // A part of `/Contents` the window drew nothing of, and an operator the fence does not
        // name, stay refused at either gate.
        for kept in [
            Unsupported::Content {
                issue: ContentIssue::Undecodable {
                    index: 0,
                    filters: vec![String::from("BrotliDecode")],
                },
            },
            Unsupported::Content {
                issue: ContentIssue::TooLarge {
                    part: Some(0),
                    limit: 1,
                },
            },
            Unsupported::Content {
                issue: ContentIssue::TokenTooLong { limit: 1 },
            },
            Unsupported::Content {
                issue: ContentIssue::NotAStream { index: 1 },
            },
            Unsupported::Content {
                issue: ContentIssue::Unreachable {
                    index: 1,
                    object: ObjectId::new(9, 0),
                },
            },
            operator("Frobnicate"),
            operator("BT without ET and more"),
            operator("q outside an inline image, which §8.9.7 admits it only inside"),
            Unsupported::Image {
                name: String::from("<inline>: no EI ends the image data"),
            },
            // A stream that did not decode for any other reason does not tell the file's fault
            // from this reader's.
            Unsupported::Image {
                name: String::from("R73: malformed image: stream did not decode"),
            },
        ] {
            assert!(leaves_the_page_undrawn(&kept, wide), "{kept:?}");
            assert!(leaves_the_page_undrawn(&kept, narrow), "{kept:?}");
        }
    }

    #[test]
    fn a_page_not_drawn_whole_is_refused_by_what_the_window_did_not_draw() {
        let bound = Unsupported::LimitReached {
            limit: "MAX_OPERANDS",
        };
        let image = Unsupported::Image {
            name: String::from("R73: malformed image: stream did not decode"),
        };
        let part = Unsupported::Content {
            issue: ContentIssue::NotAStream { index: 1 },
        };
        let knockout = Unsupported::TextKnockout { glyphs: 2 };
        assert_eq!(not_drawn_whole(&bound), NOT_DRAWN_PAST_A_BOUND);
        assert_eq!(not_drawn_whole(&image), NOT_DRAWN_AN_IMAGE_OR_SHADING);
        assert_eq!(not_drawn_whole(&part), NOT_DRAWN_A_PART_OF_CONTENTS);
        assert_eq!(not_drawn_whole(&knockout), NOT_DRAWN_WHOLE);
    }

    /// ADR 3267: the operand cap is the open array's, and baked in, only on a page whose own
    /// bytes failed their decode and put a keyword inside an array; either alone, or the cap
    /// alone, leaves the bound's refusal.
    #[test]
    fn the_operand_cap_an_array_left_open_by_damage_reached_is_the_stream_s_own_fault() {
        let cap = Unsupported::LimitReached {
            limit: "MAX_OPERANDS",
        };
        let damaged = Unsupported::Content {
            issue: ContentIssue::Damaged {
                index: 2,
                damage: pdf_syntax::Damage::CheckValue,
                kept: 12_572,
                filters: vec![String::from("FlateDecode")],
            },
        };
        let inside = Unsupported::Operator {
            operator: String::from("m inside an array, which §7.3.6 admits only objects into"),
        };
        let other_bound = Unsupported::LimitReached {
            limit: "MAX_STATE_DEPTH",
        };
        let all = [cap.clone(), damaged.clone(), inside.clone()];
        assert!(an_array_left_open_by_damage(&all));
        for short in [
            vec![cap.clone(), damaged.clone()],
            vec![cap.clone(), inside.clone()],
            vec![damaged.clone(), inside.clone()],
            vec![cap.clone()],
        ] {
            assert!(!an_array_left_open_by_damage(&short), "{short:?}");
        }
        assert!(is_the_operand_cap(&cap));
        assert!(!is_the_operand_cap(&other_bound));
    }
}
