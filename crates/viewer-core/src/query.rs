//! What a host may ask the viewer, synchronously, without producing an event.
//!
//! The second channel, and it exists for one reason: **interaction happens faster than
//! rendering**. Hit-testing a point, laying a selection highlight over a page or drawing a
//! caret are things a host does between two frames, and a host that had to post a command and
//! wait for an event to come back would feel every one of them.
//!
//! Everything here reads. Nothing here changes anything, which is what [`crate::Viewer::query`]
//! taking `&self` states in the type system rather than in a comment.

use std::borrow::Cow;

use pdf_syntax::ObjectId;

use crate::command::Viewing;
use crate::page_pixels::PagePixels;
use crate::viewer::DocumentId;

/// Which annotation [`Query::Annotation`] asks about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Holding {
    /// The one on top under a point, in device pixels from the viewport's top-left corner.
    At((f32, f32)),
    /// This one, wherever it now is.
    Object(ObjectId),
}

/// A question about the viewer's state.
///
/// The lifetime is [`Query::Find`]'s alone: a search takes a string a host already has, and
/// copying it to ask a question about a page would be the one allocation on a path a person
/// drives from a keyboard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Query<'a> {
    /// How many pages the focused document has.
    PageCount,
    /// Which page is showing, and what it is called.
    CurrentPage,
    /// Where the reader is looking: the page, the magnification and the scroll, together.
    ///
    /// **The one question in this vocabulary whose answer a host hands straight back**, as
    /// [`crate::Command::View`]. It exists because the commands that make a view are relative and
    /// clamped, so a host that issued every one of them still cannot say where the reader ended
    /// up: `Zoom::In` three times and once out is not a net two steps when the ladder has a
    /// range, and a `Scroll` the viewer stopped at the bottom of a page moved less than it said.
    ///
    /// **Not answerable from [`Query::PageGeometry`]**, which is the neighbour it would otherwise
    /// duplicate. That one's `scale` is device pixels per user space unit — the magnification and
    /// the display's scale multiplied together — so recovering the first needs a division by the
    /// second, and this crate's own magnification refuses to make that round trip for the reason
    /// written beside it: it is not the identity in `f32`, and it is the one place where a pixel
    /// of error becomes a scrollbar. And its `origin` is where the raster *ended up* — centred
    /// for a page smaller than the viewport, laid out from the row's top for a continuous
    /// arrangement — so inverting it into a scroll would be a host holding a second opinion about
    /// this crate's layout arithmetic, which is exactly what that module refuses to have two of.
    ///
    /// [`Answer::None`] when no document is focused.
    View,
    /// Where a page sits on the screen and how large it is drawn.
    ///
    /// The index is zero-based. A page the arrangement does not show has no place on the screen,
    /// so this answers [`Answer::None`] for it — the geometry is a property of the view, not of
    /// the page. **Which pages those are is Table 29's `/PageLayout`**: one under `SinglePage`,
    /// and every page of the column or the spread under the other five.
    PageGeometry(usize),
    /// §12.3.3's outline, as a panel would show it.
    Outline,
    /// §8.11.4.3's `/Order`, as a layer panel would show it.
    Layers,
    /// §7.11.4's embedded files, listed rather than extracted.
    ///
    /// The catalog's `/EmbeddedFiles` tree, which is one of the two homes §7.11.4.1 gives an
    /// embedded file. **The other one is deliberately not here**: §12.5.6.15's file attachment
    /// annotation carries its file on a *page*, so a document-wide list of those costs a walk of
    /// every page's `/Annots` — 78 to 123 ms cold over three runs on ISO 32000-2's 1023 pages,
    /// 13 to 15 ms warm (`pdf-model --example file_attachment_census`) — and every host asks this
    /// query when a document opens, which is where `CLAUDE.md` forbids a full page-tree walk.
    /// Such a file is reached by activating its annotation instead, which is what §12.5.6.15
    /// says activation does; ADR 0295 has the argument and what a lazily-filled panel would need.
    Attachments,
    /// §14.13.2's other form: the associated files the document names and does not carry.
    ///
    /// ISO 32000-2 §14.13.2 gives an associated file two forms, and the attachments panel lists
    /// the second of them, the embedded one:
    ///
    /// > The file specification for an associated file represents either a file external to the
    /// > PDF file or an embedded file stream (see 7.11.4, "Embedded file streams") within the PDF
    /// > file.
    ///
    /// The first form has no stream, so it has no bytes, no size and no media type, and an
    /// [`pdf_model::attachment::Attachment`] cannot hold it. What the producer stated of it is a
    /// name and Table 43's `/AFRelationship`, and those are what this answers with, for the panel
    /// to list beside the files it can save — a row with no save action, because this program
    /// follows no path a document names (`doc/questions/A45`, ADR 2799).
    ///
    /// The population is the one [`Query::Attachments`] lists from: §14.13.3's catalog `/AF` and
    /// §14.13.4's `/AF` on the page the reader is on, for the cost that query's own answer gives.
    ExternalFiles,
    /// §12.3.5's portable collection, where the catalog states one.
    ///
    /// The clause is a `shall` on a *viewer*: "\[i]f this dictionary is present in a PDF document,
    /// the interactive PDF processor shall present the document as a portable collection". What
    /// crosses is Table 153 whole — the schema's columns, §12.3.5.2's folder tree, the initial
    /// view — and presenting it is a host's, in the same sense §12.3.3's outline is. **And
    /// §12.3.5.1's `/D`, resolved**, which is the one part of the clause no host could work out
    /// for itself: see [`Answer::Collection`].
    ///
    /// [`Answer::None`] for the 974 corpus documents that state none, which is all of them.
    Collection,
    /// §12.4.3's article threads, as a panel would list them.
    ///
    /// The clause states the *structure* and leaves the way in to a viewer — "\[i]nteractive PDF
    /// processors **may** provide navigation facilities to allow the user to follow a thread from
    /// one bead to the next" — so what crosses is the list and the choosing is a host's.
    /// [`crate::Command::Activate`] on a thread's object follows it, which is the same message an
    /// outline row sends and for the same reason: the *document* decides what activating a thing
    /// means.
    ///
    /// **Read on demand rather than when the document opens.** An article is a list nothing else
    /// consults, and `CLAUDE.md`'s "nothing eager" applies to the two documents in a thousand that
    /// would pay for it at launch — the same decision `interact`'s thread action already makes.
    Articles,
    /// §12.4.2's page label for one page, where the document states one.
    ///
    /// [`Query::CurrentPage`] answers it for the page being shown, which is what a title bar
    /// needs; a list of pages needs it for every row, and the clause is the reason a number will
    /// not do: "\[e]ach page in a PDF document shall be identified by an integer page index …
    /// \[i]t may also be identified by a page label", and a document that labels its front matter
    /// in roman numerals has said its third page is called `iii`.
    PageLabel(usize),
    /// §12.3.4's thumbnail image for one page, decoded, where the page states one.
    ///
    /// **One page at a time and nothing cached here**, which is principle 2 rather than an
    /// oversight: §12.3.4's NOTE says thumbnails "are not required, and can be included for some
    /// pages and not for others", and a thousand-page document that carried one for every page
    /// would decode a thousand images to draw eight. The panel knows which eight it is showing;
    /// this crate does not, and a host that scrolls one keeps what it has already asked for.
    Thumbnail(usize),
    /// §12.3.6's preview picture for one of §12.3.5's file attachments, named by its
    /// `/EmbeddedFiles` key.
    ///
    /// Three of Table 160's named layouts are built out of pictures of the *attachments* rather
    /// than of this document's pages — `FilmStrip`'s "strip of thumbnails", `FreeForm`'s
    /// thumbnails "at a random location on the view", `Linear`'s "large size preview" — and the
    /// standard defines a picture of a document in exactly one place: §12.3.4's `/Thumb`, "an
    /// image that shall be used as a thumbnail image representing the page". So this opens the
    /// named attachment as a document and answers its **first page's** `/Thumb`, which is the
    /// picture that file's own producer wrote for that page.
    ///
    /// [`Answer::None`] where the attachment is not a PDF, states no `/Thumb` on its first page,
    /// or cannot be decoded — which is most attachments, and is a document being quiet rather
    /// than a failure. A host says so instead of drawing a substitute (ADR 1251).
    ///
    /// **One attachment at a time and nothing cached here**, for [`Query::Thumbnail`]'s reason
    /// exactly, and **one level deep**: the picture comes from the attachment's own first page
    /// and this crate never asks an attachment of an attachment, so no chain of embedded files
    /// can be walked by drawing a panel.
    AttachmentPreview(&'a str),
    /// One page of the document, interpreted for paper — the pages of a print operation.
    ///
    /// Zero-based, and [`Answer::None`] for a page that is not there **and for every page while no
    /// print operation is running**: [`crate::Command::Print`] is where §7.6.4.2's bit 3 is asked,
    /// and a readback that produced the printed page without it would be the refusal this
    /// vocabulary exists to keep askable.
    ///
    /// **A query rather than a render request, because a printed page is not a frame.** The
    /// [`crate::Event::NeedsRender`] loop draws what the reader is looking at: one page at the
    /// viewport's own magnification, superseded the moment they scroll. A print job asks for
    /// pages the reader is not looking at, at a resolution the printer chose, and needs them all;
    /// nothing about that is the window's picture. What comes back is the page's display list and
    /// the target to rasterise it onto, which is exactly what `viewer_host::Drawing` already takes.
    ///
    /// Nothing is cached: a print job asks for each page once. ADR 1180.
    PrintPage(usize),
    /// How large one page of the print operation is, without interpreting it.
    ///
    /// The extent [`Query::PrintPage`]'s display list will have — §14.11.2's print boundary that
    /// §12.2's `/PrintArea` names, after §7.7.3.3's `/Rotate` and `/UserUnit` — in default user
    /// space units, answered from the page dictionary alone.
    ///
    /// **Asked before the page is drawn, which is why it is not read off the drawn page**: §12.2,
    /// Table 147's `/PickTrayByPDFSize` states "whether the PDF page size shall be used to select
    /// the input paper tray", so a host honouring it chooses each sheet from the page's size
    /// before the page goes onto it — and the sheet is what §12.5.6.22 places a `FixedPrint`
    /// watermark against, so drawing the page first and choosing its paper afterwards would draw
    /// it against the wrong media (ADR 2919).
    ///
    /// [`Answer::None`] where no print operation is running, for [`Query::PrintPage`]'s reason,
    /// and for a page that is not there.
    PrintSize(usize),
    /// Whether activating at this viewport point would follow a §12.5.6.5 link.
    ///
    /// What a host needs to choose a cursor, which it does on every pointer move — so this is a
    /// query and not a command, and it is the reason the second channel exists. Device pixels
    /// from the viewport's top-left corner.
    LinkAt((f32, f32)),
    /// Whether a glyph of the page's text is under this viewport point.
    ///
    /// **The second thing a host needs to choose a cursor**, beside [`Query::LinkAt`]: over text
    /// a press starts a selection, and a window that shows the same arrow there as over a picture
    /// hides that the text can be selected until somebody drags. ISO 32000-2 states nothing about
    /// a pointer's shape, so the shape is each toolkit's convention; *where the text is* is not
    /// a convention, and no host can answer it, because the glyphs' quadrilaterals are this
    /// crate's (§9.4.4's text rendering matrix, ADR 0118). A query for the same reason `LinkAt`
    /// is one: it is asked on every pointer move. Device pixels from the viewport's top-left
    /// corner. ADR 2856.
    TextAt((f32, f32)),
    /// What the form field at a point is called, where there is one.
    ///
    /// What a host needs before it can send [`crate::Edit::SetField`], and it asks on a click.
    /// Two names come back: [`pdf_model::view::FieldName::qualified`] addresses the field and
    /// [`pdf_model::view::FieldName::shown`] is what §14.9.3 requires a user interface to show.
    FieldAt((f32, f32)),
    /// §12.7's form fields with a widget on a page the arrangement is showing, as a host would
    /// *be* them.
    ///
    /// **The sixth chrome population** (ADR 0235). §12.3.3's outline, §8.11.4.3's layers,
    /// §7.11.4's files, §12.3.5's collection, §12.5.6.14's popups and §12.3.4's thumbnails all
    /// answer as data so that a native host can draw them in a `QTreeView`, an `NSPopover` or its
    /// own icon view. A form field has the strongest claim of the six — a text field *is* a
    /// `QLineEdit` — and without this query a host could only take it as pixels off the raster.
    ///
    /// [`Query::FieldAt`] answers for one *point*, which is what a click has. A host placing
    /// controls has a page and needs every field on it before anybody clicks, with enough to build
    /// the control: §12.7.5's four types, the flags of Tables 227, 229, 231 and 233 that decide
    /// what kind of control it is, Table 234's `/Opt` items, Table 232's `/MaxLen` and its comb
    /// count, and the on-state name §12.7.5.2.3 makes a check box's value.
    ///
    /// The quadrilaterals are in device pixels of the viewport, the same form
    /// [`Selected::quads`], [`Answer::Focus`] and [`PopupWindow::quad`] take — one arithmetic in
    /// one place, which is what ADR 0118 is about.
    ///
    /// **Not at pointer speed.** This walks §12.7.4.1's field tree, so a host asks it when a page
    /// appears and after an edit, exactly as it asks [`Query::Properties`] when a document opens.
    /// A click still asks [`Query::FieldAt`].
    ///
    /// **One list for every page Table 29's arrangement is showing**, not for the current page —
    /// which is what [`crate::Viewer`] answers (ADR 0508). A column
    /// shows several pages, a host asking for controls draws all of them, and a page whose widget
    /// appearances `Command::Delegate` took away while its fields went unanswered would show a form
    /// with holes in it. The fields carry no page number and need none: a widget's quadrilateral is
    /// already in the viewport's own pixels, which is where a host places a control (ADR 0509).
    ///
    /// An empty list for a document with no `/AcroForm` and for pages with no widget on them, which
    /// is most pages of most documents.
    Fields,
    /// Where the caret sits in the field at a point, given how far into the value it is.
    ///
    /// The other half of typing, and the same shape [`Query::Focus`] takes: **the standard states
    /// no caret at all**, so where a text cursor goes is derived from where §12.7.4.3 puts the
    /// next glyph and what it *looks like* — its width, its colour, its blink — is the host's, in
    /// its platform's own convention. §12.5.6.11's caret *annotation* is a different object and
    /// nothing to do with this one. ADR 0211.
    ///
    /// The point names the field, exactly as [`Query::FieldAt`] does and for the reason ADR 0201
    /// gives: a host holds the place it clicked rather than the text it typed, because a field
    /// does not move and §12.7.5.3's truncation means the text can. The offset is a byte offset
    /// into the value [`Answer::Field`] answered with, clamped to its length.
    ///
    /// [`Answer::None`] where no field is there, where its value is not text §12.7.4.3 lays out,
    /// and where the value could not be laid out at all — the last is the same condition that
    /// makes the page report the field, and a caret drawn from a layout that is not on the screen
    /// would be a lie about where a character is going.
    Caret {
        /// Device pixels from the viewport's top-left corner, as [`Query::FieldAt`] takes.
        at: (f32, f32),
        /// How far into the field's value the caret is, in bytes.
        offset: usize,
    },
    /// How far into a field's value a point inside it is, in bytes.
    ///
    /// **[`Query::Caret`]'s inverse**, and the one piece a click that places the cursor and a drag
    /// that selects inside a value both need: that question takes an offset and answers a place,
    /// this takes a place and answers an offset. Both are computed inside §12.7.4.3's own layout,
    /// so an offset this answers with, handed straight back as [`Query::Caret`]'s, puts the caret
    /// where the click was. The standard states neither; ADR 0225 records the choice.
    ///
    /// The answer is the *nearest* boundary between two glyphs and never a refusal for a point in
    /// the wrong place: a drag past the end of a line answers that line's end, one below the last
    /// line answers the last, and an empty field answers zero. A host that has already decided a
    /// press belongs to a field has to be able to put the cursor somewhere.
    ///
    /// [`Answer::None`] in exactly the cases [`Query::Caret`] answers it in.
    Offset {
        /// Device pixels naming the field, exactly as [`Query::Caret`]'s and [`Query::FieldAt`]'s
        /// do — the point a host kept from the press that aimed the keyboard (ADR 0201).
        at: (f32, f32),
        /// Device pixels of the place inside it to measure.
        ///
        /// The same point as `at` on a click, and a different one on every move of a drag —
        /// which is why there are two. A drag that leaves the widget's rectangle is still a drag
        /// inside that field's value, and a single point could not say so.
        point: (f32, f32),
    },
    /// The shapes covering a byte range of a field's value, for a host that draws a highlight.
    ///
    /// **A third question rather than [`Query::Caret`] twice**, and the case that settles it is
    /// §12.7.5.3's Table 231 bit 13: a multiline field's value is broken into lines by the layout,
    /// so a host holding both ends of a selection cannot name the lines *between* them. On a
    /// single-line field it could, and one rule for both is what keeps a host from having two.
    ///
    /// What is deliberately **not** here is the selected *text*. A host reads a field's value back
    /// from [`Answer::Field`] after every keystroke (ADR 0201) and the two offsets are into that
    /// same string, so the characters are a slice it already holds — and copying, cutting and
    /// pasting inside a field are that slice plus [`crate::Edit::SetField`], which needs no
    /// message this vocabulary does not have. ADR 0225.
    ///
    /// [`Answer::None`] in the cases [`Query::Caret`] answers it in; an empty list where the range
    /// covers no glyph, which is what two equal offsets are.
    FieldSelection {
        /// Device pixels naming the field, as [`Query::Offset`]'s does.
        at: (f32, f32),
        /// One end of the range, as a byte offset into the field's value.
        from: usize,
        /// The other end. Either order: what is covered is between them.
        to: usize,
    },
    /// §12.5.6.6: the free text annotation at a point, and what it says now — one a person added
    /// or one the file itself states.
    ///
    /// **The way in to typing on this subtype**, and it is the counterpart of [`Query::FieldAt`]
    /// rather than a second one of it: that question answers with §12.7.4.2's qualified name,
    /// which an annotation has not got, so this one answers with the object —
    /// [`crate::Edit::SetFreeText`] is what names it back.
    ///
    /// The text is Table 166's `/Contents` as the edit log has it now, which a host re-asks after
    /// every keystroke for ADR 0201's reason: the value a host appends to must be the value the
    /// document has, and not one it remembers sending.
    ///
    /// [`Answer::None`] where no such annotation covers the point, where §12.5.3's flags keep the
    /// one that does from interacting with the reader, and where the file states it directly inside
    /// the page's `/Annots`, since an edit names its annotation by object.
    FreeTextAt {
        /// Device pixels from the viewport's top-left corner, as [`Query::FieldAt`] takes.
        at: (f32, f32),
    },
    /// The annotation a person takes hold of to delete, move or resize it, and where it is.
    ///
    /// **The way in to [`crate::Edit::Delete`], [`crate::Edit::Move`] and
    /// [`crate::Edit::Resize`]**, which name an annotation by object: a host asks at the press
    /// for the one under the pointer, then by object for where it now is, after each edit and on
    /// every scroll, to draw the selection and its handles in its own colour. The rectangle is
    /// Table 166's `/Rect` as this session shows it — moved and resized where a person did —
    /// which is the rectangle §12.5.5's Algorithm 8.1 fits the appearance into.
    ///
    /// Answered by `pdf_model::view::arrangeable_on`: an annotation on the screen for a person
    /// (§8.11.3.1's NOTE 2), not a `Popup` or a `Widget`. [`Answer::None`] where none is under
    /// the point, or where the object is on no page now placed.
    Annotation(Holding),
    /// §12.9's measurement: what a path a person traced across the page comes to.
    ///
    /// Viewport points, in the order they were put down. Two of them are the measurement §12.9.1
    /// names — "one specifying the distance between two points" — and more of them are a path,
    /// which Table 267 has number format arrays for: an area, an angle and a slope as well as a
    /// length.
    ///
    /// **A question no host can answer for itself**, which is `doc/ui-boundary.md`'s test for a
    /// new message, and it fails that test twice over. The points are in the viewport's device
    /// pixels and §12.9's `/VP` is in default user space, so the mapping between them is the
    /// arithmetic ADR 0118 keeps in one place; and what a unit of that space is *worth* is
    /// Table 267's conversions and §12.9.2's five formatting steps, which are a reading of the
    /// document. A host holds the gesture and neither half of the answer.
    ///
    /// **A query and not a command**, for this channel's own reason: a person dragging asks on
    /// every pointer move, and the points are the host's own — a rubber band is chrome, drawn
    /// where a selection highlight is drawn, and this crate keeps no state for one. Nothing here
    /// changes anything, which is what [`crate::Viewer::query`] taking `&self` already says.
    ///
    /// [`Answer::None`] where the page states no viewport containing the first point — §12.9.1
    /// chooses that one and no other — and where the path leaves the page it started on, because
    /// a `/VP` is a *page's* array and a measuring system does not continue onto the next sheet.
    Measure(&'a [[f32; 2]]),
    /// Whether anything has been edited since the document opened.
    Dirty,
    /// Whether a [`crate::Command::Save`] of the focused document now would read the language
    /// the host states for what its person types ([`crate::Command::TypingLanguage`]): the
    /// document claims ISO 14289 and the save writes text the person typed
    /// (`pdf_model::view::ViewState::save_reads_typing_language`).
    ///
    /// **A query, for the freeze's own test**: whether the save writes such text is the core's to
    /// know — the claim is in the file and the typed text in the edit log — and the host needs it
    /// to ask its person the language once, on the first save that would state one, and on no
    /// other (`doc/questions/A2092`, ADR 5125). [`Answer::None`] where no document is open.
    SaveReadsTypingLanguage,
    /// How many milliseconds of [`crate::Command::Tick`] may pass before a timer a script set —
    /// `app.setInterval`, `app.setTimeOut` — is owed, or a form `XObject` media clip's play ends
    /// (ADR 4179), the soonest of every open document's.
    ///
    /// **What a host asks after every command to decide whether to tick at all**, because this
    /// crate has no clock and a timer is counted in the ticks a host sends: [`Answer::TimerDue`]
    /// of `None` is a window that arms no timer and sends nothing, which is every window whose
    /// documents set none (`CLAUDE.md` principle 2), and `Some(n)` is one that sleeps `n`
    /// milliseconds and then sends a tick of the time that really passed (ADR 1702). Asked of
    /// every document rather than the focused one, because a timer ends with its document and not
    /// when another is brought to the front.
    TimerDue,
    /// §14.3.3's document information dictionary, and §14.3.2's metadata stream beside it.
    ///
    /// What a document-properties panel shows. The second half is not decoration: §12.2's
    /// `/DisplayDocTitle` names XMP's `dc:title` and nothing else, so a host that titles a window
    /// from a document asks this and not [`Query::Preferences`] alone.
    ///
    /// **Decodes and parses the stream, so it is not free** — 78 KiB at the corpus's worst. A
    /// host asks it when a document opens and when a properties panel is drawn, which is what it
    /// is for; it is deliberately not on the render path.
    Properties,
    /// The line of page one set in the largest letters, which is most often what the document is called
    /// (ADR 11314): [`Answer::Label`], and [`Answer::None`] where page one is not in sight, has no
    /// letters or is not read yet.
    TitleOnThePage,
    /// The annotations an action or a script has hidden or shown since the document was opened (ISO
    /// 32000-2 §12.6.4.11), which no file says: what a print that reads the file again is told (ADR
    /// 11802).
    HiddenAnnotations,
    /// Table 29's `/PageMode` and `/PageLayout`: what the *catalog* asks of the window opening it.
    ///
    /// Beside [`Query::Preferences`] rather than folded into it, because they are two tables and
    /// a struct holding both would be a claim that they are one. §7.7.2's pair says which panel
    /// is open and how the pages are laid out; Table 147's says everything else about a window.
    Opening,
    /// §12.2's viewer preferences: what the document asks of the window showing it.
    ///
    /// Handed over rather than acted on, because every entry of Table 147 is about chrome the
    /// *host* owns — a tool bar, a menu bar, where the window sits on the screen — and this
    /// crate has none of those by construction. A host that has them honours what it can.
    Preferences,
    /// Every occurrence of a string on the page being shown, as shapes to draw over it.
    ///
    /// Case-insensitive, over the same readback [`Query::Selection`] answers with — which is why
    /// search cost this crate one function: the text layer built for selection is the same
    /// artefact, and §14.9's accessibility consumer will be the third.
    ///
    /// **This page, and [`crate::Command::Find`] is the document.** The two are one search asked
    /// twice and the split is a cost rather than a taxonomy: this question answers from a readback
    /// that already exists, in microseconds, so a find bar may ask it on every repaint; the other
    /// has to *interpret* pages nobody is looking at, at 5.7 ms apiece, so it is a command that
    /// takes one step at a time. A find bar wants both — every match on the screen from here, and
    /// the next one anywhere from there — and neither is the other's approximation.
    Find(&'a str),
    /// §14.8.2.5's logical content order for what is selected, where the page states one.
    ///
    /// [`Query::Selection`] answers in *page content order*, which is the order the stream showed
    /// the glyphs in and the order the shapes are in — so it is the right answer for drawing and
    /// the wrong one for copying off a page whose producer wrote its columns out of order.
    ///
    /// **A second query rather than a second field on [`Selected`]**, and the reason is the
    /// measurement in [`Query::Selection`]'s own note: a drag asks that one sixty times a second
    /// and this one walks the structure tree. A host asks this when a person presses copy.
    ///
    /// What the structure states beyond the order is in the answer too: a block's end is a line
    /// break, a table cell's a tab, and what the producer declared an artifact — a running head,
    /// a folio — is left out (ADR 1948).
    ///
    /// [`Answer::None`] where the document has no structure tree, where nothing is selected, where
    /// the selection is artifacts and nothing else, or where some byte of it is neither reached by
    /// the tree nor declared an artifact — the last deliberately, because a copy that silently
    /// dropped the part of a drag the tree missed would be worse than one that hands back the order
    /// it already had. See `pdf_model::structure::Tree::logical_range`.
    LogicalSelection,
    /// Which annotation holds the input focus, and where it is on the screen.
    ///
    /// The other half of [`crate::Command::Focused`]: §12.5.1 says a processor may let a person
    /// walk the annotations with the tab key and says nothing whatever about showing which one
    /// they are on — so the *ring* is a host's, drawn in its platform's focus colour, and this is
    /// the geometry it needs. Device pixels of the viewport, like every other shape this crate
    /// answers with.
    ///
    /// [`Answer::None`] where nothing is focused, or where the focused annotation states no
    /// usable `/Rect`.
    Focus,
    /// Where the screen annotation a clip plays in is on the window — ISO 32000-2 §13.2.6.1's
    /// Table 294, "\[t]he rectangle occupied by the screen annotation" — so that a window draws the
    /// clip's pictures over it (ADR 3538). [`Answer::Screen`] in device pixels of the viewport, or
    /// [`Answer::None`] where no page now placed carries the annotation in the active document, or
    /// it states no usable `/Rect`.
    Screen(ObjectId),
    /// Annex O's `highlight`: the rectangles the URI's fragment asked to be shown highlighted.
    ///
    /// Table Annex O.4: "Open the document with the specified rectangle highlighted. … The nature
    /// of the highlighting is implementation-dependent." That last sentence is the whole reason
    /// this is a question rather than something drawn into the page: the annex leaves the *look*
    /// to a processor, and this boundary already leaves it to the platform — a host draws these in
    /// its own colour the way it draws a selection and a search's matches.
    ///
    /// **A question no host can answer for itself**, which is `doc/ui-boundary.md`'s test for a
    /// new message: the fragment reaches this crate undecoded inside [`crate::Command::Open`], and
    /// the mapping from Annex O's coordinates — default user space's units, the page's top-left
    /// corner as the origin — into device pixels is the arithmetic ADR 0118 keeps in one place. A
    /// host holds neither half. What makes it legitimate for a *clause* to ask rather than a host
    /// is ADR 0316's precedent, and ADR 0357 is the argument for this one.
    ///
    /// Only the ones on the page being shown, each measured from that page's own corner. An empty
    /// list — not [`Answer::None`] — where the fragment named none, which is every URI that says
    /// nothing about a rectangle.
    Highlight,
    /// §12.5.6.14's popup windows that are open on the page being shown.
    ///
    /// The clause makes a popup "a window … for entry and editing" with "no appearance stream", so
    /// it is the one annotation subtype whose picture is not the page's: a host draws it as chrome,
    /// in its platform's window furniture, which is why this answers text and a rectangle rather
    /// than pixels. Device pixels of the viewport, like [`Query::Selection`] and [`Query::Focus`].
    ///
    /// Only the open ones: Table 186's `/Open` says which start that way and
    /// [`crate::Command::Activate`] on the parent annotation changes it, which is §12.5.1's
    /// "\[w]hen the user activates the annotation by clicking it, it exhibits its associated
    /// object, such as by opening a popup window displaying a text note".
    Popups,
    /// What is selected: the text, and the shapes to draw over it.
    ///
    /// Asked whenever a host repaints, which during a drag is every frame — so it is a query
    /// rather than an event carrying a payload nobody may want.
    Selection,
    /// The pixels the viewer is holding for the focused document, one entry per page on screen.
    ///
    /// [`Answer::None`] for a tier-2 host, which draws its own and hands the viewer nothing, and
    /// an **empty list** for a tier-1 host that has not handed any back yet — the two are
    /// different answers and a host waiting for its first frame needs the second.
    Frame,
    /// §14.7's logical structure for every page the arrangement is showing, page by page.
    ///
    /// The last of the five items `doc/ui-boundary.md` lists as blocked on this interface, and
    /// the consumer of this tree's reading of §14.7 and §14.9. Answers with an empty
    /// [`PageStructure::nodes`] for an untagged page, which is an answer: the page says nothing
    /// about its own structure, and §14.7 leaves it free to.
    ///
    /// **One entry per page rather than one tree for the screen**, and that is a reading of the
    /// clause rather than a convenience. §14.7's structure is the *document's* and this crate
    /// answers for what is on the screen, so the two do not compose into a single tree: an
    /// element's ancestors are reached per page through §14.7.5.4's structural parent tree, and
    /// concatenating two pages' answers would state the ancestors twice. What a continuous
    /// arrangement should *publish* — one container per page, or one document — is a question
    /// about the platform's accessibility API, which `viewer-accessibility` answers and this
    /// crate has no opinion about.
    AccessibilityTree,
    /// Everything the pages on the screen could not draw, page by page.
    ///
    /// The same sentences [`crate::Event::Reported`] carried, kept so that a host which cleared
    /// its status bar can ask again rather than remembering — and, since Table 29's arrangements,
    /// **one entry per page** rather than the current page's alone. A column shows several pages
    /// and a host given one page's reports for four would be silent about three of them and
    /// talkative about a page nobody can see.
    Reports,
    /// What the pages on the screen cost the reader: the codes nothing could name or draw.
    ///
    /// **[`Query::Reports`]'s counterpart for the readback**, and the reason it is a separate
    /// question rather than more sentences on that one is ISO 32000-2 §9.10.2's own closing
    /// sentence: "there is no way to determine what the character code represents". A code that
    /// route ends at is not something this program failed to do — it is an answer the standard
    /// states — so it may not join a list of refusals, and ADR 0152 prices what happens if it
    /// does: a page that reports leaves the oracle's judged set, and these are pages that draw
    /// perfectly and read back short.
    ///
    /// **A question no host can answer for itself**, which is `doc/ui-boundary.md`'s test: the
    /// counts come from the font programs' own tables during interpretation, and a host holds
    /// neither the fonts nor the codes. What it can do with them is the thing a person actually
    /// needs — say that a search found nothing on a page whose text cannot be read, or that a
    /// copied selection is short — which is why the number crosses. ADR 0422.
    ///
    /// Always an answer for a document with a page interpreted, and
    /// [`pdf_model::content::Shortfall::is_whole`] is true for the great majority of pages.
    /// [`Answer::None`] where nothing is open, and an **empty list** where no page on the screen
    /// has been interpreted yet — the two are different answers and the second is the one a host
    /// waiting for its first page has. A page shown as an older state of the document had it, until
    /// its read as it stands is in ([`crate::Viewer::is_behind`], ADR 10181), has no entry either.
    Readback,
    /// The text of the pages on the screen, one entry per page: ISO 32000-2 §9.10.1's
    /// "information content of text", which the clause says a processor needs "during operations
    /// such as searching, indexing, and exporting of text to other file formats".
    ///
    /// **A question no host can answer for itself**, which is `doc/ui-boundary.md`'s test: the
    /// characters come from §9.10.2's mapping of each code through the font, during
    /// interpretation, and a host holds neither. Until this question, the readback crossed the
    /// boundary only as a [`Query::Selection`], which needs a drag, or as §14.9's spoken nodes
    /// (`doc/todo/63`).
    ///
    /// **The same characters [`Query::Find`] searches and [`Query::Selection`] copies**, in the
    /// order the content stream showed them — one readback, so that what a program reads of a
    /// page and what a person finds on it never differ. §14.8.2.5's logical order is
    /// [`Query::LogicalSelection`]'s answer, because it needs the structure tree to reach the
    /// range, which the content order does not. What a code §9.10.2 cannot name costs the text is
    /// [`Query::Readback`]'s count, asked beside this one.
    ///
    /// The pages on the screen rather than any page, for [`Query::Readback`]'s reason: reading a
    /// page means interpreting it, and a question is answered at pointer speed from what is
    /// already held — a host turns to the page and asks. [`Answer::None`] where nothing is open,
    /// and an **empty list** where no page on the screen has been interpreted yet.
    ///
    /// **A reading, answered at every restriction level, and not a copy** (ADR 2844). ISO 32000-2
    /// Table 22's bit 5 withholds "\[c]opy or otherwise extract text and graphics from the
    /// document", and the reader's level over it is asked where text leaves the document — at
    /// [`crate::Command::Copy`], which raises the events an `ask` or a `warn` needs. A question
    /// raises none, so a restriction asked here could only ever be a refusal, the shape
    /// `CLAUDE.md`'s restrictions section names as the one to avoid; and the characters are the
    /// ones [`Query::Find`] and [`Query::AccessibilityTree`] already read, the second under the
    /// bit's own words, "for the limited purpose of providing this content to assistive
    /// technology, a PDF reader should behave as if this bit was set to 1". Bit 10, which ISO
    /// 32000-1 used for that purpose, "PDF readers shall ignore".
    Text,
    /// The location of every trusted list the focused document's signature policies reference:
    /// the `TLReference` of each ETSI TS 119 172-2 clause 4.22.2.1 b) `TAsInTrustedList` (TS
    /// 119 172-3's `uri`), each once, from every policy document bound to its signature — the
    /// copy the file stores, or one a host handed in as [`crate::Command::PolicyCopy`].
    ///
    /// **A question no host can answer for itself**, which is `doc/ui-boundary.md`'s test: the
    /// references are inside a policy document this crate reads and binds, and a host holds
    /// neither. Clause 4.22.2.1 b) determines those trust points' anchors from the certificates
    /// in the referenced list, and the reference is the policy's only way to it, so a host that
    /// refreshes the trusted lists asks the reader about these locations and hands them to the
    /// refresh (ADRs 2932, 2936). **Asked when a refresh is**, not raised as an event: a copy a
    /// host fetches later adds references, and the question is put only when the person asks for
    /// the lists, which is the one moment a host needs them.
    ///
    /// A list only where the document is open: [`Answer::None`] where nothing is focused, and
    /// an empty list where no bound policy references a list. Answered from the report's own
    /// reading of the signatures, which this question words where nothing has asked for it yet.
    TrustedListReferences,
    /// The focused document's signatures, each named in one sentence, in the order
    /// [`crate::Command::OpenSignedRevision`] counts them (`doc/questions/A1198`, ADR 3992).
    ///
    /// [`Answer::None`] where nothing is focused, and an empty list where the document carries no
    /// signature.
    Signatures,
    /// Where the focused document's certificates name more of a status the material does not
    /// answer as good: each certificate on a signer's validated path that RFC 5280 section 6.1.3
    /// (a)(3) left not good, with the `http` and `https` locations of its section 4.2.1.13
    /// distribution points and its section 4.2.2.1 OCSP responders, each responder's URL carrying
    /// RFC 6960 Appendix A.1's GET request ([`pdf_signature::revocation::wanted`]).
    ///
    /// **A question no host can answer for itself**, as [`Self::TrustedListReferences`] is: the
    /// path is this crate's to build. **Asked when a host would fetch**, never raised as an event,
    /// because a document never starts a fetch (ADR 4197): a host asks when the reader acts, puts
    /// the URLs to the reader at the reader's level, and hands each answer back as
    /// [`crate::Command::RevocationMaterial`].
    ///
    /// [`Answer::None`] where nothing is focused; an empty list where no anchor was named (no path
    /// was validated, so no verdict rests on a status), where every status is good, or where the
    /// certificates name nowhere this program can fetch from.
    RevocationLocations,
}

/// The answer to a [`Query`].
///
/// Borrowed where the viewer already holds the answer and owned where it has to build one, so
/// that asking a question at pointer speed does not allocate at pointer speed. **What this crate
/// lends it lends as a [`Cow`]**, so that an answer which crossed from a viewer behind a pipe, and
/// is held by nobody else, has the same type; this crate never makes the owned one of a thing it
/// holds (ADR 10458). [`FrameView::raster`] is the one plain borrow, and says why.
///
/// **Which questions are asked at pointer speed decides that, and the three panel answers are
/// not among them** (ADR 0247). [`Answer::Outline`], [`Answer::Layers`] and
/// [`Answer::Attachments`] are owned, because every consumer would clone a borrowed one: a panel
/// outlives the query that filled it, in a `GtkTreeListModel`, in a
/// `QAbstractItemModel`, in `viewer-ui`'s own sidebar and across `viewer-confined`'s pipe. A
/// borrow would save nobody an allocation and cost a `viewer-ui`-shaped asymmetry that a C header
/// would have to explain.
#[derive(Debug)]
pub enum Answer<'a> {
    /// There is nothing to answer with: no document is focused, or the question named a page
    /// that is not showing.
    None,
    /// §14.7's structure, one entry per page the arrangement shows, in page order.
    ///
    /// **A list**, and the variant changed shape rather
    /// than a second question being added, for the reason [`Answer::Frame`] gives: a column puts
    /// several pages on the screen and a screen reader handed one page's tree is being told the
    /// document is one page long. One entry under `SinglePage`, which is Table 29's default.
    Accessibility(Vec<PageStructure>),
    /// A count of pages.
    Count(usize),
    /// Which page is showing.
    Page {
        /// Which document.
        document: DocumentId,
        /// The zero-based index.
        index: usize,
        /// §12.4.2's label, where the document states one.
        label: Option<String>,
        /// How many pages there are.
        of: usize,
    },
    /// Where the page sits and how large it is drawn.
    Geometry(PageGeometry),
    /// Where the reader is looking, as [`crate::Command::View`] takes it back.
    ///
    /// The magnification is never [`crate::Zoom::In`] or [`crate::Zoom::Out`]: this crate
    /// resolves a step into the scale it lands on before storing it, because a chain of steps has
    /// to compose and a mode cannot.
    View(Viewing),
    /// §12.3.3's outline items, in the order the document's linked list holds them.
    ///
    /// Owned, like its two siblings — see the note on this enum for what the borrow cost.
    Outline(pdf_model::outline::Outline),
    /// §8.11.4.3's layers, in `/Order`.
    Layers(Vec<Layer>),
    /// §7.11.4's embedded files.
    Attachments(Vec<pdf_model::attachment::Attachment>),
    /// §14.13.2's associated files outside the document, each a name and a relationship, in the
    /// order [`Query::ExternalFiles`] gives.
    ExternalFiles(Vec<pdf_model::attachment::ExternalAssociatedFile>),
    /// §12.4.3's article threads, in the `/Threads` array's own order.
    Articles(Vec<pdf_model::article::Thread>),
    /// §12.3.5's collection dictionary, read, and the document it opens on.
    ///
    /// Two values rather than one because §12.3.5.1 asks a *reader* to make one decision here
    /// and states its answer in the dictionary only indirectly. Table 153's `/D` "identifies an
    /// entry in the `EmbeddedFiles` name tree, determining the document that shall be initially
    /// presented in the user interface", and resolving it against that tree is what turns a byte
    /// string into one of [`pdf_model::collection::Initial`]'s four instructions. The tree is the
    /// document's, so a host holding only the dictionary cannot make the decision, and this
    /// answer carries the resolved instruction.
    Collection {
        /// Table 153, whole, with Tables 154 to 160 behind it.
        collection: pdf_model::collection::Collection,
        /// Which document §12.3.5.1 says shall be presented first.
        initial: pdf_model::collection::Initial,
        /// Table 153's `/Sort` applied: the `/EmbeddedFiles` keys in the order the collection
        /// states its items "shall be sorted in the user interface", or empty where it states
        /// no `/Sort` and the tree's own order therefore stands.
        ///
        /// **Resolved here rather than by a panel**, for the reason `initial` is: the values the
        /// order is computed from are in two places no host holds at once — §7.11.6's collection
        /// item on each file specification's `/CI` and the file-related entries
        /// [`Answer::Attachments`] carries — so three windows pairing them up would be three
        /// answers to one `shall`. `pdf_model::collection::sorted_keys` is the computation and
        /// the decisions it takes where Table 156 stops (ADR 1168).
        order: Vec<String>,
    },
    /// §12.9's measurement for the path asked about, formatted as the document states.
    ///
    /// Strings and not numbers, because §12.9 is explicit that a measure dictionary "shall
    /// provide information for formatting the resulting values into textual form for
    /// presentation in a graphical user interface" — so the formatting is the *document's* and a
    /// host that computed its own would be showing a person units the producer did not choose.
    ///
    /// Beside it, §12.10's position of the path's **last** point — the one a person just put
    /// down — where the viewport there is geospatial: a latitude and a longitude, or the sentence
    /// saying why none is given (ADR 1593). The numbers are numbers, not strings, because Table
    /// 269 leaves their formatting to the processor: "\[f]ormatting the displayed representation of
    /// these values is controlled by the interactive PDF processor".
    Measured {
        /// What Table 267's arrays make of the path.
        traced: pdf_model::measurement::Traced,
        /// Where the last point is on the earth, or `None` where its viewport is not geospatial.
        located: Option<crate::Located>,
    },
    /// §12.4.2's label for the page asked about, or [`Answer::None`] where it states none.
    Label(String),
    /// §12.3.4's thumbnail for the page asked about, decoded.
    ///
    /// [`Answer::None`] for a page that states none, which is most pages in most documents and
    /// is not a defect — and for one whose `/Thumb` this crate cannot decode, which is reported
    /// through the same channel any other undecodable image is.
    ///
    /// The two flags on it are the clause's *producer-side* constraints, carried rather than
    /// enforced: a `/ColorSpace` outside the three §12.3.4 permits, and a `/Subtype` that is
    /// stated and is not `Image`. The image is drawn either way — the file is wrong and the
    /// picture is still what the file says — and a host with somewhere to put a note can say so.
    Thumbnail(pdf_model::thumbnail::Thumbnail),
    /// One page of a print operation — [`Query::PrintPage`].
    ///
    /// Boxed because it is the largest thing in this enumeration by a long way and every other
    /// answer would otherwise carry its size.
    PrintPage(Box<PrintPage>),
    /// One page of a print operation's extent in default user space units — [`Query::PrintSize`].
    PrintSize(pdf_render::Size),
    /// Whether a link is under the point asked about.
    Link(bool),
    /// Whether a glyph of the page's text is under the point asked about — [`Query::TextAt`].
    OverText(bool),
    /// What is selected.
    Selected(Selected<'a>),
    /// What the field is called: §12.7.4.2's fully qualified name, and Table 226's `/TU`.
    ///
    /// Both, because §14.9.3 says the second "shall be used in place of the actual field name
    /// when an interactive PDF processor identifies the field in a user-interface" while the
    /// first is what [`crate::Edit::SetField`] addresses. A host needs each for a different job
    /// and this crate cannot choose between them on its behalf.
    Field {
        /// The two names §14.9.3 makes a processor distinguish.
        name: pdf_model::view::FieldName,
        /// What the field says **now**, as §12.7.4.3 would lay it out.
        ///
        /// **`None` and `Some("")` are different answers.** `None` is a field whose value is not
        /// text at all — a button selects an appearance, a signature holds a dictionary, a list
        /// box states which items are selected — and `Some("")` is a text field with nothing in
        /// it. A host deciding where to send the keyboard needs exactly that distinction, and
        /// `viewer-ui` uses it for exactly that.
        ///
        /// **Not the file's `/V`**: whichever of the four statements about a value is current,
        /// which is what a host has to append to. Since ADR 0197 a field carrying §12.7.5.3's
        /// `DoNotScroll` takes only as much of a value as fits its rectangle, so a host keeping
        /// its own buffer would diverge from the field on the first character past the edge —
        /// reading this back after every keystroke is what makes that impossible.
        ///
        /// A password field answers with Table 231 bit 14's bullets rather than with its
        /// characters: a host is allowed to draw them and not to know them.
        /// [`pdf_model::view::ShownValue::obscured`] is what says which of the two this is, and a
        /// host obeying ADR 0201's read-back rule **must** consult it — writing bullets back into
        /// a password control would send those bullets as the next value.
        ///
        /// **Not a bare `Option<String>`**, because with one the exception would be discoverable
        /// only by reading this comment beside `Control::Text`'s `password` and noticing that
        /// the two interact, and a C consumer reading only the rule would ship the bug. The
        /// variant carries the shape rather than a sentence, which is what nothing here being
        /// `#[non_exhaustive]` is for. ADR 0247.
        value: Option<pdf_model::view::ShownValue>,
    },
    /// §12.7's fields on every page Table 29's arrangement is showing, each with its widgets
    /// placed on the screen.
    Fields(Vec<FormField>),
    /// Where the caret is, in device pixels of the viewport.
    ///
    /// Two points and not a rectangle, because a caret has no width: how thick a text cursor is
    /// drawn is a platform's convention rather than a fact about the document, and a widget's
    /// `/R`, its appearance's `/Matrix` or its `/DA`'s `Tm` can turn it off the axes anyway.
    Caret {
        /// The end on the descent side of the line's baseline — the *bottom* on an upright page.
        from: (f32, f32),
        /// The end on the ascent side.
        to: (f32, f32),
    },
    /// How far into a field's value a point is, in bytes — [`Answer::Caret`]'s inverse.
    Offset(usize),
    /// The shapes covering a range of a field's value, one per line it touches.
    ///
    /// `[x0, y0, … x3, y3]` apiece in device pixels of the viewport, the same form
    /// [`Selected::quads`] takes and drawn the same way: in the host's own selection colour,
    /// because what a highlight looks like belongs to a platform and not to a document.
    FieldSelection(Vec<[f32; 8]>),
    /// §12.5.6.6's annotation at a point, and Table 166's `/Contents` as it now stands.
    FreeText {
        /// The object, which [`crate::Edit::SetFreeText`] names it by.
        annotation: ObjectId,
        /// What it says. Empty for one a person has just drawn and not yet typed into.
        text: String,
        /// The colour its `/DA` sets the text in, red, green and blue, so that an editor over it looks as
        /// the page will.
        ink: [f32; 3],
    },
    /// [`Query::Annotation`]'s annotation, and its rectangle as `[x0, y0, … x3, y3]` in device
    /// pixels of the viewport, corners in [`Selected::quads`]' order: top left, top right, bottom
    /// right, bottom left of the page's unrotated rectangle.
    Annotation {
        /// The object, which the edits name it by.
        annotation: ObjectId,
        /// Its `/Rect`, in device pixels.
        quad: [f32; 8],
    },
    /// Where a string occurs, one entry per occurrence in the order they are shown.
    ///
    /// Each is the shapes covering one occurrence, merged per run of a line, in device pixels of
    /// the viewport — the same form [`Selected::quads`] takes, because a host draws them the same
    /// way and in its own colour.
    Found(Vec<Vec<[f32; 8]>>),
    /// Annex O's highlighted rectangles on the page being shown, in device pixels.
    ///
    /// `[x0, y0, … x3, y3]` apiece, the same form [`Selected::quads`] takes and drawn the same
    /// way — in the host's own colour, which is what Table Annex O.4's "\[t]he nature of the
    /// highlighting is implementation-dependent" leaves open. Empty where the fragment named no
    /// rectangle for this page.
    Highlighted(Vec<[f32; 8]>),
    /// Whether anything has been edited.
    Dirty(bool),
    /// [`Query::SaveReadsTypingLanguage`]: whether the save reads the typing language.
    SaveReadsTypingLanguage(bool),
    /// [`Query::HiddenAnnotations`]: each annotation, and whether it is hidden now.
    HiddenAnnotations(Vec<(ObjectId, bool)>),
    /// [`Query::TimerDue`]'s milliseconds, or `None` where no open document holds a timer.
    TimerDue(Option<u32>),
    /// [`Query::Screen`]'s quadrilateral, `[x0, y0, … x3, y3]`, y downwards, in device pixels.
    Screen([f32; 8]),
    /// The focused annotation and the quadrilateral covering it, in device pixels.
    Focus {
        /// The annotation itself, which is what §12.6.3's `/Fo` was raised against.
        object: ObjectId,
        /// Its `/Rect` on the screen, `[x0, y0, … x3, y3]`, y downwards.
        quad: [f32; 8],
    },
    /// §14.8.2.5's logical content order for the selection, a rearrangement of the same bytes.
    LogicalSelection(String),
    /// §12.5.6.14's open popup windows, in the `/Annots` array's order.
    Popups(Vec<PopupWindow>),
    /// §14.3.3's Table 349, and §14.3.2's metadata stream beside it.
    Properties {
        /// What the trailer's `/Info` says.
        information: pdf_model::metadata::Information,
        /// The catalog's `/Metadata`, read — `None` where the document names none.
        ///
        /// Three states rather than two, deliberately: no stream, a stream this reader refused,
        /// and a stream it read. A host wording a properties panel needs the middle one, because
        /// "this document states no metadata" and "this document states metadata I could not
        /// read" are different sentences and only the second is about us.
        ///
        /// **The packet itself, from `pdf_model::xmp`, rather than a flag saying a stream exists**
        /// (ADR 0186). Nothing in this vocabulary is
        /// `#[non_exhaustive]` exactly so that a change of that shape breaks every consumer's
        /// build rather than being ignored in one of them.
        metadata: Option<Result<pdf_model::xmp::Xmp, pdf_model::xmp::XmpError>>,
    },
    /// Table 29's two display entries.
    Opening(pdf_model::viewer_preferences::Opening),
    /// §12.2's Table 147, whole.
    Preferences(pdf_model::viewer_preferences::ViewerPreferences),
    /// The pixels the viewer holds, and where each page's belong on the screen, in page order.
    ///
    /// **A list since Table 29's `/PageLayout` was obeyed**, and the variant changed shape rather
    /// than a second question being added: `OneColumn` puts several pages in one window and a
    /// host drawing only the first would be drawing a continuous view with a hole in it. That is
    /// the mechanism `doc/ui-boundary.md` prefers — where a host needs several of what a variant
    /// carried one of, the variant changes and every consumer fails to compile.
    ///
    /// One entry under `SinglePage`, which is Table 29's default.
    Frame(Vec<FrameView<'a>>),
    /// What the pages on the screen could not draw, one entry per page, in page order.
    Reports(Vec<PageReports<'a>>),
    /// What the pages on the screen could not be *read* as, in the four ways this tree tells
    /// apart, one entry per page.
    ///
    /// See [`Query::Readback`] for why this is not a report, and
    /// [`pdf_model::content::Shortfall`] for why the four counts travel together.
    Readback(Vec<PageReadback>),
    /// The text of the pages on the screen, one entry per page, in page order. See
    /// [`Query::Text`].
    Text(Vec<PageText<'a>>),
    /// The trusted lists the focused document's bound signature policies reference, by
    /// location, each once. See [`Query::TrustedListReferences`].
    TrustedListReferences(Cow<'a, [String]>),
    /// The focused document's signatures, one sentence each. See [`Query::Signatures`].
    Signatures(Vec<String>),
    /// The certificates whose status is wanted and where each names it. See
    /// [`Query::RevocationLocations`].
    RevocationLocations(Cow<'a, [pdf_signature::revocation::wanted::Wanted]>),
}

/// One page's worth of [`Answer::Reports`].
///
/// **The viewer lends the notes**, which is what makes the list cheap: a page's sentences are
/// worded once during interpretation and kept, so answering for four pages is four slices and one
/// allocation rather than four copies of the prose. They can be owned for a host whose viewer is
/// behind a pipe (ADR 10458).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageReports<'a> {
    /// Which page these are about, zero-based.
    ///
    /// Load-bearing rather than informative: a host putting a sentence in a status bar has to be
    /// able to say which of the pages on the screen it is about, and under a column the page a
    /// person is looking at is not necessarily the one the sentence names.
    pub page: usize,
    /// What that page could not draw, already worded.
    pub notes: Cow<'a, [String]>,
}

/// One page's worth of [`Answer::Readback`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageReadback {
    /// Which page these counts are about, zero-based.
    pub page: usize,
    /// What that page's text cost the reader.
    pub shortfall: pdf_model::content::Shortfall,
}

/// One page's worth of [`Answer::Text`].
///
/// **Lent by the viewer**, for [`PageReports`]'s reason: the text was mapped once during
/// interpretation and is kept, so answering for four pages is four slices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageText<'a> {
    /// Which page this is the text of, zero-based.
    pub page: usize,
    /// Its characters, in the order the content stream showed them.
    pub text: Cow<'a, str>,
}

/// One page's worth of [`Answer::Accessibility`].
///
/// **The indices inside [`Self::nodes`] are that page's own** — [`crate::AccessibilityNode::parent`]
/// and [`crate::AccessibilityNode::headers`] index this entry's list and no other. A flat list
/// across the screen would have had to renumber one page's tree against another's, and §14.7's
/// tree gives no order between two pages for the renumbering to follow: §14.8.2.5 states the
/// order *within* a structure tree and nothing about how two pages' subtrees compose.
///
/// That is the standard's own division rather than this crate's convenience. ISO 32000-2
/// §14.7.5.2 makes a sequence carry
///
/// > an integer marked-content identifier that uniquely identifies the marked-content sequence
/// > within its content stream
///
/// and §14.7.5.4 finds the element it belongs to through the `/StructParents` of "the page object
/// or other content stream in which the sequence resides" — so the numbering is a page's, the
/// route in is a page's, and two pages' answers meet only in whatever ancestors they share.
#[derive(Debug, Clone, PartialEq)]
pub struct PageStructure {
    /// Which page this tree is of, zero-based.
    pub page: usize,
    /// §14.7's structure for it, in §14.8.2.5's logical order, parent-first.
    ///
    /// Empty for an untagged page, which is an answer rather than a silence: §14.7 leaves a
    /// producer free to state no structure, and a reader that invented a reading order for one
    /// would be presenting a guess where a person is entitled to the author's answer.
    pub nodes: Vec<crate::AccessibilityNode>,
    /// The page's annotations that no element of [`Self::nodes`] reaches — its fields' widgets, its
    /// links, its notes and the rest — as nodes a person can reach and act on: all of them where
    /// the document states **no** structure tree, and on a tagged page the ones its structure left
    /// out.
    ///
    /// Apart from [`Self::nodes`] because they are not §14.7's elements. Each takes Table 368's type
    /// for what it is: a widget is a `Form`, answered from §12.7's field tree and named by Table
    /// 226's `/TU` where the field states one and by its §12.7.4.2 name otherwise; a link is a
    /// `Link` and any other annotation an `Annot`, named by their `/Contents`, which §14.9.3 makes
    /// their description, or by what stands in for one (ADR 10055). They are in §12.5.1's tab order
    /// — Table 31's `/Tabs`, which is the order the page itself states for its annotations and the
    /// one the keyboard already walks. No reading order is invented for the page's text; its
    /// annotations are interactive content whether or not the producer tagged it.
    ///
    /// A tagged page's annotations are reached through §14.7.5.3's object references, so on one this
    /// holds only those no element names — never one a node already offers, and published after the
    /// structure's own nodes rather than placed in its reading order. Empty for a page with no such
    /// annotation a person may interact with. ADRs 1369, 1381 and 10055.
    pub widgets: Vec<crate::AccessibilityNode>,
    /// Which of the four answers an empty or full [`Self::nodes`] is, which the list cannot say.
    ///
    /// An empty list is three different statements about a document — it states no structure, its
    /// structure has not been read for this page yet, or its structure reaches nothing here — and
    /// only the first is the one ADR 0214's sentence makes. ADR 1393.
    pub tagging: Tagging,
    /// The text of a page no logical structure reaches — an untagged page, or a tagged
    /// document's page its structure leaves out ([`Tagging::Unreached`]) — in the order the page
    /// draws it or in its article threads' order, and `None` on every other page
    /// (`doc/questions/A1193` and A1675, ADRs 3993 and 4464).
    ///
    /// **Two orders the standard itself defines, and neither is a guess.** §14.8.2.5.1:
    ///
    /// > Page content order shall be defined by the sequencing of graphics objects within a
    /// > page's content stream
    ///
    /// and §12.4.3's article threads state the order of the beads a story runs through. A page
    /// whose catalog states no `/StructTreeRoot` states no *logical* order, and this answer
    /// claims none: it carries no element, no role and no paragraph, only lines of the glyphs the
    /// page drew, which are what a sighted reader selects and copies from the same page. A page
    /// a document's structure does not reach is in the same position: the structure states no
    /// order for it, so the drawing order stands beside none the author gave.
    ///
    /// `None` also on a page not yet interpreted, whose text is not known yet.
    pub drawn: Option<crate::DrawnText>,
    /// Which of this reader's bounds cut [`Self::nodes`] short, and whether the page's own route
    /// to its elements was replaced by the whole tree's (ADR 8974).
    ///
    /// Beside [`Self::tagging`] rather than inside it, because a cut is said of any answer that
    /// walked a tree: a walk the bound stopped among another page's elements kept nothing of this
    /// one, and is [`Tagging::Unreached`] with a cut, not a page the structure leaves out.
    pub cut: StructureCut,
}

/// What stopped or replaced the reading of one page's structure, as [`PageStructure::cut`] says.
///
/// **A bound that cuts the answer is part of the answer.** §14.7.2 sets no limit on a tree's depth
/// or an element's fan-out, so each bound below is this reader's and not the standard's, and a
/// page read up to one of them is a prefix of what the author stated. A screen reader told only
/// the prefix cannot tell it from the whole, so each bound that bit is said: what was cut, by which
/// bound. Every field `false` — [`Self::default`] — is a page read whole. ADR 8974.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "eight independent facts about one reading, any of which may hold together; an enum \
              would answer one and a bit set would be this struct with its names taken off"
)]
pub struct StructureCut {
    /// An element nested [`Self::DEPTH`] deep still had children, and they were not read.
    pub depth: bool,
    /// The walk reached [`Self::NODES`] elements with more of the page's subtree ahead.
    pub nodes: bool,
    /// An element's `/K` held more children than `pdf_model`'s reader reads from one array, and
    /// the rest were not read.
    pub children: bool,
    /// One of §14.7.5.4's routes from the page to its elements — the parent tree's array, the
    /// page's annotations, its forms' resources — held more than the reader takes, so an element
    /// the page names may not have been looked for; or the cells a continued table has off the page
    /// hold more than [`Self::COUNTED`] elements, so one with content of the page that those routes
    /// leave out may not have been (ADR 9839).
    pub page_route: bool,
    /// **A recovery rather than a cut**: the parent tree named an element the `/K` chain from the
    /// root did not lead to, so the two statements a document makes about its tree disagree, and
    /// the page was read from the whole tree instead of from its own subtree.
    pub recovered: bool,
    /// The page's choice fields hold more than [`Self::OPTIONS`] options between them, one count
    /// for every widget that shows them, and the ones past it were left out (ADR 9762).
    pub options: bool,
    /// A table this page continues has more than [`Self::COUNTED`] elements off the page, so the
    /// rows and columns of the cells counted after them are not stated (ADR 9761).
    pub table_rows: bool,
    /// The page's fields say more than [`Self::FIELD_TEXT`] bytes between them, one count for every
    /// widget that shows them, and the text past it was left out (ADR 9934).
    pub field_text: bool,
    /// The page's table cells have more than [`Self::CELL_HEADERS`] headers between them, or its
    /// tables more cells than are kept to look for headers among, so the cells after them name none
    /// (ADR 10037); or the identifiers the cells name and are named by are longer than are kept
    /// (ADR 10487).
    pub cell_headers: bool,
    /// The page's elements and annotations state more than [`Self::STATED_TEXT`] bytes of
    /// descriptions, titles and languages between them, one count for every element that states
    /// them, and what comes after is left out (ADR 10487).
    pub stated_text: bool,
}

impl StructureCut {
    /// How deep a page's structure is walked, which [`Self::depth`] names.
    pub const DEPTH: usize = crate::accessibility::MAX_DEPTH;
    /// How many elements one page's answer holds, which [`Self::nodes`] names.
    pub const NODES: usize = crate::accessibility::MAX_NODES;
    /// How many options one page's choice fields publish, which [`Self::options`] names.
    pub const OPTIONS: usize = crate::accessibility::MAX_OPTIONS;
    /// How many bytes of its fields' values one page publishes, which [`Self::field_text`] names.
    pub const FIELD_TEXT: usize = crate::accessibility::MAX_FIELD_TEXT;
    /// How many header cells the cells of one page's tables name between them, which
    /// [`Self::cell_headers`] names.
    pub const CELL_HEADERS: usize = pdf_model::structure::MAX_CELL_HEADERS;
    /// How many bytes of descriptions, titles and languages one page publishes, which
    /// [`Self::stated_text`] names.
    pub const STATED_TEXT: usize = crate::accessibility::MAX_STATED_TEXT;
    /// How many elements off the page are counted to place a table's cells, which
    /// [`Self::table_rows`] names.
    pub const COUNTED: usize = crate::accessibility::MAX_COUNTED;

    /// Whether no bound bit and nothing was recovered: the page was read whole.
    #[must_use]
    pub const fn is_whole(self) -> bool {
        !(self.depth
            || self.nodes
            || self.children
            || self.page_route
            || self.recovered
            || self.options
            || self.table_rows
            || self.field_text
            || self.cell_headers
            || self.stated_text)
    }

    /// Both readings' cuts, as one: what either was cut by.
    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self {
            depth: self.depth || other.depth,
            nodes: self.nodes || other.nodes,
            children: self.children || other.children,
            page_route: self.page_route || other.page_route,
            recovered: self.recovered || other.recovered,
            options: self.options || other.options,
            table_rows: self.table_rows || other.table_rows,
            field_text: self.field_text || other.field_text,
            cell_headers: self.cell_headers || other.cell_headers,
            stated_text: self.stated_text || other.stated_text,
        }
    }
}

/// What a document's logical structure says about one page, as [`PageStructure::tagging`] answers.
///
/// **The division is the document's, not the page's.** ISO 32000-2 §14.7.2 puts the structure at
/// the catalog:
///
/// > At the root of the hierarchy shall be a dictionary object called the structure tree root ,
/// > located by means of the StructTreeRoot entry in the document catalog dictionary
///
/// so whether a document states a structure at all is one fact for every page of it, and what a
/// page's own content is in that structure is §14.7.5.4's parent tree keyed by the page's
/// `/StructParents`. A tagged document whose structure reaches nothing on a page is therefore not an
/// untagged page, and telling a person it is would misstate the file. ADR 1393.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tagging {
    /// The catalog states no `/StructTreeRoot`: the document states no logical structure at all.
    Untagged,
    /// The document states a structure and this page is not yet interpreted, so which of its
    /// content the structure reaches is not known yet.
    Unread,
    /// The document states a structure and no element of it reaches this page's content.
    Unreached {
        /// Whether the catalog's `/MarkInfo` states `/Marked true`, §14.8.1's claim to be a
        /// tagged PDF — whose §14.8.2.2.1 structure encompasses all real content, so that an
        /// unreached page with real content is the producer's omission rather than its choice.
        marked: bool,
    },
    /// The document states a structure and [`PageStructure::nodes`] holds what it says of this
    /// page.
    Reached,
}

