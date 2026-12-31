//! The five answers that needed a handle of their own, and why each is the shape it is.
//!
//! **The queries whose answers fit no shape this ABI otherwise has** (`doc/todo/30` item 5,
//! ADR 0576). Most of [`viewer_core::Query`]'s variants fit a panel's rows, a list of
//! quadrilaterals, a string or a pair of numbers; five do not. What is here is those five, and the
//! argument for each shape sits on the type rather than in an ADR, because **a C entry point cannot
//! change shape once a caller exists** and the reason has to be readable where the accessor is.
//!
//! Everything here is **owned**, for `crate::panels`'s reason restated once: an
//! [`viewer_core::Answer`] may borrow the viewer, a C caller holding that borrow while it calls
//! back in is an aliasing hazard nothing on this side would notice, and the allocation is a
//! panel's rather than a pointer's.
//!
//! # The four shapes, and the one rule that produced them
//!
//! A C caller reads a structure by **index into a handle**, never by following a pointer this
//! library owns. So every answer here becomes one of four things:
//!
//! - a **flat list**, where the answer is one — [`Popups`];
//! - a **list of lists**, read with two indices — [`Matches`], where each occurrence of a search
//!   term is several quadrilaterals, and [`Structure`], where each page on the screen has its own
//!   tree;
//! - a **tree flattened depth first with a depth on each row**, which is what `crate::panels`
//!   already does for §12.3.3 and what [`Collection`]'s folders take;
//! - a **buffer the caller copies out of**, for the one answer that is pixels — [`Miniature`].
//!
//! Nothing here is a struct passed by value, which is the one kind of change
//! [`crate::abi::layouts::QUORRA_ABI_VERSION`] exists to protect and which this round therefore adds none of.

use viewer_core::{AccessibilityNode, PageStructure, PopupWindow};

use crate::kinds::{
    AlignmentKind, BoxKind, ColumnKind, ColumnTextKind, DecorationKind, ElementKind,
    FolderTextKind, NoteKind, PositionKind, ScopeKind,
};
use crate::status::Status;

/// An indirect reference as this boundary carries one: §7.3.10's two numbers.
///
/// Both, always, because "an indirect reference shall consist of the object number, the
/// generation number and the keyword `R`" — a viewer that dropped the second would name a
/// different object in a file that reused a number.
pub type ObjectRef = (u32, u16);

/// Every occurrence of a string on the page being shown, as shapes to draw over it.
///
/// **The sharpest of the eleven, and ADR 0509 said so**: a C caller could start Annex O's
/// document-wide search with `quorra_find_start` and could not draw one match, because
/// [`viewer_core::Query::Find`]'s per-page geometry reached no symbol. `Event::Searched` says
/// *which page* a match is on and this says *where on it*, and a find bar needs both.
///
/// **A list of lists rather than one flat list**, and the difference is load-bearing rather than
/// tidy: [`viewer_core::Answer::Found`] merges a single occurrence's shapes per run of a line, so
/// a term broken across two lines is one match drawn as two quadrilaterals. A caller stepping
/// through matches counts [`Self::len`]; a caller drawing them walks both indices. Flattening
/// would have made *next match* mean *next quadrilateral*, which on a wrapped line is half a step.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Matches {
    /// One entry per occurrence, in the order the page shows them.
    occurrences: Vec<Vec<[f32; 8]>>,
}

impl Matches {
    /// Takes what [`viewer_core::Answer::Found`] held.
    #[must_use]
    pub fn new(occurrences: Vec<Vec<[f32; 8]>>) -> Self {
        Self { occurrences }
    }

    /// How many occurrences there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.occurrences.len()
    }

    /// Whether there are none, which is what a term the page does not carry answers.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.occurrences.is_empty()
    }

    /// The shapes covering one occurrence, copied so that the caller owns them.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such occurrence.
    pub fn quads(&self, index: usize) -> Result<Vec<[f32; 8]>, Status> {
        self.occurrences
            .get(index)
            .cloned()
            .ok_or(Status::OutOfRange)
    }
}

/// §12.3.4's thumbnail for one page, decoded.
///
/// **One page's picture and nothing else, which is the whole design.** Building the entire list of
/// miniatures the first time §12.3.4's panel is shown — and Table 29's `/PageMode /UseThumbs` opens
/// that panel as the document opens — cost 121 ms of a 156 ms first present on a thousand-page
/// document (ADR 0564), which is `CLAUDE.md` section 2's forbidden thumbnail generation on the
/// launch path. [`viewer_core::Query::Thumbnail`] is shaped one page at a time so that a host can
/// obey the rule, and **this ABI offers no other shape**: there is no `quorra_thumbnails_read`,
/// deliberately, because a list-valued entry point is a loop a caller would not have to write.
///
/// The pixels are copied into a buffer the caller owns, exactly as a frame is, for
/// [`crate::abi`]'s reason: no pointer into this library's memory is handed out, so there is no
/// lifetime for a C program to get wrong.
#[derive(Debug, Clone, PartialEq)]
pub struct Miniature {
    /// The decoded picture.
    image: pdf_render::Image,
    /// Whether `/ColorSpace` is one of the three forms §12.3.4 permits.
    permitted_colour_space: bool,
    /// Whether a `/Subtype`, if stated, is `Image`.
    permitted_subtype: bool,
}

impl Miniature {
    /// Takes what [`viewer_core::Answer::Thumbnail`] held.
    #[must_use]
    pub fn new(thumbnail: pdf_model::thumbnail::Thumbnail) -> Self {
        Self {
            image: four_bytes(thumbnail.image),
            permitted_colour_space: thumbnail.permitted_colour_space,
            permitted_subtype: thumbnail.permitted_subtype,
        }
    }

    /// A picture this program drew itself, which no clause binds.
    #[must_use]
    pub fn of(image: pdf_render::Image) -> Self {
        Self {
            image: four_bytes(image),
            permitted_colour_space: true,
            permitted_subtype: true,
        }
    }

    /// The picture's size, how many bytes [`Self::copy`] writes, and the clause's two
    /// producer-side constraints.
    ///
    /// **Both flags are carried rather than enforced**, which is §12.3.4 read the way trap 5 asks:
    /// a `/ColorSpace` outside the three the clause permits and a stated `/Subtype` that is not
    /// `Image` make the *file* wrong, and the picture is still what the file says. The image is
    /// drawn either way and a caller with somewhere to put a note can say so.
    #[must_use]
    pub fn info(&self) -> (u32, u32, usize, bool, bool) {
        (
            self.image.width,
            self.image.height,
            self.image.data.len(),
            self.permitted_colour_space,
            self.permitted_subtype,
        )
    }

    /// The samples [`Self::copy`] copies, RGBA8 and row-major with no padding, [`Self::info`]'s
    /// byte count of them.
    #[must_use]
    pub fn samples(&self) -> &[u8] {
        &self.image.data
    }

    /// Copies the samples into the caller's buffer, RGBA8 and row-major with no padding.
    ///
    /// # Errors
    ///
    /// [`Status::BufferTooSmall`] where the buffer is shorter than [`Self::info`]'s byte count.
    /// Nothing is written in that case.
    pub fn copy(&self, into: &mut [u8]) -> Result<usize, Status> {
        let data = self.samples();
        let Some(room) = into.get_mut(..data.len()) else {
            return Err(Status::BufferTooSmall);
        };
        room.copy_from_slice(data);
        Ok(data.len())
    }
}

