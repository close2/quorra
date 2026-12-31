//! ISO 32000-2 §12.5.6.14: the popup window a markup annotation opens.
//!
//! A popup is the one annotation subtype that is never part of the page's own rendering, and the
//! clause says why in its first sentence:
//!
//! > A popup annotation ( PDF 1.3 ) displays text in a popup window for entry and editing. It
//! > shall not appear alone but is associated with a markup annotation, its parent annotation,
//! > and shall be used for editing the parent's text. It shall have no appearance stream or
//! > associated actions of its own and shall be identified by the Popup entry in the parent's
//! > annotation dictionary
//!
//! No appearance stream, so nothing in `crate::appearance` can construct one and
//! `crate::annotation::decided` answers `Nothing` for the subtype; a *window* over the page is a
//! host's to draw, in the same sense §12.3.3's outline is a host's to list. What this module does
//! is read one — where it is, whether it opens with the page, and the four entries §12.5.6.2 and
//! Table 166 put in its title bar and its body — and hand it over.
//!
//! **The text is the parent's, and Table 186 makes that a `shall`**: "the parent annotation's
//! Contents , M , C , and T entries … shall override those of the popup annotation itself". The
//! popup's own four are the fallback the clause's NOTE 3 describes, for a popup with no parent:
//! "\[t]he Contents entry for a popup annotation is relevant only if it has no parent; in that
//! case, it represents the text of the annotation".
//!
//! **Measured over the corpus** (974 documents, first 50 pages each): 45 documents state a popup,
//! 128 popups between them, 7 of which Table 186's `/Open` opens with the page, on 2 documents;
//! 79 have text to show and 4 have no `/Parent`. **No `/Popup` reference names an annotation the
//! page's `/Annots` does not also list**, which is why this walks `/Annots` and does not chase
//! Table 172's entry from the other end: the two routes reach the same 128.
//!
//! **And the parent may not be the annotation whose entries those are**: §12.5.6.2 makes all four
//! of Table 186's overrides *group attributes*, so where the parent is a subordinate in a group the
//! primary's apply and "the corresponding entries in the subordinate annotations shall be ignored".
//! `crate::markup` is that sentence, and 213 of ISO 32000-2's own 2552 windows hang off a
//! subordinate.
//!
//! **A second entry opens the same window and is §12.5.6.4's**, read here;
//! `opens_with_the_page` has the argument. The corpus
//! cannot rank it — `examples/open_annotation_census` finds 28 text annotations, exactly one
//! stating Table 175's `/Open true`, and that one's popup already states its own — so the pair of
//! fixtures below differ only in the rule, which is trap 8's shape.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, ObjectId};

mod listed;
mod rich;

pub use listed::{ListedComment, MOST_ON_A_PAGE, listed};
pub use rich::{
    Measure, RichAlign, RichLeader, RichLeaderPattern, RichNote, RichParagraph, RichRuleStyle,
    RichRun, RichSpacing, RichTabAlign, RichTabStop,
};

use crate::Page;

/// One popup window, read.
///
/// Geometry in default user space and text as §7.9.2.2 decodes it: this is what the *document*
/// says, and every decision about pixels — where a window this size goes on a screen, what its
/// title bar is set in — belongs to whatever draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct Popup {
    /// The popup annotation itself, or the text annotation whose own window this is where it
    /// states no popup (`own_window`, ADR 1723).
    pub annotation: ObjectId,
    /// Table 186's `/Parent`: the markup annotation this window belongs to.
    ///
    /// `None` for the case the clause's NOTE 3 names, where the popup's own entries are the
    /// answer. §12.5.6.2 calls that file wrong — "\[t]he popup annotation type shall not appear
    /// by itself" — and the note says what to do with it anyway, so it is read rather than
    /// refused. Four of the corpus's 128 popups are like this.
    pub parent: Option<ObjectId>,
    /// Table 166's `/Rect`, normalised to `[x0, y0, x1, y1]` with `x0 <= x1` and `y0 <= y1`; for
    /// a text annotation's own window, the place this program chose beside its icon.
    pub rect: [f32; 4],
    /// Whether the window opens with the page, which **two** entries can each say.
    ///
    /// Table 186's `/Open` is the popup's own — "whether the popup annotation shall initially be
    /// displayed open" — and Table 175's is the *text annotation's*: "\[a] flag specifying whether
    /// the annotation shall initially be displayed open". §12.5.6.4 is what makes the second one
    /// a statement about this window rather than about an icon:
    ///
    /// > When closed, the annotation shall appear as an icon; when open, it shall display a popup
    /// > window containing the text of the note in a font and size chosen by the interactive PDF
    /// > processor.
    ///
    /// See this module's `opens_with_the_page` for why that is a disjunction rather than a
    /// precedence.
    ///
    /// *Initially*, which is why a viewer holds the current state elsewhere: this is the file's
    /// opinion about the moment the page appears, not a fact that survives a click.
    pub open: bool,
    /// §12.5.6.2's `/T`, from the parent where there is one.
    ///
    /// > The text label that shall be displayed in the title bar of the annotation's popup window
    /// > when open and active. This entry shall identify the user who added the annotation.
    pub title: Option<String>,
    /// Table 166's `/Contents`, from the parent where there is one: the text in the window.
    pub text: Option<String>,
    /// Table 166's `/M`, **as the file spells it**.
    ///
    /// Not a `pdf_syntax::Date`, and that is the clause rather than laziness: "\[t]he format
    /// should be a date string as described in 7.9.4, "Dates" but interactive PDF processors
    /// shall accept and display a string in any format". A processor that parsed this and
    /// dropped what would not parse would break the `shall`; one that parses it *and* keeps the
    /// original can obey both, so the string is what crosses and [`Popup::modified_date`] is the
    /// half that is a date.
    pub modified: Option<String>,
    /// Table 166's `/C`, converted to RGB — "\[t]he title bar of the annotation's popup window".
    ///
    /// `None` for the value the table gives an empty array: "0 No colour; transparent".
    pub colour: Option<pdf_render::Color>,
    /// Table 172's `/Subj`: "\[t]ext representing a short description of the subject being
    /// addressed by the annotation".
    ///
    /// A *description of the annotation*, which is what separates it from [`Self::text`] and is
    /// why it belongs beside [`Self::title`] rather than inside the body: §12.5.6.2 says a markup
    /// annotation's text "may be displayed in other ways by an interactive PDF processor, such as
    /// in a comments pane", and a pane listing a hundred comments is where a one-line subject
    /// earns its place. Read from the same group source the other four are, because the same
    /// sentence makes it a group attribute — its entries are "Contents (or RC and DS ), M , C ,
    /// T , Popup , CreationDate , Subj , and Open". ADR 1224.
    #[expect(
        clippy::doc_markdown,
        reason = "a verbatim quotation: §12.5.6.2 spells the entry names without backticks"
    )]
    pub subject: Option<String>,
    /// Table 172's `/CreationDate`: "\[t]he date and time (7.9.4, "Dates") when the annotation was
    /// created", as the file spells it.
    ///
    /// The string rather than the parsed date, for [`Self::modified`]'s reason turned round: the
    /// table types this one `date` and cites §7.9.4, so [`Self::created_date`] is the answer a
    /// host formats — and the string is kept because a file that wrote something §7.9.4 does not
    /// state has still said *when*, and dropping it would show a comment with no date and report
    /// nothing (trap 5). A group attribute, like the four beside it. ADR 1224.
    pub created: Option<String>,
    /// Table 172's `/RC` with its formatting, which a host draws in place of [`Self::text`] — "a
    /// rich text string … that shall be displayed in the popup window when the annotation is
    /// opened".
    ///
    /// `None` where the annotation states no `/RC`, where it is not a rich text string this
    /// program reads, or where its characters are not [`Self::text`]'s — Table 166's `/Contents`
    /// is then what the window shows (ADR 1642).
    pub rich: Option<RichNote>,
    /// §12.5.6.2's thread: every reply whose own window this one has absorbed, deepest last.
    ///
    /// Empty for the overwhelming majority of windows, which nobody has replied to. See
    /// [`popups`] for the sentence that makes this a list rather than a second window.
    pub replies: Vec<Comment>,
}

/// One reply in a [`Popup`]'s thread — Table 172's `/RT` `R`, displayed where it belongs.
///
/// ISO 32000-2 §12.5.6.2, Table 172, `/RT`:
///
/// > R The annotation is considered a reply to the annotation specified by IRT . Interactive PDF
/// > processors shall not display replies to an annotation individually but together in the form
/// > of threaded comments.
///
/// So a reply's own popup window is not a window: it is a comment inside the window of what it
/// replies to, and this is that comment. The three text entries are the same three a [`Popup`]
/// carries and are read through the same group rule.
#[derive(Debug, Clone, PartialEq)]
pub struct Comment {
    /// The popup annotation whose window this reply would otherwise have opened.
    ///
    /// Kept so that a host can name what it is showing and so that §12.5.1's activation of the
    /// reply itself has something to match; nothing places it, because a comment has no rectangle.
    pub annotation: ObjectId,
    /// The markup annotation whose text this is — Table 186's `/Parent` of [`Self::annotation`].
    pub parent: Option<ObjectId>,
    /// How many `/IRT` hops separate this reply from the window hosting the thread.
    ///
    /// 1 for a reply to the hosting annotation, 2 for a reply to that reply, and so on. The
    /// clause calls the result *threaded*, and a thread with no depth is a list.
    pub depth: usize,
    /// §12.5.6.2's `/T`: who wrote the reply.
    pub title: Option<String>,
    /// Table 166's `/Contents`, or Table 172's `/RC` behind it: what the reply says.
    pub text: Option<String>,
    /// Table 166's `/M`, as the file spells it — [`Popup::modified`]'s rule, for the same reason.
    pub modified: Option<String>,
    /// Table 172's `/Subj`, for this reply — [`Popup::subject`]'s entry, one thread deep.
    pub subject: Option<String>,
    /// Table 172's `/CreationDate`, for this reply — [`Popup::created`]'s entry.
    ///
    /// A thread is read in the order its replies were *written*, which is what this entry states
    /// and what [`Popup::modified`] does not: a comment edited last is not the comment made last.
    pub created: Option<String>,
    /// Table 172's `/RC` with its formatting, for this reply — [`Popup::rich`]'s entry.
    pub rich: Option<RichNote>,
    /// Table 172's `/IRT`: the annotation this one answers, so that a host can put it under that
    /// one. `None` where the entry is no reference.
    pub answers: Option<ObjectId>,
    /// Table 175's `/State` as the file spells it, where this reply sets §12.5.6.3's state rather
    /// than says something: the state is "in a separate text annotation that refers to the original
    /// annotation by means of its IRT ("in reply to") entry", and a thread that drew that annotation
    /// as an empty reply would hide the one thing it says.
    pub state: Option<String>,
}

impl Popup {
    /// [`Popup::modified`] where it is a date §7.9.4 states.
    ///
    /// A host that wants to reformat the timestamp for a locale asks this; one that wants to obey
    /// Table 166's "shall accept and display a string in any format" shows the other.
    #[must_use]
    pub fn modified_date(&self) -> Option<pdf_syntax::Date> {
        pdf_syntax::Date::parse(self.modified.as_ref()?)
    }

    /// [`Popup::created`] as the date Table 172 types it.
    ///
    /// `None` where the file states none and where what it states is not §7.9.4's format, which
    /// [`Popup::created`] still carries — the entry is typed `date` here rather than left open the
    /// way `/M` is, so a reader that cannot parse one has met a file that broke the type.
    #[must_use]
    pub fn created_date(&self) -> Option<pdf_syntax::Date> {
        pdf_syntax::Date::parse(self.created.as_ref()?)
    }

    /// How wide the window is, in default user space units.
    #[must_use]
    pub fn width(&self) -> f32 {
        self.rect[2] - self.rect[0]
    }

    /// How tall the window is, in default user space units.
    #[must_use]
    pub fn height(&self) -> f32 {
        self.rect[3] - self.rect[1]
    }
}

/// How many bytes of its annotations' texts one page's windows carry between them (ADR 10604).
///
/// Any number of windows may show one annotation's text, by Table 186's `/Parent` or by sharing a
/// string, so a file of a few megabytes states a page of windows whose words are gigabytes. This is
/// some ten thousand pages of prose on one page.
const MAX_WINDOW_WORDS: usize = 32 << 20;

