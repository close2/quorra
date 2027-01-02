//! Commands, host to viewer: their discriminants, the document's descriptor, encode and decode.
//!
//! The bytes are unchanged by the split that made this module (ADR 2256).

use pdf_model::action::DataFormat;
use pdf_model::view::WidgetAppearances;
use viewer_core::{
    Answered, Command, Committing, Find, FindDirection, FocusMove, PointerAction, PresentationMode,
    Purpose, RestrictionLevel, RestrictionOverride, RestrictionPolicy, RestrictionScope, Retrace,
    Selection, TrustPolicy,
};

use pdf_signature::trusted_list::Rules;
use pdf_signature::verdict::{Acceptance, SuiteConstraint};

use super::NO_DEPARTURE;
use super::edit::{decode_edit, encode_edit};
use super::error::{ProtocolError, Uncarried};
use super::frame::as_u64;
use super::links::{read_link, write_link};
use super::panels;
use super::script_dialogues::{read_script_answer, write_script_answer};
use super::view_fields::{
    decode_page_target, decode_rotate_view, decode_viewing, decode_zoom, encode_page_target,
    encode_rotate_view, encode_viewing, encode_zoom,
};
use super::wire::{Element, Reader, Writer};

/// Command discriminants. One per variant of [`viewer_core::Command`] that crosses.
pub(super) mod command_kind {
    pub(in crate::protocol) const OPEN: u8 = 1;
    pub(in crate::protocol) const TICK: u8 = 2;
    pub(in crate::protocol) const CLOSE: u8 = 3;
    pub(in crate::protocol) const FOCUS: u8 = 4;
    pub(in crate::protocol) const RESIZE: u8 = 5;
    pub(in crate::protocol) const GO_TO: u8 = 6;
    pub(in crate::protocol) const ZOOM: u8 = 7;
    pub(in crate::protocol) const SCROLL: u8 = 8;
    pub(in crate::protocol) const RESTRICT: u8 = 9;
    pub(in crate::protocol) const EDIT: u8 = 10;
    pub(in crate::protocol) const UNDO: u8 = 11;
    pub(in crate::protocol) const REDO: u8 = 12;
    pub(in crate::protocol) const EXTRACT: u8 = 13;
    pub(in crate::protocol) const SAVE: u8 = 14;
    pub(in crate::protocol) const SELECT: u8 = 15;
    pub(in crate::protocol) const FOCUSED: u8 = 16;
    pub(in crate::protocol) const ACTIVATE: u8 = 17;
    pub(in crate::protocol) const SET_GROUP: u8 = 18;
    pub(in crate::protocol) const POINTER: u8 = 19;
    pub(in crate::protocol) const SUPPLY: u8 = 20;
    pub(in crate::protocol) const DELEGATE: u8 = 21;
    pub(in crate::protocol) const FIND: u8 = 22;
    pub(in crate::protocol) const PRESENT: u8 = 23;
    pub(in crate::protocol) const LAYOUT: u8 = 24;
    // Where the reader is looking, said absolutely: what a host hands back after starting another
    // worker. ADR 0737.
    pub(in crate::protocol) const VIEW: u8 = 25;
    // The person's answer to `Event::Asking`: the *ask* level's second half, which a confined host
    // has to be able to supply. ADR 0814.
    pub(in crate::protocol) const ANSWER: u8 = 26;
    // What the document says about itself, asked for once the reader has their page:
    // `notes::about` is off the open path so that a signed document's digest is not part of a
    // launch. ADR 1044.
    pub(in crate::protocol) const REPORT: u8 = 27;
    // §12.8.1's third question: whom the reader believes. A confined worker holds the document and
    // therefore reads its signatures, so RFC 5280 section 6.1.1's inputs (d) and (b) have to cross
    // to reach the party that validates a path. The certificates cross as DER, which is what they
    // are on a host's disk (ADR 1076).
    pub(in crate::protocol) const TRUST: u8 = 28;
    // §8.10.4's target documents: which files a reference XObject may import a page from. The bytes
    // cross for the reason the certificates above do, turned round — the party that reads a file
    // off a disk is outside the confinement and the party that *parses* a PDF is inside it, which
    // is where every other document is parsed (ADR 1101).
    pub(in crate::protocol) const REFERENCE_FILES: u8 = 29;
    // §8.11.4.4's two usage categories about the reader: who is reading, and in what language.
    // Three lists of names and a language tag cross, for the reason every host-supplied policy
    // value does — the confined worker holds the document and therefore decides which of its layers
    // are drawn, and only the host was told who is reading (ADR 1106).
    pub(in crate::protocol) const AUDIENCE: u8 = 30;
    // §7.6.4.2's bit 5 asked as an operation: a person pressed copy. It crosses because the
    // confined worker holds the document and therefore the policy, exactly as `RESTRICT` does — and
    // because a query could not be asked, held or refused (ADR 1144).
    pub(in crate::protocol) const COPY: u8 = 31;
    // Table 166's `/M`: what the host's clock says, for the annotations a save writes. It crosses
    // for the reason every other host-supplied policy value does — the confined worker holds the
    // document and therefore writes §7.5.6's update, and only the host has a clock at all
    // (ADR 1160).
    pub(in crate::protocol) const CLOCK: u8 = 32;
    // §7.6.4.2's bit 3 asked as an operation, and the sheet the pages go onto. It crosses for
    // `COPY`'s reason — the confined worker holds the document and therefore the policy, and a
    // query could not be asked, held or refused — and because the interpretation the whole print
    // path rests on is the worker's (ADR 1180).
    pub(in crate::protocol) const PRINT: u8 = 33;
    // §10.8.3's simulation, asked for by a person. It crosses for the reason every other
    // host-supplied policy value does: the confined worker holds the document and therefore
    // decides what colour every mark is, and only the host was told which of the two pictures
    // this reader asked for (ADR 1228).
    pub(in crate::protocol) const SEPARATIONS: u8 = 34;
    // The name a document opened beside the one showing would be called by. It crosses for the
    // reason every other host-supplied policy value does: the confined worker reads Table 203's
    // and Table 204's `/NewWindow` and the host is the only party that knows whether this window
    // has a second place to put a document (ADR 1263).
    pub(in crate::protocol) const BESIDE: u8 = 35;
    // §12.7.4.3's commit, sent by a host for Enter in a single-line field or a control losing the
    // keyboard. It crosses because the confined worker holds the view, and therefore the typed
    // value and the scripts that judge it (ADR 1592).
    pub(in crate::protocol) const COMMIT_FIELD: u8 = 36;
    // The window's first frame is on its screen, so the document's open sequence runs. It crosses
    // because the confined worker holds the view and the scripts, and only the window knows when it
    // presented (ADR 1602).
    pub(in crate::protocol) const PRESENTED: u8 = 37;
    // RFC 0008 section 6.3's level, `off`: the worker's viewer is handed no runner. `ask` and the
    // two that run cross as `SCRIPTS_ASK` and `SCRIPTS_RUN`, as the level and never as a runner: a
    // runner is a process, so it stays the window's, and the worker's viewer is handed one that
    // asks it (ADRs 5382, 5397).
    pub(in crate::protocol) const SCRIPTS_OFF: u8 = 38;
    // The person's answer to `Event::AskingToRunScripts`, which crosses for `ANSWER`'s reason.
    pub(in crate::protocol) const ANSWER_SCRIPTS: u8 = 39;
    // The person's answer to `Event::ScriptAsking`, which crosses for `ANSWER`'s reason (ADR 1628).
    pub(in crate::protocol) const ANSWER_SCRIPT: u8 = 40;
    // The window's keys, which cross because a script reads them in the worker and the window
    // holds the keyboard (ADR 1771).
    pub(in crate::protocol) const KEYS: u8 = 41;
    // What the window does with a page whose whole raster would be past `MAX_PIXELS`. It crosses
    // because the confined worker holds the viewer that asks for such a page, and only the window
    // knows that it draws one from its marks at the size of its window (ADR 1944).
    pub(in crate::protocol) const OVERSIZE: u8 = 42;
    // §12.7.8's form data a server answered a submission or a fetched import with. It crosses
    // because the host holds the network and the confined worker holds the form the answer is
    // imported into, and only the worker parses it (ADR 2076).
    pub(in crate::protocol) const RESPOND: u8 = 43;
    // What a draw of a page declined. It crosses because the window draws a page whose marks
    // crossed, and the confined worker holds the viewer that tells the page of it (ADR 2290).
    pub(in crate::protocol) const DECLINED: u8 = 44;
    // §14.11.2.2's guidelines, asked for by the reader. It crosses for `SEPARATIONS`' reason: the
    // confined worker interprets the pages a guideline is drawn over (ADR 2440).
    pub(in crate::protocol) const GUIDELINES: u8 = 45;
    // The substitute for a null `/Font` entry, asked for by the reader. It crosses for
    // `SEPARATIONS`' reason: the confined worker interprets the pages the text is drawn on (ADR
    // 2612).
    pub(in crate::protocol) const NULL_FONT_SUBSTITUTE: u8 = 46;
    // A signature policy's copy a server answered with. It crosses for `RESPOND`'s reason: the
    // host holds the network and the confined worker holds the signature the copy is enforced
    // for, and only the worker reads it (ADR 2624).
    pub(in crate::protocol) const POLICY_COPY: u8 = 47;
    // A person abandoning what they typed into a field: Escape while it has the keyboard. It
    // crosses for `COMMIT_FIELD`'s reason: the confined worker holds the view, the typed value and
    // what the field showed before the typing began (ADR 2756).
    pub(in crate::protocol) const CANCEL_FIELD: u8 = 48;
    // A submission that ended with no form data to import. It crosses for `RESPOND`'s reason:
    // the host holds the network and the confined worker holds the form whose `postSubmit` events
    // it fires (ADR 2764).
    pub(in crate::protocol) const UNANSWERED: u8 = 49;
    // A drop-down list's opening asked for, and the list displayed: they cross because the
    // confined worker holds the view whose XFA form runs `preOpen` and `postOpen` (XFA 3.3 page
    // 392; ADR 2791).
    pub(in crate::protocol) const OPENING_LIST: u8 = 50;
    pub(in crate::protocol) const OPENED_LIST: u8 = 51;
    // A step along the window's history of views, which crosses because the confined worker
    // holds the view the history is kept beside (ADR 2805).
    pub(in crate::protocol) const HISTORY: u8 = 52;
    // §7.6.5.1's certificate and key, which cross because the confined worker is where the
    // document's bytes are and so where the envelope is opened, and the host is the one that read
    // the two files (ADR 1134 decision 2, ADR 2822).
    pub(in crate::protocol) const RECIPIENT: u8 = 53;
    pub(in crate::protocol) const PLAYS_HERE: u8 = 54;
    // A sound the host plays has started in a screen annotation's rectangle or ended, which only
    // the host's player knows and the confined worker paints (ADR 3407).
    pub(in crate::protocol) const PLAYING_IN: u8 = 55;
    // The host shows video itself too (ADR 3538).
    pub(in crate::protocol) const SHOWS_VIDEO_HERE: u8 = 56;
    // What the host's windows can do for a clip's floating or full-screen window (ADR 3585).
    pub(in crate::protocol) const OPENS_MEDIA_WINDOWS: u8 = 57;
    // A clip associated with an annotation taken by one of the host's players or left their hands,
    // which only the host's players know and the confined worker draws a snapshot for (ADR 3889).
    pub(in crate::protocol) const IN_HAND: u8 = 58;
    pub(in crate::protocol) const OPEN_SIGNED_REVISION: u8 = 59;
    // Table 172's `/T`: the name the reader asked to be known by on the annotations a save writes.
    // It crosses for `CLOCK`'s reason — the confined worker writes §7.5.6's update, and only the
    // host holds the reader's preference (ADR 4175).
    pub(in crate::protocol) const AUTHOR: u8 = 60;
    // What each document's memo of rasters and profiles may hold, the host's memory to spend: the
    // worker interprets the pages, so the budget is the worker's to apply (ADR 4171).
    pub(in crate::protocol) const MEMO_BUDGET: u8 = 61;
    // A CRL or an OCSP response a host fetched from a location the worker named. It crosses for
    // `POLICY_COPY`'s reason: the host holds the network, and the worker holds the signatures whose
    // status it answers and is the only one that reads it (ADR 4201).
    pub(in crate::protocol) const REVOCATION_MATERIAL: u8 = 62;
    // What the worker holds of `REVOCATION_MATERIAL` written into the store by the save it starts:
    // the material is the worker's, so the request names nothing but the act (ADR 4215).
    pub(in crate::protocol) const SAVE_REVOCATION: u8 = 63;
    // The whole copy that a refused update offers (ADRs 4219 and 10241).
    pub(in crate::protocol) const SAVE_FRESH_COPY: u8 = 64;
    // ISO 19005's conversion, asked of the worker's policy: the target by the word `--archive`
    // names it with, and the profile's name. The conversion itself runs in
    // `quorra-transform-worker`, started by the window (ADR 4444).
    pub(in crate::protocol) const ARCHIVE: u8 = 65;
    // ISO 14289-1 section 7.2's language for what the reader types: crosses for `AUTHOR`'s
    // reason, the worker writing the update and the host holding the preference (ADR 4957).
    pub(in crate::protocol) const TYPING_LANGUAGE: u8 = 66;
    // RFC 0008 section 6.3's `ask`: the worker's viewer puts the one question per document, and a
    // `yes` hands the document a runner that asks the window's (ADRs 1616, 5397).
    pub(in crate::protocol) const SCRIPTS_ASK: u8 = 67;
    // `on` and `warn`: every document is handed a runner that asks the window's; what `warn` says
    // is the window's runner's to say (ADR 5397).
    pub(in crate::protocol) const SCRIPTS_RUN: u8 = 68;
    // The scripts' sequence budget, in whole milliseconds as a script run's wall crosses. It
    // crosses because the confined worker holds the view state that keeps the clock, and the host
    // is the only party that knows what its machine is for (ADR 7389).
    pub(in crate::protocol) const SEQUENCE_BUDGET: u8 = 69;
    // The host's word that a save's bytes are on disk, which is when the worker's viewer takes
    // the unsaved mark off (ADR 8415).
    pub(in crate::protocol) const WRITTEN: u8 = 70;
    // A file supplied to the document that asked for it, by name (ADR 9742).
    pub(in crate::protocol) const SUPPLY_FOR: u8 = 71;
    // The number of the question an answer is to, and the answer's own frame whole after it
    // (ADR 9837).
    pub(in crate::protocol) const IN_ANSWER_TO: u8 = 72;
    // The host's word that the document as the worker has it is on disk, among edits made again
    // (ADR 9937).
    pub(in crate::protocol) const ON_DISK: u8 = 73;
    // A document open again in the worker that replaces a dead one: whether it had been shown, and
    // the person's answer about its scripts (ADR 9939).
    pub(in crate::protocol) const REOPENED: u8 = 74;
    // The view turned, which nothing of the document is (ADR 11248).
    pub(in crate::protocol) const ROTATE_VIEW: u8 = 75;
    // The arrangement of a document that states none. It crosses because the confined worker holds
    // the viewer that lays the pages out, and only the host reads the reader's settings (ADR
    // 11241).
    pub(in crate::protocol) const LAYOUT_WHERE_UNSTATED: u8 = 76;
    /// `Command::BackTo`.
    pub(in crate::protocol) const BACK_TO: u8 = 77;
    /// `Command::TakeOut`.
    pub(in crate::protocol) const TAKE_OUT: u8 = 78;
    /// `Command::ShowChange`.
    pub(in crate::protocol) const SHOW_CHANGE: u8 = 79;
    // An earlier state of an open document, by its place among them (ADR 11332).
    pub(in crate::protocol) const OPEN_EARLIER_STATE: u8 = 80;
    /// `Command::ShowComment`.
    pub(in crate::protocol) const SHOW_COMMENT: u8 = 81;
    /// `Command::DrawPale`.
    pub(in crate::protocol) const DRAW_PALE: u8 = 82;
    /// `Command::AsSigned`.
    pub(in crate::protocol) const AS_SIGNED: u8 = 83;
    /// `Command::OpensElsewhere`.
    pub(in crate::protocol) const OPENS_ELSEWHERE: u8 = 84;
    /// `Command::ReachedBy`.
    pub(in crate::protocol) const REACHED_BY: u8 = 85;
}

