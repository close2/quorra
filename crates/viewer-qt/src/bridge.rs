//! The C++ bridge, and the only place in this tree where `unsafe` is not forbidden.
//!
//! # What crosses, and in which direction
//!
//! Everything the Qt side needs to draw is a value: rows, controls, quadrilaterals, a frame's
//! dimensions and a slice of its pixels. Everything a person does arrives as a call on
//! [`Host`]. Rust starts the application and can append borrowed pixels to a caller-local image
//! sink. That sink cannot call the host or enter the event loop. The ownership rule remains:
//! **C++ owns the [`Host`] for the life of `QApplication::exec`, and Rust never calls a Qt
//! window object.**
//!
//! That is the opposite of `viewer-gtk`, where the Rust side owns the widgets and every callback
//! is a `'static` closure holding the host weakly — which is why that host needs an
//! `Rc<RefCell<Host>>` and a re-entrancy guard and this one needs a plain `Box`. ADR 0246
//! compares the two; the finding is that the boundary did not care, because a `Command` is a
//! value in both.
//!
//! # `#![deny(unsafe_code)]`, not `#![forbid(unsafe_code)]`
//!
//! `#[cxx::bridge]` expands to `unsafe extern "C"` declarations, `unsafe` blocks and
//! `#[export_name]` functions — eighteen lints' worth on this module, counted by trying it. A
//! `forbid` cannot be lifted by an inner `allow`, which is the whole point of `forbid` and the
//! reason it is the attribute every crate touching PDF bytes carries. So the crate root denies
//! and `crate::bridge` is one of the `#[expect(unsafe_code)]` the workspace names — the others are
//! the two C ABIs, `viewer_ffi::abi` and `pdf_vfs_ffi::abi`, the confined helpers' shared close of
//! what they inherited in `inherited-descriptors` (ADRs 1945, 3361), and the macOS display link;
//! `tests/unsafe_position.rs`'s
//! `only_the_named_crates_in_the_tree_lift_the_denial` is the list.
//!
//! **One `unsafe` token in this crate is written by hand**, and it is the `unsafe extern "C++"`
//! header below. `cxx` requires it, and what it requires is a *statement*: that the C++
//! declarations inside are the ones C++ actually has and are safe to call with these types.
//! `cpp/host.h` names no Qt type: it declares the application entry and an opaque image sink.
//! The sink copies each borrowed slice synchronously, retains no Rust reference, and cannot
//! re-enter the host or the event loop. Everything else the lint sees is the macro's expansion,
//! which no source line contains.
//!
//! `tests/unsafe_position.rs` reads this crate's own sources back and asserts the file and line
//! of that single token — because a `deny` with an exemption is a rule that has to be checked
//! rather than trusted. ADR 0246 states the position and argues that `doc/todo/30`'s "`viewer-ffi`
//! is the only crate permitted `unsafe`" was a rule about promises a reviewer has to check, and
//! that one promise in one place, with a test on it, is what keeps it.

use crate::asked::AList;
use crate::host::{
    Host, command_not_found, command_prompt, in_two_lines, leader_cycles, no_page_field,
    outline_ink, reached_stop, rule_pieces, rule_thickness, wheel_in_pixels,
};
use crate::start::{Starting, start_words};

/// The generated bridge.
///
/// Named types are deliberately plain: `cxx` carries `String`, `Vec<T>`, `&str` and `&[u8]`
/// across, and every enumeration is a `u8` with its meaning stated beside the constant on both
/// sides. A shared `enum` would be closer to this project's habits and `cxx` supports one, but a
/// shared enum in `cxx` is `#[non_exhaustive]` in C++ by construction — it compiles a `switch`
/// with no exhaustiveness guarantee — and `viewer-core`'s rule is that a message added later must
/// fail to compile in every consumer. A `u8` with a documented table does not pretend otherwise.
#[cxx::bridge(namespace = "quorra_qt")]
pub mod ffi {
    /// One row of a platform tree, in depth-first order with its depth beside it.
    ///
    /// **Flattened, because Qt's model wants it flat and GTK's did not.** `GtkTreeListModel`
    /// pulls a row's children through a closure when a person opens it; `QAbstractItemModel`
    /// answers `index`, `parent` and `rowCount` for the whole tree at any moment, so the host
    /// hands over every row at once and the C++ side rebuilds the parentage from the depths.
    /// ADR 0246.
    #[derive(Debug, Clone, PartialEq)]
    struct QtRow {
        /// What the row says.
        label: String,
        /// A second line, empty where the answer carries none.
        detail: String,
        /// How deep it is; 0 is a top-level row.
        depth: u32,
        /// §12.3.3's `/Count` sign: whether the document asked for this row to start open.
        expanded: bool,
        /// What acting on the row does. 0 is inert; 1 activates an outline item (§12.3.3);
        /// 2 moves an optional content group's switch (§8.11.4.3); and 3 takes an embedded
        /// file out (§7.11.4); 4 is a line of *What I Changed*, or something done with one or with
        /// the list; 5 is a line to type in, holding [`Self::typed`]; and 6 is a press on *About* that
        /// says something of the document or saves what is known.
        action: u8,
        /// For action 5 only: what the line to type in holds as it opens.
        typed: String,
        /// For action 2 only: whether the group is on.
        on: bool,
        /// For action 2 only: Table 99's `/Locked`, which makes the switch unusable.
        locked: bool,
        /// Whether the row is a sentence *about* the document rather than a thing *in* it.
        ///
        /// `viewer_host::PanelRow::note` — §14.3.2's heading, or "No articles in this
        /// threads". Qt says it by clearing `Qt::ItemIsEnabled`, which is the platform's own way
        /// of saying a row is not a thing to act on; GTK says it with a `dim-label`.
        note: bool,
        /// Whether the document asked for this row to be presented first.
        ///
        /// `viewer_host::PanelRow::emphasis` — §12.3.5.1's `/D`, "the document that shall be
        /// initially presented in the user interface". The clause states no appearance, so Qt
        /// says it with a bold `Qt::FontRole` and GTK with a `heading` class.
        emphasis: bool,
        /// Whether [`Self::ink`] is the row's text colour: `viewer_host::PanelRow::style`, Table
        /// 151's `/C`, set on every outline row and on no other.
        inked: bool,
        /// Table 151's `/C` as `0xRRGGBB`, eight bits a component; read only where
        /// [`Self::inked`]. Drawn as `Qt::ForegroundRole`, as [`outline_ink`] says.
        ink: u32,
        /// Table 152's bit 1, "display the item in italic", drawn in `Qt::FontRole`.
        italic: bool,
        /// Table 152's bit 2, "display the item in bold", drawn in `Qt::FontRole`.
        bold: bool,
        /// Table 155's `/N` for each of Table 154's schema fields, in `/O` order.
        ///
        /// `viewer_host::PanelRow::cells`' headings. Empty for every panel but §12.3.5's, where
        /// Table 153's `/View` asks for the schema "presented in a multi- column format" — which
        /// is what this model's columns beyond the first are.
        headings: Vec<String>,
        /// What this file says for each of those fields, in the same order and of the same length.
        ///
        /// Empty where the file states nothing for that field, so that one column holds one field
        /// on every row.
        values: Vec<String>,
        /// The icon theme's name for Table 153's `/View T` "small icon", or empty for no icon.
        ///
        /// `viewer_host::panel::Icon::theme_name`, shared with `viewer-gtk`. The clause states no
        /// artwork, so the picture is the running theme's (ADR 1215).
        icon: String,
        /// How large a picture this row carries, and where it comes from.
        ///
        /// `viewer_host::panel::Picture`: 0 for no picture, 1 for Table 153's `/View T` "small
        /// icon", 2 for §12.3.6's thumbnail and 3 for its "large size preview". The two above 1
        /// ask for the *attachment's* own picture — `attachment_preview` — with `icon` standing
        /// in where the file states none (ADR 1251).
        picture: u8,
        /// The `/EmbeddedFiles` key this row's file is filed under, or empty for a row that is
        /// not a file.
        ///
        /// What `attachment_preview` and `scatter_place` name a file by; §7.7.4's tree key rather
        /// than Table 43's `/UF`, because the key is what the collection addresses a file with.
        key: String,
        /// Whether [`Self::detail`] is a second line beneath the label and not a column beside it: a
        /// line of *What I Changed*, whose [`Self::key`] is its name in that list, and what is under it.
        beneath: bool,
        /// Whether a small picture of its place stands beside it (`steps_look`, `step_picture`).
        pictured: bool,
        /// Whether such a line is in the document: 0 it is, 1 it is taken back and drawn pale, 2 it was
        /// taken out by itself and is struck through as well.
        stands: u8,
    }

    /// Where one of §12.3.6's `FreeForm` thumbnails goes, as a fraction of the surface.
    ///
    /// > The FreeForm layout provides a simple layout, in which thumbnails for each item in the
    /// > collection contents are displayed at a random location on the view.
    ///
    /// The place is `viewer_host::panel::scattered`'s, so that a person moving between the three
    /// windows finds the same file in the same spot; the *surface* is this toolkit's (ADR 1251).
    #[derive(Debug, Clone, Copy)]
    struct QtScatter {
        /// How far across, in `0.0 ..= 1.0`.
        across: f32,
        /// How far down, likewise.
        down: f32,
    }

    /// One row of §12.3.4's panel: a page's label, and its miniature where the page states one.
    ///
    /// **The pixels are owned here and borrowed in `QtFrame`**, and the difference is the size: a
    /// miniature is tens of kilobytes asked for once per row, a frame is megabytes asked for once
    /// per present. Copying the first buys a bridge with one cache in it rather than two.
    ///
    /// `width` and `height` are zero for a page carrying no `/Thumb`, which is most pages of most
    /// documents and is not a defect — §12.3.4's NOTE says thumbnails "are not required, and can
    /// be included for some pages and not for others". The row is drawn either way.
    #[derive(Debug, Clone)]
    struct QtPage {
        /// §12.4.2's label for the page, or the fallback `viewer_host::page_entry` chose.
        label: String,
        /// The miniature's width in samples, or 0 where the page states none.
        width: u32,
        /// Its height.
        height: u32,
        /// Row-major RGBA8 samples, top row first, with no row padding — the same layout a frame's
        /// pixels arrive in, because `pdf_model::thumbnail` decodes a `/Thumb` into the raster
        /// every other image in this tree becomes.
        pixels: Vec<u8>,
        /// The viewer has not said yet whether there is a picture, so the answer is not one to keep.
        waiting: bool,
    }

    /// Where the pixels the viewer is holding belong, and how big they are.
    ///
    /// The pixel slice accompanies this metadata in the synchronous image-sink call, so tier 1
    /// costs exactly the one copy `doc/ui-boundary.md` prices it at: the `QImage`'s, made once for
    /// each `serial`.
    #[derive(Debug, Clone, Copy)]
    struct QtFrame {
        /// Whether the viewer has a frame at all.
        present: bool,
        /// The raster's width in device pixels.
        width: u32,
        /// Its height.
        height: u32,
        /// Which pixels these are (`viewer_core::PixelSerial`): the window shows the image it made
        /// of this serial again rather than copying them. 0 states none, and is copied each time.
        serial: u64,
        /// Where its top-left corner sits in the viewport, in device pixels.
        origin_x: f32,
        /// The same, vertically.
        origin_y: f32,
        /// The width the window shows the raster at, in device pixels: the raster's own, or the
        /// extent the page has now where the raster is its last frame from before a zoom
        /// (`viewer_host::stand_in`, ADR 1843).
        shown_width: u32,
        /// The same, vertically.
        shown_height: u32,
    }

    /// One §12.7 field's widget, as the control a platform builds over it.
    #[derive(Debug, Clone)]
    struct QtControl {
        /// The axis-aligned bound of the widget's quadrilateral, in device pixels of the
        /// viewport. Left.
        x: f32,
        /// Top.
        y: f32,
        /// Width.
        width: f32,
        /// Height.
        height: f32,
        /// Which control: 0 entry, 1 multiline entry, 2 password entry, 3 check box,
        /// 4 radio button, 6 combo box, 7 list box. A field whose appearance the page draws —
        /// §12.7.5.2.2's push-button among them (ADR 1357) — is not in this list at all.
        kind: u8,
        /// The widget annotation's object number, which distinguishes one field's several
        /// widgets from each other.
        annotation: u32,
        /// The value the field now holds, for the controls that show one.
        value: String,
        /// What the field displays: `value` through Table 199's `/F`, which a text control shows
        /// while it does not hold the keyboard (ADR 1604). `value` itself where no format applies.
        displayed: String,
        /// Whether `value` is Table 231 bit 14's echo rather than the field's own characters.
        ///
        /// `pdf_model::view::ShownValue::obscured`, carried across so that the C++ can refuse to
        /// write it back. ADR 0201 has a host write the field's value into its control after every
        /// keystroke; doing that for a password field would replace what a person typed with a row
        /// of bullets. The C++ used to leave the password entry out of the write-back switch,
        /// which was this host inferring from a control's kind what the answer now states
        /// (ADR 0247).
        obscured: bool,
        /// Whether a change made in the control waits behind a page's read, so that `value` is what
        /// the field held before it: the control is moved and not written (ADR 10192).
        unanswered: bool,
        /// Table 227 bit 1: whether the field may be modified.
        read_only: bool,
        /// For a check box or a radio button: whether it is on.
        on: bool,
        /// Whether the page draws the words it shows, since they lie turned: the control is unseen
        /// until it has the keyboard (ADR 11251).
        words_turned: bool,
        /// Table 232's `/MaxLen`, or -1 where the file states none.
        max_len: i32,
        /// Table 233 bit 22: whether more than one item may be selected.
        multi: bool,
        /// Table 233 bit 19: whether a combo box's text may be typed into.
        editable: bool,
        /// Table 234's `/TI` for a list box: which option the list is scrolled to show first.
        ///
        /// Zero for every other control, which is also the table's own default.
        top: u32,
        /// Whether the control has a name to show on hovering, from Table 226's `/TU` or the
        /// field's own name: the text is `Host::control_name`'s, asked when it is shown (ADR 4762).
        named: bool,
        /// Whether this control offers a **file chooser**: Table 231 bit 21.
        ///
        /// `viewer_host::may_choose_file`'s answer rather than the flag itself, so that the
        /// window offering the chooser and `viewer_host::form::commit_of`, which reads what comes
        /// back, cannot disagree about which fields take a file. What the chooser does is fill
        /// the entry in and commit it; the edit is the one a typed path makes at its commit (ADR
        /// 1240, ADR 3041).
        choose_file: bool,
    }

    /// What one control's rectangle asked for and what the style says it cannot go below.
    ///
    /// **The only measurement in this bridge, and it goes the other way from everything else.**
    /// A minimum size is the *toolkit's* answer and no clause's — `QWidget::minimumSizeHint` is a
    /// Qt type's opinion about a Qt style — so it can only be taken on the C++ side; the
    /// arithmetic over it belongs to `viewer_host::ControlFit`, which `viewer-gtk` already feeds
    /// (ADR 0346). Carrying the pairs across is what stops two hosts computing two different
    /// answers from the same numbers.
    ///
    /// Both pairs are **logical** pixels: `QtControl`'s extents are device pixels of the
    /// viewport and a style's minimum is not, so the division by the device pixel ratio happens
    /// once, where the widget is placed.
    #[derive(Debug, Clone, Copy)]
    struct QtMeasure {
        /// The width the widget's `/Rect` asked the control to occupy.
        asked_width: i32,
        /// Its height.
        asked_height: i32,
        /// `QWidget::minimumSizeHint().width()`.
        minimum_width: i32,
        /// Its height.
        minimum_height: i32,
    }