/// Every popup window the page states, in the `/Annots` array's own order.
///
/// §12.5.3's flags are applied first: a popup whose `/F` sets `Hidden` or `NoView` is not
/// displayed, by the same reading `crate::annotation` gives every other annotation, and
/// §12.6.4.11's hide action reaches it through the same [`crate::view::ViewState`].
///
/// **`/F` is read from the popup and not from its parent**, and that is a decision this corpus
/// argues about: `pr7352.pdf` exists to assert that a popup "should fallback to inherit the
/// annotation flags of the parent annotation", which is another reader's rule. Table 186 lists
/// exactly four entries the parent overrides — `Contents`, `M`, `C`, `T` — and `/F` is not one of
/// them; a table that enumerates four is a table that has said something about the fifth.
#[must_use]
pub fn popups(document: &Document, page: &Page, view: &crate::view::ViewState) -> Vec<Popup> {
    // **The page as a person sees it is the file plus what this session added** (ADR 7990): an
    // annotation an import placed is drawn after the page's `/Annots` (§12.5.5), so it is read
    // here after them, and its `/Popup`, `/Parent` and `/IRT` — references to objects only this
    // session holds — are followed through [`Seen`].
    let worded = RefCell::default();
    let words_left = Cell::new(MAX_WINDOW_WORDS);
    let seen = Seen {
        worded: Some(&worded),
        words_left: Some(&words_left),
        ..Seen::of(document, view)
    };
    let annotations = view.seen_on(document, page);
    if annotations.is_empty() {
        return Vec::new();
    }
    // Two passes, because the second needs to know which windows the page actually shows: the
    // first reads every window the file states and the second threads them.
    let mut read_windows: Vec<(Popup, Option<ObjectId>, usize)> = Vec::new();
    // Replies that state no window of their own, which are shown in their thread's or nowhere.
    let mut folded_only: Vec<(Popup, Option<ObjectId>, usize)> = Vec::new();
    // The windows this program places for annotations that state none, and the windows the file
    // states on a group's subordinate, each with that group's primary.
    let mut own: BTreeSet<ObjectId> = BTreeSet::new();
    let mut of_a_group: BTreeMap<ObjectId, ObjectId> = BTreeMap::new();
    let mut answers: BTreeMap<ObjectId, Answered> = BTreeMap::new();
    for (id, dict) in &annotations {
        let (id, dict) = (*id, dict);
        let subtype = document.get_key(dict, "Subtype");
        let subtype = subtype.as_name().map(pdf_syntax::Name::as_bytes);
        if subtype != Some(b"Popup") && is_reply(document, dict) {
            folded_only.extend(popupless_reply(seen, view, id, dict));
            answers.insert(id, Answered::by(document, dict));
            continue;
        }
        if subtype.is_some_and(opens_a_window) {
            if let Some(window) = own_window(seen, page, view, id, dict) {
                own.insert(id);
                read_windows.push((window, None, 0));
            }
            continue;
        }
        if subtype != Some(b"Popup") {
            continue;
        }
        if !crate::annotation::displayed(document, dict, view.annotation(id)) {
            continue;
        }
        let retyped = retyped_note(seen, dict, view);
        let Some(mut popup) = read(seen, id, dict, retyped) else {
            continue;
        };
        // A script's `popupOpen` is a reader's act on the window, as a click is (ADR 1700), and
        // it stands where the file's `/Open` stood.
        if let Some(open) = view.popup_opened(id) {
            popup.open = open;
        }
        // The annotation whose text the window shows — Table 186's `/Parent`, or the window
        // itself for the parentless case this clause's NOTE 3 describes.
        let owner = seen.linked(dict, "Parent");
        let owner = parent_or_self(document, &owner, dict);
        let primary = primary_with_its_own_window(seen, owner);
        of_a_group.extend(primary.map(|primary| (id, primary)));
        let (host, depth) = thread_window(seen, owner);
        if is_reply(document, owner) {
            answers.insert(id, Answered::by(document, owner));
        }
        read_windows.push((popup, host, depth));
    }
    // `/Popup` is one of §12.5.6.2's group attributes, whose entries in a subordinate "shall be
    // ignored", so a group whose primary has a window of its own is shown in that one and not in a
    // second holding the same words (ADR 9804).
    read_windows.retain(|(popup, _, _)| {
        of_a_group
            .get(&popup.annotation)
            .is_none_or(|primary| !own.contains(primary))
    });

    let candidates: Vec<(Popup, Option<ObjectId>, usize, bool)> = read_windows
        .into_iter()
        .map(|(popup, host, depth)| (popup, host, depth, true))
        .chain(
            folded_only
                .into_iter()
                .map(|(popup, host, depth)| (popup, host, depth, false)),
        )
        .collect();
    let identities: Vec<Threaded<ObjectId>> = candidates
        .iter()
        .map(|(popup, host, depth, stands_alone)| Threaded {
            annotation: popup.annotation,
            host: *host,
            depth: *depth,
            stands_alone: *stands_alone,
        })
        .collect();
    let windows = candidates.into_iter().map(|(popup, _, _, _)| popup);
    folded(windows.collect(), thread(&identities), &mut answers, view)
}

/// What a reply answers, and the state it sets.
#[derive(Debug, Default)]
struct Answered {
    /// Table 172's `/IRT`.
    to: Option<ObjectId>,
    /// Table 175's `/State`, or its default for the `/StateModel` stated.
    state: Option<String>,
}

impl Answered {
    /// Read from the reply itself.
    fn by(document: &Document, reply: &Dictionary) -> Self {
        let is_a_note = document
            .get_key(reply, "Subtype")
            .as_name()
            .is_some_and(|subtype| subtype.as_bytes() == b"Text");
        Self {
            to: reply.get("IRT").and_then(pdf_syntax::Object::as_reference),
            state: is_a_note
                .then(|| {
                    text(document, reply, "State").or_else(|| {
                        // Table 175 gives `/State` a default under each of Table 174's models.
                        match text(document, reply, "StateModel")?.as_str() {
                            "Marked" => Some("Unmarked".to_owned()),
                            "Review" => Some("None".to_owned()),
                            _ => None,
                        }
                    })
                })
                .flatten(),
        }
    }
}

/// The windows `threads` shows of `candidates`, each with the replies folded into it.
fn folded(
    candidates: Vec<Popup>,
    threads: Threads,
    answers: &mut BTreeMap<ObjectId, Answered>,
    view: &crate::view::ViewState,
) -> Vec<Popup> {
    // Each candidate is placed once at most, so each is taken from its slot once.
    let mut slots: Vec<Option<Popup>> = candidates.into_iter().map(Some).collect();
    let mut out: Vec<Popup> = threads
        .windows
        .iter()
        .filter_map(|&at| slots.get_mut(at).and_then(Option::take))
        .collect();
    for (window, reply, depth) in threads.replies {
        let (Some(window), Some(popup)) = (
            out.get_mut(window),
            slots.get_mut(reply).and_then(Option::take),
        ) else {
            continue;
        };
        // Table 186's `/Open` of a folded reply opens the thread's window, by
        // `opens_with_the_page`'s reading: each entry states a condition under which a window is
        // open and none states one under which it is closed.
        // Each is the file's opinion of the first frame, so a person's or a script's write to the
        // thread's window since stands over both (ADR 1720).
        if view.popup_opened(window.annotation).is_none() {
            window.open = window.open || popup.open;
        }
        // not a repair: every reply was read into the map on the way here, and one that was not
        // answers nothing and sets no state.
        let answered = answers.remove(&popup.annotation).unwrap_or_default();
        window.replies.push(Comment {
            annotation: popup.annotation,
            parent: popup.parent,
            depth,
            title: popup.title,
            text: popup.text,
            modified: popup.modified,
            subject: popup.subject,
            created: popup.created,
            rich: popup.rich,
            answers: answered.to,
            state: answered.state,
        });
    }
    out
}

/// One window [`popups`] read, by its identities alone: the annotation it shows, the window of its
/// thread with how many replies up that was found ([`thread_window`]), and whether it may stand as
/// a window of its own (a reply that states no window may not, [`popupless_reply`]).
#[derive(Debug, Clone, Copy)]
struct Threaded<K> {
    annotation: K,
    host: Option<K>,
    depth: usize,
    stands_alone: bool,
}

/// What [`thread`] decided: the candidates shown as windows, in order, and each reply folded into
/// one of them — that window's place in `windows`, the reply's candidate, its depth — deepest last.
#[derive(Debug, Default, PartialEq, Eq)]
struct Threads {
    windows: Vec<usize>,
    replies: Vec<(usize, usize, usize)>,
}

/// Threads a page's windows (ISO 32000-2 §12.5.6.2, Table 172's `/RT` value `R`), deciding from
/// their identities alone.
///
/// > Interactive PDF processors shall not display replies to an annotation individually but
/// > together in the form of threaded comments.
///
/// **Generic in the key so that its work can be counted** (ADR 7477): every comparison the
/// threading makes is one of `K`'s, so a key that counts its comparisons counts the threading's
/// whole cost, and a scan of the page's windows per reply — P² for P replies, review 2496's B11 —
/// is a count no machine's speed moves. [`popups`] calls it with [`ObjectId`].
fn thread<K: Ord + Copy>(candidates: &[Threaded<K>]) -> Threads {
    // Sets and an index rather than a scan of the page's windows per reply: a page of P replies
    // would otherwise cost P² comparisons, and P is a length the file states (review 2496, B11).
    let shown: BTreeSet<K> = candidates
        .iter()
        .filter(|candidate| candidate.stands_alone)
        .map(|candidate| candidate.annotation)
        .collect();
    let mut threads = Threads::default();
    let mut position: BTreeMap<K, usize> = BTreeMap::new();
    let mut folded: Vec<(K, usize, usize)> = Vec::new();
    for (at, candidate) in candidates.iter().enumerate() {
        // A reply whose host is not one of this page's shown windows has nothing to be displayed
        // *together with*, so it keeps its own: the clause forbids showing replies separately
        // from what they reply to, not showing them at all. A window is never its own host
        // either, which is what a file whose `/IRT` chain loops back produces — every annotation
        // in a cycle is its own ancestor, and folding one into itself would lose it.
        let host = candidate.host.filter(|host| {
            candidate.depth > 0 && *host != candidate.annotation && shown.contains(host)
        });
        match host {
            Some(host) => folded.push((host, at, candidate.depth)),
            // A reply that states no window has none to keep: it is shown in its thread or not at
            // all, since displaying it individually is what the clause forbids.
            None if candidate.stands_alone => {
                // The first window for an annotation is the one a reply folds into.
                position
                    .entry(candidate.annotation)
                    .or_insert(threads.windows.len());
                threads.windows.push(at);
            }
            None => {}
        }
    }
    // Deepest last, `/Annots` order within a depth — which `sort_by_key` keeps, being stable.
    folded.sort_by_key(|&(_, _, depth)| depth);
    threads.replies = folded
        .into_iter()
        .filter_map(|(host, at, depth)| position.get(&host).map(|&window| (window, at, depth)))
        .collect();
    threads
}

/// A markup annotation that replies to another and states no `/Popup` of its own, read as the
/// comment it is in its thread's window, with that window and its depth (ADR 1727).
///
/// ISO 32000-2 §12.5.6.2, Table 172, the `/RT` value `R`:
///
/// > Interactive PDF processors shall not display replies to an annotation individually but
/// > together in the form of threaded comments.
///
/// The sentence is about every reply, whether or not it names a popup, and Table 172 makes
/// `/Popup` optional: so a reply without one is shown as a comment in the window of what it
/// replies to, as one with a popup already is. Its text is read as [`read`] reads a parentless
/// popup — the reply's own `/Contents`, `/T`, `/M`, `/Subj`, `/CreationDate` and `/RC` — with a
/// person's retyping in its place. Only a text annotation's `/Open` counts, for
/// [`opens_with_the_page`]'s reason. `None` for an annotation Table 171 makes no markup
/// annotation, one that states a popup, and one §12.5.3's flags do not display.
///
/// **One that sets a state is read though it is hidden** (ADR 11378). §12.5.6.3 has its `/State`
/// "update the state of the original annotation for the specified user", so what it says is said of
/// that one, and it is no mark of its own that a flag could take off the page: the writers that hide
/// these mean that nobody should meet an icon for each.
fn popupless_reply(
    seen: Seen<'_>,
    view: &crate::view::ViewState,
    id: ObjectId,
    reply: &Dictionary,
) -> Option<(Popup, Option<ObjectId>, usize)> {
    if reply.get("Popup").is_some()
        || !crate::submission::is_markup(seen.document, reply)
        || crate::annotation::is_watermark(seen.document, reply)
        || !(crate::annotation::displayed(seen.document, reply, view.annotation(id))
            || Answered::by(seen.document, reply).state.is_some())
    {
        return None;
    }
    let document = seen.document;
    let retyped = view.note_text(id);
    let mut comment = read(seen, id, reply, retyped)?;
    // not a repair: the viewer's own open state, where it holds one, stands before the file's
    // /Open; not a value the file states.
    comment.open = document
        .get_key(reply, "Subtype")
        .as_name()
        .is_some_and(|subtype| subtype.as_bytes() == b"Text")
        && view.popup_opened(id).unwrap_or(comment.open);
    show_own_words(&mut comment, retyped);
    let (host, depth) = thread_window(seen, reply);
    Some((comment, host, depth))
}

/// Whether an annotation of this subtype displays a popup window when it is opened, by its own
/// clause rather than by a `/Popup` it states.
///
/// The fourteen subtypes §12.5.6.2 names:
///
/// > Most other markup annotations have an associated popup window that may contain text. The
/// > annotation's Contents entry specifies the text that shall be displayed when the popup window
/// > is opened.
///
/// "These include text, line, square, circle, polygon, polyline, highlight, underline,
/// squigglyunderline, strikeout, rubber stamp, caret, ink, and file attachment annotations."
/// Table 172 makes `/Popup` optional, so a file that omits it has not withdrawn the window; an
/// annotation that states one is shown in that one, and the window placed for one stating none is
/// declined for it (ADRs 1723, 2814 and 9804).
///
/// One click on a file attachment opens its window and offers its file, as it does where the
/// annotation states a `/Popup`: §12.5.6.15's activation is about the file and takes nothing from
/// the window.
#[must_use]
pub fn opens_a_window(subtype: &[u8]) -> bool {
    matches!(
        subtype,
        b"Text"
            | b"Line"
            | b"Square"
            | b"Circle"
            | b"Polygon"
            | b"PolyLine"
            | b"Highlight"
            | b"Underline"
            | b"Squiggly"
            | b"StrikeOut"
            | b"Stamp"
            | b"Caret"
            | b"Ink"
            | b"FileAttachment"
    )
}

