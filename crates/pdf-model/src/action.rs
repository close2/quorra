//! ISO 32000-2 §12.6's actions: what activating something *does*.
//!
//! §12.6.1 states the point — an annotation or an outline item "may specify an action to
//! perform, such as launching an application, playing a sound, changing an annotation's
//! appearance state" — and Table 201 lists twenty types. This module reads the ones that
//! change what a page **displays**, because that is what this program is: it draws pages.
//!
//! # Which of the twenty are here, and why the other seventeen are not
//!
//! | type | clause | here |
//! |---|---|---|
//! | `GoTo` | §12.6.4.2 | yes — a destination in this document |
//! | `SetOCGState` | §12.6.4.13 | yes — §8.11's layers, which decide what is drawn |
//! | `Hide` | §12.6.4.11 | yes — §12.5.3's Hidden flag, which decides what is drawn |
//! | `Named` | §12.6.4.12 | yes — Table 215's four page commands |
//! | `URI` | §12.6.4.8 | yes — the URI, resolved; opening it is the caller's |
//! | `Thread` | §12.6.4.7 | yes — a bead on §12.4.3's article thread; Table 209's `/F` names the file and a host supplies it |
//! | `ResetForm` | §12.7.6.3 | yes — a field's value becomes its `/DV`, which changes what is drawn |
//! | `ImportData` | §12.7.6.4 | yes — read, and performed by whoever has the file (§12.7.8, ISO 19444-1) |
//! | `GoToE` | §12.6.4.4 | yes — where the target is embedded in this file, which needs no filesystem |
//! | `GoToR` | §12.6.4.3 | yes — read here; the file is named rather than opened, and a host supplies it |
//! | `Launch` | §12.6.4.6 | where `/F` names a file — named as `GoToR`'s is, opened only if it proves to be a PDF |
//! | `Trans` | §12.6.4.15 | yes — read as §12.4.4's transition; playing one is a window's job |
//! | `GoToDp` | §12.6.4.5 | yes — the page §14.12's document part begins at |
//! | `Rendition` | §12.6.4.14 | read, and its rendition judged by §13.2.2 — [`crate::media`]; playing it is the host's |
//! | `SubmitForm` | §12.7.6.2 | yes — read here, composed by [`crate::submission`], transmitted by whoever has a network |
//! | `Movie` | §12.6.4.10 | read, and the movie's file handed over by [`crate::media::movie`]; playing it is the host's |
//! | `Sound` | §12.6.4.9 | read, and the sound's file handed over by [`crate::media::sound`]; playing it is the host's |
//! | everything else | | [`Action::Refused`], by name |
//!
//! The refusals are not laziness and they are not uniform. A `Launch` whose file is an
//! application wants a process started, which principle 3's sandbox deliberately withholds (ADR
//! 0014); `JavaScript` is run beside this path, by the runner a host supplies at the reader's
//! level, and its refusal here is what is said where no runner was handed it (ADRs 1752, 1904);
//! `GoTo3DView` and `RichMediaExecute` are clause 13's 3D and multimedia, excluded by `CLAUDE.md`'s
//! closed list; `Rendition` is read, and the clip it names is played by the host or handed to this
//! machine's own player (ADRs 1960, 3350); its `/JS` goes to the
//! same runner as `JavaScript`'s, with `/OP` the fallback where there is none (ADR 2988). Each keeps its own name in
//! the refusal so that a caller can say which, rather than "an action".
//!
//! **`Sound` and `Movie` are in clause 12 and the standard hands them to clause 13 itself**, which
//! is why they are read here as `Rendition` is. §12.6.4.9 and §12.6.4.10 open with the same
//! sentence, word for word:
//!
//! > The features described in this subclause are deprecated with PDF 2.0. They are superseded
//! > by the general multimedia framework described in 13.2, "Multimedia".
//!
//! So the clause that defines them says where they now live, and what `CLAUDE.md`'s clause 13
//! entry admits there — a clip this program plays, or the media file handed to this machine's own
//! player at the reader's level — is what they receive: what a movie or a sound names crosses to
//! the host as a rendition's clip does (`doc/questions/A631`, `A1006`; ADRs 2382, 3301, 3594). §12.6.4.6's `Launch` is handed to no other clause, but it does say what a processor
//! does with an action whose target it cannot name — "it shall do nothing" — and Table 207's `/F`
//! may name "the document that shall be opened", which is a PDF this reader opens under the same
//! four levels as `GoToR`'s. `launch` is where the three part (ADRs 1368, 1358).
//!
//! # A URI action is read here and performed nowhere
//!
//! §12.6.4.8 says a URI action "causes a URI to be resolved", and *resolving* is two things
//! that this crate can do and one it cannot. It can decide what the URI is — Table 210's
//! `/URI` against Table 211's `/Base`, by RFC 3986 section 5's algorithm in [`crate::uri`]
//! — and it can apply `/IsMap`'s coordinates. What it cannot do is fetch anything, and it deliberately
//! does not: handing a document-controlled URI to a browser is a decision about this machine,
//! so [`Action::Uri`] carries the answer and the caller decides whether to open it. That decision
//! is `viewer_host::policy::may_open_uri`, asked once for every window in this tree, and the
//! location a partial reference is resolved against is `viewer_host::policy::resolve_uri`'s for
//! the same reason: both are facts about the machine rather than about the file (ADR 1079).
//!
//! # `/Next` makes an action a tree
//!
//! Table 196's `/Next` is "either a single action dictionary or an array of action
//! dictionaries that shall be performed in order", and each of those may have a `/Next` of its
//! own, so — in the clause's own words — "\[t]he actions can thus form a tree instead of a
//! simple linked list". [`read`] flattens that tree into the order it is to be performed in.
//!
//! NOTE 1 also states the one robustness rule the clause gives, and it is a rule about
//! *documents that are wrong*: "self-referential actions ought not be executed more than
//! once". A `/Next` is a reference a file controls, so a cycle is a file a reader must
//! survive; [`read`] skips an action reached again from itself and bounds the total, while an
//! array that names one action twice performs it twice (ADR 2814).

use std::collections::BTreeSet;
use std::sync::Arc;

use pdf_syntax::walk::WALK_ENTRIES;
use pdf_syntax::{Allowance, Dictionary, Document, Name, Object, ObjectId, Site};

use crate::article::Bead;
use crate::destination::Destination;
use crate::displayed_text::DISPLAYED_TEXT_BYTES;

/// Most actions one activation may perform.
///
/// §12.6.2 NOTE 1 recommends that a processor "provide some mechanism for the user to
/// interrupt and manually terminate a sequence of actions", which presumes sequences long
/// enough to want interrupting. This program has no such mechanism, so it has a bound
/// instead: a chain longer than this is a file built to make a reader work, not a document
/// asking for something.
const MAX_ACTIONS: usize = 256;

/// How many Table 205 target dictionaries are followed from one embedded go-to action.
///
/// §12.6.4.4's NOTE asks for exactly this: "\[i]t is an error for a target dictionary to have an
/// infinite cycle (for example, one where a target dictionary refers to itself). Interactive PDF
/// processors need to attempt to detect such cases and refuse to execute the action if one is
/// found." A path this long describes a document nested deeper than any real collection.
const MAX_TARGET_DEPTH: usize = 32;

/// What one action does, as far as this program can do it.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// §12.6.4.2: display a destination in this document.
    GoTo(Destination),
    /// §12.6.4.13: set the state of one or more optional content groups.
    SetOcgState(SetOcgState),
    /// §12.6.4.11: hide or show annotations by setting or clearing their Hidden flags.
    Hide(Hide),
    /// §12.6.4.12: one of Table 215's four named page commands.
    Named(Named),
    /// §12.6.4.8: a URI to resolve, already resolved as far as the document states it.
    Uri(Uri),
    /// §12.6.4.7: jump to a bead on one of §12.4.3's article threads.
    Thread(ThreadJump),
    /// §12.7.6.3: reset form fields to the values the document says they start at.
    ResetForm(ResetForm),
    /// §12.7.6.4: import form data from the file Table 243 names.
    ImportData(ImportData),
    /// §12.7.6.2: submit the form's names and values to the URL Table 239 names.
    ///
    /// Read whole here; what the submission *is* — which fields, in which format, to which
    /// URL by which method — is [`crate::submission::compose`]'s, and transmitting it is a
    /// host's (ADR 1062).
    SubmitForm(SubmitForm),
    /// §12.6.4.4: go to a destination in a document embedded in this one.
    GoToE(EmbeddedGoTo),
    /// §12.6.4.3: go to a destination in another file, which Table 203's `/F` names.
    ///
    /// Read whole here and opened nowhere: `CLAUDE.md` principle 3 gives this crate no
    /// filesystem, so what this carries is what the *document* wrote, for whoever owns one to
    /// resolve or to refuse (ADR 1227).
    GoToR(RemoteGoTo),
    /// §12.6.4.6: open the document Table 207's `/F` names.
    ///
    /// Table 207 makes `/F` "\[t]he application that shall be launched or the document that shall
    /// be opened or printed", and which of the two it is cannot be told from a file
    /// specification's name. So the file is named here as [`Self::GoToR`]'s is, for whoever owns
    /// a filesystem to resolve or refuse under the same four levels, and what came back decides:
    /// a PDF is opened, a program is started never, and any other file is a document the host may
    /// hand to this machine's own handler at the reader's level (ADRs 1368, 1358, 2171).
    /// [`RemoteGoTo::act`] is [`RemoteAct::Launch`] and it names no destination.
    Launch(RemoteGoTo),
    /// §12.6.4.5: show the page a document part begins at.
    GoToDp(DocumentPartJump),
    /// §12.6.4.15: show the page as it stands, using this transition.
    ///
    /// Table 219's `/Trans` is Table 164's dictionary — the same one a page's own `/Trans` holds
    /// — so this carries [`crate::navigation::Transition`] and nothing of its own. What differs
    /// is *when*: a page's transition plays when the page is turned to, and this one plays in
    /// the middle of a `/Next` chain, which is the whole of what §12.6.4.15 adds.
    Trans(crate::navigation::Transition),
    /// §12.6.4.14: play, stop, pause or resume a rendition — read, and judged by
    /// [`crate::media::judge`] where it asks for one to be played.
    ///
    /// The playing is `CLAUDE.md`'s clause 13 exclusion and this program does none of it; what the
    /// amended entry admits is §13.2.2's viability reported and the clip handed to the host, and a
    /// rendition action is where §13.2.1 says playing begins, so it is where both happen (ADR 1960).
    Rendition(Rendition),
    /// §12.6.4.10: play, stop, pause or resume the movie of a movie annotation — read, and its
    /// movie's file handed over by [`crate::media::movie`] where the action asks for it to be
    /// played (ADR 2382).
    Movie(MovieAction),
    /// §12.6.4.9: play a sound object — read, and its file handed over by
    /// [`crate::media::sound`] (ADR 2382).
    Sound(SoundAction),
    /// An action type this program recognises and does not perform, named.
    ///
    /// A `&'static str` rather than the file's own bytes: the name is one of Table 201's
    /// twenty, matched here, so it is this program's vocabulary and not the document's. An
    /// `/S` that is *not* one of the twenty is not an action at all and produces no entry.
    Refused(&'static str),
}

/// §12.6.4.14's rendition action, Table 218, as far as this program acts on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Rendition {
    /// What Table 218's `/OP` asks for, or why nothing is asked.
    pub operation: RenditionOperation,
    /// Table 218's `/AN`: the screen annotation the rendition plays in.
    pub annotation: Option<ObjectId>,
    /// Table 218's `/R`, unresolved: [`crate::media::judge`] walks it.
    pub rendition: Object,
    /// Whether Table 218's `/JS` is present. Where it is, `/OP` is the fallback for a processor
    /// that cannot run scripts, and the script is handed to the runner a host supplies wherever
    /// there is one (ADR 2988).
    pub script: bool,
}

/// Table 218's `/OP`, the five values and what is left when there is none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenditionOperation {
    /// `0`: play the rendition `/R` names, associating it with `/AN`; one already associated with
    /// the annotation is stopped first.
    Play,
    /// `4`: the same, except where a rendition is already associated with the annotation — then
    /// "resume the rendition if it is paused; otherwise, do nothing". Which of the two happens is
    /// decided by whoever holds the association, the player (ADR 3433).
    PlayOrResume,
    /// `1`: stop what plays in association with `/AN`, and remove the association. "If no
    /// rendition is being played, there is no effect."
    Stop,
    /// `2`: pause. Where a pause "may not make sense or the player may not support it", §12.6.4.14
    /// says "the user should be notified of the failure to perform the operation".
    Pause,
    /// `3`: resume, with `2`'s notification.
    Resume,
    /// No `/OP` this program can perform: a `/JS` alone, which the script runner is handed at the
    /// same trigger, or an unrecognised value with no `/JS`, which makes "the action … invalid".
    None,
}

/// §12.6.4.14's action, read.
///
/// > Either the JS entry or the OP entry shall be present. If both are present, OP is considered a
/// > fallback that shall be executed if the interactive PDF processor is unable to execute
/// > ECMAScripts.
///
/// Table 218's `/JS` is "an ECMAScript script that shall be executed when the action is
/// triggered", so the view state hands it to the runner at the same trigger as a §12.6.4.17
/// action's (`crate::view`'s script sites), and `/OP` is performed only where no runner is
/// supplied, which is when this processor cannot run scripts (ADR 2988). A `/JS` alone is
/// [`RenditionOperation::None`], said by whoever performs it where nothing runs it.
fn rendition(document: &Document, dict: &Dictionary) -> Action {
    let operation = match document.integer_key(dict, "OP") {
        Some(0) => RenditionOperation::Play,
        Some(4) => RenditionOperation::PlayOrResume,
        Some(1) => RenditionOperation::Stop,
        Some(2) => RenditionOperation::Pause,
        Some(3) => RenditionOperation::Resume,
        _ => RenditionOperation::None,
    };
    Action::Rendition(Rendition {
        operation,
        annotation: dict.get("AN").and_then(Object::as_reference),
        // not a repair: an absent /R is carried as null, no value is substituted.
        rendition: dict.get("R").cloned().unwrap_or(Object::Null),
        script: dict.get("JS").is_some(),
    })
}

/// §12.6.4.10's movie action, Table 213, as far as this program acts on it.
#[derive(Debug, Clone, PartialEq)]
pub struct MovieAction {
    /// Table 213's `/Operation`.
    pub operation: MovieOperation,
    /// The movie annotation, as Table 213's `/Annotation` or `/T` names it.
    pub target: MovieTarget,
    /// The action dictionary itself, whose Table 307 entries the clause makes the stronger
    /// statement: "Any information specified in the movie action dictionary overrides these
    /// values."
    pub overrides: Dictionary,
}

/// Which movie annotation a movie action names.
#[derive(Debug, Clone, PartialEq)]
pub enum MovieTarget {
    /// Table 213's `/Annotation`, "\[a]n indirect reference to a movie annotation".
    Annotation(ObjectId),
    /// Table 213's `/T`, the Table 189 title of a movie annotation.
    Title(String),
    /// What Table 213 forbids or cannot name, in the sentence a person is told: "The dictionary
    /// shall include either an Annotation or a T entry but not both."
    Invalid(&'static str),
}

/// Table 213's `/Operation`, its four names and what is left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MovieOperation {
    /// `Play`, and the default.
    Play,
    /// `Stop`: "Stop playing the movie."
    Stop,
    /// `Pause`: "Pause a playing movie."
    Pause,
    /// `Resume`: "Resume a paused movie."
    Resume,
    /// A name the table does not define, kept to be said.
    Unrecognised(String),
}

/// §12.6.4.9's sound action, Table 212, as far as this program acts on it.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundAction {
    /// Table 212's `/Sound`, unresolved: [`crate::media::sound`] reads it.
    pub sound: Object,
    /// Which of Table 212's `/Volume`, `/Synchronous`, `/Repeat` and `/Mix` the action states —
    /// each a parameter of playing the sound, which a player handed only the file is told nothing
    /// of, so each is said.
    pub stated: Vec<&'static str>,
    /// The same entries read into §13.2.5's play parameters, for a window that plays the sound
    /// itself and so is told them ([`crate::media::Playing::of_sound_action`], ADR 3341).
    pub playing: crate::media::Playing,
    /// What could not be read of them as Table 212 states them, each a sentence.
    pub misread: Vec<String>,
}

/// §12.6.4.10's action, read.
fn movie(document: &Document, dict: &Dictionary) -> Action {
    let operation = match document.get_key(dict, "Operation").as_name() {
        None => MovieOperation::Play,
        Some(name) => match name.as_bytes() {
            b"Play" => MovieOperation::Play,
            b"Stop" => MovieOperation::Stop,
            b"Pause" => MovieOperation::Pause,
            b"Resume" => MovieOperation::Resume,
            other => MovieOperation::Unrecognised(String::from_utf8_lossy(other).into_owned()),
        },
    };
    let title = match document.get_key(dict, "T") {
        Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
        _ => None,
    };
    let target = match (dict.get("Annotation"), title) {
        (Some(_), Some(_)) => MovieTarget::Invalid(
            "Movie: Table 213 allows an /Annotation or a /T and not both, and this action states \
             both",
        ),
        (Some(Object::Reference(id)), None) => MovieTarget::Annotation(*id),
        (Some(_), None) => MovieTarget::Invalid(
            "Movie: Table 213's /Annotation is not an indirect reference to an annotation",
        ),
        (None, Some(title)) => MovieTarget::Title(title),
        (None, None) => MovieTarget::Invalid(
            "Movie: Table 213 names the movie by /Annotation or /T, and this action states neither",
        ),
    };
    Action::Movie(MovieAction {
        operation,
        target,
        overrides: dict.clone(),
    })
}

