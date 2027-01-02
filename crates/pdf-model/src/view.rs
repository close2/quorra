//! What a *viewer* holds that a document does not: the state actions change.
//!
//! A [`crate::Interpretation`] of a document nobody has acted on is a function of a document and a
//! page, and that stops being true the moment §12.6.4's actions are performed (ADR 0065):
//! §12.6.4.13 sets the state of an optional content group, §12.6.4.11 sets an annotation's Hidden
//! flag, and both decide what the *next* render of the page draws. Neither is written back to the
//! file.
//!
//! So there is a third input, and this is it. [`ViewState::of`] builds the state a document
//! opens in — §8.11.4.5's initial configuration and no hidden annotations — and
//! [`ViewState::perform`] moves it. `crate::interpret` builds a fresh one per page, so
//! nothing that does not want this pays for it; `crate::interpret_with` takes one that has
//! been moved.
//!
//! # Why the state is not in the `Document`
//!
//! `pdf_syntax::Document` is what the file says. A layer a person switched off is not what
//! the file says, and putting it there would make two renders of one page differ for reasons
//! the file cannot explain — which is exactly the property that makes the oracle's comparison
//! meaningful. §8.11.4.5 draws the same line: the initial state is "the state used by all PDF
//! processors", and everything after it is one processor's.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use crate::action::{EmbeddedGoTo, ImportData, Named, ThreadJump, Uri};
use crate::destination::Destination;
use crate::forms_data::Import;

mod actions;
mod added_pages;
mod annotations;
mod attachments;
mod beside_the_log;
mod comments;
mod drawn;
mod field_name;
mod field_tree;
mod fields;
mod form_import;
mod information;
mod looks;
mod markup;
mod optional_content;
mod page_deeds;
mod pages;
mod redaction;
mod script_annotations;
mod script_bookmarks;
mod script_model;
mod script_requests;
mod script_sites;
mod script_timers;
mod scripts;
mod settings;
mod work;
mod writing;

use crate::optional_content::{Audience, OptionalContent, Purpose};
pub use annotations::{
    annotation_at, annotation_interacts, annotation_present, annotation_withheld, arrangeable_on,
    hover_changes_appearance, link_at, press_changes_appearance, rectangle_on,
};
pub use beside_the_log::MovedFields;
pub use comments::{CommentState, Placement, RearrangeRefusal, ReplyRefusal};
pub use drawn::{Drawn, Listed, Reach};
pub use field_name::{
    FieldAddress, FieldTable, FieldTableIter, NameLinks, NameLinksReader, QualifiedName,
    UnwrittenLink,
};
pub(crate) use field_tree::{Omitted, field_table, field_table_on_page, widgets_under};
pub use field_tree::{field_of_widget, widgets_by_field_name, widgets_on_page_by_field_name};
pub(crate) use fields::alternative_name;
pub use fields::{entered_at_most, field_at, field_at_in_view, field_name, is_file_select};
pub use information::AboutTheDocument;
pub use looks::Looks;
pub use page_deeds::LedThere;
pub use redaction::{MarkFill, Unmarked};
pub use script_model::{
    Alignment, AnnotationChange, AnnotationReach, AnnotationState, BookmarkState, BorderStyle,
    Colour, CommitKey, ConsoleCommand, ConsoleRequest, Display, DocumentState, DocumentTrigger,
    Face, FieldState, FieldType, FontName, Glyph, InfoEntry, Keys, Layer, MAX_BOOKMARKS, MAX_PAGES,
    PageState, Property, ScriptEdit, ScriptSite, Sound, TextFlag, ViewChange, WidgetState,
    WindowView, ZoomType,
};
pub use script_requests::{MAX_SCRIPT_REQUESTS, ScriptRequest};
pub use script_sites::ScriptsRan;
pub use script_timers::{MAX_TIMER_RUN, MAX_TIMERS, MIN_PERIOD, OVERLONG_RUNS, SCRIPT_SHARE};
pub(crate) use scripts::MAX_SCRIPT_BYTES;
pub use scripts::{
    Committed, Displayed, FocusRequest, FormAction, FormOverride, FormOverrideMode, Late,
    MAX_SEQUENCE_TIME, Resumed, ScriptEvent, ScriptResult, ScriptRunner,
};
pub use settings::{LanguageTag, NotALanguageTag};
pub use work::Work;
pub use writing::released_from_structure;

/// When an interpretation reads §14.9's statements a structure element makes over its content:
/// as it runs, or never, its readback left provisional ([`ViewState::set_structure_deferred`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StructureReading {
    /// Read where a marked-content sequence names the element, as every reading did before.
    Asked,
    /// Left unread, for a reading wanted for its marks first (ADR 3285).
    Deferred,
}

/// Whether a soft mask's group's codes stay in the page's text layer
/// ([`ViewState::count_mask_text`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MaskText {
    /// Put back off once the group is drawn: nothing a mask shows is text of the page.
    Dropped,
    /// Kept, for a host that walks the content against the layer (ADR 7821).
    Counted,
}

/// Whether a form `XObject` that §8.11 hides is skipped or entered hidden
/// ([`ViewState::enter_hidden_forms`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HiddenForms {
    /// Skipped as §8.11.3.1 permits, "as if there were no Do operator to invoke it".
    Skipped,
    /// Entered with nothing drawn, its codes in the text layer as a hidden section's are, for a
    /// host that walks the content against the layer (ADR 9423).
    Entered,
}

/// The device a page is drawn for, as far as §11.4.7 asks: "The page group's initial blending
/// colour space is inherited from the native colour space of the actual, assumed or simulated
/// output device." See [`ViewState::set_output_device`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OutputDevice {
    /// A device of three components: a screen, or a printer a toolkit sends RGB. A page that
    /// states no blending space composites in the device's RGB.
    #[default]
    ThreeComponents,
    /// The press the page's output intent describes, for a print that spools in that press's
    /// colourants (ADR 3909). A page that states no blending space composites in that press where
    /// the intent describes four components (ADR 9174).
    IntentPress,
}