/// One page of a print operation: its marks, and where to put them on the sheet.
///
/// **What this crate hands a printer, and nothing about a printer is in it.** The display list is
/// the page interpreted under the print intent [`crate::Command::Print`] put the document into —
/// §12.5.3's bit 3 applied to the annotations, §8.11.4.5's `Print` event applied to the layers,
/// §12.5.6.22's watermarks against the sheet — and the target is that list at the resolution the
/// job stated. A host rasterises the pair exactly as it rasterises a frame, and hands the pixels
/// to whatever its platform calls a print context.
///
/// **The marks are the document's and only the document's.** `CLAUDE.md`'s authoring exclusion is
/// why this carries a display list rather than a page a host composes: nothing here invents a
/// mark, and a page number, a watermark or a header printed onto the sheet would be this program
/// writing content no producer stated.
#[derive(Debug, Clone)]
pub struct PrintPage {
    /// Which page, zero-based.
    pub page: usize,
    /// Its marks, resolution-independent.
    pub list: std::sync::Arc<pdf_render::DisplayList>,
    /// Which of [`Self::list`]'s fills are glyphs, of which font and character (ADR 4422 point
    /// 2): what lets a spool that states text, such as `print_job`'s XPS, write glyph runs that
    /// keep it.
    pub glyphs: std::sync::Arc<[pdf_render::GlyphMark]>,
    /// Which of [`Self::list`]'s images were decoded from a `DCTDecode` codestream, and that
    /// codestream (ADR 4493): what a spool asked to pass a JPEG through reads, after it has
    /// decoded the codestream once more and found the same samples.
    pub images: std::sync::Arc<[pdf_render::ImageMark]>,
    /// Which paths the interpretation filled or stroked with a tiling pattern (a glyph's stroke
    /// among them), and what each tiling expanded (ADRs 5031 and 5045): what lets a spool that
    /// states brushes, such as `print_job`'s XPS, write the region as the path filled or stroked
    /// with a tiled brush rather than as its tiles.
    pub tiled_fills: std::sync::Arc<[pdf_render::TiledFill]>,
    /// How many glyphs the interpretation painted that [`Self::glyphs`] does not name, by why
    /// (ADR 4495): a spool that states text says how much of the page's text it could not.
    pub unmarked_glyphs: pdf_render::UnmarkedGlyphs,
    /// Which of [`Self::list`]'s fills and strokes are an `ICCBased` colour the oracle converted
    /// and nothing else touched, with the colour's own components and the profile's bytes (ADRs
    /// 4618 and 4619): what a spool asked for the document's own colours sends under that profile.
    pub colours: std::sync::Arc<[pdf_render::ColourMark]>,
    /// How many `ICCBased` colours the interpretation painted that [`Self::colours`] does not
    /// name, by why (ADR 4618 point 5): a spool that sends native colour says how many it could not.
    pub colours_in_srgb: pdf_render::ColoursInSrgb,
    /// The raster to draw them onto, at the job's resolution.
    ///
    /// `None` where this page's marks would need more pixels than `crate::MAX_PIXELS` allows at
    /// that resolution, or where they round to none — [`pdf_render::TargetSpec::for_page`]'s own
    /// refusals, the same bound every frame is drawn under. The reason is in `reports` rather
    /// than swallowed, so a job that cannot print page seven says which page and why.
    pub target: Option<pdf_render::TargetSpec>,
    /// What could not be drawn on it, already worded — the same sentences
    /// [`crate::Event::Reported`] carries for a page on the screen.
    ///
    /// A page that prints with something missing says so here rather than silently, which is
    /// trap 5's rule wherever a page is produced. What the sheet's draw itself meets is not
    /// known when this is answered; [`Self::faults_after_drawing`] asks it.
    pub reports: Vec<String>,
    /// ADR 4340's first check: every field on this page holding a value, against the glyphs its
    /// widget's appearance painted here (`pdf_model::printed`).
    ///
    /// Asked on every page a job takes, and each one that did not reach the page with its value
    /// is among [`Self::reports`] too, with its name, its object and this page, so a host that
    /// reads only the sentences still says it. Here as values as well, for a job whose silent
    /// default refuses a loss (ADR 4337) and for the fixtures that prove the check.
    pub fields: Vec<pdf_model::printed::FieldOnPaper>,
    /// The annotations Table 167 prints on this page that were not drawn, or drawn in part, each
    /// worded with the page and its object number (ADR 4337 point 4) as it stands among
    /// [`Self::reports`]: a job's losses by their kind rather than by their wording.
    pub annotations_lost: Vec<String>,
    /// The press the page is drawn through, where its output intent names a four-component
    /// profile: what a spool that carries CMYK converts the page into (§14.11.5's Table 401, "the
    /// output transformation uses the profile's 'from CIE' information"; ADR 3909).
    ///
    /// Carried and not applied: whether a job converts is the host's and the printer's to decide,
    /// since a printer that takes no CMYK is handed RGB as every page is today.
    pub press: Option<pdf_model::output_intent::PrintPress>,
    /// The page's type 4 functions, still watched once the host has drawn the sheet.
    pub(crate) after_drawing: pdf_model::content::AfterDrawing,
}