/// §12.6.4.9's action, read.
fn sound(document: &Document, dict: &Dictionary) -> Action {
    let (playing, misread) = crate::media::Playing::of_sound_action(document, dict);
    Action::Sound(SoundAction {
        playing,
        misread,
        // not a repair: an absent /Sound is carried as null, no value is substituted.
        sound: dict.get("Sound").cloned().unwrap_or(Object::Null),
        stated: ["Volume", "Synchronous", "Repeat", "Mix"]
            .into_iter()
            .filter(|key| !matches!(document.get_key(dict, key), Object::Null))
            .collect(),
    })
}

impl Rendition {
    /// §12.6.4.14's precondition, checked:
    ///
    /// > Before a rendition action is executed, the interactive PDF processor shall make sure that
    /// > the P entry of the screen annotation dictionary references a valid page object and that the
    /// > annotation is present in the page object's Annots array
    ///
    /// `None` where it holds; the sentence saying which half failed otherwise.
    #[must_use]
    pub fn unplaced(&self, document: &Document) -> Option<&'static str> {
        let Some(annotation) = self.annotation else {
            return Some(
                "Rendition: Table 218's /AN names no screen annotation by reference, so §12.6.4.14's \
                 operation has no annotation to play in or to act on",
            );
        };
        let dict = document.value_of(annotation);
        let Some(dict) = dict.as_dict() else {
            return Some("Rendition: Table 218's /AN is not an annotation dictionary");
        };
        let page = document.get_key(dict, "P");
        let Some(page) = page.as_dict().filter(|page| {
            document
                .get_key(page, "Type")
                .as_name()
                .is_some_and(|name| name.as_bytes() == b"Page")
        }) else {
            return Some(
                "Rendition: the screen annotation's /P is not a page object, which §12.6.4.14 \
                 requires before the action is executed",
            );
        };
        let listed = crate::annotation::page_annots(document, page)
            .as_array()
            .is_some_and(|items| {
                items
                    .iter()
                    .any(|item| item.as_reference() == Some(annotation))
            });
        (!listed).then_some(
            "Rendition: the screen annotation is not in its page's /Annots, which §12.6.4.14 \
             requires before the action is executed",
        )
    }
}

/// §12.6.4.13's set-OCG-state action. Table 217.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetOcgState {
    /// The changes, in the order `/State` states them, already paired with their groups.
    ///
    /// §12.6.4.13 Table 217:
    ///
    /// > The array elements shall be processed from left to right; each name shall be applied
    /// > to the subsequent groups until the next name is encountered
    ///
    /// A group "may appear more than once in the State array; its state shall be set each
    /// time it is encountered", so this is a list and not a map — EXAMPLE 2 turns on a group
    /// that `[/OFF 1 0 R /Toggle 1 0 R]` names twice.
    pub changes: Vec<(ObjectId, Change)>,
    /// Table 217's `/PreserveRB`, **default `true`**.
    ///
    /// When set, a group turned on takes every other member of its `/RBGroups` radio-button
    /// collection off with it (§8.11.4.5, Table 99). The default being `true` is the shape
    /// this file's own habits warn about: a parameter whose default is the behaviour nobody
    /// implemented is a gap on every document that writes the action.
    pub preserve_radio_buttons: bool,
}

/// One of Table 217's three state names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// `ON` — "sets the state of subsequent groups to ON".
    On,
    /// `OFF` — "sets the state of subsequent groups to OFF".
    Off,
    /// `Toggle` — "reverses the state of subsequent groups".
    Toggle,
}

/// §12.6.4.11's hide action. Table 214.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hide {
    /// What to hide or show: Table 214's `/T`, in all three of its forms.
    pub targets: Vec<HideTarget>,
    /// Table 214's `/H`, **default `true`**: hide (`true`) or show (`false`).
    pub hide: bool,
}

/// One thing a hide action names. Table 214's `/T`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HideTarget {
    /// "An indirect reference to an annotation dictionary".
    Annotation(ObjectId),
    /// "A text string giving the fully qualified field name of an interactive form field
    /// whose associated widget annotation or annotations are to be affected".
    ///
    /// Held as the name rather than resolved to annotations, because resolving it means
    /// walking `/AcroForm /Fields` and §12.7.4.2's naming rules, which is
    /// [`crate::view::ViewState`]'s job when the action is performed and not this module's.
    Field(String),
}

/// §12.6.4.12's named action: one of Table 215's four page commands.
///
/// The table is short and its four entries are the whole of it — "Go to the next page of the
/// document", the previous, the first and the last — which is why this is an enum of four and
/// not a string. §12.6.4.12 says a processor "shall support" them and that further names may
/// be added, and its NOTE says a document using a non-standard name "is not portable".
///
/// A name outside the four produces no action at all rather than a [`Action::Refused`],
/// because the clause states that case itself: if a processor "does not recognise the name,
/// it shall take no action". Doing nothing is conformance here, not a silence — the corpus's
/// one example is a `/Print`, which is a viewer command and not a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named {
    /// `NextPage`.
    NextPage,
    /// `PrevPage`.
    PrevPage,
    /// `FirstPage`.
    FirstPage,
    /// `LastPage`.
    LastPage,
}

impl Named {
    /// One of Table 215's four names, or `None` for a name this processor does not recognise.
    fn read(name: &Name) -> Option<Self> {
        match name.as_bytes() {
            b"NextPage" => Some(Self::NextPage),
            b"PrevPage" => Some(Self::PrevPage),
            b"FirstPage" => Some(Self::FirstPage),
            b"LastPage" => Some(Self::LastPage),
            _ => None,
        }
    }

    /// The page this command reaches from `current`, in a document of `pages` pages.
    ///
    /// Clamped at both ends: Table 215 names four movements and no document has a page before
    /// its first or after its last, so the next page of the last page is the last page. `None`
    /// for an empty document, which has no page to reach.
    #[must_use]
    pub fn page_from(self, current: usize, pages: usize) -> Option<usize> {
        let last = pages.checked_sub(1)?;
        Some(match self {
            Self::NextPage => current.saturating_add(1).min(last),
            Self::PrevPage => current.saturating_sub(1).min(last),
            Self::FirstPage => 0,
            Self::LastPage => last,
        })
    }
}

/// §12.7.6.3's reset-form action. Table 241.
///
/// The clause states exactly what resetting *is*, and it is a document's own statement rather
/// than an empty value:
///
/// > an interactive PDF processor shall reset selected interactive form fields to their default
/// > values; that is, it shall set the value of the V entry in the field dictionary to that of
/// > the DV entry … If no default value is defined for a field, its V entry shall be removed.
///
/// So this is performable *as a display change*: a field's appearance is built from its value
/// (§12.7.4.3, ADR 0032), and a reset changes which entry that value comes from. Nothing is
/// written to the file — [`crate::view::ViewState`] holds the set of widgets that have been
/// reset, exactly as it holds the annotations a hide action touched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetForm {
    /// Table 241's `/Fields`, in whichever of its two forms each element takes, and `None`
    /// where the entry is absent.
    ///
    /// Absent and empty are two answers, and the table makes the first decisive: "\[i]f this
    /// entry is omitted, the Include/Exclude flag shall be ignored; all fields in the document's
    /// interactive form are reset." An empty array is an include list naming nothing, which
    /// resets nothing, or an exclude list sparing nothing, which resets everything (ADR 2965).
    pub fields: Option<Vec<ResetTarget>>,
    /// Table 242's bit 1: whether `/Fields` says which to reset or which to *spare*.
    ///
    /// §12.7.6.3's Table 242 gives it both readings: clear, and the array "specifies which
    /// fields to reset"; set, and it "indicates which fields to exclude from resetting".
    pub exclude: bool,
}

/// One entry of Table 241's `/Fields`.
///
/// The table permits both spellings in one array — "\[e]lements of both kinds may be mixed in the
/// same array" — which is why this is an enum rather than two entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResetTarget {
    /// "\[A]n indirect reference to a field dictionary".
    Field(ObjectId),
    /// "\[A] text string representing the fully qualified name of a field" (PDF 1.3).
    Name(String),
}

impl ResetTarget {
    /// The field dictionary, where the entry is a reference to one.
    pub(crate) fn field(&self) -> Option<ObjectId> {
        match self {
            Self::Field(id) => Some(*id),
            Self::Name(_) => None,
        }
    }

    /// The fully qualified name, where the entry is one.
    pub(crate) fn name(&self) -> Option<&str> {
        match self {
            Self::Field(_) => None,
            Self::Name(name) => Some(name),
        }
    }
}

/// §12.7.6.2's submit-form action. Tables 239 and 240.
///
/// > Upon invocation of a submit-form action, an interactive PDF processor shall transmit the
/// > names and values of selected interactive form fields to a specified uniform resource
/// > locator (URL).
///
/// This is the action as the file states it. The *names and values* are a function of the
/// document and of what a person has entered since it opened, so they are composed where that
/// state lives — [`crate::submission::compose`] over a [`crate::view::ViewState`] — and the
/// transmission is the one part no crate under principle 3's sandbox performs: the composed
/// request crosses to the host, which is the only party with a network (ADR 1062).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubmitForm {
    /// Table 239's `/F`, "\[a] URL file specification (see 7.11.5, \"URL specifications\")
    /// giving the uniform resource locator (URL) of the script at the Web server that will
    /// process the submission".
    ///
    /// §7.11.5's form is a dictionary stating `/FS /URL`, and that is what is read first. A
    /// plain string is read as the URL it spells, **as a recovery**: Table 239 types the entry
    /// as a URL and nothing else, so a string there has no other reading, and the alternative
    /// is declining a submission a producer plainly stated.
    pub url: String,
    /// Table 239's `/Fields`, in whichever of its two forms each element takes.
    ///
    /// The same two spellings as Table 241's, word for word — "\[e]ach element of the array
    /// shall be either an indirect reference to a field dictionary or (PDF 1.3) a text string
    /// representing the fully qualified name of a field. Elements of both kinds may be mixed
    /// in the same array" — so it is [`ResetTarget`] here too. `None` means the entry was
    /// absent: "\[i]f this entry is omitted, the Include/Exclude flag shall be ignored, and all
    /// fields in the document's interactive form shall be submitted except those whose
    /// `NoExport` flag … is set". An empty array is a list, and selects by the flag as any list
    /// does (ADR 2965).
    pub fields: Option<Vec<ResetTarget>>,
    /// Table 239's `/Flags`, "\[a] set of flags specifying various characteristics of the
    /// action". Default value 0.
    pub flags: SubmitFlags,
    /// Table 239's `/CharSet` (PDF 2.0), as the file spells it: "utf-8, utf-16, Shift-JIS,
    /// `BigFive`, GBK, or UHC".
    pub charset: Option<String>,
}

/// Table 240's flag word, bit by bit.
///
/// "Bit positions within the flag word shall be numbered starting with 1 (low-order)", so
/// Table 240's bit *n* is the value `1 << (n - 1)`. Each accessor is one row of the table,
/// named as the table names it, and the sentence each row states is quoted where the flag is
/// applied — [`crate::submission`] — rather than here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SubmitFlags(pub u32);

impl SubmitFlags {
    /// Bit 1, `Include/Exclude`: set, and `/Fields` "tells which fields to exclude".
    #[must_use]
    pub const fn exclude(self) -> bool {
        self.0 & 1 != 0
    }
    /// Bit 2, `IncludeNoValueFields`.
    #[must_use]
    pub const fn include_no_value_fields(self) -> bool {
        self.0 & (1 << 1) != 0
    }
    /// Bit 3, `ExportFormat`: set, HTML Form format; clear, FDF.
    #[must_use]
    pub const fn export_format(self) -> bool {
        self.0 & (1 << 2) != 0
    }
    /// Bit 4, `GetMethod`: set, an HTTP GET request; clear, POST.
    #[must_use]
    pub const fn get_method(self) -> bool {
        self.0 & (1 << 3) != 0
    }
    /// Bit 5, `SubmitCoordinates`.
    #[must_use]
    pub const fn submit_coordinates(self) -> bool {
        self.0 & (1 << 4) != 0
    }
    /// Bit 6, `XFDF`.
    #[must_use]
    pub const fn xfdf(self) -> bool {
        self.0 & (1 << 5) != 0
    }
    /// Bit 7, `IncludeAppendSaves`.
    #[must_use]
    pub const fn include_append_saves(self) -> bool {
        self.0 & (1 << 6) != 0
    }
    /// Bit 8, `IncludeAnnotations`.
    #[must_use]
    pub const fn include_annotations(self) -> bool {
        self.0 & (1 << 7) != 0
    }
    /// Bit 9, `SubmitPDF`.
    #[must_use]
    pub const fn submit_pdf(self) -> bool {
        self.0 & (1 << 8) != 0
    }
    /// Bit 10, `CanonicalFormat`.
    #[must_use]
    pub const fn canonical_format(self) -> bool {
        self.0 & (1 << 9) != 0
    }
    /// Bit 11, `ExclNonUserAnnots`.
    #[must_use]
    pub const fn exclude_non_user_annotations(self) -> bool {
        self.0 & (1 << 10) != 0
    }
    /// Bit 12, `ExclFKey`.
    #[must_use]
    pub const fn exclude_f_key(self) -> bool {
        self.0 & (1 << 11) != 0
    }
    /// Bit 14, `EmbedForm`.
    #[must_use]
    pub const fn embed_form(self) -> bool {
        self.0 & (1 << 13) != 0
    }
}

/// §12.7.6.4's import-data action. Table 243.
///
/// The clause is one sentence:
///
/// > Upon invocation of an import-data action, a PDF processor shall import data … from Forms
/// > Data Format (FDF), XFDF (XMLbased Forms Data Format according to ISO 19444-1) or any other
/// > data format that it supports into the document's interactive form from a specified file.
///
/// This action is read here and performed nowhere, for §12.6.4.8's URI's reason (ADR 0070): the
/// two things it needs are a file this *crate* has no filesystem to open and a decision about
/// *which* files a document may name, and both belong to a caller rather than to a renderer.
/// **The first half used to say "this program" and that had stopped being true** (ADR 0416):
/// all three hosts write a file when a person clicks an embedded one, and `viewer-host` carries
/// §12.7.6.4's own file policy for two of them — so what is missing is a host's *decision*
/// rather than a machine's filesystem, which is a smaller and nameable thing.
/// What this crate can do is everything else — [`crate::forms_data::FormsData::read`] reads the
/// file's bytes once somebody has them, and [`crate::view::ViewState::import`] applies it.
///
/// "\[O]r any other data format that it supports" is what makes [`Self::format`] worth stating
/// rather than guessing: this program supports the two the table names and no third.
/// [`crate::forms_data`] reads §12.7.8's FDF and [`crate::xfdf`] reads ISO 19444-1's XFDF, which
/// is the same data in XML — so the extension says which reader the bytes go to, and the reader
/// says whether they were that format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportData {
    /// Table 243's `/F`, "\[t]he FDF, XFDF or any other data format file from which to import the
    /// data", as the file names it.
    ///
    /// §7.11.3 makes a file specification "either a string or a dictionary", and both are read
    /// into this — `/UF` first for the dictionary form, which Table 43 makes the Unicode one. It
    /// is a name for a caller to resolve, never a path this crate opens.
    pub file: String,
    /// Which format the name says it is, from nothing more than the file name's extension.
    ///
    /// §12.7.8.1 is where the extension comes from — "\[o]n the Microsoft Windows and UNIX
    /// platforms, FDF files shall have the extension .fdf" — and it is a *hint*: the clause
    /// states no way for the action itself to say which format its file is in, so a caller that
    /// opens the file learns the truth from [`crate::forms_data::FormsData::read`], which
    /// answers [`crate::forms_data::FormsDataError::NotFormsData`] for anything that is not one.
    pub format: DataFormat,
}

/// What an import-data action's file name suggests it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataFormat {
    /// `.fdf` — §12.7.8's Forms Data Format, which [`crate::forms_data`] reads.
    Fdf,
    /// `.xfdf` — ISO 19444-1's XML spelling of the same data, which [`crate::xfdf`] reads.
    Xfdf,
    /// Anything else, which §12.7.6.4's "any other data format that it supports" permits and
    /// this program supports none of.
    Other,
}