/// The document state a viewer holds and §12.6.4's actions change.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewState {
    /// §8.11's layers, in the state the document opened in plus every change performed since.
    ///
    /// `None` for a document with no `/OCProperties`, which §8.11.4.2 makes decisive: without
    /// it "a PDF processor shall ignore any optional content structures in the document".
    optional_content: Option<OptionalContent>,
    /// Annotations §12.6.4.11 has hidden, by object identity.
    ///
    /// A set of *overrides* rather than a copy of every annotation's flags: Table 167's own
    /// Hidden bit is still read from the file, and this is what a hide action added on top.
    /// Table 214's `/H false` removes an entry rather than adding one, which is why showing an
    /// annotation the file itself marks Hidden does nothing — the action "hides or shows one
    /// or more annotations on the screen by setting or clearing their Hidden flags", and this
    /// program does not write to the file.
    hidden: BTreeSet<ObjectId>,
    /// Annotations §12.6.4.11 has shown, by object identity.
    ///
    /// The other half: `/H false` on an annotation whose own `/F` sets Hidden clears the flag
    /// for this viewing session. Two sets rather than a map from identity to boolean because the
    /// common case is that both are empty and neither allocates.
    shown: BTreeSet<ObjectId>,
    /// What was said of how things look since a host that keeps an edit log last took it
    /// ([`Self::take_looks`]).
    looks: looks::SinceAsked,
    /// Widgets §12.7.6.3's reset-form action has reset, by object identity.
    ///
    /// Empty until a reset is performed, which is every document until somebody clicks. A set
    /// rather than a map of new values, because the clause makes the new value a property of
    /// the *field* — its `/DV`, or nothing — rather than of the action.
    reset: beside_the_log::Watched<BTreeSet<ObjectId>>,
    /// Widgets §12.7.8's imported form data has given a new value, by object identity.
    ///
    /// A map rather than a set, which is the whole difference between this and `reset`: a
    /// reset's new value is a property of the field — its own `/DV` — and an import's comes
    /// from another file, so it has to be carried. Kept disjoint from `reset` by construction,
    /// in [`ViewState::import`] and [`ViewState::reset_form`], because both answer the same
    /// question about one widget and the answer is whichever was performed last.
    imported: beside_the_log::Watched<BTreeMap<ObjectId, Import>>,
    /// The pages §12.7.8.3.3's imported templates have added after the document's own, and the
    /// objects that came with those of a second file.
    ///
    /// Adding is the one operation in this module that changes how many pages there are, and it
    /// belongs here for the same reason a hidden annotation does: the file says nothing about it.
    pages: added_pages::AddedPages,
    /// §12.7.8's named pages whose Table 253 `/F` puts them in a **second file**, waiting for it.
    ///
    /// The entry is "\[t]he file containing the named page", and §12.7.6.4 makes a file a
    /// *document* named a question about this machine rather than about the format — so this
    /// crate has no way to open one and must not acquire one (ADR 1155). What it can do is say
    /// precisely what it is waiting for: [`ViewState::file_awaited`] names the file,
    /// [`ViewState::supply_named_pages`] applies every reference into it once a host has
    /// supplied the bytes, and [`ViewState::decline_named_pages`] says what went without. ADR
    /// 1239.
    ///
    /// Empty for every import whose references name pages of this document, which is every FDF
    /// file anybody has.
    awaiting: Vec<AwaitedPage>,
    /// How many second files have been supplied for §12.7.8's named pages, against
    /// `MAX_NAMED_PAGE_FILES`.
    supplied: usize,
    /// Widgets a *person* has typed a value into, by object identity.
    ///
    /// The fourth statement about a field's value and the only one that comes from outside the
    /// document altogether: Table 226's `/V` is the file's, §12.7.6.3's reset takes `/DV`,
    /// §12.7.8's import takes another file's, and this is what somebody entered. Kept here for
    /// the reason all three others are — `CLAUDE.md`'s rule 1 makes `pdf_syntax::Document`
    /// immutable, so an edit is a log beside the file and never a change to it, and
    /// interpretation stays a pure function of the bytes and this state.
    ///
    /// An entry whose [`Entry::value`] is `None` is a value a person *cleared*, which is a
    /// different thing from a widget nobody has touched: the first shows an empty field and the
    /// second shows the file's own `/V`.
    edited: beside_the_log::Watched<BTreeMap<ObjectId, Entry>>,
    /// The file a person chose for each of §12.7.5.3's file-select controls, by field name.
    ///
    /// Table 231 bit 21 makes the *value* a pathname — "the field's text represents the pathname
    /// of a file whose contents shall be submitted as the field's value" — so [`Self::edited`]
    /// carries that text like any other, and what this carries is the half of the sentence a
    /// pathname is not: the contents. They are kept beside the log rather than in it because
    /// [`Entry::value`] is an [`Object`] and a file's bytes are §7.11.4's *stream*, which only a
    /// document has a place for; `CLAUDE.md` rule 1 keeps the document immutable, so the bytes
    /// live here and §12.7.6.2's submission reads them from here (ADR 1216).
    ///
    /// Keyed by §12.7.4.2's fully qualified name, because that is what the value is keyed by and
    /// what a submission names a field with. A field whose value is set any other way loses its
    /// entry here, so a pathname and the contents behind it cannot disagree.
    chosen: BTreeMap<QualifiedName, ChosenFile>,
    /// Which annotation the pointer is over or pressing, if any (§12.5.5).
    ///
    /// One annotation rather than a set, because a pointer is in one place. `None` means nothing
    /// is interacting with the user, so every annotation shows its normal appearance.
    pointer: Option<(ObjectId, Pointer)>,
    /// The screen annotation a sound plays in now, and Table 294's background it is painted with
    /// while it plays (ADR 3407).
    ///
    /// One rather than a set, because a window plays one sound at a time; the window says when it
    /// starts and when it ends, because only its player knows. Like the pointer, a property of
    /// what is happening on the screen rather than of the file, and kept here because it decides a
    /// mark the next render draws.
    playing_in: Option<(ObjectId, crate::media::Background)>,
    /// The rich media annotations whose invoked view's snapshot is displayed now, in place of
    /// their appearance: ISO 32000-2 Table 344's `/Snapshot`, from activation to deactivation
    /// (ADR 3889).
    ///
    /// A property of what is happening on the screen, as [`Self::playing_in`] is: the window says
    /// when a clip associated with the annotation enters its players' hands and when it leaves
    /// them, because only its players know.
    snapshots: BTreeSet<ObjectId>,
    /// The screen annotations a form `XObject` clip plays in now, and what each draws: ISO 32000-2
    /// Table 285's clip, whose player "is implicitly the interactive PDF processor" (ADR 4179).
    ///
    /// A property of what is happening on the screen, as [`Self::playing_in`] is; the viewer starts
    /// and ends each one, because it keeps the clip's clock.
    forms_in: BTreeMap<ObjectId, crate::media::FormInRect>,
    /// How large the page is being drawn, in logical pixels per default user space unit.
    ///
    /// The one thing in this struct that is a property of the *window* rather than of anything
    /// a person did to the document, and it is here because §12.5.3's `NoZoom` makes it decide
    /// a mark: an annotation with that flag "shall always maintain the same fixed size on the
    /// screen". Interpretation therefore has to know the magnification, and rule 1 says the
    /// only way it may is through this state.
    ///
    /// `None` is **not** 1.0 and the distinction is the whole point: it is *nobody has said*,
    /// which is what the corpus gate, the oracle and every caller of [`ViewState::of`] mean.
    /// Under it `NoZoom` changes nothing, so a page rendered at its own scale is the page it
    /// always was.
    ///
    /// [`ViewState::widget_appearances`] is the second such thing, for exactly the reason stated
    /// above (ADR 0245). Two is not a trend, and each is here because a clause makes
    /// interpretation depend on something only a window knows.
    magnification: Option<f32>,
    /// Whether §12.7's form widgets are drawn, or left to whoever asked for the page.
    ///
    /// The second thing in this struct that is a property of the *host* rather than of the
    /// document or of anything a person did to it, and it is here for `magnification`'s reason:
    /// it changes what is drawn, and rule 1 makes this state the only channel by which anything
    /// outside the file may.
    widget_appearances: WidgetAppearances,
    /// §8.11.4.4's answers about this processor: who is reading, and in what language.
    ///
    /// The third thing in this struct that is a property of the *host* rather than of the
    /// document or of anything a person did to it, and it is here for `magnification`'s reason:
    /// Table 100's `/User` and `/Language` categories decide whether a layer is drawn, and rule
    /// 1 makes this state the only channel by which anything outside the file may.
    ///
    /// [`Audience::NONE`] until a host says otherwise, under which both categories are reported
    /// unanswered and the configuration's own state stands. ADR 1106.
    audience: Audience,
    /// What the output being produced is for: §8.11.4.4's event, and §8.9.5.4 step c)'s question.
    ///
    /// The fourth thing in this struct that is a property of the *host* rather than of the
    /// document or of anything a person did to it, and it is here for `magnification`'s reason:
    /// Table 101's `Print` and `Export` events decide whether a layer is drawn and §8.9.5.4's
    /// step c) decides which of an image's variants is, and rule 1 makes this state the only
    /// channel by which anything outside the file may.
    ///
    /// [`Purpose::View`] until an operation says otherwise, which is what every caller that says
    /// nothing gets. ADR 1173.
    purpose: Purpose,
    /// §12.5.6.22's target media — the sheet the output is going onto, where whoever is
    /// producing it knows its dimensions.
    ///
    /// The fifth thing in this struct that is a property of the *host* rather than of the
    /// document, and it is here for `magnification`'s reason: Table 194 measures `/H` and `/V`
    /// "as a percentage of the width of the target media (or if unknown, the width of the page's
    /// MediaBox )", and rule 1 makes this state the only channel by which anything outside the
    /// file may decide a mark.
    ///
    /// `None` is the clause's own other branch rather than a default: Table 193 says that "\[i]f
    /// the dimensions of the target media are not known at the time of drawing, drawing shall be
    /// done relative to the dimensions specified by the page's MediaBox entry", which is what
    /// every caller that states nothing gets and what §12.5.6.22 requires of a screen outright.
    /// In default user space units, the same as the media box it stands in for. ADR 1179.
    #[expect(
        clippy::doc_markdown,
        reason = "verbatim quotations: Table 193 and Table 194 spell MediaBox without backticks"
    )]
    paper: Option<TargetMedia>,
    /// Whether the reader's level lets a press and a keyboard reach a field or an annotation the
    /// document marks read-only — [`AnnotationView::past_read_only`] for every annotation. A
    /// property of the host rather than of the document, as `paper` is, and `false` until a host
    /// says otherwise, so a state no host touched obeys the file (ADR 4007).
    past_read_only: ReadOnlyReach,
    /// The reader's level for [`crate::restriction::Operation::SwitchLockedLayer`], which a
    /// script's layer switch is asked under, as a person's is (ADR 8103). A property of the host,
    /// as `past_read_only` is; `None` until a host says, and a state no host spoke to keeps Table
    /// 99's lock against a script.
    locked_layer_level: Option<crate::restriction::Level>,
    /// Whether §10.8.3's separation simulation is what the output being produced is to look like.
    ///
    /// The sixth thing in this struct that is a property of the *host* rather than of the
    /// document, and it is here for `magnification`'s reason: the clause conditions the whole
    /// simulation on something no file states —
    ///
    /// > If it is important for the colours of the display for a PDF, on a device that normally
    /// > would not be used to produce separations, to more closely match those produced when
    /// > using separations, then a simulation of the separation process can be performed for the
    /// > output to the non-separation device.
    ///
    /// — and rule 1 makes this state the only channel by which anything outside the file may
    /// decide a mark.
    ///
    /// **A preference and not one of `CLAUDE.md`'s four restriction levels**, on ADR 1189
    /// section 2's division: those four are for the permissions a *document* asserts over the
    /// person reading it, and no entry of any table asks for this. §12.11's
    /// `SeparationSimulation` requirement names the subclause, but a requirement states what a
    /// processor must be able to do rather than what this reader is being asked for now.
    ///
    /// `false` until a person says otherwise, under which §10.8.2's alternate colour space and
    /// its tint transform are what a `Separation` or `DeviceN` colour is drawn through — the
    /// behaviour that clause states as the expected one for a screen. ADR 1228.
    separation_simulation: bool,
    /// The device the page is drawn for, where it decides what a page that states no blending
    /// space composites in (ISO 32000-2 §11.4.7, ADR 9174).
    ///
    /// [`OutputDevice::ThreeComponents`] until a host says otherwise, which is every screen's.
    output_device: OutputDevice,
    /// Whether a person has asked to see §14.11.2.2's guidelines for the page boundaries.
    ///
    /// `false` until a person says otherwise, under which no page carries one: the clause is a
    /// permission — "\[i\]nteractive PDF processors may offer the ability to display guidelines on
    /// the screen for the various page boundaries" — and what it permits is offered, not imposed.
    /// ADR 2440.
    guidelines: bool,
    /// Whether a person has asked for text under a `/Font` entry that is null to be drawn in a
    /// substitute face rather than left out.
    ///
    /// `false` until a person says otherwise, under which such text draws nothing and the page
    /// says why. §7.3.9 makes the entry an absence and §9.5's substitution has no dictionary to
    /// read, so drawing it at all is a guess, and the guess is the reader's to ask for (A35,
    /// A738). ADR 2612.
    null_font_substitute: bool,
    /// How many nested content streams one page may enter, where a host with no person to stop a
    /// run has said; see [`Self::set_form_entry_allowance`].
    ///
    /// A property of the host rather than of the document, as `paper` is, and `None` until a host
    /// says otherwise — the interactive viewer never does, so ADR 1809 holds there (ADR 6709).
    form_entry_allowance: Option<u64>,
    /// Whether a soft mask's group keeps the codes it shows in the page's text layer, as a host
    /// that walks the content stream against the layer needs; see [`Self::count_mask_text`].
    ///
    /// A property of the host, `false` until a host says otherwise (ADR 7821).
    mask_text: MaskText,
    /// Whether a form §8.11 hides is entered hidden rather than skipped, as a host that walks the
    /// content stream against the layer needs; see [`Self::enter_hidden_forms`].
    ///
    /// A property of the host, skipped until a host says otherwise (ADR 9423).
    hidden_forms: HiddenForms,
    /// The players the host has, which §13.2.2's viability is judged for (ADR 3350).
    players: crate::media::Players,
    /// What the host's windows can do for a clip shown here (ADR 3585).
    screens: crate::media::Screens,
    /// Whether an interpretation under this state leaves §14.9's structure-element statements
    /// unread, for a reading wanted only for its marks; see
    /// [`Self::set_structure_deferred`].
    structure: StructureReading,
    /// The first look a page is being read for, where it is ([`crate::content::first_look`]): set on
    /// the copy of a host's state that reading makes, and on no other.
    first_look: Option<crate::content::first_look::Looking>,
    /// Annotations a person has **added**, in the order they added them.
    ///
    /// The fifth thing in this struct that comes from outside the document, and the first that
    /// is not a change to something the file already holds: `CLAUDE.md` permits exactly this —
    /// what a *user* does to an open document is not authoring, and §7.5.6's incremental update
    /// is how it goes back into the file with the producer's bytes untouched underneath.
    ///
    /// Each carries the object number it will be written under, allocated when it is added so
    /// that it has an identity for as long as the document is open — which is what the pointer,
    /// a later edit and the writer all need to name it by.
    added: Vec<Added>,
    /// What a person retyped into a free text annotation or a text note **the file itself
    /// states**.
    ///
    /// The sixth thing in this struct that comes from outside the document, and the only one that
    /// contradicts something the file already says: `added` puts a new object beside the
    /// producer's, and this replaces the `/Contents` of one of theirs. §7.5.6 is what makes that
    /// the same kind of writing rather than a different one — an update states "this object now
    /// reads like this" and leaves the bytes it read like before untouched underneath — which is
    /// why `CLAUDE.md`'s exclusion covers it: what a *user* does to a document already open is not
    /// authoring.
    ///
    /// Keyed by the annotation's object, which is its identity in the file and needs no allocating.
    /// An entry whose string is empty is a person who **cleared** the note, which is a different
    /// thing from never having touched it: the first draws nothing and the second draws Table
    /// 166's `/Contents`.
    retyped: BTreeMap<ObjectId, String>,
    /// Annotations the file states that a person **deleted**, each with the page whose `/Annots`
    /// held it.
    ///
    /// §7.5.6's third kind of change — objects "changed, replaced, or deleted" — and the only one
    /// that writes no object of its own: the page's `/Annots` is written again without the entry,
    /// and the annotation is marked free, so its bytes stay in the earlier revision under what the
    /// person removed (ADR 8125). An annotation this session added is dropped from `added`
    /// instead, since nothing of it was ever in the file.
    removed: BTreeMap<ObjectId, ObjectId>,
    /// What a person said of the document itself: its title, its author and the rest (ADR 11314).
    said: information::Said,
    /// Where a person moved or resized each annotation the file states: one [`Placement`] in
    /// default user space, composed over every move and resize of it this viewing session.
    ///
    /// A map rather than a rectangle, because Table 166's `/Rect` is not the only entry that places
    /// an annotation: Table 179's `/QuadPoints`, Table 181's `/Vertices` and the others
    /// [`comments::placed`] lists go with it, each in the page's default user space. An annotation
    /// this session added is placed in `added` instead (ADRs 8126, 8166).
    moved: BTreeMap<ObjectId, Placement>,
    /// The colour a person gave each of the file's own annotations they gave another: Table 166's
    /// `/C`, in `DeviceRGB`. One this session added has it in `added` instead (ADR 11380).
    recoloured: BTreeMap<ObjectId, [f32; 3]>,
    /// The annotations a window asks to be drawn pale: those a search of the comments left out.
    /// How they look for the moment and nothing of the document's, so no save writes it.
    pale: BTreeSet<ObjectId>,
    /// How the marks for removal are shown, of which no save writes anything (ADR 11410).
    marks: redaction::MarksShown,
    /// The subordinates the file states of a group whose primary an import replaced, each with the
    /// annotation that arrived in its place.
    ///
    /// ISO 32000-2 §12.5.6.2 has a subordinate's `/IRT` refer to the group's primary, so the entry
    /// follows the annotation that is the primary now (ADR 10034). A subordinate this session
    /// added has the entry rewritten in `added` instead.
    regrouped: BTreeMap<ObjectId, ObjectId>,
    /// §7.11.4's embedded files a person **attached** this viewing session, in the order they did.
    ///
    /// The seventh thing in this struct that comes from outside the document, and the second
    /// that adds objects rather than changing one: a file put into the document is not authoring
    /// any more than an annotation is, and it leaves through the same §7.5.6 update. Each carries
    /// the object numbers its stream and its specification will be written under, allocated when
    /// it was attached for [`Self::added`]'s reason — and where the home is a page, the annotation
    /// that files it is an entry of `added`, so the icon is drawn and written by the code every
    /// other added annotation takes. ADR 0814.
    filed: Vec<Filed>,
    /// The `/EmbeddedFiles` keys of the file's own entries a person **detached** this viewing
    /// session.
    ///
    /// Keys rather than objects, because a name tree files by key (§7.7.4) and what a person
    /// pointed at was a row named by one. What the entry alone reached is marked free when the
    /// save writes the tree without it — §7.5.6's "shall be marked as deleted by means of their
    /// cross-reference entries" — and what another home still reaches is left in use and said.
    unfiled: Vec<Vec<u8>>,
    /// What a host says the time is, for Table 166's `/M` on what a save writes.
    ///
    /// The fourth thing in this struct that is a property of the *host* rather than of the
    /// document, and the only one that changes no pixel: it decides what goes into the file
    /// rather than what is drawn. `CLAUDE.md`'s rule 3 gives this crate no clock, and Table 166
    /// asks for "\[t]he date and time when the annotation was most recently modified" — a fact
    /// about a machine, which nothing here can read and which is therefore supplied or absent.
    ///
    /// `None` until a host says otherwise, under which no `/M` is written at all. ADR 1160.
    modified: Option<pdf_syntax::Date>,
    /// The name a reader asked to be known by, for Table 172's `/T` on the annotations they add.
    ///
    /// The fifth property of the host here, and `modified`'s twin: it decides what goes into the
    /// file and changes no pixel. A person's name is personal data, and once a save has written it
    /// §7.5.6 keeps it in every later revision, so it arrives only from a host preference the
    /// reader filled in, **empty by default** (`doc/questions/A1346`), and is never read from the
    /// machine. `None` writes no `/T`. ADR 4175.
    author: Option<String>,
    /// The language a host says its person types in, for the `/Lang` of the element a save files
    /// a typed annotation under in a document claiming PDF/UA. `None` until a host says it. ADR
    /// 4941.
    typing_language: Option<LanguageTag>,
    /// How many object numbers this state has handed out since it last held nothing added.
    ///
    /// One counter for annotations and attachments alike, and it only ever grows while anything
    /// allocated is still held: an attachment detached again and an annotation added after it
    /// would otherwise be given the same number, and the log names annotations by number.
    allocated: u32,
    /// Fields a person is typing into and has not committed, by §12.7.4.2's fully qualified name,
    /// with what each of the field's widgets showed before the typing began.
    ///
    /// Table 199's `/K` runs per character and its `/V` "when the field's value is changed"; a
    /// host that sends a whole value per keystroke has changed the value character by character
    /// and committed it once, and the commit is what [`ViewState::commit_field`] marks. What is
    /// kept is what a refused commit puts back (ADR 1579).
    uncommitted: BTreeMap<QualifiedName, Vec<(ObjectId, scripts::Before)>>,
    /// What Tier 0's dispatch did not run, each sentence once, in the order it was met.
    ///
    /// RFC 0008 section 6.8's rule for a failing script — reported once per document per site,
    /// never a storm — which a keystroke script raised per character would otherwise break.
    script_reports: Vec<String>,
    /// What full fields did not take of the values entered, until a host takes the sentences
    /// ([`Self::take_left_out`]).
    left_out: Vec<String>,
    /// Longest one sequence of scripts may take: [`MAX_SEQUENCE_TIME`] unless a host has held it
    /// to another with [`Self::hold_sequences_to`] (ADR 3469).
    sequence_budget: std::time::Duration,
    /// How many sequences of scripts [`Self::sequence_budget`] stopped: a commit's walk of
    /// `/CO`, the open sequence, a document trigger's chain, an FDF file's scripts or an XFA form's.
    ///
    /// Counted beside [`Self::script_reports`] rather than read from it, because the sentences are
    /// capped and the count is what a caller holding a figure to the bytes needs: a sequence the
    /// clock stopped ran as far as the machine's load let it (ADR 3469).
    sequences_stopped: usize,
    /// What runs a field script Tier 0 does not, where a host has supplied one.
    ///
    /// RFC 0008 section 6.3's policy hook: absent is the level `off`, and nothing a host has not
    /// supplied runs (ADR 1591).
    runner: scripts::Runner,
    /// What scripts keep beside the edit log: the properties they set, what each runner-run format
    /// displayed, and what the runner's realm was last told of (ADRs 1602, 1603).
    scripting: scripts::Scripting,
    /// The work the file holds: none for a document as it opens, and what a save wrote once a host
    /// has said its bytes are on disk ([`Self::mark_written`]). What is unsaved is measured against
    /// it. Absent until then, so that an open makes and drops no empty one (ADR 9719).
    in_file: Option<Box<Work>>,
}

