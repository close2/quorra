//! The annotations and attachments family of the preparations: what the rows of
//! `decision/annotations_and_attachments` need worked out from the document before they can be
//! answered.
//!
//! An annotation's appearance written or restated, a forbidden or hidden annotation's removal,
//! a widget's appearance states, an embedded file's outcome and the XFA resource kept beside a
//! form are one family because each is an edit to what a page's `/Annots` or the document's name
//! tree holds, and each reads the same annotation and field dictionaries. The family's headings
//! are section 6 of `doc/pdfa-blocking-issues.md`.

use super::super::ArchivePlan;
use super::super::decision::{Because, Loss};
use super::super::fonts::LgcPack;
use super::super::in_place::OnScreen;
use super::super::preserve::Composed;
use super::super::signatures::Site;
use super::super::sites;
use super::{
    ATTACHMENT_REQUIREMENTS, ForbiddenAnnotations, Fresh, NO_SPARE_OBJECT, NOT_A_PACKET,
    NOT_ASKED_FOR, PACKET_REQUIREMENTS, RemovedAnnotation, Spare,
};
use pdf_archive::Target;
use pdf_model::appearance::{ReserveFaces, SubsetNames};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_transform::json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Why an annotation's appearance could not be constructed.
const APPEARANCE_NOT_DERIVABLE: &str = "this document holds an annotation with no appearance \
     dictionary whose own subtype clause states no artwork for it — a stamp's legend, a caret, an \
     unapplied redaction, a printer's mark, a trap network, a movie's poster, a watermark, 3D or \
     rich media artwork, or an annotation stating no Subtype or no readable Rect at all. \
     ISO 32000-2 Table 166 requires the dictionary and the subtype clause is what would say what \
     goes in it, so constructing one here would be putting a mark on the page the document never \
     described";

/// Why a form field's appearance could not be constructed, whose artwork §12.7.4.3 states.
const VALUE_NOT_LAID_OUT: &str = "this document holds a form field with no appearance dictionary whose \
     value this program cannot draw whole: the font its default appearance (DA) names cannot be \
     used, or one of the value's characters is drawn neither by the document's font, nor by a face of \
     this machine, nor by the Latin-Greek-Cyrillic pack where the conversion was given one. An \
     archive with part of a value would say something the field does not";

/// Why a partly derivable appearance is not written either.
const APPEARANCE_INCOMPLETE: &str = "this document holds an annotation whose appearance this \
     program can construct only in part — a border style stating no highlight colour, a caption \
     whose room the entry does not give, a field value that would not lay out. A partial \
     rendering written into an archive is not the appearance the clauses state, and a conforming \
     reader would then have nothing else to draw from, so it is refused rather than frozen";

/// Why a check box's or a radio button's widget is not given a constructed appearance.
///
/// A push button's is (`doc/adr/2751`): §12.7.5.2.2 gives it no value, so the one state its
/// subdictionary holds names nothing the field says.
const BUTTON_APPEARANCE_STATES: &str = "this document holds a widget of a check box or radio \
     button field with no appearance dictionary, and §12.7.5.2.3 makes such a widget's N entry a \
     subdictionary of one appearance per state, each state's name being a value of the field. \
     Which states the button has, and what each looks like, is what an absent appearance \
     dictionary does not say, and naming them would be inventing the control's own vocabulary";

/// Why an annotation the page states inline is not given one.
const APPEARANCE_ON_A_DIRECT_ANNOTATION: &str = "this document writes an annotation directly into \
     a page's Annots array rather than as an object of its own, and this verb rewrites objects — \
     so there is nowhere to put the appearance stream the annotation would name";

/// How far up a form field's `/Parent` chain the inheritable `/FT` is looked for.
///
/// `pdf_syntax::Limits::DEFAULT`'s `max_depth`, which is the depth the parser admitted the
/// tree at: a `/Parent` chain longer than that is one no field in the document was read through.
const MAX_FIELD_DEPTH: usize = 256;

/// The appearances a conversion is in a position to construct.
///
/// ISO 19005-2 section 6.3.3 and ISO 19005-4 section 6.3.3 require an appearance dictionary of
/// every annotation but three subtypes and the degenerate rectangle, and
/// `doc/pdf-a-conversion-limits.md` section 4.4 records why constructing one is not invention:
/// §12.5.5 and §12.7.4.3 make the appearance the standard's own construction out of entries the
/// annotation already states. `doc/questions/A21` allows it on one condition, which is
/// [`Self::constructed`].
#[derive(Debug)]
pub(crate) struct Appearances {
    /// The `/AP` `/N` object each annotation is to name, in the *source's* numbering.
    pub(crate) at: BTreeMap<ObjectId, ObjectId>,
    /// The form `XObject`s this conversion adds.
    pub(crate) written: Vec<(ObjectId, Object)>,
    /// The push buttons among [`Self::at`], whose constructed stream is written as the one entry
    /// of a subdictionary under `sites::PUSH_BUTTON_STATE`, with the `/AS` that
    /// selects it.
    ///
    /// ISO 19005-2 section 6.3.3 and ISO 19005-4 section 6.3.3 make a button widget's `/N` a
    /// subdictionary, `TechNote 0010`'s A012 a push button's included; §12.7.5.2.2 gives a push
    /// button no value, so the state's name is the one `doc/adr/2319` already writes for a push
    /// button's single stream, and it decides nothing a reader draws (`doc/adr/2751`).
    pub(crate) push_buttons: BTreeSet<ObjectId>,
    /// The check boxes and radio buttons among [`Self::at`], each with the states its `/N`
    /// subdictionary names: the one its `/AS` selects and `Off`, each the stream drawing nothing
    /// (ADR 3340).
    pub(crate) blank_toggles: BTreeMap<ObjectId, Vec<Vec<u8>>>,
    /// The `/Rect` of each annotation whose own does not hold the marks it states
    /// ([`pdf_model::appearance::Written::rect`], ADR 11696).
    pub(crate) rects: BTreeMap<ObjectId, [f32; 4]>,
    /// Every appearance written, for the report.
    pub(crate) constructed: Vec<WrittenAppearance>,
    /// How many places the requirement failed at that section 6.3.1's removal takes off the page.
    ///
    /// **Not a gap and not a construction: a place that will not exist.** ISO 19005-2 section
    /// 6.3.3 and ISO 19005-4 section 6.3.3 ask an appearance dictionary of the annotations a
    /// *conforming file* holds, and section 6.3.1 forbids some subtypes outright — so an
    /// annotation the removal takes out of its page's `/Annots` is one the output does not hold
    /// and the appearance requirement has no place on. Counting them is what lets
    /// `super::super::decision::answer_of` tell a document whose every failing place goes with the
    /// removal from one that failed nowhere this preparation could see.
    pub(crate) removed: usize,
}

/// One appearance this conversion constructed, as the report names it.
///
/// `doc/questions/A21`'s condition in one sentence: *report every appearance written, so the
/// difference between the producer's file and ours is visible in the report rather than only in
/// the bytes.* A count would not do it — which annotation on which page now draws this program's
/// marks is the thing a user has to be able to check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenAppearance {
    /// The zero-based page the annotation is on.
    pub page: usize,
    /// Its `/Subtype`, or `an annotation stating no subtype` where it states none.
    pub subtype: String,
    /// The `/DA` font name the interactive form dictionary's `/DR` does not define, where the
    /// appearance is set in ADR 0112's stand-in for it under the loss `stand-in-face`
    /// (`doc/adr/2858`), as the name's bytes with §7.3.5's `#` escapes.
    pub stood_in: Option<String>,
    /// The states of a check box's or radio button's widget written with no mark of the state, as
    /// the window draws a toggle that states no appearance and no caption, under the loss
    /// `field-appearances` (ADR 3340): each draws the widget's border and background, or nothing
    /// where it states neither. Empty for every other appearance.
    pub blank_states: Vec<String>,
    /// Why the window drew nothing for the annotation, where its appearance is written drawing
    /// nothing under the loss `undrawn-annotation` (ADR 11579): the construction's own sentence.
    pub undrawn: Option<String>,
}

impl WrittenAppearance {
    /// `missing`'s appearance as its construction drew it, with nothing left out.
    fn of(missing: pdf_archive::MissingAppearance) -> Self {
        Self {
            page: missing.page,
            subtype: missing
                .subtype
                .unwrap_or_else(|| "an annotation stating no subtype".to_owned()),
            stood_in: None,
            blank_states: Vec::new(),
            undrawn: None,
        }
    }

    /// One constructed appearance as JSON.
    pub(crate) fn to_json(&self) -> Value {
        Value::Object(vec![
            ("page".to_owned(), Value::count(self.page)),
            ("subtype".to_owned(), Value::text(self.subtype.clone())),
            (
                "stood_in".to_owned(),
                self.stood_in.clone().map_or(Value::Null, Value::text),
            ),
            (
                "blank_states".to_owned(),
                Value::Array(self.blank_states.iter().cloned().map(Value::text).collect()),
            ),
            (
                "undrawn".to_owned(),
                self.undrawn.clone().map_or(Value::Null, Value::text),
            ),
        ])
    }
}

/// Which appearances that draw no mark an appearance row's answer accepts.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct BlankGranted {
    /// A toggle's states written with no mark of the state ([`crate::Loss::FieldAppearances`]).
    pub(crate) toggles: bool,
    /// An annotation nothing says a mark for ([`crate::Loss::UndrawnAnnotation`]).
    pub(crate) undrawn: bool,
}