/// §12.6.4.4's embedded go-to action. Tables 204 and 205.
///
/// The clause's own vocabulary is worth carrying, because every entry is defined in it:
///
/// > The source is the document containing the embedded go-to action. … The target is the
/// > document in which the destination lives. … The T entry in the action dictionary is a target
/// > dictionary that locates the target in relation to the source, in much the same way that a
/// > relative path describes the physical relationship between two files in a file system.
///
/// **This is the one action of Table 201's twenty that names another document and needs no
/// filesystem to reach it.** A `GoToR` names a file on a disk; a `GoToE` names a file that is
/// *inside the one already open* — §7.11.4's embedded file streams, which this tree reads
/// (ADR 0076) — so the whole of the path is bytes this program already holds.
///
/// The destination is deliberately unresolved. §12.3.2's `/D` here is a destination "in the
/// target", and a named one is looked up in the *target's* `/Dests`, so resolving it against the
/// source would answer about the wrong document. [`EmbeddedGoTo::target_in`] opens the target and
/// the caller reads the destination there.
#[derive(Debug, Clone, PartialEq)]
pub struct EmbeddedGoTo {
    /// Table 204's `/D`, "\[t]he destination in the target to jump to", as the file states it.
    pub destination: Object,
    /// Table 204's `/T`, flattened into the steps it nests.
    ///
    /// Empty where `/F` is present and `/T` is not, which the table permits: "\[o]ptional if F is
    /// present; otherwise required". An empty path with no `/F` is an action naming no target.
    pub path: Vec<TargetStep>,
    /// Table 204's `/F`, "\[t]he root document of the target relative to the root document of the
    /// source", where the action names one.
    ///
    /// `None` is the table's own default — "\[i]f this entry is absent, the source and target
    /// share the same root document" — and is the case this crate can finish on its own, because
    /// every other root is a file this process has no filesystem to reach. Where the action names
    /// one, the *name* crosses to whoever opened the document and the bytes come back:
    /// [`EmbeddedGoTo::target_from_root`] is where the suspended walk resumes.
    pub root: Option<TargetRoot>,
    /// Table 204's `/NewWindow`.
    ///
    /// The table makes it a *should* and states the fallback: "\[i]f this entry is absent, the
    /// interactive PDF processor should act according to its preference." This program has one
    /// window, so its preference is to replace — and it says so rather than pretending.
    pub new_window: Option<bool>,
}

/// §12.6.4.3's remote go-to action. Table 203.
///
/// > A remote go-to action is similar to an ordinary go-to action but jumps to a destination in
/// > another PDF file instead of the current file.
///
/// **Named rather than opened, which is the whole of this crate's half.** Table 203 makes `/F`
/// "\[t]he file in which the destination shall be located" and §7.11 makes a file specification a
/// name in the document's own words; `CLAUDE.md` principle 3 gives this process no filesystem,
/// so the name crosses to whoever opened the document and the bytes come back — the same
/// division [`EmbeddedGoTo::root`] takes one clause along, and the same one §12.7.6.4's
/// import-data action takes. Which files a document may name is a host's decision and not a
/// rendering one. ADR 1227.
///
/// The destination is deliberately unresolved, for [`EmbeddedGoTo`]'s reason and one more that
/// is this clause's own: §12.3.2.2 states that in a remote go-to "the page parameter specifies an
/// integer page number within the remote document instead of a page object in the current
/// document", so an explicit destination read here would name an object of the wrong file.
/// [`Self::page_in`] is where it is read, in the document it is about.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteGoTo {
    /// Table 203's `/F`: "\[t]he file in which the destination shall be located."
    ///
    /// Required by the table, so an action without one is not one: [`crate::action`]'s reader
    /// answers `None` rather than producing an action naming no file.
    pub file: TargetRoot,
    /// Table 203's `/D`, "\[t]he destination to jump to", as the file states it.
    pub destination: Object,
    /// Table 203's `/SD`'s first element, where the action states one.
    ///
    /// §12.6.4.3, Table 203:
    ///
    /// > The first element in the array shall be a byte string representing a structure element
    /// > ID in the remote document, instead of an indirect reference to a structure element
    /// > dictionary.
    ///
    /// The element is found in the *remote* document through §14.7.2's `/IDTree`, which is why
    /// the identifier is carried as bytes rather than read here. The table's precedence —
    /// "\[i]f present, the structure destination should take precedence over destination in the
    /// D entry" — is applied by [`Self::page_in`], and it is a `should`, so an identifier that
    /// document does not hold falls back to `/D`.
    pub structure_destination: Option<Vec<u8>>,
    /// The rest of Table 203's `/SD` array: Table 149's view of the page the element identifies.
    ///
    /// §12.3.2.3: "using that page, the structure destination shall behave identically to a
    /// destination" — so the array after its identifier is the same name and parameters an
    /// explicit destination states after its page. `None` where `/SD` states no view Table 149
    /// lists.
    pub structure_view: Option<crate::destination::View>,
    /// Table 203's `/NewWindow`.
    ///
    /// §12.6.4.3, Table 203:
    ///
    /// > A flag specifying whether to open the destination document in a new window. If this
    /// > flag is false , the destination document replaces the current document in the same
    /// > window. If this entry is absent, the interactive PDF processor should behave in
    /// > accordance with its preference.
    ///
    /// Not one `shall` in the three sentences, and the one with force is the `false` case. This
    /// program's preference is one document in one view, which is what [`EmbeddedGoTo::new_window`]
    /// already says about Table 204's identical entry — so the destination document replaces the
    /// current one, and a request for a new window is said out loud rather than passed over.
    ///
    /// Table 207's `/NewWindow` is the same three sentences with a fourth — it "shall be ignored if
    /// the file designated by the F entry is not a PDF document" — which holds by construction:
    /// a file that is not one is never opened, so nothing reads the entry for it.
    pub new_window: Option<bool>,
    /// Which table named the file: Table 203's go-to, or Table 207's launch.
    pub act: RemoteAct,
}

/// Which of the two actions that open a second PDF by its file specification this is.
///
/// Both ask for one file under the same four levels and open it the same way; they differ in what
/// the file may turn out to be and in where the document opens. Table 203's `/F` is "\[t]he file in
/// which the destination shall be located", so it is a PDF and `/D` names the page. Table 207's is
/// "\[t]he application that shall be launched or the document that shall be opened or printed", so
/// it is a PDF only if its bytes say so, and it names no page (ADR 1358).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteAct {
    /// §12.6.4.3's remote go-to.
    GoTo,
    /// §12.6.4.6's launch, whose `/F` names a document to be opened.
    Launch,
}

impl RemoteAct {
    /// Table 201's name for the action, which is the word a person can look up.
    #[must_use]
    pub const fn action_name(self) -> &'static str {
        match self {
            Self::GoTo => "GoToR",
            Self::Launch => "Launch",
        }
    }
}

impl RemoteGoTo {
    /// The zero-based index of the page this action names in the document it names, with Table
    /// 149's view of it as the same entry states it.
    ///
    /// Table 203's `/SD` first, because the table says so — "\[i]f present, the structure
    /// destination should take precedence over destination in the D entry" — and `/D` behind it,
    /// which is where a `should` leaves a reader when the identifier names nothing: §14.7.2's
    /// `/IDTree` is optional and an untagged remote document holds none. An element the
    /// identifier does name decides, content or none: §12.3.2.3 — "\[i]n the case where no page
    /// content is identified, then the page reference shall be assumed to be the first page in
    /// the document" — which is the local reading's answer too. The page and the view always
    /// come from the same entry, so a jump never shows `/D`'s view on `/SD`'s page.
    ///
    /// `/D`'s explicit form is read as §12.3.2.2 states it for this action: "\[t]he first page
    /// shall be numbered 0", which is [`crate::destination::Destination::page_index_in_target`].
    /// A named destination is looked up in the remote document's own tables, for the same reason.
    ///
    /// `None` where neither names a page there, which is a document pointing into a file that
    /// does not hold what it said; the caller says so rather than guessing.
    #[must_use]
    pub fn page_in(
        &self,
        target: &Document,
        pages: &crate::page::Pages<'_>,
    ) -> Option<(usize, Option<crate::destination::View>)> {
        if let Some(id) = &self.structure_destination
            && let Some(tree) = crate::structure::Tree::of(target)
            && let Some(element) = tree.element_by_id(target, id)
        {
            // not a repair: §12.3.2.3, "[i]n the case where no page content is identified, then
            // the page reference shall be assumed to be the first page in the document".
            let page =
                crate::destination::structure_element_page(target, &element, pages).unwrap_or(0);
            return Some((page, self.structure_view));
        }
        let destination = Destination::read(target, &self.destination)?;
        let page = destination.page_index_in_target(target, pages)?;
        Some((page, Some(destination.view)))
    }
}

/// A file a document names, in whichever of the two forms §7.11 gives a file specification.
///
/// Table 204's `/F` and Table 203's `/F` alike: the two entries name a file the same way and
/// raise the same question of the same party, so they are read by one function and carried by
/// one type (ADR 1227).
///
/// **Never a path on this machine.** §7.11.1's specification "shall be" — §7.11.2.1 — a name in
/// the document's own words, and [`crate::file_spec`] opens nothing; what this carries is what
/// the *document* wrote, for whoever owns a filesystem to resolve or to refuse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetRoot {
    /// §7.11.2's path form, as the document wrote it.
    File(String),
    /// §7.11.5's URL form: "the value of the F entry in that dictionary is not a file
    /// specification string, but a uniform resource locator (URL) of the form defined in
    /// Internet RFC 3986".
    ///
    /// Resolved against Table 211's `/Base` where the catalog states one, by RFC 3986 section 5's
    /// reference transformation — the same [`crate::uri::resolve`] §12.6.4.8's action uses. What
    /// makes that base an action's *and* a specification's is Errata Collection 3's Issue #256,
    /// `/State` `Review` `Completed`, which says the remaining text of §12.6.4.8 about `/Base`
    /// and the URI dictionary applies to all relative URIs in a PDF document rather than only to
    /// URI actions as the clause currently implies. §12.6.4.8's ledger row carries the erratum's
    /// own words; they are not this standard's text, so they are not a blockquote here.
    Url {
        /// The URL, resolved where a base existed and as the document stated it where none did.
        url: String,
        /// Whether it is still a relative reference, so that §12.6.4.8's other sentence — a
        /// partial reference "shall be interpreted relative to the location of the document
        /// itself" — is still owed by whoever knows that location.
        relative: bool,
    },
    /// A relative URL §7.11.2.2 does not allow, kept unresolved and named.
    ///
    /// > In addition, such URL-based relative file specifications shall be limited to paths as
    /// > defined in Internet RFC 3986 . The scheme, network location/login, fragment identifier,
    /// > query information, and parameter sections shall not be allowed.
    ///
    /// Resolving one would be the hazard that sentence is against: a relative reference carrying
    /// an authority resolves against a *different host* from the document's. So it is reported
    /// rather than resolved, and no file is asked for on its account.
    ForbiddenUrl(String),
}

impl TargetRoot {
    /// What the document called the root document, in whichever form it wrote it.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::File(name) | Self::Url { url: name, .. } | Self::ForbiddenUrl(name) => name,
        }
    }
}

/// One element of Table 205's path from the source to the target.
///
/// §12.6.4.4, Table 205:
///
/// > R … Specifies the relationship between the current document and the target (which may be an
/// > intermediate target). Valid values are P (the target is the parent of the current document)
/// > and C (the target is a child of the current document).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetStep {
    /// `/R /P`: "the target is the parent of the current document".
    Parent,
    /// `/R /C` with `/N`: a child "located in the `EmbeddedFiles` name tree", by its key there,
    /// kept as the file spells it: §7.9.6 compares a key as bytes (ADR 9204).
    NamedChild(Vec<u8>),
    /// `/R /C` with `/P` and `/A`: a child "associated with a file attachment annotation".
    AttachedChild {
        /// Table 205's `/P`, which page the attachment annotation is on.
        page: AttachmentPage,
        /// Table 205's `/A`, which annotation on that page it is.
        annotation: AttachmentIndex,
    },
}

/// Table 205's `/P`, in both the forms the table gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttachmentPage {
    /// "\[I]t specifies the page number (zero-based) in the current document".
    Index(usize),
    /// "\[I]t specifies a named destination in the current document that provides the page
    /// number of the file attachment annotation."
    Named(String),
}

/// Table 205's `/A`, in both the forms the table gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttachmentIndex {
    /// "\[T]he index (zero-based) of the annotation in the Annots array".
    Index(usize),
    /// "\[T]he value of NM in the annotation dictionary".
    Name(String),
}

/// Why an embedded go-to action's target could not be opened.
///
/// Each is a *different* thing a caller may want to say, and none of them is this program
/// failing at something it implements: two are the file naming something it does not contain,
/// one is a file on a disk, and one is the bound §12.6.4.4's own NOTE asks for.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TargetError {
    /// Table 204's `/F` names a root document other than this one's.
    ///
    /// What [`EmbeddedGoTo::target_in`] answers, because that function walks from the *source*
    /// and this action does not start there. A caller with a host to ask resumes at
    /// [`EmbeddedGoTo::target_from_root`] instead of meeting this.
    #[error("the target is in {0}, which this reader has no filesystem to open")]
    AnotherRoot(String),
    /// §7.11.2.2 does not allow the relative URL Table 204's `/F` states.
    #[error(
        "§7.11.2.2 limits a relative URL file specification to a path, and {0} states a scheme, \
         an authority, a query, a fragment or a parameter section"
    )]
    ForbiddenUrl(String),
    /// Table 204's `/F` is a partial URL and nothing here knows where the document itself is.
    #[error("{0} is a partial URL, and where the document itself is is not this reader's to know")]
    RelativeRoot(String),
    /// A `/R /P` step from a document with no parent in this file.
    #[error("§12.6.4.4's path leaves the document this reader opened, which has no parent here")]
    NoParent,
    /// The current document embeds no such file.
    #[error("this document embeds no file called {0}")]
    NoSuchChild(String),
    /// The step names a page or an annotation the current document does not have.
    #[error("§12.6.4.4's path names an attachment this document does not have")]
    NoSuchAttachment,
    /// The embedded bytes are not a PDF this reader can open.
    #[error("the embedded file could not be opened as a PDF: {0}")]
    Unopenable(String),
    /// The action states no path at all.
    #[error("§12.6.4.4's action states neither /F nor /T, so it names no target")]
    NoPath,
}

impl EmbeddedGoTo {
    /// Walks Table 205's path from the source document, and answers the target with its ancestry.
    ///
    /// `lineage` is the source and the documents it was reached through, **root first and the
    /// source last**: an embedded file's parent is the file it was taken out of, so a document
    /// this program opened out of another one knows its parent only because whoever opened it
    /// kept it. The answer has the same shape — the target last, its parents before it — and its
    /// last element may be one of `lineage`'s own, which is a walk that ended where it began or
    /// at one of the source's ancestors (Table 205's `/R /P`, "the target is the parent of the
    /// current document"). [`Arc::ptr_eq`] tells which.
    ///
    /// The path is walked one step at a time and the *current document* is what each step is
    /// relative to, which is the clause's own model: "\[a]s the hierarchy is navigated, each
    /// intermediate target shall be referred to as the current document. Initially, the source
    /// is the current document." A `/R /P` from the root this reader opened is
    /// [`TargetError::NoParent`]; §12.6.4.4's EXAMPLE — `/R /P` then `/R /C` — is performable from
    /// any document opened out of another (ADR 2964).
    ///
    /// # Errors
    ///
    /// Every one of [`TargetError`]'s cases, each naming what the file asked for;
    /// [`TargetError::NoParent`] also where `lineage` is empty.
    pub fn target_in(&self, lineage: &[Arc<Document>]) -> Result<Vec<Arc<Document>>, TargetError> {
        if let Some(root) = &self.root {
            return Err(TargetError::AnotherRoot(root.name().to_owned()));
        }
        if self.path.is_empty() {
            return Err(TargetError::NoPath);
        }
        self.walk(lineage.to_vec())
    }

    /// Resumes the walk against the root document Table 204's `/F` named, once it has arrived.
    ///
    /// **The half of this clause that is a question about the machine rather than about the
    /// file.** `/F` is "\[t]he root document of the target relative to the root document of the
    /// source", so it is a file on somebody's disk; the process that reads a PDF has none
    /// (`CLAUDE.md` principle 3), and the name crosses to whoever opened the document — the same
    /// shape §12.7.6.4's import-data already has. What comes back is parsed here, which is where
    /// every other document this program opens is parsed, and this function is the resumption.
    ///
    /// **Nothing about the walk changes across the pause**, and that is the whole reason it is
    /// this function rather than a second reading: `MAX_TARGET_DEPTH` bounded the path when
    /// the action was *read*, so the list is already finite; and the bounds the target's
    /// children are decoded under are the ones `root` was opened with, which the caller takes
    /// from the document a person opened.
    ///
    /// An empty path is Table 204's own case rather than an error here — "\[o]ptional if F is
    /// present; otherwise required", and the clause's EXAMPLE object 5 is exactly it, a "\[l]ink
    /// from an embedded file to a normal file" with an `/F` and no `/T`. The root that arrived
    /// *is* the target. The answer is [`Self::target_in`]'s: the target last, its parents before
    /// it, the root first.
    ///
    /// # Errors
    ///
    /// The path's own cases from [`TargetError`]; never [`TargetError::AnotherRoot`], which is
    /// about not having got here.
    pub fn target_from_root(&self, root: Document) -> Result<Vec<Arc<Document>>, TargetError> {
        self.walk(vec![Arc::new(root)])
    }

