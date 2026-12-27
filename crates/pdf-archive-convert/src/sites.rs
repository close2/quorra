//! Where each of the lossless rewrites has to reach, read off the validator's own findings.
//!
//! # The class this file is for
//!
//! `doc/pdf-a-mitigations.md` section 13.3 names a class of refusal it calls **owed, not
//! optional**: a requirement refused today although the right answer loses nothing, because
//! nobody has written the rewrite. Every preparation here answers one of those. What they share
//! is a shape — the standard, or a clause of it, says exactly what the corrected value is, and
//! the only question left is *which objects* it goes into.
//!
//! # Why the population is the validator's findings rather than a walk of this converter's
//!
//! [`super::to_unicode`]'s reason, and it is the one that keeps `CLAUDE.md` principle 5 true of
//! this file: `pdf_archive` is the reading of ISO 19005, so which dictionary is a graphics state
//! and which annotation is exempt is its judgement rather than a second reading made here. A
//! findings list is capped (`pdf_archive::Findings`), so a document failing in more places than
//! the cap is one whose rewrite is incomplete — and `doc/adr/0947`'s third stage refuses to write
//! a file that does not conform, which is exactly the net that case needs.
//!
//! # And why a shape the rewrite cannot take is a refusal rather than a partial fix
//!
//! Three of these requirements fail in two shapes, one of which has an answer in the standard and
//! one of which has none — an array of blend modes against a bare name, an appearance
//! subdictionary with an `/AS` against one without, a page's content stream against a form
//! `XObject`'s. `doc/adr/0947`'s first rule is that a decision which cannot be carried out is a
//! refusal rather than a plan, so a document failing in the shape with no answer is refused by
//! the preparation, with the reason the refusal carries.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use pdf_archive::survey::Survey;
use pdf_archive::{Level, Outcome, Part, Target};
use pdf_font::{Code, LoadedFont};
use pdf_model::Pages;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::{Document, Version};

use super::decision::{Because, Losses};
use super::fonts::DirectFonts;
use super::prepare::Spare;
use super::shown_fonts::ShownByObject;
use super::signatures::Site;
use super::to_unicode::beside_encoding::{Otherwise, map_beside};
use super::to_unicode::unknown::UnknownCharacters;

/// The objects one rewrite touches.
///
/// A set rather than a list: a requirement can be reported at one object twice — `/CharSet` and
/// `/CIDSet` in one descriptor, two findings for one annotation — and the rewrite is applied to
/// the object once whatever the findings said.
#[derive(Debug, Default)]
pub(super) struct Sites {
    /// The objects to rewrite, in the source's numbering.
    pub(super) at: BTreeSet<ObjectId>,
    /// The objects among them that are a resource dictionary's `ExtGState` table written as an
    /// object of its own, whose entries are therefore graphics states one level down. Filled only
    /// by [`rendering_intents`].
    pub(super) tables: BTreeSet<ObjectId>,
    /// Whether any of them states a blend mode as a bare name the standard does not define, which
    /// is restated under the loss `content-as-drawn` (`doc/adr/3643`). Filled only by
    /// [`blend_modes`].
    pub(super) bare: bool,
    /// The `/ToUnicode` stream each of them is to name, and the stream, where the rewrite ends an
    /// exemption ISO 19005-2 section 6.2.11.7.2 granted (ADR 4917). Filled only by
    /// [`symbolic_truetype_encodings`].
    pub(super) to_unicode: BTreeMap<ObjectId, (ObjectId, Object)>,
}

/// Every object the requirements' findings name, and whether any place named no object.
///
/// The second half is what separates the two shapes of three of these requirements: a finding
/// whose place is a page rather than an object is inside a content stream, and this verb carries
/// those byte for byte.
///
/// Read from each judgement's [`pdf_archive::Named`] rather than from the places
/// [`Outcome::Failed`] keeps, which are a prefix past thirty-two (trap 289): a remedy handed the
/// prefix restates part of what failed and writes a file failing the row it answered.
///
/// # Errors
///
/// [`CHECKER_CUT_SHORT`] where a requirement named more distinct objects than
/// [`pdf_archive::MAX_NAMED`], so that the set held is itself a prefix.
pub(super) fn objects_named(
    input: &pdf_archive::Report,
    requirements: &[&str],
) -> Result<(BTreeSet<ObjectId>, bool), Because> {
    let mut objects = BTreeSet::new();
    let mut elsewhere = false;
    for judgement in input.failures() {
        if !requirements.contains(&judgement.id) {
            continue;
        }
        if judgement.named.cut_short() {
            return Err(Because::NotBuiltYet(CHECKER_CUT_SHORT));
        }
        objects.extend(judgement.named.objects().iter().copied());
        elsewhere |= judgement.named.elsewhere();
    }
    Ok((objects, elsewhere))
}

/// Every distinct place one failed requirement's findings named, in the order found.
///
/// The population a remedy iterates where the place is more than its object — a page and the
/// entry it failed at, a file specification and the `/EF` key of the failing stream — read from
/// [`pdf_archive::Named::places`] rather than from the places [`Outcome::Failed`] keeps, which are
/// a prefix past thirty-two (trap 289, `doc/adr/2616`). A judgement whose outcome is not a failure
/// has no places.
///
/// # Errors
///
/// [`PLACES_CUT_SHORT`] where the requirement failed at more distinct places than
/// [`pdf_archive::MAX_NAMED`] or past [`pdf_archive::MAX_PLACE_NAME_BYTES`] of their names, so that
/// the list held is itself a prefix.
pub(super) fn places_failed(
    judgement: &pdf_archive::Judgement,
) -> Result<&[pdf_archive::Where], Because> {
    if !matches!(judgement.outcome, Outcome::Failed { .. }) {
        return Ok(&[]);
    }
    if judgement.named.places_cut_short() {
        return Err(Because::NotBuiltYet(PLACES_CUT_SHORT));
    }
    Ok(judgement.named.places())
}

/// Why a remedy over a requirement that failed at more places than the checker holds is refused.
pub(super) const PLACES_CUT_SHORT: &str = "the requirement this remedy answers failed at more \
     distinct places than the checker keeps a list of (pdf_archive::MAX_NAMED, 4096 places, or \
     pdf_archive::MAX_PLACE_NAME_BYTES, a mebibyte of their names), so the places to remedy are \
     not all known and a remedy of those that are would leave the file failing the requirement \
     it answered";

/// Why a rewrite over a requirement that failed at more objects than the checker holds is refused.
pub(super) const CHECKER_CUT_SHORT: &str = "the requirement this rewrite answers failed at more \
     distinct objects than the checker keeps a list of (pdf_archive::MAX_NAMED, 4096), so the \
     objects to rewrite are not all known and a rewrite of those that are would leave the file \
     failing the requirement it answered";

/// The four rendering intents §8.6.5.8 defines, which ISO 19005-2 section 6.2.6 restricts a file
/// to.
pub(super) const RENDERING_INTENTS: [&[u8]; 4] = [
    b"RelativeColorimetric",
    b"AbsoluteColorimetric",
    b"Perceptual",
    b"Saturation",
];

/// The name §8.6.5.8 says a processor uses for any other.
pub(super) const RELATIVE_COLORIMETRIC: &[u8] = b"RelativeColorimetric";

/// Why an inline image's rendering intent is not restated.
const INLINE_IMAGE_INTENT: &str = "a rendering intent this file states is an inline image's \
     Intent entry, which is written inside the content stream that draws the image. §8.6.5.8 \
     says what a processor does with a name it does not recognise, so the answer is known — but \
     writing it down means editing the producer's page, and ADR 0816's fence is where that \
     stops. The same name in a graphics state's RI entry or an image XObject's Intent entry is \
     an object and is restated";

/// Every graphics state and image `XObject` whose rendering intent is to be restated.
///
/// ISO 19005-2 section 6.2.6. The population is the validator's, and the one shape it reports
/// that this rewrite cannot reach is an inline image — whose `/Intent` is content-stream bytes.
///
/// **The validator's set is a prefix when the requirement names more objects than
/// [`pdf_archive::MAX_NAMED`]**, and a rewrite gated on a prefix restates the first few and leaves
/// the rest failing. Then the sites are found structurally, by the validator's own rule for what
/// a graphics state is (§8.4.5's `ExtGState` table, or a dictionary typed `ExtGState`) and for
/// which dictionary is an image (§8.9.5.1): [`GraphicsStateReach`]. An object that is neither
/// is not a site, so a `/RI` that is not a graphics state's (a push button's `/MK` states one in
/// Table 192, as its rollover icon) is left as the producer wrote it (`doc/adr/2535`).
pub(super) fn rendering_intents(
    document: &Document,
    input: &pdf_archive::Report,
) -> Result<Sites, Because> {
    const REQUIREMENT: &str = "graphics/rendering-intent-entries-name-one-of-four";
    let named = input
        .failures()
        .find(|judgement| judgement.id == REQUIREMENT)
        .map(|judgement| &judgement.named);
    if named.is_some_and(pdf_archive::Named::elsewhere) {
        return Err(Because::TheFence(INLINE_IMAGE_INTENT));
    }
    let mut at: BTreeSet<ObjectId> = named.map_or_default(|named| named.objects().clone());
    let mut tables = BTreeSet::new();
    if named.is_some_and(pdf_archive::Named::cut_short) {
        let reach = GraphicsStateReach::of(document);
        at.extend(reach.sites);
        tables = reach.tables;
    }
    Ok(Sites {
        at,
        tables,
        ..Sites::default()
    })
}

/// The objects that can state a graphics state's `/RI` or an image's `/Intent`, found by walking
/// the document the way `pdf_archive` does.
#[derive(Default)]
struct GraphicsStateReach {
    /// Every object that is, or holds directly, a graphics state or an image dictionary.
    sites: BTreeSet<ObjectId>,
    /// The `ExtGState` tables that are objects of their own.
    tables: BTreeSet<ObjectId>,
}

impl GraphicsStateReach {
    /// Walks every cross-referenced object once, references not followed.
    fn of(document: &Document) -> Self {
        let mut reach = Self::default();
        for number in document.xref().object_numbers() {
            let id = document.defined_id(number);
            reach.walk(document, id, &document.get(id), 0);
        }
        reach
    }

    /// One object's own structure and the dictionaries written inside it.
    fn walk(&mut self, document: &Document, id: ObjectId, object: &Object, depth: usize) {
        if depth >= MAX_ENTRY_DEPTH {
            return;
        }
        let deeper = depth.saturating_add(1);
        let dict = match object {
            Object::Array(items) => {
                for item in items.iter() {
                    self.walk(document, id, item, deeper);
                }
                return;
            }
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            _ => return,
        };
        let named = |key: &str, value: &[u8]| {
            document
                .get_key(dict, key)
                .as_name()
                .is_some_and(|name| name.as_bytes() == value)
        };
        if named("Type", b"ExtGState") || named("Subtype", b"Image") {
            self.sites.insert(id);
        }
        if dict.get("ExtGState").is_some() {
            self.sites.insert(id);
            if let Some(table) = dict.get("ExtGState").and_then(Object::as_reference) {
                self.tables.insert(table);
                self.sites.insert(table);
            }
            if let Object::Dictionary(table) = document.get_key(dict, "ExtGState") {
                self.sites
                    .extend(table.iter().filter_map(|(_, entry)| entry.as_reference()));
            }
        }
        for (_, value) in dict.iter() {
            self.walk(document, id, value, deeper);
        }
    }
}

/// Why a blend mode that is neither a name nor an array of names, or that the validator found
/// somewhere this walk does not reach, is not restated.
const BLEND_MODE_NOT_A_NAME: &str = "this file sets a blend mode that is neither a name nor an \
     array of names, or the validator found it somewhere this conversion's walk of the objects \
     does not reach, so there is no name to restate as Normal";

/// The two requirements whose subject is a `/BM` entry.
const BLEND_MODE_REQUIREMENTS: [&str; 2] = [
    "graphics/graphics-state-blend-modes-are-defined",
    "graphics/annotation-blend-modes-are-defined",
];

/// Every dictionary whose `/BM` is to be restated as `Normal`.
///
/// ISO 19005-2 section 6.2.10, ISO 19005-4 section 6.2.9, and the split
/// `doc/pdf-a-mitigations.md` section 4.6 makes: the array half has the standard's own answer
/// behind it, and the bare-name half has this reader's, which draws such a name as `Normal`
/// (`doc/adr/3643`); [`Sites::bare`] says the second was found, so the row costs `content-as-drawn`.
pub(super) fn blend_modes(
    document: &Document,
    input: &pdf_archive::Report,
) -> Result<Sites, Because> {
    let (named, in_content) = objects_named(input, &BLEND_MODE_REQUIREMENTS)?;
    if in_content {
        return Err(Because::NotBuiltYet(BLEND_MODE_NOT_A_NAME));
    }
    let mut at = BTreeSet::new();
    let mut bare = false;
    for id in named {
        let mut shapes = BlendModes::default();
        shapes.of(document, &document.get(id), 0);
        if shapes.other {
            return Err(Because::NotBuiltYet(BLEND_MODE_NOT_A_NAME));
        }
        if !shapes.array && !shapes.bare {
            // The validator recorded a failure this walk does not find, which is a disagreement
            // about where the entry is rather than about what it says. Refusing is the only
            // honest answer: writing nothing and calling the requirement answered would leave
            // `doc/adr/0947`'s third stage to discover it.
            return Err(Because::NotBuiltYet(BLEND_MODE_NOT_A_NAME));
        }
        bare |= shapes.bare;
        at.insert(id);
    }
    Ok(Sites {
        at,
        bare,
        ..Sites::default()
    })
}

/// Which shapes of failing `/BM` one object holds.
///
/// The two are answered together and by one walk, because the *object* is what the validator
/// names and a single object can hold several graphics states — a resource dictionary written
/// directly inside a page is the standing case, and it is why neither question can be asked of
/// the object's top-level dictionary alone.
#[derive(Debug, Default)]
struct BlendModes {
    /// Whether an array naming no defined mode is anywhere inside it.
    array: bool,
    /// Whether a bare name the standard does not define is anywhere inside it.
    bare: bool,
    /// Whether a value that is neither a name nor an array is anywhere inside it.
    other: bool,
}

impl BlendModes {
    /// One value's own tree, references not followed.
    ///
    /// Not followed because the validator does not follow them either: a graphics state written
    /// as its own object is reported at that object and gets its own answer.
    fn of(&mut self, document: &Document, value: &Object, depth: usize) {
        if depth >= MAX_ENTRY_DEPTH {
            return;
        }
        let deeper = depth.saturating_add(1);
        let dict = match value {
            Object::Array(items) => {
                for item in items.iter() {
                    self.of(document, item, deeper);
                }
                return;
            }
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            _ => return,
        };
        if dict.get("BM").is_some() {
            match document.get_key(dict, "BM") {
                Object::Array(names) => {
                    if !names
                        .iter()
                        .any(|name| is_blend_mode(&document.resolve(name)))
                    {
                        self.array = true;
                    }
                }
                Object::Name(name) => {
                    if !BLEND_MODES.contains(&name.as_bytes()) {
                        self.bare = true;
                    }
                }
                _ => self.other = true,
            }
        }
        for (_, item) in dict.iter() {
            self.of(document, item, deeper);
        }
    }
}

/// How deep inside one object an entry these rewrites are about is looked for.
///
/// `pdf_archive`'s own `MAX_DEPTH` for the same walk, so that neither crate reaches a dictionary
/// the other passed over.
pub(super) const MAX_ENTRY_DEPTH: usize = 32;

/// The blend modes §11.3.5's Tables 134 and 135 define, `Compatible` among them.
pub(super) const BLEND_MODES: [&[u8]; 17] = [
    b"Normal",
    b"Compatible",
    b"Multiply",
    b"Screen",
    b"Overlay",
    b"Darken",
    b"Lighten",
    b"ColorDodge",
    b"ColorBurn",
    b"HardLight",
    b"SoftLight",
    b"Difference",
    b"Exclusion",
    b"Hue",
    b"Saturation",
    b"Color",
    b"Luminosity",
];

/// Whether a value names one of them.
pub(super) fn is_blend_mode(value: &Object) -> bool {
    value
        .as_name()
        .is_some_and(|name| BLEND_MODES.contains(&name.as_bytes()))
}

/// The dictionary of an object, whether it is a dictionary or a stream.
pub(super) fn dictionary_of(object: &Object) -> Option<&Dictionary> {
    match object {
        Object::Dictionary(dict) => Some(dict),
        Object::Stream(stream) => Some(&stream.dict),
        _ => None,
    }
}

/// Why an appearance subdictionary with no `/AS` is not collapsed.
const NO_APPEARANCE_STATE: &str = "this annotation's normal appearance is a subdictionary of \
     appearance states, which ISO 19005 admits only for a button widget, and the annotation \
     states no AS entry selecting one of them. §12.5.2's Table 166 makes AS what selects the \
     applicable stream, so where it is there the collapse writes down the reader's own choice — \
     and where it is not, nothing in the file says which state the document is in, and choosing \
     one is doc/questions/A48's forbidden half";

/// Why an appearance dictionary with no normal appearance is not given one.
const NO_NORMAL_APPEARANCE: &str = "this annotation's appearance dictionary states no N entry, \
     which ISO 32000-2's Table 170 requires as the annotation's normal appearance and which ISO \
     19005 requires to be the one entry such a dictionary holds. The file states no appearance to \
     move there, and writing one would be drawing the annotation for its producer";

/// Why an `/AS` naming no entry of its subdictionary is not collapsed.
const STATE_NOT_HELD: &str = "this annotation's normal appearance is a subdictionary of \
     appearance states and its AS entry names a state the subdictionary does not hold. Table \
     166 makes AS what selects the applicable stream, and here it selects none, so the file states \
     no appearance for the state the annotation is in; choosing another of its states is \
     doc/questions/A48's forbidden half";

/// Why a button whose states name no stream is not written drawing nothing.
const NO_NUMBER_FOR_NOTHING_DRAWN: &str = "this button widget's normal appearance is a \
     subdictionary that defines no appearance stream for any state it names, so it is written as \
     one stream drawing nothing under each of those names, and no unused object number was found \
     to give that stream";

/// Why an appearance the validator reported in a shape no annotation has is not collapsed.
const NOT_AN_APPEARANCE: &str = "the validator reported a normal appearance that this \
     conversion does not find as an annotation dictionary whose N is a stream or a subdictionary \
     of streams - the finding names no object, the object is no dictionary, or N or the entry its \
     AS selects is some other kind of object - so there is no stream for the collapse to name";

/// Why a normal appearance written directly inside its dictionary is not given an object.
const NO_NUMBER_FOR_THE_APPEARANCE: &str = "this annotation's normal appearance stream is \
     written directly inside a dictionary rather than as an object of its own, and no unused \
     object number was found to give it one, which the subdictionary written in its place has to \
     refer to";

/// Why a check box's or a radio button's single normal appearance stream is not wrapped.
const A_STATE_WOULD_BE_A_VALUE: &str = "this widget belongs to a check box or a radio button \
     field and its normal appearance is a single stream, where ISO 19005 requires a button \
     widget's N to be a subdictionary of appearance states, and the widget states no state of its \
     own: no AS, and no V of a field that is this widget alone. §12.7.5.2.3 makes such a field's \
     states Off and the name of its on state, so the one name the subdictionary would hold says \
     which value the field has, and choosing it would be this conversion's choice. Where the \
     widget states its state, its single stream is written under that name (doc/adr/6797), and a \
     push button's under a name nothing reads (doc/adr/2319)";

/// The appearance state a push button's single normal appearance is written under.
///
/// ISO 19005-2 section 6.3.3 and ISO 19005-4 section 6.3.3 require a button widget's `/N` to be
/// a subdictionary, `TechNote 0010`'s A012 a push button's included, and §12.5.2's Table 166
/// requires the `/AS` that selects from it. §12.7.5.2.2 gives a push button no value, so nothing
/// in the file or the standard names its one state; the name chosen is §12.5.5's own word for the
/// appearance it holds, and it decides nothing a reader draws, since `/AS` selects that one
/// stream and no other entry refers to it (`doc/adr/2319`).
pub(super) const PUSH_BUTTON_STATE: &[u8] = b"Normal";

/// §12.7.4.1's field flags, the push-button bit: Table 229's bit position 17.
const PUSH_BUTTON_FLAG: i64 = 1 << 16;

/// Whether this widget's field is a push button: Table 229's bit 17, read through §12.7.4.1's
/// inheritable `/Ff` exactly as [`appearance_states`] reads it.
///
/// The caller has already found the field type to be `Btn`; this answers which of §12.7.5.2.1's
/// three kinds it is, and only a push button retains no value for a state name to stand for.
pub(super) fn push_button(document: &Document, widget: &Dictionary) -> bool {
    inherited_field_entry(document, widget, "Ff")
        .as_integral()
        .is_some_and(|flags| flags & PUSH_BUTTON_FLAG != 0)
}

/// The appearance state a check box's or a radio button's widget states it is in, where it states
/// one.
///
/// ISO 32000-2 §12.7.5.2.3 makes the field's `/V` the name that selects the appearance and adds:
///
/// > The value of the V key shall also be the value of the AS key. If they are not equal, then the
/// > value of the AS key shall be used instead of the V key to determine which appearance to use.
///
/// So the widget's own `/AS` names its state first. Where it states none, a `/V` the widget holds
/// itself is the value of a field that is this widget alone (§12.7.4.1), and names its state as
/// well. A `/V` inherited from a parent does not: §12.7.5.2.4 gives each of a radio button's
/// widgets an on state of its own and the parent's value names one of them, so it says nothing of
/// which state this widget is in. A single stream written under the state found draws what it drew,
/// since §12.5.5 draws a single stream whatever the state (ADR 6797).
fn toggle_state(document: &Document, widget: &Dictionary) -> Option<Vec<u8>> {
    let state = document.get_key(widget, "AS");
    let state = if matches!(state, Object::Null) {
        document.get_key(widget, "V")
    } else {
        state
    };
    state.as_name().map(|name| name.as_bytes().to_vec())
}

/// A field entry on this dictionary or inherited up its `/Parent` chain (§12.7.4.1), or `Null`.
fn inherited_field_entry(document: &Document, dict: &Dictionary, key: &str) -> Object {
    let mut current = dict.clone();
    for _ in 0..MAX_ENTRY_DEPTH {
        let value = document.get_key(&current, key);
        if !matches!(value, Object::Null) {
            return value;
        }
        let parent = document.get_key(&current, "Parent");
        let Some(parent) = parent.as_dict() else {
            return Object::Null;
        };
        current = parent.clone();
    }
    Object::Null
}

/// The appearances an annotation's own `/AS` entry selects.
///
/// ISO 19005-2 section 6.3.3 and ISO 19005-4 section 6.3.3.
#[derive(Debug, Default)]
pub(super) struct AppearanceStates {
    /// The stream each annotation's `/AP` `/N` is to name, in the source's numbering.
    pub(super) at: BTreeMap<ObjectId, ObjectId>,
    /// The streams this conversion copies out of a subdictionary that held them directly.
    pub(super) written: Vec<(ObjectId, Object)>,
    /// The button widgets whose single normal appearance stream is written as a subdictionary
    /// holding it alone, each with that stream, in the source's numbering, and the state it is
    /// written under: [`PUSH_BUTTON_STATE`] for a push button (`doc/adr/2319`), and for a check
    /// box or a radio button the state the widget states ([`toggle_state`], ADR 6797).
    pub(super) wrapped: BTreeMap<ObjectId, (ObjectId, Vec<u8>)>,
    /// The annotations whose `/AP` is a dictionary stating no entry, which loses the key.
    ///
    /// §12.5.5's Table 170 names the three entries an appearance dictionary holds and requires
    /// `/N`; one holding none of them — no key at all, or only keys §7.3.7 reads as absent
    /// because their value is null ([`pdf_archive::states_an_appearance`]) — describes no
    /// appearance, which is what an annotation with no `/AP` describes too, so taking the key
    /// away restates what the file holds rather than choosing a picture (`doc/adr/2752`). What the annotation then owes is the other row's:
    /// Table 166 and both parts' section 6.3.3 exempt a `Link`, a `Popup` and, at part 4, a
    /// `Projection`, and every other subtype is in the population
    /// `pdf_archive::annotations_without_an_appearance` already reads it into.
    pub(super) emptied: BTreeSet<ObjectId>,
    /// The button widgets whose `/N` subdictionary maps no state to an appearance stream, each
    /// with the one stream drawing nothing that every state it names is written as, and those
    /// names, in the source's numbering (ADR 3461).
    pub(super) blank: BTreeMap<ObjectId, (ObjectId, Vec<Vec<u8>>)>,
    /// The annotations whose appearance dictionary selects no stream ([`selects_no_appearance`]),
    /// each with the one stream drawing nothing its `/AP` is written as, `<< /N s >>`, in the
    /// source's numbering (Q2328 option c, ADR 7093).
    pub(super) unselected: BTreeMap<ObjectId, ObjectId>,
}

/// Why an annotation whose appearance dictionary selects nothing is not written drawing nothing.
const NO_NUMBER_FOR_THE_UNSELECTED: &str = "this annotation's appearance dictionary selects no \
     appearance stream, so it is written as one stream drawing nothing, which is what this reader \
     draws for it, and no unused object number was found to give that stream";