/// One annotation a person added, and the page it belongs to.
#[derive(Debug, Clone, PartialEq)]
pub struct Added {
    /// The object it will be written under, and its identity while the document is open.
    pub id: ObjectId,
    /// The page it belongs to, which is what `Page::id` answers.
    pub page: ObjectId,
    /// The annotation dictionary, whole, as §7.5.6 will write it.
    pub dict: Dictionary,
    /// Whether an FDF or XFDF file carried it here rather than the reader making it.
    ///
    /// Table 172's `/T` "shall identify the user who added the annotation", and an imported
    /// comment was added by whoever wrote it in the other file: the reader's name is written only
    /// on what the reader made (ADR 4175).
    pub imported: bool,
    /// Whether a person retyped or moved an imported one in this viewing session.
    ///
    /// Table 166's `/M` is "the date and time when the annotation was most recently modified",
    /// and importing a comment does not modify it: an imported one keeps its author's `/M` until
    /// a person here changes it, and then carries the host's instant like anything a person made
    /// (ADR 7989). Always `false` for what the reader made, which is stamped regardless.
    pub retyped: bool,
}

/// §7.11.4's embedded file a person is putting into the document, and where.
///
/// What `viewer-core`'s edit log resolves an attach to, and what a replay hands back to
/// [`ViewState::attach`]: the bytes shared rather than copied, because a log entry, an undo and
/// a redo all hold the same file.
#[derive(Debug, Clone, PartialEq)]
pub struct Filing {
    /// The file.
    pub bytes: crate::attachment::filing::Payload,
    /// The name it is filed under — §7.7.4's key in the tree, and Table 43's `/F` and `/UF`
    /// either way, which Table 32 says the key "should match".
    pub name: String,
    /// Table 43's `/Desc`, and Table 166's `/Contents` where the home is a page.
    pub description: Option<String>,
    /// Table 44's `/Subtype`, the media type, where the person's program knows one.
    pub media_type: Option<String>,
    /// Which of §7.11.4.1's homes.
    pub home: FilingHome,
}

/// Which of §7.11.4.1's two homes a file goes into.
///
/// > An embedded file stream shall be included in a PDF file in one of the following ways:
///
/// — a file specification's `/EF`, which "shall be used for file attachment annotations …
/// which associate the embedded file with a location on a page in the document", or the
/// `EmbeddedFiles` entry of the name dictionary, which associates it "with the document as a
/// whole".
#[derive(Debug, Clone, PartialEq)]
pub enum FilingHome {
    /// §7.7.4's `/EmbeddedFiles` tree: the document as a whole.
    Document,
    /// §12.5.6.15's annotation on a page, at a rectangle in the page's default user space.
    Page {
        /// The page, which is `Page::id`.
        page: ObjectId,
        /// Table 166's `/Rect`.
        rect: [f32; 4],
    },
}

/// One file a person attached this viewing session, with the numbers it will be written under.
#[derive(Debug, Clone, PartialEq)]
pub struct Filed {
    /// What was attached, and where.
    pub filing: Filing,
    /// §7.7.4's key: [`Filing::name`] as §7.9.2's text string, which is what the tree compares.
    pub key: Vec<u8>,
    /// The object §7.11.4's stream will be written under.
    pub stream: ObjectId,
    /// The object §7.11.3's file specification will be written under.
    pub specification: ObjectId,
    /// The annotation filing it, where the home is a page — an entry of the additions.
    pub annotation: Option<ObjectId>,
}

/// Why [`ViewState::attach`] declined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AttachRefusal {
    /// The document, or this viewing session, already files something under this name.
    ///
    /// §7.9.6: a name tree's keys "shall not overlap", and a second file under one key would be
    /// either a replacement nobody asked for or a tree the clause forbids. One namespace for both
    /// homes, so that a detach by name is never ambiguous.
    #[error("a file is already embedded under this name (ISO 32000-2 §7.9.6)")]
    NameTaken,
    /// The document's own tree was read only as far as a bound.
    #[error(transparent)]
    TreeCut(TreeReadShort),
}

/// The document's `/EmbeddedFiles` tree has more in it than this program reads.
///
/// A save writes the tree again whole from the entries read, so an edit of a tree read short
/// would take every file filed past the bound out of the document, unsaid. Both of its edits are
/// refused instead (ADR 9894).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "this document's /EmbeddedFiles tree (ISO 32000-2 §7.9.6) was read only as far as {} ({} of \
     {}), and saving the change would leave out the files past that point",
    .0.bound.name, .0.spent, .0.limit
)]
pub struct TreeReadShort(pub pdf_syntax::repair::Cut);

/// What [`ViewState::detach`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detached {
    /// A file this session attached is forgotten, together with its annotation where it had one.
    Filed,
    /// A file the document's own tree names will be left out of the tree the next save writes.
    Unfiled,
    /// The document's own tree was read only as far as a bound, so nothing was taken out of it.
    TreeCut(TreeReadShort),
    /// Nothing is embedded under this name in the tree or in this viewing session, so nothing
    /// happened.
    ///
    /// A file §12.5.6.15's annotation carries in the *file's* own `/Annots` is among these:
    /// taking it out would be deleting the producer's annotation, which is `doc/todo/33`'s and
    /// not this verb's.
    Nothing,
}

/// Which of §12.5.6.10's four text markup annotations to add.
///
/// The clause's own list, and the four are one construction with four shapes:
///
/// > Text markup annotations shall appear as highlights, underlines, strikeouts (all PDF 1.3),
/// > or jagged ("squiggly") underlines ( PDF 1.4 ) in the text of a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Markup {
    /// `Highlight`, drawn as a wash under `Multiply` so the text stays readable.
    Highlight,
    /// `Underline`, a bar on the bottom edge.
    Underline,
    /// `StrikeOut`, a bar across the middle.
    StrikeOut,
    /// `Squiggly`, a jagged underline.
    Squiggly,
}

impl Markup {
    /// Table 182's `/Subtype` for this markup, which the table requires to be one of
    /// `Highlight`, `Underline`, `Squiggly` or `StrikeOut`.
    const fn subtype(self) -> &'static [u8] {
        match self {
            Self::Highlight => b"Highlight",
            Self::Underline => b"Underline",
            Self::StrikeOut => b"StrikeOut",
            Self::Squiggly => b"Squiggly",
        }
    }
}

/// What the pointer is doing to an annotation, in §12.5.5's terms.
///
/// The clause states the three appearances as three situations rather than as a mode:
///
/// > The normal appearance shall be used when the annotation is not interacting with the
/// > user. … The rollover appearance shall be used when the user moves the cursor into the
/// > annotation's active area without pressing the mouse button. … The down appearance shall
/// > be used when the mouse button is pressed or held down within the annotation's active
/// > area.
///
/// NOTE 2 is worth carrying: "the term mouse denotes a generic pointing device that controls
/// the location of a cursor on the screen and has at least one button".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pointer {
    /// The cursor is inside the annotation's active area with no button pressed.
    Over,
    /// A button is pressed or held down inside it.
    Down,
}

/// What performing an action asks of the viewer that a [`ViewState`] cannot do itself.
///
/// The division is the same one this module exists for. A layer's state and an annotation's
/// Hidden flag are *this document's* state and live here; which page is on screen and what a
/// URI opens are the window's, and no part of them is a fact about the file.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// §12.6.4.2: display this destination. [`Destination::page_index`] turns it into a page.
    Display(Destination),
    /// §12.6.4.12: move as Table 215's command says, from whichever page is being shown.
    Page(Named),
    /// §12.6.4.8: resolve this URI, which means opening it somewhere this program is not.
    Resolve(Uri),
    /// §12.6.4.7: jump to a bead on an article thread.
    ///
    /// Unresolved for [`Self::Display`]'s reason one level further out: a destination needs the
    /// page tree and this needs [`crate::article::Articles`], and neither is part of the state a
    /// click changes. [`crate::action::ThreadJump::bead_in`] turns it into a bead.
    Thread(ThreadJump),
    /// §12.6.4.15: draw the page as it now stands, using this transition.
    ///
    /// §12.6.4.15 is explicit that this is about *when* drawing happens: a processor "shall
    /// normally suspend drawing when such a sequence begins and resume drawing when it ends", and
    /// a transition action in the middle of one says to show the page as the previous action left
    /// it. Suspending and resuming is a window's business — this state has no screen — so the
    /// transition is handed over and the caller decides whether it has one to play.
    Transition(crate::navigation::Transition),
    /// §12.6.4.5: show the page a document part begins at.
    ///
    /// Unresolved for [`Self::Display`]'s reason: finding the page needs the page tree, which is
    /// not part of the state a click changes.
    /// [`crate::action::DocumentPartJump::page_in`] turns it into a page.
    DocumentPart(crate::action::DocumentPartJump),
    /// §12.6.4.4: show a destination in a document embedded in this one.
    ///
    /// Unresolved for [`Self::Display`]'s reason, twice over: the target document has to be
    /// *opened* before its destination means anything, and which document is on screen is the
    /// window's business rather than this state's.
    /// [`crate::action::EmbeddedGoTo::target_in`] opens it.
    Embedded(EmbeddedGoTo),
    /// §12.6.4.3: show a destination in the file Table 203's `/F` names.
    ///
    /// Unresolved for [`Self::Embedded`]'s reason and one more: the document is not in this file
    /// at all, so a party with a filesystem has to supply it before there is anything to read a
    /// destination in. [`crate::action::RemoteGoTo::page_in`] is where it is read once there is.
    /// ADR 1227.
    Remote(crate::action::RemoteGoTo),
    /// §12.7.6.2: submit the form to the URL Table 239 names, which means transmitting it.
    ///
    /// The same division as [`Self::Resolve`] and for the same reason, one step further on:
    /// §12.7.6.2's `shall` is to "transmit the names and values of selected interactive form
    /// fields to a specified uniform resource locator (URL)", and the transmission is a network
    /// request no crate under principle 3's sandbox performs. *Which* names and values, in
    /// *which* format, to *which* URL by *which* method are all functions of the document and of
    /// this state, so a caller composes them with [`crate::submission::compose`] — which needs
    /// the click Table 240 bit 5 asks for, and this function has none — and hands the composed
    /// request to whoever has a network (ADR 1062).
    Submit(crate::action::SubmitForm),
    /// §12.7.6.4: import this file's form data, which means finding and reading it.
    ///
    /// The same division as [`Self::Resolve`], and for the same reason: a document naming a file
    /// is a document asking this machine for something, and whether to give it is not a
    /// rendering decision. A caller that has the bytes hands them to
    /// [`crate::forms_data::FormsData::read`] and then to [`ViewState::import`], which is where
    /// the values become ink.
    Import(ImportData),
    /// §12.6.4.14: a rendition is to be played, stopped, paused or resumed.
    ///
    /// The same division as [`Self::Resolve`]: judging the rendition needs what a host has said
    /// about its reader (`crate::media::Processor`), and handing the clip on is a decision about
    /// this machine. Neither is part of the state a click changes. ADR 1960.
    Rendition(crate::action::Rendition),
    /// §12.6.4.10: a movie annotation's movie is to be played, stopped, paused or resumed.
    ///
    /// [`Self::Rendition`]'s division: finding a movie annotation by its `/T` needs the page the
    /// action is on, and handing its file on is a decision about this machine. ADR 2382.
    Movie(crate::action::MovieAction),
    /// §12.6.4.9: a sound object is to be played — [`Self::Rendition`]'s division. ADR 2382.
    Sound(crate::action::SoundAction),
}

