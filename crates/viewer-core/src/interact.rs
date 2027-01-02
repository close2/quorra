//! What a click does: §12.5.6.5's links, and the §12.6 actions behind them.
//!
//! The interesting half of "the mouse followed a link" is a clause. The pointer is four lines;
//! the rest is Table 176's activation region, §12.5.2's coordinate space, §7.7.3.3's rotation,
//! and the eleven actions of §12.6 this program performs — two of which change what the *current*
//! page draws, so a click may repaint without going anywhere.
//!
//! Everything here is a function of an open document and a point. Nothing here touches a screen,
//! a filesystem or a clock: what the caller must do about the result is an [`Outcome`], and the
//! two things this program cannot do itself — resolve a URI, read a file — leave as requests.

use std::sync::Arc;

use pdf_model::Pages;
use pdf_model::action::{
    Action, EmbeddedGoTo, ImportData, RemoteAct, RemoteGoTo, TargetRoot, ThreadJump, Trigger,
};
use pdf_model::navigation::Transition;
use pdf_model::submission::Click;
use pdf_model::view::{Pointer, Request};
use pdf_syntax::{Dictionary, Document, ObjectId};

use crate::awaited::{Requested, purpose_of};
use crate::command::Purpose;
use crate::open::{Open, Reached};
use crate::submitted::Submitted;

mod deprecated_media;
mod rich_media;

pub(crate) use deprecated_media::{exhibited, posters};
pub(crate) use rich_media::{
    in_hand as rich_media_in_hand, plays as rich_media_plays, presented as rich_media_presented,
};

/// One media request a chain of actions made, in the chain's order.
#[derive(Debug)]
pub(crate) enum MediaRequest {
    /// A clip to hand over or play, with the screen annotation a rendition action associates it
    /// with (Table 218's `/AN`, and whether `/OP` was 4).
    Play(Box<pdf_model::media::Clip>, Option<crate::Associated>),
    /// Table 218's `/OP` 1, 2 or 3 on the rendition associated with the annotation (ADR 3433).
    Operate(ObjectId, crate::MediaOperation),
}

/// What activating something asks of the caller.
///
/// A struct rather than an enum because one click legitimately does several of these: §12.6.2
/// makes an action's `/Next` a *sequence*, so a link may switch a layer off, import a file and
/// then jump to a page, and dropping any of them would be dropping something the document
/// asked for.
#[derive(Debug, Default)]
pub(crate) struct Outcome {
    /// Sentences to say out loud, including every refusal.
    pub(crate) notes: Vec<String>,
    /// §12.6.4.8: URIs to resolve somewhere this program is not.
    pub(crate) uris: Vec<String>,
    /// §12.7.6.2: submissions to transmit somewhere this program is not.
    pub(crate) submissions: Vec<pdf_model::submission::Submission>,
    /// Files the document asked for, which only the host can fetch.
    ///
    /// A list because §12.6.2 makes `/Next` a sequence and two of its actions can each name one
    /// — §12.7.6.4's import-data and §12.6.4.4's Table 204 `/F` — and an `Option` would have kept
    /// whichever came last and dropped the other in silence.
    pub(crate) needs_file: Vec<Requested>,
    /// §12.4.4: transitions to play, for a caller that has one.
    pub(crate) transitions: Vec<Transition>,
    /// §13.2.4.2: clips §13.2.2 called viable, and §13.3's and §13.4's files, for the reader's
    /// level and then the host; and §12.6.4.14's operations on a rendition already associated, in
    /// the one list because a chain's order between a play and a pause is the chain's meaning.
    pub(crate) media: Vec<MediaRequest>,
    /// The page to show, where a request named one.
    pub(crate) target: Option<usize>,
    /// Table 149's view of that page, where the destination that named it stated one.
    ///
    /// Carried beside the page rather than resolved here because §12.3.2.1's other two items —
    /// "\[t]he location of the document window on that page" and "\[t]he magnification (zoom)
    /// factor" — need a viewport and a display list, and this function has neither.
    pub(crate) view: Option<pdf_model::destination::View>,
    /// §12.6.4.4: a document from inside this one, which replaces it.
    pub(crate) replacement: Option<Box<Open>>,
    /// What is said of [`Self::replacement`] once it is shown, and never where it is declined.
    pub(crate) landed: Option<String>,
    /// What the action says of a window of its own for [`Self::replacement`]: Table 203's, Table
    /// 204's and Table 207's `/NewWindow`, `None` where it states none.
    ///
    /// The *reading* of the entry, and nothing more: whether
    /// this program has a second place to put a document is [`crate::Command::Beside`]'s answer
    /// and is settled one layer up, where the host's reserve is held. So this function says what
    /// the file asked for and says not one word about what the window can do. ADR 1263.
    pub(crate) new_window: Option<bool>,
    /// A file §12.6.4.3, §12.6.4.7 or §12.7.8 named that asked for §7.6.4.1's password, held for
    /// the host's prompt.
    pub(crate) locked: Option<Box<Locked>>,
    /// Whether what is on the screen has to be drawn again.
    pub(crate) redraw: bool,
    /// Whether pages were added, so that a host's count of them is owed again.
    pub(crate) pages_added: bool,
}

/// Whether this dictionary is one of §12.5.6.14's popup annotations, or one whose clause has it
/// display a window of its own when opened where it states no popup — §12.5.6.4's text note,
/// §12.5.6.12's stamp and the rest `pdf_model::popup::opens_a_window` names (ADRs 1723, 2814, 9804).
fn has_a_window(document: &Document, dict: &Dictionary) -> bool {
    document
        .get_key(dict, "Subtype")
        .as_name()
        .is_some_and(|subtype| {
            subtype.as_bytes() == b"Popup" || pdf_model::popup::opens_a_window(subtype.as_bytes())
        })
}

/// The annotation under a point in default user space of one page, where it is a link.
///
/// The page is named rather than assumed since Table 29's arrangements arrived: a window showing
/// a column of pages has a link under the pointer on whichever of them the pointer is over. The
/// test is `pdf_model::view::link_at`'s, which asks Table 167's interaction bits and finds a
/// `NoZoom` or `NoRotate` link where it is drawn, so a hover, a host's `LinkAt` and a click agree
/// (ADRs 3413, 3414).
pub(crate) fn link_at(open: &Open, page: usize, x: f32, y: f32) -> Option<ObjectId> {
    pdf_model::view::link_at(&open.document, open.placed_page(page)?, &open.view, x, y)
        .and_then(|link| link.id)
}

/// Whether the pointer being here changes what the annotation looks like.
///
/// Asked before the pointer state is changed at all, because changing it invalidates the page's
/// display list: a cursor crossing an annotation whose picture cannot differ would otherwise
/// re-interpret the page — 2 000 M instructions — for nothing.
///
/// **The two ends of a press are two different questions.** A hover shows Table 170's `/R`,
/// which most annotations do not state. A press shows `/D` *or* draws §12.5.6.19's `/H` mark,
/// whose default is `I` — so an annotation stating neither entry still changes under a press.
/// Both are `pdf_model`'s to answer: each is several clauses rather than one lookup, and this
/// crate reading an `/AP` for itself is how the hovering half missed §12.5.3's `ToggleNoView`.
pub(crate) fn has_appearance(open: &Open, annotation: ObjectId, pointer: Pointer) -> bool {
    if open
        .view
        .redaction_answers_the_pointer(&open.document, annotation)
    {
        return true;
    }
    let view = open.view.annotation(annotation);
    match pointer {
        Pointer::Down => {
            pdf_model::view::press_changes_appearance(&open.document, annotation, view)
        }
        Pointer::Over => {
            pdf_model::view::hover_changes_appearance(&open.document, annotation, view)
        }
    }
}

/// Activates whatever is at a point in default user space.
///
/// Returns an empty outcome for a click on nothing, on a link whose action this program will not
/// perform, or on a link to the page already shown.
pub(crate) fn activate(open: &mut Open, page: usize, x: f32, y: f32) -> Outcome {
    let Some(object) = open.placed_page(page) else {
        return Outcome::default();
    };
    let Some(link) = pdf_model::view::link_at(&open.document, object, &open.view, x, y) else {
        return Outcome::default();
    };
    let (actions, destination, rect, link_id) = (
        unchanging(open, link.actions),
        link.destination,
        link.rect,
        link.id,
    );
    // The click is Table 197's `/U` on the link, and a link's `/A` is that event's chain by the
    // table's own precedence, so its scripts are handed to the runner here as a widget's are at
    // the same event (ADRs 1750, 1752), each where the chain puts it among the other actions
    // (ADR 2814); the page is interpreted again only where what the scripts did can have changed
    // what it draws (ADR 1771).
    let before = open.view.clone();
    let (ran, requests) = match link_id {
        Some(id) => {
            let (ran, requests) =
                open.view
                    .perform_annotation_chain(&open.document, id, Trigger::Up, &actions);
            (Some(ran), requests)
        }
        None => (None, open.view.perform_all(&open.document, &actions)),
    };
    let scripted = ran.is_some_and(|ran| ran.answered());
    if ran.is_some_and(|ran| ran.changed) {
        open.stale();
    }
    let actions = handed_over(actions, scripted, open.view.runs_scripts());
    resolve(
        open,
        &actions,
        Performed { before, requests },
        destination,
        Some(((x, y), rect)),
        // Table 240 bit 5 measures from "the field's widget annotation rectangle", which is a
        // different annotation from §12.6.4.8's `rect` above whenever a `/Link` carries the
        // action; `submission::compose` reads the one it names from the object handed over.
        Some(Click {
            point: (x, y),
            widget: link_id,
        }),
        "this link",
    )
}

/// Says why a press did nothing, where it landed on an annotation no event or field reaches: one
/// written into `/Annots` as a dictionary (Table 31) or a widget no interactive form makes a field
/// (§12.7.3, Table 224).
///
/// The sentence is the one the page's open says where a runner was supplied, and the view state
/// keeps it once, so a reader whose level runs no scripts hears it at the press and one whose level
/// runs them has heard it already (ADR 1970).
pub(crate) fn say_unreachable(open: &mut Open, page: usize, at: (f32, f32)) {
    let Some(object) = open.placed_page(page).cloned() else {
        return;
    };
    open.view
        .report_unreachable_press(&open.document, &object, page, at);
}