/// Whether an annotation's appearance dictionary selects no stream, so that this reader draws
/// nothing for it and what a conversion writes for it is that nothing (Q2328 option c, ADR 7093).
///
/// ISO 32000-2 §12.5.2's Table 166 gives `/AS` as
///
/// > (Required if the appearance dictionary AP contains one or more subdictionaries; PDF 1.2) The
/// > annotation's appearance state , which selects the applicable appearance stream from an
/// > appearance subdictionary (see 12.5.5, "Appearance streams").
///
/// and §12.5.5's Table 170 gives `/N` as
///
/// > (Required) The annotation's normal appearance.
///
/// Three shapes break one of the two, and in each `pdf_model::annotation` draws nothing. §12.5.5:
///
/// > PDF processors shall also attempt to provide reasonable behaviour (such as displaying
/// > nothing) if an annotation's AS entry designates an appearance state for which no appearance
/// > is defined in the appearance dictionary.
///
/// - `/N` is a subdictionary and `/AS` names a state it does not hold — that sentence's own case;
/// - `/N` is a subdictionary and no `/AS` names a state — drawn as the same nothing and reported
///   as a broken requirement (ADR 3416);
/// - the dictionary states no `/N` — and then only where the viewer's own construction for the
///   subtype draws no mark (`pdf_model::appearance::for_annotation`), since that construction is
///   what the window shows where it draws one, and that case is not this one.
///
/// **A button widget is never this case.** ISO 19005 section 6.3.3 requires its `/N` to be a
/// subdictionary, so `<< /N s >>` would not conform, and its states are its field's value
/// (§12.7.5.2.3), which ADR 6797 and ADR 3461 answer on their own terms.
pub(super) fn selects_no_appearance(document: &Document, annotation: &Dictionary) -> bool {
    if button_widget(document, annotation) {
        return false;
    }
    let appearance = document.get_key(annotation, "AP");
    let Some(appearance) = appearance.as_dict() else {
        return false;
    };
    // A dictionary stating no entry at all is taken away instead (`doc/adr/2752`).
    if !pdf_archive::states_an_appearance(document, annotation) {
        return false;
    }
    // §7.3.10 reads a reference to an undefined object as one to null, and §7.3.7 an entry whose
    // value is null as no entry, so an `N` naming object 0 states none.
    let normal = appearance
        .get("N")
        .map(|normal| document.resolve(normal))
        .filter(|normal| !matches!(normal, Object::Null));
    let Some(normal) = normal else {
        return pdf_model::appearance::for_annotation(document, annotation)
            .is_none_or(|written| !written.drawn);
    };
    // A stream is the one appearance itself, which needs no state to select it (§12.5.5); only a
    // dictionary that is not a stream is a subdictionary of states.
    let Object::Dictionary(states) = &normal else {
        return false;
    };
    // §7.3.5 resolves a name by its bytes, so the lookup is byte-exact.
    document
        .get_key(annotation, "AS")
        .as_name()
        .is_none_or(|state| states.get_by_name(state).is_none())
}

/// The most annotations [`unselected_history`] names one by one.
const MOST_UNSELECTED_NAMED: usize = 20;

/// The `xmpMM:History` entry naming each annotation whose appearance dictionary selects no
/// stream and is written drawing nothing, with what its dictionary held: `None` where there is
/// none (ADR 7093).
///
/// The entry is where the file keeps what the producer wrote after the streams go — the states the
/// subdictionary named and the `/AS` that selected none of them — as the halftone entry keeps a
/// halftone's name (`doc/adr/2693`).
pub(super) fn unselected_history(
    document: &Document,
    input: &pdf_archive::Report,
) -> Option<String> {
    let (named, _) = objects_named(input, &["annotations/normal-appearance-shape"]).ok()?;
    let unselected: Vec<(ObjectId, String)> = named
        .into_iter()
        .filter_map(|id| {
            let resolved = document.get(id);
            let annotation = dictionary_of(&resolved)?;
            selects_no_appearance(document, annotation)
                .then(|| (id, held_appearances(document, annotation)))
        })
        .collect();
    if unselected.is_empty() {
        return None;
    }
    let citation = input
        .failures()
        .find(|judgement| judgement.id == "annotations/normal-appearance-shape")
        .map_or("", |judgement| judgement.citation.as_str());
    let mut out = format!(
        "{citation}: {} annotation(s) whose appearance dictionary selects no stream written \
         drawing nothing, the appearances nothing selected removed; loss {}",
        unselected.len(),
        super::Loss::UnselectedAppearance.word()
    );
    for (index, (id, held)) in unselected.iter().take(MOST_UNSELECTED_NAMED).enumerate() {
        let lead = if index == 0 { ": " } else { "; " };
        let _ = write!(
            out,
            "{lead}annotation {} {} R ({held})",
            id.number, id.generation
        );
    }
    if unselected.len() > MOST_UNSELECTED_NAMED {
        let _ = write!(
            out,
            "; and {} more",
            unselected.len().saturating_sub(MOST_UNSELECTED_NAMED)
        );
    }
    Some(out)
}

/// What an annotation's appearance dictionary held, in a few words for its history entry: its
/// subtype, the states its `/N` named, its `/AS`, and its other entries.
fn held_appearances(document: &Document, annotation: &Dictionary) -> String {
    let name = |object: &Object| object.as_name().map(Name::escaped);
    let subtype = name(&document.get_key(annotation, "Subtype")).unwrap_or_default();
    let mut parts = vec![subtype];
    let appearance = document.get_key(annotation, "AP");
    if let Some(appearance) = appearance.as_dict() {
        if let Some(normal) = appearance.get("N").map(|normal| document.resolve(normal))
            && let Object::Dictionary(states) = &normal
        {
            let names: Vec<String> = states.iter().map(|(state, _)| state.escaped()).collect();
            parts.push(if names.is_empty() {
                "N states none".to_owned()
            } else {
                format!("N states {}", names.join(" "))
            });
        } else {
            parts.push("no N".to_owned());
        }
        let others: Vec<String> = appearance
            .iter()
            .filter(|(key, _)| key.as_bytes() != b"N")
            .map(|(key, _)| key.escaped())
            .collect();
        if !others.is_empty() {
            parts.push(format!("also {}", others.join(" ")));
        }
    }
    parts.push(
        name(&document.get_key(annotation, "AS"))
            .map_or_else(|| "no AS".to_owned(), |state| format!("AS {state}")),
    );
    parts.join(", ")
}

/// Whether an annotation is a widget of a button field (§12.7.5.2, `/FT /Btn`, inheritable).
fn button_widget(document: &Document, annotation: &Dictionary) -> bool {
    document
        .get_key(annotation, "Subtype")
        .as_name()
        .is_some_and(|subtype| subtype.as_bytes() == b"Widget")
        && inherited_field_entry(document, annotation, "FT")
            .as_name()
            .is_some_and(|kind| kind.as_bytes() == b"Btn")
}

/// Every annotation whose normal appearance is to be collapsed to the state it selects.
pub(super) fn appearance_states(
    document: &Document,
    input: &pdf_archive::Report,
    spare: &mut Spare,
) -> Result<AppearanceStates, Because> {
    let (named, elsewhere) = objects_named(input, &["annotations/normal-appearance-shape"])?;
    if elsewhere {
        return Err(Because::NotBuiltYet(NOT_AN_APPEARANCE));
    }
    let mut found = AppearanceStates::default();
    for id in named {
        let resolved = document.get(id);
        let annotation = dictionary_of(&resolved).ok_or(Because::NotBuiltYet(NOT_AN_APPEARANCE))?;
        let states = document.get_key(annotation, "AP");
        if states.as_dict().is_some() && !pdf_archive::states_an_appearance(document, annotation) {
            found.emptied.insert(id);
            continue;
        }
        // Q2328 option c: the nothing this reader draws for a dictionary selecting no stream is
        // what is written, at the loss `unselected-appearance` (ADR 7093).
        if selects_no_appearance(document, annotation) {
            let stream = spare
                .take(document)
                .ok_or(Because::NotBuiltYet(NO_NUMBER_FOR_THE_UNSELECTED))?;
            found
                .written
                .push((stream, super::prepare::nothing_drawn(document, annotation)));
            found.unselected.insert(id, stream);
            continue;
        }
        let normal = states
            .as_dict()
            .and_then(|appearance| appearance.get("N"))
            .cloned()
            // §7.3.10 reads a reference to an undefined object as one to null, and §7.3.7 an
            // entry whose value is null as no entry, so an `N` naming object 0 states none.
            .filter(|normal| !matches!(document.resolve(normal), Object::Null))
            .ok_or(Because::NotBuiltYet(NO_NORMAL_APPEARANCE))?;
        let button = button_widget(document, annotation);
        // A subdictionary that defines no stream for any state is drawn as nothing whichever state
        // `/AS` selects, or none, so each state it names is written drawing nothing (ADR 3461).
        if button && let Some(named) = states_naming_no_stream(document, &normal) {
            let stream = spare
                .take(document)
                .ok_or(Because::NotBuiltYet(NO_NUMBER_FOR_NOTHING_DRAWN))?;
            found
                .written
                .push((stream, super::prepare::nothing_drawn(document, annotation)));
            found.blank.insert(id, (stream, named));
            continue;
        }
        if button && matches!(document.resolve(&normal), Object::Stream(_)) {
            let state = if push_button(document, annotation) {
                PUSH_BUTTON_STATE.to_vec()
            } else {
                toggle_state(document, annotation)
                    .ok_or(Because::NotBuiltYet(A_STATE_WOULD_BE_A_VALUE))?
            };
            let stream = match &normal {
                Object::Reference(at) => *at,
                direct => {
                    let at = spare
                        .take(document)
                        .ok_or(Because::NotBuiltYet(NO_NUMBER_FOR_THE_APPEARANCE))?;
                    found.written.push((at, direct.clone()));
                    at
                }
            };
            found.wrapped.insert(id, (stream, state));
            continue;
        }
        let states = document.resolve(&normal);
        let states = states
            .as_dict()
            .ok_or(Because::NotBuiltYet(NOT_AN_APPEARANCE))?;
        // §7.3.5 resolves a name by its bytes, so the lookup is byte-exact: an `/AS` whose name
        // is not valid UTF-8 selects the entry spelled with those same bytes and nothing else.
        let state = document
            .get_key(annotation, "AS")
            .as_name()
            .ok_or(Because::NotBuiltYet(NO_APPEARANCE_STATE))?
            .clone();
        let selected = states
            .get_by_name(&state)
            .ok_or(Because::NotBuiltYet(STATE_NOT_HELD))?
            .clone();
        // §12.5.5's subdictionary holds appearance streams, and a stream is an indirect object,
        // so the usual shape is a reference this rewrite can simply name. A subdictionary whose
        // entry is a stream some other object already holds is copied to an object of its own
        // rather than being left unreferenced.
        let stream = match &selected {
            Object::Reference(at) if matches!(document.get(*at), Object::Stream(_)) => *at,
            Object::Stream(_) => {
                let at = spare
                    .take(document)
                    .ok_or(Because::NotBuiltYet(NO_NUMBER_FOR_THE_APPEARANCE))?;
                found.written.push((at, selected.clone()));
                at
            }
            _ => return Err(Because::NotBuiltYet(NOT_AN_APPEARANCE)),
        };
        found.at.insert(id, stream);
    }
    Ok(found)
}

/// The states a button widget's `/N` subdictionary names, where it maps none of them to an
/// appearance stream.
///
/// ISO 32000-2 §12.5.5 defines the subdictionary by its values:
///
/// > In the latter case, the subdictionary shall define multiple appearance streams corresponding
/// > to different appearance states of the annotation.
///
/// One whose every value is something other than a stream (`issue15557`'s `/Yes` and `/Off`, each
/// the *name* `null`) defines no appearance for any state, so a reader draws nothing whichever
/// state `/AS` selects — and nothing where it selects none, which Table 166's `/AS` is required to
/// do and this viewer says so of. A null value is §7.3.7's absent entry and names no state; a
/// subdictionary holding only those names none and is left to the rows about an appearance being
/// present (`doc/adr/3374`).
fn states_naming_no_stream(document: &Document, normal: &Object) -> Option<Vec<Vec<u8>>> {
    // A stream's own dictionary is no subdictionary of states, so only a dictionary is read.
    let Object::Dictionary(states) = document.resolve(normal) else {
        return None;
    };
    let mut named = Vec::new();
    for (state, value) in states.iter() {
        match document.resolve(value) {
            Object::Stream(_) => return None,
            Object::Null => {}
            _ => named.push(state.as_bytes().to_vec()),
        }
    }
    (!named.is_empty()).then_some(named)
}

/// The `/Resources` each page with none of its own is to be given.
#[derive(Debug, Default)]
pub(super) struct PageResources {
    /// The value to write, per page object, in the source's numbering.
    pub(super) at: BTreeMap<ObjectId, Object>,
    /// The boxes to write on each page whose boundary this reader could not read, each the
    /// rectangle the page was drawn with (`boxes_as_drawn`, `doc/adr/3559`).
    pub(super) boxes: BTreeMap<ObjectId, Vec<(&'static str, Object)>>,
}

/// The requirement [`page_resources`] answers at a page's own content stream.
pub(super) const EXPLICIT_RESOURCES: &str =
    "graphics/content-streams-have-an-explicit-resources-dictionary";

/// How many bytes of inherited resource dictionaries one conversion copies onto pages.
///
/// A dictionary written directly inside a page tree node is given a number before anything here is
/// asked (`super::numbered`), and its pages then share the one object. Where that pass could not
/// write the source again, a page cannot name the dictionary, so each page given it carries a copy,
/// and a node over many pages multiplies the output by them.
/// The same figure as `super::reader_resources::MAX_COPIED_BYTES` for the copies of forms, and
/// for the same reason: it is far above what a document of honest size copies, and below what a
/// hostile tree of one large direct dictionary over a hundred thousand pages would.
const MAX_COPIED_BYTES: usize = 32 << 20;

/// What one value of a copied dictionary costs [`MAX_COPIED_BYTES`], beside its own bytes.
///
/// An `Object` held in a `BTreeMap` node and the bytes the writer spends on its delimiters: an
/// estimate that keeps a dictionary of many small values from passing as free.
const VALUE_WEIGHT: usize = 48;

/// Why the pages inheriting a direct dictionary were not given their copies.
const COPIES_OVER_BUDGET: &str = "pages of this file that name resources state none of their \
     own and inherit a resources dictionary written directly inside a node of the page tree, \
     which a page cannot name and so is given as a copy, because this file could not be written \
     again with the dictionary an object of its own; the copies together would pass the 32 MiB this \
     conversion writes of them";

/// Why the pages inheriting a direct dictionary were not given a default colour space.
const DEFAULTS_OVER_BUDGET: &str = "a default colour space has to be written into each page's own \
     resources dictionary, and pages of this file state none of their own and inherit one written \
     directly inside a node of the page tree, which a page cannot name and so is given as a copy, \
     because this file could not be written again with the dictionary an object of its own; the \
     copies together would pass the 32 MiB this conversion writes of them";

/// Every page that is to be given the resources dictionary it already inherits.
///
/// ISO 19005-2 section 6.2.2, ISO 19005-4 section 6.2.2, as `TechNote 0010`'s A003 reads the
/// phrase *explicitly associated*.
///
/// **The pages are the requirement's whole population, read from the survey** — every page
/// content stream it opened that named a resource and was read against an inherited dictionary,
/// which is the predicate's own condition in `pdf_archive`'s graphics table. The report's places
/// are a prefix past thirty-two (`pdf_archive::Findings`), and a site that read them as the set
/// gave thirty-two pages their dictionary and wrote a file failing the requirement it answered
/// (`doc/adr/2602`). Where the survey stopped at one of its bounds, the pages past it are not
/// known, so every page stating no `/Resources` is given what it inherits: §7.7.3.4 already puts
/// that value in force, so writing it on a page that names no resource changes nothing any name
/// resolves to.
///
/// Each page tree node is read once whatever the pages beneath it (`MemoisedInheritance`), and
/// the pages once, by [`Pages::every`], since a lookup per page is quadratic in a wide tree
/// (`doc/adr/1953`).
///
/// # Errors
///
/// [`COPIES_OVER_BUDGET`] where the copies of directly inherited dictionaries would pass
/// [`MAX_COPIED_BYTES`].
pub(super) fn page_resources(
    document: &Document,
    input: &pdf_archive::Report,
    survey: Option<&Survey>,
) -> Result<PageResources, Because> {
    let mut found = PageResources::default();
    let explicit = input
        .failures()
        .any(|judgement| judgement.id == EXPLICIT_RESOURCES);
    // The pages whose ancestry states no `/Resources` at all, which Table 31 requires and the
    // reader logged (`model/resources-absent`): section 5.1's half of the same rewrite, given the
    // empty dictionary Table 31 names for a page needing none (ADR 3543).
    let absent = resources_absent(document);
    found.boxes = boxes_as_drawn(document);
    if !explicit && absent.is_empty() {
        return Ok(found);
    }
    // A page's own `/Contents` is the one content stream the survey opens with no object beside
    // it; every other is a form `XObject`, a tiling pattern or a Type 3 glyph procedure, which
    // `super::reader_resources::assign` answers.
    let every_page = survey.is_none_or(Survey::stopped_short);
    let pages: BTreeSet<usize> = survey.map_or_default(|survey| {
        survey
            .opened_streams()
            .iter()
            .filter(|opened| opened.object.is_none() && opened.referenced && !opened.own_resources)
            .map(|opened| opened.page)
            .collect()
    });
    let mut inheritance = MemoisedInheritance::new(document);
    let mut copied = 0_usize;
    for (index, page) in Pages::new(document).every().into_iter().enumerate() {
        let Some(page) = page else {
            continue;
        };
        let Some(id) = page.id else {
            continue;
        };
        let for_explicit = explicit && (every_page || pages.contains(&index));
        if !for_explicit && !absent.contains(&id) {
            continue;
        }
        if page.dict.get("Resources").is_some() {
            continue;
        }
        let value = inheritance.above(&page.dict);
        if let Object::Dictionary(_) = &value {
            copied = copied.saturating_add(copy_weight(&value, MAX_COPIED_BYTES));
            if copied > MAX_COPIED_BYTES {
                return Err(Because::NotBuiltYet(COPIES_OVER_BUDGET));
            }
        }
        found.at.insert(id, value);
    }
    Ok(found)
}

/// Whether the pages stating no `/Resources` can each be given a copy of what they inherit, which
/// is what writing a default colour space on each of them takes (`rewrite::DefaultSites`).
///
/// The population holds [`page_resources`]' own, so where one conversion writes both the copies
/// are the same copies and this budget is the whole of them.
///
/// # Errors
///
/// [`DEFAULTS_OVER_BUDGET`] where the copies would pass [`MAX_COPIED_BYTES`].
pub(super) fn inherited_copies_fit(document: &Document) -> Result<(), Because> {
    let mut inheritance = MemoisedInheritance::new(document);
    let mut copied = 0_usize;
    for page in Pages::new(document).every().into_iter().flatten() {
        if page.id.is_none() || page.dict.get("Resources").is_some() {
            continue;
        }
        let value = inheritance.above(&page.dict);
        if let Object::Dictionary(_) = &value {
            copied = copied.saturating_add(copy_weight(&value, MAX_COPIED_BYTES));
            if copied > MAX_COPIED_BYTES {
                return Err(Because::NotBuiltYet(DEFAULTS_OVER_BUDGET));
            }
        }
    }
    Ok(())
}

/// The page objects the reader logged a box it could not read at: `model/media-box-substituted`,
/// where no ancestor states a media box that is a rectangle with an area, and
/// `model/page-boundary-unusable`, where a crop, bleed, trim or art box is no such rectangle.
pub(super) fn boxes_substituted(document: &Document) -> BTreeSet<ObjectId> {
    document
        .repairs()
        .iter()
        .filter(|repair| {
            repair.class.name == pdf_model::repair::MEDIA_BOX_SUBSTITUTED.name
                || repair.class.name == pdf_model::repair::PAGE_BOUNDARY_UNUSABLE.name
        })
        .filter_map(|repair| match repair.at {
            pdf_syntax::Site::Object(id) => Some(id),
            _ => None,
        })
        .collect()
}

/// **Each box this reader could not read, written as the box it drew the page with**
/// (`doc/adr/3559`, extending `doc/adr/3142` from a media box with a side of no length to every
/// box `pdf_model` logs it substituted).
///
/// A page whose ancestry states no media box that is a rectangle with an area was drawn on
/// `pdf_model::Page`'s media box — an ancestor's where one is usable, otherwise
/// `Page::DEFAULT_MEDIA_BOX`, this reader's choice where ISO 32000-2 §7.7.3.3's Table 31 gives the
/// required entry no default (ADR 0389). A crop, bleed, trim or art box that is no such rectangle
/// was read as absent, so §14.11.2.1's default stood for it. Each is written on the page as that
/// rectangle: what the window showed is what the output states, no mark moves, and the report's
/// sentence for `page-boundary-removed` names the case, as ADR 3142's does.
///
/// Only a box the page states or inherits unusable is written; one it states usably is left, and
/// only on an object stating `/Type /Page`.
fn boxes_as_drawn(document: &Document) -> BTreeMap<ObjectId, Vec<(&'static str, Object)>> {
    let logged = boxes_substituted(document);
    if logged.is_empty() {
        return BTreeMap::new();
    }
    let media_substituted: BTreeSet<ObjectId> = document
        .repairs()
        .iter()
        .filter(|repair| repair.class.name == pdf_model::repair::MEDIA_BOX_SUBSTITUTED.name)
        .filter_map(|repair| match repair.at {
            pdf_syntax::Site::Object(id) => Some(id),
            _ => None,
        })
        .collect();
    let mut out = BTreeMap::new();
    for page in Pages::new(document).every().into_iter().flatten() {
        let Some(id) = page.id.filter(|id| logged.contains(id)) else {
            continue;
        };
        // Only a page object (Table 31's `/Type /Page`) is given a box: an object the reader
        // walked as a page that states no such type — the `/Pages` entry naming an action, say —
        // is no page a producer wrote, and the output's check refuses it by the class's name.
        if !matches!(document.get_key(&page.dict, "Type"), Object::Name(name) if name.as_bytes() == b"Page")
        {
            continue;
        }
        let mut written = Vec::new();
        let rectangle = |boundary| {
            Object::Array(
                page.boundary(boundary)
                    .iter()
                    .map(|side| Object::Real(f64::from(*side)))
                    .collect(),
            )
        };
        if media_substituted.contains(&id) {
            written.push(("MediaBox", rectangle(pdf_model::page::Boundary::Media)));
        }
        for (key, boundary) in [
            ("CropBox", pdf_model::page::Boundary::Crop),
            ("BleedBox", pdf_model::page::Boundary::Bleed),
            ("TrimBox", pdf_model::page::Boundary::Trim),
            ("ArtBox", pdf_model::page::Boundary::Art),
        ] {
            // `/CropBox` alone is inheritable (Table 31), so it is read up the tree.
            let stated = if key == "CropBox" {
                inherited_entry(document, &page.dict, key)
            } else {
                document.get_key(&page.dict, key)
            };
            if !stated.is_null() && !has_area(document, &stated) {
                written.push((key, rectangle(boundary)));
            }
        }
        if !written.is_empty() {
            out.insert(id, written);
        }
    }
    out
}

/// How far up `/Parent` [`inherited_entry`] reads: the depth `pdf_model`'s page tree walk stops
/// at, so a cycle of parents costs a bound.
const MOST_ANCESTORS: usize = 1024;

/// The value of `key` the page states, or the nearest ancestor's, as §7.7.3.4 inherits it;
/// `Null` where none states it. The walk up `/Parent` stops at [`MOST_ANCESTORS`].
fn inherited_entry(document: &Document, page: &Dictionary, key: &str) -> Object {
    let mut node = page.clone();
    for _ in 0..MOST_ANCESTORS {
        let value = document.get_key(&node, key);
        if !value.is_null() {
            return value;
        }
        match document.get_key(&node, "Parent") {
            Object::Dictionary(parent) => node = parent,
            _ => break,
        }
    }
    Object::Null
}

/// Whether `value` is a rectangle of four numbers with a side of some length on each axis, which
/// is what `pdf_model` reads a boundary as.
fn has_area(document: &Document, value: &Object) -> bool {
    let Some(items) = document.resolve(value).as_array().map(<[Object]>::to_vec) else {
        return false;
    };
    let numbers: Vec<f64> = items
        .iter()
        .filter_map(|item| document.resolve(item).as_number())
        .collect();
    numbers.len() == 4
        && items.len() == 4
        && (numbers[2] - numbers[0]).abs() > 0.0
        && (numbers[3] - numbers[1]).abs() > 0.0
}

/// The page objects the reader logged `model/resources-absent` at.
pub(super) fn resources_absent(document: &Document) -> BTreeSet<ObjectId> {
    document
        .repairs()
        .iter()
        .filter(|repair| repair.class.name == pdf_model::repair::RESOURCES_ABSENT.name)
        .filter_map(|repair| match repair.at {
            pdf_syntax::Site::Object(id) => Some(id),
            _ => None,
        })
        .collect()
}

/// What a copy of `value` costs [`MAX_COPIED_BYTES`], counted no further than `cap`.
///
/// A direct value holds no reference to itself, so the walk ends; it is a stack rather than a
/// recursion, so a deeply nested value costs heap and not the thread's stack.
fn copy_weight(value: &Object, cap: usize) -> usize {
    let mut weight = 0_usize;
    let mut pending = vec![value];
    while let Some(value) = pending.pop() {
        weight = weight.saturating_add(VALUE_WEIGHT);
        match value {
            Object::String(bytes) => weight = weight.saturating_add(bytes.len()),
            Object::Name(name) => weight = weight.saturating_add(name.as_bytes().len()),
            Object::Array(items) => pending.extend(items.iter()),
            Object::Dictionary(dict) => {
                for (key, value) in dict.iter() {
                    weight = weight.saturating_add(key.as_bytes().len());
                    pending.push(value);
                }
            }
            _ => {}
        }
        if weight > cap {
            break;
        }
    }
    weight
}

/// [`inherited_resources`] for many pages, each page tree node read once.
///
/// The answer for a node is the answer for every page beneath it, so it is kept by the node's
/// object number: a wide tree's root, read again for each of its leaves, would cost the leaves
/// times the root's `/Kids`.
struct MemoisedInheritance<'a> {
    document: &'a Document,
    by_node: BTreeMap<ObjectId, Object>,
}

impl<'a> MemoisedInheritance<'a> {
    fn new(document: &'a Document) -> Self {
        Self {
            document,
            by_node: BTreeMap::new(),
        }
    }

    /// The value [`inherited_resources`] gives `page`.
    ///
    /// The chain is followed at most [`MAX_INHERITANCE_DEPTH`] nodes from the first node not yet
    /// answered, and each node it passed is given the answer it ended on.
    fn above(&mut self, page: &Dictionary) -> Object {
        let mut passed = Vec::new();
        let mut next = page.get("Parent").and_then(Object::as_reference);
        let mut value = None;
        for _ in 0..MAX_INHERITANCE_DEPTH {
            let Some(at) = next else {
                break;
            };
            if let Some(known) = self.by_node.get(&at) {
                value = Some(known.clone());
                break;
            }
            passed.push(at);
            let node = self.document.get(at);
            let Some(node) = node.as_dict() else {
                break;
            };
            match node.get("Resources") {
                Some(reference @ Object::Reference(_)) => {
                    value = Some(reference.clone());
                    break;
                }
                Some(Object::Dictionary(resources)) => {
                    value = Some(Object::Dictionary(resources.clone()));
                    break;
                }
                _ => next = node.get("Parent").and_then(Object::as_reference),
            }
        }
        let value = value.unwrap_or_else(|| Object::Dictionary(Dictionary::new()));
        for at in passed {
            self.by_node.insert(at, value.clone());
        }
        value
    }
}