/// Which statement about a field's value a widget is currently showing.
///
/// Three, and each is a different clause saying where a value comes from. The default is the
/// file's own, which is every widget in every document until something is performed.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum FieldValue<'a> {
    /// Table 226's `/V`, read up §12.7.4.1's `/Parent` chain.
    #[default]
    Stored,
    /// §12.7.6.3: `/DV` instead, because a reset-form action named this widget.
    Default,
    /// §12.7.4: a value a person entered, which replaces every other statement about it.
    ///
    /// Last because it is latest: the file's `/V`, a reset's `/DV` and an import's value are all
    /// statements made before somebody typed. A `value` of `None` is a field a person *cleared*,
    /// which shows nothing — a different thing from [`Self::Stored`], which shows the file's own
    /// value.
    Edited {
        /// Table 226's `/V` as the edit leaves it, already in the object type the entry takes.
        ///
        /// A string for text and for §12.7.5.2's appearance-state names, and **an array of
        /// strings** where §12.7.5.4's choice field has several items selected — the clause's own
        /// two shapes, resolved once by [`ViewState::set_field`] so that the appearance and the
        /// file cannot disagree about what was entered.
        value: Option<&'a Object>,
        /// Table 234's `/I`, where the edit chose among §12.7.5.4's options.
        ///
        /// Zero-based indices into `/Opt`, ascending. `None` is an edit that named no options —
        /// text typed into a field, a button's state, or a clear — and it is what says the entry
        /// must not survive into the file beside the new `/V`.
        indices: Option<&'a [usize]>,
        /// Which button of a set the edit turned on, where it named one: `Some(true)` on the
        /// widget [`Entered::Selected`] named, `Some(false)` on the buttons §12.7.5.2.3's "at
        /// most one radio button in a field shall be set at a time" then turns off, and `None`
        /// where the edit named no widget and the value alone decides (ADR 3311).
        on: Option<bool>,
        /// Table 249's `/Ff`, `/SetFf` and `/ClrFf` of an import that stated no value, which
        /// change the field's flags under what the person typed (ADR 3965).
        ///
        /// [`crate::forms_data::FlagChange::Unchanged`] where no import changed them: typing
        /// changes a value and not its flags.
        flags: crate::forms_data::FlagChange,
    },
    /// §12.7.8: a value from an FDF file, which replaces `/V` (§12.7.8.3.2).
    Imported {
        /// Table 249's `/V`.
        ///
        /// `None` is an FDF field that states no `/V` at all, which leaves the field's own value
        /// standing: §12.7.8.3.2 replaces "the values of the entries in the FDF field
        /// dictionary", and Table 249 makes `/V` optional (ADR 3965). The file's `/V` is then
        /// what is drawn and saved, under the import's flags; a person's entry, an earlier
        /// import and a reset were resolved when the import was made. A `null` object is a value
        /// that is none, which a reset with no `/DV` leaves (§12.7.6.3) and §7.3.9 makes the
        /// same as an absent `/V`.
        value: Option<&'a Object>,
        /// Table 249's `/Ff`, `/SetFf` and `/ClrFf` over Table 227's field flags.
        ///
        /// Carried with the value because the flags decide how the value is *drawn*: Table 231's
        /// multiline, comb and password bits each change §12.7.4.3's layout of the same string.
        flags: crate::forms_data::FlagChange,
        /// Table 249's `/RV`, the rich text string the import states beside the value.
        ///
        /// `None` where the FDF field states none, which leaves the field's own `/RV` standing:
        /// §12.7.8.3.2 replaces the entries the FDF field states (ADR 1648).
        rich: Option<&'a str>,
    },
}

/// What a person put into one field, as [`ViewState::set_field`] takes it.
///
/// Three variants, because §12.7.5 gives a field's value three shapes and a host has to be able to
/// say all three, and one `Option<String>` is not enough for the third: Table 233 bit 22 — *"(PDF
/// 1.4) If set, more than one of the field's option items may be selected simultaneously; if clear,
/// at most one item shall be selected"* — lets §12.7.5.4's list box hold several items at once, and
/// one string cannot say which several. ADR 0248.
///
/// **A selection is named by index and not by label**, which is the decision worth stating. The
/// clause makes `/V` hold the *labels* — a two-element `/Opt` entry's second element is the one
/// `/V` names — so labels are what reaches the file; but two of Table 234's `/Opt` entries may
/// carry the same label, and a host that answered with labels could not say which of them a
/// person clicked.
/// [`crate::form::ChoiceControl::selected`] already answers in indices, so a host reads and writes
/// the same coordinate.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Entered {
    /// The field is cleared: §12.7.6.3's own words for a value that is gone are "its V entry shall
    /// be removed", and this is what a person emptying a field asks for.
    ///
    /// A different state from never having touched the field, which shows Table 226's `/V`.
    #[default]
    Cleared,
    /// Characters, as §7.9.2.2's text string.
    ///
    /// §12.7.5.3's text field, §12.7.5.4's editable combo box — Table 233 bit 19 lets one "include
    /// an editable text box as well as a drop-down list", so its value need not be one of the
    /// options at all — and §12.7.5.2's two toggling buttons, whose value is the appearance-state
    /// name [`crate::form::Widget::on_state`] hands over.
    Text(String),
    /// §12.7.5.4: which of Table 234's `/Opt` entries are selected, as zero-based indices into it.
    ///
    /// An empty list means no item is selected, which §12.7.5.4 makes the same state as
    /// [`Self::Cleared`]: "\[t]he default value of V is null , indicating that no item is currently
    /// selected."
    ///
    /// An index past the end of `/Opt` names nothing and is dropped, and more than one index on a
    /// field whose `MultiSelect` flag is clear is cut to the first — Table 233 bit 22's "at most
    /// one item shall be selected" binds this program because this program is what selects.
    Chosen(Vec<usize>),
    /// §12.7.5.2.3's check box or §12.7.5.2.4's radio button that a person selected, by its
    /// widget annotation: the field's value becomes that widget's on-state name.
    ///
    /// A widget rather than the name because two buttons of one field may share an on-state
    /// name, and §12.7.5.2.4's "selecting any of the buttons automatically deselects all the
    /// others" is about the button selected: with `RadiosInUnison` clear, a name cannot say which
    /// of them a person clicked, and the widget does (ADR 3311). A widget that is not one of the
    /// field's toggling buttons, or states no on state, is no edit.
    Selected(ObjectId),
}

/// A file a person chose for §12.7.5.3's file-select control, with the bytes behind the pathname.
///
/// Table 231 bit 21 states the whole of what one is:
///
/// > If the FileSelect flag ( PDF 1.4 ) is set, the field shall function as a file-select control.
/// > In this case, the field's text represents the pathname of a file whose contents shall be
/// > submitted as the field's value
///
/// — two things, the pathname and the contents, and the second is what no process this crate runs
/// in can fetch: `CLAUDE.md` principle 3 gives it no filesystem. So the contents are supplied from
/// outside by whoever ran a file chooser, and the pathname is what the field then draws. ADR 1216.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenFile {
    /// The pathname the field's text becomes, as the person's own platform spells it.
    ///
    /// §7.11.2's platform-independent spelling of a path is knowledge of a filesystem this crate
    /// has none of, so the name is carried as it was given. A choice, recorded — and the same one
    /// `submission::compose` already makes for a pathname a document states.
    pub pathname: String,
    /// The media type to submit the contents under, where the chooser knew one.
    ///
    /// HTML 4.01 section 17.13.4.2 asks for one and names the fallback, which
    /// `submission::compose` applies: `application/octet-stream`.
    pub media_type: Option<String>,
    /// The file's contents, which is the half of Table 231 bit 21 a pathname is not.
    pub bytes: Vec<u8>,
}

/// One widget's edit, resolved against the document into what Table 226's `/V` will say.
///
/// Resolved once, at [`ViewState::set_field`], rather than at each of the three places that read it
/// — the appearance, the description a host reads back, and the file a save writes. §12.7.5.4's
/// mapping from an index to a label needs the field's `/Opt`, and doing it three times would be
/// three chances for a picture and a file to disagree about what a person chose.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    /// Table 226's `/V`, or `None` for a field that was cleared.
    value: Option<Object>,
    /// Table 234's `/I`, where the edit chose among §12.7.5.4's options.
    indices: Option<Vec<usize>>,
    /// Whether this widget is the button a person selected (`Some(true)`), one the selection
    /// turned off (`Some(false)`), or neither said (`None`); see [`FieldValue::Edited::on`].
    on: Option<bool>,
}

/// What one import of one FDF file did to this document.
///
/// Every field here is something a caller should be able to say out loud, and none of them is an
/// error. §12.7.8.3.2 matches by fully qualified name, so a name the form has not got is either
/// the wrong FDF for this document or a form that has changed since the data was exported — and
/// only somebody who can see both files can say which.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Imported {
    /// How many widget annotations took a value.
    pub widgets: usize,
    /// Fully qualified names the FDF file states that this document has no field for.
    pub unmatched: Vec<String>,
    /// How many §12.7.7 template pages were added to the document.
    pub pages: usize,
    /// How many §12.7.8.3.4 annotations were placed on the pages Table 254's `/Page` names.
    pub annotations: usize,
    /// What the FDF file asked for and this document did not do, each with the reason.
    ///
    /// Templates it could not add and `/APRef` appearances it could not make (ADRs 1070, 1235).
    pub refused: Vec<String>,
    /// What the import is **waiting** for, one sentence each: Table 253's `/F`.
    ///
    /// Not a refusal and deliberately a separate list. A page in a second file is a question for
    /// a host rather than something this import declined, and [`ViewState::file_awaited`] is the
    /// file to ask for; a caller with no filesystem turns each of these into a refusal by
    /// declining, which [`ViewState::decline_named_pages`] words. ADR 1239.
    pub awaiting: Vec<String>,
    /// The page's annotations §12.7.8.3.4's import took away, each for an imported one stating the
    /// same Table 166 `/NM` (ADR 8357). Every one of them is also counted in
    /// [`Self::annotations`], since the imported annotation was placed.
    pub replaced: Vec<Replacement>,
}

/// One annotation of a page that an imported annotation replaces, because both state the same Table
/// 166 `/NM`: "a text string uniquely identifying it among all the annotations on its page".
///
/// What [`ViewState::import_replacements`] answers before an import is applied, so that a host can
/// ask the reader's level about every annotation the import would take away, and what
/// [`Imported::replaced`] answers after it (ADRs 8327, 8357).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    /// The name both state.
    pub name: String,
    /// The page, by Table 254's ordinal, where page 0 is the first.
    pub page: usize,
    /// The annotation the page holds under that name.
    pub annotation: ObjectId,
    /// Everything [`ViewState::remove_annotation`] takes with it: the annotation, its popup and
    /// its thread (§12.5.6.2, Table 172 `/IRT`).
    pub gone: Vec<ObjectId>,
    /// The subordinates of the annotation's group, which stay and whose `/IRT` is written again to
    /// name the one that arrives (ADR 10034).
    pub regrouped: Vec<ObjectId>,
}

/// A page §12.7.8.3.3's import has added to the document.
///
/// The page is an object of the document, except where several templates serve on one page and no
/// object of any file is that page.
#[derive(Debug, Clone, PartialEq)]
pub enum AppendedPage {
    /// A page the document holds: a template reached through one of §12.7.7's two name trees, of
    /// which the save writes a copy, or a page of a second file (Table 253's `/F`), which came with
    /// [`ViewState::supplement`]'s objects and is itself what the save writes (ADR 10082).
    Named(ObjectId),
    /// The page several templates of this document serve on, laid one over another (ADR 2816).
    Carried(Dictionary),
}

/// One §12.7.7 template of this document serving on a page an import appended.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ServedTemplate {
    /// The template page, an object of this document.
    pub(crate) page: ObjectId,
    /// Table 253's `/Name`, which the renaming prepends (ADR 6157).
    pub(crate) name: String,
    /// Table 252's `/Rename`, default `true`.
    pub(crate) rename: bool,
    /// What a `/Rename true` template's `/Fields` state, by the template's own widget each
    /// matched: the values of the copies the save writes of those widgets' fields on this one
    /// appended page, and what the screen draws them with there (ADR 6205). Empty under `false`,
    /// whose values are the document's fields' and are held where every import's are.
    pub(crate) values: BTreeMap<ObjectId, Import>,
}

/// One §12.7.8 named page that Table 253's `/F` puts in a second file.
///
/// > The file containing the named page. If this entry is absent, it shall be assumed that the
/// > page resides in the associated PDF file.
///
/// Held rather than refused since ADR 1239: the bytes are a host's to supply, so what this crate
/// owes is to say which file, which page, and what the page was wanted for.
#[derive(Debug, Clone, PartialEq)]
pub struct AwaitedPage {
    /// Table 253's `/F`, as the FDF file wrote it. Not a path: resolving it is a host's.
    pub file: String,
    /// Table 253's `/Name`, "\[t]he name of the referenced page", looked up in that file.
    pub name: String,
    /// What the page becomes once the file arrives.
    pub wanted: WantedPage,
}

/// What the named pages of one awaited file would do to the document:
/// [`ViewState::pages_awaited_of`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AwaitedUse {
    /// Whether one is the appearance of a field's widget, or comes with values for this document's
    /// own fields.
    pub fills_fields: bool,
    /// Whether one is added to the document as a page.
    pub adds_pages: bool,
}

/// Which of §12.7.8's two entries is waiting for a named page.
#[derive(Debug, Clone, PartialEq)]
pub enum WantedPage {
    /// Table 249's `/APRef`: the page becomes this widget's appearance in this state.
    Appearance {
        /// The widget annotation whose appearance it is.
        widget: ObjectId,
        /// Which of Table 170's three — `N`, `R` or `D`.
        state: &'static str,
    },
    /// Table 252's `/TRef`: the page is added to the document, with the template's own fields.
    Template {
        /// Table 252's `/Fields`, applied with the page for `ViewState::append_templates`'s
        /// reason.
        fields: Vec<crate::forms_data::FdfField>,
        /// Table 252's `/Rename`: under `true` the fields are the template's own copies, which a
        /// page of a second file does not bring (its annotations do not cross, ADR 1239), so the
        /// values are refused by name.
        rename: bool,
    },
}