    /// Table 205's path, walked from the last document of `lineage`.
    fn walk(&self, mut lineage: Vec<Arc<Document>>) -> Result<Vec<Arc<Document>>, TargetError> {
        // The current document is the last of `lineage`, which makes a `Parent` step a pop and
        // makes the cycle §12.6.4.4's NOTE warns about impossible: the path is a finite list
        // read once, and each step opens at most one document. A pop never empties the list:
        // the root this reader opened has no parent.
        for step in &self.path {
            let Some(current) = lineage.last().map(Arc::clone) else {
                return Err(TargetError::NoParent);
            };
            match step {
                TargetStep::Parent => {
                    if lineage.len() < 2 {
                        return Err(TargetError::NoParent);
                    }
                    lineage.pop();
                }
                // Table 205's `/N` is "\[t]he name of the file in the `EmbeddedFiles` name tree",
                // so the tree is asked for that key and nothing else is: a file of the same
                // display name elsewhere is not the child the action names (ADR 4033).
                TargetStep::NamedChild(name) => {
                    let attachment = crate::attachment::named(&current, name)
                        .ok_or_else(|| TargetError::NoSuchChild(pdf_syntax::text_string(name)))?;
                    lineage.push(Arc::new(open_embedded(&current, &attachment)?));
                }
                TargetStep::AttachedChild { page, annotation } => {
                    let attachment = attached_file(&current, page, annotation)
                        .ok_or(TargetError::NoSuchAttachment)?;
                    lineage.push(Arc::new(open_embedded(&current, &attachment)?));
                }
            }
        }
        if lineage.is_empty() {
            return Err(TargetError::NoParent);
        }
        Ok(lineage)
    }
}

/// Decodes an embedded file stream and opens it as a document.
///
/// The limits are the parent's, so a document nested three deep is held to the same bounds as
/// the one a person opened — which is the whole of what stops a file that embeds itself from
/// being a decompression bomb with extra steps.
fn open_embedded(
    current: &Document,
    attachment: &crate::attachment::Attachment,
) -> Result<Document, TargetError> {
    let data = current
        .decoded_stream_data(&attachment.stream)
        .ok_or_else(|| TargetError::Unopenable("the stream did not decode".to_owned()))?;
    Document::open_with_limits(data.to_vec(), current.limits())
        .map_err(|error| TargetError::Unopenable(error.to_string()))
}

/// Table 205's `/P` and `/A`: the file attachment annotation a child is associated with.
fn attached_file(
    document: &Document,
    page: &AttachmentPage,
    annotation: &AttachmentIndex,
) -> Option<crate::attachment::Attachment> {
    let pages = crate::page::Pages::new(document);
    let index = match page {
        AttachmentPage::Index(index) => *index,
        // "[I]t specifies a named destination in the current document that provides the page
        // number of the file attachment annotation" — so the string is looked up as a
        // destination and only its *page* is used, which is all Table 205 asks of it.
        AttachmentPage::Named(name) => {
            Destination::read(document, &Object::String(name.clone().into_bytes().into()))?
                .page_index(document, &pages)?
        }
    };
    let page = pages.get(index)?;
    let annots = crate::annotation::page_annots(document, &page.dict);
    let annots = annots.as_array()?;
    let found =
        match annotation {
            AttachmentIndex::Index(at) => document.resolve(annots.get(*at)?),
            AttachmentIndex::Name(name) => annots
                .iter()
                .map(|entry| document.resolve(entry))
                .find(|entry| {
                    entry.as_dict().is_some_and(|dict| {
                        document
                            .get_key(dict, "NM")
                            .as_string()
                            .is_some_and(|stated| pdf_syntax::text_string(stated) == *name)
                    })
                })?,
        };
    let dict = found.as_dict()?;
    // §12.5.6.15's `/FS` is the file specification the annotation refers to, and
    // `attachment::of_annotation` is the one reader of it — the same entry a click on the
    // paperclip extracts (ADR 0295). What this caller needs is only the stream; the name and the
    // description come with it and cost nothing.
    crate::attachment::of_annotation(document, dict)
}

/// What a `GoToE` says of a `/T` step whose `/R` is absent or neither of Table 205's two values.
const UNREADABLE_STEP: &str = "GoToE: a /T step states no /R, or one other than Table 205's P and \
                               C, so the document the action names cannot be found";

/// Tables 204 and 205, read into [`EmbeddedGoTo`].
///
/// `None` where `/D` is absent, which the table makes required: an action naming no destination
/// has stated nothing to jump to, whatever path it gives.
fn embedded_go_to(document: &Document, dict: &Dictionary) -> Option<Action> {
    let destination = dict.get("D").cloned()?;
    if destination.is_null() {
        return None;
    }
    // Every way a chain can fail to be read to its end is a refusal, never a shorter path: a
    // shortened path lands in an intermediate document and resolves `/D` there, which is a
    // different document from the one the action names. Table 205 makes `/R` "(Required)" with
    // the values `P` and `C`, so a step with no `/R` or another value states no step at all, and
    // a chain still going at `MAX_TARGET_DEPTH` is one this reader will not walk to its end.
    let mut path = Vec::new();
    let mut target = document.get_key(dict, "T").as_dict().cloned();
    while let Some(step) = target {
        if path.len() >= MAX_TARGET_DEPTH {
            return Some(Action::Refused(
                "GoToE: the /T chain runs past the 32 steps this reader walks, so the document it \
                 names is not reached and no intermediate one is shown in its place",
            ));
        }
        let relationship = document.get_key(&step, "R");
        let Some(relationship) = relationship.as_name() else {
            return Some(Action::Refused(UNREADABLE_STEP));
        };
        match relationship.as_bytes() {
            b"P" => path.push(TargetStep::Parent),
            b"C" => match child_step(document, &step) {
                Some(child) => path.push(child),
                // A `/R /C` naming neither a name nor a page-and-annotation pair states no
                // child.
                None => {
                    return Some(Action::Refused(
                        "GoToE: a /T step with /R /C names no child — neither /N nor /P and /A — \
                         so the document the action names cannot be found",
                    ));
                }
            },
            _ => return Some(Action::Refused(UNREADABLE_STEP)),
        }
        target = document.get_key(&step, "T").as_dict().cloned();
    }
    Some(Action::GoToE(EmbeddedGoTo {
        destination,
        path,
        root: target_root(document, dict),
        new_window: match document.get_key(dict, "NewWindow") {
            Object::Boolean(value) => Some(value),
            _ => None,
        },
    }))
}

/// Table 203, read into [`RemoteGoTo`].
///
/// `None` where `/F` or `/D` is absent, which the table makes both of: an action naming no file
/// has stated nowhere to go, and one naming no destination has stated nothing to go to. Either
/// way what is there is a dictionary rather than an action.
fn remote_go_to(document: &Document, dict: &Dictionary) -> Option<Action> {
    let file = target_root(document, dict)?;
    let destination = dict.get("D").cloned()?;
    if destination.is_null() {
        return None;
    }
    // Table 203's `/SD`: an identifier, then Table 149's name and parameters (§12.3.2.3).
    let structure = document.get_key(dict, "SD");
    let structure = structure.as_array();
    Some(Action::GoToR(RemoteGoTo {
        file,
        destination,
        structure_destination: structure.and_then(|array| {
            array
                .first()
                .and_then(|first| document.resolve(first).as_string().map(<[u8]>::to_vec))
        }),
        structure_view: structure.and_then(|array| {
            let name = document.resolve(array.get(1)?);
            // not a repair: the tail of the array after the view name; a short array has an empty
            //   tail, not a value the file states.
            let rest = array.get(2..).unwrap_or_default();
            crate::destination::View::read(document, name.as_name()?.as_bytes(), rest)
        }),
        new_window: match document.get_key(dict, "NewWindow") {
            Object::Boolean(value) => Some(value),
            _ => None,
        },
        act: RemoteAct::GoTo,
    }))
}

/// Table 205's `/R /C`, in whichever of its two forms the step states.
fn child_step(document: &Document, step: &Dictionary) -> Option<TargetStep> {
    if let Some(name) = document.get_key(step, "N").as_string() {
        return Some(TargetStep::NamedChild(name.to_vec()));
    }
    let page = match document.read_as_integer(document.get_key(step, "P"), Site::WholeFile) {
        Object::Integer(index) => AttachmentPage::Index(index_or_logged(document, index)?),
        Object::String(bytes) => AttachmentPage::Named(pdf_syntax::text_string(&bytes)),
        _ => return None,
    };
    let annotation = match document.read_as_integer(document.get_key(step, "A"), Site::WholeFile) {
        Object::Integer(index) => AttachmentIndex::Index(index_or_logged(document, index)?),
        Object::String(bytes) => AttachmentIndex::Name(pdf_syntax::text_string(&bytes)),
        _ => return None,
    };
    Some(TargetStep::AttachedChild { page, annotation })
}

/// Table 204's `/F`, in whichever of §7.11's two forms the action wrote it.
///
/// **The second caller of [`crate::uri::resolve`], and Errata Collection 3 is why there is one.**
/// §12.6.4.8's Table 211 states the base a partial reference is resolved against, and Issue #256
/// — `/State` `Review`, `Completed` — says that text "applies to all relative URIs in a PDF
/// document and is not limited to only URI actions as is currently implied". A `/GoToE` naming
/// its root document by §7.11.5's URL is one of those relative URIs, and until this function it
/// was the site the ledger recorded as having no caller: nothing in this program reached a URL,
/// so a resolved one named nothing. It names something now — the file a host is asked for.
///
/// §7.11.2.2's restriction is checked before the resolution rather than after, because the thing
/// it forbids is only dangerous once something resolves it.
fn target_root(document: &Document, dict: &Dictionary) -> Option<TargetRoot> {
    let spec = crate::file_spec::FileSpec::parse(document, &document.get_key(dict, "F"))?;
    let Some(url) = spec.url() else {
        return spec.display_name().map(TargetRoot::File);
    };
    if crate::uri::is_absolute(&url) {
        return Some(TargetRoot::Url {
            url,
            relative: false,
        });
    }
    if !crate::file_spec::FileSpec::is_valid_relative_url(&url) {
        return Some(TargetRoot::ForbiddenUrl(url));
    }
    Some(match base_uri(document) {
        Some(base) => {
            let resolved = crate::uri::resolve(&base, &url);
            let relative = !crate::uri::is_absolute(&resolved);
            TargetRoot::Url {
                url: resolved,
                relative,
            }
        }
        None => TargetRoot::Url {
            url,
            relative: true,
        },
    })
}

/// §7.11's file specification under `key`, named rather than opened.
///
/// One line, because [`crate::file_spec`] is where §7.11.1's two forms and Table 43's rule that
/// `/UF` outranks `/F` are read. This used to be three separate readers of the same two keys in
/// two files, each decoding `/F` as a text string — see that module for why the distinction
/// between a text string and a byte string is not cosmetic.
fn file_specification(document: &Document, dict: &Dictionary, key: &str) -> Option<String> {
    crate::file_spec::FileSpec::parse(document, &document.get_key(dict, key))?.display_name()
}

/// §12.6.4.5's go-to-document-part action. Table 206.
///
/// > A GoToDp action changes the view to the Start page of a specified DPart
///
/// One entry, and it decides which page is shown — which is why §14.12's `inapplicable` rows do
/// not settle this one. The dictionary is kept as its *reference* rather than resolved, because
/// resolving it here would need the page tree that turns its `/Start` into a number, and that is
/// [`DocumentPartJump::page_in`]'s caller's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentPartJump {
    /// Table 206's `/Dp`, "\[t]he indirect reference to a `DPart` dictionary to go to".
    pub part: ObjectId,
}

impl DocumentPartJump {
    /// The zero-based index of the page this action shows, or `None`.
    ///
    /// `None` where `/Dp` does not resolve to a dictionary, where no leaf under it names a
    /// `/Start`, or where the page it names is not in the page tree — three different broken
    /// files and one answer, because a viewer that cannot find the page has nowhere to go.
    #[must_use]
    pub fn page_in(self, document: &Document, pages: &crate::Pages<'_>) -> Option<usize> {
        let part = document.value_of(self.part);
        let part = part.as_dict()?;
        let page = crate::document_part::first_page(document, part)?;
        pages.index_of(page)
    }
}

/// §12.6.4.7's thread action. Table 209.
///
/// The clause is one sentence — a thread action "jumps to a specified bead on an article
/// thread … in either the current document or a different one" — and the interesting half is
/// Table 209's three spellings of *which* thread, which are the reason this is two enums
/// rather than two references. Resolving them needs the document's articles, so
/// [`ThreadJump::bead_in`] takes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadJump {
    /// Table 209's `/F`, "\[t]he file containing the thread", where the action names one.
    ///
    /// §12.6.4.7, Table 209:
    ///
    /// > If this entry is absent, the thread is in the current file.
    ///
    /// So the entry's presence is the whole test, and what its presence means is a second
    /// document — §12.6.4.3's act reached through a different table, and a question for whoever
    /// opened the document rather than for this crate (ADRs 1227, 1239).
    pub file: Option<TargetRoot>,
    /// Table 209's `/D`, "\[t]he destination thread", in whichever form the file states it.
    pub thread: ThreadTarget,
    /// Table 209's `/B`, "\[t]he bead in the destination thread", where the file names one.
    ///
    /// Absent means the thread's first bead: the entry is optional, and a thread action with
    /// no bead can only mean the place a thread starts.
    pub bead: Option<BeadTarget>,
}

/// Which thread a [`ThreadJump`] names. Table 209's `/D`, all three forms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThreadTarget {
    /// "An indirect reference to a thread dictionary … the thread shall be in the current file."
    Object(ObjectId),
    /// "The index of the thread within the Threads array … The first thread in the array has
    /// index 0."
    Index(usize),
    /// "The title of the thread as specified in its thread information dictionary."
    ///
    /// The clause states the tie-break itself: "\[i]f two or more threads have the same title,
    /// the one appearing first in the document catalog's Threads array shall be used."
    Title(String),
}

/// Which bead a [`ThreadJump`] names. Table 209's `/B`, both forms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeadTarget {
    /// "An indirect reference to a bead dictionary."
    Object(ObjectId),
    /// "The index of the bead within its thread. The first bead in a thread has index 0."
    Index(usize),
}

impl ThreadJump {
    /// The bead this action jumps to, resolved against a document's articles.
    ///
    /// `None` where the document states no such thread or no such bead — which is a file
    /// naming something it does not contain, and is why this is an `Option` rather than a
    /// page. A caller with a bead turns to [`crate::article::Bead::page_index`].
    #[must_use]
    pub fn bead_in<'a>(&self, articles: &'a crate::article::Articles) -> Option<&'a Bead> {
        let thread = match &self.thread {
            ThreadTarget::Object(id) => articles.threads.iter().find(|thread| thread.id == *id)?,
            ThreadTarget::Index(index) => articles.at(*index)?,
            // "[T]he one appearing first" is `find`'s own answer, since `threads` is in the
            // `/Threads` array's order.
            ThreadTarget::Title(title) => articles
                .threads
                .iter()
                .find(|thread| thread.title.as_deref() == Some(title.as_str()))?,
        };
        match &self.bead {
            None => thread.beads.first(),
            Some(BeadTarget::Index(index)) => thread.beads.get(*index),
            Some(BeadTarget::Object(id)) => thread.beads.iter().find(|bead| bead.id == *id),
        }
    }
}

/// §12.6.4.8's URI action. Table 210.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uri {
    /// The URI to resolve: Table 210's `/URI`, against Table 211's `/Base` where one exists.
    ///
    /// Resolution is RFC 3986 section 5's, which §12.6.4.8 defers to by naming that RFC as
    /// where a URI is described. Where the document states no `/Base` and the reference is a partial
    /// one, this is the document's own string unchanged and [`Self::relative`] says so.
    pub uri: String,
    /// Whether the URI is still a relative reference, and so incomplete.
    ///
    /// §12.6.4.8: with no base URI, partial URIs "shall be interpreted relative to the
    /// location of the document itself" — which is a fact about where the file was opened
    /// from and not about the file, so this crate cannot finish the job. The caller opened
    /// the document and can: `viewer_host::policy::resolve_uri` is where the three windows of
    /// this tree do, against the `file` URL of the path each of them opened (ADR 1079).
    pub relative: bool,
    /// Table 210's `/IsMap`, **default `false`**.
    ///
    /// True asks for the cursor's position to be appended, which [`Self::at_position`] does.
    /// The clause bounds where it applies: the entry "applies only to actions triggered by
    /// the user's clicking an annotation; it shall be ignored for actions associated with
    /// outline items or with a document's `OpenAction` entry", so a caller that is not
    /// following a click never asks.
    pub is_map: bool,
}

impl Uri {
    /// §12.6.4.8's `/IsMap` coordinates, appended as the clause's EXAMPLE 1 states them.
    ///
    /// `point` is the cursor in *user* space — the clause has the caller transform it from
    /// device space first — and `rect` is the annotation's `/Rect` as
    /// `[llx, lly, urx, ury]`. The offset is from the rectangle's **upper-left** corner, so
    /// the y term counts downwards from `ury` while the x term counts rightwards from `llx`,
    /// and the pair is rounded to integers before it is appended after a `?` and separated by
    /// a comma. EXAMPLE 2 is the shape: `http://www.iso.org/intro?100,200`.
    ///
    /// Answers [`Self::uri`] unchanged when `/IsMap` is false, so a caller may call it for
    /// every click without asking whether the entry is set.
    #[must_use]
    pub fn at_position(&self, point: (f32, f32), rect: [f32; 4]) -> String {
        if !self.is_map {
            return self.uri.clone();
        }
        let (x, y) = point;
        let [llx, _, _, ury] = rect;
        let across = (x - llx).round();
        let down = (ury - y).round();
        // A NaN coordinate names no position, and appending one would send a reader to a URI
        // the document did not state.
        if !across.is_finite() || !down.is_finite() {
            return self.uri.clone();
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "rounded and finite, and a page is bounded by §14.11.2's 14 400 units"
        )]
        let (across, down) = (across as i64, down as i64);
        // RFC 3986 section 3.4 ends a query at the "#" that opens the fragment, and what follows
        // that sign never reaches the server the position is meant for (ADR 10536).
        // not a repair: a URI with no fragment is all before it.
        let (before, fragment) = self
            .uri
            .split_at(self.uri.find('#').unwrap_or(self.uri.len()));
        format!("{before}?{across},{down}{fragment}")
    }
}