/// How far up §7.7.3.2's page tree a `/Resources` entry is looked for.
///
/// `pdf_syntax::Limits::DEFAULT`'s `max_depth`, which is the depth the parser admitted the tree
/// at: a `/Parent` chain longer than that is one no page in the document was read through.
const MAX_INHERITANCE_DEPTH: usize = 256;

/// The `/Resources` value §7.7.3.4's inheritance puts in force for a page stating none.
///
/// The **reference** where the page inherits one by reference, so that the dictionary is not
/// copied and every page sharing it goes on sharing it; a copy of the dictionary where it is
/// inherited directly; and an empty dictionary where nothing above the page states one at all,
/// which is the smallest value that makes the association explicit without changing what any
/// name resolves to.
pub(super) fn inherited_resources(document: &Document, page: &Dictionary) -> Object {
    let mut node = page.clone();
    for _ in 0..MAX_INHERITANCE_DEPTH {
        let Some(parent) = node.get("Parent").and_then(Object::as_reference) else {
            break;
        };
        let Some(above) = document.get(parent).as_dict().cloned() else {
            break;
        };
        match above.get("Resources") {
            Some(reference @ Object::Reference(_)) => return reference.clone(),
            Some(Object::Dictionary(resources)) => return Object::Dictionary(resources.clone()),
            _ => node = above,
        }
    }
    Object::Dictionary(Dictionary::new())
}

/// Why a descriptor's incomplete `/CharSet` or `/CIDSet` could not be removed.
const NO_DESCRIPTOR: &str = "a font this file embeds states a CharSet or CIDSet that does not \
     describe the whole of its own program, and the descriptor holding it is not an object this \
     conversion can rewrite — it is written inside the font dictionary rather than beside it, so \
     removing the entry would mean rewriting a value this walk does not reach";

/// The descriptor entries to remove.
#[derive(Debug, Default)]
pub(super) struct DescriptorSets {
    /// Which keys go, per font descriptor object, in the source's numbering.
    pub(super) at: BTreeMap<ObjectId, BTreeSet<&'static str>>,
}

/// Every font descriptor whose incomplete subset description is to be removed.
///
/// ISO 19005-2 section 6.2.11.4.2. The findings name the **font**, so the descriptor is found
/// from it — through the descendant `CIDFont` for the `/CIDSet` row, since §9.7.4.1 puts a
/// composite font's descriptor on the `CIDFont` rather than on the Type 0 dictionary.
///
/// **A findings list the validator shortened is answered from the fonts themselves**: every
/// `/Type /Font` object the cross-reference table names whose own descriptor states the key — the
/// population the requirement is checked over, a `CIDFont` among them as an object of its own.
/// Removing the entry from a descriptor whose set was complete loses nothing either, by the same
/// sentence (the entry is optional in both editions of the base standard and its absence means
/// what the subset tag says), so reaching more descriptors than failed costs nothing; reaching
/// fewer left the output failing at the rest (`doc/adr/1978` section 5).
pub(super) fn descriptor_sets(
    document: &Document,
    input: &pdf_archive::Report,
) -> Result<DescriptorSets, Because> {
    let mut found = DescriptorSets::default();
    for judgement in input.failures() {
        let key = match judgement.id {
            "fonts/charset-lists-every-glyph-in-the-program" => "CharSet",
            "fonts/cidset-lists-every-cid-in-the-program" => "CIDSet",
            _ => continue,
        };
        let Outcome::Failed { places, total } = &judgement.outcome else {
            continue;
        };
        if places.len() != *total {
            every_descriptor_stating(document, key, &mut found);
        }
        for finding in places {
            let Some(font) = finding.place.object else {
                return Err(Because::NotBuiltYet(NO_DESCRIPTOR));
            };
            let at = descriptor_object(document, font, key == "CIDSet")
                .ok_or(Because::NotBuiltYet(NO_DESCRIPTOR))?;
            found.at.entry(at).or_default().insert(key);
        }
    }
    Ok(found)
}

/// Every font descriptor object a `/Type /Font` object names that states `key`.
fn every_descriptor_stating(document: &Document, key: &'static str, found: &mut DescriptorSets) {
    for number in document.xref().object_numbers() {
        let font = document.get(document.defined_id(number));
        let Some(font) = dictionary_of(&font) else {
            continue;
        };
        if document
            .get_key(font, "Type")
            .as_name()
            .is_none_or(|name| name.as_bytes() != b"Font")
        {
            continue;
        }
        let Some(at) = font.get("FontDescriptor").and_then(Object::as_reference) else {
            continue;
        };
        if document
            .get(at)
            .as_dict()
            .is_some_and(|descriptor| descriptor.get(key).is_some())
        {
            found.at.entry(at).or_default().insert(key);
        }
    }
}

/// The object a font's `/FontDescriptor` is, through the descendant `CIDFont` where asked for.
fn descriptor_object(document: &Document, font: ObjectId, descendant: bool) -> Option<ObjectId> {
    let resolved = document.get(font);
    let mut dict = dictionary_of(&resolved)?.clone();
    if descendant {
        // §9.7.1: a Type 0 font's `/DescendantFonts` is a one-element array holding the CIDFont.
        let kids = document.get_key(&dict, "DescendantFonts");
        let kid = kids.as_array().and_then(|array| array.first().cloned())?;
        dict = document.resolve(&kid).as_dict().cloned()?;
    }
    dict.get("FontDescriptor").and_then(Object::as_reference)
}

/// Why a `CIDFont` written directly inside another object is not given the entry.
///
/// `pdf_archive` reports a font with no object of its own at no object (ADR 2413), and lists
/// where each such font stating no entry is written; this rewrite writes into each holder that
/// list names (ADRs 2432, 2722), and refuses where the two do not account for the same fonts.
const CID_TO_GID_MAP_IN_ANOTHER_OBJECT: &str = "an embedded Type 2 CIDFont here is written \
     directly inside another object rather than as an object of its own, and either it states a \
     CIDToGIDMap that is neither a stream nor the name Identity, or what it is written in is not \
     a dictionary this rewrite finds it in by the positions a font is written at";

/// Why a stated `/CIDToGIDMap` is not replaced.
const CID_TO_GID_MAP_NOT_DERIVED: &str = "an embedded Type 2 CIDFont here states a CIDToGIDMap \
     that is neither a stream nor the name Identity. That value is the producer's statement, and \
     replacing it would change which glyph every code selects: this reader does not draw the font \
     from its program through it, so writing Identity would show glyphs the window never drew. \
     An *absent* entry is a \
     different case and is written: as ISO 32000-1's default where that edition describes the \
     file, and as this reader's own reading of the silence, at the loss cid-to-gid-map-as-read, \
     where ISO 32000-2 does";

/// The first version ISO 32000-2 describes; every earlier one is ISO 32000-1's (§I.2).
const FIRST_VERSION_WITHOUT_THE_DEFAULT: Version = Version { major: 2, minor: 0 };

/// The embedded Type 2 `CIDFont`s that gain `/CIDToGIDMap` `/Identity`, by where each is written.
#[derive(Debug, Default)]
pub(super) struct CidToGidSites {
    /// The `CIDFont`s that are objects of their own, in the source's numbering.
    pub(super) at: BTreeSet<ObjectId>,
    /// The objects a `CIDFont` is written directly inside: a Type 0 font object whose
    /// `/DescendantFonts` array writes it, or the object a Type 0 font written directly is in.
    pub(super) holders: BTreeSet<ObjectId>,
    /// Whether ISO 32000-2 is the edition describing the file, so that the absent entry had no
    /// default and `Identity` is this reader's reading of the silence rather than a restatement
    /// of the producer's — the loss [`super::Loss::CidToGidMapAsRead`] (ADR 7157).
    pub(super) as_read: bool,
    /// The `CIDFont`s stating a name other than `Identity` that the substitution wrote drawing the
    /// nothing the window drew, each with the value the producer stated (a solidus and the name's
    /// bytes read as UTF-8): their map is the substitution's stream, not `Identity`, and the loss
    /// is [`super::Loss::RefusedMapAsDrawn`] (ADR 7382).
    pub(super) refused: BTreeMap<ObjectId, String>,
}

/// A `/CIDToGIDMap` that is a name other than `Identity`, as the report and the history spell it.
fn refused_name(map: &Object) -> Option<String> {
    map.as_name()
        .filter(|name| name.as_bytes() != b"Identity")
        .map(|name| format!("/{}", String::from_utf8_lossy(name.as_bytes())))
}

/// Whether a `CIDFont` `fonts/cid-to-gid-map-present` named states a `/CIDToGIDMap` that is a
/// name other than `Identity`: the fonts the substitution is asked to write drawing the nothing
/// the window drew (ADR 7382).
pub(super) fn names_a_refused_map(document: &Document, input: &pdf_archive::Report) -> bool {
    objects_named(input, &[CID_TO_GID_MAP_PRESENT]).is_ok_and(|(named, _)| {
        named.into_iter().any(|id| {
            dictionary_of(&document.get(id))
                .is_some_and(|dict| refused_name(&document.get_key(dict, "CIDToGIDMap")).is_some())
        })
    })
}

/// Every embedded Type 2 `CIDFont` that is to be given `/CIDToGIDMap` `/Identity`.
///
/// ISO 19005-2 section 6.2.11.3.2, ISO 19005-4 section 6.2.10.3.2. Only where the entry is absent
/// altogether, and only where ISO 32000-1 — whose table gives the entry its `Identity` default —
/// is the edition describing the file: always at a part 2 target, and at a part 4 one when the
/// file's own label is below PDF 2.0. ISO 32000-2 §I.2:
///
/// > A PDF file is labelled with the version number from the PDF standard that describes the set of functionality used by the PDF file.
///
/// So relabelling such a file as PDF 2.0 is a translation of what it said, and the absent entry
/// said `Identity`; the write carries that into the edition that has no default (ADR 2246). The
/// label is [`Document::version`]'s — the header raised by any catalog's `/Version` — and a file
/// that states none never said which edition describes it.
///
/// **Where ISO 32000-2 describes the file** — a part 4 target and a label of 2.0 or none — Table
/// 115 makes the entry required for a Type 2 `CIDFont` with an embedded program and gives it no
/// default, so the absence says nothing. This reader draws it as the identity all the same
/// (`pdf_font::composite` reads an absent entry and `Identity` by one arm), so the same write is
/// what the window drew rather than what the file said, and [`CidToGidSites::as_read`] marks it
/// for the loss `cid-to-gid-map-as-read` (ADR 7157).
///
/// **Where the dictionary is written does not change what its absent entry said**, so a `CIDFont`
/// written directly in its Type 0 font's `/DescendantFonts` array, as §9.7.6.1 allows, is given
/// the entry there under the same two conditions (ADR 2432), and so is one inside a Type 0 font
/// that is itself written directly inside another object (ADR 2722). The row reports such a font at no
/// object (ADR 2413); `pdf_archive` lists where each one is, and every finding at no object has to
/// be one the list places, or the whole requirement is refused rather than half answered.
///
/// **A stated name other than `Identity`** — which ISO 32000-2 Table 115 does not admit, and over
/// which this reader refuses the font and draws its text as nothing — is answered only for a
/// `CIDFont` in `refused_maps`, the ones the substitution wrote drawing that nothing with a map
/// stream of its own (ADR 7382, `doc/questions/A2370`); where the substitution was refused, its
/// refusal is the row's.
pub(super) fn cid_to_gid_maps(
    document: &Document,
    input: &pdf_archive::Report,
    target: Target,
    refused_maps: Result<&BTreeSet<ObjectId>, &Because>,
) -> Result<CidToGidSites, Because> {
    let described_by_the_first_edition = match target.part() {
        Part::Two => true,
        Part::Four => document
            .version()
            .is_some_and(|version| version < FIRST_VERSION_WITHOUT_THE_DEFAULT),
    };
    let (named, elsewhere) = objects_named(input, &[CID_TO_GID_MAP_PRESENT])?;
    let mut holders = BTreeSet::new();
    if elsewhere {
        let placed = pdf_archive::direct_cid_fonts_stating_no_cid_to_gid_map(document, target);
        let reported = findings_at_no_object(input, CID_TO_GID_MAP_PRESENT);
        holders = placed.iter().copied().collect();
        let mut mapped = 0_usize;
        for holder in &holders {
            let resolved = document.get(*holder);
            let dict = dictionary_of(&resolved)
                .ok_or(Because::NotBuiltYet(CID_TO_GID_MAP_IN_ANOTHER_OBJECT))?;
            mapped = mapped
                .saturating_add(mapped_cid_fonts(document, dict).map_or(0, |(_, count)| count));
        }
        if placed.len() != reported || mapped != reported {
            return Err(Because::NotBuiltYet(CID_TO_GID_MAP_IN_ANOTHER_OBJECT));
        }
    }
    let mut at = BTreeSet::new();
    let mut refused = BTreeMap::new();
    for id in named {
        let resolved = document.get(id);
        let dict =
            dictionary_of(&resolved).ok_or(Because::NotBuiltYet(CID_TO_GID_MAP_NOT_DERIVED))?;
        let map = document.get_key(dict, "CIDToGIDMap");
        if map.is_null() {
            at.insert(id);
            continue;
        }
        let value = refused_name(&map).ok_or(Because::NotBuiltYet(CID_TO_GID_MAP_NOT_DERIVED))?;
        match refused_maps {
            Ok(written) if written.contains(&id) => {
                refused.insert(id, value);
            }
            Ok(_) => return Err(Because::NotBuiltYet(CID_TO_GID_MAP_NOT_DERIVED)),
            Err(because) => return Err(because.clone()),
        }
    }
    Ok(CidToGidSites {
        at,
        holders,
        as_read: !described_by_the_first_edition,
        refused,
    })
}

/// The most objects one `xmpMM:History` entry names; the count is always stated whole.
const MOST_NAMED: usize = 20;

/// The objects named, in the source's numbering, up to [`MOST_NAMED`] of them.
pub(super) fn ids_named<'a>(ids: impl IntoIterator<Item = &'a ObjectId>) -> String {
    ids.into_iter()
        .take(MOST_NAMED)
        .map(|id| format!("{} {} R", id.number, id.generation))
        .collect::<Vec<_>>()
        .join(", ")
}

impl CidToGidSites {
    /// The losses the answer costs: `cid-to-gid-map-as-read` where an absent entry is written as
    /// this reader read the silence (ADR 7157), and `refused-map-as-drawn` where a name other than
    /// `Identity` was written as the nothing the window drew (ADR 7382).
    pub(super) fn losses(&self) -> Losses {
        let mut losses = Losses::default();
        if self.as_read && !(self.at.is_empty() && self.holders.is_empty()) {
            losses = losses.with(super::Loss::CidToGidMapAsRead);
        }
        if !self.refused.is_empty() {
            losses = losses.with(super::Loss::RefusedMapAsDrawn);
        }
        losses
    }

    /// The `xmpMM:History` parameters recording the `CIDFont`s given `Identity`, naming the
    /// clause and the reading, or `None` where none is.
    ///
    /// `doc/questions/A48` allows a construction that states an interpretation the standard
    /// defines on condition that the file's own history names the clause, and both of this
    /// write's readings are such interpretations: ISO 32000-1's default carried into the edition
    /// that withdrew it (ADR 2246), and the identity this reader draws an absence through where
    /// ISO 32000-2 describes the file (ADR 7157). The entry says which, so a later reader can
    /// tell the producer's default from this reader's reading of a silence.
    ///
    /// The fonts whose stated name was written as the nothing the window drew are named with the
    /// producer's value, which is what `doc/questions/A2370` asks the history to keep (ADR 7382).
    pub(super) fn history(&self) -> Option<String> {
        let absent = self.absent_history();
        if self.refused.is_empty() {
            return absent;
        }
        let named = self
            .refused
            .iter()
            .take(MOST_NAMED)
            .map(|(id, value)| format!("{} {} R stating {value}", id.number, id.generation))
            .collect::<Vec<_>>()
            .join(", ");
        let refused = format!(
            "ISO 19005-2 section 6.2.11.3.2 and ISO 19005-4 section 6.2.10.3.2, with ISO 32000-2 \
             Table 115, under which a CIDToGIDMap that is a name shall be Identity: embedded Type \
             2 CIDFonts stating another name, which this reader refused the font over and drew \
             as nothing at the file's widths, are written with a program drawing that nothing \
             and a map stream reaching it, at the loss refused-map-as-drawn, the producer's \
             program and value gone; in the source's object numbering, {} font(s): {named}",
            self.refused.len()
        );
        Some(match absent {
            Some(absent) => format!("{absent}; {refused}"),
            None => refused,
        })
    }

    /// The history's sentence for the `CIDFont`s stating no entry, or `None` where none is.
    fn absent_history(&self) -> Option<String> {
        if self.at.is_empty() && self.holders.is_empty() {
            return None;
        }
        let reading = if self.as_read {
            "with ISO 32000-2 Table 115, which requires the entry of a Type 2 CIDFont with an \
             embedded program and gives it no default: the entry is written Identity, the mapping \
             this reader drew the fonts through, at the loss cid-to-gid-map-as-read, so every \
             glyph draws as it drew and the producer's silence is gone"
        } else {
            "with ISO 32000-1's default for the entry, that edition describing this file as the \
             base document of a part 2 target, or by ISO 32000-2 section I.2 as the edition of a \
             label below PDF 2.0: the entry is written Identity, the default the edition \
             describing the file gave its absence, so no glyph moved"
        };
        let mut sentence = format!(
            "ISO 19005-2 section 6.2.11.3.2 and ISO 19005-4 section 6.2.10.3.2, {reading}: \
             embedded Type 2 CIDFonts stating no CIDToGIDMap, in the source's object numbering"
        );
        if !self.at.is_empty() {
            let _ = write!(
                sentence,
                ", {} object(s) of their own: {}",
                self.at.len(),
                ids_named(&self.at)
            );
        }
        if !self.holders.is_empty() {
            let _ = write!(
                sentence,
                ", written directly inside {} object(s): {}",
                self.holders.len(),
                ids_named(&self.holders)
            );
        }
        Some(sentence)
    }
}

/// Where `/Type /Font` is written: the fonts that are objects of their own, and the objects that
/// hold fonts written directly inside them (`doc/adr/2608`).
#[derive(Debug, Default)]
pub(super) struct FontTypeSites {
    /// The font dictionaries that are objects of their own, in the source's numbering.
    pub(super) at: BTreeSet<ObjectId>,
    /// The dictionaries a font is written directly inside, each rewritten by [`typed_fonts`].
    pub(super) holders: BTreeSet<ObjectId>,
}

/// Every font dictionary that is to be given `/Type /Font`.
///
/// ISO 19005-2 section 6.2.11.2, ISO 19005-4 section 6.2.10.2, through the four font tables of
/// ISO 32000-2 that make the entry required and admit one value. A font that is an object of its
/// own is named by its finding; a font written directly inside another object is reported at no
/// object (`doc/adr/2413`), so `pdf_archive` names its holder, and [`typed_fonts`] has to type in
/// those holders exactly as many fonts as the row reported there, or the whole requirement is
/// refused rather than half answered.
pub(super) fn font_types(
    document: &Document,
    input: &pdf_archive::Report,
    target: Target,
) -> Result<FontTypeSites, Because> {
    let (named, elsewhere) = objects_named(input, &[FONT_TYPE_STATED])?;
    let mut sites = FontTypeSites::default();
    for id in named {
        if dictionary_of(&document.get(id)).is_none() {
            return Err(Because::NotBuiltYet(FONT_TYPE_IN_ANOTHER_OBJECT));
        }
        sites.at.insert(id);
    }
    if elsewhere {
        let placed = pdf_archive::direct_fonts_stating_no_font_type(document, target);
        let reported = findings_at_no_object(input, FONT_TYPE_STATED);
        sites.holders = placed.iter().copied().collect();
        let mut typed = 0_usize;
        for holder in &sites.holders {
            let resolved = document.get(*holder);
            let dict = dictionary_of(&resolved)
                .ok_or(Because::NotBuiltYet(FONT_TYPE_IN_ANOTHER_OBJECT))?;
            typed = typed.saturating_add(
                typed_fonts(document, dict, &super::fonts::NO_DIRECT_FONTS, 0)
                    .map_or(0, |(_, count)| count),
            );
        }
        if placed.len() != reported || typed != reported {
            return Err(Because::NotBuiltYet(FONT_TYPE_IN_ANOTHER_OBJECT));
        }
    }
    Ok(sites)
}

/// The `CIDFont`s that lose `/CIDToGIDMap`, by where each is written (ADRs 5869, 9224).
#[derive(Debug, Default)]
pub(super) struct CidToGidRemovals {
    /// The `CIDFont`s that are objects of their own, in the source's numbering.
    pub(super) at: BTreeSet<ObjectId>,
    /// The objects a `CIDFont` losing its map is written directly inside: a Type 0 font object
    /// whose `/DescendantFonts` array writes it, or the object a Type 0 font written directly is in.
    pub(super) holders: BTreeSet<ObjectId>,
}

/// Every `CIDFont` that is to lose its `/CIDToGIDMap`: the objects `pdf_archive`'s
/// `fonts/cid-to-gid-map-only-on-embedded-type2` named (ADR 5869), and the `CIDFont`s written
/// directly inside another object it reported at no object (ADR 9224).
///
/// ISO 32000-1:2008's Table 117 permits the entry only in a Type 2 `CIDFont` whose program is
/// embedded. The removal is the answer only where every CID selects the glyph it selected:
///
/// - a `CIDFontType0` whose map is the name `Identity`, which `pdf_font`'s glyph selection reads
///   as it reads an absent entry (ISO 32000-2 §9.7.4.2, the CIDs "used directly as GID values");
/// - a `CIDFontType0` whose map is a stream and which `fonts/cidfonttype0-glyphs-selected-by-cid`
///   also named, so [`super::cid_keyed_programs`] writes the program CID-keyed, its charset
///   stating what the map stated, or the conversion is refused by that row;
/// - a Type 2 `CIDFont` naming no program, whose map ISO 32000-2 §9.7.4.2 has a reader ignore.
///
/// **Where the dictionary is written does not change what its entry selects**, so a `CIDFont`
/// written directly in its Type 0 font's `/DescendantFonts` array, as §9.7.6.1 allows, loses the
/// entry there under the same conditions, but for a map stream, whose rekeyed program
/// `fonts/cidfonttype0-glyphs-selected-by-cid` names by the `CIDFont`'s own object. The row reports
/// such a font at no object (ADR 2413); `pdf_archive` lists where each one is, and every finding at
/// no object has to be one the list places and the removal answers, or the whole requirement is
/// refused rather than half answered.
///
/// Any other is refused by [`CID_TO_GID_MAP_KEPT`].
pub(super) fn cid_to_gid_maps_removed(
    document: &Document,
    input: &pdf_archive::Report,
    target: Target,
) -> Result<CidToGidRemovals, Because> {
    let kept = Because::NotBuiltYet(CID_TO_GID_MAP_KEPT);
    let (named, elsewhere) = objects_named(input, &[CID_TO_GID_MAP_ONLY_ON_EMBEDDED_TYPE2])?;
    let (rekeyed, _) = objects_named(input, &[super::cid_keyed_programs::ROW])?;
    let mut holders = BTreeSet::new();
    if elsewhere {
        let placed =
            pdf_archive::direct_cid_fonts_stating_a_cid_to_gid_map_not_permitted(document, target);
        let reported = findings_at_no_object(input, CID_TO_GID_MAP_ONLY_ON_EMBEDDED_TYPE2);
        holders = placed.iter().copied().collect();
        let mut removed = 0_usize;
        for holder in &holders {
            let resolved = document.get(*holder);
            let dict = dictionary_of(&resolved).ok_or(kept.clone())?;
            removed = removed
                .saturating_add(direct_maps_removed(document, dict).map_or(0, |(_, count)| count));
        }
        if placed.len() != reported || removed != reported {
            return Err(kept);
        }
    }
    for id in &named {
        let resolved = document.get(*id);
        let font = dictionary_of(&resolved).ok_or(kept.clone())?;
        let stream_rekeyed = rekeyed.contains(id);
        if !map_removable(document, font, stream_rekeyed) {
            return Err(kept);
        }
    }
    Ok(CidToGidRemovals { at: named, holders })
}

/// Whether removing `font`'s `/CIDToGIDMap` leaves every CID selecting the glyph it selected, as
/// [`cid_to_gid_maps_removed`] lists: `stream_rekeyed` says whether the `CIDFontType0`'s program is
/// written CID-keyed, its charset stating what a map stream stated.
fn map_removable(document: &Document, font: &Dictionary, stream_rekeyed: bool) -> bool {
    let map = document.get_key(font, "CIDToGIDMap");
    match document
        .get_key(font, "Subtype")
        .as_name()
        .map(Name::as_bytes)
    {
        Some(b"CIDFontType0") => match &map {
            Object::Name(name) => name.as_bytes() == b"Identity",
            Object::Stream(_) => stream_rekeyed,
            _ => false,
        },
        Some(b"CIDFontType2") => {
            !map.is_null() && !pdf_archive::owes_a_cid_to_gid_map(document, font)
        }
        _ => false,
    }
}

/// `dict` with `/CIDToGIDMap` removed from every `CIDFont` written directly inside it whose map
/// [`map_removable`] admits removing, a map stream excepted, and how many that was; `None` where
/// there were none (ADR 9224). The fonts are the ones [`direct_fonts_edited`] finds.
pub(super) fn direct_maps_removed(
    document: &Document,
    dict: &Dictionary,
) -> Option<(Dictionary, usize)> {
    let removed = |font: &Dictionary| {
        if document.get_key(font, "CIDToGIDMap").is_null() || !map_removable(document, font, false)
        {
            return None;
        }
        let mut font = font.clone();
        font.remove("CIDToGIDMap");
        Some(font)
    };
    direct_fonts_edited(dict, &removed, &super::fonts::NO_DIRECT_FONTS, 0)
}

/// Every page object that is to be given `/Type /Page`: the objects `pdf_archive`'s
/// `file-structure/page-object-states-type-page` named (`doc/adr/5870`).
///
/// ISO 32000-2 §7.7.3.3's Table 31. A page written directly inside its parent's `/Kids` is named
/// at no object and refused by [`PAGE_TYPE_IN_ANOTHER_OBJECT`], as is a named object that is no
/// dictionary.
pub(super) fn page_types(
    document: &Document,
    input: &pdf_archive::Report,
) -> Result<BTreeSet<ObjectId>, Because> {
    let (named, elsewhere) = objects_named(input, &[PAGE_TYPE_STATED])?;
    if elsewhere
        || named
            .iter()
            .any(|id| dictionary_of(&document.get(*id)).is_none())
    {
        return Err(Because::NotBuiltYet(PAGE_TYPE_IN_ANOTHER_OBJECT));
    }
    Ok(named)
}