/// How [`Command::Open`]'s document is held, on the wire.
mod open_kind {
    /// The bytes follow, whole.
    pub(in crate::protocol) const BYTES: u8 = 0;
    /// The file's length follows, and its descriptor rides beside the frame (ADR 0812).
    pub(in crate::protocol) const ON_DISK: u8 = 1;
}

/// A descriptor as the sender holds it while the frame it rides beside is written.
pub(crate) type SentDescriptor<'a> = confined_transport::SentDescriptor<'a>;

/// A descriptor as the receiver holds it: the kernel's duplicate, owned.
pub(crate) type ReceivedDescriptor = confined_transport::link::ReceivedDescriptor;

/// Whether a document crosses as its descriptor rather than as its bytes.
///
/// One predicate for the two halves of the encoder — [`encode_command`]'s tag and
/// [`command_descriptor`]'s answer — so that they cannot disagree. A file on disk crosses as a
/// descriptor wherever the platform can pass one; elsewhere it crosses whole, read into memory,
/// and [`encode_command`] says so by name where there is no room to read it.
fn crosses_as_descriptor(bytes: &pdf_syntax::FileBytes) -> bool {
    cfg!(unix) && bytes.is_on_disk()
}

/// What rides beside an encoded command: the document's open file, where it opens one on disk.
///
/// `None` for every other command and for a document held in memory. The transport sends it
/// with the frame's header (`SCM_RIGHTS`, ADR 0812), and the receiving side takes it back out
/// in [`decode_command_holding`].
pub(crate) fn command_descriptor(command: &Command) -> Option<SentDescriptor<'_>> {
    match command {
        #[cfg(unix)]
        Command::Open { bytes, .. } if crosses_as_descriptor(bytes) => bytes.descriptor(),
        _ => None,
    }
}