/// The miniature as the four bytes a sample [`Miniature::copy`] promises its caller: kept as it is
/// where it is held so, and expanded once here otherwise — a grey miniature is held one byte a
/// sample (ADR 6453) — so that [`Miniature::info`]'s count and the bytes copied are one answer.
fn four_bytes(image: pdf_render::Image) -> pdf_render::Image {
    if matches!(image.layout, pdf_render::SampleLayout::Rgba) {
        return image;
    }
    let data = std::sync::Arc::new(image.rgba_samples().into_owned());
    pdf_render::Image {
        data,
        layout: pdf_render::SampleLayout::Rgba,
        ..image
    }
}

/// §12.5.6.14's open popup windows on the page being shown.
///
/// **The one annotation subtype whose picture is not the page's.** The clause makes a popup "a
/// window … for entry and editing" with "no appearance stream", so a host draws it as *chrome* in
/// its platform's own window furniture — which is why this answers text, a rectangle and a colour
/// rather than pixels (ADR 0613).
///
/// A flat list with no page on it, which is the rule [`viewer_core::Query::Fields`] follows and
/// ADR 0509 section 4 named: a quadrilateral already in the viewport's own device pixels needs no page,
/// because that is where a caller draws.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Popups {
    /// One entry per open window, in the `/Annots` array's order.
    windows: Vec<Note>,
}

/// One popup window, flattened.
#[derive(Debug, Clone, PartialEq)]
struct Note {
    /// The popup annotation, which `quorra_activate` closes.
    annotation: ObjectRef,
    /// Table 186's `/Parent`, the markup annotation whose text this is.
    parent: Option<ObjectRef>,
    /// The text note a person retypes the window's text into (ADR 1726).
    retypes: Option<ObjectRef>,
    /// Its `/Rect` on the screen, `[x0, y0, … x3, y3]`, y downwards.
    quad: [f32; 8],
    /// §12.5.6.2's `/T`, Table 166's `/Contents`, and Table 166's `/M`, in that order.
    text: [Option<String>; 3],
    /// Table 166's `/C` as `DeviceRGB`, where the annotation states one.
    colour: Option<[f32; 3]>,
    /// §12.5.6.2's thread, flattened: one entry per reply this window shows rather than opening.
    replies: Vec<Threaded>,
    /// Table 172's `/RC`, read, where the note states one this program reads (ADR 1655).
    rich: Option<pdf_model::popup::RichNote>,
}

/// One of §12.5.6.2's threaded replies, flattened.
///
/// ISO 32000-2 §12.5.6.2, Table 172, the `/RT` value `R`:
///
/// > Interactive PDF processors shall not display replies to an annotation individually but
/// > together in the form of threaded comments.
///
/// `pdf_model::popup` folds each reply's own window into the one it replies to (ADR 1090), so a
/// caller that read [`Popups`] and drew only the windows would show a reviewed document with its
/// replies missing. **A C caller cannot fail to compile**, which is why these are reachable by
/// asking rather than by a field a compiler would have pointed at.
#[derive(Debug, Clone, PartialEq)]
struct Threaded {
    /// The popup annotation the reply would otherwise have opened.
    annotation: ObjectRef,
    /// How many `/IRT` hops from the window: 1 for a reply to its note, 2 for a reply to that.
    depth: usize,
    /// §12.5.6.2's `/T`, Table 166's `/Contents`, and Table 166's `/M`, in that order — the same
    /// three [`Note`] carries, so `QUORRA_NOTE_*` selects among them in both.
    text: [Option<String>; 3],
    /// The reply's own `/RC`, read, as [`Note::rich`] is.
    rich: Option<pdf_model::popup::RichNote>,
}

impl Popups {
    /// Takes what [`viewer_core::Answer::Popups`] held.
    #[must_use]
    pub fn new(windows: &[PopupWindow]) -> Self {
        Self {
            windows: windows
                .iter()
                .map(|window| Note {
                    annotation: (window.annotation.number, window.annotation.generation),
                    parent: window
                        .parent
                        .map(|parent| (parent.number, parent.generation)),
                    retypes: window.note.map(|note| (note.number, note.generation)),
                    quad: window.quad,
                    text: [
                        window.title.clone(),
                        window.text.clone(),
                        window.modified.clone(),
                    ],
                    colour: window.colour.map(|colour| [colour.r, colour.g, colour.b]),
                    replies: window
                        .replies
                        .iter()
                        .map(|reply| Threaded {
                            annotation: (reply.annotation.number, reply.annotation.generation),
                            depth: reply.depth,
                            text: [
                                reply.title.clone(),
                                // A state another reader set has no words of its own (Table 174).
                                reply.text.clone().or_else(|| {
                                    viewer_host::noting::state_said("", reply.state.as_deref()?)
                                }),
                                reply.modified.clone(),
                            ],
                            rich: reply.rich.clone(),
                        })
                        .collect(),
                    rich: window.rich.clone(),
                })
                .collect(),
        }
    }

    /// How many windows are open.
    #[must_use]
    pub fn len(&self) -> usize {
        self.windows.len()
    }