/// Constructs the appearance stream every annotation the requirement named would be given.
///
/// **Nothing is judged here either.** `pdf_archive::annotations_without_an_appearance` is the same
/// reading the two requirement rows are, and `pdf_model::appearance` is the construction the
/// viewer already draws from the annotation's own entries. What this decides is whether the
/// construction may be *written down*, and it refuses four cases rather than writing something
/// weaker than the clauses state.
///
/// **`forbidden` narrows the population to the annotations the output will still hold**, which is
/// what the clause asks about: ISO 19005-2 section 6.3.3 and ISO 19005-4 section 6.3.3 bind the
/// annotations of a conforming *file*, and section 6.3.1's removal takes some of the source's out
/// of it. Constructing an appearance for one of those would be drawing a picture for an
/// annotation this conversion is about to delete — and refusing the document because no such
/// picture can be drawn, which is what happened until ADR 1105, refuses it over a place the
/// output does not have. `None` where the removal was not prepared at all, which is every
/// document whose section 6.3.1 row did not fail (ADR 1099).
pub(super) fn prepare_appearances(
    document: &Document,
    target: Target,
    forbidden: Option<&ForbiddenAnnotations>,
    granted: BlankGranted,
    (spare, names): (&mut Spare, &mut SubsetNames),
) -> Result<Appearances, Because> {
    let mut at = BTreeMap::new();
    let mut written = Vec::new();
    let mut constructed = Vec::new();
    let mut push_buttons = BTreeSet::new();
    let mut blank_toggles = BTreeMap::new();
    let mut rects = BTreeMap::new();
    let mut removed = 0_usize;
    for missing in pdf_archive::annotations_without_an_appearance(document, target) {
        let annotation = missing
            .at
            .ok_or(Because::NotBuiltYet(APPEARANCE_ON_A_DIRECT_ANNOTATION))?;
        if forbidden.is_some_and(|forbidden| forbidden.at.contains(&annotation)) {
            removed = removed.saturating_add(1);
            continue;
        }
        let dict = document
            .get(annotation)
            .as_dict()
            .cloned()
            .ok_or(Because::TheFence(APPEARANCE_NOT_DERIVABLE))?;
        // Every button that passes this is a push button, the one kind whose state names no value,
        // or a toggle the window draws no state of, which is written as the window draws it: its
        // border and background, or nothing (ADR 3340, ADR 9849).
        let button = button_widget(document, &dict);
        if button && !sites::push_button(document, &dict) {
            // Only where the loss it is was granted: otherwise the widget is the flag's to keep,
            // named among the fields no appearance was built for (`doc/adr/1257`).
            let states = blank_states(document, &dict)
                .filter(|_| granted.toggles)
                .ok_or(Because::NotBuiltYet(BUTTON_APPEARANCE_STATES))?;
            let stream = spare
                .take(document)
                .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
            at.insert(annotation, stream);
            let form = match pdf_model::appearance::for_annotation_in(document, &dict, names) {
                // The border and background Table 192's BC and BG give the widget: the window draws
                // them in every state alike, since no caption tells one state from another here.
                Some(built) if built.drawn => {
                    streams_numbered(document, spare, &mut written, built.stream)?
                }
                _ => nothing_drawn(document, &dict),
            };
            written.push((stream, form));
            constructed.push(WrittenAppearance {
                blank_states: states
                    .iter()
                    .map(|state| Name::new(state.clone()).escaped())
                    .collect(),
                ..WrittenAppearance::of(missing)
            });
            blank_toggles.insert(annotation, states);
            continue;
        }
        let built = pdf_model::appearance::for_annotation_in(document, &dict, names)
            .ok_or(Because::TheFence(APPEARANCE_NOT_DERIVABLE))?;
        // Two refusals rather than one, because they are two facts and only one of them is about
        // this program: a construction that put marks on the page and owes an entry beside them is
        // partial, and one that put none is a subtype whose clause states no artwork anywhere.
        // The sentence a person reads is the difference, and the second is ADR 0816's fence.
        // ADR 0112's stand-in, where it is the whole of what is owed, is the one shortfall written
        // all the same: the stream is the one this viewer draws, and the decision makes it the
        // loss `stand-in-face`, which the caller authorises or is asked (`doc/adr/2858`).
        let stood_in = built.stood_in.as_ref().map(Name::escaped);
        // What the window draws nothing for is kept drawing nothing, where that is accepted: the
        // annotation's own entries say why no mark can be made for it (ADR 11579). A field's value
        // is not among them, because a value nobody sees is one the archive would not show either.
        if granted.undrawn
            && !built.drawn
            && let Some(owed) = &built.owed
            && missing.subtype.as_deref() != Some("Widget")
        {
            let stream = spare
                .take(document)
                .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
            at.insert(annotation, stream);
            written.push((stream, nothing_drawn(document, &dict)));
            constructed.push(WrittenAppearance {
                undrawn: Some(owed.clone()),
                ..WrittenAppearance::of(missing)
            });
            continue;
        }
        if built.owed.is_some() && stood_in.is_none() {
            return Err(Because::TheFence(if built.drawn {
                APPEARANCE_INCOMPLETE
            } else if missing.subtype.as_deref() == Some("Widget") {
                VALUE_NOT_LAID_OUT
            } else {
                APPEARANCE_NOT_DERIVABLE
            }));
        }
        let stream = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        at.insert(annotation, stream);
        if button {
            push_buttons.insert(annotation);
        }
        if let Some(rect) = built.rect {
            rects.insert(annotation, rect);
        }
        let form = streams_numbered(document, spare, &mut written, built.stream)?;
        written.push((stream, form));
        constructed.push(WrittenAppearance {
            stood_in,
            ..WrittenAppearance::of(missing)
        });
    }
    Ok(Appearances {
        at,
        written,
        push_buttons,
        blank_toggles,
        rects,
        constructed,
        removed,
    })
}

/// The widget appearances Table 224's flag asks a processor to build, and the fields it could not.
///
/// ISO 19005-2 section 6.4.1 and ISO 19005-4 section 6.4.1 require `/NeedAppearances` to be
/// absent or false, and §12.7.3's Table 224 states the condition under which a writer may say so:
///
/// > A PDF writer shall include this key, with a value of true , if it has not provided appearance
/// > streams for all visible widget annotations present in the document.
///
/// So clearing the flag is a claim about the file, and the claim is true exactly where every
/// visible widget has a normal appearance. [`Self::at`] is what this conversion writes to make it
/// true; [`Self::unconstructed`] is every field where it could not, and a site with anything in it
/// stays refused rather than clearing a flag the file would then be lying with.
#[derive(Debug, Default)]
pub(crate) struct FieldAppearances {
    /// The `/AP` `/N` object each widget is to name, in the *source's* numbering.
    pub(crate) at: BTreeMap<ObjectId, ObjectId>,
    /// The form `XObject`s this conversion adds.
    pub(crate) written: Vec<(ObjectId, Object)>,
    /// Every appearance written, for the report, on the same footing as [`Appearances`]'.
    pub(crate) constructed: Vec<WrittenAppearance>,
    /// The fields whose widget this conversion could not give an appearance, by name.
    ///
    /// Named by *field* rather than by widget for [`pdf_model::view::Written::unconstructed`]'s
    /// reason: §12.7.4.1 lets one field spread over two widgets, and what a person looks for in a
    /// form is the field's name. The sentence the site is refused with says where to read them.
    pub(crate) unconstructed: Vec<String>,
}

/// Constructs the appearance of every visible widget the flag has a reader construct one for.
///
/// **Two populations, and both are the flag's own.** Table 224 asks a writer for streams for the
/// *visible* widgets, so §12.5.3's Table 167 decides which those are — a widget whose `Hidden` or
/// `NoView` bit is set is one no reader draws, and giving it marks would be this converter
/// deciding it should be seen. Of those, one whose `/AP` states no `/N` has none provided. And one
/// that states an `/N` for a text or choice field is laid out again from the field's value: the
/// flag is the writer's statement that its streams may not match the values, §12.7.4.3 gives the
/// layout for exactly those two types, and the window sets the stored value aside under it. Which
/// widgets those are, and what of the stored stream stays, is
/// [`pdf_model::appearance::for_widget_in`]'s answer, the one a merge writes too, so the archive
/// shows what the window showed (`doc/adr/9773`). Every other stored appearance is what a reader
/// draws under the flag, and keeps its producer's bytes.
///
/// `already` is the population the section 6.3.3 rewrite writes for, passed in so that a widget
/// with no appearance dictionary at all is written once rather than by two rewrites racing for
/// the same key.
///
/// **A button field's widget is never constructed for.** §12.7.5.2.3 and §12.7.5.2.4 make a check
/// box's and a radio button's states "defined by an appearance stream in the appearance dictionary
/// of the field's widget annotation", which its `/V` selects among — so one stream written into
/// `/N` would replace a set of states with a picture, and nothing in a file that states none says
/// what the states look like. Such a widget is named in [`FieldAppearances::unconstructed`] and
/// the site keeps its refusal, which is `doc/adr/1257`.
pub(super) fn prepare_field_appearances(
    document: &Document,
    target: Target,
    already: Option<&Appearances>,
    (spare, subset_names): (&mut Spare, &mut SubsetNames),
) -> Result<FieldAppearances, Because> {
    let mut found = FieldAppearances::default();
    lay_out_stored_values(document, target, &mut found, spare, subset_names)?;
    for widget in pdf_archive::visible_widgets(document, target) {
        let annotation = widget
            .at
            .ok_or(Because::NotBuiltYet(APPEARANCE_ON_A_DIRECT_ANNOTATION))?;
        if already.is_some_and(|written| written.at.contains_key(&annotation)) {
            continue;
        }
        let name = || field_named(document, annotation);
        let Some(dict) = document.get(annotation).as_dict().cloned() else {
            found.unconstructed.push(name());
            continue;
        };
        if button_widget(document, &dict) {
            found.unconstructed.push(name());
            continue;
        }
        let built = pdf_model::appearance::for_annotation_in(document, &dict, subset_names);
        let Some(built) = built.filter(|built| built.owed.is_none()) else {
            found.unconstructed.push(name());
            continue;
        };
        let stream = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        found.at.insert(annotation, stream);
        let form = streams_numbered(document, spare, &mut found.written, built.stream)?;
        found.written.push((stream, form));
        found.constructed.push(WrittenAppearance {
            page: widget.page,
            subtype: "Widget".to_owned(),
            // A field's widget is written only where nothing is owed, so no stand-in reaches it.
            stood_in: None,
            blank_states: Vec::new(),
            undrawn: None,
        });
    }
    found.unconstructed.sort_unstable();
    found.unconstructed.dedup();
    Ok(found)
}

/// The visible widgets that state a normal appearance, each whose value the flag has a reader lay
/// out again written with that layout ([`prepare_field_appearances`]' second population).
fn lay_out_stored_values(
    document: &Document,
    target: Target,
    found: &mut FieldAppearances,
    spare: &mut Spare,
    subset_names: &mut SubsetNames,
) -> Result<(), Because> {
    let examination = pdf_archive::Examination::new(document, target);
    for annotation in examination.annotations() {
        let Some((widget, stored)) = stored_as_drawn(document, &annotation.dict) else {
            continue;
        };
        let built = pdf_model::appearance::for_widget_in(document, &widget, subset_names);
        if built
            .as_ref()
            .is_some_and(|built| built.owed.is_none() && built.stream == stored)
        {
            continue;
        }
        let at = annotation
            .id
            .ok_or(Because::NotBuiltYet(APPEARANCE_ON_A_DIRECT_ANNOTATION))?;
        let Some(built) = built.filter(|built| built.owed.is_none()) else {
            found.unconstructed.push(field_named(document, at));
            continue;
        };
        // A widget two pages list is one object, and is given one appearance.
        if found.at.contains_key(&at) {
            continue;
        }
        let stream = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        found.at.insert(at, stream);
        let laid = super::value_saves::kept(document, &stored, built.stream);
        let form = streams_numbered(document, spare, &mut found.written, laid)?;
        found.written.push((stream, form));
        found.constructed.push(WrittenAppearance {
            page: annotation.page,
            subtype: "Widget".to_owned(),
            stood_in: None,
            blank_states: Vec::new(),
            undrawn: None,
        });
    }
    Ok(())
}