/// §12.6.3's trigger events for an annotation. Table 197.
///
/// The clause's own vocabulary: an additional-actions dictionary "extends the set of events
/// that can trigger the execution of an action", and each entry names one event. The four
/// pointer events say what a mouse is — "a generic pointing device" with a selection button,
/// a location and a notion of focus — which is the same NOTE §12.5.5 makes about the
/// appearances the same four events change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trigger {
    /// `/E`: the cursor enters the annotation's active area.
    Enter,
    /// `/X`: the cursor exits it.
    Exit,
    /// `/D`: a button is pressed inside it.
    Down,
    /// `/U`: a button is released inside it.
    ///
    /// The one entry with a precedence rule, and [`for_annotation`] applies it.
    Up,
    /// `/Fo`: the annotation receives the input focus. Widgets only.
    Focus,
    /// `/Bl`: it loses the input focus. Widgets only.
    Blur,
    /// `/PO`: the page containing it is opened.
    PageOpen,
    /// `/PC`: that page is closed.
    PageClose,
    /// `/PV`: that page becomes visible.
    PageVisible,
    /// `/PI`: that page is no longer visible.
    PageInvisible,
}

impl Trigger {
    /// Table 197's key for this event.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Enter => "E",
            Self::Exit => "X",
            Self::Down => "D",
            Self::Up => "U",
            Self::Focus => "Fo",
            Self::Blur => "Bl",
            Self::PageOpen => "PO",
            Self::PageClose => "PC",
            Self::PageVisible => "PV",
            Self::PageInvisible => "PI",
        }
    }
}

/// §12.6.3's trigger events for a page object. Table 198.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PageTrigger {
    /// `/O`: the page is opened.
    Open,
    /// `/C`: the page is closed.
    Close,
}

/// What an annotation performs for one of Table 197's events, in execution order.
///
/// Empty for an annotation with no `/AA`, which is every annotation in 942 of the 974 corpus
/// documents.
///
/// # `/U` is the entry with a rule
///
/// §12.6.3's Table 197, of the mouse-up event:
///
/// > For backward compatibility, the A entry in an annotation dictionary, if present, takes
/// > precedence over this entry
///
/// So an annotation that states both performs its `/A` — which is what `crate::link` already
/// follows on a click — and its `/AA /U` is not reached. That is a *rule about two entries*
/// rather than a preference, and it is the reason this function takes the annotation rather
/// than its `/AA`.
#[must_use]
pub fn for_annotation(document: &Document, annotation: &Dictionary, event: Trigger) -> Vec<Action> {
    if event == Trigger::Up {
        let stated = document.get_key(annotation, "A");
        if !matches!(stated, Object::Null) {
            return read(document, &stated);
        }
    }
    let additional = document.get_key(annotation, "AA");
    let Some(additional) = additional.as_dict() else {
        return Vec::new();
    };
    read(
        document,
        // not a repair: an absent additional-actions key is carried as null, no value is
        //   substituted.
        additional.get(event.key()).unwrap_or(&Object::Null),
    )
}

/// What a page performs for one of Table 198's two events, in execution order.
///
/// `/AA` on a page object is **not** one of §7.7.3.4's inheritable entries, so this reads the
/// page's own dictionary and does not walk `/Parent`.
#[must_use]
pub fn for_page(document: &Document, page: &Dictionary, event: PageTrigger) -> Vec<Action> {
    let additional = document.get_key(page, "AA");
    let Some(additional) = additional.as_dict() else {
        return Vec::new();
    };
    let key = match event {
        PageTrigger::Open => "O",
        PageTrigger::Close => "C",
    };
    // not a repair: an absent additional-actions key is carried as null, no value is substituted.
    read(document, additional.get(key).unwrap_or(&Object::Null))
}

/// Reads the action an `/A` entry names, and everything its `/Next` chain performs after it.
///
/// The returned list is in execution order: an action, then its `/Next` subtree, then the
/// next sibling — which is what §12.6.2 NOTE 1 describes as "\[a]ctions within each Next array
/// are executed in order, each followed in turn by any actions specified in its Next entry,
/// and so on recursively".
///
/// Empty for anything that is not an action dictionary, which includes the common case of an
/// annotation with no `/A` at all.
#[must_use]
pub fn read(document: &Document, entry: &Object) -> Vec<Action> {
    let mut walk = Walk::new();
    walk.push(document, entry);
    walk.out
}

/// [`read`] for many entries that share what one reading may cost.
///
/// Ten thousand links may name one chain of actions, each with a string of a mebibyte. One reading
/// of it is bounded and ten thousand are not, so a caller that reads every link of a page before
/// anybody has clicked one reads them all under one allowance (ADR 10606).
#[derive(Debug)]
pub struct Sharing {
    walk: Walk,
    /// Occurrences the readings before visited, against [`MOST_SHARED_VISITS`].
    visits: usize,
}

/// Most action dictionaries the readings of one [`Sharing`] visit together: four for each link of
/// a page that states thirty-two thousand, the most a corpus document has.
const MOST_SHARED_VISITS: usize = 1 << 17;

impl Default for Sharing {
    fn default() -> Self {
        Self {
            walk: Walk::new(),
            visits: 0,
        }
    }
}

impl Sharing {
    /// The actions `entry` names, as [`read`] answers them; `None` where the allowance ended before
    /// they were read, and for every entry after that.
    pub(crate) fn read(&mut self, document: &Document, entry: &Object) -> Option<Vec<Action>> {
        if self.ended() {
            return None;
        }
        self.walk.visits = 0;
        self.walk.path.clear();
        self.walk.push(document, entry);
        self.visits = self.visits.saturating_add(self.walk.visits);
        let actions = std::mem::take(&mut self.walk.out);
        (!self.ended()).then_some(actions)
    }

    /// Whether the allowance has ended.
    #[must_use]
    pub const fn ended(&self) -> bool {
        self.walk.cut || self.visits > MOST_SHARED_VISITS
    }
}

/// Most action dictionaries one [`read`] visits, counting each occurrence.
///
/// [`MAX_ACTIONS`] bounds what is performed; this bounds what is *looked at*, which is not the
/// same number: an array that names one object twice, nested, doubles the occurrences at every
/// level, and dictionaries that are no action this program performs add visits without adding
/// actions.
const MAX_VISITS: usize = 4 * MAX_ACTIONS;

/// One flattening of a `/Next` tree.
#[derive(Debug)]
struct Walk {
    /// The actions to perform, in order.
    out: Vec<Action>,
    /// The object identity of every action dictionary between the root and the one being
    /// visited — the actions an occurrence could be referring back to.
    path: BTreeSet<ObjectId>,
    /// Occurrences visited so far, against [`MAX_VISITS`].
    visits: usize,
    /// The array entries the actions read, over the whole flattening (review 2497's D07,
    /// ADR 6118).
    ///
    /// [`MAX_ACTIONS`] and [`MAX_VISITS`] count actions, and one array of a million references
    /// named by every action of a chain is read once per action: the unit an attacker repeats is
    /// the walk, so the walk holds the allowance, and each action's array is charged its length
    /// before it is read ([`stated_entries`]).
    entries: Allowance,
    /// The stored bytes of the strings the actions decode, over the whole flattening (review
    /// 2497's D07, ADRs 7133, 7166 and 7205).
    ///
    /// [`Self::entries`] counts a `/Fields` or `/T` array's entries and never measures them, and
    /// one text string of a mebibyte named by every action of a chain — a field name, a URI, a
    /// thread's title, a file specification, a step of an embedded go-to's target chain, a remote
    /// go-to's structure identifier — is decoded once per action. The figure is
    /// [`DISPLAYED_TEXT_BYTES`], ADR 4455's bound on the text one host-side read decodes, because
    /// the walk is one such read; each action is charged its strings' stored bytes before it is
    /// read ([`stated_string_bytes`]).
    string_bytes: Allowance,
    /// Whether [`Self::entries`] or [`Self::string_bytes`] refused a charge, which ends the walk
    /// where it is.
    cut: bool,
}

impl Walk {
    /// A walk that has read nothing.
    fn new() -> Self {
        Self {
            out: Vec::new(),
            path: BTreeSet::new(),
            visits: 0,
            entries: Allowance::new(&crate::repair::ACTION_ARRAY_ENTRIES, WALK_ENTRIES),
            string_bytes: Allowance::new(&crate::repair::ACTION_NAME_BYTES, DISPLAYED_TEXT_BYTES),
            cut: false,
        }
    }

    /// Appends one action and its `/Next` subtree.
    ///
    /// **A cycle is an action on its own path, and only that.** Table 196 makes `/Next` "an
    /// array of action dictionaries that shall be performed in order", so an array naming one
    /// object twice states the action twice and both occurrences are performed. What NOTE 1
    /// sets aside is the "self-referential" action, one reachable again from itself through its
    /// own `/Next` — that is the occurrence whose identity is already on `path`, and it is
    /// skipped. A *direct* action dictionary has no identity to record; it also cannot be part
    /// of a cycle, because nothing can refer back to it.
    fn push(&mut self, document: &Document, entry: &Object) {
        if self.cut || self.out.len() >= MAX_ACTIONS || self.visits >= MAX_VISITS {
            return;
        }
        self.visits = self.visits.saturating_add(1);
        let entered = match entry {
            Object::Reference(id) => {
                if !self.path.insert(*id) {
                    return;
                }
                Some(*id)
            }
            _ => None,
        };
        let resolved = document.resolve(entry);
        if let Some(dict) = resolved.as_dict() {
            // The bound is asked before the action is read, so an action whose arrays the
            // allowance cannot carry is not performed in part: changing half the groups a
            // `SetOCGState` names, or resetting half the fields, is no action the file stated.
            let at = entered.map_or(Site::WholeFile, Site::Object);
            // The entries first, so that the array `stated_string_bytes` counts through is one
            // the entries allowance has carried.
            let charged = self
                .entries
                .charge(stated_entries(document, dict), at)
                .and_then(|()| {
                    self.string_bytes
                        .charge(stated_string_bytes(document, dict), at)
                });
            if let Err(cut) = charged {
                document.record_cut(cut);
                self.cut = true;
            } else if let Some(action) = one(document, dict) {
                self.out.push(action);
            }
            if self.cut {
                if let Some(id) = entered {
                    self.path.remove(&id);
                }
                return;
            }

            // "The value is either a single action dictionary or an array of action
            // dictionaries that shall be performed in order."
            // not a repair: an absent /Next is carried as null, no value is substituted.
            let next = dict.get("Next").cloned().unwrap_or(Object::Null);
            match document.resolve(&next) {
                Object::Array(items) => {
                    for item in items.iter() {
                        self.push(document, item);
                    }
                }
                Object::Dictionary(_) => self.push(document, &next),
                _ => {}
            }
        }
        if let Some(id) = entered {
            self.path.remove(&id);
        }
    }
}

/// How many array entries [`one`] will read out of `dict`: the length of the one array each of
/// the three actions that read an array holds — Table 217's `/State`, Table 214's `/T` and the
/// `/Fields` of Tables 239 and 241 — and nothing for the rest, which read no array of the file's
/// length. Asked before [`one`] reads them, so [`Walk::entries`] is the bound on what is built.
fn stated_entries(document: &Document, dict: &Dictionary) -> u64 {
    let key = match document.get_key(dict, "S").as_name().map(Name::as_bytes) {
        Some(b"SetOCGState") => "State",
        Some(b"Hide") => "T",
        Some(b"ResetForm" | b"SubmitForm") => "Fields",
        _ => return 0,
    };
    // not a repair: an entry that is no array is read as no entries by the action's own reader,
    // and a length past `u64` is charged as the most a charge can be, which the allowance refuses.
    document
        .get_key(dict, key)
        .as_array()
        .map_or(0, |items| u64::try_from(items.len()).unwrap_or(u64::MAX))
}

/// The stored bytes of the strings [`one`] will decode out of `dict`, by the action `/S` names.
///
/// - Table 214's `/T` ([`hide`]) and the `/Fields` of Tables 239 and 241 ([`field_targets`]): the
///   direct text strings, which those readers decode as field names. A reference in either is an
///   identity they keep without decoding, so it is charged nothing.
/// - Table 210's `/URI` ([`uri`]), which is read through a reference.
/// - Table 209's `/D` when it is a thread's title ([`thread`]); a reference there is the thread
///   itself, kept undecoded.
/// - The `/F` file specification of `GoToR`, `GoToE`, `Launch`, `Thread`, `ImportData` and
///   `SubmitForm`, each read by [`crate::file_spec::FileSpec::parse`], charged
///   [`crate::file_spec::FileSpec::stated_bytes`].
/// - Table 205's strings along a `GoToE`'s `/T` chain ([`target_chain_bytes`]), which
///   [`child_step`] decodes into the path the action keeps.
/// - The identifier a `GoToR`'s Table 203 `/SD` opens with, which [`remote_go_to`] copies.
///
/// Nothing for the rest. `Named`'s `/N` is matched against Table 215's four names and no byte of
/// it is copied, so it decodes nothing to charge (ADR 7166). A destination named by a string or
/// a name (§12.3.2.4) is charged nothing for the same reason: a `GoTo` looks the key up in
/// place, and a `GoToR` or `GoToE` keeps the `/D` object the file holds, shared rather than
/// copied, for the target document to resolve (ADR 7205).
fn stated_string_bytes(document: &Document, dict: &Dictionary) -> u64 {
    // not a repair: a length in memory always fits 64 bits; were it not to, the largest charge
    //   refuses it.
    let stored = |item: &Object| match item {
        Object::String(bytes) => u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        _ => 0,
    };
    // not a repair: an absent entry is carried as null, no value is substituted.
    let entry = |key: &str| dict.get(key).cloned().unwrap_or(Object::Null);
    let file = || crate::file_spec::FileSpec::stated_bytes(document, &entry("F"));
    match document.get_key(dict, "S").as_name().map(Name::as_bytes) {
        Some(b"Hide") => field_name_bytes(document, &entry("T"), stored),
        Some(b"ResetForm") => field_name_bytes(document, &entry("Fields"), stored),
        Some(b"SubmitForm") => {
            field_name_bytes(document, &entry("Fields"), stored).saturating_add(file())
        }
        Some(b"URI") => stored(&document.get_key(dict, "URI")),
        Some(b"Thread") => stored(&entry("D")).saturating_add(file()),
        Some(b"GoToE") => target_chain_bytes(document, dict, stored).saturating_add(file()),
        Some(b"GoToR") => {
            let structure = document.get_key(dict, "SD");
            let identifier = structure
                .as_array()
                .and_then(|items| items.first())
                .map_or(0, |first| stored(&document.resolve(first)));
            identifier.saturating_add(file())
        }
        Some(b"Launch" | b"ImportData") => file(),
        _ => 0,
    }
}

/// The stored bytes of the strings [`embedded_go_to`] decodes along a `/T` chain: each `/R /C`
/// step's `/N`, or its `/P` and `/A` where it names no `/N`, as [`child_step`] reads them.
///
/// The chain is followed exactly as far as [`embedded_go_to`] follows it — at most
/// [`MAX_TARGET_DEPTH`] steps, and no further than a step whose `/R` it cannot read — so a chain
/// is charged the steps that are decoded and never the ones that are not. One action can name up
/// to that many strings, which is why the chain is measured rather than its first step.
fn target_chain_bytes(
    document: &Document,
    dict: &Dictionary,
    stored: impl Fn(&Object) -> u64,
) -> u64 {
    let mut sum: u64 = 0;
    let mut target = document.get_key(dict, "T").as_dict().cloned();
    for _ in 0..MAX_TARGET_DEPTH {
        let Some(step) = target else {
            break;
        };
        let relationship = document.get_key(&step, "R");
        match relationship.as_name().map(Name::as_bytes) {
            Some(b"P") => {}
            Some(b"C") => {
                let name = document.get_key(&step, "N");
                let child = if name.as_string().is_some() {
                    stored(&name)
                } else {
                    stored(&document.get_key(&step, "P"))
                        .saturating_add(stored(&document.get_key(&step, "A")))
                };
                sum = sum.saturating_add(child);
            }
            _ => break,
        }
        target = document.get_key(&step, "T").as_dict().cloned();
    }
    sum
}

/// The direct strings of a `/T` or `/Fields` entry, `stated` itself or the entries of the array it
/// resolves to, each measured by `stored`.
fn field_name_bytes(document: &Document, stated: &Object, stored: impl Fn(&Object) -> u64) -> u64 {
    match document.resolve(stated) {
        Object::Array(items) => items
            .iter()
            .fold(0, |sum: u64, item| sum.saturating_add(stored(item))),
        _ => stored(stated),
    }
}