    /// Whether there are none, which is every page of almost every document.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.windows.is_empty()
    }

    /// The popup annotation and Table 186's `/Parent`, where it names one.
    ///
    /// Both, because they answer two different questions: the first is what `quorra_activate` closes
    /// the window with, and the second is the markup annotation the note *belongs to* — which is
    /// what a host highlights when the pointer is over the window.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such window.
    pub fn objects(&self, index: usize) -> Result<(ObjectRef, Option<ObjectRef>), Status> {
        self.windows
            .get(index)
            .map(|note| (note.annotation, note.parent))
            .ok_or(Status::OutOfRange)
    }

    /// The text note a person retypes this window's text into, which `quorra_set_note_text` names
    /// (ADR 1726).
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such window, and [`Status::NoAnswer`] for a window
    /// whose text this program does not retype — any markup annotation's but a text note's.
    pub fn note(&self, index: usize) -> Result<ObjectRef, Status> {
        self.windows
            .get(index)
            .ok_or(Status::OutOfRange)?
            .retypes
            .ok_or(Status::NoAnswer)
    }

    /// The window's rectangle on the screen, in device pixels of the viewport.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such window.
    pub fn quad(&self, index: usize) -> Result<[f32; 8], Status> {
        self.windows
            .get(index)
            .map(|note| note.quad)
            .ok_or(Status::OutOfRange)
    }

    /// One of the window's three strings, and `""` for one the annotation does not state.
    ///
    /// **An empty string rather than a refusal**, which is the opposite of what
    /// [`crate::form::Form`] does for a field's value and is right for the opposite reason: a
    /// field distinguishes "no text value at all" from "an empty one" because a host decides where
    /// to send the keyboard on that difference, and a note with no title is a note a host draws
    /// with no title. Table 166 makes none of the three required.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such window.
    pub fn text(&self, index: usize, which: NoteKind) -> Result<&str, Status> {
        let note = self.windows.get(index).ok_or(Status::OutOfRange)?;
        let text = match which {
            NoteKind::Title => note.text.first(),
            NoteKind::Contents => note.text.get(1),
            NoteKind::Modified => note.text.get(2),
        };
        // Unreachable: the array has three entries and `NoteKind` has three variants. Written as a
        // refusal rather than an index so that no length is trusted twice.
        Ok(text
            .ok_or(Status::OutOfRange)?
            .as_deref()
            .unwrap_or_default())
    }

    /// Table 166's `/C`, "\[t]he title bar of the annotation's popup window", as `DeviceRGB`.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such window, [`Status::NoAnswer`] where it states
    /// no colour — which is a different thing from black and is why the two are told apart.
    pub fn colour(&self, index: usize) -> Result<[f32; 3], Status> {
        self.windows
            .get(index)
            .ok_or(Status::OutOfRange)?
            .colour
            .ok_or(Status::NoAnswer)
    }

    /// The rich note `note` of window `index` states: `0` is the window's own, `reply + 1` a reply's.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such window or note, [`Status::NoAnswer`] where the
    /// note states no rich text this program reads — a window a caller draws from its plain text.
    pub fn rich(&self, index: usize, note: usize) -> Result<&pdf_model::popup::RichNote, Status> {
        let window = self.windows.get(index).ok_or(Status::OutOfRange)?;
        let rich = match note.checked_sub(1) {
            None => window.rich.as_ref(),
            Some(reply) => window
                .replies
                .get(reply)
                .ok_or(Status::OutOfRange)?
                .rich
                .as_ref(),
        };
        rich.ok_or(Status::NoAnswer)
    }

    /// One paragraph of a rich note.
    ///
    /// # Errors
    ///
    /// As [`Self::rich`], and [`Status::OutOfRange`] where there is no such paragraph.
    pub fn rich_paragraph(
        &self,
        index: usize,
        note: usize,
        paragraph: usize,
    ) -> Result<&pdf_model::popup::RichParagraph, Status> {
        self.rich(index, note)?
            .paragraphs
            .get(paragraph)
            .ok_or(Status::OutOfRange)
    }

    /// One of a paragraph's stated tab stops, in the order it states them, with its leader.
    ///
    /// # Errors
    ///
    /// As [`Self::rich_paragraph`], and [`Status::OutOfRange`] where there is no such stop.
    pub fn rich_stop(
        &self,
        index: usize,
        note: usize,
        (paragraph, stop): (usize, usize),
    ) -> Result<&pdf_model::popup::RichTabStop, Status> {
        self.rich_paragraph(index, note, paragraph)?
            .tab_stops
            .get(stop)
            .ok_or(Status::OutOfRange)
    }

    /// One piece of a paragraph: its list tag first where it has one, then its runs in order —
    /// one index for both, so that a caller walks a paragraph with one loop (ADR 1655).
    ///
    /// # Errors
    ///
    /// As [`Self::rich_paragraph`], and [`Status::OutOfRange`] where there is no such piece.
    pub fn rich_run(
        &self,
        index: usize,
        note: usize,
        (paragraph, piece): (usize, usize),
    ) -> Result<&pdf_model::popup::RichRun, Status> {
        let paragraph = self.rich_paragraph(index, note, paragraph)?;
        match (&paragraph.tag, piece.checked_sub(1)) {
            (Some(tag), None) => Some(tag),
            (Some(_), Some(run)) => paragraph.runs.get(run),
            (None, _) => paragraph.runs.get(piece),
        }
        .ok_or(Status::OutOfRange)
    }

    /// How many of §12.5.6.2's replies this window shows under its own text.
    ///
    /// Zero for a window nobody replied to, which is almost every window in almost every file.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such window.
    pub fn reply_count(&self, index: usize) -> Result<usize, Status> {
        self.windows
            .get(index)
            .map(|note| note.replies.len())
            .ok_or(Status::OutOfRange)
    }

    /// One reply's annotation and how deep in the thread it sits.
    ///
    /// Both together, because neither is useful alone: the object is what `quorra_activate` names
    /// and the depth is what *threaded* means when a caller lays the comments out.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such window or no such reply in it.
    pub fn reply(&self, index: usize, reply: usize) -> Result<(ObjectRef, usize), Status> {
        self.windows
            .get(index)
            .and_then(|note| note.replies.get(reply))
            .map(|reply| (reply.annotation, reply.depth))
            .ok_or(Status::OutOfRange)
    }

    /// One of a reply's three strings, and `""` for one it does not state.
    ///
    /// [`Self::text`]'s rule and the same three entries, for the same reason.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such window or no such reply in it.
    pub fn reply_text(&self, index: usize, reply: usize, which: NoteKind) -> Result<&str, Status> {
        let reply = self
            .windows
            .get(index)
            .and_then(|note| note.replies.get(reply))
            .ok_or(Status::OutOfRange)?;
        let text = match which {
            NoteKind::Title => reply.text.first(),
            NoteKind::Contents => reply.text.get(1),
            NoteKind::Modified => reply.text.get(2),
        };
        // Unreachable for the reason `text` gives: three entries, three variants.
        Ok(text
            .ok_or(Status::OutOfRange)?
            .as_deref()
            .unwrap_or_default())
    }
}

/// What [`Structure::shape`] answers: the parent index, §14.9.3's substitution, and Table 384's
/// `/Scope` for a header cell.
pub type NodeFacts = (Option<usize>, bool, Option<ScopeKind>);

/// What [`Structure::style`] answers: Table 380's decoration, its colour where the element or an
/// ancestor states one, and the raised or lowered position of the element's own text.
pub type NodeStyle = (DecorationKind, Option<[f32; 3]>, PositionKind);

/// What [`Structure::layout`] answers: Table 379's alignment of the block the element's own text
/// is laid in, and the Table 378 background behind that text where one is stated.
pub type NodeLayout = (AlignmentKind, Option<[f32; 3]>);

/// `viewer_core::StructureCut::depth`: an element `viewer_core::StructureCut::DEPTH` deep still
/// had children, and they were not read (ADR 8974).
pub const STRUCTURE_CUT_DEPTH: u32 = 1 << 0;
/// `viewer_core::StructureCut::nodes`: the walk stopped at `viewer_core::StructureCut::NODES`
/// elements with more of the page ahead.
pub const STRUCTURE_CUT_NODES: u32 = 1 << 1;
/// `viewer_core::StructureCut::children`: an element's `/K` held more children than were read.
pub const STRUCTURE_CUT_CHILDREN: u32 = 1 << 2;
/// `viewer_core::StructureCut::page_route`: a route from the page to its elements held more than
/// was looked up.
pub const STRUCTURE_CUT_PAGE_ROUTE: u32 = 1 << 3;
/// `viewer_core::StructureCut::recovered`: the parent tree and the `/K` chain disagree, and the
/// page was read from the whole tree — a recovery, not a cut.
pub const STRUCTURE_CUT_RECOVERED: u32 = 1 << 4;
/// `viewer_core::StructureCut::options`: the page's choice fields hold more options than
/// `viewer_core::StructureCut::OPTIONS`, and the ones past it were left out (ADR 9762).
pub const STRUCTURE_CUT_OPTIONS: u32 = 1 << 5;
/// `viewer_core::StructureCut::table_rows`: a table continued from other pages has more elements
/// than were counted, so its later cells state no row or column (ADR 9761).
pub const STRUCTURE_CUT_TABLE_ROWS: u32 = 1 << 6;
/// `viewer_core::StructureCut::field_text`: the page's fields say more than
/// `viewer_core::StructureCut::FIELD_TEXT` bytes, and the text past it was left out (ADR 9934).
pub const STRUCTURE_CUT_FIELD_TEXT: u32 = 1 << 7;
/// `viewer_core::StructureCut::cell_headers`: the page's table cells have more headers than
/// `viewer_core::StructureCut::CELL_HEADERS`, and the cells after them name none (ADR 10037).
pub const STRUCTURE_CUT_CELL_HEADERS: u32 = 1 << 8;
/// `viewer_core::StructureCut::stated_text`: the page's elements state more than
/// `viewer_core::StructureCut::STATED_TEXT` bytes of descriptions, titles and languages, and what
/// comes after was left out (ADR 10487).
pub const STRUCTURE_CUT_STATED_TEXT: u32 = 1 << 9;