/// Activates an object the *host* named, which is §12.3.3's outline item and nothing else yet.
///
/// The clause: "\[c]licking the text of any visible item activates the item, causing the
/// interactive PDF processor to jump to a destination or trigger an action associated with the
/// item." A host has a row in a panel and no way to read `/A`; what it hands over is the item's
/// object, and everything about what activation *means* stays on this side with the document —
/// which is the same division `Command::GoTo(PageTarget::Destination)` makes for the half of the
/// sentence that is a jump.
///
/// Table 151 gives an item `/Dest` **or** `/A` and forbids both, so the two are read in that
/// order and the second is a whole `/Next` chain. An object that is not an outline item states
/// neither and activates nothing, which is the right answer for a host that named the wrong
/// thing.
pub(crate) fn activate_object(open: &mut Open, id: ObjectId) -> Outcome {
    let object = open.document.get(id);
    // An annotation this session added is activated as it will be once saved — a note a person
    // placed opens its window — so it is read through the additions as `popups` reads it
    // (ADRs 7990, 8069).
    let added = open
        .view
        .additions()
        .iter()
        .find(|added| added.id == id)
        .map(|added| added.dict.clone());
    let Some(dict) = added.as_ref().or_else(|| object.as_dict()) else {
        return Outcome::default();
    };
    // §12.5.6.16's and §12.5.6.17's activation plays the annotation's sound or movie, so its
    // file is handed over; a sound annotation's popup opens beside it, as a click opens it.
    if let Some(mut outcome) = exhibited(open, id) {
        if pdf_model::popup::popup_of(&open.document, dict).is_some() {
            outcome.redraw = open.toggle_popup(id);
        }
        return outcome;
    }
    // §12.5.1's other reading of "activate", for a host with no pointer on the object: an
    // annotation carrying one of §12.5.6.14's windows exhibits it. Asked before `/A` and `/Dest`
    // because a markup annotation states neither and would otherwise activate nothing — and a
    // popup is not an outline item, so nothing here can mean both.
    if pdf_model::popup::popup_in_view(&open.document, &open.view, id).is_some()
        || has_a_window(&open.document, dict)
    {
        return Outcome {
            redraw: open.toggle_popup(id),
            ..Outcome::default()
        };
    }
    let actions = pdf_model::action::read(
        &open.document,
        dict.get("A").unwrap_or(&pdf_syntax::Object::Null),
    );
    // Table 151's `/Dest` first, then a go-to anywhere in the chain — the same order and the
    // same reason as `pdf_model::link`'s: reading only the outermost `/S` would miss a jump
    // §12.6.2 put after a sound.
    let destination = dict
        .get("Dest")
        .and_then(|dest| pdf_model::destination::Destination::read(&open.document, dest))
        .or_else(|| {
            actions.iter().find_map(|action| match action {
                Action::GoTo(destination) => Some(*destination),
                _ => None,
            })
        });
    // §12.4.3's thread is the third thing a host can hand this, and it states neither `/A` nor
    // `/Dest`: a thread dictionary is Table 162's `/F`, `/I` and nothing that names a place. So
    // what activating one means has to be *composed* — and §12.6.4.7 has already composed it, as
    // the action a file writes to do the same job. Turning the object into that action's own
    // `ThreadTarget::Object` reuses `Request::Thread` whole, down to Table 163's `/R` framing the
    // bead rather than the page it sits on, rather than adding a second route to one place.
    if actions.is_empty() && destination.is_none() && is_thread(&open.document, dict) {
        let jump = ThreadJump {
            // A thread a host activated is an object of the document on the screen, so Table
            // 209's `/F` has nothing to name here.
            file: None,
            thread: pdf_model::action::ThreadTarget::Object(id),
            // Table 209 makes `/B` optional and says what its absence means; a thread activated
            // from a list has named no bead either, so it means the same thing.
            bead: None,
        };
        return perform(
            open,
            &[Action::Thread(jump)],
            None,
            None,
            None,
            "this article thread",
        );
    }
    // The item's `/A` scripts go to the runner as a link's do at its click, and the action path's
    // refusal of them is dropped once they have (ADRs 1752, 1904).
    let ran = open
        .view
        .run_outline_scripts(&open.document, id, open.page_index);
    if ran.changed {
        open.stale();
    }
    let actions = handed_over(actions, ran.answered(), open.view.runs_scripts());
    // **No position.** §12.6.4.8's `/IsMap` "applies only to actions triggered by the user's
    // clicking an annotation; it shall be ignored for actions associated with outline items" —
    // so the clause itself says what a caller with no cursor position does here.
    perform(open, &actions, destination, None, None, "this item")
}

/// Performs the catalog's `/OpenAction` where it is an action, at the open and before page one's
/// `/O`.
///
/// ISO 32000-2 §7.7.2 Table 29: "A value specifying a destination that shall be displayed or an
/// action that shall be performed when the document is opened." The destination half — an array,
/// or a go-to action's `/D` — is the view the document opens to and was applied when it was read
/// (`Open::around`), and the chain's ECMAScript actions are the open sequence's
/// (`ViewState::run_open_scripts`), which reports them where they do not run. Everything else in
/// the chain is performed here, as a link's chain is at a click, so a `/Named /LastPage` opens the
/// document on its last page (ADR 2814); Table 197 puts it before the page's and its annotations' open
/// actions (ADR 2964). `None` where the entry is not an action, or the action
/// is the go-to already shown and nothing follows it.
///
/// **A document another document's action opened performs it too, for what that action left open**
/// (ADR 9987). Table 203's `/D` is "\[t]he destination to jump to", so where the action named a place
/// the open action moves nowhere from it. And it goes on to no further document, whether a place was
/// named or not: two files whose open actions name each other would otherwise replace one another
/// for as long as the host supplied them.
pub(crate) fn open_action(open: &mut Open) -> Option<Outcome> {
    let catalog = open.document.catalog().ok()?;
    let entry = catalog.get("OpenAction")?.clone();
    // An array is a destination, and the open has shown it already.
    open.document.resolve(&entry).as_dict()?;
    let mut actions = pdf_model::action::read(&open.document, &entry);
    // The root go-to is the destination the document opened to.
    if matches!(actions.first(), Some(Action::GoTo(_))) {
        actions.remove(0);
    }
    let mut actions = handed_over(actions, true, open.view.runs_scripts());
    let mut held_back = Vec::new();
    if open.reached != Reached::ByAPerson {
        actions.retain(|action| {
            let onward = opens_another(action);
            held_back.extend(onward.map(|act| {
                format!(
                    "what the document asks for as it opens was not done — {act}: this document \
                     was opened by another one, and goes on to no further document by itself"
                )
            }));
            onward.is_none()
        });
    }
    if actions.is_empty() && held_back.is_empty() {
        return None;
    }
    let mut outcome = perform(
        open,
        &actions,
        None,
        None,
        None,
        "the document's open action",
    );
    outcome.notes.append(&mut held_back);
    if open.reached == Reached::AtAPlace {
        outcome.target = None;
        outcome.view = None;
    }
    Some(outcome)
}

/// Table 201's name of an action that shows another document in this one's place, or `None` for
/// any other action.
fn opens_another(action: &Action) -> Option<&'static str> {
    match action {
        Action::GoToR(remote) | Action::Launch(remote) => Some(remote.act.action_name()),
        Action::GoToE(_) => Some("GoToE"),
        Action::Thread(thread) if thread.file.is_some() => Some("Thread"),
        _ => None,
    }
}

/// §12.3.5.1's initial document, presented on the first open of a collection.
///
/// ISO 32000-2 §12.3.5.1, Table 153's `/D`:
///
/// > A string that identifies an entry in the EmbeddedFiles name tree, determining the document
/// > that shall be initially presented in the user interface.
///
/// The clause's prose says what that document is: it "may be the container PDF or one of the
/// embedded documents as specified by the D key". So an embedded one is *presented*, by the route
/// a `GoToE` target already takes — [`Open::around_shared`], with the container kept one step back
/// in [`Open::parents`] (ADR 2964) — and the panel answers with the container's collection around
/// it (`viewer::answers::collection_frame`). "The first item from the list of files" is presented
/// the same way, first in the order the panel lists them: Table 153's `/Sort` where it states one,
/// the `/EmbeddedFiles` tree's own order where not (ADR 3040).
///
/// `None` where nothing is to be presented: a document that is not a collection, one reached
/// through an action rather than opened (its parents are not empty), and the two outcomes whose
/// answer is the container itself — `/D` absent or not a byte string, and an empty tree, whose
/// "empty preview window" the panel draws. Where the named document cannot be presented — a stream
/// that does not decode, a file that is not a PDF, a payload under a security handler this program
/// does not have, which is §7.6.7's wrapper case — the container's pages stay and the outcome
/// carries the sentence saying why (trap 5). A named document that asks for §7.6.4.1's password
/// is held instead, as a file a link names is, and presented once the retry brings one (ADR 8759).
pub(crate) fn initial_document(open: &Open) -> Option<Outcome> {
    use pdf_model::collection::{Collection, Initial};

    if !open.parents.is_empty() {
        return None;
    }
    let collection = Collection::read(&open.document)?;
    let attachments = open.view.attachments(&open.document);
    let (name, first) = match collection.initial_document(&open.document) {
        Initial::Container | Initial::Empty => return None,
        Initial::Embedded(name) => (name, false),
        Initial::FirstFile => {
            let order =
                pdf_model::collection::sorted_keys(&open.document, &collection, &attachments)
                    .unwrap_or_default();
            let first = order.into_iter().next().or_else(|| {
                pdf_model::collection::embedded_file_keys(&open.document)
                    .into_iter()
                    .next()
            })?;
            (first, true)
        }
    };
    let mut outcome = Outcome::default();
    let which = if first {
        format!("the first item of the collection, {name:?},")
    } else {
        format!("the collection's initial document {name:?}")
    };
    let mut cannot = |why: &str| {
        outcome.notes.push(format!(
            "this collection asks to show {which} first, and it cannot be shown: {why}; the \
             collection's own pages are shown (ISO 32000-2 §12.3.5.1)"
        ));
    };
    // Table 153's `/D` "identifies an entry in the `EmbeddedFiles` name tree", so the tree is asked
    // for that key: an associated file showing the same name is not the entry (ADR 4033).
    let Some(file) = pdf_model::attachment::named_text(&open.document, &name) else {
        cannot("the file named as attached is not in the document");
        return Some(outcome);
    };
    let Some(bytes) = open.document.decoded_stream_data(&file.stream) else {
        cannot("its stream did not decode");
        return Some(outcome);
    };
    // The container's bounds, for `pdf_model::action`'s reason about a child: a document reached
    // inside a file is held to the bounds of the file a person opened.
    let limits = open.document.limits();
    let bytes = pdf_syntax::FileBytes::from(bytes.to_vec());
    let child = match Document::open_with_limits(bytes.clone(), limits) {
        Ok(child) => child,
        // §7.6.4.1: "If this authentication attempt fails, the interactive PDF processor should
        // prompt for a password." The child is a document this program can read once a person
        // supplies one, which is the remote jump's reason for holding rather than declining, so
        // it is held the same way and asked about under the container's name; the container's
        // pages stay shown until the answer comes, and stay if it never does (ADR 8759).
        Err(pdf_syntax::SyntaxError::PasswordRequired) => {
            outcome.notes.push(format!(
                "this collection asks to show {which} first, and that file asks for a password; \
                 the collection's own pages are shown until one is given (ISO 32000-2 §12.3.5.1, \
                 §7.6.4.1)"
            ));
            outcome.locked = Some(Box::new(Locked {
                held: Held::Initial(InitialDocument {
                    which,
                    bytes,
                    container: Arc::clone(&open.opened),
                }),
                limits,
            }));
            return Some(outcome);
        }
        Err(error) => {
            cannot(&error.to_string());
            return Some(outcome);
        }
    };
    let mut replacement = Open::around_shared(Arc::new(child));
    match present_initial(&which, &open.document, &mut replacement) {
        Ok(note) => {
            outcome.landed = Some(note);
            outcome.replacement = Some(Box::new(replacement));
        }
        Err(why) => outcome.notes.push(why),
    }
    Some(outcome)
}

/// Makes a collection's child that has been read the document presented first, or says why not.
///
/// One function for the child opened at once and the child opened after §7.6.4.1's prompt, so
/// that the two cannot come to disagree about what presenting it means — which is
/// [`place_remote`]'s reason one route over.
///
/// # Errors
///
/// The sentence that keeps the container's pages: a child with no pages.
fn present_initial(
    which: &str,
    container: &Arc<Document>,
    replacement: &mut Open,
) -> Result<String, String> {
    if replacement.page_count == 0 {
        return Err(format!(
            "this collection asks to show {which} first, and it cannot be shown: it has no pages; \
             the collection's own pages are shown (ISO 32000-2 §12.3.5.1)"
        ));
    }
    replacement.parents = vec![Arc::clone(container)];
    replacement.reached = Reached::ByName;
    Ok(format!(
        "showing {which} first, {} page(s), as this collection asks; the files panel lists the \
         rest (ISO 32000-2 §12.3.5.1's /D)",
        replacement.page_count
    ))
}