/// A visible widget and the stored normal appearance a reader draws it with, the widget's own
/// `/AP` stating that one stream; `None` for an annotation that is no visible widget, or that
/// draws no stored stream.
///
/// §12.5.5's Table 170 lets `/N` be a subdictionary of states, and the window lays a value out in
/// the stream of the one it shows, which `pdf_model::shown_appearance` answers.
/// A `/Rect` of no extent shows nothing whatever the stream draws (§12.5.5's scale onto it), so a
/// widget stating one has nothing to be laid out.
fn stored_as_drawn(document: &Document, dict: &Dictionary) -> Option<(Dictionary, Object)> {
    // Table 167's bits 2 and 6, `Hidden` and `NoView`.
    const NOT_DRAWN: i64 = 0b10_0010;
    let subtype = document.get_key(dict, "Subtype");
    // not a repair: Table 166's own default of 0 for an absent `/F`.
    let flags = document.get_key(dict, "F").as_integral().unwrap_or(0);
    if subtype.as_name()?.as_bytes() != b"Widget" || flags & NOT_DRAWN != 0 {
        return None;
    }
    let corners = document.get_key(dict, "Rect");
    if let Some([left, bottom, right, top]) = corners.as_array() {
        let same = |one: &Object, other: &Object| {
            let (one, other) = (document.resolve(one), document.resolve(other));
            one.as_number().is_some() && one.as_number() == other.as_number()
        };
        if same(left, right) || same(bottom, top) {
            return None;
        }
    }
    let (_, stream) = pdf_model::shown_appearance(document, dict)?;
    let stored = Object::Stream(stream);
    let mut appearance = Dictionary::new();
    appearance.insert(Name::new(&b"N"[..]), stored.clone());
    let mut widget = dict.clone();
    widget.insert(Name::new(&b"AP"[..]), Object::Dictionary(appearance));
    Some((widget, stored))
}

/// The pack's faces as a layout asks for them: last, and each read the first time it is asked for
/// (ADR 10605).
pub(super) fn in_reserve(pack: Option<&LgcPack>) -> Option<Arc<dyn ReserveFaces>> {
    pack.map(|pack| Arc::new(pack.clone()) as Arc<dyn ReserveFaces>)
}

/// The appearance streams [`prepare_appearances`] and [`prepare_field_appearances`] will write,
/// by the annotation each is the normal appearance of, every stream they number held back in its
/// place — the form a reader of the stream alone reads (ADR 6629).
///
/// ISO 19005-2 section 6.2.11.4.1 and ISO 19005-4 section 6.2.10.4.1 bind every glyph a font
/// renders, and a value laid out in a `/DR` font is rendered by that font in the written file.
/// The embedding decides which glyphs a subset keeps, and a derived `ToUnicode` map which codes
/// it states, from the survey of what is shown, so these streams are read by that survey before
/// it decides; a glyph only a field shows is otherwise cut from the subset, and the second
/// conversion (ADR 2534) can then only give it `.notdef`.
///
/// Built on a copy of `spare` and a record of subset names of its own, so the conversion's own
/// numbering and naming are untouched: the construction reads the source document and nothing the
/// embedding writes, so the streams the conversion writes afterwards show the same codes in the
/// same fonts. Only a stream naming a font the document holds is kept
/// ([`names_a_documents_font`]), and the survey reads the fonts the construction writes itself
/// in it as no font at all (ADR 6686). `annotations` is section 6.3.3's construction where it
/// was asked, with what that takes; `fields` says whether Table 224's was. A construction that
/// refuses adds nothing, as the one it stands for writes nothing.
pub(super) fn constructed_ahead(
    document: &Document,
    target: Target,
    annotations: Option<(Option<&ForbiddenAnnotations>, BlankGranted)>,
    fields: bool,
    (spare, pack): (&Spare, Option<&LgcPack>),
) -> BTreeMap<ObjectId, Object> {
    let mut spare = Spare { next: spare.next };
    let mut names = SubsetNames::default()
        .reserving(in_reserve(pack))
        .setting_whole();
    let appearances = annotations.and_then(|(forbidden, granted)| {
        prepare_appearances(
            document,
            target,
            forbidden,
            granted,
            (&mut spare, &mut names),
        )
        .ok()
    });
    let field_appearances = fields
        .then(|| {
            prepare_field_appearances(
                document,
                target,
                appearances.as_ref(),
                (&mut spare, &mut names),
            )
            .ok()
        })
        .flatten();
    let mut ahead = BTreeMap::new();
    let written = appearances
        .iter()
        .map(|appearances| (&appearances.at, &appearances.written))
        .chain(
            field_appearances
                .iter()
                .map(|fields| (&fields.at, &fields.written)),
        );
    for (at, written) in written {
        let numbered: BTreeMap<ObjectId, &Object> =
            written.iter().map(|(id, object)| (*id, object)).collect();
        for (annotation, stream) in at {
            if let Some(stream) = numbered.get(stream) {
                let held = held_in_place(stream, &numbered);
                if names_a_documents_font(&held) {
                    ahead.insert(*annotation, held);
                }
            }
        }
    }
    ahead
}

/// Whether `stream`'s resources name a font that is an object the document holds.
///
/// A font dictionary the construction wrote itself — a `/DA` font no `/DR` defines, or a face from
/// this machine — is held only inside the stream the conversion inserts, which no rewrite of the
/// document's objects reaches, so the first pass could embed nothing for it: the second conversion
/// reads it as the content it then is (ADR 2534). The survey passes over such a font where it
/// meets one in a constructed stream (`pdf_archive::Survey::with_appearances`), so a stream naming
/// one beside a `/DR` font is still read for the `/DR` font's glyphs, which are the first pass's
/// to keep (ADR 6686). A stream naming none of the document's fonts adds nothing to read.
fn names_a_documents_font(stream: &Object) -> bool {
    let Object::Stream(stream) = stream else {
        return false;
    };
    let fonts = stream
        .dict
        .get("Resources")
        .and_then(Object::as_dict)
        .and_then(|resources| resources.get("Font"))
        .and_then(Object::as_dict);
    fonts.is_some_and(|fonts| {
        fonts
            .iter()
            .any(|(_, font)| matches!(font, Object::Reference(_)))
    })
}

/// `object` with each reference to one of `numbered`'s objects replaced by that object: the
/// inverse of [`streams_numbered`], whose numbers only ever name streams it numbered below the one
/// naming them, so the replacing ends.
fn held_in_place(object: &Object, numbered: &BTreeMap<ObjectId, &Object>) -> Object {
    let entries = |dict: &Dictionary| {
        let mut out = Dictionary::new();
        for (key, value) in dict.iter() {
            out.insert(key.clone(), held_in_place(value, numbered));
        }
        out
    };
    match object {
        Object::Reference(id) => numbered
            .get(id)
            .map_or_else(|| object.clone(), |held| held_in_place(held, numbered)),
        Object::Stream(stream) => Object::Stream(Arc::new(Stream {
            dict: entries(&stream.dict),
            data: stream.data.clone(),
            decryption_failed: stream.decryption_failed,
        })),
        Object::Dictionary(dict) => Object::Dictionary(entries(dict)),
        Object::Array(items) => Object::Array(
            items
                .iter()
                .map(|item| held_in_place(item, numbered))
                .collect::<Vec<_>>()
                .into(),
        ),
        other => other.clone(),
    }
}

/// A constructed appearance with every stream held inside its dictionary given a number of its own.
///
/// §7.3.8.1: "\[a]ll streams shall be indirect objects". A value set in a face from this machine
/// comes with its font's program, `/CIDToGIDMap` and `/ToUnicode` as streams held directly in the
/// font's dictionaries (ADR 1425); each is written here under a spare number and the reference
/// takes its place. The appearance itself keeps the number its caller took for it.
pub(super) fn streams_numbered(
    document: &Document,
    spare: &mut Spare,
    written: &mut Vec<(ObjectId, Object)>,
    form: Object,
) -> Result<Object, Because> {
    fn within(
        document: &Document,
        spare: &mut Spare,
        written: &mut Vec<(ObjectId, Object)>,
        value: Object,
    ) -> Result<Object, Because> {
        Ok(match value {
            Object::Stream(stream) => {
                let dict = entries(document, spare, written, &stream.dict)?;
                let id = spare
                    .take(document)
                    .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
                written.push((
                    id,
                    Object::Stream(Arc::new(Stream {
                        dict,
                        data: stream.data.clone(),
                        decryption_failed: false,
                    })),
                ));
                Object::Reference(id)
            }
            Object::Dictionary(dict) => {
                Object::Dictionary(entries(document, spare, written, &dict)?)
            }
            Object::Array(items) => Object::Array(
                items
                    .iter()
                    .cloned()
                    .map(|item| within(document, spare, written, item))
                    .collect::<Result<Vec<_>, _>>()?
                    .into(),
            ),
            other => other,
        })
    }
    fn entries(
        document: &Document,
        spare: &mut Spare,
        written: &mut Vec<(ObjectId, Object)>,
        dict: &Dictionary,
    ) -> Result<Dictionary, Because> {
        let mut out = Dictionary::new();
        for (key, value) in dict.iter() {
            out.insert(
                key.clone(),
                within(document, spare, written, value.clone())?,
            );
        }
        Ok(out)
    }
    match form {
        Object::Stream(stream) => Ok(Object::Stream(Arc::new(Stream {
            dict: entries(document, spare, written, &stream.dict)?,
            data: stream.data.clone(),
            decryption_failed: stream.decryption_failed,
        }))),
        other => Ok(other),
    }
}

/// §12.7.4.2's fully qualified name of the field a widget belongs to.
///
/// The name is [`pdf_model::view::field_of_widget`]'s, which is the reading the viewer names a
/// field by, so a person reading the report sees the name their form shows them. A widget no field
/// tree reaches is named by its object number, which is what there is to say about it.
fn field_named(document: &Document, widget: ObjectId) -> String {
    pdf_model::view::field_of_widget(document, widget).map_or_else(
        || format!("the field of object {}", widget.number),
        |(name, _)| name.to_string(),
    )
}