/// `dict` with `/Type /Font` written into every font dictionary written directly inside it that
/// states another `/Type` or none, and how many that was; `None` where there were none.
///
/// The fonts are the ones [`direct_fonts_edited`] finds. A font equal to one of `written_out`'s
/// source dictionaries is counted and left as it stands: the substitution writes it out as an
/// object of its own, stating the entry there, and finds where it stood by its value
/// (`doc/adr/2162`), which a `/Type` written here first would change.
pub(super) fn typed_fonts(
    document: &Document,
    dict: &Dictionary,
    written_out: &DirectFonts,
    depth: usize,
) -> Option<(Dictionary, usize)> {
    let typed = |font: &Dictionary| {
        if document.get_key(font, "Type").as_name().map(Name::as_bytes) == Some(&b"Font"[..]) {
            return None;
        }
        let mut font = font.clone();
        font.insert(
            Name::new(&b"Type"[..]),
            Object::Name(Name::new(&b"Font"[..])),
        );
        Some(font)
    };
    direct_fonts_edited(dict, &typed, written_out, depth)
}

/// `dict` with `/CIDToGIDMap /Identity` written into every embedded Type 2 `CIDFont` written
/// directly inside it that states no entry, and how many that was; `None` where there were none.
///
/// The fonts are the ones [`direct_fonts_edited`] finds, and the ones edited are the ones
/// `pdf_archive`'s `fonts/cid-to-gid-map-present` asks the entry of (`doc/adr/2722`).
pub(super) fn mapped_cid_fonts(
    document: &Document,
    dict: &Dictionary,
) -> Option<(Dictionary, usize)> {
    let mapped = |font: &Dictionary| {
        if !pdf_archive::owes_a_cid_to_gid_map(document, font)
            || !document.get_key(font, "CIDToGIDMap").is_null()
        {
            return None;
        }
        let mut font = font.clone();
        font.insert(
            Name::new(&b"CIDToGIDMap"[..]),
            Object::Name(Name::new(&b"Identity"[..])),
        );
        Some(font)
    };
    direct_fonts_edited(dict, &mapped, &super::fonts::NO_DIRECT_FONTS, 0)
}

/// `dict` with `edit` applied to every font written directly inside it, found where
/// [`typed_fonts`] finds one, and how many fonts `edit` changed; `None` where it changed none. A
/// font equal to one of `written_out`'s source dictionaries is counted and left as it stands.
pub(super) fn fonts_inside_edited(
    dict: &Dictionary,
    edit: &dyn Fn(&Dictionary) -> Option<Dictionary>,
    written_out: &DirectFonts,
) -> Option<(Dictionary, usize)> {
    direct_fonts_edited(dict, edit, written_out, 0)
}

/// `dict` with `edit` applied to every font dictionary written directly inside it, and how many
/// fonts `edit` changed; `None` where it changed none.
///
/// A font is found where `pdf_archive`'s font population finds one by its position: an element
/// of a `/Font` resource dictionary or of a `/DescendantFonts` array, and inward through every
/// direct dictionary and array, a font's own included, since a direct Type 0 font may hold a
/// direct descendant. A reference is not followed, because what it names is an object of its own
/// and is rewritten on its own turn. The walk stops at [`MAX_FONT_WALK_DEPTH`]. A font equal to
/// one of `written_out`'s source dictionaries is counted as edited and left as it stands.
fn direct_fonts_edited(
    dict: &Dictionary,
    edit: &dyn Fn(&Dictionary) -> Option<Dictionary>,
    written_out: &DirectFonts,
    depth: usize,
) -> Option<(Dictionary, usize)> {
    if depth >= MAX_FONT_WALK_DEPTH {
        return None;
    }
    let deeper = depth.saturating_add(1);
    let mut out: Option<Dictionary> = None;
    let mut edited = 0_usize;
    for (key, value) in dict.iter() {
        let changed = match (key.as_bytes(), value) {
            (b"Font", Object::Dictionary(map)) => {
                let names: Vec<Name> = map.iter().map(|(name, _)| name.clone()).collect();
                elements_edited(
                    map.iter().map(|(_, element)| element),
                    edit,
                    written_out,
                    deeper,
                )
                .map(|(elements, count)| {
                    let mut map = map.clone();
                    for (name, element) in names.into_iter().zip(elements) {
                        map.insert(name, element);
                    }
                    (Object::Dictionary(map), count)
                })
            }
            (b"DescendantFonts", Object::Array(items)) => {
                elements_edited(items.iter(), edit, written_out, deeper)
                    .map(|(items, count)| (Object::Array(items.into()), count))
            }
            _ => edited_inside(value, edit, written_out, deeper),
        };
        if let Some((value, count)) = changed {
            out.get_or_insert_with(|| dict.clone())
                .insert(key.clone(), value);
            edited = edited.saturating_add(count);
        }
    }
    out.map(|dict| (dict, edited))
}

/// Each element of a font-holding entry, edited where it is a direct font, and how many were;
/// `None` where none changed.
fn elements_edited<'a>(
    elements: impl Iterator<Item = &'a Object>,
    edit: &dyn Fn(&Dictionary) -> Option<Dictionary>,
    written_out: &DirectFonts,
    depth: usize,
) -> Option<(Vec<Object>, usize)> {
    let mut edited = 0_usize;
    let mut changed = false;
    let mut out = Vec::new();
    for element in elements {
        let Object::Dictionary(font) = element else {
            out.push(element.clone());
            continue;
        };
        if written_out.find(font).is_some() {
            out.push(element.clone());
            edited = edited.saturating_add(1);
            continue;
        }
        let mut font = match direct_fonts_edited(font, edit, written_out, depth) {
            Some((inner, count)) => {
                edited = edited.saturating_add(count);
                changed = true;
                inner
            }
            None => font.clone(),
        };
        if let Some(own) = edit(&font) {
            font = own;
            edited = edited.saturating_add(1);
            changed = true;
        }
        out.push(Object::Dictionary(font));
    }
    (changed || edited > 0).then_some((out, edited))
}

/// A value that is no font-holding entry, walked for the fonts inside it.
fn edited_inside(
    value: &Object,
    edit: &dyn Fn(&Dictionary) -> Option<Dictionary>,
    written_out: &DirectFonts,
    depth: usize,
) -> Option<(Object, usize)> {
    match value {
        Object::Dictionary(dict) => direct_fonts_edited(dict, edit, written_out, depth)
            .map(|(dict, count)| (Object::Dictionary(dict), count)),
        Object::Array(items) => {
            let mut edited = 0_usize;
            let mut changed = false;
            let mut out = Vec::with_capacity(items.len());
            for item in items.iter() {
                match edited_inside(item, edit, written_out, depth.saturating_add(1)) {
                    Some((item, count)) => {
                        edited = edited.saturating_add(count);
                        changed = true;
                        out.push(item);
                    }
                    None => out.push(item.clone()),
                }
            }
            changed.then_some((Object::Array(out.into()), edited))
        }
        _ => None,
    }
}

/// The deepest [`direct_fonts_edited`] walks: one more than `pdf_syntax::Limits::DEFAULT`'s `max_depth`,
/// so that every direct object the parser admitted is reached, as `super::rewrite` walks.
const MAX_FONT_WALK_DEPTH: usize = 257;

/// The requirement [`cid_to_gid_maps_removed`] answers.
const CID_TO_GID_MAP_ONLY_ON_EMBEDDED_TYPE2: &str = "fonts/cid-to-gid-map-only-on-embedded-type2";

/// Why a `/CIDToGIDMap` Table 117 does not permit is not removed.
const CID_TO_GID_MAP_KEPT: &str = "a CIDFont that is no Type 2 CIDFont with an embedded program \
     states a CIDToGIDMap, which ISO 32000-1:2008's Table 117 permits only in one, and this \
     conversion removes it only where each CID selects the same glyph without it: a CIDFontType0 \
     whose map is the name Identity, or, where the CIDFont is an object of its own, a stream its \
     program, written CID-keyed, states in its charset, and a Type 2 CIDFont naming no program; \
     this map is not that";

/// The requirement [`page_types`] answers.
const PAGE_TYPE_STATED: &str = "file-structure/page-object-states-type-page";

/// Why a page object stating no `/Type /Page` is not given one.
const PAGE_TYPE_IN_ANOTHER_OBJECT: &str = "a page object a page tree node's Kids names, and which \
     does not state the Type Page ISO 32000-2 \u{a7}7.7.3.3's Table 31 requires, is written \
     directly inside its parent's Kids rather than as an object of its own, where Table 30 asks an \
     indirect reference; this converter types only a page that is an object";

/// The requirement [`font_types`] answers.
const FONT_TYPE_STATED: &str = "fonts/font-dictionary-states-type-font";

/// Why a font dictionary that states no `/Type /Font` is not given one.
const FONT_TYPE_IN_ANOTHER_OBJECT: &str = "a font dictionary a Font resource or a Type 0 font's \
     DescendantFonts names, and which does not state the Type Font ISO 32000-2 \u{a7}9.6.2.1's \
     Table 109 and the three font tables beside it require, is written directly inside another \
     object, and writing the entry into that holder is a rewrite this converter does not yet \
     perform";

/// The requirement [`cid_to_gid_maps`] answers.
const CID_TO_GID_MAP_PRESENT: &str = "fonts/cid-to-gid-map-present";

/// How many of one requirement's findings name no object.
pub(super) fn findings_at_no_object(input: &pdf_archive::Report, requirement: &str) -> usize {
    input
        .failures()
        .filter(|judgement| judgement.id == requirement)
        .filter_map(|judgement| match &judgement.outcome {
            Outcome::Failed { places, .. } => Some(places),
            _ => None,
        })
        .flatten()
        .filter(|finding| finding.place.object.is_none())
        .count()
}

/// The metadata streams `metadata/metadata-streams-state-their-type` failed at, which state the
/// `/Type` ISO 32000-2 §14.3.2's Table 347 requires (ADR 3835).
///
/// # Errors
///
/// [`CHECKER_CUT_SHORT`] where the row named more objects than it keeps, and
/// [`UNTYPED_METADATA_ELSEWHERE`] where a place named no object.
pub(super) fn untyped_metadata(input: &pdf_archive::Report) -> Result<Sites, Because> {
    let (at, elsewhere) = objects_named(input, &["metadata/metadata-streams-state-their-type"])?;
    if elsewhere {
        return Err(Because::NotBuiltYet(UNTYPED_METADATA_ELSEWHERE));
    }
    Ok(Sites {
        at,
        ..Sites::default()
    })
}

/// Why a metadata stream's `/Type` could not be stated.
const UNTYPED_METADATA_ELSEWHERE: &str = "a metadata stream stating no /Type was reported at a \
     place naming no object, and this conversion states the entry in an object's own dictionary";

/// Why an `/Order` array could not be completed.
const ORDER_NOT_REACHABLE: &str = "an optional content configuration here states an Order array \
     that does not reference every group the file holds, or OCProperties/OCGs leaves one out, \
     and the configuration is not in a place this conversion can rewrite — the catalog states it, \
     or the OCProperties dictionary holding it, in a shape whose object this walk does not reach";

/// The `/Order` arrays to complete, and where each one goes.
#[derive(Debug, Default)]
pub(super) struct CompletedOrders {
    /// The `/Order` each configuration object is to state, in the source's numbering.
    pub(super) at: BTreeMap<ObjectId, Vec<Object>>,
    /// The `/OCProperties` dictionary to replace wholesale, where the catalog states one.
    pub(super) properties: Option<(ObjectId, Dictionary)>,
    /// The `/OCProperties` value the catalog is to state, where it states one directly.
    pub(super) in_catalog: Option<Dictionary>,
    /// How many entries have been compared: each configuration reads its own array and every
    /// group, so the work and the arrays written are the product of two counts.
    compared: usize,
}

/// The most entries [`completed_orders`] compares over every configuration.
///
/// Hundreds of configurations over a thousand groups are inside it, and a file stating more is
/// refused by name: the arrays the correction writes would be many times the file (ADR 9596).
const MOST_ORDER_ENTRIES: usize = 1 << 20;

/// Why the `/Order` arrays of too many configurations over too many groups are not completed.
const ORDERS_TOO_LONG: &str = "this file states so many optional content configurations over so \
     many groups that Order arrays naming every group in each would be many times the file's own \
     length, so none is completed and the configurations keep the arrays their producer wrote";

/// How deep an `/Order` array's nesting is followed.
///
/// §8.11.4.3 lets the array nest to show sublayers; a bound rather than a reading, for
/// `CLAUDE.md` principle 3's reason, and past it the groups a deeper array references are read as
/// unreferenced — which appends them and leaves the file conforming rather than failing.
const MAX_ORDER_DEPTH: usize = 64;

/// Every optional content configuration whose `/Order` is to gain the groups it left out.
///
/// ISO 19005-2 section 6.9, ISO 19005-4 section 6.10. A structural read rather than a findings
/// one, because the correction is arithmetic over two arrays the file states — the groups and the
/// order — and the finding says only which group was missing from which configuration.
pub(super) fn completed_orders(document: &Document) -> Result<CompletedOrders, Because> {
    let Ok(catalog) = document.catalog() else {
        return Err(Because::NotBuiltYet(ORDER_NOT_REACHABLE));
    };
    let Some(properties) = document
        .get_key(&catalog, "OCProperties")
        .as_dict()
        .cloned()
    else {
        return Err(Because::NotBuiltYet(ORDER_NOT_REACHABLE));
    };
    // The validator's census (`pdf_archive::optional_content_groups`): `/OCGs` and every other
    // group the file references, which ISO 32000-2 §8.11.4.2's Table 98 requires `/OCGs` to
    // include. The groups it left out are appended to it in the same step, so the two arrays and
    // the census agree afterwards (ADR 3836).
    let listed: Vec<Object> = document
        .get_key(&properties, "OCGs")
        .as_array()
        .map_or_default(<[Object]>::to_vec);
    let census = pdf_archive::optional_content_groups(document);
    let groups: Vec<Object> = census.iter().copied().map(Object::Reference).collect();
    let mut found = CompletedOrders::default();
    let mut rebuilt = properties.clone();
    let mut any_direct = false;
    let named: BTreeSet<ObjectId> = listed.iter().filter_map(Object::as_reference).collect();
    let unlisted: Vec<Object> = census
        .iter()
        .filter(|id| !named.contains(id))
        .copied()
        .map(Object::Reference)
        .collect();
    if !unlisted.is_empty() {
        let mut completed = listed;
        completed.extend(unlisted);
        rebuilt.insert(Name::new(&b"OCGs"[..]), Object::Array(completed.into()));
        any_direct = true;
    }
    for key in ["D", "Configs"] {
        let Some(entry) = properties.get(key) else {
            continue;
        };
        let replacement = match (key, entry) {
            ("D", entry) => one_configuration(document, entry, &groups, &mut found)?,
            (_, Object::Array(items)) => {
                let mut out = Vec::with_capacity(items.len());
                let mut changed = false;
                for item in items.iter() {
                    match one_configuration(document, item, &groups, &mut found)? {
                        Some(value) => {
                            out.push(value);
                            changed = true;
                        }
                        None => out.push(item.clone()),
                    }
                }
                changed.then_some(Object::Array(out.into()))
            }
            (_, entry) => {
                // A `/Configs` stated as another object. Every configuration it names by
                // reference is rewritten in its own object; one written directly inside an array
                // this walk does not reach is what the refusal is for.
                let resolved = document.resolve(entry);
                let items = resolved.as_array().map_or_default(<[Object]>::to_vec);
                for item in &items {
                    if one_configuration(document, item, &groups, &mut found)?.is_some() {
                        return Err(Because::NotBuiltYet(ORDER_NOT_REACHABLE));
                    }
                }
                None
            }
        };
        if let Some(value) = replacement {
            rebuilt.insert(Name::new(key.as_bytes()), value);
            any_direct = true;
        }
    }
    if any_direct {
        match catalog.get("OCProperties") {
            Some(Object::Reference(at)) => found.properties = Some((*at, rebuilt)),
            Some(Object::Dictionary(_)) => found.in_catalog = Some(rebuilt),
            _ => return Err(Because::NotBuiltYet(ORDER_NOT_REACHABLE)),
        }
    }
    Ok(found)
}

/// The `/Name` each optional content configuration stating none is given, and where it is.
///
/// The three places [`AutomaticStates`] reaches, for its reason: a configuration that is an
/// object of its own, one written directly inside an `/OCProperties` object, and one inside an
/// `/OCProperties` the catalog states directly. The rewrite edits the dictionary each is in after
/// the `/Order` completion and the `/AS` removal, so the three compose (`doc/adr/1952`).
#[derive(Debug, Default)]
pub(super) struct ConfigurationNames {
    /// Each configuration that is an object of its own, and its new name.
    pub(super) at: BTreeMap<ObjectId, String>,
    /// Each configuration written directly inside `/OCProperties`: `None` is `/D`, `Some(i)` the
    /// `i`-th entry of `/Configs`.
    pub(super) direct: BTreeMap<Option<usize>, String>,
    /// The `/OCProperties` object holding the direct ones, where it is an object.
    pub(super) properties: Option<ObjectId>,
    /// Whether the catalog states that `/OCProperties` directly.
    pub(super) in_catalog: bool,
}

impl ConfigurationNames {
    /// Every name written, in the order the configurations were met: `/D`, then `/Configs`.
    pub(super) fn written(&self) -> impl Iterator<Item = &String> {
        self.direct.values().chain(self.at.values())
    }
}

/// Every optional content configuration stating no `/Name`, each given `template`'s wording.
///
/// ISO 19005-2 section 6.9, ISO 19005-4 section 6.10. `{n}` becomes the first number from 1 that
/// no configuration's name already is — compared as text, which is how the validator compares
/// them — so the names are unique among themselves and among the producer's. `None` where the
/// file states two configurations of one name, which this does not answer, or a configuration
/// needing a name inside a `/Configs` array that is an object of its own, which this walk does not
/// rewrite; the requirement keeps its refusal in both.
pub(super) fn configuration_names(
    document: &Document,
    template: &str,
) -> Option<ConfigurationNames> {
    let catalog = document.catalog().ok()?;
    let properties = document
        .get_key(&catalog, "OCProperties")
        .as_dict()
        .cloned()?;
    // Each configuration in the order the requirement meets them, with where it is written.
    let mut configurations: Vec<(Option<ObjectId>, Option<usize>, Dictionary)> = Vec::new();
    if let Some(entry) = properties.get("D")
        && let Some(configuration) = document.resolve(entry).as_dict()
    {
        configurations.push((entry.as_reference(), None, configuration.clone()));
    }
    match properties.get("Configs") {
        Some(Object::Array(items)) => {
            for (index, item) in items.iter().enumerate() {
                if let Some(configuration) = document.resolve(item).as_dict() {
                    configurations.push((item.as_reference(), Some(index), configuration.clone()));
                }
            }
        }
        // A `/Configs` that is an object of its own: a configuration it names by reference is
        // named in its own object, and one written directly inside it is past what this walk
        // rewrites — `usize::MAX` marks it, and the loop below refuses where one needs a name.
        Some(entry) => {
            let resolved = document.resolve(entry);
            for item in resolved.as_array().unwrap_or_default() {
                if let Some(configuration) = document.resolve(item).as_dict() {
                    configurations.push((
                        item.as_reference(),
                        Some(usize::MAX),
                        configuration.clone(),
                    ));
                }
            }
        }
        None => {}
    }
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut unnamed = Vec::new();
    for (at, place, configuration) in configurations {
        match document.get_key(&configuration, "Name").as_string() {
            Some(bytes) => {
                if !used.insert(pdf_syntax::text_string(bytes)) {
                    return None;
                }
            }
            None if at.is_none() && place == Some(usize::MAX) => return None,
            None => unnamed.push((at, place)),
        }
    }
    if unnamed.is_empty() {
        return None;
    }
    let mut found = ConfigurationNames::default();
    let mut number = 0usize;
    for (at, place) in unnamed {
        let name = loop {
            number = number.saturating_add(1);
            let candidate = template.replacen("{n}", &number.to_string(), 1);
            if !used.contains(&candidate) {
                break candidate;
            }
        };
        used.insert(name.clone());
        match at {
            Some(id) => {
                found.at.insert(id, name);
            }
            None => {
                found.direct.insert(place, name);
            }
        }
    }
    if !found.direct.is_empty() {
        match catalog.get("OCProperties") {
            Some(Object::Reference(at)) => found.properties = Some(*at),
            Some(Object::Dictionary(_)) => found.in_catalog = true,
            _ => return None,
        }
    }
    Some(found)
}

/// Why an `/AS` entry could not be removed.
const AUTOMATIC_STATE_NOT_REACHABLE: &str = "an optional content configuration here states the AS \
     entry ISO 19005-2 section 6.9 forbids, and the configuration is not in a place this \
     conversion can rewrite \u{2014} the catalog states no OCProperties dictionary, or a Configs \
     array is an object of its own holding the configuration directly inside it, where this walk \
     rewrites dictionaries rather than arrays";

/// The optional content configurations whose `/AS` entry goes, and where each one is.
///
/// Three places rather than one, because §8.11.4.3's configuration dictionaries may be written at
/// any of them: an object of their own, directly inside an `/OCProperties` that is an object, or
/// directly inside an `/OCProperties` the catalog itself states. The rewrite reaches each by
/// editing the dictionary it is in, which is what lets it compose with
/// [`completed_orders`]' edits to the same dictionaries rather than overwriting them.
#[derive(Debug, Default)]
pub(super) struct AutomaticStates {
    /// Each configuration that is an object of its own and states `/AS`.
    pub(super) at: BTreeSet<ObjectId>,
    /// The `/OCProperties` object holding a configuration that states `/AS` directly inside it.
    pub(super) properties: Option<ObjectId>,
    /// Whether the catalog states such an `/OCProperties` dictionary directly.
    pub(super) in_catalog: bool,
}

/// Every optional content configuration that states the `/AS` ISO 19005-2 section 6.9 forbids.
///
/// A structural read rather than a findings one, for [`completed_orders`]' reason: the edit is the
/// removal of one key, and a findings list is capped where a document's configurations are not.
pub(super) fn automatic_states(document: &Document) -> Result<AutomaticStates, Because> {
    let Ok(catalog) = document.catalog() else {
        return Err(Because::NotBuiltYet(AUTOMATIC_STATE_NOT_REACHABLE));
    };
    let Some(properties) = document
        .get_key(&catalog, "OCProperties")
        .as_dict()
        .cloned()
    else {
        return Err(Because::NotBuiltYet(AUTOMATIC_STATE_NOT_REACHABLE));
    };
    let mut found = AutomaticStates::default();
    let mut any_direct = false;
    for key in ["D", "Configs"] {
        let Some(entry) = properties.get(key) else {
            continue;
        };
        match (key, entry) {
            ("D", entry) => any_direct |= one_automatic_state(document, entry, &mut found),
            (_, Object::Array(items)) => {
                for item in items.iter() {
                    any_direct |= one_automatic_state(document, item, &mut found);
                }
            }
            (_, entry) => {
                // A `/Configs` stated as another object. A configuration it names by reference is
                // rewritten in its own object; one written directly inside that array is what the
                // refusal is for, because this walk edits dictionaries and the array is neither.
                let resolved = document.resolve(entry);
                for item in resolved.as_array().map_or_default(<[Object]>::to_vec) {
                    if one_automatic_state(document, &item, &mut found) {
                        return Err(Because::NotBuiltYet(AUTOMATIC_STATE_NOT_REACHABLE));
                    }
                }
            }
        }
    }
    if any_direct {
        match catalog.get("OCProperties") {
            Some(Object::Reference(at)) => found.properties = Some(*at),
            Some(Object::Dictionary(_)) => found.in_catalog = true,
            _ => return Err(Because::NotBuiltYet(AUTOMATIC_STATE_NOT_REACHABLE)),
        }
    }
    Ok(found)
}

/// One configuration entry: `true` where it states `/AS` and is written directly.
///
/// A configuration reached by reference is recorded in [`AutomaticStates::at`] and the entry that
/// names it is left exactly as its producer wrote it.
fn one_automatic_state(document: &Document, entry: &Object, found: &mut AutomaticStates) -> bool {
    let resolved = document.resolve(entry);
    let Some(configuration) = resolved.as_dict() else {
        return false;
    };
    if configuration.get("AS").is_none() {
        return false;
    }
    match entry.as_reference() {
        Some(at) => {
            found.at.insert(at);
            false
        }
        None => true,
    }
}

/// One configuration entry: the completed value where it is direct, and `None` otherwise.
///
/// A configuration reached by reference is recorded in [`CompletedOrders::at`] and the entry that
/// names it is left exactly as its producer wrote it.
fn one_configuration(
    document: &Document,
    entry: &Object,
    groups: &[Object],
    found: &mut CompletedOrders,
) -> Result<Option<Object>, Because> {
    let resolved = document.resolve(entry);
    let Some(configuration) = resolved.as_dict() else {
        return Ok(None);
    };
    let order = document.get_key(configuration, "Order");
    let Some(order) = order.as_array() else {
        return Ok(None);
    };
    let mut referenced = BTreeSet::new();
    let read = order_references(order, 0, &mut referenced);
    found.compared = found
        .compared
        .saturating_add(read)
        .saturating_add(groups.len());
    if found.compared > MOST_ORDER_ENTRIES {
        return Err(Because::NotBuiltYet(ORDERS_TOO_LONG));
    }
    let missing: Vec<Object> = groups
        .iter()
        .filter(|group| {
            group
                .as_reference()
                .is_some_and(|id| !referenced.contains(&id))
        })
        .cloned()
        .collect();
    if missing.is_empty() {
        return Ok(None);
    }
    let mut completed = order.to_vec();
    completed.extend(missing);
    if let Some(at) = entry.as_reference() {
        found.at.insert(at, completed);
        return Ok(None);
    }
    let mut out = configuration.clone();
    out.insert(Name::new(&b"Order"[..]), Object::Array(completed.into()));
    Ok(Some(Object::Dictionary(out)))
}