impl PrintPage {
    /// Page `page` of a print whose pages are interpreted in another process, out of what crossed: its
    /// marks, the raster they are drawn onto and what was said of them. The side tables and the press are
    /// empty, for the caller to fill with what crossed of those.
    ///
    /// What a program errs in while the sheet is drawn ([`Self::faults_after_drawing`]) is not known of
    /// such a page: its programs are watched where they were read.
    #[must_use]
    pub fn from_elsewhere(
        page: usize,
        list: std::sync::Arc<pdf_render::DisplayList>,
        target: Option<pdf_render::TargetSpec>,
        reports: Vec<String>,
    ) -> Self {
        Self {
            page,
            list,
            glyphs: std::sync::Arc::from([]),
            images: std::sync::Arc::from([]),
            tiled_fills: std::sync::Arc::from([]),
            unmarked_glyphs: pdf_render::UnmarkedGlyphs::default(),
            colours: std::sync::Arc::from([]),
            colours_in_srgb: pdf_render::ColoursInSrgb::default(),
            target,
            reports,
            fields: Vec::new(),
            annotations_lost: Vec::new(),
            press: None,
            after_drawing: pdf_model::content::AfterDrawing::default(),
        }
    }

    /// The sentence [`Self::reports`] carries for a page whose [`Self::target`] is `None`: page
    /// `page_number` (one-based) and the backend's own refusal, which names the budget and what was
    /// asked of it. Public so that a host that draws such a page some other way — `print-windows`
    /// writes it with its fallback regions in bands (ADR 4999) — takes back exactly this sentence.
    #[must_use]
    pub fn will_not_print(page_number: usize, refusal: &pdf_render::BackendError) -> String {
        format!("page {page_number} will not print: {refusal}")
    }