/// The document a descriptor beside the frame opens, at the length the host stated.
#[cfg(unix)]
fn document_from_descriptor(
    descriptors: &mut Vec<ReceivedDescriptor>,
    length: u64,
) -> Result<pdf_syntax::FileBytes, ProtocolError> {
    if descriptors.is_empty() {
        return Err(ProtocolError::NoDescriptor {
            what: "a document on disk",
        });
    }
    // The first, because a frame carries one document and the sender attaches it to the
    // header; anything after it is nobody's and the caller closes it.
    let descriptor = descriptors.remove(0);
    // `from_handle` refuses only a length this process cannot address (its `# Errors`).
    pdf_syntax::FileBytes::from_handle(std::fs::File::from(descriptor), length).map_err(|_| {
        ProtocolError::Unbuildable {
            what: "a document on disk",
            why: "its stated length is more than this process can address",
        }
    })
}

/// On a platform that passes no descriptor, none can have arrived.
#[cfg(not(unix))]
fn document_from_descriptor(
    _descriptors: &mut Vec<ReceivedDescriptor>,
    _length: u64,
) -> Result<pdf_syntax::FileBytes, ProtocolError> {
    Err(ProtocolError::NoDescriptor {
        what: "a document on disk",
    })
}

/// Encodes one command.
///
/// # Errors
///
/// [`Uncarried`] for [`Command::RenderReady`], which the confined process answers itself.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per variant of a `viewer-core` enum, and the count is that enum's. Splitting it would put half the vocabulary in another function and lose the property the whole module rests on: the compiler naming the variant nobody handled"
)]
pub(crate) fn encode_command(command: &Command) -> Result<Vec<u8>, Uncarried> {
    use command_kind as k;

    let mut writer = Writer::new();
    match command {
        Command::Open {
            id,
            bytes,
            password,
            fragment,
        } => {
            writer.u8(k::OPEN).document(*id);
            // **A file on disk crosses as its descriptor and its length, and bytes in memory
            // cross as bytes** (ADR 0812). The confined process has no file system, and it
            // needs none for a file somebody else opened: the host sends the open file's
            // descriptor beside this frame with `SCM_RIGHTS` — [`command_descriptor`] is what
            // rides beside these bytes — and the worker holds the same open file, reading it
            // where the document's offsets point through `pread64`, the one system call the
            // filter admits on it. The length crosses here because the worker cannot ask for
            // it: `fstat` is not on the allow-list, deliberately. Bytes in memory are what a
            // test hands over and what §7.11.4's extracted file is handed straight back as,
            // and those still cross whole.
            if crosses_as_descriptor(bytes) {
                writer.u8(open_kind::ON_DISK).u64(as_u64(bytes.len()));
            } else {
                // `whole` refuses only `NoRoom`, which this reason names; its length is not
                // carried because `Uncarried`'s words are static.
                let whole = bytes.whole().map_err(|_| Uncarried {
                    message: "Command::Open",
                    reason: "the document is on disk on a platform that passes no descriptor, \
                             so it crosses whole, and this process could not find room to read \
                             it whole",
                    cause: None,
                })?;
                writer.u8(open_kind::BYTES).bytes(whole);
            }
            writer
                .option_str(password.as_ref().map(viewer_core::Secret::reveal))
                .option_str(fragment.as_deref());
        }
        Command::Tick { millis } => {
            writer.u8(k::TICK).u32(*millis);
        }
        Command::MemoBudget(bytes) => {
            writer.u8(k::MEMO_BUDGET).usize(*bytes);
        }
        Command::SequenceBudget(budget) => {
            // Past `u64::MAX` milliseconds is past any run, so it crosses as the largest.
            let millis = u64::try_from(budget.as_millis()).unwrap_or(u64::MAX);
            writer.u8(k::SEQUENCE_BUDGET).u64(millis);
        }
        Command::Keys(keys) => {
            writer.u8(k::KEYS).u8(u8::from(keys.shift)
                | u8::from(keys.modifier) << 1
                | u8::from(keys.arrows) << 2);
        }
        Command::Close(document) => {
            writer.u8(k::CLOSE).document(*document);
        }
        Command::Focus(document) => {
            writer.u8(k::FOCUS).document(*document);
        }
        Command::Resize {
            width,
            height,
            scale,
        } => {
            writer.u8(k::RESIZE).u32(*width).u32(*height).f32(*scale);
        }
        Command::GoTo(target) => {
            writer.u8(k::GO_TO);
            encode_page_target(&mut writer, *target);
        }
        Command::Zoom { zoom, at } => {
            writer.u8(k::ZOOM);
            encode_zoom(&mut writer, *zoom);
            match at {
                Some(point) => {
                    writer.u8(1).point(*point);
                }
                None => {
                    writer.u8(0);
                }
            }
        }
        Command::Scroll { dx, dy } => {
            writer.u8(k::SCROLL).f32(*dx).f32(*dy);
        }
        Command::View(view) => {
            writer.u8(k::VIEW);
            encode_viewing(&mut writer, *view);
        }
        Command::History(way) => {
            writer.u8(k::HISTORY).u8(match way {
                Retrace::Back => 0,
                Retrace::Forward => 1,
            });
        }
        // A scope, then one byte per operation in `RestrictionPolicy::OPERATIONS`'s order, which
        // is the one order the wire, the C ABI and a command line all enumerate a policy in (ADR
        // 1144). The document's scope spells *no departure* as a fifth value rather than as a
        // shorter frame, so that the bytes are read the same way whichever scope sent them
        // (ADR 1145).
        Command::Restrict(scope) => {
            writer.u8(k::RESTRICT);
            let level = |level| match level {
                RestrictionLevel::On => 0,
                RestrictionLevel::Off => 1,
                RestrictionLevel::Ask => 2,
                RestrictionLevel::Warn => 3,
            };
            match scope {
                RestrictionScope::Window(policy) => {
                    writer.u8(0);
                    for operation in RestrictionPolicy::OPERATIONS {
                        writer.u8(level(policy.level(operation)));
                    }
                }
                RestrictionScope::Document(departures) => {
                    writer.u8(1);
                    for operation in RestrictionPolicy::OPERATIONS {
                        writer.u8(departures.level(operation).map_or(NO_DEPARTURE, level));
                    }
                }
            }
        }
        Command::Copy => {
            writer.u8(k::COPY);
        }
        Command::Answer { document, proceed } => {
            writer.u8(k::ANSWER).document(*document).bool(*proceed);
        }
        // §12.8.1's third question crosses for the reason every other policy does, and for a
        // sharper one of its own: the confined process is where a certification path is built, and
        // a *document* that could name its own anchors would be vouching for itself — which is the
        // one thing a trust store exists to prevent. So the anchors come from outside the
        // confinement, from the party that read them off a disk (ADR 1039, ADR 1076).
        Command::Trust(policy) => {
            writer
                .u8(k::TRUST)
                .u8(match policy.acceptance {
                    Acceptance::UnknownRevocationAccepted => 1,
                    // `RevocationMustBeGood`, and every variant added later: an acceptance this
                    // encoder does not know crosses as the conservative one, which is the
                    // direction a policy value is safe to be wrong in.
                    _ => 0,
                })
                .i64(policy.anchors.at().unix_seconds())
                .str(policy.anchors.source())
                .u32(u32::try_from(policy.anchors.len()).unwrap_or(u32::MAX));
            for (name, der) in policy.anchors.certificates() {
                writer.str(name).bytes(der);
            }
            // The trusted lists cross as the anchors do, for the anchors' reason: read off a disk
            // outside the confinement, and never named by a document (ADR 2834).
            writer
                .str(policy.lists.source())
                .u32(u32::try_from(policy.lists.lists().len()).unwrap_or(u32::MAX));
            for (name, octets) in policy.lists.lists() {
                writer.str(name).bytes(octets);
            }
            // ETSI TS 119 172-4 clause 4.1's rule set crosses with the lists it is applied to: a
            // host's choice the worker could not otherwise know (ADR 4003). A set this encoder
            // does not know crosses as the default, whose freshness of zero is the stricter.
            writer.u8(match policy.lists.rules() {
                Rules::RealTimeRequired => 1,
                _ => 0,
            });
            // ETSI TS 119 312's constraint (ADR 4011): a constraint this encoder does not know
            // crosses as the default, which withholds the word and is the stricter.
            writer.u8(match policy.suites {
                SuiteConstraint::PhasedOutAccepted => 1,
                _ => 0,
            });
        }
        // §8.10.4's target documents. Named as well as carried, because a refusal the worker
        // raises has to say *which* file it was about in the words the host used for it.
        // §7.6.5.1's reader identity crosses whole, for `TRUST`'s reason: the worker opens the
        // envelope where the document is, and the bytes were read on the host's side of the
        // confinement. The frame's buffer is not cleared afterwards, as a password's is not.
        Command::Recipient(key) => {
            writer.u8(k::RECIPIENT).bool(key.is_some());
            if let Some(key) = key {
                writer.bytes(key.certificate()).bytes(key.reveal_key());
            }
        }
        Command::References(files) => {
            writer
                .u8(k::REFERENCE_FILES)
                .str(&files.source)
                .u32(u32::try_from(files.files.len()).unwrap_or(u32::MAX));
            for (name, bytes) in &files.files {
                writer.str(name).bytes(bytes);
            }
        }
        // §8.11.4.4's answers about the reader. Three lists because Table 100's `/Type` decides
        // what the names beside it mean, so they may not be flattened into one.
        Command::Audience(audience) => {
            writer.u8(k::AUDIENCE);
            for names in [
                &audience.reader.individual,
                &audience.reader.title,
                &audience.reader.organisation,
            ] {
                writer.u32(u32::try_from(names.len()).unwrap_or(u32::MAX));
                for name in names {
                    writer.str(name);
                }
            }
            // An absent language is not an empty one: §14.9.2.2 gives the empty tag a meaning.
            writer
                .u8(u8::from(audience.language.is_some()))
                .str(audience.language.as_deref().unwrap_or_default());
        }
        // Table 166's `/M`, field by field rather than as §7.9.4's string: the string's grammar
        // is four digits of year and this type's is an `i32`, so spelling it here would be a
        // second encoding with a narrower range than the value it carries. An unstated zone is
        // not `Z`, which `pdf_syntax::Date` keeps apart for §7.9.4's own reason.
        Command::Clock(at) => {
            writer.u8(k::CLOCK).bool(at.is_some());
            let at = at.unwrap_or(pdf_syntax::Date {
                year: 0,
                month: 1,
                day: 1,
                hour: 0,
                minute: 0,
                second: 0,
                offset: None,
            });
            writer
                .i64(i64::from(at.year))
                .u8(at.month)
                .u8(at.day)
                .u8(at.hour)
                .u8(at.minute)
                .u8(at.second)
                .bool(at.offset.is_some())
                .i64(i64::from(at.offset.unwrap_or_default()));
        }
        // §10.8.3's simulation: one bit, because the preference has two states and the algorithm
        // is the worker's — it holds the document and therefore every colour on the page.
        Command::Beside(name) => match name {
            Some(name) => {
                writer.u8(k::BESIDE).u8(1).document(*name);
            }
            None => {
                writer.u8(k::BESIDE).u8(0);
            }
        },
        Command::Author(name) => {
            writer
                .u8(k::AUTHOR)
                .bool(name.is_some())
                .str(name.as_deref().unwrap_or_default());
        }
        Command::TypingLanguage(language) => {
            writer.u8(k::TYPING_LANGUAGE).str(
                language
                    .as_ref()
                    .map_or("", pdf_model::view::LanguageTag::as_str),
            );
        }
        Command::Separations(simulate) => {
            writer.u8(k::SEPARATIONS).bool(*simulate);
        }
        Command::Guidelines(shown) => {
            writer.u8(k::GUIDELINES).bool(*shown);
        }
        Command::NullFontSubstitute(substitute) => {
            writer.u8(k::NULL_FONT_SUBSTITUTE).bool(*substitute);
        }
        Command::PlaysHere(plays) => {
            writer.u8(k::PLAYS_HERE).bool(*plays);
        }
        Command::ShowsVideoHere(shows) => {
            writer.u8(k::SHOWS_VIDEO_HERE).bool(*shows);
        }
        Command::OpensMediaWindows(screens) => {
            writer
                .u8(k::OPENS_MEDIA_WINDOWS)
                .bool(screens.windows)
                .bool(screens.placed);
            for finds in screens.monitors {
                writer.bool(finds);
            }
        }
        Command::PlayingIn { document, screen } => {
            writer.u8(k::PLAYING_IN).document(*document);
            super::event::write_screen(&mut writer, screen.as_ref());
        }
        Command::InHand {
            document,
            annotation,
            in_hand,
        } => {
            writer
                .u8(k::IN_HAND)
                .document(*document)
                .object(*annotation)
                .bool(*in_hand);
        }
        // Table 29's arrangement crosses for the reason every other policy value does: the
        // confined process is the one that decides which pages to interpret and where each of
        // them lands, and only the host knows what the person reading has chosen.
        Command::Layout(layout) => {
            writer.u8(k::LAYOUT).u8(panels::layout_code(*layout));
        }
        // The view's turn is added where a page is placed, and pages are placed in the confined
        // process (ADR 11248).
        Command::RotateView(asked) => {
            writer.u8(k::ROTATE_VIEW);
            encode_rotate_view(&mut writer, *asked);
        }
        Command::LayoutWhereUnstated(layout) => {
            writer
                .u8(k::LAYOUT_WHERE_UNSTATED)
                .u8(panels::layout_code(*layout));
        }
        // §12.4.4's mode crosses for the reason every other policy does: the confined process
        // holds the document and therefore §12.4.4.2's current navigation node, and whether a
        // presentation is running is a fact about a window on the other side of the pipe.
        Command::Present(mode) => {
            writer.u8(k::PRESENT).u8(match mode {
                PresentationMode::Off => 0,
                PresentationMode::On => 1,
            });
        }
        // §6.3.2.2's instruction crosses the confinement like every other policy: the confined
        // process interprets, so the party that draws the widgets has to tell it.
        Command::Delegate(appearances) => {
            writer.u8(k::DELEGATE).u8(match appearances {
                WidgetAppearances::Drawn => 0,
                WidgetAppearances::Delegated => 1,
                WidgetAppearances::Operated => 2,
            });
        }
        Command::Edit(edit) => {
            writer.u8(k::EDIT);
            encode_edit(&mut writer, edit);
        }
        Command::Undo => {
            writer.u8(k::UNDO);
        }
        Command::Redo => {
            writer.u8(k::REDO);
        }
        Command::BackTo(at) => {
            writer.u8(k::BACK_TO).u32(at.edits).u32(at.acts);
        }
        Command::TakeOut(at) => {
            writer.u8(k::TAKE_OUT).u32(at.edits).u32(at.acts);
        }
        Command::ShowChange(at) => {
            writer.u8(k::SHOW_CHANGE).u32(at.edits).u32(at.acts);
        }
        Command::ShowComment { annotation, page } => {
            writer.u8(k::SHOW_COMMENT).object(*annotation).usize(*page);
        }
        Command::DrawPale(annotations) => {
            writer.u8(k::DRAW_PALE);
            super::edit::encode_annotations(&mut writer, annotations);
        }
        Command::AsSigned(signature) => {
            writer.u8(k::AS_SIGNED).bool(signature.is_some());
            writer.usize(signature.unwrap_or_default());
        }
        Command::Extract { name } => {
            writer.u8(k::EXTRACT).str(name);
        }
        Command::OpenSignedRevision { id, of, signature } => {
            writer
                .u8(k::OPEN_SIGNED_REVISION)
                .document(*id)
                .document(*of)
                .usize(*signature);
        }
        Command::OpensElsewhere(name) => {
            writer.u8(k::OPENS_ELSEWHERE).document(*name);
        }
        Command::ReachedBy { id, link } => {
            writer.u8(k::REACHED_BY).document(*id);
            write_link(&mut writer, link)?;
        }
        Command::OpenEarlierState { id, of, state } => {
            writer
                .u8(k::OPEN_EARLIER_STATE)
                .document(*id)
                .document(*of)
                .usize(*state);
        }
        Command::Save => {
            writer.u8(k::SAVE);
        }
        Command::SaveRevocation => {
            writer.u8(k::SAVE_REVOCATION);
        }
        Command::Written { document, save } => {
            writer.u8(k::WRITTEN).document(*document).save(*save);
        }
        Command::OnDisk { document } => {
            writer.u8(k::ON_DISK).document(*document);
        }
        Command::SaveFreshCopy {
            document,
            protection,
        } => {
            writer.u8(k::SAVE_FRESH_COPY).document(*document);
            // ADR 4331: the copy's handler, and at revision 6 the two passwords typed for it,
            // which cross as `Command::Open`'s does and for its reason.
            match protection {
                viewer_core::CopyProtection::Carried => {
                    writer.u8(0);
                }
                viewer_core::CopyProtection::Revision6 {
                    user_password,
                    owner_password,
                } => {
                    writer
                        .u8(1)
                        .str(user_password.reveal())
                        .str(owner_password.reveal());
                }
            }
        }
        Command::Report => {
            writer.u8(k::REPORT);
        }
        Command::Select(selection) => {
            writer.u8(k::SELECT);
            match selection {
                Selection::All => {
                    writer.u8(0);
                }
                Selection::None => {
                    writer.u8(1);
                }
                Selection::Between { from, to } => {
                    writer.u8(2).point(*from).point(*to);
                }
            }
        }
        Command::Find(find) => {
            writer.u8(k::FIND);
            match find {
                Find::Start { needle, direction } => {
                    writer.u8(0).str(needle).u8(match direction {
                        FindDirection::Forward => 0,
                        FindDirection::Backward => 1,
                    });
                }
                Find::Continue => {
                    writer.u8(1);
                }
                Find::Show { page, range } => {
                    writer.u8(3).usize(*page).usize(range.0).usize(range.1);
                }
                Find::Stop => {
                    writer.u8(2);
                }
            }
        }
        Command::Focused(move_) => {
            writer.u8(k::FOCUSED).u8(match move_ {
                FocusMove::Next => 0,
                FocusMove::Previous => 1,
                FocusMove::None => 2,
            });
        }
        // How the host saw the commit crosses with it, since the worker's view state fires the
        // `exit` a choice list's commit reads it in (XFA 3.3 page 402; ADR 2755).
        Command::CommitField { field, by } => {
            writer.u8(k::COMMIT_FIELD);
            panels::encode_qualified(&mut writer, field);
            writer.u8(match by {
                Committing::Unstated => 0,
                Committing::Enter => 1,
            });
        }
        Command::CancelField { field } => {
            writer.u8(k::CANCEL_FIELD);
            panels::encode_qualified(&mut writer, field);
        }
        Command::OpeningList { field } => {
            writer.u8(k::OPENING_LIST);
            panels::encode_qualified(&mut writer, field);
        }
        Command::OpenedList { field } => {
            writer.u8(k::OPENED_LIST);
            panels::encode_qualified(&mut writer, field);
        }
        Command::Presented => {
            writer.u8(k::PRESENTED);
        }
        Command::Reopened {
            document,
            presented,
            scripts,
        } => {
            writer
                .u8(k::REOPENED)
                .document(*document)
                .bool(*presented)
                .bool(scripts.is_some())
                .bool(scripts.unwrap_or_default());
        }
        Command::Scripts(viewer_core::Scripting::Off) => {
            writer.u8(k::SCRIPTS_OFF);
        }
        Command::Oversize(oversize) => {
            writer.u8(k::OVERSIZE).u8(match oversize {
                viewer_core::Oversize::Refused => 0,
                viewer_core::Oversize::Listed => 1,
            });
        }
        Command::Scripts(viewer_core::Scripting::Ask(_)) => {
            writer.u8(k::SCRIPTS_ASK);
        }
        Command::Scripts(viewer_core::Scripting::Run(_)) => {
            writer.u8(k::SCRIPTS_RUN);
        }
        Command::AnswerScripts { document, proceed } => {
            writer
                .u8(k::ANSWER_SCRIPTS)
                .document(*document)
                .bool(*proceed);
        }
        Command::AnswerScript { document, answer } => {
            writer.u8(k::ANSWER_SCRIPT).document(*document);
            write_script_answer(&mut writer, answer);
        }
        Command::Activate(object) => {
            writer.u8(k::ACTIVATE).object(*object);
        }
        Command::SetGroup { group, on } => {
            writer.u8(k::SET_GROUP).object(*group).bool(*on);
        }
        Command::Pointer { at, action } => {
            writer.u8(k::POINTER).point(*at).u8(match action {
                PointerAction::Moved => 0,
                PointerAction::Pressed => 1,
                PointerAction::Dragged => 2,
                PointerAction::Released => 3,
            });
        }
        Command::Supply { purpose, bytes } => {
            writer.u8(k::SUPPLY);
            encode_supplied(&mut writer, *purpose, bytes.as_deref());
        }
        // The document is named because the answer may be given after another took the front (ADR
        // 9742).
        Command::SupplyFor {
            document,
            purpose,
            bytes,
        } => {
            writer.u8(k::SUPPLY_FOR).document(*document);
            encode_supplied(&mut writer, *purpose, bytes.as_deref());
        }
        // Table 194's percentages are of the media's dimensions and the scale is pixels per unit,
        // so all five numbers are the sender's and none is derived on this side.
        Command::Print(printing) => {
            let (tag, sheet) = match printing {
                viewer_core::Printing::Hidden { annotation, hidden } => {
                    writer.u8(k::PRINT).u8(4).object(*annotation).bool(*hidden);
                    return Ok(writer.finish());
                }
                viewer_core::Printing::Start(sheet) => (1, Some(sheet)),
                viewer_core::Printing::Paper(sheet) => (2, Some(sheet)),
                viewer_core::Printing::Finish => (0, None),
                viewer_core::Printing::OntoPress => (3, None),
            };
            writer.u8(k::PRINT).u8(tag);
            if let Some(sheet) = sheet {
                // Table 193's "not known" crosses as its own byte rather than as a rectangle of
                // no extent, because the two are different answers: one says the media box
                // stands in, and the other would place a watermark at a percentage of nothing.
                match sheet.media {
                    Some(media) => {
                        writer.u8(1);
                        for corner in media {
                            writer.f32(corner);
                        }
                    }
                    None => {
                        writer.u8(0);
                    }
                }
                writer.f32(sheet.scale);
                // §12.5.6.22's matrix B, as much of it as this program produces: what the page is
                // scaled by onto that media. A separate number from the resolution above and
                // never derived from it — one is pixels per unit and the other is the page's own
                // placement (ADR 1204).
                writer.f32(sheet.page_scale);
            }
        }
        Command::Archive(asked) => {
            writer
                .u8(k::ARCHIVE)
                .str(&super::archiving_word(asked.target))
                .str(&asked.profile);
        }
        // §12.7.8's form data a server answered with, crossing to the worker that holds the form
        // it is imported into (ADR 2076). The URL crosses as the sentence's source, and the format
        // as the host read it off the answer — the worker parses the bytes, this side never does.
        Command::Respond {
            document,
            answers,
            source,
            format,
            bytes,
        } => {
            writer
                .u8(k::RESPOND)
                .document(*document)
                .u8(match answers {
                    Answered::Submission => 0,
                    Answered::Import => 1,
                })
                .str(source)
                .u8(match format {
                    DataFormat::Fdf => 0,
                    DataFormat::Xfdf => 1,
                    DataFormat::Other => 2,
                })
                .bytes(bytes);
        }
        // A signature policy's copy, crossing to the worker that holds the signature it is enforced
        // for (ADR 2624): the published entry as the event carried it, and the octets unread.
        Command::PolicyCopy {
            document,
            policy,
            copy,
        } => {
            writer.u8(k::POLICY_COPY).document(*document);
            super::published_policy::write_published(&mut writer, policy);
            writer.bytes(copy);
        }
        Command::RevocationMaterial {
            document,
            url,
            material,
        } => {
            writer
                .u8(k::REVOCATION_MATERIAL)
                .document(*document)
                .str(url)
                .bytes(material);
        }
        Command::InAnswerTo { question, answer } => {
            // The answer is a frame of its own, so its fields are stated once; one inside another
            // is refused by the reader, so nothing here nests.
            writer
                .u8(k::IN_ANSWER_TO)
                .u64(question.get())
                .bytes(&encode_command(answer)?);
        }
        Command::Unanswered { document } => {
            writer.u8(k::UNANSWERED).document(*document);
        }
        Command::Declined {
            document,
            page,
            declined,
        } => {
            writer
                .u8(k::DECLINED)
                .document(*document)
                .usize(*page)
                .usize(declined.len());
            for decline in declined {
                writer.str(&decline.condition).str(&decline.sentence);
            }
        }
        Command::RenderReady { .. } => {
            return Err(Uncarried {
                message: "Command::RenderReady",
                reason: "the confined process holds the rasteriser, so a render request never \
                         leaves it and the answer to one never comes back in",
                cause: None,
            });
        }
    }
    Ok(writer.finish())
}