/// `viewer_core::DrawnText` is absent: the page's structure reaches it, or it drew no text.
pub const DRAWN_NONE: i32 = 0;
/// `viewer_core::DrawnOrder::PageContent`: §14.8.2.5.1's page content order.
pub const DRAWN_PAGE_CONTENT: i32 = 1;
/// `viewer_core::DrawnOrder::ArticleThreads`: §12.4.3's beads on the page, thread by thread, and
/// then what no bead covers in page content order.
pub const DRAWN_ARTICLE_THREADS: i32 = 2;

/// §14.7's logical structure for every page the arrangement is showing.
///
/// **Two indices, and the standard is why.** [`viewer_core::PageStructure`] carries one tree per
/// page because §14.7.5.2's marked-content identifier "uniquely identifies the marked-content
/// sequence within its content stream" and §14.7.5.4 keys the route in from *that page's*
/// `/StructParents` — so two pages' trees share no numbering, and a flat list across the screen
/// would have had to renumber one page's tree against another's with no order to follow. A caller
/// walks pages, then nodes, and every index a node carries — its parent, its headers — is into
/// that page's own list.
///
/// Within a page the tree is a flat list with a parent index, which is not this ABI's flattening
/// at all: it is the shape [`viewer_core::AccessibilityNode`] already has, because that is what
/// AccessKit and AT-SPI want.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Structure {
    /// One entry per page on the screen, in page order.
    pages: Vec<PageStructure>,
}

impl Structure {
    /// Takes what [`viewer_core::Answer::Accessibility`] held.
    #[must_use]
    pub fn new(pages: Vec<PageStructure>) -> Self {
        Self { pages }
    }

    /// How many pages the arrangement is showing.
    #[must_use]
    pub fn len(&self) -> usize {
        self.pages.len()
    }