    /// What ADR 4337 point 5 counts as lost on this page, worded with the page and the object: each
    /// annotation it should print and did not draw ([`Self::annotations_lost`]), and each field
    /// whose value ADR 4340's first check did not find ([`pdf_model::printed::FieldOnPaper::is_loss`]).
    /// A field its own rectangle clipped is said among [`Self::reports`] and is not a loss.
    #[must_use]
    pub fn losses(&self) -> Vec<String> {
        Self::losses_of(self.page, &self.fields, &self.annotations_lost)
    }

    /// [`Self::losses`] of the three parts of an answer that decide them, for a host that holds
    /// them without the answer: the confined window, whose answer crossed a pipe (ADR 5261).
    #[must_use]
    pub fn losses_of(
        page: usize,
        fields: &[pdf_model::printed::FieldOnPaper],
        annotations_lost: &[String],
    ) -> Vec<String> {
        annotations_lost
            .iter()
            .cloned()
            .chain(
                fields
                    .iter()
                    .filter(|field| field.is_loss())
                    .filter_map(|field| field.sentence(page)),
            )
            .collect()
    }

    /// ISO 32000-2 §7.10.5.3's errors the sheet's draw met that [`Self::reports`] does not say,
    /// worded as the screen words them; a host asks once it has drawn [`Self::list`].
    ///
    /// §8.7.4.5.2's type 1 shading is evaluated where its grid is drawn, at the printer's
    /// resolution here and after the reports were worded, so a program that errs for some inputs
    /// errs on the sheet and is said only if the host asks afterwards: the screen's draw is asked
    /// in `Command::RenderReady`, a sheet's here. An empty answer is a draw whose programs ran
    /// as the clause allows. ADRs 2848, 2946, 3122.
    #[must_use]
    pub fn faults_after_drawing(&self) -> Vec<String> {
        self.after_drawing
            .clone()
            .news()
            .iter()
            .map(crate::report::describe)
            .collect()
    }
}