/// Whether a dictionary is one of §12.4.3's article threads.
///
/// Table 162 gives a thread dictionary an optional `/Type /Thread` and a **required** `/F`, "\[a]n
/// indirect reference to the first bead in the thread", so the entry that must be there is the one
/// to test and the one that may be there is the one to accept. A bead is not mistaken for a thread
/// by either: Table 163 names a bead's own first entry `/T`, pointing the other way.
fn is_thread(document: &Document, dict: &Dictionary) -> bool {
    if document
        .get_key(dict, "Type")
        .as_name()
        .map(pdf_syntax::Name::as_bytes)
        == Some(b"Thread")
    {
        return true;
    }
    dict.get("F")
        .and_then(pdf_syntax::Object::as_reference)
        .is_some()
        && document.get_key(dict, "F").as_dict().is_some_and(|bead| {
            // A bead's `/T` refers back to its thread, which is what tells a thread's `/F` from a
            // file specification's `/F` — the other entry of that name a dictionary can carry.
            bead.get("T").is_some() || bead.get("N").is_some()
        })
}

/// Performs §12.6.3's trigger event on one annotation, where the file states actions for it.
///
/// Table 197's ten events belong to *any* annotation dictionary, and `action::for_annotation`
/// applies the one precedence rule the table states — "\[f]or backward compatibility, the `A`
/// entry in an annotation dictionary, if present, takes precedence over" `/AA /U`. What is here
/// is the other half, the one this crate supplies because it has the pointer (ADR 0117):
/// **something has to raise the event**.
///
/// No position is handed on, and the clause is why: §12.6.4.8's `/IsMap` "applies only to
/// actions triggered by the user's clicking an annotation", and a cursor *entering* a region is
/// not a click. A mouse-up over a link is not routed through here at all — see the caller.
///
/// `scripted` says that the view state's runner was handed this chain's ECMAScript actions at
/// the same event (ADR 1752), so they are not refused a second time here.
pub(crate) fn trigger(
    open: &mut Open,
    annotation: ObjectId,
    event: Trigger,
    at: Option<(f32, f32)>,
    scripted: bool,
) -> Outcome {
    let object = open.document.get(annotation);
    let Some(dict) = object.as_dict() else {
        return Outcome::default();
    };
    // §12.7.8.3.2: "importing a field causes the values of the entries in the FDF field
    // dictionary to replace those of the corresponding entries in the field with the same fully
    // qualified name in the target document". Table 249's `/A` and `/AA` are two of those
    // entries, and the corresponding ones are this widget's — so where an import stated either,
    // it stands in the dictionary the trigger is read from. Table 197's own precedence between
    // the two is still `for_annotation`'s to apply, which is why the composition is a dictionary
    // rather than a second reading. The imported entries name no object of the FDF file:
    // `pdf_model::forms_data` copied them when the file was read (ADR 1223).
    let composed = open.view.imported_actions(annotation).map(|imported| {
        let mut composed = dict.clone();
        for (key, value) in imported.iter() {
            composed.insert(key.clone(), value.clone());
        }
        composed
    });
    let dict = composed.as_ref().unwrap_or(dict);
    // Table 335's and Table 336's page conditions of a rich media annotation, beside whatever
    // its own Table 197 entries perform (ADR 3854).
    let mut conditioned = Outcome::default();
    rich_media::raised(open, annotation, dict, event, &mut conditioned);
    let actions = handed_over(
        pdf_model::action::for_annotation(&open.document, dict, event),
        scripted,
        open.view.runs_scripts(),
    );
    if actions.is_empty() {
        return conditioned;
    }
    // Table 240 bit 5 wants "the coordinates of the mouse click that caused the submit-form
    // action", and a submit button is a widget rather than a link — so this is the path a
    // submission's coordinates actually arrive by. `None` for the events a pointer did not
    // raise: Table 198's page open and close, and a focus change.
    let mut outcome = perform(
        open,
        &actions,
        None,
        None,
        at.map(|point| Click {
            point,
            widget: Some(annotation),
        }),
        "this annotation",
    );
    outcome.notes.append(&mut conditioned.notes);
    outcome.media.append(&mut conditioned.media);
    outcome
}

/// §12.4.4.2: performs the action sequence a navigation node names.
///
/// Table 165 makes `/NA` and `/PA` "an action (which may be the first in a sequence of actions)",
/// which is §12.6.2's chain and therefore the same thing a link's `/A` is — so this is the same
/// [`perform`] and not a second reading of the same clause. What the node's own subclause adds is
/// one sentence about the sequence: "\[t]ransition effects, similar to the page transitions
/// described earlier, may be specified as transition actions that are part of the NA or PA
/// sequence", which is `Outcome::transitions` and needs nothing here.
pub(crate) fn navigate(open: &mut Open, actions: &[Action]) -> Outcome {
    if actions.is_empty() {
        return Outcome::default();
    }
    perform(open, actions, None, None, None, "this navigation node")
}

/// Table 198's two page-scoped events (ADR 0164).
///
/// `/O` "when the page is opened" and `/C` "when the page is closed" — the same page turn
/// §12.6.3's `/PO` and `/PC` are about, one level up. Read from the page's *own* dictionary:
/// `/AA` is not one of §7.7.3.4's inheritable entries, which `action::for_page` states.
///
/// `scripted` is [`trigger`]'s: the runner holds this chain's ECMAScript actions.
pub(crate) fn page_trigger(
    open: &mut Open,
    page: &Dictionary,
    event: pdf_model::action::PageTrigger,
    scripted: bool,
) -> Outcome {
    let actions = handed_over(
        pdf_model::action::for_page(&open.document, page, event),
        scripted,
        open.view.runs_scripts(),
    );
    if actions.is_empty() {
        return Outcome::default();
    }
    perform(open, &actions, None, None, None, "this page")
}

/// §12.6.4.14's action: the precondition checked, then Table 218's `/OP` performed.
///
/// Playing (`/OP` 0 and 4) judges §13.2.2's viability, says it, and keeps the chosen clip for the
/// player it was judged for — a window's own, for a sound that window plays (ADR 3350), the page
/// renderer, for a form `XObject` clip (ADR 4179), or this machine's — with the annotation `/AN`
/// names, which associates the rendition with it there.
/// Stopping, pausing and resuming (`/OP` 1, 2, 3) act on the rendition associated with that
/// annotation, which only the window holds, so they become [`crate::Event::OperateMedia`] for the
/// window to perform and to say (ADR 3433). Every other arm says something, because each is a
/// click a person made on a page (trap 5).
fn rendered(
    open: &Open,
    rendition: &pdf_model::action::Rendition,
    subject: &str,
    outcome: &mut Outcome,
) {
    use pdf_model::action::RenditionOperation;
    let note = |outcome: &mut Outcome, why: &str| outcome.notes.push(format!("{subject} — {why}"));
    let operated = match rendition.operation {
        RenditionOperation::Play | RenditionOperation::PlayOrResume => None,
        RenditionOperation::Stop => Some(crate::MediaOperation::Stop),
        RenditionOperation::Pause => Some(crate::MediaOperation::Pause),
        RenditionOperation::Resume => Some(crate::MediaOperation::Resume),
        RenditionOperation::None => {
            return note(
                outcome,
                "this button asks a clip for something this program does not do, so nothing \
                 happened (ISO 32000-2 §12.6.4.14: Rendition: no /OP this program performs — a \
                 /JS alone is a script no runner here is handed, and an unrecognised /OP without \
                 one makes the action invalid)",
            );
        }
    };
    // "Before a rendition action is executed": every operation, a stop as much as a play.
    if let Some(why) = rendition.unplaced(&open.document) {
        return note(outcome, why);
    }
    let Some(annotation) = rendition.annotation else {
        // `unplaced` answered `Some` for a missing `/AN`.
        return;
    };
    if let Some(operation) = operated {
        outcome
            .media
            .push(MediaRequest::Operate(annotation, operation));
        return;
    }
    let associated = Some(crate::Associated {
        annotation,
        or_resume: rendition.operation == RenditionOperation::PlayOrResume,
        snapshot: false,
    });
    let report = pdf_model::media::judge(
        &open.document,
        &rendition.rendition,
        pdf_model::media::Processor {
            language: open.view.audience().language.as_deref(),
            players: open.view.players(),
            screens: open.view.screens(),
        },
    );
    for line in report.notes() {
        note(outcome, &line);
    }
    if let Some((_, clip)) = report.chosen() {
        // A form `XObject` clip goes the same way: the viewer draws it in the annotation's
        // rectangle rather than handing it on (ADR 4179).
        outcome
            .media
            .push(MediaRequest::Play(Box::new(clip.clone()), associated));
    }
}

/// A trigger's chain without its ECMAScript actions, where the view state's runner was handed
/// them at the same event, and whole where it was not.
///
/// §12.6.4.17's action reaches `pdf_model::action` as a refusal, because that module performs no
/// script; the view state runs the same chain's scripts at the same event (ADR 1602), so a refusal
/// said beside a script that ran would tell the reader the opposite of what happened. With no
/// runner the refusal stays, and it is the one sentence saying the script was not run (trap 5).
/// `Action::Refused` names its type before its colon, which is how the module's own tests read it.
///
/// A rendition action stating Table 218's `/JS` is dropped wherever a runner is supplied (`runs`),
/// whether or not this event's scripts were answered: its script goes to that runner, and its
/// `/OP` is Table 218's fallback for a processor that cannot run scripts, which one holding a
/// runner is not (ADR 2988).
fn handed_over(actions: Vec<Action>, scripted: bool, runs: bool) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| match action {
            Action::Refused(why) => !(scripted && why.starts_with("JavaScript:")),
            Action::Rendition(rendition) => !(runs && rendition.script),
            _ => true,
        })
        .collect()
}

/// Performs §12.6.2's action sequence and resolves whatever page it names.
///
/// One function for both callers, because §12.6.2 makes an action list an action list wherever
/// it came from. `at` is the click that started it, where there was one: it carries the cursor
/// and the annotation's `/Rect`, which is what §12.6.4.8's `/IsMap` needs and the only thing in
/// the whole sequence that does.
///
/// Where a chain of §12.6.2 actions says to go, and how to look at it there.
///
/// **Each request that names a page replaces the one before it**, because §12.6.2's `/Next` is
/// "an array of action dictionaries that shall be performed in order": a go-to followed by another
/// ends on the second, and a named `NextPage` counts from the page the previous action reached
/// (ADR 3497). Table 149's view is taken from the *same* request as the page, always: a jump that
/// took its page from one destination and its magnification from another would show a place no
/// link in the file names. A request that names no page this document has moves nothing.
#[derive(Debug, Default)]
struct Jump {
    /// The page index, zero-based.
    page: Option<usize>,
    /// §12.3.2.1's other two items, where the request that named the page stated them.
    view: Option<pdf_model::destination::View>,
    /// How many requests have moved it, which tells a transition whether a later one did.
    moves: usize,
}

impl Jump {
    /// Takes this destination's page and view, where it names a page of this document.
    fn take(
        &mut self,
        document: &Document,
        pages: &Pages,
        destination: &pdf_model::destination::Destination,
    ) {
        if let Some(page) = destination.page_index(document, pages) {
            self.moved(page, Some(destination.view));
        }
    }

    /// Moves to `page`, which states no view of its own, where it is a page at all.
    fn turn_to(&mut self, page: Option<usize>) {
        if let Some(page) = page {
            self.moved(page, None);
        }
    }

    /// Moves to `page` and looks at it as `view` says.
    fn moved(&mut self, page: usize, view: Option<pdf_model::destination::View>) {
        self.page = Some(page);
        self.view = view;
        self.moves = self.moves.saturating_add(1);
    }

    /// The page the chain has reached so far: the last one a request named, or the page showing.
    fn reached(&self, showing: usize) -> usize {
        self.page.unwrap_or(showing)
    }
}