/// Everything this state contributes to one annotation's decision, gathered in one walk.
///
/// A struct rather than a list of arguments because they are asked together, once per annotation
/// per page, and because each defaults to "the file's own answer" — which is what [`Default`]
/// here means and what every annotation in a document nothing has interacted with gets, drawn
/// for a reader looking at the screen.
///
/// Two of them are facts about the *output* rather than about the annotation, and they are here
/// because §12.5.3 and §12.5.6.22 make them this annotation's own questions; see `purpose` and
/// `paper`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is an answer to its own question about one annotation, and any of them holds \
              beside any other"
)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AnnotationView<'a> {
    /// §12.6.4.11: `Some(true)` where a hide action hid this annotation, `Some(false)` where one
    /// showed it, `None` where none named it.
    pub hidden_by_action: Option<bool>,
    /// Which of Table 170's three appearances §12.5.5 asks for, given where the pointer is.
    pub appearance: Appearance,
    /// Where this widget's value comes from.
    pub value: FieldValue<'a>,
    /// §12.7.8's `/F`, `/SetF` and `/ClrF`, where an FDF file stated one of them.
    ///
    /// `None` is not "no flags": it is *this state has nothing to say*, and the annotation's own
    /// `/F` stands unchanged. The change is carried rather than the result because Table 249's
    /// two modifying entries are defined *against* the flags the document states, which only the
    /// reader of that dictionary has.
    pub flags: Option<crate::forms_data::FlagChange>,
    /// §12.7.8's `/IF`, where an FDF file stated an icon fit dictionary for this field.
    ///
    /// `None` is *this state has nothing to say*, so Table 192's own `/IF` in the widget's `/MK`
    /// stands. Table 249 and Table 192 name the same Table 250 dictionary, so an imported one
    /// replaces the widget's under §12.7.8.3.2's replacing sentence. ADR 1186.
    pub icon_fit: Option<&'a Dictionary>,
    /// §12.7.8's `/AP`, where an FDF file stated a push-button's appearance for this field.
    ///
    /// `None` is *this state has nothing to say*, so Table 170's own `/AP` in the widget stands.
    /// Table 249 makes the two the same dictionary — its `/AP` is "as shown in "Table 170 -
    /// Entries in an appearance dictionary"" bar its values being streams — so an imported one
    /// replaces the widget's under §12.7.8.3.2's replacing sentence, whole rather than per state.
    ///
    /// Every stream in it is a **copy** made when the FDF file was read, so it names no object of
    /// that file and `crate::annotation::stored_appearance` reads it as it reads any other.
    /// ADR 1223.
    pub imported_appearance: Option<&'a Dictionary>,
    /// What a person retyped into §12.5.6.6's annotation, where they retyped one.
    ///
    /// `None` is *this state has nothing to say*, so Table 166's `/Contents` and Table 177's `/RC`
    /// are read as the file states them. `Some("")` is a note whose text a person **took out**,
    /// which draws nothing — the same distinction [`FieldValue`] draws between a field nobody
    /// touched and one somebody cleared, and for the same reason.
    ///
    /// It is a statement about the *text*, and the appearance follows from it rather than beside
    /// it: §12.5.6.6 has this subtype's appearance generated from these entries by §12.7.4.3, so a
    /// stored `/AP` describing text the annotation no longer has is set aside by
    /// `crate::annotation::decide` where this is `Some`.
    pub contents: Option<&'a str>,
    /// What the output being produced is for — [`ViewState::purpose`].
    ///
    /// **A fact about the output rather than about this annotation, and it is here because
    /// §12.5.3 makes it one of this annotation's own questions**: Table 167's bit 3 decides
    /// whether an annotation is printed and its bit 6 decides whether one is rendered on a
    /// screen, so which of the two rows applies cannot be read out of the annotation dictionary
    /// at all. `crate::annotation::displayed` is where the table's two readings are.
    pub purpose: Purpose,
    /// §12.5.6.22's target media — [`ViewState::paper`].
    ///
    /// Carried for the reason `purpose` is: Table 194's `/H` and `/V` are percentages of the
    /// target media's dimensions, and no dictionary in the file states what sheet an operation
    /// chose. Read only under [`Purpose::Print`]; `None` is Table 193's *not known*, under which
    /// the page's own media box stands in.
    pub paper: Option<TargetMedia>,
    /// Whether this widget's field holds a value a person is typing and has not committed.
    ///
    /// Table 199's `/F` is performed "before the field is formatted to display its value", and a
    /// value still being typed is not yet the one the field displays: Adobe's event model — the
    /// *JavaScript for Acrobat API Reference*'s "Form event processing" — formats after the commit,
    /// and a layout of the formatted text would put a host's caret beside characters it is not
    /// editing. So a field between [`ViewState::set_field`] and [`ViewState::commit_field`] is laid
    /// out as typed, and every other value as its format script writes it (ADR 1579).
    pub editing: bool,
    /// What a host-supplied runner's format script displayed for this widget's value, where one
    /// ran: the appearance draws it where Tier 0 does not run the format itself (ADR 1603).
    pub displayed: Option<&'a Displayed>,
    /// The properties scripts set on this widget's field that its appearance draws — `textColor`,
    /// `fillColor`, `strokeColor`, `borderStyle`, `alignment`, `charLimit` — and `required`, which
    /// a save writes: the latest of each, empty where no script set one (ADR 1617).
    pub scripted: &'a [Property],
    /// Whether this rich media annotation's invoked view has its snapshot displayed now —
    /// [`ViewState::shows_snapshot`]. ISO 32000-2 §13.7.2.3.5: "If the Snapshot entry exists, the
    /// image it describes shall be displayed in place of the current artwork", so
    /// `crate::annotation::decide` sets the stored appearance aside for the image while this is
    /// `true` (ADR 3889).
    pub snapshot: bool,
    /// Whether a check box or a radio button the file gives no look is to be shown all the same:
    /// [`WidgetAppearances::Operated`], on a screen.
    pub operated: bool,
    /// The optional content configuration as this view now stands — the layer panel's and the
    /// actions' changes included — which an annotation's `/OC` is asked against.
    ///
    /// ISO 32000-2 §8.11.3.3: "If an annotation contains an OC entry, it shall be visible for
    /// screen or print only if the flags have the appropriate settings and the group or
    /// membership dictionary indicates it shall be visible." An annotation that is not visible is
    /// not there for a pointer, a focus or an announcement either, as a `Hidden` one is not
    /// (§12.5.3), so `crate::annotation::present` asks this as well as the interpreter does.
    /// `None` is a document with no `/OCProperties`, where §8.11.4.2 makes every `/OC` inert, and
    /// a caller that asks about the file alone. ADR 3966.
    pub layers: Option<&'a OptionalContent>,
    /// Whether the reader's level for [`crate::restriction::Operation::ChangeReadOnly`] is other
    /// than `on`, so that Table 227's and Table 167's `ReadOnly` do not keep this annotation from
    /// a press or a keyboard. `false`, the flags obeyed, for a caller that asks about the file
    /// alone; [`ViewState::reach_read_only`] is the host's (ADR 4007).
    pub past_read_only: bool,
}

/// Whether the host has lifted the document's read-only flags, as [`ViewState`] holds it: a
/// two-state value rather than a fifth flag in a struct of them (ADR 4007).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ReadOnlyReach {
    /// The flags bind, which is a state no host has spoken to.
    #[default]
    Obeyed,
    /// The reader's level is not `on`, so a press, a keyboard and a fill reach past them.
    Lifted,
}

/// §12.5.6.22's target media, and how the page is placed on it.
///
/// **Two numbers rather than one, because the clause's last sentence has two terms.** After the
/// EXAMPLE it says that "given a matrix B that maps a scaled and rotated page into the default
/// user space, a new matrix shall be computed that cancels out B and translates the origin of the
/// media (e.g., printed page) to the origin of the default user space" — so what a caller states
/// is where the media is *and* what B does to the page, and a watermark is drawn immune to the
/// second.
///
/// [`Self::media`] carries the translation because it is stated in the page's own space, and
/// [`Self::page_scale`] is what is left of B. ADR 1204.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetMedia {
    /// The media rectangle **in the page's own default user space**.
    ///
    /// A rectangle rather than a width and a height: Table 194 measures `/H` and `/V` from the
    /// media's own corner, and a page placed anywhere but at that corner has a media rectangle
    /// whose lower-left coordinates are negative in its own space. That is the translation term
    /// of the sentence above, carried by the value rather than computed from it.
    pub media: [f32; 4],
    /// What B scales the page by when it is placed on that media.
    ///
    /// `1.0` is a page printed at its own size, which is the clause's "usual case where the PDF
    /// page size equals the media size" and every caller this program had before scale modes
    /// existed. A page shrunk to fit the paper states the factor it was shrunk by, and an n-up
    /// composition states the factor its cell imposes — which is the whole of what the two
    /// bullets after the EXAMPLE need, because both ask for the watermark "at the specified
    /// size" on a page that is no longer at its own.
    ///
    /// Cancelling B is a *division*: the watermark's own rectangle is divided by this so that
    /// the page's placement scales it back up to the size the media was measured in.
    pub page_scale: f32,
}

impl TargetMedia {
    /// A page placed on the media at its own size, with its corner at the media's.
    ///
    /// The clause's usual case, and the one a caller that knows a sheet and nothing else has.
    #[must_use]
    pub const fn unplaced(media: [f32; 4]) -> Self {
        Self {
            media,
            page_scale: 1.0,
        }
    }
}

/// Which of Table 170's appearances an annotation shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Appearance {
    /// `/N`, the only entry Table 170 requires, and the one a printer uses.
    #[default]
    Normal,
    /// `/R`, the rollover appearance.
    Rollover,
    /// `/D`, the down appearance.
    Down,
}

/// Who draws §12.7's form fields: this crate, or whoever asked for the page.
///
/// A native host places a real `GtkEntry`, `QLineEdit` or `NSTextField` over the page at each
/// widget's own rectangle, which is what [`crate::form`] describes a form *for*. Unless it can
/// also ask for the page **without** the widgets' own pictures, a person sees every field twice:
/// the control, and the appearance stream underneath it. ADR 0244 measured that at 76 controls
/// over one corpus document's 67 fields, every one sitting on the picture of itself.
///
/// # This is an instruction, not a departure
///
/// §6.3.2.2 places the obligation on a rendering processor and states its own exception in the
/// same sentence:
///
/// > A PDF processor shall also render the appropriate appearance stream for all annotations
/// > (12.5.5, "Appearance streams") which have appearance streams designated for this purpose as
/// > indicated by the annotation flags (see 12.5.3, "Annotation flags"), unless otherwise
/// > instructed.
///
/// [`Self::Delegated`] is that instruction, and it can only come from a host that has undertaken
/// to draw those appearances itself. It is never this crate's own choice: [`ViewState::of`] is
/// [`Self::Drawn`], so a caller that does not ask gets the page §6.3.2.2 describes.
///
/// # Why the widgets and nothing else
///
/// §12.5.6.19 is what makes them separable from everything else clause 12 puts on a page:
///
/// > Interactive forms (see 12.7, "Forms") use widget annotations (PDF 1.2) to represent the
/// > appearance of fields and to manage user interactions.
///
/// A widget annotation **is** a field's appearance, so a host that draws the field has replaced
/// exactly it. Nothing else has a counterpart in a toolkit — §12.5.6.10's markups, §12.5.6.4's
/// icons and §12.5.6.12's stamps are page content and stay on the page — and §12.5.1 draws the
/// same line from the standard's side, where Table 31's `/Tabs` has a value for the widgets alone:
///
/// > W (widgets order): Widget annotations shall be visited in the order in which they appear in
/// > the page Annots array, followed by other annotation types in row order.
///
/// So "leave out the widgets" and "leave out the annotations" are different requests, and only
/// the first is one a form host has any business making.
///
/// # And only the widgets a host was told about
///
/// Narrower than `/Subtype /Widget`, deliberately: §12.7.4.2 leaves a dictionary whose `/Parent`
/// chain never reaches the form "simply a Widget annotation", [`crate::form::fields`] answers
/// nothing for it, no host was handed a control for it, and dropping its appearance would take
/// ink off the page that nothing replaces. [`crate::form::delegated_widgets`] is the set, built
/// from that same call so the two cannot drift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WidgetAppearances {
    /// This crate draws them, which is what §6.3.2.2 asks of a processor nobody has instructed.
    #[default]
    Drawn,
    /// The host draws them, so the page is interpreted without them.
    Delegated,
    /// This crate draws them on a page a person fills in, for a host with no controls of its own:
    /// [`Self::Drawn`], and a check box or a radio button the file gives no look is shown as a
    /// box or a ring, with its mark where it is on.
    ///
    /// §12.7.5.2.3 has a check box's states "defined by an appearance stream in the appearance
    /// dictionary of the field's widget annotation", and a file that states none leaves a person
    /// a button they cannot see. The other hosts show their toolkit's button there, which is the
    /// same answer; what the button looks like is this program's choice, since the clause gives
    /// it none (ADR 11363). The screen's alone: a page that is printed, exported or saved says
    /// what the file says.
    Operated,
}

/// What a change of magnification obliges a caller to do.
///
/// Two clauses read the magnification and they are owed different things, which is why this is
/// not a `bool`. §12.5.3's `NoZoom` moves an annotation *without changing what the page draws*,
/// so a host holding a picture of the old magnification may go on standing in with it while the
/// new interpretation runs. §8.11.4.5's reapplication can switch a layer off, and a picture
/// holding a layer the document now says is not there is a picture of something else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Magnified {
    /// The magnification is what it already was.
    Unchanged,
    /// The page is interpreted again, and the ink it already produced still stands.
    Placement,
    /// The page is interpreted again and what it drew is superseded: §8.11.4.5's reapplication
    /// moved an optional content group.
    Visibility,
}

impl Magnified {
    /// Whether the page has to be interpreted again at all.
    #[must_use]
    pub fn needs_interpreting(self) -> bool {
        !matches!(self, Self::Unchanged)
    }

    /// Whether what the page already drew is superseded rather than merely re-placed.
    #[must_use]
    pub fn supersedes_ink(self) -> bool {
        matches!(self, Self::Visibility)
    }
}

impl ViewState {
    /// The state a document opens in.
    ///
    /// §8.11.4.5's initial configuration — "\[t]his state shall be the initial state used by
    /// all PDF processors" — and nothing hidden beyond what each annotation's own `/F` says.
    #[must_use]
    pub fn of(document: &Document) -> Self {
        Self {
            optional_content: OptionalContent::read(document),
            hidden: BTreeSet::new(),
            shown: BTreeSet::new(),
            reset: beside_the_log::Watched::default(),
            imported: beside_the_log::Watched::default(),
            edited: beside_the_log::Watched::default(),
            chosen: BTreeMap::new(),
            pages: added_pages::AddedPages::default(),
            awaiting: Vec::new(),
            supplied: 0,
            pointer: None,
            playing_in: None,
            snapshots: BTreeSet::new(),
            forms_in: BTreeMap::new(),
            magnification: None,
            widget_appearances: WidgetAppearances::default(),
            audience: Audience::NONE,
            purpose: Purpose::View,
            paper: None,
            past_read_only: ReadOnlyReach::Obeyed,
            locked_layer_level: None,
            separation_simulation: false,
            output_device: OutputDevice::ThreeComponents,
            guidelines: false,
            null_font_substitute: false,
            form_entry_allowance: None,
            mask_text: MaskText::Dropped,
            hidden_forms: HiddenForms::Skipped,
            players: crate::media::Players::HandOff,
            screens: crate::media::Screens {
                windows: false,
                placed: false,
                monitors: [false; 7],
            },
            structure: StructureReading::Asked,
            first_look: None,
            added: Vec::new(),
            retyped: BTreeMap::new(),
            removed: BTreeMap::new(),
            said: information::Said::none(),
            moved: BTreeMap::new(),
            recoloured: BTreeMap::new(),
            pale: BTreeSet::new(),
            marks: redaction::MarksShown::default(),
            regrouped: BTreeMap::new(),
            filed: Vec::new(),
            unfiled: Vec::new(),
            modified: None,
            author: None,
            typing_language: None,
            allocated: 0,
            uncommitted: BTreeMap::new(),
            script_reports: Vec::new(),
            left_out: Vec::new(),
            sequence_budget: MAX_SEQUENCE_TIME,
            sequences_stopped: 0,
            runner: scripts::Runner::default(),
            scripting: scripts::Scripting::default(),
            looks: looks::SinceAsked::default(),
            in_file: None,
        }
    }

