//! Constructing an appearance stream for an annotation that carries none.
//!
//! ISO 32000-2 Table 166 requires a writer to supply an appearance dictionary for every
//! annotation but three — a `Popup`, a `Projection`, or a `Link` — and real files break that
//! requirement constantly. What a processor is then to draw is stated by the annotation's own
//! subtype clause, out of the entries §12.5.2 calls appearance characteristics: `/C`, `/IC`,
//! `/Border`, `/BS`, and for a widget the `/MK` dictionary of §12.5.6.19. §12.7.4.3 names the
//! operation — "the PDF processor shall construct an appearance stream dynamically at
//! rendering time" — and that is literally what this module does: it writes a content stream,
//! which `crate::annotation` places by §12.5.5's algorithm and `crate::content` then runs
//! like any other form `XObject`.
//!
//! # The same keys, two roles
//!
//! §12.5.2 closes with the rule that decides this module's whole shape. Issues #23 and #34 strike
//! the printed sentence's first half, `A PDF reader shall render the appearance dictionary without
//! regard to any other keys and values in the annotation dictionary and`, and the list's `BM,`;
//! Issue #56 inserts `MK,`; all three are published on pdf-issues.pdfa.org and ISO approved the
//! first two. The sentence they leave reads *When rendering the appearance dictionary, a PDF
//! reader shall ignore the values of the C, IC, Border, BS, BE, CA, ca, H, DA, Q, DS, LE, LL,
//! MK, LLE, and Sy keys.*
//!
//! Three things moved, and each matters here:
//!
//! - **The blanket clause is gone.** The words struck above were the sentence's principle; what
//!   is left is a list, so an entry's absence from it no longer means a reader may consult it
//!   *by default* — but neither does the sentence forbid every entry it does not name.
//! - **`BM` left the list**, which `crate::annotation::blend_mode` is the consequence of.
//! - **`MK` joined it**, so a widget's appearance characteristics are for *constructing* a stream
//!   and never for painting over a stored one — which is what `widget` already does, since
//!   `/MK` is read on no path a stored appearance reaches.
//!
//! A stored appearance stream is self-contained and the listed entries mean nothing to it; an
//! annotation without one is drawn *from* them. Table 166 says the same of `/CA` and `/ca` from
//! the other side — each is the opacity "when regenerating the annotation's appearance stream",
//! and "shall not be used if the annotation has an appearance stream ... in that case, the
//! appearance stream shall specify any transparency".
//!
//! # Where this module stops, and why that is not laziness
//!
//! A subtype whose clause states a *shape* is constructed here. A subtype whose clause names an
//! appearance without stating what it looks like is refused and reported, because there is
//! nothing to derive:
//!
//! - `Stamp` displays an *icon* whose artwork no clause states. §12.5.6.12 says a reader
//!   "**should** provide predefined icon appearances" for the names its table lists — a
//!   recommendation, and an invention with only a recommendation behind it is a mark the document
//!   never described.
//!
//!   `FileAttachment` and `Sound` are not on this bullet (ADR 0906): §12.5.6.15's `Graph`,
//!   `PushPin`, `Paperclip` and `Tag` and §12.5.6.16's `Speaker` and `Mic` name **objects** rather
//!   than legends, so their artwork is argued from the clause's own words and `symbol_icon` draws
//!   all six; what is still refused is a `/Name` outside those lists, which is a different
//!   sentence. §12.5.6.12's names are the ones that are legends, and its arm below says so.
//! - `PrinterMark` and `TrapNet` are each a mark whose *whole* visual presentation the standard
//!   makes the appearance stream: §14.11.3 and §14.11.6.2 say so in one sentence apiece and then
//!   require `/AP` to be present. There is no second statement of the artwork to fall back on.
//! - `3D` and `RichMedia` are the same shape inside principle 5's clause 13 exclusion: §13.6.2
//!   and §13.7.2 each require the annotation to "provide an appearance stream in its AP entry",
//!   and what the inactive state displays *is* that stream. Without it there is only artwork a
//!   media engine renders, and rendering it stays excluded (ADR 1946).
//! - `Watermark` is refused for a reason of its own, and it is not "no geometry" — `construct`'s
//!   arm carries the reading: §12.5.6.22's Table 194 states a transformation of the annotation
//!   rectangle, which is where an appearance goes rather than what it contains. `Movie` is drawn
//!   from §13.4's Table 306 `/Poster` where that is an image stream, and refused only where the
//!   poster is a picture of the movie itself, which a window that shows video draws (`movie_poster`,
//!   ADRs 1561, 3609).
//! - `Caret` is refused for a **third** reason, not the second one's sentence (ADR 0457).
//!   §12.5.6.11's Table 183 states geometry and a symbol; what it does not state is the caret,
//!   and its `/RD` row says the pilcrow is "displayed along with the caret" rather than instead
//!   of it. `construct`'s arm has the
//!   reading.
//! - `Redact` is refused for a **fourth**, and was the second subtype to be told it stated no
//!   geometry while its table stated some (ADR 0461). §12.5.6.23's Table 195 states
//!   `/QuadPoints`, in §12.5.6.10's own words, and `/Rect` where that is absent — so the region
//!   is stated and it is not a mark. What is unstated is any appearance for an *unapplied*
//!   redaction: every overlay entry in that table begins after the content has been removed, and
//!   removing it is the one edit §7.5.6's incremental update cannot express.
//!
//! **No subtype is refused by a shared sentence such as "its clause states no geometry"**: each arm
//! is argued from its own clause — §12.5.6.11's caret (ADR 0457), §12.5.6.23's redaction (ADR
//! 0461), §12.5.6.18's screen annotation (ADR 0901), and the rest (ADR 0906). No ledger sweep can
//! see a catch-all's shape: a catch-all names no blocker, no missing vocabulary and no absent
//! architecture, so it passes every sweep `doc/habits.md` lists while being wrong about whichever
//! member is least like the rest — and *every* member is least like the rest, because a group
//! defined by a sentence nobody checked has no other property in common.
//!
//! **What falls through is a population of one, and the arm says what is true of it.**
//! Table 171 has twenty-eight subtypes; `Popup`, `Projection` and `Screen` are answered before
//! this module is reached, a subtype outside Table 171 is answered by Table 167's `Invisible`
//! row, and the twenty-five that remain each have an arm. What falls through is an annotation
//! stating **no `/Subtype` at all**, which has no subtype clause to state anything — so the
//! catch-all's own sentence is Table 166's requirement rather than a claim about a clause.
//!
//! Guessing at either would put marks on the page the document never described, which is the
//! failure principle 5 exists to prevent.
//!
//! **`Text` does not belong on that first list**, because §12.5.6.4 says something the other three
//! do not: "Interactive PDF processors **shall** provide predefined icon appearances for at least
//! the following standard names". The artwork is as unstated there as anywhere — that is why
//! `CLAUDE.md` uses this very icon as its standing example of a silence — but the *obligation to
//! have some* is normative, so refusing was a conformance failure rather than a restraint.
//! `crate::icon` holds the seven shapes and the argument for each; `text_icon` holds what the
//! document gets to say about them. One clause of four obliging and three recommending is exactly
//! the distinction a single `match` arm over all four subtypes had hidden.
//!
//! **§12.5.6.10's four text markup subtypes are not on this list** (`text_markup`): the clause
//! states four things — the mark's kind, its region, its orientation and Table 166's colour —
//! and leaves only a thickness, which the quadrilateral's own height supplies as a fraction
//! (ADR 0043). The corpus is what says
//! the *thickness* is a choice rather than a derivation: the three reference renderers draw
//! three different pictures of `annotation-highlight-without-appearance.pdf`.
//!
//! # Text is a different kind of construction
//!
//! A `FreeText` (§12.5.6.6) and a field holding a value need §12.7.4.3's variable text, which
//! is not a shape read off an entry but a layout: a font, a size and a colour parsed out of a
//! `/DA` string, resolved against the interactive form dictionary's `/DR`, measured, wrapped
//! and positioned. `crate::variable_text` is that, and this module is what decides *which*
//! text each subtype and field type states — the two questions are separate and the clauses
//! that answer them are in different subclauses.

mod reach;

use pdf_render::{Transform, geom::Point};
use pdf_syntax::{Dictionary, Document, Name, Object};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{PoisonError, RwLock};

use crate::icon::{self, Mark};
use crate::inheritance::Inherited;
use crate::variable_text::{self, Asked, LayoutFonts, Owed, Quadding, Request, Shape};
use crate::view::FieldValue;

/// The subset names one written file holds, which [`for_annotation_in`] names each subset
/// against (ISO 32000-2 §9.9.2, ADR 2832).
pub use crate::variable_text::{ReserveFaces, SubsetNames};

/// The default border width §12.5.4 states: "If neither the Border nor the BS entry is present,
/// the border shall be drawn as a solid line with a width of 1 point."
const DEFAULT_BORDER_WIDTH: f32 = 1.0;

/// The colour a construction paints in when no entry states one.
///
/// Not a choice of colour so much as the absence of one: §8.4.1's Table 51 gives the graphics
/// state's colour parameter "Initial value: black", so a stream that names nothing paints in it.
/// It is written out anyway, so that the mark cannot depend on what ran before the appearance.
const BLACK: Colour = Colour::Components([0.0; 4], 1);

/// The control-point distance, as a fraction of the radius, that makes a cubic Bézier an arc.
///
/// `4/3 × (√2 − 1)`, the value at which the curve passes exactly through the quarter-arc's
/// midpoint; the remaining error is under 0.03% of the radius, which is a fifth of a pixel on a
/// thousand-point circle. §12.5.6.8 asks for "an ellipse" and PDF has no operator that draws
/// one, so this constant is where that word becomes a path — a documented approximation, not a
/// reading of anything.
pub(crate) const ARC: f32 = 0.552_284_8;

/// What was constructed, and what could not be.
///
/// The two are independent because one annotation can need both: a widget states a background
/// colour this module can draw and a field value it cannot, and drawing the first while
/// reporting the second says two true things instead of losing one of them. That is the same
/// pairing §11.6.5.2's `/Matte` and `/NeedAppearances` already use.
pub(crate) struct Constructed {
    /// The content stream, if anything is drawn at all.
    pub content: Option<Vec<u8>>,
    /// What the clause asks for and this module cannot derive, for the report.
    pub report: Option<String>,
    /// Table 224's `/DR`, which §12.7.4.3 makes the resource dictionary of an appearance a
    /// processor constructs: "The resource dictionary (Resources) shall be created using
    /// resources from the interactive form dictionary's DR entry."
    ///
    /// Empty for every construction that draws only paths, which is most of them — a
    /// rectangle in a device colour names no resource.
    pub resources: Dictionary,
    /// Whether Table 166's `/Rect` bounds what this construction drew — [`bounded_by_rect`] of
    /// this annotation's subtype, carried beside the stream so that a caller holding the
    /// construction need not ask again.
    pub bounded: bool,
    /// The `/DA` font name `/DR` does not define, or defines without codes for the text
    /// ([`Owed::SetInAnotherFont`]), where the face standing in for it is the report this
    /// construction names — the report one person reads, which may stand ahead of others.
    pub stood_in: Option<Name>,
}

/// The appearance stream an annotation stating none would be given, as a form `XObject`.
///
/// §12.5.2's Table 166 makes this a *writer's* obligation rather than a courtesy:
///
/// > A PDF writer shall include an appearance dictionary when writing or updating the PDF file
/// > except for the two cases listed below. Every annotation (including those whose Subtype value
/// > is Widget , as used for form fields), except for the two cases listed below, shall have at
/// > least one appearance dictionary.
///
/// and §12.5.5 says what the thing is — a form `XObject`, "a self-contained content stream that
/// shall be rendered inside the annotation rectangle" — which is why the `/BBox` written here is
/// the annotation's own `/Rect`, or the larger [`Written::rect`]: §12.5.5's
/// algorithm then maps the box onto the rectangle as the identity, and the marks land exactly
/// where this module drew them.
///
/// **`None` where there is no annotation to construct from**: one with no readable `/Rect`, or
/// none whose `/Subtype` resolves to a name. A subtype whose own clause states no artwork is
/// *not* one of those — `construct`'s arms carry the reading for each, and every one of them
/// returns a stream with the whole of the artwork owed, which [`Written::drawn`] is what says it.
///
/// The report is `Constructed::report`, and a caller writing this into a file is expected to
/// act on it rather than only print it: a construction that could not be completed is a partial
/// rendering, and freezing one into a document is not the same act as writing down what the
/// clauses state. **[`Written::drawn`] separates a partial rendering from no rendering at all**,
/// which is a different refusal with a different sentence: an annotation that legitimately draws
/// nothing, one drawn as far as its entries reach, and one whose clause states no mark anywhere
/// all carry a stream, and only the last two owe anything.
///
/// A writer putting more than one appearance into one file calls [`for_annotation_in`] with one
/// [`SubsetNames`] for the file instead, so that §9.9.2's tags stay distinct across them all.
#[must_use]
pub fn for_annotation(document: &Document, annotation: &Dictionary) -> Option<Written> {
    for_annotation_in(document, annotation, &mut SubsetNames::default())
}

/// [`for_annotation`] for one of the appearances a single written file holds.
///
/// ISO 32000-2 §9.9.2 requires "different subsets of the same font in the same PDF file" to have
/// different tags, and a subset this writes around a face from this machine is named against
/// every subset `names` has seen in the file and every name `document` already states
/// ([`SubsetNames`], ADR 2832).
#[must_use]
pub fn for_annotation_in(
    document: &Document,
    annotation: &Dictionary,
    names: &mut SubsetNames,
) -> Option<Written> {
    let subtype = document
        .get_key(annotation, "Subtype")
        .as_name()
        .map(|name| name.as_bytes().to_vec())?;
    let rect = crate::annotation::rectangle(document, annotation, "Rect")?;
    // **The square the viewer draws a text note's icon on, and not `/Rect`** (§12.5.6.4, ADR
    // 7773): `annotation::anchored_icon` is the one answer to where the icon goes, and the form
    // keeps `/Rect` as its `/BBox`, so §12.5.5's map is the identity and the written icon lands
    // where this viewer draws it.
    let anchored = crate::annotation::anchored_icon(&subtype, rect);
    // not a repair: every subtype but `Text` is placed on `/Rect` itself, the file's own value.
    let placed = anchored.unwrap_or(rect);
    let built = construct(
        document,
        annotation,
        &subtype,
        crate::view::AnnotationView::default(),
        placed,
        &names.fonts(document),
    );
    let drawn = built.content.is_some();
    // A value §12.7.4.3 could only set in a face from this machine is written with that face
    // subset and embedded as a file holds a font, where the face's licence permits it; where it
    // does not, the construction is owed with the licence's sentence (ADR 1425). The font's
    // streams are still direct here, and the writer that takes this gives each its own number.
    let (resources, unwritten) =
        match variable_text::for_a_file_in(document, &built.resources, names) {
            Ok(resources) => (resources, None),
            Err(sentence) => (built.resources, Some(sentence)),
        };
    // ADR 0112's stand-in is named ahead of everything else a construction owes, so whether it
    // is the *whole* of it is asked by laying the annotation out again with the stand-in
    // unreported: what that layout still owes is something else, and a different stream would be
    // a different drawing (ADR 2858).
    let stood_in = match &built.stood_in {
        Some(name) if unwritten.is_none() => {
            let again = construct(
                document,
                annotation,
                &subtype,
                crate::view::AnnotationView::default(),
                placed,
                &names.fonts(document).without_the_stand_in_report(),
            );
            (again.report.is_none() && again.content == built.content).then(|| name.clone())
        }
        _ => None,
    };
    // §12.5.5 maps the form's `/BBox` onto `/Rect`, so over a `/Rect` with no area no written
    // appearance shows anything, while this viewer draws the note's icon on its own square. The
    // two cannot agree without a different `/Rect`, which is the writer's to choose and not this
    // function's, so the stream is a partial rendering and says so (ADR 7773).
    let unshowable = (anchored.is_some() && crate::annotation::is_empty(rect)).then(|| {
        String::from(
            "§12.5.6.4's icon: §12.5.5 maps a written appearance onto a /Rect with no area, \
             which shows nothing where this viewer draws the note's icon",
        )
    });
    let owed = built.report.or(unwritten).or(unshowable);
    let reached = (built.content.as_deref())
        .filter(|_| !built.bounded)
        .and_then(reach::of)
        .filter(|[left, low, right, high]| {
            *left < rect[0] || *low < rect[1] || *right > rect[2] || *high > rect[3]
        })
        .map(|marks| reach::union(rect, marks));
    Some(Written {
        // An annotation that draws nothing gets an empty stream rather than none: drawing
        // nothing is what its own entries state, and an empty form `XObject` says exactly that.
        // not a repair: an annotation that draws nothing gets the empty content this program built,
        // not a value the file states.
        stream: {
            let (resources, content) =
                with_the_annotations_opacity(document, annotation, resources, built.content);
            form_xobject(reached.unwrap_or(rect), resources, content)
        },
        drawn,
        owed,
        stood_in,
        rect: reached,
    })
}

/// [`for_annotation_in`] for a widget as a reader draws it under Table 224's `/NeedAppearances`:
/// the stored stream with §12.7.4.3's value laid out again where the widget has one, the whole
/// appearance constructed where it has none.
///
/// A reader that honours the flag does not throw a stored stream away. It keeps the stream's
/// background, border and every other mark the producer drew and lays the field's value out again
/// inside the stream's own `/Tx` region (`regenerates`), so that is what a writer freezing the
/// flag's answer into a file has to write: [`for_annotation_in`]'s construction draws its own
/// background and border from `/MK` instead, which is a different page. The widget's `/V` is read
/// as the file states it ([`FieldValue::Stored`]).
///
/// `None` where there is no widget rectangle to construct for. A stored stream whose value this
/// cannot lay out again answers with what is owed, as [`Written::owed`] does for a construction,
/// and no stream is substituted: a different drawing would not be the one a reader gives.
#[must_use]
pub fn for_widget_in(
    document: &Document,
    widget: &Dictionary,
    names: &mut SubsetNames,
) -> Option<Written> {
    let stored = document
        .get_key(widget, "AP")
        .as_dict()
        .and_then(|appearances| appearances.get("N").cloned())
        .map(|entry| document.resolve(&entry))
        .and_then(|entry| entry.as_stream().cloned());
    let Some(stored) = stored else {
        return for_annotation_in(document, widget, names);
    };
    let rect = crate::annotation::rectangle(document, widget, "Rect")?;
    let rebuilt = regenerates(document, widget, b"Widget", FieldValue::Stored)
        .then(|| {
            regenerated_for_saving(
                document,
                widget,
                &stored,
                rect,
                FieldValue::Stored,
                None,
                names,
            )
        })
        .flatten();
    let Some(rebuilt) = rebuilt else {
        // The stored stream is what every reader draws where the flag does not set it aside, and
        // is returned as it stands so that the caller has nothing to build.
        return Some(Written {
            stream: Object::Stream(stored),
            drawn: true,
            owed: regenerates(document, widget, b"Widget", FieldValue::Stored)
                .then(|| "the stored appearance's value could not be laid out again".to_owned()),
            stood_in: None,
            rect: None,
        });
    };
    let mut form = form_xobject(rebuilt.bbox, rebuilt.resources, rebuilt.content);
    if let (Object::Stream(made), Some(mut dict)) = (&mut form, rebuilt.replaces) {
        // What the producer stated of the stream (`/Matrix` and the like) survives; the bytes are
        // written decoded, so what described their encoding goes (§7.4).
        dict.remove("Filter");
        dict.remove("DecodeParms");
        let built = std::sync::Arc::make_mut(made);
        for (key, value) in built.dict.iter() {
            dict.insert(key.clone(), value.clone());
        }
        built.dict = dict;
    }
    Some(Written {
        stream: form,
        drawn: true,
        owed: rebuilt.report,
        stood_in: None,
        rect: None,
    })
}

/// The resource name under which [`with_the_annotations_opacity`] files its graphics state.
const OPACITY_STATE: &[u8] = b"AnnotationOpacity";

/// A stream written into a file carries the annotation's own opacity, which the viewer applies
/// outside a construction it draws itself.
///
/// ISO 32000-2 §12.5.2's Table 166 says `/CA` "shall not be used if the annotation has an
/// appearance stream ... in that case, the appearance stream shall specify any transparency". So
/// once the stream is the annotation's `/AP`, every reader draws it without `/CA` and `/ca`,
/// and the opacity they stated goes into the stream itself, as §8.4.5's Table 57 `/CA` and `/ca`
/// of a graphics state selected before the first mark (`doc/adr/5648`). Read as the viewer reads
/// them: `/ca` absent takes `/CA`'s value, and each defaults to 1.0, where nothing is written.
fn with_the_annotations_opacity(
    document: &Document,
    annotation: &Dictionary,
    mut resources: Dictionary,
    content: Option<Vec<u8>>,
) -> (Dictionary, Vec<u8>) {
    // not a repair: an annotation that draws nothing gets the empty content this program built,
    // not a value the file states.
    let content = content.unwrap_or_default();
    let stroke = crate::annotation::opacity(document, annotation, "CA");
    let fill = crate::annotation::opacity(document, annotation, "ca").or(stroke);
    // not a repair: Table 166's own default of 1.0 for an absent entry.
    let (stroke, fill) = (stroke.unwrap_or(1.0), fill.unwrap_or(1.0));
    if content.is_empty() || (stroke >= 1.0 && fill >= 1.0) {
        return (resources, content);
    }
    let mut state = Dictionary::new();
    state.insert(
        Name::new(b"Type".to_vec()),
        Object::Name(Name::new(b"ExtGState".to_vec())),
    );
    state.insert(Name::new(b"CA".to_vec()), Object::Real(f64::from(stroke)));
    state.insert(Name::new(b"ca".to_vec()), Object::Real(f64::from(fill)));
    // A construction files at most its own `Mul` there and `/DR` names no state of this program's,
    // so the name is free.
    let mut states = resource_category(document, &resources, "ExtGState");
    states.insert(Name::new(OPACITY_STATE.to_vec()), Object::Dictionary(state));
    resources.insert(Name::new(b"ExtGState".to_vec()), Object::Dictionary(states));
    let mut selected = b"/".to_vec();
    selected.extend_from_slice(OPACITY_STATE);
    selected.extend_from_slice(b" gs\n");
    selected.extend_from_slice(&content);
    (resources, selected)
}

/// Table 178's and Table 181's `/IT`: what a producer says an annotation is *for*.
///
/// # It states no mark, and that is the whole of what is owed
///
/// §12.5.6.7 gives a line annotation's `/IT` "\[a] name describing the intent of the line
/// annotation" with two valid values, and §12.5.6.9 gives a polygon's or polyline's three. Every
/// one of the five is a sentence about what the annotation is *intended to function as* — an
/// arrow, a dimension line, a cloud — and not one says anything about the shape that is drawn:
/// both clauses state their geometry in the entries beside this one, and `/IT` never changes it.
/// So nothing is reported for a value outside the table either: a report names what this program
/// owes (trap 11), and the standard owes no mark under any of these names that it does not owe
/// under all of them.
///
/// What the entry is for is a reader that does something *with* the annotation — a dimension is
/// something to measure, which is why [`crate::measurement::annotation_measurement`] is where the
/// other entry of this pair lands.
///
/// # The value a reader may not silently normalise
///
/// Each name is carried as itself, including one the table does not define, because the entry is
/// what the producer said. An unrecognised intent dropped to "none" would make a file that named
/// a purpose indistinguishable from one that named none.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Intent {
    /// Table 178's `LineArrow`: "the annotation is intended to function as an arrow".
    LineArrow,
    /// Table 178's `LineDimension`: "the annotation is intended to function as a dimension line".
    LineDimension,
    /// Table 181's `PolygonCloud`: "\[t]he annotation is intended to function as a cloud object".
    PolygonCloud,
    /// Table 181's `PolyLineDimension`: "\[t]he polyline annotation is intended to function as a
    /// dimension".
    PolyLineDimension,
    /// Table 181's `PolygonDimension`: "\[t]he polygon annotation is intended to function as a
    /// dimension".
    PolygonDimension,
    /// A name the annotation's own table does not define, kept as the producer spelled it.
    Unknown(String),
}

/// ISO 32000-2 §12.5.5's matrix `A`, for an appearance stream a caller has already chosen and
/// will invoke with `Do`: the operand of the `cm` written before it.
///
/// > A matrix A shall be computed that scales and translates the transformed appearance box to
/// > align with the edges of the annotation's rectangle (specified by the Rect entry).
///
/// `A` rather than the clause's `AA = Matrix × A`, because §8.10.1 makes `Do` concatenate the
/// stream's own `/Matrix` itself, so the invoked stream is drawn under `AA` exactly as
/// `crate::annotation` draws it for a viewer (`doc/adr/2091`). ISO 32000-1:2008's 12.5.5 states
/// the same three steps, so the map is the same under either edition, and one implementation of
/// the algorithm serves both callers.
///
/// `None` where neither the annotation nor the stream states a rectangle the algorithm can map
/// onto.
#[must_use]
pub fn placement(
    document: &Document,
    annotation: &Dictionary,
    appearance: &Dictionary,
) -> Option<Transform> {
    crate::annotation::alignment_of(document, annotation, appearance)
}

/// Reads §12.5.6.7's or §12.5.6.9's `/IT`, where the annotation states one.
///
/// # Which table applies is the annotation's `/Subtype`
///
/// `/IT` is one key spelled the same way in four of §12.5.6's subtype tables, and each defines
/// its own values: Table 177's free text intents, Table 178's two above, Table 181's three, and
/// Table 184's stamp intents. Only the two clauses this reader is for are answered here, so a
/// `FreeText` or a `Stamp` gets `None` and its own clause's reader — the free text one is
/// `callout` in this module — is unaffected.
///
/// Table 181 serves both of its subtypes with one list, and two of its three cells name a
/// subtype in their own text — "\[t]he polyline annotation" and "\[t]he polygon annotation". The
/// list is still the table's, so a `Polygon` stating `PolyLineDimension` has stated one of the
/// names "shall be valid" for the entry and is read as it; which of the two the producer meant
/// is not a question the shape can answer.
#[must_use]
pub fn intent(document: &Document, annotation: &Dictionary) -> Option<Intent> {
    let subtype = document.get_key(annotation, "Subtype");
    let subtype = subtype.as_name()?.as_bytes().to_vec();
    let stated = document.get_key(annotation, "IT");
    let stated = stated.as_name()?.as_bytes().to_vec();
    let named = |value: &[u8]| String::from_utf8_lossy(value).into_owned();
    match (subtype.as_slice(), stated.as_slice()) {
        (b"Line", b"LineArrow") => Some(Intent::LineArrow),
        (b"Line", b"LineDimension") => Some(Intent::LineDimension),
        (b"Polygon" | b"PolyLine", b"PolygonCloud") => Some(Intent::PolygonCloud),
        (b"Polygon" | b"PolyLine", b"PolyLineDimension") => Some(Intent::PolyLineDimension),
        (b"Polygon" | b"PolyLine", b"PolygonDimension") => Some(Intent::PolygonDimension),
        (b"Line" | b"Polygon" | b"PolyLine", other) => Some(Intent::Unknown(named(other))),
        _ => None,
    }
}

/// One annotation's constructed appearance, as an object a file can hold.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// The form `XObject` an `/AP` `/N` entry would name.
    pub stream: Object,
    /// Whether the construction put any mark at all into [`Self::stream`].
    ///
    /// `false` for the subtypes whose own clause states no artwork — a stamp's legend, a caret, an
    /// unapplied redaction, a printer's mark, a trap network, a movie's poster taken from the movie
    /// file, a watermark, 3D or rich media artwork, an annotation stating no `/Subtype` — and
    /// `true` everywhere else,
    /// including for an annotation whose entries legitimately describe nothing to draw.
    ///
    /// **Read it with [`Self::owed`] rather than instead of it.** The pair distinguishes three
    /// outcomes a single stream cannot: drawn whole (`drawn`, nothing owed), drawn as far as the
    /// entries reach (`drawn`, something owed), and nothing drawn at all (`!drawn`, everything
    /// owed). A caller deciding whether to *write* the stream into a file needs the third told
    /// apart from the second, because the reasons differ and so does the sentence a person reads.
    pub drawn: bool,
    /// What the subtype's clause asks for and this module could not derive, where anything.
    ///
    /// A stream with something owed is a *partial* rendering of the annotation, which is a
    /// different thing from the appearance the clauses state — so a caller writing one into a
    /// file has a decision to take rather than a message to print.
    pub owed: Option<String>,
    /// The `/DA` font name §12.7.4.3's `/DR` does not define, or, under [`SubsetNames::setting_whole`],
    /// defines without codes for the text, where the face standing in for it (ADR 0112, ADR 11156) is
    /// the whole of what [`Self::owed`] names.
    ///
    /// `Some` only where laying the annotation out again with the stand-in unreported owes
    /// nothing and draws the same stream, so that a caller may write the stream as this viewer
    /// draws it and name the stand-in as the one thing it departs by (ADR 2858). `None` wherever
    /// anything else is owed, beside the stand-in or instead of it.
    pub stood_in: Option<Name>,
    /// The `/Rect` the annotation has to be written with, where its own does not hold the marks its
    /// clause puts elsewhere: the stream's `/BBox`, which §8.10.2 clips to and §12.5.5 maps onto it (ADR
    /// 11696).
    pub rect: Option<[f32; 4]>,
}

/// One constructed appearance as the form `XObject` §12.5.5 makes it.
///
/// `content` is what [`construct`] drew, and an empty slice is the appearance of an annotation
/// that draws nothing. §8.10.2's Table 93 requires `/BBox` and gives `/Matrix` a default of the
/// identity, which is what leaves this stream in the annotation's own space.
pub(crate) fn form_xobject(rect: [f32; 4], resources: Dictionary, content: Vec<u8>) -> Object {
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"XObject"[..])),
    );
    dict.insert(
        Name::new(&b"Subtype"[..]),
        Object::Name(Name::new(&b"Form"[..])),
    );
    dict.insert(
        Name::new(&b"BBox"[..]),
        Object::Array(
            rect.iter()
                .map(|edge| Object::Real(f64::from(*edge)))
                .collect(),
        ),
    );
    dict.insert(Name::new(&b"Resources"[..]), Object::Dictionary(resources));
    // not a repair: a length this program computed, not a value the file states.
    dict.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(content.len()).unwrap_or(i64::MAX)),
    );
    Object::Stream(std::sync::Arc::new(pdf_syntax::Stream {
        dict,
        data: content.into(),
        decryption_failed: false,
    }))
}

/// Whether Table 166's `/Rect` bounds the marks a subtype's own clause states.
///
/// **Six subtypes state their geometry in default user space and are therefore not bounded by
/// it**: §12.5.6.7's `/L`, §12.5.6.9's `/Vertices` (a `Polygon` and a `PolyLine` alike),
/// §12.5.6.10's `/QuadPoints`, §12.5.6.13's `/InkList` and §12.5.6.6's `/CL` are all "in default
/// user space", which is the page's space and not a box's — so a file whose `/Rect` does not
/// contain them has written a bounding box that is wrong, and the marks the clause states are
/// still where the clause states them.
///
/// **The standard states the fallback where it means one**, which is what makes the silence here
/// a silence rather than an omission. §12.5.6.5's Table 176 gives a *link's* `/QuadPoints` one in
/// as many words:
///
/// > If this entry is not present, or the PDF processor does not recognise it, or if any
/// > coordinates in the QuadPoints array lie outside the region specified by Rect then the
/// > activation region for the link annotation shall be defined by its Rect entry.
///
/// §12.5.6.10's Table 182 states the same array for a *mark* rather than for a region and gives
/// it no such sentence, and neither do Table 178's `/L`, Table 180's `/Vertices`, Table 186's
/// `/InkList` or Table 177's `/CL`.
///
/// **The fifth was missing from ADR 0193's table**, which listed the four it found while
/// drawing a line annotation. Table 177's `/CL` uses that ADR's own words — "the starting,
/// knee point, and ending coordinates of the line in default user space" — so a free text
/// annotation belongs on the list, and joining it costs its *text* nothing: §12.7.4.3's own
/// example puts "any required graphics state changes, such as clipping" inside the
/// construction, so [`crate::variable_text::lay_out`] clips the value to the box itself
/// rather than relying on a `/BBox`.
///
/// Every other construction here *derives* its geometry from `/Rect` — an icon on the square
/// inside it, a border along it, a field's text laid out in it — and stays inside by
/// construction, so bounding those changes nothing except in the one case where it must not:
/// §12.7.4.3's value, which is clipped to the field it does not fit in.
///
/// **This is a predicate rather than a field because `crate::annotation` asks it twice**, and the
/// second question must not drop an annotation with no appearance stream and a `/Rect` covering no
/// area before [`construct`] is reached: that would be §12.5.5's arithmetic — a stored stream's
/// `/BBox` scaled onto no extent — applied to a construction that never goes through it. ADR 0825.
pub(crate) fn bounded_by_rect(subtype: &[u8]) -> bool {
    !matches!(
        subtype,
        b"Line"
            | b"Polygon"
            | b"PolyLine"
            | b"Ink"
            | b"Highlight"
            | b"Underline"
            | b"StrikeOut"
            | b"Squiggly"
            | b"FreeText"
    )
}

/// A colour read from an appearance-characteristics array.
///
/// Table 166's `/C` states the rule every one of these arrays follows: "The number of array
/// elements determines the colour space in which the colour shall be defined: 0 No colour;
/// transparent 1 `DeviceGray` 3 `DeviceRGB` 4 `DeviceCMYK`".
#[derive(Debug, Clone, Copy, PartialEq)]
enum Colour {
    /// One, three or four components, in the space the count names.
    Components([f32; 4], usize),
    /// An empty or absent array: "No colour; transparent", so nothing is painted with it.
    None,
}

/// What a subtype's routine drew, and what it could not.
struct Painted {
    drawn: bool,
    report: Option<Refusal>,
}

impl Painted {
    /// Everything the clause asks for is on the page.
    const DRAWN: Self = Self {
        drawn: true,
        report: None,
    };
    /// The annotation states nothing to draw, which is not a gap.
    const EMPTY: Self = Self {
        drawn: false,
        report: None,
    };

    /// Drawn as far as the clause states it, with the rest named.
    fn partly(refusal: Refusal) -> Self {
        Self {
            drawn: true,
            report: Some(refusal),
        }
    }
}

/// What an annotation asks for that this module cannot derive.
///
/// Each becomes a report rather than a guess, and each names the entry: an annotation drawn
/// without the thing it asked for is the silently-wrong page trap 5 forbids.
enum Refusal {
    /// A colour array whose length names no colour space (Table 166).
    ColourComponents(&'static str, usize),
    /// An entry the subtype's clause requires is absent or unreadable.
    Missing(&'static str),
    /// Table 175's `/Name` is outside the set §12.5.6.4 requires appearances for.
    NonStandardIcon(String),
    /// The clause names an appearance without stating what it looks like.
    NotDerivable(&'static str),
    /// Table 192's `/TP` names the side the caption goes on and not how much room it gets, so
    /// the caption is drawn in [`CAPTION_SHARE`] of the rectangle — a share this program chose.
    CaptionShareChosen(i64),
    /// Table 306's `/Poster` image or Table 344's `/Snapshot` image, the entry named, is drawn in
    /// `/Rect` at a placement this program chose, since neither clause states one (ADRs 1561,
    /// 3889).
    PlacementChosen(Fitted),
    /// §12.7.4.3's variable text could not be laid out, or not entirely.
    Text(Owed),
    /// An operand the construction computed has no §7.3.3 syntax — an infinity or a NaN its
    /// arithmetic reached — so the appearance is not drawn (ADR 3686).
    NonFinite(pdf_syntax::write::NonFinite),
    /// Two of the above for one annotation: a line whose ending and whose caption are each
    /// named, in that construction's order.
    Both(Box<[Refusal; 2]>),
}

impl Refusal {
    /// Two reports of one construction as one, so that neither hides the other (trap 11).
    fn both(first: Option<Self>, second: Option<Self>) -> Option<Self> {
        match (first, second) {
            (Some(first), Some(second)) => Some(Self::Both(Box::new([first, second]))),
            (first, second) => first.or(second),
        }
    }

    /// The report's detail, which follows the subtype's name.
    fn detail(&self) -> String {
        match self {
            Self::ColourComponents(key, count) => {
                format!("{key} has {count} components, which names no colour space")
            }
            Self::Missing(key) => format!("no appearance stream and no usable {key}"),
            Self::NonStandardIcon(name) => format!(
                "no appearance stream, and its icon /{name} is outside the seven names \
                 §12.5.6.4 requires an appearance for"
            ),
            Self::NotDerivable(why) => format!("no appearance stream, and {why}"),
            Self::PlacementChosen(Fitted::Snapshot) => "its appearance is set aside while its \
                 view's snapshot is displayed, and Table 344's /Snapshot image is drawn scaled proportionally and centred in /Rect — a placement this \
                 program chose, since §13.7.2.3.5 states none"
                .to_owned(),
            Self::PlacementChosen(Fitted::Poster) => "no appearance stream, and Table 306's \
                 /Poster image is drawn scaled proportionally and centred in /Rect — a placement \
                 this program chose, since §13.4 states none"
                .to_owned(),
            Self::CaptionShareChosen(code) => format!(
                "no appearance stream, and Table 192's /TP {code} states which side of the icon \
                 the caption goes on and not how much of the rectangle it takes, so it is drawn \
                 in a third of it — a share this program chose rather than the document"
            ),
            Self::Text(owed) => owed.detail(),
            Self::NonFinite(refused) => format!(
                "no appearance stream, and the one this program would construct has an operand \
                 with no number to write: {refused}"
            ),
            Self::Both(pair) => format!("{}; {}", pair[0].detail(), pair[1].detail()),
        }
    }
}

/// Decides what to draw for an annotation with no appearance stream.
///
/// A `Constructed` with neither content nor report is the answer for an annotation that
/// legitimately draws nothing — a widget stating no background, no border and holding no value
/// is *empty*, not unsupported, and reporting it would name 25 corpus documents for a gap that
/// is not one.
pub(crate) fn construct(
    document: &Document,
    annotation: &Dictionary,
    subtype: &[u8],
    view: crate::view::AnnotationView<'_>,
    rect: [f32; 4],
    fonts: &LayoutFonts<'_>,
) -> Constructed {
    let mut stream = Stream::new();
    let bounded = bounded_by_rect(subtype);
    let outcome = match subtype {
        b"Link" => link(document, annotation, &mut stream),
        b"Square" | b"Circle" => square_or_circle(document, annotation, &mut stream, subtype),
        b"Polygon" | b"PolyLine" => polygon(document, annotation, &mut stream, subtype),
        b"Ink" => ink(document, annotation, &mut stream),
        b"Line" => line(document, annotation, &mut stream),
        // A script's properties are read as the entries they write (ADR 1617).
        b"Widget" if !view.scripted.is_empty() => widget(
            document,
            &with_scripted(document, annotation, view.scripted),
            &mut stream,
            view,
            fonts,
        ),
        b"Widget" => widget(document, annotation, &mut stream, view, fonts),
        b"Highlight" | b"Underline" | b"StrikeOut" | b"Squiggly" => {
            text_markup(document, annotation, &mut stream, subtype)
        }
        b"FreeText" => free_text(document, annotation, &mut stream, view.contents, fonts),
        b"Text" => text_icon(document, annotation, &mut stream, rect),
        b"FileAttachment" | b"Sound" => symbol_icon(document, annotation, &mut stream, subtype),
        // §12.5.6.12's stamp is the one of the four icon clauses whose standard names are not
        // *objects*. Table 184's list is `Approved`, `Experimental`, `NotApproved`, `AsIs`,
        // `Expired`, `Draft` and the rest — legends rather than symbols, so drawing one means
        // inventing typography and a border, and what a reader would then see is a word this
        // program chose to set in a face this program chose. The clause says **should**, and a
        // recommendation is not a licence to invent a different kind of thing from the one the
        // name names. `doc/todo/26` holds the argument.
        b"Stamp" => Err(Refusal::NotDerivable(
            "its clause recommends rather than requires a predefined icon, and Table 184's \
             standard names are legends rather than symbols",
        )),
        // **§12.5.6.11 is not the catch-all's case** (ADR 0457). Table 183 states geometry — `/RD`,
        // in the same left, top, right, bottom order [`differences`] has read for §12.5.6.8's
        // Table 180 and §12.5.6.6's Table 177 all along — and it states a symbol by name and by
        // character: "P A new paragraph symbol (¶) shall be associated with the caret". What is
        // stated nowhere is the **caret**, and `/RD`'s own sentence is what keeps the refusal
        // whole: the difference it measures "can occur. When a paragraph symbol specified by Sy is
        // displayed along with the caret", so the pilcrow accompanies the mark rather than
        // standing in for it, and drawing it alone would put a mark on the page beside the mark
        // nobody can derive.
        //
        // The refusal is therefore unchanged and only its *sentence* moves — which is the half a
        // person reads. §12.5.6.11's ledger row had already reasoned this out and had gone on to
        // say that no source in this tree names `/RD`, which `differences` disproves in one grep.
        b"Caret" => Err(Refusal::NotDerivable(
            "its clause states no artwork for the caret itself, and Table 183's paragraph symbol \
             is displayed along with the caret rather than instead of it",
        )),
        // **§12.5.6.23 is not the catch-all's case either, and it is the caret's defect a second
        // time in the same arm** (ADR 0461). Table 195 states `/QuadPoints`, an array
        // "specifying the coordinates of n quadrilaterals in default user space" and referred by
        // that row to Table 182 — which is the entry [`text_markup`] draws §12.5.6.10 from — and
        // the same row names what happens without it: "If this entry is not present, the Rect
        // entry denotes the content region that is intended to be removed". So the region is
        // stated twice over and "states no geometry" was false of it.
        //
        // What is stated nowhere is any artwork for the annotation **in the state this program
        // sees it**, which is before it has been applied: every appearance entry in Table 195 —
        // `/IC`, `/RO`, `/OverlayText`, `/Repeat`, `/DA`, `/Q` — is conditioned on "after the
        // affected content has been removed", and removal is a phase whose verb is *destroy*
        // ("that portion of the image data shall be destroyed"), which §7.5.6's incremental update
        // cannot express. §12.5.6.23's ledger row had reasoned all of this out and the sentence a
        // person reads still said the opposite of it.
        b"Redact" => Err(Refusal::NotDerivable(
            "its clause states the region to be removed rather than a mark to draw, and Table \
             195's overlay entries all describe the page after the content has been removed",
        )),
        // **§12.5.6.20 and §12.5.6.21 are one shape, and it is the strongest form a refusal
        // takes here**: the clause does not merely leave the artwork unstated, it says the
        // appearance stream *is* the artwork. §14.11.3, which §12.5.6.20 sends the reader to:
        //
        // > shall be defined by a form XObject specified as an appearance stream in the N
        // > (normal) entry
        //
        // and §14.11.6.2 says it of a trap network in the same words. Both then require the
        // entry — "The AP (appearances) and F (flags) entries (which is ordinarily optional)
        // shall be present" — so a file with none has broken the clause rather than left a
        // reader a choice, and the report names the entry rather than a silence. Table 398's
        // `/MN` and Table 403's `/LastModified`, `/Version`, `/AnnotStates` and `/FontFauxing`
        // state no mark: `/MN` "identif[ies] the type of printer's mark" and the other four are
        // how a *writer* tells whether its traps are stale.
        b"PrinterMark" | b"TrapNet" => Err(Refusal::NotDerivable(
            "its clause makes the appearance stream the whole of the mark's visual presentation \
             and requires /AP to be present",
        )),
        // **§13.6.2 and §13.7.2 are that same shape one exclusion over.** Each says "a 3D
        // annotation shall provide an appearance stream in its AP entry" — the RichMedia
        // sentence differs only in the subtype's name — and each then says what the annotation
        // shows before it is activated: "Inactive (the default initial state): the annotation
        // displays the annotation's normal appearance". So the stream is not one of two ways to
        // draw these; it is the *only* thing a processor that does not render the artwork can
        // show, and rendering the artwork is clause 13's, which principle 5 excludes. §12.5.6.25
        // is the §12.5.6 subclause that hands both over; it states no requirement of its own and
        // its ledger row takes the status of §13.6.2 and §13.7.2.1, `implemented` for the normal
        // appearance (ADR 1946).
        // §13.7.2.3.5's snapshot, while the activation that invoked its view stands (ADR 3889).
        b"RichMedia" if view.snapshot => rich_media_snapshot(document, annotation, &mut stream),
        b"3D" | b"RichMedia" => Err(Refusal::NotDerivable(
            "its clause requires the appearance stream for the annotation's inactive state, and \
             the artwork behind it is clause 13's",
        )),
        // **§12.5.6.17 draws §13.4's poster**, the one entry of the movie dictionary that is a
        // shape the file states rather than a frame of film. [`movie_poster`] has the reading and
        // ADR 1561 the placement.
        b"Movie" => movie_poster(document, annotation, &mut stream),
        // **§12.5.6.22 states geometry and it is not a mark.** Table 193's `/FixedPrint` and
        // Table 194's `/Matrix`, `/H` and `/V` describe what happens to the annotation's
        // *rectangle*, under a sentence that is a `shall` on rendering rather than on printing —
        // "When rendering a watermark annotation with a FixedPrint entry, the following
        // behaviour shall occur" — ending:
        //
        // > it shall be used in place of the annotation rectangle referred to in steps 2 and 3
        // > of "Algorithm: appearance streams"
        //
        // Steps 2 and 3 of §12.5.5 are what place a *stored* stream, so every word of it is
        // about where an appearance goes and none of it about what an appearance contains.
        // A watermark with no `/AP` therefore has nothing to derive, for a reason that is the
        // opposite of a silence: the clause is entirely about the annotation this reader is not
        // being given. The placement side of it is `crate::annotation::fixed_print`, which carries
        // the clause out on the annotations that *do* carry an appearance stream (ADRs 0906 and
        // 0934).
        b"Watermark" => Err(Refusal::NotDerivable(
            "its clause states where an appearance stream is placed rather than a mark to draw, \
             and Table 194's entries all transform the annotation rectangle",
        )),
        // §12.5.6.18 leaves a `Screen` with no appearance stream nothing to draw. The sentence
        // that once stated so outright ("If AP is not present, the screen annotation shall not have
        // a default visual appearance and shall not be printed.") is struck by Errata Collection 3,
        // issue 42, so drawing nothing is this reader's choice, not a quotation of the clause: Table
        // 190 states no artwork of its own, and its `/MK` cell gives `/I` as "the icon used in
        // generating the appearance referred to by the screen annotation's AP entry", which
        // describes how a *stored* stream was made rather than a second route (ADR 0901 as
        // qualified by ADR 2818). `crate::annotation::construct` answers the subtype before
        // reaching this function; [`for_annotation`] has no such caller in front of it.
        b"Screen" => Err(Refusal::NotDerivable(
            "§12.5.6.18 and Table 190 state no artwork for a screen annotation without an AP \
             entry, so nothing is drawn for it",
        )),
        // Every subtype Table 171 defines has an arm above, except `Popup` and `Projection` —
        // two of the three Table 166 excepts from needing an appearance dictionary at all,
        // "Annotations whose Subtype value is Popup, Projection or Link", so nothing asks this
        // function for either, and `crate::annotation::construct` answers both before it. The
        // third, `Link`, has an arm because §12.5.6.5's border is a mark a viewer draws whether
        // or not a writer owed a dictionary for it. So what is left is an annotation that states
        // no `/Subtype` — required by Table 166, and `issue7446.pdf` is the corpus witness. It
        // has no subtype clause, so a sentence about one would be false of the only case that can
        // arrive here.
        _ => Err(Refusal::NotDerivable(
            "Table 166 makes /Subtype required and this annotation states none, so no subtype \
             clause says what to draw",
        )),
    };

    let mut painted = match outcome {
        Ok(painted) => painted,
        Err(refusal) => Painted {
            drawn: false,
            report: Some(refusal),
        },
    };
    if let Some(refused) = stream.refused.take() {
        painted = Painted {
            drawn: false,
            report: Refusal::both(painted.report, Some(Refusal::NonFinite(refused))),
        };
    }
    let content = painted.drawn.then(|| stream.text.clone().into_bytes());
    let stood_in = match &painted.report {
        Some(Refusal::Text(
            Owed::FontNotInResources(name) | Owed::SetInAnotherFont { name, .. },
        )) => Some(name.clone()),
        _ => None,
    };
    Constructed {
        content,
        report: painted.report.map(|refusal| refusal.detail()),
        stood_in,
        resources: stream.finish(document),
        bounded,
    }
}

/// The document's interactive form dictionary (§12.7.3), if the catalog names one.
///
/// An `/AcroForm` of another type is read as none, and logged as `FIELD_ENTRY_UNUSABLE`.
pub(crate) fn interactive_form(document: &Document) -> Option<Dictionary> {
    // not a repair: a catalog that cannot be read is fatal to the document
    // (`SyntaxError::TrailerMissing`), and nothing is read in its place.
    let catalog = document.catalog().ok()?;
    let entry = document.get_key(&catalog, "AcroForm");
    let form = entry.as_dict().cloned();
    if form.is_none() && !entry.is_null() {
        document.record_repair(
            &crate::repair::FIELD_ENTRY_UNUSABLE,
            pdf_syntax::Site::WholeFile,
        );
    }
    form
}

/// [`interactive_form`], or an empty dictionary where the document has none: Table 29 makes
/// `/AcroForm` optional, and a document without one states no entry of it.
fn interactive_form_or_empty(document: &Document) -> Dictionary {
    // not a repair: an absent interactive form states no entries; one of the wrong type has been
    // logged by `interactive_form`.
    interactive_form(document).unwrap_or_default()
}

/// Table 224's `/DR`, "a resource dictionary … containing default resources … that shall be
/// used by form field appearance streams".
///
/// §12.7.4.3 makes it the whole of a constructed appearance's `/Resources`, and §12.5.6.6 sends
/// a free text annotation to the same subclause, so it is where *any* `/DA`'s font is looked
/// up — not only a field's. A document with no interactive form dictionary has none, and a
/// `/DA` naming a font is then naming nothing, which is reported by name.
fn default_resources(document: &Document) -> Dictionary {
    interactive_form(document).map_or_else(Dictionary::new, |form| {
        dictionary_entry(document, &form, "DR", &crate::repair::FIELD_ENTRY_UNUSABLE)
    })
}

/// An existing appearance stream with §12.7.4.3's new marks spliced into it.
pub(crate) struct Regenerated {
    /// The stored stream's own bytes, with the `/Tx` marked-content region replaced.
    pub content: Vec<u8>,
    /// The stream's `/Resources` with `/DR`'s entries added under the clause's precedence.
    pub resources: Dictionary,
    /// What the clause asked for and did not get, for the report.
    pub report: Option<String>,
    /// Whether the value was laid out at all: `false` where nothing could be, and the stored
    /// marks are what [`Self::content`] still holds (ADR 4342 names a repair only where it made
    /// one).
    pub laid_out: bool,
}

/// Rewrites the variable-text region of an appearance stream the file already carries.
///
/// §12.7.4.3's closing paragraph states the operation, and it is a *splice* rather than a
/// replacement — which is the whole reason this function exists beside [`construct`]:
///
/// > The interactive PDF processor shall then replace the existing contents of the appearance
/// > stream from … BMC to the matching EMC with the corresponding new contents
///
/// > If the existing appearance stream contains no marked-content with tag … the new contents
/// > shall be appended to the end of the original stream.
///
/// Everything outside that pair survives, so a widget's own background, border and artwork are
/// kept and only the text is rewritten. `text_field_own_canvas_calc.pdf` is what makes the
/// difference visible: its whole stream is inside the pair and its field holds no value, so
/// the correct regeneration leaves the page blank — which `poppler` and `mupdf` also produce,
/// and a wholesale reconstruction from `/MK` would not.
///
/// The resources follow the same paragraph's first sentence: `/DR`'s entries are copied in,
/// and "If the DR and Resources dictionaries contain resources with the same name, the one
/// already in the Resources dictionary shall be left intact".
///
/// Returns `None` where the stream cannot be read, which leaves the caller drawing it as it
/// stands — the ordinary undecodable-appearance path reports that.
///
/// The view supplies the value and whether Table 199's `/F` applies to it: every value but the
/// one a person is still typing, which shows as typed until it is committed (ADR 1579).
pub(crate) fn regenerate(
    document: &Document,
    annotation: &Dictionary,
    stored: &pdf_syntax::Stream,
    bbox: [f32; 4],
    view: crate::view::AnnotationView<'_>,
    fonts: &LayoutFonts<'_>,
) -> Option<Regenerated> {
    let value = view.value;
    // §12.7.4.3, for a field Table 231 bit 26 makes rich text: "the following conventions are
    // not used, and the entire annotation appearance shall be regenerated each time the value is
    // changed". The splice below is one of those conventions (ADR 1635).
    if is_rich_text_field(document, annotation, value) {
        return Some(regenerated_whole(document, annotation, bbox, view, fonts));
    }
    let data = document.decoded_stream_data(stored)?;
    let source = &widget_characteristics(document, annotation);
    let width = Border::read(document, annotation, source, "BC")
        .map_or_default(|border| border.thickness());

    // The stream keeps its own `/Resources` with `/DR`'s added under them, so a `/DA` font name
    // the stream already defines is laid out in the font the stream will show it in.
    let resources = with_default_resources(document, stream_resources(document, stored));
    // §12.7.4.3 puts the appearance stream's `/BBox` at the origin, so the text is laid out in
    // the stream's own space rather than the page's.
    let (marks, report, invented) = match field_text(
        document,
        annotation,
        source,
        inset(bbox, width),
        value,
        // §12.7.4.3's regeneration rewrites the stream the file stores, and Table 170 makes that
        // the normal appearance: what a pointer is doing now is not written into a document.
        crate::view::Appearance::Normal,
        Asked::default(),
        Format::of(view),
        fonts,
        Some(&resources),
    ) {
        Ok(Some(laid_out)) => (
            laid_out.content,
            laid_out.owed.map(|owed| owed.detail()),
            laid_out.fonts,
        ),
        // A field with no value has no marks, and an empty marked-content region is the
        // "corresponding new contents" for it. This is the case the clause's own wording
        // makes different from leaving the stream alone.
        Ok(None) => ("/Tx BMC\nEMC\n".to_owned(), None, Vec::new()),
        // Nothing can be laid out, so the stored marks are the best the file offers and are
        // left where they are — with the shortfall named.
        Err(refusal) => {
            return Some(Regenerated {
                content: data.to_vec(),
                resources: stream_resources(document, stored),
                report: Some(refusal.detail()),
                laid_out: false,
            });
        }
    };

    Some(Regenerated {
        content: spliced(&data, marks.as_bytes()),
        // A font the layout invented — a stand-in for a name `/DR` does not define, or the face a
        // person's value is set in (ADR 6093) — is named by the spliced `Tf`, so it goes in
        // under that name, as a constructed stream's does.
        resources: with_stand_in_font(document, resources, invented),
        report,
        laid_out: true,
    })
}

/// Whether Table 231 bit 26 makes this widget's field a rich text field.
fn is_rich_text_field(document: &Document, annotation: &Dictionary, value: FieldValue<'_>) -> bool {
    let field = Field::read(document, annotation, value);
    field.kind == Some(FieldKind::Text) && field.flags & FLAG_RICH_TEXT != 0
}

/// A rich text field's whole appearance, built again in the stored stream's own box.
///
/// The construction [`construct`] makes for a widget with no stream at all — Table 192's
/// background and border, then the text — laid out in the stored stream's `/BBox` rather than in
/// `/Rect`, so §12.5.5's placement of the stream the file states, `/Matrix` and all, carries it
/// onto the page as it carried the old one. Table 192's `/R` is that `/Matrix`'s to carry: a
/// producer states the turn there, and drawing it again inside the box would turn the field twice.
fn regenerated_whole(
    document: &Document,
    annotation: &Dictionary,
    bbox: [f32; 4],
    view: crate::view::AnnotationView<'_>,
    fonts: &LayoutFonts<'_>,
) -> Regenerated {
    let mut whole = annotation.clone();
    whole.insert(
        Name::new(b"Rect".to_vec()),
        Object::Array(
            bbox.iter()
                .map(|edge| Object::Real(f64::from(*edge)))
                .collect(),
        ),
    );
    if let Some(mut characteristics) = document.get_key(annotation, "MK").as_dict().cloned() {
        characteristics.remove("R");
        whole.insert(
            Name::new(b"MK".to_vec()),
            Object::Dictionary(characteristics),
        );
    }
    let constructed = construct(document, &whole, b"Widget", view, bbox, fonts);
    let laid_out = constructed.content.is_some();
    Regenerated {
        // not a repair: the content this program constructed, empty where it drew nothing, not a
        // value the file states.
        content: constructed.content.unwrap_or_default(),
        resources: constructed.resources,
        report: constructed.report,
        laid_out,
    }
}

/// Replaces the `/Tx BMC` … `EMC` region of a content stream, or appends where there is none.
///
/// The clause's parenthesis is the whole of the second case: "If the existing appearance stream
/// contains no marked-content with tag Tx, the new contents shall be appended to the end of the
/// original stream."
///
/// *Matching* `EMC` is what makes this a scan rather than a search: §14.6.1 nests marked
/// content, so the first `EMC` after the `/Tx BMC` may close something else. Depth is counted
/// over `BMC`, `BDC` and `EMC` as whole tokens.
fn spliced(stream: &[u8], marks: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(stream.len().saturating_add(marks.len()));
    let Some(start) = find_tx_marked_content(stream) else {
        out.extend_from_slice(stream);
        out.push(b'\n');
        out.extend_from_slice(marks);
        return out;
    };

    let mut depth = 0i32;
    // not a repair: a slice bound of a position this program found in the stream, not a value the
    // file states.
    let mut lexer = pdf_syntax::Lexer::new(stream.get(start..).unwrap_or_default());
    let mut end = stream.len();
    while let Some(token) = lexer.next_token() {
        let pdf_syntax::Token::Keyword(word) = token else {
            continue;
        };
        match word {
            b"BMC" | b"BDC" => depth = depth.saturating_add(1),
            b"EMC" => {
                depth = depth.saturating_sub(1);
                if depth <= 0 {
                    end = start.saturating_add(lexer.position());
                    break;
                }
            }
            _ => {}
        }
    }

    // not a repair: a slice bound of a position this program found in the stream, not a value the
    // file states.
    out.extend_from_slice(stream.get(..start).unwrap_or_default());
    out.extend_from_slice(marks);
    out.extend_from_slice(stream.get(end..).unwrap_or_default());
    out
}

/// Finds where a `/Tx BMC` begins, as a byte offset into a content stream.
///
/// Lexed rather than searched for as a substring: `(/Tx BMC)` inside a string operand is not
/// an operator, and a stream that shows one would otherwise be spliced in the middle of its
/// own text.
fn find_tx_marked_content(stream: &[u8]) -> Option<usize> {
    let mut lexer = pdf_syntax::Lexer::new(stream);
    let mut tag_at = None;
    let mut tag = false;
    loop {
        let before = lexer.position();
        let token = lexer.next_token()?;
        match token {
            pdf_syntax::Token::Name(name) if name == b"Tx" => {
                tag = true;
                tag_at = Some(before);
            }
            pdf_syntax::Token::Keyword(word) if word == b"BMC" && tag => return tag_at,
            _ => tag = false,
        }
    }
}

/// A stream's own `/Resources`, which §12.7.4.3 has `/DR` added to rather than replaced.
fn stream_resources(document: &Document, stream: &pdf_syntax::Stream) -> Dictionary {
    dictionary_entry(
        document,
        &stream.dict,
        "Resources",
        &crate::repair::FORM_RESOURCES_NOT_A_DICTIONARY,
    )
}

/// The dictionary `resources` gives `category`, to be added to; an empty one where it gives none.
///
/// Table 34 makes every category a dictionary, and §7.3.10 lets any value be an indirect
/// reference to it, so the entry is resolved before it is read: a reference taken as written is
/// no dictionary, and adding to the empty one in its place would lose every resource the category
/// names. One that resolves to another type is read as empty and logged (ADR 9727).
fn resource_category(document: &Document, resources: &Dictionary, category: &str) -> Dictionary {
    dictionary_entry(
        document,
        resources,
        category,
        &crate::repair::RESOURCE_CATEGORY_NOT_A_DICTIONARY,
    )
}

/// Copies `/DR`'s resources into a stream's own, keeping the stream's where both name one.
///
/// §12.7.4.3 states the precedence:
///
/// > If the DR and Resources dictionaries contain resources with the same name, the one
/// > already in the Resources dictionary shall be left intact, not replaced with the
/// > corresponding value from the DR dictionary.
///
/// "The same name" is the *resource's* name rather than the category's, so the merge is two
/// levels deep: a stream that names a `/Font` of its own still gains `/DR`'s other fonts. Either
/// side may write a category as a reference (§7.3.10), so both are resolved before they are merged;
/// a category only `/DR` has is taken as it is written.
fn with_default_resources(document: &Document, mut resources: Dictionary) -> Dictionary {
    let defaults = default_resources(document);
    for (category, entry) in defaults.iter() {
        let own = resources
            .get_by_name(category)
            .map(|own| document.resolve(own));
        let Some(own) = own.filter(|own| !own.is_null()) else {
            resources.insert(category.clone(), entry.clone());
            continue;
        };
        let from_default = document.resolve(entry);
        // §14.2's `/ProcSet` is an array, and the stream's own stands.
        let Some(from_default) = from_default.as_dict() else {
            continue;
        };
        let mut merged = if let Object::Dictionary(own) = own {
            own
        } else {
            // Table 34 gives the category a dictionary; one of another type is read as empty.
            document.record_repair(
                &crate::repair::RESOURCE_CATEGORY_NOT_A_DICTIONARY,
                pdf_syntax::Site::WholeFile,
            );
            Dictionary::new()
        };
        for (name, resource) in from_default.iter() {
            if merged.get_by_name(name).is_none() {
                merged.insert(name.clone(), resource.clone());
            }
        }
        resources.insert(category.clone(), Object::Dictionary(merged));
    }
    resources
}

/// Whether §12.7.4.3 has this annotation's appearance constructed rather than read from `/AP`.
///
/// Table 224's `/NeedAppearances` is "a flag specifying whether to construct appearance streams
/// and appearance dictionaries for all widget annotations in the document", and §12.7.2 says
/// what the writer is admitting by setting it: "If such an object defines an appearance stream,
/// the appearance shall be consistent with the object's current value as a field" — so a stored
/// stream under this flag may not be.
///
/// **It does not reach every widget, and the reason is in the field types rather than in this
/// flag.** §12.7.4.3's subject is a field "that may contain text whose value is not known until
/// viewing time", and three of the four field types have no such text:
///
/// - a push-button is "a purely interactive control that responds immediately to user input
///   without retaining a permanent value" (§12.7.5.2.2), so there is nothing for `/V` to hold —
///   Errata Collection 3 strikes "Because this type of retains no permanent
///   value, it shall not use the V and DV entries in the field dictionary" with no replacement
///   (Issue #386, `/State` `Review` `Completed`), leaving the definition it drew its reason
///   from;
/// - a check box's and a radio button's states each "shall be defined by an appearance stream in
///   the appearance dictionary of the field's widget annotation" (§12.7.5.2.3, §12.7.5.2.4), and
///   the value selects among them rather than describing them;
/// - a signature field's value is a signature dictionary, and signing "entails updating at
///   least the V entry and usually also the AP entry" (§12.7.5.5).
///
/// Only a text field and a choice field hold text the clause has a processor lay out, so only
/// those two have their stored appearance set aside. Regenerating the others would throw away
/// artwork the file does state in exchange for nothing the clause asks for.
///
/// # The second reason, which is not the flag
///
/// **A value this program replaced makes the stored stream stale whatever the flag says.**
/// §12.7.2's sentence — "\[i]f such an object defines an appearance stream, the appearance shall
/// be consistent with the object's current value as a field" — is an obligation on whoever wrote
/// the file, and the file kept it: the stream matches the `/V` the file states. It stops being
/// kept the moment §12.7.6.3's reset, §12.7.8's import or a person's typing replaces that value,
/// and at that point drawing the stored stream would show a value the field no longer has, which
/// is the one failure this clause family exists to prevent. §12.7.4.3 states the algorithm for
/// exactly the two field types whose text is "not known until viewing time", and it is the only
/// construction available. The clause's own strongest form of this is one line further on, for a
/// `RichText` field: "the entire annotation appearance shall be regenerated each time the value
/// is changed".
///
/// Without this, a widget with a stored `/AP` in a document that does not set `/NeedAppearances`
/// would show its *old* value after an import or a reset, silently. The fixtures that state no
/// `/AP` cannot see it, because that is the path that constructs rather than splices.
pub(crate) fn regenerates(
    document: &Document,
    annotation: &Dictionary,
    subtype: &[u8],
    value: FieldValue<'_>,
) -> bool {
    if subtype != b"Widget" {
        return false;
    }
    if matches!(value, FieldValue::Stored) && !need_appearances(document) {
        return false;
    }
    matches!(
        Field::read(document, annotation, FieldValue::Stored).kind,
        Some(FieldKind::Text | FieldKind::Choice { .. })
    )
}

/// Whether a widget's stored normal appearance is set aside and constructed from `/V` because the
/// writer broke Table 225's sentence, the repair ADR 4338 point 3 makes and names.
///
/// ISO 32000-2 §12.7.3, Table 224, of `NeedAppearances`:
///
/// > A PDF writer shall include this key, with a value of true , if it has not provided
/// > appearance streams for all visible widget annotations present in the document.
///
/// A text or choice field whose stored `/V` holds a value, whose form does not set the flag, and
/// whose widget's stream shows no text where §12.7.4.3 puts the value has an appearance stream
/// that does not provide the field's appearance, and the flag was owed. It is read as if the flag
/// were set for this widget. The alternative is a filled field printed blank, the defect
/// `doc/rfc/0017` §0 records in three other readers. Asked only where [`regenerates`] said no:
/// the flag already set, or a value this program replaced, constructs the appearance anyway.
///
/// "Shows no text" is read off the stream's operators: inside its `/Tx` marked-content sequence
/// where it has one, which is where §12.7.4.3 puts the value, and over the whole stream where it
/// has none. A text-showing operator (§9.4.3) or a form drawn with `Do`, which may show text of
/// its own, is text, so this repairs only a stream that certainly shows none of the value.
pub(crate) fn repairs(
    document: &Document,
    annotation: &Dictionary,
    subtype: &[u8],
    stored: &pdf_syntax::Stream,
    value: FieldValue<'_>,
) -> bool {
    if subtype != b"Widget" || !matches!(value, FieldValue::Stored) {
        return false;
    }
    // Asked of every stored widget appearance on every page that `/AS` did not select from
    // states, so every question the widget's own dictionary answers goes first and a field's
    // ancestors are read last: the launch gate's `opt_demo.pdf` paid for parsing its widgets'
    // parent fields, which its first frame never otherwise reads (ADR 4341). A stream selected
    // from Table 170's state subdictionary is a button's (§12.7.5.2.3, §12.7.5.2.4) and is never
    // asked; where a producer gave a text field states anyway, ADR 4340's first check still names
    // a printed field without its value.
    if let Some(kind) = document.get_key(annotation, "FT").as_name()
        && !matches!(kind.as_bytes(), b"Tx" | b"Ch")
    {
        return false;
    }
    // The widget's own `/V`, where it states one, is the nearest and so the field's (§12.7.4.1).
    if annotation
        .get("V")
        .is_some_and(|stated| !holds_a_value(&document.resolve(stated)))
    {
        return false;
    }
    if !document
        .decoded_stream_data(stored)
        .is_some_and(|data| shows_no_text(&data))
    {
        return false;
    }
    let Some((kind, value)) = stated_up_the_chain(document, annotation) else {
        return false;
    };
    if !matches!(kind.as_deref(), Some(b"Tx" | b"Ch")) {
        return false;
    }
    value.as_ref().is_some_and(holds_a_value)
}

/// Whether a field's `/V` holds something to show: a text string with more than whitespace, or
/// a choice field's non-empty array of chosen items.
fn holds_a_value(value: &Object) -> bool {
    match value {
        Object::String(bytes) => !pdf_syntax::text_string(bytes).trim().is_empty(),
        Object::Array(items) => !items.is_empty(),
        _ => false,
    }
}

/// A widget's `/FT` and `/V` by §12.7.4.1's inheritance, nearest dictionary first, or `None`
/// for a `/Parent` chain that returns on itself: no hierarchy, so inheritance gives it nothing
/// to have been owed an appearance for.
///
/// The two entries [`repairs`] asks, read without the copies `crate::inheritance::Inherited`
/// makes for the many entries a construction reads. The bound on the walk is the cycle check:
/// every object number is passed once.
fn stated_up_the_chain(
    document: &Document,
    widget: &Dictionary,
) -> Option<(Option<Vec<u8>>, Option<Object>)> {
    let mut kind = None;
    let mut value = None;
    let mut seen: Vec<pdf_syntax::ObjectId> = Vec::new();
    let mut current = widget.get("Parent").and_then(Object::as_reference);
    let take = |dict: &Dictionary, kind: &mut Option<Vec<u8>>, value: &mut Option<Object>| {
        if kind.is_none()
            && let Some(name) = document.get_key(dict, "FT").as_name()
        {
            *kind = Some(name.as_bytes().to_vec());
        }
        if value.is_none() {
            let stated = document.get_key(dict, "V");
            if !stated.is_null() {
                *value = Some(stated);
            }
        }
    };
    take(widget, &mut kind, &mut value);
    while let Some(id) = current {
        if seen.contains(&id) {
            return None;
        }
        seen.push(id);
        let parent = document.value_of(id);
        let Some(dict) = parent.as_dict() else {
            break;
        };
        take(dict, &mut kind, &mut value);
        current = dict.get("Parent").and_then(Object::as_reference);
    }
    Some((kind, value))
}

/// Whether a content stream shows no text where §12.7.4.3 puts a field's value: see [`repairs`].
fn shows_no_text(stream: &[u8]) -> bool {
    // not a repair: a slice bound of a position this program found in the stream, not a value the
    // file states.
    let start = find_tx_marked_content(stream);
    let region = start.map_or(stream, |start| stream.get(start..).unwrap_or_default());
    let inside_tx = start.is_some();
    let mut lexer = pdf_syntax::Lexer::new(region);
    let mut depth = 0i32;
    while let Some(token) = lexer.next_token() {
        let pdf_syntax::Token::Keyword(word) = token else {
            continue;
        };
        match word {
            b"Tj" | b"TJ" | b"'" | b"\"" | b"Do" => return false,
            b"BMC" | b"BDC" => depth = depth.saturating_add(1),
            b"EMC" if inside_tx => {
                depth = depth.saturating_sub(1);
                if depth <= 0 {
                    return true;
                }
            }
            _ => {}
        }
    }
    true
}

/// Table 224's `/NeedAppearances` is true, read once per document.
///
/// [`regenerates`] asks it of every widget with a stored stream on every page, and the reading is
/// a copy of the catalog and of the form dictionary, `/Fields` and `/DR` included: about 13.7
/// thousand instructions a widget on `opt_demo.pdf`'s first frame, nine times, for one answer
/// that is a function of the bytes. So it is kept beside the document as ADR 2448 keeps a field's
/// inherited entries (ADR 4344).
fn need_appearances(document: &Document) -> bool {
    *document.derived::<NeedAppearances>().0.get_or_init(|| {
        interactive_form(document).is_some_and(|form| {
            matches!(
                document.get_key(&form, "NeedAppearances"),
                Object::Boolean(true)
            )
        })
    })
}

/// [`need_appearances`]' memo: unset until the first widget asks.
#[derive(Debug, Default)]
struct NeedAppearances(std::sync::OnceLock<bool>);

/// What §7.5.6's writer puts in a widget's `/AP` after a person has changed its value.
///
/// The same two constructions the *drawing* path chooses between, which is the point of this
/// existing rather than a third one: [`regenerate`] where the file already carries a stream,
/// [`construct`] where it does not. What a saved file shows is then what this program shows,
/// because it is the same bytes — and a reader that ignores Table 224's `/NeedAppearances` sees
/// the new value rather than the old one.
pub(crate) enum ForSaving {
    /// There is nothing to write, and that is the clause's answer rather than a shortfall.
    ///
    /// §12.7.5.2.3 and §12.7.5.2.4 make a check box's and a radio button's states "defined by an
    /// appearance stream in the appearance dictionary of the field's widget annotation", which
    /// the *value* selects among — so writing the new `/V` is the whole of the change, and
    /// replacing `/AP` with one stream would destroy the states it selects from. A push button
    /// holds no value at all (§12.7.5.2.2) and a signature field's is a dictionary (§12.7.5.5).
    Selected,
    /// The streams to write.
    Stream(SavedAppearance),
    /// A check box's or radio button's states, each constructed, for a widget whose script set
    /// the glyph its on state draws (ADR 1676).
    States(SavedStates),
    /// The stream this program cannot produce, so Table 224's flag is what the file gets.
    Owed,
}

/// The appearance states of a toggling button this program constructs, by Table 170's names.
///
/// §12.7.5.2.3 keeps each state "defined by an appearance stream in the appearance dictionary of
/// the field's widget annotation", and "\[t]he appearance for the off state is optional but, if
/// present, shall be stored in the appearance dictionary under the name Off". So the on state is
/// written under the name the widget already selects it by, and `Off` beside it.
pub(crate) struct SavedStates {
    /// Each state's name and stream, the on state first.
    pub states: Vec<(Name, SavedStream)>,
}

/// A text or choice widget's appearances once its value has changed.
pub(crate) struct SavedAppearance {
    /// Table 170's `/N`.
    pub normal: SavedStream,
    /// Table 170's `/R` and `/D`, where the widget states them: each regenerated from its own
    /// stream, or `None` where it is to be removed and so default to `/N` (ADR 3954).
    pub others: Vec<(&'static str, Option<SavedStream>)>,
}

/// One appearance stream, and the dictionary of the stream it stands in for.
pub(crate) struct SavedStream {
    /// The stream's own bytes, uncompressed.
    pub content: Vec<u8>,
    /// §12.7.4.3's `/Resources`, built from `/DR` by whichever construction produced the bytes.
    pub resources: Dictionary,
    /// §8.10.2's `/BBox`, in the space the bytes are written in.
    pub bbox: [f32; 4],
    /// The dictionary of the stream this stands in for, when the widget already had one.
    ///
    /// Carried so that the entries §8.10.2 and §12.5.5 read from it — `/Type`, `/Subtype`,
    /// `/Matrix`, and anything else its producer stated — survive a rewrite of its marks. Only
    /// the bytes and what describes the bytes are replaced. The stream itself is not: the new
    /// one is a new object, because another annotation may name the old (ADR 3953).
    pub replaces: Option<Dictionary>,
    /// What the clause asked for and did not get, for the caller to say.
    pub report: Option<String>,
}

/// Builds what a widget's `/AP` should hold once a person has changed the field's value.
///
/// [`regenerates`] decides whether there is anything to build, and it is the same decision the
/// drawing path makes: only a text field and a choice field hold text §12.7.4.3 has a processor
/// lay out. Asking it here rather than repeating its reasoning is what stops a saved check box
/// from losing the states its `/V` selects among.
///
/// `displayed` is what a host-supplied runner's format displayed for the value, which a saved
/// file draws as the viewer did (ADR 1603). `scripted` is what scripts set on the field that the
/// appearance draws: a widget [`constructs_for_script`] says is constructed anew is constructed
/// here too, whatever its stored stream, so that the saved file shows what the viewer did (ADR
/// 1617). `names` is the save's one record of the subset names its file holds, which §9.9.2's
/// "different subsets of the same font in the same PDF file shall have different tags" makes
/// one for every appearance the save writes (ADR 2832).
pub(crate) fn for_saving(
    document: &Document,
    annotation: &Dictionary,
    value: FieldValue<'_>,
    displayed: Option<&crate::view::Displayed>,
    scripted: &[crate::view::Property],
    names: &mut SubsetNames,
) -> ForSaving {
    let constructed_for_script =
        !scripted.is_empty() && constructs_for_script(document, annotation, scripted);
    // A check box's or radio button's style is its on state's glyph, and §12.7.5.2.3 keeps that
    // state as one stream among the appearance dictionary's, which one constructed stream would
    // replace: so each state is constructed and written under its own name, and only a widget
    // whose on state has no name to be written under is left to Table 224's flag (ADR 1676).
    if constructed_for_script && is_toggling(document, annotation) {
        return toggling_states(document, annotation, scripted, names)
            .map_or(ForSaving::Owed, ForSaving::States);
    }
    if !constructed_for_script && !regenerates(document, annotation, b"Widget", value) {
        return ForSaving::Selected;
    }
    let Ok(rect) = rectangle(document, annotation) else {
        return ForSaving::Owed;
    };
    let normal = document
        .get_key(annotation, "AP")
        .as_dict()
        .and_then(|appearances| appearances.get("N").cloned());
    let stored = normal
        .as_ref()
        .map(|entry| document.resolve(entry))
        .and_then(|entry| entry.as_stream().cloned())
        .filter(|_| !constructed_for_script);

    if let Some(stored) = stored {
        let Some(normal) =
            regenerated_for_saving(document, annotation, &stored, rect, value, displayed, names)
        else {
            return ForSaving::Owed;
        };
        // Table 170 gives `/R` and `/D` "Default value: the value of the N entry", so each stored
        // one is a stream a reader draws on hover and on press, and it shows the value it was
        // written with. Each is regenerated from its own stream, as the drawing path splices
        // the value into whichever state it shows; one that cannot be is removed, so that it
        // defaults to the `/N` just built (ADR 3954).
        let appearances = document.get_key(annotation, "AP").as_dict().cloned();
        let others = ["R", "D"]
            .into_iter()
            .filter_map(|key| {
                let entry = appearances.as_ref()?.get(key)?.clone();
                let stream = document.resolve(&entry).as_stream().cloned();
                let rebuilt = stream.and_then(|stream| {
                    regenerated_for_saving(document, annotation, &stream, rect, value, displayed, names)
                        // A state that drew all of itself before and would draw only part now is
                        // better left to `/N`, whose shortfall the caller already reports.
                        .filter(|rebuilt| rebuilt.report.is_none())
                });
                Some((key, rebuilt))
            })
            .collect();
        return ForSaving::Stream(SavedAppearance { normal, others });
    }

    // With no stream to splice into, the appearance is built from Table 192's characteristics
    // and the field's value, in the form space §12.7.4.3 states for a new one ([`in_form_box`]).
    let (posed, rect) = in_form_box(annotation, rect);
    let constructed = construct(
        document,
        &posed,
        b"Widget",
        crate::view::AnnotationView {
            value,
            displayed,
            scripted,
            ..crate::view::AnnotationView::default()
        },
        rect,
        &names.fonts(document),
    );
    let Some(content) = constructed.content else {
        // A field with no value, no background and no border draws nothing, and there is no
        // stream to *replace* here — so adding an object that draws nothing would grow the file
        // to no purpose.
        return match constructed.report {
            Some(_) => ForSaving::Owed,
            None => ForSaving::Selected,
        };
    };
    let Ok(resources) = variable_text::for_a_file_in(document, &constructed.resources, names)
    else {
        return ForSaving::Owed;
    };
    // A stored `/R` or `/D` beside no stored `/N` was drawn with the old value too, and with
    // nothing of its own to splice into it goes, to default to the `/N` constructed here.
    let appearances = document.get_key(annotation, "AP").as_dict().cloned();
    let others = ["R", "D"]
        .into_iter()
        .filter(|key| {
            appearances
                .as_ref()
                .is_some_and(|stated| stated.get(key).is_some())
        })
        .map(|key| (key, None))
        .collect();
    ForSaving::Stream(SavedAppearance {
        normal: SavedStream {
            content,
            resources,
            bbox: rect,
            replaces: None,
            report: constructed.report,
        },
        others,
    })
}

/// One stored appearance stream of a widget with the field's value spliced into it, as
/// [`for_saving`] writes it, or `None` where it cannot be.
fn regenerated_for_saving(
    document: &Document,
    annotation: &Dictionary,
    stored: &pdf_syntax::Stream,
    rect: [f32; 4],
    value: FieldValue<'_>,
    displayed: Option<&crate::view::Displayed>,
    names: &mut SubsetNames,
) -> Option<SavedStream> {
    // §12.5.5 reads the stream's own `/BBox`; §12.7.4.3 states the one to use when it has
    // none, and `crate::annotation` argues why that extension rather than a refusal.
    // A `/BBox` present and not four numbers is read as absent, `FORM_BBOX_UNUSABLE`.
    let stated_bbox = crate::annotation::rectangle(document, &stored.dict, "BBox");
    if stated_bbox.is_none() && stored.dict.get("BBox").is_some() {
        document.record_repair(
            &crate::repair::FORM_BBOX_UNUSABLE,
            pdf_syntax::Site::WholeFile,
        );
    }
    let bbox = stated_bbox.unwrap_or([0.0, 0.0, rect[2] - rect[0], rect[3] - rect[1]]);
    // A saved file is read by somebody who is not typing into it, so its appearance is the
    // formatted one whatever the field's state here (ADR 1579).
    let view = crate::view::AnnotationView {
        value,
        displayed,
        ..crate::view::AnnotationView::default()
    };
    let fonts = names.fonts(document);
    let regenerated = regenerate(document, annotation, stored, bbox, view, &fonts)?;
    // A value set in a face from this machine is saved with the face subset and embedded;
    // where its licence forbids that, the flag Table 224 gives a writer for an appearance it
    // did not provide is the honest answer (ADR 1425).
    // not a repair: a face that cannot be written is that function's own refusal, which leaves the
    // widget owing its appearance.
    let resources = variable_text::for_a_file_in(document, &regenerated.resources, names).ok()?;
    Some(SavedStream {
        content: regenerated.content,
        resources,
        bbox,
        replaces: Some(stored.dict.clone()),
        report: regenerated.report,
    })
}

/// The widget posed with its `/Rect` at the origin, and that rectangle: the form space ISO 32000-2
/// §12.7.4.3 states for an appearance stream a processor writes.
///
/// > The lower-left corner of the bounding box ( BBox ) is set to coordinates (0, 0) in the form
/// > coordinate system. The box's top and right coordinates are taken from the dimensions of the
/// > annotation rectangle (the Rect entry in the widget annotation dictionary).
///
/// A construction reads the widget's own `/Rect` for its geometry, so posing the widget there is
/// what makes every mark it writes land in that box; with no `/Matrix`, §12.5.5's algorithm
/// carries the box back onto the widget's `/Rect` by a translation, and the page draws what it
/// drew before the save (ADR 2818). The pose is only what the construction reads: the widget the
/// file is written with keeps its `/Rect`.
fn in_form_box(annotation: &Dictionary, rect: [f32; 4]) -> (Dictionary, [f32; 4]) {
    let form = [
        0.0,
        0.0,
        (rect[2] - rect[0]).abs(),
        (rect[3] - rect[1]).abs(),
    ];
    let mut posed = annotation.clone();
    posed.insert(
        Name::new(&b"Rect"[..]),
        Object::Array(
            form.iter()
                .map(|edge| Object::Real(f64::from(*edge)))
                .collect(),
        ),
    );
    (posed, form)
}

/// A toggling button's on and off states, each constructed as the page draws it (ADR 1676).
///
/// The page draws such a widget by constructing it in whichever state it is in
/// ([`constructs_for_script`]), so a saved file shows what the viewer did only if both states are
/// that construction: the on state is the glyph Table 192's `/CA` names, the off state the
/// background and border alone. Each is constructed from the widget posed in that state by its
/// `/AS`, which is the entry §12.7.5.2.3 has decide "which appearance to use" — the value a person
/// or a script gave the field selects among the states and does not change what either draws.
///
/// `None` where the on state has no name ([`on_state`]), or a state's construction refuses and
/// leaves nothing to write: the widget is then owed to the next reader, as before.
fn toggling_states(
    document: &Document,
    annotation: &Dictionary,
    scripted: &[crate::view::Property],
    names: &mut SubsetNames,
) -> Option<SavedStates> {
    let on = on_state(document, annotation)?;
    // not a repair: an absent or malformed `/Rect` is refused as `Refusal::Missing("/Rect")` by
    // the constructions below; with no frame there is no state to save, and it stays owed.
    let (at_origin, rect) = in_form_box(annotation, rectangle(document, annotation).ok()?);
    let mut states = Vec::new();
    // One for both states, which are the same widget in the same face.
    let fonts = names.fonts(document);
    for name in [on, Name::new(OFF)] {
        let mut posed = at_origin.clone();
        posed.insert(Name::new(&b"AS"[..]), Object::Name(name.clone()));
        let constructed = construct(
            document,
            &posed,
            b"Widget",
            crate::view::AnnotationView {
                scripted,
                ..crate::view::AnnotationView::default()
            },
            rect,
            &fonts,
        );
        let content = match constructed.content {
            Some(content) => content,
            // An off state with no background and no border draws nothing, and that is what the
            // page shows for it; an empty stream says so where the producer's would draw its own.
            None if constructed.report.is_none() => Vec::new(),
            None => return None,
        };
        // not a repair: a face that cannot be written (its licence or program) is that
        // function's own refusal, which leaves the widget unwritten and owed, as above.
        let resources =
            variable_text::for_a_file_in(document, &constructed.resources, names).ok()?;
        states.push((
            name,
            SavedStream {
                content,
                resources,
                bbox: rect,
                replaces: None,
                report: constructed.report,
            },
        ));
    }
    Some(SavedStates { states })
}

/// The name a toggling widget's on state is selected by: the one state of its `/AP /N` that is
/// not `Off`, or, where the widget has no dictionary of states, its `/AS` or the field's `/V`
/// where either names a state other than `Off`.
///
/// §12.7.5.2.3 gives a check box two states and names only the off one, so the on state's name is
/// the file's: `None` where the file states none, or states two (ADR 1676).
pub(crate) fn on_state(document: &Document, annotation: &Dictionary) -> Option<Name> {
    let normal = document
        .get_key(annotation, "AP")
        .as_dict()
        .map(|appearances| document.get_key(appearances, "N"));
    if let Some(Object::Dictionary(states)) = normal {
        let mut on = states
            .iter()
            .map(|(name, _)| name)
            .filter(|name| name.as_bytes() != OFF);
        let first = on.next()?.clone();
        return on.next().is_none().then_some(first);
    }
    let field = Field::read(document, annotation, FieldValue::Stored);
    // not a repair: a field with no value is Null, the entry's absence, not a default value.
    [
        document.get_key(annotation, "AS"),
        field.value.unwrap_or(Object::Null),
    ]
    .iter()
    .filter_map(Object::as_name)
    .find(|name| name.as_bytes() != OFF)
    .cloned()
}

/// The entries a script's properties write, split by the dictionary each belongs on (ADR 1617).
///
/// RFC 0008 section 6.4 makes a script's change an edit beside the document, and this is what the
/// edit *is* in the file's own vocabulary: the entries a processor constructs a widget's appearance
/// from. ISO 32000-2 §12.5.6.19's Table 191 gives the widget its `/MK`:
///
/// > (Optional) An appearance characteristics dictionary (see "Table 192 - Entries in an appearance
/// > characteristics dictionary") that shall be used in constructing a dynamic appearance stream
/// > specifying the annotation's visual presentation on the page.
///
/// and §12.7.4.3's Table 228 gives the field its `/DA`:
///
/// > (Required; inheritable) The default appearance string containing a sequence of valid
/// > page-content graphics or text state operators that define such properties as the field's text
/// > size and colour.
///
/// So `fillColor` is Table 192's `/BG` and `strokeColor` its `/BC`, `borderStyle` Table 168's `/S`
/// in the widget's `/BS`, `textColor` a colour operator in `/DA`, `alignment` Table 228's `/Q`,
/// `charLimit` Table 232's `/MaxLen`, and `required` Table 227's bit 2 in `/Ff`. The spellings and
/// what each member names are Adobe's *JavaScript for Acrobat API Reference*, "Field properties" —
/// a documented choice under principle 5, the object model being ISO 21757-1's.
#[derive(Debug, Default)]
pub(crate) struct ScriptedEntries {
    /// On the widget annotation: Table 191's `/MK` and Table 166's `/BS`.
    pub(crate) widget: Vec<(Name, Object)>,
    /// On the field, every one of them inheritable: Table 228's `/DA` and `/Q`, Table 232's
    /// `/MaxLen`, and Table 226's `/Ff`.
    pub(crate) field: Vec<(Name, Object)>,
}

/// What a script's properties make of one widget: the entries to write, read against the
/// inherited values they replace.
///
/// **`textColor` is a colour operator after the `/DA`'s own**, the shape `AFNumber_Format`'s red
/// negative already takes above (ADR 1578 section 2): the producer's operators are replayed and the
/// colour after them is the one the text is shown in, so a font, a size or a `Tz` the producer
/// wrote is not rewritten by a property that named only a colour. A transparent text colour has no
/// operator — Table 192's empty array is a *background's* "no colour", and text has no such state
/// — so it writes nothing.
pub(crate) fn scripted_entries(
    document: &Document,
    annotation: &Dictionary,
    properties: &[crate::view::Property],
) -> ScriptedEntries {
    use crate::view::Property;
    let mut entries = ScriptedEntries::default();
    let mut characteristics: Option<Dictionary> = None;
    let mut style: Option<Dictionary> = None;
    // The operators the properties put after the producer's `/DA`, in the order set: one `/DA`
    // carries them all, so a colour and a size set together both stand.
    let mut appended: Vec<String> = Vec::new();
    let mut font: Option<(Option<String>, Option<f64>)> = None;
    let field = Field::read(document, annotation, FieldValue::Stored);
    for property in properties {
        match property {
            Property::FillColor(colour) | Property::StrokeColor(colour) => {
                let key = if matches!(property, Property::FillColor(_)) {
                    "BG"
                } else {
                    "BC"
                };
                characteristics
                    .get_or_insert_with(|| widget_characteristics(document, annotation))
                    .insert(Name::new(key.as_bytes()), colour_array(*colour));
            }
            // Table 168's `/S` and `/W`, in the one `/BS` both belong to.
            Property::BorderStyle(_) | Property::LineWidth(_) => {
                let (key, value) = match property {
                    Property::BorderStyle(border) => {
                        ("S", Object::Name(Name::new(border_style_name(*border))))
                    }
                    Property::LineWidth(width) => ("W", Object::Real(*width)),
                    _ => continue,
                };
                style
                    .get_or_insert_with(|| {
                        dictionary_entry(
                            document,
                            annotation,
                            "BS",
                            &crate::repair::ANNOTATION_ENTRY_UNUSABLE,
                        )
                    })
                    .insert(Name::new(key.as_bytes()), value);
            }
            Property::TextColor(colour) => {
                if let Some(operator) = colour_operator(*colour) {
                    appended.push(operator);
                }
            }
            Property::TextSize(size) => font.get_or_insert((None, None)).1 = Some(*size),
            Property::TextFont(named) => {
                font.get_or_insert((None, None)).0 = Some(named.resource.clone());
            }
            Property::Alignment(alignment) => entries.field.push((
                Name::new(&b"Q"[..]),
                Object::Integer(match alignment {
                    crate::view::Alignment::Left => 0,
                    crate::view::Alignment::Center => 1,
                    crate::view::Alignment::Right => 2,
                }),
            )),
            Property::CharLimit(limit) => entries.field.push((
                Name::new(&b"MaxLen"[..]),
                Object::Integer(i64::from(*limit)),
            )),
            Property::Required(on) => {
                const REQUIRED: i64 = 1 << 1;
                let flags = if *on {
                    field.flags | REQUIRED
                } else {
                    field.flags & !REQUIRED
                };
                entries
                    .field
                    .push((Name::new(&b"Ff"[..]), Object::Integer(flags)));
            }
            Property::Caption(..) | Property::Style(_) => {
                let (key, caption) = caption_entry(property);
                characteristics
                    .get_or_insert_with(|| widget_characteristics(document, annotation))
                    .insert(
                        Name::new(key.as_bytes()),
                        Object::String(
                            pdf_syntax::text_string::encode_text_string(&caption).into(),
                        ),
                    );
            }
            Property::Options(options) => entries.field.push(options_entry(options)),
            // `display`, `readonly` and the text flags are a view state's own (ADRs 1603, 1615).
            _ => {}
        }
    }
    if let Some(appearance) = scripted_appearance(document, &field, font, appended) {
        entries.field.push(appearance);
    }
    if let Some(characteristics) = characteristics {
        entries
            .widget
            .push((Name::new(&b"MK"[..]), Object::Dictionary(characteristics)));
    }
    if let Some(style) = style {
        entries
            .widget
            .push((Name::new(&b"BS"[..]), Object::Dictionary(style)));
    }
    entries
}

/// The one `/DA` a script's text properties write: the producer's string, the colour operators
/// after it, and one `Tf` where `textFont` or `textSize` was set (ADR 1762). `None` where no
/// property wrote one.
fn scripted_appearance(
    document: &Document,
    field: &Field,
    font: Option<(Option<String>, Option<f64>)>,
    mut appended: Vec<String>,
) -> Option<(Name, Object)> {
    let form = interactive_form_or_empty(document);
    let sources: Vec<&Dictionary> = field
        .chain()
        .into_iter()
        .chain(std::iter::once(&form))
        .collect();
    let stated_appearance = variable_text::bytes(document, &sources, "DA");
    // A `/DA` present and no string is read as none, and logged as `FIELD_ENTRY_UNUSABLE`.
    if stated_appearance.is_none()
        && sources
            .iter()
            .any(|source| !document.get_key(source, "DA").is_null())
    {
        crate::form::field_entry_unusable(document);
    }
    let mut appearance = stated_appearance.unwrap_or_default();
    // **`textFont` and `textSize` are one `Tf` after the producer's**, its other operand the
    // producer's own: §12.7.4.3 requires a `Tf` in every `/DA`, and the later of two in the
    // replayed string is the one the text is shown in (ADR 1762).
    if let Some((resource, size)) = font {
        let stated = variable_text::DefaultAppearance::parse(&appearance);
        // The font stays a `Name` from the producer's string to the `Tf` written, its bytes never
        // through text: §7.3.5's escape is `Name::escaped`'s, one statement for every writer of a
        // name (ADR 0453), and a `/DR` key such as `Helv#20Bold` keeps its SPACE escaped.
        let resource = resource
            .map(|resource| Name::new(resource.as_bytes()))
            .or(stated.font);
        // not a repair: neither the script nor the producer's string states a size, and §12.7.4.3
        // gives a `Tf` size of 0 the meaning "auto-sized".
        let size = size.or(stated.size_as_stated).unwrap_or(0.0);
        if let Some(resource) = resource {
            // not a repair: §7.3.3 has no spelling for an infinity or a NaN, and a script's
            // `textSize` is refused outside 0 to 32 767 and a stated size is the lexer's, so the
            // size is finite; a refusal builds no appearance rather than one with a size nobody
            // stated (ADR 6925).
            let size = variable_text::real_operand(size).ok()?;
            appended.push(format!("/{} {size} Tf", resource.escaped()));
        }
    }
    if appended.is_empty() {
        return None;
    }
    for operator in &appended {
        if !appearance.is_empty() {
            appearance.push(b' ');
        }
        appearance.extend_from_slice(operator.as_bytes());
    }
    Some((Name::new(&b"DA"[..]), Object::String(appearance.into())))
}

/// The font of the interactive form's `/DR` a script's `textFont` names, as `(base, resource)`:
/// the resource whose key is `asked`, or failing that the first whose `/BaseFont` is (ADR 1762).
///
/// §12.7.4.3 has a `/DA`'s `Tf` name a font of the `/DR` resource dictionary, so a font is written
/// by a key the form already holds, and only by one whose characters need no `#` escape in a name —
/// every key a producer writes for a form's font.
pub(crate) fn form_font(document: &Document, asked: &str) -> Option<(String, String)> {
    let form = interactive_form(document)?;
    let resources = document.get_key(&form, "DR");
    let fonts = document.get_key(resources.as_dict()?, "Font");
    let fonts = fonts.as_dict()?;
    let base_of = |font: &Object| {
        document
            .resolve(font)
            .as_dict()
            .and_then(|font| document.get_key(font, "BaseFont").as_name().cloned())
            .map(|base| String::from_utf8_lossy(base.as_bytes()).into_owned())
    };
    let plain = |key: &[u8]| {
        key.iter()
            .all(|byte| byte.is_ascii_graphic() && !b"()<>[]{}/%#".contains(byte))
    };
    let found = fonts
        .iter()
        .find(|(key, _)| key.as_bytes() == asked.as_bytes())
        .or_else(|| {
            fonts
                .iter()
                .find(|(_, font)| base_of(font).as_deref() == Some(asked))
        })?;
    if !plain(found.0.as_bytes()) {
        return None;
    }
    let resource = String::from_utf8_lossy(found.0.as_bytes()).into_owned();
    Some((
        // not a repair: the resource name this reader read from `/DA`, a string of its own.
        base_of(found.1).unwrap_or_else(|| resource.clone()),
        resource,
    ))
}

/// Table 234's `/Opt` as a script rewrote it (ADR 1737). ISO 32000-2 Table 234: "\[e]ach element
/// of the array is either a text string representing one of the available options or an array
/// consisting of two text strings: the option's export value and the text that shall be displayed
/// as the name of the option" — the pair where the option states an export value.
fn options_entry(options: &[crate::form::Choice]) -> (Name, Object) {
    (
        Name::new(&b"Opt"[..]),
        Object::Array(options.iter().map(option_entry).collect()),
    )
}

/// One of Table 234's `/Opt` entries: a text string, or the export value and the displayed text.
fn option_entry(option: &crate::form::Choice) -> Object {
    let text =
        |text: &str| Object::String(pdf_syntax::text_string::encode_text_string(text).into());
    match option.export.as_deref() {
        Some(export) => Object::Array(vec![text(export), text(&option.label)].into()),
        None => text(&option.label),
    }
}

/// The widget dictionary a reading of Table 234's `/Opt` or Table 232's `/MaxLen` takes: as a
/// script's properties leave it where a script rewrote the options or the character limit
/// ([`with_scripted`]), and as the file states it otherwise (ADRs 1737, 2980). What a host's
/// control lists and how long its text may be, what a person's choice by index selects and what
/// a realm is told read the entries here, so all of them read what the page draws.
pub(crate) fn with_rewritten_options<'a>(
    document: &Document,
    annotation: &'a Dictionary,
    scripted: &[crate::view::Property],
) -> std::borrow::Cow<'a, Dictionary> {
    if scripted.iter().any(|property| {
        matches!(
            property,
            crate::view::Property::Options(_) | crate::view::Property::CharLimit(_)
        )
    }) {
        std::borrow::Cow::Owned(with_scripted(document, annotation, scripted))
    } else {
        std::borrow::Cow::Borrowed(annotation)
    }
}

/// The Table 192 caption a script's property writes, and its text: `buttonSetCaption`'s `/CA`,
/// `/AC` or `/RC`, which a push-button's construction draws (ADR 1626), and `style`'s glyph code as
/// `/CA`, which a check box or radio button draws in its on state in the `/DA`'s font (ADR 1665).
/// Empty for any other property.
fn caption_entry(property: &crate::view::Property) -> (&'static str, String) {
    match property {
        crate::view::Property::Caption(face, caption) => (face.key(), caption.clone()),
        crate::view::Property::Style(glyph) => ("CA", glyph.caption().to_string()),
        _ => ("CA", String::new()),
    }
}

/// A widget's own `/MK`, copied, or an empty one: what a construction reads Table 192's entries out
/// of, and what a script's property is written into.
///
/// Never the annotation itself where there is none. Table 192's `/BG`, `/BC`, `/R` and `/CA` are
/// entries of the appearance characteristics dictionary, and the annotation has a `/CA` of its own
/// that is an opacity; a widget that states a `/BG` beside no `/MK` states nothing (ADR 9970).
fn widget_characteristics(document: &Document, annotation: &Dictionary) -> Dictionary {
    dictionary_entry(
        document,
        annotation,
        "MK",
        &crate::repair::ANNOTATION_ENTRY_UNUSABLE,
    )
}

/// The widget dictionary as a script's properties leave it, for a construction to read.
///
/// Both halves of [`scripted_entries`] are written onto the widget itself: every field entry among
/// them is inheritable, and §12.7.4.1's inheritance takes each from the nearest dictionary that
/// states it, so the widget's own copy is the one this program's constructions read — the same dictionary a
/// saved file holds once the field's entries are written where the field keeps them.
pub(crate) fn with_scripted(
    document: &Document,
    annotation: &Dictionary,
    properties: &[crate::view::Property],
) -> Dictionary {
    let entries = scripted_entries(document, annotation, properties);
    let mut scripted = annotation.clone();
    for (key, value) in entries.widget.into_iter().chain(entries.field) {
        scripted.insert(key, value);
    }
    scripted
}

/// Whether a widget whose script set a property it draws is constructed anew rather than drawn
/// from its stored appearance (ADR 1617).
///
/// The stored stream is the producer's picture of the properties the producer chose, and a script
/// has changed them; §12.7.4.3's construction is the one this program has, and it is the one Table
/// 191's `/MK` names. A text field, a choice field and a push-button have one appearance to
/// construct. A check box and a radio button do not: §12.7.5.2.3 defines their states "by an
/// appearance stream in the appearance dictionary of the field's widget annotation", which the
/// value selects among, so constructing one stream would destroy the states — their properties are
/// written to the file for the next construction and drawn from the stored states here. **Except
/// their glyph**: a script's `style` changes the mark the on state *is*, so a stored stream no
/// longer draws it and the widget is constructed — its on state the glyph Table 192's `/CA` now
/// names, its off state the background and border (ADR 1665).
pub(crate) fn constructs_for_script(
    document: &Document,
    annotation: &Dictionary,
    scripted: &[crate::view::Property],
) -> bool {
    match Field::read(document, annotation, FieldValue::Stored).kind {
        Some(
            FieldKind::Text | FieldKind::Choice { .. } | FieldKind::Button { toggling: false },
        ) => true,
        Some(FieldKind::Button { toggling: true }) => scripted
            .iter()
            .any(|property| matches!(property, crate::view::Property::Style(_))),
        _ => false,
    }
}

/// Whether the widget is a check box's or a radio button's, whose appearance states its value
/// selects among (§12.7.5.2.3).
fn is_toggling(document: &Document, annotation: &Dictionary) -> bool {
    matches!(
        Field::read(document, annotation, FieldValue::Stored).kind,
        Some(FieldKind::Button { toggling: true })
    )
}

/// Whether the font a widget's `/DA` selects is `ZapfDingbats`, in which a style's code is its
/// glyph ([`crate::view::Glyph::caption`], ADR 1665): the font `/DR` names, by its `/BaseFont`, or
/// the name that denotes it where `/DR` defines none.
pub(crate) fn draws_dingbats(document: &Document, annotation: &Dictionary) -> bool {
    let field = Field::read(document, annotation, FieldValue::Stored);
    let form = interactive_form_or_empty(document);
    let sources: Vec<&Dictionary> = field
        .chain()
        .into_iter()
        .chain(std::iter::once(&form))
        .collect();
    let Some(appearance) = variable_text::bytes(document, &sources, "DA") else {
        return false;
    };
    let operators = variable_text::DefaultAppearance::parse(&appearance);
    let Some(name) = operators.font.as_ref() else {
        return false;
    };
    let resources = dictionary_entry(document, &form, "DR", &crate::repair::FIELD_ENTRY_UNUSABLE);
    let (font, _) = variable_text::resolve_font(document, &resources, name);
    document
        .get_key(&font, "BaseFont")
        .as_name()
        .is_some_and(|base| base.as_bytes() == b"ZapfDingbats")
}

/// An Adobe colour as Table 192's array: as many components as the colour space has, and none for
/// no colour.
fn colour_array(colour: crate::view::Colour) -> Object {
    let components: Vec<f64> = match colour {
        crate::view::Colour::Transparent => Vec::new(),
        crate::view::Colour::Gray(gray) => vec![gray],
        crate::view::Colour::Rgb(rgb) => rgb.to_vec(),
        crate::view::Colour::Cmyk(cmyk) => cmyk.to_vec(),
    };
    // not a repair: a colour a script or the user supplied, clamped to the range an array of Table
    // 192 states, not an entry the file states.
    Object::Array(
        components
            .into_iter()
            .map(|component| Object::Real(component.clamp(0.0, 1.0)))
            .collect(),
    )
}

/// An Adobe colour as the nonstroking colour operator §8.6.8 gives its device space, or `None` for
/// no colour.
///
/// A component is finite by construction — `pdf-script`'s `colour_of` answers no colour for an
/// infinity or a NaN — and is written through `pdf_syntax::write::real_number` at four places, so a
/// non-finite one that arrived by another route is no operator rather than `NaN g` (ADR 3686).
fn colour_operator(colour: crate::view::Colour) -> Option<String> {
    let number = |value: f64| {
        // not a repair: a colour a script or the user supplied, not an entry the file states.
        let places = (value.clamp(0.0, 1.0) * 10_000.0).round() / 10_000.0;
        pdf_syntax::write::real_number(places).ok()
    };
    Some(match colour {
        crate::view::Colour::Transparent => return None,
        crate::view::Colour::Gray(gray) => format!("{} g", number(gray)?),
        crate::view::Colour::Rgb([red, green, blue]) => {
            format!("{} {} {} rg", number(red)?, number(green)?, number(blue)?)
        }
        crate::view::Colour::Cmyk([cyan, magenta, yellow, black]) => format!(
            "{} {} {} {} k",
            number(cyan)?,
            number(magenta)?,
            number(yellow)?,
            number(black)?
        ),
    })
}

/// Table 168's name for an Adobe border style.
fn border_style_name(style: crate::view::BorderStyle) -> &'static [u8] {
    match style {
        crate::view::BorderStyle::Solid => b"S",
        crate::view::BorderStyle::Dashed => b"D",
        crate::view::BorderStyle::Beveled => b"B",
        crate::view::BorderStyle::Inset => b"I",
        crate::view::BorderStyle::Underline => b"U",
    }
}

/// Draws a link's border: §12.5.4's rounded rectangle, in Table 166's `/C`.
///
/// Table 166 lists a link as one of the three subtypes a writer need not give an appearance
/// dictionary to, and names the colour it is drawn in — `/C` is "a colour used for ... The
/// border of a link annotation". §12.5.4 supplies the rest: the border "shall be drawn
/// completely inside the annotation rectangle", so the stroke is inset by half its own width.
///
/// A link with no `/C` draws nothing. Table 166 gives an *empty* `/C` the meaning "No colour;
/// transparent" and states no default for an absent one, so this is a deliberate choice between
/// two silences: an unstated colour is at most the transparent one, and the alternative —
/// inventing black — would put a box around every link whose file says nothing about its
/// colour.
fn link(document: &Document, annotation: &Dictionary, stream: &mut Stream) -> Outcome {
    let rect = rectangle(document, annotation)?;
    let border = Border::read(document, annotation, annotation, "C")?;
    if !border.strokes() {
        return Ok(Painted::EMPTY);
    }
    border.draw(stream, rect);
    Ok(Painted::DRAWN)
}

/// Draws §12.5.6.4's icon: the background the standard states, and the symbol it does not.
///
/// > When closed, the annotation shall appear as an icon
///
/// > Interactive PDF processors shall provide predefined icon appearances for at least the
/// > following standard names: Comment, Key, Note, Help, NewParagraph, Paragraph, Insert
///
/// That second sentence is the reason this routine exists rather than a refusal, and it is
/// worth being exact about which half of it this tree can derive. The obligation is a *shall*
/// on the reader; the artwork is stated nowhere at all. So the shapes are
/// [`crate::icon`]'s invention, documented there as one, and everything read out of the
/// document is here: which icon (Table 175's `/Name`, defaulting to `Note`) and what colour
/// sits behind it (Table 166's `/C`, "The background of the annotation's icon when closed").
///
/// The three neighbouring subtypes that also show an icon — §12.5.6.12's stamp, §12.5.6.15's
/// file attachment, §12.5.6.16's sound — say only that "PDF readers **should** provide
/// predefined icon appearances". The file attachment's and the sound's lists name objects, and
/// [`symbol_icon`] draws them (ADR 0906); the stamp's names legends, and stays refused.
///
/// `/Open` is not read *here*, and that is a statement about this routine rather than about the
/// entry: §12.5.6.4 gives an open text annotation a popup window "containing the text of the
/// note", and a window is not part of the page. `crate::popup`'s `opens_with_the_page` is what
/// reads it (ADR 0294).
/// A clause's mapping from an icon's name to its artwork.
/// §12.5.6.17's movie annotation, drawn as §13.4's poster.
///
/// Table 189 makes the movie dictionary required — "A movie dictionary that shall describe the
/// movie's static characteristics" — and Table 306's `/Poster` is the one entry of that dictionary
/// that states a mark. Its value has three readings, and each is carried out as the table states
/// it:
///
/// > If this value is a stream, it shall contain an image XObject (see 8.9, "Images") to be
/// > displayed as the poster. If it is the boolean value true , the poster image shall be
/// > retrieved from the movie file; if it is false , no poster shall be displayed. Default value:
/// > false .
///
/// - **A stream** is an image `XObject`, painted by `Do` like any other, in `/Rect`.
/// - **`false`, or no entry**, displays nothing, so nothing is drawn and nothing is owed.
/// - **`true`** needs a picture decoded out of the movie file, and the page renderer decodes no
///   video: the decoder is the media worker's, beside the window. So the page is drawn without it
///   and says so, and a window that shows video draws the movie's first picture over `/Rect`
///   itself, as it draws the playing movie (`viewer_host::video`'s posters, ADR 3609).
///
/// **Where in `/Rect` the image goes is this program's choice** (ADR 1561): neither table states a
/// placement, so the image is fitted by Table 250's defaults — scaled proportionally until it
/// meets the rectangle's width or height, and centred — and the report says so, under
/// `doc/questions/A72`'s rule for a quantity the clause withholds. The image's own `/Width` and
/// `/Height` are its aspect ratio, since §8.9.4 maps every image onto the unit square. Table
/// 306's `/Rotate` and `/Aspect` describe the movie being played and are not read here.
fn movie_poster(document: &Document, annotation: &Dictionary, stream: &mut Stream) -> Outcome {
    let rect = rectangle(document, annotation)?;
    let movie = document.get_key(annotation, "Movie");
    let Some(movie) = movie.as_dict() else {
        return Err(Refusal::NotDerivable(
            "Table 189 makes /Movie required and this annotation states no movie dictionary, so \
             no poster image is stated",
        ));
    };
    let reference = match movie.get("Poster") {
        None | Some(Object::Null) => return Ok(Painted::DRAWN),
        Some(reference) => reference.clone(),
    };
    let poster = document.resolve(&reference);
    let image = match &poster {
        Object::Boolean(false) => return Ok(Painted::DRAWN),
        Object::Boolean(true) => {
            return Err(Refusal::NotDerivable(
                "Table 306's /Poster true retrieves the poster image from the movie file, which \
                 the page renderer does not decode; a window that shows video draws the movie's \
                 first picture over /Rect where the movie is an embedded MP4 file it plays",
            ));
        }
        Object::Stream(image) => &image.dict,
        _ => {
            return Err(Refusal::NotDerivable(
                "Table 306's /Poster is neither a boolean nor a stream, so no poster image is \
                 stated",
            ));
        }
    };
    let subtype = document.get_key(image, "Subtype");
    if subtype.as_name().map(Name::as_bytes) != Some(&b"Image"[..]) {
        return Err(Refusal::NotDerivable(
            "Table 306's /Poster stream is not an image XObject, which the table requires",
        ));
    }
    fitted_image(document, reference, image, rect, stream, Fitted::Poster)
}

/// Which image [`fitted_image`] places: the two that are fitted into `/Rect` the same way.
#[derive(Clone, Copy)]
enum Fitted {
    /// Table 306's `/Poster` (ADR 1561).
    Poster,
    /// Table 344's `/Snapshot` (ADR 3889).
    Snapshot,
}

/// The image `XObject` `reference` (its dictionary `image`) painted into `rect` by Table 250's
/// defaults — scaled proportionally until it meets the rectangle's width or height, and centred —
/// which is this program's choice and is reported as one (ADRs 1561, 3889). The image's own
/// `/Width` and `/Height` are its aspect ratio, since §8.9.5 maps every image onto the unit
/// square.
fn fitted_image(
    document: &Document,
    reference: Object,
    image: &Dictionary,
    rect: [f32; 4],
    stream: &mut Stream,
    fitted_as: Fitted,
) -> Outcome {
    let side = |key| {
        let samples = document.integer_key(image, key)?;
        #[expect(
            clippy::cast_precision_loss,
            reason = "only the ratio of the two sides is used, and an f32 keeps it to seven digits"
        )]
        let samples = samples as f32;
        (samples > 0.0).then_some(samples)
    };
    let (Some(width), Some(height)) = (side("Width"), side("Height")) else {
        return Err(Refusal::NotDerivable(match fitted_as {
            Fitted::Poster => {
                "Table 306's /Poster image states no positive /Width and /Height, so it has no \
                 aspect ratio to place by"
            }
            Fitted::Snapshot => {
                "Table 344's /Snapshot image states no positive /Width and /Height, so it has no \
                 aspect ratio to place by"
            }
        }));
    };
    let Some(fitted) = IconFit::DEFAULT.place([0.0, 0.0, width, height], rect) else {
        return Err(Refusal::NotDerivable(match fitted_as {
            Fitted::Poster => "/Rect has no area, so the poster image has nowhere to be displayed",
            Fitted::Snapshot => {
                "/Rect has no area, so the snapshot image has nowhere to be displayed"
            }
        }));
    };
    // `place` scales the image's sample grid; `Do` paints the unit square, so the scale is
    // carried over onto the grid's own size.
    let placement = Transform::new(
        width * fitted.a,
        0.0,
        0.0,
        height * fitted.d,
        fitted.e,
        fitted.f,
    );
    stream.form(document, reference, placement);
    Ok(Painted::partly(Refusal::PlacementChosen(fitted_as)))
}

/// §13.7.2.3.5's snapshot, displayed in place of a rich media annotation's artwork while
/// [`crate::view::ViewState::shows_snapshot`] says its activation stands (ADR 3889).
///
/// ISO 32000-2 §13.7.2.3.5, under Table 344:
///
/// > If the Snapshot entry exists, the image it describes shall be displayed in place of the
/// > current artwork.
///
/// The image is the one the view the activation invokes names — Table 335's `/View`, else the first
/// of Table 341's `/Views` (`crate::media::rich_media::invoked_view`) — and it is fitted into
/// `/Rect` as Table 306's poster is, since neither table states a placement. The sentence after it
/// lets "the colour space of the image ... be modified by the interactive PDF processor", a
/// permission this construction does not take: the image is painted as its own colour space states.
fn rich_media_snapshot(
    document: &Document,
    annotation: &Dictionary,
    stream: &mut Stream,
) -> Outcome {
    let rect = rectangle(document, annotation)?;
    let Some(snapshot) =
        crate::media::rich_media::invoked_view(document, annotation).and_then(|view| view.snapshot)
    else {
        return Err(Refusal::NotDerivable(
            "the view its activation invokes states no image XObject as Table 344's /Snapshot, so \
             no snapshot is displayed",
        ));
    };
    let reference = Object::Reference(snapshot);
    let image = document.resolve(&reference);
    let Some(image) = image.as_stream() else {
        return Err(Refusal::NotDerivable(
            "Table 344's /Snapshot is not a stream holding an image XObject, which the table \
             requires",
        ));
    };
    fitted_image(
        document,
        reference,
        &image.dict,
        rect,
        stream,
        Fitted::Snapshot,
    )
}

type IconLookup = fn(&[u8]) -> Option<&'static [icon::Figure]>;

/// §12.5.6.15's and §12.5.6.16's icons, on the same construction as §12.5.6.4's.
///
/// One function for two clauses because they ask the same thing in the same words — Table 187 and
/// Table 188 both say a reader "should provide predefined icon appearances for at least" a list
/// of names, and both name *objects*. The difference from [`text_icon`] is the square: these two
/// take theirs from `/Rect`, where a text annotation's is fixed on the screen.
///
/// Table 166's `/C` is painted behind them as it is behind a text annotation's. The row sits in
/// the table of entries common to every annotation and names no subtype; ISO 32000-2 §12.5.2:
///
/// > The background of the annotation's icon when closed
///
/// and neither subtype has an open state (Tables 187 and 188 state no `/Open`), so its icon is
/// always the closed one (ADR 9479).
///
/// A `/Name` outside the clause's list is reported by name rather than drawn as the default, for
/// [`icon::text_annotation`]'s reason: a default is what an *absent* entry means.
fn symbol_icon(
    document: &Document,
    annotation: &Dictionary,
    stream: &mut Stream,
    subtype: &[u8],
) -> Outcome {
    let rect = rectangle(document, annotation)?;
    let (default, lookup): (&[u8], IconLookup) = match subtype {
        b"Sound" => (icon::DEFAULT_SOUND_NAME, icon::sound),
        _ => (icon::DEFAULT_FILE_ATTACHMENT_NAME, icon::file_attachment),
    };
    let name = document
        .get_key(annotation, "Name")
        .as_name()
        .map_or_else(|| default.to_vec(), |n| n.as_bytes().to_vec());
    let Some(figures) = lookup(&name) else {
        return Err(Refusal::NonStandardIcon(
            String::from_utf8_lossy(&name).into_owned(),
        ));
    };
    let box_ = largest_square_within(rect);
    let side = box_[2] - box_[0];
    icon_background(document, annotation, stream, box_, side)?;
    draw_icon(stream, figures, box_, side);
    Ok(Painted::DRAWN)
}

/// Fills Table 166's `/C`, "\[t]he background of the annotation's icon when closed", behind an
/// icon's square; an absent or empty array is the table's transparent and fills nothing.
///
/// §12.5.6.2 makes `/C` a group attribute, so a subordinate's own is ignored and the primary's
/// is the ink. `crate::markup` has the sentence and the list of ten.
fn icon_background(
    document: &Document,
    annotation: &Dictionary,
    stream: &mut Stream,
    box_: [f32; 4],
    side: f32,
) -> Result<(), Refusal> {
    let shared = crate::markup::group_source(document, annotation);
    let background = colour(document, &shared, "C")?;
    if background != Colour::None {
        stream.set_colour(background, false);
        let radius = side * icon::BACKGROUND_RADIUS;
        stream.rounded_rectangle(box_, [radius, radius]);
        stream.paint(true, false);
    }
    Ok(())
}

fn text_icon(
    document: &Document,
    annotation: &Dictionary,
    stream: &mut Stream,
    rect: [f32; 4],
) -> Outcome {
    // **The caller's rectangle and never the file's.** §12.5.6.4 attaches a text annotation to a
    // *point* and gives its icon a size fixed on the screen, so `annotation::anchored_icon` is
    // what states this square — a `/Rect` of any size, degenerate or four hundred units wide,
    // reaches here as the same twenty-unit square hung from its upper-left corner.
    let name = document.get_key(annotation, "Name").as_name().map_or_else(
        || icon::DEFAULT_TEXT_NAME.to_vec(),
        |n| n.as_bytes().to_vec(),
    );
    let Some(figures) = icon::text_annotation(&name) else {
        return Err(Refusal::NonStandardIcon(
            String::from_utf8_lossy(&name).into_owned(),
        ));
    };

    let box_ = largest_square_within(rect);
    let side = box_[2] - box_[0];
    icon_background(document, annotation, stream, box_, side)?;
    draw_icon(stream, figures, box_, side);
    Ok(Painted::DRAWN)
}

/// Writes an icon's figures into a square, in the colour the module comment argues for.
///
/// Black, because the only colour any of the four icon clauses states is Table 166's `/C`
/// background: one invention is fewer than two, and `icon.rs`'s own comment names the cost.
fn draw_icon(stream: &mut Stream, figures: &[icon::Figure], box_: [f32; 4], side: f32) {
    stream.set_colour(Colour::Components([0.0; 4], 1), false);
    stream.set_colour(Colour::Components([0.0; 4], 1), true);
    stream.set_stroke(side * icon::STROKE_WIDTH, &[]);
    let place = |point: [f32; 2]| [box_[0] + point[0] * side, box_[1] + point[1] * side];
    for figure in figures {
        for mark in figure.marks {
            match *mark {
                Mark::Move(point) => stream.move_to(place(point)),
                Mark::Line(point) => stream.line_to(place(point)),
                Mark::Curve(first, second, end) => {
                    stream.curve_to(place(first), place(second), place(end));
                }
                Mark::Close => stream.close(),
            }
        }
        stream.paint(figure.filled, !figure.filled);
    }
}

/// The largest square that fits inside a rectangle, centred in it.
///
/// The icons of §12.5.6.15 and §12.5.6.16 carry their meaning in their proportions — a paperclip
/// stretched onto a wide `/Rect` is not a paperclip — so they are inscribed rather than stretched.
/// Those two clauses put no size of their own on the annotation, which is what separates them from
/// §12.5.6.4's: see [`crate::annotation`]'s `anchored_icon` for the sentences that do, and
/// [`crate::icon`] for the artwork's own unit square. A text icon still passes through here and
/// the call is the identity, because what it is given is already square.
fn largest_square_within(rect: [f32; 4]) -> [f32; 4] {
    let side = (rect[2] - rect[0]).min(rect[3] - rect[1]);
    let left = rect[0] + ((rect[2] - rect[0]) - side) * 0.5;
    let bottom = rect[1] + ((rect[3] - rect[1]) - side) * 0.5;
    [left, bottom, left + side, bottom + side]
}

/// Draws §12.5.6.8's rectangle or ellipse, inscribed in `/Rect` less `/RD`.
///
/// > shall display, respectively, a rectangle or an ellipse on the page
///
/// > The rectangle or ellipse shall be inscribed within the annotation rectangle defined by the
/// > annotation dictionary's Rect entry
///
/// Table 180's `/IC` fills it and Table 166's `/C` strokes it. `/RD` is the difference between
/// `/Rect` and the shape, which exists because a `/BE` border effect can push the two apart.
///
/// # A cloudy `/BE` is the same shape with a different border
///
/// Table 180's `/BE` is "\[a] border effect dictionary describing an effect applied to the border
/// described by the BS entry", and §12.5.4 makes applying it a `shall`. The scallops go where
/// the straight line went — inside the shape, so that the cloud's outer reach is the rectangle
/// or ellipse the clause inscribes — and `/IC` fills the cloud, since the cloud *is* this
/// annotation's rectangle or ellipse under its effect. [`crate::cloud`] holds the geometry and
/// the choice behind it (ADR 1057).
///
/// # What this subtype's `/BS` supplies, and what it does not
///
/// Table 180 gives it two of Table 168's entries and no more — "specifying the line width and
/// dash pattern that shall be used in drawing the rectangle or ellipse" — and §12.5.4 says the
/// same thing from the other end, naming the four subtypes it holds for:
///
/// > Such dictionaries may also be used to specify the width and dash pattern for the lines drawn
/// > by line, square, circle, and ink annotations.
///
/// So Table 168's `/S` styles nothing here: the mark is the annotation's own rectangle or ellipse
/// rather than §12.5.4's border around one, and there is no `U` underline or `B` relief of it to
/// draw — an entry consulted where its own table says it supplies nothing would be a gap the
/// clause does not have. §12.5.6.9's polygon, under the identically worded Table 181, is read the
/// same way.
fn square_or_circle(
    document: &Document,
    annotation: &Dictionary,
    stream: &mut Stream,
    subtype: &[u8],
) -> Outcome {
    let rect = rectangle(document, annotation)?;
    // §12.5.6.2's group attributes: `/C` is on the list and `/IC` is not, so they are read from
    // two dictionaries where this annotation is a group's subordinate.
    let shared = crate::markup::group_source(document, annotation);
    let border = Border::read(document, annotation, &shared, "C")?;
    let interior = colour(document, annotation, "IC")?;
    if !border.strokes() && interior == Colour::None {
        return Ok(Painted::EMPTY);
    }

    let shape = differences(document, annotation, rect);
    // §12.5.4's sentence reaches this subtype too — the line drawn round the rectangle or ellipse
    // is still inside `/Rect` — so a line as wide as the shape covers the shape. See
    // [`Border::fills`] for what the stroke of the inset path does instead, and why it is not
    // this. The shape is filled in the line's own colour: `/IC` would be under it whole.
    let covered = border.strokes() && border.fills(shape);
    let box_ = if covered { shape } else { border.inset(shape) };
    border.apply(stream);
    stream.set_colour(if covered { border.colour } else { interior }, false);
    // The cusps sit a radius inside the line's own path, so the arcs reach out to it: a cloud
    // occupies exactly the band the straight line did. A line that covers the shape has no
    // border left to scallop, which is why `covered` is asked first.
    let cloud = cloudy(document, annotation, border.width)
        .filter(|_| !covered)
        .and_then(|radius| {
            let cusps = Border::inset_by(box_, radius);
            let outline = if subtype == b"Circle" {
                crate::cloud::ellipse(cusps)
            } else {
                crate::cloud::rectangle(cusps)
            };
            crate::cloud::cloud(&outline, radius)
        });
    let (fill, stroke) = (
        covered || interior != Colour::None,
        border.strokes() && !covered,
    );
    if let Some(cloud) = cloud {
        stream.cloud(&cloud, fill, stroke);
        return Ok(Painted::DRAWN);
    }
    if subtype == b"Circle" {
        stream.ellipse(box_);
    } else {
        stream.rectangle(box_);
    }
    stream.paint(fill, stroke);
    Ok(Painted::DRAWN)
}

/// Draws §12.5.6.9's polygon or polyline, from its `/Vertices` or its `/Path`.
///
/// Table 181 divides the interior colour by subtype, and that difference is the whole reason
/// these two share a clause but not a routine: "For Polyline annotations, the value of the IC
/// key is used to fill only the line ending. However, for Polygon annotations, the value of the
/// IC key is used to fill the entire shape, much as the F operator would fill a shape in a
/// content stream." A polyline's `/IC` is a line-ending colour, and its line endings are drawn.
///
/// Table 181's `/BE` is "meaningful only for polygon annotations", so a polyline's is not read
/// and a polygon's scallops its own vertices — the straight line straddled the vertex path and
/// the cloud straddles it too, its arcs bulging outward by the radius [`crate::cloud`] chooses.
fn polygon(
    document: &Document,
    annotation: &Dictionary,
    stream: &mut Stream,
    subtype: &[u8],
) -> Outcome {
    let closed = subtype == b"Polygon";
    // Table 181's `/LE` is "(Optional; meaningful only for polyline annotations)", the cell's
    // wording for `/BE` the other way round, so a polygon's is not read and states nothing to
    // report (trap 11). A polyline's is read as a line annotation's is.
    let (endings, unknown_ending) = if closed {
        ([Ending::None; 2], None)
    } else {
        line_endings(document, annotation)
    };
    // §12.5.6.2: `/C` is a group attribute and `/IC` is not.
    let shared = crate::markup::group_source(document, annotation);
    let border = Border::read(document, annotation, &shared, "C")?;
    // Read for both subtypes: a polygon fills its shape with it and a polyline its line endings,
    // which Table 181 states in one cell.
    let interior = colour(document, annotation, "IC")?;
    // A polyline's interior colour fills only endings, which are drawn on its stroke, so a
    // polyline that strokes nothing draws nothing.
    if !border.strokes() && (!closed || interior == Colour::None) {
        return Ok(Painted::EMPTY);
    }

    border.apply(stream);
    stream.set_colour(interior, false);
    let cloud = if closed {
        cloudy(document, annotation, border.width)
    } else {
        None
    };
    let (fill, stroke) = (closed && interior != Colour::None, border.strokes());
    let vertices = if let Some(segments) = path_segments(document, annotation)? {
        // §12.5.6.9's `/Path` is a sequence of curves, and Table 181's `/Vertices` row says the
        // entry is "\[r]equired unless a Path key is present, in which case it shall be
        // ignored" — so a `/Vertices` beside it is not read, and the ends an ending would
        // decorate are inside a construction this routine does not hold. Reported below rather
        // than guessed at.
        if let Some(cloud) =
            cloud.and_then(|radius| crate::cloud::cloud(&path_outline(&segments), radius))
        {
            stream.cloud(&cloud, fill, stroke);
        } else {
            write_path(stream, &segments);
            // §12.5.6.9 describes a polyline as like a polygon "except that the first and last
            // vertex are not implicitly connected", so a polygon's are, whichever of `/Vertices`
            // and `/Path` states them: the closing edge is stroked, not only filled.
            if closed {
                stream.close();
            }
            stream.paint(fill, stroke);
        }
        None
    } else {
        let Some(vertices) = points(document, annotation, "Vertices") else {
            return Err(Refusal::Missing("/Vertices or /Path"));
        };
        if let Some(cloud) =
            cloud.and_then(|radius| crate::cloud::cloud(&crate::cloud::polygon(&vertices), radius))
        {
            stream.cloud(&cloud, fill, stroke);
        } else {
            polyline(stream, &vertices, closed);
            stream.paint(fill, stroke);
        }
        Some(vertices)
    };

    // **A polygon's ends meet, so it has none**, which is what makes Table 181's "meaningful
    // only for polyline annotations" the clause's own: a polyline is what it calls a polygon
    // "except that the first and last vertex are not implicitly connected", so a polygon's are.
    // This is therefore the polyline half alone, which is also the only half Table 181's `/IC`
    // is a line-ending colour for.
    if !closed
        && let Some(vertices) = vertices.as_deref()
        && let (Some(first), Some(second)) = (vertices.first(), vertices.get(1))
        && let (Some(last), Some(before)) = (
            vertices.last(),
            vertices.get(vertices.len().saturating_sub(2)),
        )
    {
        // Each end's direction is the segment it belongs to, not the whole shape's: a polyline
        // bends, and an arrowhead follows the last leg.
        // Table 181's `/LE` gives the styles for "the endpoints defined, respectively, by the
        // first and last pairs of coordinates in the Vertices array", so the first sits on
        // `first` and points away from `second`.
        draw_endings(
            stream,
            [endings[0], Ending::None],
            [*first, *second],
            border.width,
            interior,
        );
        draw_endings(
            stream,
            [Ending::None, endings[1]],
            [*before, *last],
            border.width,
            interior,
        );
    } else if endings != [Ending::None; 2] {
        return Ok(Painted::partly(ENDINGS_WITH_NO_END));
    }
    Ok(Painted {
        drawn: true,
        report: unknown_ending,
    })
}

/// Draws §12.5.6.10's four text markup annotations, from their `/QuadPoints`.
///
/// # What the clause states, and what it leaves to this function
///
/// It states the mark's *kind* — the annotations "shall appear as highlights, underlines,
/// strikeouts (all PDF 1.3), or jagged ("squiggly") underlines" — its *region*, Table 182's
/// required `/QuadPoints`, "an array of 8×n numbers specifying the coordinates of n
/// quadrilaterals in default user space", and its *orientation*: "The text shall be oriented
/// with respect to the edge connecting points ( x 1 , y 1 ) and ( x 2 , y 2 )." Table 166's
/// `/C` gives the colour.
///
/// It states no thickness, no position within the quadrilateral for a strikeout, and no
/// period for a squiggle. Those are decided here, and the whole of the decision is that **the
/// quadrilateral's own height is the only length the annotation gives**: it "shall encompass a
/// word or group of contiguous words", so its height is the text's. A thickness of one
/// sixteenth of it, a squiggle of one twelfth in amplitude and a third in wavelength, and a
/// strikeout across the middle are choices at that scale rather than measurements. They are
/// stated as fractions so that they are right at every font size without a constant that is
/// right at one.
///
/// # Which edge the text sits on
///
/// Table 182 gives the four vertices "in counterclockwise order" and orients the text "with
/// respect to the edge connecting points ( x 1 , y 1 ) and ( x 2 , y 2 )"; Figure 84 draws that
/// edge as the baseline. So the bottom is decided in the text's own frame, never by which edge is
/// lower on the page, and a quadrilateral turned on the page keeps its underline on the stated
/// edge — see `Quad::read` (ADR 2818).
///
/// # Why a highlight multiplies
///
/// The clause says these annotations appear "in the text of a document", and a mark that
/// covers the text is not a highlight in it — §12.5 draws an annotation *over* the page.
/// §11.3.5.2 defines exactly one blend mode whose "result colour is always at least as dark as
/// either of the two constituent colours", which is the standard's own guarantee that what was
/// under the wash survives it. So a highlight is its quadrilateral filled under `Multiply`,
/// and the `/ExtGState` that selects it is the constructed stream's only resource.
fn text_markup(
    document: &Document,
    annotation: &Dictionary,
    stream: &mut Stream,
    subtype: &[u8],
) -> Outcome {
    let Some(points) = points(document, annotation, "QuadPoints") else {
        return Err(Refusal::Missing("/QuadPoints"));
    };
    // Table 182 states eight numbers a quadrilateral: a trailing partial one is no region, and
    // is logged as `ANNOTATION_ENTRY_UNUSABLE` rather than dropped unsaid.
    let (whole, partial) = points.as_chunks::<4>();
    if !partial.is_empty() {
        crate::annotation::annotation_entry_unusable(document);
    }
    let quads: Vec<Quad> = whole
        .iter()
        .filter_map(|corners| Quad::read(corners))
        .collect();
    if quads.is_empty() {
        return Err(Refusal::Missing("/QuadPoints"));
    }

    // Table 166's `/C`, which §12.5.6.10 gives no entry of its own for. A markup with no
    // colour states no mark, which is empty rather than unsupported. §12.5.6.2 makes it a group
    // attribute, and this is the subtype a group's subordinate usually is — a strike-out beside
    // the caret that replaces it.
    let shared = crate::markup::group_source(document, annotation);
    let colour = colour(document, &shared, "C")?;
    if colour == Colour::None {
        return Ok(Painted::EMPTY);
    }

    if subtype == b"Highlight" {
        stream.multiply();
    }
    stream.set_colour(colour, false);
    for quad in &quads {
        match subtype {
            b"Highlight" => quad.outline(stream),
            b"StrikeOut" => quad.bar(stream, 0.5),
            b"Squiggly" => quad.squiggle(stream),
            // Underline: a bar centred on the bottom edge, the edge Table 182 orients the text
            // to. Where the bar sits about that edge is this reader's choice; ADR 2818 §4 says
            // what it costs.
            _ => quad.bar(stream, 0.0),
        }
    }
    stream.paint(true, false);
    Ok(Painted::DRAWN)
}

/// One of §12.5.6.10's quadrilaterals, in the frame the clause's own sentence defines.
///
/// The four corners are kept as stated: Table 182 calls the region a quadrilateral, not a
/// parallelogram, so a trapezoid's far corner bounds the mark as much as the other three.
/// `bottom` is the edge the text sits on, in the text's direction, and `top` the opposite edge in
/// the same direction; every point is a bilinear blend of the two, so `at(u, v)` is `u` of the
/// way along and `v` of the way up.
struct Quad {
    bottom: [[f32; 2]; 2],
    top: [[f32; 2]; 2],
}

impl Quad {
    /// Reads one quadrilateral, or `None` if its text direction has no length.
    ///
    /// ISO 32000-2 §12.5.6.10, Table 182: the vertices are given "in counterclockwise order" and
    /// "\[t]he text shall be oriented with respect to the edge connecting points ( x 1 , y 1 ) and
    /// ( x 2 , y 2 )". So the text runs from (x1, y1) to (x2, y2), and its up direction is the
    /// counterclockwise quarter turn of that: a counterclockwise quadrilateral holds its other two
    /// vertices on that side, which makes (x1, y1)-(x2, y2) the bottom edge, where the text is
    /// set, whatever way the page turns it (ADR 2818).
    ///
    /// A file whose other two vertices lie on the clockwise side has not given the
    /// counterclockwise order; its text still runs from (x1, y1) to (x2, y2), with the stated edge
    /// on top and the opposite one below. The opposite edge's two vertices are paired with
    /// (x1, y1) and (x2, y2) by where each falls along the text's direction, so either order of
    /// (x3, y3) and (x4, y4) gives the same quadrilateral.
    fn read(vertices: &[[f32; 2]]) -> Option<Self> {
        let (&first, &second) = (vertices.first()?, vertices.get(1)?);
        let (&third, &fourth) = (vertices.get(2)?, vertices.get(3)?);
        let stated = [second[0] - first[0], second[1] - first[1]];
        if stated[0] == 0.0 && stated[1] == 0.0 {
            return None;
        }
        let project = |point: [f32; 2]| {
            (point[0] - first[0]).mul_add(stated[0], (point[1] - first[1]) * stated[1])
        };
        let opposite = if project(third) <= project(fourth) {
            [third, fourth]
        } else {
            [fourth, third]
        };
        // Twice the signed distance of the opposite edge's midpoint from the stated edge's line,
        // positive on its counterclockwise side.
        let middle = [
            opposite[0][0] + opposite[1][0] - 2.0 * first[0],
            opposite[0][1] + opposite[1][1] - 2.0 * first[1],
        ];
        let side = stated[0].mul_add(middle[1], -(stated[1] * middle[0]));
        Some(if side >= 0.0 {
            Self {
                bottom: [first, second],
                top: opposite,
            }
        } else {
            Self {
                bottom: opposite,
                top: [first, second],
            }
        })
    }

    /// The point at `u` along the quadrilateral and `v` of the way from its bottom edge to its top.
    fn at(&self, u: f32, v: f32) -> [f32; 2] {
        let lerp = |from: [f32; 2], to: [f32; 2], t: f32| {
            [
                (to[0] - from[0]).mul_add(t, from[0]),
                (to[1] - from[1]).mul_add(t, from[1]),
            ]
        };
        let low = lerp(self.bottom[0], self.bottom[1], u);
        let high = lerp(self.top[0], self.top[1], u);
        lerp(low, high, v)
    }

    /// The whole quadrilateral, as a closed subpath.
    fn outline(&self, stream: &mut Stream) {
        stream.move_to(self.at(0.0, 0.0));
        stream.line_to(self.at(1.0, 0.0));
        stream.line_to(self.at(1.0, 1.0));
        stream.line_to(self.at(0.0, 1.0));
        stream.close();
    }

    /// A bar along the quadrilateral, centred `v` of the way up.
    ///
    /// One sixteenth of the height thick; see the note on [`text_markup`] for why that is a
    /// choice and why it is a fraction.
    fn bar(&self, stream: &mut Stream, v: f32) {
        const THICKNESS: f32 = 1.0 / 16.0;
        let low = v - THICKNESS * 0.5;
        let high = low + THICKNESS;
        stream.move_to(self.at(0.0, low));
        stream.line_to(self.at(1.0, low));
        stream.line_to(self.at(1.0, high));
        stream.line_to(self.at(0.0, high));
        stream.close();
    }

    /// A jagged underline: a zig-zag filled as a ribbon along the bottom edge.
    fn squiggle(&self, stream: &mut Stream) {
        const AMPLITUDE: f32 = 1.0 / 12.0;
        const THICKNESS: f32 = 1.0 / 16.0;
        // A wavelength of a third of the height, rounded to a whole number of periods so the
        // squiggle begins and ends at the quadrilateral's own edges, and bounded so that a
        // long quadrilateral with a tiny height cannot ask for an unbounded path.
        let span = |from: [f32; 2], to: [f32; 2]| (to[0] - from[0]).hypot(to[1] - from[1]);
        let length = span(self.bottom[0], self.bottom[1]);
        let height = span(self.at(0.5, 0.0), self.at(0.5, 1.0)).max(f32::MIN_POSITIVE);
        // not a repair: a count of ribbon periods this program computes from its own geometry, not
        // a value the file states.
        let periods = (length / (height / 3.0)).clamp(1.0, 512.0);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to 1.0..=512.0 above, so the conversion is exact"
        )]
        let steps = (periods.round() * 2.0) as u32;

        // Out along the top of the ribbon and back along the bottom, so one filled path
        // describes a stroke of constant thickness without needing one.
        // not a repair: a step count of this program's own, not a value the file states.
        let fraction = |step: u32| f32::from(u16::try_from(step).unwrap_or(u16::MAX));
        let total = fraction(steps).max(1.0);
        let peak = |step: u32| if step % 2 == 1 { AMPLITUDE } else { 0.0 };
        for step in 0..=steps {
            let u = fraction(step) / total;
            let point = self.at(u, peak(step) + THICKNESS);
            if step == 0 {
                stream.move_to(point);
            } else {
                stream.line_to(point);
            }
        }
        for step in (0..=steps).rev() {
            let u = fraction(step) / total;
            stream.line_to(self.at(u, peak(step)));
        }
        stream.close();
    }
}

/// Draws §12.5.6.13's scribble: one stroked path per `/InkList` entry.
///
/// > When drawn, the points shall be connected by straight lines or curves in an
/// > implementation-dependent way.
///
/// Straight lines, then — the clause offers the choice outright, and a curve fitted through a
/// digitiser's own samples would be this module inventing smoothing the document did not ask
/// for.
///
/// A `/Path` (PDF 2.0) is drawn in place of `/InkList`, which is Table 185's rule as Errata
/// Collection 3 amends it: Issue #444 writes *Shall be ignored if Path is present.* after
/// `/InkList`'s "(Required)", the rule §12.5.6.9's Table 181 already states for `/Vertices`.
/// `an_ink_annotations_path_is_drawn_and_outranks_its_ink_list` holds it.
fn ink(document: &Document, annotation: &Dictionary, stream: &mut Stream) -> Outcome {
    // §12.5.6.2: `/C` is a group attribute.
    let shared = crate::markup::group_source(document, annotation);
    let border = Border::read(document, annotation, &shared, "C")?;
    if !border.strokes() {
        return Ok(Painted::EMPTY);
    }
    border.apply(stream);

    if path(document, annotation, stream)? {
        stream.paint(false, true);
        return Ok(Painted::DRAWN);
    }
    let list = document.get_key(annotation, "InkList");
    let Some(strokes) = list.as_array() else {
        return Err(Refusal::Missing("/InkList or /Path"));
    };
    let mut drawn = false;
    for entry in strokes {
        let resolved = document.resolve(entry);
        let Some(values) = resolved.as_array() else {
            continue;
        };
        let vertices = pairs(document, values);
        if vertices.len() >= 2 {
            polyline(stream, &vertices, false);
            drawn = true;
        }
    }
    if !drawn {
        return Err(Refusal::Missing("/InkList or /Path"));
    }
    stream.paint(false, true);
    Ok(Painted::DRAWN)
}

/// Draws §12.5.6.7's single straight line, with the leader lines Table 178 states.
///
/// `/L` is normally the line's own endpoints. With `/LL` it is not: the entry makes `/L`
/// "represent the endpoints of the leader lines rather than the endpoints of the line itself",
/// and the clause then states exactly where the line goes —
///
/// > The length of leader lines in default user space that extend from each endpoint of the
/// > line perpendicular to the line itself
///
/// — with the sign deciding which side: "\[a] positive value shall mean that the leader lines
/// appear in the direction that is clockwise when traversing the line from its starting point
/// to its ending point (as specified by L); a negative value shall indicate the opposite
/// direction." A leader extends *from* the line proper and `/L` is its far end, so a positive
/// `/LL` puts the line proper counterclockwise of `/L` (ADR 2818). `/LLE` extends each leader
/// "from the line proper 180 degrees from the leader lines", and `/LLO` is "the amount of empty space between the endpoints of the annotation and
/// the beginning of the leader lines". That is a complete construction, and this draws it.
///
/// **It was refused on the true observation that `/L` is not the line** — which is a reason to
/// compute the line rather than a reason to decline, and is the same shape as the text-markup
/// refusal ADR 0043 removed. The refusal also fired on the entry's *presence* rather than on
/// its value, so `annotation-line-without-appearance.pdf`, which states `/LL 0` — Table 178's
/// own "no leader lines" — was declined for asking for nothing.
///
/// One entry is still owed and it states a different kind of nothing: `/LE`'s endings
/// name shapes with no size (Table 179 says "\[a] square", "\[t]wo short lines meeting in an
/// acute angle" — and no dimension, ADR 0075). **It is named beside the drawn line rather than
/// instead of it** (ADR 0106): it is optional and additive where `/L` is required, so
/// declining the whole annotation for it drew nothing where the clause states a line. That
/// is the same reasoning the refusal above records for `/LL`, applied one entry over.
///
/// **`/Cap` is drawn** — [`caption`] holds the reading: the sentence that would refuse it is true
/// and the inference from it is not.
fn line(document: &Document, annotation: &Dictionary, stream: &mut Stream) -> Outcome {
    let (endings, unknown_ending) = line_endings(document, annotation);
    // not a repair: an unreadable `/L` is refused out loud as `Refusal::Missing` below.
    let ends = points(document, annotation, "L").unwrap_or_default();
    let (Some(start), Some(end)) = (ends.first().copied(), ends.get(1).copied()) else {
        return Err(Refusal::Missing("/L"));
    };
    // §12.5.6.2: `/C` is a group attribute and `/IC` below is not.
    let shared = crate::markup::group_source(document, annotation);
    let border = Border::read(document, annotation, &shared, "C")?;
    if !border.strokes() {
        // An annotation that draws nothing owes nothing: there is no line for a caption to sit
        // on, so naming one would report a gap on a blank page.
        return Ok(Painted::EMPTY);
    }
    border.apply(stream);
    let interior = colour(document, annotation, "IC")?;
    stream.set_colour(interior, false);

    let leader = number_or_zero(document, annotation, "LL");
    // A line of no length has no direction to be perpendicular to, so its leader lines have
    // nowhere to go; the degenerate line itself is still §8.5.3.2's business — and an ending has
    // no direction to point in either, which [`draw_endings`] answers for itself.
    let (proper, leaders) = match perpendicular(start, end).filter(|_| leader != 0.0) {
        None => ([start, end], Vec::new()),
        Some(clockwise) => {
            // The leaders run *from* the line proper in the signed clockwise direction and end at
            // `/L`, so the line proper lies from `/L` the other way: `/L` minus `/LL` times the
            // clockwise unit vector, and every distance below is measured in that direction
            // (ADR 2818).
            let offset = [-clockwise[0], -clockwise[1]];
            // "A non-negative number": a negative `/LLE` or `/LLO` states no length, so it is
            // dropped rather than reflected — the sign the clause gives a meaning to is `/LL`'s.
            let extension = number_or_zero(document, annotation, "LLE").max(0.0);
            let gap = number_or_zero(document, annotation, "LLO").max(0.0);
            let away = if leader < 0.0 { -1.0 } else { 1.0 };
            let along = |point: [f32; 2], distance: f32| {
                [
                    distance.mul_add(offset[0], point[0]),
                    distance.mul_add(offset[1], point[1]),
                ]
            };
            // Each leader: from the offset the annotation states to the line, and `/LLE` past it.
            let leaders = [start, end]
                .map(|point| {
                    [
                        along(point, away * gap),
                        along(point, away.mul_add(extension, leader)),
                    ]
                })
                .to_vec();
            // The line proper, at the leader lines' far end.
            ([along(start, leader), along(end, leader)], leaders)
        }
    };

    // Read before the line is stroked rather than after, because Figure 81's inline caption is
    // drawn in a *break* in the line and where that break goes is what the layout answers.
    let caption = caption(document, annotation, proper, &border);
    for [from, to] in caption.segments(proper).into_iter().chain(leaders) {
        stream.move_to(from);
        stream.line_to(to);
    }
    stream.paint(false, true);
    // **At `/L`'s coordinates, also where `/LL` moves the line proper away from them.** Table 178
    // names the points outright, and no other entry moves them: `/LE` gives the styles "for the
    // endpoints defined, respectively, by the first and second pairs of coordinates, (x1, y1)
    // and (x2, y2), in the L array" (ADR 2818). The line proper is parallel to `/L`, so each
    // ending still points along the line.
    draw_endings(stream, endings, [start, end], border.width, interior);
    if let Some(mark) = caption.drawn {
        mark.write(document, stream);
    }
    Ok(Painted {
        drawn: true,
        report: Refusal::both(unknown_ending, caption.owed),
    })
}

/// Table 178's `/Cap`: the annotation's own text, replicated as a caption on the line.
///
/// # What the table states, and what it does not
///
/// ISO 32000-2 §12.5.6.7, Table 178, on the entry:
///
/// > If true , the text specified by the Contents or RC entries shall be replicated as a caption
/// > in the appearance of the line, as shown in "Figure 81 - Lines with captions appearing as
/// > part of the line" and "Figure 82 - Line with a caption appearing as part of the offset". The
/// > text shall be rendered in a manner appropriate to the content, taking into account factors
/// > such as writing direction. Default value: false .
///
/// That is a **`shall`** about the appearance, and the two entries beside it state where the
/// caption goes with no room left over. `/CP` names the placement — "Valid values are Inline ,
/// meaning the caption shall be centred inside the line, and Top , meaning the caption shall be
/// on top of the line. Default value: Inline " — and `/CO` states the offset in the line's own
/// axes:
///
/// > The first value shall be the horizontal offset along the annotation line from its midpoint,
/// > with a positive value indicating offset to the right and a negative value indicating offset
/// > to the left. The second value shall be the vertical offset perpendicular to the annotation
/// > line, with a positive value indicating a shift up and a negative value indicating a shift
/// > down.
///
/// **`/CO`'s own wording is what says the caption is set along the line rather than along the
/// page**: an offset measured "along the annotation line" and "perpendicular to the annotation
/// line" is a statement in a frame whose axes are the line's, and the caption is placed from its
/// midpoint in that frame. So the position is the clause's, to the point.
///
/// # Why no font entry is a reason to draw rather than to refuse
///
/// §12.5.6.7's `/Cap` asks for `/Contents` as a caption, and no entry gives it a font. That
/// is true — no entry of a line annotation is a `/DA`, and Table 172 gives a markup
/// annotation none either — and the inference from it is not, which is ADR 0109's rule: the
/// question a silence poses is not *may I fill this* but *does a sentence around it require me
/// to*, and the `shall` quoted above does. It is the same shape as §12.7.5.4's list box
/// (ADR 0407): a true observation about what the clause leaves open, taken
/// as a reason to draw nothing where the same clause states a mark outright.
///
/// # The two choices, and what the clause's own figure settled
///
/// - **The face.** §9.6.2.2's Helvetica, from this binary, which is exactly what
///   `variable_text`'s stand-in already draws with where §12.7.4.3's `/DR` defines no font
///   (ADR 0112). What it buys is ADR 0133's argument: the caption is drawn from the binary
///   rather than from whatever face this machine happens to have installed, so the page
///   reproduces where no fonts are.
/// - **The size**, [`CAPTION_SIZE`], which is the one number the standard does not state here
///   and is taken from the one worked example it does state.
///
/// **A first attempt auto-sized the caption to the line's own length**, on the reasoning that
/// "centred inside the line" and "on top of the line" make the line's length the only extent the
/// clause gives the caption. Figure 81 — which the entry cites by name — refutes it: its third
/// example is captioned *This is a caption that is longer than the line* and is drawn at the same
/// size as the other two, overhanging both ends. So the size does not depend on the line, and the
/// figure settles two more things the sentence leaves open: **an inline caption sits in a break in
/// the line** rather than over it (the figure draws the line in two pieces either side of the
/// words), and the caption is the same colour as the line.
///
/// That colour is the annotation's `/C`, which is what the line itself is stroked in: the clause
/// makes the caption part of "the appearance of the line", and Table 178 reserves `/IC` for "the
/// annotation's line endings". A line with no `/C` strokes nothing and never reaches here.
fn caption(
    document: &Document,
    annotation: &Dictionary,
    ends: [[f32; 2]; 2],
    border: &Border,
) -> Caption {
    if !matches!(document.get_key(annotation, "Cap"), Object::Boolean(true)) {
        return Caption::NONE;
    }
    // §12.5.6.2 makes `/Contents` and `/RC` group attributes, so a captioned line that is a
    // group's subordinate replicates the primary's words. The order is [`free_text_layout`]'s
    // and for its reason: the table names "the Contents or RC entries" without ranking them, and
    // `/Contents` is the plain text a reader typed.
    let shared = crate::markup::group_source(document, annotation);
    let contents = variable_text::string(document, &[&shared], "Contents");
    let stated = contents
        .clone()
        .filter(|contents| !contents.is_empty())
        .or_else(|| crate::popup::rich_text(document, &shared));
    // A `/Contents` present and no text string is read as no text, and logged as
    // `ANNOTATION_ENTRY_UNUSABLE`; an absent one is an annotation with no text.
    if contents.is_none() && stated.is_none() && !document.get_key(&shared, "Contents").is_null() {
        crate::annotation::annotation_entry_unusable(document);
    }
    let text = stated.unwrap_or_default();
    if text.is_empty() {
        // `/Cap` replicates "the text specified by the Contents or RC entries" and this
        // annotation specifies none, so there is nothing the clause asks for and nothing owed.
        return Caption::NONE;
    }
    let Some(placement) = CaptionPlacement::read(document, annotation) else {
        return Caption::owing(UNKNOWN_CAPTION_PLACEMENT);
    };
    let Some(offset) = caption_offset(document, annotation) else {
        return Caption::owing(CAPTION_OFFSET_SHAPE);
    };

    let (dx, dy) = (ends[1][0] - ends[0][0], ends[1][1] - ends[0][1]);
    // ADR 0189: the two backends must agree about every number a shape is built from, so a
    // length here is the IEEE operations and nothing else.
    let length = dx.mul_add(dx, dy * dy).sqrt();
    if !(length.is_finite() && length > 0.0) {
        return Caption::owing(CAPTION_WITHOUT_A_LINE);
    }
    // **Which way along the line the text reads is a choice**, and it is the narrowest one
    // available: the clause fixes the axis and says nothing about the sense, and a line drawn
    // right to left would otherwise carry its caption upside down. So the sense that leaves the
    // text the right way up on the page is taken, which is the line's own direction unless that
    // runs leftwards.
    let sense = if dx < 0.0 { -1.0 } else { 1.0 };
    let forward = [sense * dx / length, sense * dy / length];
    // A quarter turn counterclockwise from the reading direction, which is "up" for the text and
    // therefore what `/CO`'s second number and `/CP`'s `Top` are measured against.
    let up = [-forward[1], forward[0]];
    let middle = [
        f32::midpoint(ends[0][0], ends[1][0]),
        f32::midpoint(ends[0][1], ends[1][1]),
    ];
    let origin = [
        offset[1].mul_add(up[0], offset[0].mul_add(forward[0], middle[0])),
        offset[1].mul_add(up[1], offset[0].mul_add(forward[1], middle[1])),
    ];

    let resources = Dictionary::new();
    // `/Helv` is one of `variable_text`'s fourteen standard abbreviations, so the layout resolves
    // it to §9.6.2.2's Helvetica out of this binary and owes no report for having done so.
    let default_appearance = format!("/Helv {CAPTION_SIZE} Tf");
    let height = CAPTION_SIZE * variable_text::LINE_HEIGHT;
    // The measuring pass and the drawing pass set the same caption in the same face.
    let fonts = LayoutFonts::new(document);
    let lay_out = |box_: [f32; 4]| {
        variable_text::lay_out(
            document,
            &Request {
                text: &text,
                box_,
                default_appearance: default_appearance.as_bytes(),
                resources: &resources,
                // Both of `/CP`'s values centre the caption on the line, so the quadding is not the
                // document's to state and is not read from one: Table 228's `/Q` belongs to variable
                // text and Table 178 has no such entry.
                quadding: Quadding::Centred,
                // Table 178 states one caption rather than a paragraph, and `/CO` places it from a
                // single midpoint.
                shape: Shape::SingleLine,
                asked: Asked::default(),
                selected: &[],
                fonts: &fonts,
                persons: false,
            },
        )
    };
    // **Two passes, and the first draws nothing.** §12.7.4.3's layout clips to the box it is
    // given, and the box that does not clip this caption is the caption's own width — which is
    // not known until it has been laid out. So the first pass is a measurement, taken from the
    // advances the glyphs are positioned by rather than from a second opinion about them, and
    // the second is the one whose stream is kept.
    let measured = match lay_out([0.0, 0.0, 0.0, height]) {
        Ok(laid_out) => laid_out.advance,
        Err(owed) => return Caption::owing(Refusal::Text(owed)),
    };
    let half = measured * 0.5;
    let box_ = match placement {
        // "the caption shall be centred inside the line": the band is centred on the line.
        CaptionPlacement::Inline => [-half, -height * 0.5, half, height * 0.5],
        // "the caption shall be on top of the line": the band sits on it.
        CaptionPlacement::Top => [-half, 0.0, half, height],
    };
    let laid_out = match lay_out(box_) {
        Ok(laid_out) => laid_out,
        Err(owed) => return Caption::owing(Refusal::Text(owed)),
    };
    Caption {
        drawn: Some(CaptionMark {
            content: laid_out.content,
            fonts: laid_out.fonts,
            colour: border.colour,
            axes: [forward[0], forward[1], up[0], up[1]],
            origin,
            // Figure 81 draws an inline caption with the line broken around it, and a `Top` one
            // over an unbroken line. The break is the caption's own extent, projected back onto
            // the line: the first pass measured it and `/CO`'s first number is where its centre
            // sits along the line from the midpoint.
            //
            // **And a `/CO` that lifts the caption clear of the line takes the break with it**,
            // which is Figure 82's case — the entry offsets the caption "from its normal
            // position", and the break exists because the words occupy that stretch of the line.
            // Where they no longer do, nothing is in the line's way.
            break_: match placement {
                CaptionPlacement::Inline if offset[1].abs() < height * 0.5 => {
                    let from = length * 0.5 + sense * (offset[0] - half);
                    let to = length * 0.5 + sense * (offset[0] + half);
                    Some((from.min(to), from.max(to)))
                }
                CaptionPlacement::Inline | CaptionPlacement::Top => None,
            },
        }),
        owed: laid_out.owed.map(Refusal::Text),
    }
}

/// What [`caption`] made of Table 178's `/Cap`, and what it could not.
#[derive(Default)]
struct Caption {
    drawn: Option<CaptionMark>,
    owed: Option<Refusal>,
}

impl Caption {
    /// The annotation asks for no caption, which is every line but the ones that set `/Cap`.
    const NONE: Self = Self {
        drawn: None,
        owed: None,
    };

    /// A caption the clause asks for and this construction cannot place.
    fn owing(refusal: Refusal) -> Self {
        Self {
            drawn: None,
            owed: Some(refusal),
        }
    }

    /// The pieces of the line proper that survive an inline caption's break.
    ///
    /// §12.5.6.7 makes the line required — "\[t]he purpose of a line annotation … is to display a
    /// single straight line on the page" — so a break that would leave nothing is not taken at
    /// all: a caption wider than the line it sits on is Figure 81's third example, where the line
    /// is drawn whole under the overhanging words.
    fn segments(&self, ends: [[f32; 2]; 2]) -> Vec<[[f32; 2]; 2]> {
        let whole = vec![ends];
        let Some((from, to)) = self.drawn.as_ref().and_then(|mark| mark.break_) else {
            return whole;
        };
        let (dx, dy) = (ends[1][0] - ends[0][0], ends[1][1] - ends[0][1]);
        let length = dx.mul_add(dx, dy * dy).sqrt();
        if !(length.is_finite() && length > 0.0) {
            return whole;
        }
        let direction = [dx / length, dy / length];
        let at = |distance: f32| {
            [
                distance.mul_add(direction[0], ends[0][0]),
                distance.mul_add(direction[1], ends[0][1]),
            ]
        };
        let mut pieces = Vec::with_capacity(2);
        if from > 0.0 {
            pieces.push([ends[0], at(from.min(length))]);
        }
        if to < length {
            pieces.push([at(to.max(0.0)), ends[1]]);
        }
        if pieces.is_empty() { whole } else { pieces }
    }
}

/// One caption, ready to be written after the line it belongs to.
struct CaptionMark {
    /// §12.7.4.3's marked-content section, as [`variable_text::lay_out`] wrote it.
    content: String,
    /// The font dictionary the layout invented, for the appearance's `/Resources`.
    fonts: Vec<(Name, Dictionary)>,
    /// Table 166's `/C`, which is what the line is stroked in.
    colour: Colour,
    /// The reading direction and the perpendicular, as the first four operands of a `cm`.
    axes: [f32; 4],
    /// Where the caption's own origin sits on the page, `/CO` already applied.
    origin: [f32; 2],
    /// The interval of the line the caption occupies, measured from the first endpoint, where
    /// `/CP` asks for the break Figure 81 draws.
    break_: Option<(f32, f32)>,
}

impl CaptionMark {
    /// Writes the caption into the appearance, in the line's own axes.
    ///
    /// A `cm` rather than a `/Matrix`: a constructed appearance is written in the page's own
    /// space, so §12.5.5's placement reduces to the identity and there is nowhere else to put the
    /// turn — the same reason [`Rotation::begin`] writes one for Table 192's `/R`.
    fn write(self, document: &Document, stream: &mut Stream) {
        let [a, b, c, d] = self.axes;
        stream.rotate([a, b, c, d], self.origin);
        stream.set_colour(self.colour, false);
        stream.text.push_str(&self.content);
        stream.text.push_str("Q\n");
        // not a repair: the resources of a stream this program is building, not a value the file
        // states.
        let resources = stream.resources.take().unwrap_or_default();
        stream.resources = Some(with_stand_in_font(document, resources, self.fonts));
    }
}

/// Table 178's `/CP`, which decides where on the line the caption sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CaptionPlacement {
    /// "Inline , meaning the caption shall be centred inside the line", and the table's default.
    Inline,
    /// "Top , meaning the caption shall be on top of the line".
    Top,
}

impl CaptionPlacement {
    /// Reads `/CP`, or `None` for a value outside the two the table defines.
    ///
    /// Table 178 lists exactly two valid values and states no tolerance for a third, unlike Table
    /// 168's border styles ("\[a]n interactive PDF processor shall tolerate other border styles
    /// that it does not recognise"). A name outside the pair therefore states *no* position, and
    /// drawing the caption at the default would put a mark where the file did not ask for one —
    /// which is [`UNKNOWN_LINE_ENDING`]'s reasoning on the entry two rows above.
    fn read(document: &Document, annotation: &Dictionary) -> Option<Self> {
        match document.get_key(annotation, "CP") {
            Object::Null => Some(Self::Inline),
            Object::Name(name) => match name.as_bytes() {
                b"Inline" => Some(Self::Inline),
                b"Top" => Some(Self::Top),
                _ => None,
            },
            _ => None,
        }
    }
}

/// Table 178's `/CO`, "\[a]n array of two numbers", defaulting to no offset.
///
/// `None` for an entry that is present and is not two numbers: the table gives the offset its
/// meaning one number at a time, so an array of some other length says which of its numbers is
/// the horizontal one no more than `/CL`'s does (see [`CALLOUT_SHAPE`]).
fn caption_offset(document: &Document, annotation: &Dictionary) -> Option<[f32; 2]> {
    let entry = document.get_key(annotation, "CO");
    if matches!(entry, Object::Null) {
        // "Default value: [0, 0] (no offset from normal positioning)".
        return Some([0.0, 0.0]);
    }
    let values = entry
        .as_array()
        .and_then(|values| numbers(document, values))?;
    match values[..] {
        [horizontal, vertical] => Some([horizontal, vertical]),
        _ => None,
    }
}

/// Draws both of Table 179's endings on a two-ended line.
///
/// The outward direction at each end is the line's own, away from the other end — see
/// [`draw_ending`] for what "outward" is deciding.
///
/// **Stroked with the line's own dash, by the clause.** The caller has written `/BS`'s width and
/// dash pattern before this runs, and nothing here resets either. ISO 32000-2 §12.5.6.7's Table
/// 178 gives the two entries the same object:
///
/// > A border style dictionary (see "Table 168 - Entries in a border style dictionary") specifying
/// > the width and dash pattern that shall be used in drawing the line.
///
/// > An array of two names specifying the line ending styles that shall be used in drawing the
/// > line.
///
/// So an ending is part of "drawing the line", and the dash pattern is the one that drawing uses;
/// a solid arrowhead on a dashed line would split one border style between two parts of a stroke
/// the table treats as one, which no entry states. Table 181 gives a polyline's `/BS` the same
/// words, and its `/LE` the same endings. A dash longer than an ending's lines leaves them whole,
/// and one shorter breaks them as it breaks the line (ADR 8712).
fn draw_endings(
    stream: &mut Stream,
    endings: [Ending; 2],
    ends: [[f32; 2]; 2],
    width: f32,
    interior: Colour,
) {
    let [start, end] = ends;
    let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
    // ADR 0189: `hypot` is not correctly rounded and the two backends must agree about every
    // number a shape is built from, so a length here is the IEEE operations and nothing else.
    let length = dx.mul_add(dx, dy * dy).sqrt();
    if !(length.is_finite() && length > 0.0) {
        return;
    }
    let forward = [dx / length, dy / length];
    let backward = [-forward[0], -forward[1]];
    draw_ending(stream, endings[0], start, backward, width, interior);
    draw_ending(stream, endings[1], end, forward, width, interior);
}

/// Table 179's ten line ending styles. ISO 32000-2 §12.5.6.7, of Table 178's `/LE`:
///
/// > The first and second elements of the array shall specify the line ending styles for the
/// > endpoints defined, respectively, by the first and second pairs of coordinates, ( x 1 , y 1 )
/// > and ( x 2 , y 2 ), in the L array.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    /// "No line ending", Table 179's default for both ends.
    None,
    /// "A square filled with the annotation's interior colour, if any".
    Square,
    /// "A circle filled with the annotation's interior colour, if any".
    Circle,
    /// "A diamond shape filled with the annotation's interior colour, if any".
    Diamond,
    /// "Two short lines meeting in an acute angle to form an open arrowhead".
    OpenArrow,
    /// The same "connected by a third line to form a triangular closed arrowhead filled with the
    /// annotation's interior colour, if any".
    ClosedArrow,
    /// "Two short lines in the reverse direction from `OpenArrow`".
    ReverseOpenArrow,
    /// "A triangular closed arrowhead in the reverse direction from `ClosedArrow`", to which
    /// Errata Collection 3 Issue #515 (`/State` `Review` `Completed`) adds "filled with the
    /// annotation's interior colour, if any." — see [`Self::filled`].
    ReverseClosedArrow,
    /// "A short line at the endpoint perpendicular to the line itself".
    Butt,
    /// "A short line at the endpoint approximately 30 degrees clockwise from perpendicular to the
    /// line itself".
    Slash,
}

impl Ending {
    /// Table 179's names, and `None` for a name the table does not have.
    ///
    /// An unknown name is not the default: Table 178 makes `[/None /None]` the value of an
    /// *absent* `/LE`, and a name outside the table is a file saying something this reader cannot
    /// read. It is reported rather than silently drawn as nothing — trap 5, which is why this
    /// returns an `Option` where [`Self::None`] already exists.
    fn read(name: &[u8]) -> Option<Self> {
        Some(match name {
            b"None" => Self::None,
            b"Square" => Self::Square,
            b"Circle" => Self::Circle,
            b"Diamond" => Self::Diamond,
            b"OpenArrow" => Self::OpenArrow,
            b"ClosedArrow" => Self::ClosedArrow,
            b"ROpenArrow" => Self::ReverseOpenArrow,
            b"RClosedArrow" => Self::ReverseClosedArrow,
            b"Butt" => Self::Butt,
            b"Slash" => Self::Slash,
            _ => return None,
        })
    }

    /// Whether Table 179 fills this shape with "the annotation's interior colour, if any".
    ///
    /// Five of the ten say so and the other five do not, which is the whole of the difference an
    /// `/IC` makes here — and for a polyline it is the only thing `/IC` does at all (Table 181:
    /// "\[f]or Polyline annotations, the value of the IC key is used to fill only the line
    /// ending").
    ///
    /// **The fifth was this crate's inference until Errata Collection 3 supplied it, and this
    /// comment said four while the arms below said five.** The published table names the fill on
    /// `Square`, `Circle`, `Diamond` and `ClosedArrow` and says of `RClosedArrow` only that it is
    /// that arrowhead "in the reverse direction from" the fourth — so filling it rested on a
    /// reversed shape being the same shape, which is a reading rather than a sentence. Issue #515
    /// puts "filled with the annotation's interior colour, if any." on that row and settles it.
    /// **Nothing drawn moves**: the arms were five before the erratum was read, and what changes
    /// is which of the two — the count in the prose or the set in the code — was right.
    ///
    /// The erratum is a `Caret` with no `StrikeOut`, so `spec-errata check` has no struck text to
    /// match and could not have printed it; `emit` over the clause's own pages is what does.
    fn filled(self) -> bool {
        matches!(
            self,
            Self::Square
                | Self::Circle
                | Self::Diamond
                | Self::ClosedArrow
                | Self::ReverseClosedArrow
        )
    }
}

/// How large a line ending is, as a multiple of the line's own width.
///
/// **The clause states no size and this is a choice, in the same place §12.5.6.10's thickness is
/// one**: Table 179 describes ten shapes — "\[a] square", "\[t]wo short lines meeting in an acute
/// angle", "\[a] short line at the endpoint perpendicular to the line itself" — and gives not one
/// dimension. The only length a line annotation supplies its ending is §12.5.4's border width,
/// which is what draws the line the ending decorates, so the size is stated as a multiple of it
/// and is therefore right at every scale rather than right at one. Four widths is about what a
/// drawing program's arrowhead is, and nothing derives it.
const ENDING_SIZE: f32 = 4.0;

/// Half the angle at an arrowhead's apex, in radians.
///
/// Table 179 says "an acute angle" and no more, so this is a choice bounded by the word: 60° at
/// the apex is acute, and it is the angle every arrowhead in ordinary type is drawn at.
const ARROW_HALF_ANGLE: f32 = std::f32::consts::FRAC_PI_6;

/// Table 179's own "approximately 30 degrees clockwise from perpendicular", for `Slash`.
const SLASH_ANGLE: f32 = std::f32::consts::FRAC_PI_6;

/// Draws one of Table 179's endings at a line's endpoint.
///
/// `out` is the unit vector pointing **away from the line** at this end, which is the one thing
/// the table does not say and every reader has to decide: an `OpenArrow` at (x1, y1) points along
/// it, so a line with arrows at both ends is an arrow at each end pointing outwards, and the two
/// reverse styles are Table 179's own way of asking for the other direction ("in the reverse
/// direction from `OpenArrow`"). Recorded as a choice.
///
/// The stroking colour and width are already the line's; `interior` is Table 178's `/IC`, and a
/// shape the table does not fill is stroked alone.
fn draw_ending(
    stream: &mut Stream,
    ending: Ending,
    at: [f32; 2],
    out: [f32; 2],
    width: f32,
    interior: Colour,
) {
    let size = width * ENDING_SIZE;
    if ending == Ending::None || !(size.is_finite() && size > 0.0) {
        return;
    }
    // The line's own direction and the perpendicular to it, both unit length: everything below is
    // written in that frame so that no shape has to know the line's angle.
    let (ux, uy) = (out[0], out[1]);
    let (vx, vy) = (-uy, ux);
    let point = |along: f32, across: f32| {
        [
            along.mul_add(ux, across.mul_add(vx, at[0])),
            along.mul_add(uy, across.mul_add(vy, at[1])),
        ]
    };
    let half = size * 0.5;
    let fill = ending.filled() && interior != Colour::None;
    match ending {
        Ending::None => {}
        Ending::Square => {
            stream.move_to(point(-half, -half));
            stream.line_to(point(half, -half));
            stream.line_to(point(half, half));
            stream.line_to(point(-half, half));
            stream.close();
            stream.paint(fill, true);
        }
        Ending::Circle => {
            stream.circle(at, half);
            stream.paint(fill, true);
        }
        Ending::Diamond => {
            stream.move_to(point(-half, 0.0));
            stream.line_to(point(0.0, -half));
            stream.line_to(point(half, 0.0));
            stream.line_to(point(0.0, half));
            stream.close();
            stream.paint(fill, true);
        }
        Ending::Butt => {
            stream.move_to(point(0.0, -half));
            stream.line_to(point(0.0, half));
            stream.paint(false, true);
        }
        Ending::Slash => {
            // "Approximately 30 degrees clockwise from perpendicular": in this y-up space a
            // clockwise turn takes the perpendicular towards the line's own backward direction.
            let (sin, cos) = SLASH_ANGLE.sin_cos();
            stream.move_to(point(-half * sin, -half * cos));
            stream.line_to(point(half * sin, half * cos));
            stream.paint(false, true);
        }
        Ending::OpenArrow
        | Ending::ClosedArrow
        | Ending::ReverseOpenArrow
        | Ending::ReverseClosedArrow => {
            let reverse = matches!(
                ending,
                Ending::ReverseOpenArrow | Ending::ReverseClosedArrow
            );
            let closed = matches!(ending, Ending::ClosedArrow | Ending::ReverseClosedArrow);
            let direction = if reverse { -1.0 } else { 1.0 };
            let (sin, cos) = ARROW_HALF_ANGLE.sin_cos();
            // The apex sits on the endpoint and the two barbs run back from it, so the whole
            // arrowhead is inside the line's own end rather than beyond it.
            let back = -direction * size * cos;
            let spread = size * sin;
            stream.move_to(point(back, spread));
            stream.line_to(at);
            stream.line_to(point(back, -spread));
            if closed {
                stream.close();
            }
            // [`Ending::filled`] decides this, here as for the three shapes above, rather than a
            // second expression of the same answer: one decision for all five shapes it names means
            // a correction to `filled` reaches every shape it is about.
            stream.paint(fill, true);
        }
    }
}

/// The unit vector §12.5.6.7 calls clockwise from `start` to `end`, or `None` for no direction.
///
/// This space is PDF's y-up default user space, so a clockwise quarter turn takes `(dx, dy)` to
/// `(dy, -dx)` — the same sign question §7.7.3.3's `/Rotate` asks, and the one a reader working
/// in a y-down raster gets backwards.
fn perpendicular(start: [f32; 2], end: [f32; 2]) -> Option<[f32; 2]> {
    let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
    let length = dx.hypot(dy);
    if !length.is_finite() || length <= 0.0 {
        return None;
    }
    Some([dy / length, -dx / length])
}

/// Draws §12.5.6.19's widget: Table 192's background and border, then §12.7.4.3's text.
///
/// Table 192's `/BG` is "the colour of the widget annotation's background" and `/BC` "the
/// colour of the widget annotation's border"; the width and style are §12.5.4's, as for any
/// annotation. Over that goes whatever the field type says the widget shows — a text field's
/// value, a choice field's selection, a button's caption — laid out by
/// [`crate::variable_text`].
///
/// Table 192's `/R` is the one entry a glyph makes load-bearing: it rotates the widget's *contents*
/// inside `/Rect`, which a background filling that rectangle cannot see but a line of text can. It
/// is read and applied as [`Rotation`] (ADR 0095). What is refused rather than applied is a value
/// the table forbids — "\[t]he value shall be a multiple of 90" — and that is named rather than
/// rounded.
fn widget(
    document: &Document,
    annotation: &Dictionary,
    stream: &mut Stream,
    view: crate::view::AnnotationView<'_>,
    fonts: &LayoutFonts<'_>,
) -> Outcome {
    let value = view.value;
    let rect = rectangle(document, annotation)?;
    let source = &widget_characteristics(document, annotation);
    let background = colour(document, source, "BG")?;
    let border = Border::read(document, annotation, source, "BC")?;

    // §12.5.6.19's Table 192: "[t]he number of degrees by which the widget annotation shall be
    // rotated counterclockwise relative to the page. The value shall be a multiple of 90."
    let Some(rotation) = Rotation::read(document, source) else {
        return Err(Refusal::NotDerivable(
            "Table 192's /R is not a multiple of 90, which the table requires",
        ));
    };
    // Everything below is drawn in the *widget's* own axes, in a box at the origin, and the
    // transform below puts that box onto `/Rect`. For a quarter turn the box's sides are `/Rect`'s
    // swapped, which is the whole of what rotating a rectangle by 90° does to it — so a field
    // that is tall on the page is laid out wide, and §12.7.4.3's wrapping and auto-sizing see the
    // width the text actually has.
    rotation.begin(stream, rect);
    let rect = rotation.content_box(rect);

    let frame = background != Colour::None || border.strokes();
    if frame {
        if background != Colour::None {
            stream.set_colour(background, false);
            stream.rectangle(rect);
            stream.paint(true, false);
        }
        if border.strokes() {
            border.draw(stream, rect);
        }
    }

    // §12.5.4 has the border "drawn completely inside the annotation rectangle", so the part
    // of the rectangle the border does not cover is it inset by the whole thickness — which is
    // where text can go without being struck through by its own frame. Nothing states a
    // further margin and none is added.
    let inner = inset(rect, border.thickness());

    if view.operated && operated_button(document, annotation, source, stream, inner, value, frame) {
        rotation.end(stream);
        return Ok(Painted {
            drawn: true,
            report: None,
        });
    }

    // Table 192's push-button half: the icon, its fit and where the caption goes. Reached only
    // where the `/MK` states one of the entries, so the 807 corpus widgets that are not
    // push-buttons pay two dictionary lookups rather than a second walk of §12.7.4.1's chain.
    let button = match push_button_icon(document, annotation, source, view, rect, inner, stream) {
        Ok(button) => button,
        Err(refusal) => {
            rotation.end(stream);
            return Ok(Painted {
                drawn: frame,
                report: Some(refusal),
            });
        }
    };

    if !button.draws_caption {
        rotation.end(stream);
        return Ok(Painted {
            drawn: frame || button.drawn,
            report: button.report,
        });
    }

    let laid_out = match field_text(
        document,
        annotation,
        source,
        // not a repair: the box this program laid out, not a value the file states.
        button.caption_box.unwrap_or(inner),
        value,
        view.appearance,
        Asked::default(),
        Format::of(view),
        fonts,
        None,
    ) {
        Ok(laid_out) => laid_out,
        Err(refusal) => {
            rotation.end(stream);
            return Ok(Painted {
                drawn: frame || button.drawn,
                report: Some(refusal),
            });
        }
    };
    let Some(laid_out) = laid_out else {
        rotation.end(stream);
        let report = button.report;
        return Ok(if frame || button.drawn || report.is_some() {
            Painted {
                drawn: frame || button.drawn,
                report,
            }
        } else {
            Painted::EMPTY
        });
    };

    stream.text.push_str(&laid_out.content);
    stream.resources = Some(with_stand_in_font(
        document,
        default_resources(document),
        laid_out.fonts,
    ));
    rotation.end(stream);
    Ok(Painted {
        drawn: true,
        report: laid_out.owed.map(Refusal::Text).or(button.report),
    })
}

/// Draws the check box or the radio button a file gives no look, for a person to press: a box or a
/// ring where the widget states neither a background nor a border, and a mark in it where the
/// button is on and Table 192's `/CA` names none. Returns whether the widget is drawn whole, which
/// it is not where a caption is still to be laid out over the box.
///
/// What it looks like is this program's choice ([`crate::view::WidgetAppearances::Operated`], ADR
/// 11363): a square as large as the rectangle allows, in its middle, since a control's own box is
/// square whatever its field's is.
fn operated_button(
    document: &Document,
    annotation: &Dictionary,
    characteristics: &Dictionary,
    stream: &mut Stream,
    inner: [f32; 4],
    value: FieldValue<'_>,
    framed: bool,
) -> bool {
    /// The line of the box and the ink of the mark: a grey that is seen on white and on a tint.
    const INK: Colour = Colour::Components([0.35, 0.0, 0.0, 0.0], 1);

    let field = Field::read(document, annotation, value);
    if !matches!(field.kind, Some(FieldKind::Button { toggling: true })) {
        return false;
    }
    let radio = field.flags & FLAG_RADIO != 0;
    let side = (inner[2] - inner[0]).min(inner[3] - inner[1]);
    if side <= 0.0 {
        return false;
    }
    let centre = [
        f32::midpoint(inner[0], inner[2]),
        f32::midpoint(inner[1], inner[3]),
    ];
    let around = |half: f32| {
        [
            centre[0] - half,
            centre[1] - half,
            centre[0] + half,
            centre[1] + half,
        ]
    };
    let thickness = (side * 0.08).min(1.0);
    if !framed {
        stream.set_colour(INK, true);
        stream.set_stroke(thickness, &[]);
        let box_ = around((side - thickness) * 0.5);
        if radio {
            stream.ellipse(box_);
        } else {
            stream.rectangle(box_);
        }
        stream.paint(false, true);
    }
    let on = field.is_on(document, annotation);
    if on && variable_text::string(document, &[characteristics], "CA").is_some() {
        return false;
    }
    if on && radio {
        stream.set_colour(INK, false);
        stream.circle(centre, side * 0.25);
        stream.paint(true, false);
    } else if on {
        stream.set_colour(INK, true);
        stream.set_stroke(side * 0.12, &[]);
        let at = |x: f32, y: f32| [side.mul_add(x, centre[0]), side.mul_add(y, centre[1])];
        polyline(
            stream,
            &[at(-0.27, 0.0), at(-0.08, -0.2), at(0.28, 0.24)],
            false,
        );
        stream.paint(false, true);
    }
    // A button with a background or a border of the file's own is seen when it is off.
    on || !framed
}

/// What Table 192's push-button entries decided, for the caller that draws the rest of a widget.
struct ButtonIcon {
    /// Whether an icon reached the stream.
    drawn: bool,
    /// Whether `/TP` leaves the caption to be laid out at all.
    draws_caption: bool,
    /// Where the caption is laid out, where `/TP` puts it beside the icon rather than over the
    /// whole of the rectangle inside the border.
    caption_box: Option<[f32; 4]>,
    /// What the clause states and this did not draw, or drew at a quantity this program chose.
    report: Option<Refusal>,
}

impl ButtonIcon {
    /// Every widget that is not a push-button, and every push-button stating none of the entries.
    const NONE: Self = Self {
        drawn: false,
        draws_caption: true,
        caption_box: None,
        report: None,
    };
}

/// Table 192's three icons, in the order the pointer state `appearance` asks for them.
///
/// The table conditions each of the six icon and caption entries on what the pointer is doing,
/// in the same three conditions §12.5.5 states for `/N`, `/R` and `/D`.
///
/// §12.5.6.19, Table 192, `/I`:
///
/// > the widget annotation's normal icon , which shall be displayed when it is not interacting
/// > with the user
///
/// `/RI` is displayed "when the user rolls the cursor into its active area without pressing the
/// mouse button", and `/IX` "when the mouse button is pressed within its active area". So the
/// state the caller is in selects the entry, and [`crate::view::Appearance`] is that state — one
/// constructed stream per state, which is what Table 191 asks `/MK` to build.
///
/// **The normal entry is the fallback, and that is a decision rather than a sentence.** Table 192
/// makes all six optional and states no fallback for a state whose own entry is absent; §12.5.5
/// does state one for the same three appearances in `/AP` — Table 170 requires only `/N` — and
/// `crate::annotation::stored_appearance` already reads it that way. Taking the entries
/// literally instead would erase a push-button's picture the moment a pointer crossed it, which
/// is a worse answer than showing the picture the file does state. ADR 1090.
const fn icon_entries(appearance: crate::view::Appearance) -> [&'static str; 2] {
    match appearance {
        crate::view::Appearance::Normal => ["I", "I"],
        crate::view::Appearance::Rollover => ["RI", "I"],
        crate::view::Appearance::Down => ["IX", "I"],
    }
}

/// Table 192's three captions, in the order the pointer state `appearance` asks for them.
///
/// [`icon_entries`]'s sentence, for the entries that are text. §12.5.6.19, Table 192: `/CA` is "the
/// widget annotation's normal caption , which shall be displayed when it is not interacting with
/// the user", `/RC` "shall be displayed when the user rolls the cursor into its active area
/// without pressing the mouse button", and `/AC` "when the mouse button is pressed within its
/// active area". [`icon_entries`] has the argument for the fallback, which is the same one.
///
/// **`push_button` is the table's own scoping and not a convenience.** `/RC` and `/AC` are marked
/// "push-button fields only", while `/CA` is the one entry of the eleven the table exempts:
/// "\[u]nlike the remaining entries listed in this Table, which apply only to widget annotations
/// associated with push-button fields …, the CA entry may be used with any type of button field,
/// including check boxes … and radio buttons". So a check box in any pointer state has exactly
/// one caption to draw.
const fn caption_entries(
    appearance: crate::view::Appearance,
    push_button: bool,
) -> [&'static str; 2] {
    if !push_button {
        return ["CA", "CA"];
    }
    match appearance {
        crate::view::Appearance::Normal => ["CA", "CA"],
        crate::view::Appearance::Rollover => ["RC", "CA"],
        crate::view::Appearance::Down => ["AC", "CA"],
    }
}

/// Draws Table 192's `/I` where a push-button states one, and says what `/TP` did with it.
///
/// §12.5.6.19's Table 191 is what makes these entries reachable at all. Its `/MK` is an
/// appearance characteristics dictionary
///
/// > that shall be used in constructing a dynamic appearance stream specifying the annotation's
/// > visual presentation on the page.
///
/// so a widget that states its own `/AP` is drawn from that by §12.5.5 and never arrives here —
/// 33 of the corpus's 42 push-buttons, counted by `examples/push_button_census`.
///
/// The seven entries that were unread before this divide three ways, and the census is what
/// decides which of them is work rather than a clause with no witness:
///
/// - `/I` and `/IF` are drawn. Both are fully stated: Table 192 gives the icon as a form `XObject`
///   and Table 250 gives every rule for fitting it, with a default for every entry.
/// - `/TP` decides which of the icon and the caption is drawn and where: codes 0, 1 and 6 give
///   whichever is drawn the whole rectangle, and codes 2 to 5 divide it at [`CAPTION_SHARE`],
///   which is this program's number and is reported as one (ADR 1299).
/// - `/RI` and `/IX` are the rollover and down icons, selected by [`icon_entries`] from the
///   pointer state the caller is in — the same state that selects among §12.5.5's `/N`, `/R` and
///   `/D`. `/RC` and `/AC` are their captions and are [`caption_entries`]'s, one layer up.
///   **No corpus document states any of the four**, over all 974, so the fixtures are hand-built
///   (trap 8).
fn push_button_icon(
    document: &Document,
    annotation: &Dictionary,
    characteristics: &Dictionary,
    view: crate::view::AnnotationView<'_>,
    rect: [f32; 4],
    inner: [f32; 4],
    stream: &mut Stream,
) -> Result<ButtonIcon, Refusal> {
    const ENTRIES: [&str; 7] = ["I", "RI", "IX", "IF", "TP", "RC", "AC"];
    if !ENTRIES
        .iter()
        .any(|key| !matches!(characteristics.get(key), None | Some(Object::Null)))
    {
        return Ok(ButtonIcon::NONE);
    }
    // Table 192 marks all seven "push-button fields only", and §12.7.5.2.2's push-button is
    // Table 229 bit 17 on a `/Btn` — read up §12.7.4.1's `/Parent` chain, because the flags are
    // inheritable and a widget in a field hierarchy states none of its own.
    let field = Field::read(document, annotation, view.value);
    if !matches!(field.kind, Some(FieldKind::Button { toggling: false })) {
        return Ok(ButtonIcon::NONE);
    }

    let Some(position) = CaptionPosition::read(document, characteristics) else {
        return Err(Refusal::NotDerivable(
            "Table 192's /TP is outside the seven codes the table defines",
        ));
    };

    let report = match position {
        CaptionPosition::Beside(code) => Some(Refusal::CaptionShareChosen(code)),
        _ => None,
    };
    // `/FB` decides the icon's room below; the caption's is always inside §12.5.4's border,
    // which is where every widget's text goes.
    let caption_box = position.split(inner).map(|(_, caption)| caption);

    if !position.draws_icon() {
        return Ok(ButtonIcon {
            drawn: false,
            draws_caption: position.draws_caption(),
            caption_box,
            report,
        });
    }

    let entries = icon_entries(view.appearance);
    let Some(icon) = Icon::read(document, characteristics, entries) else {
        return Ok(ButtonIcon {
            drawn: false,
            draws_caption: position.draws_caption(),
            caption_box,
            report: report.or(entries
                .iter()
                .all(|key| matches!(characteristics.get(key), None | Some(Object::Null)))
                .then_some(Refusal::Missing("/I"))
                .or(Some(Refusal::NotDerivable(
                    "Table 192's icon entry names no form XObject with a §8.10.2 /BBox",
                )))),
        });
    };

    let fit = IconFit::read(document, characteristics, view.icon_fit);
    // `/FB`: "the button appearance shall be scaled to fit fully within the bounds of the
    // annotation without taking into consideration the line width of the border" — so the
    // target is `/Rect` itself rather than `/Rect` inset by §12.5.4's border.
    let target = if fit.ignore_border { rect } else { inner };
    let target = position.split(target).map_or(target, |(icon, _)| icon);
    let Some(placement) = fit.place(icon.extent, target) else {
        return Ok(ButtonIcon {
            drawn: false,
            draws_caption: position.draws_caption(),
            caption_box,
            report: report.or(Some(Refusal::NotDerivable(
                "Table 192's /I has a /BBox of no area, so Table 250 has nothing to fit",
            ))),
        });
    };
    stream.form(document, icon.reference, placement);
    Ok(ButtonIcon {
        drawn: true,
        draws_caption: position.draws_caption(),
        caption_box,
        report,
    })
}

/// How much of a push-button's rectangle its caption takes when Table 192's `/TP` puts it beside
/// the icon, along the side the code names — this program's number, not the standard's
/// (ADR 1299).
///
/// Codes 2 to 5 are "Caption below the icon", "Caption above the icon", "Caption to the right of
/// the icon" and "Caption to the left of the icon": the kind of layout, with no proportion for
/// it anywhere in the standard. A third leaves the icon, which is the button's picture, the
/// larger share, and leaves the caption room for one line of text at the sizes §12.7.4.3's
/// auto-sizing reaches in a button of ordinary proportions.
const CAPTION_SHARE: f32 = 1.0 / 3.0;

/// Table 192's `/TP`: where a push-button's caption sits relative to its icon.
///
/// §12.5.6.19, Table 192:
///
/// > A code indicating where to position the text of the widget annotation's caption relative to
/// > its icon: 0 No icon; caption only 1 No caption; icon only 2 Caption below the icon 3 Caption
/// > above the icon 4 Caption to the right of the icon 5 Caption to the left of the icon 6 Caption
/// > overlaid directly on the icon Default value: 0 .
///
/// **All seven codes are carried out, and four of them at a proportion this program chose.**
/// Codes 0, 1 and 6 each say which of the two things is drawn and give both of them the whole
/// rectangle; codes 2 to 5 say which *side* the caption is on and state nothing about how much of
/// the rectangle it takes. That is a kind of mark with only its quantity withheld, and the
/// owner's ruling in `doc/questions/A72` is to choose the quantity and say so: the caption takes
/// [`CAPTION_SHARE`] of the rectangle on its side and the icon is fitted into the rest, and the
/// widget's report says the share is this program's (ADR 1299).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CaptionPosition {
    /// 0, the table's default: the caption is drawn and the icon is not.
    CaptionOnly,
    /// 1: the icon is drawn and the caption is not.
    IconOnly,
    /// 6: both, each over the whole rectangle.
    Overlaid,
    /// 2, 3, 4 and 5, which name a side and no size. The code is kept for the report.
    Beside(i64),
}

impl CaptionPosition {
    /// `area` divided into the icon's part and the caption's, for a code that puts them side by
    /// side; `None` for one that gives both, or either, the whole of it.
    ///
    /// In the widget's own axes — the box [`Rotation::content_box`] lays the contents out in — so
    /// "below" is below after Table 192's `/R` has turned the contents, which is what `/R`
    /// rotating the widget "counterclockwise relative to the page" means for a caption.
    fn split(self, area: [f32; 4]) -> Option<([f32; 4], [f32; 4])> {
        let Self::Beside(code) = self else {
            return None;
        };
        let [x0, y0, x1, y1] = area;
        let (across, up) = ((x1 - x0) * CAPTION_SHARE, (y1 - y0) * CAPTION_SHARE);
        Some(match code {
            // "Caption below the icon": this space's y grows upward.
            2 => ([x0, y0 + up, x1, y1], [x0, y0, x1, y0 + up]),
            // "Caption above the icon".
            3 => ([x0, y0, x1, y1 - up], [x0, y1 - up, x1, y1]),
            // "Caption to the right of the icon".
            4 => ([x0, y0, x1 - across, y1], [x1 - across, y0, x1, y1]),
            // "Caption to the left of the icon".
            _ => ([x0 + across, y0, x1, y1], [x0, y0, x0 + across, y1]),
        })
    }

    /// Table 192's `/TP`, or `None` for a value outside the seven codes it defines.
    fn read(document: &Document, characteristics: &Dictionary) -> Option<Self> {
        let stated = document.get_key(characteristics, "TP");
        match document.read_as_integer(stated, pdf_syntax::Site::WholeFile) {
            Object::Null | Object::Integer(0) => Some(Self::CaptionOnly),
            Object::Integer(1) => Some(Self::IconOnly),
            Object::Integer(6) => Some(Self::Overlaid),
            Object::Integer(code @ 2..=5) => Some(Self::Beside(code)),
            _ => None,
        }
    }

    /// Whether the caption is drawn at all under this code: every code but "\[n]o caption; icon
    /// only".
    fn draws_caption(self) -> bool {
        !matches!(self, Self::IconOnly)
    }

    /// Whether the icon is drawn at all under this code.
    fn draws_icon(self) -> bool {
        !matches!(self, Self::CaptionOnly)
    }
}

/// Table 250's `/SW`: when the icon is scaled into the rectangle at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ScaleWhen {
    /// `A`, the table's default: "Always scale."
    #[default]
    Always,
    /// `B`: "Scale only when the icon is bigger than the annotation rectangle."
    Bigger,
    /// `S`: "Scale only when the icon is smaller than the annotation rectangle."
    Smaller,
    /// `N`: "Never scale."
    Never,
}

/// Table 250's `/S`: which of the two scalings is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Scaling {
    /// `A`: "Scale the icon to fill the annotation rectangle exactly, without regard to its
    /// original aspect ratio".
    Anamorphic,
    /// `P`, the table's default: "Scale the icon to fit the width or height of the annotation
    /// rectangle while maintaining the icon's original aspect ratio."
    #[default]
    Proportional,
}

/// Table 250's icon fit dictionary, whole: §12.5.6.19's Table 192 `/IF`.
///
/// > An icon fit dictionary (see "Table 250 - Entries in an icon fit dictionary") specifying how
/// > the widget annotation's icon shall be displayed within its annotation rectangle. If present,
/// > the icon fit dictionary shall apply to all of the annotation's icons (normal, rollover, and
/// > alternate).
///
/// **Table 250 itself is printed under §12.7.8.3.2**, where an FDF field's own `/IF` names it,
/// and a widget's is the second entry to point at the same dictionary. The entries below are
/// that table's, and every one of them has a default it states — so a widget with no `/IF` fits
/// its icon by this structure's own [`Default`]: proportional scaling, always, centred.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct IconFit {
    when: ScaleWhen,
    scaling: Scaling,
    /// `/A`: "the fraction of leftover space to allocate at the left and bottom of the icon".
    anchor: [f32; 2],
    /// `/FB`: whether the icon is fitted "without taking into consideration the line width of
    /// the border".
    ignore_border: bool,
}

impl IconFit {
    /// The table's default: `/SW A`, `/S P`, `/A [0.5 0.5]`, `/FB false`.
    const DEFAULT: Self = Self {
        when: ScaleWhen::Always,
        scaling: Scaling::Proportional,
        anchor: [0.5, 0.5],
        ignore_border: false,
    };

    /// Table 192's `/IF`, with Table 250's default for every entry the dictionary omits.
    ///
    /// `imported` is Table 249's `/IF` where an FDF file stated one for this field, and it wins:
    /// §12.7.8.3.2's "importing a field causes the values of the entries in the FDF field
    /// dictionary to replace those of the corresponding entries in the field with the same fully
    /// qualified name in the target document", and these two tables name one dictionary. ADR 1186.
    fn read(
        document: &Document,
        characteristics: &Dictionary,
        imported: Option<&Dictionary>,
    ) -> Self {
        let entry = document.get_key(characteristics, "IF");
        let Some(fit) = imported.or_else(|| entry.as_dict()) else {
            return Self::DEFAULT;
        };
        let when = match document.get_key(fit, "SW") {
            Object::Name(name) => match name.as_bytes() {
                b"B" => ScaleWhen::Bigger,
                b"S" => ScaleWhen::Smaller,
                b"N" => ScaleWhen::Never,
                _ => ScaleWhen::Always,
            },
            _ => ScaleWhen::Always,
        };
        let scaling = match document.get_key(fit, "S") {
            Object::Name(name) if name.as_bytes() == b"A" => Scaling::Anamorphic,
            _ => Scaling::Proportional,
        };
        // "An array of two numbers that shall be between 0.0 and 1.0": a value outside that is
        // the file breaking the table's own bound, and clamping keeps the icon inside the
        // rectangle the entry is a fraction of.
        let anchor = crate::annotation::numbers(document, fit, "A")
            .filter(|values| values.len() >= 2)
            .map_or(Self::DEFAULT.anchor, |values| {
                if values[..2].iter().any(|value| !(0.0..=1.0).contains(value)) {
                    // A fraction outside 0.0 to 1.0: `ANNOTATION_ENTRY_UNUSABLE`.
                    crate::annotation::annotation_entry_unusable(document);
                }
                [values[0].clamp(0.0, 1.0), values[1].clamp(0.0, 1.0)]
            });
        let ignore_border = matches!(document.get_key(fit, "FB"), Object::Boolean(true));
        Self {
            when,
            scaling,
            anchor,
            ignore_border,
        }
    }

    /// The transform that puts an icon of extent `icon` into `target`, under this fit.
    ///
    /// The scaling question is Table 250's two entries taken in the order it states them: `/SW`
    /// decides *whether* there is any, `/S` decides which kind. "Bigger than the annotation
    /// rectangle" is read as exceeding it on either axis and "smaller" as fitting on both with
    /// room to spare, which the table does not spell out and which is the only reading under
    /// which `B` and `S` are complementary rather than overlapping.
    ///
    /// `/A` is applied only under proportional scaling, because the table says so in as many
    /// words — "This entry shall be used only if the icon is scaled proportionally" — so an
    /// anamorphically fitted icon that does not fill its rectangle sits at the corner `[0.0 0.0]`
    /// names. That case exists only under `/SW N` and `/SW B`, where the file has asked for the
    /// icon's own size and said nothing about where to put it.
    fn place(self, icon: [f32; 4], target: [f32; 4]) -> Option<Transform> {
        let (width, height) = (icon[2] - icon[0], icon[3] - icon[1]);
        let (room_x, room_y) = (target[2] - target[0], target[3] - target[1]);
        if !(width > 0.0 && height > 0.0 && room_x > 0.0 && room_y > 0.0) {
            return None;
        }
        let scales = match self.when {
            ScaleWhen::Always => true,
            ScaleWhen::Bigger => width > room_x || height > room_y,
            ScaleWhen::Smaller => width < room_x && height < room_y,
            ScaleWhen::Never => false,
        };
        let (scale_x, scale_y) = if scales {
            match self.scaling {
                Scaling::Anamorphic => (room_x / width, room_y / height),
                Scaling::Proportional => {
                    let scale = (room_x / width).min(room_y / height);
                    (scale, scale)
                }
            }
        } else {
            (1.0, 1.0)
        };
        let anchor = match self.scaling {
            Scaling::Proportional => self.anchor,
            Scaling::Anamorphic => [0.0, 0.0],
        };
        let left = target[0] + anchor[0] * (room_x - width * scale_x) - icon[0] * scale_x;
        let bottom = target[1] + anchor[1] * (room_y - height * scale_y) - icon[1] * scale_y;
        let transform = Transform::new(scale_x, 0.0, 0.0, scale_y, left, bottom);
        transform.a.is_finite().then_some(transform)
    }
}

/// A push-button's normal icon: §12.5.6.19's Table 192 `/I`.
///
/// > (Optional; push-button fields only; shall be an indirect reference) A form XObject defining
/// > the widget annotation's normal icon , which shall be displayed when it is not interacting
/// > with the user.
///
/// The indirect reference the table requires is what makes the icon usable as a resource without
/// copying the stream: the reference goes into the constructed appearance's `/XObject` and the
/// interpreter resolves it against the same document.
///
/// The icon's own extent is §8.10.2's, since a form `XObject` states its size nowhere else: the
/// `/BBox` "in the form coordinate system", transformed by the `/Matrix` that maps that system
/// into the space the `Do` runs in. Table 250 then fits *that* rectangle into the annotation's.
struct Icon {
    /// The `/I` entry as the file wrote it — a reference, kept unresolved.
    reference: Object,
    /// `/BBox` under `/Matrix`, which is what Table 250 scales.
    extent: [f32; 4],
}

impl Icon {
    /// The first of `entries` the dictionary states as a usable form `XObject`, or `None`.
    ///
    /// `entries` is [`icon_entries`]'s pair — the pointer state's own entry and `/I` behind it —
    /// so a rollover with no `/RI` draws the normal icon and a rollover with an `/RI` that names
    /// no form `XObject` is *not* silently replaced by one: the entry the file stated is the one
    /// tried, and only an absent entry falls through.
    fn read(document: &Document, characteristics: &Dictionary, entries: [&str; 2]) -> Option<Self> {
        for key in entries {
            let Some(reference) = characteristics.get(key) else {
                continue;
            };
            if matches!(reference, Object::Null) {
                continue;
            }
            let reference = reference.clone();
            let stream = document.resolve(&reference);
            let stream = stream.as_dict()?;
            let bbox = crate::annotation::rectangle(document, stream, "BBox")?;
            let extent =
                crate::annotation::transformed(bbox, crate::annotation::matrix(document, stream));
            return Some(Self { reference, extent });
        }
        None
    }
}

/// Table 192's `/R`: which way up a widget's contents are drawn.
///
/// §12.5.6.19, Table 192:
///
/// > The number of degrees by which the widget annotation shall be rotated counterclockwise
/// > relative to the page. The value shall be a multiple of 90. Default value: 0 .
///
/// A *constructed* appearance is written in the page's own space, so §12.5.5's placement
/// algorithm reduces to the identity and there is no `/Matrix` to carry this — which is why the
/// rotation is written into the stream as a `cm` rather than onto the appearance. A widget with a
/// stored `/AP` needs none of this: its stream's own `/Matrix` is where a producer puts the turn,
/// and §12.5.5 maps the rotated bounding box onto `/Rect` already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rotation {
    /// The table's default, and 289 of the corpus's 290 widgets.
    None,
    /// A quarter turn counterclockwise.
    Quarter,
    /// A half turn.
    Half,
    /// Three quarters counterclockwise, which is a quarter clockwise.
    ThreeQuarters,
}

impl Rotation {
    /// Reads `/R`, or `None` for a value the table forbids.
    ///
    /// "\[T]he value shall be a multiple of 90" is a requirement on the *file*, and a widget
    /// stating 45 has described a rotation no `cm` this function could write would be the one it
    /// meant. Refused by name rather than rounded, because rounding would draw a widget the
    /// document did not ask for and say nothing.
    fn read(document: &Document, source: &Dictionary) -> Option<Self> {
        let Some(degrees) = document.integer_key(source, "R") else {
            return Some(Self::None);
        };
        match degrees.rem_euclid(360) {
            0 => Some(Self::None),
            90 => Some(Self::Quarter),
            180 => Some(Self::Half),
            270 => Some(Self::ThreeQuarters),
            _ => None,
        }
    }

    /// The box the contents are laid out in.
    ///
    /// `/Rect` itself where there is no turn, so an unrotated widget is written exactly as it was
    /// before this type existed. Otherwise a box at the *origin*, because the `cm` below is what
    /// puts it on the page — and with its sides swapped for a quarter turn, which is the whole of
    /// what rotating a rectangle by 90° does to it.
    fn content_box(self, rect: [f32; 4]) -> [f32; 4] {
        let (width, height) = (rect[2] - rect[0], rect[3] - rect[1]);
        match self {
            Self::None => rect,
            Self::Half => [0.0, 0.0, width, height],
            Self::Quarter | Self::ThreeQuarters => [0.0, 0.0, height, width],
        }
    }

    /// The turn as a transform, which is what the `cm` [`Self::begin`] writes means.
    ///
    /// Each matrix is the rotation followed by the translation that brings the turned box back
    /// onto `/Rect`. A quarter turn counterclockwise takes `(x, y)` to `(−y, x)`, so a box
    /// `height` tall in its own axes lands at `x ∈ [−height, 0]`, and that height is `/Rect`'s
    /// *width* by `content_box` above, so the shift right is by that width. A half
    /// turn needs no swapped box and is still written as a `cm`, because a half turn is not the
    /// identity for anything with a direction, and text has one.
    ///
    /// Written here rather than only as the string below, because a caller that maps a *point*
    /// out of the widget's axes — [`caret`] — needs the same turn as arithmetic, and two
    /// spellings of one matrix are two chances to spell it differently.
    fn transform(self, rect: [f32; 4]) -> Transform {
        let (width, height) = (rect[2] - rect[0], rect[3] - rect[1]);
        match self {
            Self::None => Transform::IDENTITY,
            Self::Quarter => Transform::new(0.0, 1.0, -1.0, 0.0, rect[0] + width, rect[1]),
            Self::Half => Transform::new(-1.0, 0.0, 0.0, -1.0, rect[0] + width, rect[1] + height),
            Self::ThreeQuarters => Transform::new(0.0, -1.0, 1.0, 0.0, rect[0], rect[1] + height),
        }
    }

    /// Opens the rotated space, where there is one.
    fn begin(self, stream: &mut Stream, rect: [f32; 4]) {
        if self == Self::None {
            return;
        }
        let turn = self.transform(rect);
        stream.rotate([turn.a, turn.b, turn.c, turn.d], [turn.e, turn.f]);
    }

    /// Closes it again.
    fn end(self, stream: &mut Stream) {
        if self != Self::None {
            stream.text.push_str("Q\n");
        }
    }
}

/// What §12.7.5.4's list box shows, and whether its selection is left unmarked.
///
/// **The clause states the whole of what is drawn here and one thing about it that it does not
/// state**, and this arm used to refuse the annotation over the second. What is displayed is
/// Table 234's `/Opt` array — "\[t]he Opt array specifies the list of options in the choice
/// field, each of which shall be represented by a text string that shall be displayed on the
/// screen" — in the array's own order, which Table 233 bit 20 makes a `shall` addressed to a
/// reader: "PDF readers shall display the options in the order in which they occur in the Opt
/// array". §12.7.4.3's own NOTE names a scrollable list box as its example of what a processor
/// "shall construct … dynamically at rendering time".
///
/// The clause names the selection and withholds its appearance: `/V` "identifies the item or
/// items currently selected", "one or more of which shall be selected as the field value", and
/// nothing says what a selected item looks like. On `doc/questions/A72`'s bound that is a mark
/// whose quantity is withheld, so the selected options are returned beside the text — as lines
/// counted from the first one drawn — and highlighted in
/// [`variable_text::SELECTION_HIGHLIGHT`], a colour this program chose and reports (ADR 1323).
/// An option above Table 234's `/TI` is not on the page and marks nothing.
///
/// `None` for a field stating no `/Opt`, which is Table 234's own answer rather than a gap: "If
/// this entry is not present, no choices should be presented to the user."
fn list_box_options(
    document: &Document,
    field: &Field,
    annotation: &Dictionary,
) -> Option<(String, Vec<usize>)> {
    let options = crate::form::options(document, field);
    let last = options.len().checked_sub(1)?;
    // Table 234's `/TI`, "the index in the Opt array of the first option visible in the list",
    // default 0. Clamped rather than obeyed where it names an index the array does not have: an
    // optional entry may not erase what the clause states (ADR 0111), and a list scrolled past
    // its end is one showing its last option.
    // not a repair: an absent `/TI` is Table 234's 0, a negative or non-integer one is logged by
    // `inherited_number` as `FIELD_ENTRY_UNUSABLE`, and the `u32` index always fits a `usize`.
    let top = crate::form::inherited_number(document, field, annotation, "TI")
        .and_then(|top| usize::try_from(top).ok())
        .unwrap_or_default()
        .min(last);
    // §12.7.5.4 gives `/V` the default null, "indicating that no item is currently selected", so
    // a list with nothing selected marks nothing and reports nothing — trap 11's rule that a
    // report fires on the clause's own condition.
    let selected: Vec<usize> = crate::form::selected(document, field, &options)
        .into_iter()
        .filter_map(|option| option.checked_sub(top))
        .collect();
    // The rows joined only as far as variable text can lay any of them out: past `MAX_CODES`
    // codes it lays out nothing more, so characters beyond four times that many — a generous
    // margin for a character that encodes to no code — would be copied and measured to be
    // dropped, and a row of a mebibyte was (review 2496, B05). Past the margin the value is still
    // longer than `MAX_CODES`, so its truncation is still reported.
    let room = variable_text::MAX_CODES.saturating_mul(4);
    let mut shown = String::new();
    let mut characters = 0_usize;
    // not a repair: a slice bound of the options held, kept inside them by the bound above, not a
    // value the file states.
    for option in options.get(top..).unwrap_or_default() {
        if characters >= room {
            break;
        }
        if !shown.is_empty() {
            shown.push('\n');
            characters = characters.saturating_add(1);
        }
        for character in one_row(&option.label)
            .chars()
            .take(room.saturating_sub(characters))
        {
            shown.push(character);
            characters = characters.saturating_add(1);
        }
    }
    Some((shown, selected))
}

/// A list box option's label as one row of the list.
///
/// §12.7.5.4 makes each `/Opt` element "a text string that shall be displayed" as one option, and
/// the rows are joined with line breaks for the layout, which also reads a break inside a label
/// as the end of a row. So a carriage return, a line feed or the pair inside a label is drawn as
/// one space: the clause states no rendering of a break inside an option, and a space is the
/// choice that keeps every option on its own row and the highlight on the option the value
/// selects (ADR 3956).
fn one_row(label: &str) -> String {
    label.replace("\r\n", " ").replace(['\r', '\n'], " ")
}

/// Lays out whatever text the field behind a widget states, if any.
///
/// One function because the field types differ only in where the text comes from; §12.7.4.3
/// does the same thing with all of them. `Ok(None)` is a field that states no text, which is
/// the common case and not a gap: 147 widgets on the corpus's first pages are empty text
/// fields waiting for a person.
///
/// `asked` is what a *question* wants out of the layout and is empty for everything that draws:
/// where it asks anything at all, an empty field is laid out rather than skipped, because a place
/// for the next character is exactly what an empty field can still be asked for.
///
/// `written_with` is the resource dictionary the laid-out marks will be written under, where that
/// is not `/DR` alone: a regenerated stream keeps its own `/Resources`, which win over `/DR`'s
/// same-named entries, so the font a `/DA` name resolves to there is the font the text is measured
/// in — §12.7.4.3's quadding places the text by its width, and only the font it is shown in has
/// that width.
#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "one layout's inputs, each a different clause's: the widget, its characteristics, its \
              box, its value, its appearance state, what a host asked, Table 199's format, the \
              fonts the layouts before it loaded, and the resources the marks are written under; \
              and one match over §12.7.4.3's field types, each arm the text that type lays out"
)]
fn field_text(
    document: &Document,
    annotation: &Dictionary,
    characteristics: &Dictionary,
    box_: [f32; 4],
    value: FieldValue<'_>,
    appearance: crate::view::Appearance,
    asked: Asked,
    format: Format<'_>,
    fonts: &LayoutFonts<'_>,
    written_with: Option<&Dictionary>,
) -> Result<Option<variable_text::LaidOut>, Refusal> {
    let field = Field::read(document, annotation, value);
    if field.cyclic {
        return Err(Refusal::NotDerivable(
            "its field's /Parent chain returns to a field it has already passed, so it is no \
             hierarchy and §12.7.4.1's inheritance gives it nothing to hold",
        ));
    }
    let Some(kind) = field.kind else {
        // §12.7.4.2: "A field dictionary that does not have a partial field name (T entry) of
        // its own shall not be considered a field but simply a Widget annotation." With no
        // `/FT` anywhere up the chain there is no field type, so nothing states any text.
        return Ok(None);
    };

    // The list box's selected lines, which it highlights in a colour this program chose and
    // reports as its own (ADR 1323); empty for every other field type.
    let mut selected: Vec<usize> = Vec::new();
    // Table 199's `/F`, which "shall be performed before the field is formatted to display its
    // value" — read once here and applied to a text or editable combo value below (ADR 1579).
    let mut formatting = Formatting::of(document, annotation, format.wanted);
    formatting.displayed = format.displayed;
    // Where Table 231 bit 26 makes the value rich text, what the file says it is.
    let mut rich_source: Option<RichSource> = None;
    let (text, shape) = match kind {
        // Table 192's `/CA`, "the widget annotation's normal caption, which shall be displayed
        // when it is not interacting with the user" — the entry that "may be used with any
        // type of button field, including check boxes and radio buttons". A check box or radio
        // button shows it only in its on state, because §12.7.5.2.3 makes the value select an
        // appearance rather than describe one, and an off box showing its tick would be wrong
        // in the one way a check box can be wrong.
        FieldKind::Button { toggling } => {
            if toggling && !field.is_on(document, annotation) {
                return Ok(None);
            }
            // Table 192's caption for the state the pointer is in, then `/CA` behind it;
            // [`caption_entries`] has the table's three conditions and the fallback's argument.
            let entries = caption_entries(appearance, !toggling);
            match entries
                .iter()
                .find_map(|key| variable_text::string(document, &[characteristics], key))
            {
                Some(caption) => (caption, Shape::SingleLine),
                // A check box or radio button the document says is *on*, with neither an
                // appearance dictionary to select a state from nor a caption to draw, states
                // that it is ticked and states nothing that shows it. That is worth saying: a
                // box drawn empty is not a near miss, it is the opposite answer.
                None if toggling => {
                    return Err(Refusal::NotDerivable(
                        "§12.7.5.2.3 puts a check box's on state in its /AP, and this one has \
                         neither an /AP nor Table 192's /CA caption",
                    ));
                }
                None => return Ok(None),
            }
        }
        FieldKind::Text => {
            let value = text_or_empty(
                document,
                field.value.as_ref(),
                field
                    .value
                    .as_ref()
                    .and_then(|value| text_field_text(document, &field, value)),
            );
            // An empty field draws nothing — and it still has somewhere the next character
            // goes, which is the one thing an empty field can be asked about. So the layout is
            // skipped only when nobody asked where that place is.
            if value.is_empty() && asked == Asked::default() {
                return Ok(None);
            }
            let unformatted = value.clone();
            // Table 231 bit 14: a password field's characters "shall instead be echoed in some
            // unreadable form, such as asterisks or bullet characters". A value stored in the
            // file at all breaks the same row's NOTE; echoing it as it stands would publish it.
            // Its echo is never formatted, because a format would show what the echo hides.
            let value = if field.flags & FLAG_PASSWORD != 0 {
                "\u{2022}".repeat(value.chars().count())
            } else if format.wanted {
                formatting.apply(value)
            } else {
                value
            };
            // Table 231 bit 26's rich text, where the echo above is not what is shown and the
            // characters are not a file's name: the file's `/RV` or markup in `/V` describes the
            // value the file stores, so a value a format rewrote is drawn in the default style.
            if field.flags & FLAG_RICH_TEXT != 0
                && field.flags & (FLAG_PASSWORD | FLAG_FILE_SELECT) == 0
            {
                rich_source = Some(RichSource {
                    markup: field
                        .value
                        .as_ref()
                        .and_then(|value| variable_text::value_text(document, value)),
                    stored: (!field.overridden || field.imported) && value == unformatted,
                    imported_rich: field.imported_rich.clone(),
                });
            }
            (value, field.text_shape(document, annotation))
        }
        FieldKind::Choice { combo: false } => {
            match list_box_options(document, &field, annotation) {
                Some((shown, lines)) => {
                    selected = lines;
                    (shown, Shape::ListBox)
                }
                None => return Ok(None),
            }
        }
        FieldKind::Choice { combo: true } => {
            let value = text_or_empty(
                document,
                field.value.as_ref(),
                field
                    .value
                    .as_ref()
                    .and_then(|value| variable_text::value_text(document, value)),
            );
            if value.is_empty() && asked == Asked::default() {
                return Ok(None);
            }
            let value = if format.wanted {
                formatting.apply(value)
            } else {
                value
            };
            (value, Shape::SingleLine)
        }
        // §12.7.5.5: a signature field's value is a signature dictionary and signing "entails
        // updating at least the V entry and usually also the AP entry". With no `/AP` there is
        // no appearance, and no clause states one to build.
        FieldKind::Signature => return Ok(None),
    };

    let form = interactive_form_or_empty(document);
    let sources: Vec<&Dictionary> = field
        .chain()
        .into_iter()
        .chain(std::iter::once(&form))
        .collect();
    // Table 228 marks `/DA` and `/Q` inheritable, and Table 224 gives the interactive form
    // dictionary "a document-wide default value" for each — so the chain runs from the widget
    // up its parents and ends at the form.
    // A person's value is set in `variable_text::FALLBACK_FONT` where no `/DA` names a face for it,
    // so an absent one is the empty string the layout reads as stating no `Tf` (ADR 6093).
    let persons = matches!(value, FieldValue::Edited { .. });
    let Some(mut default_appearance) =
        variable_text::bytes(document, &sources, "DA").or_else(|| persons.then(Vec::new))
    else {
        return Err(Refusal::Text(Owed::NoFont));
    };
    // `AFNumber_Format`'s two red negative styles colour the text, which Adobe's library does by
    // setting the field's text colour: the `/DA`'s own operators are replayed first and the red
    // after them, so it is the colour the text is shown in (ADR 1578 section 2).
    if formatting.red {
        default_appearance.extend_from_slice(b" 1 0 0 rg");
    }
    let resources = written_with.map_or_else(|| default_resources(document), Clone::clone);
    let quadding = Quadding::read(document, &sources);
    if let Some(source) = rich_source {
        let root = crate::rich_text::root_style(document, &resources, &default_appearance);
        if let Some(chosen) = crate::rich_text::for_field(
            document,
            &field.chain(),
            &text,
            crate::rich_text::Stated {
                markup: source.markup.as_deref(),
                imported_rich: source.imported_rich.as_deref(),
                stored: source.stored,
            },
            &root,
        ) {
            let route = RichRoute {
                box_,
                default_appearance: &default_appearance,
                resources: &resources,
                quadding,
                shape,
                asked,
                value: &text,
                fonts,
            };
            return rich_laid_out(document, &chosen, &route)
                .map(|mut laid_out| {
                    if let Some(sentence) = formatting.report.take() {
                        laid_out.owed = laid_out.owed.or(Some(Owed::Script(sentence)));
                    }
                    Some(laid_out)
                })
                .map_err(Refusal::Text);
        }
    }
    let request = Request {
        text: &text,
        box_,
        default_appearance: &default_appearance,
        resources: &resources,
        quadding,
        shape,
        asked,
        selected: &selected,
        fonts,
        persons,
    };
    variable_text::lay_out(document, &request)
        .map(|mut laid_out| {
            // Behind whatever the layout itself owed, and the order is an argument rather than a
            // habit: `Owed` carries one statement, and a shortfall in the glyphs that *were*
            // drawn — a font `/DR` does not define, a character it states no code for — explains
            // the picture, where an unmarked selection only adds to it.
            if !selected.is_empty() {
                laid_out.owed = laid_out.owed.or(Some(Owed::ListBoxSelection));
            }
            if let Some(sentence) = formatting.report.take() {
                laid_out.owed = laid_out.owed.or(Some(Owed::Script(sentence)));
            }
            Some(laid_out)
        })
        .map_err(Refusal::Text)
}

/// What a rich text field's own entries are, read where its value is.
struct RichSource {
    /// The value's text as it stands, which bit 26 makes a rich text string.
    markup: Option<String>,
    /// Whether the value is the file's own `/V`, or an import's, unformatted — the value an
    /// `/RV` describes.
    stored: bool,
    /// Table 249's `/RV`, where an import stated one beside its value (ADR 1648).
    imported_rich: Option<String>,
}

/// Where a rich text string is laid out, and what the plain layout around it was given.
struct RichRoute<'a> {
    box_: [f32; 4],
    default_appearance: &'a [u8],
    resources: &'a Dictionary,
    quadding: Quadding,
    shape: Shape,
    asked: Asked,
    /// The characters a host's offsets index: the value it edits.
    value: &'a str,
    /// The fonts the layouts before this one loaded, for the one-style layout's `/DA` font.
    fonts: &'a LayoutFonts<'a>,
}

/// Lays a field's or a note's rich text string out (ADRs 1634, 1635, 1649).
///
/// **The runs, each in its own style**, by [`crate::rich_text::lay_out`], for every shape a text
/// field or a note takes: one line, several, and Table 231 bit 25's comb, a character to a cell in
/// its own run's face; in UAX #9's display order where the string holds a right-to-left run; and
/// with a host's caret, point, range and glyph questions answered from the same lines. One case
/// takes the one-style form instead ([`crate::rich_text::one_style`]), reported as
/// [`Owed::RichTextOneStyle`]: a string the runs' faces cannot draw whole even with a face from
/// this machine ending their paths (ADR 1660), where the one-style layout asks once more
/// (ADR 1414). A shortfall the string itself owes — what the file
/// states that disagrees, a property chapter 27 names and this tree does not carry out — is said
/// beside whatever was drawn.
fn rich_laid_out(
    document: &Document,
    chosen: &crate::rich_text::Chosen,
    route: &RichRoute<'_>,
) -> Result<variable_text::LaidOut, Owed> {
    let request = crate::rich_text::Request {
        rich: &chosen.rich,
        box_: route.box_,
        default_appearance: route.default_appearance,
        resources: route.resources,
        quadding: route.quadding,
        multiline: matches!(route.shape, Shape::Multiline),
        comb: match route.shape {
            Shape::Comb(cells) => Some(cells),
            Shape::SingleLine | Shape::Multiline | Shape::ListBox => None,
        },
        asked: route.asked,
        value: route.value,
        language: chosen.language,
        reserve: route.fonts.reserve(),
        sets_whole: route.fonts.sets_whole(),
        stand_in_unreported: route.fonts.is_stand_in_unreported(),
    };
    let laid_out = match crate::rich_text::lay_out(document, &request) {
        Ok(laid_out) => Ok(laid_out),
        Err(Owed::NoFont) => Err(Owed::NoFont),
        Err(_) => one_style_laid_out(
            document,
            &request,
            route,
            &chosen.rich.text(),
            "a character none of its faces draws is set in the one-style layout's face",
        ),
    };
    laid_out.map(|mut laid_out| {
        if let Some(disagrees) = &chosen.disagrees {
            laid_out.owed = laid_out.owed.or_else(|| Some(disagrees.clone()));
        }
        laid_out
    })
}

/// A rich text string laid out in its first run's style by the plain layout.
fn one_style_laid_out(
    document: &Document,
    request: &crate::rich_text::Request<'_>,
    route: &RichRoute<'_>,
    text: &str,
    reason: &'static str,
) -> Result<variable_text::LaidOut, Owed> {
    let one = crate::rich_text::one_style(document, request)?;
    let resources = with_stand_in_font(
        document,
        route.resources.clone(),
        one.font.iter().cloned().collect(),
    );
    let plain = Request {
        text,
        box_: route.box_,
        default_appearance: &one.default_appearance,
        resources: &resources,
        // not a repair: the route's quadding is computed by this reader, not stated by the file.
        quadding: one.quadding.unwrap_or(route.quadding),
        shape: route.shape,
        asked: route.asked,
        selected: &[],
        fonts: route.fonts,
        persons: false,
    };
    let mut laid_out = variable_text::lay_out(document, &plain)?;
    laid_out.fonts.extend(one.font);
    if route.asked == Asked::default() {
        laid_out.owed = laid_out.owed.or(Some(Owed::RichTextOneStyle(reason)));
    }
    Ok(laid_out)
}

/// Whether a layout shows a value through Table 199's `/F`, and what a host-supplied runner's
/// format displayed for it where one ran.
///
/// Every value is formatted but the one a person is still typing, which shows as typed until it
/// is committed (ADR 1579); a format Tier 0 does not run is drawn as the runner's run of it left
/// the value, so the page and `ViewState::displayed_value` agree (ADR 1603).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Format<'a> {
    /// Whether to format at all.
    wanted: bool,
    /// What the runner's format displayed, and for which value.
    displayed: Option<&'a crate::view::Displayed>,
}

impl<'a> Format<'a> {
    /// No format: the characters a host edits.
    const RAW: Self = Self {
        wanted: false,
        displayed: None,
    };

    /// The format a widget's view asks for.
    fn of(view: crate::view::AnnotationView<'a>) -> Self {
        Self {
            wanted: !view.editing,
            displayed: view.displayed,
        }
    }
}

/// Table 199's `/F` for one widget, read once per layout (ADR 1579).
///
/// Where the field's format script is one call of `crate::aform`'s library, the value is shown as
/// that call writes it and `red` says whether the call colours it. Where the script is anything
/// else, or its call refuses its arguments, the value is shown as it stands and `report` carries
/// the sentence — the raw value is what the file's own appearance carries, so drawing it is not a
/// guess, and the sentence says what was not run.
struct Formatting<'a> {
    /// The format call, where the field states one this tier runs and formatting is wanted.
    call: Option<crate::aform::Call>,
    /// Whether the formatted text is drawn red.
    red: bool,
    /// What was not run, for the report.
    report: Option<String>,
    /// What a host-supplied runner's run of a format this tier does not run displayed.
    displayed: Option<&'a crate::view::Displayed>,
}

impl Formatting<'_> {
    /// The widget's format script, or nothing to apply when `wanted` is false.
    fn of(document: &Document, annotation: &Dictionary, wanted: bool) -> Self {
        let mut out = Self {
            call: None,
            red: false,
            report: None,
            displayed: None,
        };
        if !wanted {
            return out;
        }
        match crate::aform::site::of_widget(document, annotation, crate::aform::Trigger::Format) {
            crate::aform::site::Site::Absent => {}
            crate::aform::site::Site::Library(call) => out.call = Some(call),
            crate::aform::site::Site::NotRun(sentence) => out.report = Some(sentence),
        }
        out
    }

    /// The text to show for `value`.
    fn apply(&mut self, value: String) -> String {
        let Some(call) = &self.call else {
            // A format this tier does not run, which a runner ran for this very value: what it
            // displayed is what the field shows, and nothing is left unrun to report.
            if self.report.is_some()
                && let Some(displayed) = self.displayed
                && displayed.value == value
            {
                self.report = None;
                return displayed.shown.clone();
            }
            return value;
        };
        match call.format(&value) {
            Ok(formatted) => {
                self.red = formatted.red;
                formatted.text
            }
            Err(refusal) => {
                self.report = Some(format!(
                    "the field's format script {} did not run: {refusal}",
                    call.function.name()
                ));
                value
            }
        }
    }
}

/// §12.7.5.3's Table 231 bit 26: the characters a rich text value states, or `None`.
///
/// The bit says what such a value is — "the value of this field shall be a rich text string" —
/// and §12.7.5.3 says what a processor does with it: "\[t]he contents of this text string or
/// stream shall be used to construct an appearance stream for displaying the field". The
/// *contents* of a rich text string are its character data; its markup is the formatting, which
/// is a separate question from what characters the field shows. So a value declared to be a rich
/// text string is walked for its characters rather than drawn as the angle brackets a producer
/// wrote (ADR 1197), by the same walk §12.5.6.6's `/RC` already goes through
/// ([`crate::popup::rich_text_characters`]) — one construct named the same way in two tables
/// cannot be read two ways here.
///
/// `None` where the value is not a rich text string after all: nothing parsed as an element, or
/// a token did not parse. Bit 26 binds the *file*, and a file that sets the flag over plain
/// characters is one whose characters are still what the field shows — ADR 0111's rule that a
/// malformed declaration may not erase what the clause states.
///
/// Where an element parsed, a token that did not, and a reference no entity defines kept as the
/// characters it is written in, are each a reading of markup the flag declares well-formed, logged
/// as `model/rich-text-malformed` at the file, as the `/RC` walk logs them (ADR 3795, ADR 3803).
fn rich_text_value(document: &Document, value: &str) -> Option<String> {
    let read = crate::popup::rich_text_characters(value);
    if read.elements > 0 && (!read.parsed_whole || read.kept_reference) {
        document.record_repair(
            &crate::repair::RICH_TEXT_MALFORMED,
            pdf_syntax::Site::WholeFile,
        );
    }
    if !read.parsed_whole || read.elements == 0 {
        return None;
    }
    Some(read.text.trim().to_owned())
}

/// Where the caret sits inside the text of an annotation, in **default user space**.
///
/// **Two subtypes, and [`frame`] says why**: a widget whose field §12.7.4.3 lays text out for, and
/// §12.5.6.6's free text annotation, whose own clause sends it to that same subclause. Everything
/// below is written of a field because that is where it started, and every word of it is true of
/// the other — the layout underneath is one layout, and the way in is what differs.
///
/// The place the next character will be drawn, which §12.7.4.3's layout is what knows: the x a
/// line is positioned at plus the width of the value's own prefix, between the ascent and the
/// descent [`variable_text`] measures a line's height by. A host that computed it instead would
/// be laying the value out a second time, with its own font and its own auto-sizing, and would
/// sit the caret beside the text rather than in it.
///
/// **Nothing in ISO 32000-2 states a caret**, and §12.5.6.11's caret *annotation* is a different
/// object — a mark left in a document to say text was edited there, with its own `/Rect` and its
/// own appearance. What the standard decides here is only where the glyphs go; the segment this
/// answers with is derived from that, and what it looks like is the host's (ADR 0211).
///
/// `None` for a field whose value is not characters — a button, a signature, and §12.7.5.4's list
/// box, whose value names *items* and whose laid-out text is the `/Opt` array rather than the
/// value, so a byte offset into it would answer about some option's spelling and not about `/V` —
/// and for a widget whose value could not be laid out at all, which is the same condition that
/// makes the page report the field. [`frame`] is where that population is chosen, once, for this
/// question and for its two siblings.
///
/// # Which space the value is laid out in
///
/// The two `crate::annotation::decide` chooses between, chosen the same way. Where the file
/// carries an appearance stream, the value is laid out in *that stream's* `/BBox` and §12.5.5's
/// algorithm maps it onto `/Rect` — and the caret is answered from that stream's box whether or
/// not the stream has been rewritten yet, because the next character typed rewrites it (the
/// clause's own splice) and the caret's job is to say where that character will land. Where there
/// is none, `construct` writes the marks in the page's own space and the only turn is Table 192's
/// `/R`.
pub(crate) fn caret(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
    offset: usize,
) -> Option<[f32; 4]> {
    let asked = Asked {
        caret: Some(offset),
        ..Asked::default()
    };
    let (laid_out, onto_page) = ask(document, annotation, view, asked)?;
    let caret = laid_out.caret?;
    let from = onto_page.apply(Point::new(caret.from[0], caret.from[1]));
    let to = onto_page.apply(Point::new(caret.to[0], caret.to[1]));
    Some([from.x, from.y, to.x, to.y])
}

/// Which byte of a widget's value a point in **default user space** falls nearest.
///
/// [`caret`]'s inverse, and the piece a click inside a value needs: that one takes an offset and
/// answers a place, this takes a place and answers an offset, and the two are computed in the same
/// walk of §12.7.4.3's layout so that they cannot disagree. An offset this answers with, handed
/// straight back to [`caret`], puts the cursor where the click was.
///
/// **Nearest rather than inside**, which is the choice a point outside every glyph forces: a click
/// past the end of a line answers the end of that line, one above the first line answers the
/// first, and one in a field whose value is empty answers zero. There is no such thing as a click
/// inside a field that names no place to type, so refusing would leave a host with nothing to do
/// with a press it has already decided is a press into the field. ADR 0225.
///
/// `None` in exactly the cases [`caret`] answers `None` in, and for the same reasons.
pub(crate) fn offset_at(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
    point: (f32, f32),
) -> Option<usize> {
    // The layout works in the appearance's own coordinates, so the *point* is what has to move —
    // the inverse of the map every shape leaves through. A transform with no inverse is a widget
    // whose appearance collapses to a line or a point, which has no inside for a click to be in.
    let (box_, onto_page) = frame(document, annotation, view)?;
    let inside = onto_page.invert()?.apply(Point::new(point.0, point.1));
    let asked = Asked {
        point: Some([inside.x, inside.y]),
        ..Asked::default()
    };
    laid_out_in(document, annotation, view, box_, asked)?.offset
}

/// The shapes covering a byte range of a widget's value, in **default user space**.
///
/// One quadrilateral per line the range touches, `[x0, y0, … x3, y3]` — four corners rather than a
/// rectangle because Table 192's `/R`, the appearance's `/Matrix` and §12.5.5's placement can each
/// turn the box, exactly as they can turn the caret.
///
/// **Deliberately not two carets.** A host holding both ends of a selection could join them itself
/// on a single-line field and could not on a multiline one: §12.7.5.3's Table 231 bit 13 lets
/// `variable_text::wrap` break the value where the host cannot see, and the lines *between* the
/// two ends are this crate's to name. ADR 0225.
///
/// Empty where the range covers no glyph — two equal offsets, or a range holding nothing but a
/// line break — because a highlight over nothing is nothing, and `None` in the cases [`caret`]
/// answers `None` in.
pub(crate) fn selection(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
    range: (usize, usize),
) -> Option<Vec<[f32; 8]>> {
    let asked = Asked {
        selection: Some((range.0.min(range.1), range.0.max(range.1))),
        ..Asked::default()
    };
    let (laid_out, onto_page) = ask(document, annotation, view, asked)?;
    // The layout already answers in four corners, because a `/DA`'s own `Tm` can turn or shear the
    // space it measures in and a rectangle sheared is a parallelogram (ADR 1130). What is left
    // here is §12.5.5's placement, applied corner by corner.
    Some(
        laid_out
            .selection
            .iter()
            .map(|shape| {
                let mut quad = [0.0_f32; 8];
                for (corner, place) in shape
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .zip(quad.as_chunks_mut::<2>().0)
                {
                    let point = onto_page.apply(Point::new(corner[0], corner[1]));
                    place[0] = point.x;
                    place[1] = point.y;
                }
                quad
            })
            .collect(),
    )
}

/// Where each glyph of a widget's value was placed, in **default user space**.
///
/// The glyphs [`variable_text`] positions while it writes §12.7.4.3's appearance, each carried
/// onto the page by the same map [`selection`]'s shapes take — Table 192's `/R`, the appearance's
/// `/Matrix` and §12.5.5's placement onto `/Rect` — so a character's box is where it is drawn.
/// Line by line and in display order, as [`variable_text::LaidOut::glyphs`] states them (ADR 1501).
///
/// `None` in the cases [`caret`] answers `None` in, and for the same reasons.
pub(crate) fn glyphs(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> Option<Vec<variable_text::Glyph>> {
    let asked = Asked {
        glyphs: true,
        ..Asked::default()
    };
    let (laid_out, onto_page) = ask(document, annotation, view, asked)?;
    Some(
        laid_out
            .glyphs
            .into_iter()
            .map(|glyph| {
                let mut quad = [0.0_f32; 8];
                for (corner, place) in glyph
                    .quad
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .zip(quad.as_chunks_mut::<2>().0)
                {
                    let point = onto_page.apply(Point::new(corner[0], corner[1]));
                    place[0] = point.x;
                    place[1] = point.y;
                }
                variable_text::Glyph { quad, ..glyph }
            })
            .collect(),
    )
}

/// Lays a widget's value out to answer a question, with the map onto the page beside it.
///
/// One function rather than four copies of it: [`caret`], [`offset_at`], [`selection`] and [`glyphs`] differ
/// only in what they ask for and in what they do with the answer, and a second reading of which
/// space the value is laid out in would be a second chance to read it differently.
fn ask(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
    asked: Asked,
) -> Option<(variable_text::LaidOut, Transform)> {
    let (box_, onto_page) = frame(document, annotation, view)?;
    let laid_out = laid_out_in(document, annotation, view, box_, asked)?;
    Some((laid_out, onto_page))
}

/// The box the text is laid out in, and the map from that box onto the page.
///
/// The two `crate::annotation::decide` chooses between, chosen the same way — see [`caret`]'s own
/// note on which space is which.
///
/// **Two subtypes reach here and the standard is why**: §12.7.4.3 lays text out for a widget whose
/// field states some, and §12.5.6.6 sends its own annotation to that same subclause — "\[s]ubclause
/// 12.7.4.3, 'Variable text', describes the process of using these entries to generate the
/// appearance of the text in these annotations". What differs is the *box*, because Table 177
/// states one entry Table 192 does not and neither of Table 192's two: a free text annotation's
/// text sits in `/RD`'s inner rectangle, a widget's inside its border and under Table 192's `/R`.
fn frame(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> Option<([f32; 4], Transform)> {
    if is_free_text(document, annotation) {
        return free_text_frame(document, annotation, view);
    }
    let field = Field::read(document, annotation, view.value);
    if field.cyclic
        || !matches!(
            field.kind,
            Some(FieldKind::Text | FieldKind::Choice { combo: true })
        )
    {
        return None;
    }
    let source = &widget_characteristics(document, annotation);
    let width = Border::read(document, annotation, source, "BC")
        .map_or_default(|border| border.thickness());
    if let Some((bbox, placement)) = crate::annotation::stored_frame(document, annotation, view) {
        return Some((inset(bbox, width), placement));
    }
    // not a repair: an absent or malformed `/Rect` is refused as `Refusal::Missing("/Rect")` where
    // the appearance is built, and this query has no frame to answer with.
    let rect = rectangle(document, annotation).ok()?;
    let rotation = Rotation::read(document, source)?;
    Some((
        inset(rotation.content_box(rect), width),
        rotation.transform(rect),
    ))
}

/// The box §12.5.6.6's text is laid out in, and the map from it onto the page.
///
/// [`frame`]'s other half. Where the file carries an appearance stream the text is laid out in
/// that stream's `/BBox` and §12.5.5's algorithm maps it onto `/Rect`, exactly as for a widget;
/// where there is none, [`free_text`] writes its marks in Table 177's `/RD` rectangle — which is
/// already in the page's own space, so the map is the identity and not a coincidence. `/BBox` is
/// `/Rect` for an appearance this program writes (ADR 0196's argument, one subtype over), which
/// makes §12.5.5's map the identity too.
fn free_text_frame(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
) -> Option<([f32; 4], Transform)> {
    if let Some((bbox, placement)) = crate::annotation::stored_frame(document, annotation, view) {
        return Some((bbox, placement));
    }
    // not a repair: an absent or malformed `/Rect` is refused as `Refusal::Missing("/Rect")` where
    // the appearance is built, and this query has no frame to answer with.
    let rect = rectangle(document, annotation).ok()?;
    let box_ = differences(document, annotation, rect);
    Some((
        free_text_box(document, annotation, box_),
        Transform::IDENTITY,
    ))
}

/// The part of Table 177's inner rectangle `box_` that §12.5.6.6's text is laid out in: the
/// rectangle less what its border paints.
///
/// Table 177 names the one rectangle for both: "\[t]he inner rectangle is where the annotation's
/// text should be displayed", and "\[a]ny border styles and/or border effects specified by BS and
/// BE entries, respectively, shall be applied to the border of the inner rectangle". §12.5.4 puts
/// a border "completely inside" the rectangle it borders, so the band the border paints is inside
/// the rectangle the text is given, and text laid out to the rectangle's edge would begin on the
/// border's stroke. The text is given what the border leaves, as a widget's is ([`frame`],
/// [`Border::thickness`]); the table states no clearance beyond that, and none is added (ADR 8713).
///
/// A cloudy border's scallops bulge outward from cusps set `radius` inside the stroke's centre
/// line, so what it leaves is the cusps' rectangle less half the stroke. A border too wide to leave
/// anything is the one case where the rectangle is returned whole: §12.7.4.3's layout needs a box,
/// and the text then sits over a border that covers the whole note, as it would over a fill.
fn free_text_box(document: &Document, annotation: &Dictionary, box_: [f32; 4]) -> [f32; 4] {
    let border = Border::geometry(document, annotation, BLACK);
    if !border.strokes() || border.fills(box_) {
        return box_;
    }
    match cloudy(document, annotation, border.width) {
        Some(radius) => inset(
            Border::inset_by(border.inset(box_), radius),
            border.width * 0.5,
        ),
        None => inset(box_, border.thickness()),
    }
}

/// The layout itself, in the box [`frame`] chose.
fn laid_out_in(
    document: &Document,
    annotation: &Dictionary,
    view: crate::view::AnnotationView<'_>,
    box_: [f32; 4],
    asked: Asked,
) -> Option<variable_text::LaidOut> {
    let fonts = LayoutFonts::new(document);
    if is_free_text(document, annotation) {
        // not a repair: the layout's refusal is reported where the appearance is built from the
        // same layout, and this query answers that no text was laid out.
        return free_text_layout(document, annotation, box_, view.contents, asked, &fonts)
            .ok()
            .flatten();
    }
    let source = &widget_characteristics(document, annotation);
    field_text(
        document,
        annotation,
        source,
        box_,
        view.value,
        view.appearance,
        asked,
        // A caret, a click or a selection is asked of the characters a host edits, which are the
        // value as typed rather than as a format shows it (ADR 1579).
        Format::RAW,
        &fonts,
        None,
    )
    // not a repair: the layout's refusal is reported where the appearance is built from the same
    // layout, and this query answers that no text was laid out.
    .ok()
    .flatten()
}

/// The text a text or combo-box field would be laid out with, as §12.7.4.3 sees it.
///
/// The value a *host* is told a field holds, which is not simply Table 226's `/V`: it is whichever
/// of the four statements about a value is current (`value`), read through §12.7.4.1's `/Parent`
/// chain and decoded from §7.9.2.2's text string type — and for a password field it is the bullets
/// Table 231 bit 14 requires be echoed instead, because a host may not be handed a secret it is
/// only allowed to draw as asterisks. **[`ShownValue::obscured`] says which of the two it is**,
/// beside the string rather than in a doc comment about it (ADR 0247).
///
/// **`None` and `Some("")` are different answers and the difference is the point.** `None` is a
/// field whose value is not text at all — §12.7.5.2's buttons select an appearance, §12.7.5.5's
/// signatures hold a dictionary, §12.7.5.4's list box states which items are selected — and
/// `Some("")` is a text field with nothing in it, which is what 147 of the corpus's first-page
/// widgets are. A host deciding where to send the keyboard needs exactly that distinction.
///
/// [`crate::view::ViewState::field_value`] is the caller and its doc comment is why this exists.
///
/// [`ShownValue::obscured`]: crate::view::ShownValue::obscured
pub(crate) fn field_text_value(
    document: &Document,
    annotation: &Dictionary,
    value: FieldValue<'_>,
) -> Option<crate::view::ShownValue> {
    let field = Field::read(document, annotation, value);
    if field.cyclic {
        return None;
    }
    if !matches!(
        field.kind,
        Some(FieldKind::Text | FieldKind::Choice { combo: true })
    ) {
        return None;
    }
    let text = text_or_empty(
        document,
        field.value.as_ref(),
        field
            .value
            .as_ref()
            .and_then(|value| text_field_text(document, &field, value)),
    );
    if field.flags & FLAG_PASSWORD == 0 {
        Some(crate::view::ShownValue {
            text,
            obscured: false,
        })
    } else {
        Some(crate::view::ShownValue {
            text: "\u{2022}".repeat(text.chars().count()),
            obscured: true,
        })
    }
}

/// The text a field's `/V` reads as, empty where the field has no value.
///
/// A `/V` that is present and reads as no text (a number, a dictionary a flag does not ask for) is
/// logged as `FIELD_ENTRY_UNUSABLE`, since the field is then drawn as if it stated nothing.
fn text_or_empty(document: &Document, stated: Option<&Object>, read: Option<String>) -> String {
    if read.is_none() && stated.is_some_and(|value| !document.resolve(value).is_null()) {
        crate::form::field_entry_unusable(document);
    }
    read.unwrap_or_default()
}

/// A text field's value as the characters §12.7.5.3 says the field's text is.
///
/// The clause states where that text lives twice, and the second statement is about one flag
/// only. In general it is
///
/// > held in a text string (or, beginning with PDF 1.5, a stre am) in the V (value) entry of the
/// > field dictionary
///
/// which is [`variable_text::value_text`]. Under Table 231 bit 21 "the field's text represents
/// the pathname of a file", and the clause says what states that pathname: "a file specification
/// (7.11, "File specifications") identifying the selected file". §7.11.1 gives a specification a
/// dictionary form, so a file-select control's `/V` may legitimately *be* a dictionary —
/// §12.7.8.3.2's import puts one there, since that is the form an FDF carries a selected file in
/// — and the text it stands for is the name the specification gives, `/UF` before `/F` as Table
/// 43 requires. Without this a file-select control filled from an FDF laid out no text and
/// reported nothing, which is trap 5's silence inside a feature otherwise built.
///
/// Every other field type still reads a dictionary as no value at all, because for them it is.
///
/// **And one flag decides what those characters are.** Table 231 bit 26 makes the value "a rich
/// text string", whose contents are its character data; [`rich_text_value`] takes them, so the
/// markup a producer wrote is not laid out as the field's text.
fn text_field_text(document: &Document, field: &Field, value: &Object) -> Option<String> {
    if field.flags & FLAG_FILE_SELECT != 0
        && let Object::Dictionary(dict) = document.resolve(value)
    {
        return crate::file_spec::FileSpec::from_dictionary(document, &dict).display_name();
    }
    let text = variable_text::value_text(document, value)?;
    if field.flags & FLAG_RICH_TEXT != 0
        && let Some(characters) = rich_text_value(document, &text)
    {
        return Some(characters);
    }
    Some(text)
}

/// A value a person types, as the edit's own statement of it.
fn typed(value: Option<&Object>) -> FieldValue<'_> {
    FieldValue::Edited {
        value,
        indices: None,
        on: None,
        flags: crate::forms_data::FlagChange::Unchanged,
    }
}

/// How much of a value one widget will take, where §12.7.5.3's Table 231 bit 24 binds.
///
/// > If set, the field shall not scroll (horizontally for single-line fields, vertically for
/// > multiple-line fields) to accommodate more text than fits within its annotation rectangle.
/// > Once the field is full, no further text shall be accepted for interactive form filling;
/// > for non-interactive form filling, the filler should take care not to add more character
/// > than will visibly fit in the defined area.
///
/// Two sentences and only the second binds a reader — a `shall` about *accepting* text, which
/// binds this tree because [`crate::view::ViewState::set_field`] made it a program that fills a
/// field. `None` is a widget the flag does not constrain: it is clear, or the field is not a
/// text field (Table 231 is §12.7.5.3's alone), or nothing about the widget can be laid out at
/// all, in which case refusing text on the strength of a layout that does not exist would be a
/// guess. `Some(n)` is where in `value` the text entered, the bytes of `run`, has to end for what is
/// left to fit with what stands before and after it: `run`'s own start where the field is full.
///
/// **The search is a bisection over the run's character boundaries**, on the property that a
/// longer value never fits where a shorter one does not: [`variable_text::lay_out`]'s wrapping
/// is greedy left to right, and auto-sizing only shrinks as the value grows. The answer is checked
/// rather than assumed — a run that takes anything is one this function measured — so a font with
/// negative advances costs an early cut and not a wrong one.
pub(crate) fn accepted_run(
    document: &Document,
    annotation: &Dictionary,
    value: &str,
    run: std::ops::Range<usize>,
) -> Option<usize> {
    let field = Field::read(document, annotation, typed(None));
    if field.cyclic || field.kind != Some(FieldKind::Text) || field.flags & FLAG_DO_NOT_SCROLL == 0
    {
        return None;
    }

    // The box and the layout are the ones the value is drawn in: [`frame`]'s, which the caret is
    // answered from too, and [`field_text`]'s, which echoes a password, takes a rich text string's
    // default style and falls back to this program's own face as the appearance does. A box or a
    // size of this function's own would accept text the appearance then clips (ADR 9729).
    let view = crate::view::AnnotationView {
        value: typed(None),
        ..crate::view::AnnotationView::default()
    };
    let (box_, _) = frame(document, annotation, view)?;
    let source = &widget_characteristics(document, annotation);
    // Every length the search below tries is set in the same face.
    let fonts = LayoutFonts::new(document);
    let after = value.get(run.end..)?;
    let fits = |at: usize| {
        let mut text = value.get(..at)?.to_owned();
        text.push_str(after);
        let entered = Object::String(pdf_syntax::text_string::encode_text_string(&text).into());
        let laid_out = field_text(
            document,
            annotation,
            source,
            box_,
            typed(Some(&entered)),
            crate::view::Appearance::Normal,
            Asked::default(),
            Format::RAW,
            &fonts,
            None,
        );
        Some(match laid_out {
            Ok(Some(laid_out)) => !laid_out.overflows,
            // not a repair: a layout this crate cannot build says nothing about how much text the
            // box holds, so it constrains nothing; the report the drawing raises is the honest
            // answer there. An empty value is laid out as nothing, and fits.
            Ok(None) | Err(_) => true,
        })
    };

    if fits(run.end)? {
        return Some(run.end);
    }
    let boundaries: Vec<usize> = value
        .get(run.clone())?
        .char_indices()
        .map(|(at, _)| run.start.saturating_add(at))
        .chain(std::iter::once(run.end))
        .collect();
    // Nothing entered is the least a field can take, so the lower bound needs no measuring.
    let (mut low, mut high) = (0_usize, boundaries.len().saturating_sub(1));
    while low < high {
        let middle = low.saturating_add(high.saturating_add(1).saturating_sub(low) / 2);
        let at = boundaries.get(middle).copied()?;
        if fits(at)? {
            low = middle;
        } else {
            high = middle.saturating_sub(1);
        }
    }
    boundaries.get(low).copied()
}

/// Draws a free text annotation's `/Contents`, laid out by §12.7.4.3, as §12.5.6.6 states:
///
/// > A free text annotation ( PDF 1.3 ) displays text directly on the page.
///
/// The text *is* the annotation, so unlike a widget there is nothing else to draw and a
/// failure to lay it out leaves the page unmarked. Table 177's `/DA` is Required for exactly
/// that reason, and Table 177's `/RD` states where the text goes: "The inner rectangle is
/// where the annotation's text should be displayed."
///
/// Table 177's `/CL` is drawn beside it where the annotation's `/IT` asks for one — see
/// [`callout`], which holds the whole of that entry and of `/LE`.
///
/// §12.5.4's border is drawn around the same inner rectangle — see [`free_text_border`], which
/// holds the whole of that entry, the colour no clause states, and why it stopped being a
/// refusal. [`crate::view::ViewState::add_free_text`] still writes a `/BS` with Table 168's `/W`
/// 0, which is now a statement rather than an evasion: a note this program adds asks for no
/// border, in the entry the table provides for saying so.
///
/// # Where the text comes from, and Table 177's second source for it
///
/// Table 177's `/RC` where it states the note's characters, and Table 166's `/Contents` otherwise.
/// That entry is a `shall` about *this annotation's appearance* rather than about a window —
/// §12.5.6.6:
///
/// > A rich text string (see Adobe XML Architecture, XML Forms Architecture (XFA) Specification,
/// > version 3.3 ) that shall be used to generate the appearance of the annotation.
///
/// and its own NOTE separates it from the identically named entry [`crate::popup`] reads: "As
/// freetext annotations do not have an open state this cannot apply to the popup window as
/// described for the RC key in "Table 172 - Additional entries in an annotation dictionary
/// specific to markup annotations"." So the string is laid out in the formatting it and Table
/// 177's `/DS` state, by [`crate::rich_text`] (ADR 1634), wherever its characters are the note's;
/// where they are not, `/Contents` is the text, because §12.5.6.2 says a free text annotation's
/// "Contents entry specifies the displayed text", and the disagreement is said (ADR 1635). A note
/// stating `/DS` and no `/RC` has its `/Contents` drawn in that default style.
///
/// A free text annotation stating only `/RC` must not draw nothing, which on this subtype is a
/// blank page: the text *is* the annotation.
fn free_text(
    document: &Document,
    annotation: &Dictionary,
    stream: &mut Stream,
    retyped: Option<&str>,
    fonts: &LayoutFonts<'_>,
) -> Outcome {
    let rect = rectangle(document, annotation)?;
    // §12.5.6.6's `/RD` uses the same left, top, right, bottom order §12.5.6.8's does, which
    // `differences` already reads. It is the *text's* box and not the callout's — Table 177 says
    // "[t]he inner rectangle is where the annotation's text should be displayed" — so the line
    // below is drawn before it and in `/Rect`'s own space.
    let box_ = differences(document, annotation, rect);
    // Drawn first so that the note sits over the line where the two meet, and read before the
    // layout so that a callout still reaches the page where the text cannot be laid out: Table
    // 177 states the two independently and each is a mark the file asked for.
    let callout = callout(document, annotation, stream);
    // Before the text, so that a note whose glyphs reach the inner rectangle's edge sits over its
    // own border rather than under it — §12.5.4 puts the border "completely inside the annotation
    // rectangle" and says nothing about which of the two is on top.
    let border = free_text_border(document, annotation, stream, box_);
    let drawn_already = callout.drawn || border.drawn;
    let decoration = border.report;
    let text_box = free_text_box(document, annotation, box_);
    let laid_out = match free_text_layout(
        document,
        annotation,
        text_box,
        retyped,
        Asked::default(),
        fonts,
    ) {
        Ok(laid_out) => laid_out,
        // ADR 0075's rule, one subtype over: an entry that cannot be read is a reason to draw
        // the part that can be rather than a reason to decline the whole annotation.
        Err(refusal) if drawn_already => return Ok(Painted::partly(refusal)),
        Err(refusal) => return Err(refusal),
    };
    let Some(laid_out) = laid_out else {
        // An empty note with a border is still a mark on the page: `drawn` is what decides
        // whether the stream this function has been writing into reaches the display list.
        return Ok(Painted {
            drawn: drawn_already,
            report: callout.owed.or(decoration),
        });
    };
    stream.text.push_str(&laid_out.content);
    stream.resources = Some(with_stand_in_font(
        document,
        default_resources(document),
        laid_out.fonts,
    ));
    Ok(Painted {
        drawn: true,
        report: laid_out
            .owed
            .map(Refusal::Text)
            .or(callout.owed)
            .or(decoration),
    })
}

/// What [`callout`] put on the page, and what it could not.
struct Callout {
    drawn: bool,
    owed: Option<Refusal>,
}

impl Callout {
    /// The annotation asks for no callout line, which is the case for every intent but one.
    const NONE: Self = Self {
        drawn: false,
        owed: None,
    };
}

/// Draws Table 177's `/CL`, the line from a free text annotation to the place it is about.
///
/// # What the table states
///
/// ISO 32000-2 §12.5.6.6, Table 177, on the entry:
///
/// > (Optional; meaningful only if IT is FreeTextCallout; PDF 1.6) An array of four or six
/// > numbers specifying a callout line attached to the free text annotation. Six numbers [ x 1 y
/// > 1 x 2 y 2 x 3 y 3 ] represent the starting, knee point, and ending coordinates of the line
/// > in default user space, as shown in "Figure 79 - Free text annotation with callout". Four
/// > numbers [ x 1 y 1 x 2 y 2 ] represent the starting and ending coordinates of the line.
///
/// with `/LE` naming "the line ending style that shall be used in drawing the callout line
/// specified in CL. The name shall specify the line ending style for the endpoint defined by the
/// pairs of coordinates ( x 1 , y 1 )". So the geometry is complete: two or three points, and one
/// of Table 179's ten shapes at the first of them, which is Figure 79's arrow tip.
///
/// # The condition to draw is the table's own, and it is not the entry's presence
///
/// The quotation above makes `/CL` meaningful only where `/IT` names one particular intent, which
/// is a condition on the *value* of another entry rather than on this one. Table 177's `/IT` makes
/// the plain `FreeText` its default and says of its third value that with it "no callout line is
/// drawn". So an annotation stating `/CL` without the callout intent has stated something the
/// table declares meaningless, and **nothing is reported for it**: a report names what this
/// program owes, and the standard owes a mark here only under the intent that asks for one
/// (trap 11).
///
/// # Two things the table does not state, and where each is taken from
///
/// - **The colour.** Table 166's `/C` is "the background of the annotation's icon when closed,
///   the title bar of the annotation's popup window, \[and] the border of a link annotation", and
///   this subtype has none of the three; `/DA` is "the default appearance string that shall be
///   used in formatting the text", which this line is not. So the construction states **black**,
///   which is not an invention but the absence of one: §8.4.1's Table 51 gives the graphics
///   state's colour parameter "Initial value: black", so a stream that names no colour paints in
///   it. It is written out rather than left to the initial state so that the mark cannot depend
///   on what ran before the appearance.
/// - **The width.** Table 177 binds `/BS` to a different mark — its `/RD` row says border styles
///   and effects "shall be applied to the border of the inner rectangle" — so the one entry of
///   this subtype that carries a line width is a statement about the box round the text. One
///   point is therefore a choice, taken at [`DEFAULT_BORDER_WIDTH`], which is the number §12.5.4
///   states when nothing else does.
///
/// # Why this is drawn where `/BS`'s border is refused
///
/// Both lack a colour, and the difference is which of them the file *asked for*. Table 166's
/// `/Border` states "Default value: [0 0 1]", so a border is what an annotation saying nothing at
/// all about one has — drawing it in a colour of this program's choosing would put a mark on
/// nearly every free text annotation in the world on the strength of a default. A callout exists
/// only where a producer wrote four or six numbers *and* an intent, and those numbers say
/// something no other mark on the page says: which place the note is about.
fn callout(document: &Document, annotation: &Dictionary, stream: &mut Stream) -> Callout {
    let intent = document.get_key(annotation, "IT");
    if intent
        .as_name()
        .is_none_or(|name| name.as_bytes() != b"FreeTextCallout")
    {
        return Callout::NONE;
    }
    let entry = document.get_key(annotation, "CL");
    let Some(values) = entry.as_array() else {
        return Callout::NONE;
    };
    let line = pairs(document, values);
    // "An array of four or six numbers": a length outside those two states neither the
    // two-point line nor the three-point one, and which points a reader would keep is not
    // something the table answers.
    if !matches!((values.len(), line.len()), (4, 2) | (6, 3)) {
        return Callout {
            drawn: false,
            owed: Some(CALLOUT_SHAPE),
        };
    }
    let stated = document.get_key(annotation, "LE");
    let ending = stated
        .as_name()
        .and_then(|name| Ending::read(name.as_bytes()));
    // Table 177 gives `/LE` "Default value: None", which answers an *absent* entry; a name
    // outside Table 179 is a file asking for a shape this reader has no description of, and the
    // line is drawn without it rather than instead of it.
    let owed = match stated {
        Object::Null => None,
        _ => ending.is_none().then_some(UNKNOWN_LINE_ENDING),
    };
    // not a repair: an absent `/LE` is Table 177's None, and a name outside Table 179 is reported
    // out loud as `owed` above (the `UNKNOWN_LINE_ENDING` refusal).
    let ending = ending.unwrap_or(Ending::None);

    stream.text.push_str("q\n");
    stream.set_colour(BLACK, true);
    stream.set_stroke(DEFAULT_BORDER_WIDTH, &[]);
    polyline(stream, &line, false);
    stream.paint(false, true);
    if let (Some(first), Some(second)) = (line.first(), line.get(1)) {
        // The one ending goes at (x1, y1) and points away from the knee — or from the far end
        // where there is no knee — which is what makes an arrowhead there an arrow *at* the
        // place the note is about. Table 179's four filled styles are stroked alone: Table 177
        // gives this subtype no `/IC` for them to be filled with.
        draw_endings(
            stream,
            [ending, Ending::None],
            [*first, *second],
            DEFAULT_BORDER_WIDTH,
            Colour::None,
        );
    }
    stream.text.push_str("Q\n");
    Callout { drawn: true, owed }
}

/// Draws §12.5.4's border around a free text annotation's inner rectangle.
///
/// # The shape the standard states, in full
///
/// ISO 32000-2 §12.5.4 opens the subclause and closes the question of what an annotation stating
/// nothing has:
///
/// > An annotation may optionally be surrounded by a border when displayed or printed. If
/// > present, the border shall be drawn completely inside the annotation rectangle.
///
/// > If neither the Border nor the BS entry is present, the border shall be drawn as a solid line
/// > with a width of 1 point.
///
/// Table 177 gives this subtype the entry that carries it — a `/BS` "specifying the line width
/// and dash pattern that shall be used in drawing **the annotation's border**" — and its `/RD`
/// row says where the mark goes: "Any border styles and/or border effects specified by BS and BE
/// entries, respectively, shall be applied to the border of the inner rectangle."
///
/// **Table 168's `/S` styles this border, unlike a square's or a circle's.** §12.5.4 names the
/// subtypes whose `/BS` supplies less than a whole border style dictionary — "\[s]uch dictionaries
/// may also be used to specify the width and dash pattern for the lines drawn by line, square,
/// circle, and ink annotations" — and free text is not among the four; `/RD`'s "border styles"
/// is Table 168's `/S` by name. See [`square_or_circle`] for the other side of that division.
///
/// # The colour, which no clause states, and what black is taken from
///
/// Nothing in ISO 32000-2 gives this border a colour. Table 166's `/C` is a closed list of three
/// purposes — "\[t]he background of the annotation's icon when closed\[,] \[t]he title bar of the
/// annotation's popup window\[,] \[t]he border of a link annotation" — and on a free text
/// annotation it is the second of them, because a markup annotation has a `/Popup` and no icon
/// and is not a link. §12.5.6.19's `/MK` `/BC` is "the colour of the widget annotation's border"
/// and this is not a widget. Read across the neighbourhood, the standard states a border colour
/// for a link and for a widget and for nothing else.
///
/// So **black is a choice**, and it is written down as one. What makes it the cheap choice rather
/// than an invention is §8.4.1's Table 51, which gives the graphics state's colour parameter
/// "Initial value: black": a construction that names no colour paints in it, and this one names
/// it explicitly only so that the mark cannot depend on what ran before the appearance. It is the
/// same choice [`callout`] takes one entry over.
///
/// # Why this is drawn, and not refused
///
/// A refusal would rest on a claim about producers rather than about the standard — that Table
/// 166's `/Border` default `[0 0 1]` would put a mark on nearly every free text annotation in the
/// world on the strength of a default nobody wrote. That claim is measurable and
/// `examples/free_text_census` measured it: of the corpus's 73 free text annotations, 67 carry an
/// appearance stream and are not this path's business at all, and of the remaining six **every
/// one states `/Border` explicitly and four of them state a width of zero**. Not one relies on
/// §12.5.4's default. A producer who wants no border says so, in the entry the table provides for
/// saying it.
///
/// What is left is ADR 0106's test, and the border passes it: an entry that states no shape must
/// not erase the shape the clause does state. No entry claims this colour, so painting in the
/// initial one substitutes for nothing.
///
/// Table 177 gives this subtype a `/BE` too, and §12.5.4 says so: "Beginning with PDF 1.6, free
/// text annotations may also have a BE entry". A cloudy one is drawn as it is on a square, inside
/// the inner rectangle `/RD` names, and Table 168's `/S` styles nothing under it — the cloud is
/// the style.
fn free_text_border(
    document: &Document,
    annotation: &Dictionary,
    stream: &mut Stream,
    box_: [f32; 4],
) -> Painted {
    let border = Border::geometry(document, annotation, BLACK);
    if !border.strokes() {
        return Painted::EMPTY;
    }
    let cloud = cloudy(document, annotation, border.width)
        .filter(|_| !border.fills(box_))
        .and_then(|radius| {
            let cusps = Border::inset_by(border.inset(box_), radius);
            crate::cloud::cloud(&crate::cloud::rectangle(cusps), radius)
        });
    if let Some(cloud) = cloud {
        // The `q`/`Q` is [`Border::draw`]'s own, for the same reason: the width and dash
        // [`Border::apply`] writes would otherwise outlive the border.
        stream.text.push_str("q\n");
        border.apply(stream);
        stream.cloud(&cloud, false, true);
        stream.text.push_str("Q\n");
        return Painted::DRAWN;
    }
    border.draw(stream, box_);
    Painted::DRAWN
}

/// §12.5.6.6's text, laid out by §12.7.4.3 in the box the annotation leaves for it.
///
/// **One function for the two things that ask for this layout**, which is why it is not simply
/// [`free_text`]'s middle: the appearance that draws, and the three questions [`caret`],
/// [`offset_at`] and [`selection`] ask of an annotation a person is typing into. A second copy of
/// the wiring — where the text comes from, which `/DA` applies, which `/Q` — would be a second
/// chance to answer one of those differently, and the cursor would sit beside the text rather
/// than in it.
///
/// `Ok(None)` is an annotation stating no text, which draws nothing. **An empty one is still laid
/// out where a question asked something of it**, exactly as an empty field is: somewhere for the
/// first character to go is the one thing an empty box can be asked, and an annotation a person
/// has just drawn with a pointer is empty by construction.
///
/// `retyped` is [`crate::view::AnnotationView::contents`], and where it is `Some` it is the whole
/// answer: a person who took the text out of a note has not asked for Table 177's `/RC` to appear
/// from underneath it, and the fallback below is between two things the *file* states.
fn free_text_layout(
    document: &Document,
    annotation: &Dictionary,
    box_: [f32; 4],
    retyped: Option<&str>,
    asked: Asked,
    fonts: &LayoutFonts<'_>,
) -> Result<Option<variable_text::LaidOut>, Refusal> {
    // §12.5.6.2 makes `/Contents` and `/RC` group attributes, so a free text annotation that is a
    // group's subordinate displays the primary's words: "the corresponding entries in the
    // subordinate annotations shall be ignored". No document in any population this project
    // measures does that — `examples/annotation_group_census` finds one `/RT /Group` in the corpus
    // and none of them free text — and the rule is applied anyway, because the list is the
    // clause's rather than the corpus's.
    let shared = crate::markup::group_source(document, annotation);
    let contents = variable_text::string(document, &[&shared], "Contents");
    let text = if let Some(retyped) = retyped {
        retyped.to_owned()
    } else {
        let stated = contents
            .clone()
            .filter(|contents| !contents.is_empty())
            .or_else(|| crate::popup::rich_text(document, &shared));
        // A `/Contents` present and no text string is read as no text, and logged as
        // `ANNOTATION_ENTRY_UNUSABLE`; an absent one is an annotation with no text.
        if contents.is_none()
            && stated.is_none()
            && !document.get_key(&shared, "Contents").is_null()
        {
            crate::annotation::annotation_entry_unusable(document);
        }
        stated.unwrap_or_default()
    };
    if text.is_empty() && asked == Asked::default() {
        return Ok(None);
    }
    // Table 177 is the note's own table: its `/DA` is required and its `/Q` has "Default value: 0
    // (left-justified)". Table 224's `/DA` and `/Q` are defaults for variable text *fields*, so
    // the form's `/Q` is not read here, and its `/DA` only as the repair of a note that states
    // none, said on the repair channel (ADR 3955).
    let default_appearance =
        if let Some(stated) = variable_text::bytes(document, &[annotation], "DA") {
            stated
        } else {
            let form = interactive_form_or_empty(document);
            match variable_text::bytes(document, &[&form], "DA") {
                Some(borrowed) => {
                    document.record_repair(
                        &crate::repair::FREE_TEXT_DEFAULT_APPEARANCE_FROM_FORM,
                        pdf_syntax::Site::WholeFile,
                    );
                    borrowed
                }
                // A retyped note is set in `variable_text::FALLBACK_FONT`, so the absence is the
                // empty string the layout reads as stating no `Tf` (ADR 6093).
                None if retyped.is_some() => Vec::new(),
                None => return Err(Refusal::Text(Owed::NoFont)),
            }
        };
    let resources = default_resources(document);
    let quadding = Quadding::read(document, &[annotation]);
    // Table 177's `/RC` and `/DS`, the text's formatting (ADRs 1634, 1635).
    let root = crate::rich_text::root_style(document, &resources, &default_appearance);
    if let Some(chosen) =
        crate::rich_text::for_free_text(document, &shared, contents.as_deref(), retyped, &root)
    {
        let route = RichRoute {
            box_,
            default_appearance: &default_appearance,
            resources: &resources,
            quadding,
            shape: Shape::Multiline,
            asked,
            // not a repair: the text this program laid out where no other value was retyped, not a
            // value the file states.
            value: retyped.or(contents.as_deref()).unwrap_or(&text),
            fonts,
        };
        return rich_laid_out(document, &chosen, &route)
            .map(Some)
            .map_err(Refusal::Text);
    }
    let request = Request {
        text: &text,
        box_,
        default_appearance: &default_appearance,
        resources: &resources,
        quadding,
        // Table 177 states no single-line free text: the annotation is a box of prose.
        shape: Shape::Multiline,
        asked,
        selected: &[],
        fonts,
        persons: retyped.is_some(),
    };
    variable_text::lay_out(document, &request)
        .map(Some)
        .map_err(Refusal::Text)
}

/// Whether this annotation is §12.5.6.6's, which Table 177 makes `/Subtype /FreeText`.
fn is_free_text(document: &Document, annotation: &Dictionary) -> bool {
    document
        .get_key(annotation, "Subtype")
        .as_name()
        .is_some_and(|subtype| subtype.as_bytes() == b"FreeText")
}

/// Adds the fonts [`variable_text::lay_out`] or [`crate::rich_text::lay_out`] invented to `/DR`'s
/// resources.
///
/// §12.7.4.3 makes a constructed appearance's `/Resources` "created using resources from the
/// interactive form dictionary's DR entry", and this is the one addition to that rule: a `/DA`
/// naming a font `/DR` does not define leaves the stream saying `/Name … Tf` for a name nothing
/// answers, so the stand-in has to arrive with it or the interpreter would report a missing
/// resource instead of the missing definition. `/DR`'s own entry always wins, because there is
/// only a stand-in where `/DR` had none.
fn with_stand_in_font(
    document: &Document,
    mut resources: Dictionary,
    invented: Vec<(Name, Dictionary)>,
) -> Dictionary {
    if invented.is_empty() {
        return resources;
    }
    let mut fonts = resource_category(document, &resources, "Font");
    for (name, dict) in invented {
        fonts.insert(name, Object::Dictionary(dict));
    }
    resources.insert(Name::new(b"Font".to_vec()), Object::Dictionary(fonts));
    resources
}

/// Shrinks a rectangle on all four sides, stopping at its centre line.
fn inset(rect: [f32; 4], by: f32) -> [f32; 4] {
    let x = by.min((rect[2] - rect[0]) * 0.5).max(0.0);
    let y = by.min((rect[3] - rect[1]) * 0.5).max(0.0);
    [rect[0] + x, rect[1] + y, rect[2] - x, rect[3] - y]
}

/// Table 227 bit 1: "an interactive PDF processor shall not allow a user to change the value of
/// the field".
pub(crate) const FLAG_READ_ONLY: i64 = 1;
/// Table 227 bit 2: "the field shall have a value at the time it is exported by a submit-form
/// action".
pub(crate) const FLAG_REQUIRED: i64 = 1 << 1;
/// Table 227 bit 3: "the field shall not be exported by a submit-form action".
pub(crate) const FLAG_NO_EXPORT: i64 = 1 << 2;
/// Table 231 bit 13: "the field may contain multiple lines of text".
///
/// Not Table 227, which is the three flags above and stops at bit 3; bit 13 is §12.7.5.3's.
const FLAG_MULTILINE: i64 = 1 << 12;
/// Table 231 bit 14: the field "is intended for entering a secure password".
const FLAG_PASSWORD: i64 = 1 << 13;
/// Table 229 bit 15: "(Radio buttons only) If set, exactly one radio button shall be selected at
/// all times".
pub(crate) const FLAG_NO_TOGGLE_TO_OFF: i64 = 1 << 14;
/// Table 229 bit 16: "If set, the field is a set of radio buttons; if clear, the field is a check
/// box."
pub(crate) const FLAG_RADIO: i64 = 1 << 15;
/// Table 229 bit 17: "If set, the field is a push-button that does not retain a permanent
/// value."
const FLAG_PUSHBUTTON: i64 = 1 << 16;
/// Table 233 bit 18: "If set, the field is a combo box; if clear, the field is a list box."
const FLAG_COMBO: i64 = 1 << 17;
/// Table 233 bit 19: "If set, the combo box shall include an editable text box as well as a
/// drop-down list".
pub(crate) const FLAG_EDIT: i64 = 1 << 18;
/// Table 231 bit 21: "If set, the text entered in the field represents the pathname of a file
/// whose contents shall be submitted as the value of the field."
pub(crate) const FLAG_FILE_SELECT: i64 = 1 << 20;
/// Table 233 bit 22: "If set, more than one of the field's option items may be selected
/// simultaneously".
pub(crate) const FLAG_MULTI_SELECT: i64 = 1 << 21;
/// Table 231 bit 23 and Table 233 bit 23: "text entered in the field shall not be spell-checked".
pub(crate) const FLAG_DO_NOT_SPELL_CHECK: i64 = 1 << 22;
/// Table 231 bit 24: "If set, the field shall not scroll … to accommodate more text than fits
/// within its annotation rectangle."
const FLAG_DO_NOT_SCROLL: i64 = 1 << 23;
/// Table 231 bit 25: the field "shall be automatically divided into as many equally spaced
/// positions, or combs, as the value of `MaxLen`".
const FLAG_COMB: i64 = 1 << 24;
/// Table 231 bit 26: "the value of this field shall be a rich text string".
pub(crate) const FLAG_RICH_TEXT: i64 = 1 << 25;
/// Table 229 bit 26: "a group of radio buttons within a radio button field that use the same value
/// for the on state will turn on and off in unison".
///
/// **The same bit as [`FLAG_RICH_TEXT`], and deliberately two constants.** §12.7.4.1 makes `/Ff`
/// one flag word whose upper bits are read against the field's *type*, so bit 26 means one thing
/// on a `Btn` and another on a `Tx`; naming it once would make a reader believe the two were
/// related, which is the mistake the wrong table citation above is a smaller version of.
pub(crate) const FLAG_RADIOS_IN_UNISON: i64 = 1 << 25;
/// Table 233 bit 27: "the new value shall be committed as soon as a selection is made".
pub(crate) const FLAG_COMMIT_ON_SELECTION: i64 = 1 << 26;

/// The four field types §12.7.5.1 lists, with the flags that subdivide them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FieldKind {
    /// `Btn` (§12.7.5.2). `toggling` separates the two kinds that have an on state — a check
    /// box and a radio button — from a push-button, which has none.
    Button { toggling: bool },
    /// `Tx` (§12.7.5.3).
    Text,
    /// `Ch` (§12.7.5.4).
    Choice { combo: bool },
    /// `Sig` (§12.7.5.5).
    Signature,
}

/// A widget's field, read through §12.7.4.1's inheritance.
pub(crate) struct Field {
    pub(crate) kind: Option<FieldKind>,
    /// Table 227's `/Ff`.
    pub(crate) flags: i64,
    /// Table 226's `/V`.
    pub(crate) value: Option<Object>,
    /// The widget and what its `/Parent` chain resolves to, for the entries read later — Table
    /// 228's `/DA` and `/Q` among them. [`Field::chain`] is how a reader looks through it.
    inherited: Inherited,
    /// Whether the `/Parent` chain is a cycle rather than a hierarchy.
    pub(crate) cyclic: bool,
    /// Whether the value above is the file's own `/V`, or something that replaced it.
    ///
    /// Two clauses replace it and both have the same consequence for a check box, which is why
    /// this is one flag rather than two: §12.7.6.3's reset makes the value `/DV`, §12.7.8's
    /// import makes it another file's, and in either case the `/AS` in the document describes
    /// the state that was replaced.
    overridden: bool,
    /// Whether the value above is an import's: §12.7.8.3.2's replacing value, which an `/RV`
    /// beside it describes as a stored `/RV` describes `/V` (ADR 1648).
    imported: bool,
    /// Table 249's `/RV`, where an import stated one; it replaces Table 228's `/RV`.
    pub(crate) imported_rich: Option<String>,
    /// Whether a person's selection named this widget's button on or another's: see
    /// `FieldValue::Edited`'s `on`.
    selected: Option<bool>,
}

impl Field {
    /// Reads a widget's field through §12.7.4.1's inheritance, taking each inheritable entry from
    /// the nearest dictionary that states it.
    ///
    /// > Many field attributes are inheritable , meaning that if they are not explicitly
    /// > specified for a given field, their values are taken from those of its parent in the
    /// > field hierarchy.
    ///
    /// The chain is resolved by [`Inherited::of`], which reads each field above a widget once per
    /// document and follows the chain to its top however long it is — "\[a]n interactive PDF
    /// processor shall not limit the range of inheritance for field dictionaries" — stopping
    /// only where it returns to a field it has passed, which [`Field::cyclic`] reports (ADR
    /// 2448).
    pub(crate) fn read(
        document: &Document,
        annotation: &Dictionary,
        source: FieldValue<'_>,
    ) -> Self {
        let inherited = Inherited::of(document, annotation);
        let kind = inherited.name(document, "FT");
        let flags = inherited.integer(document, "Ff");
        let value = match source {
            // Both of the values that come from outside this document's `/Parent` chain, and
            // neither is read from it: §12.7.8.3.2's "replace" puts another file's value here, and
            // what a person entered arrives already in the object type Table 226's `/V` takes —
            // §7.9.2.2's text string for characters and for §12.7.5.2's state names, an array of
            // them where §12.7.5.4's field has several items selected.
            // `crate::view::ViewState::set_field` builds the second, once, so that this and the
            // file a save writes cannot disagree about what was chosen. A `null` is a value that
            // is none (§7.3.9).
            FieldValue::Imported {
                value: Some(value), ..
            } => Some(value.clone()).filter(|v| !v.is_null()),
            FieldValue::Edited { value, .. } => value.cloned(),
            // An FDF field stating no `/V` replaces no value, so the file's own stands (ADR 3965).
            FieldValue::Imported { value: None, .. } | FieldValue::Stored => {
                Some(inherited.get(document, "V")).filter(|v| !v.is_null())
            }
            // §12.7.6.3: the action "shall set the value of the V entry in the field dictionary
            // to that of the DV entry … If no default value is defined for a field, its V entry
            // shall be removed". So the *same* inheritance reads a different entry, and a field
            // with no `/DV` anywhere in its ancestry ends with no value at all — which is what
            // the clause's "removed" means for a program that does not write to the file.
            FieldValue::Default => Some(inherited.get(document, "DV")).filter(|v| !v.is_null()),
        };
        // Table 249's `/Ff` "shall replace that of the Ff entry in the form's corresponding field
        // dictionary", and `/SetFf` and `/ClrFf` modify it — so the import applies to whatever
        // §12.7.4.1's inheritance produced.
        // A `/Ff` that is present and no integer is read as 0, and logged as
        // `FIELD_ENTRY_UNUSABLE`; an absent one is Table 226's default of 0.
        if flags.is_none()
            && inherited
                .chain()
                .into_iter()
                .any(|dict| !document.get_key(dict, "Ff").is_null())
        {
            crate::form::field_entry_unusable(document);
        }
        let flags = match source {
            // Typing into a field changes its value and not its flags: §12.7.8's is the one
            // statement about a value that carries Table 249's `/Ff` beside it, and an import's
            // flags stand under what a person typed after it or before it (ADR 3965).
            FieldValue::Imported { flags: change, .. }
            | FieldValue::Edited { flags: change, .. } => {
                change.applied_to(flags.unwrap_or_default())
            }
            FieldValue::Stored | FieldValue::Default => {
                // not a repair: absent is Table 226's default of 0, and a `/Ff` of another type
                // was logged above as `FIELD_ENTRY_UNUSABLE`.
                flags.unwrap_or_default()
            }
        };
        let cyclic = inherited.cyclic();
        Self {
            kind: FieldKind::of(kind.as_ref().map(Name::as_bytes), flags),
            flags,
            value,
            inherited,
            cyclic,
            // An import that stated no value left the file's own standing (ADR 3965).
            overridden: !matches!(
                source,
                FieldValue::Stored | FieldValue::Imported { value: None, .. }
            ),
            imported: matches!(source, FieldValue::Imported { .. }),
            imported_rich: match source {
                FieldValue::Imported { rich, .. } => rich.map(str::to_owned),
                _ => None,
            },
            selected: match source {
                FieldValue::Edited { on, .. } => on,
                _ => None,
            },
        }
    }

    /// The dictionaries an entry of the field is looked for in, nearest first: the widget's own,
    /// then the nearest stated value of each of [`crate::inheritance::READ_UP_THE_CHAIN`] above
    /// it.
    pub(crate) fn chain(&self) -> [&Dictionary; 2] {
        self.inherited.chain()
    }

    /// Table 231's shape for a text field: comb, multiline, or one line.
    ///
    /// Table 231's own rule for bit 25 decides the order: Comb "may be set only if the `MaxLen`
    /// entry is present … and if the Multiline, Password, and `FileSelect` flags are clear",
    /// so a field claiming Comb beside any of the three is not a comb field.
    fn text_shape(&self, document: &Document, annotation: &Dictionary) -> Shape {
        if self.flags & FLAG_MULTILINE != 0 {
            return Shape::Multiline;
        }
        if self.flags & FLAG_COMB != 0 && self.flags & (FLAG_PASSWORD | FLAG_FILE_SELECT) == 0 {
            let sources: Vec<&Dictionary> = self.chain().into_iter().collect();
            let length = sources
                .iter()
                .find_map(|source| document.integer_key(source, "MaxLen"))
                .or_else(|| document.integer_key(annotation, "MaxLen"))
                .and_then(|value| {
                    // A negative `/MaxLen` is no length: read as absent, logged as
                    // `FIELD_ENTRY_UNUSABLE`.
                    let length = u32::try_from(value).ok();
                    if length.is_none() {
                        crate::form::field_entry_unusable(document);
                    }
                    length
                })
                .filter(|value| *value > 0);
            if let Some(length) = length {
                return Shape::Comb(length);
            }
        }
        Shape::SingleLine
    }

    /// Whether a check box or radio button is in its on state: whether
    /// [`Field::shown_state`] is any state but `Off`, which §12.7.5.2.3 names and §12.7.5.2.4
    /// gives as the default.
    pub(crate) fn is_on(&self, document: &Document, annotation: &Dictionary) -> bool {
        self.shown_state(document, annotation) != OFF
    }

    /// The appearance state a check box or radio button shows. The page's drawing, the form's
    /// description and a submission all ask it here, so none can name another button than the
    /// rest.
    ///
    /// ISO 32000-2 §12.7.5.2.3 has `/V` state it and `/AS` decide where the two differ:
    ///
    /// > The V entry in the field dictionary (see "Table 226 -Entries common to all field
    /// > dictionaries") holds a name object representing the check box's appearance state, which
    /// > shall be used to select the appropriate appearance from the appearance dictionary. The
    /// > value of the V key shall also be the value of the AS key. If they are not equal, then the
    /// > value of the AS key shall be used instead of the V key to determine which appearance to
    /// > use.
    ///
    /// So `/AS` answers wherever the file states it, and the value where it does not
    /// (ADR 9798). A value this reader replaced (§12.7.6.3, §12.7.8) answers alone, because the
    /// file's `/AS` describes the state the widget was *saved* in.
    fn shown_state(&self, document: &Document, annotation: &Dictionary) -> Vec<u8> {
        if !self.overridden
            && let Some(stated) = stated_state(document, annotation)
        {
            return stated;
        }
        self.state_of_the_value(document, annotation)
    }

    /// Which of Table 170's appearance states the field's value puts this widget in.
    ///
    /// §12.7.5.2.3's rule read forwards instead of backwards, for a widget whose `/AS` does not
    /// answer ([`Field::shown_state`]). The clause states the invariant:
    ///
    /// > The value of the V key shall also be the value of the AS key.
    ///
    /// That sentence binds a *file*, and reading only its second half — the file's `/AS` deciding,
    /// always — would leave a checked box's `/V` changed and its `/AS` not, drawing the state it
    /// was saved in. The reader is the one that changed `/V`, so the reader is what has to carry
    /// `/AS` with it (ADR 0235).
    ///
    /// Two rules, one from each button subclause:
    ///
    /// - the name is the replaced value's, spelled as a name or as §7.9.2.2's text string —
    ///   [`crate::view::ViewState::set_field`] encodes what a host sends as the latter, and
    ///   Table 230 spells a button's export values as text strings for the same reason;
    /// - a widget whose `/AP` states no stream under that name is one of the *other* buttons of a
    ///   §12.7.5.2.4 set — "\[t]he parent field's V entry holds a name object corresponding to the
    ///   appearance state of whichever child field is currently in the on state" — so it is off.
    ///   Applied only where the file states a state subdictionary to check against, because a
    ///   widget with no `/AP` at all, or whose `/N` is one stream, has no states for the value to
    ///   miss.
    fn state_of_the_value(&self, document: &Document, annotation: &Dictionary) -> Vec<u8> {
        let named = match self.value.as_ref() {
            Some(Object::Name(name)) => name.as_bytes().to_vec(),
            Some(Object::String(bytes)) => pdf_syntax::text_string(bytes).into_bytes(),
            // §12.7.5.2.4 gives `Off` as the default, and a value a reset or a clear removed is a
            // widget with no value at all.
            _ => return OFF.to_vec(),
        };
        let appearances = document.get_key(annotation, "AP");
        let states = appearances
            .as_dict()
            .map(|appearances| document.get_key(appearances, "N"));
        match states.as_ref() {
            Some(Object::Dictionary(states))
                if states.get_by_name(&Name::new(named.clone())).is_none() =>
            {
                OFF.to_vec()
            }
            // A selection that named a widget has said which button is on (ADR 3311); the
            // first-kid rule below is for a value that names none.
            _ if self.selected == Some(false) => OFF.to_vec(),
            _ if self.selected.is_none()
                && self.an_earlier_button_answers_to(document, annotation, &named) =>
            {
                OFF.to_vec()
            }
            _ => named,
        }
    }

    /// Table 229 bit 26 read the way round that needs code: whether this button must stay **off**
    /// because a button before it in `/Kids` answers to the same state name.
    ///
    /// ISO 32000-2 §12.7.5.2.1 makes this a requirement rather than a courtesy — "\[f]or button
    /// fields, bits 15, 16, 17, and 26 shall indicate the intended behaviour of the button field.
    /// An interactive PDF processor shall follow the intended behaviour" — and Table 229's own
    /// row states both halves:
    ///
    /// > (PDF 1.5) If set, a group of radio buttons within a radio button field that use the same
    /// > value for the on state will turn on and off in unison; that is if one is checked, they are
    /// > all checked. If clear, the buttons are mutually exclusive (the same behaviour as HTML
    /// > radio buttons).
    ///
    /// **The half that needs code is the second, and this tree had it backwards for want of
    /// noticing.** `/V` is a name and a widget is on when its `/AP /N` holds a stream under that
    /// name, so two widgets sharing a name go on together *by construction* — the flag being
    /// **set** was already obeyed, by an implementation that had never read it. What was not obeyed
    /// is §12.7.5.2.3's sentence for the flag being clear:
    ///
    /// > For radio buttons, the same behaviour shall occur only if the `RadiosInUnison` flag is
    /// > set. If it is not set, at most one radio button in a field shall be set at a time.
    ///
    /// **Which one is a documented choice, because the clause states none and the file cannot.**
    /// The value is a name; a producer that gave two buttons the same name has written a document
    /// whose own `/V` cannot distinguish them, and Table 230 is the standard's instrument for a
    /// producer that wants them distinguishable — "the names used to represent the on state in the
    /// AP dictionary of each annotation may use numerical position (starting with 0) … This allows
    /// distinguishing between the annotations even if two or more of them have the same value in
    /// the Opt array". So the choice is the **first** kid that answers to the name, which is the
    /// field's own order and the order Table 230's `/Opt` is indexed by.
    ///
    /// **It binds a state read from the value and not the file's own `/AS`.** The rule is about
    /// what happens when a button is turned *on*, and the caller that turns one on is this program;
    /// a file that states `/AS` on two widgets has said which of its own buttons are on, and
    /// §12.7.5.2.3 gives that entry precedence — overriding it would be inventing a correction to a
    /// document rather than obeying a clause about a reader. [`Field::shown_state`]'s first branch is the
    /// only caller, and `crate::appearance::appearance_state` reaches the drawing path through the
    /// same function, so the description a host reads and the picture the page draws cannot
    /// disagree about which button went on.
    fn an_earlier_button_answers_to(
        &self,
        document: &Document,
        annotation: &Dictionary,
        state: &[u8],
    ) -> bool {
        if self.flags & FLAG_PUSHBUTTON != 0
            || self.flags & FLAG_RADIO == 0
            || self.flags & FLAG_RADIOS_IN_UNISON != 0
            || state == OFF
        {
            return false;
        }
        // §12.7.5.2.4: "[t]he Kids entry in the radio button field's field dictionary holds an
        // array of widget annotations representing the individual buttons in the set." Taken from
        // the nearest ancestor that states one, which is the walk `/Ff` and `/FT` already took; a
        // field whose one widget is merged into it states none, and a set of one has nothing to be
        // exclusive with.
        let found = self.chain().into_iter().find_map(|source| {
            let value = document.get_key(source, "Kids");
            value
                .as_array()
                .is_some()
                .then(|| (value, source.get("Kids").and_then(Object::as_reference)))
        });
        let Some((kids, written_as)) = found else {
            return false;
        };
        let Some(kids) = kids.as_array() else {
            return false;
        };
        // Every widget of a set asks this, and each asking walked the kids before it, so a set of
        // K widgets drawn with a replaced value was K² resolves (review 2496's B10, ADR 5925). The
        // first holder of each state is a fact of the bytes, read once per set: the kids a widget
        // finds are a function of its own dictionary and of its `/Parent`, so a widget that
        // states no `/Kids` of its own shares the answer with every widget naming that parent.
        // Table 226 lets `/Parent` be written in place, and then the set is one `/Kids` array
        // every copy names, so the answer is filed under that array where it is a reference
        // (ADR 8837): the first holders are a function of the array alone. A parent and an array
        // are different objects, so the two keys never meet.
        let parent = annotation
            .get("Kids")
            .is_none_or(|kids| matches!(kids, Object::Null))
            .then(|| annotation.get("Parent").and_then(Object::as_reference))
            .flatten();
        if let Some(set) = parent.or(written_as) {
            let first = document
                .derived::<FirstHolders>()
                .of(set, || first_holders(document, kids));
            return first.get(state).is_some_and(|&at| {
                kids.get(at)
                    .is_some_and(|kid| document.resolve(kid).as_dict() != Some(annotation))
            });
        }
        for kid in kids {
            let resolved = document.resolve(kid);
            let Some(button) = resolved.as_dict() else {
                continue;
            };
            if !holds_state(document, button, state) {
                continue;
            }
            // The first kid holding the name is the one that stays on. Two kids whose whole
            // dictionaries are equal are indistinguishable in every respect the standard names, so
            // comparing them as values rather than as references is not a weaker test than
            // comparing identities — it answers "off" for the second of the pair either way.
            return button != annotation;
        }
        false
    }
}

/// [`Field::an_earlier_button_answers_to`]'s memo: for each radio set, keyed by the field its
/// widgets name as `/Parent` or, where that field is written in place, by its `/Kids` array,
/// where in `/Kids` the first widget holding each appearance state stands. A function of the bytes alone, as `Document::derived` asks (ADR 2448).
#[derive(Debug, Default)]
struct FirstHolders(RwLock<HashMap<pdf_syntax::ObjectId, std::sync::Arc<StateHolders>>>);

/// Where in a set's `/Kids` the first widget holding each appearance state stands, by state name.
type StateHolders = HashMap<Vec<u8>, usize>;

impl FirstHolders {
    /// The set under `parent`'s answer, read by `read` the first time it is asked for. A poisoned
    /// lock is read past: every write is one insert of a value the bytes determine.
    fn of(
        &self,
        parent: pdf_syntax::ObjectId,
        read: impl FnOnce() -> StateHolders,
    ) -> std::sync::Arc<StateHolders> {
        // not a repair: a lock's poisoning, not a value the file states.
        let known = self
            .0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&parent)
            .cloned();
        if let Some(known) = known {
            return known;
        }
        let answer = std::sync::Arc::new(read());
        // not a repair: a lock's poisoning, not a value the file states.
        let mut sets = self.0.write().unwrap_or_else(PoisonError::into_inner);
        std::sync::Arc::clone(sets.entry(parent).or_insert(answer))
    }
}

/// Where in `kids` the first widget holding each appearance state stands: one pass over the set,
/// reading each widget's states as [`holds_state`] does.
fn first_holders(document: &Document, kids: &[Object]) -> StateHolders {
    let mut first = HashMap::new();
    for (at, kid) in kids.iter().enumerate() {
        let resolved = document.resolve(kid);
        let Some(button) = resolved.as_dict() else {
            continue;
        };
        let appearances = document.get_key(button, "AP");
        let Some(appearances) = appearances.as_dict() else {
            continue;
        };
        let normal = document.get_key(appearances, "N");
        let Some(states) = normal.as_dict() else {
            continue;
        };
        for (name, _) in states.iter() {
            first.entry(name.as_bytes().to_vec()).or_insert(at);
        }
    }
    first
}

/// Whether a widget's `/AP /N` states a stream under this appearance state.
///
/// §12.7.5.2.3 makes those keys the states a button has: each state "can have a separate
/// appearance, which shall be defined by an appearance stream in the appearance dictionary of the
/// field's widget annotation".
fn holds_state(document: &Document, widget: &Dictionary, state: &[u8]) -> bool {
    let appearances = document.get_key(widget, "AP");
    let Some(appearances) = appearances.as_dict() else {
        return false;
    };
    let normal = document.get_key(appearances, "N");
    normal
        .as_dict()
        .is_some_and(|states| states.get_by_name(&Name::new(state)).is_some())
}

impl Field {
    /// Whether the **field's** value names an on state, whichever of the four statements about it
    /// is current.
    ///
    /// [`Field::is_on`] is the same question asked of one *widget*, and the two differ exactly
    /// where §12.7.5.2.4's set does: "\[t]he parent field's V entry holds a name object
    /// corresponding to the appearance state of whichever child field is currently in the on
    /// state", so the field is on when any of its buttons is and only the widget's own states say
    /// which. A value a host sent arrives as §7.9.2.2's text string rather than as a name, which
    /// is why both spellings are read — see [`Field::state_of_the_value`].
    pub(crate) fn value_is_on(&self) -> bool {
        match self.value.as_ref() {
            Some(Object::Name(name)) => name.as_bytes() != OFF,
            Some(Object::String(bytes)) => pdf_syntax::text_string(bytes).as_bytes() != OFF,
            // "the default value for this entry is Off" (§12.7.5.2.4).
            _ => false,
        }
    }

    /// Table 231 bit 13, which decides whether §12.7.4.3's layout may wrap.
    pub(crate) fn is_multiline(&self) -> bool {
        self.flags & FLAG_MULTILINE != 0
    }

    /// Table 231 bit 14, which decides whether the value may be shown at all.
    pub(crate) fn is_password(&self) -> bool {
        self.flags & FLAG_PASSWORD != 0
    }

    /// Table 231 bit 24, which decides whether more text is accepted once the field is full.
    pub(crate) fn does_not_scroll(&self) -> bool {
        self.flags & FLAG_DO_NOT_SCROLL != 0
    }

    /// Table 231 bit 25's cell count, where the bit is one the table permits.
    ///
    /// [`Field::text_shape`] is the same question asked for the *layout*, and this is it asked for
    /// a host's control — one reading of the table's condition on bit 25, so that a description
    /// and a drawing cannot disagree about whether a field is a comb.
    pub(crate) fn comb_cells(&self, document: &Document, annotation: &Dictionary) -> Option<u32> {
        match self.text_shape(document, annotation) {
            Shape::Comb(cells) => Some(cells),
            // `text_shape` reads Table 231, which is §12.7.5.3's alone, so it never answers
            // with the list box shape — that one is chosen by field *type* rather than by a
            // flag, in `field_text`. Named rather than swept into a wildcard so that a shape
            // added later has to be thought about here.
            Shape::SingleLine | Shape::Multiline | Shape::ListBox => None,
        }
    }
}

/// The off state, which §12.7.5.2.4 also gives as a toggling button's default value.
///
/// ISO 32000-2 §12.7.5.2.3:
///
/// > The appearance for the off state is optional but, if present, shall be stored in the
/// > appearance dictionary under the name Off .
pub(crate) const OFF: &[u8] = b"Off";

/// Table 166's `/AS`, where the annotation states it as the name the table makes it.
fn stated_state(document: &Document, annotation: &Dictionary) -> Option<Vec<u8>> {
    document
        .get_key(annotation, "AS")
        .as_name()
        .map(|name| name.as_bytes().to_vec())
}

/// Which of Table 170's states an annotation shows, or `None` where nothing names one.
///
/// Table 166's `/AS` names it, except for §12.7.5.2's two toggling kinds of field, whose value
/// does where this reader replaced it or the file states no `/AS` ([`Field::shown_state`]). No
/// other annotation has a value that selects: a text field's is laid out, and a push-button holds
/// none (§12.7.5.2.2).
pub(crate) fn appearance_state(
    document: &Document,
    annotation: &Dictionary,
    value: FieldValue<'_>,
) -> Option<Vec<u8>> {
    let stated = stated_state(document, annotation);
    // Every annotation of a file nothing was done to, answered without reading a field.
    if matches!(value, FieldValue::Stored) && stated.is_some() {
        return stated;
    }
    let field = Field::read(document, annotation, value);
    if !matches!(field.kind, Some(FieldKind::Button { toggling: true })) {
        return stated;
    }
    Some(field.shown_state(document, annotation))
}

impl FieldKind {
    /// Table 226's `/FT`, subdivided by the flags each type's own table defines.
    fn of(name: Option<&[u8]>, flags: i64) -> Option<Self> {
        match name? {
            b"Btn" => Some(Self::Button {
                toggling: flags & FLAG_PUSHBUTTON == 0,
            }),
            b"Tx" => Some(Self::Text),
            b"Ch" => Some(Self::Choice {
                combo: flags & FLAG_COMBO != 0,
            }),
            b"Sig" => Some(Self::Signature),
            // Table 226 lists four types. A fifth names no field this crate knows how to
            // display, and inventing one would be the guess §12.5.6.10 is refused for.
            _ => None,
        }
    }
}

/// What a subtype's routine returns: what it painted, or what it could not read.
type Outcome = Result<Painted, Refusal>;

/// A `/LE` naming something Table 179 does not.
///
/// The ten styles are the whole of the table and the entry is "\[a]n array of two names", so a
/// name outside it is a file asking for a shape this reader has no description of. Reported
/// rather than dropped to `None`, which would draw a line that quietly lost its arrowheads.
///
/// **Named beside a drawn line rather than instead of one** (ADR 0106). `/LE` is optional and
/// defaults to `[/None /None]`; `/L` and `/Vertices` are required. So an annotation stating an
/// ending this module cannot draw has still stated the line, and refusing the whole of it draws
/// nothing where the clause states something.
const UNKNOWN_LINE_ENDING: Refusal =
    Refusal::NotDerivable("its /LE names a line ending style Table 179 does not define");

/// A polyline's `/LE` with no end this routine holds: a `/Path`, whose ends Table 181 does not
/// name — the cell places the endings on "the first and last pairs of coordinates in the Vertices
/// array" — or fewer than two vertices.
const ENDINGS_WITH_NO_END: Refusal = Refusal::NotDerivable(
    "its /LE states line endings and Table 181 places them on the first and last of its \
     /Vertices, which it does not state as two points",
);

/// A `/CL` whose length is neither of the two Table 177 states.
///
/// "An array of four or six numbers": four are a start and an end, six a start, a knee and an
/// end. A length outside those two states neither, and which of its numbers a reader should keep
/// is not something the table answers — so the line is refused and named rather than drawn from
/// a prefix the producer may not have meant.
const CALLOUT_SHAPE: Refusal = Refusal::NotDerivable(
    "its /CL states neither the four numbers of a two-point callout line nor the six of a \
     three-point one",
);

/// A `/CP` naming neither of the two placements Table 178 defines.
///
/// The table lists exactly two and tolerates no third, so a file stating a name outside them has
/// asked for the caption and said nothing about where it goes. Named rather than drawn at the
/// default: `/CP`'s default answers an *absent* entry, and using it for a stated one would put a
/// mark where the file did not ask for it.
const UNKNOWN_CAPTION_PLACEMENT: Refusal =
    Refusal::NotDerivable("its /CP names a caption placement Table 178 does not define");

/// A `/CO` that is present and is not the two numbers Table 178 states.
///
/// [`CALLOUT_SHAPE`]'s reasoning on the entry one subtype over: the table gives each of the two
/// numbers its own meaning, so an array of any other length says which is the horizontal offset
/// no more than a four-number `/CL` says which points are its ends.
const CAPTION_OFFSET_SHAPE: Refusal =
    Refusal::NotDerivable("its /CO states neither of the two numbers Table 178's offset is");

/// A `/Cap` on a line of no length.
///
/// §8.5.3.2 still draws the degenerate line, and `/CO`'s "along the annotation line" and
/// "perpendicular to the annotation line" name axes a line with no direction does not have — so
/// the caption has no frame to be placed in, and this says so beside the mark that was made.
const CAPTION_WITHOUT_A_LINE: Refusal = Refusal::NotDerivable(
    "its /Cap asks for a caption along a line whose two endpoints are the same point",
);

/// The size a caption is set at where its line is long enough to hold one.
///
/// **The one number here that the clause does not state, and it is not invented.** §12.5.6.7
/// says a caption "shall be replicated … in the appearance of the line" and states no size; the
/// standard's only worked example of laying variable text out is §12.7.5.3's, which sets two
/// lines at `/Ti 12 Tf` — the same example [`variable_text::LINE_HEIGHT`] takes its line spacing
/// from. So a caption is 12 points, and less where the line it sits on is too short for that.
const CAPTION_SIZE: f32 = 12.0;

/// The border style names of §12.5.4 Table 168.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    /// `S`, the default: "A solid rectangle surrounding the annotation."
    Solid,
    /// `D`: dashed, by `/D` or by `/Border`'s fourth element.
    Dashed,
    /// `U`: "A single line along the bottom of the annotation rectangle."
    Underline,
    /// `B`: "A simulated embossed rectangle that appears to be raised above the surface of the
    /// page." Table 168 states the illusion and not the marks that produce it, so the relief
    /// inside the line is [`Border::relief`]'s choice (ADR 1061).
    Bevelled,
    /// `I`: "A simulated engraved rectangle that appears to be recessed below the surface of
    /// the page." The same relief with its light and its shade exchanged.
    Inset,
}

/// The lit band of a bevelled or inset border's relief: white, in `DeviceGray`.
///
/// A choice and not a derivation — Table 168 states no colour for either band — recorded in
/// ADR 1061 beside the reason it is a grey rather than a tint of the border's own colour: the
/// illusion is of the page's surface catching the light, and the border's colour is the line.
const RELIEF_LIT: Colour = Colour::Components([1.0; 4], 1);

/// The shaded band of the same relief: mid-grey, for the same reason.
const RELIEF_SHADED: Colour = Colour::Components([0.5; 4], 1);

/// An annotation's border: §12.5.4's width, style and dash, with the colour to stroke it in.
struct Border {
    colour: Colour,
    width: f32,
    dash: Vec<f32>,
    style: Style,
    /// Table 166's `/Border` corner radii, horizontal then vertical.
    radii: [f32; 2],
}

/// The width §12.5.4 gives an annotation's border, whichever entry states it.
///
/// Table 166 settles the precedence — "\[i]f an annotation dictionary includes the BS entry, then
/// the Border entry is ignored" — and §12.5.4 supplies the default the two share. Public to the
/// crate for §12.5.6.19's `/H /O`, which strokes that border and has no colour of its own to
/// read.
///
/// Errata Collection 3 sharpens that sentence to "shall be ignored" (Issue #287, `/State`
/// `Review` `Completed`), which is the precedence this reads either way; the quotation stays as
/// `doc/md/` has it, because the amended words are not in the copy the gate checks (ADR 0252).
pub(crate) fn border_width(document: &Document, annotation: &Dictionary) -> f32 {
    let width = if let Some(style) = document.get_key(annotation, "BS").as_dict() {
        Border::from_style_dictionary(document, style).0
    } else {
        document
            .get_key(annotation, "Border")
            .as_array()
            .and_then(|border| {
                border
                    .get(2)
                    .and_then(|item| document.resolve(item).as_number())
            })
            .map_or(DEFAULT_BORDER_WIDTH, |width| {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a border width is a small number of user space units"
                )]
                let width = width as f32;
                width
            })
    };
    if width.is_finite() {
        width.max(0.0)
    } else {
        0.0
    }
}

impl Border {
    /// Reads a border, taking its colour out of `source` — `/MK` for a widget, the annotation
    /// itself for everything else — and everything else out of the annotation.
    fn read(
        document: &Document,
        annotation: &Dictionary,
        source: &Dictionary,
        key: &'static str,
    ) -> Result<Self, Refusal> {
        Ok(Self::geometry(
            document,
            annotation,
            colour(document, source, key)?,
        ))
    }

    /// §12.5.4's width, style, dash and corner radii, stroked in a colour the caller supplies.
    ///
    /// Split from [`Self::read`] for §12.5.6.6, whose border has a geometry the standard states
    /// in full and a colour no clause states at all — see [`free_text_border`].
    fn geometry(document: &Document, annotation: &Dictionary, colour: Colour) -> Self {
        let entry = document.get_key(annotation, "Border");
        // not a repair: Table 166 defaults an absent `/Border` to `[0 0 1]`, which the empty
        // array's reading below is; one of the wrong shape is logged by `border_is_unusable`.
        let border = entry.as_array().unwrap_or_default();

        // Table 166's NOTE states the precedence — "If an annotation dictionary includes the BS
        // entry, then the Border entry is ignored." — and Errata Collection 3's Issue #287
        // sharpens those words to *shall be ignored*, the same precedence stated as a
        // requirement. §12.5.4 supplies the default width the two of them share.
        //
        // **The corner radii are part of what is ignored.** They are the one thing Table 166's
        // array states that Table 168 has no entry for, which makes reading them beside a `/BS`
        // look like completeness rather than the departure it is: a `/BS` annotation that also
        // carries `/Border [10 10 1]` is one whose border the standard says is square.
        let (width, style, dash, radii) =
            if let Some(style) = document.get_key(annotation, "BS").as_dict() {
                let (width, style, dash) = Self::from_style_dictionary(document, style);
                (width, style, dash, [0.0, 0.0])
            } else {
                if border_is_unusable(document, &entry) {
                    crate::annotation::annotation_entry_unusable(document);
                }
                // not a repair: the defaults of an absent `/Border` (Table 166, `[0 0 1]`); an
                // array of the wrong shape has been logged as `ANNOTATION_ENTRY_UNUSABLE`.
                let width = number(document, border.get(2)).unwrap_or(DEFAULT_BORDER_WIDTH);
                let fourth = border.get(3).map(|item| document.resolve(item));
                let dash = fourth
                    .as_ref()
                    .and_then(Object::as_array)
                    .and_then(|values| numbers(document, values));
                let style = if dash.is_some() {
                    Style::Dashed
                } else {
                    Style::Solid
                };
                // not a repair: as above, the absent array's defaults, the departure logged.
                let radii = [
                    number(document, border.first()).unwrap_or_default(),
                    number(document, border.get(1)).unwrap_or_default(),
                ];
                (width, style, dash.unwrap_or_default(), radii)
            };

        Self {
            colour,
            width: if width.is_finite() {
                width.max(0.0)
            } else {
                0.0
            },
            dash,
            style,
            radii,
        }
    }

    /// Reads Table 168's width, style and dash out of a `/BS` dictionary.
    ///
    /// Table 168 defaults an absent `/W` to 1; one that is not a number is read the same way, and
    /// logged as `ANNOTATION_ENTRY_UNUSABLE`.
    fn from_style_dictionary(document: &Document, style: &Dictionary) -> (f32, Style, Vec<f32>) {
        let stated = document.get_key(style, "W");
        if stated.as_number().is_none() && !stated.is_null() {
            crate::annotation::annotation_entry_unusable(document);
        }
        let width = stated.as_number().map_or(DEFAULT_BORDER_WIDTH, narrow);
        let name = document.get_key(style, "S");
        let kind = match name.as_name().map(Name::as_bytes) {
            Some(b"D") => Style::Dashed,
            Some(b"U") => Style::Underline,
            Some(b"B") => Style::Bevelled,
            Some(b"I") => Style::Inset,
            // Table 168: "An interactive PDF processor shall tolerate other border styles that
            // it does not recognise", which leaves the default.
            _ => Style::Solid,
        };
        let dash = if kind == Style::Dashed {
            let entry = document.get_key(style, "D");
            let stated = entry
                .as_array()
                .and_then(|values| numbers(document, values));
            if stated.is_none() && !entry.is_null() {
                crate::annotation::annotation_entry_unusable(document);
            }
            // not a repair: Table 168's default for an absent `/D` is `[3]`; one that is not an
            // array of numbers has been logged as `ANNOTATION_ENTRY_UNUSABLE` above.
            stated.unwrap_or_else(|| vec![3.0])
        } else {
            Vec::new()
        };
        (width, kind, dash)
    }

    /// Whether this border marks the page at all: Table 168's "If this value is 0, no border
    /// shall be drawn", and Table 166's "if the border width is 0, no border is drawn".
    fn strokes(&self) -> bool {
        self.width > 0.0 && self.colour != Colour::None
    }

    /// Shrinks a rectangle by half the border width.
    ///
    /// §12.5.4: "If present, the border shall be drawn completely inside the annotation
    /// rectangle." A stroke straddles its path, so the path is the rectangle inset by half the
    /// width, and stroking that path lays down exactly the band of width `self.width` measured
    /// inward from each of the four sides.
    ///
    /// The clamp keeps the result from inverting where the width reaches a dimension. It decides
    /// no picture: [`Self::fills`] is true at exactly the widths that reach the clamp, and every
    /// caller asks that first.
    fn inset(&self, rect: [f32; 4]) -> [f32; 4] {
        Self::inset_by(rect, self.width * 0.5)
    }

    /// Shrinks a rectangle by a distance on every side, stopping at its centre lines.
    ///
    /// The clamp keeps the result from inverting where the distance reaches a dimension; a
    /// cloud's cusps on a shape too small for its scallops sit on the shape's middle, and the
    /// scallops still bulge out to the shape's edge.
    fn inset_by(rect: [f32; 4], distance: f32) -> [f32; 4] {
        let inset_x = distance.min((rect[2] - rect[0]) * 0.5);
        let inset_y = distance.min((rect[3] - rect[1]) * 0.5);
        [
            rect[0] + inset_x,
            rect[1] + inset_y,
            rect[2] - inset_x,
            rect[3] - inset_y,
        ]
    }

    /// Whether a border this wide leaves none of the rectangle uncovered.
    ///
    /// §12.5.4 puts the border "completely inside the annotation rectangle" and Table 168 calls
    /// `/W` "\[t]he border width in points", so a border of width *w* is the part of the rectangle
    /// within *w* of its boundary. The bands from opposite sides meet as soon as *w* reaches
    /// either dimension, and what is left is the rectangle itself — there is no frame, and no
    /// stroke of any path draws one.
    ///
    /// **A stroke of the inset path cannot state that region, which is what this exists for.**
    /// Below the threshold [`Self::inset`] is exact; at it the inset path degenerates in one axis,
    /// and the stroke of a rectangle with a zero-length pair of sides loses whatever those two
    /// sides would have covered. `bug1552113.pdf` is the witness the corpus already held: a
    /// `/Border [0 0 112]` on a 150 × 20 `/Rect`, which drew as a 38 × 20 block in the middle of
    /// the rectangle, and a width past *both* dimensions drew nothing at all. The clamp's region
    /// fills the rectangle; the stroke does not (ADR 0674).
    fn fills(&self, rect: [f32; 4]) -> bool {
        self.width >= rect[2] - rect[0] || self.width >= rect[3] - rect[1]
    }

    /// Paints this border around a rectangle, in whichever of the two shapes its width asks for.
    ///
    /// The `q`/`Q` is not decoration: the fill colour a covering border sets would otherwise
    /// outlive the border, and so would the line width and dash [`Self::apply`] writes.
    fn draw(&self, stream: &mut Stream, rect: [f32; 4]) {
        stream.text.push_str("q\n");
        // Table 168's `U` is "[a] single line along the bottom of the annotation rectangle" and
        // spans the rectangle's full width with butt caps, so its stroke covers the whole
        // rectangle by itself once the width reaches the height. Only the four styles that
        // enclose the rectangle need the fill.
        if self.style == Style::Underline || !self.fills(rect) {
            self.apply(stream);
            self.outline(stream, rect);
            stream.paint(false, true);
            self.relief(stream, rect);
        } else {
            stream.set_colour(self.colour, false);
            stream.rounded_rectangle(rect, self.radii);
            stream.paint(true, false);
        }
        stream.text.push_str("Q\n");
    }

    /// Appends the path this border's style asks for around a rectangle.
    fn outline(&self, stream: &mut Stream, rect: [f32; 4]) {
        if self.style == Style::Underline {
            // Table 168: "A single line along the bottom of the annotation rectangle", and
            // §12.5.4's sentence binds this style as much as the rectangular ones: "If present,
            // the border shall be drawn completely inside the annotation rectangle."
            //
            // **The line is not centred on that edge**: a stroke is centred on its path, and half
            // the line would fall below `/Rect`, where [`Constructed::bounded`]'s clip cuts it off,
            // leaving an underline half the width the document asked for. The path is the bottom
            // edge raised by half the width, the same arithmetic [`Self::inset`] does for the other
            // four styles, and the butt caps a constructed appearance never changes keep the line's
            // ends on the rectangle's own sides.
            let bottom = self.inset(rect)[1];
            stream.move_to([rect[0], bottom]);
            stream.line_to([rect[2], bottom]);
        } else {
            stream.rounded_rectangle(self.inset(rect), self.radii);
        }
    }

    /// The relief inside a bevelled or inset border: the part of Table 168's "simulated
    /// embossed rectangle" the table does not state, drawn as ADR 1061 chooses it.
    ///
    /// The line itself is [`Self::outline`]'s, stroked in the border's colour like any other
    /// style; what makes it "appear to be raised above the surface of the page" is two bands
    /// inside it, one lit and one in shade, meeting at the corners on the diagonal. Every number
    /// here is a choice and none is the standard's: the light falls from the upper left, so a
    /// raised rectangle is lit along its top and left and shaded along its bottom and right, and
    /// a recessed one the other way round; the two bands are [`RELIEF_LIT`] and [`RELIEF_SHADED`];
    /// and each band is as wide as the line, the one width the dictionary states, because a
    /// relief narrower than its line vanishes at the common width of one point. It sits inside
    /// the line rather than under it because §12.5.4 puts the whole border "completely inside
    /// the annotation rectangle" and the line is already at the rectangle's edge.
    ///
    /// Reached only through [`Self::draw`], and so only by the subtypes whose `/BS` is a
    /// *border* — §12.5.6.5's link, §12.5.6.19's widget and §12.5.6.6's free text. §12.5.4 gives
    /// "line, square, circle, and ink annotations" a `/BS` that supplies "the width and dash
    /// pattern" alone, so on those four there is no style and nothing to raise; see
    /// [`square_or_circle`].
    fn relief(&self, stream: &mut Stream, rect: [f32; 4]) {
        let (top_left, bottom_right) = match self.style {
            Style::Bevelled => (RELIEF_LIT, RELIEF_SHADED),
            Style::Inset => (RELIEF_SHADED, RELIEF_LIT),
            Style::Solid | Style::Dashed | Style::Underline => return,
        };
        // The line's inner edge is the relief's outer one, and [`Self::inset_by`]'s clamp keeps
        // the inner edge on the rectangle's centre lines where the relief would otherwise cross
        // them, so the two polygons stay polygons on a rectangle too small for their bands.
        let [x0, y0, x1, y1] = Self::inset_by(rect, self.width);
        let [u0, v0, u1, v1] = Self::inset_by(rect, self.width * 2.0);
        stream.set_colour(top_left, false);
        stream.move_to([x0, y0]);
        stream.line_to([x0, y1]);
        stream.line_to([x1, y1]);
        stream.line_to([u1, v1]);
        stream.line_to([u0, v1]);
        stream.line_to([u0, v0]);
        stream.close();
        stream.paint(true, false);
        stream.set_colour(bottom_right, false);
        stream.move_to([x1, y1]);
        stream.line_to([x1, y0]);
        stream.line_to([x0, y0]);
        stream.line_to([u0, v0]);
        stream.line_to([u1, v0]);
        stream.line_to([u1, v1]);
        stream.close();
        stream.paint(true, false);
    }

    /// How far into the rectangle this border reaches: its width, or twice it under a relief.
    ///
    /// §12.5.4 puts the border "completely inside the annotation rectangle", so what a caller
    /// laying out text or an icon has left is the rectangle inset by this. A bevelled or inset
    /// border's relief is part of the border, and text laid out over it would be struck through
    /// by its own frame.
    fn thickness(&self) -> f32 {
        match self.style {
            Style::Bevelled | Style::Inset => self.width * 2.0,
            Style::Solid | Style::Dashed | Style::Underline => self.width,
        }
    }

    /// Writes the colour, width and dash this border needs into the stream.
    fn apply(&self, stream: &mut Stream) {
        stream.set_colour(self.colour, true);
        stream.set_stroke(self.width, &self.dash);
    }
}

/// A content stream under construction, in the annotation's own default user space.
///
/// Every number is written through [`Stream::real`], `pdf_syntax::write`'s §7.3.3 formatter.
/// [`number`] refuses anything but a finite value read from the document, and the arithmetic
/// after it can still overflow `f32` — a `/Rect` edge at `f32::MAX` less one at `-f32::MAX` — so
/// the first value with no decimal form is held in [`Stream::refused`] and the appearance is not
/// drawn rather than written with `inf` in it (ADR 3686).
struct Stream {
    text: String,
    /// The first operand §7.3.3 could not write, which makes the stream one not to draw.
    refused: Option<pdf_syntax::write::NonFinite>,
    /// Table 224's `/DR`, set by whichever routine laid text out.
    ///
    /// Read from the document only where a `/DA` string is, rather than for every
    /// construction: reaching the catalog and resolving `/AcroForm` per annotation cost 0.8%
    /// of the interpretation pass on a specification page full of link borders, none of which
    /// names a resource. Measured by callgrind on `examples/callgrind_interpret`.
    resources: Option<Dictionary>,
    /// Table 192's `/I` or Table 306's `/Poster`, under the name [`Self::form`] gave it.
    ///
    /// Held apart from [`Self::resources`] rather than written into it, because the two are
    /// filled in at opposite ends of a widget's construction: the icon is drawn before the
    /// caption so that §12.5.6.19's code 6 puts the caption *over* it, and the caption is what
    /// replaces the resource dictionary wholesale with `/DR`'s. Merging at the end is what keeps
    /// the drawing order from deciding which resource survives.
    icon: Option<(Name, Object)>,
}

impl Stream {
    fn new() -> Self {
        Self {
            text: String::new(),
            refused: None,
            resources: None,
            icon: None,
        }
    }

    /// One operand in §7.3.3's syntax, or `0` with the refusal kept where it has none.
    fn real(&mut self, value: f32) -> String {
        // not a repair: a number this program computed; the refusal is kept, and the stream it
        // would have gone into is not drawn.
        pdf_syntax::write::real_number_f32(value).unwrap_or_else(|refused| {
            self.refused.get_or_insert(refused);
            "0".to_owned()
        })
    }

    /// Several operands, each through [`Self::real`], separated by spaces.
    fn reals(&mut self, values: &[f32]) -> String {
        let written: Vec<String> = values.iter().map(|value| self.real(*value)).collect();
        written.join(" ")
    }

    /// The resource dictionary this stream needs, with any icon added to its `/XObject`.
    fn finish(mut self, document: &Document) -> Dictionary {
        // not a repair: the resources of a stream this program is building, not a value the file
        // states.
        let mut resources = self.resources.take().unwrap_or_default();
        let Some((name, reference)) = self.icon else {
            return resources;
        };
        let mut forms = resource_category(document, &resources, "XObject");
        forms.insert(name, reference);
        resources.insert(Name::new(b"XObject".to_vec()), Object::Dictionary(forms));
        resources
    }

    /// Draws a form `XObject` under `placement`: `q a b c d e f cm /Name Do Q`.
    ///
    /// The name is chosen against `/DR`'s own `/XObject` names, because §12.7.4.3 makes those the
    /// constructed appearance's resources and a collision would draw the document's form instead
    /// of the icon.
    fn form(&mut self, document: &Document, reference: Object, placement: Transform) {
        let taken = resource_category(document, &default_resources(document), "XObject");
        let mut name = Name::new(b"Icon".to_vec());
        for suffix in 0..=u8::MAX {
            if taken.get_by_name(&name).is_none() {
                break;
            }
            name = Name::new(format!("Icon{suffix}").into_bytes());
        }
        let operands = self.reals(&[
            placement.a,
            placement.b,
            placement.c,
            placement.d,
            placement.e,
            placement.f,
        ]);
        let _ = writeln!(
            self.text,
            "q {operands} cm /{} Do Q",
            // §7.3.5's escaping, the same one `variable_text` writes a `Tf` operand with. Today
            // this name is `Icon` or `Icon<n>` and needs none of it, and the `unwrap_or` it
            // replaces was the shape rather than the bug: a name that failed to be text used to
            // become `/Icon`, which is a *different* resource from the one inserted below.
            name.escaped()
        );
        self.icon = Some((name, reference));
    }

    /// Sets the non-stroking or stroking colour, in the space the component count names.
    fn set_colour(&mut self, colour: Colour, stroking: bool) {
        let Colour::Components(values, count) = colour else {
            return;
        };
        let operator = match (count, stroking) {
            (1, false) => "g",
            (1, true) => "G",
            (3, false) => "rg",
            (3, true) => "RG",
            (_, false) => "k",
            (_, true) => "K",
        };
        // not a repair: `count` is the colour's own component count, at most the array's four.
        let operands = self.reals(values.get(..count).unwrap_or(&values));
        let _ = writeln!(self.text, "{operands} {operator}");
    }

    /// Sets the line width (§8.4.3.2) and, where the style asks for one, the dash pattern.
    fn set_stroke(&mut self, width: f32, dash: &[f32]) {
        let width = self.real(width);
        let _ = writeln!(self.text, "{width} w");
        if !dash.is_empty() {
            let dash = self.reals(dash);
            // §12.5.4: "The dash phase shall not be specified and shall be assumed to be 0."
            let _ = writeln!(self.text, "[{dash}] 0 d");
        }
    }

    /// Selects §11.3.5's `Multiply` blend mode, through an `/ExtGState` resource of its own.
    ///
    /// The only place a constructed appearance needs one; see [`text_markup`] for the
    /// argument that a highlight has to be one.
    fn multiply(&mut self) {
        let mut blend = Dictionary::new();
        blend.insert(
            Name::new(b"BM".to_vec()),
            Object::Name(Name::new(b"Multiply".to_vec())),
        );
        let mut states = Dictionary::new();
        states.insert(Name::new(b"Mul".to_vec()), Object::Dictionary(blend));
        // not a repair: the resources of a stream this program is building, not a value the file
        // states.
        let mut resources = self.resources.take().unwrap_or_default();
        resources.insert(Name::new(b"ExtGState".to_vec()), Object::Dictionary(states));
        self.resources = Some(resources);
        let _ = writeln!(self.text, "/Mul gs");
    }

    /// Opens a rotated space for Table 192's `/R`: `q a b c d e f cm`.
    fn rotate(&mut self, matrix: [f32; 4], offset: [f32; 2]) {
        let [a, b, c, d] = matrix;
        let operands = self.reals(&[a, b, c, d, offset[0], offset[1]]);
        let _ = writeln!(self.text, "q {operands} cm");
    }

    fn move_to(&mut self, point: [f32; 2]) {
        let operands = self.reals(&point);
        let _ = writeln!(self.text, "{operands} m");
    }

    fn line_to(&mut self, point: [f32; 2]) {
        let operands = self.reals(&point);
        let _ = writeln!(self.text, "{operands} l");
    }

    fn curve_to(&mut self, first: [f32; 2], second: [f32; 2], end: [f32; 2]) {
        let operands = self.reals(&[first[0], first[1], second[0], second[1], end[0], end[1]]);
        let _ = writeln!(self.text, "{operands} c");
    }

    fn close(&mut self) {
        let _ = writeln!(self.text, "h");
    }

    /// Paints §12.5.4's cloudy border, as the closed path [`crate::cloud`] built.
    ///
    /// Under §8.4.3.4's round join, and in a `q`/`Q` of its own so that nothing after it — a
    /// polyline's line endings — inherits it. Two scallops meet at a cusp by reversing direction,
    /// which is the one angle the default miter join cannot draw: §8.4.3.5 makes the miter length
    /// grow without bound as the angle closes, and the limit that stops it turns each cusp into a
    /// bevel or a spike depending on how exactly the two arcs' tangents happen to align. A round
    /// join is a semicircle of the line's own half-width at every cusp, whatever the angle.
    fn cloud(&mut self, cloud: &crate::cloud::Cloud, fill: bool, stroke: bool) {
        self.text.push_str("q 1 j\n");
        self.move_to(cloud.start);
        for curve in &cloud.curves {
            self.curve_to(curve.first, curve.second, curve.end);
        }
        self.close();
        self.paint(fill, stroke);
        self.text.push_str("Q\n");
    }

    /// Paints the current path: filled, stroked, or both, with Table 59's operators.
    fn paint(&mut self, fill: bool, stroke: bool) {
        let operator = match (fill, stroke) {
            (true, true) => "B",
            (true, false) => "f",
            (false, true) => "S",
            (false, false) => "n",
        };
        let _ = writeln!(self.text, "{operator}");
    }

    /// A rectangle, as `re` states one: a corner, then a width and a height.
    fn rectangle(&mut self, box_: [f32; 4]) {
        let operands = self.reals(&[box_[0], box_[1], box_[2] - box_[0], box_[3] - box_[1]]);
        let _ = writeln!(self.text, "{operands} re");
    }

    /// A rectangle with the corner radii Table 166's `/Border` gives it.
    ///
    /// Table 166: the border "shall be drawn as a rounded rectangle. The array consists of
    /// three numbers defining the horizontal corner radius, vertical corner radius, and border
    /// width ... If the corner radii are 0, the border has square (not rounded) corners".
    fn rounded_rectangle(&mut self, box_: [f32; 4], radii: [f32; 2]) {
        let (half_width, half_height) = ((box_[2] - box_[0]) * 0.5, (box_[3] - box_[1]) * 0.5);
        // not a repair: a corner radius is bounded by half the extent of the box it rounds, which
        // is geometry this program computed; a radius of 0 or less is Table 166's square corner.
        let radius = [
            radii[0].clamp(0.0, half_width.max(0.0)),
            radii[1].clamp(0.0, half_height.max(0.0)),
        ];
        if radius[0] <= 0.0 || radius[1] <= 0.0 {
            self.rectangle(box_);
            return;
        }

        let (left, bottom, right, top) = (box_[0], box_[1], box_[2], box_[3]);
        let (grip_x, grip_y) = (radius[0] * (1.0 - ARC), radius[1] * (1.0 - ARC));
        self.move_to([left + radius[0], bottom]);
        self.line_to([right - radius[0], bottom]);
        self.curve_to(
            [right - grip_x, bottom],
            [right, bottom + grip_y],
            [right, bottom + radius[1]],
        );
        self.line_to([right, top - radius[1]]);
        self.curve_to(
            [right, top - grip_y],
            [right - grip_x, top],
            [right - radius[0], top],
        );
        self.line_to([left + radius[0], top]);
        self.curve_to(
            [left + grip_x, top],
            [left, top - grip_y],
            [left, top - radius[1]],
        );
        self.line_to([left, bottom + radius[1]]);
        self.curve_to(
            [left, bottom + grip_y],
            [left + grip_x, bottom],
            [left + radius[0], bottom],
        );
        self.close();
    }

    /// A circle of a radius, centred on a point — [`Self::ellipse`] with one number instead of
    /// four, for Table 179's `Circle` ending, whose size is a length rather than a box.
    fn circle(&mut self, centre: [f32; 2], radius: f32) {
        self.ellipse([
            centre[0] - radius,
            centre[1] - radius,
            centre[0] + radius,
            centre[1] + radius,
        ]);
    }

    /// An ellipse inscribed in a box, as four Bézier arcs (§12.5.6.8, and [`ARC`]).
    fn ellipse(&mut self, box_: [f32; 4]) {
        let (left, bottom, right, top) = (box_[0], box_[1], box_[2], box_[3]);
        let (middle_x, middle_y) = (f32::midpoint(left, right), f32::midpoint(bottom, top));
        let (grip_x, grip_y) = ((right - left) * 0.5 * ARC, (top - bottom) * 0.5 * ARC);

        self.move_to([left, middle_y]);
        self.curve_to(
            [left, middle_y + grip_y],
            [middle_x - grip_x, top],
            [middle_x, top],
        );
        self.curve_to(
            [middle_x + grip_x, top],
            [right, middle_y + grip_y],
            [right, middle_y],
        );
        self.curve_to(
            [right, middle_y - grip_y],
            [middle_x + grip_x, bottom],
            [middle_x, bottom],
        );
        self.curve_to(
            [middle_x - grip_x, bottom],
            [left, middle_y - grip_y],
            [left, middle_y],
        );
        self.close();
    }
}

/// Appends a run of points as one subpath, closed or open.
fn polyline(stream: &mut Stream, vertices: &[[f32; 2]], closed: bool) {
    let Some((first, rest)) = vertices.split_first() else {
        return;
    };
    stream.move_to(*first);
    for point in rest {
        stream.line_to(*point);
    }
    if closed {
        stream.close();
    }
}

/// One operator of §12.5.6.9's `/Path`: a move, a line, or a curve to a point.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Segment {
    /// The first array, "of length 2 and specifies the operand of a moveto operator".
    Move([f32; 2]),
    /// A later array of length 2, "the operands of lineto operators".
    Line([f32; 2]),
    /// An array of length 6, "the operands for curveto operators".
    Curve(crate::cloud::Curve),
}

/// Reads §12.5.6.9's and §12.5.6.13's PDF 2.0 `/Path`, if the annotation has one.
///
/// Table 181: "An array of n arrays, each supplying the operands for a path building operator
/// (m, l or c). ... The first array shall be of length 2 and specifies the operand of a moveto
/// operator ... Subsequent arrays of length 2 specify the operands of lineto operators. Arrays
/// of length 6 specify the operands for curveto operators." A `/Path` supersedes §12.5.6.9's
/// `/Vertices`, which Table 181 says "shall be ignored" where it is present — and §12.5.6.13's
/// `/InkList` likewise, by Errata Collection 3's Issue #444 to Table 185 (see [`ink`]).
///
/// `None` where there is no `/Path`; a refusal where there is one and it does not begin with a
/// move or holds an array of some other length.
fn path_segments(
    document: &Document,
    annotation: &Dictionary,
) -> Result<Option<Vec<Segment>>, Refusal> {
    let entry = document.get_key(annotation, "Path");
    let Some(arrays) = entry.as_array() else {
        return Ok(None);
    };
    let mut segments = Vec::new();
    for array in arrays {
        let resolved = document.resolve(array);
        let Some(values) = resolved.as_array() else {
            continue;
        };
        let coordinates = pairs(document, values);
        match (segments.is_empty(), coordinates.as_slice()) {
            (true, [start]) => segments.push(Segment::Move(*start)),
            (false, [next]) => segments.push(Segment::Line(*next)),
            (false, [first, second, end]) => segments.push(Segment::Curve(crate::cloud::Curve {
                first: *first,
                second: *second,
                end: *end,
            })),
            _ => return Err(Refusal::Missing("/Path")),
        }
    }
    Ok((!segments.is_empty()).then_some(segments))
}

/// Writes a `/Path`'s segments as the operators Table 181 names.
fn write_path(stream: &mut Stream, segments: &[Segment]) {
    for segment in segments {
        match *segment {
            Segment::Move(point) => stream.move_to(point),
            Segment::Line(point) => stream.line_to(point),
            Segment::Curve(curve) => stream.curve_to(curve.first, curve.second, curve.end),
        }
    }
}

/// A `/Path` as the closed outline a cloud is built on: each line one straight edge, each curve
/// one flattened edge, and the last point joined back to the first where the file left it open.
fn path_outline(segments: &[Segment]) -> Vec<crate::cloud::Edge> {
    let mut edges = Vec::new();
    let mut at = None;
    let mut start = None;
    for segment in segments {
        match (*segment, at) {
            (Segment::Move(point), _) => {
                at = Some(point);
                start = start.or(Some(point));
            }
            (Segment::Line(point), Some(from)) => {
                edges.push(vec![from, point]);
                at = Some(point);
            }
            (Segment::Curve(curve), Some(from)) => {
                edges.push(crate::cloud::flattened(from, curve));
                at = Some(curve.end);
            }
            (Segment::Line(_) | Segment::Curve(_), None) => {}
        }
    }
    if let (Some(first), Some(last)) = (start, at)
        && (first[0] - last[0]).hypot(first[1] - last[1]) > f32::EPSILON
    {
        edges.push(vec![last, first]);
    }
    edges
}

/// Builds §12.5.6.9's and §12.5.6.13's PDF 2.0 `/Path` into the stream, if the annotation has
/// one; see [`path_segments`].
fn path(
    document: &Document,
    annotation: &Dictionary,
    stream: &mut Stream,
) -> Result<bool, Refusal> {
    let Some(segments) = path_segments(document, annotation)? else {
        return Ok(false);
    };
    write_path(stream, &segments);
    Ok(true)
}

/// Reads the annotation's `/Rect`, normalised, or refuses.
fn rectangle(document: &Document, annotation: &Dictionary) -> Result<[f32; 4], Refusal> {
    crate::annotation::rectangle(document, annotation, "Rect").ok_or(Refusal::Missing("/Rect"))
}

/// Reads an entry as a list of points, refusing an empty one.
pub(crate) fn points(
    document: &Document,
    dict: &Dictionary,
    key: &'static str,
) -> Option<Vec<[f32; 2]>> {
    let entry = document.get_key(dict, key);
    let vertices = pairs(document, entry.as_array()?);
    (!vertices.is_empty()).then_some(vertices)
}

/// Turns alternating x and y numbers into points, stopping at the first unreadable one.
///
/// Tables 181, 182 and 185 state each of these arrays as numbers, two to a point. An entry
/// that is no number ends the reading there, since every number after it would pair with the
/// wrong partner, and an odd trailing number has no partner at all: either is logged as
/// `ANNOTATION_ENTRY_UNUSABLE`, so that what is drawn short of the file's statement is said.
fn pairs(document: &Document, values: &[Object]) -> Vec<[f32; 2]> {
    let numbers: Vec<f32> = values
        .iter()
        .map_while(|value| number(document, Some(value)))
        .collect();
    if numbers.len() < values.len() || !numbers.len().is_multiple_of(2) {
        crate::annotation::annotation_entry_unusable(document);
    }
    numbers
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| [pair[0], pair[1]])
        .collect()
}

/// Applies §12.5.6.8 Table 180's `/RD`: the differences between `/Rect` and the shape in it.
///
/// > The four numbers shall correspond to the differences in default user space between the
/// > left, top, right, and bottom coordinates of Rect and those of the square or circle,
/// > respectively.
///
/// The order is left, *top*, right, bottom, which is not the order a rectangle's own four
/// numbers come in. A `/RD` whose insets exceed the rectangle is ignored rather than allowed to
/// invert it, which is the clause's own constraint: "The sum of the top and bottom differences
/// shall be less than the height of Rect".
fn differences(document: &Document, annotation: &Dictionary, rect: [f32; 4]) -> [f32; 4] {
    let entry = document.get_key(annotation, "RD");
    let Some(values) = entry.as_array() else {
        // An absent `/RD` is the rectangle itself; one of another type is logged as
        // `ANNOTATION_ENTRY_UNUSABLE`.
        if !entry.is_null() {
            crate::annotation::annotation_entry_unusable(document);
        }
        return rect;
    };
    let read = |index: usize| {
        let usable = number(document, values.get(index)).filter(|value| *value >= 0.0);
        if usable.is_none() {
            // A missing, non-numeric or negative difference is read as 0 and logged as
            // `ANNOTATION_ENTRY_UNUSABLE`.
            crate::annotation::annotation_entry_unusable(document);
        }
        usable.unwrap_or_default()
    };
    let (left, top, right, bottom) = (read(0), read(1), read(2), read(3));
    if left + right >= rect[2] - rect[0] || top + bottom >= rect[3] - rect[1] {
        // Insets the clause forbids, ignored whole: `ANNOTATION_ENTRY_UNUSABLE`.
        crate::annotation::annotation_entry_unusable(document);
        return rect;
    }
    [
        rect[0] + left,
        rect[1] + bottom,
        rect[2] - right,
        rect[3] - top,
    ]
}

/// The scallop radius §12.5.4's cloudy border asks for, where the annotation's `/BE` asks for one.
///
/// Table 169: `/S` `C` is the effect and `/I` its intensity, "valid only if the value of S is C"
/// and defaulting to 0 — so an intensity beside `/S` `S` is not read, and a cloud with no stated
/// intensity is the smallest one. What a radius *is* for an intensity is [`crate::cloud::radius`]'s
/// choice, not this table's; `width` is the line's, which that choice never goes below.
fn cloudy(document: &Document, annotation: &Dictionary, width: f32) -> Option<f32> {
    let entry = document.get_key(annotation, "BE");
    let effect = entry.as_dict()?;
    if document.get_key(effect, "S").as_name().map(Name::as_bytes) != Some(b"C") {
        return None;
    }
    // Table 169's "in the range 0 to 2": a number outside it is held to the nearer end, and one
    // of another type read as the default, each logged.
    let stated = document.get_key(effect, "I");
    let number = stated.as_number();
    if !stated.is_null() && number.is_none_or(|value| !(0.0..=2.0).contains(&value)) {
        document.record_repair(
            &crate::repair::ANNOTATION_ENTRY_UNUSABLE,
            pdf_syntax::Site::WholeFile,
        );
    }
    let intensity = number.map_or(0.0, narrow);
    Some(crate::cloud::radius(intensity, width))
}

/// Table 178's and Table 181's `/LE`: the two endings, and [`UNKNOWN_LINE_ENDING`] where either
/// slot names no style of Table 179's.
///
/// **The slot is left without an ending and the line keeps its place** (ADR 0106): `/LE` is
/// optional and the line it decorates is required, so a name this reader has no description of
/// is reported beside the drawn line rather than instead of it — the reading §12.5.6.6's callout
/// takes of the same entry.
fn line_endings(document: &Document, annotation: &Dictionary) -> ([Ending; 2], Option<Refusal>) {
    let entry = document.get_key(annotation, "LE");
    let Some(values) = entry.as_array() else {
        return ([Ending::None; 2], None);
    };
    let mut endings = [Ending::None; 2];
    let mut owed = None;
    for (slot, value) in endings.iter_mut().zip(values) {
        // "An array of two names": an entry that is not a name states no style, and the table's
        // default answers an *absent* array rather than a malformed one.
        match document
            .resolve(value)
            .as_name()
            .and_then(|name| Ending::read(name.as_bytes()))
        {
            Some(ending) => *slot = ending,
            None => owed = Some(UNKNOWN_LINE_ENDING),
        }
    }
    (endings, owed)
}

/// Reads one of Table 166's colour arrays.
fn colour(document: &Document, dict: &Dictionary, key: &'static str) -> Result<Colour, Refusal> {
    let entry = document.get_key(dict, key);
    // Table 166's colour arrays are of numbers "in the range 0.0 to 1.0". An absent array is no
    // colour; one of another type or holding another value is read as none, and a component
    // outside the range as the nearer end, each logged as `ANNOTATION_ENTRY_UNUSABLE`.
    let Some(values) = entry.as_array() else {
        if !entry.is_null() {
            crate::annotation::annotation_entry_unusable(document);
        }
        return Ok(Colour::None);
    };
    let Some(read) = numbers(document, values) else {
        crate::annotation::annotation_entry_unusable(document);
        return Ok(Colour::None);
    };
    let mut components = [0.0; 4];
    match read.len() {
        0 => Ok(Colour::None),
        count @ (1 | 3 | 4) => {
            if read.iter().any(|value| !(0.0..=1.0).contains(value)) {
                crate::annotation::annotation_entry_unusable(document);
            }
            // The component outside 0.0 to 1.0 was logged as `ANNOTATION_ENTRY_UNUSABLE` above.
            for (slot, value) in components.iter_mut().zip(&read) {
                *slot = value.clamp(0.0, 1.0);
            }
            Ok(Colour::Components(components, count))
        }
        count => Err(Refusal::ColourComponents(key, count)),
    }
}

/// Reads an array of numbers, refusing the whole array if any entry is not a finite number.
pub(crate) fn numbers(document: &Document, values: &[Object]) -> Option<Vec<f32>> {
    values
        .iter()
        .map(|value| number(document, Some(value)))
        .collect()
}

/// An optional number whose table default is 0 (Table 177's `/LL`, `/LLE` and `/LLO`).
///
/// An entry present and not a finite number is read as 0 and logged as
/// `ANNOTATION_ENTRY_UNUSABLE`.
fn number_or_zero(document: &Document, dict: &Dictionary, key: &str) -> f32 {
    let stated = entry_number(document, dict, key);
    if stated.is_none() && !document.get_key(dict, key).is_null() {
        crate::annotation::annotation_entry_unusable(document);
    }
    stated.unwrap_or(0.0)
}

/// Resolves one dictionary entry to a finite `f32`.
fn entry_number(document: &Document, dict: &Dictionary, key: &str) -> Option<f32> {
    let narrowed = narrow(document.get_key(dict, key).as_number()?);
    narrowed.is_finite().then_some(narrowed)
}

/// Resolves one array entry to a finite `f32`.
fn number(document: &Document, value: Option<&Object>) -> Option<f32> {
    let narrowed = narrow(document.resolve(value?).as_number()?);
    narrowed.is_finite().then_some(narrowed)
}

fn narrow(value: f64) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a coordinate outside f32's range cannot place anything on a page, and \
                  `number` refuses the infinity the cast produces"
    )]
    {
        value as f32
    }
}

/// Whether a `/Border` the file states departs from Table 166's shape: an array of three numbers,
/// the horizontal and vertical corner radii and the width, and optionally a fourth, a dash array
/// of numbers. An absent entry is the table's default and no departure.
fn border_is_unusable(document: &Document, entry: &Object) -> bool {
    if entry.is_null() {
        return false;
    }
    let Some(items) = entry.as_array() else {
        return true;
    };
    let numbers_first = items
        .iter()
        .take(3)
        .all(|item| document.resolve(item).as_number().is_some());
    let dash_fits = items.get(3).is_none_or(|item| {
        document
            .resolve(item)
            .as_array()
            .is_some_and(|values| numbers(document, values).is_some())
    });
    !(matches!(items.len(), 3 | 4) && numbers_first && dash_fits)
}

/// The dictionary entry `key` of `dict`, or an empty one where it is absent: every entry read
/// this way is optional, and an absent one states nothing. One of another type is read the same
/// way, and logged as `class`.
fn dictionary_entry(
    document: &Document,
    dict: &Dictionary,
    key: &str,
    class: &'static pdf_syntax::RepairClass,
) -> Dictionary {
    let entry = document.get_key(dict, key);
    if let Some(found) = entry.as_dict() {
        return found.clone();
    }
    if !entry.is_null() {
        document.record_repair(class, pdf_syntax::Site::WholeFile);
    }
    Dictionary::new()
}

#[cfg(test)]
mod opacity_tests {
    use pdf_syntax::{Document, Limits, Object, ObjectId};

    use super::{SubsetNames, for_annotation_in};

    /// The written stream of a Square whose dictionary is `entries`, its resources and content.
    fn written(entries: &str) -> (pdf_syntax::Dictionary, Vec<u8>) {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
            format!(
                "<< /Type /Annot /Subtype /Square /Rect [0 0 100 100] /IC [1 0 0] /C [0 0 1] \
                 {entries} >>"
            ),
        ];
        let mut bytes = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(bytes.len());
            bytes.extend_from_slice(
                format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
            );
        }
        let xref = bytes.len();
        bytes.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
        for offset in offsets {
            bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        bytes.extend_from_slice(
            format!("trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
        );
        let document = Document::open_with_limits(bytes, Limits::DEFAULT).expect("it opens");
        let annotation = document
            .get(ObjectId::new(3, 0))
            .as_dict()
            .cloned()
            .expect("object 3 is the annotation");
        let built = for_annotation_in(&document, &annotation, &mut SubsetNames::default())
            .expect("a square is constructed");
        let Object::Stream(stream) = built.stream else {
            panic!("the construction is a stream");
        };
        let resources = stream
            .dict
            .get("Resources")
            .and_then(Object::as_dict)
            .cloned()
            .expect("the form states its resources");
        (resources, stream.data.to_vec())
    }

    /// The `/CA` and `/ca` the written stream's graphics state states, where it has one.
    fn stated(resources: &pdf_syntax::Dictionary) -> Option<(f64, f64)> {
        let state = resources
            .get("ExtGState")?
            .as_dict()?
            .get("AnnotationOpacity")?
            .as_dict()?
            .clone();
        Some((state.get("CA")?.as_number()?, state.get("ca")?.as_number()?))
    }

    /// ISO 32000-2 Table 166: `/CA` "shall not be used if the annotation has an appearance stream;
    /// in that case, the appearance stream shall specify any transparency", and an absent `/ca`
    /// takes `/CA`'s value. The stream written for a file selects that opacity before its first
    /// mark (`doc/adr/5648`).
    #[test]
    fn a_written_appearance_carries_the_annotations_opacity() {
        let (resources, content) = written("/CA 0.5");
        assert_eq!(stated(&resources), Some((0.5, 0.5)));
        assert!(content.starts_with(b"/AnnotationOpacity gs\n"));

        let (resources, _) = written("/CA 0.5 /ca 0.25");
        assert_eq!(stated(&resources), Some((0.5, 0.25)));

        // Opaque, stated or by default: nothing is written.
        for entries in ["/CA 1", ""] {
            let (resources, content) = written(entries);
            assert_eq!(stated(&resources), None);
            assert!(!content.starts_with(b"/AnnotationOpacity"));
        }
    }
}

#[cfg(test)]
mod text_icon_tests {
    use pdf_syntax::{Document, Limits, Object, ObjectId};

    use super::{SubsetNames, Written, for_annotation_in};

    /// The written appearance of a `Text` annotation stating `rect` and no `/AP`.
    fn written(rect: &str) -> Written {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
            format!("<< /Type /Annot /Subtype /Text /Name /Note /Rect [{rect}] /C [1 1 0] >>"),
        ];
        let mut bytes = b"%PDF-1.7\n".to_vec();
        for (index, object) in objects.iter().enumerate() {
            bytes.extend_from_slice(
                format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
            );
        }
        bytes.extend_from_slice(b"trailer\n<< /Size 4 /Root 1 0 R >>\n%%EOF\n");
        let document = Document::open_with_limits(bytes, Limits::DEFAULT).expect("it opens");
        let annotation = document
            .get(ObjectId::new(3, 0))
            .as_dict()
            .cloned()
            .expect("object 3 is the annotation");
        for_annotation_in(&document, &annotation, &mut SubsetNames::default())
            .expect("a text note is constructed")
    }

    /// Whether building the appearance of a highlight stating `quads` logs
    /// `ANNOTATION_ENTRY_UNUSABLE`.
    fn quad_points_logged(quads: &str) -> bool {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
            format!(
                "<< /Type /Annot /Subtype /Highlight /Rect [0 0 100 100] /C [1 1 0] \
                 /QuadPoints [{quads}] >>"
            ),
        ];
        let mut bytes = b"%PDF-1.7\n".to_vec();
        for (index, object) in objects.iter().enumerate() {
            bytes.extend_from_slice(
                format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
            );
        }
        bytes.extend_from_slice(b"trailer\n<< /Size 4 /Root 1 0 R >>\n%%EOF\n");
        let document = Document::open_with_limits(bytes, Limits::DEFAULT).expect("it opens");
        let annotation = document
            .get(ObjectId::new(3, 0))
            .as_dict()
            .cloned()
            .expect("object 3 is the annotation");
        for_annotation_in(&document, &annotation, &mut SubsetNames::default())
            .expect("a highlight with one whole quadrilateral is constructed");
        document
            .repairs()
            .iter()
            .any(|repair| repair.class.name == crate::repair::ANNOTATION_ENTRY_UNUSABLE.name)
    }

    /// Table 182 states `/QuadPoints` as eight numbers for each quadrilateral: an entry that is
    /// no number, or a count that leaves a quadrilateral short, is a departure the drawing cannot
    /// show, so it is logged rather than drawn as though the file had stated less. Sixteen
    /// numbers are the control.
    #[test]
    fn a_quadpoints_array_with_a_bad_entry_is_reported() {
        let quad = "10 20 50 20 10 10 50 10";
        assert!(!quad_points_logged(&format!("{quad} {quad}")));
        assert!(quad_points_logged(&format!("{quad} /x {quad}")));
        assert!(quad_points_logged(&format!("{quad} 1 2")));
        assert!(quad_points_logged(&format!("{quad} 1")));
    }

    /// Every point the content's path operators reach: `m`, `l` and `c`'s operands, and `re`'s
    /// two corners.
    fn points(content: &[u8]) -> Vec<[f32; 2]> {
        let mut operands: Vec<f32> = Vec::new();
        let mut found = Vec::new();
        for token in content
            .split(u8::is_ascii_whitespace)
            .filter(|t| !t.is_empty())
        {
            let token = std::str::from_utf8(token).expect("the content is ASCII");
            if let Ok(number) = token.parse::<f32>() {
                operands.push(number);
                continue;
            }
            match (token, operands.as_slice()) {
                ("m" | "l", &[x, y]) => found.push([x, y]),
                ("c", &[x1, y1, x2, y2, x3, y3]) => found.extend([[x1, y1], [x2, y2], [x3, y3]]),
                ("re", &[x, y, w, h]) => found.extend([[x, y], [x + w, y + h]]),
                _ => {}
            }
            operands.clear();
        }
        found
    }

    /// ISO 32000-2 §12.5.6.4 attaches a text annotation to a point and gives its icon a fixed size,
    /// so a written appearance draws the icon on the twenty-unit square `annotation::anchored_icon`
    /// hangs from `/Rect`'s upper-left corner — the square this viewer draws it on — while the
    /// form's `/BBox` stays `/Rect`, which makes §12.5.5's map the identity (ADR 7773).
    #[test]
    fn a_written_text_icon_sits_where_the_viewer_draws_it() {
        let built = written("100 100 300 140");
        assert!(built.drawn);
        assert_eq!(built.owed, None);
        let Object::Stream(stream) = built.stream else {
            panic!("the construction is a stream");
        };
        let bbox: Vec<f64> = stream
            .dict
            .get("BBox")
            .and_then(Object::as_array)
            .expect("the form states a box")
            .iter()
            .filter_map(Object::as_number)
            .collect();
        assert_eq!(bbox, [100.0, 100.0, 300.0, 140.0]);

        let square = crate::annotation::anchored_icon(b"Text", [100.0, 100.0, 300.0, 140.0])
            .expect("a text note has a square");
        assert_eq!(square, [100.0, 120.0, 120.0, 140.0]);
        let reached = points(&stream.data);
        assert!(!reached.is_empty(), "the icon is drawn");
        let tolerance = 1e-3;
        for [x, y] in reached {
            assert!(
                x >= square[0] - tolerance
                    && x <= square[2] + tolerance
                    && y >= square[1] - tolerance
                    && y <= square[3] + tolerance,
                "({x}, {y}) lies outside the square the viewer draws the icon on"
            );
        }
    }

    /// Over a `/Rect` with no area §12.5.5 shows no written appearance, where this viewer draws
    /// the icon on its square: the stream says it is a partial rendering rather than passing as
    /// the viewer's drawing.
    #[test]
    fn a_written_text_icon_over_a_rect_of_no_area_is_owed() {
        let built = written("50 50 50 50");
        assert!(built.drawn);
        assert!(
            built
                .owed
                .as_deref()
                .is_some_and(|owed| owed.contains("§12.5.6.4")),
            "{:?}",
            built.owed
        );
    }
}

#[cfg(test)]
mod markup_tests {
    use pdf_syntax::{Document, Limits, Object, ObjectId};

    use super::{Quad, SubsetNames, for_annotation_in};

    /// ISO 32000-2 §12.5.6.10, Table 182: "\[t]he text shall be oriented with respect to the edge
    /// connecting points ( x 1 , y 1 ) and ( x 2 , y 2 )". A quadrilateral turned a quarter, its
    /// text running up the page, reads the same whether its vertices come in the counterclockwise
    /// order the table states or in the clockwise one: the text runs from
    /// (x1, y1) to (x2, y2) in both, and only which of the two long edges is the bottom differs
    /// (ADR 2818).
    #[test]
    fn a_turned_quadrilateral_reads_the_same_in_either_order() {
        let counterclockwise = Quad::read(&[[0.0, 0.0], [0.0, 10.0], [-4.0, 10.0], [-4.0, 0.0]])
            .expect("the text direction has length");
        assert_eq!(counterclockwise.bottom, [[0.0, 0.0], [0.0, 10.0]]);
        assert_eq!(counterclockwise.top, [[-4.0, 0.0], [-4.0, 10.0]]);
        assert_eq!(counterclockwise.at(0.5, 1.0), [-4.0, 5.0]);

        let clockwise = Quad::read(&[[-4.0, 0.0], [-4.0, 10.0], [0.0, 0.0], [0.0, 10.0]])
            .expect("the text direction has length");
        assert_eq!(clockwise.bottom, [[0.0, 0.0], [0.0, 10.0]]);
        assert_eq!(clockwise.top, [[-4.0, 0.0], [-4.0, 10.0]]);
    }

    /// A slanted quadrilateral's text runs along (x1, y1)-(x2, y2), at whatever angle it is.
    #[test]
    fn a_slanted_quadrilateral_keeps_its_stated_edge_as_the_text_s() {
        let quad = Quad::read(&[[0.0, 0.0], [8.0, 6.0], [5.0, 10.0], [-3.0, 4.0]])
            .expect("the text direction has length");
        assert_eq!(quad.bottom, [[0.0, 0.0], [8.0, 6.0]]);
        assert_eq!(quad.top, [[-3.0, 4.0], [5.0, 10.0]]);
    }

    /// The stream a file receives for a highlight: §12.5.5's form `XObject` with `/Rect` as its
    /// `/BBox`, so that the clause's algorithm maps it onto the rectangle as the identity, and the
    /// outline of Table 182's quadrilateral in it.
    #[test]
    fn a_highlight_s_written_stream_holds_its_quadrilateral() {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "<< /Type /Annot /Subtype /Highlight /Rect [10 10 90 40] /C [1 1 0] \
             /QuadPoints [20 20 80 20 80 30 20 30] >>",
        ];
        let mut bytes = b"%PDF-1.7\n".to_vec();
        for (index, object) in objects.iter().enumerate() {
            bytes.extend_from_slice(
                format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
            );
        }
        bytes.extend_from_slice(b"trailer\n<< /Size 4 /Root 1 0 R >>\n%%EOF\n");
        let document = Document::open_with_limits(bytes, Limits::DEFAULT).expect("it opens");
        let annotation = document
            .get(ObjectId::new(3, 0))
            .as_dict()
            .cloned()
            .expect("object 3 is the annotation");
        let written = for_annotation_in(&document, &annotation, &mut SubsetNames::default())
            .expect("a highlight is constructed");
        assert!(written.drawn && written.owed.is_none());
        let stream = match &written.stream {
            Object::Stream(stream) => Some(stream),
            _ => None,
        }
        .expect("a highlight's appearance is a form XObject");
        let bbox = stream.dict.get("BBox").and_then(Object::as_array);
        assert_eq!(
            bbox.map(|values| values
                .iter()
                .filter_map(Object::as_number)
                .collect::<Vec<_>>()),
            Some(vec![10.0, 10.0, 90.0, 40.0]),
            "the /BBox is the /Rect"
        );
        let content = String::from_utf8_lossy(&stream.data);
        for corner in ["20 20 m", "80 20 l", "80 30 l", "20 30 l"] {
            assert!(content.contains(corner), "{corner} in {content}");
        }
    }
}

#[cfg(test)]
mod whole_value_tests {
    use std::fmt::Write as _;

    use pdf_syntax::{Document, Limits, ObjectId};

    use super::{SubsetNames, Written, for_annotation_in};

    /// The written appearance of a text field with the value `value`, its `/DA` naming a Helvetica of
    /// `WinAnsiEncoding`, laid out for a writer that names its fonts by `names`.
    fn written(value: &str, mut names: SubsetNames) -> Written {
        let mut hex = String::new();
        for unit in value.encode_utf16() {
            let _ = write!(hex, "{unit:04X}");
        }
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] /DR << /Font << /F1 4 0 R >> >> >> >>"
                .to_owned(),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
            format!(
                "<< /Type /Annot /Subtype /Widget /FT /Tx /T (T) /Rect [10 10 190 40] \
                 /DA (/F1 12 Tf 0 g) /V <FEFF{hex}> >>"
            ),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
                .to_owned(),
        ];
        let mut bytes = b"%PDF-1.7\n".to_vec();
        for (index, object) in objects.iter().enumerate() {
            bytes.extend_from_slice(
                format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
            );
        }
        bytes.extend_from_slice(b"trailer\n<< /Size 5 /Root 1 0 R >>\n%%EOF\n");
        let document = Document::open_with_limits(bytes, Limits::DEFAULT).expect("it opens");
        let annotation = document
            .get(ObjectId::new(3, 0))
            .as_dict()
            .cloned()
            .expect("object 3 is the annotation");
        for_annotation_in(&document, &annotation, &mut names).expect("a field is constructed")
    }

    /// ISO 32000-2 §12.7.4.3 sets a value in the font its `/DA` names and says nothing of a letter that
    /// font has no code for. A writer that may not hold part of a value has it set in another face, and is
    /// told which font was set aside (ADR 11156); any other is told what was left out. A value the font has
    /// the codes for is set in it either way. The letter is one the compiled-in sans has a glyph of and
    /// `WinAnsiEncoding` no code.
    #[test]
    fn a_value_is_set_whole_in_another_face_only_for_a_writer_that_asks() {
        let polish = "Za\u{142}\u{105}cznik";
        let whole = written(polish, SubsetNames::default().setting_whole());
        assert_eq!(
            whole.stood_in.as_ref().map(pdf_syntax::Name::as_bytes),
            Some(&b"F1"[..]),
            "{:?}",
            whole.owed
        );
        let owed = whole.owed.expect("the face is this program's choice");
        assert!(owed.contains("another face is chosen for it"), "{owed}");

        let partial = written(polish, SubsetNames::default());
        assert_eq!(partial.stood_in, None);
        let owed = partial.owed.expect("two letters are left out");
        assert!(owed.contains("states no code"), "{owed}");

        for names in [
            SubsetNames::default(),
            SubsetNames::default().setting_whole(),
        ] {
            let own = written("Beilage", names);
            assert_eq!(own.owed, None);
            assert_eq!(own.stood_in, None);
        }
    }
}