/// Reads one action dictionary, without its `/Next`.
///
/// `None` where `/S` is absent or names nothing in Table 201: §12.6.2 makes `/S` required, so
/// a dictionary without one has not stated an action, and a name outside the table is a type
/// from some future version this reader cannot even name.
fn one(document: &Document, dict: &Dictionary) -> Option<Action> {
    let kind = document.get_key(dict, "S");
    let kind = kind.as_name()?;
    Some(match kind.as_bytes() {
        // Table 202's `/SD` first and `/D` behind it, which is the order the table states:
        // `Destination::of_go_to` carries the sentence and the reason a malformed `/SD` falls
        // back rather than refusing.
        b"GoTo" => Action::GoTo(Destination::of_go_to(document, dict)?),
        b"SetOCGState" => Action::SetOcgState(set_ocg_state(document, dict)),
        b"Hide" => Action::Hide(hide(document, dict)),
        b"Named" => Action::Named(Named::read(document.get_key(dict, "N").as_name()?)?),
        b"URI" => Action::Uri(uri(document, dict)?),
        b"Thread" => thread(document, dict)?,
        b"ResetForm" => Action::ResetForm(reset_form(document, dict)),
        b"ImportData" => import_data(document, dict)?,
        b"SubmitForm" => submit_form(document, dict)?,
        b"GoToE" => embedded_go_to(document, dict)?,
        b"GoToR" => remote_go_to(document, dict)?,
        // Table 219 makes `/Trans` required, so an action without one has stated no transition
        // and is a dictionary rather than an action.
        b"Trans" => Action::Trans(crate::navigation::transition(document, dict)?),
        // Table 206 makes `/Dp` required and an indirect reference, so an action without one
        // names no document part and is a dictionary rather than an action.
        b"GoToDp" => Action::GoToDp(DocumentPartJump {
            part: match dict.get("Dp") {
                Some(Object::Reference(id)) => *id,
                _ => return None,
            },
        }),
        // §12.6.4.6: a named file is opened if it proves to be a PDF, and the refusals are the
        // dictionary's own; `launch` says which is which.
        b"Launch" => launch(document, dict),
        b"Rendition" => rendition(document, dict),
        b"Movie" => movie(document, dict),
        b"Sound" => sound(document, dict),
        other => Action::Refused(refused(other)?),
    })
}

/// Table 241's `/Fields` and Table 242's one flag.
///
/// No `None` case: `/Fields` and `/Flags` are both optional, and an action stating neither is the
/// one the table describes — every field in the document reset.
fn reset_form(document: &Document, dict: &Dictionary) -> ResetForm {
    let fields = field_targets(document, dict);
    ResetForm {
        fields,
        // Table 242 numbers "from 1 (low-order)", so bit 1 is the value 1.
        exclude: document
            .integer_key(dict, "Flags")
            .is_some_and(|flags| flags & 1 != 0),
    }
}

/// Tables 239 and 240, read whole.
///
/// `None` where `/F` is absent or names no URL — the table makes `/F` required, so a submit-form
/// action naming no server has stated nowhere to send anything, which is a dictionary rather than
/// an action. Everything else defaults as the table says it does: `/Fields` absent means every
/// field, `/Flags` "\[d]efault value: 0".
///
/// `/Fields` is read exactly as [`reset_form`] reads Table 241's, and shares its type, because
/// the two tables state the element identically; the comment in that function about a reference
/// naming a *field* rather than a widget holds here word for word.
///
/// **Nothing here walks a parent, and the printed table says two entries are inheritable.** Table
/// 239 marks `/Flags` and `/CharSet` "(Optional; inheritable)"; Errata Collection 3's Issue #122,
/// state Review/Completed, strikes the word from both cells. An action dictionary has no field
/// hierarchy to inherit along in the first place — it is reached from a widget's `/A`, not from a
/// `/Parent` chain — so the erratum is the table catching up with the construct, and reading both
/// entries from this dictionary alone is what the corrected table asks for.
fn submit_form(document: &Document, dict: &Dictionary) -> Option<Action> {
    let spec = crate::file_spec::FileSpec::parse(document, &document.get_key(dict, "F"))?;
    // §7.11.5's dictionary form first; the string form is the recovery `SubmitForm::url`
    // records.
    let url = spec.url().or_else(|| spec.display_name())?;
    let fields = field_targets(document, dict);
    // Table 237 defaults an absent `/Flags` to 0; one that is no 32-bit flag word is read the
    // same way, and logged as `ACTION_ENTRY_UNUSABLE`.
    let stated = document.get_key(dict, "Flags");
    let flags = document
        .integer(&stated, Site::WholeFile)
        .and_then(|flags| u32::try_from(flags).ok());
    if flags.is_none() && !stated.is_null() {
        action_entry_unusable(document);
    }
    let flags = flags.map_or(SubmitFlags::default(), SubmitFlags);
    let charset = match document.get_key(dict, "CharSet") {
        Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
        _ => None,
    };
    Some(Action::SubmitForm(SubmitForm {
        url,
        fields,
        flags,
        charset,
    }))
}

/// The `/Fields` array Tables 239 and 241 both state, in both of its spellings.
///
/// `None` where the entry is absent, which both tables make the every-field case. An entry that is
/// not an array is not the array either table types it as, and is read as absent.
fn field_targets(document: &Document, dict: &Dictionary) -> Option<Vec<ResetTarget>> {
    match document.get_key(dict, "Fields") {
        Object::Array(items) => Some(
            items
                .iter()
                .filter_map(|item| match item {
                    // A reference is the field itself, so it is *not* resolved here: what the array
                    // states is an identity, and turning it into a set of widgets is the performing
                    // half's job (`crate::view::widgets_under`). **The analogy to §12.6.4.11's hide
                    // action stops at the syntax**, and this comment claimed it did not: Table 214's
                    // `/T` names an *annotation*, so there the identity in the file is the thing to
                    // act on, while Table 241 names a *field*, which §12.7.4.1 merges with a widget
                    // only when it has exactly one.
                    //
                    // The one thing it is asked is whether it is a string: §7.3.10 lets either
                    // table's name be an indirect object too, and a string is no field.
                    Object::Reference(id) => Some(match document.value_of(*id) {
                        Object::String(bytes) => ResetTarget::Name(pdf_syntax::text_string(&bytes)),
                        _ => ResetTarget::Field(*id),
                    }),
                    other => match document.resolve(other) {
                        Object::String(bytes) => {
                            Some(ResetTarget::Name(pdf_syntax::text_string(&bytes)))
                        }
                        _ => None,
                    },
                })
                .collect(),
        ),
        _ => None,
    }
}

/// Table 243's `/F`, in both the forms §7.11.3 gives a file specification.
///
/// `None` where the entry is absent or is neither — the table makes `/F` required, so an
/// import-data action naming no file has stated nothing to import, which is a dictionary rather
/// than an action.
fn import_data(document: &Document, dict: &Dictionary) -> Option<Action> {
    // §7.11.1's two forms and Table 43's `/UF`-over-`/F` rule are `file_spec`'s.
    let file = file_specification(document, dict, "F")?;
    let format = data_format(&file);
    Some(Action::ImportData(ImportData { file, format }))
}

/// What the name of a file holding form data says it holds.
///
/// The extension, case-insensitively: §12.7.8.1 states the letters and nothing about their case,
/// and the name is written by whichever platform exported the data.
///
/// **Two clauses ask this and they ask it of different strings**, which is why it is a function
/// rather than four lines inside `import_data`: §12.7.6.4's action names a file specification,
/// and Annex O's `fdf` parameter names a URI — "\[t]he URI shall be either a relative or absolute
/// URI to an FDF or XFDF file" — and the two would otherwise hold two opinions about what an
/// `.xfdf` is. Which of the formats this program *reads* is neither clause's business and is
/// answered where the bytes arrive.
#[must_use]
pub fn data_format(name: &str) -> DataFormat {
    let extension = std::path::Path::new(name)
        .extension()
        .map_or_default(|extension| extension.to_string_lossy().into_owned());
    if extension.eq_ignore_ascii_case("fdf") {
        DataFormat::Fdf
    } else if extension.eq_ignore_ascii_case("xfdf") {
        DataFormat::Xfdf
    } else {
        DataFormat::Other
    }
}

/// Table 209's `/D` and `/B`, with `/F` naming the file the thread is in.
///
/// `None` where `/D` is absent or is none of its three types: the entry is required, and an
/// action naming no thread has stated nothing to jump to. A `/F` is carried rather than refused
/// since ADR 1239 — the bytes are a host's to supply, exactly as Table 203's `/F` is — and the
/// one combination that is refused is the one the *table* contradicts: "\[a]n indirect reference
/// to a thread dictionary … the thread shall be in the current file", and Table 209 says the
/// same of `/B`, so a reference beside a `/F` is a file stating both that the thread is here and
/// that it is elsewhere.
fn thread(document: &Document, dict: &Dictionary) -> Option<Action> {
    let file = match dict.get("F") {
        Some(_) => Some(target_root(document, dict)?),
        None => None,
    };
    let thread = match dict.get("D")? {
        // A reference is the thread itself; `document.get_key` would resolve it away, and the
        // clause names the *object*.
        Object::Reference(id) => ThreadTarget::Object(*id),
        stated => match document.read_as_integer(document.resolve(stated), Site::WholeFile) {
            Object::Integer(index) => ThreadTarget::Index(index_or_logged(document, index)?),
            Object::String(bytes) => ThreadTarget::Title(pdf_syntax::text_string(&bytes)),
            _ => return None,
        },
    };
    let bead = match dict.get("B") {
        Some(Object::Reference(id)) => Some(BeadTarget::Object(*id)),
        Some(stated) => match document.read_as_integer(document.resolve(stated), Site::WholeFile) {
            Object::Integer(index) => Some(BeadTarget::Index(index_or_logged(document, index)?)),
            _ => None,
        },
        None => None,
    };
    if file.is_some()
        && (matches!(thread, ThreadTarget::Object(_))
            || matches!(bead, Some(BeadTarget::Object(_))))
    {
        return Some(Action::Refused(
            "Thread: the action names another file in /F and names its thread or bead by \
             reference, which Table 209 says shall be in the current file",
        ));
    }
    Some(Action::Thread(ThreadJump { file, thread, bead }))
}

/// Table 210's `/URI` and `/IsMap`, with Table 211's `/Base` applied.
///
/// `None` where `/URI` is absent or is not a string: §12.6.4.8 makes the entry required, so a
/// URI action without one has stated nothing to resolve.
///
/// The entry is "encoded in UTF-8", which is what makes this the one place in this tree a PDF
/// string is read as UTF-8 rather than through §7.9.2.2's text-string rules — Table 210 calls
/// it an ASCII string and states the encoding of what those bytes spell, and a `/UTF-16`
/// text string would be a different entry. Bytes that are not UTF-8 are a malformed URI, and
/// [`std::string::String::from_utf8_lossy`] keeps the rest of it rather than dropping the link.
fn uri(document: &Document, dict: &Dictionary) -> Option<Uri> {
    let Object::String(bytes) = document.get_key(dict, "URI") else {
        return None;
    };
    let stated = String::from_utf8_lossy(&bytes).into_owned();
    // not a repair: Table 207 defaults an absent `/IsMap` to false; one of another type is logged
    // by `boolean`.
    let is_map = boolean(document, dict, "IsMap").unwrap_or(false);

    // An absolute reference is its own answer: RFC 3986 section 5.2.2's first branch takes
    // the whole of it from the reference, and the one thing it would still do — removing the dot
    // segments from its path — is normalisation this module deliberately does not apply to a
    // URI a document stated. So the base is not even looked up, which keeps the catalog out
    // of the 216 of the corpus's 217 URI actions that state a scheme.
    if crate::uri::is_absolute(&stated) {
        return Some(Uri {
            uri: stated,
            relative: false,
            is_map,
        });
    }
    let (uri, relative) = match base_uri(document) {
        Some(base) => {
            let resolved = crate::uri::resolve(&base, &stated);
            let relative = !crate::uri::is_absolute(&resolved);
            (resolved, relative)
        }
        None => (stated, true),
    };
    Some(Uri {
        uri,
        relative,
        is_map,
    })
}