/// Where the page sits on the screen, and how large.
///
/// Everything a host needs to map between the page and the viewport in both directions: chrome
/// it draws over the page goes through `origin` and `scale`, and a pointer position comes back
/// the same way. Device pixels throughout, because that is what a host has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageGeometry {
    /// The page's extent in PDF user space units after §7.7.3.3's `/Rotate`, scaled by
    /// `/UserUnit`.
    pub page: pdf_render::Size,
    /// Device pixels per user space unit, which is the zoom and the display's scale together.
    pub scale: f32,
    /// The rasterised page's width in device pixels.
    pub width: u32,
    /// The rasterised page's height in device pixels.
    pub height: u32,
    /// Where the raster's top-left corner sits in the viewport, in device pixels.
    ///
    /// Negative when the page is scrolled, positive when the page is smaller than the viewport
    /// and centred in it. A host adds this to a point in raster space to get a point on the
    /// screen, and subtracts it to go the other way.
    pub origin: (f32, f32),
}

/// The pixels the viewer is holding, and where they belong.
///
/// **Always lent, and never owned by the answer** (ADR 10458). A window paints from this many times
/// for one drawing, so whoever answers it holds the pixels between two askings, a host whose viewer
/// is behind a pipe included; and a toolkit is handed the bytes for as long as the window is
/// borrowed, which pixels inside the answer itself could not outlive.
#[derive(Debug)]
pub struct FrameView<'a> {
    /// Which page these pixels are of.
    ///
    /// Worth checking: a frame outlives the page turn that made it stale by exactly as long as
    /// the new page takes to render, and showing the old pixels in the meantime is better than
    /// showing nothing — but only if the host knows which it has.
    pub page: usize,
    /// Row-major RGBA, no padding, and the serial that says whether they are the pixels a window
    /// has copied already.
    pub raster: &'a PagePixels,
    /// Where the raster's top-left corner sits in the viewport, in device pixels.
    pub origin: (f32, f32),
}