/// Why a signed revision's view declines §12.7.6.3's reset (ADR 8183).
const SIGNED_VIEW_RESETS_NOTHING: &str = "ResetForm: this view shows the document as a signature \
     signed it and is read-only, so no field is reset; open the file itself to reset its fields \
     (ISO 32000-2 §12.7.6.3)";

/// Why a signed revision's view declines §12.7.6.4's import (ADR 8183).
const SIGNED_VIEW_IMPORTS_NOTHING: &str = "ImportData: this view shows the document as a \
     signature signed it and is read-only, so no file is read into its form; open the file itself \
     to import into it (ISO 32000-2 §12.7.6.4)";

/// `actions`, with each that would change a signed revision's field values or pages declined out
/// loud where `open` is that revision's read-only view, and unchanged for any other document.
///
/// The view is the file as somebody signed it (ISO 32000-2 §12.8.1 NOTE 1), so a value or a page
/// it shows that the signer did not sign would be shown under that signature's name — ADR 3992's
/// reason for refusing an edit, which reaches an action as much as a keystroke. §12.7.6.3's reset
/// and §12.7.6.4's import are the two actions Table 201 lists that change values or, through
/// Table 245's templates, pages; each becomes [`Action::Refused`], which [`resolve`] says. A
/// layer's state and an annotation's Hidden flag change what the view shows, not what the file
/// states, and stay (ADR 8183).
fn unchanging(open: &Open, actions: Vec<Action>) -> Vec<Action> {
    if open.signed_view.is_none() {
        return actions;
    }
    actions
        .into_iter()
        .map(|action| match action {
            Action::ResetForm(_) => Action::Refused(SIGNED_VIEW_RESETS_NOTHING),
            Action::ImportData(_) => Action::Refused(SIGNED_VIEW_IMPORTS_NOTHING),
            other => other,
        })
        .collect()
}

/// `subject` is how a refusal names itself to a person — "this link was not followed", "this item
/// declines" — and nothing else depends on it.
fn perform(
    open: &mut Open,
    actions: &[Action],
    destination: Option<pdf_model::destination::Destination>,
    at: Option<((f32, f32), [f32; 4])>,
    click: Option<Click>,
    subject: &str,
) -> Outcome {
    // §12.6.4's actions first, because two of the eleven this program performs change what the
    // *current* page draws — a layer's state (§12.6.4.13) and an annotation's Hidden flag
    // (§12.6.4.11) — and a link may do both and then jump.
    let actions = unchanging(open, actions.to_vec());
    let before = open.view.clone();
    let requests = open.view.perform_all(&open.document, &actions);
    resolve(
        open,
        &actions,
        Performed { before, requests },
        destination,
        at,
        click,
        subject,
    )
}

/// What performing a chain's actions left: the view state before they ran, which decides a
/// redraw, and what they asked of the viewer.
struct Performed {
    /// The view state before the first action of the chain.
    before: pdf_model::view::ViewState,
    /// What the actions asked for, in order.
    requests: Vec<Request>,
}

/// [`perform`]'s second half, for a chain whose actions have already run: says what was declined
/// and resolves the requests into an [`Outcome`].
fn resolve(
    open: &mut Open,
    actions: &[Action],
    Performed { before, requests }: Performed,
    destination: Option<pdf_model::destination::Destination>,
    at: Option<((f32, f32), [f32; 4])>,
    click: Option<Click>,
    subject: &str,
) -> Outcome {
    let mut outcome = Outcome::default();
    // Trap 5, on the one path where an action can be declined: every type Table 201 lists and
    // this program does not perform arrives as `Action::Refused` carrying its own reason, and
    // dropping it silently would make a click that does nothing indistinguishable from a click
    // on nothing.
    for action in actions {
        if let Action::Refused(why) = action {
            outcome.notes.push(format!(
                "{subject} asks for something that was not done — {why}"
            ));
        }
    }

    // §12.6.2: the requests are folded in the chain's order, so the page a chain ends on is the
    // last one it named and a named action counts from the page the one before it reached.
    // Of the view and the document apart, since the walk below changes the view as it reads them.
    let pages = open.view.pages_of(&open.document);
    let mut jump = Jump::default();
    if let Some(destination) = destination.as_ref() {
        jump.take(&open.document, &pages, destination);
    }
    // Every import, because each fills this same document; a chain naming two documents to go to
    // ends on the later (ADR 9838).
    let mut imports: Vec<&ImportData> = Vec::new();
    let (mut embedded, mut remote) = (None, None);
    let mut threaded: Option<ThreadJump> = None;
    let mut movies = Vec::new();
    let mut staged = Vec::new();
    for request in &requests {
        match request {
            Request::Display(destination) => jump.take(&open.document, &pages, destination),
            Request::Page(named) => {
                jump.turn_to(named.page_from(jump.reached(open.page_index), open.page_count));
            }
            // §12.6.4.5: "changes the view to the Start page of a specified DPart" — a page of
            // *this* document, so it resolves here beside the other two that name one.
            Request::DocumentPart(part) => {
                jump.turn_to(part.page_in(&open.document, &pages));
            }
            Request::Resolve(uri) => outcome.uris.push(match at {
                Some((point, rect)) => uri.at_position(point, rect),
                None => uri.uri.clone(),
            }),
            // Deferred rather than performed here: both need `&mut open` and `pages` still
            // borrows the document. Nothing is lost by the wait — §12.6.2 makes a chain a
            // sequence, and neither changes a page number.
            // §12.7.6.2: composed here, because *which* names and values is a function of the
            // document and of this view, and transmitted by nobody in this process. A host
            // with a network sends it under its own policy; a host without one says what the
            // document asked for and declines (ADR 1062).
            Request::Submit(submit) => submitted(
                &open.document,
                &mut open.view,
                submit,
                click.as_ref(),
                subject,
                &mut open.submitted,
                &mut outcome,
            ),
            Request::Import(request) => imports.push(request),
            Request::Embedded(request) => embedded = Some(request.clone()),
            Request::Remote(request) => remote = Some(request.clone()),
            Request::Transition(transition) => {
                outcome.transitions.push(transition.clone());
                staged.push((jump.reached(open.page_index), jump.moves));
            }
            Request::Rendition(rendition) => rendered(open, rendition, subject, &mut outcome),
            // After the loop, because the movie's own work needs `&mut open`; a `/T` is looked
            // for on the page the chain had reached when the movie action came (§12.6.4.10).
            Request::Movie(movie) => movies.push((movie, jump.reached(open.page_index))),
            Request::Sound(sound) => {
                deprecated_media::sound_requested(open, sound, subject, &mut outcome);
            }
            Request::Thread(thread) if thread.file.is_some() => {
                // Table 209's `/F` puts §12.4.3's beads in a second document, so the walk
                // suspends here exactly as §12.6.4.3's does and the *name* goes to whoever
                // opened the document (ADR 1239).
                threaded = Some(thread.clone());
            }
            Request::Thread(thread) => {
                // §12.4.3's threads are read at first use (`Open::articles`), never when the
                // document opens: principle 2's "nothing eager" applies to the two documents in a
                // thousand that would pay for them at launch.
                let articles = open.articles();
                let bead = thread.bead_in(articles);
                // **Table 163's `/R` is where the window goes**, not merely the bead's *page*.
                // The entry is "[a] rectangle specifying the location of this
                // bead on the page in default user space", which is the same kind of statement
                // Table 149's `/FitR` makes — "[d]isplay the page … with its contents magnified
                // just enough to fit the rectangle specified by the coordinates left, bottom,
                // right, and top entirely within the window" — so a thread followed to a bead
                // shows the bead, not the page it happens to sit on. §12.4.3's own sentence is
                // what makes this the point of an article at all: the beads "are connected in
                // sequence" so that a reader "can follow a thread from one bead to the next".
                //
                // `Open::apply_view` carries out all eight of Table 149's forms (ADR 0162), and
                // this composes one of them rather than adding a ninth.
                if let Some(bead) = bead
                    && let Some(page) = bead.page_index(&pages)
                {
                    jump.moved(
                        page,
                        bead.rect
                            .map(|rect| pdf_model::destination::View::FitR { rect }),
                    );
                }
            }
        }
    }
    drop(pages);
    // §12.6.4.15 has a transition "render the state of the page viewing area as it exists after
    // completion of the previous action", and drawing is suspended for the rest of the chain. A
    // transition no later request moved away from therefore shows the place the chain ends on,
    // which is what a host plays it into. One a later page request moved away from shows a place
    // this viewer does not draw: a host draws a chain's end once (`Event::Transition` names an
    // effect, and the next page drawn is its face), so the transition is played into the end and
    // the difference is said (trap 5, ADR 3497).
    for (reached, moves) in staged {
        if moves != jump.moves {
            outcome.notes.push(format!(
                "{subject} plays a transition on page {} and then moves on; the transition is \
                 shown arriving on the page the actions end on",
                reached.saturating_add(1)
            ));
        }
    }
    for (movie, associated) in movies {
        deprecated_media::movie_requested(open, movie, associated, subject, &mut outcome);
    }

    outcome.redraw = open.view != before;
    outcome.target = jump.page.filter(|target| *target < open.page_count);
    outcome.view = outcome.target.and(jump.view);
    for import in imports {
        request_file(import, &mut outcome);
    }
    // §12.6.4.4 last, because it replaces the document every earlier request was about.
    if let Some(embedded) = embedded {
        open_embedded(open, &embedded, &mut outcome);
    }
    // §12.6.4.3 after it, for the same reason and in the order §12.6.2's chain states: a chain
    // holding both has asked for two documents and the later one is what a reader ends on.
    if let Some(remote) = remote {
        open_remote(&remote, &mut outcome);
    }
    // §12.6.4.7 last of the three that name a file, on the same rule: a chain holding more than
    // one has asked for more than one document and the later is what a reader ends on.
    if let Some(threaded) = threaded {
        open_threaded(&threaded, &mut outcome);
    }
    outcome
}

/// §12.7.6.2's submit-form action, composed here and transmitted by nobody in this process, with a
/// hybrid form's XFA 3.3 page 389 events around it: `preSubmit` before the data is validated and
/// submitted, which may change it or, by `$event.cancelAction`, abort the submit (page 402), and
/// `postSubmit` at once after a cancelled or failed submit, or when the answer to a transmitted one
/// arrives (ADR 2702).
fn submitted(
    document: &Document,
    view: &mut pdf_model::view::ViewState,
    submit: &pdf_model::action::SubmitForm,
    click: Option<&Click>,
    subject: &str,
    waiting: &mut Submitted,
    outcome: &mut Outcome,
) {
    let origin = Raiser::Widget(click.and_then(|click| click.widget));
    carry_out(
        document,
        view,
        Composing::Action(submit, click),
        origin,
        subject,
        waiting,
        outcome,
    );
}

/// A script's `this.submitForm`, carried out as the submit-form action its arguments state with no
/// click to read Table 240 bit 5's coordinates from, and handed to the host as a widget's action's
/// submission is, under the same level for submissions (`doc/questions/A193` answer 4, ADR 7253).
pub(crate) fn script_submitted(
    document: &Document,
    view: &mut pdf_model::view::ViewState,
    submit: &pdf_model::action::SubmitForm,
    waiting: &mut Submitted,
    outcome: &mut Outcome,
) {
    submitted(
        document,
        view,
        submit,
        None,
        "a script's this.submitForm",
        waiting,
        outcome,
    );
}