/// Why an annotation nothing can name is not removed.
///
/// §7.7.3.3's Table 31 requires `/Annots` to "contain indirect references to all annotations
/// associated with the page", and files exist that write a dictionary straight into the array
/// instead. This rewrite acts on objects, so there is nothing for it to take out;
/// `prepare_appearances` refuses the same case for the same reason.
const REMOVAL_OF_A_DIRECT_ANNOTATION: &str = "an annotation of a subtype ISO 19005 does not admit \
     is written directly into its page's Annots array rather than being an object of its own, and \
     the rewrite that removes one acts on objects. Nothing here can reach it";

/// The annotations the two section 6.3.1 rows are about, read off the document once.
pub(super) fn prepare_forbidden_annotations(
    document: &Document,
    target: Target,
) -> Result<ForbiddenAnnotations, Because> {
    let mut at = BTreeSet::new();
    let mut removed = Vec::new();
    // ISO 19005-4 section 6.3.1's 3D and RichMedia annotations outside PDF/A-4e are the same
    // removal under the same authorisation (`doc/adr/2051` section 4): one population, so that a
    // page losing both kinds is rewritten once.
    // `FileAttachment` outside PDF/A-4f is the same removal again, its file kept in the name tree
    // by [`the_attached_files`] (`doc/adr/2067` section 4).
    let outside_their_flavour =
        pdf_archive::annotations_outside_the_engineering_flavour(document, target)
            .into_iter()
            .chain(pdf_archive::file_attachments_outside_their_flavour(
                document, target,
            ));
    for forbidden in pdf_archive::annotations_of_a_forbidden_subtype(document, target)
        .into_iter()
        .chain(outside_their_flavour)
    {
        let annotation = forbidden
            .at
            .ok_or(Because::NotBuiltYet(REMOVAL_OF_A_DIRECT_ANNOTATION))?;
        at.insert(annotation);
        // §12.5.6.2's Table 172 gives a markup annotation a `/Popup` naming the window it opens,
        // and that window is an annotation of the page in its own right. It goes with its parent
        // rather than being left pointing at an object the output does not hold.
        if let Some(dict) = document.get(annotation).as_dict()
            && let Some(popup) = dict.get("Popup").and_then(Object::as_reference)
        {
            at.insert(popup);
        }
        removed.push(RemovedAnnotation {
            at: annotation,
            page: forbidden.page,
            subtype: forbidden
                .subtype
                .unwrap_or_else(|| "an annotation stating no subtype".to_owned()),
            appearance: forbidden.normal_appearance,
            flags: None,
            marks_not_kept: None,
        });
    }
    in_the_order_painted(document, &mut removed);
    let drew_nothing = !removed.is_empty()
        && removed
            .iter()
            .all(|annotation| super::appended_pages::drew_nothing(document, annotation));
    Ok(ForbiddenAnnotations {
        at,
        removed,
        drew_nothing,
    })
}

/// Puts the removed annotations in the order this viewer paints them: by page, and on a page in the
/// order `/Annots` lists them.
///
/// The requirements report them one kind after another, and marks drawn into a page's content in
/// that order could leave one over another it was under (ADR 9871).
fn in_the_order_painted(document: &Document, removed: &mut [RemovedAnnotation]) {
    let mut places: BTreeMap<(usize, ObjectId), usize> = BTreeMap::new();
    let on: BTreeSet<usize> = removed.iter().map(|annotation| annotation.page).collect();
    let tree = pdf_model::Pages::new(document);
    for page in on {
        let Some(read) = tree.get(page) else {
            continue;
        };
        let listed = pdf_model::page_annots(document, &read.dict);
        for (place, id) in listed
            .as_array()
            .unwrap_or_default()
            .iter()
            .enumerate()
            .filter_map(|(place, entry)| entry.as_reference().map(|id| (place, id)))
        {
            places.entry((page, id)).or_insert(place);
        }
    }
    removed.sort_by_key(|annotation| {
        let place = places.get(&(annotation.page, annotation.at)).copied();
        (annotation.page, place.unwrap_or(usize::MAX))
    });
}

/// The annotations whose stated `/F` ISO 19005 forbids, and what removing each costs.
///
/// [`ForbiddenAnnotations`]' shape over ISO 19005-2 section 6.3.2 and ISO 19005-4 section 6.3.2's
/// population rather than section 6.3.1's, and a type of its own because the two removals are two
/// authorisations: an operator who accepts losing a `Movie` annotation has said nothing about the
/// review comment its producer hid.
#[derive(Debug)]
pub(crate) struct HiddenAnnotations {
    /// The kept part of an explicitly shaped plan; absent for an unchanged site-wide policy.
    pub(crate) kept: Option<Vec<RemovedAnnotation>>,
    /// The annotations whose flags, read as ISO 32000-2 Table 167 gives them meaning, already meet
    /// section 6.3.2 ([`super::super::in_place::already_permitted`]): kept under every policy and
    /// written with the meaningless bit clear, so no removal and no shape answer is about them.
    pub(crate) permitted: Vec<RemovedAnnotation>,
    /// The objects to take out of their pages' `/Annots` arrays.
    ///
    /// The popup of a removed annotation is in here beside it, on
    /// [`ForbiddenAnnotations::at`]'s reading of §12.5.6.14.
    pub(crate) at: BTreeSet<ObjectId>,
    /// Every annotation removed, in page order, for the report.
    pub(crate) removed: Vec<RemovedAnnotation>,
    /// The annotations of the `hidden-on-hover` shape a configuration answered `preserve`
    /// ([`super::super::in_place::hidden_on_hover`], ADR 8677): kept under either policy and
    /// written with `ToggleNoView` clear, at the loss the report and `xmpMM:History` name.
    pub(crate) hover: Vec<RemovedAnnotation>,
    /// The annotations of the `hidden-on-screen` shape a configuration answered `preserve`
    /// ([`super::super::in_place::hidden_on_screen`], ADR 9848): kept under either policy and
    /// written with `NoView` clear, at the loss the report and `xmpMM:History` name.
    pub(crate) on_screen: Vec<RemovedAnnotation>,
    /// The annotations kept beside what the site's own remedy takes (ADR 9848), and written with
    /// section 6.3.2's flags: those of a shape answered `preserve` where the rest is removed, and
    /// the popups of [`Self::on_screen`].
    pub(crate) beside: Vec<RemovedAnnotation>,
}

impl HiddenAnnotations {
    /// Every annotation that stays on its page and is written with section 6.3.2's flags.
    ///
    /// `shown` is whether the site-wide policy shows the population rather than removing it; an
    /// explicitly shaped plan names its own kept part. [`Self::permitted`], [`Self::hover`],
    /// [`Self::on_screen`] and [`Self::beside`] stay under all three.
    pub(crate) fn written(&self, shown: bool) -> impl Iterator<Item = &RemovedAnnotation> {
        let answered: &[RemovedAnnotation] = match &self.kept {
            Some(kept) => kept,
            None if shown => &self.removed,
            None => &[],
        };
        answered
            .iter()
            .chain(&self.permitted)
            .chain(&self.hover)
            .chain(&self.on_screen)
            .chain(&self.beside)
    }

    /// Whether an annotation is kept at a loss `xmpMM:History` names (ADRs 8677, 9848).
    pub(crate) fn names_a_kept_loss(&self) -> bool {
        !self.hover.is_empty() || !self.on_screen.is_empty()
    }

    /// Whether a shape's `preserve` keeps an annotation beside the site's own remedy.
    pub(crate) fn keeps_a_shape(&self) -> bool {
        self.names_a_kept_loss() || !self.beside.is_empty()
    }
}

/// Why an annotation nothing can name is not removed for its flags.
///
/// [`REMOVAL_OF_A_DIRECT_ANNOTATION`]'s case at the other removal's site: §7.7.3.3's Table 31
/// requires `/Annots` to hold indirect references, files exist that write a dictionary straight
/// into the array, and a rewrite that acts on objects has nothing to take out.
const REMOVAL_OF_A_DIRECT_HIDDEN_ANNOTATION: &str = "an annotation whose F entry ISO 19005 \
     forbids is written directly into its page's Annots array rather than being an object of its \
     own, and the rewrites that remove one or show it act on objects. Nothing here can reach it";

/// The annotations the two section 6.3.2 flag rows are about, read off the document once.
pub(super) fn prepare_hidden_annotations(
    document: &Document,
    target: Target,
    answers: Option<super::super::config::AnnotationFlagAnswers>,
) -> Result<HiddenAnnotations, Because> {
    let mut rows = Vec::new();
    for hidden in pdf_archive::annotations_the_flags_forbid(document, target) {
        let annotation = hidden
            .at
            .ok_or(Because::NotBuiltYet(REMOVAL_OF_A_DIRECT_HIDDEN_ANNOTATION))?;
        rows.push(RemovedAnnotation {
            at: annotation,
            page: hidden.page,
            subtype: hidden
                .subtype
                .unwrap_or_else(|| "an annotation stating no subtype".to_owned()),
            appearance: hidden.normal_appearance,
            flags: Some(hidden.flags),
            marks_not_kept: None,
        });
    }
    let failing: BTreeSet<ObjectId> = rows.iter().map(|row| row.at).collect();
    let (permitted, rows): (Vec<_>, Vec<_>) = rows
        .into_iter()
        .partition(super::super::in_place::already_permitted);
    // ADR 8677: the `hidden-on-hover` shape is answered before either policy, so that a profile
    // naming it alone keeps its site-wide removal for everything else, unchanged.
    let hover_answer = answers.and_then(|answers| answers.hover);
    let (hover, rows): (Vec<_>, Vec<_>) =
        if hover_answer == Some(super::super::config::Kind::Preserve) {
            rows.into_iter()
                .partition(super::super::in_place::is_hidden_on_hover)
        } else {
            (Vec::new(), rows)
        };
    // ADR 9848: the `hidden-on-screen` shape the same way, for the same reason.
    let OnScreen {
        kept: on_screen,
        popups,
        rest: rows,
    } = match answers {
        Some(answers) if answers.on_screen == Some(super::super::config::Kind::Preserve) => {
            super::super::in_place::split_on_screen(document, answers, rows)
        }
        _ => OnScreen {
            kept: Vec::new(),
            popups: Vec::new(),
            rest: rows,
        },
    };
    if let Some(answers) = answers.filter(|answers| answers.partitions()) {
        return super::super::in_place::partition_flags(
            document,
            answers,
            rows,
            permitted,
            hover,
            (on_screen, popups),
            &failing,
        );
    }
    let (mut beside, rows) = match answers {
        Some(answers) => kept_beside_the_removal(answers, rows)?,
        None => (Vec::new(), rows),
    };
    beside.extend(popups);
    let mut at = BTreeSet::new();
    for row in &rows {
        at.insert(row.at);
        if let Some(dict) = document.get(row.at).as_dict()
            && let Some(popup) = dict.get("Popup").and_then(Object::as_reference)
        {
            at.insert(popup);
        }
    }
    // A popup whose parent leaves goes with it, whatever its own flags read as: it is the window
    // of an annotation the output no longer holds.
    let mut removed = rows;
    let mut staying = |kept: Vec<RemovedAnnotation>| -> Vec<RemovedAnnotation> {
        let (leaving, staying): (Vec<_>, Vec<_>) =
            kept.into_iter().partition(|row| at.contains(&row.at));
        removed.extend(leaving);
        staying
    };
    let permitted = staying(permitted);
    let hover = staying(hover);
    let on_screen = staying(on_screen);
    let beside = staying(beside);
    removed.sort_by_key(|row| row.page);
    Ok(HiddenAnnotations {
        at,
        removed,
        kept: None,
        permitted,
        hover,
        on_screen,
        beside,
    })
}