    /// One of ISO 32000-2 §12.5.6.14's popup windows, as the window furniture Qt places.
    ///
    /// **A rectangle and three strings rather than pixels**, because the clause gives a popup "no
    /// appearance stream or associated actions of its own": there is nothing on the page to copy
    /// and a window belongs to the platform. What decides the three texts and the box is
    /// `viewer_host::popup`, shared with the other two hosts; what is Qt's is the frame, the
    /// fonts and the palette.
    #[derive(Debug, Clone)]
    struct QtPopup {
        /// The window's left edge in device pixels of the viewport.
        x: f32,
        /// Its top edge.
        y: f32,
        /// Its width.
        width: f32,
        /// Its height.
        height: f32,
        /// §12.5.6.2's `/T`, at the left of the title bar. Empty where the file states none.
        title: String,
        /// Table 166's `/M` as `viewer_host::stamp` shows a date, at the right of the title bar.
        /// Empty where the annotation states none.
        modified: String,
        /// Table 166's `/Contents`: the text in the window.
        text: String,
        /// §12.5.6.2's thread, under [`QtPopup::text`], as `viewer_host::popup::thread` flattens it.
        ///
        /// Table 172 makes showing it there a `shall` — replies are not displayed "individually
        /// but together in the form of threaded comments" — and one string rather than a nested
        /// list because this bridge carries one label per block of text. Empty for a window
        /// nobody replied to, which is almost every window.
        thread: String,
        /// Table 172's `/RC`, paragraph by paragraph, which the window shows in place of
        /// [`QtPopup::text`] where it is not empty (ADRs 1642, 1666).
        ///
        /// Runs rather than Qt's rich text, because the window builds a `QTextDocument` format by
        /// format: Qt's CSS reader has no property for chapter 27's font scales, and
        /// `QTextCharFormat::setFontStretch` does scale. A document's characters cross as
        /// characters and never as markup, so nothing of them can become an element.
        rich: Vec<QtRichParagraph>,
        /// What the window did not draw of [`QtPopup::rich`], said under it; empty where nothing.
        not_drawn: String,
        /// §12.5.6.2's thread in Qt's rich text, where a reply in it states a rich note, which the
        /// window shows in place of [`QtPopup::thread`] where it is not empty.
        rich_thread: String,
        /// Whether Table 166's `/C` gave the title bar a colour of its own.
        ///
        /// A flag beside the three components rather than an absent value, because `cxx` carries
        /// no `Option` — and the distinction matters: a file stating no colour gets the platform's
        /// own title bar, and one stating black gets black.
        coloured: bool,
        /// `/C`'s red component in 0..=255, where `coloured` is true.
        red: u8,
        /// Its green.
        green: u8,
        /// Its blue.
        blue: u8,
        /// `viewer_host::popup::PAPER`, the body's ground, as `0xRRGGBB` (ADR 1466).
        paper: u32,
        /// `viewer_host::popup::EDGE`, the line round the window, as `0xRRGGBB`.
        edge: u32,
        /// The popup's object number, which a press on the window hands back to `open_note`.
        number: u32,
        /// Its generation.
        generation: u16,
    }

    /// The list of all comments (`viewer_host::comment_list`) as it stands, without its rows.
    #[derive(Debug, Default)]
    struct QtComments {
        /// What the rows shown have to change, in this order.
        changes: Vec<QtCommentChange>,
        /// How many rows there are after them.
        rows: usize,
        /// The row to bring to the top, or -1.
        top: i32,
        /// The row the keyboard is on, or -1.
        current: i32,
        /// How many comments are chosen.
        many: usize,
        /// The line under the search.
        status: String,
        /// The list holds still.
        pinned: bool,
        /// What the search leaves out is pale on the page.
        pales: bool,
        /// What is typed over the list.
        text: String,
        /// How it may go on.
        offers: Vec<QtCommentOffer>,
        /// What can be done to what is chosen.
        acts: Vec<QtCommentAct>,
    }

    /// Rows replaced: at `at`, `removed` go and `added` come.
    #[derive(Debug)]
    struct QtCommentChange {
        at: usize,
        removed: usize,
        added: usize,
    }

    /// The list of every find (`viewer_host::find_list`) as it stands, without its rows.
    #[derive(Debug, Default)]
    struct QtFinds {
        /// What the rows shown have to change, in this order.
        changes: Vec<QtCommentChange>,
        /// How many rows there are after them.
        rows: usize,
        /// The row to bring into sight, or -1.
        top: i32,
        /// The row a person is on, or -1.
        current: i32,
        /// The line over the list.
        status: String,
        /// The line under it: what could not be searched.
        last_line: String,
    }

    /// One row of the list of every find.
    #[derive(Debug, Default)]
    struct QtFindRow {
        /// The name of a page, which is in `before`, rather than a find.
        heading: bool,
        /// The words before the find.
        before: String,
        /// The find.
        found: String,
        /// The words after it.
        after: String,
        /// The whole row, for a screen reader.
        spoken: String,
    }

    /// One way the search may go on.
    #[derive(Debug)]
    struct QtCommentOffer {
        label: String,
        text: String,
    }

    /// One thing that can be done to the comments chosen.
    #[derive(Debug)]
    struct QtCommentAct {
        /// Its number, which pressing it sends back.
        which: u8,
        label: String,
        tip: String,
        /// The colour it gives, as `QRgb`; 0 for one that gives none.
        colour: u32,
        /// Whether it is a tick, and then whether it is on.
        tick: bool,
        on: bool,
        dimmed: bool,
    }

    /// One row of the list of all comments.
    #[derive(Debug, Default)]
    struct QtCommentRow {
        /// The name of a page, which is in `head`, rather than a comment.
        heading: bool,
        /// It is among the chosen.
        chosen: bool,
        /// Its colour as `QRgb`, or 0.
        colour: u32,
        /// Who and when.
        head: String,
        /// What it says.
        words: String,
        /// The words of the page it is over.
        marked: String,
        /// Its states and answers.
        said: String,
        /// The whole for a screen reader.
        spoken: String,
    }

    /// The box of a note (`viewer_host::noting::Shown`), or one that is not up.
    #[derive(Debug, Default)]
    struct QtNoteBox {
        /// Whether there is one.
        up: bool,
        /// Whether it is what the last answer was, so that the widget there is only moved.
        stands: bool,
        /// What a screen reader calls it.
        name: String,
        /// Who wrote the note, and when; empty for one being written.
        who: String,
        /// When.
        when: String,
        /// What it says.
        words: String,
        /// The states it has, each in a sentence.
        states: Vec<String>,
        /// The answers under it.
        thread: Vec<QtAnswer>,
        /// How many answers are not among them, in a sentence, or empty.
        more: String,
        /// Whether something is written in it.
        has_field: bool,
        /// Whether that is one line.
        one_line: bool,
        /// What the field is called.
        field_label: String,
        /// What it holds.
        field_text: String,
        /// The buttons, in their order.
        buttons: Vec<QtBoxButton>,
    }

    /// One answer in the box of a note.
    #[derive(Debug)]
    struct QtAnswer {
        /// How deep it stands beneath the note.
        depth: u32,
        /// Who wrote it.
        who: String,
        /// When.
        when: String,
        /// What it says.
        words: String,
        /// The states it has.
        states: Vec<String>,
    }

    /// One button of the box of a note.
    #[derive(Debug)]
    struct QtBoxButton {
        /// The number `note_box_press` takes.
        which: u8,
        /// What it says.
        label: String,
        /// What it does, or why it can do nothing now.
        tip: String,
        /// Whether it can be pressed.
        enabled: bool,
        /// Whether it is a tick, and
        ticks: bool,
        /// whether the tick is on.
        on: bool,
    }

    /// A line of the signature layer: of a plate's shape, in a square of one by one, or over the page, in
    /// device pixels.
    #[derive(Debug, Clone)]
    struct QtStroke {
        /// Its points, x and y in turn.
        points: Vec<f32>,
        /// Whether the last is joined to the first.
        closed: bool,
        /// How long a dash and a gap are; nothing where the line is whole.
        dash: f32,
        /// How thick it is.
        width: f32,
        /// Its colour's red,
        red: u8,
        /// green
        green: u8,
        /// and blue.
        blue: u8,
    }

    /// A plate of the strip beside the page: `viewer_host::signature_strip::Plate` (ADR 11427).
    #[derive(Debug, Clone)]
    struct QtPlate {
        /// Its top edge, in logical pixels.
        top: f32,
        /// How tall it is, in logical pixels.
        height: f32,
        /// The lines of its shape.
        picture: Vec<QtStroke>,
        /// Whether its edge is dashed: no signature is there, or nobody can see what is.
        dashed: bool,
        /// Whether it is a flag: what was changed, and no signature.
        flag: bool,
        /// The upper line.
        heading: String,
        /// The lower line.
        under: String,
        /// All of it as sentences.
        sentence: String,
    }

    /// The strip beside the page.
    #[derive(Debug, Default)]
    struct QtStrip {
        /// How wide it is, in logical pixels; nothing where there is no strip.
        width: f32,
        /// Whether there is room for words.
        wide: bool,
        /// What a screen reader calls it.
        name: String,
        /// Its plates, from the top.
        plates: Vec<QtPlate>,
    }

    /// What the signature layer draws over the page.
    #[derive(Debug)]
    struct QtOver {
        /// The frames and leaders.
        strokes: Vec<QtStroke>,
        /// How dark the page is while a card is open, of 255.
        shade: u8,
        /// The place left light: one, or none.
        light: Vec<QtQuad>,
    }

    /// Where a widget over the page stands, in device pixels, or that there is no place for it.
    #[derive(Debug, Default)]
    struct QtSpot {
        /// Whether there is a place.
        stands: bool,
        /// Its left edge.
        x: f32,
        /// Its top edge.
        y: f32,
    }

    /// One paragraph of a rich note, as the popup window's `QTextDocument` takes it (ADR 1666).
    #[derive(Debug, Clone)]
    struct QtRichParagraph {
        /// Chapter 27's `text-align`: 0 none stated, 1 left, 2 centre, 3 right, 4 justify.
        align: u8,
        /// Whether UAX #9 reads the paragraph right to left, which puts its start edge — where
        /// an unaligned paragraph and its list tag stand — at the right (ADR 1666).
        right_to_left: bool,
        /// How far the paragraph is set in from its start edge, in points: one list indent per
        /// level.
        indent: f32,
        /// Whether `runs[0]` is a list item's tag, set as one left-to-right label at the
        /// paragraph's start edge and outside its order.
        tagged: bool,
        /// The runs, the tag first where there is one.
        runs: Vec<QtRichRun>,
        /// The paragraph's tab stops, nearest its left margin first, as
        /// `viewer_host::popup::tab_stops` places them; a paragraph read right to left is handed
        /// them as distances from its line's start edge once its width is known (ADR 1690).
        tabs: Vec<QtTab>,
    }

    /// One run of a rich paragraph, every property already a number Qt sets.
    #[derive(Debug, Clone)]
    struct QtRichRun {
        /// The characters: a `'\t'` advances one stop and U+2028 is XHTML's `br`.
        text: String,
        /// The family `viewer_host::popup::family` passed; empty for the window's own.
        family: String,
        /// The face's size in points: the run's size under its vertical scale.
        points: f32,
        /// How wide the glyphs are drawn, a percentage of the face's own: the horizontal scale
        /// over the vertical, which `QFont::setStretch` takes.
        stretch: i32,
        /// Whether the run is bold.
        bold: bool,
        /// Whether it is italic.
        italic: bool,
        /// Whether it states a colour.
        coloured: bool,
        /// `color` as `0xRRGGBB`, where `coloured`.
        colour: u32,
        /// How many underlines: 0, 1 or 2 (Qt draws one).
        underlines: u8,
        /// Whether a line is drawn through it.
        line_through: bool,
        /// Letter spacing in points, already under the horizontal scale; the share of a space
        /// below is added to it.
        spacing: f32,
        /// Letter spacing as a share of a space in the face Qt picks, which only the window can
        /// measure; zero for none.
        spacing_of_space: f32,
        /// The largest spacing the run takes either way, in points: its own size, under its
        /// horizontal scale.
        spacing_bound: f32,
        /// 1 raised, -1 lowered, 0 on the line.
        rise: i8,
    }

    /// One tab stop, as `QTextOption::Tab` takes it.
    #[derive(Debug, Clone)]
    struct QtTab {
        /// 0 left, 1 centre, 2 right, 3 at the first full stop.
        side: u8,
        /// The stop's distance from the paragraph's left margin, in points.
        at: f32,
        /// What fills the room before the stop, which `RichNoteView` paints over its line (ADR
        /// 1722): 0 nothing, 1 the run's full stops, 2 a rule, 3 [`Self::content`].
        leader: u8,
        /// `leaderPatternWidth`, the least width of one repetition, in points; 0 where none is
        /// stated.
        leader_width: f32,
        /// A rule's style: 0 solid, 1 dashed, 2 dotted.
        rule_style: u8,
        /// A rule's thickness in points, below zero where none is stated.
        rule_thickness: f32,
        /// The characters a content leader repeats; empty for the others.
        content: String,
    }

    /// Where a window is on the screen, in the screen's own pixels.
    ///
    /// A shared struct rather than four arguments, and the difference from the C ABI's rule about
    /// structs by value is worth stating: `cxx` regenerates both sides from this file in one
    /// build, so a field added here is a compile error in C++ rather than a silently different
    /// layout — which is precisely what `QUORRA_ABI_VERSION` exists to catch where a caller compiles
    /// separately (ADR 0576).
    #[derive(Debug, Clone, Copy)]
    struct QtPlace {
        /// The rectangle's left edge in screen pixels.
        x: f32,
        /// Its top edge.
        y: f32,
        /// Its width.
        width: f32,
        /// Its height.
        height: f32,
    }

    /// The size the window is made at, in logical pixels.
    #[derive(Debug, Clone, Copy)]
    struct QtFirstSize {
        /// Its inner width.
        width: i32,
        /// Its inner height.
        height: i32,
        /// Whether it is one the person left, on a screen that may have been larger than this one.
        kept: bool,
    }

    /// A window's extents as Table 147's `/FitWindow` and `/CenterWindow` need them, in logical
    /// pixels: its inner size, what its frame adds, and the available area of its screen.
    ///
    /// A shared struct for `QtPlace`'s reason; a screen of no size is one Qt could not name.
    #[derive(Debug, Clone, Copy)]
    struct QtWindowExtents {
        /// The window's inner width.
        window_width: i32,
        /// Its inner height.
        window_height: i32,
        /// What its frame adds to the width.
        frame_width: i32,
        /// What its frame adds to the height.
        frame_height: i32,
        /// The screen's available area: its left edge.
        screen_left: i32,
        /// Its top edge.
        screen_top: i32,
        /// Its width.
        screen_width: i32,
        /// Its height.
        screen_height: i32,
        /// Whether the platform lets a program move its own window: false on Wayland, where the
        /// compositor places every window and `move` is ignored (ADR 2308).
        positions: bool,
    }