/// Every optional content group an `/Order` array references, however deeply nested.
///
/// The entries are read as the array states them rather than resolved, which is what the
/// validator's own reading of this rule does: §8.11.4.3 makes the array's elements optional
/// content group dictionaries and arrays, and a group is named by reference. Returns how many
/// entries were read.
fn order_references(order: &[Object], depth: usize, into: &mut BTreeSet<ObjectId>) -> usize {
    if depth >= MAX_ORDER_DEPTH {
        return 0;
    }
    let mut read = order.len();
    for entry in order {
        match entry {
            Object::Reference(id) => {
                into.insert(*id);
            }
            Object::Array(nested) => {
                let nested = order_references(nested, depth.saturating_add(1), into);
                read = read.saturating_add(nested);
            }
            _ => {}
        }
    }
    read
}

/// Why a deprecated XMP packet header attribute could not be cut out.
const PACKET_HEADER_NOT_CUTTABLE: &str = "an XMP packet in this file states the deprecated bytes \
     or encoding attribute in its header, and the header is not one this conversion can edit — \
     the finding names no object, or the stream it names holds no readable packet, or the \
     attribute is written in a shape whose value has no delimiter to cut to. Both attributes \
     describe the packet's own framing, so removing one loses nothing a reader of the packet \
     uses; what is refused here is guessing where one ends";

/// Every metadata stream whose packet header is to lose a deprecated attribute.
///
/// ISO 19005-2 section 6.6.2.1, ISO 19005-4 section 6.7.2.1. The findings name the stream, and
/// both attributes are reported at it — so a packet stating both is one object here rather than
/// two, which is what [`Sites`] is a set for.
pub(super) fn packet_headers(input: &pdf_archive::Report) -> Result<Sites, Because> {
    let (at, elsewhere) = objects_named(input, &["metadata/xmp-packet-header-attributes"])?;
    if elsewhere {
        return Err(Because::NotBuiltYet(PACKET_HEADER_NOT_CUTTABLE));
    }
    Ok(Sites {
        at,
        ..Sites::default()
    })
}

/// Why a TrueType font's encoding entry is left as its producer wrote it.
const TRUETYPE_ENCODING_NOT_PROVEN: &str = "a TrueType font in this file states an encoding \
     ISO 19005 does not admit for it, and the entry cannot be changed without changing what a \
     code draws. §9.6.5.4 makes the encoding decide which cmap subtable a code is looked up \
     through, so this conversion proves the change first: the font is loaded as the file states \
     it and again as it would be written, and every code its content streams actually showed has \
     to reach the same glyph both ways. This font either failed that comparison, or embeds no \
     program of its own — in which case what its codes draw is not a fact about the document at \
     all — or showed more text than the survey kept, so that *every* is a word nothing here can \
     say";

/// Whether two readings of one font dictionary select the same glyph for every code shown.
///
/// **The codes the content streams drew, rather than every code a byte could be**, and the
/// choice is this tree's own precedent read twice over: `super::fonts` restates the advances of
/// the glyphs a font *showed*, and `super::to_unicode` derives a `CMap` over the codes a content
/// stream *showed*. A code no operator ever passed to this font draws nothing, so no mark moves
/// when the glyph it would have reached changes — and holding the rewrite to all 256 would
/// refuse almost every real font, because a full Latin face resolves the upper half of
/// `StandardEncoding` and `WinAnsiEncoding` to different glyphs by construction.
///
/// `None` where the survey kept only a prefix of what was drawn: `shown_complete` is
/// `pdf_archive`'s own warning that a rule asking whether *every* shown code is sound may not
/// read this list, and this is exactly such a rule.
fn selects_the_same_glyphs(
    shown: &[Vec<u8>],
    complete: bool,
    before: &LoadedFont,
    after: &LoadedFont,
) -> Option<bool> {
    if !complete {
        return None;
    }
    Some(shown.iter().all(|text| {
        before
            .decode(text)
            .into_iter()
            .all(|code| before.glyph_index(code) == after.glyph_index(code))
    }))
}

/// The distinct strings one font object drew, and whether that list is all of them.
///
/// A font no content stream selected drew nothing, which is a complete list of no strings where
/// every one was read: the rewrite is then free, because no operator in the file passes a code to
/// this font at all.
fn shown_by(shown: &ShownByObject<'_>, font: ObjectId) -> (Vec<Vec<u8>>, bool) {
    let strings = shown.font(font).map_or_else(Vec::new, |selected| {
        selected.shown.keys().cloned().collect()
    });
    (strings, shown.holds_every_string(font))
}

/// One font dictionary, loaded as this file states it, for a comparison to be made against.
///
/// `None` where the font cannot be read at all, and where it carries **no program of its own**:
/// a font whose face this program chose has no appearance the document determines, so a glyph
/// comparison over it would be comparing this reader's substitution with itself rather than
/// proving anything about the file.
pub(super) fn loaded_as_stated(document: &Document, dict: &Dictionary) -> Option<LoadedFont> {
    let font = LoadedFont::load(document, dict, "").ok()?;
    (!font.is_substituted()).then_some(font)
}

/// Every symbolic TrueType font whose `/Encoding` is to be removed.
///
/// ISO 19005-2 section 6.2.11.6, ISO 19005-4 section 6.2.10.6. Which fonts are symbolic is the
/// validator's reading of the descriptor's flags rather than a second one made here; what this
/// adds is the proof that the entry can go without moving a mark.
pub(super) fn symbolic_truetype_encodings(
    document: &Document,
    input: &pdf_archive::Report,
    survey: &Survey,
    spare: &mut Spare,
) -> Result<Sites, Because> {
    let (named, elsewhere) = objects_named(input, &["fonts/symbolic-truetype-states-no-encoding"])?;
    if elsewhere {
        return Err(Because::NotBuiltYet(TRUETYPE_ENCODING_NOT_PROVEN));
    }
    let mut at = BTreeSet::new();
    let mut to_unicode = BTreeMap::new();
    let shown_fonts = ShownByObject::of(survey);
    for id in named {
        let resolved = document.get(id);
        let dict =
            dictionary_of(&resolved).ok_or(Because::NotBuiltYet(TRUETYPE_ENCODING_NOT_PROVEN))?;
        let (shown, complete) = shown_by(&shown_fonts, id);
        // ISO 32000-2 §9.6.5.4 is about the glyph a shown code selects, so a font no operator
        // shows a code in selects none under either dictionary: there is nothing to compare, and
        // a program to load the comparison with is not needed (ADR 4854). Where the removal ends
        // the font's exemption from the `/ToUnicode` rule, the map that rule asks for is written
        // from the encoding being removed, which no referenced code can contradict (ADR 4917).
        if shown.is_empty() && complete {
            if forfeits_the_to_unicode_exemption(document, input, dict) {
                let mapping = super::to_unicode::from_stated_encoding(document, dict)
                    .ok_or(Because::NotBuiltYet(TRUETYPE_ENCODING_NOT_PROVEN))?;
                let stream_at = spare
                    .take(document)
                    .ok_or(Because::NotBuiltYet(TRUETYPE_ENCODING_NOT_PROVEN))?;
                to_unicode.insert(id, (stream_at, super::to_unicode::cmap_stream(&mapping)));
            }
            at.insert(id);
            continue;
        }
        let before = loaded_as_stated(document, dict)
            .ok_or(Because::NotBuiltYet(TRUETYPE_ENCODING_NOT_PROVEN))?;
        let mut candidate = dict.clone();
        candidate.remove("Encoding");
        let after = LoadedFont::load(document, &candidate, "")
            .map_err(|_| Because::NotBuiltYet(TRUETYPE_ENCODING_NOT_PROVEN))?;
        if selects_the_same_glyphs(&shown, complete, &before, &after) != Some(true) {
            return Err(Because::NotBuiltYet(TRUETYPE_ENCODING_NOT_PROVEN));
        }
        // The encoding names characters too, and they stay in a map (ADR 10302).
        let shown: BTreeSet<u8> = shown.iter().flatten().copied().collect();
        if let Some(map) = super::to_unicode::for_a_removed_encoding(
            (document, Some(input.target)),
            dict,
            &before,
            &shown,
        )? {
            let stream_at = spare
                .take(document)
                .ok_or(Because::NotBuiltYet(TRUETYPE_ENCODING_NOT_PROVEN))?;
            to_unicode.insert(id, (stream_at, map));
        }
        at.insert(id);
    }
    Ok(Sites {
        at,
        to_unicode,
        ..Sites::default()
    })
}

/// Whether removing a symbolic font's `/Encoding` may leave it owing a `/ToUnicode` it does not
/// state.
///
/// ISO 19005-2 section 6.2.11.7.2 binds the `/ToUnicode` rule at levels A and U only, and exempts
/// a font that uses `MacRomanEncoding`, `MacExpertEncoding` or `WinAnsiEncoding` — an exemption the
/// font's `/Encoding` is what grants. Where the rule binds and the font states no `/ToUnicode`, the
/// removal may end the exemption and the output fail a rule the source met: a font no operator
/// shows is then given the map from the encoding removed (ADR 4917). A shown one is given it at every
/// target (`super::to_unicode::for_a_removed_encoding`).
pub(super) fn forfeits_the_to_unicode_exemption(
    document: &Document,
    input: &pdf_archive::Report,
    font: &Dictionary,
) -> bool {
    input
        .judgements
        .iter()
        .any(|judgement| judgement.id == "fonts/to-unicode-present")
        && document.get_key(font, "ToUnicode").is_null()
}

/// The two names ISO 19005 admits as a non-symbolic TrueType font's encoding, in the order they
/// are tried.
///
/// An order rather than a preference: a font that passes the proof under either name draws the
/// same glyphs under both, so which one is written is settled by nothing and is therefore settled
/// here.
const STANDARD_TRUETYPE_ENCODINGS: [&[u8]; 2] = [b"WinAnsiEncoding", b"MacRomanEncoding"];

/// Why no encoding is given where the font can be made symbolic instead: said by no report, since the
/// restated `cmap` answers the row.
pub(super) const ENCODING_COSTS_CHARACTERS: &str = "the encoding ISO 19005 asks of this font names a \
     character for a code the file defines none for, which this converter reads one for by counting on \
     past the end of a ToUnicode range";

/// The `/Encoding` value each non-symbolic TrueType font is to state.
#[derive(Debug, Default)]
pub(super) struct StandardEncodings {
    /// The value to write, per font object, in the source's numbering.
    pub(super) at: BTreeMap<ObjectId, Object>,
    /// The `/ToUnicode` written beside that value, per font object, and the object it is written
    /// as: where the encoding would name characters the file does not state (ADR 10272).
    pub(super) to_unicode: BTreeMap<ObjectId, (ObjectId, Object)>,
    /// The report's line for each of those maps.
    pub(super) said: BTreeMap<ObjectId, String>,
    /// Per font object, the codes this reader counted on to a character for that the archive reads
    /// no more: the loss `unknown-character` (ADR 10302).
    pub(super) unknown: BTreeMap<ObjectId, UnknownCharacters>,
    /// Those of [`Self::unknown`] that a font without the encoding would lose none of.
    pub(super) lost_to_the_encoding: BTreeSet<ObjectId>,
}

impl StandardEncodings {
    /// Without the maps of the fonts `is_removed` names, whose encoding another rewrite takes out.
    pub(super) fn beside_no_encoding_removed(
        mut self,
        is_removed: impl Fn(ObjectId) -> bool,
    ) -> Self {
        self.to_unicode.retain(|&id, _| !is_removed(id));
        self.said.retain(|&id, _| !is_removed(id));
        self.unknown.retain(|&id, _| !is_removed(id));
        self
    }

    /// Whether a font here loses characters it would keep made symbolic, with no encoding beside its map.
    /// Not at Levels U and A: ISO 19005-2 section 6.2.11.7.2 exempts the font from stating a character
    /// for every code by the encoding, and symbolic it would owe one for the counted code too.
    pub(super) fn costs_what_a_symbolic_font_keeps(&self, target: Target) -> bool {
        !self.lost_to_the_encoding.is_empty() && !matches!(target, Target::Two(Level::U | Level::A))
    }

    /// Hands each map written for a font whose `/ToUnicode` is written again to `maps`, which that
    /// font's row asks and answers for: the one stream then says what both rewrites need.
    pub(super) fn hand_over_to(&mut self, maps: &mut super::to_unicode::DerivedMaps) {
        let fonts: Vec<ObjectId> = self.to_unicode.keys().copied().collect();
        for id in fonts {
            let Some((_, stream)) = self.to_unicode.get(&id) else {
                continue;
            };
            if maps.replaced_by(id, stream.clone(), self.unknown.get(&id).cloned()) {
                self.to_unicode.remove(&id);
                self.unknown.remove(&id);
            }
        }
    }

    /// Gives the font `id`, whose dictionary is `out`, its `/Encoding` and the map that goes beside
    /// it; `false` where it is not one of these.
    pub(super) fn write_into(&self, id: ObjectId, out: &mut Dictionary) -> bool {
        let Some(value) = self.at.get(&id) else {
            return false;
        };
        out.insert(Name::new(&b"Encoding"[..]), value.clone());
        if let Some((at, _)) = self.to_unicode.get(&id) {
            out.insert(Name::new(&b"ToUnicode"[..]), Object::Reference(*at));
        }
        true
    }
}

/// Every non-symbolic TrueType font that is to be given one of §9.6.5.1's two admitted names.
///
/// ISO 19005-2 section 6.2.11.6, ISO 19005-4 section 6.2.10.6. **The value written keeps the
/// producer's own dictionary where they wrote one**: §9.6.5.1 lets `/Encoding` be a name or a
/// dictionary whose `/BaseEncoding` names one, and this requirement is about which name — so a
/// `/Differences` array beside it is left exactly as it was.
///
/// **An encoding names characters as well as glyphs**, and equal glyphs do not make the names the
/// file's: a map goes beside it where they are not ([`map_beside`]). `maps` is what the rows about
/// `/ToUnicode` write, where they write any. At part 2 such a map answers for every code shown, so the
/// encoding names none. At part 4 it leaves codes out, which the encoding would name, so the font has a
/// map beside it like any other ([`StandardEncodings::hand_over_to`], finding 3344-C01). `as_read` is
/// whether maps are written as this reader read them.
pub(super) fn standard_truetype_encodings(
    document: &Document,
    input: &pdf_archive::Report,
    survey: &Survey,
    (target, maps, as_read): (Target, Option<&super::to_unicode::DerivedMaps>, bool),
    spare: &mut Spare,
) -> Result<StandardEncodings, Because> {
    let (named, elsewhere) = objects_named(
        input,
        &["fonts/non-symbolic-truetype-uses-a-standard-encoding"],
    )?;
    if elsewhere {
        return Err(Because::NotBuiltYet(TRUETYPE_ENCODING_NOT_PROVEN));
    }
    let mut found = StandardEncodings::default();
    let shown_fonts = ShownByObject::of(survey);
    for id in named {
        let resolved = document.get(id);
        let dict =
            dictionary_of(&resolved).ok_or(Because::NotBuiltYet(TRUETYPE_ENCODING_NOT_PROVEN))?;
        let (shown, complete) = shown_by(&shown_fonts, id);
        // A font no operator shows a code in selects no glyph under any encoding, so either name
        // is written with nothing to compare and no program to load: ADR 4854's reading of the
        // symbolic font's row, which a font whose program is damaged and unshown needs here too
        // (ADR 9815).
        if shown.is_empty() && complete {
            let value = standard_encoding_value(document, dict, STANDARD_TRUETYPE_ENCODINGS[0]);
            found.at.insert(id, value);
            continue;
        }
        let before = loaded_as_stated(document, dict)
            .ok_or(Because::NotBuiltYet(TRUETYPE_ENCODING_NOT_PROVEN))?;
        let (written, after) = STANDARD_TRUETYPE_ENCODINGS
            .into_iter()
            .find_map(|name| {
                let value = standard_encoding_value(document, dict, name);
                let mut candidate = dict.clone();
                candidate.insert(Name::new(&b"Encoding"[..]), value.clone());
                let after = LoadedFont::load(document, &candidate, "").ok()?;
                (selects_the_same_glyphs(&shown, complete, &before, &after) == Some(true))
                    .then_some((value, after))
            })
            .ok_or(Because::NotBuiltYet(TRUETYPE_ENCODING_NOT_PROVEN))?;
        let rewritten = maps.is_some_and(|maps| maps.at.contains_key(&id));
        let otherwise = match maps {
            Some(maps) if rewritten && !maps.the_producers.contains(&id) => Otherwise::WhatWasRead,
            _ => Otherwise::TheProducers { as_read },
        };
        if (!rewritten || target.part() == Part::Four)
            && let Some(used) = shown_fonts.font(id)
            && let Some(map) =
                map_beside((document, target), dict, (&before, &after), used, otherwise)
        {
            let stream_at = spare
                .take(document)
                .ok_or(Because::NotBuiltYet(TRUETYPE_ENCODING_NOT_PROVEN))?;
            let line = format!(
                "font object {} {} ({}): a ToUnicode map beside the encoding written, which names \
                 characters the file does not state; of the {} codes shown, {} read as unknown \
                 (U+FFFD) and the others as they do in the source",
                id.number,
                id.generation,
                super::to_unicode::unknown::font_name(document, dict, "no BaseFont"),
                map.shown,
                map.unknown,
            );
            found.said.insert(id, line);
            if let Some(lost) = map.lost {
                found.unknown.insert(id, lost);
                // The producer's own map, where nothing else asks for another, keeps every count.
                if map.lost_to_a_name || !rewritten {
                    found.lost_to_the_encoding.insert(id);
                }
            }
            found.to_unicode.insert(id, (stream_at, map.stream));
        }
        found.at.insert(id, written);
    }
    Ok(found)
}

/// The `/Encoding` value a font stating this base encoding would have.
///
/// A bare name where the font states none or states one, and the producer's own encoding
/// dictionary with its `/BaseEncoding` restated where they wrote a dictionary — which is the
/// shape §9.6.5.1 gives the two spellings.
fn standard_encoding_value(document: &Document, font: &Dictionary, base: &[u8]) -> Object {
    match document.get_key(font, "Encoding") {
        Object::Dictionary(mut stated) => {
            stated.insert(
                Name::new(&b"BaseEncoding"[..]),
                Object::Name(Name::new(base)),
            );
            Object::Dictionary(stated)
        }
        _ => Object::Name(Name::new(base)),
    }
}

/// Why a Type 3 font's `.notdef` glyph is not renamed.
const TYPE3_NOTDEF_NOT_RENAMED: &str = "a Type 3 font in this file shows a code its encoding \
     names .notdef, which ISO 19005 section 6.2.11.8 forbids a text-showing operator to \
     reference. Its glyph is the producer's own procedure, so this conversion gives that \
     procedure another name and changes no mark; here the font's encoding or glyph procedures \
     could not be read as ISO 32000-2 \u{a7}9.6.4 states them, or the finding names no font \
     object";

/// The `/Encoding` and `/CharProcs` each Type 3 font is to state with its `.notdef` renamed.
#[derive(Debug, Default)]
pub(super) struct Type3Renames {
    /// Per font object, in the source's numbering, the two values to write.
    pub(super) at: BTreeMap<ObjectId, (Object, Object)>,
}

/// Every Type 3 font whose `.notdef` glyph is to be given another name.
///
/// ISO 19005-2 section 6.2.11.8, ISO 19005-4 section 6.2.10.9: no text-showing operator references
/// the `.notdef` glyph. ISO 32000-2 §9.6.4 keys a Type 3 font's glyph descriptions by name in
/// `/CharProcs` and selects them through the encoding's `/Differences`, so the glyph a code draws
/// is the procedure of the name the encoding gives it — and giving that procedure another name, in
/// both places, draws the same marks while referencing no `.notdef`. ADR 0816's fence is about a
/// *program*, whose `.notdef` is glyph 0 by position and cannot be renamed; a Type 3 font has no
/// program, and a font the requirement names that is not one keeps the fence's refusal.
///
/// The new name is the first of `notdef`, `notdef.1`, `notdef.2`, … that neither dictionary
/// already uses. No glyph name in a Type 3 font is read by any rule but its own encoding's, and
/// §9.10.2's text methods find nothing for either name in the Adobe Glyph List, so what the code
/// extracts to is unchanged.
pub(super) fn type3_notdef_renames(
    document: &Document,
    input: &pdf_archive::Report,
) -> Result<Type3Renames, Because> {
    let refused = Because::NotBuiltYet(TYPE3_NOTDEF_NOT_RENAMED);
    let (named, elsewhere) = objects_named(input, &["fonts/no-notdef-glyph-shown"])?;
    if elsewhere {
        return Err(refused);
    }
    let mut found = Type3Renames::default();
    for id in named {
        let resolved = document.get(id);
        let dict = dictionary_of(&resolved).ok_or(refused.clone())?;
        if document
            .get_key(dict, "Subtype")
            .as_name()
            .map(Name::as_bytes)
            != Some(&b"Type3"[..])
        {
            return Err(Because::TheFence(
                super::decision::THE_GLYPH_IS_NOT_IN_THE_PROGRAM,
            ));
        }
        let Object::Dictionary(mut encoding) = document.get_key(dict, "Encoding") else {
            return Err(refused);
        };
        let Object::Array(differences) = document.get_key(&encoding, "Differences") else {
            return Err(refused);
        };
        let procedures = document.get_key(dict, "CharProcs");
        let mut procedures = procedures.as_dict().cloned().ok_or(refused.clone())?;
        let differences: Vec<Object> = differences
            .iter()
            .map(|item| document.resolve(item))
            .collect();
        let stated: BTreeSet<&[u8]> = differences
            .iter()
            .filter_map(Object::as_name)
            .map(Name::as_bytes)
            .collect();
        let taken = |candidate: &str| {
            procedures.get(candidate).is_some() || stated.contains(candidate.as_bytes())
        };
        // One more candidate than there are names in the two places, so one of them is free.
        let bound = procedures.len().saturating_add(differences.len());
        let fresh = std::iter::once("notdef".to_owned())
            .chain((1..=bound).map(|n| format!("notdef.{n}")))
            .find(|candidate| !taken(candidate))
            .ok_or(refused.clone())?;
        let renamed: Vec<Object> = differences
            .into_iter()
            .map(|item| match item.as_name() {
                Some(name) if name.as_bytes() == b".notdef" => {
                    Object::Name(Name::new(fresh.as_bytes()))
                }
                _ => item,
            })
            .collect();
        encoding.insert(
            Name::new(&b"Differences"[..]),
            Object::Array(renamed.into()),
        );
        if let Some(procedure) = procedures.remove(".notdef") {
            procedures.insert(Name::new(fresh.as_bytes()), procedure);
        }
        found.at.insert(
            id,
            (Object::Dictionary(encoding), Object::Dictionary(procedures)),
        );
    }
    Ok(found)
}

/// Why a code that reaches its glyph by a mapping of this reader's choosing is left so.
///
/// The half of ISO 19005-2 section 6.2.11.6 this conversion does not reach.
/// [`standard_route_names`] says where it does.
const STANDARD_ROUTE_NOT_PROVEN: &str = "a TrueType font in this file shows a character code \
     that reaches its glyph only through a mapping ISO 32000-2 \u{a7}9.6.5.4 leaves to the \
     processor, or its encoding's Differences array states a name the Adobe Glyph List does not \
     hold, and ISO 19005-2 section 6.2.11.6 requires the subclause's own route and only the \
     list's names. This conversion names such a \
     code's glyph in the encoding's Differences array where the file itself says which glyph it \
     is \u{2014} a non-symbolic font, a ToUnicode stating the code's one character, and a (3, 1) \
     subtable in the program mapping that character to the glyph this reader drew \u{2014} and \
     then proves it: the font is loaded again with the names written, and every code its \
     content streams showed has to reach the glyph it reached before, by the subclause's own \
     steps. A name the encoding's Differences array states outside the Adobe Glyph List is \
     renamed the same way, at its code, to the list's own name for the character the ToUnicode \
     states, and proved the same way. Where the ToUnicode states several characters for such a \
     code, or one the list does not name, the name is the list's for a character the (3, 1) \
     subtable maps to the glyph this reader drew. This font did not meet one of those \
     conditions, failed the proof, states a Differences name whose code the ToUnicode maps to \
     nothing or whose glyph no character the list names reaches in the (3, 1) subtable, also \
     states a base encoding ISO 19005 does not admit, or showed more text than the survey kept. \
     Where this \
     conversion can also prove it, the same row is met by stating the route in the program's \
     cmap instead, and it did not do that for this file either";

/// The `/Encoding` value each non-symbolic TrueType font is to state so that every code it shows
/// reaches its glyph by §9.6.5.4's own steps.
#[derive(Debug, Default)]
pub(super) struct StandardRouteNames {
    /// The value to write, per font object, in the source's numbering.
    pub(super) at: BTreeMap<ObjectId, Object>,
}