/// Splits off what a shape keeps where the site's own remedy removes the rest (ADR 9848), the two
/// shapes with a loss of their own already split off.
///
/// # Errors
///
/// [`Because::NotBuiltYet`] where an annotation has a shape the configuration answers with `stop`.
fn kept_beside_the_removal(
    answers: super::super::config::AnnotationFlagAnswers,
    rows: Vec<RemovedAnnotation>,
) -> Result<(Vec<RemovedAnnotation>, Vec<RemovedAnnotation>), Because> {
    use super::super::config::Kind;
    use super::super::in_place;
    let (hover, on_screen) = (answers.hover, answers.on_screen);
    if hover == Some(Kind::Stop) && rows.iter().any(in_place::is_hidden_on_hover) {
        return Err(Because::NotBuiltYet(in_place::HOVER_STOPPED));
    }
    if on_screen == Some(Kind::Stop) && rows.iter().any(in_place::is_hidden_on_screen) {
        return Err(Because::NotBuiltYet(in_place::ON_SCREEN_STOPPED));
    }
    if !answers.by_shape {
        return Ok((Vec::new(), rows));
    }
    let answers = answers.after_the_split();
    let answer = |row: &RemovedAnnotation| {
        in_place::shape_flags(row).and_then(|flags| answers.for_flags(flags))
    };
    if rows.iter().any(|row| answer(row) == Some(Kind::Stop)) {
        return Err(Because::NotBuiltYet(in_place::SHAPE_STOPPED));
    }
    Ok(rows
        .into_iter()
        .partition(|row| answer(row) == Some(Kind::Preserve)))
}

/// The appearance dictionaries that lose every key but `/N`.
#[derive(Debug, Default)]
pub(crate) struct ExtraAppearanceStates {
    /// The annotation objects whose `/AP` is rewritten to hold `/N` alone.
    pub(crate) at: BTreeSet<ObjectId>,
    /// Whether every entry the reduction removes is the normal appearance written again, so that
    /// the reduction loses nothing (ADR 6103).
    pub(crate) only_the_normal_again: bool,
    /// The annotation objects whose normal appearance selects nothing: the collapse writes their
    /// `/AP` as one empty normal appearance, and their `/D` and `/R` go with it at the loss
    /// `unselected-appearance` rather than by this reduction ([`sites::selects_no_appearance`],
    /// ADR 7093).
    pub(crate) unselected: BTreeSet<ObjectId>,
}

impl ExtraAppearanceStates {
    /// Whether the reduction takes nothing a reader draws from any annotation; the decision and the
    /// page that states losses both read it (ADR 9553).
    pub(crate) fn loses_nothing(&self) -> bool {
        self.only_the_normal_again && self.unselected.is_empty()
    }
}

/// **A state that draws what the normal appearance draws** (ADR 6103).
///
/// ISO 32000-2 §12.5.5's Table 170 gives `/R` and `/D` the default "the value of the N entry", so
/// once one is removed a reader draws `/N` in that state. Where the removed value already *is*
/// `/N` — the same object, or a stream whose dictionary and bytes are `/N`'s, or a subdictionary
/// naming exactly `/N`'s states each so written — the reader draws in that state what it drew
/// before, and nothing is lost. Equality is of the bytes as the producer wrote them: two streams
/// that decode alike but are encoded differently are not compared, and keep the loss.
fn draws_the_normal(document: &Document, state: &Object, normal: &Object) -> bool {
    let same_form = |a: &Object, b: &Object| {
        a == b
            || matches!(
                (document.resolve(a), document.resolve(b)),
                (Object::Stream(a), Object::Stream(b)) if a == b
            )
    };
    if same_form(state, normal) {
        return true;
    }
    match (document.resolve(state), document.resolve(normal)) {
        (Object::Dictionary(states), Object::Dictionary(normals)) => {
            states.len() == normals.len()
                && states.iter().all(|(name, form)| {
                    normals
                        .get_by_name(name)
                        .is_some_and(|normal| same_form(form, normal))
                })
        }
        _ => false,
    }
}

/// Whether every entry but `/N` of this annotation's appearance dictionary draws what `/N` draws.
fn only_the_normal_again(document: &Document, annotation: ObjectId) -> bool {
    let annotation = document.get(annotation);
    let Some(appearances) = annotation
        .as_dict()
        .map(|annotation| document.get_key(annotation, "AP"))
    else {
        return false;
    };
    let Some(appearances) = appearances.as_dict() else {
        return false;
    };
    let Some(normal) = appearances.get("N") else {
        return false;
    };
    appearances
        .iter()
        .filter(|(key, _)| key.as_bytes() != b"N")
        .all(|(_, state)| draws_the_normal(document, state, normal))
}

/// Why an appearance dictionary with nothing to fall back to is not reduced.
///
/// §12.5.5's Table 170 gives `/R` and `/D` the default "the value of the N entry", which is what
/// makes dropping them a loss of artwork rather than of behaviour. Where the dictionary states no
/// `/N`, that default names nothing, and the reduction would leave an annotation carrying an
/// appearance dictionary that describes no appearance.
const NO_NORMAL_APPEARANCE_TO_FALL_BACK_TO: &str = "this annotation's appearance dictionary \
     states a rollover or down appearance and no normal one. ISO 32000-2 Table 170 makes the \
     normal appearance the default of both keys ISO 19005 section 6.3.3 forbids, so there is \
     nothing here for a reader to fall back to and dropping them would leave an appearance \
     dictionary describing no appearance";

/// Why an appearance dictionary nothing can name is not reduced.
const REDUCTION_OF_A_DIRECT_ANNOTATION: &str = "an annotation whose appearance dictionary states \
     more than the normal appearance is written directly into its page's Annots array rather \
     than being an object of its own, and this rewrite acts on objects. Nothing here can reach it";

/// The annotations the two section 6.3.3 appearance-dictionary rows are about.
pub(super) fn prepare_extra_appearance_states(
    document: &Document,
    target: Target,
) -> Result<ExtraAppearanceStates, Because> {
    let mut at = BTreeSet::new();
    let mut unselected = BTreeSet::new();
    for extra in pdf_archive::annotations_with_extra_appearance_states(document, target) {
        if let Some(annotation) = extra.at
            && document
                .get(annotation)
                .as_dict()
                .is_some_and(|dict| sites::selects_no_appearance(document, dict))
        {
            unselected.insert(annotation);
            continue;
        }
        if !extra.normal {
            return Err(Because::NotBuiltYet(NO_NORMAL_APPEARANCE_TO_FALL_BACK_TO));
        }
        at.insert(
            extra
                .at
                .ok_or(Because::NotBuiltYet(REDUCTION_OF_A_DIRECT_ANNOTATION))?,
        );
    }
    let only_the_normal_again = !at.is_empty()
        && at
            .iter()
            .all(|&annotation| only_the_normal_again(document, annotation));
    Ok(ExtraAppearanceStates {
        at,
        only_the_normal_again,
        unselected,
    })
}

/// The states a check box's or radio button's widget with no appearance dictionary is written
/// with, where the window draws no mark of its state.
///
/// **What the window draws.** `pdf_model::appearance` draws a toggle that states no `/AP` from
/// Table 192: the border and background in either state, and the caption in the on state alone.
/// With no caption the two states look the same, and it says so of the on state. So writing one
/// drawing under each state changes nothing a reader of this viewer sees; what it loses is the appearance another reader might have built for the
/// on state, which is [`Loss::FieldAppearances`]' own sentence, and the decision names it (ADR
/// 3340).
///
/// **No state is named that the file or the standard does not name.** §12.7.5.2.3 makes `Off` the
/// off state of every check box and radio button, and the on state is the name the widget's own
/// `/AS` states; a widget whose `/AS` states no on state is given `Off` alone.
fn blank_states(document: &Document, widget: &Dictionary) -> Option<Vec<Vec<u8>>> {
    let characteristics = document.get_key(widget, "MK");
    if let Some(characteristics) = characteristics.as_dict()
        && ["CA", "RC", "AC"]
            .iter()
            .any(|key| !matches!(document.get_key(characteristics, key), Object::Null))
    {
        return None;
    }
    let mut states = Vec::new();
    if let Some(on) = document
        .get_key(widget, "AS")
        .as_name()
        .filter(|state| state.as_bytes() != b"Off")
    {
        states.push(on.as_bytes().to_vec());
    }
    states.push(b"Off".to_vec());
    Some(states)
}

/// A form `XObject` over the widget's rectangle that draws nothing.
pub(crate) fn nothing_drawn(document: &Document, widget: &Dictionary) -> Object {
    let corners: Vec<f64> = document
        .get_key(widget, "Rect")
        .as_array()
        .map_or_default(|items| {
            items
                .iter()
                .filter_map(|item| document.resolve(item).as_number())
                .collect()
        });
    let (width, height) = match corners.as_slice() {
        [x0, y0, x1, y1] => ((x1 - x0).abs(), (y1 - y0).abs()),
        _ => (0.0, 0.0),
    };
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
            vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Real(width),
                Object::Real(height),
            ]
            .into(),
        ),
    );
    dict.insert(Name::new(&b"Length"[..]), Object::Integer(0));
    Object::Stream(Arc::new(Stream {
        dict,
        data: Vec::new().into(),
        decryption_failed: false,
    }))
}

