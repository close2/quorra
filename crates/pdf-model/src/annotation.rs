//! Annotations, and where their appearance streams land on the page.
//!
//! An annotation is a dictionary in the page's `/Annots` array describing something drawn
//! *over* the page content: a form field, a highlight, a stamp, a signature. Almost all of
//! clause 12 is about how one behaves — what it does when clicked, what value it holds, how
//! it participates in a form. None of that is needed to *draw* one, and this module is
//! deliberately only about drawing.
//!
//! What draws is the appearance stream: `/AP /N` is a form `XObject`, and the interpreter
//! already runs those. So the work here is selection and placement — which annotations are
//! visible, which of an appearance dictionary's states applies, and the matrix ISO 32000-2
//! §12.5.5 defines from the stream's `/BBox` and `/Matrix` to the annotation's `/Rect`.
//!
//! An annotation with *no* appearance stream is handed to [`crate::appearance`], which
//! constructs one out of the entries its subtype's clause states. That module holds every
//! per-subtype rule; this one does not know a `Square` from a `Widget` except to ask.
//!
//! # A stored appearance is self-contained
//!
//! §12.5.2's closing sentence — quoted in full in [`crate::appearance`], as Errata Collection 3
//! leaves it — has a reader "ignore the values of the C, IC, Border, BS, BE, CA, ca, H, DA, Q,
//! DS, LE, LL, MK, LLE, and Sy keys" when an appearance dictionary is present, and Table 166
//! says of `/CA` and `/ca` that each "shall not be used if the annotation has an appearance
//! stream ... in that case, the appearance stream shall specify any transparency". So the two
//! opacities below are read for a *constructed* appearance and left at their defaults for a
//! stored one.
//!
//! §12.5.5 agrees, as pdf-issues #850 corrects it (published on pdf-issues.pdfa.org, agreed by
//! the PDF TWG on 2026-11-05, so the corrected text is the standard under ADR 3581): the
//! appearance's group "shall be composited with a backdrop consisting of the page content along
//! with any previously painted annotations", *using the value of the BM entry in the annotation
//! dictionary* and a soft mask of None. The printed sentence also named `ca` and `CA`, and the
//! correction strikes them for the reason the other two sentences give: the entries are what an
//! appearance is *regenerated* from, and a stream that carries its own `/ExtGState` would
//! otherwise have the same opacity applied twice (ADR 0030). `highlight.pdf` is exactly that
//! file: `/CA 0.8` on the annotation, `ca 0.8` inside the stream.
//!
//! **`/BM` is no longer one of the three, and that is an erratum rather than a re-reading.** EC3
//! struck it out of §12.5.2's list, leaving §12.5.5 and Table 166's own `/BM` row agreeing that
//! the blend mode applies whenever the annotation is painted onto the page — see [`blend_mode`],
//! which both paths now use.

use pdf_render::{Transform, geom::Point};
use std::sync::Arc;

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId, Stream, StreamRole};

use crate::optional_content::Purpose;

/// What an appearance's content is: a stream the file stored, or one this crate wrote.
#[derive(Debug, Clone)]
pub(crate) enum Content {
    /// `/AP /N`, a form `XObject` (§12.5.5).
    Stored(Arc<Stream>),
    /// A content stream constructed from the annotation's appearance characteristics
    /// (§12.7.4.3, [`crate::appearance`]), with the resources it may name.
    ///
    /// The resources are Table 224's `/DR`, which §12.7.4.3 makes the `/Resources` of an
    /// appearance a processor builds. They are empty for a construction that only draws
    /// paths, and they carry the `/DA` string's font for one that draws text.
    Constructed {
        bytes: Vec<u8>,
        resources: Dictionary,
    },
}

/// An appearance stream, resolved and placed.
#[derive(Debug, Clone)]
pub(crate) struct Appearance {
    /// The content stream to run.
    pub content: Content,
    /// The object the stored stream is, where the appearance dictionary named one by an
    /// indirect reference — which is what lets Table 357's `/Stm` name this stream back:
    /// §14.7.5.2 lists "12.5.5, "Appearance streams"" beside form `XObject`s as the streams
    /// that entry is for. `None` for a stream written directly into the dictionary and for a
    /// §12.7.4.3 construction, neither of which is an object a reference can name.
    ///
    /// A §12.7.4.3 *regeneration* keeps the identity: the splice replaces one `/Tx` region of
    /// the stored bytes and leaves every other sequence byte-identical, so the sequences a
    /// marked-content reference can name are still the file's (see `crate::appearance::spliced`).
    pub source: Option<ObjectId>,
    /// The appearance state the stream was selected by (Table 170's subdictionary key `/AS`
    /// chose), or `None` for a stream that is the whole of `/N` and for a construction. ADR 4340's
    /// first check reads it for a toggling button, whose value is a state rather than text.
    pub state: Option<String>,
    /// `AA` from §12.5.5: maps the appearance's own coordinates into the page's default
    /// user space, so that its bounding box covers the annotation's `/Rect`.
    pub transform: Transform,
    /// The appearance's `/BBox`, in the appearance's own coordinates, which §8.10.2 makes
    /// the clip for a form `XObject`'s content — where there is one.
    ///
    /// `None` for a construction whose geometry the clause states in *default user space* rather
    /// than inside a box — see `crate::appearance::Constructed::bounded`. A stored appearance
    /// always has one, because §12.5.5 makes it a form `XObject` and §8.10.2 gives every form a
    /// `/BBox`.
    pub bbox: Option<[f32; 4]>,
    /// Table 166's `/ca`, the opacity "used for all nonstroking operations on all visible
    /// elements of the annotation", defaulting to `/CA` and then to 1. Only a constructed
    /// appearance has one.
    pub fill_alpha: f32,
    /// Table 166's `/CA`, the same for stroking operations. Only a constructed appearance has
    /// one.
    pub stroke_alpha: f32,
    /// The annotation's blend mode name, from `/BM`, if it names one and the appearance is
    /// constructed.
    pub blend: Option<String>,
    /// Where the stored stream this appearance came from stopped decoding, where that is this
    /// decision's to say.
    ///
    /// §12.5.5 makes an appearance a form `XObject`, which §7.8.2 makes a content stream, so the
    /// rule for a damaged one reaches it and the prefix is drawn. The shortfall is carried here
    /// for the two shapes the *draw* cannot report: a stream held whole, whose damage was met at
    /// the decode rather than during the run, and §12.7.4.3's regeneration, which reads these
    /// bytes and hands back a *spliced copy* of them — a report taken where the drawn stream is
    /// finally decoded would miss exactly the annotations whose variable text a reader has
    /// changed. A stored stream the memo declined is the deliberate `None` beyond those
    /// (ADR 0723): the run pumps it anyway and reports the damage where it meets it, so
    /// answering here too would inflate the whole decode per decision for a sentence said twice.
    /// `None` also for every construction, which is written here rather than read from a file.
    pub damaged: Option<crate::content::DamagedStream>,
}

/// What an entry in `/Annots` asks the page to draw.
#[derive(Debug, Clone)]
pub(crate) enum Decision {
    /// Run this appearance stream, and report `owed` if the construction fell short of what
    /// the clause asks for — a widget's background is drawable where its field's text is not,
    /// and losing either statement would be worse than making both.
    Draw {
        appearance: Box<Appearance>,
        owed: Option<String>,
        /// A stored appearance set aside under [`crate::appearance::repairs`] and constructed
        /// from `/V`, or a state `/V` chose where the file states no `/AS` (ADR 9798): said as a
        /// repair rather than as a shortfall (ADR 4338 point 3).
        repaired: Option<String>,
        /// §12.5.6.19's `/H`, where a press asks for a mark over the appearance.
        highlight: Option<Mark>,
        /// §12.5.3's `NoZoom` and `NoRotate`, as a transform in default user space.
        ///
        /// Beside the appearance rather than inside it, because §12.5.5 applies it to the
        /// annotation rather than to its stream:
        ///
        /// > The annotation may be further scaled and rotated if either the NoZoom or NoRotate
        /// > flag is set (see 12.5.3, "Annotation flags"). Any transformation applied to the
        /// > annotation as a whole shall be applied to the appearance within it.
        ///
        /// §12.5.6.19's highlight is part of that whole, and it is drawn from the same
        /// transform for that reason. The identity for every annotation that sets neither flag,
        /// which is all but 124 in the corpus.
        adjust: ViewAdjust,
    },
    /// Draw nothing, and say nothing — the document asked for nothing to be drawn.
    Nothing,
    /// Draw nothing, because this crate cannot. The string says what, for the report.
    Unsupported(String),
}