/// Every TrueType font whose shown codes, and whose names outside the Adobe Glyph List, are to be
/// named in a `/Differences` array by the list's own names.
///
/// ISO 19005-2 section 6.2.11.6, ISO 19005-4 section 6.2.10.6: a rendered TrueType font's codes
/// reach glyphs by ISO 32000-2 §9.6.5.4's route, never by a mapping the reader chose. For a
/// non-symbolic font that route runs code, glyph name, Adobe Glyph List, (3, 1) subtable — so a
/// code whose glyph the program's (3, 1) subtable maps from some character is reached by the
/// route once the encoding names that character's glyph. Which character is the file's own
/// statement, the `/ToUnicode` (§9.10.3), and it is the one `pdf_font` drew the code through
/// (ADR 1943); ISO 32000-2 Annex D.2's note on the duplicate space code is the standard's own
/// example of a `/Differences` entry doing exactly this.
///
/// **The program is not touched here**: §9.6.5.1 makes the encoding a font dictionary entry, and
/// writing a name there changes which glyph a code selects only where the proof below would
/// fail. The names written are the Adobe Glyph List's, and the program carries the (3, 1)
/// subtable by construction, which is the subclause's third paragraph met. Where this
/// preparation refuses, the row is met by the restated `cmap` instead
/// (`super::fonts::truetype_cmaps_restated`, `doc/adr/2520`).
///
/// **The same names answer the clause's third paragraph** (`doc/adr/8309`): a non-symbolic font
/// states a `/Differences` array only where every name in it is in the Adobe Glyph List. A name
/// outside it is replaced, at its code, by the list's own name for the one character the font's
/// `/ToUnicode` states for that code. Where the `/ToUnicode` states several characters for the
/// code, or one the list names nothing for, the name is the list's for a character the program's
/// (3, 1) subtable maps to the glyph drawn (`doc/adr/8382`, [`Naming::listed_name`]); a code the
/// `/ToUnicode` maps to nothing, or whose glyph no listed character reaches, keeps the refusal.
/// Every such code is proved as a shown one is, whether a page shows it or not, and the array
/// written is asked the validator's own question again.
///
/// # The proof
///
/// [`SymbolicTrueTypeEncodingRemoved`](super::rewrite::Rewrite)'s, made stricter: the font is
/// loaded with the names written, and every code a content stream showed must select the glyph it
/// selected before **and** must no longer need a mapping of the reader's choosing. A font failing
/// either is refused with [`STANDARD_ROUTE_NOT_PROVEN`] rather than written.
pub(super) fn standard_route_names(
    document: &Document,
    input: &pdf_archive::Report,
    survey: &Survey,
) -> Result<StandardRouteNames, Because> {
    let refused = Because::NotBuiltYet(STANDARD_ROUTE_NOT_PROVEN);
    let (named, elsewhere) = objects_named(input, &STANDARD_ROUTE_NAME_ROWS)?;
    // A font whose base encoding is also being restated would have two values written into one
    // entry; the two proofs are each made against the font as the file states it.
    let (restated, _) = objects_named(
        input,
        &["fonts/non-symbolic-truetype-uses-a-standard-encoding"],
    )?;
    if elsewhere || !named.is_disjoint(&restated) {
        return Err(refused);
    }
    let mut found = StandardRouteNames::default();
    let shown_fonts = ShownByObject::of(survey);
    for id in named {
        let resolved = document.get(id);
        let dict = dictionary_of(&resolved).ok_or(refused.clone())?;
        let before = loaded_as_stated(document, dict).ok_or(refused.clone())?;
        let (shown, complete) = shown_by(&shown_fonts, id);
        if !complete {
            return Err(refused);
        }
        let mut differences: BTreeMap<u32, String> = BTreeMap::new();
        let naming = Naming::new(document, dict, &before);
        for text in &shown {
            for code in before.decode(text) {
                if !before.glyph_needed_a_reader_chosen_mapping(code) {
                    continue;
                }
                let name = naming.listed_name(code).ok_or(refused.clone())?;
                differences.insert(code.value(), name);
            }
        }
        // A name the Adobe Glyph List does not hold is renamed at its code whether a page shows
        // it or not, because the row asks of every name the array states (`doc/adr/8309`).
        let unlisted = unlisted_codes(document, dict).ok_or(refused.clone())?;
        for &code in &unlisted {
            let name = naming
                .listed_name(Code::single_byte(code))
                .ok_or(refused.clone())?;
            differences.insert(u32::from(code), name);
        }
        let value = with_differences(document, dict, &differences).ok_or(refused.clone())?;
        let mut candidate = dict.clone();
        candidate.insert(Name::new(&b"Encoding"[..]), value.clone());
        let after = LoadedFont::load(document, &candidate, "").map_err(|_| refused.clone())?;
        let same_glyph_by_the_route = |code: Code| {
            before.glyph_index(code) == after.glyph_index(code)
                && !after.glyph_needed_a_reader_chosen_mapping(code)
        };
        let by_the_route = shown
            .iter()
            .all(|text| before.decode(text).into_iter().all(same_glyph_by_the_route))
            && unlisted
                .iter()
                .all(|&code| same_glyph_by_the_route(Code::single_byte(code)))
            && pdf_font::stated::unlisted_differences(document, &candidate).is_empty();
        if !by_the_route {
            return Err(refused);
        }
        found.at.insert(id, value);
    }
    Ok(found)
}

/// Which name of the Adobe Glyph List each code of one font is given.
struct Naming<'a> {
    /// The font as the file states it.
    before: &'a LoadedFont,
    /// The font's `/ToUnicode`, read as [`LoadedFont`] reads it.
    stated: pdf_font::tounicode::ToUnicode,
    /// The document and the font, for the program's characters.
    font: (&'a Document, &'a Dictionary),
    /// The lowest character the list names for each glyph of the program's (3, 1) subtable, read
    /// once, where a code first needs it.
    by_glyph: std::cell::OnceCell<Option<BTreeMap<u16, char>>>,
}

impl<'a> Naming<'a> {
    fn new(document: &'a Document, font: &'a Dictionary, before: &'a LoadedFont) -> Self {
        Self {
            before,
            stated: pdf_font::to_unicode(document, font),
            font: (document, font),
            by_glyph: std::cell::OnceCell::new(),
        }
    }

    /// The list's name under which `code` reaches, by ISO 32000-2 §9.6.5.4's route, the glyph this
    /// reader drew for it, or `None` where the file says nothing that chooses one.
    ///
    /// First the list's name for the one character the `/ToUnicode` states for the code
    /// (`doc/adr/8309`). Where it states several characters, or one the list names nothing for,
    /// the program's own (3, 1) subtable says which characters select the glyph drawn, and the
    /// lowest of them the list names is taken (`doc/adr/8382`): §9.10.2's first method still
    /// takes the code's text from the `/ToUnicode`, so the name changes the route and not the
    /// text. Which of several such characters is a choice, and any of them reaches the glyph.
    /// A code the `/ToUnicode` maps to nothing keeps the refusal, because §9.10.2's second method
    /// would then read its text from the name written here, which the file never stated.
    fn listed_name(&self, code: Code) -> Option<String> {
        if let Some(name) = self.before.stated_character(code).and_then(listed_name_of) {
            return Some(name);
        }
        if !self.stated.states(code) {
            return None;
        }
        let glyph = self.before.glyph_index(code)?;
        let (document, font) = self.font;
        let by_glyph = self
            .by_glyph
            .get_or_init(|| listed_characters_by_glyph(document, font));
        by_glyph
            .as_ref()?
            .get(&glyph)
            .copied()
            .and_then(listed_name_of)
    }
}

/// How many entries of a (3, 1) subtable are read: one for each Unicode scalar value.
const MAX_SUBTABLE_ENTRIES: usize = 0x11_0000;

/// The lowest character the Adobe Glyph List names that the embedded program's (3, 1) subtable maps
/// to each glyph, `None` where the font embeds no `sfnt` program under `/FontFile2` or the program
/// states no (3, 1) subtable.
///
/// ISO 32000-2 §9.6.5.4: "the Unicode value shall be mapped to a glyph description according to
/// the (3, 1) subtable", so a character this subtable maps to a glyph is one a listed name reaches
/// that glyph through.
fn listed_characters_by_glyph(
    document: &Document,
    font: &Dictionary,
) -> Option<BTreeMap<u16, char>> {
    use skrifa::raw::TableProvider as _;
    use skrifa::raw::tables::cmap::PlatformId;
    let descriptor = document.get_key(font, "FontDescriptor");
    let Object::Stream(program) = document.get_key(descriptor.as_dict()?, "FontFile2") else {
        return None;
    };
    let bytes = document.decoded_stream_data(&program)?;
    let face = skrifa::FontRef::new(&bytes).ok()?;
    let cmap = face.cmap().ok()?;
    let record = cmap
        .encoding_records()
        .iter()
        .find(|record| record.platform_id() == PlatformId::Windows && record.encoding_id() == 1)?;
    let subtable = record.subtable(cmap.offset_data()).ok()?;
    let mut found: BTreeMap<u16, char> = BTreeMap::new();
    for (value, glyph) in subtable.iter().take(MAX_SUBTABLE_ENTRIES) {
        let (Some(character), Ok(glyph)) = (char::from_u32(value), u16::try_from(glyph.to_u32()))
        else {
            continue;
        };
        // Glyph 0 is the program's missing glyph, which a subtable gives a character it has no
        // glyph for: no character selects it, so a code drawn with it is not named for one.
        if glyph == 0 || listed_name_of(character).is_none() {
            continue;
        }
        found
            .entry(glyph)
            .and_modify(|lowest| *lowest = (*lowest).min(character))
            .or_insert(character);
    }
    Some(found)
}

/// The two rows [`standard_route_names`] answers by naming glyphs in a font's `/Differences`.
pub(super) const STANDARD_ROUTE_NAME_ROWS: [&str; 2] = [
    "fonts/truetype-codes-reach-glyphs-by-the-standard-route",
    "fonts/non-symbolic-truetype-differences-are-listed-names",
];

/// The Adobe Glyph List's own row for `character`, or `None` where the list holds none.
///
/// ISO 19005-2 section 6.2.11.6 asks whether a name is *in* the list, so a `uniXXXX` name the
/// list's algorithm would derive is not an answer ([`pdf_font::encoding::is_listed`],
/// `doc/adr/2540`).
fn listed_name_of(character: char) -> Option<String> {
    pdf_font::encoding::glyph_name(character).filter(|name| pdf_font::encoding::is_listed(name))
}

/// The codes the font's `/Differences` array names with a glyph name the Adobe Glyph List does
/// not hold, in the array's own reading (§9.6.5.1: an integer starts a run of codes).
///
/// Empty for a font whose encoding states no array; `None` for an array this does not read,
/// which [`with_differences`] would not rewrite either.
fn unlisted_codes(document: &Document, font: &Dictionary) -> Option<Vec<u8>> {
    let encoding = document.get_key(font, "Encoding");
    let Some(encoding) = encoding.as_dict() else {
        return Some(Vec::new());
    };
    let Object::Array(stated) = document.get_key(encoding, "Differences") else {
        return Some(Vec::new());
    };
    let mut next: Option<u32> = None;
    let mut unlisted = Vec::new();
    for item in stated.iter() {
        match document.resolve(item) {
            Object::Integer(start) => next = u32::try_from(start).ok(),
            Object::Name(name) => {
                let code = next?;
                // Read as the validator reads it (`pdf_font::stated::unlisted_differences`).
                let text = String::from_utf8_lossy(name.as_bytes());
                if !pdf_font::encoding::is_listed(&text) {
                    unlisted.push(u8::try_from(code).ok()?);
                }
                next = code.checked_add(1);
            }
            _ => return None,
        }
    }
    Some(unlisted)
}

/// The font's `/Encoding` with these codes' names stated in its `/Differences` array.
///
/// A name becomes a dictionary whose `/BaseEncoding` is that name; a dictionary keeps every entry
/// its producer wrote, and its array is rewritten from the codes it already named with these laid
/// over them. Each code is written as its own run, `[code /name]`, which §9.6.5.1's array grammar
/// reads the same as any longer run. `None` for a font stating no encoding, or one this does not
/// read as a name or a dictionary: such a font takes §9.6.5.4's symbolic route, which a
/// `/Differences` array does not reach.
fn with_differences(
    document: &Document,
    font: &Dictionary,
    named: &BTreeMap<u32, String>,
) -> Option<Object> {
    let mut encoding = match document.get_key(font, "Encoding") {
        Object::Name(base) => {
            let mut fresh = Dictionary::new();
            fresh.insert(Name::new(&b"BaseEncoding"[..]), Object::Name(base));
            fresh
        }
        Object::Dictionary(stated) => stated,
        _ => return None,
    };
    let mut codes: BTreeMap<u32, Object> = BTreeMap::new();
    if let Object::Array(stated) = document.get_key(&encoding, "Differences") {
        let mut next: Option<u32> = None;
        for item in stated.iter() {
            match document.resolve(item) {
                Object::Integer(start) => next = u32::try_from(start).ok(),
                Object::Name(name) => {
                    let code = next?;
                    codes.insert(code, Object::Name(name));
                    next = code.checked_add(1);
                }
                _ => return None,
            }
        }
    }
    for (code, name) in named {
        codes.insert(*code, Object::Name(Name::new(name.as_bytes())));
    }
    let mut array = Vec::new();
    for (code, name) in codes {
        array.push(Object::Integer(i64::from(code)));
        array.push(name);
    }
    encoding.insert(Name::new(&b"Differences"[..]), Object::Array(array.into()));
    Some(Object::Dictionary(encoding))
}

/// Why an `OutputIntents` array whose entries name genuinely different profiles is not collapsed.
///
/// The half of ISO 19005-2 section 6.2.3's sentence this rewrite does not reach, and the reason
/// is the clause's own: the entries name *different* destinations, so making them name one
/// throws the loser's away. The array is what tells a reader which device the file's colours
/// were prepared for, and choosing between two such statements is the operator's call rather
/// than this converter's.
const DESTINATION_PROFILES_DIFFER: &str = "two entries of this file's OutputIntents array name \
     destination profiles that are not the same bytes, and ISO 19005 section 6.2.3 requires one \
     object. Pointing both at one profile therefore discards a destination its producer stated — \
     which press or display the other standard's readers were to refer this file's colours to — \
     and nothing in the file says which of the two it meant. Where the two objects carry the \
     same profile, sharing one of them loses nothing and is done";

/// Why a destination profile written as a direct object is not shared.
const DESTINATION_PROFILE_NOT_A_REFERENCE: &str = "an entry of this file's OutputIntents array \
     states a DestOutputProfile that is not an indirect reference. \u{a7}7.3.8.1 requires every \
     stream to be an indirect object — ISO 32000-1:2008, 7.3.8.1 states the same sentence, so it \
     binds a part 2 target as well — so this value is not the ICC profile stream section 6.2.3 \
     requires, and there is no object for the other entries to share. What the entry was meant to \
     name is not in the file";

/// Why an output intent stating a profile reference and no profile of its own keeps its refusal.
const REFERENCE_IS_THE_ONLY_PROFILE: &str = "an output intent here names its destination profile \
     through DestOutputProfileRef alone, which puts the profile outside the file, and embeds no \
     DestOutputProfile beside it. Removing the reference would leave the intent naming no profile \
     at all, so the profile has to come into the file first: that is the external-data case of \
     doc/pdf-a-conversion-limits.md section 2.3, and it is not built for an output intent";

/// Why a profile reference listing an embedded file is not removed.
const REFERENCE_HOLDS_AN_EMBEDDED_FILE: &str = "an output intent here states a \
     DestOutputProfileRef whose URLs array lists an embedded file specification, so the profile \
     it names is a file this document carries. ISO 32000-2 Table 402 admits both kinds of entry; \
     removing the reference would leave that file named by nothing, which loses it from the \
     archive rather than restating anything";

/// Why a profile reference that is not an output intent's own entry is not reached.
const REFERENCE_NOT_AN_OBJECT: &str = "an output intent here states DestOutputProfileRef and is \
     written as a direct dictionary inside an OutputIntents array, so there is no object this \
     conversion's rewrite reaches it in";

/// The two rows that forbid an output intent's `DestOutputProfileRef`.
const PROFILE_REFERENCE_REQUIREMENTS: [&str; 2] = [
    "graphics/no-destination-profile-reference",
    "graphics/no-destination-profile-reference-in-a-pdfx-output-intent",
];

/// Every output intent whose `DestOutputProfileRef` goes (`doc/adr/2083`).
///
/// ISO 19005-4 section 6.2.3 forbids the key in every output intent and ISO 19005-2 section 6.2.3
/// in a PDF/X one. The population is the two rows' findings, each an output intent object stating
/// the key. **Removed only where the same intent embeds a `DestOutputProfile`**: then the profile
/// the intent's colours are referred to is in the file, ISO 32000-2 Table 401 gives the reference
/// nothing a processor must do with it, and this reader reads no reference at all. Three shapes are
/// refused by name: an intent whose reference is its only profile, a reference listing an embedded
/// file, and an intent written as a direct dictionary.
pub(super) fn profile_references(
    document: &Document,
    input: &pdf_archive::Report,
) -> Result<Sites, Because> {
    let (at, elsewhere) = objects_named(input, &PROFILE_REFERENCE_REQUIREMENTS)?;
    if elsewhere {
        return Err(Because::NotBuiltYet(REFERENCE_NOT_AN_OBJECT));
    }
    for id in &at {
        let Object::Dictionary(intent) = document.get(*id) else {
            return Err(Because::NotBuiltYet(REFERENCE_NOT_AN_OBJECT));
        };
        let Some(reference) = intent.get("DestOutputProfileRef") else {
            return Err(Because::NotBuiltYet(REFERENCE_NOT_AN_OBJECT));
        };
        if intent.get("DestOutputProfile").is_none() {
            return Err(Because::NotBuiltYet(REFERENCE_IS_THE_ONLY_PROFILE));
        }
        let reference = document.resolve(reference);
        let urls = reference
            .as_dict()
            .map(|reference| document.get_key(reference, "URLs"));
        let lists_a_file = urls
            .as_ref()
            .and_then(Object::as_array)
            .is_some_and(|urls| {
                urls.iter().any(|entry| {
                    document
                        .resolve(entry)
                        .as_dict()
                        .is_some_and(|spec| spec.get("EF").is_some())
                })
            });
        if lists_a_file {
            return Err(Because::NotBuiltYet(REFERENCE_HOLDS_AN_EMBEDDED_FILE));
        }
    }
    Ok(Sites {
        at,
        ..Sites::default()
    })
}

/// Why a destination profile whose bytes cannot be read is not shared.
const DESTINATION_PROFILE_NOT_DECODED: &str = "a destination profile this file's OutputIntents \
     array names cannot be decoded, so whether two entries carry the same profile cannot be \
     answered. ISO 19005 section 6.2.3 requires one object and this conversion shares one only \
     where it has proved the profiles identical";

/// The one destination profile object every entry of an `OutputIntents` array is to name.
///
/// ISO 19005-2 section 6.2.3, ISO 19005-4 section 6.2.3.
#[derive(Debug)]
pub(super) struct SharedProfile {
    /// The object every entry names afterwards, in the source's numbering.
    pub(super) profile: ObjectId,
    /// The output intent objects whose `/DestOutputProfile` is repointed.
    pub(super) at: BTreeSet<ObjectId>,
    /// The catalog's array, corrected, where an entry written directly inside it had to change.
    ///
    /// `None` where every entry that had to change is an object of its own, which is the usual
    /// shape; an output intent written as a direct dictionary in the array has nowhere else for
    /// the corrected value to go.
    pub(super) entries: Option<Vec<Object>>,
}

/// Every entry of the catalog's `OutputIntents` array that is to name one shared profile.
///
/// # Why the population is the array rather than the findings
///
/// The rule elsewhere in this file is that `pdf_archive`'s findings decide which objects a
/// rewrite touches. This one reads the array instead, and the difference is the requirement's
/// own: it is *about* the catalog's `OutputIntents` array, which is one key of the catalog, so
/// there is no second reading of the standard to make — `doc/pdf-a-mitigations.md` section
/// 13.3.1's warning is about the duplicate-profile rows, whose site is a content stream's choice
/// of colour space and can only be found by walking the pages again. The findings are still what
/// makes this run at all: nothing is prepared that no failed requirement asked for.
///
/// # What makes it lossless, and where it stops
///
/// ISO 19005-2 section 6.2.3 and ISO 19005-4 section 6.2.3 require every entry that states a
/// `DestOutputProfile` to state *the same indirect object*. Where the objects differ but the
/// profile streams they hold are the same bytes, naming one of them says exactly what the file
/// said before: every entry still refers its colours to the profile it already referred them to,
/// and the object that goes carried a copy. Where the bytes differ the entries name two
/// destinations, one of them has to go, and that is a decision — [`DESTINATION_PROFILES_DIFFER`].
pub(super) fn shared_destination_profile(
    document: &Document,
    catalog: &Dictionary,
) -> Result<SharedProfile, Because> {
    let stated = super::prepare::output_intent_entries(document, catalog);
    // Unreachable through `Prepared`, which prepares this only for a document the validator
    // failed on the requirement — and it fails only where two entries named two objects.
    let profile = shared_by(document, &stated)?
        .ok_or(Because::NotBuiltYet(DESTINATION_PROFILE_NOT_DECODED))?;
    let mut at = BTreeSet::new();
    let mut entries = stated.clone();
    let mut corrected = false;
    for (index, entry) in stated.iter().enumerate() {
        let Some(id) = destination_profile(document, entry)? else {
            continue;
        };
        if id == profile {
            continue;
        }
        if let Some(intent) = entry.as_reference() {
            at.insert(intent);
        } else {
            // An output intent written as a direct dictionary inside the array: there is no
            // object of its own for the corrected value to go in, so the array is what changes.
            let Some(mut fixed) = document.resolve(entry).as_dict().cloned() else {
                continue;
            };
            fixed.insert(
                Name::new(&b"DestOutputProfile"[..]),
                Object::Reference(profile),
            );
            if let Some(slot) = entries.get_mut(index) {
                *slot = Object::Dictionary(fixed);
                corrected = true;
            }
        }
    }
    Ok(SharedProfile {
        profile,
        at,
        entries: corrected.then_some(entries),
    })
}

/// The profile object every entry of one `OutputIntents` array is to name: the first one stated,
/// once every other entry's profile is proved the same bytes under the same stream dictionary.
///
/// `Ok(None)` for an array no entry of which states a `DestOutputProfile`. This is the proof both
/// [`shared_destination_profile`] and [`page_destination_profiles`] rest on, and it is one proof
/// because ISO 19005-4 section 6.2.3 states the one-object rule of *any* `OutputIntents` array.
fn shared_by(document: &Document, stated: &[Object]) -> Result<Option<ObjectId>, Because> {
    let mut winner: Option<(ObjectId, std::sync::Arc<[u8]>, Dictionary)> = None;
    for entry in stated {
        let Some(id) = destination_profile(document, entry)? else {
            continue;
        };
        let Object::Stream(stream) = document.get(id) else {
            return Err(Because::TheFence(DESTINATION_PROFILE_NOT_A_REFERENCE));
        };
        let data = document
            .decoded_stream_data(&stream)
            .ok_or(Because::NotBuiltYet(DESTINATION_PROFILE_NOT_DECODED))?;
        let shape = profile_shape(&stream.dict);
        match &winner {
            None => winner = Some((id, data, shape)),
            Some((first, bytes, first_shape)) => {
                if id != *first && (*data != **bytes || &shape != first_shape) {
                    return Err(Because::TheFence(DESTINATION_PROFILES_DIFFER));
                }
            }
        }
    }
    Ok(winner.map(|(id, ..)| id))
}

/// The output intents that pages' own `OutputIntents` arrays point at one shared profile.
///
/// ISO 19005-4 section 6.2.3.
#[derive(Debug, Default)]
pub(super) struct PageProfiles {
    /// Each output intent object whose `/DestOutputProfile` is repointed, and the profile object
    /// it names afterwards, in the source's numbering.
    pub(super) at: BTreeMap<ObjectId, ObjectId>,
    /// Each page whose array holds an entry written directly inside it that had to change, and the
    /// array corrected: such an entry has no object of its own for the new value to go in.
    pub(super) arrays: BTreeMap<ObjectId, Vec<Object>>,
    /// Each profile object a page's array names whose header misstates it, and the stream written
    /// there: the same profile, its header saying what it is (`super::destination`, ADR 10510).
    pub(super) restated: BTreeMap<ObjectId, Object>,
    /// Each profile object of [`Self::restated`] that another profile was written over, because the
    /// clause admits it under no header, with what the report says of it.
    pub(super) replaced: BTreeMap<ObjectId, String>,
    /// Whether a page draws a device colour, which a profile of [`Self::replaced`] may have moved:
    /// the loss `destination-profile-replaced`.
    moves_colours: bool,
}

impl PageProfiles {
    /// What bringing the pages' arrays to the clause costs.
    pub(super) fn losses(&self) -> Losses {
        if self.replaced.is_empty() || !self.moves_colours {
            Losses::default()
        } else {
            Losses::one(super::Loss::DestinationProfileReplaced)
        }
    }

    /// Settles what becomes of the profile `id`, which an output intent of the page at `index` names
    /// and which is held to `valid`.
    fn answer(
        &mut self,
        document: &Document,
        id: ObjectId,
        valid: bool,
        index: usize,
    ) -> Result<(), Because> {
        let Object::Stream(stream) = document.get(id) else {
            return Ok(());
        };
        if self.restated.contains_key(&id) {
            return Ok(());
        }
        match super::destination::on_a_page(document, &stream, valid)? {
            super::destination::OnAPage::Kept => {}
            super::destination::OnAPage::Restated(written) => {
                self.restated.insert(id, written);
            }
            super::destination::OnAPage::Replaced { written, named } => {
                self.restated.insert(id, written);
                self.replaced.insert(
                    id,
                    format!(
                        "the destination profile object {} {}{named} of page {}'s own output \
                         intent is replaced, because it is not one ISO 19005-4 section 6.2.3 \
                         admits",
                        id.number,
                        id.generation,
                        index.saturating_add(1)
                    ),
                );
            }
        }
        Ok(())
    }

    /// The report's and the history's sentence about the profiles replaced, where one was.
    pub(super) fn sentence(&self) -> Option<String> {
        if self.replaced.is_empty() {
            return None;
        }
        let each: Vec<&str> = self.replaced.values().map(String::as_str).collect();
        let became = if self.moves_colours {
            "the device colours of the pages that name it are drawn through the profile written in \
             its place (destination-profile-replaced)"
        } else {
            "no page draws a device colour through it"
        };
        Some(format!("{}; {became}", each.join("; ")))
    }
}