/// The window an annotation of a subtype [`opens_a_window`] names displays when it is open and
/// states no `/Popup`: ISO 32000-2 §12.5.6.4 for a text note, which makes the window the note's
/// own, and the same for the others (ADRs 1723, 2814).
///
/// > When closed, the annotation shall appear as an icon; when open, it shall display a popup
/// > window containing the text of the note in a font and size chosen by the interactive PDF
/// > processor.
///
/// **A file attachment that states no text has none**, which is a choice: a click on it is for the
/// file, and an empty window over the page would answer it with nothing to read (ADR 9804).
///
/// Table 175's `/Open` opens it with the page, and a person's click or a script's `popupOpen`
/// since, which the view state keys by the note itself because a click on the note names it. Its
/// text is read as [`read`] reads a popup with no parent — the note's own `/Contents`, `/T`, `/M`,
/// `/C` and `/RC` through §12.5.6.2's group rule — with a person's retyping in its place.
///
/// **A note stating `/IRT` has none of its own**: a reply is shown together with what it answers
/// (Table 172's `/RT`), and a group subordinate's window is its primary's.
///
/// **Where it goes is this program's choice**, since the clause states the window's text and not
/// its place: [`OWN_WINDOW`] points wide and tall, its top-left corner at the icon's top-right
/// one, moved to the icon's left where it would cross the crop box's right edge and up where it
/// would cross its bottom.
fn own_window(
    seen: Seen<'_>,
    page: &Page,
    view: &crate::view::ViewState,
    id: ObjectId,
    note: &Dictionary,
) -> Option<Popup> {
    if !has_its_own_window(seen, id, note) {
        return None;
    }
    let retyped = view.note_text(id);
    let mut window = read(seen, id, note, retyped)?;
    if let Some(open) = view.popup_opened(id) {
        window.open = open;
    }
    show_own_words(&mut window, retyped);
    window.rect = window_beside(window.rect, page.crop_box);
    Some(window)
}

/// Where [`own_window`] puts the window of an icon at `icon` on a page cropped to `crop_box`:
/// [`OWN_WINDOW`] wide and tall, its top-left corner at the icon's top-right one, moved to the
/// icon's left where it would cross the crop box's right edge and up where it would cross its
/// bottom. The same rule places the `/Popup` a person's note is given
/// (`crate::view::ViewState::add_note`), so the window a save writes is the one the page showed.
pub(crate) fn window_beside(icon: [f32; 4], crop_box: [f32; 4]) -> [f32; 4] {
    let [icon_left, _, icon_right, icon_top] = icon;
    let [page_left, page_bottom, page_right, _] = crop_box;
    let (width, height) = OWN_WINDOW;
    let left = if icon_right + width > page_right && icon_left - width >= page_left {
        icon_left - width
    } else {
        icon_right
    };
    let bottom = (icon_top - height).max(page_bottom);
    [left, bottom, left + width, bottom + height]
}

/// The size, in default user space units, of the window [`own_window`] places for a text note
/// that states no popup: three inches by two, a documented choice (ADR 1723).
const OWN_WINDOW: (f32, f32) = (216.0, 144.0);

/// How far a chain of Table 172 `/IRT` replies is followed before a file is read as cyclic.
///
/// The clause bounds a thread to one page — "\[b]oth annotations shall be on the same page of the
/// document" — and states no depth. ISO 32000-2's own PDF is the deepest population measured,
/// at four hops (`examples/annotation_group_census`); this is far above it and exists so that a
/// file writing a cycle terminates rather than to express a limit the standard has.
const MAX_THREAD: usize = 64;

/// The window §12.5.6.2 displays this annotation's text in, and how deep in the thread it sits.
///
/// ISO 32000-2 §12.5.6.2, Table 172, the `/RT` value `R`:
///
/// > Interactive PDF processors shall not display replies to an annotation individually but
/// > together in the form of threaded comments.
///
/// `R` is also `/RT`'s default, so an annotation with an `/IRT` and no `/RT` is a reply. This
/// climbs that chain and answers the window of the **highest** ancestor that states one, with the
/// number of hops to it: 0 for an annotation displayed in its own window, which is every
/// annotation in almost every file.
///
/// **The highest ancestor that states a window, rather than the head of the chain**, and the
/// count is why: of ISO 32000-2's own 1752 replies, every one names a `/Popup` of its own and
/// only 1401 have a chain head that names one. Hanging a thread on the head alone would drop the
/// text of the other 351 — and a reply whose ancestors state no window has nothing to be shown
/// *together with*, which is the case this rule leaves alone rather than the rule it breaks.
///
/// `/Popup` is one of the clause's group attributes, so each step reads it through
/// [`crate::markup::group_source`]: a `/RT /Group` subordinate's window is the primary's, and the
/// climb stops there because a group member is not a reply. Where the primary states no `/Popup`
/// and is given a window of its own, that is the subordinate's window too.
fn thread_window(seen: Seen<'_>, annotation: &Dictionary) -> (Option<ObjectId>, usize) {
    let document = seen.document;
    let window_of = |dict: &Dictionary| {
        seen.group_source(dict)
            .get("Popup")
            .and_then(pdf_syntax::Object::as_reference)
            .or_else(|| primary_with_its_own_window(seen, dict))
    };
    let mut node = annotation.clone();
    let mut window = window_of(&node);
    let mut found_at = 0;
    for hop in 1..=MAX_THREAD {
        if !is_reply(document, &node) {
            break;
        }
        let above_id = node.get("IRT").and_then(pdf_syntax::Object::as_reference);
        let Some(next) = seen.linked(&node, "IRT").as_dict().cloned() else {
            break;
        };
        node = next;
        if let Some(above) = window_of(&node) {
            window = Some(above);
            found_at = hop;
        } else if let Some(above) = above_id.filter(|&id| has_its_own_window(seen, id, &node)) {
            window = Some(above);
            found_at = hop;
        }
    }
    (window, found_at)
}

/// The primary of the group `annotation` is a subordinate of, where [`own_window`] gives that
/// primary a window; `None` for an annotation that is no subordinate.
fn primary_with_its_own_window(seen: Seen<'_>, annotation: &Dictionary) -> Option<ObjectId> {
    let primary = annotation
        .get("IRT")
        .and_then(pdf_syntax::Object::as_reference)?;
    if is_reply(seen.document, annotation) {
        return None;
    }
    seen.get(primary)
        .as_dict()
        .is_some_and(|dict| has_its_own_window(seen, primary, dict))
        .then_some(primary)
}

/// Whether the annotation `id`, whose dictionary is `annotation`, has the window [`own_window`]
/// reads: a subtype [`opens_a_window`] names, stating no `/IRT` and no `/Popup` (ADRs 1723, 2814),
/// shown on the page, with a rectangle to stand beside and, for a file attachment, words to show.
///
/// **The one answer for the window and for the replies threaded into it** (ADR 1727): a thread hung
/// on a window the page does not have is one no click opens (ADR 9866).
fn has_its_own_window(seen: Seen<'_>, id: ObjectId, annotation: &Dictionary) -> bool {
    let document = seen.document;
    let subtype = document.get_key(annotation, "Subtype");
    let Some(subtype) = subtype.as_name().map(pdf_syntax::Name::as_bytes) else {
        return false;
    };
    let states_a_popup = annotation
        .get("Popup")
        .and_then(pdf_syntax::Object::as_reference)
        .is_some();
    opens_a_window(subtype)
        && annotation.get("IRT").is_none()
        && !states_a_popup
        && seen.view.is_none_or(|view| {
            crate::annotation::displayed(document, annotation, view.annotation(id))
        })
        && rectangle(document, annotation).is_some()
        && (subtype != b"FileAttachment" || seen.has_words(id, annotation))
}

/// Whether this annotation is Table 172's *reply* rather than a group's subordinate.
///
/// The entry that says which is `/RT`, "meaningful only if IRT is present", whose two values are
/// `R` — "\[t]he annotation is considered a reply to the annotation specified by IRT" — and
/// `Group`, with "Default value: R ". So an `/IRT` with no `/RT` is a reply, which is what makes
/// the default load-bearing rather than cosmetic.
fn is_reply(document: &Document, annotation: &Dictionary) -> bool {
    annotation.get("IRT").is_some()
        && document
            .get_key(annotation, "RT")
            .as_name()
            .map(pdf_syntax::Name::as_bytes)
            != Some(b"Group")
}

/// Table 172's `/Popup`: the window this markup annotation opens, where it states one.
///
/// "An indirect reference to a popup annotation for entering or editing the text associated with
/// this annotation." An indirect reference, so an inline dictionary is not one — and the caller
/// wants the object anyway, because §12.5.1's activation names an annotation rather than a
/// dictionary.
///
/// **`/Popup` is one of §12.5.6.2's group attributes**, so a subordinate annotation's own is
/// ignored and the window a click on it exhibits is the group's — the primary's. That is the
/// clause's own sentence read literally: a group is "a set of annotations … grouped so that they
/// function as a single unit when a user interacts with them", and one window for the unit is what
/// that means for the one interaction §12.5.1 defines.
///
/// **A watermark has none**, whatever its dictionary says: §12.5.6.22's "Watermark annotations
/// shall have no popup window nor other interactive elements" is a sentence about the subtype,
/// and Table 171 makes it no markup annotation either, so a `/Popup` written on one names a
/// window this clause forbids. `None`, as for an annotation that states no entry (ADR 1057).
///
/// **And a reply's window is the thread's**, since §12.5.6.2's other `shall` was implemented:
/// "\[i]nteractive PDF processors shall not display replies to an annotation individually but
/// together in the form of threaded comments", so activating a reply exhibits the one window that
/// thread is shown in rather than a second window beside it. `thread_window` is that climb and
/// is what [`popups`] folds by, so the two answers cannot disagree.
#[must_use]
pub fn popup_of(document: &Document, annotation: &Dictionary) -> Option<ObjectId> {
    popup_through(Seen::file(document), annotation)
}

/// [`popup_of`] as a person's view holds the page: an annotation this session added is followed
/// through its links to the objects the same session added (ADR 7990), which `viewer-core` needs
/// where a click toggles the window of a note an import placed.
#[must_use]
pub fn popup_in_view(
    document: &Document,
    view: &crate::view::ViewState,
    annotation: ObjectId,
) -> Option<ObjectId> {
    let seen = Seen::of(document, view);
    popup_through(seen, seen.get(annotation).as_dict()?)
}

/// [`popup_of`]'s reading, through `seen`.
fn popup_through(seen: Seen<'_>, annotation: &Dictionary) -> Option<ObjectId> {
    if crate::annotation::is_watermark(seen.document, annotation) {
        return None;
    }
    thread_window(seen, annotation).0
}

/// Reads one popup dictionary, or `None` where its `/Rect` states no rectangle — or where its
/// parent is a watermark, which §12.5.6.22 says "shall have no popup window"; see [`popup_of`].
///
/// A window with no rectangle has nowhere to be, and Table 166 makes `/Rect` required — so that
/// is the one refusal here that is the file's.
/// Table 186's `/Parent`, resolved, or the window itself where it states none — the parentless
/// case §12.5.6.14's NOTE 3 describes. A `/Parent` that is no dictionary names no annotation: it
/// is read as absent, and logged as `ANNOTATION_ENTRY_UNUSABLE`.
fn parent_or_self<'a>(
    document: &Document,
    parent: &'a pdf_syntax::Object,
    dict: &'a Dictionary,
) -> &'a Dictionary {
    if let Some(parent) = parent.as_dict() {
        return parent;
    }
    if !parent.is_null() {
        crate::annotation::annotation_entry_unusable(document);
    }
    dict
}

/// Reads the window `dict` states, with `retyped` where the file's `/Contents` stands if a person or a
/// script retyped the note it shows: its `/RC` is shown only where the characters still agree (ADR
/// 1721).
fn read(seen: Seen<'_>, id: ObjectId, dict: &Dictionary, retyped: Option<&str>) -> Option<Popup> {
    let document = seen.document;
    let parent = dict
        .get("Parent")
        .and_then(pdf_syntax::Object::as_reference);
    let resolved = seen.linked(dict, "Parent");
    if resolved
        .as_dict()
        .is_some_and(|parent| crate::annotation::is_watermark(document, parent))
    {
        return None;
    }
    let source = parent_or_self(document, &resolved, dict);
    // **Two clauses compose here.** Table 186 makes the parent's `Contents`, `M`, `C` and `T`
    // override the popup's; §12.5.6.2 makes all four *group attributes*, so where the parent is a
    // subordinate in a group "the corresponding entries in the subordinate annotations shall be
    // ignored" and the primary's are what this window shows. 213 of ISO 32000-2's own popups hang
    // off a subordinate, and the erratum text a reader is looking for is in the primary.
    let source = seen.group_source(source);
    let rect = rectangle(document, dict)?;
    if !seen.takes_words(|| shown_words(document, &source, retyped)) {
        return Some(Popup {
            annotation: id,
            parent,
            rect,
            open: opened_with_the_page(seen, dict, resolved.as_dict()),
            title: None,
            rich: None,
            text: None,
            modified: None,
            colour: colour(document, &source),
            subject: None,
            created: None,
            replies: Vec::new(),
        });
    }
    let contents = retyped
        .map(str::to_owned)
        .or_else(|| text(document, &source, "Contents"));
    Some(Popup {
        annotation: id,
        parent,
        rect,
        open: opened_with_the_page(seen, dict, resolved.as_dict()),
        title: text(document, &source, "T").or_else(|| {
            // not a repair: an annotation the reader made has its `/T` written by the save, and
            // until then the window names who the save will.
            seen.reader_of(parent.unwrap_or(id)).map(str::to_owned)
        }),
        // Table 166's `/Contents` first, and Table 172's `/RC` only where there is none: NOTE 1
        // makes the two "textually equivalent" where both are present, and the plain string is
        // the one this crate can hand over without reading a specification it does not have.
        rich: rich::note(document, &source, contents.as_deref()),
        text: contents.or_else(|| rich_text(document, &source)),
        modified: text(document, &source, "M"),
        colour: colour(document, &source),
        // Both are §12.5.6.2 group attributes and both are read from `source` for that reason —
        // the sentence lists "Contents (or RC and DS ), M , C , T , Popup , CreationDate , Subj ,
        // and Open", so a subordinate's own are ignored exactly as its `/T` already is.
        subject: text(document, &source, "Subj"),
        created: text(document, &source, "CreationDate"),
        replies: Vec::new(),
    })
}