    /// Whether there are none, which is a viewer with nothing open.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pages.is_empty()
    }

    /// Which page an entry is about, and how many nodes its tree has.
    ///
    /// Zero nodes is an answer rather than a silence: §14.7 leaves a producer free to state no
    /// structure, and a reader that invented a reading order for an untagged page would be
    /// presenting a guess where a person is entitled to the author's answer.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such entry.
    pub fn page(&self, entry: usize) -> Result<(usize, usize), Status> {
        self.pages
            .get(entry)
            .map(|page| (page.page, page.nodes.len()))
            .ok_or(Status::OutOfRange)
    }

    /// How many annotations of the page no element of the entry names (ADR 10055), addressed by the
    /// node functions from [`Self::page`]'s count on: the first of them is the node past the last
    /// element.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such entry.
    pub fn unreached(&self, entry: usize) -> Result<usize, Status> {
        self.pages
            .get(entry)
            .map(|page| page.widgets.len())
            .ok_or(Status::OutOfRange)
    }

    /// Which bounds cut an entry's tree, as the `QUORRA_STRUCTURE_CUT_*` bits (ADR 8974).
    ///
    /// Zero is a page read whole. Each bound is this reader's and not §14.7.2's, so a page with a
    /// bit set holds more than its nodes say, and [`STRUCTURE_CUT_RECOVERED`] is a page read from
    /// the whole tree because its parent tree and its `/K` chain disagree.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such entry.
    pub fn cut(&self, entry: usize) -> Result<u32, Status> {
        let cut = self.pages.get(entry).ok_or(Status::OutOfRange)?.cut;
        Ok([
            (cut.depth, STRUCTURE_CUT_DEPTH),
            (cut.nodes, STRUCTURE_CUT_NODES),
            (cut.children, STRUCTURE_CUT_CHILDREN),
            (cut.page_route, STRUCTURE_CUT_PAGE_ROUTE),
            (cut.recovered, STRUCTURE_CUT_RECOVERED),
            (cut.options, STRUCTURE_CUT_OPTIONS),
            (cut.table_rows, STRUCTURE_CUT_TABLE_ROWS),
            (cut.field_text, STRUCTURE_CUT_FIELD_TEXT),
            (cut.cell_headers, STRUCTURE_CUT_CELL_HEADERS),
            (cut.stated_text, STRUCTURE_CUT_STATED_TEXT),
        ]
        .into_iter()
        .filter(|(set, _)| *set)
        .fold(0, |bits, (_, bit)| bits | bit))
    }

    /// One node, by page entry and index into that page's own list: its elements, and past them
    /// the annotations none of them names.
    fn node(&self, entry: usize, index: usize) -> Result<&AccessibilityNode, Status> {
        let page = self.pages.get(entry).ok_or(Status::OutOfRange)?;
        page.nodes
            .iter()
            .chain(&page.widgets)
            .nth(index)
            .ok_or(Status::OutOfRange)
    }

    /// A node's place in its page's tree and the two facts a screen reader decides on.
    ///
    /// `substituted` is §14.9.3's and §14.9.5's substitution: an element stating `/Alt` or `/E` has
    /// said what to speak *instead of* its content, so a client handing this to a platform API
    /// stops there rather than descending. It is not a nicety — descending anyway reads the
    /// element twice.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such page or node.
    pub fn shape(&self, entry: usize, index: usize) -> Result<NodeFacts, Status> {
        let node = self.node(entry, index)?;
        Ok((
            node.parent,
            node.substituted,
            node.header_scope.map(ScopeKind::of),
        ))
    }

    /// Table 380's decoration and position as they reach the element's own text (ADR 2384).
    ///
    /// **They belong on [`Self::lines`] and on nothing else**: `viewer-core` resolved each entry by
    /// its cell's own reach — `/TextDecorationType` "shall not apply to nested BLSEs or to content
    /// items other than text" — so a caller whose platform inherits text attributes down its own
    /// tree sets them on this element's text runs, never on the element, or a paragraph's underline
    /// reaches the block nested inside it. A colour of `None` is the entry's default, "the current
    /// fill colour in effect at the start of its associated content", which the readback does not
    /// carry, and it crosses as an absence rather than as a colour this program made up (ADR 2422).
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such page or node.
    pub fn style(&self, entry: usize, index: usize) -> Result<NodeStyle, Status> {
        let node = self.node(entry, index)?;
        Ok((
            DecorationKind::of(node.decoration),
            node.decoration_colour,
            PositionKind::of(node.position),
        ))
    }

    /// Table 379's alignment and Table 378's background as they reach the element's own text
    /// (ADRs 3191, 3278).
    ///
    /// **They belong on [`Self::lines`]**, as [`Self::style`]'s do: `viewer-core` resolved the
    /// alignment by `/TextAlign`'s inheritance and turned its start and end edges into page sides
    /// by the element's writing mode, and the background as the nearest stated fill behind the
    /// text. A background of `None` is the page showing through, which is no colour an attribute
    /// states, and it crosses as an absence.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such page or node.
    pub fn layout(&self, entry: usize, index: usize) -> Result<NodeLayout, Status> {
        let node = self.node(entry, index)?;
        Ok((AlignmentKind::of(node.alignment), node.background))
    }

    /// One of the node's three strings, and `""` for a language no ancestor states.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such page or node.
    pub fn text(&self, entry: usize, index: usize, which: ElementKind) -> Result<&str, Status> {
        let node = self.node(entry, index)?;
        Ok(match which {
            ElementKind::Role => node.role.as_str(),
            ElementKind::Name => node.name.as_str(),
            ElementKind::Language => node.language.as_deref().unwrap_or_default(),
        })
    }

    /// Where the element's own text was drawn, in device pixels of the viewport.
    ///
    /// Empty for an element whose content drew no text — a figure, a table cell holding an image
    /// — which is a statement about this program's text layer rather than about the element, and
    /// is why [`Self::rectangle`] exists beside it.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such page or node.
    pub fn quads(&self, entry: usize, index: usize) -> Result<Vec<[f32; 8]>, Status> {
        Ok(self.node(entry, index)?.quads.clone())
    }

    /// One of the node's two rectangles, `[x0, y0, x1, y1]` in the same device pixels.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such page or node, [`Status::NoAnswer`] where the
    /// node has no rectangle of that kind — which for [`BoxKind::Drawn`] is every element whose
    /// content is a picture, and is a fact a caller may want rather than a failure.
    pub fn rectangle(
        &self,
        entry: usize,
        index: usize,
        which: BoxKind,
    ) -> Result<[f32; 4], Status> {
        let node = self.node(entry, index)?;
        match which {
            BoxKind::Stated => node.bounds,
            BoxKind::Drawn => node.drawn,
        }
        .ok_or(Status::NoAnswer)
    }

    /// How many header cells §14.8.4.8.3 associates with this element.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such page or node.
    pub fn headers(&self, entry: usize, index: usize) -> Result<usize, Status> {
        Ok(self.node(entry, index)?.headers.len())
    }

    /// One of those header cells, as an index into **this page's** node list.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such page, node or header.
    pub fn header(&self, entry: usize, index: usize, header: usize) -> Result<usize, Status> {
        self.node(entry, index)?
            .headers
            .get(header)
            .copied()
            .ok_or(Status::OutOfRange)
    }

    /// How many lines of text the element's own content items drew.
    ///
    /// **What a platform text interface is built on**: `QUORRA_ELEMENT_NAME` is what the element is
    /// *called* and this is what it *says*, with each character's place beside it, which is what
    /// `org.a11y.atspi.Text`'s `GetCharacterExtents` and `GetOffsetAtPoint` need and what no string
    /// can answer.
    ///
    /// Zero for an element stating §14.9.3's `/Alt` or §14.9.5's `/E` — the phrase substitutes for
    /// the whole element, which is what `quorra_structure_node`'s `substituted` also says — and for
    /// one whose content drew no text, which is most of them.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such page or node.
    pub fn lines(&self, entry: usize, index: usize) -> Result<usize, Status> {
        Ok(self.node(entry, index)?.lines.len())
    }

    /// One line's text, and how many character codes produced it.
    ///
    /// The two come from one call because the invariant between them is what a text interface
    /// rests on: the sum of the characters' byte counts is this string's length, so an offset into
    /// the text and an index into the characters convert into each other without either side
    /// guessing.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such page, node or line.
    pub fn line(&self, entry: usize, index: usize, line: usize) -> Result<(&str, usize), Status> {
        self.node(entry, index)?
            .lines
            .get(line)
            .map(|line| (line.text.as_str(), line.characters.len()))
            .ok_or(Status::OutOfRange)
    }

    /// An untagged page's text, or that of a page its document's structure does not reach: which
    /// order it is in, as a `QUORRA_DRAWN_*`, and how many lines (`viewer_core::DrawnText`, ADRs
    /// 3993, 4464 and 9401).
    ///
    /// [`DRAWN_NONE`] and no lines where the page has a structure that reaches it, where it is not
    /// yet read, or where it drew no text: an empty node list says the page is untagged, and this
    /// is what a host reads to a person instead.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such entry.
    pub fn drawn(&self, entry: usize) -> Result<(i32, usize), Status> {
        let page = self.pages.get(entry).ok_or(Status::OutOfRange)?;
        Ok(page.drawn.as_ref().map_or((DRAWN_NONE, 0), |drawn| {
            let order = match drawn.order {
                viewer_core::DrawnOrder::PageContent => DRAWN_PAGE_CONTENT,
                viewer_core::DrawnOrder::ArticleThreads => DRAWN_ARTICLE_THREADS,
            };
            (order, drawn.lines.len())
        }))
    }

    /// One line of [`Self::drawn`]'s text, and how many character codes produced it, as
    /// [`Self::line`] answers an element's.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such entry, or no such line of its drawn text.
    pub fn drawn_line(&self, entry: usize, line: usize) -> Result<(&str, usize), Status> {
        self.pages
            .get(entry)
            .and_then(|page| page.drawn.as_ref())
            .and_then(|drawn| drawn.lines.get(line))
            .map(|line| (line.text.as_str(), line.characters.len()))
            .ok_or(Status::OutOfRange)
    }

    /// One run of the languages inside the node's name: the byte of the name it starts at, and its
    /// BCP 47 tag, `""` for §14.9.2.2's unknown language.
    ///
    /// None at all where the whole name is in the node's own language, which is the ordinary case;
    /// otherwise the first starts at 0 (`viewer_core::AccessibilityNode::name_languages`, ADR 8950).
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such page, node or run.
    pub fn name_language_run(
        &self,
        entry: usize,
        index: usize,
        run: usize,
    ) -> Result<(usize, &str), Status> {
        self.node(entry, index)?
            .name_languages
            .get(run)
            .map(|(start, tag)| (*start, tag.as_str()))
            .ok_or(Status::OutOfRange)
    }

    /// One run of the languages inside one line of the node's own text, in
    /// [`Self::name_language_run`]'s shape: the byte of the line's text it starts at, and its tag.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such page, node, line or run.
    pub fn line_language_run(
        &self,
        entry: usize,
        index: usize,
        line: usize,
        run: usize,
    ) -> Result<(usize, &str), Status> {
        self.node(entry, index)?
            .lines
            .get(line)
            .and_then(|line| line.languages.get(run))
            .map(|(start, tag)| (*start, tag.as_str()))
            .ok_or(Status::OutOfRange)
    }

    /// One character code's share of a line: how many bytes of the line's text it produced, and
    /// where its glyph is.
    ///
    /// **The unit is the *code* rather than the character**, which is `viewer_core::Character`'s
    /// own reading and the reason the byte count crosses at all: a code mapped through `/ToUnicode`
    /// to several characters — a ligature read back as `ffi` — drew one glyph in one place, and
    /// splitting its box into thirds would invent positions the file does not state.
    ///
    /// The rectangle is `[x0, y0, x1, y1]` in the device pixels of the viewport every other shape
    /// in this ABI is in.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such page, node, line or character.
    pub fn character(
        &self,
        entry: usize,
        index: usize,
        line: usize,
        character: usize,
    ) -> Result<(usize, [f32; 4]), Status> {
        self.node(entry, index)?
            .lines
            .get(line)
            .and_then(|line| line.characters.get(character))
            .map(|character| (character.bytes, character.bounds))
            .ok_or(Status::OutOfRange)
    }
}