/// Every page's own `OutputIntents` array, each brought to one shared profile object.
///
/// ISO 19005-4 section 6.2.3 lets a page state an array of its own — a document mixing colour
/// destinations states one for certain pages — and holds every `OutputIntents` array to the same
/// rules, the catalog's or a page's: each PDF/A entry states a valid ICC profile stream of an
/// output or monitor class in grey, RGB or CMYK, and where the array holds several entries every
/// one stating a `DestOutputProfile` names the same indirect object. Within one page's array the
/// one-object rule is answered by [`shared_by`]'s proof, the one [`shared_destination_profile`]
/// takes for the catalog's: where two entries' objects hold the same bytes, naming one of them
/// says what the page said, and nothing is decided. The pages are not brought to one another's
/// profile, or to the document's, because the clause asks that of no two arrays.
///
/// # Where it stops
///
/// - Entries naming profiles that differ: [`DESTINATION_PROFILES_DIFFER`], as for the catalog.
/// - A page's PDF/A entry stating no profile stream: the sentence below, because sharing an object
///   does not answer it.
/// - One output intent object two arrays both list, where the two arrays' proofs would point it
///   at two different objects: whichever it names afterwards, the other array keeps two.
/// - A profile the clause does not admit whose colour family nothing states.
///
/// Every other profile the clause does not admit is restated or replaced
/// ([`super::destination::on_a_page`]).
pub(super) fn page_destination_profiles(
    document: &Document,
    survey: Option<&Survey>,
) -> Result<PageProfiles, Because> {
    let mut out = PageProfiles {
        // A document no survey read to the end is taken to draw one.
        moves_colours: survey.is_none_or(|survey| {
            survey.stopped_short()
                || !survey.device_colours().is_empty()
                || !survey.group_spaces().is_empty()
        }),
        ..PageProfiles::default()
    };
    // Every intent object an array lists that states a profile, and the object it names once
    // that array is shared. The catalog's array is seeded first, by the same proof its own rewrite
    // takes, so a page cannot point an object the catalog also lists somewhere else.
    let mut names: BTreeMap<ObjectId, ObjectId> = BTreeMap::new();
    let mut settle = |stated: &[Object], profile: ObjectId| -> Result<(), Because> {
        // An array with one entry stating a profile is held to nothing by the one-object rule,
        // so whichever copy that entry names afterwards is as good as the other.
        let stating = stated
            .iter()
            .filter(|entry| matches!(destination_profile(document, entry), Ok(Some(_))))
            .count();
        if stating < 2 {
            return Ok(());
        }
        for entry in stated {
            let (Some(intent), Some(_)) =
                (entry.as_reference(), destination_profile(document, entry)?)
            else {
                continue;
            };
            if names
                .insert(intent, profile)
                .is_some_and(|before| before != profile)
            {
                return Err(Because::NotBuiltYet(PAGE_INTENT_LISTED_TWICE));
            }
        }
        Ok(())
    };
    if let Ok(catalog) = document.catalog() {
        let stated = super::prepare::output_intent_entries(document, &catalog);
        if let Ok(Some(profile)) = shared_by(document, &stated) {
            settle(&stated, profile)?;
        }
    }
    for (index, page) in Pages::new(document).every().into_iter().enumerate() {
        let Some(page) = page else { continue };
        let stated = super::prepare::output_intent_entries(document, &page.dict);
        let mut naming = 0_usize;
        for entry in &stated {
            let valid = states_a_pdfa_profile(document, entry)? || stated.len() > 1;
            let Some(id) = destination_profile(document, entry)? else {
                continue;
            };
            naming = naming.saturating_add(1);
            out.answer(document, id, valid, index)?;
        }
        // One entry has nothing to share its profile with.
        if naming < 2 {
            continue;
        }
        let Some(profile) = shared_by(document, &stated)? else {
            continue;
        };
        settle(&stated, profile)?;
        let mut entries = stated.clone();
        let mut corrected = false;
        for (index, entry) in stated.iter().enumerate() {
            let Some(id) = destination_profile(document, entry)? else {
                continue;
            };
            if id == profile {
                continue;
            }
            if let Some(intent) = entry.as_reference() {
                out.at.insert(intent, profile);
                continue;
            }
            let Some(mut fixed) = document.resolve(entry).as_dict().cloned() else {
                continue;
            };
            fixed.insert(
                Name::new(&b"DestOutputProfile"[..]),
                Object::Reference(profile),
            );
            if let Some(slot) = entries.get_mut(index) {
                *slot = Object::Dictionary(fixed);
                corrected = true;
            }
        }
        if corrected {
            let page = page.id.ok_or(Because::NotBuiltYet(PAGE_NOT_AN_OBJECT))?;
            out.arrays.insert(page, entries);
        }
    }
    Ok(out)
}

/// Whether an entry of a page's array is a PDF/A output intent, which states a profile.
///
/// # Errors
///
/// It is one and states no profile stream.
fn states_a_pdfa_profile(document: &Document, entry: &Object) -> Result<bool, Because> {
    let Some(intent) = document.resolve(entry).as_dict().cloned() else {
        return Ok(false);
    };
    if !matches!(document.get_key(&intent, "S"), Object::Name(name) if name.as_bytes() == b"GTS_PDFA1")
    {
        return Ok(false);
    }
    match document.get_key(&intent, "DestOutputProfile") {
        Object::Stream(_) => Ok(true),
        _ => Err(Because::NotBuiltYet(PAGE_INTENT_STATES_NO_PROFILE)),
    }
}

/// Why a page's PDF/A output intent stating no profile is not completed.
const PAGE_INTENT_STATES_NO_PROFILE: &str = "a page of this file states a PDF/A output intent \
     with no destination profile stream, which ISO 19005-4 section 6.2.3 requires of every PDF/A \
     entry, the page's as well as the document's. The catalog's entry is given the profile this \
     conversion's own entry would name; a page's intent is the facility the clause offers for \
     pages whose colour destination differs from the document's, so no profile in hand is known \
     to be the one that page meant";

/// Why an output intent object two arrays list is not repointed.
const PAGE_INTENT_LISTED_TWICE: &str = "one output intent object is listed by two OutputIntents \
     arrays of this file — the catalog's and a page's, or two pages' — whose entries would each be \
     pointed at a different copy of the same profile. ISO 19005-4 section 6.2.3 requires one \
     object per array, and whichever copy the shared entry names afterwards leaves the other \
     array naming two. Choosing one copy for every array that lists it is not built";

/// Why a page that is no object of its own is not given a corrected array.
const PAGE_NOT_AN_OBJECT: &str = "a page of this file whose OutputIntents array holds an entry \
     written directly inside it is not an indirect object, so there is no page object for the \
     corrected array to be written into. ISO 32000-2 \u{a7}7.7.3.2 makes every Kids entry an \
     indirect reference, so the page tree is already malformed there";

/// The profile object one entry of an `OutputIntents` array names, where it names one.
///
/// `Ok(None)` for an entry that states no `DestOutputProfile` at all, which the clause's own
/// wording exempts: the sentence binds the entries that state the key, not every entry.
fn destination_profile(document: &Document, entry: &Object) -> Result<Option<ObjectId>, Because> {
    let Some(intent) = document.resolve(entry).as_dict().cloned() else {
        return Ok(None);
    };
    let Some(value) = intent.get("DestOutputProfile") else {
        return Ok(None);
    };
    value
        .as_reference()
        .map(Some)
        .ok_or(Because::TheFence(DESTINATION_PROFILE_NOT_A_REFERENCE))
}

/// A profile stream's dictionary with the three keys that describe its *encoding* taken out.
///
/// Two streams carrying the same profile may hold it differently — one flate-encoded and one
/// not — and §7.3.8.2 makes `/Length`, `/Filter` and `/DecodeParms` the entries that say so. What
/// is left is what the stream asserts about the profile itself: §8.6.5.5's `/N` and `/Alternate`,
/// §14.11.5's `/Metadata`. Those have to agree, because an entry naming a profile with a
/// different `/N` is not naming the same thing.
fn profile_shape(dict: &Dictionary) -> Dictionary {
    let mut out = dict.clone();
    for key in ["Length", "Filter", "DecodeParms"] {
        out.remove(key);
    }
    out
}

/// Why a colourant this file does define twice, differently, is not copied.
const COLOURANT_DEFINED_TWICE: &str = "this file states more than one Separation array for a \
     colourant whose Colorants entry is missing, and the arrays are not the same objects. ISO \
     19005 section 6.2.4.4 requires every Separation of one name to agree, so the file is already \
     failing that rule and there is no producer's definition for this rewrite to copy — choosing \
     between them is the question doc/pdf-a-mitigations.md section 4.2 puts to an operator";

/// Why the `DeviceN` space a finding names cannot be reached.
const COLORANTS_NOT_REACHABLE: &str = "a DeviceN colour space whose Colorants dictionary is \
     missing an entry is written in a place this rewrite cannot complete: the finding names no \
     object, or the space's Attributes or Colorants entry is not a dictionary. Writing into an \
     object no finding named would be this converter reading the file a second way";

/// The `/Colorants` entries a `DeviceN` colour space is to gain, per object.
///
/// ISO 19005-2 section 6.2.4.4, ISO 19005-4 section 6.2.4.4.
#[derive(Debug, Default)]
pub(super) struct ColorantEntries {
    /// Per object the findings named, the `Separation` array each missing colourant is to get.
    pub(super) at: BTreeMap<ObjectId, BTreeMap<Vec<u8>, Object>>,
    /// The tint transforms of the arrays [`super::spot_separation`] derived, at the spare numbers
    /// they took.
    pub(super) written: BTreeMap<ObjectId, Object>,
    /// Per page that inherits a resource dictionary written directly in a node of [`Self::at`],
    /// that node's entries, for the copy `Rewrite::PageResources` gives the page.
    pub(super) inherited: BTreeMap<ObjectId, BTreeMap<Vec<u8>, Object>>,
}

/// Every missing `/Colorants` entry, from the file's own `Separation` array for the colourant
/// where it states one and from the `DeviceN` space's own transform where it does not.
///
/// # Why the file's own `Separation` array is the entry rather than a derivation
///
/// ISO 19005-2 section 6.2.4.4 and ISO 19005-4 section 6.2.4.4 require every `Separation` array
/// in one file that names a given colourant — and the subclause names the ones written inside a
/// `Colorants` dictionary as being among them —
/// to state the same alternate space and the same tint transform, and require the comparison to
/// be made on the PDF objects rather than on what using them computes. So where the file states
/// one for this colourant, the entry that requirement admits is *that array* and nothing else:
/// there is no choice left to make, and the producer's own definition of the ink is written down
/// rather than a function this converter fitted to their N-input one.
///
/// # Where the file defines the ink nowhere else
///
/// The space's own definition of it is the entry: [`super::spot_separation`] restricts the
/// producer's tint transform to that colourant alone, where the transform is a program that can be
/// restricted exactly, and says by name why not where it is not (`doc/adr/2690`).
pub(super) fn colorant_entries(
    document: &Document,
    input: &pdf_archive::Report,
    spare: &mut Spare,
) -> Result<ColorantEntries, Because> {
    let separations = separation_arrays(document);
    let mut derived = super::spot_separation::Derived::default();
    let mut found = ColorantEntries::default();
    for judgement in input.failures() {
        if judgement.id != "graphics/spot-colourants-appear-in-the-colorants-dictionary" {
            continue;
        }
        for place in places_failed(judgement)? {
            let (Some(id), Some(colourant)) = (place.object, place.name.as_ref()) else {
                return Err(Because::NotBuiltYet(COLORANTS_NOT_REACHABLE));
            };
            let colourant = colourant.clone().into_bytes();
            let array = if let Some(stated) = separations.stated.get(&colourant) {
                stated.clone()
            } else if separations.clashed.contains(&colourant) {
                return Err(Because::NotBuiltYet(COLOURANT_DEFINED_TWICE));
            } else {
                derived
                    .separation(document, &document.get(id), &colourant, spare)
                    .map_err(Because::NotBuiltYet)?
            };
            found.at.entry(id).or_default().insert(colourant, array);
        }
    }
    found.written = derived.written;
    // **The proof that the rewrite reaches every entry it promises.** The same placement the
    // rewriter performs is made here on a copy, and a colourant it could not place refuses the
    // document rather than leaving the output still failing the clause.
    for (id, entries) in &found.at {
        let mut copy = document.get(*id);
        let placed = match &mut copy {
            Object::Stream(stream) => {
                let mut dict = stream.dict.clone();
                place_colorants(document, &mut dict, entries, 0)
            }
            other => place_colorants_in(document, other, entries),
        };
        if entries.keys().any(|name| !placed.contains(name)) {
            return Err(Because::NotBuiltYet(COLORANTS_NOT_REACHABLE));
        }
    }
    found.inherited = pages_inheriting(document, &found.at);
    Ok(found)
}

/// The pages that inherit, under §7.7.3.4, a resource dictionary written directly in a page-tree
/// node a finding named, each with that node's entries.
///
/// `Rewrite::PageResources` copies such a dictionary down into the page, and the copy is the
/// page's own, so the entries the node's dictionary gains are placed in the copy as well — the
/// page draws with the copy, and the copy is what the output is held to.
fn pages_inheriting(
    document: &Document,
    at: &BTreeMap<ObjectId, BTreeMap<Vec<u8>, Object>>,
) -> BTreeMap<ObjectId, BTreeMap<Vec<u8>, Object>> {
    let mut out = BTreeMap::new();
    for number in document.xref().object_numbers() {
        let id = document.defined_id(number);
        let object = document.get(id);
        let Some(page) = object.as_dict() else {
            continue;
        };
        if !page
            .get("Type")
            .is_some_and(|kind| is_name(document, kind, b"Page"))
            || page.get("Resources").is_some()
        {
            continue;
        }
        let mut node = page.clone();
        for _ in 0..MAX_INHERITANCE_DEPTH {
            let Some(parent) = node.get("Parent").and_then(Object::as_reference) else {
                break;
            };
            let Some(above) = document.get(parent).as_dict().cloned() else {
                break;
            };
            match above.get("Resources") {
                Some(Object::Dictionary(_)) => {
                    if let Some(entries) = at.get(&parent) {
                        out.insert(id, entries.clone());
                    }
                    break;
                }
                Some(_) => break,
                None => node = above,
            }
        }
    }
    out
}

/// Every `Separation` colour space array the file's cross-referenced objects state, by colourant.
///
/// §8.6.6.4 shapes the array — the family name, the colourant name, the alternate space and the
/// tint transform — and ISO 19005 section 6.2.4.4 is what makes one per name the only answer:
/// a colourant two arrays define differently is a colourant this file has already failed on, and
/// [`COLOURANT_DEFINED_TWICE`] is what that is.
fn separation_arrays(document: &Document) -> Separations {
    let mut out: BTreeMap<Vec<u8>, Object> = BTreeMap::new();
    let mut clashed: BTreeSet<Vec<u8>> = BTreeSet::new();
    for number in document.xref().object_numbers() {
        let object = document.get(document.defined_id(number));
        descend_for_separations(
            document,
            &object,
            0,
            &mut |name, array| match out.get(&name) {
                Some(held) if held == &array => {}
                Some(_) => {
                    clashed.insert(name);
                }
                None => {
                    out.insert(name, array);
                }
            },
        );
    }
    for name in &clashed {
        out.remove(name);
    }
    Separations {
        stated: out,
        clashed,
    }
}

/// What [`separation_arrays`] found: the colourants this file defines once, and those it defines
/// more than one way.
struct Separations {
    /// The one `Separation` array the file states for each colourant it agrees with itself about.
    stated: BTreeMap<Vec<u8>, Object>,
    /// The colourants the file defines two ways, which are already failing section 6.2.4.4.
    clashed: BTreeSet<Vec<u8>>,
}

/// One object's contribution to [`separation_arrays`].
fn descend_for_separations(
    document: &Document,
    object: &Object,
    depth: usize,
    found: &mut impl FnMut(Vec<u8>, Object),
) {
    if depth >= MAX_ENTRY_DEPTH {
        return;
    }
    let deeper = depth.saturating_add(1);
    match object {
        Object::Array(items) => {
            if let Some(name) = separation_colourant(document, items) {
                found(name, Object::Array(items.clone()));
            }
            for item in items.iter() {
                descend_for_separations(document, item, deeper, found);
            }
        }
        Object::Dictionary(dict) => {
            for (_, value) in dict.iter() {
                descend_for_separations(document, value, deeper, found);
            }
        }
        Object::Stream(stream) => {
            for (_, value) in stream.dict.iter() {
                descend_for_separations(document, value, deeper, found);
            }
        }
        _ => {}
    }
}

/// The colourant a §8.6.6.4 `Separation` array names, where the array is one.
fn separation_colourant(document: &Document, items: &[Object]) -> Option<Vec<u8>> {
    if items.len() < 4 {
        return None;
    }
    if !is_name(document, items.first()?, b"Separation") {
        return None;
    }
    document
        .resolve(items.get(1)?)
        .as_name()
        .map(|name| name.as_bytes().to_vec())
}

/// Whether a value resolves to one particular name.
fn is_name(document: &Document, value: &Object, wanted: &[u8]) -> bool {
    document
        .resolve(value)
        .as_name()
        .is_some_and(|name| name.as_bytes() == wanted)
}

/// Writes each colourant's `Separation` array into every `DeviceN` space inside `dict` that uses
/// it, and answers which colourants were placed.
///
/// **References are not followed into other spaces**, for the reason the rest of this file does
/// not follow them: the rewrite reaches the object the failure was reported at. A space's own
/// `/Attributes` or `/Colorants` written indirectly is the one reference read, and the space is
/// given a copy of it with the entries added, so the object other spaces may share is unchanged.
pub(super) fn place_colorants(
    document: &Document,
    dict: &mut Dictionary,
    entries: &BTreeMap<Vec<u8>, Object>,
    depth: usize,
) -> BTreeSet<Vec<u8>> {
    let mut placed = BTreeSet::new();
    if depth >= MAX_ENTRY_DEPTH {
        return placed;
    }
    let deeper = depth.saturating_add(1);
    let inside: Vec<(Name, Object)> = dict
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    for (key, value) in inside {
        let mut held = value;
        if place_in_value(document, &mut held, entries, deeper, &mut placed) {
            dict.insert(key, held);
        }
    }
    placed
}

/// The same placement for an object that is not a dictionary.
///
/// A `DeviceN` colour space array written as its own object is reported *at* that object, so the
/// value the rewrite is handed is the array rather than a dictionary holding one.
pub(super) fn place_colorants_in(
    document: &Document,
    value: &mut Object,
    entries: &BTreeMap<Vec<u8>, Object>,
) -> BTreeSet<Vec<u8>> {
    let mut placed = BTreeSet::new();
    place_in_value(document, value, entries, 0, &mut placed);
    placed
}

/// One value inside a dictionary, and whether placing changed it.
fn place_in_value(
    document: &Document,
    value: &mut Object,
    entries: &BTreeMap<Vec<u8>, Object>,
    depth: usize,
    placed: &mut BTreeSet<Vec<u8>>,
) -> bool {
    match value {
        Object::Dictionary(dict) => {
            let inner = place_colorants(document, dict, entries, depth);
            let changed = !inner.is_empty();
            placed.extend(inner);
            changed
        }
        Object::Array(items) => {
            if depth >= MAX_ENTRY_DEPTH {
                return false;
            }
            let mut owned = items.to_vec();
            let mut changed = place_in_devicen(document, &mut owned, entries, placed);
            for item in &mut owned {
                changed |= place_in_value(document, item, entries, depth.saturating_add(1), placed);
            }
            *items = owned.into();
            changed
        }
        _ => false,
    }
}

/// One `DeviceN` colour space array, given the entries its `/Colorants` dictionary is missing.
///
/// §8.6.6.5 shapes the array: the family name, the array of colourant names, the alternate space,
/// the tint transform, and an optional attributes dictionary whose `/Colorants` this writes into.
/// A space that states no attributes dictionary gains one holding nothing but `/Colorants`, which
/// is what Table 71 makes a valid attributes dictionary for a plain `DeviceN`.
fn place_in_devicen(
    document: &Document,
    items: &mut Vec<Object>,
    entries: &BTreeMap<Vec<u8>, Object>,
    placed: &mut BTreeSet<Vec<u8>>,
) -> bool {
    if items.len() < 4 || !is_name(document, &items[0], b"DeviceN") {
        return false;
    }
    let used: BTreeSet<Vec<u8>> = document
        .resolve(&items[1])
        .as_array()
        .map_or_default(|names| {
            names
                .iter()
                .filter_map(|entry| {
                    document
                        .resolve(entry)
                        .as_name()
                        .map(|name| name.as_bytes().to_vec())
                })
                .collect()
        });
    let wanted: Vec<(&Vec<u8>, &Object)> = entries
        .iter()
        .filter(|(name, _)| used.contains(*name))
        .collect();
    if wanted.is_empty() {
        return false;
    }
    if items.len() == 4 {
        items.push(Object::Dictionary(Dictionary::new()));
    }
    // An attributes or `Colorants` dictionary written as an object of its own may be shared with
    // other spaces (§8.6.6.5 NOTE 7), so it is not written into: this space is given a copy of it,
    // in the object the finding named.
    if let Some(attributes) = items.get_mut(4)
        && let Object::Reference(_) = attributes
    {
        *attributes = document.resolve(attributes);
    }
    let Some(Object::Dictionary(attributes)) = items.get_mut(4) else {
        return false;
    };
    let mut colorants = match attributes
        .get("Colorants")
        .map(|stated| document.resolve(stated))
    {
        Some(Object::Dictionary(stated)) => stated,
        // An entry naming no object states nothing (ISO 32000-2 §7.3.10).
        None | Some(Object::Null) => Dictionary::new(),
        Some(_) => return false,
    };
    for (name, array) in wanted {
        colorants.insert(Name::new(name.clone()), array.clone());
        placed.insert(name.clone());
    }
    attributes.insert(Name::new(&b"Colorants"[..]), Object::Dictionary(colorants));
    true
}

/// One `Separation` colour space array the document states, read as ISO 32000-2 §8.6.6.4 shapes it.
///
/// > It shall be a four-element array whose first element shall be the colour space family name
/// > Separation .
///
/// The two elements kept here are the ones ISO 19005-2 section 6.2.4.4 and ISO 19005-4 section
/// 6.2.4.4 require every array of one colourant to agree about.
#[derive(Debug, Clone)]
pub(super) struct SeparationUse {
    /// The colourant name, element 1, which is what the requirement groups by.
    pub(super) colourant: Vec<u8>,
    /// Element 2, the `alternateSpace`, exactly as the file wrote it.
    pub(super) alternate: Object,
    /// Element 3, the `tintTransform`, exactly as the file wrote it.
    pub(super) transform: Object,
}

/// Every `Separation` array the file's cross-referenced objects state, in object order.
///
/// **The whole file rather than the validator's findings, and that is the one place in this module
/// where it has to be.** A finding names the *later* array of a disagreeing pair; choosing which
/// definition an archive keeps is a choice among all of them, so a population of the findings alone
/// would be a choice among the losers. What is read here is §8.6.6.4's array shape and nothing of
/// ISO 19005 — which requirement failed, and where, stays `pdf_archive`'s.
pub(super) fn separation_uses(document: &Document) -> Vec<SeparationUse> {
    let mut found = Vec::new();
    for number in document.xref().object_numbers() {
        let object = document.get(document.defined_id(number));
        collect_separation_uses(document, &object, 0, &mut found);
    }
    found
}

/// One object's contribution to [`separation_uses`].
fn collect_separation_uses(
    document: &Document,
    object: &Object,
    depth: usize,
    found: &mut Vec<SeparationUse>,
) {
    if depth >= MAX_ENTRY_DEPTH {
        return;
    }
    let deeper = depth.saturating_add(1);
    match object {
        Object::Array(items) => {
            if let Some(use_) = as_separation_use(document, items) {
                found.push(use_);
            }
            for item in items.iter() {
                collect_separation_uses(document, item, deeper, found);
            }
        }
        Object::Dictionary(dict) => {
            for (_, value) in dict.iter() {
                collect_separation_uses(document, value, deeper, found);
            }
        }
        Object::Stream(stream) => {
            for (_, value) in stream.dict.iter() {
                collect_separation_uses(document, value, deeper, found);
            }
        }
        _ => {}
    }
}

/// An array read as §8.6.6.4's four-element `Separation`, or `None` where it is not one.
fn as_separation_use(document: &Document, items: &[Object]) -> Option<SeparationUse> {
    let colourant = separation_colourant(document, items)?;
    Some(SeparationUse {
        colourant,
        alternate: items.get(2)?.clone(),
        transform: items.get(3)?.clone(),
    })
}

/// Writes the agreed definition into every `Separation` array inside `dict` whose colourant is
/// named, and answers which colourants were reached.
///
/// The descent is [`place_colorants`]', and for the same reason: a colour space written inside a
/// page's resource dictionary is reported at the page, so the object is descended rather than
/// edited at its top level. References are not followed — an array written as its own object is
/// reached as that object, by [`agree_separations_in`].
pub(super) fn agree_separations(
    document: &Document,
    dict: &mut Dictionary,
    agreed: &BTreeMap<Vec<u8>, (Object, Object)>,
    depth: usize,
) -> BTreeSet<Vec<u8>> {
    let mut reached = BTreeSet::new();
    if depth >= MAX_ENTRY_DEPTH {
        return reached;
    }
    let deeper = depth.saturating_add(1);
    let inside: Vec<(Name, Object)> = dict
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    for (key, value) in inside {
        let mut held = value;
        if agree_in_value(document, &mut held, agreed, deeper, &mut reached) {
            dict.insert(key, held);
        }
    }
    reached
}

/// The same, for an object that is the `Separation` array itself.
pub(super) fn agree_separations_in(
    document: &Document,
    value: &mut Object,
    agreed: &BTreeMap<Vec<u8>, (Object, Object)>,
) -> BTreeSet<Vec<u8>> {
    let mut reached = BTreeSet::new();
    agree_in_value(document, value, agreed, 0, &mut reached);
    reached
}

/// One value, and whether agreeing changed it.
fn agree_in_value(
    document: &Document,
    value: &mut Object,
    agreed: &BTreeMap<Vec<u8>, (Object, Object)>,
    depth: usize,
    reached: &mut BTreeSet<Vec<u8>>,
) -> bool {
    match value {
        Object::Dictionary(dict) => {
            let inner = agree_separations(document, dict, agreed, depth);
            let changed = !inner.is_empty();
            reached.extend(inner);
            changed
        }
        Object::Array(items) => {
            if depth >= MAX_ENTRY_DEPTH {
                return false;
            }
            let mut owned = items.to_vec();
            let mut changed = agree_one_separation(document, &mut owned, agreed, reached);
            for item in &mut owned {
                changed |= agree_in_value(document, item, agreed, depth.saturating_add(1), reached);
            }
            *items = owned.into();
            changed
        }
        _ => false,
    }
}

/// One array, given the definition its colourant's uses are to agree on.
///
/// Elements 2 and 3 are replaced together, because §8.6.6.4 makes them one statement: the
/// tintTransform "shall be called with the tint value and shall return the corresponding colour
/// component values", and "the number of components and the interpretation of their values shall
/// depend on the alternate colour space" — so a transform written beside another space is a
/// function whose output nothing reads.
fn agree_one_separation(
    document: &Document,
    items: &mut [Object],
    agreed: &BTreeMap<Vec<u8>, (Object, Object)>,
    reached: &mut BTreeSet<Vec<u8>>,
) -> bool {
    let Some(colourant) = separation_colourant(document, items) else {
        return false;
    };
    let Some((alternate, transform)) = agreed.get(&colourant) else {
        return false;
    };
    let mut changed = false;
    if let Some(slot) = items.get_mut(2)
        && !pdf_archive::same_parameter(document, slot, alternate)
    {
        *slot = alternate.clone();
        changed = true;
    }
    if let Some(slot) = items.get_mut(3)
        && !pdf_archive::same_parameter(document, slot, transform)
    {
        *slot = transform.clone();
        changed = true;
    }
    if changed {
        reached.insert(colourant);
    }
    changed
}