/// What is selected, and where it is on the screen.
///
/// **Geometry, not pixels.** A selection highlight changes at pointer speed and must not force a
/// page to be drawn again; and a native host draws it in macOS's selection colour, KDE's accent
/// or the Windows highlight brush, with its own caret and focus ring. Handing over finished
/// pixels would make all of that impossible, which is why this crate's chrome crosses as shapes.
#[derive(Debug)]
pub struct Selected<'a> {
    /// The selected text, as the pages read back, in page order.
    ///
    /// **Borrowed for a selection inside one page and owned for one that crosses a boundary**,
    /// and the variant is the fact rather than an optimisation. A selection inside a page *is* a
    /// slice of that page's readback — which is the identity `selection_census` asserts of
    /// `Selection::All` and `pdf_model::Interpretation::text`, and what `pdf-retrieve`'s default
    /// answer is held to (ADR 0257) — and a slice cannot be anything else. Table 29's continuous
    /// arrangements put several pages on the screen, so a drag across a row boundary selects
    /// bytes that live in two readbacks and are one string in neither; that one is assembled, the
    /// pages joined by a newline, and this type says which a host is holding.
    ///
    /// A host that wants the characters either way writes `&selected.text` and never learns the
    /// difference; one that keeps them writes `selected.text.into_owned()`, which copies only in
    /// the case that has something to copy.
    pub text: Cow<'a, str>,
    /// The shapes covering it, in **device pixels of the viewport**, one per run of a line.
    ///
    /// `[x0, y0, … x3, y3]` round each quadrilateral, in the order the runs were shown. Device
    /// pixels rather than the page's own units because the host has no transform of its own and
    /// asking it to compose one would be asking it to re-derive the magnification, the centring
    /// and the y flip — which is exactly the arithmetic that is easy to get wrong (ADR 0118).
    pub quads: Vec<[f32; 8]>,
}