/// Whether a press changes what this annotation looks like; see
/// [`crate::view::press_changes_appearance`].
pub(crate) fn press_changes(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> bool {
    let down = has_down(document, annotation);
    let shows_down = down && !down_overridden(document, annotation);
    shows_down
        || toggles_no_view(document, annotation, view)
        || !matches!(
            highlight(document, annotation),
            Highlight::None | Highlight::Push
        )
}

/// Whether Table 191's `/H` takes a widget's down appearance away from a press on it.
///
/// ISO 32000-2 §12.5.6.19, in the last sentence of Table 191's `/H` row, and it is a widget's
/// alone:
///
/// > A highlighting mode other than P shall override any down appearance defined for the
/// > annotation.
///
/// So a widget stating `/H /I`, `/H /O` or `/H /N` shows its **normal** appearance while the
/// button is down, with the mark [`pressed_mark`] draws over it — the mode is what a press does
/// to it, in place of the artwork `/AP` `/D` holds rather than beside it.
///
/// **A link is not under this rule**, and the difference is the table rather than a choice:
/// Table 176 gives `/H` four modes with no such sentence, and its `P` is "\[d]isplay the
/// annotation as if it were being pushed below the surface of the page" — which names no
/// appearance stream. §12.5.5's "down appearance shall be used when the mouse button is pressed"
/// therefore stands for every subtype but the one whose own table overrides it.
///
/// An absent `/H` is Table 191's default `I`, so a widget stating a `/D` and no `/H` shows its
/// normal appearance inverted while pressed (ADR 2813).
fn down_overridden(document: &Document, annotation: &Dictionary) -> bool {
    let subtype = document.get_key(annotation, "Subtype");
    if subtype.as_name().map(Name::as_bytes) != Some(b"Widget") {
        return false;
    }
    !matches!(highlight(document, annotation), Highlight::Push)
}

/// Whether the cursor arriving changes what this annotation looks like; see
/// [`crate::view::hover_changes_appearance`].
///
/// Two entries, one from each of the two clauses that make a picture depend on the pointer:
/// Table 170's `/R`, which §12.5.5 shows "when the user moves the cursor into the annotation's
/// active area without pressing the mouse button", and Table 167's `ToggleNoView`, which changes
/// whether the annotation is drawn at all.
pub(crate) fn hover_changes(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> bool {
    let appearances = document.get_key(annotation, "AP");
    let rollover = has_handler(document, annotation)
        && appearances
            .as_dict()
            .is_some_and(|appearances| !document.get_key(appearances, "R").is_null());
    rollover || toggles_no_view(document, annotation, view)
}

/// Whether §12.5.3's `ToggleNoView` reaches this annotation, through §12.7.8's `/F` if an FDF
/// file said anything about it.
///
/// The same two lines as [`decided`]'s, and for the same reason: Table 249's imported `/F`
/// "shall replace that of the F entry in the form's corresponding annotation dictionary", so a
/// flag an FDF set is a flag the picture depends on — and this function's whole job is to say
/// whether the picture depends on the pointer.
fn toggles_no_view(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> bool {
    let stated = flags_as_stated(document, annotation);
    let flags = view
        .flags
        .map_or(stated, |change| change.applied_to(stated));
    flags & FLAG_TOGGLE_NO_VIEW != 0
}

/// Whether the annotation states Table 170's `/D`, which is the appearance `/H /P` displays.
fn has_down(document: &Document, annotation: &Dictionary) -> bool {
    let appearances = document.get_key(annotation, "AP");
    appearances
        .as_dict()
        .is_some_and(|appearances| !document.get_key(appearances, "D").is_null())
}

/// The mark a press asks for, where the pointer is down on this annotation.
///
/// `None` for every annotation nothing is pressing, which is every annotation on every page this
/// program has ever drawn until a person holds a button down on one — and for `/H /N`, `/H /P`
/// and `/H /T`, which ask for no mark of their own.
fn pressed_mark(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
    rect: [f32; 4],
) -> Option<Mark> {
    if view.appearance != crate::view::Appearance::Down {
        return None;
    }
    match highlight(document, annotation) {
        Highlight::None | Highlight::Push => None,
        Highlight::Invert => Some(Mark::Rectangle(rect)),
        Highlight::Outline => Some(Mark::Border {
            rect,
            width: crate::appearance::border_width(document, annotation),
        }),
    }
}

/// What §12.5.6.19's `/H` asks to be drawn over an annotation while it is pressed.
///
/// The clause states the effect as an arithmetic one — "for each colour channel in the colour
/// space used for display of the annotation value, colour values shall be transformed by the
/// function f(x) = 1 - x" — which §11.3.5.2's Difference mode is, against white: `B(cb, cs) =
/// |cb - cs|` with every component of the source at 1 leaves `1 - cb`. So both modes are one
/// white shape under one blend mode, and neither needs a new command in the display list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Mark {
    /// `I`: the annotation's rectangle, filled.
    Rectangle([f32; 4]),
    /// `O`: its border, stroked at the width §12.5.4 gives it.
    Border {
        /// The annotation's rectangle, in default user space.
        rect: [f32; 4],
        /// The border's width, from `/BS` `/W` or Table 166's `/Border`.
        width: f32,
    },
}

/// Table 176's and Table 191's `/H`: what a press does to an annotation.
///
/// Table 176 says the same of a link, with four modes rather than five and the same default.
/// The widget annotation's own entry is Table 191's, not Table 192's: 192 is the `/MK`
/// appearance characteristics dictionary and states no `/H` at all.
/// ISO 32000-2 §12.5.6.19, of a widget:
///
/// > The annotation's highlighting mode , the visual effect that shall be used when the mouse
/// > button is pressed or held down inside its active area: N (None) No highlighting. I (Invert)
/// > Invert the colours used to display the contents of the annotation rectangle. O (Outline)
/// > Stroke the colours used to display the annotation border.
///
/// A clause that describes a *moment*, which this program reaches through its pointer
/// (ADR 0122).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Highlight {
    /// `N`: nothing extra is drawn.
    None,
    /// `I`: the contents of the annotation rectangle are inverted.
    Invert,
    /// `O`: the border is inverted.
    Outline,
    /// `P` and `T`: §12.5.5's down appearance, which the appearance selection already does.
    Push,
}

/// What §12.5.6.19's `/H` asks for, with the default both tables give it.
///
/// Table 176 (a link) and Table 191 (a widget) both end the row "Default value: I", and neither
/// makes the default depend on whether the annotation states a down appearance, so an absent
/// `/H` is `I` whatever `/AP` holds (ADR 2813). What `I` then does to a stated `/D` is each
/// table's own: Table 191's "\[a] highlighting mode other than P shall override any down
/// appearance" takes it away from a widget ([`down_overridden`]), and Table 176 has no such
/// sentence, so a link shows its `/D` and inverts it.
pub(crate) fn highlight(document: &Document, annotation: &Dictionary) -> Highlight {
    // **Two tables define `/H` and no others do**: Table 176's, on a link annotation (§12.5.6.5),
    // and Table 191's, on a widget (§12.5.6.19). Both give it the default `I`, and a default
    // belongs to the entry rather than to annotations in general — so a subtype whose clause
    // states no `/H` has no highlighting mode to default, and a press on it draws no mark.
    //
    // A pressed annotation may be any annotation, not only a link (ADR 0177), so without this a
    // `Square` would invert under the cursor.
    let subtype = document.get_key(annotation, "Subtype");
    let subtype = subtype.as_name().map(Name::as_bytes);
    if !matches!(subtype, Some(b"Link" | b"Widget")) {
        return Highlight::None;
    }
    let stated = document.get_key(annotation, "H");
    let Some(name) = stated.as_name() else {
        return Highlight::Invert;
    };
    match name.as_bytes() {
        b"N" => Highlight::None,
        b"O" => Highlight::Outline,
        // T is "[s]ame as P (which is preferred)".
        b"P" | b"T" => Highlight::Push,
        // I, and anything Table 191 does not define: the clause's own default for an entry
        // whose value it does not recognise is the default value, which is I.
        _ => Highlight::Invert,
    }
}

/// The annotation subtypes ISO 32000-2 Table 171 defines.
///
/// Used only for the `Invisible` flag, whose meaning in Table 167 is conditional on the
/// subtype being outside this list: "applies only to annotations which do not belong to one
/// of the standard annotation types and for which no annotation handler is available".
const STANDARD_SUBTYPES: [&[u8]; 28] = [
    b"3D",
    b"Caret",
    b"Circle",
    b"FileAttachment",
    b"FreeText",
    b"Highlight",
    b"Ink",
    b"Line",
    b"Link",
    b"Movie",
    b"Polygon",
    b"PolyLine",
    b"Popup",
    b"PrinterMark",
    b"Projection",
    b"Redact",
    b"RichMedia",
    b"Screen",
    b"Sound",
    b"Square",
    b"Squiggly",
    b"Stamp",
    b"StrikeOut",
    b"Text",
    b"TrapNet",
    b"Underline",
    b"Watermark",
    b"Widget",
];

/// Whether this reader has a handler for the annotation's subtype — §12.5.1's "annotation
/// handler", which this reader provides for every type [`STANDARD_SUBTYPES`] names and for no
/// other.
///
/// An annotation without one does not interact with the user, and §12.5.5's normal appearance
/// "shall be used when the annotation is not interacting with the user": its `/R` and `/D` are
/// appearances for interaction that has no handler to carry it, so only `/N` is drawn whatever
/// the pointer does. §13.6.3.1's note on unknown 3D stream types states the same fallback — "PDF
/// processors need to follow the approach of falling back to the normal appearance" (ADR 2982).
fn has_handler(document: &Document, annotation: &Dictionary) -> bool {
    document
        .get_key(annotation, "Subtype")
        .as_name()
        .is_some_and(|name| STANDARD_SUBTYPES.contains(&name.as_bytes()))
}

/// `/F` bit 1: render nothing for an unknown subtype with no handler.
const FLAG_INVISIBLE: i64 = 1;
/// `/F` bit 2: render nothing, whatever the subtype.
const FLAG_HIDDEN: i64 = 1 << 1;
/// `/F` bit 3: print the annotation, unless bit 2 is also set. Read only under
/// `crate::optional_content::Purpose::Print`, which is the only situation the row is about.
const FLAG_PRINT: i64 = 1 << 2;
/// `/F` bit 6: render nothing *on screen*. A viewer is a screen.
const FLAG_NO_VIEW: i64 = 1 << 5;
/// `/F` bit 7: respond to nothing. About interaction alone, and ignored for a widget.
const FLAG_READ_ONLY: i64 = 1 << 6;
/// `/F` bit 4: keep the annotation's size on the screen whatever the magnification is.
const FLAG_NO_ZOOM: i64 = 1 << 3;
/// `/F` bit 5: keep the annotation's orientation whatever §7.7.3.3's `/Rotate` says.
const FLAG_NO_ROTATE: i64 = 1 << 4;
/// `/F` bit 9: read [`FLAG_NO_VIEW`] the other way round while the pointer is on this annotation.
const FLAG_TOGGLE_NO_VIEW: i64 = 1 << 8;
/// `/F` bit 8: keep the annotation where it is and as it is, its contents aside.
const FLAG_LOCKED: i64 = 1 << 7;

/// Whether ISO 32000-2 §12.5.3's `NoZoom` is in force for one annotation.
///
/// The one bit in Table 167 that makes an annotation's placement a function of the *reader's*
/// magnification rather than of the file, which is what [`ViewAdjust::view_dependent`] reports and
/// what `content::Interpreter::any_no_zoom` asks one pass earlier, before the annotation is drawn.
///
/// **Here rather than at either caller, because it is not a question about `/F`.** Two subclauses
/// override the file's flags by *subtype* — see [`view_flags`] — and a caller that read `/F` alone
/// would miss every `Text` annotation, which §12.5.6.4 makes view-dependent with no flag set at
/// all. That is not hypothetical: `examples/replacement_census` named five corpus pages where the
/// two readings disagreed, all five of them exactly that (ADR 0777).
pub(crate) fn no_zoom_in_force(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> bool {
    view_flags(document, annotation, view) & FLAG_NO_ZOOM != 0
}

/// Table 167's flags as §12.5.3's two view-dependent bits are read from them, which is not `/F`
/// alone.
///
/// [`stated_flags`] is the file's `/F` under whatever §12.6.4.11's action changed, and two
/// subclauses then override that by subtype.
///
/// ISO 32000-2 §12.5.6.4, of a text annotation and of nothing else:
///
/// > Text annotations shall not scale and rotate with the page; they shall behave as if the
/// > NoZoom and NoRotate annotation flags (see "Table 167 -Annotation flags") were always set.
///
/// A `shall` about the *subtype* rather than about the file's `/F`, so it is applied to an
/// annotation that sets neither flag and cannot be cleared by one that clears them (ADR 0168).
///
/// §12.5.6.10, of the four text markup subtypes and of nothing else:
///
/// > Text markup annotations shall appear as highlights, underlines, strikeouts (all PDF 1.3), or
/// > jagged ("squiggly") underlines ( PDF 1.4 ) in the text of a document.
///
/// **Two `shall`s that cannot both hold, and the standard states no precedence.** At any
/// magnification but 1, §12.5.3's "the annotation shall always maintain the same fixed size on the
/// screen" moves a strike-out off the words it strikes out, and §12.5.6.10's "in the text of a
/// document" is then false. Table 182 is the second half of it: the quadrilaterals are stated "in
/// default user space" and each "shall encompasses a word or group of contiguous words in the text
/// underlying the annotation", so this annotation's geometry is defined *by reference to the
/// page's text* and cannot be held still while the text moves.
///
/// The choice, recorded as a choice (ADR 0172): §12.5.6.10 says what the annotation *is* and
/// §12.5.3 offers a display option that annotations have in general, so the general option does
/// not get to make the object stop being what its own subclause defines it as. Counted before it
/// was made: the corpus holds 511 text markup annotations across 34 documents, **211 of them carry
/// `NoZoom` and all 211 are in one document** — every strike-out of
/// `ISO_32000-2_sponsored_EC3.pdf`, at one flag value, which is a producer's habit rather than 211
/// decisions.
fn view_flags(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> i64 {
    let mut flags = stated_flags(document, annotation, view);
    let subtype = document.get_key(annotation, "Subtype");
    let subtype = subtype.as_name().map(Name::as_bytes);
    if subtype == Some(b"Text".as_slice()) {
        flags |= FLAG_NO_ZOOM | FLAG_NO_ROTATE;
    }
    if matches!(
        subtype,
        Some(b"Highlight" | b"Underline" | b"Squiggly" | b"StrikeOut")
    ) {
        flags &= !(FLAG_NO_ZOOM | FLAG_NO_ROTATE);
    }
    flags
}

/// How large a text annotation's icon is, in default user space at magnification 1.
///
/// **A choice, and one this module is the right place for**, since `crate::icon` is already the
/// one piece of pure invention in the tree: §12.5.6.4 requires "predefined icon appearances" for
/// seven standard names and draws none of them, and this is the same silence one question along
/// — how big. Twenty units is about the height of two lines of ten-point text, which is the size
/// at which a note's icon is legible beside the text it annotates and small enough not to cover
/// it.
///
/// The clause states no size and the file states none either — see [`anchored_icon`] for why
/// `/Rect` is not one — so this number answers a silence rather than a rule, and it is the size
/// of every text icon this program draws.
pub(crate) const ICON_SIZE: f32 = 20.0;

/// A square for a text annotation's synthesised icon, or `None` for any other subtype.
///
/// §12.5.6.4 opens with the sentence that decides this:
///
/// > A text annotation represents a "sticky note" attached to a point in the PDF document. When
/// > closed, the annotation shall appear as an icon
///
/// **Attached to a point**, and a `shall` about the icon appearing — so a `/Rect` with no area is
/// not this annotation stating that it covers nothing, the way a `Square`'s or a `Highlight`'s
/// would be. The same clause's next sentence gives the size:
///
/// > Text annotations shall not scale and rotate with the page; they shall behave as if the
/// > NoZoom and NoRotate annotation flags (see "Table 167 -Annotation flags") were always set.
///
/// and §12.5.3 says what that means:
///
/// > If the NoZoom flag is set, the annotation shall always maintain the same fixed size on the
/// > screen and shall be unaffected by the magnification level at which the page itself is
/// > displayed.
///
/// A fixed size on the screen is by definition not `/Rect`'s, because `/Rect` is stated in
/// default user space and every extent in that space scales with the magnification.
///
/// The corner is Table 167's own, in the `NoZoom` row: "The location of the annotation on the
/// page (defined by the upper-left corner of its annotation rectangle) shall remain fixed,
/// regardless of the page magnification" — so the square hangs down and to the right of it.
///
/// # Why this is not conditioned on the rectangle
///
/// Conditioning it — the largest square inside `/Rect` wherever `/Rect` has an area, and this
/// square only where it has none — is what ADR 0471 retired. The derivation above never needs
/// that condition: none of the three sentences mentions the rectangle's size,
/// and Table 166 does not give `/Rect` one either — it is "defining the location of the annotation
/// on the page in default user space units".
///
/// What supplies a size instead is §12.5.5's algorithm, which maps the coordinate system of the
/// appearance form dictionary "to the annotation's rectangle in default user space" by scaling its
/// transformed `/BBox` onto `/Rect`'s corners — and an annotation with no appearance stream has no
/// such box to map, which is why this function is reached from the branch where [`Normal::Absent`]
/// was answered and from nowhere else. `1407194.pdf`'s note states `/Rect [0 542 400 792]` with no
/// `/AP`, and a 250-unit icon would cover the top-left quarter of a book cover: −6.304 of 255
/// against three references agreeing within 0.6, every one of them drawing a small note at the
/// corner.
///
/// §12.5.6.15's file attachment and §12.5.6.16's sound are deliberately not here: neither clause
/// states either sentence, so neither annotation is attached to a point and neither is held at a
/// fixed size, and `crate::appearance::symbol_icon` still inscribes those in `/Rect`.
///
/// `rc_annotation.pdf` is the one corpus witness — `/Subtype /Text /Name /Note /Rect
/// [50 50 50 50]` — and it drew nothing here for as long as anybody looked, inside an `ambiguous`
/// verdict, with `poppler` and `mupdf` drawing an icon and `ghostscript` and `hayro` drawing
/// nothing. Found by `doc/todo/00`'s step 7 sweep at −1.783 of 255, which is the only instrument
/// that sees a page this tree is not drawing.
pub(crate) fn anchored_icon(subtype: &[u8], rect: [f32; 4]) -> Option<[f32; 4]> {
    if subtype != b"Text" {
        return None;
    }
    let left = rect[0].min(rect[2]);
    let top = rect[1].max(rect[3]);
    Some([left, top - ICON_SIZE, left + ICON_SIZE, top])
}

/// Whether §12.5.3's `NoView` applies to this annotation *right now*.
///
/// Table 167, bit 9:
///
/// > If set, invert the interpretation of the NoView flag for annotation selection and mouse
/// > hovering, causing the annotation to be visible when the mouse pointer hovers over the
/// > annotation or when the annotation is selected.
///
/// So the flag is not a second suppression but a *pointer-dependent reading* of the first, and
/// the exclusive-or is the sentence: `NoView` alone hides, `NoView` and `ToggleNoView` together
/// hide until the cursor arrives, and `ToggleNoView` alone hides only while it is there.
///
/// Table 170's appearance is what "hovering" and "selected" are here. §12.5.5 defines the
/// rollover as "when the user moves the cursor into the annotation's active area without
/// pressing the mouse button" and the down appearance as the button held inside it, so anything
/// but [`Appearance::Normal`] is the cursor being on this annotation — which is the condition
/// this clause states in prose and that one states in a table.
///
/// The annotation under the pointer may be any annotation, not only a link (ADR 0177).
/// Whether §12.5.3's flags let this annotation reach the output being produced.
///
/// **Table 167 states two different answers and the output decides which**, so this function
/// does too: bit 6 is "do not render the annotation on the screen" and bit 3 is "print the
/// annotation when the page is printed", and neither row can be read without knowing which of
/// the two devices is being drawn for. [`crate::view::AnnotationView::purpose`] is that input,
/// and `CLAUDE.md`'s rule 1 is why it arrives rather than being inferred.
///
/// # On a screen
///
/// Two flags say "not on this screen": `Hidden`, and `NoView` as read by [`no_view`].
///
/// # On paper
///
/// `Hidden` suppresses the annotation here too, and the table says so twice over — the bit's own
/// row is unconditional, "regardless of its annotation type or whether an annotation handler is
/// available", and bit 3 repeats it as an exception to itself:
///
/// > If set, print the annotation when the page is printed unless the Hidden flag is also set.
/// > If clear, never print the annotation, regardless of whether it is rendered on the screen.
/// > If the annotation does not contain any appearance streams this flag shall be ignored.
///
/// So the printed page's rule is bit 3's three sentences and nothing else, and `NoView` is
/// deliberately not consulted: its own row states the consequence of that in as many words —
/// "\[t]he annotation may be printed (depending on the setting of the Print flag) but should be
/// considered hidden for purposes of on-screen display and user interaction". Bit 9,
/// `ToggleNoView`, goes with it: it inverts `NoView` "for annotation selection and mouse
/// hovering", which is a sentence about a pointer that no printed page has.
///
/// The third sentence is the one that decides the population. An annotation stating no `/F` at
/// all has bit 3 clear, and 316 383 of the crawl's annotations state the bit — so reading the
/// first two sentences alone would print nothing from a document whose producer never wrote an
/// `/F`. [`contains_appearance_streams`] is that sentence's condition, asked of the annotation
/// dictionary rather than of the state it is showing: an `/AP` whose `/N` is a state
/// subdictionary contains appearance streams whichever one `/AS` selects. Where it holds, the
/// flag is ignored — which is to say the annotation is printed, on the appearance this crate
/// constructs for it.
///
/// # Anywhere else
///
/// [`Purpose::Export`] takes the screen's reading, and that is a decision rather than a
/// fallthrough: Table 167 names two devices and an export is neither, so there is no third row
/// to apply. Reading bit 3 for it would let a document decide what a raster written to a file
/// contains on the strength of a sentence about paper. ADR 1179.
///
/// **One statement of it rather than two**, which is why it is a function: `crate::popup` asks
/// the same question of a subtype [`decided`] answers `Nothing` for before it gets this far, and
/// two copies of a flag test are how a clause comes to be honoured on one path and not the other.
///
/// [`Appearance::Normal`]: crate::view::Appearance::Normal
pub(crate) fn displayed(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> bool {
    let flags = stated_flags(document, annotation, view);
    // §12.6.4.11's hide action "hides or shows one or more annotations on the screen by setting
    // or clearing their Hidden flags", so it is the same bit on both devices: an action that set
    // it or cleared it beats what the file wrote, wherever the page is going. Both halves are
    // here, so a caller asking whether a widget is on the page — the print check above all —
    // has the drawing pass's answer and not the file's alone (ADR 4791).
    if hidden(flags, view) {
        return false;
    }
    match view.purpose {
        Purpose::Print => {
            flags & FLAG_PRINT != 0 || !contains_appearance_streams(document, annotation)
        }
        Purpose::View | Purpose::Export => !no_view(flags, view.appearance),
    }
}

/// Table 167's bit 2, `Hidden`, as it stands: a hide action's setting of it (§12.6.4.11) where one
/// has run, and the bit `flags` states otherwise.
///
/// The row withdraws the annotation from the page and from the person alike — "do not render the
/// annotation or allow it to interact with the user" — so [`displayed`] and [`present`] both ask
/// here.
fn hidden(flags: i64, view: crate::view::AnnotationView<'_>) -> bool {
    // not a repair: with no action run the bit is the file's own, read as Table 167 states it.
    view.hidden_by_action.unwrap_or(flags & FLAG_HIDDEN != 0)
}

/// Whether §12.5.3's `Invisible` keeps this annotation off the page: Table 167 states it for
/// "annotations which do not belong to one of the standard annotation types" and for no other.
fn invisible(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> bool {
    stated_flags(document, annotation, view) & FLAG_INVISIBLE != 0
        && !has_handler(document, annotation)
}

/// Whether the screen neither shows this annotation nor lets a person reach it.
///
/// The question a reading of the page asks of an annotation something else names, and it is
/// neither [`displayed`] nor [`present`] alone. A read-only stamp and a watermark are refused by
/// [`present`], because nothing may be done to them, and they are on the page to be read; an
/// annotation stating `NoView` with `ToggleNoView` is refused by [`displayed`] until the pointer
/// arrives, and it is there to be reached. What is withheld is what both refuse, whatever refuses
/// it: Table 167's `Hidden` and `NoView`, §12.6.4.11's hide action, or §8.11.3.3's `/OC`. ADR 9757.
pub(crate) fn withheld(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> bool {
    if invisible(document, annotation, view) {
        return true;
    }
    let drawn = displayed(document, annotation, view)
        && !hidden_by_optional_content(document, annotation, view.layers);
    !drawn && !present(document, annotation, view)
}

/// Whether Table 167's bit 3 applies to this annotation at all.
///
/// §12.5.3, Table 167, bit 3's third sentence:
///
/// > If the annotation does not contain any appearance streams this flag shall be ignored.
///
/// *Contain* is a question about the annotation dictionary, not about the state it is showing:
/// Table 170 makes `/N`, `/R` and `/D` "a single appearance stream or an appearance
/// subdictionary", so an annotation whose `/AS` selects nothing still contains the streams the
/// subdictionary holds. Anything that is not a stream anywhere under `/AP` is an annotation the
/// sentence is written for — including an `/AP` that is not a dictionary, and one that is empty.
///
/// The walk is one level deep because Table 170 is: an appearance subdictionary's values are
/// streams, and a dictionary nested inside one is not an appearance the clause defines.
fn contains_appearance_streams(document: &Document, annotation: &Dictionary) -> bool {
    let appearances = document.get_key(annotation, "AP");
    let Some(appearances) = appearances.as_dict() else {
        return false;
    };
    ["N", "R", "D"].iter().any(|key| {
        // not a repair: an absent appearance key is Null, the entry's absence, not a default value.
        let entry = appearances.get(key).cloned().unwrap_or(Object::Null);
        match document.resolve_as(&entry, StreamRole::Appearance) {
            resolved if resolved.as_stream().is_some() => true,
            resolved => resolved.as_dict().is_some_and(|states| {
                states.iter().any(|(_, state)| {
                    document
                        .resolve_as(state, StreamRole::Appearance)
                        .as_stream()
                        .is_some()
                })
            }),
        }
    })
}

/// The annotation's `/F`, with whatever §12.7.8 or §12.6.4.11 has said about it applied.
///
/// §12.7.8's Table 249: an imported `/F` "shall replace that of the F entry in the form's
/// corresponding annotation dictionary", and `/SetF` and `/ClrF` modify it — so where an FDF file
/// has said something about this widget's flags, that is the answer and the file's `/F` is what
/// it was applied to.
fn stated_flags(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> i64 {
    let stated = flags_as_stated(document, annotation);
    view.flags
        .map_or(stated, |change| change.applied_to(stated))
}

fn no_view(flags: i64, appearance: crate::view::Appearance) -> bool {
    let stated = flags & FLAG_NO_VIEW != 0;
    let inverted =
        flags & FLAG_TOGGLE_NO_VIEW != 0 && appearance != crate::view::Appearance::Normal;
    stated != inverted
}

/// What §12.5.3's `NoZoom` and `NoRotate` need to know about the view they are drawn into.
///
/// Both flags make an appearance's placement depend on something outside the file, which is why
/// they are carried in rather than read: the page's `/Rotate` is the file's, but the
/// magnification is the *reader's*, and `CLAUDE.md`'s rule 1 keeps interpretation a pure
/// function of the document and the view state.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ViewAdjust {
    /// The similarity §12.5.3 asks for, in default user space, or the identity.
    pub transform: Transform,
    /// Whether this annotation's placement depends on the *magnification* (§12.5.3's `NoZoom`).
    ///
    /// Reported even where no magnification was supplied, because that is exactly when a caller
    /// needs to know: it says "this page would look different if you told me the zoom", which is
    /// what makes a re-interpretation on zoom cost nothing on the 923 documents with no such
    /// annotation. `NoRotate` is *not* here — the page's `/Rotate` is in the file, so an
    /// annotation that only sets that flag is a pure function of the document as everything else
    /// is.
    pub view_dependent: bool,
}

impl Default for ViewAdjust {
    fn default() -> Self {
        Self {
            transform: Transform::IDENTITY,
            view_dependent: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ViewGeometry {
    /// §7.7.3.3's `/Rotate`, normalised to 0, 90, 180 or 270.
    pub rotate: u16,
    /// The page's `/MediaBox`, normalised so the first corner is the lower left.
    ///
    /// The *media* of §12.5.6.22, which is the one clause here that places an annotation against
    /// the sheet rather than against the page's own coordinates. It is the page's rather than the
    /// reader's, exactly as `rotate` is, and it is carried here for the same reason: it is
    /// geometry the annotation's placement needs and the annotation dictionary does not have.
    ///
    /// A box of no extent needs no special case and gets none: `/H` and `/V` are percentages of
    /// the media's dimensions, so nought per cent of nothing is nothing and the placement falls
    /// back to Table 194's `/Matrix` alone. That is what [`Self::default`] means — a caller that
    /// stated no page geometry — and `crate::page::Page` always states a real one.
    pub media_box: [f32; 4],
    /// Logical pixels per default user space unit — 1.0 at 100%.
    ///
    /// `None` is **not** 1.0: it is *nobody has said*, which is what every caller that renders a
    /// page at its own scale means, and under it `NoZoom` changes nothing. Treating an unstated
    /// magnification as 100% would make the corpus and the oracle assert a zoom nobody chose.
    pub magnification: Option<f32>,
}

impl ViewGeometry {
    /// §12.5.3's adjustment for one annotation, about the upper-left corner of its `/Rect`.
    ///
    /// > If the NoZoom flag is set, the annotation shall always maintain the same fixed size on
    /// > the screen and shall be unaffected by the magnification level at which the page itself
    /// > is displayed. Similarly, if the NoRotate flag is set, the annotation shall retain its
    /// > original orientation on the screen when the page is rotated (by changing the Rotate
    /// > entry in the page object; see 7.7.3, "Page tree").
    ///
    /// and the clause names the fixed point in the sentence after:
    ///
    /// > In either case, the annotation's position is defined by the coordinates of the
    /// > upper-left corner of its annotation rectangle, as defined by the Rect entry in the
    /// > annotation dictionary and interpreted in the default user space of the page.
    ///
    /// So this is a similarity about that corner, expressed in default user space and composed
    /// *before* the page's own transform — which is what makes it undo that transform's rotation
    /// and scale rather than adding to them. The `/Rect` itself is untouched, as the clause
    /// requires: "it shall not actually change the annotation's Rect entry".
    fn adjustment(self, flags: i64, rect: Option<[f32; 4]>) -> ViewAdjust {
        let no_zoom = flags & FLAG_NO_ZOOM != 0;
        let no_rotate = flags & FLAG_NO_ROTATE != 0;
        let unchanged = ViewAdjust {
            transform: Transform::IDENTITY,
            view_dependent: no_zoom,
        };
        if !no_zoom && !no_rotate {
            return ViewAdjust::default();
        }
        // No rectangle is no fixed point, and §12.5.3 defines the adjustment entirely in terms
        // of one — so an annotation with no usable `/Rect` gets no adjustment rather than one
        // pivoted about the origin, which would move it off the page.
        let Some(rect) = rect else {
            return unchanged;
        };
        // "the upper-left corner of its annotation rectangle": smallest x, greatest y, since
        // §7.9.5 lets a rectangle state its corners in either order.
        let (corner_x, corner_y) = (rect[0].min(rect[2]), rect[1].max(rect[3]));

        // The page turns default user space clockwise by `/Rotate`, so keeping the annotation
        // upright means turning it the same amount the other way. Written as matrices rather
        // than through a trigonometric function for the reason `base_transform` is: these four
        // are exact and a cosine of 90 degrees is not.
        let rotation = if no_rotate {
            match self.rotate {
                // (x, y) -> (-y, x)
                90 => Transform::new(0.0, 1.0, -1.0, 0.0, 0.0, 0.0),
                180 => Transform::new(-1.0, 0.0, 0.0, -1.0, 0.0, 0.0),
                // (x, y) -> (y, -x)
                270 => Transform::new(0.0, -1.0, 1.0, 0.0, 0.0, 0.0),
                _ => Transform::IDENTITY,
            }
        } else {
            Transform::IDENTITY
        };
        // A magnification of 2 draws every user unit twice as large, so an annotation that is to
        // come out its stated size is drawn half as large in the space that gets magnified.
        let scale = match self.magnification.filter(|_| no_zoom) {
            Some(magnification) if magnification.is_finite() && magnification > 0.0 => {
                Transform::scale(1.0 / magnification, 1.0 / magnification)
            }
            _ => Transform::IDENTITY,
        };
        ViewAdjust {
            transform: Transform::translate(-corner_x, -corner_y)
                .then(rotation)
                .then(scale)
                .then(Transform::translate(corner_x, corner_y)),
            view_dependent: no_zoom,
        }
    }
}

/// A point on the screen's drawing of an annotation, taken back to the default user space its
/// `/Rect` and `/QuadPoints` are stated in.
///
/// ISO 32000-2 §12.5.3 moves a `NoZoom` or `NoRotate` annotation without touching its rectangle —
/// "the positions of the other three corners of the annotation rectangle are different in the
/// altered user space than they were in the original user space" — and §12.5.5's rollover and
/// down appearances, like §12.6.3's trigger events, belong to "the annotation's active area",
/// which is where the annotation is shown. So a hit test maps the point through the inverse of
/// the same [`ViewGeometry::adjustment`] the drawing applies, with [`view_flags`]'s subtype
/// readings, and then tests the unaltered region (ADR 3414). A transform with no inverse — a
/// magnification of nought, which [`ViewGeometry::adjustment`] already declines — leaves the
/// point where it is.
pub(crate) fn unaltered_point(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
    geometry: ViewGeometry,
    (x, y): (f32, f32),
) -> (f32, f32) {
    let flags = view_flags(document, annotation, view);
    let adjust = geometry.adjustment(flags, rectangle(document, annotation, "Rect"));
    adjust.transform.invert().map_or((x, y), |inverse| {
        let point = inverse.apply(Point::new(x, y));
        (point.x, point.y)
    })
}

/// Whether §12.5.3's flags let the pointer reach this annotation at all.
///
/// **Three of Table 167's bits say it, and each says it differently.** ISO 32000-2 §12.5.3, on
/// Hidden:
///
/// > If set, do not render the annotation or allow it to interact with the user, regardless of
/// > its annotation type or whether an annotation handler is available.
///
/// on `NoView`:
///
/// > If set, do not render the annotation on the screen or allow it to interact with the user.
///
/// and on `ReadOnly`, which is about **nothing else**:
///
/// > If set, do not allow the annotation to interact with the user. The annotation may be
/// > rendered or printed (depending on the settings of the NoView and Print flags) but should
/// > not respond to mouse clicks or change its appearance in response to mouse motions. This
/// > flag shall be ignored for widget annotations; its function is subsumed by the ReadOnly flag
/// > of the associated form field
///
/// That last exception is stated and applied: a widget's own `/F` bit 7 means nothing, and what
/// governs a widget is Table 226's field flag.
///
/// **Deliberately not [`decide`]**, which answers a different question. An annotation may render
/// nothing because it has no appearance stream and no clause states one, and still have an
/// activation region a pointer enters: §12.5.6.5's link is the standing example, and Table 197's
/// events belong to every annotation dictionary. Gating §12.6.3 on *whether ink appeared* would
/// switch off a document's own trigger events for the annotations that are only regions.
///
/// `Invisible` is not here, and Table 167 is why: it governs an annotation whose type is not one
/// this document defines, and it is about rendering an unknown subtype rather than interaction.
#[must_use]
pub(crate) fn interacts(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> bool {
    interacts_under(document, annotation, view, None)
}

/// [`interacts`], with a script's `readonly` on a widget's field where the view state holds one.
///
/// `scripted` replaces the field's bit 1 as the file and an import state it, since a script's
/// property stands over the file's flag (ADR 1603); the annotation's own bits are read either
/// way, so a script's `readonly = false` does not show a hidden widget. ADR 3413.
///
/// Neither `ReadOnly` is read where [`crate::view::AnnotationView::past_read_only`] holds: the
/// reader's level for [`crate::restriction::Operation::ChangeReadOnly`] is not `on`, and the
/// interaction the flag withholds is the restriction the reader lifted (ADR 4007).
#[must_use]
pub(crate) fn interacts_under(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
    scripted: Option<bool>,
) -> bool {
    // not a repair: whether a script has said the field read only is a viewer's state, not a value
    // the file states.
    present(document, annotation, view)
        && !(is_widget(document, annotation)
            && !view.past_read_only
            && scripted.unwrap_or_else(|| field_read_only(document, annotation, view)))
}

/// Whether an annotation is there for a person at all: every bit of [`interacts`] but a widget's
/// field `ReadOnly`.
///
/// **The difference is Table 227's own definition.** The field's flag says its widgets "should
/// not interact with the user; that is, they should not respond to mouse clicks nor change their
/// appearance in response to mouse motions" — the pointer, named twice. A widget of a read-only
/// field is still drawn, still read, and still a field: the keyboard's focus reaches it
/// (§12.5.1), an assistive technology announces it as read-only, and a click on it is refused by
/// name rather than dropped (trap 5). `Hidden`, `NoView`, a non-widget's own `ReadOnly` and a
/// watermark withdraw the annotation from all of that, and are this function. ADR 3413.
#[must_use]
pub(crate) fn present(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> bool {
    // §12.5.6.22 states a fourth suppression, for one subtype and whatever its flags say:
    //
    // > Watermark annotations shall have no popup window nor other interactive elements.
    //
    // So a watermark's rectangle is not a region a press lands on, a hover chooses no appearance
    // over, and no trigger is raised from; `crate::popup` keeps the first half of the sentence.
    // ADR 1057.
    if is_watermark(document, annotation) {
        return false;
    }
    if hidden_by_optional_content(document, annotation, view.layers) {
        return false;
    }
    let stated = flags_as_stated(document, annotation);
    let flags = view
        .flags
        .map_or(stated, |change| change.applied_to(stated));
    if hidden(flags, view) {
        return false;
    }
    // **`NoView` and `ToggleNoView` together do not suppress interaction**, and that is a
    // derivation rather than a reading of a second sentence. Table 167 states the pair's effect
    // as "causing the annotation to be visible when the mouse pointer hovers over the
    // annotation" — an effect conditioned on the hover being *noticed*. An annotation the
    // pointer cannot land on never leaves `Appearance::Normal`, so `NoView` would never be
    // inverted and bit 9 could not mean anything at all. What the pair asks for is an annotation
    // that appears under the cursor, which is exactly an annotation whose region is live.
    if flags & FLAG_NO_VIEW != 0 && flags & FLAG_TOGGLE_NO_VIEW == 0 {
        return false;
    }
    view.past_read_only || flags & FLAG_READ_ONLY == 0 || is_widget(document, annotation)
}

/// Whether Table 167 bit 7, `ReadOnly`, is set on a non-widget annotation, under the change an
/// import made to its `/F`. The row has a widget's bit 7 ignored, its function taken by the field's
/// own `ReadOnly`, so it is `false` there and Table 227 answers instead (ADR 4007).
pub(crate) fn read_only(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> bool {
    let stated = flags_as_stated(document, annotation);
    let flags = view
        .flags
        .map_or(stated, |change| change.applied_to(stated));
    flags & FLAG_READ_ONLY != 0 && !is_widget(document, annotation)
}

/// Whether §8.11.3.3 hides this annotation under the configuration `layers` describes.
///
/// > If an annotation contains an OC entry, it shall be visible for screen or print only if the
/// > flags have the appropriate settings and the group or membership dictionary indicates it
/// > shall be visible.
///
/// An annotation that is not visible is not there for interaction either. §8.11.3.1, NOTE 2:
///
/// > Tools to select and move annotations need to honour the current on-screen visibility of
/// > annotations when performing cursor tracking and mouse-click processing.
///
/// So the interaction §12.5.3's `Hidden` withdraws — a press, a hover, the focus — is withdrawn
/// by the same visibility here. A visibility expression past the bound or malformed is answered as the
/// interpreter answers it, visible, and it is the interpreter that reports it. `None` for a
/// document with no `/OCProperties`, which §8.11.4.2 makes ignore every `/OC`. ADR 3966.
pub(crate) fn hidden_by_optional_content(
    document: &Document,
    annotation: &Dictionary,
    layers: Option<&crate::optional_content::OptionalContent>,
) -> bool {
    let (Some(layers), Some(oc)) = (layers, annotation.get("OC")) else {
        return false;
    };
    layers.visibility(document, oc) == crate::optional_content::Visibility::Hidden
}

/// Whether Table 167 bit 8, `Locked`, is set, under the change an import made to its `/F`.
///
/// ISO 32000-2 §12.5.3, Table 167, bit 8:
///
/// > (PDF 1.4) If set, do not allow the annotation to be deleted or its properties (including
/// > position and size) to be modified by the user.
///
/// Unlike bit 7 the row makes no exception for a widget, so none is made here (ADR 8125).
pub(crate) fn locked(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> bool {
    let stated = flags_as_stated(document, annotation);
    let flags = view
        .flags
        .map_or(stated, |change| change.applied_to(stated));
    flags & FLAG_LOCKED != 0
}

fn is_widget(document: &Document, annotation: &Dictionary) -> bool {
    document
        .get_key(annotation, "Subtype")
        .as_name()
        .is_some_and(|subtype| subtype.as_bytes() == b"Widget")
}

/// Whether the field a widget belongs to sets Table 227's bit 1, `ReadOnly`, in the file or as
/// §12.7.8's import left it.
///
/// Table 167's bit 7 hands a widget's interaction to this flag, its function being "subsumed" by
/// the field's, and ISO 32000-2 §12.7.4.1, Table 227, says
/// what the field's flag asks of the widget:
///
/// > If set, an interactive PDF processor shall not allow a user to change the value of the
/// > field. Additionally, any associated widget annotations should not interact with the user;
/// > that is, they should not respond to mouse clicks nor change their appearance in response to
/// > mouse motions.
///
/// `/Ff` is one of Table 226's inheritable entries, so it is read up `/Parent`; an import's
/// `/Ff`, `/SetFf` and `/ClrFf` are Table 249's statements over that same word. A script's
/// `readonly` is the view state's, keyed by field name, and reaches here as [`interacts_under`]'s
/// `scripted` (ADR 3413).
fn field_read_only(
    document: &Document,
    widget: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> bool {
    // Table 226: `/Ff` is "Default value: 0"; one of another type is read as that default.
    let inherited = crate::inheritance::Inherited::of(document, widget);
    let stated = inherited.integer(document, "Ff").unwrap_or_else(|| {
        if !inherited.get(document, "Ff").is_null() {
            document.record_repair(
                &crate::repair::FIELD_ENTRY_UNUSABLE,
                pdf_syntax::Site::WholeFile,
            );
        }
        0
    });
    let flags = match view.value {
        crate::view::FieldValue::Imported { flags, .. }
        | crate::view::FieldValue::Edited { flags, .. } => flags.applied_to(stated),
        _ => stated,
    };
    flags & 1 != 0
}

/// Whether this is one of §12.5.6.22's watermark annotations, the subtype that "shall have no
/// popup window nor other interactive elements".
pub(crate) fn is_watermark(document: &Document, annotation: &Dictionary) -> bool {
    document
        .get_key(annotation, "Subtype")
        .as_name()
        .is_some_and(|subtype| subtype.as_bytes() == b"Watermark")
}

/// Decides what, if anything, an annotation contributes to the page.
///
/// `view` carries what the viewer's state says about this annotation and nothing about the
/// document; [`crate::view::AnnotationView::default`] is what every annotation gets in a
/// document nothing has interacted with, and produces the file's own answer to all four
/// questions.
///
/// `hidden_by_action` being `Some(false)` is §12.6.4.11's hide action with `/H false`. The
/// clause makes the two the same bit — the action "hides or shows one or more annotations on
/// the screen by setting or clearing their Hidden flags" — so an action that clears it beats
/// what the file wrote, and this program clears it for the session rather than in the file.
/// `NoView` is deliberately *not* covered: Table 167 makes it a separate bit about the device
/// rather than about the annotation's state, and §12.6.4.11 names only the Hidden flag.
pub(crate) fn decide(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
    geometry: ViewGeometry,
    fonts: &crate::variable_text::LayoutFonts<'_>,
) -> Decision {
    let mut decision = decided(
        document,
        annotation,
        view,
        target_media(view, geometry.media_box),
        fonts,
    );
    // §12.5.3's two view-dependent flags, applied once and to the whole annotation. Read here
    // rather than inside each construction because the clause's own sentence is about the
    // annotation rather than about its appearance, and because the fixed point it pivots about
    // is `/Rect`'s corner, which both paths already have.
    if let Decision::Draw { adjust, .. } = &mut decision {
        // The flags Table 167 has in force here, which two subclauses decide by subtype as well
        // as by `/F`; `view_flags` carries both readings and their argument.
        let flags = view_flags(document, annotation, view);
        *adjust = geometry.adjustment(flags, rectangle(document, annotation, "Rect"));
    }
    decision
}

/// §12.5.6.22's target media: the sheet where one is known, and the page's media box otherwise.
///
/// Table 193 states both branches and which is which:
///
/// > If the dimensions of the target media are not known at the time of drawing, drawing shall be
/// > done relative to the dimensions specified by the page's MediaBox entry
///
/// and §12.5.6.22 puts a screen in the second branch by name — "\[w]hen displaying a watermark
/// annotation on-screen, interactive PDF processors shall use the dimensions of the media box ...
/// so that the scroll and zoom behaviour is the same as for other annotations". So the media box
/// is not a fallback this crate chose; it is what the clause requires of every caller that is not
/// printing, and of a caller that is printing onto a sheet whose size nobody stated.
///
/// # What the substitution is, and what it is not
///
/// It is the clause's dimensions and nothing else. The sentence after the two bullets —
///
/// > given a matrix B that maps a scaled and rotated page into the default user space, a new
/// > matrix shall be computed that cancels out B and translates the origin of the media (e.g.,
/// > printed page) to the origin of the default user space
///
/// — is a cancellation whose first two terms are the identity for every caller this program has:
/// a page is placed on the sheet at its own size and its own orientation, so B scales nothing and
/// rotates nothing, and what is left is the translation between two origins. That is why the
/// paper arrives as a *rectangle in default user space* rather than as a width and a height: its
/// corner is the media origin the sentence names, and the arithmetic in [`fixed_print`] measures
/// Table 194's percentages from it exactly as it measures them from the media box's corner.
///
/// **The two bullets after the EXAMPLE are the cases where B stops being the identity**, and
/// they are what [`crate::view::TargetMedia::page_scale`] carries:
///
/// > When page tiling is selected in a PDF processor (that is, a single PDF page is printed on
/// > multiple pages), watermark annotations shall be printed at the specified size and position
/// > on each page to ensure that the content of the watermark annotation is present and legible
/// > on each printed page.
///
/// > When n -up printing is selected (that is, multiple PDF pages are printed on a single page),
/// > the annotations shall be printed at the specified size and shall be positioned as if the
/// > dimensions of the printed page were limited to a single portion of the page. This ensures
/// > that any content of the watermark annotation does not overlap content from other pages,
/// > thus rendering it illegible.
///
/// Both say **at the specified size**, and n-up says which rectangle the position is measured
/// against — "a single portion of the page", which is the cell rather than the sheet. So a
/// caller composing either states the cell as the media, in the page's own space, and the factor
/// the page was scaled by to reach it; [`fixed_print`] divides by that factor, which is what
/// cancelling B means for a page this program places without rotating. ADRs 1179, 1204.
fn target_media(
    view: crate::view::AnnotationView<'_>,
    media_box: [f32; 4],
) -> crate::view::TargetMedia {
    match (view.purpose, view.paper) {
        (Purpose::Print, Some(paper)) => paper,
        _ => crate::view::TargetMedia::unplaced(media_box),
    }
}

/// [`decide`] without §12.5.3's view-dependent flags, which it applies to whatever this returns.
///
/// `media` is §12.5.6.22's target media and how the page sits on it; see [`fixed_print`].
fn decided(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
    media: crate::view::TargetMedia,
    fonts: &crate::variable_text::LayoutFonts<'_>,
) -> Decision {
    let subtype = document
        .get_key(annotation, "Subtype")
        .as_name()
        .map_or_default(|name| name.as_bytes().to_vec());

    // §12.5.6.14: a popup is the window belonging to some *other* annotation, opened in
    // response to that one. It is never part of the page's own rendering, so its absence
    // is not a gap.
    if subtype == b"Popup" {
        return Decision::Nothing;
    }

    if !displayed(document, annotation, view) {
        return Decision::Nothing;
    }
    if invisible(document, annotation, view) {
        return Decision::Nothing;
    }

    // Table 166 makes `/Subtype` required, and a report that begins with an empty name reads as
    // a colon with nothing before it — which `issue7446.pdf` would produce. Naming the absence
    // is the whole of the rule: no subtype means no subtype clause, and a
    // clause is what every construction in `crate::appearance` reads.
    let name = if subtype.is_empty() {
        "an annotation with no /Subtype".to_owned()
    } else {
        String::from_utf8_lossy(&subtype).into_owned()
    };
    let stated_rect = rectangle(document, annotation, "Rect");

    // §12.5.6.6, and it is the one place a *reader's* statement outranks a stored appearance
    // stream. Table 177 makes the file's own `/AP` decisive over its `/DA` — Issue #42 (published
    // on pdf-issues.pdfa.org) strikes `, if present,`, so the row reads *The annotation
    // dictionary's AP entry shall take precedence over the DA entry* — which is a precedence
    // between two things the **file** says about the same text. A person who retyped the note
    // has changed that text, so the stored stream no longer describes this annotation at
    // all, and §12.5.6.6 states where its appearance comes from instead: "12.7.4.3, 'Variable
    // text', describes the process of using these entries to generate the appearance of the text
    // in these annotations". The construction is that process, so the stream is set aside and the
    // appearance is generated.
    //
    // A `/Rect` of no area does not stop it, for the reason the `Normal::Absent` arm below
    // states at length: `FreeText` is one of [`crate::appearance::bounded_by_rect`]'s six, so
    // Table 177's `/CL` reaches the page whatever `/Rect` says, and the value is clipped to the
    // box it is laid out in rather than to a `/BBox`. One question, one answer, in both places.
    if let Some(decision) = stored_set_aside(
        document,
        annotation,
        &subtype,
        &name,
        stated_rect,
        view,
        fonts,
    ) {
        return decision;
    }

    let (source, stored, state) = match stored_appearance(document, annotation, view) {
        Normal::Stream(source, stream, state) => (source, stream, state),
        Normal::Absent => {
            // Table 167's `Invisible` row is the whole of what a reader owes an annotation whose
            // type this document does not define, and both of its sentences are answered here.
            // The flag *set* is the branch above; the flag **clear** is this one:
            //
            // > If clear, render such an unknown annotation using an appearance stream specified
            // > by its appearance dictionary, if any (see 12.5.5, "Appearance streams").
            //
            // There is no appearance dictionary on this path, so *if any* is the sentence's own
            // answer: nothing is to be rendered and nothing is owed. Reporting instead would
            // claim this reader fell short where no reader could draw more, and the report it
            // produced said "its clause states no geometry" — a claim about a clause a subtype
            // outside Table 171 does not have.
            //
            // **An annotation with no `/Subtype` at all is deliberately not this case.** Table
            // 166 makes the entry required, so such a file has broken a rule rather than named a
            // type nobody recognises, and `issue7446.pdf`'s report stays.
            //
            // Errata Collection 3's Issue #1 is what puts the two sentences together: it takes
            // §12.5.1's "expected behaviour for all annotation types that it does not recognise"
            // off §12.5.2 and points it at §12.5.5 and at this row's first two flags.
            if !subtype.is_empty() && !STANDARD_SUBTYPES.contains(&subtype.as_slice()) {
                return Decision::Nothing;
            }
            // With no stored stream there is nothing whose own box could stand in for a missing
            // rectangle, and every construction in `crate::appearance` is written into one. So
            // this is where a `/Rect` Table 166 makes required is still refused.
            let Some(rect) = stated_rect else {
                return Decision::Unsupported(format!("{name}: no usable /Rect"));
            };
            // **A `/Rect` covering no area stops only the constructions `/Rect` places.** The rule
            // below — an annotation covering no area cannot show anything — is
            // §12.5.5's arithmetic, which scales a *stored* stream's transformed `/BBox` onto
            // `/Rect`; a construction goes through none of it. Six subtypes state their marks
            // "in default user space" instead, and
            // [`crate::appearance::bounded_by_rect`] is that list and the clauses for it: a
            // `/Rect` that does not contain what `/QuadPoints`, `/L`, `/Vertices`, `/InkList` or
            // `/CL` states is a bounding box the writer got wrong, and a `/Rect` of no area at
            // all is that same file one step further. `sumatrapdf-LINK-1618-0.pdf` states
            // thirteen of them on page one — six `Underline`, two `Squiggly`, two `Highlight`, a
            // `StrikeOut`, a `Line` and a `PolyLine`, each with its quadrilaterals, endpoints or
            // vertices whole and its `/Rect` written as a point — and dropping them here would
            // draw them nowhere and **report them nowhere**, which is trap 5's own shape. ADR
            // 0825.
            let rect = match anchored_icon(&subtype, rect) {
                Some(square) => square,
                None if is_empty(rect) && crate::appearance::bounded_by_rect(&subtype) => {
                    return Decision::Nothing;
                }
                None => rect,
            };
            return construct(document, annotation, &subtype, &name, rect, view, fonts);
        }
        Normal::StateNotDefined => return Decision::Nothing,
        Normal::NoState => return Decision::Unsupported(no_state(&name)),
    };

    // §12.5.5's algorithm maps the appearance's transformed bounding box onto `/Rect`, and the two
    // are the same kind of thing: a box in a coordinate space. **A missing operand makes the map
    // the identity, whichever operand it is.** No `/BBox` means §12.7.4.3's
    // default box, which is `/Rect`'s dimensions at the origin (ADR 0113); this is the same rule
    // the other way: no `/Rect`, so the appearance's own box, mapped through its `/Matrix`, is
    // where it goes.
    //
    // `issue14438.pdf` is the witness, and what it settles is which entry to *name*: four of its
    // ink annotations state no `/Rect` at all and appearance streams whose `/BBox` is
    // `[0 0 0 0]`, so the file has stated an appearance covering no area. That draws nothing by
    // the file's own arithmetic, which is Table 166's excuse rather than a gap — and reporting a
    // missing rectangle for it named the one entry that could not have changed the picture.
    let matrix = matrix(document, &stored.dict);
    let stated_bbox = rectangle(document, &stored.dict, "BBox");
    let rect = match (stated_rect, stated_bbox) {
        (Some(rect), _) => rect,
        (None, Some(bbox)) => transformed(bbox, matrix),
        (None, None) => return Decision::Unsupported(format!("{name}: no usable /Rect")),
    };
    let shape_faults = shape_faults(document, annotation, &stored.dict, &name);
    // An annotation covering no area cannot show anything, whether its appearance is stored or
    // constructed, and §12.5.5's algorithm is why: it scales the appearance's transformed
    // `/BBox` onto `/Rect`, and a scale onto no extent leaves no mark whatever the stream draws.
    //
    // **Table 166's excuse is narrower than this condition and is not what supplies it.** The
    // `/AP` row frees
    // a writer for "[a]nnotations where the value of the Rect key consists of an array where the
    // value at index 1 is equal to the value at index 3 and the value at index 2 is equal to the
    // value at index 4" — a *point*, and its own NOTE says that bullet "was changed from 'or' to
    // 'and' in this document to match requirements in other published ISO PDF standards (such as
    // PDF/A)". [`is_empty`] is the 'or'. Errata Collection 3's Issue #124 renumbers those four
    // indices from zero and leaves the rectangle they describe unchanged.
    if is_empty(rect) {
        return Decision::Nothing;
    }

    // §8.10.2 makes `/BBox` required of a form `XObject`, and §12.5.5's algorithm starts by
    // transforming it — so a stream without one states no box to map onto `/Rect`, and the
    // only transform left is the identity.
    //
    // The box used instead is the one the standard itself states for an appearance stream, in
    // the one place it states any: §12.7.4.3, on the form dictionary a processor builds for a
    // field's appearance.
    //
    // > The lower-left corner of the bounding box ( BBox ) is set to coordinates (0, 0) in the
    // > form coordinate system. The box's top and right coordinates are taken from the
    // > dimensions of the annotation rectangle (the Rect entry in the widget annotation
    // > dictionary).
    //
    // That sentence is written for a *constructed* appearance and is applied here to a stored
    // one that omits the entry, which is an extension of it rather than a reading — recorded as
    // such, and reported, because §8.10.2 makes `/BBox` required and a stream whose marks lie
    // outside this box will still draw nothing. What makes it the right extension is that the
    // alternative is a refusal, and a refusal throws away the whole annotation — background,
    // border and all — over an entry §12.5.5 needs only for a *scale*.
    //
    // `checkbox-bad-appearance.pdf` is the corpus's one witness: its check box's `/AP` draws
    // `(4)` in ZapfDingbats at `0 0 Td`, which under this box is the tick's own corner and
    // under any other reading is the corner of the page.
    let bbox = bbox_or_the_rectangle(document, stated_bbox, rect);
    let missing_bbox = stated_bbox
        .is_none()
        .then(|| format!("{name}: appearance stream has no /BBox"));

    // §12.7.4.3 by way of Table 224's `/NeedAppearances`, and ADR 4342's repair: see
    // [`stored_or_constructed`].
    let mut owed = joined([shape_faults, missing_bbox]);
    // §12.7.4.3 by way of Table 224's flag, or ADR 4342's repair, asked in that order and the
    // repair only of a stream `/AS` did not select from states: a button's.
    let splice = if crate::appearance::regenerates(document, annotation, &subtype, view.value) {
        Some(Splice::Regenerate)
    } else if state.is_none()
        && crate::appearance::repairs(document, annotation, &subtype, &stored, view.value)
    {
        Some(Splice::Repair)
    } else {
        None
    };
    let (content, regenerated_owed, repaired) =
        stored_or_constructed(document, annotation, splice, &stored, bbox, view, fonts);
    owed = owed.or_else(|| regenerated_owed.map(|detail| format!("{name}: {detail}")));
    let by_value = state_from_the_value(document, annotation, view, &name, state.as_deref());
    let repaired = joined([by_value, repaired.map(|detail| format!("{name}: {detail}"))]);

    // Asked once the fate of the stored bytes is known, because the two fates price the
    // question differently — see [`appearance_damage`].
    let damaged = appearance_damage(document, &stored, &name, &content);

    // §12.5.6.22's transformed annotation rectangle, which is *only* the rectangle steps 2 and 3
    // of §12.5.5 are run against — see [`fixed_print`] for why the substitution stops there and
    // reaches neither the box above nor §12.5.3's fixed point below.
    // not a repair: the rectangle this program transformed, or the stated one when no
    // transformation applies, not a value the file states.
    let placed = fixed_print(document, annotation, &subtype, rect, media).unwrap_or(rect);

    Decision::Draw {
        adjust: ViewAdjust::default(),
        highlight: pressed_mark(document, annotation, view, rect),
        repaired,
        appearance: Box::new(Appearance {
            transform: placement(bbox, matrix, placed),
            bbox: Some(bbox),
            // §12.5.2 and Table 166: a stored stream states its own *transparency*, so the
            // annotation's `/ca` and `/CA` are not applied to it — and a regenerated one is
            // still that stream, with one region of its marks rewritten. `/BM` is the entry
            // that is *not* like those two; see [`blend_mode`].
            fill_alpha: 1.0,
            stroke_alpha: 1.0,
            blend: blend_mode(document, annotation),
            content,
            source: source.map(|named| document.place_of(named).0),
            state,
            damaged,
        }),
        owed,
    }
}

/// Why a stored widget appearance's `/Tx` region is laid out again from the field's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Splice {
    /// §12.7.4.3 by way of Table 224's `/NeedAppearances`, or a value this program replaced.
    Regenerate,
    /// ADR 4342: a stored `/V` the stream shows none of.
    Repair,
}

/// The content a stored widget appearance is drawn with: the stream as stored, or spliced from the
/// field's value where §12.7.4.3 by way of Table 224's `/NeedAppearances` has it laid out, with
/// what the splice owed and, for ADR 4338 point 3's repair, what was repaired.
///
/// For the field types whose text is "not known until viewing time", the writer has said the
/// stored stream may not match the value, so the stream's `/Tx` marked-content region is rewritten
/// in place. Everything outside it is the file's own artwork and stays, which is what makes this a
/// splice rather than a second construction — see `crate::appearance::regenerate`. A stored `/V`
/// whose stream shows none of it is a writer that owed Table 224's flag, and the stream is
/// spliced as if the flag were set, out loud (`crate::appearance::repairs`, ADR 4342).
fn stored_or_constructed(
    document: &Document,
    annotation: &Dictionary,
    splice: Option<Splice>,
    stored: &Arc<Stream>,
    bbox: [f32; 4],
    view: crate::view::AnnotationView<'_>,
    fonts: &crate::variable_text::LayoutFonts<'_>,
) -> (Content, Option<String>, Option<String>) {
    let repairing = splice == Some(Splice::Repair);
    if splice.is_some()
        && let Some(regenerated) =
            crate::appearance::regenerate(document, annotation, stored, bbox, view, fonts)
    {
        let content = Content::Constructed {
            bytes: regenerated.content,
            resources: regenerated.resources,
        };
        let repaired = (repairing && regenerated.laid_out).then(|| {
            "its stored appearance showed none of the field's /V, which Table 224's \
             NeedAppearances was owed for, so it was constructed from /V (§12.7.4.3)"
                .to_owned()
        });
        return (content, regenerated.report, repaired);
    }
    (Content::Stored(Arc::clone(stored)), None, None)
}

/// Whether the file states the annotation's value and no `/AS`, so that no entry of its own names
/// the appearance state it shows.
fn names_no_state(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> bool {
    matches!(view.value, crate::view::FieldValue::Stored)
        && document.get_key(annotation, "AS").as_name().is_none()
}

/// What is said of a button whose field's value chose its appearance because no `/AS` did
/// (ADR 9798). The page shows the button the file means; the entry Table 166 requires is still
/// missing, and a reader that asks for it draws nothing.
///
/// `state` is the name the stream was chosen by, which only a state dictionary has: chosen where
/// the file states no `/AS`, it was chosen by a value.
fn state_from_the_value(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
    name: &str,
    state: Option<&str>,
) -> Option<String> {
    let state = state.filter(|_| names_no_state(document, annotation, view))?;
    Some(format!(
        "{name}: /AP states appearances by state and no /AS names one, which Table 166 requires \
         there, so the field's value selects {state} (§12.7.5.2.3)"
    ))
}

/// The report for [`Normal::NoState`]: Table 166's `/AS` absent where `/AP` keys by state.
fn no_state(name: &str) -> String {
    format!(
        "{name}: /AP states appearances by state and no /AS names one, which Table 166 requires \
         there, so nothing is drawn"
    )
}

/// What a stored appearance's placement read past, said beside what is drawn (ADR 3416).
///
/// Two entries written in a shape the standard does not admit, each read as a reader must: a
/// `/Rect` that is not §7.9.5's four numbers is no rectangle, so the appearance is placed by its
/// own box as for an absent one; a `/Matrix` that is not Table 93's six numbers is the identity
/// the table states for an absent one. An *absent* `/Rect` is not said, for the reason
/// `issue14438.pdf` gives in [`decided`]: there it decides nothing a reader sees.
fn shape_faults(
    document: &Document,
    annotation: &Dictionary,
    form: &Dictionary,
    name: &str,
) -> Option<String> {
    let rect = malformed::<4>(document, annotation, "Rect").then(|| {
        format!("{name}: /Rect is not four numbers, so the appearance is placed by its /BBox")
    });
    let matrix = malformed::<6>(document, form, "Matrix").then(|| {
        format!("{name}: the appearance's /Matrix is not six numbers and is read as the identity")
    });
    joined([rect, matrix])
}

/// Several reports about one annotation as one, in order; `None` where there is none.
fn joined<const N: usize>(reports: [Option<String>; N]) -> Option<String> {
    reports
        .into_iter()
        .flatten()
        .reduce(|said, more| format!("{said}; {more}"))
}

/// The decision for an annotation whose stored stream no longer describes it, or `None` for one
/// whose stream stands.
///
/// Three cases, one reason: the stored stream is the producer's picture of something this view
/// state has since changed, so the appearance is constructed anew on [`construct`]'s path. A
/// §12.5.6.6 free text a person retyped is the first, for the reason [`decided`] states at length.
/// A widget whose script set a property its appearance draws is the second: Table 191's `/MK` is
/// what "shall be used in constructing a dynamic appearance stream", and the script has changed it
/// (ADR 1617). A rich media annotation whose activation stands with a view naming Table 344's
/// `/Snapshot` is the third: the image is displayed "in place of the current artwork" (ADR 3889).
fn stored_set_aside(
    document: &Document,
    annotation: &Dictionary,
    subtype: &[u8],
    name: &str,
    stated_rect: Option<[f32; 4]>,
    view: crate::view::AnnotationView<'_>,
    fonts: &crate::variable_text::LayoutFonts<'_>,
) -> Option<Decision> {
    let retyped = view.contents.is_some() && subtype == b"FreeText";
    let scripted = !view.scripted.is_empty()
        && subtype == b"Widget"
        && crate::appearance::constructs_for_script(document, annotation, view.scripted);
    // §13.7.2.3.5: while the activation that invoked a rich media view stands, "the image it
    // describes shall be displayed in place of the current artwork" — the stored normal
    // appearance, which Table 333 has "for the initial display of the annotation". Set aside only
    // where the view names an image, so that a state saying so of a view without one leaves the
    // file's appearance standing (ADR 3889).
    let snapshot = view.snapshot
        && subtype == b"RichMedia"
        && crate::media::rich_media::invoked_view(document, annotation)
            .is_some_and(|view| view.snapshot.is_some());
    if !retyped && !scripted && !snapshot {
        return None;
    }
    Some(match stated_rect {
        Some(rect) => construct(document, annotation, subtype, name, rect, view, fonts),
        None => Decision::Unsupported(format!("{name}: no usable /Rect")),
    })
}

/// Constructs an appearance for an annotation that has none, and places it.
///
/// The constructed stream is written in the page's own default user space, so its `/BBox` *is*
/// the annotation's `/Rect` and §12.5.5's algorithm reduces to the identity — which is worth
/// stating because it is the reason this path needs no second placement rule. The `/BBox` still
/// clips, which is §8.10.2 doing what §12.5.5 relies on: an appearance is "a self-contained
/// content stream that shall be rendered inside the annotation rectangle".
fn construct(
    document: &Document,
    annotation: &Dictionary,
    subtype: &[u8],
    name: &str,
    rect: [f32; 4],
    view: crate::view::AnnotationView<'_>,
    fonts: &crate::variable_text::LayoutFonts<'_>,
) -> Decision {
    // §12.5.6.14: a popup is the window belonging to some *other* annotation, and §12.5.6.24's
    // projection is a measurement inside an activated 3D model — clause 13, which principle 5
    // excludes. Table 166 names both, with `Link`, as the subtypes a writer need not give an
    // appearance dictionary at all.
    if subtype == b"Projection" {
        return Decision::Nothing;
    }

    // A `Screen` with no appearance stream draws nothing and reports nothing. §12.5.6.18 once
    // said so in the prose after Table 190 ("If AP is not present, the screen annotation shall not
    // have a default visual appearance and shall not be printed."), and Errata Collection 3, issue
    // 42, strikes that sentence; what remains states no artwork for the subtype, so drawing nothing
    // is this reader's choice for an annotation whose clause gives it none (ADR 0901 as qualified
    // by ADR 2818). Reporting it as unsupported would claim an owed appearance the clause no longer
    // describes. The clause's `/P` bullet binds a processor performing a rendition action, which
    // A254 and ADR 1960 brought into scope; it is answered there, not on this path.
    if subtype == b"Screen" {
        return Decision::Nothing;
    }

    let constructed =
        crate::appearance::construct(document, annotation, subtype, view, rect, fonts);
    let owed = constructed.report.map(|detail| format!("{name}: {detail}"));
    let Some(content) = constructed.content else {
        return match owed {
            Some(detail) => Decision::Unsupported(detail),
            None => Decision::Nothing,
        };
    };

    // Table 166: `/CA` is the opacity for stroking "all visible elements of the annotation in
    // its closed state, including its background and border", and `/ca` the same for
    // nonstroking — "If a ca entry is not present in this dictionary, then the value of this CA
    // entry shall also be used for nonstroking operations as well."
    let stroke_alpha = opacity(document, annotation, "CA");
    Decision::Draw {
        adjust: ViewAdjust::default(),
        highlight: pressed_mark(document, annotation, view, rect),
        repaired: None,
        appearance: Box::new(Appearance {
            transform: Transform::IDENTITY,
            // §8.10.2's box is a *form XObject's*, and a construction is not one: the clause
            // that states this subtype's geometry is what decides whether `/Rect` bounds it.
            bbox: constructed.bounded.then_some(rect),
            // not a repair: ISO 32000-2 §12.5.2 (Table 166) defaults an absent /CA to 1.0; a
            // present value of the wrong type or range is `opacity`'s, not this default's.
            fill_alpha: opacity(document, annotation, "ca")
                .or(stroke_alpha)
                .unwrap_or(1.0),
            stroke_alpha: stroke_alpha.unwrap_or(1.0),
            blend: blend_mode(document, annotation),
            content: Content::Constructed {
                bytes: content,
                resources: constructed.resources,
            },
            // A construction is this program's bytes: there is no object for Table 357's
            // `/Stm` to name.
            source: None,
            state: None,
            // Written here from the annotation's own entries, so there is no stream that could
            // have been short of anything.
            damaged: None,
        }),
        owed,
    }
}

/// Where a stored appearance stream stopped decoding, if it did (§7.8.2, §12.5.5).
///
/// §12.5.5 says what the thing is, and that is the whole argument:
///
/// > Each appearance stream is a form XObject (see 8.10, "Form XObjects"): a self-contained
/// > content stream that shall be rendered inside the annotation rectangle.
///
/// So §7.8.2's rule reaches it: a prefix of a sequence of instructions is a shorter sequence of
/// the same kind, the prefix is drawn, and the shortfall is named.
///
/// **What the question may cost depends on what happens to the bytes, which is why `content` is
/// an argument** (ADR 0723). A stream the drawing will read — [`Content::Stored`] — answers for
/// itself: held whole, its damage is known without reading it
/// (`NestedContent::stated_damage`), and pumped through a window because the decoded-stream
/// memo declined it, the run meets the damage mid-stream and reports it in the same words
/// (`Interpreter::run`). Asking the windowed shape the full question here as well would inflate
/// the whole decode once per decision — up to `Limits::max_stream_len` for a bomb — for an
/// answer the draw is about to produce, and it reported that damage twice besides. Only
/// §12.7.4.3's regeneration still owes the full answer *here*: it replaces the appearance's
/// content with a spliced copy of these bytes, so a report taken where the drawn stream is
/// decoded would go quiet for exactly the fields whose variable text a reader has changed
/// (ADR 0359).
fn appearance_damage(
    document: &Document,
    stored: &Stream,
    name: &str,
    content: &Content,
) -> Option<crate::content::DamagedStream> {
    let detail = format!("a {name} annotation's appearance stream (§12.5.5)");
    // Asked through the same source the drawing reads (ADR 0427), so that a stream the memo
    // keeps is decoded exactly once for both questions.
    // not a repair: a stream that cannot be opened has no damage to report (None); the drawing
    //   reads the same source and refuses it by name, so nothing is substituted here.
    let nested =
        crate::content::reader::NestedContent::of(document, stored, detail.clone()).ok()?;
    let (damage, kept) = match content {
        Content::Stored(_) => nested.stated_damage()?,
        Content::Constructed { .. } => nested.damage()?,
    };
    Some(crate::content::DamagedStream {
        detail,
        damage,
        kept,
    })
}

/// Table 166's `/BM`, which applies to a stored appearance as much as to a constructed one.
///
/// **The one annotation entry that is not like `/CA` and `/ca`**, and the reason is worth the
/// paragraph because the other reading is easy to take. Table 166 states
/// each of the two opacities as the value "\[w]hen regenerating the annotation's appearance
/// stream" and adds outright that it "shall not be used if the annotation has an appearance
/// stream". §12.5.2 states `/BM` with no such condition:
///
/// > (Optional; PDF 2.0) The blend mode that shall be used when painting the annotation onto the
/// > page (see 11.3.5, "Blend Mode" and 11.6.3, "Specifying Blending Colour Space and Blend
/// > Mode"). If this key is not present, blending shall take place using the Normal blend mode.
///
/// Painting the annotation onto the page is what happens to a stored stream too. §12.5.5 says
/// the same from its own side — the appearance's group is composited *using the value of the BM
/// entry in the annotation dictionary*, in pdf-issues #850's corrected words (ADR 3581) — and
/// the only sentence against either was §12.5.2's list of entries a reader ignores.
///
/// **Errata Collection 3 struck `BM` out of that list** (Issue #23 and #34, `/State` `Review`
/// `Completed`), so the sentence now reads "When rendering the appearance dictionary, a PDF
/// reader shall ignore the values of the C, IC, Border, BS, BE, CA, ca, H, DA, Q, DS, LE, LL,
/// MK, LLE, and Sy keys" — `CA` and `ca` kept, `BM` gone, `MK` added. `doc/md/` carries the
/// unamended sentence because the sponsored copy records EC3 as annotations and the conversion
/// dropped every one of them (ADR 0252, ADR 0253). Nothing now contradicts Table 166's `/BM`
/// row, so it is read on both paths.
fn blend_mode(document: &Document, annotation: &Dictionary) -> Option<String> {
    document
        .get_key(annotation, "BM")
        .as_name()
        .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
}

/// Reads one of Table 166's opacity entries, clamped to the range it states.
pub(crate) fn opacity(
    document: &Document,
    annotation: &Dictionary,
    key: &'static str,
) -> Option<f32> {
    // Table 166 gives `/CA` and `/ca` a number from 0.0 to 1.0: one outside the range is read as
    // the nearer end, and one of another type as absent, each logged as
    // `ANNOTATION_ENTRY_UNUSABLE`.
    let stated = document.get_key(annotation, key);
    let value = stated.as_number();
    if value.is_none_or(|value| !(0.0..=1.0).contains(&value)) && !stated.is_null() {
        annotation_entry_unusable(document);
    }
    value.map(|value| narrow(value).clamp(0.0, 1.0))
}

/// Table 166's `/F`, which defaults to 0 where absent; one that is not an integer is read the
/// same way, and logged as `ANNOTATION_ENTRY_UNUSABLE`.
pub(crate) fn flags_as_stated(document: &Document, annotation: &Dictionary) -> i64 {
    let stated = document.get_key(annotation, "F");
    let flags = document.integer(&stated, pdf_syntax::Site::WholeFile);
    if flags.is_none() && !stated.is_null() {
        annotation_entry_unusable(document);
    }
    flags.unwrap_or_default()
}

/// A page's `/Annots`, resolved, as every reader of a page's annotations reads it (ADR 3750).
///
/// Table 31 types the entry an optional array of annotation dictionaries. A value of another
/// type lists no annotation the reader can find: it is read as absent — [`Object::Null`] — and
/// logged, once here rather than by each of the readers that would otherwise read past it in
/// silence.
#[must_use]
pub fn page_annots(document: &Document, page: &Dictionary) -> Object {
    let listed = document.get_key(page, "Annots");
    if matches!(listed, Object::Array(_) | Object::Null) {
        listed
    } else {
        page_annots_not_an_array(document);
        Object::Null
    }
}

/// Logs a page `/Annots` that is no array. The reader is handed the page's dictionary and not its
/// object, so the repair is placed at the file.
#[cold]
fn page_annots_not_an_array(document: &Document) {
    document.record_repair(
        &crate::repair::PAGE_ANNOTS_NOT_AN_ARRAY,
        pdf_syntax::Site::WholeFile,
    );
}

/// Logs an annotation entry this reader read past. The reader is handed the annotation's
/// dictionary and not its object, so the repair is placed at the file.
#[cold]
pub(crate) fn annotation_entry_unusable(document: &Document) {
    document.record_repair(
        &crate::repair::ANNOTATION_ENTRY_UNUSABLE,
        pdf_syntax::Site::WholeFile,
    );
}

/// What `/AP /N` resolved to.
///
/// The two failures are different in kind, and conflating them is what a check box costs:
/// an annotation with no `/AP` at all is a gap in this crate, while one whose `/AS` selects
/// a state the appearance dictionary does not define is a document saying "draw nothing" —
/// which is exactly how an unchecked box with only an `On` appearance is written.
enum Normal {
    /// A stream to run, and the object it is — where the appearance dictionary named it by
    /// an indirect reference, which is the only way Table 357's `/Stm` can name it back
    /// (§14.7.5.2). `None` for a stream written directly into the dictionary.
    ///
    /// The third field is the state `/AS` selected it by from a state subdictionary (Table 170),
    /// which §12.7.5.2 gives a button's states and ADR 4342's repair is never for; `None` where
    /// `/N` is a stream.
    Stream(Option<ObjectId>, Arc<Stream>, Option<String>),
    /// No `/AP`, no `/N`, or a `/N` that is neither a stream nor a state dictionary.
    Absent,
    /// `/N` is a state dictionary, and the state the annotation shows is none it holds.
    StateNotDefined,
    /// `/N` is a state dictionary, nothing is chosen from it, and the file states no `/AS`, or one
    /// that is not a name, where Table 166 makes the entry "\[r]equired if the appearance dictionary AP
    /// contains one or more subdictionaries". §12.5.5's "reasonable behaviour (such as displaying
    /// nothing)" is for a state "for which no appearance is defined", so this third case draws
    /// the same nothing and is said, being a file that broke a requirement (ADR 3416).
    NoState,
}

/// Resolves the appearance the annotation is showing to a single stream.
///
/// §12.5.5: an entry of Table 170's appearance dictionary is "a single appearance stream or
/// an appearance subdictionary", and where it is a subdictionary the `/AS` entry chooses
/// among the states. The clause also names the behaviour when that choice fails — "PDF
/// processors shall also attempt to provide reasonable behaviour (such as displaying nothing)
/// if an annotation's AS entry designates an appearance state for which no appearance is
/// defined in the appearance dictionary" — so displaying nothing there is the specified
/// answer rather than a shortfall.
///
/// `view.appearance` is which of the three the pointer's position asks for
/// (`crate::view::Appearance`). Table 170 requires only `/N` and makes `/R` and `/D` optional, so
/// an annotation with no entry for the state it is in has stated no special appearance for it and
/// shows its normal one — which is also what §12.5.3's *printing* path asks for, since "this
/// appearance is also used for printing the annotation".
///
/// **`view.value` is the second half of the choice** (ADR 0235). §12.7.5.2.3 requires `/V` and
/// `/AS` to agree, and a viewer that changes the first is what has to carry the second: see
/// `crate::appearance::appearance_state`, which is also where a button's stored value answers for
/// an `/AS` the file leaves out (ADR 9798).
fn stored_appearance(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> Normal {
    let showing = view.appearance;
    let appearances = document.get_key(annotation, "AP");
    // §12.7.8.3.2's replacing sentence, for the one entry of Table 249 that is an appearance:
    // where an FDF import stated an `/AP` for this field, it *is* the appearance dictionary, and
    // the widget's own is the entry it replaced. Its streams are copies that name no object of
    // the FDF file, so everything below reads them as it reads the document's own (ADR 1223).
    let appearances = if let Some(imported) = view.imported_appearance {
        imported
    } else {
        let Some(stated) = appearances.as_dict() else {
            return Normal::Absent;
        };
        stated
    };
    let key = match showing {
        crate::view::Appearance::Normal => "N",
        // No handler, no interaction: see [`has_handler`].
        _ if !has_handler(document, annotation) => "N",
        crate::view::Appearance::Rollover => "R",
        // Table 191's own override, which is the one place a mode decides *which stream*
        // rather than what is drawn over it — see [`down_overridden`].
        crate::view::Appearance::Down if down_overridden(document, annotation) => "N",
        crate::view::Appearance::Down => "D",
    };
    // The *entry* before it is resolved, because §14.7.5.2's Table 357 names an appearance
    // stream — "see 8.10, "Form XObjects" and 12.5.5, "Appearance streams"" — by which object
    // it is, and resolving first throws that identity away. The same reason, and the same
    // shape, as `Interpreter::draw_xobject`'s unresolved lookup.
    // not a repair: an absent appearance key is Null, the entry's absence, not a default value.
    let asked = appearances.get(key).cloned().unwrap_or(Object::Null);
    let (entry, normal) = match document.resolve_as(&asked, StreamRole::Appearance) {
        Object::Null => {
            let fallback = appearances.get("N").cloned().unwrap_or(Object::Null);
            let resolved = document.resolve_as(&fallback, StreamRole::Appearance);
            (fallback, resolved)
        }
        resolved => (asked, resolved),
    };

    if let Some(stream) = normal.as_stream() {
        return Normal::Stream(entry.as_reference(), Arc::clone(stream), None);
    }
    let Some(states) = normal.as_dict() else {
        return Normal::Absent;
    };

    let selected = crate::appearance::appearance_state(document, annotation, view.value);
    // §12.5.5 keys `/AP`'s subdictionary by the appearance states the *file* names, so the
    // probe is §7.3.5's exact binary match on the bytes `/AS` states (ADR 0439).
    let Some(selected) = selected else {
        return Normal::NoState;
    };
    let state_name = String::from_utf8_lossy(&selected).into_owned();
    let state = states.get_by_name(&Name::new(selected)).cloned();
    let resolved = state
        .as_ref()
        .map(|state| document.resolve_as(state, StreamRole::Appearance));
    match resolved.as_ref().and_then(|state| state.as_stream()) {
        Some(stream) => Normal::Stream(
            state.as_ref().and_then(Object::as_reference),
            Arc::clone(stream),
            Some(state_name),
        ),
        None if names_no_state(document, annotation, view) => Normal::NoState,
        None => Normal::StateNotDefined,
    }
}

/// The normal appearance stream `annotation` shows on its page as `document` states it, and the
/// object that stream is where the file gives it one.
///
/// The one answer for a caller that writes what a page shows: a button with no `/AS` shows the
/// state its field's value names (ISO 32000-2 §12.7.5.2.3, ADR 9798), which a reader of `/AS`
/// alone takes for nothing. `None` where the file states no stream for what the annotation shows.
/// Whether it is on the page at all, §12.5.3's flags and §8.11's optional content, is not asked.
#[must_use]
pub fn shown_appearance(
    document: &Document,
    annotation: &Dictionary,
) -> Option<(Option<ObjectId>, Arc<Stream>)> {
    match stored_appearance(document, annotation, crate::view::AnnotationView::default()) {
        Normal::Stream(at, stream, _) => Some((at, stream)),
        Normal::Absent | Normal::StateNotDefined | Normal::NoState => None,
    }
}

/// The appearance state `annotation` shows on its page as `document` states it: its `/AS`, and for a
/// button that leaves the entry out the state its field's value names, as [`shown_appearance`] has
/// it. `None` where neither names one. Whether `/AP` defines the state is not asked.
#[must_use]
pub fn shown_state(document: &Document, annotation: &Dictionary) -> Option<Name> {
    let view = crate::view::AnnotationView::default();
    crate::appearance::appearance_state(document, annotation, view.value).map(Name::new)
}

/// The box a *stored* appearance's marks are written in, and §12.5.5's map from it to the page.
///
/// `None` where the file states no stream for the state the annotation is showing, which is the
/// case [`crate::appearance::construct`] answers instead — so the two answers here are the two
/// arms [`decided`] chooses between, asked by a caller that needs the *space* rather than the
/// picture. `crate::appearance::caret` is that caller, and it is why the box's two rules are
/// repeated in eight lines rather than shared: `decided` needs the stream, the report and the
/// two Decisions an absent stream can mean, and none of the three says where a point goes.
pub(crate) fn stored_frame(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> Option<([f32; 4], Transform)> {
    let Normal::Stream(_, stored, _) = stored_appearance(document, annotation, view) else {
        return None;
    };
    let matrix = matrix(document, &stored.dict);
    let stated_bbox = rectangle(document, &stored.dict, "BBox");
    // The same pair of defaults §12.5.5 is applied under in `decided`: a missing operand makes
    // the map the identity, whichever operand it is, and a stream with no `/BBox` gets
    // §12.7.4.3's — the annotation rectangle's dimensions at the origin.
    let rect = match (rectangle(document, annotation, "Rect"), stated_bbox) {
        (Some(rect), _) => rect,
        (None, Some(bbox)) => transformed(bbox, matrix),
        (None, None) => return None,
    };
    let bbox = bbox_or_the_rectangle(document, stated_bbox, rect);
    Some((bbox, placement(bbox, matrix, rect)))
}

/// §12.5.5's `A` for one appearance stream and the annotation whose `/AP` names it: the matrix
/// that places the stream where it is *invoked* by `Do` rather than run as an annotation's.
///
/// [`stored_frame`] answers the annotation's own question for the appearance an annotation is
/// *showing*, which needs the view state to know which state that is. This one is handed the
/// stream, so it answers for a caller that already knows which one it means — `pdf_transform`'s
/// archive conversion, which keeps a producer's marks where the producer put them by writing a
/// `q`, a `cm` and the stream's `Do`.
///
/// **`A` and not `AA`, because `Do` supplies the other factor.** ISO 32000-2 §8.10.1, of a form
/// `XObject`'s `/Matrix`:
///
/// > Each time the form XObject is painted by the Do operator, this matrix shall be concatenated
/// > with the current transformation matrix to define the mapping from form space to device space.
///
/// So a `cm` of `A` before the `Do` draws the stream under `/Matrix` then `A`, which is step 3's
/// `AA` to the bit, and a `cm` of `AA` would apply `/Matrix` twice (`doc/adr/2091`).
///
/// The two defaults are the ones that clause is applied under throughout this module: a missing
/// `/Matrix` makes the map the identity, and a stream with no `/BBox` gets §12.7.4.3's — the
/// annotation rectangle's dimensions at the origin. `None` where neither the annotation nor the
/// stream states a rectangle, which leaves the algorithm nothing to map onto.
pub(crate) fn alignment_of(
    document: &Document,
    annotation: &Dictionary,
    appearance: &Dictionary,
) -> Option<Transform> {
    let matrix = matrix(document, appearance);
    let stated_bbox = rectangle(document, appearance, "BBox");
    let rect = match (rectangle(document, annotation, "Rect"), stated_bbox) {
        (Some(rect), _) => rect,
        (None, Some(bbox)) => transformed(bbox, matrix),
        (None, None) => return None,
    };
    let bbox = bbox_or_the_rectangle(document, stated_bbox, rect);
    Some(alignment(bbox, matrix, rect))
}

/// Computes `AA`, the matrix ISO 32000-2 §12.5.5 defines.
///
/// The three steps of the clause, in order:
///
/// 1. Transform `/BBox` by `/Matrix` and take the smallest upright rectangle around the
///    result — the *transformed appearance box*. Taking the bounding box of the four
///    mapped corners is what makes this work for a rotating `/Matrix`, where the
///    quadrilateral is not upright and its extent is larger than the box it came from.
/// 2. Compute `A`, mapping that box's lower-left and upper-right corners onto `/Rect`'s.
/// 3. `AA = Matrix × A`.
///
/// Steps 1 and 2 are [`alignment`], which [`alignment_of`] hands to a caller that invokes the
/// stream rather than running it.
fn placement(bbox: [f32; 4], matrix: Transform, rect: [f32; 4]) -> Transform {
    matrix.then(alignment(bbox, matrix, rect))
}

/// §12.5.5's `A`: steps 1 and 2 of [`placement`], the transformed appearance box moved and
/// scaled onto `/Rect`.
///
/// A degenerate transformed box — zero width or height, which a `/BBox` of zero extent or a
/// singular `/Matrix` produces — has no scale onto `/Rect`. The scale is taken as 1 on that
/// axis, so the appearance is positioned rather than divided by zero into nothing.
fn alignment(bbox: [f32; 4], matrix: Transform, rect: [f32; 4]) -> Transform {
    let corners = [
        Point::new(bbox[0], bbox[1]),
        Point::new(bbox[2], bbox[1]),
        Point::new(bbox[2], bbox[3]),
        Point::new(bbox[0], bbox[3]),
    ]
    .map(|corner| matrix.apply(corner));

    let (mut low, mut high) = (corners[0], corners[0]);
    for corner in corners {
        low = Point::new(low.x.min(corner.x), low.y.min(corner.y));
        high = Point::new(high.x.max(corner.x), high.y.max(corner.y));
    }

    let span = |from: f32, to: f32, onto: f32| {
        let extent = to - from;
        if extent.abs() > 1e-9 {
            onto / extent
        } else {
            1.0
        }
    };
    let scale = Transform::scale(
        span(low.x, high.x, rect[2] - rect[0]),
        span(low.y, high.y, rect[3] - rect[1]),
    );

    Transform::translate(-low.x, -low.y)
        .then(scale)
        .then(Transform::translate(rect[0], rect[1]))
}

/// ISO 32000-2 §12.5.6.22's *transformed annotation rectangle*, for a watermark that states one.
///
/// `None` for every other subtype, and for a watermark with no `/FixedPrint`: Table 193 makes the
/// entry optional and says what its absence means — "If this entry is not present, the annotation
/// shall be drawn without any special consideration for the dimensions of the target media."
///
/// The clause introduces the entry's effect with a `shall` on *rendering* rather than on
/// printing, which is what makes this a display obligation at all (ADR 0906):
///
/// > When rendering a watermark annotation with a FixedPrint entry, the following behaviour shall
/// > occur
///
/// and states it in two bullets. The first is the arithmetic:
///
/// > The annotation's rectangle (as specified by its Rect entry) shall be translated to the
/// > origin and transformed by the Matrix entry of its FixedPrint dictionary to produce a
/// > quadrilateral with arbitrary orientation.
///
/// and the second says what the result is for, and how far it reaches:
///
/// > The transformed annotation rectangle shall be defined as the smallest upright rectangle that
/// > encompasses this quadrilateral; it shall be used in place of the annotation rectangle
/// > referred to in steps 2 and 3 of "Algorithm: appearance streams"
///
/// [`placement`] *is* those two steps, so this is an argument to the algorithm every annotation in
/// this tree already goes through rather than a second placement mechanism — and the
/// substitution's scope is the clause's own two step numbers. It reaches neither §12.7.4.3's
/// substitute `/BBox`, whose dimensions are the annotation rectangle's and which is step 1's
/// operand, nor §12.5.3's fixed point, which §12.5.5 applies "further" after step 3 and which
/// Table 167 puts at "the upper-left corner of its annotation rectangle". Both keep the rectangle
/// the file states.
///
/// # Which corner goes to the origin
///
/// "\[T]ranslated to the origin" does not name a corner, and the algorithm it substitutes into
/// does: step 2 maps "the lower-left corner (the corner with the smallest x and y coordinates)".
/// [`rectangle`] has already normalised `/Rect` onto that corner, so this is a subtraction of its
/// first two numbers.
///
/// # The media, and where its origin is
///
/// Table 194 states `/H` and `/V` as translations "as a percentage of the width of the target
/// media (or if unknown, the width of the page's MediaBox )", and §12.5.6.22 states which media a
/// screen has:
///
/// > When displaying a watermark annotation on-screen, interactive PDF processors shall use the
/// > dimensions of the media box
///
/// with Table 193 saying the same for a processor that does not know its target: drawing "shall
/// be done relative to the dimensions specified by the page's MediaBox entry". (That on-screen
/// sentence cites "Table 29 -Entries in the catalog dictionary", which is the catalogue and states
/// no media box at all. Table 31's page entry is what the other two references name, and it is
/// what `crate::page::Page` supplies.)
///
/// A percentage of a dimension is a *distance*, so it is measured from the media's own corner —
/// and §8.3.2.3's NOTE 1 says that corner is not always the origin of default user space:
///
/// > In the PostScript language, the origin of default user space always corresponds to the
/// > lower-left corner of the output medium. While this convention is common in PDF documents as
/// > well, it is not required
///
/// which is what §12.5.6.22's third sentence is about:
///
/// > given a matrix B that maps a scaled and rotated page into the default user space, a new
/// > matrix shall be computed that cancels out B and translates the origin of the media (e.g.,
/// > printed page) to the origin of the default user space
///
/// **B's translation is the media rectangle's own corner, and its scale is what the caller
/// states.** The paragraphs after the EXAMPLE open "\[i]n situations other than the usual case
/// where the PDF page size equals the media size", and a page shrunk onto a sheet or placed in an
/// n-up cell is exactly such a situation: the clause asks for the mark "at the specified size" on
/// a page that is no longer at its own, so B's scale is cancelled by dividing the transformed
/// rectangle by it. `crate::view::TargetMedia::page_scale` is that factor, `1.0` for the usual
/// case, and the translation is the media's lower-left corner — nothing at all for a file whose
/// media box starts at (0, 0), and the whole difference for one whose does not.
///
/// **§7.7.3.3's `/Rotate` is deliberately not cancelled, and that one is a choice.** §12.5.6.22
/// never mentions the entry; what it says of a screen is that the behaviour is "the same as for
/// other annotations", and §12.5.3's `NoRotate` is the flag that exists to depart from exactly
/// that. Reading a second such mechanism into the B sentence would make the flag redundant on
/// this one subtype and would let a watermark's own `/F` ask for something it cannot have. So a
/// fixed print watermark turns with its page as everything else on it does, unless it sets the
/// flag — in which case §12.5.3's adjustment applies on top, about `/Rect`'s corner as above.
///
/// # What ranks this
///
/// One document in this tree states a `/FixedPrint` at all: `isartor-6-5-2-t01-fail-d.pdf`, of
/// the Isartor PDF/A-1b suite, found by `examples/fixed_print_census` over the 4172 PDFs under
/// `doc/` that open. The 974-document gate corpus states none, and neither do the four
/// `doc/corpora` submodules. That one is a check on the arithmetic rather than a picture that
/// moves: `/Rect [148.75 272.25 446.25 569.75]` on a 595 × 842 media box, under `/Matrix
/// [1 0 0 1 -148.75 -148.75]` with `/H 0.5` and `/V 0.5`, transforms to exactly its own `/Rect` —
/// so all four terms have to be right for the mark to stay where it already is, and none of them
/// can be ranked by the picture. The fixtures are hand-built for that reason and say so (trap 8).
#[expect(
    clippy::doc_markdown,
    reason = "verbatim quotations: §12.5.6.22, Table 193 and Table 194 spell FixedPrint, \
              MediaBox and PostScript without backticks"
)]
fn fixed_print(
    document: &Document,
    annotation: &Dictionary,
    subtype: &[u8],
    rect: [f32; 4],
    target: crate::view::TargetMedia,
) -> Option<[f32; 4]> {
    if subtype != b"Watermark" {
        return None;
    }
    let stated = document.get_key(annotation, "FixedPrint");
    let fixed = stated.as_dict()?;
    let media = target.media;

    // Bullet one, in the order it is written: to the origin, through `/Matrix`, then the smallest
    // upright rectangle around what came out — which is [`transformed`], §12.5.5's own step 1.
    let at_origin = [0.0, 0.0, rect[2] - rect[0], rect[3] - rect[1]];
    let upright = transformed(at_origin, matrix(document, fixed));
    // Cancelling B, which is a division because the page's own placement multiplies by it
    // afterwards: the two bullets after the EXAMPLE both require the mark "at the specified
    // size", and the size they specify is measured on the media. A factor that is not a finite
    // positive number is a caller that has said nothing usable, so the page's own scale stands.
    let cancel = if target.page_scale.is_finite() && target.page_scale > 0.0 {
        target.page_scale.recip()
    } else {
        1.0
    };
    let upright = upright.map(|value| value * cancel);

    // Table 194: "1.0 represents 100% and 0.0 represents 0%", with the default 0 for both, and
    // the media's own corner is where a percentage of its width is measured from. An entry of
    // another type is read as that default, and logged.
    let percentage = |key: &'static str| {
        let stated = document.get_key(fixed, key);
        let usable = stated
            .as_number()
            .map(narrow)
            .filter(|value| value.is_finite());
        usable.unwrap_or_else(|| {
            if !stated.is_null() {
                document.record_repair(
                    &crate::repair::ANNOTATION_ENTRY_UNUSABLE,
                    pdf_syntax::Site::WholeFile,
                );
            }
            0.0
        })
    };
    let across = media[0] + percentage("H") * (media[2] - media[0]);
    let up = media[1] + percentage("V") * (media[3] - media[1]);
    Some([
        upright[0] + across,
        upright[1] + up,
        upright[2] + across,
        upright[3] + up,
    ])
}

/// Whether a rectangle covers no area, in either axis.
pub(crate) fn is_empty(rect: [f32; 4]) -> bool {
    rect[2] - rect[0] <= 0.0 || rect[3] - rect[1] <= 0.0
}

/// The axis-aligned box around a box a transform has moved — §12.5.5's step 1.
pub(crate) fn transformed(box_: [f32; 4], matrix: Transform) -> [f32; 4] {
    let corners = [
        Point::new(box_[0], box_[1]),
        Point::new(box_[2], box_[1]),
        Point::new(box_[2], box_[3]),
        Point::new(box_[0], box_[3]),
    ]
    .map(|corner| matrix.apply(corner));
    let (mut low, mut high) = (corners[0], corners[0]);
    for corner in corners {
        low = Point::new(low.x.min(corner.x), low.y.min(corner.y));
        high = Point::new(high.x.max(corner.x), high.y.max(corner.y));
    }
    [low.x, low.y, high.x, high.y]
}

/// Reads a form's `/Matrix`: Table 93's "array of six numbers", or the identity.
///
/// The identity is Table 93's default for an absent entry, and it is also what an entry that is
/// present and is **not** six numbers is read as: which six numbers a five-element or a
/// name-holding array meant is not the standard's to say, so no reading of its contents is taken,
/// and [`malformed`] lets the caller drawing the appearance say so (ADR 3416).
pub(crate) fn matrix(document: &Document, dict: &Dictionary) -> Transform {
    exactly::<6>(document, dict, "Matrix").map_or(Transform::IDENTITY, |[a, b, c, d, e, f]| {
        Transform::new(a, b, c, d, e, f)
    })
}

/// A stored appearance's `/BBox`, or where it states none of four numbers §12.7.4.3's box for a
/// constructed one — the annotation rectangle's dimensions at the origin — which `decided` argues
/// is the extension to take (§8.10.2 makes the entry required), recorded as
/// `model/form-bbox-unusable`.
fn bbox_or_the_rectangle(
    document: &Document,
    stated: Option<[f32; 4]>,
    rect: [f32; 4],
) -> [f32; 4] {
    stated.unwrap_or_else(|| {
        document.record_repair(
            &crate::repair::FORM_BBOX_UNUSABLE,
            pdf_syntax::Site::WholeFile,
        );
        [0.0, 0.0, rect[2] - rect[0], rect[3] - rect[1]]
    })
}

/// Reads a rectangle entry, normalised so the first corner is the lower left.
///
/// §7.9.5 describes a rectangle as four numbers giving "a pair of diagonally opposite
/// corners", and says the lower-left-then-upper-right order is only *typical*. It states no
/// requirement to normalise, and an earlier version of this comment attributed one to it.
///
/// The requirement is §12.5.5's, inside the algorithm that places an appearance, and it is
/// stated as a property of the corners rather than as an operation on the array:
///
/// > A maps the lower-left corner (the corner with the smallest x and y coordinates) and the
/// > upper-right corner (the corner with the greatest x and y coordinates) of the transformed
/// > appearance box to the corresponding corners of the annotation's rectangle.
///
/// A `/Rect` written the other way round is common enough that not normalising means
/// annotations placed off the page.
pub(crate) fn rectangle(
    document: &Document,
    dict: &Dictionary,
    key: &'static str,
) -> Option<[f32; 4]> {
    // §7.9.5: "A rectangle shall be written as an array of four numbers". An array of any other
    // length, or one holding a non-number, is no rectangle: dropping the stray item and moving the
    // numbers after it one place would place the annotation somewhere the file never said
    // (ADR 3416).
    let [x0, y0, x1, y1] = exactly::<4>(document, dict, key)?;
    Some([x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)])
}

/// An entry read as exactly `N` finite numbers, or `None` where it is absent or anything else.
fn exactly<const N: usize>(
    document: &Document,
    dict: &Dictionary,
    key: &'static str,
) -> Option<[f32; N]> {
    let entry = document.get_key(dict, key);
    let items = entry.as_array()?;
    if items.len() != N {
        return None;
    }
    let mut values = [0.0; N];
    for (slot, item) in values.iter_mut().zip(items) {
        let value = narrow(document.resolve(item).as_number()?);
        if !value.is_finite() {
            return None;
        }
        *slot = value;
    }
    Some(values)
}

/// Whether an entry is present and is not exactly `N` finite numbers — a §7.9.5 rectangle
/// (`N` = 4) or a Table 93 matrix (`N` = 6) written wrong, which the drawing says rather than
/// reading past (ADR 3416).
pub(crate) fn malformed<const N: usize>(
    document: &Document,
    dict: &Dictionary,
    key: &'static str,
) -> bool {
    !matches!(document.get_key(dict, key), Object::Null)
        && exactly::<N>(document, dict, key).is_none()
}

/// Reads an array of numbers, resolving each entry; `None` where one of them is no number, since
/// each of the others means what it does by its place.
pub(crate) fn numbers(
    document: &Document,
    dict: &Dictionary,
    key: &'static str,
) -> Option<Vec<f32>> {
    document
        .get_key(dict, key)
        .as_array()?
        .iter()
        .map(|item| document.resolve(item).as_number().map(narrow))
        .collect()
}

fn narrow(value: f64) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a coordinate outside f32's range cannot place anything on a page"
    )]
    {
        value as f32
    }
}

#[cfg(test)]
mod tests {
    use pdf_render::{Transform, geom::Point};

    /// An appearance whose `/BBox` already matches its `/Rect` must not be moved.
    ///
    /// The identity case, and the one that catches a translation applied in the wrong
    /// direction — which a case starting at the origin cannot, because there both
    /// directions agree.
    #[test]
    fn an_appearance_already_the_size_of_its_rectangle_is_only_translated() {
        let placement = super::placement(
            [0.0, 0.0, 100.0, 50.0],
            Transform::IDENTITY,
            [200.0, 300.0, 300.0, 350.0],
        );
        let corner = placement.apply(Point::new(0.0, 0.0));
        assert!((corner.x - 200.0).abs() < 1e-3, "{corner:?}");
        assert!((corner.y - 300.0).abs() < 1e-3, "{corner:?}");
        let far = placement.apply(Point::new(100.0, 50.0));
        assert!((far.x - 300.0).abs() < 1e-3, "{far:?}");
        assert!((far.y - 350.0).abs() < 1e-3, "{far:?}");
    }

    /// A `/BBox` away from the origin is translated to the rectangle, not scaled by its
    /// own offset.
    #[test]
    fn a_bounding_box_away_from_the_origin_lands_on_the_rectangle() {
        let placement = super::placement(
            [10.0, 20.0, 30.0, 60.0],
            Transform::IDENTITY,
            [0.0, 0.0, 40.0, 80.0],
        );
        let low = placement.apply(Point::new(10.0, 20.0));
        assert!(low.x.abs() < 1e-3 && low.y.abs() < 1e-3, "{low:?}");
        let high = placement.apply(Point::new(30.0, 60.0));
        assert!((high.x - 40.0).abs() < 1e-3, "{high:?}");
        assert!((high.y - 80.0).abs() < 1e-3, "{high:?}");
    }

    /// A rotating `/Matrix` is measured by the box around the rotated quadrilateral.
    ///
    /// This is step 1 of the algorithm and the only reason it is a *quadrilateral* rather
    /// than a rectangle. A 45° rotation makes a 100×100 box span 141.42 on both axes, so
    /// scaling to a 100×100 `/Rect` must shrink it by that ratio — not leave it at 1, which
    /// is what using the untransformed `/BBox` extent would give, and which would push half
    /// the appearance outside the annotation.
    #[test]
    fn a_rotating_matrix_is_measured_after_it_rotates() {
        let root_half = std::f32::consts::FRAC_1_SQRT_2;
        let rotate = Transform::new(root_half, root_half, -root_half, root_half, 0.0, 0.0);
        let placement =
            super::placement([0.0, 0.0, 100.0, 100.0], rotate, [0.0, 0.0, 100.0, 100.0]);

        // Every corner of the `/BBox` must land inside the rectangle, and the extremes must
        // land on its edges.
        let mapped = [
            Point::new(0.0, 0.0),
            Point::new(100.0, 0.0),
            Point::new(100.0, 100.0),
            Point::new(0.0, 100.0),
        ]
        .map(|corner| placement.apply(corner));
        for point in mapped {
            assert!(
                (-1e-3..=100.001).contains(&point.x) && (-1e-3..=100.001).contains(&point.y),
                "{point:?} escaped the annotation rectangle"
            );
        }
        let widest = mapped.iter().map(|point| point.x).fold(f32::MIN, f32::max)
            - mapped.iter().map(|point| point.x).fold(f32::MAX, f32::min);
        assert!((widest - 100.0).abs() < 1e-2, "{widest}");
    }

    /// A `/BBox` with no area is positioned rather than divided by zero.
    #[test]
    fn a_degenerate_bounding_box_does_not_produce_infinities() {
        let placement = super::placement(
            [5.0, 5.0, 5.0, 5.0],
            Transform::IDENTITY,
            [0.0, 0.0, 10.0, 10.0],
        );
        let point = placement.apply(Point::new(5.0, 5.0));
        assert!(point.x.is_finite() && point.y.is_finite(), "{point:?}");
    }
}