    /// The first object number neither the file nor this state has given to anything.
    ///
    /// Counted from [`Document::next_object_number`] (ADRs 2362, 10334), with the numbers
    /// already handed out on top, because those are spoken for even though nothing has been
    /// written yet. **The one count of a save's new objects**: [`Self::allocate`] continues it for
    /// a person's additions, and [`writing::Update::beside`] for everything a save makes itself, so
    /// no writer has to be told which numbers another holds (ADR 9528).
    fn next_number(&self, document: &Document) -> u32 {
        // A page found by searching may have a number no table states, whatever the table says of
        // itself (ADR 10328).
        let first = if crate::page::Pages::new(document)
            .found_by_scanning()
            .is_some()
        {
            document.next_object_number_searched()
        } else {
            document.next_object_number()
        };
        first.saturating_add(self.allocated)
    }

    /// A number no object in the file and nothing already added or attached is using, and
    /// which nothing after this call will be given.
    ///
    /// The count only grows while anything allocated is held (see [`Self::allocated`]), so a
    /// number is never given twice in one sitting.
    fn allocate(&mut self, document: &Document) -> ObjectId {
        let number = self.next_number(document);
        self.allocated = self.allocated.saturating_add(1);
        ObjectId {
            number,
            generation: 0,
        }
    }

    /// How many object numbers past the file's own this state has given out: the count that
    /// [`Self::numbers_at_least`] takes.
    #[must_use]
    pub fn numbers_given(&self) -> u32 {
        self.allocated
    }

    /// The object number the next thing added will have.
    #[must_use]
    pub fn number_to_come(&self, document: &Document) -> u32 {
        self.next_number(document)
    }

    /// Counts at least `given` object numbers as given out.
    ///
    /// For a replay that leaves out something once added: what was added after it was named by its
    /// number, and has to get that number again (ADR 11257).
    pub fn numbers_at_least(&mut self, given: u32) {
        self.allocated = self.allocated.max(given);
    }

    /// Starts the numbering again once nothing allocated is held any more.
    ///
    /// A replay clears every addition and every attachment before it re-applies the log, and the
    /// numbers a replay hands out have to be the ones the log recorded — so the counter starts
    /// from nothing exactly when the state does, and past the pages added while they are held.
    fn release_numbers_if_nothing_is_held(&mut self) {
        if self.added.is_empty() && self.filed.is_empty() {
            self.allocated = self.pages.numbered;
        }
    }
}

impl Entry {
    /// This entry as the statement about a value the appearance path reads.
    ///
    /// `flags` are an import's flag changes, which stand under the typed value (ADR 3965).
    fn as_field_value(&self, flags: crate::forms_data::FlagChange) -> FieldValue<'_> {
        FieldValue::Edited {
            value: self.value.as_ref(),
            indices: self.indices.as_deref(),
            on: self.on,
            flags,
        }
    }
}

/// How [`ViewState::save_with`] writes a person's edits.
pub enum Saving<'e> {
    /// §7.5.6's incremental update, appended to the document's own bytes.
    Incremental,
    /// The same update as the bytes it appends alone, for a caller whose host holds the file and
    /// copies it there ([`Written::onto`], ADR 10158).
    Section,
    /// A whole copy, encrypted afresh under the document's own handler (ADR 4219), at revision 6
    /// under new passwords (ADR 4331) or for the holders of certain certificates (ADR 11543), as
    /// `encryption` says.
    FreshCopy {
        /// Which handler the copy is encrypted under ([`pdf_syntax::write::fresh_copy`]).
        encryption: pdf_syntax::write::CopyEncryption<'e>,
        /// The source of the copy's new file identifier, of revision 6's key and salts, and of
        /// §7.6.3's initialisation vectors.
        entropy: &'e mut dyn pdf_syntax::Entropy,
    },
}

impl std::fmt::Debug for Saving<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Incremental => "Incremental",
            Self::Section => "Section",
            Self::FreshCopy {
                encryption: pdf_syntax::write::CopyEncryption::Carried,
                ..
            } => "FreshCopy(carried)",
            Self::FreshCopy {
                encryption: pdf_syntax::write::CopyEncryption::Revision6(_),
                ..
            } => "FreshCopy(revision 6)",
            Self::FreshCopy {
                encryption: pdf_syntax::write::CopyEncryption::Recipients(_),
                ..
            } => "FreshCopy(recipients)",
            Self::FreshCopy {
                encryption: pdf_syntax::write::CopyEncryption::Removed,
                ..
            } => "FreshCopy(no encryption)",
        })
    }
}

/// Why [`ViewState::save_with`] wrote nothing.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SaveError {
    /// §7.5.6's update was refused.
    #[error(transparent)]
    Update(pdf_syntax::write::UpdateError),
    /// The whole copy was refused.
    #[error(transparent)]
    FreshCopy(pdf_syntax::write::FreshCopyError),
    /// What a person said of the document cannot be written.
    #[error("{0}")]
    Information(crate::metadata::stating::StatingError),
    /// The whole copy would lack something this state shows or holds, so none was written
    /// (ADR 10327).
    #[error(
        "a copy would be written without {}, which nothing in this file's catalog leads to (ISO \
         32000-2 \u{a7}7.7.2), so no copy was written",
        .what.join(", ")
    )]
    Lacking {
        /// What it would lack, each as a person knows it: a page by its number, a field by its
        /// name.
        what: Vec<String>,
    },
    /// The save would leave out something a person did, so nothing was written (ADR 10338). No
    /// document is known to bring it about: it is a fault of this program's, said before the
    /// unsaved mark comes off rather than found out when the file is opened again.
    #[error(
        "the file would be written without {}, which this program found no place for in it, so \
         nothing was written",
        .what.join(", ")
    )]
    Unheld {
        /// What it would lack, each as [`Self::Lacking`] says it.
        what: Vec<String>,
    },
    /// The file's page tree leads to no page, so an update has no node to put an added page under,
    /// and a whole copy, which states a tree of its own over the pages found, has one (ADR 10364).
    #[error(
        "{pages} page(s) the imported form data added have no place in this file's page tree, which \
         leads to no page, so nothing was written"
    )]
    Unplaced {
        /// How many pages were added.
        pages: usize,
    },
}

impl SaveError {
    /// Whether the way out of this refusal is [`Saving::FreshCopy`]: a file keyed on an identifier
    /// it does not state, which no update can key the same way and a whole copy with an identifier
    /// of its own can (ADR 4172), a file whose cross-reference table was rebuilt, which has no
    /// table for an update to chain to where a copy states its own (`doc/questions/A2805`, ADR
    /// 10241), and a page added to a file whose tree leads to no page (ADR 10364).
    #[must_use]
    pub const fn offers_fresh_copy(&self) -> bool {
        matches!(
            self,
            Self::Update(
                pdf_syntax::write::UpdateError::UnstatedIdentifier
                    | pdf_syntax::write::UpdateError::Recovered
            ) | Self::Unplaced { .. }
        )
    }

    /// The refusal as the offer of a copy states it: this error's own sentence and, for a file whose
    /// table was rebuilt, what a copy of it holds, which a person has to know before asking for one.
    /// Where `document`'s page tree leads to no page, that is the order of the copy's pages as well
    /// (ADR 10326).
    #[must_use]
    pub fn refusal_beside_the_offer(&self, document: &Document) -> String {
        let refusal = match self {
            Self::Update(pdf_syntax::write::UpdateError::Recovered) => format!(
                "{self} (ISO 32000-2 \u{a7}7.5.6). A copy holds what this program found by \
                 searching the file for its objects, which may not be all its producer wrote"
            ),
            _ => self.to_string(),
        };
        if crate::page::Pages::new(document)
            .found_by_scanning()
            .is_none()
        {
            return refusal;
        }
        format!(
            "{refusal}. This file's page tree leads to no page (\u{a7}7.7.3), so a copy states one \
             over the pages found, in the order they are shown here, which is not an order the \
             file states"
        )
    }
}

/// A saved document, and what this program declined to put in it.
///
/// More than bytes alone because the rest is not an error and must not be silent: a save that
/// quietly dropped what a person typed would be their work lost without a word, and this one
/// drops some things on purpose and leaves others to the next reader. See [`ViewState::save`]
/// for the clauses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The whole file: the document as it was opened, with §7.5.6's update appended. The update
    /// alone where [`Self::onto`] says what it follows.
    pub bytes: Vec<u8>,
    /// What [`Self::bytes`] are to be appended to, where the save was asked for the section alone
    /// ([`Saving::Section`]); `None` where they are a file.
    pub onto: Option<pdf_syntax::write::Prefix>,
    /// §12.7.4.2's qualified name of every field whose typed value was **not** stored.
    ///
    /// Table 231 bit 14's NOTE, quoted in full on [`ViewState::save`]. Empty for every document
    /// with no password field in it, which is every document in this project's corpus.
    pub withheld: Vec<String>,
    /// Every annotation written with **no** appearance stream, which §12.5.2 has a writer include.
    ///
    /// The other thing a save drops on purpose, and for a free text annotation it drops less than
    /// it looks: the annotation carries what the person typed and Table 177 makes `/DA` Required,
    /// so the next reader has everything §12.5.6.6 needs to generate an appearance — this one
    /// could not, and says which annotations. Empty unless a retyped or added annotation's text
    /// could not be laid out — its `/DA` names no font this program can use, or no compiled-in
    /// face and no face of this machine's that this program may embed covers it — or an added
    /// annotation is of a kind whose appearance this program does not construct. A face whose
    /// licence forbids embedding is never offered to the layout (ADR 2548), so a licence is not
    /// among the causes. See [`ViewState::save`].
    pub unappeared: Vec<ObjectId>,
    /// §12.7.4.2's qualified name of every field whose widget was written without a complete
    /// appearance stream, which is what Table 224's `/NeedAppearances` in the written file is for.
    ///
    /// The entry's own row binds a writer "if it has not provided appearance streams for all
    /// visible widget annotations present in the document", so a file this program wrote with the
    /// flag set is a file with something outstanding in it — and the flag names no widget. This
    /// does. Empty for every save where §12.7.4.3's layout produced the whole of every changed
    /// widget's stream, and non-empty exactly where that layout declined or reported — a value
    /// whose characters no font in reach can spell is the standing case (`doc/todo/22`). See
    /// [`ViewState::save`].
    pub unconstructed: Vec<String>,
    /// Every file detached from the tree that something in the document still names, with what
    /// names it: "the catalog's /AF, page 1's /AF".
    ///
    /// Not a failure and not silence: §7.11.4.1 gives an embedded file more than one home and
    /// §14.13 several more, so the tree letting go of an entry is not a deletion where anything else
    /// names the file — the entry is gone from the tree, the objects stay in use, and the person
    /// who asked is told which (ADR 10396).
    pub still_reached: Vec<(String, String)>,
    /// How many §12.7.8.3.3 template pages an import added that this file was written without.
    ///
    /// Table 252's `/Pages` describes "new pages that shall be added to the target document", and
    /// the save writes each after the document's own (ADR 6110) — except where the document's last
    /// page names no node of the catalog's tree that lists it, which leaves no place to put one;
    /// this counts those. Zero for every save no template import came before.
    pub unwritten_pages: usize,
    /// What each §12.7.8.3.3 template page the save wrote was written without, one sentence each,
    /// under the page number it took: the page's `/StructParents` and `/B` and an annotation's
    /// `/StructParent`, which name structures and beads of the page they came from (ADR 6110).
    /// The template's annotations are carried, its widgets' fields under the names Table 252's
    /// `/Rename` decides (ADR 6157). Empty where no template page was written.
    pub appended_without: Vec<String>,
    /// §12.7.4.2's qualified name of every field whose value this save wrote to `/V` and could
    /// not write to the XFA `datasets` packet, with the sentence saying why.
    ///
    /// §K.2 binds the writer of a hybrid file — "The XFA field values shall be consistent with
    /// the corresponding V entries of the PDF field objects." — so a file written with an entry
    /// here states two values for that field, and the person who saved is told which. Empty for
    /// every document with no XFA resource, and for the four hybrid forms of the corpora filled
    /// in their text, choice and button fields (ADR 2396).
    pub xfa_unkept: Vec<(String, String)>,
    /// The messages of the XFA form's null tests this save ran, one `Vec` per message the
    /// person is shown and one sentence per field in it (XFA 3.3 pages 384 and 386).
    ///
    /// A form whose `config` lists `preSave` among the activities its validations run before
    /// (page 1340) has each field its `validate` element requires or recommends a value in, and
    /// that is saved empty, named here. The save is not refused: page 1340 has a processor save
    /// the form whether validation succeeds or fails, and the empty value is written to the data
    /// as to the `/V`. Empty for every document with no XFA resource, and for a form that
    /// validates before submitting alone, page 1340's default, which all four hybrid forms of the
    /// corpora state (ADR 2450).
    pub xfa_invalid: Vec<Vec<String>>,
    /// Whether the save had nothing to write, so [`Self::bytes`] is the file as it was opened.
    ///
    /// §7.5.4 follows a section's `xref` line with "one or more cross-reference subsections", so
    /// an update with no object in it is no section at all and nothing is appended; a host says
    /// so rather than reporting a save that wrote nothing (ADR 4021). Never set for a whole copy
    /// ([`Saving::FreshCopy`]), which is a new file whatever it holds.
    pub unchanged: bool,
    /// For a whole copy ([`Saving::FreshCopy`]), the signatures it does not state: each was
    /// computed over the source's bytes and §12.8.1's byte range covers none of the copy's, so the
    /// copy crosses every signed field without its `/V` and the catalog without `/Perms` (ADR
    /// 4236). `None` for §7.5.6's update, which keeps the bytes a signature covers.
    pub unsigned_copy: Option<pdf_syntax::serialize::Unsigning>,
    /// For a whole copy of a file whose page tree leads to no page, the tree this program wrote
    /// over the pages it found (ADR 10326); `None` where the producer's tree crossed, and for
    /// every update, which leaves the file's own objects where they are.
    pub page_tree: Option<PageTreeWritten>,
    /// The pages, by index, that an annotation was added to and whose dictionary the file states
    /// only in part: each is written again as the entries that could be read, with the annotation
    /// (ADR 10328).
    pub pages_in_part: Vec<usize>,
    /// What became of the document's PDF/UA claim (ISO 14289's clause 5, ADR 4346).
    ///
    /// Asked once, in `crate::pdfua`, like every writer of this tree asks it: an annotation a
    /// person added is not filed into the structure tree (review 2505's P02), so a save that adds
    /// one to a document claiming a part of ISO 14289 writes the packet without the claim, and
    /// [`crate::pdfua::Settlement::loss`] is the sentence a host shows. A field filled, a
    /// detached file and a script's hidden flag touch nothing the part reads, so a save of only
    /// those keeps the claim.
    pub accessibility: crate::pdfua::Settlement,
    /// Every annotation the save deleted whose §14.7.5.3 object reference may still stand in the
    /// structure tree, because the search for it was cut short.
    ///
    /// Table 358 makes an object reference's `/Obj` required, so the save takes the reference to
    /// a deleted annotation out of the element that holds it; an annotation that states no
    /// `/StructParent` is searched for from the root, and that search is bounded, because the
    /// tree is the file's to state. Named here where it stopped at its bound (ADR 8245); an element
    /// written inline in its parent is entered, and its reference taken out by writing the nearest
    /// numbered object again (ADR 8325). Empty for every save that deletes no such annotation.
    pub structure_unsearched: Vec<ObjectId>,
}