/// Table 211's `/Base`, from the catalog's `/URI` dictionary.
///
/// §12.6.4.8: "\[t]o support URI actions, a PDF document's catalog dictionary … may include a
/// URI entry whose value is a URI dictionary", and "\[o]nly one entry shall be defined for
/// such a dictionary". One corpus document of 974 states it.
fn base_uri(document: &Document) -> Option<String> {
    // not a repair: an unreadable catalog declines (None), the answer for a document with no
    //   `/URI`; the catalog's own failure is recorded where the page tree reads it
    //   (CATALOG_UNREADABLE).
    let catalog = document.catalog().ok()?;
    let uri = document.get_key(&catalog, "URI");
    let dict = uri.as_dict()?;
    match document.get_key(dict, "Base") {
        Object::String(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
        _ => None,
    }
}

/// Table 217's `/State` and `/PreserveRB`.
fn set_ocg_state(document: &Document, dict: &Dictionary) -> SetOcgState {
    let mut changes = Vec::new();
    let state = document.get_key(dict, "State");
    if let Some(items) = state.as_array() {
        // "each name shall be applied to the subsequent groups until the next name is
        // encountered" — so a group before any name is governed by nothing and is skipped,
        // which is the only reading of an array that opens with a reference.
        let mut current: Option<Change> = None;
        for item in items {
            match item {
                Object::Name(name) => current = Change::read(name),
                Object::Reference(id) => {
                    if let Some(change) = current {
                        changes.push((*id, change));
                    }
                }
                // A group has to be an indirect object (§8.11.2.2), so a direct dictionary
                // here names nothing this configuration lists and governs nothing.
                _ => {}
            }
        }
    }
    SetOcgState {
        changes,
        // not a repair: Table 217 defaults an absent `/PreserveRB` to true; one of another type
        // is logged by `boolean`.
        preserve_radio_buttons: boolean(document, dict, "PreserveRB").unwrap_or(true),
    }
}

/// Table 214's `/T` and `/H`.
fn hide(document: &Document, dict: &Dictionary) -> Hide {
    // not a repair: an absent /T is carried as null, no value is substituted.
    let stated = dict.get("T").cloned().unwrap_or(Object::Null);
    let mut targets = Vec::new();
    // The entry is read *unresolved* first, because an annotation target is an indirect
    // reference and resolving it throws away the identity that names the annotation. The
    // array form is the one shape that has to be resolved to be recognised at all.
    match &stated {
        Object::Array(items) => {
            for item in items.iter() {
                targets.extend(hide_target(item));
            }
        }
        other => match document.resolve(other) {
            Object::Array(items) => {
                for item in items.iter() {
                    targets.extend(hide_target(item));
                }
            }
            _ => targets.extend(hide_target(other)),
        },
    }
    Hide {
        targets,
        hide: boolean(document, dict, "H").unwrap_or(true),
    }
}

/// §7.3.2's boolean entry `key`, or `None` for anything else — an absent entry, which is how
/// the defaults above are stated, and one of another type, which is read the same way and logged
/// as `ACTION_ENTRY_UNUSABLE`.
fn boolean(document: &Document, dict: &Dictionary, key: &str) -> Option<bool> {
    match document.get_key(dict, key) {
        Object::Boolean(value) => Some(value),
        Object::Null => None,
        _ => {
            action_entry_unusable(document);
            None
        }
    }
}

/// An index Tables 205 and 208 state as an integer, which names nothing when it is negative: the
/// target is dropped, and the drop logged as `ACTION_ENTRY_UNUSABLE`.
fn index_or_logged(document: &Document, index: i64) -> Option<usize> {
    let index = usize::try_from(index).ok();
    if index.is_none() {
        action_entry_unusable(document);
    }
    index
}

/// Logs an action entry this reader read past. An action dictionary is often direct and the
/// reader is handed no object to name, so the repair is placed at the file.
#[cold]
pub(crate) fn action_entry_unusable(document: &Document) {
    document.record_repair(&crate::repair::ACTION_ENTRY_UNUSABLE, Site::WholeFile);
}

/// One element of `/T`, in either of the two forms Table 214 gives an element.
fn hide_target(item: &Object) -> Option<HideTarget> {
    match item {
        Object::Reference(id) => Some(HideTarget::Annotation(*id)),
        Object::String(bytes) => Some(HideTarget::Field(pdf_syntax::text_string(bytes))),
        _ => None,
    }
}

impl Change {
    /// One of Table 217's three names, or `None` for anything else.
    fn read(name: &Name) -> Option<Self> {
        match name.as_bytes() {
            b"ON" => Some(Self::On),
            b"OFF" => Some(Self::Off),
            b"Toggle" => Some(Self::Toggle),
            _ => None,
        }
    }

    /// Applies this change to a group's current state.
    #[must_use]
    pub fn applied_to(self, state: bool) -> bool {
        match self {
            Self::On => true,
            Self::Off => false,
            Self::Toggle => !state,
        }
    }
}

/// §12.6.4.6's launch action: a file to ask for, or one of the two refusals the clause distinguishes.
///
/// Table 207 makes `/F` — "\[t]he application that shall be launched or the document that shall
/// be opened or printed" — required only "if none of the entries Win , Mac , or Unix is
/// present", and states what a processor does with a launch action that names its target no
/// other way it understands:
///
/// > If this entry is absent and the interactive PDF processor does not understand any of the
/// > alternative entries, it shall do nothing.
///
/// The three alternatives are understood by nothing here — `/Mac` and `/Unix` are typed
/// "(undefined)" by the table itself and `/Win` is deprecated in PDF 2.0 — and §12.6.4.6 says "\[t]he
/// F entry determines the file specification platform to be launched", so `/F` is the only entry
/// that names the file. A launch action without one is declined by the standard's own instruction,
/// which is a different fact about the file from any this program could state.
///
/// **A launch action with an `/F` is [`Action::Launch`]**, and whether it opens anything is decided
/// once the bytes are in hand: a file specification's name is no evidence of what the file is, and
/// the one document in the corpus that states this action names a PDF (ADRs 1368, 1358). `/F`
/// that is not a file specification §7.11 can read names nothing, and says so.
///
/// Table 208's `/F`, `/D`, `/O` and `/P` are not read: `/O` is the one way Table 207 has to choose
/// printing over opening, and `/Win` is deprecated. [`Action::Refused`] carries this program's
/// vocabulary rather than the document's, and a `&'static str` is what enforces it.
///
/// §7.3.9 decides what "present" means — "\[s]pecifying the null object as the value of a
/// dictionary entry … shall be equivalent to omitting the entry entirely" — so `get_key` answers
/// it, not `Dictionary::get`.
fn launch(document: &Document, dict: &Dictionary) -> Action {
    if !matches!(document.get_key(dict, "F"), Object::Null) {
        let Some(file) = target_root(document, dict) else {
            return Action::Refused(
                "Launch: Table 207's /F is not a file specification this reader can read (§7.11)",
            );
        };
        return Action::Launch(RemoteGoTo {
            file,
            destination: Object::Null,
            structure_destination: None,
            structure_view: None,
            new_window: match document.get_key(dict, "NewWindow") {
                Object::Boolean(value) => Some(value),
                _ => None,
            },
            act: RemoteAct::Launch,
        });
    }
    if ["Win", "Mac", "Unix"]
        .iter()
        .any(|key| !matches!(document.get_key(dict, key), Object::Null))
    {
        return Action::Refused(
            "Launch: the target is named only by Table 207's /Win, /Mac or /Unix, which no \
             reader here understands, so §12.6.4.6 says to do nothing",
        );
    }
    Action::Refused("Launch: Table 207 names no target at all, so §12.6.4.6 says to do nothing")
}

/// The three of Table 201's types this reader declines with one sentence each.
///
/// ISO 32000-2's Table 201 lists twenty types, [`one`] performs or reads seventeen of them, and the
/// three left have no arm of their own. Two refusals are not here because their own dictionaries
/// decide them: [`launch`] writes `Launch`'s, and [`thread`] writes the one refusal §12.6.4.7 has
/// left — a `/F` beside a thread or bead named by reference, which Table 209 says shall be in the
/// current file (ADR 1239).
///
/// Returning `None` for a name outside the table matters: §12.6.2 says `/S` names a type "see
/// Table 201 for specific values", so a name the table does not hold is not an action this
/// standard defines, and reporting it as a refused action would claim knowledge of it.
fn refused(kind: &[u8]) -> Option<&'static str> {
    Some(match kind {
        b"GoTo3DView" => {
            "GoTo3DView: this program shows no 3D (CLAUDE.md principle 5: clause \
                          13's 3D)"
        }
        // Said only where no runner was handed the script (ADR 1752): what ran then is RFC 0008's
        // Tier 0, which runs a field's one-call `AF*` scripts natively and constructs no
        // ECMAScript engine (ADR 1579).
        b"JavaScript" => {
            "JavaScript: it is a script, and scripts are not run here (RFC 0008: a script this \
             tier does not run — Tier 0 runs a field's one-call AF library scripts and no \
             ECMAScript)"
        }
        b"RichMediaExecute" => {
            "RichMediaExecute: this program does not control such a clip (CLAUDE.md principle 5: \
             clause 13's multimedia)"
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        Action, AttachmentIndex, AttachmentPage, BeadTarget, Change, HideTarget, Named, RemoteAct,
        ResetTarget, TargetError, TargetStep, ThreadTarget, read,
    };
    use pdf_syntax::{Document, Object, ObjectId};

    /// Builds a document from object bodies numbered from 1.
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

    /// §12.6.4.13's own EXAMPLE 1, read as the clause states it should be.
    ///
    /// > << /S /SetOCGState /State [/OFF 2 0 R 3 0 R /Toggle 16 0 R 19 0 R /ON 5 0 R] >>
    ///
    /// Each name applies to the groups after it until the next name, which is why this is a
    /// list of five pairs and not a dictionary of three names.
    #[test]
    fn a_state_array_applies_each_name_to_the_groups_after_it() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            "<< /S /SetOCGState /State [/OFF 3 0 R 4 0 R /Toggle 5 0 R 6 0 R /ON 7 0 R] >>",
        ]);
        let actions = read(&doc, &Object::Reference(id(2)));
        let [Action::SetOcgState(state)] = actions.as_slice() else {
            panic!("one set-OCG-state action, got {actions:?}");
        };
        assert_eq!(
            state.changes,
            vec![
                (id(3), Change::Off),
                (id(4), Change::Off),
                (id(5), Change::Toggle),
                (id(6), Change::Toggle),
                (id(7), Change::On),
            ]
        );
        assert!(
            state.preserve_radio_buttons,
            "Table 217's default value is true"
        );
    }

    /// §12.6.4.13's EXAMPLE 2: one group named twice, and the last name wins.
    ///
    /// > If the array contained [/OFF 1 0 R /Toggle 1 0 R], the group's state would be ON
    /// > after the action was performed.
    ///
    /// Which only works if the changes are applied in order rather than collapsed per group,
    /// and that is what makes `changes` a list.
    #[test]
    fn a_group_named_twice_is_changed_twice() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            "<< /S /SetOCGState /State [/OFF 3 0 R /Toggle 3 0 R] >>",
        ]);
        let actions = read(&doc, &Object::Reference(id(2)));
        let [Action::SetOcgState(state)] = actions.as_slice() else {
            panic!("one action, got {actions:?}");
        };
        let mut on = true;
        for (_, change) in &state.changes {
            on = change.applied_to(on);
        }
        assert!(on, "OFF then Toggle leaves the group ON");
    }

    /// Table 214's `/T` in all three of its forms, and `/H` defaulting to true.
    #[test]
    fn a_hide_action_names_annotations_and_fields() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            "<< /S /Hide /T [4 0 R (PersonalData.Address.ZipCode)] >>",
            "<< /S /Hide /T 4 0 R /H false >>",
            "<< /Type /Annot /Subtype /Widget >>",
        ]);
        let read_both = read(&doc, &Object::Reference(id(2)));
        let [Action::Hide(both)] = read_both.as_slice() else {
            panic!("one hide action");
        };
        assert_eq!(
            both.targets,
            vec![
                HideTarget::Annotation(id(4)),
                HideTarget::Field("PersonalData.Address.ZipCode".to_owned()),
            ]
        );
        assert!(both.hide, "Table 214's /H defaults to true");

        let read_single = read(&doc, &Object::Reference(id(3)));
        let [Action::Hide(single)] = read_single.as_slice() else {
            panic!("one hide action");
        };
        assert_eq!(single.targets, vec![HideTarget::Annotation(id(4))]);
        assert!(!single.hide);
    }

    /// §12.6.2's `/Next` chain, flattened into execution order.
    ///
    /// The fixture is the clause's own example of the shape — an action with a `/Next` array
    /// whose members have `/Next` entries of their own — so what it pins is that the tree is
    /// walked depth-first rather than breadth-first: an action is "followed in turn by any
    /// actions specified in its Next entry, and so on recursively".
    #[test]
    fn a_next_chain_is_flattened_in_execution_order() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            "<< /S /Hide /T 9 0 R /Next [3 0 R 5 0 R] >>",
            "<< /S /URI /URI (https://example.invalid) /Next 4 0 R >>",
            "<< /S /Launch >>",
            "<< /S /JavaScript /JS (app.alert\\(1\\)) >>",
        ]);
        let actions = read(&doc, &Object::Reference(id(2)));
        let kinds: Vec<&str> = actions
            .iter()
            .map(|action| match action {
                Action::Hide(_) => "Hide",
                Action::Uri(_) => "URI",
                Action::Refused(name) => name.split(':').next().unwrap_or(name),
                other => panic!("unexpected {other:?}"),
            })
            .collect();
        assert_eq!(kinds, vec!["Hide", "URI", "Launch", "JavaScript"]);
    }

    /// §12.6.4.6's launch actions: one naming a file, and the two the clause itself declines.
    ///
    /// Table 207 requires `/F` only "if none of the entries Win , Mac , or Unix is present", and
    /// states the answer for the rest itself: "If this entry is absent and the interactive PDF
    /// processor does not understand any of the alternative entries, it shall do nothing." A launch
    /// action with an `/F` names a file to ask for — which may be "the document that shall be
    /// opened" — and one that names its target only through the deprecated platform entries, or
    /// names nothing, is declined by the standard (ADRs 1368, 1358).
    #[test]
    fn a_launch_action_is_declined_for_the_reason_table_207_gives() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            "<< /S /Launch /F (file1.pdf) /NewWindow true >>",
            "<< /S /Launch /Win << /F (notepad.exe) >> >>",
            "<< /S /Launch >>",
            "<< /S /Launch /F null /Unix 9 0 R >>",
        ]);
        let sentence = |number: u32| match read(&doc, &Object::Reference(id(number))).as_slice() {
            [Action::Refused(why)] => (*why).to_owned(),
            other => panic!("one refused launch action, not {other:?}"),
        };
        match read(&doc, &Object::Reference(id(2))).as_slice() {
            [Action::Launch(launch)] => {
                assert_eq!(launch.file.name(), "file1.pdf");
                assert_eq!(launch.new_window, Some(true));
                assert_eq!(launch.act, RemoteAct::Launch);
                assert_eq!(launch.act.action_name(), "Launch");
            }
            other => panic!("a launch action naming a file asks for it, not {other:?}"),
        }
        let (platform, nothing) = (sentence(3), sentence(4));
        assert_ne!(platform, nothing);
        assert!(platform.contains("/Win, /Mac or /Unix"), "{platform}");
        assert!(nothing.contains("no target at all"), "{nothing}");
        // §7.3.9: a null `/F` is an absent `/F`, and `/Unix` naming an object the file does not
        // define is null for the same clause — so this one has stated nothing either.
        assert_eq!(sentence(5), nothing);
    }

    /// Table 215's four names, and the one the corpus writes that is not among them.
    ///
    /// §12.6.4.12 states what a processor does with the fourth case itself — "if the viewer
    /// does not recognise the name, it shall take no action" — so `/Print` produces no action
    /// rather than a refusal. `Named::page_from` is the movement each one names, clamped: the
    /// page after the last page is the last page.
    #[test]
    fn a_named_action_is_one_of_table_215s_four_page_commands() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            "<< /S /Named /N /NextPage >>",
            "<< /S /Named /N /PrevPage >>",
            "<< /S /Named /N /FirstPage >>",
            "<< /S /Named /N /LastPage >>",
            "<< /S /Named /N /Print >>",
        ]);
        let named = |number| match read(&doc, &Object::Reference(id(number))).as_slice() {
            [Action::Named(named)] => Some(*named),
            [] => None,
            other => panic!("one named action or none, got {other:?}"),
        };
        assert_eq!(named(2), Some(Named::NextPage));
        assert_eq!(named(3), Some(Named::PrevPage));
        assert_eq!(named(4), Some(Named::FirstPage));
        assert_eq!(named(5), Some(Named::LastPage));
        assert_eq!(named(6), None, "/Print is not one of Table 215's four");

        assert_eq!(Named::NextPage.page_from(1, 10), Some(2));
        assert_eq!(
            Named::NextPage.page_from(9, 10),
            Some(9),
            "clamped at the end"
        );
        assert_eq!(Named::PrevPage.page_from(0, 10), Some(0));
        assert_eq!(Named::FirstPage.page_from(7, 10), Some(0));
        assert_eq!(Named::LastPage.page_from(0, 10), Some(9));
        assert_eq!(Named::LastPage.page_from(0, 0), None, "no page to reach");
    }

    /// §12.6.4.8 with Table 211's `/Base`: `issue14802.pdf`'s own pair.
    ///
    /// The document states `/URI << /Base (http://example.com/) >>` in its catalog and a URI
    /// action of `(./relative_link.txt)`, which is the only corpus document that needs the
    /// base at all — and the only one whose `/URI` is a partial reference is a *different*
    /// file, `pr19449.pdf`, which states no base and so stays relative.
    #[test]
    fn a_partial_uri_is_resolved_against_the_documents_base() {
        let doc = document(&[
            "<< /Type /Catalog /URI << /Base (http://example.com/) >> >>",
            "<< /S /URI /URI (./relative_link.txt) >>",
            "<< /S /URI /URI (https://example.invalid/a?b#c) >>",
        ]);
        let read_relative = read(&doc, &Object::Reference(id(2)));
        let [Action::Uri(relative)] = read_relative.as_slice() else {
            panic!("one URI action");
        };
        assert_eq!(relative.uri, "http://example.com/relative_link.txt");
        assert!(!relative.relative, "resolved against the base");
        assert!(!relative.is_map, "Table 210's default");

        let read_absolute = read(&doc, &Object::Reference(id(3)));
        let [Action::Uri(absolute)] = read_absolute.as_slice() else {
            panic!("one URI action");
        };
        assert_eq!(
            absolute.uri, "https://example.invalid/a?b#c",
            "an absolute reference is handed on exactly as the document wrote it"
        );
    }

    /// With no `/Base`, a partial URI stays partial and says so.
    ///
    /// §12.6.4.8 says such a URI is "interpreted relative to the location of the document
    /// itself", which is a fact about where the file was opened from. `pr19449.pdf` writes
    /// `foo.bar.com`, which is a relative reference and not a host name — guessing a scheme
    /// for it would be deciding where the link goes.
    #[test]
    fn a_partial_uri_with_no_base_is_reported_as_relative() {
        let doc = document(&["<< /Type /Catalog >>", "<< /S /URI /URI (foo.bar.com) >>"]);
        let actions = read(&doc, &Object::Reference(id(2)));
        let [Action::Uri(uri)] = actions.as_slice() else {
            panic!("one URI action");
        };
        assert_eq!(uri.uri, "foo.bar.com");
        assert!(uri.relative);
    }

    /// §12.6.4.8's `/IsMap`, its EXAMPLE 1's arithmetic and its EXAMPLE 2's shape.
    ///
    /// The cursor at (150, 642) in user space, inside a rectangle whose lower-left is at
    /// (50, 442) and whose upper-right is at (250, 742): across is 150 − 50 and down is
    /// 742 − 642, so the URI gains `?100,100`. The y term is what the clause's "upper-left
    /// corner" means and is the half a reader gets wrong, because every other rectangle in
    /// this tree is measured from its lower-left.
    #[test]
    fn is_map_appends_the_cursor_relative_to_the_upper_left_corner() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            "<< /S /URI /URI (http://www.iso.org/intro) /IsMap true >>",
        ]);
        let actions = read(&doc, &Object::Reference(id(2)));
        let [Action::Uri(uri)] = actions.as_slice() else {
            panic!("one URI action");
        };
        assert!(uri.is_map);
        assert_eq!(
            uri.at_position((150.0, 642.0), [50.0, 442.0, 250.0, 742.0]),
            "http://www.iso.org/intro?100,100"
        );
        // "If the resulting coordinates (xf, yf) are fractional, they shall be rounded to the
        // nearest integer values."
        assert_eq!(
            uri.at_position((150.4, 641.5), [50.0, 442.0, 250.0, 742.0]),
            "http://www.iso.org/intro?100,101"
        );
    }

    /// The position is part of the query, and RFC 3986 section 3.4 ends a query at the "#".
    #[test]
    fn is_map_puts_the_cursor_before_a_fragment() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            "<< /S /URI /URI (http://www.iso.org/intro#top) /IsMap true >>",
        ]);
        let actions = read(&doc, &Object::Reference(id(2)));
        let [Action::Uri(uri)] = actions.as_slice() else {
            panic!("one URI action");
        };
        assert_eq!(
            uri.at_position((100.0, 542.0), [0.0, 442.0, 250.0, 742.0]),
            "http://www.iso.org/intro?100,200#top"
        );
    }

    /// Without `/IsMap`, a position changes nothing — the entry is what asks for one.
    #[test]
    fn a_uri_without_is_map_ignores_the_cursor() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            "<< /S /URI /URI (http://example.invalid/) >>",
        ]);
        let actions = read(&doc, &Object::Reference(id(2)));
        let [Action::Uri(uri)] = actions.as_slice() else {
            panic!("one URI action");
        };
        assert_eq!(
            uri.at_position((1.0, 2.0), [0.0, 0.0, 10.0, 10.0]),
            "http://example.invalid/"
        );
    }

    /// §12.6.2 NOTE 1: "self-referential actions ought not be executed more than once".
    ///
    /// `/Next` is a reference the document controls, so a cycle is a file a reader has to
    /// survive rather than a case that cannot arise. Each action object is visited once.
    #[test]
    fn a_cycle_of_next_entries_terminates() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            "<< /S /Hide /T 4 0 R /Next 3 0 R >>",
            "<< /S /Launch /Next 2 0 R >>",
            "<< /Type /Annot >>",
        ]);
        let actions = read(&doc, &Object::Reference(id(2)));
        assert_eq!(actions.len(), 2, "each action once: {actions:?}");
    }

    /// Table 196's array performs each occurrence, so an array naming one object twice doubles
    /// the work at every level it is nested; [`MAX_VISITS`] is what stops forty levels of that
    /// from being a trillion visits. The dictionaries carry no `/S`, so [`MAX_ACTIONS`] — which
    /// counts only what is performed — never fires, and only the visit bound can end the walk.
    #[test]
    fn repeated_occurrences_nested_deep_are_bounded_by_visits() {
        let mut objects = vec!["<< /Type /Catalog >>".to_owned()];
        for level in 2..42_u32 {
            let next = level.saturating_add(1);
            objects.push(format!("<< /Next [{next} 0 R {next} 0 R] >>"));
        }
        let bodies: Vec<&str> = objects.iter().map(String::as_str).collect();
        let doc = document(&bodies);
        let actions = read(&doc, &Object::Reference(id(2)));
        // Reaching this line is the assertion: without the bound the walk does not end.
        assert!(actions.is_empty(), "nothing here is an action: {actions:?}");
    }

    /// ISO 32000-2 §12.7.6.1's three form action types, each reaching its own answer.
    ///
    /// That clause is a list and nothing else — submit-form, reset-form, import-data, "in
    /// addition to those described in 12.6.4" — so what a processor owes it is that all three
    /// names arrive somewhere deliberate. The third is read whole: Table 239's URL in §7.11.5's
    /// dictionary form, its `/Fields`, and Table 240's flags bit for bit.
    #[test]
    fn each_of_the_three_form_action_types_reaches_its_own_answer() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            "<< /S /ResetForm >>",
            "<< /S /ImportData /F (data.fdf) >>",
            "<< /S /SubmitForm /F << /FS /URL /F (https://example.invalid/) >> \
             /Fields [(name) 2 0 R 5 0 R] /Flags 5 /CharSet (utf-8) >>",
            "(keep)",
        ]);

        assert!(
            matches!(
                read(&doc, &Object::Reference(id(2))).as_slice(),
                [Action::ResetForm(_)]
            ),
            "§12.7.6.3's reset is performed"
        );
        assert!(
            matches!(
                read(&doc, &Object::Reference(id(3))).as_slice(),
                [Action::ImportData(_)]
            ),
            "§12.7.6.4's import is performed"
        );
        let submission = read(&doc, &Object::Reference(id(4)));
        let [Action::SubmitForm(submit)] = submission.as_slice() else {
            panic!("§12.7.6.2's submission is read: {submission:?}");
        };
        assert_eq!(submit.url, "https://example.invalid/");
        assert_eq!(
            submit.fields,
            Some(vec![
                ResetTarget::Name("name".to_owned()),
                ResetTarget::Field(id(2)),
                ResetTarget::Name("keep".to_owned())
            ]),
            "Table 239's two spellings, mixed in one array, the name written both ways §7.3.10 \
             allows"
        );
        // 5 is bits 1 and 3: Include/Exclude and ExportFormat, numbered "starting with 1
        // (low-order)".
        assert!(submit.flags.exclude() && submit.flags.export_format());
        assert!(!submit.flags.get_method() && !submit.flags.xfdf());
        assert_eq!(submit.charset.as_deref(), Some("utf-8"));
    }

    /// An `/S` outside Table 201 is not an action, and is not reported as a refused one.
    #[test]
    fn a_name_the_table_does_not_hold_is_not_an_action() {
        let doc = document(&["<< /Type /Catalog >>", "<< /S /Teleport >>"]);
        assert_eq!(read(&doc, &Object::Reference(id(2))), [] as [Action; 0]);
    }

    /// Table 209's three spellings of a thread, and both spellings of a bead.
    ///
    /// A reference, an index into `/Threads` and a title all name the same thread here, so a
    /// form dropped from the reader fails this rather than falling through to `None` in a
    /// document nobody has. The title form is the one with a rule attached: "[i]f two or more
    /// threads have the same title, the one appearing first in the document catalog's Threads
    /// array shall be used", which the second thread below exists to check.
    #[test]
    fn a_thread_action_names_its_thread_in_all_three_forms() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 5 0 R /Threads [2 0 R 3 0 R] >>",
            "<< /F 7 0 R /I << /Title (Man Bites Dog) >> >>",
            "<< /F 9 0 R /I << /Title (Man Bites Dog) >> >>",
            "<< /S /Thread /D 3 0 R /B 1 >>",
            "<< /Type /Pages /Kids [6 0 R] /Count 1 /MediaBox [0 0 612 792] >>",
            "<< /Type /Page /Parent 5 0 R >>",
            "<< /N 8 0 R /P 6 0 R /R [0 0 10 10] >>",
            "<< /N 7 0 R /P 6 0 R /R [0 0 10 10] >>",
            "<< /N 9 0 R /P 6 0 R /R [0 0 10 10] >>",
        ]);
        let articles = crate::article::Articles::read(&doc);

        let jump = |body: &str| {
            let object = pdf_syntax::Parser::new(body.as_bytes())
                .parse_object()
                .expect("a dictionary");
            match read(&doc, &object).as_slice() {
                [Action::Thread(jump)] => Some(jump.clone()),
                _ => None,
            }
        };

        let by_reference = jump("<< /S /Thread /D 2 0 R >>").expect("a thread action");
        assert_eq!(by_reference.thread, ThreadTarget::Object(id(2)));
        assert_eq!(
            by_reference.bead_in(&articles).map(|bead| bead.id),
            Some(id(7))
        );

        let by_index = jump("<< /S /Thread /D 1 >>").expect("a thread action");
        assert_eq!(by_index.thread, ThreadTarget::Index(1));
        assert_eq!(
            by_index.bead_in(&articles).map(|bead| bead.id),
            Some(id(9)),
            "index 1 is the second thread, whose only bead is 9"
        );

        let by_title = jump("<< /S /Thread /D (Man Bites Dog) >>").expect("a thread action");
        assert_eq!(
            by_title.thread,
            ThreadTarget::Title("Man Bites Dog".to_owned())
        );
        assert_eq!(
            by_title.bead_in(&articles).map(|bead| bead.id),
            Some(id(7)),
            "two threads share the title and the first in /Threads wins"
        );

        let bead_by_index = jump("<< /S /Thread /D 0 /B 1 >>").expect("a thread action");
        assert_eq!(bead_by_index.bead, Some(BeadTarget::Index(1)));
        assert_eq!(
            bead_by_index.bead_in(&articles).map(|bead| bead.id),
            Some(id(8))
        );

        let bead_by_reference = jump("<< /S /Thread /D 0 /B 8 0 R >>").expect("a thread action");
        assert_eq!(bead_by_reference.bead, Some(BeadTarget::Object(id(8))));
        assert_eq!(
            bead_by_reference.bead_in(&articles).map(|bead| bead.id),
            Some(id(8))
        );

        assert_eq!(
            jump("<< /S /Thread /D 4 >>")
                .expect("a thread action")
                .bead_in(&articles),
            None,
            "a thread index the document does not have names no bead"
        );
    }

    /// Table 209's index is "[t]he index of the thread within the Threads array", so an element
    /// that is no thread, and one that repeats a thread, each keep their number.
    #[test]
    fn a_threads_number_is_its_place_in_the_array_as_written() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 5 0 R /Threads [20 0 R 2 0 R 2 0 R 3 0 R] >>",
            "<< /F 7 0 R >>",
            "<< /F 8 0 R >>",
            "null",
            "<< /Type /Pages /Kids [6 0 R] /Count 1 /MediaBox [0 0 612 792] >>",
            "<< /Type /Page /Parent 5 0 R >>",
            "<< /N 7 0 R /P 6 0 R /R [0 0 10 10] >>",
            "<< /N 8 0 R /P 6 0 R /R [0 0 10 10] >>",
        ]);
        let articles = crate::article::Articles::read(&doc);
        let bead = |index: usize| {
            super::ThreadJump {
                file: None,
                thread: ThreadTarget::Index(index),
                bead: None,
            }
            .bead_in(&articles)
            .map(|bead| bead.id)
        };
        assert_eq!(
            [bead(0), bead(1), bead(2), bead(3), bead(4)],
            [None, Some(id(7)), Some(id(7)), Some(id(8)), None]
        );
    }

    /// A thread action with an `/F` names the file, which a host supplies.
    ///
    /// Table 209: "[t]he file containing the thread. If this entry is absent, the thread is in
    /// the current file." So the entry's presence is the whole test, and what its presence means
    /// is §12.6.4.3's act reached through a different table (ADR 1239).
    #[test]
    fn a_thread_in_another_file_names_the_file() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            "<< /S /Thread /F (other.pdf) /D 0 >>",
        ]);
        let actions = read(&doc, &Object::Reference(id(2)));
        let [Action::Thread(jump)] = actions.as_slice() else {
            panic!("one thread action, got {actions:?}");
        };
        assert_eq!(
            jump.file.as_ref().map(super::TargetRoot::name),
            Some("other.pdf")
        );
        assert_eq!(jump.thread, ThreadTarget::Index(0));
    }

    /// The one combination Table 209 contradicts: a second file, and a thread named by reference.
    ///
    /// The table says of `/D`'s first form "[a]n indirect reference to a thread dictionary … In
    /// this case, the thread shall be in the current file", and of `/B`'s first form the same —
    /// so an action stating both has said the thread is here and that it is elsewhere, and the
    /// reference would name an object of the wrong document. Refused by name rather than
    /// resolved against either (ADR 1239).
    #[test]
    fn a_thread_in_another_file_named_by_reference_is_refused_by_name() {
        for body in [
            "<< /S /Thread /F (other.pdf) /D 3 0 R >>",
            "<< /S /Thread /F (other.pdf) /D 0 /B 3 0 R >>",
        ] {
            let doc = document(&["<< /Type /Catalog >>", body, "<< /I << /Title (x) >> >>"]);
            let actions = read(&doc, &Object::Reference(id(2)));
            let [Action::Refused(why)] = actions.as_slice() else {
                panic!("one refusal, got {actions:?}");
            };
            assert!(why.starts_with("Thread:"), "{why}");
            assert!(why.contains("Table 209"), "{why}");
        }
    }
    /// §12.6.4.15: a transition action carries Table 164's dictionary and nothing else.
    ///
    /// Table 219 makes `/Trans` required, so an action without one has stated no transition —
    /// and the dictionary it carries is read by the same function a *page's* `/Trans` is, which
    /// is what the two clauses being one table means.
    #[test]
    fn a_transition_action_carries_table_164s_dictionary() {
        let document = document(&[
            "<< /Type /Action /S /Trans /Trans << /S /Wipe /D 2 /Di 180 >> >>",
            "<< /Type /Action /S /Trans >>",
        ]);

        let read_one = |number: u32| read(&document, &document.get(ObjectId::new(number, 0)));
        match read_one(1).as_slice() {
            [Action::Trans(transition)] => {
                assert_eq!(
                    transition.style,
                    crate::navigation::Style::Wipe,
                    "Table 164's /S"
                );
                assert!((transition.duration - 2.0).abs() < 1e-6, "/D");
                assert_eq!(
                    transition.direction,
                    crate::navigation::Direction::Degrees(180.0),
                    "/Di"
                );
            }
            other => panic!("one transition action, got {other:?}"),
        }
        assert!(
            read_one(2).is_empty(),
            "an action stating no /Trans has stated nothing"
        );
    }

    /// §12.6.4.4's own EXAMPLE, all three relationships, read as the paths they describe.
    ///
    /// The clause writes them out as three action dictionaries — a child, the parent, and a
    /// sibling reached by going up and back down — and the third is the one that shows why a
    /// path is a *list*: `/T` nests, and nesting is the only way a target dictionary states more
    /// than one step.
    #[test]
    fn the_clauses_three_example_relationships_read_as_paths() {
        let paths = |target: &str| {
            let document =
                document(&[
                    format!("<< /Type /Action /S /GoToE /D (Chapter 1) /T {target} >>").as_str(),
                ]);
            let catalog = document.get(ObjectId::new(1, 0));
            match read(&document, &catalog).as_slice() {
                [Action::GoToE(target)] => target.path.clone(),
                other => panic!("one embedded go-to, got {other:?}"),
            }
        };

        assert_eq!(
            paths("<< /R /C /N (Embedded document) >>"),
            [TargetStep::NamedChild(b"Embedded document".to_vec())]
        );
        assert_eq!(paths("<< /R /P >>"), [TargetStep::Parent]);
        assert_eq!(
            paths("<< /R /P /T << /R /C /N (Another embedded document) >> >>"),
            [
                TargetStep::Parent,
                TargetStep::NamedChild(b"Another embedded document".to_vec())
            ],
            "a sibling is the parent and then a child"
        );
    }

    /// Table 205's other child form: an attachment annotation, named by page and index or by
    /// `/NM`, in either of the two spellings the table gives each.
    #[test]
    fn a_child_may_be_named_by_the_annotation_it_is_attached_to() {
        let step = |entries: &str| {
            let document = document(&[format!(
                "<< /Type /Action /S /GoToE /D (d) /T << /R /C {entries} >> >>"
            )
            .as_str()]);
            let catalog = document.get(ObjectId::new(1, 0));
            match read(&document, &catalog).as_slice() {
                [Action::GoToE(target)] => target.path.first().cloned(),
                other => panic!("one embedded go-to, got {other:?}"),
            }
        };

        assert_eq!(
            step("/P 2 /A 0"),
            Some(TargetStep::AttachedChild {
                page: AttachmentPage::Index(2),
                annotation: AttachmentIndex::Index(0)
            })
        );
        assert_eq!(
            step("/P (start) /A (the file)"),
            Some(TargetStep::AttachedChild {
                page: AttachmentPage::Named("start".to_owned()),
                annotation: AttachmentIndex::Name("the file".to_owned())
            })
        );
    }

    /// A `/T` chain that cannot be read to its end is refused, never cut short: Table 205 makes
    /// `/R` required with the two values `P` and `C`, so a step with no `/R`, an `/R` of any other
    /// value, or a chain still going past the depth this reader walks would leave the path in an
    /// intermediate document — the result the `/R /C` arm with no child already refuses.
    #[test]
    fn a_target_chain_cut_short_is_refused() {
        let refused = |target: &str| {
            let document =
                document(&[format!("<< /Type /Action /S /GoToE /D (d) /T {target} >>").as_str()]);
            let catalog = document.get(ObjectId::new(1, 0));
            let read = read(&document, &catalog);
            assert!(
                matches!(read.as_slice(), [Action::Refused(_)]),
                "{target} reads as {read:?}"
            );
        };

        refused("<< /R /C /N (a.pdf) /T << /R /X /N (b.pdf) >> >>");
        refused("<< /R /C /N (a.pdf) /T << /N (b.pdf) >> >>");
        let mut deep = "<< /R /P >>".to_owned();
        for _ in 0..super::MAX_TARGET_DEPTH {
            deep = format!("<< /R /P /T {deep} >>");
        }
        refused(&deep);
    }

    /// Table 205's `/N` is "\[t]he name of the file in the `EmbeddedFiles` name tree", so a child is
    /// looked up by its key in that tree and nowhere else: a catalog `/AF` file whose `/UF`
    /// happens to equal the key is not the tree's entry, and a tree entry with no embedded file
    /// stream is no child to open.
    #[test]
    fn a_named_child_is_the_tree_entry_and_not_a_file_of_the_same_name() {
        let document = document(&[
            "<< /Type /Action /S /GoToE /D (d) /T << /R /C /N (a.pdf) >> \
             /Names << /EmbeddedFiles << /Names [(a.pdf) 2 0 R] >> >> /AF [3 0 R] >>",
            "<< /Type /Filespec /F (a.pdf) >>",
            "<< /Type /Filespec /UF (a.pdf) /EF << /F 4 0 R >> >>",
            "<< /Type /EmbeddedFile /Length 8 >>\nstream\n%PDF-1.7\nendstream",
        ]);
        let catalog = document.get(ObjectId::new(1, 0));
        let target = match read(&document, &catalog).as_slice() {
            [Action::GoToE(target)] => target.clone(),
            other => panic!("one embedded go-to, got {other:?}"),
        };
        assert_eq!(
            target.target_in(&[std::sync::Arc::new(document)]).err(),
            Some(TargetError::NoSuchChild("a.pdf".to_owned()))
        );
    }

    /// A path this reader cannot walk is named rather than performed, and each reason is its
    /// own: a root on a disk, a parent this file does not contain, a child it does not embed.
    #[test]
    fn a_target_this_file_does_not_contain_is_named() {
        let action = |entries: &str| {
            let document =
                document(&[format!("<< /Type /Action /S /GoToE /D (d) {entries} >>").as_str()]);
            let catalog = document.get(ObjectId::new(1, 0));
            let read = read(&document, &catalog);
            match read.as_slice() {
                [Action::GoToE(target)] => (target.clone(), document),
                other => panic!("one embedded go-to, got {other:?}"),
            }
        };

        let refusal = |entries: &str| {
            let (target, document) = action(entries);
            target.target_in(&[std::sync::Arc::new(document)]).err()
        };

        assert_eq!(
            refusal("/F (elsewhere.pdf) /T << /R /C /N (x) >>"),
            Some(TargetError::AnotherRoot("elsewhere.pdf".to_owned()))
        );
        assert_eq!(refusal("/T << /R /P >>"), Some(TargetError::NoParent));
        assert_eq!(
            refusal("/T << /R /C /N (absent.pdf) >>"),
            Some(TargetError::NoSuchChild("absent.pdf".to_owned()))
        );
        assert_eq!(refusal(""), Some(TargetError::NoPath));
    }
}