/// §12.3.5's portable collection: Table 153's columns, its folders, and where to open.
///
/// **The clause is a `shall` on a viewer** — "\[i]f this dictionary is present in a PDF document,
/// the interactive PDF processor shall present the document as a portable collection" — so what a
/// caller needs is everything required to *arrange* the files it already reads with
/// `quorra_attachments_read`, and nothing that is merely decoration.
///
/// Three things cross and the third is the one a caller could not compute. The **columns** are
/// Table 155's fields in `/O` order, which the table calls "\[t]he relative order of the field name
/// in the user interface"; the **folders** are §12.3.5.2's tree, flattened depth first with a depth
/// on each row exactly as §12.3.3's outline is; and `folder_of` is §12.3.5.2's own grammar for an
/// `/EmbeddedFiles` key, which says which folder a file is in. Without the last one a caller holds
/// a folder tree and a file list and no way to put one inside the other.
///
/// `/Sort`, `/Navigator`, `/Colors` and `/Split` are deliberately not here, and this is a
/// statement rather than an omission: each of the four describes how a *particular* layout would
/// look, and this boundary's standing rule is that a look belongs to the platform — the same rule
/// that keeps a selection's colour out of [`crate::shapes::Quads`]. A caller that wants the
/// document's suggestions rather than its own is asking for something no host has yet wanted; it
/// would be four more accessors on this handle and no new decision.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Collection {
    /// Table 153's `/View`, as a number.
    view: crate::kinds::CollectionViewKind,
    /// §12.3.5.1's resolved outcome, and the `/EmbeddedFiles` key where it names one.
    initial: (crate::kinds::InitialKind, String),
    /// The schema's fields in `/O` order.
    columns: Vec<Column>,
    /// §12.3.5.2's folder tree, depth first.
    folders: Vec<FolderRow>,
    /// Table 153's `/Sort` applied: the `/EmbeddedFiles` keys in the order the collection states
    /// its items "shall be sorted in the user interface", empty where it states no `/Sort`.
    ///
    /// The *order* rather than the values it was computed from, for the reason `initial` is
    /// resolved before it crosses: the values sit in two places a caller does not hold at once,
    /// and a C caller pairing them up would be a fourth answer to one `shall` (ADR 1168).
    order: Vec<String>,
    /// Table 160's `/Layout`, in the document's own order of preference, empty where the
    /// collection states no `/Navigator`.
    ///
    /// The whole list rather than one selection, because §12.3.6's rule is about what the
    /// *processor* can draw — "the first one it is capable of displaying" — and what a caller of
    /// this library can draw is the caller's own fact (ADR 1168).
    layouts: Vec<(crate::kinds::NavigatorKind, String)>,
    /// Table 158's `/Direction` `N`: whether the whole window region is the file list's.
    ///
    /// One boolean and not the split dictionary, because one entry of it is addressed to a
    /// processor and the rest are not: `N` says the window is not divided at all, which is a fact
    /// about the document a caller cannot derive, while `H`, `V` and `/Position` state where a
    /// splitter bar goes in an initial view this library draws nothing of (ADRs 1168, 1252).
    whole_window: bool,
}

/// What [`Collection::column`] answers: the subtype, where its value lives, `/O`, `/V` and `/E`.
///
/// A named alias rather than a bare tuple because five values in a row is where a reader stops
/// counting — and deliberately not a `#[repr(C)]` struct, which is the one kind of change
/// [`crate::abi::layouts::QUORRA_ABI_VERSION`] exists to guard: `quorra_collection_column` writes five
/// out-parameters instead.
pub type ColumnFacts = (ColumnKind, bool, Option<i64>, bool, bool);

/// One column of a collection. Table 155.
#[derive(Debug, Clone, PartialEq)]
struct Column {
    /// Which subtype, and the name the file wrote for one this standard does not define.
    kind: (ColumnKind, String),
    /// `/N`, the name shown to a person.
    name: String,
    /// The `/Schema` key, which §7.11.6's collection item addresses values by.
    key: String,
    /// `/O`, where the file states one.
    order: Option<i64>,
    /// `/V`, "\[t]he initial visibility of the field".
    visible: bool,
    /// `/E`, whether a processor "should provide support for editing the field value".
    editable: bool,
}

/// One folder of §12.3.5.2's tree.
#[derive(Debug, Clone, PartialEq)]
struct FolderRow {
    /// `/ID`, "a non-negative integer value representing the unique folder identification number",
    /// and the number an `/EmbeddedFiles` key refers to.
    id: u32,
    /// How far in it is, zero at the root.
    depth: u32,
    /// `/Name` and `/Desc`.
    text: [String; 2],
    /// Whether `/Thumb` is present.
    has_thumbnail: bool,
}

impl Collection {
    /// Takes what [`viewer_core::Answer::Collection`] held.
    #[must_use]
    pub fn new(
        collection: &pdf_model::collection::Collection,
        initial: &pdf_model::collection::Initial,
        order: Vec<String>,
    ) -> Self {
        // Table 155's `/O` order, with a field stating none after every field that states one and
        // then by key — which is the only order left when the file states none, and is the order
        // `viewer-ui` already draws them in.
        let mut columns: Vec<Column> = collection
            .schema
            .iter()
            .map(|(key, field)| {
                let (kind, subtype) = ColumnKind::of(&field.kind);
                Column {
                    kind: (kind, subtype.to_owned()),
                    name: field.name.clone(),
                    key: key.clone(),
                    order: field.order,
                    visible: field.visible,
                    editable: field.editable,
                }
            })
            .collect();
        columns.sort_by(|left, right| {
            left.order
                .unwrap_or(i64::MAX)
                .cmp(&right.order.unwrap_or(i64::MAX))
                .then_with(|| left.key.cmp(&right.key))
        });
        let mut folders = Vec::new();
        if let Some(root) = collection.folders.as_ref() {
            push_folders(root, 0, &mut folders);
        }
        let (kind, name) = crate::kinds::InitialKind::of(initial);
        Self {
            view: crate::kinds::CollectionViewKind::of(collection.view),
            initial: (kind, name.to_owned()),
            columns,
            folders,
            whole_window: viewer_host::panel::whole_window(collection),
            order,
            layouts: collection
                .navigator
                .as_ref()
                .map_or_else(Vec::new, |navigator| {
                    navigator
                        .layouts
                        .iter()
                        .map(|layout| {
                            let (kind, name) = crate::kinds::NavigatorKind::of(layout);
                            (kind, name.to_owned())
                        })
                        .collect()
                }),
        }
    }