/// Where the interactive form dictionary sits, for the two rewrites that edit it.
///
/// ISO 19005-2 section 6.4.1 and ISO 19005-4 section 6.4.1 ask that Table 224's
/// `/NeedAppearances` be absent or false; ISO 19005-2 section 6.4.2 and ISO 19005-4 section 6.4.2
/// forbid its `/XFA`. §12.7.3 puts both keys in the dictionary the catalog's `/AcroForm` names,
/// which a producer may write as a reference or directly — [`Site`] is that difference, and the
/// rewrites edit whichever of the two the file states.
///
/// A catalog this tree cannot read, or one whose `/AcroForm` resolves to no dictionary, is
/// refused rather than passed over: the requirement failed at a form dictionary the validator
/// read, so a preparation that cannot find one has lost it rather than established there is none.
pub(super) fn interactive_form(document: &Document) -> Result<Site, Because> {
    let Ok(catalog) = document.catalog() else {
        return Err(Because::NotBuiltYet(FORM_NOT_REACHABLE));
    };
    let Some(entry) = catalog.get("AcroForm") else {
        return Err(Because::NotBuiltYet(FORM_NOT_REACHABLE));
    };
    if document.resolve(entry).as_dict().is_none() {
        return Err(Because::NotBuiltYet(FORM_NOT_REACHABLE));
    }
    Ok(Site::of(entry))
}

/// Why a form dictionary this rewrite cannot reach refuses the requirement.
const FORM_NOT_REACHABLE: &str = "this document fails an interactive form requirement whose \
     remedy edits the form dictionary, and the dictionary the catalog's AcroForm names is not one \
     this rewrite can reach — the catalog does not read, the entry is absent, or it resolves to \
     something that is not a dictionary";

/// Whether the document itself says the pages an XFA form shows are generated rather than held.
///
/// **The predicate is the file's own statement about its pages, not a reading of the XFA
/// resource's grammar.** Annex K says the architecture exists because "the number of fields
/// needs to vary depending upon the quantity of entries", that "\[t]he introduction of dynamically
/// generated pages guided by schemas is a considerable departure from the fixed page model of PDF
/// files", and that "\[w]hether or not the pages generated by the processing of an XFA schema are
/// materialized as PDF pages is implementation dependent". A template's grammar can say more —
/// `pdf_model::xfa::Template::dynamic` finds the `subformSet` and the varying `occur` that XFA 3.3
/// excludes from XFAF — but what this question decides is whether the pages the file holds are
/// the ones to keep, and that is the flag's subject rather than the grammar's (ADR 3022).
///
/// What the base standard does state is §7.7.2's Table 29, of the entry whose subject is this
/// very form:
///
/// > ( Optional; deprecated in PDF 2.0 ) A flag used to expedite the display of PDF documents
/// > containing XFA forms. It specifies whether the document shall be regenerated when the
/// > document is first opened. See Annex K, ' XFA forms ' . Default value: false .
///
/// A document stating it true says its own pages are to be regenerated before anybody reads them,
/// which is the dynamic case exactly; one stating it false or nothing states the default, and
/// what a reader shows is the pages the file holds. So `dynamic = "stop"` stops on the document's
/// own claim rather than on a guess about a resource nobody here reads (`doc/adr/1257`).
///
/// A form whose template grammar is dynamic and whose document states no `/NeedsRendering` has
/// stated the default: its held pages are the ones a reader shows, so the conversion keeps them
/// and names the loss of `/XFA` as it does for a static form (ADR 3022).
pub(super) fn xfa_form_is_dynamic(document: &Document) -> bool {
    document.catalog().is_ok_and(|catalog| {
        matches!(
            document.get_key(&catalog, "NeedsRendering"),
            Object::Boolean(true)
        )
    })
}

/// The file specifications a target's own embedded-file rule does not admit, and what names them.
///
/// ISO 19005-2 section 6.8 requires every embedded file to conform to a part of ISO 19005, and
/// ISO 19005-4 section 6.9 requires the same of a plain PDF/A-4 file. Neither offers anywhere to
/// put one that does not, so the `discard` this population is built for takes the embedded file
/// out of the document — and **what is removed is every reference to its specification** that
/// only lists it (a name tree's entry, an `/AF` element), on `doc/adr/1099`'s rule: the walk
/// copies what the converted document reaches, so a specification nothing names is a
/// specification the output does not hold, and the embedded stream under it goes the same way.
/// A specification something the conversion keeps still names — a file attachment annotation's
/// `/FS`, an action's `/F`, a media clip's data — stays where it is, naming its file by name, and
/// loses its `/EF` and `/RF` (ADRs 3847, 3851).
#[derive(Debug, Default)]
pub(super) struct EmbeddedFiles {
    /// The specifications themselves, for the report and for the reference removal to match on.
    pub(super) at: BTreeSet<ObjectId>,
    /// The outermost object on the path to each name-tree node whose `/Names` array names one.
    ///
    /// §7.9.6 lets a name tree's nodes be objects or be written directly inside their parent, and
    /// a producer mixes the two freely — so what the rewrite is given is the object it can reach
    /// and a descent through whatever that object states directly.
    pub(super) named_by: BTreeSet<ObjectId>,
    /// Whether the catalog itself is that outermost holder, its `/Names` written directly.
    pub(super) named_in_catalog: bool,
    /// The objects whose `/AF` array names one.
    pub(super) associated_by: BTreeSet<ObjectId>,
    /// Whether the catalog itself states the `/AF` array directly.
    pub(super) associated_in_catalog: bool,
    /// Each removed file's name, for the report to say what left.
    pub(super) names: Vec<String>,
    /// Each specification with its name, in object order, for the outcome per object
    /// (`doc/adr/2536`).
    pub(super) each: Vec<(ObjectId, String)>,
    /// The objects a specification of a file this target does not admit is written in place
    /// inside (ADRs 3847, 3851).
    pub(super) in_place_by: BTreeSet<ObjectId>,
    /// The embedded file streams of those specifications, by which the rewrite knows them: a
    /// specification written in place has no number of its own.
    pub(super) in_place_files: BTreeSet<ObjectId>,
    /// Each file attachment annotation still on a page whose `/FS` names one, with the one it names.
    ///
    /// Filled only where the files are laid out as pages: the annotation then becomes a link to
    /// the first page its file was laid out on, its producer's appearance kept (`doc/adr/2537`).
    pub(super) annotations: BTreeMap<ObjectId, ObjectId>,
}

/// Every embedded file the requirement failed at, with the entries that reach it.
///
/// `removed_annotations` is what section 6.3.1's removal takes off the pages in the same
/// conversion: a file attachment annotation in it reaches nothing in the output, so its `/FS` is
/// not a reason to keep the file (`doc/adr/2536`). `as_pages` says the files are laid out as
/// pages, where a file attachment annotation that stays on its page is recorded in
/// [`EmbeddedFiles::annotations`] (`doc/adr/2537`); otherwise the specification it names stays,
/// written without its embedded file (ADR 3851).
pub(super) fn embedded_files(
    document: &Document,
    input: &pdf_archive::Report,
    removed_annotations: Option<&BTreeSet<ObjectId>>,
    as_pages: bool,
) -> Result<EmbeddedFiles, Because> {
    let (at, elsewhere) = objects_named(input, &EMBEDDED_FILE_ROWS)?;
    if elsewhere {
        // A leaf the producer wrote out in place has no object number, and this walk removes
        // references to objects. The name-tree node holding it is reachable, but the *finding*
        // does not say which one, so acting would be this converter guessing which entry the
        // validator meant.
        return Err(Because::NotBuiltYet(EMBEDDED_FILE_WRITTEN_IN_PLACE));
    }
    // A place naming an object that is not itself a file specification names the object a
    // specification is written in place inside (`pdf_archive`'s embedded-file walk reports it so).
    // Where that holder is an annotation section 6.3.1's removal takes off the page, the
    // specification leaves with it; anywhere else the specification is taken out where it stands
    // (`in_place`, ADR 3847).
    let mut specifications = BTreeSet::new();
    let mut in_place = InPlace::default();
    for id in at {
        let object = document.get(id);
        let Some(dict) = object.as_dict() else {
            return Err(Because::NotBuiltYet(EMBEDDED_FILE_WRITTEN_IN_PLACE));
        };
        if document.get_key(dict, "EF").as_dict().is_some() {
            specifications.insert(id);
        } else if !removed_annotations.is_some_and(|removed| removed.contains(&id)) {
            in_place.holder(document, id, dict, input.target)?;
        }
    }
    let mut found = EmbeddedFiles {
        at: specifications,
        in_place_by: in_place.holders,
        in_place_files: in_place.files,
        ..EmbeddedFiles::default()
    };
    for (holder, name) in in_place.names {
        found.each.push((holder, name.clone()));
        found.names.push(name);
    }
    if found.at.is_empty() {
        found.names.sort_unstable();
        found.names.dedup();
        return Ok(found);
    }
    for number in document.xref().object_numbers() {
        let id = document.defined_id(number);
        let object = document.get(id);
        let Some(dict) = object.as_dict() else {
            continue;
        };
        // §12.5.6.15's Table 184 makes a file attachment annotation's `/FS` required. Where the
        // files are laid out as pages, the annotation stops naming a file and points at the page
        // that now carries it (`doc/adr/2537`); anywhere else the specification it names stays
        // and is written without its embedded file (ADR 3851), as is one anything else keeps.
        if as_pages
            && let Some(named) = dict
                .get("FS")
                .and_then(Object::as_reference)
                .filter(|named| found.at.contains(named))
            && !removed_annotations.is_some_and(|removed| removed.contains(&id))
            && dict
                .get("Subtype")
                .and_then(Object::as_name)
                .is_some_and(|subtype| subtype.as_bytes() == b"FileAttachment")
        {
            found.annotations.insert(id, named);
        }
        if names_one_of(document, dict, "AF", &found.at) {
            found.associated_by.insert(id);
        }
    }
    if let Ok(catalog) = document.catalog() {
        found.associated_in_catalog = matches!(catalog.get("AF"), Some(Object::Array(_)))
            && names_one_of(document, &catalog, "AF", &found.at);
        if let Some(entry) = catalog.get("Names") {
            let mut holding = Holding::new(document, &found.at);
            holding.walk(entry, None, 0);
            found.named_by = holding.holders;
            found.named_in_catalog = holding.in_catalog;
        }
    }
    for id in &found.at {
        let object = document.get(*id);
        let Some(specification) = object.as_dict() else {
            continue;
        };
        let name = specification_file_name(document, specification);
        found.each.push((*id, name.clone()));
        found.names.push(name);
    }
    found.names.sort_unstable();
    found.names.dedup();
    Ok(found)
}

/// The specifications of files a target does not admit that are written in place inside the
/// objects the embedded-file rows name, and how each is taken out (ADR 3847).
///
/// The rows name a specification written in place by the object holding it, so each one inside a
/// named holder is judged again on its own (`pdf_archive::table::embedded_file_fails`) and only
/// the failing ones are taken out:
///
/// - **in an `/AF` array**, at any depth of the holder, the element leaves the array, as a
///   referenced one does (ISO 32000-2 §14.13.2: the array lists the associated files, and one
///   that is gone is listed nowhere);
/// - **in a name tree leaf's `/Names` array** (§7.9.6), the pair leaves the array, name and
///   specification, as a referenced one's does (ADR 3851);
/// - **anywhere else** — the holder's own `/FS`, which §12.5.6.15's Table 184 makes required of
///   a file attachment annotation, an action's `/F`, a media clip's data — the specification
///   stays and its `/EF` and `/RF` go: what is left is §7.11.3's specification of a file by name,
///   which the object the conversion keeps still states, and the embedded file is the loss.
#[derive(Default)]
struct InPlace {
    holders: BTreeSet<ObjectId>,
    files: BTreeSet<ObjectId>,
    names: Vec<(ObjectId, String)>,
}

impl InPlace {
    /// Reads the specifications written in place inside `dict`, object `id`, judged as `target`
    /// judges them.
    fn holder(
        &mut self,
        document: &Document,
        id: ObjectId,
        dict: &Dictionary,
        target: Target,
    ) -> Result<(), Because> {
        let mut failing = 0_usize;
        let mut visit = |specification: &Dictionary| {
            if !pdf_archive::table::embedded_file_fails(document, specification, target) {
                return;
            }
            failing = failing.saturating_add(1);
            let files = document.get_key(specification, "EF");
            self.files.extend(
                files
                    .as_dict()
                    .into_iter()
                    .flat_map(|files| files.iter().filter_map(|(_, file)| file.as_reference())),
            );
            self.names
                .push((id, specification_file_name(document, specification)));
        };
        for (_, value) in dict.iter() {
            in_place_specifications(document, value, 0, &mut visit);
        }
        // A holder the rows named in which no specification fails on its own failed for one this
        // reading does not find, and nothing here says which to take out.
        if failing == 0 {
            return Err(Because::NotBuiltYet(EMBEDDED_FILE_WRITTEN_IN_PLACE));
        }
        self.holders.insert(id);
        Ok(())
    }
}

/// Visits each specification written in place inside `value`. Bounded by
/// [`MAX_NAME_TREE_DEPTH`], as a document controls its nesting.
fn in_place_specifications(
    document: &Document,
    value: &Object,
    depth: usize,
    visit: &mut impl FnMut(&Dictionary),
) {
    if depth > MAX_NAME_TREE_DEPTH {
        return;
    }
    let deeper = depth.saturating_add(1);
    match value {
        Object::Array(items) => {
            for item in items.iter() {
                in_place_specifications(document, item, deeper, visit);
            }
        }
        Object::Dictionary(dict) => {
            if document.get_key(dict, "EF").as_dict().is_some() {
                visit(dict);
            }
            for (_, entry) in dict.iter() {
                in_place_specifications(document, entry, deeper, visit);
            }
        }
        _ => {}
    }
}

/// The walk that records the outermost object holding each name-tree node whose `/Names` names a
/// removed file.
///
/// §7.9.6's tree is `/Kids` down to leaves stating `/Names`, and each node may be an object or be
/// written directly inside its parent. The owner of a node is the nearest object on the way down,
/// which is what the rewrite can reach; `None` means nothing but the catalog has been crossed, and
/// the removal is then the catalog's own.
struct Holding<'a> {
    /// The document whose name dictionary is walked.
    document: &'a Document,
    /// The file specifications the conversion removes.
    removed: &'a BTreeSet<ObjectId>,
    /// The objects holding a node that names one of them.
    holders: BTreeSet<ObjectId>,
    /// Whether a node written directly into the catalog names one of them.
    in_catalog: bool,
    /// The node objects entered so far.
    ///
    /// An object is its own owner, so what entering it records does not depend on the way in,
    /// and it is entered once: a tree whose `/Kids` name one node twice at every level is walked
    /// once a node rather than once a path (`doc/adr/5623`).
    entered: BTreeSet<ObjectId>,
    /// How many entries the walk has read, which the tests count.
    steps: usize,
}

impl<'a> Holding<'a> {
    /// A walk that has entered nothing.
    const fn new(document: &'a Document, removed: &'a BTreeSet<ObjectId>) -> Self {
        Self {
            document,
            removed,
            holders: BTreeSet::new(),
            in_catalog: false,
            entered: BTreeSet::new(),
            steps: 0,
        }
    }

    /// One entry of the name dictionary or of a node's `/Kids`, under `owner`.
    fn walk(&mut self, entry: &Object, owner: Option<ObjectId>, depth: usize) {
        self.steps = self.steps.saturating_add(1);
        if depth >= MAX_NAME_TREE_DEPTH {
            return;
        }
        if let Some(id) = entry.as_reference()
            && !self.entered.insert(id)
        {
            return;
        }
        let owner = entry.as_reference().or(owner);
        let resolved = self.document.resolve(entry);
        let Some(dict) = resolved.as_dict() else {
            return;
        };
        if names_one_of(self.document, dict, "Names", self.removed) {
            match owner {
                Some(id) => {
                    self.holders.insert(id);
                }
                None => self.in_catalog = true,
            }
        }
        // The name dictionary's own entry first, then the tree's internal nodes: one walk serves
        // both, because each is a dictionary whose children are reached by an entry of its own.
        for key in ["EmbeddedFiles", "Kids"] {
            match dict.get(key) {
                Some(Object::Array(kids)) => {
                    for kid in kids.iter() {
                        self.walk(kid, owner, depth.saturating_add(1));
                    }
                }
                Some(entry) => self.walk(entry, owner, depth.saturating_add(1)),
                None => {}
            }
        }
    }
}

/// How deep a name tree this walk follows, so a producer's cycle ends.
pub(super) const MAX_NAME_TREE_DEPTH: usize = 64;

/// Whether a dictionary's array-valued entry references one of the removed specifications.
fn names_one_of(
    document: &Document,
    dict: &Dictionary,
    key: &str,
    removed: &BTreeSet<ObjectId>,
) -> bool {
    document.get_key(dict, key).as_array().is_some_and(|items| {
        items
            .iter()
            .filter_map(Object::as_reference)
            .any(|id| removed.contains(&id))
    })
}

/// What the report calls one removed file: §7.11.3's `/UF`, else its `/F`, else the words for one.
fn specification_file_name(document: &Document, specification: &Dictionary) -> String {
    for key in ["UF", "F"] {
        if let Some(bytes) = document.get_key(specification, key).as_string() {
            return pdf_syntax::text_string(bytes);
        }
    }
    "an embedded file whose specification states no name".to_owned()
}

/// The two rows one removal answers, one per part.
const EMBEDDED_FILE_ROWS: [&str; 2] = [
    "embedded-files/embedded-file-is-itself-pdfa",
    "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile",
];

/// Why an embedded file whose specification is written in place somewhere this converter does not
/// take one out of is not removed.
const EMBEDDED_FILE_WRITTEN_IN_PLACE: &str = "this document writes the file specification of an \
     embedded file this target does not admit directly inside another object, and the validator's \
     finding names a place that is not an object, or an object in which no specification fails \
     on its own reading, so nothing says which specification to take out";

/// The requirement [`media_types`] answers (ISO 19005-4 section 6.9).
const MEDIA_TYPE_ROW: &str = "embedded-files/associated-file-media-type";

/// Every associated file's embedded file stream that states no `/Subtype` (`doc/adr/3357`).
///
/// ISO 19005-4 section 6.9 holds an associated file to ISO 32000-2 §14.13.2, and the clause that
/// asks for the media type names the value for a type the writer does not know:
///
/// > The embedded file stream dictionary shall include a valid MIME type value for the Subtype
/// > key. If the MIME type is not known, the value " application/octet-stream " shall be used.
///
/// This converter does not read an attachment to learn its type, so the type is not known to it
/// and the clause's value is the one written. It asserts nothing about the bytes: Internet RFC
/// 2046 makes `application/octet-stream` a body of arbitrary binary data, which every file is.
///
/// The population is the specifications the requirement's findings name, and each stream under
/// their `/EF` that states no `/Subtype` at all. **A stream that states one that is not a media
/// type refuses the row**: the producer wrote something there, and replacing it would be deciding
/// that what they wrote meant nothing. So does a specification the findings name no object for, or
/// a stream written directly into `/EF`, because this verb rewrites objects.
pub(super) fn media_types(
    document: &Document,
    input: &pdf_archive::Report,
) -> Result<Sites, Because> {
    let (specifications, elsewhere) = objects_named(input, &[MEDIA_TYPE_ROW])?;
    if elsewhere {
        return Err(Because::NotBuiltYet(MEDIA_TYPE_NOT_AN_OBJECT));
    }
    let mut out = Sites::default();
    for id in specifications {
        let specification = document.get(id);
        let Some(specification) = specification.as_dict() else {
            return Err(Because::NotBuiltYet(MEDIA_TYPE_NOT_AN_OBJECT));
        };
        let files = document.get_key(specification, "EF");
        let Some(files) = files.as_dict() else {
            continue;
        };
        for key in ["F", "UF", "DOS", "Mac", "Unix"] {
            let Some(entry) = files.get(key) else {
                continue;
            };
            let Some(stream_id) = entry.as_reference() else {
                return Err(Because::NotBuiltYet(MEDIA_TYPE_NOT_AN_OBJECT));
            };
            let stream = document.get(stream_id);
            let Some(stream) = stream.as_stream() else {
                continue;
            };
            let stated = document.get_key(&stream.dict, "Subtype");
            if stated.is_null() {
                out.at.insert(stream_id);
                continue;
            }
            let valid = stated.as_name().is_some_and(|name| {
                std::str::from_utf8(name.as_bytes()).is_ok_and(super::config::is_media_type)
            });
            if !valid {
                return Err(Because::NotBuiltYet(MEDIA_TYPE_STATED_OTHERWISE));
            }
        }
    }
    Ok(out)
}

/// Why an associated file the findings name without an object number is not given a media type.
const MEDIA_TYPE_NOT_AN_OBJECT: &str = "ISO 19005-4 section 6.9 asks an associated file's \
     embedded file stream for a Subtype that is a MIME media type, and ISO 32000-2 \u{a7}14.13.2 \
     names application/octet-stream for a type the writer does not know; but this document writes \
     the file specification or its stream directly inside another object, and this verb rewrites \
     objects, so the stream has no object number for the entry to be written into";

/// Why an associated file stating a `/Subtype` that is not a media type is not given one.
const MEDIA_TYPE_STATED_OTHERWISE: &str = "ISO 19005-4 section 6.9 asks an associated file's \
     embedded file stream for a Subtype that is a MIME media type, and this one states a Subtype \
     that is not one. ISO 32000-2 \u{a7}14.13.2's application/octet-stream is the value for a \
     type nobody stated; writing it over the producer's own entry would be deciding that what the \
     producer wrote meant nothing";

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use pdf_archive::{Findings, MAX_NAMED, Outcome, Where};
    use pdf_syntax::object::{Object, ObjectId};
    use pdf_syntax::{Document, Limits};

    use super::{Because, Holding, PLACES_CUT_SHORT, completed_orders, places_failed};

    /// A document whose `/OCProperties` lists `groups` groups and states `configurations`
    /// configurations, each with an empty `/Order`.
    fn configurations_missing_every_group(configurations: usize, groups: usize) -> Document {
        let listed = (10..groups.saturating_add(10))
            .map(|number| format!("{number} 0 R"))
            .collect::<Vec<_>>()
            .join(" ");
        let configs = "<< /Order [] >> ".repeat(configurations);
        Document::open(
            format!(
                "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /OCProperties << /OCGs [{listed}] \
                 /D << /Order [] >> /Configs [{configs}] >> >>\nendobj\n\
                 trailer\n<< /Size 2 /Root 1 0 R >>\n"
            )
            .into_bytes(),
        )
        .expect("the fixture opens")
    }

    /// ADR 9596: every configuration missing every group gains them all, so the arrays written are
    /// the product of two counts a small file states; past the bound the remedy refuses by name.
    #[test]
    fn orders_the_product_of_two_counts_long_are_refused() {
        assert!(completed_orders(&configurations_missing_every_group(20, 100)).is_ok());
        assert!(completed_orders(&configurations_missing_every_group(200, 10_000)).is_err());
    }

    /// ISO 32000-2 §7.9.6 lets a node's `/Kids` name one node twice. Twenty levels of that are a
    /// million paths through twenty-three objects; the walk enters each node object once, so its
    /// steps are counted in tens, and it still finds the leaf naming the removed file
    /// (`doc/adr/5623`).
    #[test]
    fn a_name_tree_naming_each_kid_twice_is_walked_once_a_node() {
        const LEVELS: usize = 20;
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R /Names 4 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
            "<< >>".to_owned(),
            "<< /EmbeddedFiles 5 0 R >>".to_owned(),
        ];
        for at in 5..LEVELS.saturating_add(5) {
            let next = at.saturating_add(1);
            objects.push(format!("<< /Kids [{next} 0 R {next} 0 R] >>"));
        }
        let leaf = objects.len().saturating_add(1);
        let specification = leaf.saturating_add(1);
        objects.push(format!("<< /Names [(a.txt) {specification} 0 R] >>"));
        objects.push("<< /Type /Filespec /F (a.txt) >>".to_owned());
        let mut bytes = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(bytes.len());
            bytes.extend_from_slice(
                format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
            );
        }
        let xref = bytes.len();
        let size = objects.len().saturating_add(1);
        bytes.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
        for offset in offsets {
            bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        bytes.extend_from_slice(
            format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n")
                .as_bytes(),
        );
        let document = Document::open_with_limits(bytes, Limits::DEFAULT).expect("it opens");
        let number = |at: usize| ObjectId::new(u32::try_from(at).expect("small"), 0);
        let removed = BTreeSet::from([number(specification)]);
        let mut holding = Holding::new(&document, &removed);
        holding.walk(&Object::Reference(number(4)), None, 0);
        assert_eq!(holding.holders, BTreeSet::from([number(leaf)]));
        assert!(!holding.in_catalog);
        assert!(
            holding.steps <= LEVELS.saturating_add(3).saturating_mul(2),
            "{} steps for {} nodes",
            holding.steps,
            LEVELS.saturating_add(3)
        );
    }

    /// A failed judgement over `places` pages, as `pdf_archive` builds one.
    fn failed_at_pages(places: usize) -> pdf_archive::Judgement {
        let mut findings = Findings::default();
        for page in 0..places {
            findings.record(Where::page(page).named("F"), "wrong");
        }
        pdf_archive::Judgement {
            id: "test/whole-population",
            citation: String::new(),
            asks: "",
            amended_by: None,
            clarified_by: None,
            outcome: Outcome::Failed {
                places: findings.kept().to_vec(),
                total: findings.seen(),
            },
            named: findings.named().clone(),
            withdrawn: 0,
            noted: Vec::new(),
        }
    }

    #[test]
    fn the_places_are_the_population_to_the_bound_and_refused_past_it() {
        // The embedded-file and JPEG 2000 sites read only this helper's answer, so its bound is
        // theirs: every place up to `MAX_NAMED`, and a refusal by name one place past it.
        let at_the_bound = failed_at_pages(MAX_NAMED);
        let places = places_failed(&at_the_bound).expect("within the bound");
        assert_eq!(places.len(), MAX_NAMED);
        assert_eq!(
            places[MAX_NAMED.saturating_sub(1)],
            Where::page(MAX_NAMED.saturating_sub(1)).named("F")
        );
        let past = failed_at_pages(MAX_NAMED.saturating_add(1));
        assert_eq!(
            places_failed(&past),
            Err(Because::NotBuiltYet(PLACES_CUT_SHORT))
        );
    }
}