/// Whether this annotation is the widget of a button field.
///
/// §12.7.4.1's Table 228 makes `/FT` inheritable, and `TechNote 0010`'s A023 resolves that an
/// unmerged widget's field type is read from the form field dictionary above it — which is why
/// this walks `/Parent` rather than reading the key off the annotation alone.
fn button_widget(document: &Document, annotation: &Dictionary) -> bool {
    if document
        .get_key(annotation, "Subtype")
        .as_name()
        .is_none_or(|name| name.as_bytes() != b"Widget")
    {
        return false;
    }
    let mut node = annotation.clone();
    for _ in 0..MAX_FIELD_DEPTH {
        if let Some(kind) = document.get_key(&node, "FT").as_name() {
            return kind.as_bytes() == b"Btn";
        }
        let Some(parent) = node.get("Parent").and_then(Object::as_reference) else {
            return false;
        };
        let Some(above) = document.get(parent).as_dict().cloned() else {
            return false;
        };
        node = above;
    }
    false
}

/// What became of each embedded file the embedded-file requirements failed at.
///
/// The preservation's own list where a `preserve` by page answered the site; otherwise one
/// removal per file where the plan authorises `embedded-file` and neither derives nor preserves
/// the site, which is what the table's `discard` does to each. A site answered by derivation
/// reports through `Derived` rows instead, and one answered `stop` writes no output.
pub(super) fn attachment_outcomes(
    plan: &ArchivePlan,
    failed: &BTreeSet<&'static str>,
    embedded: Option<&sites::EmbeddedFiles>,
    preserved: Option<&Composed>,
) -> Vec<super::super::report::AttachmentOutcome> {
    if let Some(composed) = preserved
        && !composed.attachments.is_empty()
    {
        return composed.attachments.clone();
    }
    let Some(files) = embedded else {
        return Vec::new();
    };
    let Some(site) = ATTACHMENT_REQUIREMENTS.into_iter().find(|site| {
        failed.contains(site)
            && !plan.derivations.iter().any(|row| row.site == *site)
            && !plan.preservations.iter().any(|row| row.site == *site)
    }) else {
        return Vec::new();
    };
    if !plan.authorised_at(site).grants(Loss::EmbeddedFile) {
        return Vec::new();
    }
    files
        .each
        .iter()
        .map(|(at, name)| super::super::report::AttachmentOutcome {
            site,
            object: *at,
            name: name.clone(),
            annotations: Vec::new(),
            answer: super::super::report::AttachmentAnswer::Removed(
                super::super::report::DISCARDED_BY_THE_ROW.to_owned(),
            ),
            stated_on: None,
            lost: Vec::new(),
        })
        .collect()
}

/// Whether `derive:<tool>:append` converted a file of `site` whose pages are to be appended.
pub(super) fn appends_derived_pages(
    remedies: &super::super::remedies::Remedies,
    site: &str,
) -> bool {
    remedies.appended.values().any(|file| file.site == site)
}

/// The files a `preserve` remedy attaches, or the reason it cannot.
///
/// `doc/adr/1270`. Two sites reach here and the bytes are the producer's at both: the XMP packet
/// [`Rewrite::FreshMetadataPacket`](super::super::rewrite::Rewrite::FreshMetadataPacket) replaces, kept under ISO 19005-2 section 6.6.2.1's row with
/// `original = "attach"`, and the XFA resource [`Rewrite::XfaRemoved`](super::super::rewrite::Rewrite::XfaRemoved) takes out of the
/// interactive form dictionary, kept under section 6.4.2's row with `keep-xfa = "attach"`. A third
/// is the source itself, `signed_source`, with the requirement whose `preserve` asked for it with
/// `attach-source = true`: the signatures' wherever the conversion removes them (ADR 9166), the
/// permissions' where its row failed (ADR 9167).
///
/// **Nothing is attached that no failed requirement or taken loss asked for**, which is
/// `doc/adr/0947`'s first rule: a site the operator answered but this document passed keeps
/// nothing, because there is nothing being taken away.
#[expect(
    clippy::too_many_arguments,
    reason = "each is one source of what the tree holds — the packets, the XFA resource, the \
              files a removed annotation named, the signed source, the transfer functions removed, \
              the destination profile replaced, \
              the report naming the halftones whose name goes — and the catalog and the spare \
              numbers they are filed with; a struct bundling them would be this function's \
              arguments renamed"
)]
pub(super) fn the_attached_files(
    plan: &ArchivePlan,
    document: &Document,
    catalog: Option<&Dictionary>,
    failed: &BTreeSet<&'static str>,
    fresh: Result<&Fresh, &Because>,
    xfa: Option<Site>,
    forbidden: Option<&ForbiddenAnnotations>,
    embedded: Option<&sites::EmbeddedFiles>,
    signed_source: Option<(&'static str, Result<&[u8], Because>)>,
    transfers: Result<&super::super::transfer::TransferFunctions, &Because>,
    rejected: Option<&super::super::rejected_destination::Rejected>,
    input: &pdf_archive::Report,
    spare: &mut Spare,
) -> Result<super::super::attach::Attached, Because> {
    let asked = |site: &'static str| {
        plan.preservations
            .iter()
            .any(|preservation| preservation.site == site && preservation.by_attachment)
            && failed.contains(site)
    };
    // One attachment per replaced stream, under the first of the three rows the operator answered
    // and this document failed: one packet's bytes cannot be split between rows that all named
    // the same stream. The same rule `the_preserved_pages` reads for the page.
    let packet_site = PACKET_REQUIREMENTS.into_iter().find(|site| asked(site));
    let packets: Vec<(ObjectId, Arc<[u8]>)> = match packet_site {
        Some(_) => {
            // The replacement is what makes the file conform and the attachment is what keeps
            // what it replaces, so a document whose packets cannot be replaced gets neither.
            let fresh = fresh.map_err(Clone::clone)?;
            let mut out = Vec::new();
            for at in fresh.packets.keys() {
                let Object::Stream(stream) = document.get(*at) else {
                    return Err(Because::NotBuiltYet(NOT_A_PACKET));
                };
                // A stream whose data will not decode has no bytes to keep, and the replacement
                // still happens — the same give-up the appended page makes, for its reason.
                let Some(bytes) = document.decoded_stream_data(&stream) else {
                    continue;
                };
                out.push((*at, bytes));
            }
            out
        }
        None => Vec::new(),
    };
    let resource = if asked(XFA_REQUIREMENT) {
        // The removal is what makes the file conform and the attachment is what keeps what it
        // removes, so a document whose `/XFA` cannot be removed gets neither.
        let site = xfa.ok_or(Because::NotBuiltYet(XFA_NOT_REMOVABLE))?;
        let form = match site {
            Site::InCatalog => {
                catalog.and_then(|catalog| document.get_key(catalog, "AcroForm").as_dict().cloned())
            }
            Site::Object(at) => document.get(at).as_dict().cloned(),
        };
        let form = form.ok_or(Because::NotBuiltYet(XFA_NOT_REMOVABLE))?;
        Some(super::super::attach::xfa_resource(document, &form)?)
    } else {
        None
    };
    // ISO 19005-4 section 6.4.1's XFDF file, written where the operator asked for the form's values
    // kept as the widgets' and fields' actions go (`doc/adr/9407`).
    let form_values = if asked(super::super::config::PRESERVABLE_AS_XFDF) {
        Some(super::super::xfdf::of_the_form(document, catalog)?)
    } else {
        None
    };
    // The functions each asked transfer row's removal takes, as `doc/adr/9431`'s file, and the
    // names the halftone-name row's takes, as `doc/adr/9447`'s; a document whose entries cannot be
    // removed gets neither the removal nor the file.
    let functions = statement_files(&asked, transfers, document, input)?;
    let mut filings =
        kept_attachments(document, failed, forbidden, embedded.map(|files| &files.at));
    filings.extend(kept_media(document, plan, failed, forbidden));
    let signed_source = match signed_source {
        Some((site, bytes)) => Some((site, bytes?)),
        None => None,
    };
    if packets.is_empty()
        && resource.is_none()
        && form_values.is_none()
        && functions.is_empty()
        && rejected.is_none()
        && filings.is_empty()
        && signed_source.is_none()
    {
        return Err(Because::NotBuiltYet(NOT_ASKED_FOR));
    }
    let mut keeps: Vec<super::super::attach::Keeping<'_>> = Vec::new();
    if let Some(site) = packet_site {
        keeps.extend(
            packets
                .iter()
                .map(|(at, bytes)| super::super::attach::Keeping {
                    site,
                    name: super::super::attach::filed_as("original-metadata", *at, "xmp"),
                    description: format!(
                        "the XMP metadata packet object {} {} held, as the producer wrote it",
                        at.number, at.generation
                    ),
                    bytes,
                    media_type: super::super::attach::MEDIA_TYPE,
                    relationship: super::super::attach::RELATIONSHIP,
                }),
        );
    }
    keeps.extend(resource.as_deref().map(xfa_keeping));
    keeps.extend(form_values.as_ref().map(form_data_keeping));
    for (site, bytes) in &functions {
        keeps.push(statement_keeping(site, bytes));
    }
    if let Some((site, bytes)) = signed_source {
        keeps.push(source_keeping(site, bytes));
    }
    keeps.extend(rejected.map(profile_keeping));
    super::super::attach::attach(
        document,
        catalog,
        (&keeps, &filings),
        plan.source_modified,
        spare,
    )
}

/// The XFA resource the removed `/XFA` entry held, whole, filed under its requirement.
fn xfa_keeping(bytes: &[u8]) -> super::super::attach::Keeping<'_> {
    super::super::attach::Keeping {
        site: XFA_REQUIREMENT,
        name: XFA_FILE_NAME.to_owned(),
        description: "the XFA resource the interactive form dictionary held, as the producer \
                      wrote it"
            .to_owned(),
        bytes,
        media_type: super::super::attach::MEDIA_TYPE,
        relationship: super::super::attach::RELATIONSHIP,
    }
}

/// The destination profile the archive's intent no longer names, whole, where its replacement was
/// the answer and the target holds a file unchanged (ADR 9816).
fn profile_keeping(
    rejected: &super::super::rejected_destination::Rejected,
) -> super::super::attach::Keeping<'_> {
    super::super::attach::Keeping {
        site: super::super::rejected_destination::SITE,
        name: super::super::rejected_destination::FILE_NAME.to_owned(),
        description: "the ICC profile the output intent named as its destination, as the producer \
                      wrote it"
            .to_owned(),
        bytes: &rejected.profile,
        media_type: super::super::attach::MEDIA_TYPE,
        relationship: super::super::attach::RELATIONSHIP,
    }
}