    /// The text box a person is typing into, as the editor over it needs it (ADR 11313).
    #[derive(Debug, Clone)]
    struct QtTextBox {
        /// Whether there is one: false once the pages shown have it no longer, another file is in
        /// front or a press fell beside it, which is when the editor goes.
        stands: bool,
        /// Left edge, in device pixels of the viewport.
        x: f32,
        /// Top edge.
        y: f32,
        /// Width.
        width: f32,
        /// Height.
        height: f32,
        /// Whether `text` is what the box says now, so that an editor showing something else shows
        /// this. False while letters typed here wait to be carried out.
        says: bool,
        /// What the box says.
        text: String,
        /// Whether the three colours are known, each `0xRRGGBB`: where not, the editor keeps its own.
        dressed: bool,
        /// The page's colour behind the letters.
        paper: u32,
        /// The box's own letters.
        ink: u32,
        /// The caret, and what is behind marked words, whose letters are then `paper`.
        mark: u32,
    }

    /// One quadrilateral of interactive chrome, in device pixels of the viewport.
    ///
    /// `[x0, y0, … x3, y3]` as eight named fields rather than an array, because the C++ reads
    /// them by name and an index would be a place to make a mistake silently.
    #[derive(Debug, Clone, Copy)]
    struct QtQuad {
        /// First corner, horizontally.
        x0: f32,
        /// First corner, vertically.
        y0: f32,
        /// Second corner.
        x1: f32,
        /// Second corner.
        y1: f32,
        /// Third corner.
        x2: f32,
        /// Third corner.
        y2: f32,
        /// Fourth corner.
        x3: f32,
        /// Fourth corner.
        y3: f32,
    }

    /// The entry an `app.response` dialogue carries (ADR 1628).
    #[derive(Debug, Clone)]
    struct QtScriptEntry {
        /// Whether the dialogue has one: an `app.alert`'s does not.
        shown: bool,
        /// What it starts with: the script's default answer. Not `default`, which C++ reserves.
        start: String,
        /// Whether what is typed is shown as bullets.
        password: bool,
    }

    /// What has changed since the C++ side last asked.
    ///
    /// A window that rebuilt everything after every keystroke would take the keyboard away from
    /// whatever a person is typing into, which is the same reason `viewer-gtk` compares its
    /// control signature between frames. This is that comparison, made once on the Rust side and
    /// reported rather than repeated.
    #[derive(Debug, Clone, Copy)]
    struct QtUpdate {
        /// The page's pixels or their position moved.
        frame: bool,
        /// Which panels must be shown again: one bit per place in `viewer_host::Tab::ALL`.
        panels: u8,
        /// Whether *What I Changed* is to be brought into sight and given the keyboard.
        changes: bool,
        /// The set of controls changed, so the widgets must be rebuilt rather than moved.
        controls: bool,
        /// The selection or §12.5.1's focus ring moved.
        chrome: bool,
        /// §12.5.6.14's set of open windows changed, or one of them moved.
        ///
        /// Its own flag rather than `chrome`'s, because these are *widgets* and that one is a
        /// repaint: rebuilding a window on every pointer move during a drag would churn the widget
        /// tree at pointer speed for a list that changes when a page turns.
        popups: bool,
        /// Whether the box of a note is to be asked for again.
        note_box: bool,
        /// The choice in the list of pages is another: `pages_chosen`, `page_at` and `pages_say` are what it is.
        choice: bool,
        /// The list of pages stands elsewhere, or its pages are larger or smaller: `grid_is_open` and
        /// `pages_side`.
        grid: bool,
        /// What becomes of the bar at the marked words: 0 nothing, 1 it comes, 2 it goes, 3 the keyboard
        /// goes into it.
        marked: u8,
        /// The pointer crossed into or out of §12.5.6.5's activation region or the page's text.
        ///
        /// A flag beside `over_link` and `over_text` rather than the booleans themselves, which
        /// is the shape `window` and `clipboard` already have and is here for the reason this
        /// module's own documentation gives: Rust never calls a Qt object, and
        /// `QWidget::setCursor` is one.
        cursor: bool,
        /// The row of buttons, the bar beneath it or one of the two fields shows something else:
        /// `tools_look` is what.
        tools: bool,
        /// The title bar's text changed.
        title: bool,
        /// There is a new sentence for the status bar.
        status: bool,
        /// §7.6.4.1: the document asked for a password.
        password: bool,
        /// `CLAUDE.md`'s *ask* level: the document restricts something a person asked for, and
        /// this reader has said to ask before it goes ahead.
        ///
        /// The same shape as `password` one line up, and the same reason: a dialogue is a Qt
        /// object and Rust does not call one. What it holds is `question_prompt` and `question_choice`,
        /// and what comes back is `answer_question` (ADR 1145).
        question: bool,
        /// A document's script asks the person something — `app.alert` or `app.response` — and
        /// the dialogue is put up from `script_question_title` and the four calls beside it; what
        /// comes back is `answer_script_question` (ADR 1628).
        script_question: bool,
        /// The dialogue of what the document in front may do should be put up
        /// (`settings_dialogue`, ADR 11346).
        menu: bool,
        /// Table 29's and §12.2's chrome changed: full screen was entered or left, or a document
        /// stated what its window should hide.
        ///
        /// A flag beside a getter rather than the four booleans themselves, which is the shape
        /// every other answer in this bridge already has: what changed is cheap to say on every
        /// keystroke and what it changed *to* is asked for only when it did (ADR 0470).
        window: bool,
        /// §14.8.2.5's text is waiting to be put on the session's clipboard.
        ///
        /// **The clipboard is Qt's and this bridge does not reverse** (ADR 0519). Everything a
        /// person does arrives as a call on `Host` and Rust never calls a Qt object, which is the
        /// property this module's own documentation states and the reason it needs one
        /// hand-written `unsafe` token rather than a table of them. So a copy is not Rust reaching
        /// for `QClipboard`: it is this flag, and `take_clipboard` beside it, which is exactly the
        /// shape `window` above has and for the same reason.
        clipboard: bool,
        /// The strip of open documents changed: one was added, one was closed, or the one in
        /// front moved.
        ///
        /// A flag beside `documents` and `focused_document` rather than the labels themselves,
        /// which is the shape every other answer in this bridge has: what changed is cheap to say
        /// on every update and what it changed *to* is asked for only when it did (ADR 1264).
        documents: bool,
        /// Ctrl + O: a `QFileDialog` should be put on the screen, whose answer is `open_chosen`.
        ///
        /// A flag for `notices`' reason: a dialogue is a Qt object and Rust never calls one
        /// (ADR 1275).
        choose_document: bool,
        /// One of §7.11.4's file commands was chosen from the menus: `1` puts a file chooser
        /// up whose answer `attach_chosen` files in the document, `2` one whose answer is carried
        /// to the next press on a page, and `3` the list of `detach_names` whose answer is
        /// `detach_chosen`; `0` is none. A flag for `choose_document`'s reason (ADR 4147).
        files: u8,
        /// The dialogue of *Save a Copy…* should be put up: `copy_title` and `copy_start` are what it
        /// says and starts on, and the place chosen goes to `copy_chosen`. A flag for
        /// `choose_document`'s reason (ADR 11288).
        copy: bool,
        /// The dialogue that is a list should be put up: `list_title` to `list_go` are what it shows, and
        /// what comes back is `list_answer`. A flag for `choose_document`'s reason (ADRs 11330, 11332).
        list: bool,
        /// §12.5.6.6's editor should be put up on the free text annotation just drawn or pressed:
        /// `free_text` is what it says now and where it stands, and every change goes to
        /// `set_free_text` at once (ADR 11313).
        free_text: bool,
        /// The dialogue of *Make Smaller…* is to be as `smaller` says it is: put up, changed or gone.
        smaller: bool,
        /// The dialogue of settings should be put up: `settings_dialogue` is what it holds, and each
        /// change goes to `setting_done` as it is made. A flag for `choose_document`'s reason
        /// (ADR 11346).
        settings: bool,
        /// A setting changed that nobody changed in the dialogue: one that is up shows it.
        settings_moved: bool,
        /// Page one is up: the folder of the settings is to be watched for what another window writes
        /// into it (`settings_folder`, ADR 11347).
        hears_settings: bool,
        /// The save chooser a refused update offers should be put up: `fresh_copy_question` is
        /// what it says, and "Save a copy" goes to `fresh_copy_accepted`. A flag for
        /// `choose_document`'s reason (ADR 4219).
        fresh_copy: bool,
        /// The language question should be put up: `typing_offered` is what its entry starts on
        /// and `typing_refused` why it is put again, and the answer goes to
        /// `typing_language_answered`, or `typing_language_withdrawn` where it was closed. A flag
        /// for `choose_document`'s reason (ADR 5125).
        typing_language: bool,
        /// The find bar should be shown and given the keyboard.
        ///
        /// `f` and `/` mean this in all three hosts since ADR 0526, and it is a flag for
        /// `clipboard`'s reason: the bar is a `QToolBar` and Rust does not call one.
        find_bar: bool,
        /// A print dialogue should be put on the screen — `Event::Printing`, the grant.
        ///
        /// A flag for `notices`' reason: a `QPrintDialog` is a Qt object and Rust never calls
        /// one. What it holds is `print_job`'s answers, and the job is driven from C++ through
        /// `print_paper`, `print_page_start` and `print_finish` (ADR 1203).
        print_dialogue: bool,
        /// The third-party notices should be put on the screen.
        ///
        /// `?`, and the same shape again. The *text* is `viewer_host::NOTICE`, shared with the
        /// other two hosts, because a notice that differs between two binaries of one program is
        /// two claims about one obligation.
        notices: bool,
        /// *Notices* was chosen: the list of what the program said should be put up, `said_so_far`.
        said: bool,
        /// *Find a Command…* should be put on the screen, for `notices`' reason (ADR 11166).
        find_command: bool,
        /// Put the keyboard into the page's field (`viewer_host::WindowAct::GoToPage`).
        type_a_page: bool,
        /// Table 147's `/FitWindow` or `/CenterWindow` is owed now that the first frame is up:
        /// the window asks `place_window` with its own extents and resizes or moves itself by the
        /// answer, because Rust never calls a Qt object (ADR 1429).
        placement: bool,
        /// A document's script asked for a sound, `app.beep`: `QApplication::beep` is owed, for
        /// `clipboard`'s reason (ADR 1702).
        beep: bool,
        /// The placed control whose drop-down list the core granted, to be displayed now, or -1
        /// for none — `Event::ListOpens`, after XFA 3.3 page 392's `preOpen`. An index for
        /// `notices`' reason: the list is a `QComboBox`'s and Rust never calls one (ADR 2791).
        list_opens: i32,
    }

    /// A print job, as a `QPrintDialog` opens on it — §12.2's Table 147 and §7.6.4.2's bit 12.
    ///
    /// Everything here is read once, when the core grants the operation, because that is the
    /// moment before the dialogue exists. Table 147's entries are *defaults a dialogue opens
    /// with* rather than instructions — the clause says so of each of them — and `viewer_host`
    /// is where they are read, shared with the other two windows (ADR 1180).
    #[derive(Debug, Clone)]
    struct QtPrintJob {
        /// How many pages the document has. `0` is no job running.
        pages: usize,
        /// The page's own size in §8.3.2.3's points, which is what a placement is computed from.
        page_width: f32,
        /// Its height.
        page_height: f32,
        /// §7.6.4.2's Table 22 bit 12: whether the job is limited to a degraded representation.
        degraded: bool,
        /// Why a destination that writes a document may not be offered, or empty where one may.
        refusal: String,
        /// Table 148's `/Enforce`, worded, where the reader's level holds the scaling to the
        /// document's; empty otherwise (ADR 2840).
        enforcement: String,
        /// Whether that level holds it, so the dialogue's scaling control is locked (ADR 2840).
        scaling_held: bool,
        /// `/NumCopies`, or `0` where the document states none.
        copies: i32,
        /// `/Duplex`: `-1` none stated, `0` simplex, `1` the long edge, `2` the short one.
        duplex: i32,
        /// `/PrintPageRange`'s pairs, flattened — first, last, first, last — **one-based**, and
        /// empty where the document states none.
        page_ranges: Vec<i32>,
        /// `/PrintScaling` is `None`: the dialogue opens on the page at its own size.
        no_scaling: bool,
        /// `/PickTrayByPDFSize` is `true`: the dialogue's tray box opens checked (ADR 2919).
        tray_by_page_size: bool,
        /// That box's words, `viewer_host::printing::TRAY_BY_PAGE_SIZE`, which every window shows.
        tray_label: String,
        /// What is said under the two combos where the page is at actual size and shares its sheet,
        /// `viewer_host::printing::ACTUAL_SIZE_SHARED`.
        shared_label: String,
        /// The press's route's box, `viewer_host::print_route::OFFER` (ADR 8958).
        press_label: String,
    }

    /// The paper one page goes on where the dialogue's tray box is checked — §12.2, Table 147's
    /// `/PickTrayByPDFSize`, as `viewer_host::printing::paper_for_page` chooses it (ADR 2919).
    #[derive(Debug, Clone, Copy)]
    struct QtPagePaper {
        /// Whether there is such a page in a running job; nothing else is meant where not.
        known: bool,
        /// The paper's shorter side, in points.
        short_side: f32,
        /// Its longer side.
        long_side: f32,
        /// Whether the page is wider than tall, so that the paper is turned.
        landscape: bool,
    }