/// The page tree a whole copy states over pages that were found by searching ([`Written::page_tree`]).
///
/// The pages are the file's; which pages there are and in what order is this program's reading, so
/// a host that writes the copy says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageTreeWritten {
    /// How many pages it names, in the order they were shown.
    pub pages: usize,
    /// Whether the catalog is this program's as well, because the file's `/Root` names none: it
    /// holds the page tree and nothing else.
    pub catalog: bool,
    /// The pages, by index, whose dictionary the file states only in part, each written as the
    /// entries that could be read.
    pub in_part: Vec<usize>,
}

/// What a field says now, and whether saying it was Table 231 bit 14's substitution.
///
/// **One value carrying both, deliberately.** The flag is not a second reading of the field: it is
/// a statement about *this string*, and a caller that had to ask a separate question could get an
/// answer that disagreed with the characters it is holding. That is the defect ADR 0247's third
/// amendment closes — a value that is not the value, in a type that does not say so, with the
/// exception discoverable only by reading two doc comments and noticing they interact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownValue {
    /// The characters, or the bullets standing in for them.
    ///
    /// `""` is a field with nothing in it. Whether the field has a text value *at all* is the
    /// `Option` around this struct, not a property of it: a button selects an appearance and a
    /// signature holds a dictionary, and neither answers with a [`ShownValue`].
    pub text: String,
    /// Whether [`Self::text`] is Table 231 bit 14's echo rather than the field's own characters.
    ///
    /// ISO 32000-2 §12.7.5.3, Table 231, bit position 14:
    ///
    /// > If set, the field is intended for entering a secure password that should not be echoed
    /// > visibly to the screen. Characters typed from the keyboard shall instead be echoed in some
    /// > unreadable form, such as asterisks or bullet characters.
    ///
    /// **What a host does with it**: it does not write [`Self::text`] back into its control. ADR
    /// 0201 has a host read a field's value back after every keystroke, because §12.7.5.3's
    /// `DoNotScroll` means the field can take less than was typed; doing that here would replace
    /// what a person typed with a row of bullets and send *those* as the next value. A native
    /// password control draws its own echo from the characters it holds, so there is nothing it
    /// needs this string for.
    pub obscured: bool,
}

/// One glyph of a field's value as §12.7.4.3's layout placed it: [`ViewState::field_glyphs`]'s
/// answer.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldGlyph {
    /// Which line of the field the glyph is on, counted from the first drawn.
    pub line: usize,
    /// The byte range of the value [`ViewState::field_value`] answers with that the glyph shows.
    ///
    /// From the byte its code came from to the byte the next code came from, so a character the
    /// font states no code for, or a pair drawn as one joined form, belongs to the glyph before it.
    pub bytes: std::ops::Range<usize>,
    /// The glyph's box in default user space, four corners anticlockwise from the top left —
    /// corners rather than a rectangle because `/R`, the appearance's `/Matrix` and a `/DA`'s `Tm`
    /// can each turn it. As tall as a caret and as wide as the glyph's advance; a comb's glyph is
    /// as wide as its cell.
    pub quad: [f32; 8],
}