    /// How many named layouts §12.3.6's navigator states, or zero where the collection states no
    /// `/Navigator` at all.
    #[must_use]
    pub fn layouts(&self) -> usize {
        self.layouts.len()
    }

    /// One named layout and, for [`crate::kinds::NavigatorKind::Custom`], the name the file wrote.
    #[must_use]
    pub fn layout(&self, index: usize) -> Option<(crate::kinds::NavigatorKind, &str)> {
        self.layouts
            .get(index)
            .map(|(kind, name)| (*kind, name.as_str()))
    }

    /// How many `/EmbeddedFiles` keys Table 153's `/Sort` put in an order.
    ///
    /// Zero where the document states no `/Sort`, which is the collection saying nothing about
    /// the order — and a caller then shows the files in whatever order `quorra_attachments_read`
    /// listed them, which is the `/EmbeddedFiles` tree's own.
    #[must_use]
    pub fn ordered(&self) -> usize {
        self.order.len()
    }

    /// The `/EmbeddedFiles` key at one place in that order.
    #[must_use]
    pub fn order_key(&self, index: usize) -> Option<&str> {
        self.order.get(index).map(String::as_str)
    }

    /// Table 153's `/View`.
    #[must_use]
    pub fn view(&self) -> crate::kinds::CollectionViewKind {
        self.view
    }

    /// Table 158's `/Direction` `N`: whether the file navigation view takes the whole window.
    ///
    /// §12.3.5.1, Table 158:
    ///
    /// > N indicates that the window is not split. The entire window region shall be dedicated to
    /// > the file navigation view.
    ///
    /// The one entry of the collection split dictionary that is addressed to a processor rather
    /// than describing a bar, and therefore the one that crosses under ADR 1168's property: a
    /// caller cannot derive it, and the three windows in this tree obey it (ADR 1252). False
    /// while Table 153's `/View` is `H`, because a view the document asked to hide is not one a
    /// window is dedicated to.
    #[must_use]
    pub const fn whole_window(&self) -> bool {
        self.whole_window
    }

    /// §12.3.5.1's outcome, and the `/EmbeddedFiles` key for [`crate::kinds::InitialKind::Embedded`].
    ///
    /// The key is `""` for the other three, which name no file: the container is the document
    /// already on the screen, the first file is whichever a caller lists first, and an empty
    /// collection has none.
    #[must_use]
    pub fn initial(&self) -> (crate::kinds::InitialKind, &str) {
        (self.initial.0, self.initial.1.as_str())
    }

    /// How many columns the schema states.
    ///
    /// Zero is a permission rather than a gap: Table 153 says an absent schema lets a processor
    /// "choose useful defaults that are known to exist in a file specification dictionary, such as
    /// the file name, file size, and modified date", so an empty list is the document declining to
    /// choose and the caller choosing instead.
    #[must_use]
    pub fn columns(&self) -> usize {
        self.columns.len()
    }

    /// One column's subtype, its `/O`, and Table 155's two booleans.
    ///
    /// `in_the_item` is the clause's own division stated rather than derived: the first three
    /// subtypes "identify the types of fields in the collection item … dictionary" and the rest
    /// "identify the types of file-related fields", so it says whether a caller reads §7.11.6's
    /// `/CI` or the file specification it already has.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such column.
    pub fn column(&self, index: usize) -> Result<ColumnFacts, Status> {
        let column = self.columns.get(index).ok_or(Status::OutOfRange)?;
        let in_the_item = matches!(
            column.kind.0,
            ColumnKind::Text | ColumnKind::Date | ColumnKind::Number
        );
        Ok((
            column.kind.0,
            in_the_item,
            column.order,
            column.visible,
            column.editable,
        ))
    }

    /// One of a column's three strings.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such column.
    pub fn column_text(&self, index: usize, which: ColumnTextKind) -> Result<&str, Status> {
        let column = self.columns.get(index).ok_or(Status::OutOfRange)?;
        Ok(match which {
            ColumnTextKind::Name => column.name.as_str(),
            ColumnTextKind::Key => column.key.as_str(),
            ColumnTextKind::Subtype => column.kind.1.as_str(),
        })
    }

    /// How many folders §12.3.5.2's tree holds, counting every level.
    #[must_use]
    pub fn folders(&self) -> usize {
        self.folders.len()
    }

    /// One folder's `/ID`, its depth in the tree, and whether it states a `/Thumb`.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such folder.
    pub fn folder(&self, index: usize) -> Result<(u32, u32, bool), Status> {
        self.folders
            .get(index)
            .map(|folder| (folder.id, folder.depth, folder.has_thumbnail))
            .ok_or(Status::OutOfRange)
    }

    /// One of a folder's two strings, and `""` for a description it does not state.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such folder.
    pub fn folder_text(&self, index: usize, which: FolderTextKind) -> Result<&str, Status> {
        let folder = self.folders.get(index).ok_or(Status::OutOfRange)?;
        let text = match which {
            FolderTextKind::Name => folder.text.first(),
            FolderTextKind::Description => folder.text.get(1),
        };
        // Unreachable: two entries, two variants. A refusal rather than an index, so that no
        // length in this file is trusted twice.
        text.map(String::as_str).ok_or(Status::OutOfRange)
    }
}

/// Walks §12.3.5.2's tree depth first, recording each folder's depth.
///
/// The same flattening [`crate::panels`] does for §12.3.3, and for the same reason stated there: a
/// tree is the one shape a C ABI cannot hand over as itself.
fn push_folders(folder: &pdf_model::collection::Folder, depth: u32, into: &mut Vec<FolderRow>) {
    into.push(FolderRow {
        id: folder.id,
        depth,
        text: [
            folder.name.clone(),
            folder.description.clone().unwrap_or_default(),
        ],
        has_thumbnail: folder.has_thumbnail,
    });
    for child in &folder.children {
        push_folders(child, depth.saturating_add(1), into);
    }
}

#[cfg(test)]
mod tests {
    use super::{Collection, Matches, Popups};

    /// A miniature held one byte a sample is counted and copied as its four-byte twin is (ADR
    /// 6453): the interface hands its caller RGBA8, whatever the decode held.
    #[test]
    fn a_one_byte_miniature_is_counted_and_copied_as_its_twin() {
        use std::sync::Arc;

        use pdf_render::{Image, SampleAlpha, SampleLayout};

        for layout in [
            SampleLayout::Grey,
            SampleLayout::Coverage {
                paint: [200, 30, 90, 180],
            },
        ] {
            let one_byte = Image {
                width: 3,
                height: 2,
                data: Arc::new(vec![0, 255, 7, 90, 128, 33]),
                layout,
                interpolate: false,
                sample_alpha: SampleAlpha::Shape,
            };
            let twin = Image {
                data: Arc::new(one_byte.rgba_samples().into_owned()),
                layout: SampleLayout::Rgba,
                ..one_byte.clone()
            };
            let handed = |image: &Image| {
                let miniature = super::Miniature::new(pdf_model::thumbnail::Thumbnail {
                    image: image.clone(),
                    permitted_colour_space: true,
                    permitted_subtype: true,
                });
                let info = miniature.info();
                let mut copied = vec![0; 3 * 2 * 4];
                let written = miniature.copy(&mut copied);
                (info, written, copied)
            };
            assert_eq!(handed(&one_byte), handed(&twin), "{layout:?}");
        }
    }
    use crate::kinds::{ColumnTextKind, FolderTextKind, InitialKind, NoteKind};
    use crate::status::Status;