/// A `submit` a hybrid form's own event performed (XFA 3.3 pages 450–453 and 858; ADR 2738), carried
/// out as the submit-form action it states, between the form's `preSubmit` and `postSubmit` events
/// as for one a widget's action states: page 446's standard submit processing is the same for
/// both, and so is the path to the host for page 859's `xdp` and `xml` packagings, which no
/// submit-form action states (ADR 2771). What the `submit` asked for that the composition does
/// not do is said first.
pub(crate) fn form_submitted(
    document: &Document,
    view: &mut pdf_model::view::ViewState,
    submit: &pdf_model::xfa::FormSubmit,
    waiting: &mut Submitted,
    outcome: &mut Outcome,
) {
    let subject = format!("the XFA form: {}", submit.label);
    outcome.notes.extend(
        submit
            .owed
            .iter()
            .map(|owed| format!("{subject} submits — {owed}")),
    );
    let origin = Raiser::Form(submit.clicked.as_ref());
    let composing = match &submit.body {
        pdf_model::xfa::FormBody::Action(action) => Composing::Action(action, None),
        pdf_model::xfa::FormBody::Packaged(packaged) => Composing::Packaged(packaged),
    };
    carry_out(
        document, view, composing, origin, &subject, waiting, outcome,
    );
}

/// What a submit composes its body from.
#[derive(Clone, Copy)]
enum Composing<'a> {
    /// A submit-form action, with the click that invoked it where one did (Table 240 bit 5).
    Action(&'a pdf_model::action::SubmitForm, Option<&'a Click>),
    /// A hybrid form's `submit` asking for XFA 3.3 page 859's `xdp` or `xml` packaging.
    Packaged(&'a pdf_model::xfa::Packaged),
}

/// What raised a submit, which the form's `preSubmit` and `postSubmit` events read their primary
/// `$event` from (XFA 3.3 page 398): a widget's action, by the widget clicked, or the form's own
/// event, by the field its click was within.
#[derive(Clone, Copy)]
enum Raiser<'a> {
    /// A submit-form action, raised by a click on this widget where one was.
    Widget(Option<ObjectId>),
    /// A `submit` of the form's own, raised by a click within this field where one was.
    Form(Option<&'a (String, Option<String>)>),
}

impl Raiser<'_> {
    /// Runs the `preSubmit` events.
    fn before(self, document: &Document, view: &mut pdf_model::view::ViewState) -> bool {
        match self {
            Self::Widget(widget) => view.activate_form_before_submit(document, widget),
            Self::Form(clicked) => view.activate_form_before_form_submit(document, clicked),
        }
        .cancelled
    }

    /// Runs the `postSubmit` events.
    fn after(self, document: &Document, view: &mut pdf_model::view::ViewState) {
        match self {
            Self::Widget(widget) => view.activate_form_after_submit(document, widget),
            Self::Form(clicked) => view.activate_form_after_form_submit(document, clicked),
        };
    }
}

/// The submit itself, whoever raised it: `preSubmit`, the composition or the reason it was not
/// made, and `postSubmit` where nothing goes to the host.
fn carry_out(
    document: &Document,
    view: &mut pdf_model::view::ViewState,
    composing: Composing<'_>,
    origin: Raiser<'_>,
    subject: &str,
    waiting: &mut Submitted,
    outcome: &mut Outcome,
) {
    if waiting.is_full() {
        outcome.notes.extend(waiting.declined(subject));
        return;
    }
    if origin.before(document, view) {
        outcome.notes.push(format!(
            "{subject} was not followed — a script in this form stopped the sending (ISO 32000-2 \
             Annex K: XFA 3.3 page 402's $event.cancelAction in preSubmit)"
        ));
        origin.after(document, view);
        return;
    }
    let composed = match composing {
        Composing::Action(submit, click) => {
            pdf_model::submission::compose(document, view, submit, click)
        }
        Composing::Packaged(packaged) => {
            pdf_model::submission::compose_packaged(document, view, packaged)
        }
    };
    match composed {
        Ok(submission) => {
            // Trap 5: every flag the action set that this composition does not carry out arrives
            // as a sentence, because a submission quietly missing one is a submission that
            // reports nothing.
            outcome.notes.extend(
                submission
                    .owed
                    .iter()
                    .map(|owed| format!("{subject} submits — {owed}")),
            );
            waiting.composed(&submission);
            outcome.submissions.push(submission);
        }
        Err(why) => {
            outcome.notes.push(format!(
                "{subject} asks for something that was not done — {why}"
            ));
            origin.after(document, view);
        }
    }
}

/// §12.7.6.4's import-data action, as far as a crate with no filesystem can take it.
///
/// The clause says a processor "shall import data … from a specified file", and specifies
/// nothing about *which* files a document may name — because that is a property of the processor
/// rather than of the document. So the name is handed to the host with the reason it is wanted,
/// and the host's policy decides. What is decided here is the one thing that is about the
/// *format*: Table 243 names "\[t]he FDF, XFDF or any other data format file", and this program
/// reads the first two — the third is what a processor "supports", and it supports these.
fn request_file(import: &ImportData, outcome: &mut Outcome) {
    use pdf_model::action::DataFormat;

    if !matches!(import.format, DataFormat::Fdf | DataFormat::Xfdf) {
        outcome.notes.push(format!(
            "this link was not followed — {} holds no form values this program can read (ISO \
             32000-2 §12.7.8: neither FDF nor ISO 19444-1's XFDF, and no other data format is \
             read)",
            import.file
        ));
        return;
    }
    outcome.needs_file.push(Requested::Import(import.clone()));
}

/// Where the form data [`apply_import`] applies came from, which is the word its sentences begin with.
///
/// Both routes end in the same import — §12.7.6.2 says a submission's answer is incorporated "into
/// the interactive form", which is what §12.7.6.4's action does with a file — but a person reading
/// the status line is told what happened, and a server's answer to a form they sent is not an
/// import-data action they clicked. Table 246's `/Status` is displayed "indicating the result of an
/// action, typically a submit-form action", so the word says which action it is the result of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arrival {
    /// §12.7.6.4's import-data action named a file and the host supplied it.
    Action,
    /// §12.7.6.2's submit-form action was answered with FDF or XFDF (`Command::Respond`).
    Answer,
}

impl Arrival {
    /// The word in front of every sentence: Table 201's action name, or the submission's answer.
    const fn word(self) -> &'static str {
        match self {
            Self::Action => "import-data",
            Self::Answer => "submit-form answer",
        }
    }

    /// The sentence saying how much was applied, from where and into how many widgets.
    fn applied(self, fields: usize, source: &str, widgets: usize) -> String {
        match self {
            Self::Action => {
                format!("import-data: {fields} field(s) from {source}, into {widgets} widget(s)")
            }
            Self::Answer => format!(
                "submit-form answer: {fields} field(s) imported from {source}, into {widgets} \
                 widget(s)"
            ),
        }
    }
}

/// §12.7.6.4's form data, read and not yet applied: what an import is held as while the reader's
/// level is asked about it (ADRs 8327, 8357).
///
/// Everything the answer releases is decided here, before the question: the file is read, its
/// identifier compared and its statuses said, so that a `yes` applies exactly the file the person
/// was asked about and a `no` leaves nothing of it behind — no field value, no annotation and no
/// Table 248 script run.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HeldImport {
    /// The file's name, which the sentences say.
    pub(crate) file: String,
    /// Which action's result it is.
    pub(crate) arrival: Arrival,
    /// The form data, shared with the log entry its annotations become.
    pub(crate) data: Arc<pdf_model::forms_data::FormsData>,
}

impl HeldImport {
    /// Whether applying it fills in a field this document has: Table 246's `/Fields`, in this file
    /// or one it embeds, or Table 252's of a template whose `/Rename` is false, which are matched
    /// with this document's fields by name. A renaming template's fill the page it adds, and
    /// [`Self::adds_pages`] is what is asked of those.
    pub(crate) fn fills_fields(&self) -> bool {
        self.data.files().iter().any(|file| {
            !file.fields.is_empty()
                || file
                    .pages
                    .iter()
                    .flat_map(|page| &page.templates)
                    .any(|template| !template.rename && !template.fields.is_empty())
        })
    }

    /// Whether applying it adds a page: Table 246's `/Pages`, likewise, where one names a template.
    pub(crate) fn adds_pages(&self) -> bool {
        self.data
            .files()
            .iter()
            .flat_map(|file| &file.pages)
            .any(|page| !page.templates.is_empty())
    }

    /// Whether applying it places an annotation: Table 246's `/Annots`, likewise.
    pub(crate) fn places_annotations(&self) -> bool {
        self.data
            .files()
            .iter()
            .any(|file| !file.annotations.is_empty())
    }

    /// The word in front of every sentence about it.
    pub(crate) const fn word(&self) -> &'static str {
        self.arrival.word()
    }
}

/// Table 253's second file, read and not yet applied: what its named pages are held as while the
/// reader's level is asked about them (ADR 10046).
#[derive(Debug, Clone)]
pub(crate) struct ArrivedPages {
    /// Table 253's `/F`, which the sentences say and the references waiting for it are found by.
    pub(crate) file: String,
    /// The file.
    source: Arc<Document>,
}

impl PartialEq for ArrivedPages {
    /// The same reading of the same file: a document has no equality of its own.
    fn eq(&self, other: &Self) -> bool {
        self.file == other.file && Arc::ptr_eq(&self.source, &other.source)
    }
}

/// Reads §12.7.6.4's form data from bytes the host supplied, in either format the clause names,
/// and says what the file says of itself; [`apply_import`] applies it once the reader's level has
/// let it through.
///
/// Which reader is chosen is the file *name*'s answer and not the bytes', because that is the only
/// answer either clause gives: `pdf_model::action::data_format` reads §12.7.8.1's extension for
/// both §12.7.6.4's action and Annex O's `fdf` parameter, and whichever reader it picks then says
/// for itself whether the bytes were that format. The two meet at `FormsData`, so everything below
/// this — the `/ID` comparison, the `owed` sentences, `ViewState::import` — is written once.
///
/// `import` is the one that named the file. `None` is a file that could not be read, and the
/// outcome says why.
pub(crate) fn read_import(
    open: &mut Open,
    import: ImportData,
    bytes: &[u8],
    arrival: Arrival,
) -> (Option<HeldImport>, Outcome) {
    use pdf_model::action::DataFormat;
    use pdf_model::forms_data::FormsData;

    let word = arrival.word();
    let mut outcome = Outcome::default();
    let data = if import.format == DataFormat::Xfdf {
        match pdf_model::xfdf::read(bytes) {
            Ok(data) => data,
            Err(error) => {
                outcome
                    .notes
                    .push(format!("{word}: {}: {error}", import.file));
                return (None, outcome);
            }
        }
    } else {
        let opened = match Document::open(bytes.to_vec()) {
            Ok(opened) => opened,
            Err(error) => {
                outcome
                    .notes
                    .push(format!("{word}: cannot read {}: {error}", import.file));
                return (None, outcome);
            }
        };
        match FormsData::read(&opened) {
            Ok(data) => data,
            Err(error) => {
                outcome
                    .notes
                    .push(format!("{word}: {}: {error}", import.file));
                return (None, outcome);
            }
        }
    };

    // §14.4's file identifier, where both files state one: an FDF exported from a different
    // document is imported anyway — the clause states no rule against it and a form's fields may
    // legitimately be shared — but a person deserves to be told.
    if data.belongs_to(&open.document) == Some(false) {
        outcome.notes.push(format!(
            "{word}: this file's identifier names a different document"
        ));
    }
    // Table 246's `/Status` is "a status string that shall be displayed", and an embedded FDF is
    // an FDF — so `FormsData::statuses` gives this file's and every embedded file's, in the order
    // an import applies them (ADR 1185).
    for status in data.statuses() {
        outcome.notes.push(format!("{word}: status — {status}"));
    }
    for owed in &data.owed {
        outcome.notes.push(format!("{word}: not applied — {owed}"));
    }
    let held = HeldImport {
        file: import.file,
        arrival,
        data: Arc::new(data),
    };
    (Some(held), outcome)
}