/// One of §12.5.6.14's popup windows, placed on the screen.
///
/// **Geometry and text, not pixels**, for the reason [`Selected`] gives: a window belongs to the
/// host's platform. What this crate owns is which windows are open, where the page puts them and
/// what the document says goes in them; what a title bar looks like is the host's, and a native
/// one would draw a real window rather than a rectangle.
#[derive(Debug, Clone, PartialEq)]
pub struct PopupWindow {
    /// The popup annotation, which is what [`crate::Command::Activate`] closes.
    pub annotation: ObjectId,
    /// The markup annotation whose text this is, where Table 186's `/Parent` names one.
    pub parent: Option<ObjectId>,
    /// The text note a person retypes this window's text into, which [`crate::Edit::SetNoteText`]
    /// names: §12.5.6.14's popup "shall be used for editing the parent's text", and §12.5.6.4's
    /// note is the one subtype whose text this program takes a retyping of. `None` for any other
    /// markup annotation's window, which a host shows and offers no keyboard to (ADR 1726).
    pub note: Option<ObjectId>,
    /// The window's `/Rect` on the screen, `[x0, y0, … x3, y3]` clockwise from the top-left,
    /// y downwards — the same form [`Answer::Focus`] and [`Selected::quads`] take.
    pub quad: [f32; 8],
    /// §12.5.6.2's `/T`: "\[t]he text label that shall be displayed in the title bar".
    pub title: Option<String>,
    /// Table 166's `/Contents`: the text in the window.
    pub text: Option<String>,
    /// Table 166's `/M`, as the file spells it — the table makes displaying it in *any* format a
    /// `shall`, so this crate does not narrow it to the dates §7.9.4 states.
    pub modified: Option<String>,
    /// Table 166's `/C`: "\[t]he title bar of the annotation's popup window".
    pub colour: Option<pdf_render::Color>,
    /// Table 172's `/Subj`: "\[t]ext representing a short description of the subject being
    /// addressed by the annotation".
    ///
    /// Beside the title rather than in the body, because §12.5.6.2 says a markup annotation's
    /// text "may be displayed in other ways by an interactive PDF processor, such as in a
    /// comments pane" and a subject is what makes such a pane legible. ADR 1224.
    pub subject: Option<String>,
    /// Table 172's `/CreationDate`, as the file spells it: when the annotation was created.
    ///
    /// Distinct from [`Self::modified`], which is when it last changed — a thread reads by the
    /// first and a document's freshness by the second. `pdf_model::popup::Popup::created_date`
    /// is the parsed form for a host that formats it.
    pub created: Option<String>,
    /// Table 172's `/RC` with its formatting: "\[a] rich text string … that shall be displayed in
    /// the popup window when the annotation is opened".
    ///
    /// A host draws this in place of [`Self::text`] where it is `Some`, and says each of its
    /// `unapplied` phrases under the note; `None` is a window whose text is plain (ADR 1642).
    pub rich: Option<pdf_model::popup::RichNote>,
    /// §12.5.6.2's thread: the replies this window shows rather than opening windows of their own.
    ///
    /// Table 172 makes that a `shall` on a processor — "\[i]nteractive PDF processors shall not
    /// display replies to an annotation individually but together in the form of threaded
    /// comments" — so a host that draws [`Self::text`] and ignores this has left a fifth of a
    /// reviewed document's comments off the screen. Empty for a window nobody replied to.
    pub replies: Vec<pdf_model::popup::Comment>,
}