/// The file each asked transfer-function row keeps, by
/// [`super::super::transfer::TransferFunctions::file_for`], and each asked halftone row's, by
/// [`super::super::halftones::file_for`]: each the producer's own entries in clause 7's syntax
/// (ADRs 9431, 9447, 9471).
fn statement_files(
    asked: &impl Fn(&'static str) -> bool,
    transfers: Result<&super::super::transfer::TransferFunctions, &Because>,
    document: &Document,
    input: &pdf_archive::Report,
) -> Result<Vec<(&'static str, Vec<u8>)>, Because> {
    let mut out = Vec::new();
    for site in super::super::halftones::ROWS {
        if asked(site) {
            out.extend(
                super::super::halftones::file_for(site, document, input)?
                    .map(|bytes| (site, bytes)),
            );
        }
    }
    for site in super::super::transfer::ROWS {
        if asked(site) {
            let transfers = transfers.map_err(Clone::clone)?;
            if let Some(bytes) = transfers.file_for(site) {
                out.push((site, bytes));
            }
        }
    }
    Ok(out)
}

/// The transfer functions one row's removal took, kept under it as the producer's original of
/// what the archive no longer states (`doc/adr/9431`).
fn transfer_keeping<'a>(site: &'static str, bytes: &'a [u8]) -> super::super::attach::Keeping<'a> {
    super::super::attach::Keeping {
        site,
        name: super::super::transfer::file_name(site).to_owned(),
        description: "the transfer functions this requirement's removal took, each as the \
                      producer stated it, in ISO 32000-2 clause 7's syntax with its data decoded"
            .to_owned(),
        bytes,
        media_type: super::super::attach::MEDIA_TYPE,
        relationship: super::super::attach::RELATIONSHIP,
    }
}

/// The keeping for one of [`statement_files`]'s files, by the row it is filed under.
fn statement_keeping<'a>(site: &'static str, bytes: &'a [u8]) -> super::super::attach::Keeping<'a> {
    if super::super::halftones::ROWS.contains(&site) {
        halftone_keeping(site, bytes)
    } else {
        transfer_keeping(site, bytes)
    }
}

/// What one halftone row's removal took — the names, the halftones a graphics state stops naming,
/// or the origins — kept under it as the producer's original of what the archive no longer states
/// (`doc/adr/9447`, `doc/adr/9471`).
fn halftone_keeping<'a>(site: &'static str, bytes: &'a [u8]) -> super::super::attach::Keeping<'a> {
    let taken = match site {
        super::super::halftones::TYPE_SITE => {
            "the halftones this requirement's removal stopped the graphics states naming, each \
             as the producer stated it with every object it reaches, in ISO 32000-2 clause 7's \
             syntax with its data decoded, beside the graphics state that named it"
        }
        super::super::halftones::ORIGIN_SITE => {
            "the halftone origins this requirement's removal took, each as the producer stated \
             it, in ISO 32000-2 clause 7's syntax beside the graphics state it stood in"
        }
        _ => {
            "the halftone names this requirement's removal took, each as the producer stated it, \
             in ISO 32000-2 clause 7's syntax beside the halftone it stood in"
        }
    };
    super::super::attach::Keeping {
        site,
        name: super::super::halftones::file_name(site).to_owned(),
        description: taken.to_owned(),
        bytes,
        media_type: super::super::attach::MEDIA_TYPE,
        relationship: super::super::attach::RELATIONSHIP,
    }
}

/// ISO 19005-4 section 6.4.1's XFDF file of the form's values, kept under its site with the
/// relationship the clause names (`doc/adr/9407`).
fn form_data_keeping(values: &super::super::xfdf::FormData) -> super::super::attach::Keeping<'_> {
    super::super::attach::Keeping {
        site: super::super::config::PRESERVABLE_AS_XFDF,
        name: super::super::xfdf::FILE_NAME.to_owned(),
        description: form_data_description(values),
        bytes: &values.bytes,
        media_type: super::super::xfdf::MEDIA_TYPE,
        relationship: super::super::attach::FORM_DATA,
    }
}

/// What the XFDF file holds and what it could not, in the words the report and Table 43's `/Desc`
/// both use.
fn form_data_description(values: &super::super::xfdf::FormData) -> String {
    let mut description = format!(
        "the interactive form's {} fields and the {} values they state, as XFDF, written when the \
         actions on its widgets and fields were removed; XFDF has no element for those actions, \
         so they are not in it",
        values.fields, values.values
    );
    if values.unnamed > 0 {
        description.push_str(", nor the values of ");
        description.push_str(&values.unnamed.to_string());
        description.push_str(" field dictionaries stating no partial name");
    }
    if values.unread > 0 {
        description.push_str(", nor ");
        description.push_str(&values.unread.to_string());
        description.push_str(" value(s) that could not be read as text");
    }
    if values.cut_short > 0 {
        description.push_str("; ");
        description.push_str(&values.cut_short.to_string());
        description.push_str(
            " of the values are in damaged streams and are kept as far as their data goes",
        );
    }
    description
}

/// The source, whole, kept under `site`: for a signed one the only way an archive keeps the
/// cryptography itself, as a separate file somebody can still verify (`doc/pdf-a-mitigations.md`,
/// ADR 9166); for one whose permissions dictionary named handlers no conforming processor can
/// consult, the producer's bytes as they were (ADR 9167). The signatures' row binds part 2 alone,
/// so the caller asks this off the profile and the removal rather than off a failed row.
fn source_keeping<'a>(site: &'static str, bytes: &'a [u8]) -> super::super::attach::Keeping<'a> {
    let signed = site == super::super::config::SIGNATURES_RECORDED;
    super::super::attach::Keeping {
        site,
        name: if signed {
            super::super::attach::SIGNED_ORIGINAL_NAME
        } else {
            super::super::attach::ORIGINAL_NAME
        }
        .to_owned(),
        description: if signed {
            "the signed document this archive was converted from, byte for byte as its \
             signatures were made over it"
        } else {
            "the document this archive was converted from, byte for byte, its permissions \
             dictionary as the producer wrote it"
        }
        .to_owned(),
        bytes,
        media_type: super::super::attach::SIGNED_ORIGINAL_MEDIA_TYPE,
        relationship: super::super::attach::RELATIONSHIP,
    }
}

/// ISO 19005-4 section 6.3.1's `FileAttachment` row: the files its removed annotations named.
///
/// Only where the row failed, so a `FileAttachment` removed for another reason — a flag section
/// 6.3.2 forbids — is not the population. The file's name is §7.11.3's `/UF` where the
/// specification states one and its `/F` otherwise, as `pdf_model::attachment` reads it; one that
/// states neither is filed as `attachment` (`doc/adr/2067` section 4).
///
/// **A file an embedded-file row answers is that row's, not this one's** (`doc/adr/2536`): where
/// ISO 19005-2 section 6.8 or ISO 19005-4 section 6.9 failed at the specification the annotation
/// names, the row removes it, lays it out as pages or derives it, and filing it again here would
/// put back in the name tree the file that row took out.
fn kept_attachments(
    document: &Document,
    failed: &BTreeSet<&'static str>,
    forbidden: Option<&ForbiddenAnnotations>,
    answered_by_their_own_row: Option<&BTreeSet<ObjectId>>,
) -> Vec<super::super::attach::Filing> {
    const SITE: &str = "annotations/file-attachment-only-in-embedded-file-files";
    let Some(forbidden) = forbidden.filter(|_| failed.contains(SITE)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for removed in &forbidden.removed {
        if removed.subtype != "FileAttachment" {
            continue;
        }
        let Some(annotation) = document.get(removed.at).as_dict().cloned() else {
            continue;
        };
        let Some(specification) = annotation.get("FS").cloned() else {
            continue;
        };
        if specification.as_reference().is_some_and(|at| {
            answered_by_their_own_row.is_some_and(|answered| answered.contains(&at))
        }) {
            continue;
        }
        let resolved = document.resolve(&specification);
        let name = match &resolved {
            Object::Dictionary(dict) => ["UF", "F"].iter().find_map(|key| {
                document
                    .get_key(dict, key)
                    .as_string()
                    .map(pdf_syntax::text_string)
                    .filter(|name| !name.is_empty())
            }),
            Object::String(bytes) => Some(pdf_syntax::text_string(bytes)),
            _ => None,
        }
        .unwrap_or_else(|| "attachment".to_owned());
        out.push(super::super::attach::Filing {
            site: SITE,
            annotation: removed.at,
            subtype: "FileAttachment",
            name,
            specification,
        });
    }
    out
}

/// ISO 19005-4 section 6.3.1's Screen and Movie rows at PDF/A-4f and PDF/A-4e: the clip each
/// removed annotation plays, kept as the embedded file it already is (`keep-media = "attach"`).
///
/// The clip is reached by the dictionaries ISO 32000-2 states and no further: a Screen
/// annotation's `/A` (§12.5.6.18) where it is a §12.6.4.14 rendition action, its `/R` a §13.2.3.2
/// media rendition, that rendition's `/C` a media clip — a §13.2.4.3 section's `/D` followed once
/// to the §13.2.4.2 data it narrows — and the data's `/D`; a Movie annotation's `/Movie`
/// dictionary's `/F` (§13.4). Only a specification holding an `/EF` is filed: §13.2.4.2's `/D` may
/// name a file outside this one, and the `/EmbeddedFiles` tree files only what the document holds.
/// A clip the walk does not reach is not filed, and the removal still happens — the poster is
/// what the row's `preserve` keeps, and the report's kept files say which clips came with it.
fn kept_media(
    document: &Document,
    plan: &ArchivePlan,
    failed: &BTreeSet<&'static str>,
    forbidden: Option<&ForbiddenAnnotations>,
) -> Vec<super::super::attach::Filing> {
    let Some(site) = super::super::config::MEDIA_SITES.into_iter().find(|site| {
        failed.contains(site)
            && plan
                .preservations
                .iter()
                .any(|preservation| preservation.site == *site && preservation.keeps_media)
    }) else {
        return Vec::new();
    };
    let Some(forbidden) = forbidden else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for removed in &forbidden.removed {
        let Some((subtype, specification, held)) = played_clip(document, removed) else {
            continue;
        };
        let name = ["UF", "F"]
            .iter()
            .find_map(|key| {
                document
                    .get_key(&held, key)
                    .as_string()
                    .map(pdf_syntax::text_string)
                    .filter(|name| !name.is_empty())
            })
            .unwrap_or_else(|| "media clip".to_owned());
        out.push(super::super::attach::Filing {
            site,
            annotation: removed.at,
            subtype,
            name,
            specification,
        });
    }
    out
}

/// The clip `removed` plays, where it is a Screen or a Movie annotation and [`kept_media`]'s walk
/// reaches a specification holding an `/EF`: the subtype, the specification as the annotation
/// states it, and the specification resolved.
fn played_clip(
    document: &Document,
    removed: &RemovedAnnotation,
) -> Option<(&'static str, Object, Dictionary)> {
    let dictionary = |object: &Object| document.resolve(object).as_dict().cloned();
    let is = |dict: &Dictionary, word: &[u8]| {
        document
            .get_key(dict, "S")
            .as_name()
            .is_some_and(|name| name.as_bytes() == word)
    };
    let annotation = document.get(removed.at).as_dict().cloned()?;
    let (subtype, specification) = match removed.subtype.as_str() {
        "Screen" => {
            let clip = annotation
                .get("A")
                .and_then(dictionary)
                .filter(|action| is(action, b"Rendition"))
                .and_then(|action| action.get("R").and_then(dictionary))
                .filter(|rendition| is(rendition, b"MR"))
                .and_then(|rendition| rendition.get("C").and_then(dictionary));
            let data = clip.and_then(|clip| {
                if is(&clip, b"MCS") {
                    clip.get("D").and_then(dictionary)
                } else {
                    Some(clip)
                }
            });
            (
                "Screen",
                data.filter(|data| is(data, b"MCD"))
                    .and_then(|data| data.get("D").cloned()),
            )
        }
        "Movie" => (
            "Movie",
            annotation
                .get("Movie")
                .and_then(dictionary)
                .and_then(|movie| movie.get("F").cloned()),
        ),
        _ => return None,
    };
    let specification = specification?;
    let held = dictionary(&specification).filter(|spec| spec.get("EF").is_some())?;
    Some((subtype, specification, held))
}

/// The Screen and Movie annotations the part 4 subtype row removes that play a clip this document
/// holds as an embedded file, which [`kept_media`] files where the operator's row asks it to
/// (ADR 6574).
///
/// ISO 19005-4 Annex A.2's row at PDF/A-4f is the one a document fails by holding nothing, and its
/// refusal says the document holds nothing; a document holding such a clip holds a file, and is
/// told which row files it.
pub(super) fn held_clips(
    document: &Document,
    forbidden: Option<&ForbiddenAnnotations>,
) -> Vec<ObjectId> {
    forbidden.map_or_else(Vec::new, |forbidden| {
        forbidden
            .removed
            .iter()
            .filter(|removed| played_clip(document, removed).is_some())
            .map(|removed| removed.at)
            .collect()
    })
}

/// ISO 19005-2 section 6.4.2's row, whose attachment is the XFA resource.
const XFA_REQUIREMENT: &str = "forms/no-xfa-key";

/// The name the XFA resource is filed under.
///
/// Not [`super::super::attach::filed_as`]'s shape, because there is exactly one interactive form
/// dictionary in a document (§7.7.2's Table 28 makes `/AcroForm` one entry) and therefore exactly
/// one resource: a number would name an object the tree does not otherwise mention. The extension
/// is the one §12.7.3's Table 224 names the format by — "whose format shall conform to the Data
/// Package (XDP) Specification" — and is a convention rather than a declaration, which is why the
/// media type says what it says.
const XFA_FILE_NAME: &str = "original-xfa.xdp";

/// Why an XFA resource this conversion cannot reach stops the attachment.
const XFA_NOT_REMOVABLE: &str = "this configuration keeps the XFA resource as an embedded file, \
     and the interactive form dictionary the catalog's AcroForm names is not one this conversion \
     can reach — so there is no resource to keep and the removal beside it does not happen either";

/// What the annotations [`Rewrite::AnnotationFlags`](super::super::rewrite::Rewrite) gives a flags
/// entry draw, which decides whether the `Print` bit it writes prints anything (ADR 4853).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlaglessAnnotations {
    /// There is at least one, and none of them makes a mark on any page.
    MarkNothing,
    /// There is at least one, one of them may mark, and none states an appearance dictionary, at
    /// a target whose base standard is ISO 32000-2: there Table 167 ignores the `Print` flag of
    /// an annotation with no appearance stream (`doc/questions/A2235`, ADR 6198).
    PrintIgnored,
    /// One of them may draw, there are none, or the rewrite was not asked for.
    MayMark,
}