    /// A match is a list of shapes, so *next match* is not *next quadrilateral*.
    ///
    /// The property the two-index shape exists for: a term wrapped across a line is one occurrence
    /// drawn as two quadrilaterals, and a caller stepping through hits must not visit it twice.
    #[test]
    fn an_occurrence_broken_across_two_lines_is_one_match_and_two_shapes() {
        let matches = Matches::new(vec![vec![[0.0; 8], [1.0; 8]], vec![[2.0; 8]]]);
        assert_eq!(matches.len(), 2);
        assert_eq!(matches.quads(0).map(|quads| quads.len()), Ok(2));
        assert_eq!(matches.quads(1).map(|quads| quads.len()), Ok(1));
        assert_eq!(matches.quads(2), Err(Status::OutOfRange));
        assert!(Matches::default().is_empty());
    }

    /// A stop's leader crosses the C ABI with the stop (ADR 1726), so a note whose tab reaches one
    /// says nothing about it among what is not carried out, and the stop answers its pattern.
    #[test]
    fn a_leader_crosses_with_its_stop_and_is_not_said() {
        use pdf_model::popup::{
            Measure, RichLeader, RichLeaderPattern, RichNote, RichParagraph, RichRun, RichSpacing,
            RichTabAlign, RichTabStop,
        };
        let run = RichRun {
            text: "a\tb".to_owned(),
            families: Vec::new(),
            size: Measure {
                per_base: 1.0,
                points: 0.0,
            },
            bold: false,
            italic: false,
            colour: None,
            underlines: 0,
            underline_by_word: false,
            line_through: false,
            rise: Measure::default(),
            letter_spacing: RichSpacing::default(),
            horizontal_scale: 1.0,
            vertical_scale: 1.0,
        };
        let leader = RichLeader {
            pattern: RichLeaderPattern::Dots,
            width: None,
        };
        let note = RichNote {
            paragraphs: vec![RichParagraph {
                align: None,
                level: 0,
                tag: None,
                runs: vec![run],
                tab_interval: None,
                tab_stops: vec![RichTabStop {
                    align: RichTabAlign::Left,
                    at: Measure {
                        per_base: 0.0,
                        points: 72.0,
                    },
                    leader: Some(leader.clone()),
                }],
            }],
            unapplied: Vec::new(),
        };
        let popups = Popups::new(&[viewer_core::PopupWindow {
            annotation: pdf_syntax::ObjectId {
                number: 9,
                generation: 0,
            },
            parent: None,
            note: None,
            quad: [0.0; 8],
            title: None,
            text: Some("a\tb".to_owned()),
            modified: None,
            colour: None,
            subject: None,
            created: None,
            rich: Some(note),
            replies: Vec::new(),
        }]);
        assert_eq!(popups.rich(0, 0).map(|note| note.unapplied.len()), Ok(0));
        assert_eq!(
            popups
                .rich_stop(0, 0, (0, 0))
                .map(|stop| stop.leader.as_ref()),
            Ok(Some(&leader))
        );
        assert_eq!(
            popups
                .rich_stop(0, 0, (0, 1))
                .map(|stop| stop.leader.is_some()),
            Err(Status::OutOfRange)
        );
    }

    /// A window with no title answers an empty string; one past the end is refused.
    #[test]
    fn a_note_that_is_not_there_is_refused_and_one_with_no_title_is_not() {
        let popups = Popups::default();
        assert!(popups.is_empty());
        assert_eq!(popups.text(0, NoteKind::Title), Err(Status::OutOfRange));
        assert_eq!(popups.quad(0), Err(Status::OutOfRange));
        assert_eq!(popups.colour(0), Err(Status::OutOfRange));
    }

    /// A document that states no collection still answers Table 153's defaults for one that does.
    ///
    /// What is asserted here is the *ordering* rule, because it is the one piece of policy this
    /// type applies: Table 155's `/O` is "[t]he relative order of the field name in the user
    /// interface", a field stating none has no place in that order, and a caller drawing columns
    /// in map order would put them in whatever order the keys sort in.
    #[test]
    fn columns_come_out_in_table_155s_own_order_and_a_field_without_one_comes_last() {
        let mut schema = std::collections::BTreeMap::new();
        for (key, name, order) in [
            ("aaa", "Third", None),
            ("zzz", "First", Some(1_i64)),
            ("mmm", "Second", Some(2_i64)),
        ] {
            schema.insert(
                key.to_owned(),
                pdf_model::collection::Field {
                    kind: pdf_model::collection::FieldKind::Text,
                    name: name.to_owned(),
                    order,
                    visible: true,
                    editable: false,
                },
            );
        }
        let collection = pdf_model::collection::Collection {
            schema,
            ..pdf_model::collection::Collection::default()
        };
        let flat = Collection::new(
            &collection,
            &pdf_model::collection::Initial::FirstFile,
            Vec::new(),
        );
        assert_eq!(flat.columns(), 3);
        assert_eq!(flat.column_text(0, ColumnTextKind::Name), Ok("First"));
        assert_eq!(flat.column_text(1, ColumnTextKind::Name), Ok("Second"));
        assert_eq!(flat.column_text(2, ColumnTextKind::Name), Ok("Third"));
        assert_eq!(flat.column_text(2, ColumnTextKind::Key), Ok("aaa"));
        assert_eq!(flat.column_text(0, ColumnTextKind::Subtype), Ok("S"));
        assert_eq!(
            flat.column_text(3, ColumnTextKind::Name),
            Err(Status::OutOfRange)
        );
        assert_eq!(flat.initial(), (InitialKind::FirstFile, ""));
        assert_eq!(flat.folders(), 0);
        assert_eq!(
            flat.folder_text(0, FolderTextKind::Name),
            Err(Status::OutOfRange)
        );
    }

    /// §12.3.5.2's tree is flattened parent-first with a depth on every row.
    #[test]
    fn a_folder_tree_crosses_depth_first_with_its_identification_numbers() {
        let leaf = pdf_model::collection::Folder {
            id: 2,
            name: "Inner".to_owned(),
            description: None,
            item: pdf_model::collection::Item::default(),
            has_thumbnail: false,
            children: Vec::new(),
        };
        let root = pdf_model::collection::Folder {
            id: 1,
            name: "Outer".to_owned(),
            description: Some("the root".to_owned()),
            item: pdf_model::collection::Item::default(),
            has_thumbnail: true,
            children: vec![leaf],
        };
        let collection = pdf_model::collection::Collection {
            folders: Some(root),
            ..pdf_model::collection::Collection::default()
        };
        let flat = Collection::new(
            &collection,
            &pdf_model::collection::Initial::Container,
            Vec::new(),
        );
        assert_eq!(flat.folders(), 2);
        assert_eq!(flat.folder(0), Ok((1, 0, true)));
        assert_eq!(flat.folder(1), Ok((2, 1, false)));
        assert_eq!(
            flat.folder_text(0, FolderTextKind::Description),
            Ok("the root")
        );
        assert_eq!(flat.folder_text(1, FolderTextKind::Description), Ok(""));
    }
}