/// One of §12.7's form fields, with its widgets placed on the screen.
///
/// **Everything but the geometry is `pdf_model::form`'s**, which is deliberate and is the same
/// division [`PopupWindow`] makes: what a field *is* — its type, its flags, its items, its value —
/// is a fact about the document and belongs to the crate that reads documents; where its widgets
/// land on a screen is a fact about this view and belongs here. A host that wanted the rectangles
/// in the page's own units asks `pdf_model::form::fields` directly.
#[derive(Debug, Clone, PartialEq)]
pub struct FormField {
    /// The two names §14.9.3 makes a processor distinguish, as [`Answer::Field`] carries them.
    pub name: pdf_model::view::FieldName,
    /// Which of §12.7.5's four types, with the flags that decide what control a host builds.
    pub control: pdf_model::form::Control,
    /// What the field says now, where §12.7.4.3 lays a text value out for it.
    ///
    /// The same value [`Answer::Field`] carries, with the same two meanings, already through
    /// §12.7.5.3's truncation, and carrying Table 231 bit 14's answer to *"is this the field's
    /// characters"* in [`pdf_model::view::ShownValue::obscured`] — one type in both answers, so a
    /// host cannot learn the exception from one question and miss it in the other (ADR 0247).
    pub value: Option<pdf_model::view::ShownValue>,
    /// What the field displays when nobody is editing it: [`Self::value`] through Table 199's
    /// `/F`, as `pdf_model::view::ViewState::displayed_value` answers — `$12.50` where
    /// [`Self::value`] is `12.5`.
    ///
    /// **Two strings, because a host needs both and they are for different moments.** Table 199's
    /// `/F` is "performed before the field is formatted to display its value", so what the page
    /// shows is this; the characters a person edits are [`Self::value`]. A toolkit control holding
    /// the keyboard shows [`Self::value`], so that typing starts from the characters the format
    /// was made of, and one that does not shows this (ADR 1604). A field being typed into and not
    /// yet committed displays as typed, so the two agree then; a password field answers with
    /// [`Self::value`]'s echo. `None` exactly where [`Self::value`] is.
    pub displayed: Option<String>,
    /// Table 227 bit 1: the document forbidding a person to change this field's value.
    pub read_only: bool,
    /// Table 227 bit 2: §12.7.6.2 requires a value at export.
    pub required: bool,
    /// Table 227 bit 3: §12.7.6.2 may not export this field.
    pub no_export: bool,
    /// The widgets of this field on the page being shown, in `/Annots` order.
    pub widgets: Vec<FormWidget>,
}

impl FormField {
    /// Table 226's `/T`, the partial name: `pdf_model::form::FormField::partial`'s.
    #[must_use]
    pub fn partial(&self) -> &str {
        self.name.qualified.partial()
    }
}

/// One widget annotation of a [`FormField`], on the screen.
#[derive(Debug, Clone, PartialEq)]
pub struct FormWidget {
    /// The annotation, which is what [`crate::Command::Activate`] and [`Answer::Focus`] name.
    pub annotation: ObjectId,
    /// Its `/Rect` on the screen, `[x0, y0, … x3, y3]`, y downwards — the same form
    /// [`Answer::Focus`], [`PopupWindow::quad`] and [`Selected::quads`] take.
    pub quad: [f32; 8],
    /// The appearance state that turns this widget on, for §12.7.5.2's two toggling kinds.
    ///
    /// What a host sends as [`crate::Edit::SetField`]'s value to check the box: §12.7.5.2.3 makes
    /// `/V` select among Table 170's states by name, and the names are the file's own.
    pub on_state: Option<String>,
    /// Table 230's `/Opt` entry for this widget: what §12.7.6.2 would export for it.
    pub export: Option<String>,
    /// Whether this widget is currently in its on state.
    pub on: bool,
    /// Whether it shows words that lie turned on the screen, which the page then draws itself
    /// (`pdf_model::form::Widget::words_turned`): a host keeps its control over them unseen until
    /// the control has the keyboard (ADR 11251).
    pub words_turned: bool,
}

/// One entry of §8.11.4.3's `/Order`, as a layer panel would show it.
///
/// Two shapes, because the clause defines two and says what each means: a nested array *with* a
/// leading text string is a heading over related groups, and one *without* is genuine nesting
/// of content. A panel that drew both the same way would tell a person that a heading is a
/// layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Layer {
    /// A group, whose `/Name` is what a panel shows and whose state a click changes.
    Group {
        /// The group's object, which is what [`crate::Command::SetGroup`] names.
        group: ObjectId,
        /// Table 96's `/Name`. ISO 32000-2 §8.11.2.1:
        ///
        /// > The name of the optional content group, suitable for presentation in an
        /// > interactive PDF processor's user interface.
        name: Option<String>,
        /// The languages [`Layer::Group::name`] is in — [`Layer::languages`] says how they are
        /// read.
        languages: Vec<(usize, String)>,
        /// Whether the group is currently on.
        on: bool,
        /// Table 99's `/Locked`. ISO 32000-2 §8.11.4.3:
        ///
        /// > The state of a locked group cannot be changed through the user interface of an
        /// > interactive PDF processor.
        ///
        /// **As the reader's level stands**: `true` only where the document locks the group and
        /// the reader's level for `pdf_model::restriction::Operation::SwitchLockedLayer` is
        /// `on`, so a panel builds the switch insensitive exactly where a press would be refused.
        /// At `off`, `ask` and `warn` the switch is live and [`crate::Command::SetGroup`] is
        /// answered at that level (ADR 4008).
        locked: bool,
    },
    /// A collection of entries, with the optional label the clause allows.
    Collection {
        /// The non-selectable heading, where the array opens with one.
        label: Option<String>,
        /// The languages [`Layer::Collection::label`] is in — [`Layer::languages`] says how they
        /// are read.
        languages: Vec<(usize, String)>,
        /// What the collection holds.
        children: Vec<Layer>,
    },
}

impl Layer {
    /// The languages the entry's text is in: each a byte offset into the name or label and the
    /// BCP 47 tag that governs from there to the next, the first at offset 0 wherever any
    /// language is known; empty where the entry has no name or label, or where neither the text
    /// nor the document states a language.
    ///
    /// ISO 32000-2 §14.9.2.1 makes the catalog's `/Lang` the language of text strings outside
    /// the content streams too, naming "names for optional content groups" among them, and
    /// §7.9.2.2.2's escape sequences inside the string override it from where they stand:
    ///
    /// > Escape sequences may appear anywhere in a Unicode text string to indicate the language
    /// > in which subsequent text shall be written.
    ///
    /// So the run at offset 0 is the escape that opens the text where one does, the catalog's
    /// `/Lang` otherwise, and every later escape begins a run of its own (ADR 3633).
    #[must_use]
    pub fn languages(&self) -> &[(usize, String)] {
        match self {
            Self::Group { languages, .. } | Self::Collection { languages, .. } => languages,
        }
    }
}