/// What every annotation [`Rewrite::AnnotationFlags`](super::super::rewrite::Rewrite) gives a flags
/// entry draws: [`FlaglessAnnotations::MarkNothing`] where none of them makes a mark on any page, so
/// that the `Print` bit it writes prints nothing (ADR 4853).
///
/// The population is that rewrite's: every annotation a page's `/Annots` names that is not
/// §12.5.6.14's `Popup` and states no integer `/F`. ISO 32000-2 §12.5.3's Table 167 makes `Print`
/// a statement about paper and nothing else, so where none of them draws anything the bit changes
/// nothing a reader shows or prints.
///
/// Where one of them may mark, `print_ignored` asks the second question: whether the base standard
/// is ISO 32000-2, whose Table 167 ends the `Print` entry with "If the annotation does not contain
/// any appearance streams this flag shall be ignored", and none of them states `/AP`. ISO 32000-1's
/// Table 165, PDF/A-2's base, has no such sentence, so `doc/questions/A448`'s loss stands there.
pub(super) fn flagless_annotations(
    document: &Document,
    print_ignored: bool,
) -> FlaglessAnnotations {
    let tree = pdf_model::Pages::new(document);
    let mut reached = false;
    let mut may_mark = false;
    for page in tree.every().into_iter().flatten() {
        let annotations = pdf_model::page_annots(document, &page.dict);
        for entry in annotations.as_array().unwrap_or_default() {
            let resolved = document.resolve(entry);
            let Some(annotation) = resolved.as_dict() else {
                continue;
            };
            let popup = document
                .get_key(annotation, "Subtype")
                .as_name()
                .is_some_and(|name| name.as_bytes() == b"Popup");
            if popup || document.get_key(annotation, "F").as_integer().is_some() {
                continue;
            }
            if !link_marks_nothing(document, annotation) {
                if !print_ignored || !document.get_key(annotation, "AP").is_null() {
                    return FlaglessAnnotations::MayMark;
                }
                may_mark = true;
            }
            reached = true;
        }
    }
    match (reached, may_mark) {
        (false, _) => FlaglessAnnotations::MayMark,
        (true, false) => FlaglessAnnotations::MarkNothing,
        (true, true) => FlaglessAnnotations::PrintIgnored,
    }
}

/// Whether an annotation is a `Link` that ISO 32000-2 says draws nothing.
///
/// A `Link` is the subtype ISO 19005-2 section 6.3.3 and ISO 19005-4 section 6.3.3 exempt from the
/// appearance dictionary, and one stating none is drawn as §12.5.6.5's border alone. Table 166 and
/// Table 168 each state the two ways that border is no mark: a width of 0 — "no border shall be
/// drawn" in Table 168's words, and Table 166's `/Border` array says the same of its third number,
/// with a `/BS` deciding over a `/Border` where both are stated — and a `/C` of no elements, which
/// Table 166 defines as "No colour; transparent". An absent `/C` is neither: the table states no
/// default for it, so this reads such a link as one that may draw.
fn link_marks_nothing(document: &Document, annotation: &Dictionary) -> bool {
    let is_link = document
        .get_key(annotation, "Subtype")
        .as_name()
        .is_some_and(|name| name.as_bytes() == b"Link");
    if !is_link || !document.get_key(annotation, "AP").is_null() {
        return false;
    }
    let transparent = document
        .get_key(annotation, "C")
        .as_array()
        .is_some_and(<[Object]>::is_empty);
    // Table 168's default width is 1, and Table 166's `/Border` default is `[0 0 1]`.
    let width = if let Some(style) = document.get_key(annotation, "BS").as_dict() {
        document.get_key(style, "W").as_number()
    } else {
        document
            .get_key(annotation, "Border")
            .as_array()
            .and_then(|border| {
                border
                    .get(2)
                    .and_then(|width| document.resolve(width).as_number())
            })
    };
    transparent || width == Some(0.0)
}

#[cfg(test)]
mod tests {
    use super::{Spare, streams_numbered};
    use pdf_syntax::Document;
    use pdf_syntax::object::{Dictionary, Name, Object, Stream};
    use std::sync::Arc;

    /// A one-object document, whose only number is 1.
    fn document() -> Document {
        let object = "1 0 obj\n<< /Type /Catalog >>\nendobj\n";
        let head = "%PDF-1.7\n";
        let xref = head.len().saturating_add(object.len());
        let text = format!(
            "{head}{object}xref\n0 2\n0000000000 65535 f \n{:010} 00000 n \n\
             trailer\n<< /Size 2 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            head.len()
        );
        Document::open(text.into_bytes()).expect("the fixture is a valid PDF")
    }

    fn stream(dict: Dictionary, data: &[u8]) -> Object {
        Object::Stream(Arc::new(Stream {
            dict,
            data: data.into(),
            decryption_failed: false,
        }))
    }

    /// §7.3.8.1: a program held directly inside a constructed appearance's font is written as an
    /// object of its own and named by reference, and the appearance itself keeps its body (ADR 1425).
    #[test]
    fn a_stream_inside_a_constructed_appearance_is_given_a_number() {
        let document = document();
        let mut descriptor = Dictionary::new();
        descriptor.insert(
            Name::new(&b"FontFile2"[..]),
            stream(Dictionary::new(), b"program"),
        );
        let mut resources = Dictionary::new();
        resources.insert(Name::new(&b"Font"[..]), Object::Dictionary(descriptor));
        let mut form = Dictionary::new();
        form.insert(Name::new(&b"Resources"[..]), Object::Dictionary(resources));
        let mut spare = Spare::of(&document);
        let mut written = Vec::new();
        let numbered = streams_numbered(&document, &mut spare, &mut written, stream(form, b"q Q"))
            .expect("spare numbers");

        assert_eq!(written.len(), 1, "the program, and only it");
        let (id, program) = &written[0];
        assert_eq!(id.number, 2, "past the document's own numbers");
        assert_eq!(program.as_stream().map(|s| &*s.data), Some(&b"program"[..]));
        let Object::Stream(form) = numbered else {
            panic!("the appearance stays a stream");
        };
        assert_eq!(&*form.data, b"q Q");
        let reference = form
            .dict
            .get("Resources")
            .and_then(Object::as_dict)
            .and_then(|resources| resources.get("Font"))
            .and_then(Object::as_dict)
            .and_then(|descriptor| descriptor.get("FontFile2"))
            .and_then(Object::as_reference);
        assert_eq!(reference, Some(*id));
    }
}