/// Reads one command.
///
/// # Errors
///
/// [`ProtocolError`] where a field is truncated, a discriminant is not one this build defines,
/// or bytes are left over.
pub(crate) fn decode_command(bytes: &[u8]) -> Result<Command, ProtocolError> {
    decode_command_holding(bytes, &mut Vec::new())
}

/// Reads one command, taking the document's descriptor from what arrived beside the frame.
///
/// **The descriptor is consumed here and nowhere else**, so a caller that reads a frame with
/// descriptors beside it and decodes it through this function is left holding exactly the ones
/// no command claimed — which it closes, because a descriptor nobody asked for is not a thing a
/// confined process should keep (ADR 0812). [`decode_command`] is this with nothing beside the
/// bytes, which is what a fuzz target and a test hand over.
///
/// # Errors
///
/// [`ProtocolError`] as [`decode_command`], and [`ProtocolError::NoDescriptor`] where the
/// command opens a file on disk and no descriptor arrived with it.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per variant of a `viewer-core` enum, and the count is that enum's. Splitting it would put half the vocabulary in another function and lose the property the whole module rests on: the compiler naming the variant nobody handled"
)]
pub(crate) fn decode_command_holding(
    bytes: &[u8],
    descriptors: &mut Vec<ReceivedDescriptor>,
) -> Result<Command, ProtocolError> {
    use command_kind as k;

    let mut reader = Reader::new(bytes);
    let what = "a command";
    let command = match reader.u8(what)? {
        k::OPEN => Command::Open {
            id: reader.document(what)?,
            bytes: match reader.u8("how a document is held")? {
                open_kind::BYTES => reader.owned_bytes("a document's bytes")?.into(),
                open_kind::ON_DISK => {
                    let length = reader.u64("a document's length on disk")?;
                    document_from_descriptor(descriptors, length)?
                }
                value => {
                    return Err(ProtocolError::Unrecognised {
                        what: "how a document is held",
                        value: u32::from(value),
                    });
                }
            },
            password: reader.option_string("a password")?.map(Into::into),
            fragment: reader.option_string("a fragment identifier")?,
        },
        k::TICK => Command::Tick {
            millis: reader.u32("a tick")?,
        },
        k::MEMO_BUDGET => Command::MemoBudget(reader.usize("a memo budget")?),
        k::SEQUENCE_BUDGET => Command::SequenceBudget(std::time::Duration::from_millis(
            reader.u64("a sequence budget")?,
        )),
        k::KEYS => {
            let held = reader.u8("the keys")?;
            Command::Keys(pdf_model::view::Keys {
                shift: held & 1 != 0,
                modifier: held & 2 != 0,
                arrows: held & 4 != 0,
            })
        }
        k::CLOSE => Command::Close(reader.document(what)?),
        k::FOCUS => Command::Focus(reader.document(what)?),
        k::RESIZE => Command::Resize {
            width: reader.u32("a viewport width")?,
            height: reader.u32("a viewport height")?,
            scale: reader.f32("a display scale")?,
        },
        k::GO_TO => Command::GoTo(decode_page_target(&mut reader)?),
        k::ZOOM => {
            let zoom = decode_zoom(&mut reader)?;
            let at = if reader.bool("a zoom's anchor")? {
                Some(reader.point("a zoom's anchor")?)
            } else {
                None
            };
            Command::Zoom { zoom, at }
        }
        k::SCROLL => Command::Scroll {
            dx: reader.f32("a scroll")?,
            dy: reader.f32("a scroll")?,
        },
        k::VIEW => Command::View(decode_viewing(&mut reader)?),
        k::HISTORY => Command::History(match reader.u8("a step along the history")? {
            0 => Retrace::Back,
            1 => Retrace::Forward,
            value => {
                return Err(ProtocolError::Unrecognised {
                    what: "a step along the history",
                    value: u32::from(value),
                });
            }
        }),
        k::LAYOUT => Command::Layout(panels::layout_of(reader.u8("a page layout")?)?),
        k::ROTATE_VIEW => Command::RotateView(decode_rotate_view(&mut reader)?),
        k::LAYOUT_WHERE_UNSTATED => Command::LayoutWhereUnstated(panels::layout_of(
            reader.u8("the page layout where none is stated")?,
        )?),
        k::ANSWER => Command::Answer {
            document: reader.document(what)?,
            proceed: reader.bool("an answer")?,
        },
        k::TRUST => {
            let acceptance = match reader.u8("a revocation acceptance")? {
                0 => Acceptance::RevocationMustBeGood,
                1 => Acceptance::UnknownRevocationAccepted,
                other => {
                    return Err(ProtocolError::Unrecognised {
                        what: "a revocation acceptance",
                        value: u32::from(other),
                    });
                }
            };
            let at = pdf_signature::x509::Instant::from_unix_seconds(reader.i64("an instant")?);
            let source = reader.string("the anchors' source")?;
            let count = reader.u32("a trust anchor count")?;
            let certificates = named_files(&mut reader, "a trust anchor", count)?;
            let lists_source = reader.string("the trusted lists' source")?;
            let count = reader.u32("a trusted list count")?;
            let lists = named_files(&mut reader, "a trusted list", count)?;
            let rules = match reader.u8("an applicability rule set")? {
                0 => Rules::RealTimeNotRequired,
                1 => Rules::RealTimeRequired,
                other => {
                    return Err(ProtocolError::Unrecognised {
                        what: "an applicability rule set",
                        value: u32::from(other),
                    });
                }
            };
            let suites = match reader.u8("a cryptographic suite constraint")? {
                0 => SuiteConstraint::PhasedOutWithheld,
                1 => SuiteConstraint::PhasedOutAccepted,
                other => {
                    return Err(ProtocolError::Unrecognised {
                        what: "a cryptographic suite constraint",
                        value: u32::from(other),
                    });
                }
            };
            Command::Trust(TrustPolicy {
                anchors: pdf_signature::trust::Supply::of(certificates, source, at),
                acceptance,
                lists: pdf_signature::trusted_list::Lists::of(lists, lists_source).under(rules),
                suites,
            })
        }
        k::RECIPIENT => Command::Recipient(if reader.bool("whether a recipient key is held")? {
            let certificate = reader.owned_bytes("a recipient's certificate")?;
            Some(viewer_core::RecipientSecret::new(
                certificate,
                reader.owned_bytes("a recipient's private key")?,
            ))
        } else {
            None
        }),
        k::REFERENCE_FILES => {
            let source = reader.string("the reference files' source")?;
            let count = reader.u32("a reference file count")?;
            let files = named_files(&mut reader, "a reference file", count)?;
            Command::References(viewer_core::ReferenceFiles { files, source })
        }
        k::AUDIENCE => {
            let mut lists: [Vec<String>; 3] = [Vec::new(), Vec::new(), Vec::new()];
            for names in &mut lists {
                let what = "a reader's name";
                let count = as_count(what, reader.u32("a reader name count")?)?;
                *names = reader.collected(what, count, Element::of::<String>(), |reader| {
                    reader.string(what)
                })?;
            }
            let [individual, title, organisation] = lists;
            let stated = reader.u8("whether a language was stated")? != 0;
            let language = reader.string("the interface language")?;
            Command::Audience(pdf_model::optional_content::Audience {
                reader: pdf_model::optional_content::Reader {
                    individual,
                    title,
                    organisation,
                },
                language: stated.then_some(language),
            })
        }
        k::CLOCK => {
            let stated = reader.bool("whether a modification date was stated")?;
            let year = reader.i64("a modification date's year")?;
            // An `i64` fails to be an `i32` one way, past its width; the value's magnitude is
            // carried where the field's `u32` holds it.
            let year = i32::try_from(year).map_err(|_| ProtocolError::Unrecognised {
                what: "a modification date's year",
                value: u32::try_from(year.unsigned_abs()).unwrap_or(u32::MAX),
            })?;
            let month = reader.u8("a modification date's month")?;
            let day = reader.u8("a modification date's day")?;
            let hour = reader.u8("a modification date's hour")?;
            let minute = reader.u8("a modification date's minute")?;
            let second = reader.u8("a modification date's second")?;
            let zoned = reader.bool("whether a modification date states a zone")?;
            let offset = reader.i64("a modification date's zone offset")?;
            // As the year: past an `i16`'s width is the one refusal.
            let offset = i16::try_from(offset).map_err(|_| ProtocolError::Unrecognised {
                what: "a modification date's zone offset",
                value: u32::try_from(offset.unsigned_abs()).unwrap_or(u32::MAX),
            })?;
            Command::Clock(stated.then_some(pdf_syntax::Date {
                year,
                month,
                day,
                hour,
                minute,
                second,
                offset: zoned.then_some(offset),
            }))
        }
        k::AUTHOR => {
            let stated = reader.bool("whether an annotation author is stated")?;
            let name = reader.string("the annotation author")?;
            Command::Author(stated.then_some(name))
        }
        // The empty text is §14.9.2.2's own "language is unknown", which is stating none; a tag of
        // the wrong shape is no host's preference and refused as the value it is not.
        // `NotALanguageTag` has one cause, which `why` names; its text is the host's own.
        k::TYPING_LANGUAGE => Command::TypingLanguage(
            pdf_model::view::LanguageTag::stated(&reader.string("the typing language")?).map_err(
                |_| ProtocolError::Unbuildable {
                    what: "the typing language",
                    why: "it is not a BCP 47 language tag's shape (ISO 32000-2 §14.9.2.2)",
                },
            )?,
        ),
        k::SEPARATIONS => Command::Separations(reader.bool("whether separations are simulated")?),
        k::GUIDELINES => Command::Guidelines(reader.bool("whether guidelines are shown")?),
        k::NULL_FONT_SUBSTITUTE => Command::NullFontSubstitute(
            reader.bool("whether a null /Font entry is drawn in a substitute")?,
        ),
        k::PLAYS_HERE => {
            Command::PlaysHere(reader.bool("whether the host plays a WAVE clip itself")?)
        }
        k::SHOWS_VIDEO_HERE => {
            Command::ShowsVideoHere(reader.bool("whether the host shows a video clip itself")?)
        }
        k::OPENS_MEDIA_WINDOWS => {
            let windows = reader.bool("whether the host opens a window for a clip")?;
            let placed = reader.bool("whether the host places a floating window")?;
            let mut monitors = [false; 7];
            for finds in &mut monitors {
                *finds = reader.bool("whether the host finds a Table 304 monitor")?;
            }
            Command::OpensMediaWindows(pdf_model::media::Screens {
                windows,
                placed,
                monitors,
            })
        }
        k::PLAYING_IN => Command::PlayingIn {
            document: reader.document("the document a sound plays in")?,
            screen: super::event::read_screen(&mut reader)?,
        },
        k::IN_HAND => Command::InHand {
            document: reader.document("the document a clip in hand belongs to")?,
            annotation: reader.object("the annotation a clip in hand is associated with")?,
            in_hand: reader.bool("whether a player holds the clip")?,
        },
        k::BESIDE => Command::Beside(match reader.u8("a reserved name")? {
            0 => None,
            1 => Some(reader.document(what)?),
            value => {
                return Err(ProtocolError::Unrecognised {
                    what: "a reserved name",
                    value: u32::from(value),
                });
            }
        }),
        k::PRINT => {
            let tag = reader.u8("which end of a print operation")?;
            if tag == 0 {
                Command::Print(viewer_core::Printing::Finish)
            } else if tag == 3 {
                Command::Print(viewer_core::Printing::OntoPress)
            } else if tag == 4 {
                Command::Print(viewer_core::Printing::Hidden {
                    annotation: reader.object("an annotation of a print")?,
                    hidden: reader.bool("whether a print hides it")?,
                })
            } else {
                let media = match reader.u8("whether the target media is known")? {
                    0 => None,
                    1 => {
                        let mut media = [0.0_f32; 4];
                        for corner in &mut media {
                            *corner = reader.f32("a sheet's corner")?;
                        }
                        Some(media)
                    }
                    value => {
                        return Err(ProtocolError::Unrecognised {
                            what: "whether the target media is known",
                            value: u32::from(value),
                        });
                    }
                };
                let scale = reader.f32("a print resolution")?;
                let page_scale = reader.f32("a page's scale on the media")?;
                // A scale that is not a finite positive number is a target nobody could
                // rasterise, and the worker is the untrusted side of a wire whose sender it does
                // not choose. `TargetSpec::for_page` would refuse it too, one page at a time and
                // as though the document were at fault.
                if !scale.is_finite()
                    || scale <= 0.0
                    || !page_scale.is_finite()
                    || page_scale <= 0.0
                    || !media.iter().flatten().all(|corner| corner.is_finite())
                {
                    return Err(ProtocolError::Unbuildable {
                        what: "a print sheet",
                        why: "a corner, a resolution or a placement that is not a finite number",
                    });
                }
                let sheet = viewer_core::Sheet {
                    media,
                    scale,
                    page_scale,
                };
                match tag {
                    1 => Command::Print(viewer_core::Printing::Start(sheet)),
                    2 => Command::Print(viewer_core::Printing::Paper(sheet)),
                    value => {
                        return Err(ProtocolError::Unrecognised {
                            what: "which end of a print operation",
                            value: u32::from(value),
                        });
                    }
                }
            }
        }
        k::RESTRICT => {
            let scope = reader.u8("a restriction scope")?;
            let mut levels = [None; RestrictionPolicy::OPERATIONS.len()];
            for level in &mut levels {
                *level = match reader.u8("a restriction level")? {
                    0 => Some(RestrictionLevel::On),
                    1 => Some(RestrictionLevel::Off),
                    2 => Some(RestrictionLevel::Ask),
                    3 => Some(RestrictionLevel::Warn),
                    NO_DEPARTURE if scope == 1 => None,
                    value => {
                        return Err(ProtocolError::Unrecognised {
                            what: "a restriction level",
                            value: u32::from(value),
                        });
                    }
                };
            }
            match scope {
                0 => {
                    let mut policy = RestrictionPolicy::default();
                    for (operation, level) in RestrictionPolicy::OPERATIONS.into_iter().zip(levels)
                    {
                        // Unreachable by construction: the arm above answers `None` only where
                        // the scope byte said 1, and this is the branch where it said 0.
                        if let Some(level) = level {
                            policy = policy.with(operation, level);
                        }
                    }
                    Command::Restrict(RestrictionScope::Window(policy))
                }
                1 => {
                    let mut departures = RestrictionOverride::NONE;
                    for (operation, level) in RestrictionPolicy::OPERATIONS.into_iter().zip(levels)
                    {
                        departures = departures.with(operation, level);
                    }
                    Command::Restrict(RestrictionScope::Document(departures))
                }
                value => {
                    return Err(ProtocolError::Unrecognised {
                        what: "a restriction scope",
                        value: u32::from(value),
                    });
                }
            }
        }
        k::COPY => Command::Copy,
        k::PRESENT => Command::Present(match reader.u8("a presentation mode")? {
            0 => PresentationMode::Off,
            1 => PresentationMode::On,
            value => {
                return Err(ProtocolError::Unrecognised {
                    what: "a presentation mode",
                    value: u32::from(value),
                });
            }
        }),
        k::DELEGATE => Command::Delegate(match reader.u8("a widget-appearance policy")? {
            0 => WidgetAppearances::Drawn,
            1 => WidgetAppearances::Delegated,
            2 => WidgetAppearances::Operated,
            value => {
                return Err(ProtocolError::Unrecognised {
                    what: "a widget-appearance policy",
                    value: u32::from(value),
                });
            }
        }),
        k::EDIT => Command::Edit(decode_edit(&mut reader)?),
        k::UNDO => Command::Undo,
        k::REDO => Command::Redo,
        k::BACK_TO => Command::BackTo(super::moment(&mut reader)?),
        k::TAKE_OUT => Command::TakeOut(super::moment(&mut reader)?),
        k::SHOW_CHANGE => Command::ShowChange(super::moment(&mut reader)?),
        k::SHOW_COMMENT => Command::ShowComment {
            annotation: reader.object("the comment shown")?,
            page: reader.usize("the page of the comment shown")?,
        },
        k::DRAW_PALE => Command::DrawPale(super::edit::decode_annotations(&mut reader)?),
        k::AS_SIGNED => {
            let is_one = reader.bool("whether a signature is named")?;
            let signature = reader.usize("a signature's place")?;
            Command::AsSigned(is_one.then_some(signature))
        }
        k::EXTRACT => Command::Extract {
            name: reader.string("an attachment's name")?,
        },
        k::SAVE => Command::Save,
        k::SAVE_REVOCATION => Command::SaveRevocation,
        k::ARCHIVE => Command::Archive(viewer_core::Archiving {
            target: super::archiving_target(&reader.string("an archive's target")?)?,
            profile: reader.string("an archive's profile")?,
        }),
        k::WRITTEN => Command::Written {
            document: reader.document("the document whose save was written")?,
            save: reader.save()?,
        },
        k::ON_DISK => Command::OnDisk {
            document: reader.document("the document whose work is on disk")?,
        },
        k::SAVE_FRESH_COPY => Command::SaveFreshCopy {
            document: reader.document("the document a copy was offered for")?,
            protection: match reader.u8("a copy's protection")? {
                0 => viewer_core::CopyProtection::Carried,
                1 => viewer_core::CopyProtection::Revision6 {
                    user_password: reader.string("a copy's user password")?.into(),
                    owner_password: reader.string("a copy's owner password")?.into(),
                },
                other => {
                    return Err(ProtocolError::Unrecognised {
                        what: "a copy's protection",
                        value: u32::from(other),
                    });
                }
            },
        },
        k::OPEN_SIGNED_REVISION => Command::OpenSignedRevision {
            id: reader.document("a signed revision's identity")?,
            of: reader.document("the document whose signature it is")?,
            signature: reader.usize("which signature")?,
        },
        k::OPEN_EARLIER_STATE => Command::OpenEarlierState {
            id: reader.document("an earlier state's identity")?,
            of: reader.document("the document whose state it is")?,
            state: reader.usize("which state")?,
        },
        k::OPENS_ELSEWHERE => Command::OpensElsewhere(reader.document(what)?),
        k::REACHED_BY => Command::ReachedBy {
            id: reader.document("the name a link's file opens under")?,
            link: Box::new(read_link(&mut reader)?),
        },
        k::REPORT => Command::Report,
        k::FIND => Command::Find(match reader.u8("a find step")? {
            0 => Find::Start {
                needle: reader.string("a search string")?,
                direction: match reader.u8("a search direction")? {
                    0 => FindDirection::Forward,
                    1 => FindDirection::Backward,
                    other => {
                        return Err(ProtocolError::Unrecognised {
                            what: "a search direction",
                            value: other.into(),
                        });
                    }
                },
            },
            1 => Find::Continue,
            2 => Find::Stop,
            3 => Find::Show {
                page: reader.usize("a find's page")?,
                range: (
                    reader.usize("where a find begins")?,
                    reader.usize("where a find ends")?,
                ),
            },
            other => {
                return Err(ProtocolError::Unrecognised {
                    what: "a find step",
                    value: other.into(),
                });
            }
        }),
        k::SELECT => Command::Select(match reader.u8("a selection")? {
            0 => Selection::All,
            1 => Selection::None,
            2 => Selection::Between {
                from: reader.point("where the marking of words begins")?,
                to: reader.point("where the marking of words ends")?,
            },
            value => {
                return Err(ProtocolError::Unrecognised {
                    what: "a selection",
                    value: u32::from(value),
                });
            }
        }),
        k::FOCUSED => Command::Focused(match reader.u8("a focus move")? {
            0 => FocusMove::Next,
            1 => FocusMove::Previous,
            2 => FocusMove::None,
            value => {
                return Err(ProtocolError::Unrecognised {
                    what: "a focus move",
                    value: u32::from(value),
                });
            }
        }),
        k::RESPOND => Command::Respond {
            document: reader.document(what)?,
            answers: match reader.u8("which request an answer answers")? {
                0 => Answered::Submission,
                1 => Answered::Import,
                value => {
                    return Err(ProtocolError::Unrecognised {
                        what: "which request an answer answers",
                        value: u32::from(value),
                    });
                }
            },
            source: reader.string("where an answer came from")?,
            format: match reader.u8("a form data format")? {
                0 => DataFormat::Fdf,
                1 => DataFormat::Xfdf,
                2 => DataFormat::Other,
                value => {
                    return Err(ProtocolError::Unrecognised {
                        what: "a form data format",
                        value: u32::from(value),
                    });
                }
            },
            bytes: reader.owned_bytes("an answer's body")?,
        },
        k::POLICY_COPY => Command::PolicyCopy {
            document: reader.document(what)?,
            policy: super::published_policy::read_published(&mut reader)?,
            copy: reader.owned_bytes("a signature policy's copy")?,
        },
        k::REVOCATION_MATERIAL => Command::RevocationMaterial {
            document: reader.document(what)?,
            url: reader.string("a revocation location")?,
            material: reader.owned_bytes("fetched revocation material")?,
        },
        k::IN_ANSWER_TO => {
            let question = viewer_core::QuestionNumber::new(reader.u64("a question's number")?);
            let answer = reader.bytes("an answer")?;
            // An answer answers one question. Read as deep as the bytes nest, a frame of nothing
            // but numbers would be a call for each on this process's stack.
            if answer.first() == Some(&k::IN_ANSWER_TO) {
                return Err(ProtocolError::Unrecognised {
                    what: "an answer inside an answer",
                    value: u32::from(k::IN_ANSWER_TO),
                });
            }
            decode_command(answer)?.in_answer_to(question)
        }
        k::UNANSWERED => Command::Unanswered {
            document: reader.document(what)?,
        },
        k::DECLINED => Command::Declined {
            document: reader.document(what)?,
            page: reader.usize("a page")?,
            declined: reader.list("what a draw declined", |reader| {
                Ok(viewer_core::Declined {
                    condition: reader.string("why a mark was declined")?,
                    sentence: reader.string("what was said of a declined mark")?,
                })
            })?,
        },
        k::COMMIT_FIELD => Command::CommitField {
            field: panels::decode_qualified(&mut reader)?,
            by: match reader.u8("how a field was committed")? {
                0 => Committing::Unstated,
                1 => Committing::Enter,
                value => {
                    return Err(ProtocolError::Unrecognised {
                        what: "how a field was committed",
                        value: u32::from(value),
                    });
                }
            },
        },
        k::CANCEL_FIELD => Command::CancelField {
            field: panels::decode_qualified(&mut reader)?,
        },
        k::OPENING_LIST => Command::OpeningList {
            field: panels::decode_qualified(&mut reader)?,
        },
        k::OPENED_LIST => Command::OpenedList {
            field: panels::decode_qualified(&mut reader)?,
        },
        k::PRESENTED => Command::Presented,
        k::REOPENED => Command::Reopened {
            document: reader.document("the document open again")?,
            presented: reader.bool("whether it was shown before")?,
            scripts: {
                let answered = reader.bool("whether its scripts were answered for")?;
                let proceed = reader.bool("the answer about its scripts")?;
                answered.then_some(proceed)
            },
        },
        k::SCRIPTS_OFF => Command::Scripts(viewer_core::Scripting::Off),
        k::SCRIPTS_ASK => {
            Command::Scripts(viewer_core::Scripting::Ask(crate::relay::Relays::new()))
        }
        k::SCRIPTS_RUN => {
            Command::Scripts(viewer_core::Scripting::Run(crate::relay::Relays::new()))
        }
        k::OVERSIZE => Command::Oversize(match reader.u8("what a page past the bound is")? {
            0 => viewer_core::Oversize::Refused,
            1 => viewer_core::Oversize::Listed,
            value => {
                return Err(ProtocolError::Unrecognised {
                    what: "what a page past the bound is",
                    value: u32::from(value),
                });
            }
        }),
        k::ANSWER_SCRIPTS => Command::AnswerScripts {
            document: reader.document(what)?,
            proceed: reader.bool("an answer")?,
        },
        k::ANSWER_SCRIPT => Command::AnswerScript {
            document: reader.document(what)?,
            answer: read_script_answer(&mut reader)?,
        },
        k::ACTIVATE => Command::Activate(reader.object("an object")?),
        k::SET_GROUP => Command::SetGroup {
            group: reader.object("an optional content group")?,
            on: reader.bool("a group's state")?,
        },
        k::POINTER => Command::Pointer {
            at: reader.point("a pointer position")?,
            action: match reader.u8("a pointer action")? {
                0 => PointerAction::Moved,
                1 => PointerAction::Pressed,
                2 => PointerAction::Dragged,
                3 => PointerAction::Released,
                value => {
                    return Err(ProtocolError::Unrecognised {
                        what: "a pointer action",
                        value: u32::from(value),
                    });
                }
            },
        },
        k::SUPPLY => {
            let (purpose, bytes) = decode_supplied(&mut reader)?;
            Command::Supply { purpose, bytes }
        }
        k::SUPPLY_FOR => {
            let document = reader.document(what)?;
            let (purpose, bytes) = decode_supplied(&mut reader)?;
            Command::SupplyFor {
                document,
                purpose,
                bytes,
            }
        }
        value => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: u32::from(value),
            });
        }
    };
    reader.end(what)?;
    Ok(command)
}