/// Puts `retyped` into the window its own annotation opens where the page's allowance was spent before
/// it: a note has one such window, so these words are carried once however many windows the file states.
fn show_own_words(window: &mut Popup, retyped: Option<&str>) {
    if window.text.is_none() {
        window.text = retyped.map(str::to_owned);
    }
}

/// How many bytes the entries a window shows of `source` are, before any is read as text, with
/// `retyped` counted for the `/Contents` it stands for.
///
/// A `/RC` that is a stream counts what it decodes to, since that is what every window over it
/// reads again.
fn shown_words(document: &Document, source: &Dictionary, retyped: Option<&str>) -> usize {
    ["Contents", "RC", "T", "Subj", "M", "CreationDate"]
        .into_iter()
        .map(|key| match document.get_key(source, key) {
            _ if key == "Contents" && retyped.is_some() => retyped.map_or(0, str::len),
            pdf_syntax::Object::String(bytes) => bytes.len(),
            pdf_syntax::Object::Stream(stream) if key == "RC" => document
                .decoded_within(&stream, MAX_RICH_TEXT)
                .map_or(stream.data.len(), |decoded| decoded.data.len()),
            _ => 0,
        })
        .fold(0, usize::saturating_add)
}

/// What a person or a script retyped the text note to whose `/Contents` this window shows, where one
/// did (`ViewState::set_note_text`).
///
/// Table 186's `/Parent` names the note, or — for §12.5.6.2's subordinate, whose `Contents` is a
/// group attribute — its `/IRT` names the primary whose text the window shows instead.
fn retyped_note<'a>(
    seen: Seen<'_>,
    popup: &Dictionary,
    view: &'a crate::view::ViewState,
) -> Option<&'a str> {
    let parent = popup
        .get("Parent")
        .and_then(pdf_syntax::Object::as_reference)?;
    let resolved = seen.get(parent);
    let owner = resolved.as_dict()?;
    let note = match seen.group_source(owner) {
        std::borrow::Cow::Borrowed(_) => parent,
        std::borrow::Cow::Owned(_) => owner
            .get("IRT")
            .and_then(pdf_syntax::Object::as_reference)?,
    };
    view.note_text(note)
}

/// Whether the file asks for this window to be open when the page appears.
///
/// **Two entries can each say so, and neither says the opposite.** Table 186 gives the popup its
/// own `/Open`, "whether the popup annotation shall initially be displayed open"; Table 175 gives
/// a *text* annotation an `/Open`, "whether the annotation shall initially be displayed open", and
/// §12.5.6.4 says what an open text annotation is: "when open, it shall display a popup window
/// containing the text of the note". Each entry defaults to `false`, so each states a condition
/// under which the window is open and neither states one under which it is closed — which makes
/// this a disjunction rather than a precedence, and means there is no conflict for Table 186's
/// four-entry override list to have settled.
///
/// **Table 175's half is read because this program draws a popup window** (ADR 0191): a file
/// saying its sticky note starts open would otherwise show no window and say nothing about it.
/// ADR 0294.
///
/// **Only a text annotation's `/Open` counts**, because Table 175 is the only table outside
/// Table 186 that gives an annotation the entry at all. §12.5.6.7, §12.5.6.8, §12.5.6.9,
/// §12.5.6.10 and §12.5.6.13 each say their annotation displays a popup window "when opened" and
/// none of them states an entry that opens it, so an `/Open` on one of those subtypes is a key the
/// standard does not define — of which the corpus has none, counted by
/// `examples/open_annotation_census`.
/// **The parent's half is a group attribute and the subtype is not**, which is why the two are
/// read from different dictionaries: §12.5.6.2 puts `Open` on its list and says nothing about
/// `Subtype`, so a subordinate text annotation is still a text annotation and the entry that opens
/// its group's window is the primary's.
pub(crate) fn opens_with_the_page(
    document: &Document,
    popup: &Dictionary,
    parent: Option<&Dictionary>,
) -> bool {
    opened_with_the_page(Seen::file(document), popup, parent)
}

/// [`opens_with_the_page`]'s reading, through `seen`.
fn opened_with_the_page(seen: Seen<'_>, popup: &Dictionary, parent: Option<&Dictionary>) -> bool {
    let document = seen.document;
    if is_open(document, popup) {
        return true;
    }
    parent.is_some_and(|parent| {
        document
            .get_key(parent, "Subtype")
            .as_name()
            .is_some_and(|subtype| subtype.as_bytes() == b"Text")
            && is_open(document, &seen.group_source(parent))
    })
}

/// The text note a person retypes this window's text into, where the window shows one's own:
/// §12.5.6.14's popup "shall be used for editing the parent's text", and §12.5.6.4's note is the
/// one subtype whose text this program takes a retyping of (`ViewState::set_note_text`, ADRs 1721,
/// 1726).
///
/// Table 186's `/Parent`, or the note itself for the window `own_window` gives one with no popup
/// — and for §12.5.6.2's subordinate, whose `Contents` is a group attribute, the primary its
/// `/IRT` names, since that is whose text the window shows. `None` for any other markup
/// annotation's window, whose text this program does not retype.
#[must_use]
pub fn retyped_by(
    document: &Document,
    view: &crate::view::ViewState,
    window: &Popup,
) -> Option<ObjectId> {
    let seen = Seen::of(document, view);
    // not a repair: a popup with no /Parent stands for itself (Table 186's NOTE 3), not a default
    // value.
    let owner = window.parent.unwrap_or(window.annotation);
    let resolved = seen.get(owner);
    let dict = resolved.as_dict()?;
    let note = match seen.group_source(dict) {
        std::borrow::Cow::Borrowed(_) => owner,
        std::borrow::Cow::Owned(_) => dict.get("IRT").and_then(pdf_syntax::Object::as_reference)?,
    };
    retypable(document, view, note).then_some(note)
}

/// Whether a person may retype this annotation's text as a note's (`ViewState::set_note_text`):
/// §12.5.6.4's text annotation, and no subordinate of §12.5.6.2's group, whose `Contents` is one
/// of the attributes whose "corresponding entries in the subordinate annotations shall be
/// ignored" (ADR 1721).
#[must_use]
pub fn retypable(document: &Document, view: &crate::view::ViewState, annotation: ObjectId) -> bool {
    let seen = Seen::of(document, view);
    let resolved = seen.get(annotation);
    resolved.as_dict().is_some_and(|dict| {
        document
            .get_key(dict, "Subtype")
            .as_name()
            .is_some_and(|subtype| subtype.as_bytes() == b"Text")
            && matches!(seen.group_source(dict), std::borrow::Cow::Borrowed(_))
    })
}

/// What a text note says, whichever page it is on: what a person or a script retyped it to, and else
/// the text its window would show. `None` where `note` names nothing with a text.
#[must_use]
pub fn note_says(
    document: &Document,
    view: &crate::view::ViewState,
    note: ObjectId,
) -> Option<String> {
    if let Some(retyped) = view.note_text(note) {
        return Some(retyped.to_owned());
    }
    let resolved = Seen::of(document, view).get(note);
    let note = resolved.as_dict()?;
    text(document, note, "Contents").or_else(|| rich_text(document, note))
}

/// The objects a window is read through: the annotations this viewing session added, then the
/// file's (ADR 7990, review 2379-N04).
///
/// An annotation an import placed links to its popup, its parent and the annotation it replies to
/// by references to objects the session allocated and §7.5.6's update has not written yet, so the
/// document alone resolves each of them to nothing — and a window read that way never opens. A
/// person's view of the document after an edit is the document plus the log beside it
/// (`pdf_syntax::Document` stays immutable), so the links are followed through both. Only the
/// three links are: every other entry of an added annotation is direct, which is how an import
/// carries it.
#[derive(Clone, Copy)]
struct Seen<'a> {
    document: &'a Document,
    /// What a person sees of it, where the caller holds a view; without one every annotation is
    /// taken as shown, with the text the file states.
    view: Option<&'a crate::view::ViewState>,
    added: &'a [crate::view::Added],
    /// Which annotations [`Self::has_words`] has read, and what it found; `None` where the caller
    /// asks about one annotation and not a page of them.
    worded: Option<&'a RefCell<BTreeMap<ObjectId, bool>>>,
    /// How many bytes of [`MAX_WINDOW_WORDS`] the page's windows have left; `None` where the caller
    /// asks about one annotation and not a page of them.
    words_left: Option<&'a Cell<usize>>,
}

impl<'a> Seen<'a> {
    /// The name the save writes as the `/T` of an annotation the reader made this session
    /// (`ViewState::set_annotation_author`): nothing for the file's own, for one an import brought,
    /// and where the reader gave no name.
    fn reader_of(self, annotation: ObjectId) -> Option<&'a str> {
        self.added
            .iter()
            .find(|added| added.id == annotation && !added.imported)
            .and(self.view?.annotation_author())
    }

    /// The file alone, for a caller that holds no view.
    fn file(document: &'a Document) -> Self {
        Self {
            document,
            view: None,
            added: &[],
            worded: None,
            words_left: None,
        }
    }

    /// The file and what `view` added to it.
    fn of(document: &'a Document, view: &'a crate::view::ViewState) -> Self {
        Self {
            document,
            view: Some(view),
            added: view.additions(),
            worded: None,
            words_left: None,
        }
    }

    /// Whether the annotation `id`, whose dictionary is `annotation`, has text a window would show:
    /// a person's or a script's, its `/Contents` or its `/RC`.
    ///
    /// Told by decoding the text, whose length the file states, and asked by every reply to the
    /// annotation and every annotation grouped with it, whose number the file states too; so a
    /// page's windows remember the answer and read each text for it once (ADR 9928).
    fn has_words(self, id: ObjectId, annotation: &Dictionary) -> bool {
        if let Some(known) = self
            .worded
            .and_then(|worded| worded.borrow().get(&id).copied())
        {
            return known;
        }
        #[cfg(test)]
        tests::words_looked_for();
        let has = self.view.and_then(|view| view.note_text(id)).is_some()
            || text(self.document, annotation, "Contents").is_some()
            || rich_text(self.document, annotation).is_some();
        if let Some(worded) = self.worded {
            worded.borrow_mut().insert(id, has);
        }
        has
    }

    /// Whether another window's words may be read, `bytes` of them, which is what it spends.
    ///
    /// The window that crosses the bound keeps its words, so one long text is never the one that
    /// goes; the windows after it stand without theirs, which the document is told of.
    fn takes_words(self, bytes: impl FnOnce() -> usize) -> bool {
        let Some(left) = self.words_left else {
            return true;
        };
        if left.get() == 0 {
            self.document.record_cut(crate::repair::cut(
                &crate::repair::WINDOW_WORDS,
                pdf_syntax::Site::WholeFile,
                MAX_WINDOW_WORDS.saturating_add(1),
                MAX_WINDOW_WORDS,
            ));
            return false;
        }
        left.set(left.get().saturating_sub(bytes()));
        true
    }

    /// The object under `id`: an addition's dictionary, or the file's object.
    fn get(self, id: ObjectId) -> pdf_syntax::Object {
        self.added.iter().find(|added| added.id == id).map_or_else(
            || self.document.value_of(id),
            |added| pdf_syntax::Object::Dictionary(added.dict.clone()),
        )
    }

    /// `dict`'s entry under `key`, a reference followed through [`Self::get`].
    fn linked(self, dict: &Dictionary, key: &str) -> pdf_syntax::Object {
        match dict.get(key) {
            Some(pdf_syntax::Object::Reference(id)) => self.get(*id),
            _ => self.document.get_key(dict, key),
        }
    }

    /// [`crate::markup::group_source`], with the group's primary reached through [`Self::get`].
    fn group_source(self, annotation: &Dictionary) -> std::borrow::Cow<'_, Dictionary> {
        match annotation.get("IRT") {
            Some(pdf_syntax::Object::Reference(id))
                if self.added.iter().any(|added| added.id == *id) =>
            {
                let rt = self.document.get_key(annotation, "RT");
                match self.get(*id) {
                    pdf_syntax::Object::Dictionary(primary)
                        if rt.as_name().map(pdf_syntax::Name::as_bytes) == Some(b"Group") =>
                    {
                        std::borrow::Cow::Owned(primary)
                    }
                    _ => std::borrow::Cow::Borrowed(annotation),
                }
            }
            _ => crate::markup::group_source(self.document, annotation),
        }
    }
}

/// A note's text as this program writes it into Table 166's `/Contents`: every paragraph break a
/// carriage return.
///
/// ISO 32000-2 §12.5.6.2 names the separator, and Issue #90 (published on pdf-issues.pdfa.org)
/// inserts `providing the Contents key, if`, so the sentence reads *When providing the Contents
/// key, if separating text into paragraphs, a CARRIAGE RETURN (0Dh) shall be used and not, for
/// example, a LINE FEED character (0Ah).* The sentence is addressed to whoever provides the key, and a retyped note's `/Contents` is
/// provided by this program. A line feed is a paragraph break to every window that reads one
/// (`viewer_host::popup::paragraphs`), so it becomes a carriage return here; a carriage return
/// followed by a line feed is one break there (ADR 1798) and becomes one carriage return, so a
/// note's paragraphs are the same paragraphs before and after it is written (ADR 5533).
#[must_use]
pub fn as_written(text: &str) -> String {
    let mut written = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\r' => {
                written.push('\r');
                characters.next_if_eq(&'\n');
            }
            '\n' => written.push('\r'),
            _ => written.push(character),
        }
    }
    written
}