    /// How a job's pages are laid out (`viewer_host::printing::Arrangement`, ADR 9864).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct QtPrintArrangement {
        /// Which of the pages chosen print, by their numbers in the document: 0 all, 1 the odd
        /// ones, 2 the even ones.
        set: u8,
        /// How many pages this program draws on one page of the spool: 1, 2 or 4.
        per_sheet: u8,
        /// How many of the spool's pages the print system puts on one side of the paper.
        on_a_side: usize,
        /// Whether the paper is printed on both sides.
        two_sided: bool,
        /// Whether the last sheet prints first.
        last_first: bool,
    }

    /// Where one page of a job goes (`viewer_host::printing::Place`, ADR 9864).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct QtPrintPlace {
        /// The page, zero-based; 0 where the place is blank.
        page: usize,
        /// Its cell, zero-based; the first starts a new page of the spool.
        index: usize,
        /// Whether this is a page of the spool with nothing on it.
        blank: bool,
    }

    /// What the dialogue settled on, for a job on the press's route (ADR 8958).
    #[derive(Debug, Clone)]
    struct QtPressJob {
        /// The pages in the order they print, one to a page of the spool.
        pages: Vec<QtPrintPlace>,
        /// The printer's resolution, in dots per inch.
        dpi: f32,
        /// How many copies.
        copies: i32,
        /// 0 simplex, 1 long edge, 2 short edge, else the printer's own.
        duplex: i32,
        /// Whether the copies are collated.
        collate: bool,
        /// Whether each page goes on paper of its own size: §12.2's `/PickTrayByPDFSize` box.
        by_page_size: bool,
        /// The width of the paper chosen, in points, where it does not.
        paper_width: f32,
        /// And its height.
        paper_height: f32,
        /// What the dialogue's own tabs set for the print system: each option's name, then its
        /// value.
        options: Vec<String>,
    }

    /// ADR 4337 point 5's decision over a job's losses, asked after the dialogue and before the
    /// first page is drawn (`viewer_host::printing::hold`, ADR 4797).
    #[derive(Debug, Clone)]
    struct QtPrintHold {
        /// 0: draw the job. 1: put the question below, and draw on its first button. 2: draw
        /// nothing; the window has said why, and the job's last word says it again. 3: the pages are
        /// still being read and `reasons` says so; ask again while the loop turns.
        verdict: u8,
        /// The question's window title.
        title: String,
        /// What the job would leave out, by kind and then each mark with its page and object number,
        /// for a dialogue that scrolls it.
        reasons: String,
        /// What the reader set, and what the two answers do — `go_ahead` and `do_not`, the
        /// buttons every question here has.
        choice: String,
    }

    /// Where one page of a sheet is painted, in §8.3.2.3's points from the paper's lower-left
    /// corner.
    ///
    /// The paper's own corner, which is the PDF convention and not Qt's — the C++ side turns it
    /// over once, where it turns points into the printer's dots.
    #[derive(Debug, Clone, Copy)]
    struct QtPrintCell {
        /// The page's lower-left corner across the paper.
        x: f32,
        /// And up it.
        y: f32,
        /// How wide the page is drawn.
        width: f32,
        /// How tall.
        height: f32,
    }

    /// The dialogue of *Make Smaller…*: `viewer_host::smaller::Shown`, with the words of its buttons.
    #[derive(Debug, Clone)]
    struct QtSmaller {
        /// Whether it is up at all; the rest is empty where it is not.
        up: bool,
        /// Its title.
        title: String,
        /// The sentences over the rows.
        about: Vec<String>,
        /// The rows.
        rows: Vec<QtSmallerRow>,
        /// What is said under them.
        says: String,
        /// Whether there is a file to save.
        good: bool,
        /// Whether something is being worked out.
        works: bool,
        /// The button that goes on: to the next step, or to the place.
        go: String,
        /// The row that has the keyboard first, and where the one that had it is gone.
        first: u32,
        /// The one that ends the work.
        stop: String,
        /// The one that puts the dialogue away.
        close: String,
    }

    /// One row of it.
    #[derive(Debug, Clone)]
    struct QtSmallerRow {
        /// Which: `viewer_host::smaller::Id::number`.
        id: u32,
        /// What it is: `viewer_host::smaller::Kind::number`.
        kind: u8,
        /// Whether it is open, chosen or ticked.
        on: bool,
        /// Which several a choice is of.
        of: u8,
        /// How wide each part of the bar is, of a thousand.
        wide: Vec<u16>,
        /// The colour of each, `0xRRGGBB`; for a share its one.
        shades: Vec<u32>,
        /// What stands in a line.
        typed: String,
        /// Its name.
        title: String,
        /// What it comes to.
        value: String,
        /// The sentence under it.
        sentence: String,
        /// Which drawing a page has, for [`Host::smaller_drawing`]; nought for none.
        drawing: u64,
    }

    /// One drawing of a page that is looked at in it: no dots where there is none.
    #[derive(Debug, Clone)]
    struct QtDrawing {
        /// How many dots wide.
        width: u32,
        /// And high.
        height: u32,
        /// Four bytes for each, red, green, blue and how much of it there is.
        dots: Vec<u8>,
    }

    /// The dialogue of settings: `viewer_host::settings_dialogue`'s pages, with the words of its buttons.
    #[derive(Debug, Clone)]
    struct QtSettings {
        /// What it is called.
        title: String,
        /// The button that gives a page back what it had at first, and its tip.
        back: String,
        /// Its tip.
        back_tip: String,
        /// The button that leads to the settings, empty where there is none.
        leads: String,
        /// The page it leads to.
        leads_to: usize,
        /// The button that finds a folder.
        choose: String,
        /// What its chooser is called.
        choose_title: String,
        /// The pages.
        pages: Vec<QtSettingsPage>,
    }

    /// One page of it.
    #[derive(Debug, Clone)]
    struct QtSettingsPage {
        /// Its name.
        title: String,
        /// Its rows.
        rows: Vec<QtSettingsRow>,
    }

    /// One setting.
    #[derive(Debug, Clone)]
    struct QtSettingsRow {
        /// The heading over it, empty where none begins here.
        heading: String,
        /// The heading's sentence.
        heading_sentence: String,
        /// Its name.
        title: String,
        /// The sentence under it.
        sentence: String,
        /// What a screen reader says after its name and value.
        description: String,
        /// 0 one of `words`, 1 a switch, 2 a text, 3 a number, 4 a folder.
        kind: u8,
        /// The words, for a `kind` of 0.
        words: Vec<String>,
        /// Which of them stands.
        chosen: usize,
        /// Whether a switch is on.
        on: bool,
        /// The text.
        text: String,
        /// What an empty text means.
        empty: String,
        /// What it holds, in words.
        value: String,
        /// Why it cannot be changed here, empty where it can.
        fixed: String,
    }

    /// One entry of a command menu: `viewer_host::menu::Entry`, with its chord as `Qt::Key` so
    /// that the window can show it in the platform's own words (`QKeySequence::NativeText`).
    ///
    /// The chord is shown and never installed as a `QAction` shortcut: the key already reaches
    /// the table through `keyPressEvent`, and a shortcut would take it before a placed field that
    /// has the keyboard could (ADR 4140).
    #[derive(Debug, Clone)]
    struct QtCommandEntry {
        /// The entry's index in `viewer_host::menu::ENTRIES`.
        index: usize,
        /// The menu inside this heading's it stands in, or empty for one that stands in the
        /// heading's own.
        within: String,
        /// What that inner menu holds, in one sentence.
        within_tip: String,
        /// Whether a line is drawn above it — above the inner menu, for the first entry of one.
        line: bool,
        /// What it says.
        label: String,
        /// What will happen, in one sentence, or why the entry can do nothing now.
        tip: String,
        /// Whether it can do anything now; one that cannot is shown dimmed.
        enabled: bool,
        /// The chord's key as `Qt::Key`, or 0 for an entry no key states.
        key: u32,
        /// Whether Shift is part of the chord.
        shift: bool,
        /// Whether Control is part of the chord.
        ctrl: bool,
        /// Whether Alt is part of the chord.
        alt: bool,
        /// Whether the entry is a toggle, shown with a check mark.
        checkable: bool,
        /// Whether a toggle is on.
        checked: bool,
    }

    /// One line of *Find a Command…*: `viewer_host::command_search::Line`.
    #[derive(Debug, Clone)]
    struct QtCommandLine {
        /// The entry's index in `viewer_host::menu::ENTRIES`.
        index: usize,
        /// Its name.
        name: String,
        /// The way to it in the menus, or why it can do nothing now.
        beneath: String,
        /// Its key in words, or empty for one that has none.
        key: String,
        /// Whether it can do anything now; one that cannot is shown dimmed.
        enabled: bool,
    }

    /// One of the lines above the page: `viewer_host::message_line::Message` (ADR 11213).
    #[derive(Debug, Clone)]
    struct QtMessage {
        /// Which it is, for `message_hide` and `message_act`.
        number: u64,
        /// What kind of thing it says: 0 to decide, 1 may be wrong, 2 can be done, 3 done.
        kind: u8,
        /// The name of its picture, for `tool_picture`.
        picture: String,
        /// The sentence.
        sentence: String,
        /// What is read aloud when it comes.
        aloud: String,
        /// The names of its buttons.
        acts: Vec<String>,
    }

    /// One thing the program said: `viewer_host::message_line::kept::Notice`.
    #[derive(Debug, Clone)]
    struct QtNotice {
        /// When it was said last, in seconds since 1970.
        at: i64,
        /// How many times on end it was said.
        times: usize,
        /// The document it is about, or empty.
        document: String,
        /// The sentence that stood above the page, or empty.
        sentence: String,
        /// The longer words.
        words: String,
        /// The facts folded beneath them, one a line, or empty.
        details: String,
        /// All of it, for the clipboard.
        whole: String,
        /// Whether it is the one a line's button asked for.
        asked: bool,
    }

    /// One place in the row of buttons or in a task's bar: `viewer_host::tools::Place`.
    #[derive(Debug, Clone)]
    struct QtToolPlace {
        /// What stands there: `Kind` in `cpp/tools.h`.
        kind: u8,
        /// Whether its button has its words beside its picture.
        words: bool,
        /// Its name.
        label: String,
        /// What it is for, in one sentence.
        tip: String,
        /// The command, for a place that is one, and what a menu's button opens.
        entries: Vec<QtCommandEntry>,
    }

    /// The menu of a right click: `viewer_host::context_menu::Offer`.
    #[derive(Debug, Clone)]
    struct QtContextMenu {
        /// What a screen reader calls it.
        name: String,
        /// Its lines and what stands between its groups; empty where no menu opens.
        places: Vec<QtToolPlace>,
        /// What it was opened at with the keyboard, in device pixels of the viewport: one, or none.
        beside: Vec<QtQuad>,
    }

    /// What the buttons and the two fields show at one moment: `viewer_host::tools::Look`.
    #[derive(Debug, Clone)]
    struct QtTools {
        /// Whether they have their large form, the ribbon.
        large: bool,
        /// The open tab of that form, as its place in `ribbon_tabs`.
        tab: usize,
        /// Where its groups are: 0 beneath the tabs, 1 folded away, 2 over the page.
        body: u8,
        /// Which letters it shows: 0 none, 1 the tabs', 2 those of the open tab.
        letters: u8,
        /// The task chosen, as its place in `tasks`.
        task: usize,
        /// Every command with a button in sight, `checked` where it is on or its tool in the hand.
        lit: Vec<QtCommandEntry>,
        /// The tool in the hand where no button in sight is its own: one entry, or none.
        apart: Vec<QtCommandEntry>,
        /// What the pointer over the page says of it: 0 nothing, 1 a cross, 2 an open hand.
        aim: u8,
        /// What the page's field shows.
        page: String,
        /// What stands beside that field.
        of: String,
        /// What the size's field shows.
        size: String,
        /// Which of `sizes` is on, or -1.
        chosen: i32,
    }

    /// One group of a tab: `viewer_host::ribbon::Group`.
    #[derive(Debug, Clone)]
    struct QtGroup {
        /// What stands beneath it.
        name: String,
        /// Whose picture stands for all of it where it is one button.
        pictured: String,
        /// Large pictures with their words beneath.
        large: Vec<QtToolPlace>,
        /// Small pictures with their words beside.
        small: Vec<QtToolPlace>,
        /// What the group's name opens.
        behind: Vec<QtToolPlace>,
        /// All of it, as a menu.
        whole: Vec<QtToolPlace>,
    }

    /// What stays in the line of tabs: `viewer_host::ribbon::Line`.
    #[derive(Debug, Clone)]
    struct QtTabLine {
        /// Whether the tabs are one button.
        one_tab: bool,
        /// Which of the places are there.
        stays: Vec<bool>,
    }

    /// A letter and what it reaches: `viewer_host::ribbon::Reach`.
    #[derive(Debug, Clone)]
    struct QtReach {
        /// The letter, or nothing where this answers a key.
        letter: String,
        /// 0 the command at `index` in the table, 1 the group at `index`, 2 the menu called `menu`.
        kind: u8,
        /// The command or the group.
        index: usize,
        /// The menu.
        menu: String,
    }

    /// What a key was to the ribbon: `viewer_host::ribbon::Step`.
    #[derive(Debug, Clone)]
    struct QtRibbonStep {
        /// Whether the key was the ribbon's.
        taken: bool,
        /// Whether the *File* menu opens.
        file: bool,
        /// The menu that opens: one, or none.
        opens: Vec<QtReach>,
    }

    /// Which pieces of this window's chrome may be shown — `viewer_host::Chrome`, and the window
    /// itself.
    ///
    /// Table 29's `FullScreen` is "[f]ull-screen mode, with no menu bar, window controls, or any
    /// other window visible"; §12.2's `/HideToolbar`, `/HideMenubar` and `/HideWindowUI` are the
    /// same subject in the smaller. Which sentence is in force is decided on the Rust side, shared
    /// with the other two hosts, and what crosses is the answer rather than the reasoning.
    #[derive(Debug, Clone, Copy)]
    struct QtChrome {
        /// Whether the window should be full screen.
        full_screen: bool,
        /// `/HideMenubar`: whether the menu bar may be shown.
        menu_bar: bool,
        /// `/HideToolbar`: whether the tool bars may be shown.
        tool_bar: bool,
        /// `/HideWindowUI`: whether the status bar and the window's own controls may be shown.
        window_ui: bool,
        /// Table 29's "any other window visible": whether the panel may be shown.
        other_windows: bool,
    }

    extern "Rust" {
        /// The colour an outline entry that states `ink` is drawn in on `ground`, both
        /// `0xRRGGBB`; 0 where the window's own colour for text is meant
        /// (`viewer_host::ItemStyle::ink_on`).
        fn outline_ink(ink: u32, ground: u32) -> u32;

        /// A dialogue that is a list, and what stands in it, as `cpp/dialogues.cpp` shows it.
        type AList;

        /// Its title.
        fn title(self: &AList) -> String;
        /// The sentences over the list.
        fn about(self: &AList) -> Vec<String>;
        /// The rows' names.
        fn rows(self: &AList) -> Vec<String>;
        /// Each row's sentence, beside its name.
        fn sentences(self: &AList) -> Vec<String>;
        /// What each row is: 0 one of a list to choose from, 1 a tick, 2 a line for a password, 3 the
        /// tick that shows the passwords, 4 what brings the rest into sight, 5 one of a list that cannot be
        /// chosen any more; 16 more for a row that is out of sight until then, and 32 more for a tick that
        /// is set.
        fn roles(self: &AList) -> Vec<u8>;
        /// What stands in the dialogue now: for each tick 1 where it is set, and the lines for
        /// passwords from the top, with a line's end between them.
        fn typed(self: &mut AList, ticked: &[u8], lines: &str);
        /// What is said of it, under the rows.
        fn says(self: &AList) -> String;
        /// Whether something may be said there, so that room is kept for it.
        fn says_something(self: &AList) -> bool;
        /// Whether the button takes it.
        fn good(self: &AList) -> bool;
        /// What the button says that takes the answer.
        fn go(self: &AList) -> String;
        /// What a second button says; empty where there is none.
        fn other(self: &AList) -> String;
        /// What the chooser for files is called that the second button opens, after which the dialogue comes
        /// again; empty where that button does something else.
        fn files_title(self: &AList) -> String;
        /// The names of the files that chooser shows first, with spaces between them.
        fn files_shown(self: &AList) -> String;
        /// A file was chosen there: told before `answered`.
        fn file(self: &mut AList, path: &str);
        /// The dialogue stands on this row, for `good`.
        fn on(self: &mut AList, row: i32);
        /// It was closed on this row; what stood in it is what `typed` said last. `other` where the second
        /// button closed it.
        fn answered(self: &mut AList, row: i32, other: bool);

        /// The window of a program started without a document, as `cpp/start.cpp` shows it (ADR 11405).
        type Starting;

        /// The words of that window that never change: its title, *Open…*, what stands beneath it, what
        /// stands over the last documents, and its three other buttons.
        fn start_words() -> Vec<String>;
        /// The sentence beneath *Open…*, or nothing.
        fn says(self: &Starting) -> String;
        /// The last documents, two lines for each: its name and what is said of it.
        fn rows(self: &Starting) -> Vec<String>;
        /// Whether the document in `row` is not where it was.
        fn gone(self: &Starting, row: usize) -> bool;
        /// The small picture of a document's first page, without pixels where there is none.
        fn picture(self: &Starting, row: usize) -> QtPage;
        /// The room such a picture has, wide and high.
        fn picture_extent(self: &Starting) -> [u32; 2];
        /// Whether the window before this one had documents that can be opened again.
        fn has_a_last_time(self: &Starting) -> bool;
        /// Whether there is a list to be shown, whatever is searched in it.
        fn shows_a_list(self: &Starting) -> bool;
        /// Whether there is a list, shown or not.
        fn has_a_list(self: &mut Starting) -> bool;
        /// Whether a line to search in stands over the list.
        fn is_long(self: &Starting) -> bool;
        /// What was typed in that line.
        fn search(self: &mut Starting, typed: &str);
        /// What is searched.
        fn searched(self: &Starting) -> String;
        /// Whether the person may end the remembering here.
        fn may_stop_remembering(self: &Starting) -> bool;
        /// No more files are to be remembered: the sentence that says so.
        fn do_not_remember(self: &mut Starting) -> String;
        /// What the dialogue that looks for the document in `row` is called, and its folder.
        fn sought(self: &Starting, row: usize) -> Vec<String>;
        /// The document in `row` was chosen; whether it is there to be opened.
        fn choose(self: &mut Starting, row: usize) -> bool;
        /// The file at `path` was chosen in the system's dialogue.
        fn open(self: &mut Starting, path: &str);
        /// These addresses were dropped, one a line: the sentence that refuses them, or nothing.
        fn dropped(self: &mut Starting, named: &str) -> String;
        /// What was open last time was chosen.
        fn open_last_time(self: &mut Starting);
        /// The document in `row` is to be forgotten: the sentence that says so.
        fn forget(self: &mut Starting, row: usize) -> String;
        /// All of them are: the sentence that says so.
        fn forget_all(self: &mut Starting) -> String;
        /// The places the last of those two took out of the list.
        fn take_forgotten(self: &mut Starting) -> Vec<String>;
        /// The tiles, three words for each: its name, the sentence under it and the title of the chooser for
        /// its file (ADR 11657).
        fn tiles(self: &Starting) -> Vec<String>;
        /// The large picture of the tile `row`, as `Host::tool_picture` states one.
        fn tile_picture(self: &Starting, row: usize, right_to_left: bool) -> Vec<f32>;
        /// The tile `row` begins with the file at `path`. Whether the window is done.
        fn takes_up(self: &mut Starting, row: usize, path: &str) -> bool;
        /// Files were dropped on the tile `row`, one a line. Whether the window is done, or `refusal` says
        /// why not.
        fn dropped_on(self: &mut Starting, row: usize, named: &str) -> bool;
        /// What `dropped_on` refused, or nothing.
        fn refusal(self: &Starting) -> String;
        /// What the errand shows: 0 no dialogue, 1 a list, 2 the one that is rows.
        fn stage(self: &Starting) -> u8;
        /// Another number is another dialogue.
        fn stage_number(self: &Starting) -> u64;
        /// The sentence of the errand and the words under it.
        fn errand_says(self: &Starting) -> [String; 2];
        /// The buttons beneath that: what stops it, or what can be done with the file.
        fn errand_acts(self: &Starting) -> Vec<String>;
        /// One of them was pressed: 0 for nothing more, 1 where the window is done, 2 where `next` asks.
        fn errand_act(self: &mut Starting, act: usize) -> u8;
        /// The list of what is next.
        fn next(self: &Starting) -> Box<AList>;
        /// It was answered. Whether the window is done.
        fn next_chosen(self: &mut Starting, list: Box<AList>) -> bool;
        /// In how many milliseconds to look again; −1 where nothing is waited for.
        fn errand_interval(self: &Starting) -> i32;
        /// Looks for what has come.
        fn errand_look(self: &mut Starting);
        /// The list of stage 1.
        fn errand_list(self: &Starting) -> Box<AList>;
        /// It was closed: `answered` where it was not dismissed.
        fn errand_answered(self: &mut Starting, list: Box<AList>, answered: bool);
        /// The dialogue of stage 2.
        fn smaller(self: &Starting) -> QtSmaller;
        /// A person pressed its row `id`, or set it.
        fn smaller_pressed(self: &mut Starting, id: u32);
        /// `typed` stands in its row `id`.
        fn smaller_typed(self: &mut Starting, id: u32, typed: &str);
        /// The key or the pointer is held down on its row `id`, or let go of.
        fn smaller_held(self: &mut Starting, id: u32, down: bool);
        /// The page that is looked at in it, as it is now where `original`, and as it will be.
        fn smaller_drawing(self: &Starting, original: bool) -> QtDrawing;
        /// The person wants out of what it shows; whether there was a way back in it.
        fn smaller_goes_back(self: &mut Starting) -> bool;
        /// The button that goes on was pressed; whether the place for the file is to be asked for.
        fn smaller_goes_on(self: &mut Starting) -> bool;
        /// What a press in it put on the clipboard, once; empty where it put nothing there.
        fn smaller_copied(self: &mut Starting) -> String;
        /// What it works out is not wanted.
        fn smaller_stopped(self: &mut Starting);
        /// It was closed.
        fn smaller_closed(self: &mut Starting);
        /// The title of the chooser for the place, and the file it starts on.
        fn asks_where(self: &Starting) -> [String; 2];
        /// The place was chosen.
        fn save(self: &mut Starting, path: &str);

        /// One document, one viewer, and everything a window needs to draw it.
        type Host;

        /// The viewport changed size, in device pixels, at `scale` device pixels per logical one.
        fn resized(self: &mut Host, width: u32, height: u32, scale: f32);
        /// A key was pressed, as `Qt::Key`, with the three modifiers the table reads beside it.
        ///
        /// Shift crosses because §12.5.1's tab key needs a direction; Qt also reports Shift and
        /// Tab together as `Qt::Key_Backtab`, which this side folds back in. Control crosses
        /// because a Control this program does not bind has to mean *nothing* rather than the
        /// unmodified row, which a window discarding it before asking cannot do (ADR 1192), and Alt
        /// for the same reason.
        fn key(self: &mut Host, code: u32, shift: bool, ctrl: bool, alt: bool);
        /// A key was pressed, as [`Host::key`], with where on the keyboard it was: `place` 1 an XKB
        /// keycode (`QKeyEvent::nativeScanCode` under X11 and Wayland), 2 a Windows virtual-key
        /// code (`QKeyEvent::nativeVirtualKey`), 0 neither. The place is read only where Qt
        /// reported a letter of another script, which the table's Latin letters state nothing
        /// for (review 2392-Q10, ADR 4139).
        fn key_at(
            self: &mut Host,
            code: u32,
            shift: bool,
            ctrl: bool,
            alt: bool,
            place: u8,
            position: u32,
        );
        /// The pointer moved or a button changed: 0 moved, 1 pressed, 2 dragged, 3 released.
        fn pointer(self: &mut Host, x: f32, y: f32, action: u8);
        /// The same over the control placed at `index`, and whether the point is `within` it, which a
        /// release need not be.
        fn pointer_on_control(
            self: &mut Host,
            index: usize,
            x: f32,
            y: f32,
            action: u8,
            within: bool,
        );
        /// What the keyboard holds, read by the window before each pointer message it sends: a
        /// script reads Shift and Control at the event the pointer raises (ADR 1771), and whether
        /// an arrow key is making a choice control's selection, which the window says around the
        /// selection alone (ADR 1786).
        fn keys(self: &mut Host, shift: bool, control: bool, arrows: bool);
        /// The wheel turned away from the person by `(dx, dy)`: in logical pixels where `pixels`,
        /// otherwise in notches, which the host carries until they complete one (ADR 2274).
        fn scrolled(self: &mut Host, dx: f32, dy: f32, pixels: bool);
        /// Control and the wheel: `amount` turned away from the person, in notches or — where
        /// `pixels` — in device pixels, about the pointer at `(x, y)` in device pixels.
        fn wheel_zoom(self: &mut Host, amount: f32, pixels: bool, x: f32, y: f32);
        /// A row of panel `tree` was activated. The number is a place in `viewer_host::Tab::ALL`.
        fn activate_row(self: &mut Host, tree: u8, index: usize);
        /// What a person typed into the line that row `index` of panel `tree` became.
        fn say_row(self: &mut Host, tree: u8, index: usize, words: &str);
        /// §8.11.4.3's switch on row `index` of panel `tree` was moved.
        fn toggle_row(self: &mut Host, tree: u8, index: usize, on: bool);
        /// §12.3.4: a page was pressed in the list of them, with these keys held.
        fn page_pressed(self: &mut Host, index: usize, shift: bool, ctrl: bool);
        /// The second of two presses at once: whether the grid gives its place to that page.
        fn page_pressed_twice(self: &mut Host, index: usize, shift: bool, ctrl: bool) -> bool;
        /// Whether the list of pages stands in the document's place, as its grid.
        fn grid_is_open(self: &Host) -> bool;
        /// The longer side of a page where the list stands now, in logical pixels.
        fn pages_side(self: &Host) -> i32;
        /// The least and the most of it that the grid's slider has.
        fn grid_sizes(self: &Host) -> Vec<i32>;
        /// What the slider is called.
        fn grid_size_called(self: &Host) -> String;
        /// The edge of the side panel was pressed twice: the list has the document's place.
        fn grid_opens(self: &mut Host);
        /// The slider was moved.
        fn grid_size(self: &mut Host, side: f32);
        /// One step larger or smaller, where the grid is open: whether it is.
        fn grid_step(self: &mut Host, larger: bool) -> bool;
        /// The pages from `first` to the one before `behind` are in sight, on a screen of `scale` pixels to a
        /// logical one: those of which there is another picture.
        fn pages_look(self: &mut Host, first: usize, behind: usize, scale: f32) -> Vec<usize>;
        /// Whether to look again after a while.
        fn pages_want_a_look(self: &Host) -> bool;
        /// The button came up; `dragged` where it had moved away meanwhile.
        fn page_released(self: &mut Host, dragged: bool);
        /// The chosen pages are dragged, and would stand beside page `index`, `behind` it or before it; nowhere
        /// where that is less than nought. How many they are.
        fn pages_dragged(self: &mut Host, index: i32, behind: bool) -> usize;
        /// How far the list scrolls on with pages held at `y` of its `height`, in logical pixels.
        fn pages_scroll(self: &Host, y: f32, height: f32) -> i32;
        /// The pages that are cut, which are drawn paler.
        fn pages_cut(self: &Host) -> Vec<usize>;
        /// A rectangle touches these pages now, and is finished where it `ends`.
        fn pages_round(self: &mut Host, pages: &[usize], shift: bool, ctrl: bool, ends: bool);
        /// A key was pressed in the list: `0` it is not the list's, `1` it was, `2` it was and the keyboard
        /// goes back to the page.
        fn page_key(
            self: &mut Host,
            code: u32,
            shift: bool,
            ctrl: bool,
            alt: bool,
            across: usize,
            down: usize,
        ) -> u8;
        /// The list of pages came on the screen, or went from it.
        fn pages_seen(self: &mut Host, seen: bool);
        /// The chosen pages, from the first to the last.
        fn pages_chosen(self: &Host) -> Vec<usize>;
        /// The page the keyboard is on in the list, or -1.
        fn page_at(self: &Host) -> i32;
        /// How many pages are chosen, in words, or nothing.
        fn pages_say(self: &Host) -> String;
        /// The list is about to be filled: whether its pages are another document's than before.
        fn pages_are_another_s(self: &mut Host) -> bool;
        /// A control's value was typed into.
        fn set_control(self: &mut Host, index: usize, value: &str);
        /// Which of the panels is the list of all comments (ADR 11378).
        fn comments_panel(self: &Host) -> u8;
        /// The words round it: the search's hint, the pin and its tip, the switch for the page and its.
        fn comments_words(self: &Host) -> Vec<String>;
        /// It is seen: brought up to the document. Whether anything it shows changed.
        fn comments_look(self: &mut Host) -> bool;
        /// Whether to look again in a tenth of a second.
        fn comments_want_a_look(self: &Host) -> bool;
        /// Whether the list was put up for a step from comment to comment, which leaves the keyboard alone.
        fn comments_are_stepping(self: &Host) -> bool;
        /// It is no longer seen.
        fn comments_leave(self: &mut Host);
        /// The list as it stands; `whole`, for a list that begins again.
        fn comments(self: &mut Host, whole: bool, typing: bool) -> QtComments;
        /// The row at `at`.
        fn comment_row(self: &Host, at: usize) -> QtCommentRow;
        /// These rows are chosen.
        fn comments_choose(self: &mut Host, rows: &[u32]);
        /// The keyboard goes `by` comments on. The row it is then on, or -1.
        fn comments_step(self: &mut Host, by: i32, extends: bool) -> i32;
        /// This is typed over the list.
        fn comments_seek(self: &mut Host, text: &str);
        /// The switch that holds the list still.
        fn comments_pin(self: &mut Host, on: bool);
        /// The switch that draws pale on the page what the search leaves out.
        fn comments_pale(self: &mut Host, on: bool);
        /// The act of this number.
        fn comments_act(self: &mut Host, which: u8);
        /// Enter on a row.
        fn comments_open(self: &mut Host);
        /// Which of the panels is the list of every find (ADR 11481).
        fn finds_panel(self: &Host) -> u8;
        /// The names of the two switches and of the way to the list, each before its tip.
        fn finds_words(self: &Host) -> Vec<String>;
        /// Whether there is something in the bar, or something found is still to be let go.
        fn finds_asked(self: &Host) -> bool;
        /// Brought up to the document and to the words in the bar. Whether anything shown changed.
        fn finds_look(self: &mut Host) -> bool;
        /// Whether to look again in a tenth of a second.
        fn finds_want_a_look(self: &Host) -> bool;
        /// What stands beside the words in the bar.
        fn finds_beside(self: &Host) -> String;
        /// The list as it stands; `whole`, for a list that begins again.
        fn finds(self: &mut Host, whole: bool) -> QtFinds;
        /// The row at `at`.
        fn find_row(self: &Host, at: usize) -> QtFindRow;
        /// The page goes to the find in this row.
        fn finds_choose(self: &mut Host, at: usize);
        /// The keyboard goes `by` finds on. The row it is then on, or -1.
        fn finds_step(self: &mut Host, by: i32) -> i32;
        /// The row the keyboard comes into the list at, or -1.
        fn finds_entrance(self: &Host) -> i32;
        /// The two switches beside the words.
        fn finds_match(self: &mut Host, whole_words: bool, same_capitals: bool);
        /// The panel with the list is asked for.
        fn finds_show(self: &mut Host);
        /// A comment's window was pressed: its box comes in its place (ADR 11354).
        fn open_note(self: &mut Host, number: u32, generation: u16);
        /// The box of a note as it is now. Asked when `QtUpdate::note_box` says so.
        fn note_box(self: &mut Host) -> QtNoteBox;
        /// Where a box of this size stands, in device pixels.
        fn note_box_place(self: &Host, wide: f32, tall: f32) -> QtSpot;
        /// The box's field says this now.
        fn note_box_typed(self: &mut Host, text: &str);
        /// The box's button of this number was pressed.
        fn note_box_press(self: &mut Host, which: u8);
        /// Escape in the box.
        fn note_box_leave(self: &mut Host);
        /// The strip beside the page as it is now, for a light window or a `dark` one (ADR 11427).
        fn strip(self: &Host, dark: bool) -> QtStrip;
        /// What of the strip is new and is to be said to a person who does not see it, once.
        fn strip_news(self: &mut Host) -> String;
        /// What the signature layer draws over the page.
        fn over_the_page(self: &Host) -> QtOver;
        /// The plate of this place in the strip was pressed.
        fn press_a_plate(self: &mut Host, index: usize);
        /// The commands of the bar at the marked words, by their index in the command table (ADR 11355).
        fn marked_bar(self: &Host) -> Vec<usize>;
        /// What a screen reader calls the bar.
        fn marked_bar_name(self: &Host) -> String;
        /// Where a bar of this size stands, in device pixels, or nowhere.
        fn marked_bar_place(self: &mut Host, wide: f32, tall: f32) -> QtSpot;
        /// The command at `index` as a menu shows it now.
        fn command_at(self: &Host, index: usize) -> Vec<QtCommandEntry>;
        /// §12.7.4.3's commit: a person finished with a line edit — Enter, or the keyboard gone
        /// elsewhere — which is `QLineEdit::editingFinished` (ADR 1592). `enter` is whether
        /// `returnPressed` came first, so that Enter is the commit (ADR 2755).
        fn commit_control(self: &mut Host, index: usize, enter: bool);
        /// Escape in a line edit: what was typed into its field is abandoned (ADR 2756).
        fn cancel_control(self: &mut Host, index: usize);
        /// A person asked for a combo box's drop-down list, which `showPopup` does not display
        /// until `QtUpdate::list_opens` names the control: XFA 3.3 page 392's `preOpen` runs
        /// first (ADR 2791).
        fn opening_list(self: &mut Host, index: usize);
        /// The list `QtUpdate::list_opens` granted is displayed: page 392's `postOpen`.
        fn opened_list(self: &mut Host, index: usize);
        /// §12.7.5.4: which of Table 234's `/Opt` entries are selected now, by index.
        ///
        /// Separate from `set_control` for the reason Table 233 bit 22 gives: "more than one of
        /// the field's option items may be selected simultaneously", so what a `QListWidget` has
        /// to say is a *set* and a string cannot carry one. Indices rather than labels because
        /// two of `/Opt`'s entries may carry the same label and only the position says
        /// which was clicked (ADR 0248).
        fn choose_control(self: &mut Host, index: usize, chosen: &[u32]);
        /// §12.7.5.2.3's check box or §12.7.5.2.4's radio button was clicked.
        ///
        /// Separate from `set_control` because the *value* is a name the file invented and only
        /// the Rust side has it: §12.7.5.2.3 makes `/V` select among Table 170's appearance
        /// states by name, so a C++ side that sent "on" would be inventing one.
        fn toggle_control(self: &mut Host, index: usize, on: bool);
        /// Which placed control §12.5.1's focus is on, as its index, or -1 where it is on none.
        ///
        /// Asked after a Tab so that the keyboard follows the walk: into the control, or to the
        /// page, where Space and Enter press a push-button the page draws (ADR 1357).
        fn focused_control(self: &Host) -> i32;
        /// Which placed control an assistive technology's click on §12.7.5.3's text field or
        /// §12.7.5.4's choice aimed the keyboard at, or -1; asked after each drain (ADR 1566).
        fn aimed_control(self: &mut Host) -> i32;
        /// §7.6.4.1: a person typed a password, or dismissed the prompt with an empty one.
        ///
        /// **An empty string is a decline and not the default user password**, which the reader
        /// has already tried by the time `QtUpdate::password` was set — so a dialogue closed with
        /// Cancel, with Escape or with the close button sends this with nothing in it, and the
        /// person is told why the document is not on the screen (`viewer_host::password`).
        fn supply_password(self: &mut Host, password: &str);
        /// §7.6.4.1: what to put above the entry, including which attempt this is.
        ///
        /// A function rather than a string built in C++ for `notices`' reason: the words are
        /// `viewer_host::password`'s so that three hosts ask the same question, and only Rust has
        /// them. Asked once, when `QtUpdate::password` says so.
        fn password_prompt(self: &Host) -> String;
        /// `CLAUDE.md`'s *ask* level: what the document wants, which may be long and scrolls.
        ///
        /// A function rather than a string built in C++ for `password_prompt`'s reason: the words
        /// are `viewer_host::restriction`'s so that three windows put one question, and only Rust
        /// has them. Asked once, when `QtUpdate::question` says so.
        fn question_prompt(self: &Host) -> String;
        /// What this reader set and what the two answers do, which stand under it.
        fn question_choice(self: &Host) -> String;
        /// What that dialogue's window is called: `viewer_host::Subject`'s title for what the
        /// question is about, so that a form's question is not titled as a restriction.
        fn question_title(self: &Host) -> String;
        /// What the two buttons of that dialogue say.
        ///
        /// From Rust rather than from `QDialogButtonBox`'s standard Ok and Cancel, for
        /// `password_prompt`'s reason: the words are `viewer_host::restriction`'s so that three
        /// windows offer one pair, and the sentence a person is shown afterwards quotes them.
        fn go_ahead(self: &Host) -> String;
        /// The other of the two, which is also what a dialogue closed without an answer sends.
        fn do_not(self: &Host) -> String;
        /// A third button, which does something in place of it; empty for a question that has none.
        fn instead(self: &Host) -> String;
        /// That button was pressed.
        fn answer_question_instead(self: &mut Host);
        /// What the person answered — `true` to let the operation go ahead this once.
        ///
        /// **A dialogue closed without an answer sends `false`**, which is what a closed dialogue
        /// means everywhere else in this program: going ahead on a question nobody answered would
        /// be the *off* level under another name (`viewer_host::restriction`).
        fn answer_question(self: &mut Host, proceed: bool);
        /// A script's question's dialogue title, naming the document that asks (ADR 1628).
        fn script_question_title(self: &Host) -> String;
        /// The script's message, or its question.
        fn script_question_text(self: &Host) -> String;
        /// The line under it: an alert's icon as a word, or a response's label.
        fn script_question_detail(self: &Host) -> String;
        /// The dialogue's buttons, the affirming one last.
        fn script_question_buttons(self: &Host) -> Vec<String>;
        /// Whether an entry stands under the text, what it starts with, and whether it hides.
        fn script_question_entry(self: &Host) -> QtScriptEntry;
        /// What the person answered: the index of the button pressed, or a negative number for a
        /// dialogue closed without one, and the entry's text.
        fn answer_script_question(self: &mut Host, button: i32, typed: &str);
        /// How long the script's dialogue waits before asking `poll_script_question`, in ms.
        fn script_question_wait(self: &Host) -> u32;
        /// Sends a tick of no time and answers how long until the next look at the script's
        /// question, in milliseconds; nought is a question withdrawn, its dialogue to close
        /// (ADRs 1643, 11124).
        fn poll_script_question(self: &mut Host) -> u32;
        /// The dialogue of *Make Smaller…* as it is now (ADR 11587).
        fn smaller(self: &Host) -> QtSmaller;
        /// A person pressed its row `id`, or set it.
        fn smaller_pressed(self: &mut Host, id: u32);
        /// `typed` stands in its row `id`.
        fn smaller_typed(self: &mut Host, id: u32, typed: &str);
        /// The key or the pointer is held down on its row `id`, or let go of.
        fn smaller_held(self: &mut Host, id: u32, down: bool);
        /// The page that is looked at in it, as it is now or as it will be.
        fn smaller_drawing(self: &Host, original: bool) -> QtDrawing;
        /// The person wants out of what it shows; whether there was a way back in it, and it stays.
        fn smaller_goes_back(self: &mut Host) -> bool;
        /// What it works out is not wanted.
        fn smaller_stopped(self: &mut Host);
        /// It was closed.
        fn smaller_closed(self: &mut Host);
        /// The file that is chosen is to be saved: the place is asked for next.
        fn smaller_goes_on(self: &mut Host);
        /// The dialogue of settings as it stands now: the document's in front, or every document's
        /// (ADR 11346).
        fn settings_dialogue(self: &mut Host, document: bool) -> QtSettings;
        /// The dialogue goes up over the document in front.
        fn settings_go_up(self: &mut Host, document: bool);
        /// The person chose the word at `at`, moved the switch to `at`, or wrote `text`, in a row of
        /// the dialogue: why it was not taken, or nothing.
        fn setting_done(
            self: &mut Host,
            document: bool,
            page: usize,
            row: usize,
            at: usize,
            text: &str,
        ) -> String;
        /// The page at `page` is to be as it was before anybody changed it.
        fn settings_as_delivered(self: &mut Host, document: bool, page: usize);
        /// The folder in which another window's changes appear, empty for a window that keeps none.
        fn settings_folder(self: &Host) -> String;
        /// Something in that folder changed.
        fn settings_folder_changed(self: &mut Host);
        /// A sentence of the dialogue's goes to the window's line.
        fn settings_say(self: &mut Host, said: &str);
        /// The headings of the window's command menus, `viewer_host::menu::Heading::shown`'s titles,
        /// with Qt's `&` before the letter that opens each with Alt.
        ///
        /// Titles only: a menu needs its title to be on the
        /// bar, and its entries are built when it opens, so that a toggle shows the state it is in
        /// then (ADR 4140).
        fn command_headings(self: &Host) -> Vec<String>;
        /// The entries under the heading at `heading`, each with its index in
        /// `viewer_host::menu::ENTRIES`, which is what `choose_command` takes.
        fn command_menu(self: &Host, heading: usize) -> Vec<QtCommandEntry>;
        /// A person chose the entry at `entry` in `viewer_host::menu::ENTRIES`.
        fn choose_command(self: &mut Host, entry: usize);
        /// The menu of what is under the point, in device pixels of the viewport.
        fn menu_at(self: &mut Host, x: f32, y: f32) -> QtContextMenu;
        /// The menu of what the keyboard is on.
        fn menu_by_key(self: &mut Host) -> QtContextMenu;
        /// The menu of the tab at `index` in the strip of documents.
        fn menu_of_tab(self: &mut Host, index: usize) -> QtContextMenu;
        /// A person chose the entry at `entry` in that menu. Answers the words the find bar opens
        /// with, or nothing where it does not.
        fn choose_in_the_menu(self: &mut Host, entry: usize) -> String;
        /// What *Find a Command…* lists for what was typed, the likeliest first.
        fn command_lines(self: &Host, typed: &str) -> Vec<QtCommandLine>;
        /// A person chose the entry at `entry` in that list.
        fn choose_found_command(self: &mut Host, entry: usize);
        /// What stands in that list's empty field.
        fn command_prompt() -> String;
        /// `viewer_host::tools::NO_PAGE_FIELD`.
        fn no_page_field() -> String;
        /// What that list says where nothing was found.
        fn command_not_found(typed: &str) -> String;
        /// What stands in the row of buttons, from left to right.
        fn tool_row(self: &Host) -> Vec<QtToolPlace>;
        /// What stands in the bar of the task chosen, or `behind` its *more*.
        fn tool_bar(self: &Host, behind: bool) -> Vec<QtToolPlace>;
        /// Which places of the row, or of the bar, stay in sight in `room` pixels, where each is
        /// as wide as `widths` says and the button *more* is `more` wide.
        fn tools_fit(self: &Host, row: bool, widths: &[i32], room: i32, more: i32) -> Vec<bool>;
        /// What the buttons and the two fields show now.
        fn tools_look(self: &Host) -> QtTools;
        /// The tasks to choose from, each followed by what choosing it does.
        fn tasks(self: &Host) -> Vec<String>;
        /// A person chose a task, by its place in `tasks`.
        fn choose_task(self: &mut Host, task: usize);
        /// The sizes the size's field offers.
        fn sizes(self: &Host) -> Vec<String>;
        /// A person typed a page: empty where it was turned to, or why there is none.
        fn type_page(self: &mut Host, typed: &str) -> String;
        /// A person typed or chose a size, answered as `type_page` is.
        fn type_size(self: &mut Host, typed: &str) -> String;
        /// A double click on a tool's button: it stays in the hand after each use.
        fn keep_the_tool(self: &mut Host, entry: usize);
        /// The tool in the hand is put down.
        fn put_the_tool_down(self: &mut Host);
        /// The picture of the command called `label`, as steps and coordinates in a square of
        /// twenty, or of thirty-two where it is `large`, the part that is red after a step of 4;
        /// empty where it stands with its words.
        fn tool_picture(self: &Host, label: &str, large: bool, right_to_left: bool) -> Vec<f32>;
        /// What stands in the line of tabs of the tools' large form.
        fn ribbon_line(self: &Host) -> Vec<QtToolPlace>;
        /// The tabs, each followed by what it is for.
        fn ribbon_tabs(self: &Host) -> Vec<String>;
        /// The groups of the tab at `tab` in `ribbon_tabs`.
        fn ribbon_groups(self: &Host, tab: usize) -> Vec<QtGroup>;
        /// What *File* opens, with the commands of `ribbon_line` there is no room for, by their
        /// places in it.
        fn ribbon_file(self: &Host, lost: &[usize]) -> Vec<QtToolPlace>;
        /// What stays of `ribbon_line` in `room` pixels.
        fn ribbon_fit_line(self: &Host, widths: &[i32], one_tab: i32, room: i32) -> QtTabLine;
        /// The shape of each group in `room` pixels, where it is as wide as `widths` says, three
        /// for each: 0 large, 1 small, 2 one button, 3 behind *more*.
        fn ribbon_fit(self: &Host, widths: &[i32], room: i32, more: i32) -> Vec<u8>;
        /// A tab was pressed, or reached with the arrows.
        fn press_tab(self: &mut Host, tab: usize);
        fn reach_tab(self: &mut Host, tab: usize);
        /// The letters of *File* and of the tabs, one after another.
        fn ribbon_tab_letters(self: &Host) -> Vec<String>;
        /// What the menu called `label` holds, one of those that stand in a bar or a group.
        fn menu_inside(self: &Host, label: &str) -> Vec<QtCommandEntry>;
        /// The letters of what is in the open tab.
        fn ribbon_letters(self: &Host) -> Vec<QtReach>;
        /// A key before anything else in the window has it. `press`: 0 Alt, 1 Alt let go, 2
        /// Escape, 3 another key, whose `Qt::Key` and place are those of `key_at`, 4 one held with
        /// Control.
        fn ribbon_key(
            self: &mut Host,
            press: u8,
            code: u32,
            alt: bool,
            place: u8,
            position: u32,
        ) -> QtRibbonStep;
        /// A key was let go, or the window lost the keyboard: what a key does while it is held ends.
        fn let_go(self: &mut Host);
        /// Ctrl+F1 folds the groups away and brings them back.
        fn ribbon_fold(self: &mut Host) -> bool;
        /// Something else was pressed: letters, and groups over the page, are put away.
        fn put_the_ribbon_away(self: &mut Host);
        /// The words beneath a large picture, on one line or two.
        fn in_two_lines(label: &str) -> String;
        /// Every control the window has just placed, with the minimum its style gives it.
        ///
        /// Sent once per placement rather than once per control: the answer is the *worst* ratio
        /// over the page, so a call per widget would cross the bridge seventy-six times on
        /// `160F-2019.pdf` to compute one number.
        fn measured(self: &mut Host, controls: &[QtMeasure]);

        /// The job `QtUpdate::print_dialogue` announced, with everything a dialogue opens on.
        ///
        /// `pages` of zero is no job, which is what a window gets if it asks at any other moment.
        fn print_job(self: &Host) -> QtPrintJob;
        /// The strips along the sheet's edges the printer cannot mark, in points, zero for a file:
        /// `QPageLayout::minimumMargins`. `turned` where the sheet is landscape and those are the
        /// upright paper's, which is what Qt answers for CUPS and for macOS (ADR 10711). Asked
        /// before `print_paper`, and again wherever a page's own paper is laid in.
        fn print_margins(
            self: &mut Host,
            top: f32,
            bottom: f32,
            left: f32,
            right: f32,
            turned: bool,
        );
        /// The paper and the arrangement a person chose, as `Printing::Paper`.
        ///
        /// `scaling` is 0 actual size, 1 shrink to fit, 2 fit to page; `per_sheet` is 1, 2 or 4.
        /// What crosses back is nothing: the sheet §12.5.6.22 places a watermark against is
        /// computed here, from the same numbers `print_cells` answers with, so the two cannot
        /// disagree about where the page sits (ADR 1204).
        fn print_paper(
            self: &mut Host,
            paper_width: f32,
            paper_height: f32,
            dpi: f32,
            scaling: u8,
            per_sheet: u8,
        );
        /// One page's own paper, where the tray box is checked: zero-based, `dpi` the printer's.
        ///
        /// Asked before the page is drawn, and it states that page's sheet to the core where it
        /// changed, so the page that follows is drawn against it (ADR 2919).
        fn print_page_paper(self: &mut Host, page: usize, dpi: f32) -> QtPagePaper;
        /// Says where the printer cannot mark all of page `page` on a paper of its own size, once
        /// that paper is laid in and `print_margins` has said what the printer cannot mark.
        fn print_page_on_its_paper(self: &mut Host, page: usize);
        /// Where page `page` (zero-based) is painted as the `index`th of its sheet, on the paper
        /// `print_paper` was given and placed by that page's own print extent; asked before the
        /// page is drawn, it states the page's sheet to the core where it changed (ADR 5559).
        /// `width` zero is a page with no extent.
        fn print_page_cell(self: &mut Host, page: usize, index: usize) -> QtPrintCell;
        /// Where each page of one sheet is painted, for the arrangement `print_paper` was given.
        fn print_cells(
            self: &Host,
            paper_width: f32,
            paper_height: f32,
            scaling: u8,
            per_sheet: u8,
        ) -> Vec<QtPrintCell>;
        /// ADR 4337 point 5 over the `pages` the job prints (zero-based, in any order): the losses counted and the
        /// reader's `--print-losses=` applied, before a page is drawn (ADR 4797).
        fn print_hold(self: &mut Host, pages: Vec<usize>) -> QtPrintHold;
        /// Ends a job `print_hold` still answers 3 for, on the reader's cancel.
        fn print_stop_uncounted(self: &mut Host);
        /// The person's answer to [`QtPrintHold`]'s question: `false` makes the job's last word
        /// the marks it would have left out.
        fn print_answered(self: &mut Host, proceed: bool);
        /// Starts drawing one page of the job on the processor, on a thread of its own so that
        /// the window's loop keeps turning while it draws (review 2392-Q04, ADR 4127).
        fn print_page_start(self: &mut Host, page: usize);
        /// Waits at most `millis` for that page, and says how large its raster is once drawn.
        ///
        /// Empty while it is still drawing. Width then height in samples once its draw is over,
        /// both zero where the page is not this document's to print, its marks will not go onto
        /// a raster at the job's resolution, or the reader stopped it — which is said, ends the
        /// job, and is the reason its last word gives (trap 5, ADRs 4127, 9684).
        fn print_page_wait(self: &mut Host, millis: u32) -> Vec<u32>;
        /// Ends the job at the page last begun, stopping its draw: the reader's cancel (ADR 4127).
        fn print_stop(self: &mut Host);
        /// The print system did not take page `page`, zero-based: the job ends there (ADR 9684).
        fn print_not_taken(self: &mut Host, page: usize);
        /// The job is written to `file` rather than sent to a printer, which its last word says, and
        /// says of the pages that are not in it: `set` as [`QtPrintArrangement`]'s, and whether the
        /// dialogue's "Pages" field `listed` some (ADR 9864).
        fn print_to_file(self: &mut Host, file: &str, set: u8, listed: bool);
        /// How many pages of a job cut short the print system keeps, because it took no job back.
        fn print_kept(self: &mut Host, pages: usize);
        /// The chosen `pages`, zero-based and in the document's order, as the spool of a job laid
        /// out by `arrangement` holds them (ADR 9864).
        fn print_order(
            self: &Host,
            pages: &[usize],
            arrangement: QtPrintArrangement,
        ) -> Vec<QtPrintPlace>;
        /// That page's pixels, row-major RGBA8 with no padding, as `QtFrame`'s are.
        fn print_page_pixels(self: &Host) -> &[u8];
        /// The end of the operation — §8.11.4.5's revert — and, where a page was begun, the job's
        /// last word: that it was sent, or why it was not. Harmless where none is running.
        fn print_finish(self: &mut Host);
        /// The press's route, where the dialogue's box was left checked: `queue` asked what it
        /// takes, and `job` sent that way where it takes PDF in colour and the route carries what
        /// the dialogue chose. `false` where it was not, the reason said (ADR 8958).
        fn print_press_start(self: &mut Host, queue: &str, job: &QtPressJob) -> bool;
        /// Waits at most `millis` for the press's job: the page now drawing, zero-based, `i64::MAX`
        /// while nothing changed, or `-1` once the job is over and said.
        fn print_press_wait(self: &mut Host, millis: u32) -> i64;
        /// The reader's cancel on the press's route: nothing is sent, or, where the printer is
        /// taking the job already, it is cancelled there (ADR 9681).
        fn print_press_stop(self: &mut Host);

        /// What has changed since this was last called, which also clears it.
        fn take_update(self: &mut Host) -> QtUpdate;
        /// Which pieces of chrome this window may show, and whether it is full screen.
        fn chrome(self: &Host) -> QtChrome;
        /// The text a copy is putting on the clipboard, which this also clears.
        ///
        /// Asked only where `QtUpdate::clipboard` said so, and in §14.8.2.5's logical content
        /// order where the document's structure tree could give one — which is
        /// `viewer_host::copied`'s decision and the same one the other two hosts take.
        fn take_clipboard(self: &mut Host) -> String;
        /// The third-party notices this binary is obliged to carry, for the window `?` opens.
        ///
        /// A function rather than a constant in the header because the text is
        /// `viewer_host::NOTICE` and only Rust has it; asked once, when the flag says so.
        fn notices(self: &Host) -> String;
        /// Everything the program said, the newest first (ADR 11213).
        fn said_so_far(self: &mut Host) -> Vec<QtNotice>;
        /// Whether other lines stand above the page than when this was last asked.
        fn messages_moved(self: &mut Host) -> bool;
        /// The lines that stand above the page now, the first of them on the line.
        fn messages(self: &Host) -> Vec<QtMessage>;
        /// How many milliseconds from now the line is to be looked at again, or -1 for never; one whose
        /// time is over goes.
        fn message_again(self: &mut Host) -> i32;
        /// The pointer or the keyboard is on the line, or has left it.
        fn message_hold(self: &mut Host, held: bool);
        /// *Hide It* on the line `number`.
        fn message_hide(self: &mut Host, number: u64);
        /// The button `act` of the line `number`.
        fn message_act(self: &mut Host, number: u64, act: usize);
        /// The line was laid out this many device pixels tall.
        fn message_measured(self: &mut Host, height: u32);
        /// The bar of a task is this many logical pixels tall.
        fn bar_measured(self: &mut Host, height: u32);
        /// How tall the row is that the bar and the line have of their own, in device pixels.
        fn message_row(self: &Host) -> u32;
        /// Which of `viewer_host::Tab`'s panels to turn to, as a tab index, answered once for each
        /// time a document asks: §7.7.2 when it opens and §12.2's `/NonFullScreenPageMode` when
        /// full screen ends. `-1` where nothing asks, and the reader's own choice stands.
        fn panel_wanted(self: &mut Host) -> i32;
        /// One placement snapshot, copied synchronously before any host mutation or reentry.
        fn collect_frames(self: &Host, sink: Pin<&mut QtFrameSink>, probing: bool);
        /// Panel `tree`'s rows, depth first. §12.3.4's panel has none — see `page_row`.
        fn rows(self: &Host, tree: u8) -> Vec<QtRow>;
        /// What panel `tab` is called, from the one place the six words are written down.
        fn panel_label(self: &Host, tab: u8) -> String;
        /// Why panel `tab` has nothing in it, or empty where it has something.
        fn panel_empty(self: &Host, tab: u8) -> String;
        /// The panel's tab `tab` is in front now.
        fn panel_turned_to(self: &mut Host, tab: usize);
        /// Whether acting on a row of panel `tree` shows another place of the document.
        fn row_goes_there(self: &Host, tree: u8, index: usize) -> bool;
        /// Which of the panels is §12.3.4's — the one that is a list of pictures rather than rows.
        fn pages_panel(self: &Host) -> u8;
        /// Which of the panels is §12.3.5's, whose presentation the document decides.
        fn files_panel(self: &Host) -> u8;
        /// How many rows §12.3.4's panel has, which is the document's page count.
        fn page_count(self: &Host) -> usize;
        /// One row of §12.3.4's panel, asked for when the model is about to draw that row.
        ///
        /// **Not in a loop over `page_count`.** `CLAUDE.md` section 2 forbids thumbnail generation on the
        /// launch path by name and `viewer_core::Query::Thumbnail` answers one page at a time so
        /// that a host can obey it; a `QAbstractListModel` asks `data` for the rows a view is
        /// laying out and no others, which is what makes that obedience the model's own shape.
        fn page_row(self: &Host, index: usize) -> QtPage;
        /// How many of §12.3.4's miniatures the panel may keep — `viewer_host::KEPT_MINIATURES`.
        fn kept_miniatures(self: &Host) -> usize;
        /// §12.3.6's preview picture for one attachment, by its `/EmbeddedFiles` key.
        ///
        /// `page_row`'s shape and its reasoning: asked when the model is about to draw that row
        /// and never in a loop over the collection, because a preview is an embedded document
        /// opened and its first page's §12.3.4 `/Thumb` decoded. A file that states none comes
        /// back with a zero width, which is most files and is not a defect (ADR 1251).
        fn attachment_preview(self: &Host, name: &str) -> QtPage;
        /// Which panel holds *What I Changed*.
        fn changes_panel(self: &Host) -> u8;
        /// The rows of that panel in sight that are to have a picture, from the top, on a screen of
        /// `scale` pixels to a logical one. Whether another picture is there than before.
        fn steps_look(self: &mut Host, rows: &[u32], scale: f32) -> bool;
        /// Whether to look again in a tenth of a second.
        fn steps_want_a_look(self: &Host) -> bool;
        /// The panel is no longer seen.
        fn steps_leave(self: &mut Host);
        /// The picture beside row `index` of that panel, or one without a width while there is none.
        fn step_picture(self: &Host, index: usize) -> QtPage;
        /// How wide and how high it is drawn, in logical pixels.
        fn step_extent(self: &Host) -> [u32; 2];
        /// Where §12.3.6's `FreeForm` puts this file's thumbnail.
        fn scatter_place(self: &Host, name: &str) -> QtScatter;
        /// Whether the files panel is drawing §12.3.6's `FreeForm` scatter rather than a list.
        fn collection_scatters(self: &Host) -> bool;
        /// Table 158's `/Direction` `N`: whether the whole window region is the file list's.
        ///
        /// §12.3.5.1, Table 158:
        ///
        /// > N indicates that the window is not split. The entire window region shall be dedicated
        /// > to the file navigation view.
        fn collection_takes_the_window(self: &Host) -> bool;
        /// Every control the page's form wants.
        fn controls(self: &Host) -> Vec<QtControl>;
        /// Which of them, by index, are to be made again where they stand, because a script changed
        /// what they are made from; answered once, and all of them where `QtUpdate::controls` is
        /// set (ADR 9750).
        fn controls_made_again(self: &mut Host) -> Vec<u32>;
        /// §14.9.3's name of control `index` and Table 227 bit 2, made when it is shown.
        fn control_name(self: &Host, index: usize) -> String;
        /// Control `index`'s accessible name: §14.9.3's name bounded (ADR 4926), and Table 227
        /// bit 2, set on every control while an assistive technology is listening.
        fn control_spoken(self: &Host, index: usize) -> String;
        /// Table 234's `/Opt` labels for control `index`, in the array's own order.
        fn control_options(self: &Host, index: usize) -> Vec<String>;
        /// Which of them are selected.
        fn control_selection(self: &Host, index: usize) -> Vec<u32>;
        /// What is selected on the page, as quadrilaterals.
        fn selection(self: &Host) -> Vec<QtQuad>;
        /// §12.5.1's focus ring: one quadrilateral, or none.
        fn focus(self: &Host) -> Vec<QtQuad>;
        /// The annotation a person holds to delete, move or resize: one quadrilateral, or none,
        /// drawn with a handle at each corner (ADR 8389).
        fn held(self: &Host) -> Vec<QtQuad>;
        /// §12.5.6.14's open popup windows, placed. Asked when `QtUpdate::popups` says so.
        ///
        /// `base` is the point size of the font the window's labels are set in, which a rich
        /// note's relative sizes are multiples of.
        fn popups(self: &Host, base: f32) -> Vec<QtPopup>;
        /// Whether the pointer is over §12.5.6.5's activation region.
        ///
        /// Asked when `QtUpdate::cursor` says so, which is when the answer *changed*: what a
        /// reader sees over a link is a convention no clause states, and this is the one this
        /// program has had in `viewer-ui` since ADR 0166.
        fn over_link(self: &Host) -> bool;
        /// Whether the pointer is over the page's text and no link, where a press starts a
        /// selection: the text cursor's convention, asked beside `over_link` (ADR 2856).
        fn over_text(self: &Host) -> bool;
        /// Every occurrence of the find bar's string on the page being shown.
        fn matches(self: &Host) -> Vec<QtQuad>;
        /// Annex O's `highlight`: what the URI's fragment asked to be shown highlighted.
        fn highlights(self: &Host) -> Vec<QtQuad>;
        /// The find bar's string changed. Highlights this page; searches nothing.
        fn retype(self: &mut Host, needle: &str);
        /// The next occurrence anywhere in the document, or the previous one.
        fn find(self: &mut Host, backward: bool);
        /// One more page of the search in progress. Called from a zero-delay timer.
        fn find_continue(self: &mut Host);
        /// The find bar was closed: forget the plan and the highlights.
        fn find_stop(self: &mut Host);
        /// Whether the search still has pages to read, which is what the timer pumps on.
        fn searching(self: &Host) -> bool;
        /// What each tab of the strip of open documents says, in the order it shows them.
        ///
        /// One entry until something opens a second document — a `/NewWindow true` on §12.6.4.3's
        /// remote go-to — and the `QTabBar` is hidden for a strip of one, so a window showing one
        /// document looks exactly as it did before tabs existed (ADR 1264).
        fn documents(self: &Host) -> Vec<String>;
        /// How long to wait before asking whether a machine face for a tab's label has landed, in
        /// milliseconds, or `-1` where nothing is searched for or waiting (ADR 1406).
        fn faces_wait(self: &Host) -> i32;
        /// The next such face, as the bytes of the file the covering search named, or empty.
        fn take_face(self: &mut Host) -> Vec<u8>;
        /// Which of them is in front, as a place in the list above.
        fn focused_document(self: &Host) -> usize;
        /// A person chose a tab, by its place in that list.
        fn choose_document(self: &mut Host, index: usize);
        /// Whether the window should close, because the last document in it was closed or the
        /// person answered that the work in it is not to be saved.
        fn closing_the_window(self: &Host) -> bool;
        /// The window's close button: whether it closes now. `false` puts the question about work
        /// that is in no file, whose yes `closing_the_window` answers for.
        fn may_close_the_window(self: &mut Host) -> bool;
        /// The path a person chose in the dialogue `choose_document` asked for, to open beside the
        /// document in front. Empty for a dialogue dismissed, which asks for nothing.
        fn open_chosen(self: &mut Host, path: &str);
        /// Where that dialogue starts: the directory of the document in front.
        fn chooser_directory(self: &Host) -> String;
        /// The title of the dialogue `QtUpdate::copy` asked for.
        fn copy_title(self: &Host) -> String;
        /// The file that dialogue starts on.
        fn copy_start(self: &Host) -> String;
        /// The place a person chose for the copy. Empty for a dialogue dismissed.
        fn copy_chosen(self: &mut Host, path: &str);
        /// The dialogue `QtUpdate::list` asked for.
        fn a_list(self: &Host) -> Box<AList>;
        /// It was closed: `answered` where it was not dismissed.
        fn list_answer(self: &mut Host, list: Box<AList>, answered: bool);
        /// The title of the dialogue `QtUpdate::files` asked for.
        fn files_title(self: &Host, files: u8) -> String;
        /// The file a person chose to attach: into the document, or to the page at the next
        /// press where `to_page`. Empty for a dialogue dismissed.
        fn attach_chosen(self: &mut Host, path: &str, to_page: bool);
        /// The names of the files the removal dialogue offers.
        fn detach_names(self: &Host) -> Vec<String>;
        /// The name a person chose to remove. Empty for a dialogue dismissed.
        fn detach_chosen(self: &mut Host, name: &str);
        /// The text box being typed into: where it is on the page area, and what it says.
        fn free_text(self: &Host) -> QtTextBox;
        /// The box being typed into says `text` now.
        fn set_free_text(self: &mut Host, text: &str);
        /// The typing into the box ended.
        fn end_free_text(self: &mut Host);
        /// The language question's words, one per line: its title, what it asks, the answer that
        /// states the entry's tag and the one that states none (ADR 5125).
        fn typing_question_words(self: &Host) -> String;
        /// What the language question's entry starts on: the platform's reading, or the answer a
        /// tag of the wrong shape sent back (ADR 5125).
        fn typing_offered(self: &Host) -> String;
        /// Why the language question is put again, empty the first time.
        fn typing_refused(self: &Host) -> String;
        /// The language question was answered with `answer`, a tag or the empty text for none.
        fn typing_language_answered(self: &mut Host, answer: &str);
        /// The language question was closed unanswered.
        fn typing_language_withdrawn(self: &mut Host);
        /// What the save chooser `QtUpdate::fresh_copy` asked for says: the refusal, what each
        /// copy is and where it goes.
        fn fresh_copy_question(self: &Host) -> String;
        /// The save chooser's default answer: the copy under the document's own handler, its
        /// cipher named and called weak where ISO 32000-2 deprecates it (ADR 4331).
        fn fresh_copy_carried_label(self: &Host) -> String;
        /// The save chooser's other answer: the copy at revision 6 under new passwords.
        fn fresh_copy_revision6_label(self: &Host) -> String;
        /// Why the revision 6 answer cannot be given with these four entries, or empty where it
        /// can (`viewer_host::saving::revision6_refusal`).
        fn fresh_copy_revision6_refusal(
            self: &Host,
            user: &str,
            user_again: &str,
            owner: &str,
            owner_again: &str,
        ) -> String;
        /// The save chooser was answered with the copy under the document's own handler.
        fn fresh_copy_accepted(self: &mut Host);
        /// The save chooser was answered with the copy at revision 6 under `user` and `owner`.
        fn fresh_copy_revision6_accepted(self: &mut Host, user: &str, owner: &str);
        /// One URI or path of a drop on the window, as `QUrl::FullyEncoded` spells it: a file on
        /// this machine opens beside the document in front, and anything else is refused by name
        /// (ADR 4149).
        fn dropped(self: &mut Host, uri: &str);
        /// Whether a document waits to be opened beside this one and may start now, taken so that
        /// it is answered once; the answer is a zero-length `QTimer` and a call to `arrive`.
        fn arrival_due(self: &mut Host) -> bool;
        /// Opens the next document waiting beside this one (ADR 1275).
        fn arrive(self: &mut Host);
        /// §12.9's traced path in device pixels of the viewport, as flat `x, y` pairs.
        ///
        /// The rubber band a person draws while measuring. §12.9 states no state for a viewer to
        /// be in, so the points are the host's and what they look like is this platform's;
        /// `Query::Measure` answers what they *mean* and never sees a pixel of it (ADR 1264).
        fn measuring(self: &Host) -> Vec<f32>;
        /// The window moved or was resized, in the screen's own pixels: its frame, then its
        /// contents.
        ///
        /// **AT-SPI reports a node's extents in screen coordinates and this program's are the
        /// viewport's**, so an adapter needs the window's own origin to add. Qt has it —
        /// `QWidget::frameGeometry` and `QWidget::geometry` are both in screen coordinates — and
        /// GTK4 has no such API at all, which is the one place the two native hosts genuinely
        /// differ on §14.7 (ADR 0623). It crosses as eight numbers on a `moveEvent` rather than
        /// being asked for per page: `viewer-ui` measured the same two questions at 1.8 to 3.2 ms
        /// of synchronous X11 round trips when it asked them on every page turn (ADR 0228).
        fn window_placed(self: &mut Host, outer: QtPlace, inner: QtPlace);
        /// The display the window is on refreshes at this rate, in millihertz, or `0` where Qt
        /// states none: `QScreen::refreshRate`, told with the placement it goes with, because a
        /// window changes display by moving (ADR 2510).
        fn display_refreshed(self: &mut Host, millihertz: i32);
        /// The window gained or lost the keyboard: `QEvent::ActivationChange`, with
        /// `QWidget::isActiveWindow` after it.
        ///
        /// What a screen reader follows between applications, told to the adapter rather than to
        /// Qt's own accessibility layer because the tree a reader walks is the adapter's (ADR
        /// 1565).
        fn window_activated(self: &mut Host, active: bool);
        /// The page area's top-left corner in the window's contents, in device pixels.
        ///
        /// What AccessKit adds to a node is the contents' origin, and the page area sits below
        /// the menu and the toolbar and beside the panel, so its place is sent too and the
        /// document node carries it as its transform — ADR 1516's construction for GTK, here
        /// with the number sent from C++ (ADR 1528). Sent on a move or resize of the window and
        /// of the page area.
        fn page_placed(self: &mut Host, x: f32, y: f32);
        /// How long to wait before draining what an assistive technology has asked for, in
        /// milliseconds, or `-1` while nothing is listening.
        ///
        /// **`presentation_wait`'s shape, and for a related reason** (ADR 0473): the interval is
        /// pulled rather than pushed, so C++ owns the timer and Rust owns the decision. What is
        /// different is what the answer depends on — a clock's interval depends on §12.4.4.1 and
        /// this one depends on whether anybody has attached to the accessibility bus at all.
        /// `accesskit_unix` calls this program back from its own D-Bus thread and there is no
        /// path from a foreign thread into `QApplication::exec` that would not cost this crate a
        /// second hand-written `unsafe` token, so a request is drained on a timer that does not
        /// exist until a client arrives.
        fn accessibility_wait(self: &Host) -> i32;
        /// One drain of that queue. Called from a `QTimer`.
        fn accessibility_pump(self: &mut Host);
        /// How long to wait before asking the drawing thread whether a page has finished, in
        /// milliseconds, or `-1` while nothing is being drawn.
        ///
        /// **`presentation_wait`'s shape a third time, and here it is the whole reason the
        /// arrangement is a pull** (ADR 0668). A page is rasterised on a thread of its own, so that
        /// a document written to be expensive cannot take `QApplication::exec` with it — and a
        /// finished page has to reach this window somehow. There is no path from that thread into a
        /// Qt object that would not cost this crate a second hand-written `unsafe` token, which is
        /// the property this module's own documentation states. So the interval is
        /// `viewer_host::Drawing`'s decision, shared with `viewer-gtk`, and the timer is Qt's — and
        /// it does not exist at all while the thread is idle.
        fn drawing_wait(self: &Host) -> i32;
        /// One look at that thread. Called from a `QTimer`.
        fn drawing_pump(self: &mut Host);
        /// ISO 32000-2 §12.4.4.1: how long to wait before the next turn of the presentation
        /// clock, in milliseconds, or `-1` where nothing is presenting.
        ///
        /// Asked after every pump rather than set once, because the interval a transition wants
        /// and the interval a still page wants are different numbers — `viewer_host::Clock`
        /// decides both, so all three hosts wake at the same rate for the same reason.
        ///
        /// It is also the window's clock for a document's script timers while nothing presents
        /// (ADR 1702): one clock per window, so the core is never told the same time twice.
        fn presentation_wait(self: &mut Host) -> i32;
        /// One turn of that clock. Called from a `QTimer`.
        fn presentation_tick(self: &mut Host);
        /// The window's `QWindow` was exposed or stopped being, which parks §12.4.4's
        /// presentation while nobody can see it (ADR 2300).
        fn exposure(self: &mut Host, exposed: bool);
        /// What the title bar should say.
        fn title(self: &Host) -> String;
        /// The most recent sentence for a person.
        fn status(self: &Host) -> String;
        /// How much of page one has been read, in thousandths, while the document is still opening
        /// past `viewer_host::drawing::WARN`; `-1` where there is no bar to show (ADR 1811).
        fn loading_permille(self: &Host) -> i32;
        /// The window's initial size, the person's own where they left one.
        fn window_size(self: &Host) -> QtFirstSize;
        /// The window's inside took this size, in logical pixels, neither full screen nor
        /// maximised.
        fn window_takes(self: &mut Host, width: i32, height: i32);
        /// The window closes, its inside at this size when neither full screen nor maximised.
        fn window_closes_at(self: &mut Host, width: i32, height: i32);
        /// Table 147's `/FitWindow` and `/CenterWindow` for the window's own extents, as
        /// `[resize, width, height, move, x, y]`, or empty where nothing is owed.
        fn place_window(self: &mut Host, extents: QtWindowExtents) -> Vec<i32>;
        /// What the page area shows where no page lies: red, green, blue, in 0..=255.
        ///
        /// **Not §11.4.7's 𝑊**, which is the page's own colour and is imposed by the rasteriser
        /// inside the page's boundary. This is the ground the pages are laid on, which the
        /// standard says nothing about at all — `pdf_render::medium` has both readings and owns
        /// the value, so that the three hosts and the three rasterisers state one fact once.
        fn surround(self: &Host) -> Vec<u8>;

        /// The C++ side finished putting a frame on the screen, with what the copy cost.
        fn painted(self: &mut Host, bytes: usize, nanos: u64);
        /// One sentence from the C++ side, on the topic a host's window belongs to.
        fn note(self: &Host, what: &str);
        /// One sentence the window says to a person: the status line and standard output, as
        /// every sentence of the host's own is said (`Host::say`).
        fn say_for_the_window(self: &mut Host, what: &str);

        /// `viewer_host::popup::reached_stop`: which of a paragraph's stops, at `positions` from
        /// its left margin nearest it first, a tab starting at `from` reaches; −1 where none lies
        /// beyond it (ADR 1722).
        fn reached_stop(positions: &[f32], from: f32, right_to_left: bool) -> i32;
        /// `viewer_host::popup::leader_cycles`: where each whole repetition of a leader `cycle`
        /// wide starts across `from` to `to`, on the grid from the left margin `margin`.
        fn leader_cycles(from: f32, to: f32, margin: f32, cycle: f32) -> Vec<f32>;
        /// `viewer_host::popup::rule_pieces`, flattened: each piece's left edge, then its width.
        /// `style` is `QtTab::rule_style`.
        fn rule_pieces(style: u8, thickness: f32, from: f32, to: f32, margin: f32) -> Vec<f32>;
        /// `viewer_host::popup::rule_thickness`: `stated`, or where it is below zero the
        /// thickness this program draws an underline at in a run `em` pixels tall.
        fn rule_thickness(stated: f32, em: f32) -> f32;
        /// `viewer_host::WheelTravel::of`: whether a wheel event that stated `angle` eighths of a
        /// degree and `pixel` logical pixels is counted in pixels, which is a touchpad `gesture`'s
        /// unit, rather than in notches, which is a wheel's (ADR 2274).
        fn wheel_in_pixels(
            angle_x: i32,
            angle_y: i32,
            pixel_x: i32,
            pixel_y: i32,
            gesture: bool,
        ) -> bool;
    }

    unsafe extern "C++" {
        include!("viewer-qt/host.h");
        /// Caller-local image storage; it holds no host or window and cannot dispatch events.
        type QtFrameSink;
        /// Copies the checked raster bytes once; retains no reference to Rust-owned storage.
        fn append_frame(sink: Pin<&mut QtFrameSink>, frame: QtFrame, pixels: &[u8]);

        /// Builds the window, shows it, and runs `QApplication::exec` until it is closed.
        ///
        /// Takes the host, because C++ owns it for the whole life of the event loop. `quit_after`
        /// is a millisecond count after which the application quits by itself and is what makes
        /// an `Xvfb` run terminate; zero means never, which is what a person gets.
        fn run_qt_host(host: Box<Host>, quit_after: i32) -> i32;

        /// Shows the window of a program started without a document until one is chosen in it or it is
        /// closed; `start` holds what was (ADR 11405).
        fn run_qt_start(start: &mut Starting, quit_after: i32);

        /// Puts the document at `path` in KDE's list of files, or takes it out (ADR 11406).
        fn tell_the_desktop(path: &str, gone: bool);

        /// The window built around `host` on Qt's offscreen platform and checked from inside: one
        /// sentence per failed check (`cpp/host.h`). `chosen` is an existing file for the
        /// file-select chooser to be answered with.
        fn window_checks(host: Box<Host>, chosen: &str) -> Vec<String>;

        /// The window built around `host` on Qt's offscreen platform, its chrome applied, and each
        /// menu bar heading answered as `"<title>: shown"` or `"<title>: hidden"` (`cpp/host.h`).
        fn menu_bar_shown(host: Box<Host>) -> Vec<String>;

        /// The window built around `host` on Qt's offscreen platform and §12.7's controls checked
        /// in it, on the form the tests write: one sentence per failed check (`cpp/host.h`).
        fn form_checks(host: Box<Host>) -> Vec<String>;

        /// The window built around `host`, whose print is granted, on Qt's offscreen platform, and its
        /// job held while the viewer has not answered for the page, to the answer or to a `cancel`: one
        /// sentence per failed check (`cpp/host.h`).
        fn uncounted_print_checks(host: Box<Host>, cancel: bool) -> Vec<String>;

        /// The window built around `host` on Qt's offscreen platform and the line above the page
        /// checked in it, on the damaged form the tests write: one sentence per failed check
        /// (`cpp/host.h`).
        fn message_checks(host: Box<Host>) -> Vec<String>;

        /// The same of the strip beside the page, on a document one person signed and one drew on.
        fn strip_checks(host: Box<Host>) -> Vec<String>;
    }
}