/// What a supplied file was wanted for and the file, or its absence: both supply commands' tail.
fn encode_supplied(writer: &mut Writer, purpose: Purpose, bytes: Option<&[u8]>) {
    writer.u8(match purpose {
        Purpose::ImportData => 0,
        Purpose::TargetRoot => 1,
        Purpose::RemoteDocument => 2,
        Purpose::NamedPage => 3,
        Purpose::ThreadDocument => 4,
        Purpose::LaunchDocument => 5,
    });
    match bytes {
        Some(bytes) => {
            writer.u8(1).bytes(bytes);
        }
        None => {
            writer.u8(0);
        }
    }
}

/// A `u32` count as this machine's.
fn as_count(what: &'static str, count: u32) -> Result<usize, ProtocolError> {
    usize::try_from(count).map_err(|_| ProtocolError::Unrecognised { what, value: count })
}

/// `count` of a host's files, each a name and its bytes.
fn named_files(
    reader: &mut Reader<'_>,
    what: &'static str,
    count: u32,
) -> Result<Vec<(String, Vec<u8>)>, ProtocolError> {
    let count = as_count(what, count)?;
    let counted = Element::of::<(String, Vec<u8>)>();
    reader.collected(what, count, counted, |reader| {
        Ok((reader.string(what)?, reader.owned_bytes(what)?))
    })
}

/// What [`encode_supplied`] wrote.
fn decode_supplied(reader: &mut Reader<'_>) -> Result<(Purpose, Option<Vec<u8>>), ProtocolError> {
    let purpose = match reader.u8("a purpose")? {
        0 => Purpose::ImportData,
        1 => Purpose::TargetRoot,
        2 => Purpose::RemoteDocument,
        3 => Purpose::NamedPage,
        4 => Purpose::ThreadDocument,
        5 => Purpose::LaunchDocument,
        value => {
            return Err(ProtocolError::Unrecognised {
                what: "a purpose",
                value: u32::from(value),
            });
        }
    };
    let bytes = if reader.bool("a supplied file")? {
        Some(reader.owned_bytes("a supplied file")?)
    } else {
        None
    };
    Ok((purpose, bytes))
}