/// Where byte `byte` of `text` stands in [`as_written`]'s text: a caret kept across the writing.
///
/// A place between a carriage return and the line feed after it stands before the pair, as a
/// caret in every window does (ADR 1798); a place inside a character stands before it.
#[must_use]
pub fn as_written_offset(text: &str, byte: usize) -> usize {
    let mut at = byte.min(text.len());
    while !text.is_char_boundary(at) {
        at = at.saturating_sub(1);
    }
    let (head, tail) = text.split_at(at);
    let head = match head.strip_suffix('\r') {
        Some(before_the_pair) if tail.starts_with('\n') => before_the_pair,
        _ => head,
    };
    as_written(head).len()
}

/// Whether a dictionary states `/Open true`, which both tables spell the same way.
fn is_open(document: &Document, dict: &Dictionary) -> bool {
    document.get_key(dict, "Open") == pdf_syntax::Object::Boolean(true)
}

/// Table 172's `/RC`, as the characters it carries — §12.5.6.2:
///
/// > A rich text string (see Adobe XML Architecture, XML Forms Architecture (XFA) Specification,
/// > version 3.3 ) that shall be displayed in the popup window when the annotation is opened.
///
/// A `shall` about the popup window, and this program has one (ADR 0191), so the requirement is
/// this program's to meet.
///
/// # What is read, and what is deliberately not
///
/// **The characters; the formatting goes beside them.** The format is XFA 3.3's rich text, which
/// `crate::rich_text` reads; a popup window is a host's to draw (§12.5.6.14), so this is the
/// element content — the text a window shows where nothing else is drawn — and [`Popup::rich`]
/// carries the same string's runs for the host to set (ADR 1642). The clause's own NOTE 1 says the
/// characters are the text, by making `/RC` and `/Contents` "textually equivalent" where a file
/// states both.
///
/// **A paragraph is a break.** §12.5.6.2 states the rule for the plain form, the `/Contents` key
/// (Issue #90 makes the sentence's condition explicit): a carriage return separates paragraphs.
/// The rich form spells a paragraph as an element, so a closing `</p>` and a `<br/>` become the
/// newline the plain form would have carried. Nothing else in the markup changes the text.
///
/// **18 corpus annotations state `/RC` and no `/Contents`** (`examples/markup_text_census`,
/// counted over every page of all 974 documents), which is 18 popups this program opened with
/// nothing in them. 71 state `/RC` at all and 197 state `/Contents`.
///
/// Returns `None` where the entry is absent, is neither a string nor a stream, does not parse as
/// XML, exceeds [`MAX_RICH_TEXT`], or carries no characters at all — a window with nothing to
/// show is the same answer as no entry, and a malformed one may not become a refusal of the
/// window itself.
///
/// # Two tables spell `/RC`, and this reads both
///
/// Table 177 states the entry a second time, on a free text annotation, and its sentence is a
/// different `shall` — §12.5.6.6:
///
/// > A rich text string (see Adobe XML Architecture, XML Forms Architecture (XFA) Specification,
/// > version 3.3 ) that shall be used to generate the appearance of the annotation.
///
/// The same NOTE says why the two cannot be one function's two callers by accident: "\[a]s
/// freetext annotations do not have an open state this cannot apply to the popup window as
/// described for the RC key in "Table 172 - Additional entries in an annotation dictionary
/// specific to markup annotations"." So the *characters* are extracted identically and the
/// destination differs — a window here, the page in [`crate::appearance`] — which is why this is
/// `pub(crate)` rather than inlined (ADR 0224).
pub(crate) fn rich_text(document: &Document, dict: &Dictionary) -> Option<String> {
    let value = document.get_key(dict, "RC");
    let bytes: std::sync::Arc<[u8]> = match value {
        pdf_syntax::Object::String(bytes) => bytes,
        // Table 172 gives `/RC` as "text string or text stream", and §7.9.3's text stream is a
        // stream whose decoded bytes are a text string — so the same decoding follows either. A
        // stream past the bound below is decoded no further than the bound.
        pdf_syntax::Object::Stream(stream) => {
            let decoded = document.decoded_within(&stream, MAX_RICH_TEXT);
            // not a repair: a stream that does not decode states no text, and none stands in.
            decoded.ok()?.data
        }
        _ => return None,
    };
    if bytes.len() > MAX_RICH_TEXT {
        return None;
    }
    // A malformed packet keeps what was read: this is a window's text, and half a comment is
    // better than none of it. The alternative — refusing — would take a popup away over a
    // producer's stray ampersand.
    let read = rich_text_characters(&pdf_syntax::text_string(&bytes));
    if !read.parsed_whole || read.kept_reference {
        // The annotation is handed over as its dictionary and not its object, so the repair is
        // placed at the file (ADR 3795).
        document.record_repair(
            &crate::repair::RICH_TEXT_MALFORMED,
            pdf_syntax::Site::WholeFile,
        );
    }
    let trimmed = read.text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// The character data of a rich text string, and what the walk over its markup found.
///
/// The two callers want the same characters and disagree about a malformed packet, so the walk
/// answers both questions and each decides for itself: [`rich_text`] keeps what it read, because
/// half a comment is better than none, and `crate::appearance::rich_text_value` takes a
/// field's value as markup only where the markup is whole, because a value that is not a rich
/// text string is a value to draw as it stands (ADR 1197).
pub(crate) struct RichTextCharacters {
    /// The element content, with a newline where a paragraph or a line break closed.
    pub(crate) text: String,
    /// Whether every token of the markup parsed.
    pub(crate) parsed_whole: bool,
    /// How many elements the markup opened.
    pub(crate) elements: usize,
    /// Whether a reference no entity defines was kept as the characters it is written in
    /// (`crate::xmp::unescape_noting`).
    pub(crate) kept_reference: bool,
}

/// Walks a rich text string's markup and takes its character data.
///
/// See [`rich_text`] for what is read and what is deliberately not; this is that walk, shared so
/// that an annotation's `/RC` and a field's rich text value cannot come apart.
pub(crate) fn rich_text_characters(markup: &str) -> RichTextCharacters {
    let mut read = RichTextCharacters {
        text: String::with_capacity(markup.len()),
        parsed_whole: true,
        elements: 0,
        kept_reference: false,
    };
    let mut breaks = 0_usize;
    // The element whose start tag is being read: the tag's end names it only where it is an end tag
    // of its own, and XML 1.0 section 3.1 makes `<br/>` and `<br></br>` one element.
    let mut started = "";
    for token in xmlparser::Tokenizer::from(markup) {
        let Ok(token) = token else {
            read.parsed_whole = false;
            break;
        };
        match token {
            xmlparser::Token::Text { text } => {
                read.kept_reference |= crate::xmp::unescape_noting(text.as_str(), &mut read.text);
            }
            // XML 1.0 section 2.7: inside a CDATA section only its end is markup.
            xmlparser::Token::Cdata { text, .. } => read.text.push_str(text.as_str()),
            xmlparser::Token::ElementStart { local, .. } => {
                read.elements = read.elements.saturating_add(1);
                started = local.as_str();
            }
            xmlparser::Token::ElementEnd { end, .. } => {
                let name = match end {
                    xmlparser::ElementEnd::Close(_, local) => local.as_str(),
                    xmlparser::ElementEnd::Empty => started,
                    xmlparser::ElementEnd::Open => continue,
                };
                if name.eq_ignore_ascii_case("p") || name.eq_ignore_ascii_case("br") {
                    breaks = breaks.saturating_add(1);
                    if breaks <= MAX_RICH_TEXT_BREAKS {
                        read.text.push('\n');
                    }
                }
            }
            _ => {}
        }
    }
    read
}

/// The most `/RC` markup this module will parse, in bytes.
///
/// A window's text, not a document: `xmp.rs`'s own packet budget is 8 MiB and this is two orders
/// below it because a popup a person reads is a paragraph or two. A larger one is left unread
/// rather than truncated, so what a window shows is always the whole of something.
pub(crate) const MAX_RICH_TEXT: usize = 64 << 10;

/// How many paragraph breaks the text above may carry.
///
/// Bounds the one place [`rich_text`] appends without consuming input: an element with no text is
/// still a `</p>`, so a file of nothing but empty paragraphs would otherwise grow the string
/// without bound in the tokenizer's own terms. The text itself is bounded by [`MAX_RICH_TEXT`].
const MAX_RICH_TEXT_BREAKS: usize = 4096;

/// A text string entry, §7.9.2.2's three encodings decoded.
fn text(document: &Document, dict: &Dictionary, key: &str) -> Option<String> {
    let value = document.get_key(dict, key);
    let bytes = value.as_string()?;
    let decoded = document.text_string(bytes, pdf_syntax::Site::WholeFile);
    (!decoded.is_empty()).then_some(decoded)
}

/// Table 166's `/Rect`, normalised: "shall be two opposite corners", in either order.
fn rectangle(document: &Document, dict: &Dictionary) -> Option<[f32; 4]> {
    let value = document.get_key(dict, "Rect");
    let array = value.as_array()?;
    let mut corners = [0.0_f32; 4];
    if array.len() < 4 {
        return None;
    }
    for (slot, entry) in corners.iter_mut().zip(array) {
        let number = document.resolve(entry).as_number()?;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "page geometry is f32 throughout this tree; see pdf_render::Point"
        )]
        {
            *slot = number as f32;
        }
        if !slot.is_finite() {
            return None;
        }
    }
    Some([
        corners[0].min(corners[2]),
        corners[1].min(corners[3]),
        corners[0].max(corners[2]),
        corners[1].max(corners[3]),
    ])
}

/// Table 166's `/C`, in the space its own length names. ISO 32000-2 §12.5.2:
///
/// > The number of array elements determines the colour space in which the colour shall be
/// > defined: 0 No colour; transparent 1 `DeviceGray` 3 `DeviceRGB` 4 `DeviceCMYK`
///
/// The same sentence `crate::appearance` reads for an icon's background and a link's border, and
/// the same conversion — `crate::colour::ColourSpace`, so a popup's title bar and a link's border
/// do not disagree about what `/C [0 0 0 1]` looks like.
fn colour(document: &Document, dict: &Dictionary) -> Option<pdf_render::Color> {
    let value = document.get_key(dict, "C");
    let array = value.as_array()?;
    let mut components = Vec::with_capacity(array.len());
    for entry in array {
        let number = document.resolve(entry).as_number()?;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a colour component is a small number and is clamped here"
        )]
        {
            // Table 166 makes `/C` "[a]n array of numbers in the range 0.0 to 1.0": one outside
            // it is read as the nearer end, and logged as `ANNOTATION_ENTRY_UNUSABLE`.
            if !(0.0..=1.0).contains(&number) {
                crate::annotation::annotation_entry_unusable(document);
            }
            components.push((number as f32).clamp(0.0, 1.0));
        }
    }
    let space = match components.len() {
        1 => crate::colour::ColourSpace::Gray,
        3 => crate::colour::ColourSpace::Rgb,
        4 => crate::colour::ColourSpace::Cmyk,
        // "0 No colour; transparent", and a length the table does not name is not a colour it
        // describes — the same refusal `crate::appearance::colour` makes, without a report,
        // because nothing here is being drawn *wrong*: the window keeps the interface's colour.
        _ => return None,
    };
    Some(space.to_rgb(&components))
}

#[cfg(test)]
mod tests {
    use pdf_syntax::Document;

    use std::cell::Cell;
    use std::cmp::Ordering;
    use std::fmt::Write as _;

    use super::{MAX_WINDOW_WORDS, Threaded, Threads, popup_of, popups, thread};

    thread_local! {
        /// How many comparisons of [`Counted`] keys this thread has made.
        static COMPARED: Cell<u64> = const { Cell::new(0) };
    }

    /// A window's identity that counts every comparison made of it.
    #[derive(Debug, Clone, Copy)]
    struct Counted(u32);

    impl PartialEq for Counted {
        fn eq(&self, other: &Self) -> bool {
            self.cmp(other) == Ordering::Equal
        }
    }

    impl Eq for Counted {}