/// The sentence naming one annotation of the page an import replaces, or would.
///
/// `asked` words it for the question a `yes` answers, before anything is replaced.
pub(crate) fn replacement_sentence(
    word: &str,
    replaced: &pdf_model::view::Replacement,
    asked: bool,
) -> String {
    let taken = replaced.gone.len().saturating_sub(1);
    let with = if taken == 0 {
        String::new()
    } else {
        format!(", with {taken} annotation(s) of its popup and thread")
    };
    format!(
        "{word}: the annotation named {:?} on page {} {} by the imported one of that name{with} \
         (ISO 32000-2 Table 166's /NM)",
        replaced.name,
        replaced.page.saturating_add(1),
        if asked {
            "would be replaced"
        } else {
            "is replaced"
        }
    )
}

/// Applies a [`HeldImport`] the reader's level let through, into `outcome`.
///
/// The field values and template pages are this view's at once, as an action's are, and stand
/// under a person's typing (ADR 1661). The annotations are an entry of the edit log as well
/// (`Done::Import`), because an undo or a redo replays the log onto a view with every addition
/// cleared, and an import outside it would be taken away by the first undo of anything after it
/// (ADR 8357). Each annotation of the page it replaced is said, one sentence each.
pub(crate) fn apply_import(open: &mut Open, held: &HeldImport, outcome: &mut Outcome) {
    let word = held.word();
    let applied = open.view.import(&open.document, &held.data);
    if applied.annotations > 0 {
        open.log_import(Arc::clone(&held.data));
    }
    outcome.notes.push(
        held.arrival.applied(
            // Every file the import applied, which Table 246's `/EmbeddedFDFs` can make more than
            // one (ADR 1185).
            held.data
                .files()
                .iter()
                .map(|file| file.fields.len())
                .sum::<usize>(),
            &held.file,
            applied.widgets,
        ),
    );
    for replaced in &applied.replaced {
        outcome
            .notes
            .push(replacement_sentence(word, replaced, false));
    }
    for name in &applied.unmatched {
        outcome
            .notes
            .push(format!("{word}: this document has no field named {name}"));
    }
    for refusal in &applied.refused {
        outcome.notes.push(format!("{word}: declined — {refusal}"));
    }
    // Table 253's `/F`: a second host question, raised while the first is being applied. The
    // sentences are said before it is asked, so a person sees what is being asked for and why
    // even in a window that supplies nothing (ADR 1239).
    for awaited in &applied.awaiting {
        outcome.notes.push(format!("{word}: waiting — {awaited}"));
    }
    if applied.pages > 0 {
        // §12.7.7's template pages become part of the document being shown, so the page count
        // moves — which is the one thing an action in this program has ever changed about how
        // many pages there are.
        open.recount();
        outcome.pages_added = true;
        outcome.notes.push(format!(
            "{word}: {} template page(s) added; the document now has {}",
            applied.pages, open.page_count
        ));
    }
    // §12.7.8's values are what §12.7.4.3 lays out, so a successful import changes this page's
    // ink.
    outcome.redraw = true;
    request_named_page(open, outcome);
}

/// §12.6.4.4's embedded go-to, the one action that changes the document.
///
/// The target is *inside the file already open* — §7.11.4's embedded file streams — so this needs
/// no filesystem and no permission of any kind, which is what separates it from §12.6.4.3's
/// remote go-to standing beside it and refused.
///
/// Table 204's `/NewWindow` is a *should* and this is one view, so the target replaces the source
/// and says so.
fn open_embedded(open: &mut Open, target: &EmbeddedGoTo, outcome: &mut Outcome) {
    // Table 204's `/F` names a root document somewhere else, and this process has no filesystem
    // to find it (`CLAUDE.md` principle 3). So the walk suspends here and the *name* goes to
    // whoever opened the document, which is §12.7.6.4's shape one clause over; `resume` is where
    // the remaining `/T` steps run, against the root that comes back.
    if let Some(root) = &target.root {
        match root {
            // §7.11.2.2's forbidden relative URL is the one form nothing is asked for, because
            // asking would mean having resolved it — which is the hazard that sentence is about.
            TargetRoot::ForbiddenUrl(url) => outcome.notes.push(format!(
                "this link was not followed — GoToE: {url} names no place beside this document \
                 (ISO 32000-2 §7.11.2.2 limits a relative URL file specification to a path)"
            )),
            TargetRoot::Url {
                url,
                relative: true,
            } => outcome.notes.push(format!(
                "this link was not followed — GoToE: {url} is a partial URL and where this \
                 document itself is is not this reader's to know"
            )),
            TargetRoot::File(_) | TargetRoot::Url { .. } => {
                outcome.needs_file.push(Requested::Root(target.clone()));
            }
        }
        return;
    }
    let mut source = open.parents.clone();
    source.push(Arc::clone(&open.opened));
    let lineage = match target.target_in(&source) {
        Ok(lineage) => lineage,
        Err(error) => {
            outcome
                .notes
                .push(format!("this link was not followed — GoToE: {error}"));
            return;
        }
    };
    jump_into(target, lineage, &source, outcome);
}

/// §12.6.4.4's walk resumed against the root document Table 204's `/F` named.
///
/// **The bounds are the source document's, unchanged across the pause.** `open_with_limits` is
/// what carries them, which is the same sentence `pdf_model::action`'s own `open_embedded` writes
/// about a child: a document reached through an action is held to the bounds of the one a person
/// opened, whether it came out of that file or off a host's disk.
///
/// A host that declines is answered by [`decline`] instead, and both say so out loud: a
/// click that silently does nothing is indistinguishable from a click on nothing (trap 5).
pub(crate) fn resume_root(open: &Open, target: &EmbeddedGoTo, bytes: &[u8]) -> Outcome {
    let mut outcome = Outcome::default();
    let name = target
        .root
        .as_ref()
        .map_or("", |root| root.name())
        .to_owned();
    let root = match Document::open_with_limits(bytes.to_vec(), open.document.limits()) {
        Ok(root) => root,
        Err(error) => {
            outcome.notes.push(format!(
                "this link was not followed — GoToE: cannot read {name}: {error}"
            ));
            return outcome;
        }
    };
    match target.target_from_root(root) {
        Ok(lineage) => jump_into(target, lineage, &[], &mut outcome),
        Err(error) => outcome
            .notes
            .push(format!("this link was not followed — GoToE: {error}")),
    }
    outcome
}

/// What is said when a host will not supply the file `purpose` wanted, which `requested` named.
///
/// Out loud at every one: a click that silently does nothing is indistinguishable from a click on
/// nothing (trap 5). §12.7.8's named page is [`decline_named_page`]'s, which lets its references go.
pub(crate) fn decline(purpose: Purpose, requested: Option<&Requested>) -> Outcome {
    let declines = match (purpose, requested) {
        (Purpose::ImportData, _) => "import-data: declined —",
        (Purpose::TargetRoot, _) => "this link was not followed — GoToE:",
        (Purpose::ThreadDocument, _) => "this link was not followed — Thread:",
        (Purpose::LaunchDocument, Some(_)) => "this link was not followed — Launch:",
        (Purpose::RemoteDocument | Purpose::LaunchDocument, _) => {
            "this link was not followed — GoToR:"
        }
        (Purpose::NamedPage, _) => "named page:",
    };
    let named = requested
        .map(Requested::name)
        .filter(|name| !name.is_empty())
        .map_or_else(String::new, |name| format!(" {name}"));
    let mut outcome = Outcome::default();
    outcome
        .notes
        .push(format!("{declines}{named} was not supplied"));
    outcome
}

/// §12.6.4.3's remote go-to, as far as a crate with no filesystem can take it.
///
/// > A remote go-to action is similar to an ordinary go-to action but jumps to a destination in
/// > another PDF file instead of the current file.
///
/// Table 203's `/F` is "\[t]he file in which the destination shall be located", and by rule 2 the
/// question of whether this machine gives a document a file is never this crate's. So the walk
/// suspends here and the *name* goes to whoever opened the document, which is exactly what
/// [`open_embedded`] does with Table 204's `/F` and what §12.7.6.4's import does with Table
/// 243's; [`resume_remote`] is where it continues against the bytes that come back. ADR 1227.
fn open_remote(remote: &RemoteGoTo, outcome: &mut Outcome) {
    match &remote.file {
        // §7.11.2.2's forbidden relative URL is the one form nothing is asked for, because
        // asking would mean having resolved it — which is the hazard that sentence is about.
        TargetRoot::ForbiddenUrl(url) => outcome.notes.push(format!(
            "this link was not followed — {}: {url} names no place beside this document (ISO \
             32000-2 §7.11.2.2 limits a relative URL file specification to a path)",
            remote.act.action_name()
        )),
        TargetRoot::Url {
            url,
            relative: true,
        } => outcome.notes.push(format!(
            "this link was not followed — {}: {url} is a partial URL and where this document \
             itself is is not this reader's to know",
            remote.act.action_name()
        )),
        TargetRoot::File(_) | TargetRoot::Url { .. } => {
            outcome.needs_file.push(Requested::Document(remote.clone()));
        }
    }
}

/// Whether bytes a launch action's `/F` named are a PDF, by §7.5.2's header.
///
/// ISO 32000-2 §7.5.2: "The PDF file begins with the 5 characters ' %PDF -' and byte offsets shall
/// be calculated from the PERCENT SIGN (25h)", and its NOTE 1 allows bytes before it — so the
/// marker is looked for in the first 1024 bytes, the window `pdf_syntax` measures offsets from.
/// Table 207's `/F` may name an application as well as a document, and the name says nothing
/// about which: this is the one point at which the file's kind is known (ADR 1358). Public so that
/// a host deciding what to do with a launched file that is not a PDF asks the same question of the
/// same bytes (ADR 2171).
#[must_use]
pub fn states_a_pdf_header(bytes: &[u8]) -> bool {
    const WINDOW: usize = 1024;
    bytes
        .get(..bytes.len().min(WINDOW))
        .is_some_and(|start| start.windows(5).any(|at| at == b"%PDF-"))
}

/// §12.6.4.3's jump made, against the document a host supplied.
///
/// **The bounds are the source document's, unchanged across the pause**, which is
/// [`resume_root`]'s sentence for [`resume_root`]'s reason: a document reached through an action
/// is held to the bounds of the one a person opened.
///
/// A host that declines is answered by [`decline`] instead, and both say so out loud: a
/// click that silently does nothing is indistinguishable from a click on nothing (trap 5).
pub(crate) fn resume_remote(open: &mut Open, remote: RemoteGoTo, bytes: &[u8]) -> Outcome {
    let mut outcome = Outcome::default();
    let name = remote.file.name().to_owned();
    let act = remote.act.action_name();
    // Table 207's `/F` is "[t]he application that shall be launched or the document that shall be
    // opened or printed", and only the bytes say whether it is a PDF. A PDF is opened below exactly
    // as a remote go-to's is; anything else is not this reader's to open, and what becomes of it —
    // a program started never, a document handed to this machine's own handler at the reader's
    // level — is the host's, which says so (ADRs 1358, 2171). Table 207's `/NewWindow` "shall be
    // ignored" for it, which it is, since nothing is opened here.
    if remote.act == RemoteAct::Launch && !states_a_pdf_header(bytes) {
        outcome.notes.push(format!(
            "this link was not followed — Launch: {name} is not a PDF document (§7.5.2's header), \
             so this reader does not open it (Table 207)"
        ));
        return outcome;
    }
    // Table 203's `/NewWindow`, read and carried. What a window does with it — open the document
    // beside the one it was reached from, or in place of it and say so — is decided where
    // `Command::Beside`'s reserve is held, because that is the only place this program knows
    // whether it has a second view at all (ADR 1263).
    outcome.new_window = remote.new_window;
    let limits = open.document.limits();
    let opened = match Document::open_with_limits(bytes.to_vec(), limits) {
        Ok(opened) => opened,
        // §7.6.4.1: "the interactive PDF processor should prompt for a password". The file is a
        // document this program can read once a person supplies one, so the jump is held rather
        // than declined, and the prompt is the host's — the same event a document a host named
        // raises, answered by the same `Command::Open` (ADR 1332).
        Err(pdf_syntax::SyntaxError::PasswordRequired) => {
            outcome
                .notes
                .push(format!("{act}: {name} asks for a password (§7.6.4.1)"));
            outcome.locked = Some(Box::new(Locked {
                held: Held::Remote(remote),
                limits,
            }));
            return outcome;
        }
        Err(error) => {
            outcome.notes.push(format!(
                "this link was not followed — {act}: cannot read {name}: {error}"
            ));
            return outcome;
        }
    };
    let mut replacement = Open::around(opened);
    match place_remote(&remote, &mut replacement) {
        Ok(note) => {
            outcome.landed = Some(note);
            outcome.replacement = Some(Box::new(replacement));
        }
        Err(declined) => outcome.notes.push(declined),
    }
    outcome
}