/// What a form field is called: the name that identifies it, and the name to show a person.
///
/// Two names because the standard states two, for two different jobs. §12.7.4.2's fully
/// qualified name is the field's *identity* — it is what [`crate::view::ViewState::set_field`]
/// addresses and what §12.7.6.2 exports — and §14.9.3 makes the other one a `shall`:
///
/// > An alternative name may be specified for an interactive form field (see 12.7, "Forms")
/// > which, if present, shall be used in place of the actual field name when an interactive PDF
/// > processor identifies the field in a user-interface. This alternative name, if provided,
/// > shall be specified using the TU entry of the field dictionary.
///
/// A single string could not carry both: whichever meaning it took, the other would be lost at
/// the caller. This is why the two are handed over together rather than chosen here — the caller
/// knows whether it is addressing the field or naming it to a person, and this type does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldName {
    /// §12.7.4.2's fully qualified name, which identifies the field.
    ///
    /// Kept as the field tree holds it, a link to the parent's name, so that a page of the fields
    /// of one deep chain holds one link per field rather than the text of every name (ADR 4693);
    /// its `Display` is the text, made where a caller shows it or hands it on.
    pub qualified: QualifiedName,
    /// Table 226's `/TU`, where the field states one.
    pub alternative: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::{ViewState, widgets_by_field_name};
    use crate::action::read;
    use crate::optional_content::{ListMode, OptionalContent, Presented};
    use pdf_syntax::{Document, Object, ObjectId};

    fn document(objects: &[&str]) -> Document {
        use std::fmt::Write as _;
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let xref_at = out.len();
        let _ = write!(
            out,
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len().saturating_add(1)
        );
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
            objects.len().saturating_add(1)
        );
        Document::open(out.into_bytes()).expect("a valid file")
    }

    fn id(number: u32) -> ObjectId {
        ObjectId {
            number,
            generation: 0,
        }
    }

    /// §8.11.4.5 gives a `Print` event's states the duration of the print, after which the groups
    /// "revert to their prior states". A person who switches a layer off while the print already
    /// hides it has changed the prior state, so the layer stays off when the print is over.
    #[test]
    fn a_panel_change_during_a_print_outlives_it() {
        use crate::optional_content::Purpose;
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [3 0 R] /D << /AS [ \
             << /Event /Print /Category [/Print] /OCGs [3 0 R] >> ] >> >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Type /OCG /Name (layer) /Usage << /Print << /PrintState /OFF >> >> >>",
        ]);
        let shown = |state: &ViewState| state.optional_content().and_then(|oc| oc.state(id(3)));
        let mut state = ViewState::of(&doc);
        state.set_purpose(Purpose::Print);
        assert_eq!(shown(&state), Some(false), "the event's own state");
        assert!(state.set_group(id(3), false), "the view's state was ON");
        assert!(!state.set_group(id(3), false), "and is OFF now");
        state.set_purpose(Purpose::View);
        assert_eq!(shown(&state), Some(false));
    }

    /// §12.6.4.13 turns a layer off, and the next render of the page hides its content.
    #[test]
    fn a_set_ocg_state_action_turns_a_layer_off() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [4 0 R] /D << >> >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /S /SetOCGState /State [/OFF 4 0 R] >>",
            "<< /Type /OCG /Name (layer) >>",
        ]);
        let mut state = ViewState::of(&doc);
        assert_eq!(
            state.optional_content().and_then(|oc| oc.state(id(4))),
            Some(true),
            "§8.11.4.5's default BaseState is ON"
        );

        let actions = read(&doc, &Object::Reference(id(3)));
        assert!(
            state.perform_all(&doc, &actions).is_empty(),
            "a layer change asks the viewer for nothing"
        );
        assert_eq!(
            state.optional_content().and_then(|oc| oc.state(id(4))),
            Some(false)
        );
    }

    /// Table 217's `/PreserveRB`, default true: turning one group on turns its siblings off.
    ///
    /// Table 99 states the paradigm — "the state of at most one optional content group in
    /// each array shall be ON at a time. If one group is turned ON, all others shall be
    /// turned OFF" — and Table 217's default is what makes it apply without the file asking.
    #[test]
    fn turning_a_radio_button_group_on_turns_its_siblings_off() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [4 0 R 5 0 R] \
             /D << /BaseState /OFF /ON [4 0 R] /RBGroups [[4 0 R 5 0 R]] >> >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /S /SetOCGState /State [/ON 5 0 R] >>",
            "<< /Type /OCG /Name (first) >>",
            "<< /Type /OCG /Name (second) >>",
        ]);
        let mut state = ViewState::of(&doc);
        let both = |state: &ViewState| {
            (
                state.optional_content().and_then(|oc| oc.state(id(4))),
                state.optional_content().and_then(|oc| oc.state(id(5))),
            )
        };
        assert_eq!(both(&state), (Some(true), Some(false)));

        state.perform_all(&doc, &read(&doc, &Object::Reference(id(3))));
        assert_eq!(
            both(&state),
            (Some(false), Some(true)),
            "the collection admits one"
        );
    }

    /// `/PreserveRB false` leaves the siblings alone, which is the entry's whole purpose.
    #[test]
    fn preserve_rb_false_ignores_the_collections() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [4 0 R 5 0 R] \
             /D << /BaseState /OFF /ON [4 0 R] /RBGroups [[4 0 R 5 0 R]] >> >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /S /SetOCGState /State [/ON 5 0 R] /PreserveRB false >>",
            "<< /Type /OCG /Name (first) >>",
            "<< /Type /OCG /Name (second) >>",
        ]);
        let mut state = ViewState::of(&doc);
        state.perform_all(&doc, &read(&doc, &Object::Reference(id(3))));
        assert_eq!(
            (
                state.optional_content().and_then(|oc| oc.state(id(4))),
                state.optional_content().and_then(|oc| oc.state(id(5))),
            ),
            (Some(true), Some(true)),
            "both on, which the collection would forbid and this entry permits"
        );
    }

    /// §12.7.4.2's own example, built as a field tree and looked up by a hide action.
    ///
    /// > If a field with the partial field name PersonalData has a child whose partial name
    /// > is Address, which in turn has a child with the partial name ZipCode, the fully
    /// > qualified name of this last field is PersonalData.Address.ZipCode
    #[test]
    fn a_hide_action_finds_a_field_by_its_fully_qualified_name() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /S /Hide /T (PersonalData.Address.ZipCode) >>",
            "<< /T (PersonalData) /Kids [5 0 R] >>",
            "<< /T (Address) /Parent 4 0 R /Kids [6 0 R] >>",
            "<< /T (ZipCode) /Parent 5 0 R /FT /Tx >>",
        ]);
        let table = widgets_by_field_name(&doc);
        assert_eq!(
            table.get("PersonalData.Address.ZipCode").map(Vec::as_slice),
            Some([id(6)].as_slice())
        );

        let mut state = ViewState::of(&doc);
        assert_eq!(state.annotation_hidden(id(6)), None);
        state.perform_all(&doc, &read(&doc, &Object::Reference(id(3))));
        assert_eq!(state.annotation_hidden(id(6)), Some(true));
    }

    /// A kid with no `/T` is a widget of its parent's field, not a field of its own.
    ///
    /// §12.7.4.2: "A field dictionary that does not have a partial field name (T entry) of its
    /// own shall not be considered a field but simply a Widget annotation." So one name
    /// reaches two annotations, and hiding it hides both — which is what Table 214 means by
    /// "whose associated widget annotation or annotations are to be affected".
    #[test]
    fn one_field_name_may_reach_several_widgets() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /S /Hide /T (Signature) /H true >>",
            "<< /T (Signature) /FT /Sig /Kids [5 0 R 6 0 R] >>",
            "<< /Parent 4 0 R /Subtype /Widget >>",
            "<< /Parent 4 0 R /Subtype /Widget >>",
        ]);
        let mut state = ViewState::of(&doc);
        state.perform_all(&doc, &read(&doc, &Object::Reference(id(3))));
        assert_eq!(state.annotation_hidden(id(5)), Some(true));
        assert_eq!(state.annotation_hidden(id(6)), Some(true));
    }

    /// §12.6.4.11's hide action sets the Hidden flag as well as clearing it, and Table 167 has a
    /// hidden annotation neither rendered nor allowed to "interact with the user": what the action
    /// hid is not there to be pressed, focused or announced, and what it showed is (ADR 9757).
    #[test]
    fn an_annotation_a_hide_action_hid_is_not_there_to_be_reached() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R] >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /S /Hide /T 5 0 R /Next 4 0 R >>",
            "<< /S /Hide /T 6 0 R /H false >>",
            "<< /T (shown) /FT /Tx /Subtype /Widget /Rect [0 0 9 9] >>",
            "<< /T (hidden) /FT /Tx /Subtype /Widget /Rect [0 0 9 9] /F 2 >>",
        ]);
        let mut state = ViewState::of(&doc);
        let reached = |state: &ViewState| {
            [5, 6].map(|widget| {
                (
                    super::annotation_present(&doc, id(widget), state),
                    super::annotation_withheld(&doc, id(widget), state),
                )
            })
        };
        assert_eq!(reached(&state), [(true, false), (false, true)]);
        state.perform_all(&doc, &read(&doc, &Object::Reference(id(3))));
        assert_eq!(reached(&state), [(false, true), (true, false)]);
    }

    /// A `/Fields` entry no `/T` reaches is not a field, so it is in no key of the table.
    ///
    /// §12.7.4.2's sentence is unconditional — "A field dictionary that does not have a partial
    /// field name ( T entry) of its own shall not be considered a field but simply a Widget
    /// annotation" — and at the root of `/Fields` there is no ancestor to supply one. Table 226
    /// printed `/T` as `(Required)` until Errata Collection 3's Issue #28 wrote *Optional* in its
    /// place, which is what makes this a conforming file rather than a repair.
    ///
    /// The two annotations share nothing, so the failure this pins is a *merge*: keying them
    /// under the empty name made one field of them, and a value entered into it reached both.
    #[test]
    fn a_root_field_that_nothing_names_is_not_a_field() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R 4 0 R] >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /FT /Tx /Subtype /Widget >>",
            "<< /FT /Tx /Subtype /Widget >>",
        ]);
        let table = widgets_by_field_name(&doc);
        assert_eq!(
            table.keys().collect::<Vec<_>>(),
            Vec::<&String>::new(),
            "neither is a field, so neither is under any name — the empty one included"
        );
    }

    /// A `/T` of zero length is still an entry, so the dictionary is still a field.
    ///
    /// §12.7.4.2 conditions on the *entry* rather than on what it holds, and this is the pair to
    /// the test above: the two look identical to a reader that asked whether the name came out
    /// empty instead of whether the entry was there.
    #[test]
    fn an_empty_partial_name_is_still_a_name() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /T () /FT /Tx /Subtype /Widget >>",
        ]);
        let table = widgets_by_field_name(&doc);
        assert_eq!(table.get("").map(Vec::as_slice), Some([id(3)].as_slice()));
    }

    /// A `/Fields` entry that states a `/Parent` takes its ancestors' name.
    ///
    /// §12.7.3 makes `/Fields` "[a]n array of references to the document's root fields (those with
    /// no ancestors in the field hierarchy)", so an entry stating a `/Parent` contradicts it —
    /// and Table 226's `/Parent` is the file's own statement of which field the entry belongs to.
    /// Taking it is the recovery §12.7.4.2's row argues: the alternative is a radio group read as
    /// nameless because the producer listed the buttons rather than the field above them.
    /// `doc/pdf.js/test/pdfs/opt_demo.pdf` is the corpus witness.
    #[test]
    fn a_root_field_takes_the_name_its_parent_chain_states() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R] >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /T (garden) /Kids [4 0 R] >>",
            "<< /T (veg) /Parent 3 0 R /FT /Btn /Kids [5 0 R 6 0 R] >>",
            "<< /Parent 4 0 R /Subtype /Widget >>",
            "<< /Parent 4 0 R /Subtype /Widget >>",
            "<< /S /Hide /T (garden.veg) /H true >>",
        ]);
        let table = widgets_by_field_name(&doc);
        assert_eq!(
            table.get("garden.veg").map(Vec::as_slice),
            Some([id(5), id(6)].as_slice()),
            "both buttons are widgets of the field their /Parent chain names"
        );

        let mut state = ViewState::of(&doc);
        state.perform_all(&doc, &read(&doc, &Object::Reference(id(7))));
        assert_eq!(state.annotation_hidden(id(5)), Some(true));
        assert_eq!(state.annotation_hidden(id(6)), Some(true));
    }

    /// Table 99's `/Locked` stops a panel and not §12.6.4.13's action.
    ///
    /// The two halves of §8.11.4.5's interactive paragraph, and the clause draws the line
    /// itself: a locked group "cannot be changed through the user interface", and a processor
    /// "may allow the states … to be changed by means other than the user interface".
    #[test]
    fn a_locked_group_refuses_a_panel_and_not_an_action() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [4 0 R] \
             /D << /Locked [4 0 R] >> >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /S /SetOCGState /State [/OFF 4 0 R] >>",
            "<< /Type /OCG /Name (layer) >>",
        ]);
        let mut state = ViewState::of(&doc);
        assert!(
            state
                .optional_content()
                .is_some_and(|oc| oc.is_locked(id(4)))
        );
        assert!(!state.set_group(id(4), false), "a panel is refused");
        assert_eq!(
            state.optional_content().and_then(|oc| oc.state(id(4))),
            Some(true)
        );

        state.perform_all(&doc, &read(&doc, &Object::Reference(id(3))));
        assert_eq!(
            state.optional_content().and_then(|oc| oc.state(id(4))),
            Some(false),
            "the action is not bound by the lock"
        );
    }

    /// A panel honours Table 99's radio-button collections without being asked to.
    ///
    /// `/PreserveRB` is a *set-OCG-state action's* entry; Table 99 states the paradigm
    /// unconditionally, so a panel that let two members of one collection be on at once would
    /// be showing a state the configuration says cannot exist.
    #[test]
    fn a_panel_keeps_a_radio_button_collection_to_one() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [3 0 R 4 0 R] \
             /D << /BaseState /OFF /ON [3 0 R] /RBGroups [[3 0 R 4 0 R]] >> >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Type /OCG /Name (first) >>",
            "<< /Type /OCG /Name (second) >>",
        ]);
        let mut state = ViewState::of(&doc);
        assert!(state.set_group(id(4), true));
        assert_eq!(
            (
                state.optional_content().and_then(|oc| oc.state(id(3))),
                state.optional_content().and_then(|oc| oc.state(id(4))),
            ),
            (Some(false), Some(true))
        );
        assert!(!state.set_group(id(4), true), "already on: nothing changed");
    }

    /// §8.11.4.3's EXAMPLE 1 and EXAMPLE 2, which are the two shapes `/Order` has.
    ///
    /// EXAMPLE 1 labels its nested arrays — `[(Frog Anatomy) 1 0 R 2 0 R]` — and the clause says
    /// those labels "shall be used to present collections of related optional content groups,
    /// and not to communicate actual nesting". EXAMPLE 2 nests without a label, which is what
    /// "actual nesting of groups in the content, such as for layers with sublayers" looks like.
    /// A panel that drew both the same way would tell a person that a heading is a layer, which
    /// is why the label is an `Option` and not a `String`.
    #[test]
    fn the_order_array_keeps_a_label_apart_from_a_nesting() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [3 0 R 4 0 R 5 0 R] \
             /D << /Order [[(Frog Anatomy) 3 0 R 4 0 R] 5 0 R [3 0 R]] >> >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Type /OCG /Name (Skin) >>",
            "<< /Type /OCG /Name (Bones) >>",
            "<< /Type /OCG /Name (Layer 1) >>",
        ]);
        let state = ViewState::of(&doc);
        let content = state.optional_content().expect("a configuration");
        assert_eq!(
            content.presentation(),
            [
                Presented::Collection {
                    label: Some("Frog Anatomy".to_owned()),
                    label_languages: Vec::new(),
                    children: vec![Presented::Group(id(3)), Presented::Group(id(4))],
                },
                Presented::Group(id(5)),
                Presented::Collection {
                    label: None,
                    label_languages: Vec::new(),
                    children: vec![Presented::Group(id(3))],
                },
            ]
        );
        assert_eq!(content.name(&doc, id(5)).as_deref(), Some("Layer 1"));
        assert_eq!(content.list_mode(), ListMode::AllPages);
    }

    /// A group `/Order` names that the document never declared governs nothing and is not shown.
    ///
    /// §8.11.3.2 makes membership of `/OCGs` the test for whether content is optional content at
    /// all, so a switch for a group outside it would do nothing at all when a person moved it.
    #[test]
    fn an_undeclared_group_is_not_presented() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [3 0 R] \
             /D << /Order [3 0 R 4 0 R] >> >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Type /OCG /Name (declared) >>",
            "<< /Type /OCG /Name (not declared) >>",
        ]);
        let state = ViewState::of(&doc);
        assert_eq!(
            state.optional_content().map(OptionalContent::presentation),
            Some([Presented::Group(id(3))].as_slice())
        );
    }

    /// A cycle in `/Kids` terminates rather than exhausting the stack.
    ///
    /// `/Kids` is a reference the document controls and §12.7.4.1 states no acyclicity rule,
    /// so a field pointing back at its own ancestor is a file a reader has to survive. The
    /// assertion that matters is that this returns at all — without the `seen` set it
    /// recurses until the stack ends — and the leaf beside the cycle is still found, which is
    /// what says the guard skips the loop rather than the subtree.
    #[test]
    fn a_cycle_in_the_field_tree_terminates() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /T (a) /Kids [4 0 R] >>",
            "<< /T (b) /Kids [3 0 R 5 0 R] >>",
            "<< /T (c) /FT /Tx >>",
        ]);
        let table = widgets_by_field_name(&doc);
        assert_eq!(
            table.get("a.b.c").map(Vec::as_slice),
            Some([id(5)].as_slice())
        );
        assert!(
            !table
                .keys()
                .any(|name| name.to_string().matches('a').count() > 1),
            "the cycle produced no repeated name: {:?}",
            table.keys().collect::<Vec<_>>()
        );
    }

    /// §12.7.6.3's three shapes of `/Fields`, over one field tree.
    ///
    /// Table 241 makes the absent entry decisive — "all fields in the document's interactive
    /// form are reset" — Table 242's clear flag names what to reset "[a]ll descendants … as
    /// well", and its set flag names what to spare. The tree here has a named subtree so that
    /// the descendant rule is what passes rather than an exact-name match.
    #[test]
    fn a_reset_form_action_names_fields_to_reset_or_fields_to_spare() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [7 0 R 9 0 R] >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /S /ResetForm >>",
            "<< /S /ResetForm /Fields [(PersonalData)] >>",
            "<< /S /ResetForm /Fields [(PersonalData)] /Flags 1 >>",
            "<< /S /ResetForm /Fields [8 0 R] >>",
            "<< /T (PersonalData) /Kids [8 0 R] >>",
            "<< /T (ZipCode) /Parent 7 0 R /FT /Tx /Subtype /Widget >>",
            "<< /T (Remarks) /FT /Tx /Subtype /Widget >>",
        ]);

        let all = |action: u32| {
            let mut state = ViewState::of(&doc);
            state.perform_all(&doc, &read(&doc, &Object::Reference(id(action))));
            (state.is_reset(id(8)), state.is_reset(id(9)))
        };

        assert_eq!(
            all(3),
            (true, true),
            "no /Fields resets every field there is"
        );
        assert_eq!(
            all(4),
            (true, false),
            "naming the parent resets its descendants and nothing else"
        );
        assert_eq!(
            all(5),
            (false, true),
            "the Include/Exclude flag turns the same array into what to spare"
        );
        assert_eq!(
            all(6),
            (true, false),
            "a field named by reference rather than by name"
        );
    }

    /// Table 241's reference form reaches the referenced field's descendants, in both branches.
    ///
    /// The fixture is the one shape a reference and a name answer differently: object 7 is a
    /// **non-terminal** field, so it is not a widget and no page draws it, and object 10 is a
    /// terminal field whose single widget is a separate `/Kids` entry rather than the merged
    /// dictionary §12.7.4.1 permits. Under Table 242 — "[a]ll descendants of the specified fields
    /// in the field hierarchy are reset as well" — naming either by reference reaches the widget
    /// below it; taking the reference for a widget identity reaches nothing at all.
    ///
    /// The exclude branch is asserted beside it because Errata Collection 3's Issue #174 is what
    /// says the parenthesis binds there too: *(All descendants of the specified fields in the
    /// field hierarchy are also exempt from being reset.)*
    #[test]
    fn a_reset_form_action_named_by_reference_reaches_the_fields_descendants() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [7 0 R 10 0 R] >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /S /ResetForm /Fields [7 0 R] >>",
            "<< /S /ResetForm /Fields [7 0 R] /Flags 1 >>",
            "<< /S /ResetForm /Fields [10 0 R] >>",
            "<< /S /ResetForm >>",
            "<< /T (PersonalData) /Kids [8 0 R 9 0 R] >>",
            "<< /T (ZipCode) /Parent 7 0 R /FT /Tx /Subtype /Widget >>",
            "<< /T (City) /Parent 7 0 R /FT /Tx /Subtype /Widget >>",
            "<< /T (Remarks) /FT /Tx /Kids [11 0 R] >>",
            "<< /Parent 10 0 R /Subtype /Widget >>",
        ]);

        let all = |action: u32| {
            let mut state = ViewState::of(&doc);
            state.perform_all(&doc, &read(&doc, &Object::Reference(id(action))));
            (
                state.is_reset(id(8)),
                state.is_reset(id(9)),
                state.is_reset(id(11)),
            )
        };

        assert_eq!(
            all(3),
            (true, true, false),
            "a reference to a non-terminal field resets the widgets under it"
        );
        assert_eq!(
            all(4),
            (false, false, true),
            "and the Include/Exclude flag spares those same descendants"
        );
        assert_eq!(
            all(5),
            (false, false, true),
            "a terminal field's widget is a /Kids entry, and the reference reaches it"
        );
        assert_eq!(
            all(6),
            (true, true, true),
            "no /Fields is still every widget the field tree names"
        );

        // The set this holds is of *widget annotations*, which is the whole reason the walk
        // stops at a leaf: the non-terminal field itself is drawn by nothing, and putting it in
        // would make `is_reset` answer about an object no page ever asks about.
        let mut state = ViewState::of(&doc);
        state.perform_all(&doc, &read(&doc, &Object::Reference(id(3))));
        assert!(
            !state.is_reset(id(7)),
            "the non-terminal field is not itself a widget"
        );
    }
}