    impl PartialOrd for Counted {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            Some(self.cmp(other))
        }
    }

    impl Ord for Counted {
        fn cmp(&self, other: &Self) -> Ordering {
            COMPARED.set(COMPARED.get().saturating_add(1));
            self.0.cmp(&other.0)
        }
    }

    /// Review 2496's B11, by identities: `replies` windows, each a reply to the last note, whose
    /// window is listed last; what threading them cost in comparisons, and what it decided.
    fn threading_cost(replies: u32) -> (u64, Threads) {
        let host = Counted(replies);
        let candidates: Vec<Threaded<Counted>> = (0..replies)
            .map(|window| Threaded {
                annotation: Counted(window),
                host: Some(host),
                depth: 1,
                stands_alone: true,
            })
            .chain(std::iter::once(Threaded {
                annotation: host,
                host: Some(host),
                depth: 0,
                stands_alone: true,
            }))
            .collect();
        let before = COMPARED.get();
        let threads = thread(&candidates);
        (COMPARED.get().saturating_sub(before), threads)
    }

    /// Review 2496's B11: a page of replies to one note threads in comparisons linear in the page,
    /// up to the index's logarithm (ADR 7477). Every window used to look for its thread's window in
    /// a list of every window, and found it at the end: P² comparisons for P replies, on every
    /// frame. Four times the replies cost 4.24 times the comparisons through a set and an index
    /// (425 000 and 1 800 000), and sixteen times through a scan (planted: 156 312 500 and
    /// 2 500 250 000); eight is the geometric middle. The count is the code's, so no load moves it.
    #[test]
    fn a_page_of_replies_to_one_note_threads_in_comparisons_linear_in_the_page() {
        const FEW: u32 = 12_500;
        const MANY: u32 = 4 * FEW;
        let (few, _) = threading_cost(FEW);
        let (many, threads) = threading_cost(MANY);
        assert_eq!(
            threads.windows,
            vec![MANY as usize],
            "the note's window alone stands"
        );
        assert_eq!(
            threads.replies.len(),
            MANY as usize,
            "every reply is in its thread"
        );
        assert!(
            many < few.saturating_mul(8),
            "{MANY} replies cost {many} comparisons against {FEW} replies' {few}: P² rather than \
             linear"
        );
    }

    thread_local! {
        /// How often this thread has read an annotation's text to learn whether it states any.
        static LOOKED_FOR: Cell<usize> = const { Cell::new(0) };
    }

    /// Counts one such reading.
    pub(super) fn words_looked_for() {
        LOOKED_FOR.set(LOOKED_FOR.get().saturating_add(1));
    }

    /// Every reply to a file attachment, and every annotation grouped with one, asks whether it has
    /// a window, which for this subtype is whether it states any text. The text is read for that
    /// once, however many ask: read for each, R replies to an attachment of B bytes cost R times B
    /// (ADR 9928).
    #[test]
    fn an_attachments_words_are_looked_for_once_however_many_reply() {
        const ASKING: u32 = 60;
        for text in ["/Contents (words)", "/RC (<p>words</p>)"] {
            let mut listed = String::from("10 0 R");
            let mut objects = format!(
                "10 0 obj << /Type /Annot /Subtype /FileAttachment /Rect [10 10 30 30] {text} >> \
                 endobj\n"
            );
            for number in 11..11 + ASKING {
                let _ = write!(listed, " {number} 0 R");
                let related = if number % 2 == 0 { "R" } else { "Group" };
                let _ = writeln!(
                    objects,
                    "{number} 0 obj << /Type /Annot /Subtype /Text /Rect [10 10 30 30] /IRT 10 0 R \
                     /RT /{related} /Contents (a reply) >> endobj"
                );
            }
            let document = document(&listed, &objects);
            let view = crate::view::ViewState::of(&document);
            LOOKED_FOR.set(0);
            let windows = popups(&document, &page(&document), &view);
            assert_eq!(LOOKED_FOR.get(), 1, "{text}");
            let [window] = windows.as_slice() else {
                unreachable!("the attachment's window, with its thread in it: {windows:?}");
            };
            assert_eq!(window.text.as_deref(), Some("words"));
            assert_eq!(window.replies.len(), 30, "{text}");
        }
    }

    /// A page of windows over one annotation's text carries it up to the bound and says so past it;
    /// every window still stands. The file states the text once, so its size bounds nothing.
    #[test]
    fn a_page_of_windows_over_one_text_carries_a_bounded_number_of_its_bytes() {
        const LONG: usize = 1 << 20;
        let most = MAX_WINDOW_WORDS / LONG;
        for windows_stated in [most, most + 8] {
            let mut listed = String::from("10 0 R");
            let mut objects = format!(
                "10 0 obj << /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Popup 11 0 R \
                 /Contents ({}) >> endobj\n",
                "w".repeat(LONG)
            );
            for number in 11..11 + windows_stated {
                let _ = write!(listed, " {number} 0 R");
                let _ = writeln!(
                    objects,
                    "{number} 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] \
                     /Parent 10 0 R /Open true >> endobj"
                );
            }
            let document = document(&listed, &objects);
            let view = crate::view::ViewState::of(&document);
            let windows = popups(&document, &page(&document), &view);
            assert_eq!(windows.len(), windows_stated);
            let worded = windows.iter().filter(|window| window.text.is_some());
            assert_eq!(worded.count(), most);
            assert_eq!(
                document
                    .cuts()
                    .iter()
                    .any(|cut| cut.bound.name == crate::repair::WINDOW_WORDS.name),
                windows_stated > most
            );
        }
    }

    /// The words a window shows are counted once, and they are what a person retyped where they did: a
    /// note as long as the whole allowance, retyped to one word, shows that word in each of its windows
    /// and spends one word of the allowance on each (ADR 10604).
    #[test]
    fn a_note_past_the_bound_shows_what_a_person_retyped() {
        let document = document(
            "10 0 R 11 0 R 12 0 R",
            &format!(
                "10 0 obj << /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Popup 11 0 R \
                 /Contents ({}) >> endobj\n\
                 11 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] /Parent 10 0 R >> \
                 endobj\n\
                 12 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] /Parent 10 0 R >> \
                 endobj\n",
                "w".repeat(MAX_WINDOW_WORDS)
            ),
        );
        let mut view = crate::view::ViewState::of(&document);
        assert!(view.set_note_text(&document, pdf_syntax::ObjectId::new(10, 0), "short"));
        let windows = popups(&document, &page(&document), &view);
        let shown: Vec<_> = windows
            .iter()
            .map(|window| window.text.as_deref())
            .collect();
        assert_eq!(shown, [Some("short"), Some("short")]);
        assert!(document.cuts().is_empty(), "nothing was left out");
    }

    /// A one-page document with the annotations the caller spells, as PDF bytes.
    fn document(annotations: &str, objects: &str) -> Document {
        let body = format!(
            "%PDF-1.7\n\
             1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
             2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
             3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [{annotations}] \
             >> endobj\n\
             {objects}\
             trailer << /Root 1 0 R /Size 64 >>\n"
        );
        Document::open(body.into_bytes()).expect("the fixture parses")
    }

    fn page(document: &Document) -> crate::Page {
        crate::Pages::new(document).get(0).expect("one page")
    }

    /// Table 186's `/Parent` that is no dictionary names no annotation, and a Table 166 `/C`
    /// number past 1.0 is not in its range: the window is read as parentless and the colour at
    /// the nearer end, each logged as `ANNOTATION_ENTRY_UNUSABLE` (ADR 3757).
    #[test]
    fn a_parent_that_is_no_dictionary_and_a_colour_past_its_range_are_logged() {
        let logged = |entries: &str| {
            let document = document(
                "5 0 R",
                &format!(
                    "5 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] {entries} \
                     /Open true >> endobj\n"
                ),
            );
            let view = crate::view::ViewState::of(&document);
            let windows = popups(&document, &page(&document), &view).len();
            let unusable = document
                .repairs()
                .iter()
                .any(|repair| repair.class.name == crate::repair::ANNOTATION_ENTRY_UNUSABLE.name);
            (windows, unusable)
        };
        assert_eq!(logged("/Parent 7 /C [2 0 0]"), (1, true));
        assert_eq!(logged("/C [1 0 0]"), (1, false));
    }

    /// §12.5.6.22: "Watermark annotations shall have no popup window nor other interactive
    /// elements." A popup hanging off a watermark is not a window, and the watermark opens none;
    /// the same pair with a square for a parent is the control, since Table 171 makes a square a
    /// markup annotation and §12.5.6.8 gives it a window "[w]hen opened".
    #[test]
    fn a_watermark_has_no_popup_window_and_a_square_has_one() {
        let pair = |subtype: &str| {
            document(
                "4 0 R 5 0 R",
                &format!(
                    "4 0 obj << /Type /Annot /Subtype /{subtype} /Rect [10 10 30 30] /Popup 5 0 R \
                     /Contents (text) /T (author) >> endobj\n\
                     5 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] /Parent 4 0 R \
                     /Open true >> endobj\n"
                ),
            )
        };
        for (subtype, windows) in [("Watermark", 0), ("Square", 1)] {
            let document = pair(subtype);
            let view = crate::view::ViewState::of(&document);
            assert_eq!(
                popups(&document, &page(&document), &view).len(),
                windows,
                "{subtype}"
            );
            let parent = document.get(pdf_syntax::ObjectId::new(4, 0));
            let parent = parent.as_dict().expect("the parent");
            assert_eq!(
                popup_of(&document, parent).is_some(),
                windows == 1,
                "{subtype}"
            );
        }
    }

    #[test]
    fn the_parents_four_entries_override_the_popups_own() {
        // Table 186: "the parent annotation's Contents , M , C , and T entries … shall override
        // those of the popup annotation itself".
        let document = document(
            "4 0 R 5 0 R",
            "4 0 obj << /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Popup 5 0 R \
             /Contents (from the parent) /T (the author) /M (D:20260805120000Z) /C [1 0 0] >> \
             endobj\n\
             5 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] /Parent 4 0 R \
             /Open true /Contents (from the popup) /T (nobody) >> endobj\n",
        );
        let view = crate::view::ViewState::of(&document);
        let popups = popups(&document, &page(&document), &view);
        assert_eq!(popups.len(), 1);
        let popup = &popups[0];
        assert_eq!(popup.text.as_deref(), Some("from the parent"));
        assert_eq!(popup.title.as_deref(), Some("the author"));
        assert_eq!(popup.modified.as_deref(), Some("D:20260805120000Z"));
        assert!(popup.open);
        // Exact: the fixture states these four numbers and nothing arithmetical happens to
        // them, so an epsilon here would be hiding a normalisation defect rather than a rounding.
        assert!(
            popup.rect.iter().eq([40.0_f32, 40.0, 200.0, 140.0].iter()),
            "{:?}",
            popup.rect
        );
        assert_eq!(popup.colour.map(|c| (c.r, c.g, c.b)), Some((1.0, 0.0, 0.0)));
        assert_eq!(popup.parent, Some(pdf_syntax::ObjectId::new(4, 0)));
    }

    /// Table 172's `/Subj` and `/CreationDate` reach the window, and the two dates are not one.
    ///
    /// `/CreationDate` is "[t]he date and time (7.9.4, "Dates") when the annotation was created"
    /// and Table 166's `/M` is when it was last modified — a comment written on one day and
    /// edited on another states both, and a pane that showed only the second would sort a thread
    /// by when each of its comments was last touched. The subject is "[t]ext representing a short
    /// description of the subject being addressed by the annotation", which is neither the title
    /// nor the body. ADR 1224.
    #[test]
    fn a_window_carries_the_subject_and_the_date_the_annotation_was_created() {
        let document = document(
            "4 0 R 5 0 R",
            "4 0 obj << /Type /Annot /Subtype /Square /Rect [10 10 30 30] /Popup 5 0 R \
             /Contents (the body) /T (the author) /Subj (the subject) \
             /CreationDate (D:20260101090000Z) /M (D:20260812120000Z) >> endobj\n\
             5 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] /Parent 4 0 R \
             /Open true >> endobj\n",
        );
        let view = crate::view::ViewState::of(&document);
        let popups = popups(&document, &page(&document), &view);
        assert_eq!(popups.len(), 1);
        assert_eq!(popups[0].subject.as_deref(), Some("the subject"));
        assert_eq!(popups[0].created.as_deref(), Some("D:20260101090000Z"));
        assert_eq!(popups[0].modified.as_deref(), Some("D:20260812120000Z"));
        let created = popups[0].created_date().expect("§7.9.4's format");
        assert_eq!((created.year, created.month, created.day), (2026, 1, 1));
        assert_ne!(
            popups[0].created_date(),
            popups[0].modified_date(),
            "two entries, two answers"
        );
    }

    /// §12.5.6.2's group attributes reach through Table 186's override.
    ///
    /// A **pair** differing in `/RT`, and for it in what is replied to, because the corpus cannot rank this one:
    /// `examples/annotation_group_census` finds a single `/IRT` in the 964 openable documents and
    /// no popup on it (trap 8). The witness is ISO 32000-2's own PDF, where 213 windows hang off a
    /// subordinate and the erratum's words are in the primary — a caret carrying the replacement
    /// text, a strike-out carrying an empty `/RC` and the popup a reader clicks.
    ///
    /// > Some entries in the primary annotation are treated as "group attributes" that shall apply
    /// > to the group as a whole; the corresponding entries in the subordinate annotations shall
    /// > be ignored. These entries are Contents (or RC and DS ), M , C , T , Popup , CreationDate ,
    /// > Subj , and Open .
    #[test]
    fn a_window_on_a_group_shows_the_primarys_words() {
        let grouped = "4 0 obj << /Type /Annot /Subtype /Caret /Rect [10 10 30 30] \
                       /Contents (the replacement) /T (the editor) /C [1 0 0] \
                       /M (D:20260812120000Z) >> endobj\n\
                       5 0 obj << /Type /Annot /Subtype /StrikeOut /Rect [10 10 90 30] \
                       /IRT 4 0 R /RT /Group /Popup 6 0 R /T (nobody) /C [0 1 0] >> endobj\n\
                       6 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] \
                       /Parent 5 0 R /Open true >> endobj\n";
        // The reply half of the same entry pair: `/RT /R` is not a group, so nothing is shared and
        // the window is the empty one the file describes. What it replies to is of a subtype with no
        // window of its own, which would otherwise hold the reply.
        let reply = grouped
            .replace("/RT /Group ", "/RT /R ")
            .replace("/Caret", "/FreeText");

        for (objects, text, title, colour) in [
            (
                grouped,
                Some("the replacement"),
                Some("the editor"),
                (1.0_f32, 0.0_f32, 0.0_f32),
            ),
            (reply.as_str(), None, Some("nobody"), (0.0, 1.0, 0.0)),
        ] {
            let document = document("4 0 R 5 0 R 6 0 R", objects);
            let view = crate::view::ViewState::of(&document);
            let popups = popups(&document, &page(&document), &view);
            assert_eq!(popups.len(), 1, "{objects}");
            assert_eq!(popups[0].text.as_deref(), text, "{objects}");
            assert_eq!(popups[0].title.as_deref(), title, "{objects}");
            assert_eq!(
                popups[0].colour.map(|c| (c.r, c.g, c.b)),
                Some(colour),
                "{objects}"
            );
        }

        // The group's one window is the primary's own, whichever member is activated.
        let document = document("4 0 R 5 0 R 6 0 R", grouped);
        let view = crate::view::ViewState::of(&document);
        let primary = pdf_syntax::ObjectId::new(4, 0);
        assert_eq!(
            popups(&document, &page(&document), &view)[0].annotation,
            primary
        );
        let subordinate = document.get(pdf_syntax::ObjectId::new(5, 0));
        assert_eq!(
            popup_of(&document, subordinate.as_dict().expect("a dictionary")),
            Some(primary)
        );
    }

    /// And Table 172's `/Popup` is itself a group attribute, so a click exhibits one window.
    ///
    /// §12.5.6.2: a group is "a set of annotations … grouped so that they function as a single
    /// unit when a user interacts with them", and `/Popup` is on the list of nine — so the window
    /// a subordinate opens is the primary's and not the one the subordinate names.
    #[test]
    fn a_subordinates_own_popup_entry_is_ignored() {
        let document = document(
            "4 0 R 5 0 R 6 0 R 7 0 R",
            "4 0 obj << /Type /Annot /Subtype /Caret /Rect [10 10 30 30] /Popup 7 0 R \
             /Contents (the replacement) >> endobj\n\
             5 0 obj << /Type /Annot /Subtype /StrikeOut /Rect [10 10 90 30] /IRT 4 0 R \
             /RT /Group /Popup 6 0 R >> endobj\n\
             6 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] /Parent 5 0 R >> \
             endobj\n\
             7 0 obj << /Type /Annot /Subtype /Popup /Rect [50 50 210 150] /Parent 4 0 R >> \
             endobj\n",
        );
        let subordinate = document.get(pdf_syntax::ObjectId::new(5, 0));
        let dict = subordinate.as_dict().expect("an annotation dictionary");
        assert_eq!(
            popup_of(&document, dict),
            Some(pdf_syntax::ObjectId::new(7, 0)),
            "the primary's window, not the subordinate's own /Popup 6 0 R"
        );
    }

    #[test]
    fn a_popup_with_no_parent_states_its_own_text() {
        // NOTE 3: "The Contents entry for a popup annotation is relevant only if it has no
        // parent; in that case, it represents the text of the annotation."
        let document = document(
            "5 0 R",
            "5 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] \
             /Contents (an orphan) >> endobj\n",
        );
        let view = crate::view::ViewState::of(&document);
        let popups = popups(&document, &page(&document), &view);
        assert_eq!(popups.len(), 1);
        assert_eq!(popups[0].text.as_deref(), Some("an orphan"));
        assert_eq!(popups[0].parent, None);
        // Table 186's default: "Default value: false (closed)."
        assert!(!popups[0].open);
    }

    /// §12.5.6.4's `/Open` opens the window its own popup does not ask for.
    ///
    /// A **pair** differing only in the rule, because the corpus cannot rank this one: the single
    /// text annotation in it that states `/Open true` has a popup that states its own, so a reader
    /// ignoring Table 175 draws that document identically (trap 8, and
    /// `examples/open_annotation_census` is the count).
    #[test]
    fn a_text_annotations_own_open_opens_its_popup() {
        // Table 175: "A flag specifying whether the annotation shall initially be displayed
        // open", and §12.5.6.4: "when open, it shall display a popup window containing the text
        // of the note".
        let with_open = "4 0 obj << /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Popup 5 0 R \
                         /Open true /Contents (a note) >> endobj\n\
                         5 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] \
                         /Parent 4 0 R >> endobj\n";
        let without = with_open.replace("/Open true ", "");
        assert_ne!(with_open, without, "the pair must differ in the rule alone");

        for (objects, expected) in [(with_open, true), (without.as_str(), false)] {
            let document = document("4 0 R 5 0 R", objects);
            let view = crate::view::ViewState::of(&document);
            let popups = popups(&document, &page(&document), &view);
            assert_eq!(popups.len(), 1);
            assert_eq!(popups[0].open, expected, "{objects}");
        }
    }

    /// An `/Open` on a subtype no table gives one to opens nothing.
    #[test]
    fn only_a_text_annotations_open_reaches_its_popup() {
        // Table 182 gives a text markup annotation no `/Open`, and §12.5.6.10's "[w]hen opened,
        // they shall display a popup window" names no entry that opens it. A key the standard
        // does not define for this subtype states nothing about the window.
        let document = document(
            "4 0 R 5 0 R",
            "4 0 obj << /Type /Annot /Subtype /Highlight /Rect [10 10 30 30] /Popup 5 0 R \
             /Open true /Contents (a note) >> endobj\n\
             5 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] /Parent 4 0 R >> \
             endobj\n",
        );
        let view = crate::view::ViewState::of(&document);
        let popups = popups(&document, &page(&document), &view);
        assert_eq!(popups.len(), 1);
        assert!(!popups[0].open);
    }

    #[test]
    fn a_hidden_popup_is_not_a_window() {
        // §12.5.3's `Hidden`: "shall not display or print the annotation".
        let document = document(
            "5 0 R",
            "5 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] /F 2 /Open true >> \
             endobj\n",
        );
        let view = crate::view::ViewState::of(&document);
        assert_eq!(
            popups(&document, &page(&document), &view),
            [] as [crate::popup::Popup; 0]
        );
    }

    #[test]
    fn the_flags_read_are_the_popups_own_and_not_the_parents() {
        // `pr7352.pdf` in the corpus asserts the opposite rule — that a popup inherits its
        // parent's flags — and Table 186 names four entries the parent overrides, none of them
        // `/F`. Here the parent is hidden and the popup is not, so the window stands.
        let document = document(
            "4 0 R 5 0 R",
            "4 0 obj << /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Popup 5 0 R /F 2 \
             /Contents (a note) >> endobj\n\
             5 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] /Parent 4 0 R \
             /Open true >> endobj\n",
        );
        let view = crate::view::ViewState::of(&document);
        let popups = popups(&document, &page(&document), &view);
        assert_eq!(popups.len(), 1);
        assert_eq!(popups[0].text.as_deref(), Some("a note"));
    }

    #[test]
    fn a_popup_with_no_rectangle_is_refused() {
        let document = document(
            "5 0 R",
            "5 0 obj << /Type /Annot /Subtype /Popup /Contents (nowhere) >> endobj\n",
        );
        let view = crate::view::ViewState::of(&document);
        assert_eq!(
            popups(&document, &page(&document), &view),
            [] as [crate::popup::Popup; 0]
        );
    }

    #[test]
    fn table_172_s_entry_names_the_window() {
        let document = document(
            "4 0 R 5 0 R",
            "4 0 obj << /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Popup 5 0 R >> endobj\n\
             5 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] /Parent 4 0 R >> \
             endobj\n",
        );
        let parent = document.get(pdf_syntax::ObjectId::new(4, 0));
        let dict = parent.as_dict().expect("an annotation dictionary");
        assert_eq!(
            popup_of(&document, dict),
            Some(pdf_syntax::ObjectId::new(5, 0))
        );
    }

    /// Table 172's `/RC`, where the file states one and no `/Contents` — §12.5.6.2:
    ///
    /// > A rich text string … that shall be displayed in the popup window when the annotation is
    /// > opened.
    ///
    /// The characters, which are what the clause requires shown and what NOTE 1 makes equivalent
    /// to `/Contents`; the formatting is [`super::Popup::rich`]'s, tested below. A closing
    /// paragraph is the newline §12.5.6.2 asks a plain `/Contents` to spell with a carriage
    /// return.
    #[test]
    fn a_rich_text_string_fills_a_window_a_plain_one_would_have_left_empty() {
        let document = document(
            "4 0 R 5 0 R",
            "4 0 obj << /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Popup 5 0 R \
             /RC (<?xml version=\"1.0\"?><body xmlns=\"http://www.w3.org/1999/xhtml\">\
             <p><span style=\"font-weight:bold\">first</span> line</p><p>second &amp; last</p>\
             </body>) >> endobj\n\
             5 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] /Parent 4 0 R >> \
             endobj\n",
        );
        let view = crate::view::ViewState::of(&document);
        let popups = popups(&document, &page(&document), &view);
        assert_eq!(popups.len(), 1);
        assert_eq!(
            popups[0].text.as_deref(),
            Some("first line\nsecond & last"),
            "the characters, the paragraph break and the entity — and no style"
        );
    }

    /// And `/Contents` wins where a file states both, which is §12.5.6.2's NOTE 1 read straight:
    ///
    /// > When both Contents and RC entries are present, it is expected that the contents of both
    /// > entries are textually equivalent.
    #[test]
    fn a_plain_contents_outranks_the_rich_one() {
        let document = document(
            "4 0 R 5 0 R",
            "4 0 obj << /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Popup 5 0 R \
             /Contents (the plain one) \
             /RC (<body xmlns=\"http://www.w3.org/1999/xhtml\"><p>the rich one</p></body>) >> \
             endobj\n\
             5 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] /Parent 4 0 R >> \
             endobj\n",
        );
        let view = crate::view::ViewState::of(&document);
        let popups = popups(&document, &page(&document), &view);
        assert_eq!(popups[0].text.as_deref(), Some("the plain one"));
    }

    /// Table 172's `/RC` "shall be displayed in the popup window", so its formatting crosses to
    /// the host that draws the window: each run's weight, posture, size, colour, lines and rise,
    /// and each paragraph's alignment and list tag, as the cascade computed them (ADR 1642).
    #[test]
    fn a_rich_note_carries_each_runs_formatting() {
        let document = document(
            "4 0 R 5 0 R",
            "4 0 obj << /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Popup 5 0 R \
             /RC (<body xmlns=\"http://www.w3.org/1999/xhtml\">\
             <p style=\"text-align:center\"><b>bold</b> <span style=\"font-size:14pt;\
             color:#ff0000;text-decoration:underline\">red</span> x<sup>2</sup></p>\
             <ol><li>first</li></ol></body>) >> endobj\n\
             5 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] /Parent 4 0 R >> \
             endobj\n",
        );
        let view = crate::view::ViewState::of(&document);
        let popups = popups(&document, &page(&document), &view);
        let note = popups[0].rich.as_ref().expect("a rich text string");
        assert_eq!(note.paragraphs.len(), 2);
        let first = &note.paragraphs[0];
        assert_eq!(first.align, Some(super::RichAlign::Centre));
        let bold = &first.runs[0];
        assert_eq!(bold.text, "bold");
        assert!(bold.bold && !bold.italic);
        assert!(
            (bold.size.at(10.0) - 10.0).abs() < 1e-4,
            "the window's own size"
        );
        let red = first
            .runs
            .iter()
            .find(|run| run.text == "red")
            .expect("red");
        assert!(
            (red.size.at(10.0) - 14.0).abs() < 1e-4,
            "an absolute size is points"
        );
        assert_eq!(red.underlines, 1);
        assert_eq!(
            red.colour,
            Some(pdf_render::Color {
                r: 1.0,
                g: 0.0,
                b: 0.0,
                a: 1.0
            })
        );
        let raised = first.runs.last().expect("the superscript");
        assert_eq!(raised.text, "2");
        assert!(raised.rise.at(10.0) > 0.0, "sup raises the baseline");
        assert!(raised.size.at(10.0) < 10.0, "and sets it smaller");
        let item = &note.paragraphs[1];
        assert_eq!(item.level, 1);
        assert_eq!(item.tag.as_ref().map(|tag| tag.text.as_str()), Some("1."));
        assert_eq!(item.runs[0].text, "first");
        assert_eq!(note.unapplied, [] as [String; 0]);
    }

    /// Where `/Contents` states other characters, NOTE 1's expectation is broken and the plain
    /// text is what the window shows; where it states the same ones, the formatting stands.
    #[test]
    fn a_rich_note_is_drawn_only_where_its_characters_are_the_contents() {
        let with = |contents: &str| {
            document(
                "4 0 R 5 0 R",
                &format!(
                    "4 0 obj << /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Popup 5 0 R \
                     /Contents ({contents}) /RC (<body xmlns=\"http://www.w3.org/1999/xhtml\">\
                     <p><i>the note</i></p></body>) >> endobj\n\
                     5 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] /Parent 4 0 R \
                     >> endobj\n"
                ),
            )
        };
        let same = with("the note");
        let view = crate::view::ViewState::of(&same);
        let popups_same = popups(&same, &page(&same), &view);
        assert!(
            popups_same[0]
                .rich
                .as_ref()
                .is_some_and(|note| note.paragraphs[0].runs[0].italic)
        );
        let other = with("another note");
        let view = crate::view::ViewState::of(&other);
        let popups_other = popups(&other, &page(&other), &view);
        assert_eq!(popups_other[0].rich, None);
        assert_eq!(popups_other[0].text.as_deref(), Some("another note"));
    }

    /// Malformed markup keeps what it had read rather than emptying the window.
    #[test]
    fn markup_that_stops_parsing_keeps_the_text_before_it() {
        let document = document(
            "4 0 R 5 0 R",
            "4 0 obj << /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Popup 5 0 R \
             /RC (<body><p>what was written</p><p>and then <<<) >> endobj\n\
             5 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] /Parent 4 0 R >> \
             endobj\n",
        );
        let view = crate::view::ViewState::of(&document);
        let popups = popups(&document, &page(&document), &view);
        assert_eq!(
            popups[0].text.as_deref(),
            Some("what was written\nand then"),
            "everything the tokenizer reached before it stopped — half a comment is better than \
             none of it"
        );
    }

    /// §7.9.3's text stream, which is the one form of it any in-scope entry uses.
    ///
    /// > A text stream ( PDF 1.5 ) shall be a PDF stream object (7.3.8, "Stream objects") whose
    /// > unencoded bytes shall meet the same requirements as a text string (7.9.2.2, "Text string
    /// > type") with respect to encoding, byte order, and lead bytes.
    ///
    /// Table 172 types `/RC` "text string or text stream", so reading it means reading both. The
    /// clause's *unencoded* is the load-bearing word: the bytes that have to meet §7.9.2.2's
    /// requirements are the stream's **decoded** ones, so a filter runs before the text decoding
    /// and not after. §7.9.2.2.1's UTF-8 lead bytes are what prove the order here — a reader that
    /// ran the two the other way round would find no prefix at all and fall back to Table D.3,
    /// where the three prefix bytes are three visible characters.
    #[test]
    fn a_rich_text_stream_is_read_as_a_text_string_after_its_filter() {
        // §7.9.2.2.1's UTF-8 prefix, EF BB BF, written as octal escapes so that the fixture
        // stays a `&str`; the payload is XHTML with one non-ASCII character in it.
        let markup = "\u{feff}<body><p>h\u{e9}llo</p></body>";
        let bytes = markup.as_bytes();
        let objects = format!(
            "4 0 obj << /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Popup 5 0 R /RC 6 0 R >> \
             endobj\n\
             5 0 obj << /Type /Annot /Subtype /Popup /Rect [40 40 200 140] /Parent 4 0 R >> \
             endobj\n\
             6 0 obj << /Length {} >> stream\n{markup}\nendstream endobj\n",
            bytes.len()
        );
        let document = document("4 0 R 5 0 R", &objects);
        let view = crate::view::ViewState::of(&document);
        let popups = popups(&document, &page(&document), &view);
        assert_eq!(popups.len(), 1);
        assert_eq!(
            popups[0].text.as_deref(),
            Some("h\u{e9}llo"),
            "the stream's decoded bytes read as §7.9.2.2's text string, lead bytes and all"
        );
    }

    #[test]
    fn a_date_in_no_format_at_all_is_still_shown() {
        // Table 166's `/M`: "interactive PDF processors shall accept and display a string in any
        // format" — so what crosses is the string, and the parse is a second question.
        let document = document(
            "5 0 R",
            "5 0 obj << /Type /Annot /Subtype /Popup /Rect [0 0 10 10] /M (last Tuesday) >> \
             endobj\n",
        );
        let view = crate::view::ViewState::of(&document);
        let popups = popups(&document, &page(&document), &view);
        assert_eq!(popups[0].modified.as_deref(), Some("last Tuesday"));
        assert!(popups[0].modified_date().is_none());
    }

    /// §12.5.6.2's reply `shall`, in one window rather than three.
    ///
    /// Table 172's `/RT` `R`: "[i]nteractive PDF processors shall not display replies to an
    /// annotation individually but together in the form of threaded comments." The fixture is a
    /// square with a window, a reply to it with a window of its own, and a reply to *that* with a
    /// third — which this program opened as three separate windows until the rule was read.
    ///
    /// `/RT` is absent from both replies on purpose: `R` is the default, so an annotation with an
    /// `/IRT` and nothing else is already a reply, and a rule that only fired on an explicit
    /// `/RT /R` would miss the common case.
    #[test]
    fn replies_are_threaded_into_one_window_rather_than_opened_beside_it() {
        let document = document(
            "4 0 R 5 0 R 6 0 R 7 0 R 8 0 R 9 0 R",
            "4 0 obj << /Type /Annot /Subtype /Square /Rect [10 10 90 90] /Popup 5 0 R \
             /T (the author) /Contents (the original) >> endobj\n\
             5 0 obj << /Type /Annot /Subtype /Popup /Rect [100 10 300 90] /Parent 4 0 R >> \
             endobj\n\
             6 0 obj << /Type /Annot /Subtype /Square /Rect [10 10 90 90] /IRT 4 0 R \
             /Popup 7 0 R /T (a reviewer) /Contents (the reply) >> endobj\n\
             7 0 obj << /Type /Annot /Subtype /Popup /Rect [100 110 300 190] /Parent 6 0 R \
             /Open true >> endobj\n\
             8 0 obj << /Type /Annot /Subtype /Square /Rect [10 10 90 90] /IRT 6 0 R \
             /Popup 9 0 R /T (the author) /Contents (the answer) >> endobj\n\
             9 0 obj << /Type /Annot /Subtype /Popup /Rect [100 210 300 290] /Parent 8 0 R >> \
             endobj\n",
        );
        let page = page(&document);
        let view = crate::view::ViewState::of(&document);
        let windows = popups(&document, &page, &view);
        assert_eq!(windows.len(), 1, "one window for the thread: {windows:?}");
        let window = &windows[0];
        assert_eq!(window.annotation, pdf_syntax::ObjectId::new(5, 0));
        assert_eq!(window.text.as_deref(), Some("the original"));
        let said: Vec<(usize, &str)> = window
            .replies
            .iter()
            .map(|reply| (reply.depth, reply.text.as_deref().unwrap_or_default()))
            .collect();
        assert_eq!(
            said,
            vec![(1, "the reply"), (2, "the answer")],
            "both replies, deepest last, each at its own distance from the window"
        );
        assert_eq!(
            window.replies[0].title.as_deref(),
            Some("a reviewer"),
            "and who wrote it, which is the one thing a thread has that a long note does not"
        );
        // Table 186's `/Open` on the reply's own window opens the thread's, by
        // `opens_with_the_page`'s reading: each entry states a condition under which a window is
        // open and none states one under which it is closed.
        assert!(
            window.open,
            "the reply's /Open opens the window it is shown in"
        );

        // §12.5.1's activation of the reply reaches the same window, so a click on it is not a
        // click on nothing.
        let reply = document.get(pdf_syntax::ObjectId::new(8, 0));
        let reply = reply.as_dict().expect("the reply is a dictionary");
        assert_eq!(
            popup_of(&document, reply),
            Some(pdf_syntax::ObjectId::new(5, 0))
        );
    }

    /// The thread hangs on the **highest ancestor that states a window**, not on the chain's head.
    ///
    /// The head is where a thread most obviously belongs, and the count says it is not enough: of
    /// ISO 32000-2's own 1752 replies every one names a `/Popup` and only 1401 have a head that
    /// names one (`examples/annotation_group_census`). This fixture is that shape — a head with
    /// no window, a reply to it with one, and a reply to *that* — so a head-only rule would leave
    /// the last two in windows of their own, which is the display the clause forbids.
    ///
    /// The second half is the case with nothing above it at all: a reply whose whole chain opens
    /// no window has nothing to be shown *together with*, and it keeps its own rather than being
    /// dropped. Obeying the sentence by losing the text is trap 5's failure.
    ///
    /// Each head is a free text annotation because §12.5.6.6 has it show its text on the page and
    /// §12.5.6.2's list leaves it out; a head of any subtype on that list would have a window of its
    /// own, and its replies would hang on it (ADRs 2814, 9804).
    #[test]
    fn a_thread_hangs_on_the_highest_window_its_chain_states() {
        let deep = document(
            "4 0 R 6 0 R 7 0 R 8 0 R 9 0 R",
            "4 0 obj << /Type /Annot /Subtype /FreeText /Rect [10 10 90 90] \
             /Contents (the head, with no window) >> endobj\n\
             6 0 obj << /Type /Annot /Subtype /Square /Rect [10 10 90 90] /IRT 4 0 R /RT /R \
             /Popup 7 0 R /Contents (the reply) >> endobj\n\
             7 0 obj << /Type /Annot /Subtype /Popup /Rect [100 110 300 190] /Parent 6 0 R >> \
             endobj\n\
             8 0 obj << /Type /Annot /Subtype /Square /Rect [10 10 90 90] /IRT 6 0 R /RT /R \
             /Popup 9 0 R /Contents (the answer) >> endobj\n\
             9 0 obj << /Type /Annot /Subtype /Popup /Rect [100 210 300 290] /Parent 8 0 R >> \
             endobj\n",
        );
        let windows = popups(&deep, &page(&deep), &crate::view::ViewState::of(&deep));
        assert_eq!(windows.len(), 1, "{windows:?}");
        assert_eq!(windows[0].annotation, pdf_syntax::ObjectId::new(7, 0));
        assert_eq!(windows[0].text.as_deref(), Some("the reply"));
        let said: Vec<(usize, &str)> = windows[0]
            .replies
            .iter()
            .map(|reply| (reply.depth, reply.text.as_deref().unwrap_or_default()))
            .collect();
        assert_eq!(said, vec![(1, "the answer")]);

        let alone = document(
            "4 0 R 6 0 R 7 0 R",
            "4 0 obj << /Type /Annot /Subtype /FreeText /Rect [10 10 90 90] \
             /Contents (no window) >> endobj\n\
             6 0 obj << /Type /Annot /Subtype /Square /Rect [10 10 90 90] /IRT 4 0 R /RT /R \
             /Popup 7 0 R /Contents (the reply) >> endobj\n\
             7 0 obj << /Type /Annot /Subtype /Popup /Rect [100 110 300 190] /Parent 6 0 R >> \
             endobj\n",
        );
        let windows = popups(&alone, &page(&alone), &crate::view::ViewState::of(&alone));
        assert_eq!(windows.len(), 1, "{windows:?}");
        assert_eq!(windows[0].text.as_deref(), Some("the reply"));
        assert!(
            windows[0].replies.is_empty(),
            "it hosts a thread of one, which is itself"
        );
    }

    /// A `/RT /Group` subordinate is not a reply, and its window is not folded.
    ///
    /// §12.5.6.2 gives the two values of `/RT` different consequences: `Group` shares the
    /// primary's entries, which `crate::markup` already applies, and `R` is the one the threading
    /// `shall` is about. The pair differs only in that name (trap 8).
    #[test]
    fn only_a_reply_is_threaded_and_a_group_member_is_not() {
        let with = |reply_type: &str| {
            let document = document(
                "4 0 R 5 0 R 6 0 R 7 0 R",
                &format!(
                    "4 0 obj << /Type /Annot /Subtype /Square /Rect [10 10 90 90] /Popup 5 0 R \
                     /Contents (the primary) >> endobj\n\
                     5 0 obj << /Type /Annot /Subtype /Popup /Rect [100 10 300 90] \
                     /Parent 4 0 R >> endobj\n\
                     6 0 obj << /Type /Annot /Subtype /Square /Rect [10 10 90 90] /IRT 4 0 R \
                     {reply_type}/Popup 7 0 R /Contents (the other) >> endobj\n\
                     7 0 obj << /Type /Annot /Subtype /Popup /Rect [100 110 300 190] \
                     /Parent 6 0 R >> endobj\n"
                ),
            );
            let page = page(&document);
            let view = crate::view::ViewState::of(&document);
            popups(&document, &page, &view).len()
        };
        assert_eq!(with("/RT /R "), 1, "a reply is threaded into the primary's");
        assert_eq!(
            with("/RT /Group "),
            2,
            "a group member keeps its window, which §12.5.6.2 fills from the primary"
        );
    }

    /// A file whose `/IRT` chain loops terminates rather than climbing for ever.
    ///
    /// The clause states no depth and nothing stops a producer writing a cycle; §12.6.2 gives the
    /// same answer for the one other structure a file can make self-referential.
    #[test]
    fn a_reply_chain_that_loops_still_answers() {
        let document = document(
            "4 0 R 5 0 R 6 0 R",
            "4 0 obj << /Type /Annot /Subtype /Square /Rect [10 10 90 90] /IRT 6 0 R \
             /Popup 5 0 R /Contents (one) >> endobj\n\
             5 0 obj << /Type /Annot /Subtype /Popup /Rect [100 10 300 90] /Parent 4 0 R >> \
             endobj\n\
             6 0 obj << /Type /Annot /Subtype /Square /Rect [10 10 90 90] /IRT 4 0 R \
             /Contents (two) >> endobj\n",
        );
        let page = page(&document);
        let view = crate::view::ViewState::of(&document);
        assert_eq!(popups(&document, &page, &view).len(), 1);
    }

    /// §12.5.6.2 as Issue #90 corrects it: "a CARRIAGE RETURN (0Dh) shall be used and not, for
    /// example, a LINE FEED character (0Ah)" between paragraphs a writer provides. A line feed, and
    /// §3.23's two-character marker that ADR 1798 reads as one break, are each one carriage return;
    /// a line feed then a carriage return is two breaks, as every window reads it.
    #[test]
    fn a_note_s_paragraphs_are_written_with_carriage_returns() {
        assert_eq!(super::as_written("one\ntwo"), "one\rtwo");
        assert_eq!(super::as_written("one\r\ntwo\r\n"), "one\rtwo\r");
        assert_eq!(super::as_written("one\n\rtwo"), "one\r\rtwo");
        assert_eq!(super::as_written("one\rtwo"), "one\rtwo");
        assert_eq!(super::as_written("é\n"), "é\r");
    }

    /// A caret kept across the writing stands between the same two characters, and one between a
    /// carriage return and its line feed stands before the break (ADR 1798).
    #[test]
    fn a_caret_stands_between_the_same_characters_once_the_note_is_written() {
        let text = "ab\r\ncd\ne";
        assert_eq!(super::as_written_offset(text, 0), 0);
        assert_eq!(super::as_written_offset(text, 2), 2);
        assert_eq!(
            super::as_written_offset(text, 3),
            2,
            "between the pair's halves"
        );
        assert_eq!(super::as_written_offset(text, 4), 3, "after the pair");
        assert_eq!(super::as_written_offset(text, 7), 6, "after the line feed");
        assert_eq!(super::as_written_offset(text, text.len()), 7);
        assert_eq!(super::as_written_offset("é", 1), 0, "inside a character");
    }

    /// XML 1.0 section 3.1 gives an element with no content two spellings, and a line break is read
    /// from both: Table 172's `/RC` "shall be displayed in the popup window", as the lines it has.
    #[test]
    fn a_line_break_is_one_in_either_spelling() {
        for (markup, text) in [
            ("<p>One<br/>Two</p>", "One\nTwo\n"),
            ("<p>One<br></br>Two</p>", "One\nTwo\n"),
            (
                "<body><p>One<br />Two</p><p/><p>Three</p></body>",
                "One\nTwo\n\nThree\n",
            ),
            // An element that ends no line, closed at once, is none.
            ("<p>One<span/>Two</p>", "OneTwo\n"),
            ("<p><br/><span>One</span></p>", "\nOne\n"),
        ] {
            let read = super::rich_text_characters(markup);
            assert!(read.parsed_whole, "{markup}");
            assert_eq!(read.text, text, "{markup}");
        }
    }
}