/// A file a document named that asked for a password, held until the host opens it with one.
///
/// The whole request, for [`Requested`]'s reason — Table 203's `/D` and `/SD`, Table 209's `/D`
/// and `/B` and Table 253's `/Name` are each read in the file that has not been opened yet — and
/// the source's bounds, for [`resume_remote`]'s. One hold for the three clauses whose `/F` names a
/// second PDF, so that every such file is asked about and retried the same way (ADR 1335).
#[derive(Debug)]
pub(crate) struct Locked {
    /// What was to be done with the file.
    pub(crate) held: Held,
    /// The bounds of the document the request was in.
    pub(crate) limits: pdf_syntax::Limits,
}

/// What a [`Locked`] file was asked for.
#[derive(Debug)]
pub(crate) enum Held {
    /// §12.6.4.3's jump, whose Table 203 `/F` asked.
    Remote(RemoteGoTo),
    /// §12.6.4.7's jump, whose Table 209 `/F` asked.
    Thread(ThreadJump),
    /// §12.7.8's named pages, whose Table 253 `/F` — the file named here — asked.
    NamedPage(String),
    /// §12.3.5.1's document presented first, which the collection a host opened embeds.
    Initial(InitialDocument),
}

/// A collection's initial document that asked for §7.6.4.1's password, held with its bytes.
///
/// The bytes are the container's embedded file stream, decoded, and kept here because no host has
/// them: a host holds the file it opened, which is the container. Its retry therefore re-sends
/// the container under the container's name, and that is what lets the retry be told from any
/// other open of the same name (ADR 8759).
#[derive(Debug)]
pub(crate) struct InitialDocument {
    /// How the notes name the child: `/D`'s entry, or the first item of the panel's order.
    which: String,
    /// The child's bytes, decoded out of the container.
    bytes: pdf_syntax::FileBytes,
    /// The container, which becomes the child's one parent once it opens.
    container: Arc<Document>,
}

impl Locked {
    /// A file a document in another viewer named, which is opened next. That viewer has bounds of its
    /// own, and they are the same for every document.
    pub(crate) const fn of_a_link(link: RemoteGoTo) -> Self {
        Self {
            held: Held::Remote(link),
            limits: pdf_syntax::Limits::DEFAULT,
        }
    }

    /// Whether the file becomes the document shown once it opens.
    ///
    /// Two of the three do: §12.6.4.3's and §12.6.4.7's jumps each show the file they name.
    /// §12.7.8's named page is drawn into the document that asked for it, so its file is read and
    /// put down again, and never takes a name of its own (ADR 1335).
    pub(crate) const fn opens_a_document(&self) -> bool {
        !matches!(self.held, Held::NamedPage(_))
    }

    /// The bytes a retry opens, given the bytes a host sent with it, or `None` where what the host
    /// sent is not a retry of this hold.
    ///
    /// For a file a document named, the host's bytes are the file: the host was supplied it and
    /// re-sends it. For a collection's initial document they are the container's, the one file
    /// the host has, so they are compared with the container and the child's kept bytes are what
    /// open; anything else sent under the container's name is a different open, which ends the
    /// hold rather than being answered with the child (ADR 8759).
    pub(crate) fn retried_with(
        &self,
        sent: &pdf_syntax::FileBytes,
    ) -> Option<pdf_syntax::FileBytes> {
        let Held::Initial(initial) = &self.held else {
            return Some(sent.clone());
        };
        let container = initial.container.bytes();
        let same = sent.same(container)
            || (sent.len() == container.len()
                && sent.read(0..sent.len()) == container.read(0..container.len()));
        same.then(|| initial.bytes.clone())
    }

    /// What the host supplied the file for, which is also what it declines the file under.
    ///
    /// `Command::Supply` with no bytes is a host's one way of saying a file will not be given,
    /// and a prompt a person cancels is that answer arriving late: the file was supplied, and
    /// then the one thing that would have made it readable was not (ADR 1345).
    ///
    /// `None` for a collection's initial document, which no host was asked to supply: a prompt
    /// cancelled for it leaves the container showing, which is already what is shown, and the
    /// hold ends with the next open of any name (ADR 8759).
    pub(crate) const fn purpose(&self) -> Option<Purpose> {
        match &self.held {
            Held::Remote(remote) => Some(purpose_of(remote.act)),
            Held::Thread(_) => Some(Purpose::ThreadDocument),
            Held::NamedPage(_) => Some(Purpose::NamedPage),
            Held::Initial(_) => None,
        }
    }

    /// Puts a file that opened at the place its jump names, or says why it cannot be.
    ///
    /// # Errors
    ///
    /// [`place_remote`]'s or [`place_threaded`]'s sentence; and, for a named page, the sentence
    /// that says this is not a document to show.
    pub(crate) fn place(&self, replacement: &mut Open) -> Result<String, String> {
        match &self.held {
            Held::Remote(remote) => place_remote(remote, replacement),
            Held::Thread(threaded) => place_threaded(threaded, replacement),
            Held::NamedPage(file) => Err(format!(
                "named page: {file} is drawn into the document that named it, not shown"
            )),
            Held::Initial(initial) => {
                present_initial(&initial.which, &initial.container, replacement)
            }
        }
    }
}

/// Puts a remote document that has been read at the page §12.6.4.3's action names.
///
/// One function for the jump made at once and the jump made after §7.6.4.1's prompt, so that the
/// two cannot come to disagree about which page a destination names.
///
/// # Errors
///
/// The sentence that declines the jump: a document with no pages, or none the action names.
pub(crate) fn place_remote(remote: &RemoteGoTo, replacement: &mut Open) -> Result<String, String> {
    let name = remote.file.name();
    let act = remote.act.action_name();
    if replacement.page_count == 0 {
        return Err(format!(
            "this link was not followed — {act}: {name} has no pages"
        ));
    }
    // Table 207 names a document to be opened and no place in it, so it opens where opening it
    // puts it — which `Open::around` has already decided — rather than at a page nobody named.
    if remote.act == RemoteAct::Launch {
        replacement.reached = Reached::ByName;
        return Ok(format!(
            "opened {name}, {} page(s), as the launch action asked",
            replacement.page_count
        ));
    }
    // Read in the *remote* document, because that is the only document either entry is about:
    // §12.3.2.2 makes an explicit destination's first element "an integer page number within the
    // remote document", and Table 203's `/SD` names "a structure element ID in the remote
    // document".
    let pages = Pages::new(&replacement.document);
    let place = remote
        .page_in(&replacement.document, &pages)
        .filter(|(index, _)| *index < replacement.page_count);
    let Some((page_index, view)) = place else {
        return Err(format!(
            "this link was not followed — {act}: {name} holds no page this action names"
        ));
    };
    // Table 203's `/D` is "\[t]he destination to jump to", and a destination is a page *and*
    // Table 149's view of it — so the view applied is the one the entry that named the page
    // states, `/SD`'s own where its element decided (§12.3.2.3, ADR 3498).
    drop(pages);
    replacement.reached = Reached::AtAPlace;
    replacement.page_index = page_index;
    replacement.pending_views = view.into_iter().collect();
    Ok(format!(
        "opened {name}, {} page(s), at page {}",
        replacement.page_count,
        page_index.saturating_add(1)
    ))
}

/// §12.6.4.7's thread action whose Table 209 `/F` names a second document.
///
/// > A thread action jumps to a specified bead on an article thread (see 12.4.3, "Articles"), in
/// > either the current document or a different one.
///
/// *A different one* is this branch, and it needs nothing §12.6.4.3 did not already need:
/// [`open_remote`]'s three cases over the same [`TargetRoot`], because Table 209's `/F` is a file
/// specification like Table 203's and §7.11.2.2's restriction on a relative URL is about the
/// specification rather than about the action. [`resume_threaded`] is where the jump is made.
/// ADR 1239.
fn open_threaded(threaded: &ThreadJump, outcome: &mut Outcome) {
    let Some(file) = &threaded.file else {
        return;
    };
    match file {
        TargetRoot::ForbiddenUrl(url) => outcome.notes.push(format!(
            "this link was not followed — Thread: {url} names no place beside this document (ISO \
             32000-2 §7.11.2.2 limits a relative URL file specification to a path)"
        )),
        TargetRoot::Url {
            url,
            relative: true,
        } => outcome.notes.push(format!(
            "this link was not followed — Thread: {url} is a partial URL and where this document \
             itself is is not this reader's to know"
        )),
        TargetRoot::File(_) | TargetRoot::Url { .. } => {
            outcome.needs_file.push(Requested::Thread(threaded.clone()));
        }
    }
}

/// §12.6.4.7's jump made, against the document Table 209's `/F` named.
///
/// **Every one of Table 209's entries is read in the document that arrived**, because that is the
/// only document any of them is about: `/D`'s index is "within the Threads array of its
/// document's catalog dictionary" and its title is the one "specified in its thread information
/// dictionary", and `/B`'s index is "within its thread". `pdf_model::action::thread` has already
/// refused the two spellings that are references, which Table 209 says shall be in the current
/// file — so nothing here resolves an object of the wrong document.
///
/// **The bounds are the source document's, unchanged across the pause**, which is
/// [`resume_remote`]'s sentence for [`resume_remote`]'s reason.
pub(crate) fn resume_threaded(open: &mut Open, threaded: ThreadJump, bytes: &[u8]) -> Outcome {
    let mut outcome = Outcome::default();
    let name = threaded
        .file
        .as_ref()
        .map_or("", TargetRoot::name)
        .to_owned();
    let limits = open.document.limits();
    let opened = match Document::open_with_limits(bytes.to_vec(), limits) {
        Ok(opened) => opened,
        // §7.6.4.1's prompt, on [`resume_remote`]'s argument: Table 209's `/F` names a document
        // this program can read once a person supplies a password, so the jump is held and the
        // retry is `Command::Open` (ADR 1335).
        Err(pdf_syntax::SyntaxError::PasswordRequired) => {
            outcome
                .notes
                .push(format!("Thread: {name} asks for a password (§7.6.4.1)"));
            outcome.locked = Some(Box::new(Locked {
                held: Held::Thread(threaded),
                limits,
            }));
            return outcome;
        }
        Err(error) => {
            outcome.notes.push(format!(
                "this link was not followed — Thread: cannot read {name}: {error}"
            ));
            return outcome;
        }
    };
    let mut replacement = Open::around(opened);
    match place_threaded(&threaded, &mut replacement) {
        Ok(note) => {
            outcome.landed = Some(note);
            outcome.replacement = Some(Box::new(replacement));
        }
        Err(declined) => outcome.notes.push(declined),
    }
    outcome
}

/// Puts a document Table 209's `/F` named at the bead §12.6.4.7's action names.
///
/// One function for the jump made at once and the jump made after §7.6.4.1's prompt, which is
/// [`place_remote`]'s reason one clause over.
///
/// # Errors
///
/// The sentence that declines the jump: a document with no pages, or no such thread or bead.
pub(crate) fn place_threaded(
    threaded: &ThreadJump,
    replacement: &mut Open,
) -> Result<String, String> {
    let name = threaded.file.as_ref().map_or("", TargetRoot::name);
    if replacement.page_count == 0 {
        return Err(format!(
            "this link was not followed — Thread: {name} has no pages"
        ));
    }
    let articles = pdf_model::article::Articles::read(&replacement.document);
    let pages = Pages::new(&replacement.document);
    let bead = threaded.bead_in(&articles);
    let page_index = bead
        .and_then(|bead| bead.page_index(&pages))
        .filter(|index| *index < replacement.page_count);
    // Table 163's `/R` is where the window goes, for the reason the same composition in `perform`
    // records: a thread followed to a bead shows the bead rather than the page it sits on.
    let view = bead.and_then(|bead| bead.rect);
    drop(pages);
    let Some(page_index) = page_index else {
        return Err(format!(
            "this link was not followed — Thread: {name} has no such thread or bead, or its bead \
             names no page of that file"
        ));
    };
    replacement.reached = Reached::AtAPlace;
    replacement.page_index = page_index;
    // On the *replacement* rather than on the outcome, because a replacement is where the page
    // the jump named now lives: `Viewer::apply` drops an outcome's own page and view when a
    // document replaces the one every earlier request was about.
    if let Some(rect) = view {
        replacement.pending_views = vec![pdf_model::destination::View::FitR { rect }];
    }
    Ok(format!(
        "opened {name}, {} page(s), at page {}",
        replacement.page_count,
        page_index.saturating_add(1)
    ))
}

/// §12.7.8's named page in a second file, asked for one file at a time.
///
/// Table 253's `/F` is "\[t]he file containing the named page", and an import that met one is
/// holding it: `pdf_model::view::ViewState::file_awaited` names the next file and this is the
/// only place that turns it into a question. A file that has come and is being asked about at the
/// reader's level is not asked for again. One at a time because a person answering for two
/// files at once is answering one question twice, and because each answer may raise the next —
/// a template's own fields may state an `/APRef` in a third file. A second import met while a
/// question waits adds its files behind that one (ADRs 1239, 9838).
fn request_named_page(open: &mut Open, outcome: &mut Outcome) {
    if let Some(file) = open.view.file_awaited()
        && !open.awaited.wants_a_named_page()
        && !matches!(open.asking, Some(crate::open::Held::NamedPages(_)))
    {
        outcome
            .needs_file
            .push(Requested::NamedPage(file.to_owned()));
    }
}

/// The second file a host supplied for §12.7.8's named pages, read; [`apply_named_pages`] applies it
/// once the reader's level has let it through. `Err` is what there is to say where it cannot be.
///
/// The bounds are the document being read, for [`resume_remote`]'s reason: a file reached through
/// an action is held to the bounds of the one a person opened. What the pages become is
/// `ViewState::supply_named_pages`'s, and nothing of the second document outlives this call — the
/// copy it makes names nothing of it (ADR 1223).
pub(crate) fn read_named_pages(
    open: &mut Open,
    file: String,
    bytes: &[u8],
) -> Result<ArrivedPages, Box<Outcome>> {
    if open.view.file_awaited() != Some(file.as_str()) {
        return Err(Box::new(no_longer_awaited(open)));
    }
    let limits = open.document.limits();
    match Document::open_with_limits(bytes.to_vec(), limits) {
        // §7.6.4.1's prompt, on [`resume_remote`]'s argument: Table 253's `/F` names a PDF this
        // program can read once a person supplies a password. The references into it stay
        // waiting, so nothing is declined and the next file is not asked for until this one is
        // settled (ADR 1335).
        Err(pdf_syntax::SyntaxError::PasswordRequired) => {
            let mut outcome = Outcome::default();
            outcome
                .notes
                .push(format!("named page: {file} asks for a password (§7.6.4.1)"));
            outcome.locked = Some(Box::new(Locked {
                held: Held::NamedPage(file),
                limits,
            }));
            Err(Box::new(outcome))
        }
        source => named_pages_read(open, file, source),
    }
}

/// A file the import waiting for it was undone before it was given: nothing is made of it, and what
/// the document waits for now is asked for.
fn no_longer_awaited(open: &mut Open) -> Outcome {
    let mut outcome = Outcome::default();
    request_named_page(open, &mut outcome);
    outcome
}

/// The second file as it was read — at once, or after §7.6.4.1's prompt, so the two cannot come to
/// disagree about what a file gives.
pub(crate) fn named_pages_read(
    open: &mut Open,
    file: String,
    source: Result<Document, pdf_syntax::SyntaxError>,
) -> Result<ArrivedPages, Box<Outcome>> {
    match source {
        Ok(source) => Ok(ArrivedPages {
            file,
            source: Arc::new(source),
        }),
        Err(error) => {
            let mut outcome = Outcome::default();
            outcome
                .notes
                .push(format!("named page: cannot read {file}: {error}"));
            say_declined(open, &file, NOT_SUPPLIED, &mut outcome);
            request_named_page(open, &mut outcome);
            Err(Box::new(outcome))
        }
    }
}

/// §12.7.8's named pages applied from the second file. An import undone while the reader was asked
/// waits for nothing, and nothing is made of its file.
pub(crate) fn apply_named_pages(open: &mut Open, arrived: &ArrivedPages) -> Outcome {
    let file = arrived.file.as_str();
    if open.view.file_awaited() != Some(file) {
        return no_longer_awaited(open);
    }
    let mut outcome = Outcome::default();
    let applied = open
        .view
        .supply_named_pages(&open.document, file, &arrived.source);
    for refusal in &applied.refused {
        outcome
            .notes
            .push(format!("named page: declined — {refusal}"));
    }
    for awaited in &applied.awaiting {
        outcome
            .notes
            .push(format!("named page: waiting — {awaited}"));
    }
    outcome.notes.push(format!(
        "named page: {file} gave {} appearance(s) and {} page(s)",
        applied.widgets, applied.pages
    ));
    if applied.pages > 0 {
        open.restand();
        open.recount();
        outcome.pages_added = true;
        outcome.notes.push(format!(
            "named page: the document now has {} page(s)",
            open.page_count
        ));
    }
    // §12.7.4.3 lays out what an import changed, and a page added changes what is on the screen.
    outcome.redraw = true;
    request_named_page(open, &mut outcome);
    outcome
}

/// Why a named page did not come: its file did not.
pub(crate) const NOT_SUPPLIED: &str = "was not supplied";

/// Why a named page did not come: its file did, and the reader's level kept it out.
pub(crate) const NOT_LET_IN: &str = "was given and not applied";

/// What is said when Table 253's `/F` gives nothing, for the reason `why`.
pub(crate) fn decline_named_page(open: &mut Open, file: &str, why: &str) -> Outcome {
    if open.view.file_awaited() != Some(file) {
        return no_longer_awaited(open);
    }
    let mut outcome = Outcome::default();
    say_declined(open, file, why, &mut outcome);
    request_named_page(open, &mut outcome);
    outcome
}

/// A file held for §7.6.4.1's password whose prompt a person cancelled, or ran out of attempts.
///
/// §7.6.4.1 says the processor "should prompt for a password" and states nothing about a prompt
/// declined, so this is the file not supplied, said with the reason. For a jump that is a sentence
/// and nothing else. For §12.7.8's named pages it is the references declined: Table 253's `/F` is
/// "\[t]he file containing the named page", no page arrives from it, and each widget keeps the
/// appearance its own dictionary states — the one the import found there — which is what
/// [`decline_named_page`] already does for a file no host would give. The next file an import is
/// waiting for is then asked for, as after any other answer (ADR 1345).
pub(crate) fn withdraw(open: &mut Open, locked: &Locked) -> Outcome {
    let mut outcome = Outcome::default();
    match &locked.held {
        Held::Remote(remote) => outcome.notes.push(format!(
            "this link was not followed — GoToR: {} was not opened, because the password it asks \
             for was not given (§7.6.4.1)",
            remote.file.name()
        )),
        Held::Thread(threaded) => outcome.notes.push(format!(
            "this link was not followed — Thread: {} was not opened, because the password it asks \
             for was not given (§7.6.4.1)",
            threaded.file.as_ref().map_or("", TargetRoot::name)
        )),
        Held::NamedPage(file) => {
            outcome.notes.push(format!(
                "named page: {file} was not opened, because the password it asks for was not \
                 given (§7.6.4.1)"
            ));
            // A file whose references were declined meanwhile has nothing left waiting.
            if open.view.file_awaited() == Some(file.as_str()) {
                say_declined(open, file, NOT_SUPPLIED, &mut outcome);
                outcome.redraw = true;
            }
            request_named_page(open, &mut outcome);
        }
        Held::Initial(initial) => outcome.notes.push(format!(
            "{} was not opened, because the password it asks for was not given (§7.6.4.1); the \
             container's own pages are shown",
            initial.which
        )),
    }
    outcome
}

/// Every reference into one declined file, said out loud (trap 5).
fn say_declined(open: &mut Open, file: &str, why: &str, outcome: &mut Outcome) {
    for note in open.view.decline_named_pages(file, why) {
        outcome.notes.push(format!("named page: declined — {note}"));
    }
}

/// Shows the document a completed walk ended in, at the destination the action names inside it.
///
/// `lineage` is [`EmbeddedGoTo::target_in`]'s answer: the target last and its parents before it.
/// `source` is the lineage the walk started from, the document showing last, and empty where the
/// walk started from a root a host supplied. A walk that ended in the document showing is a jump
/// within it, and one that ended in one of its parents shows that parent again — the document it
/// was, kept, rather than a copy (ADR 2964).
fn jump_into(
    target: &EmbeddedGoTo,
    mut lineage: Vec<Arc<Document>>,
    source: &[Arc<Document>],
    outcome: &mut Outcome,
) {
    let Some(arrived) = lineage.pop() else {
        return;
    };
    // The destination is read in the *target*, because a named one is looked up in the target's
    // own tables and §12.3.2.2 makes an explicit one's first element a page number there rather
    // than a reference here. Table 204's `/D` is "\[t]he destination in the target to jump to":
    // its page and Table 149's view of it, so the view is the one the target opens to.
    let place = |document: &Document, page_count: usize| {
        let pages = Pages::new(document);
        pdf_model::destination::Destination::read(document, &target.destination).and_then(
            |destination| {
                destination
                    .page_index_in_target(document, &pages)
                    .filter(|index| *index < page_count)
                    .map(|index| (index, destination.view))
            },
        )
    };
    if source
        .last()
        .is_some_and(|current| Arc::ptr_eq(&arrived, current))
    {
        let page_count = Pages::new(&arrived).len();
        let (index, view) = place(&arrived, page_count).unzip();
        outcome.target = Some(index.unwrap_or(0));
        outcome.view = view;
        return;
    }
    let returned = source.iter().any(|known| Arc::ptr_eq(known, &arrived));
    let mut replacement = Open::around_shared(arrived);
    if replacement.page_count == 0 {
        outcome.notes.push(
            "this link was not followed — GoToE: the embedded document has no pages".to_owned(),
        );
        return;
    }
    let placed = place(&replacement.document, replacement.page_count);
    let page_index = placed.as_ref().map_or(0, |(index, _)| *index);
    replacement.reached = Reached::AtAPlace;
    replacement.page_index = page_index;
    replacement.pending_views = placed.map(|(_, view)| view).into_iter().collect();
    replacement.parents = lineage;
    // Table 204's `/NewWindow`, on `resume_remote`'s argument one clause over — and this is the
    // entry of the two that states the `true` case with a `should` rather than with nothing.
    outcome.new_window = target.new_window;
    if !returned {
        outcome.landed = Some(format!(
            "opened an embedded document, {} page(s), at page {}",
            replacement.page_count,
            page_index.saturating_add(1)
        ));
    }
    outcome.replacement = Some(Box::new(replacement));
}
