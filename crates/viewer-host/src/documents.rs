//! The documents one window has open, in the order it shows them, and which of them is focused.
//!
//! # Why a host needs anything at all here
//!
//! [`viewer_core::Viewer`] has held a map of [`viewer_core::DocumentId`] to open documents since
//! it existed, and [`viewer_core::Command::Focus`] has said which of them commands apply to for
//! just as long. What was missing was on this side: every window put one name in the map and
//! never a second, so a remote go-to asking for a new window, a `GoToE` into an embedded file and
//! a person naming two files on the command line all came to the same sentence — *this view has
//! one*.
//!
//! What a window needs in order to hold two is a very small amount of state and a very exact set
//! of rules about it: which names are open, what each tab is called, which one is in front, what
//! closing one does to that, and where the state a window keeps *per document* goes while the
//! person is reading the other. Those rules are identical in a `gtk4::Notebook`, a `QTabWidget`
//! and a strip of rectangles a program draws for itself — and the third copy of them is where two
//! hosts stop agreeing, which is the test this crate applies to everything in it.
//!
//! # What is a host's, and what is not
//!
//! The *widget* is the host's: a notebook page, a tab bar, a row of labels over a surface. So is
//! everything in `T` — each host keeps a different set of facts about the document it is showing,
//! and pretending otherwise would be an invention rather than a finding (ADR 1264 lists them side
//! by side).
//!
//! What is here is the bookkeeping neither toolkit supplies and both need to agree about:
//!
//! - **One `T` per document, and exactly one of them is not here.** The focused document's state
//!   lives in the host's own fields, because that is what every line of a window already reads;
//!   the rest are parked beside their names. [`Documents::focus`] swaps the two in one move, so a
//!   field that must not leak between tabs cannot be left behind by forgetting it at a call site —
//!   the whole of `T` travels or none of it does.
//! - **Names increase and are never reused.** [`Documents::reserve`] answers the next one, which
//!   is what [`viewer_core::Command::Beside`] holds out for a document an action opens. A name
//!   reserved and not used is simply skipped: [`viewer_core::DocumentId`] is a `u64` and this
//!   program will not run out of them.
//! - **The last document is not closed here.** [`Close::Last`] says so and leaves the act to the
//!   host, because closing the last tab is closing the *window*, and what that means is a
//!   `GtkWindow::close` against a `QWidget::close` against a loop that stops — which is what a
//!   toolkit is.
//!
//! ADR 1264.

use viewer_core::DocumentId;

/// One document a window is holding, as the tab strip sees it.
#[derive(Debug)]
struct Tab<T> {
    /// What this window calls the document, and what every message about it names.
    id: DocumentId,
    /// What the tab says — [`titled`]'s answer, a document's own title or its file's name, and
    /// never a path, so that a strip of them fits.
    label: String,
    /// What the host keeps about this document while somebody else is in front.
    ///
    /// `None` for exactly one tab, the focused one, whose state is in the host's own fields.
    /// [`Documents::focus`] is the only thing that moves it, and the invariant is what makes
    /// "the window's fields are the focused document's" a statement a reader can rely on rather
    /// than a convention.
    parked: Option<T>,
}

/// What closing a document came to.
#[derive(Debug)]
pub enum Close<T> {
    /// No document of that name is open in this window.
    Unknown,
    /// The only document open. Closing it is closing the window, which is the host's to do.
    Last,
    /// Closed.
    Done {
        /// What the closed document's host state was.
        ///
        /// Handed back rather than dropped here, because a host may have a thread, a texture
        /// cache or a file handle in it that has to be given up in a particular order.
        state: T,
        /// The document now in front, which the host shows.
        ///
        /// Where the closed document was the focused one, the state handed to [`Documents::close`]
        /// now holds *this* document's and the caller draws it; where it was not, that state was
        /// not touched and this names the document already in front.
        focused: DocumentId,
    },
}

/// The documents one window has open, in tab order, and which of them is in front.
///
/// Never empty: a window with nothing open has no [`Documents`] rather than an empty one, which is
/// why [`Documents::new`] takes the first document and [`Documents::close`] refuses the last.
#[derive(Debug)]
pub struct Documents<T> {
    /// In the order the tabs are shown, which is the order they were opened in.
    tabs: Vec<Tab<T>>,
    /// Which of them is in front. Always a valid index into `tabs`.
    focused: usize,
    /// The next name this window will hand out, which only ever increases.
    next: u64,
}

impl<T> Documents<T> {
    /// A window showing one document, which is how every window on this boundary starts.
    ///
    /// The identity is the caller's rather than this type's: two of the four windows in this tree
    /// call their first document `DocumentId(1)` and two call it `DocumentId(0)`, and changing
    /// that would change the first message on a launch path `CLAUDE.md` measures.
    #[must_use]
    pub fn new(first: DocumentId, label: String) -> Self {
        Self {
            tabs: vec![Tab {
                id: first,
                label,
                parked: None,
            }],
            focused: 0,
            next: first.0.saturating_add(1),
        }
    }

    /// The next name this window has free, without opening anything under it.
    ///
    /// What [`viewer_core::Command::Beside`] holds out for a document §12.6.4.3's or §12.6.4.4's
    /// `/NewWindow true` asks for. A name this answers and nothing is opened under is skipped
    /// rather than handed out twice, which is the property that makes an unused offer harmless.
    pub fn reserve(&mut self) -> DocumentId {
        let id = DocumentId(self.next);
        self.next = self.next.saturating_add(1);
        id
    }

    /// Puts a document this window has just opened at the end of the strip, parked.
    ///
    /// The caller has the state because it has just built it; focus does not move, so a host that
    /// wants the new tab in front says so with [`Documents::focus`] and sends
    /// [`viewer_core::Command::Focus`] with it.
    ///
    /// A name already open is **not** added twice: the tab is relabelled and the state handed in
    /// is given back, which is [`viewer_core::Command::Open`]'s own rule about opening twice under
    /// one identity, said in this window's vocabulary.
    pub fn add(&mut self, id: DocumentId, label: String, state: T) -> Option<T> {
        if let Some(index) = self.index_of(id) {
            self.tabs[index].label = label;
            return Some(state);
        }
        // A name a host opened for itself may be above anything this type has handed out, and the
        // next reservation must not collide with it.
        self.next = self.next.max(id.0.saturating_add(1));
        self.tabs.push(Tab {
            id,
            label,
            parked: Some(state),
        });
        None
    }

    /// Brings a document to the front, swapping the host's fields for that document's.
    ///
    /// `current` holds the focused document's state on the way in and the named document's on the
    /// way out. Answers whether anything moved: a name that is not open here, or one that is
    /// already in front, leaves `current` exactly as it was.
    pub fn focus(&mut self, id: DocumentId, current: &mut T) -> bool {
        let Some(to) = self.index_of(id) else {
            return false;
        };
        if to == self.focused {
            return false;
        }
        // `parked` is `Some` for every tab that is not the focused one, and `to` is not the
        // focused one — so this cannot be `None`. It is written as a pattern rather than an
        // `expect` because the invariant is this type's to keep, and a broken one leaving the
        // window on the document it was already showing is a better answer than a panic in a
        // toolkit's event handler.
        let Some(taken) = self.tabs[to].parked.take() else {
            return false;
        };
        let from = self.focused;
        self.tabs[from].parked = Some(std::mem::replace(current, taken));
        self.focused = to;
        true
    }

    /// The document after the focused one, wrapping round to the first.
    ///
    /// A choice and written down as one: the standard says nothing whatever about moving between
    /// documents, because moving between them is a user interface.
    #[must_use]
    pub fn next_id(&self) -> DocumentId {
        // `tabs` is never empty — `new` takes the first document and `close` refuses the last —
        // and the wrap is written as a comparison rather than a remainder so that nothing here
        // divides at all.
        let after = self.focused.saturating_add(1);
        let index = if after < self.tabs.len() { after } else { 0 };
        self.tabs
            .get(index)
            .map_or_else(|| self.focused(), |tab| tab.id)
    }

    /// Closes a document, and says what the window shows afterwards.
    ///
    /// `current` holds the focused document's state on the way in; where the document closed *was*
    /// the focused one it holds the newly focused document's on the way out, and the closed one's
    /// comes back in [`Close::Done`]. Where it was not, `current` is untouched.
    ///
    /// The tab to the right takes the front, or the one to the left where there is nothing to the
    /// right — which is what every strip of tabs does and what no clause states.
    pub fn close(&mut self, id: DocumentId, current: &mut T) -> Close<T> {
        let Some(index) = self.index_of(id) else {
            return Close::Unknown;
        };
        if self.tabs.len() == 1 {
            return Close::Last;
        }
        if index == self.focused {
            // The neighbour that takes the front, named before the removal shifts the indices.
            let neighbour = if index.saturating_add(1) < self.tabs.len() {
                index.saturating_add(1)
            } else {
                index.saturating_sub(1)
            };
            let Some(taken) = self.tabs[neighbour].parked.take() else {
                return Close::Unknown;
            };
            let state = std::mem::replace(current, taken);
            self.tabs.remove(index);
            self.focused = if neighbour > index {
                neighbour.saturating_sub(1)
            } else {
                neighbour
            };
            return Close::Done {
                state,
                focused: self.tabs[self.focused].id,
            };
        }
        let Some(state) = self.tabs.remove(index).parked else {
            return Close::Unknown;
        };
        if index < self.focused {
            self.focused = self.focused.saturating_sub(1);
        }
        Close::Done {
            state,
            focused: self.tabs[self.focused].id,
        }
    }

    /// What the host keeps about a document that is not in front, to add to while it waits.
    ///
    /// `None` for the focused document — whose state is the host's own fields — and for a name
    /// that is not open here. What a host puts here is something the core sent *about* a tab
    /// behind the front: a page drawn for a document opened beside the one showing that was given
    /// the front back before the drawing arrived (ADR 1275).
    pub fn parked_mut(&mut self, id: DocumentId) -> Option<&mut T> {
        let index = self.index_of(id)?;
        self.tabs[index].parked.as_mut()
    }

    /// What the host keeps about every document that is not in front, for a fact of the window's
    /// that ends something in each of them.
    pub fn every_parked(&self) -> impl Iterator<Item = &T> {
        self.tabs.iter().filter_map(|tab| tab.parked.as_ref())
    }

    /// [`Self::every_parked`], to be changed.
    pub fn every_parked_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.tabs.iter_mut().filter_map(|tab| tab.parked.as_mut())
    }

    /// The document in front, which is the one every message this window sends is about.
    #[must_use]
    pub fn focused(&self) -> DocumentId {
        self.tabs[self.focused].id
    }

    /// Where the document in front sits in the strip.
    #[must_use]
    pub const fn focused_index(&self) -> usize {
        self.focused
    }

    /// How many documents this window is holding.
    ///
    /// There is no `is_empty` beside it and there never will be: this type cannot be empty, since
    /// [`Self::new`] takes the first document and [`Self::close`] refuses the last. What a caller
    /// wants instead is [`Self::is_alone`].
    #[must_use]
    #[expect(
        clippy::len_without_is_empty,
        reason = "a window with nothing open holds no `Documents` at all, so the question \
                  `is_empty` asks has no answer here; `is_alone` is the one a strip of tabs asks"
    )]
    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    /// Whether this window is showing one document, which is what a window without tabs is.
    #[must_use]
    pub fn is_alone(&self) -> bool {
        self.tabs.len() == 1
    }

    /// Where a name sits in the strip, or nothing where it is not open here.
    #[must_use]
    pub fn index_of(&self, id: DocumentId) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id == id)
    }

    /// The name at a position in the strip — what a click on the nth tab is about.
    #[must_use]
    pub fn id_at(&self, index: usize) -> Option<DocumentId> {
        self.tabs.get(index).map(|tab| tab.id)
    }

    /// Every document, in tab order: what it is called here and what its tab says.
    pub fn iter(&self) -> impl Iterator<Item = (DocumentId, &str)> {
        self.tabs.iter().map(|tab| (tab.id, tab.label.as_str()))
    }

    /// What one document's tab says, or a name made from its number where it has no tab — what a
    /// question a document puts calls it (ADR 1628).
    #[must_use]
    pub fn label_of(&self, id: DocumentId) -> String {
        self.iter().find(|(each, _)| *each == id).map_or_else(
            || format!("document {}", id.0),
            |(_, label)| label.to_owned(),
        )
    }

    /// Changes what one tab says, for a host that has learnt the document's own title.
    pub fn relabel(&mut self, id: DocumentId, label: String) {
        if let Some(index) = self.index_of(id) {
            self.tabs[index].label = label;
        }
    }
}

/// What a tab says, from the path the file came from.
///
/// The file's name rather than its path, because a strip of tabs is measured in characters and a
/// path is measured in directories; the whole path is what the window's title says, which is the
/// division every program with tabs makes. A path with no final component — which is a directory,
/// and not something this program opens — falls back to the whole of it rather than to nothing.
///
/// A file's name is whoever's who made the file, and it reaches tabs, title bars and sentences, so
/// it is written as [`crate::untrusted::said`] writes a document's words (ADR 10443).
#[must_use]
pub fn label(path: &std::path::Path) -> String {
    let name = path.file_name().map_or_else(
        || crate::place::shown(path).to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    crate::untrusted::said(&name, crate::untrusted::SENTENCE_BYTES)
}

/// What the name of a document as it was once ends with ([`Named::signed_revision`]).
const READ_ONLY: &str = "(read-only)";

/// The name of a file that holds what the document at `path` is shown as, once it was opened as it once
/// was: `contract as Anna Berg signed it.pdf`, of `contract.pdf`.
#[must_use]
pub fn as_it_was_once(path: &std::path::Path) -> String {
    let name = label(path);
    let name = name.strip_suffix(READ_ONLY).unwrap_or(&name).trim_end();
    let stem = name.rfind(".pdf").map_or_else(
        || name.to_owned(),
        |at| {
            let (before, after) = name.split_at(at);
            format!("{before}{}", after.trim_start_matches(".pdf"))
        },
    );
    pdf_transform::pattern::fitted(&stem, ".pdf")
}

/// What a tab says: ISO 32000-2 §14.3.3's `/Title`, where the document states one, and otherwise
/// the file's name.
///
/// Table 349's row is "\[t]he document's title", a text string, and the clause states what makes a
/// value one:
///
/// > Where a document information dictionary contains keys other than CreationDate and ModDate ,
/// > the value associated with any such key shall be a text string.
///
/// So a `/Title` that is not a string has stated no title, and [`pdf_model::metadata::Information`]
/// has already answered `None` for it; the §7.9.2.2 decoding — `PDFDocEncoding`, or UTF-16 behind a
/// byte order mark — is `pdf_syntax::text_string`, which that type reads through, so there is one
/// decoder in the tree and this is not a second.
///
/// **What no clause states, and is a choice**: that a tab shows this at all. §12.2's
/// `/DisplayDocTitle` is about the window's *title bar* and names XMP's `dc:title`; a strip of
/// tabs is a user interface the standard does not describe. The title bar keeps obeying
/// `/DisplayDocTitle` where a window has one, and the tab is the cheaper of the two tables —
/// Table 349 is a dictionary lookup where §14.3.2's stream is a decode and a parse — so a name on
/// the strip costs no document anything to show. A title that is empty or only white space names
/// nothing a person can read on a tab, and gets the file's name, which is also what every document
/// stating no `/Info` gets (ADR 1275). A document as it was once has the title it has now, most
/// often, so its tab says the name it was given here ([`Named::earlier_state`]).
#[must_use]
pub fn titled(information: &pdf_model::metadata::Information, path: &std::path::Path) -> String {
    information
        .title
        .as_deref()
        .map(str::trim)
        .filter(|title| !title.is_empty() && !label(path).ends_with(READ_ONLY))
        .map_or_else(
            || label(path),
            |title| crate::untrusted::said(title, crate::untrusted::SENTENCE_BYTES),
        )
}

/// What a window's title bar calls a document whose §12.2 `/DisplayDocTitle` is true, or `None`
/// where the document states no title and the file's name stands.
///
/// Table 147: "\[a] flag specifying whether the window's title bar should display the document
/// title taken from the dc:title element of the XMP metadata stream". So `dc:title` is asked
/// first, through `pdf_model::xmp`. §14.3.3's `/Info /Title` is the fallback rather than the
/// substitution — used where the document states no metadata stream, where the stream states no
/// `dc:title`, or where the stream could not be read — because Table 349's NOTE 1 is that "\[t]he
/// dc:title entry in the document's metadata stream can be used to represent the document's
/// title", which makes the two the same title in two places (ADR 0186). An empty title names
/// nothing and is no answer.
///
/// The title is the document's own string and reaches a title bar at open with no act by the
/// person, so every character of [`crate::untrusted::ESCAPED`]'s set is written as its escape
/// and the whole cut at [`crate::untrusted::SENTENCE_BYTES`]: a U+202E in `/Title` would
/// otherwise reverse what the title bar shows (ADR 4040, review 2501-I04).
///
/// One function for the three windows, so that the rule is not three rules (ADR 1429).
#[must_use]
pub fn document_title(
    information: &pdf_model::metadata::Information,
    metadata: Option<&Result<pdf_model::xmp::Xmp, pdf_model::xmp::XmpError>>,
) -> Option<String> {
    metadata
        .and_then(|metadata| metadata.as_ref().ok())
        .and_then(pdf_model::xmp::Xmp::title)
        .filter(|title| !title.trim().is_empty())
        .or_else(|| {
            information
                .title
                .as_deref()
                .filter(|title| !title.trim().is_empty())
        })
        .map(|title| crate::untrusted::said(title, crate::untrusted::SENTENCE_BYTES))
}

/// What a window's title bar says about the page in front: §12.4.2's label beside the index, and
/// §12.3.3's section covering the page after both.
///
/// §12.4.2: "Page labels and page indices need not coincide". Both are shown, because a label
/// alone cannot say "of 320". The section is after the page because it is context for a position
/// rather than the position itself. Each is put on one line ([`one_line`]), because both are the
/// document's own text strings and a title bar is one line, and then written through
/// [`crate::untrusted::said`], for the reason [`document_title`] is. One function for the three
/// windows that show this caption, so that the rule is not three rules (ADR 1973).
#[must_use]
pub fn caption(index: usize, label: Option<&str>, of: usize, section: Option<&str>) -> String {
    // An empty label (§12.4.2 Table 161: a range with no `/S` and no prefix) is a label, and
    // shown as one it is nothing at all, so the caption is the index alone rather than a dash
    // standing beside nothing.
    let shown =
        |text: &str| crate::untrusted::said(&one_line(text), crate::untrusted::SENTENCE_BYTES);
    let page = match label.map(shown) {
        Some(label) if !label.is_empty() => {
            format!("{label} — page {} of {of}", index.saturating_add(1))
        }
        _ => format!("page {} of {of}", index.saturating_add(1)),
    };
    match section.map(shown) {
        Some(section) if !section.is_empty() => format!("{page} — {section}"),
        _ => page,
    }
}

/// A document's text string as one line of a window's title: each line break, with the white
/// space on either side of it, becomes one space, and text with no break is returned as it is.
///
/// A text string may hold a line break — §12.3.3's outline titles do in published documents, an
/// item laid out on two lines in the document's own contents — and a title bar has one line, so a
/// break there either cuts the title or is drawn as a box. The breaks are Unicode's mandatory
/// ones (UAX #14's classes BK, CR, LF and NL): LF, VT, FF, CR, NEL, LINE SEPARATOR and PARAGRAPH
/// SEPARATOR. What no clause states, and is a choice: that the words after the break are kept
/// rather than dropped, because a section named on two lines is named by both (ADR 1973).
#[must_use]
pub fn one_line(text: &str) -> std::borrow::Cow<'_, str> {
    const BREAKS: [char; 7] = [
        '\n', '\u{0B}', '\u{0C}', '\r', '\u{85}', '\u{2028}', '\u{2029}',
    ];
    if !text.contains(BREAKS) {
        return std::borrow::Cow::Borrowed(text);
    }
    let lines: Vec<&str> = text
        .split(BREAKS)
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    std::borrow::Cow::Owned(lines.join(" "))
}

/// A document named on a command line or chosen by a person: the file, and Annex O's fragment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    /// The file.
    pub path: std::path::PathBuf,
    /// Annex O's fragment — the text after `#`, undecoded, because splitting a URI is the host's
    /// and percent-decoding belongs to whoever knows which component it is decoding (ADR 0209).
    pub fragment: Option<String>,
}

impl Named {
    /// A file with no fragment, which is what a file dialogue answers.
    #[must_use]
    pub fn file(path: std::path::PathBuf) -> Self {
        Self {
            path,
            fragment: None,
        }
    }

    /// One document word from a command line, with Annex O's fragment split off.
    ///
    /// Annex O's fragment is the text after `#` in the URI the bytes came from. A path is not a
    /// URI, but a path with a `#` in it is how a person types one on a command line.
    ///
    /// **The filesystem decides, not the punctuation**, and that is this program's choice rather
    /// than anything the annex says. A `#` is an ordinary character in a file name on every system
    /// this program runs on, so a word that names an existing file is taken whole; only when it
    /// does not is it split at its first `#`, which is where RFC 3986 puts the boundary. The cost
    /// is one `stat` per document named and a file called `a#b.pdf` that still opens; splitting
    /// first would make that file unopenable and say nothing. A `#` with nothing before it is
    /// handed on whole, so the read fails by name: a path that does not exist is a better message
    /// than a fragment nobody asked for. One reading for three windows, which is the argument
    /// every function in this crate is here on.
    #[must_use]
    pub fn from_argument(argument: &std::ffi::OsStr) -> Self {
        let whole = std::path::PathBuf::from(argument);
        if whole.exists() {
            return Self::file(whole);
        }
        let text = argument.to_string_lossy();
        match text.split_once('#') {
            Some((path, fragment)) if !path.is_empty() => Self {
                path: std::path::PathBuf::from(path),
                fragment: Some(fragment.to_owned()),
            },
            _ => Self::file(whole),
        }
    }

    /// The name of signature `signature`'s signed revision of the document at `path`, which is
    /// the tab's title: it names the signature as `viewer_core::Query::Signatures` does and says
    /// that the tab shows the document as signed (`doc/questions/A1198`, ADR 3992).
    ///
    /// In the document's own directory, so that what the view resolves against is what the
    /// document does; nothing is written under it, because the view is read-only. The signer's
    /// `/Name` and `/M` are strings the *document* wrote, of any length, so the name is made by
    /// [`crate::saving::file_name`] as an embedded file's is: a separator of either kind, a NUL
    /// or a name longer than a file name may be would otherwise make the tab's path climb out of
    /// the directory or fail at every later use (review 2501-I05). A `/` is written as U+2215
    /// first, because a signer's name with a slash in it is a name and not a path, and
    /// `file_name` keeps only a path's last component. A name `file_name` refuses outright is
    /// called `signed version (read-only)`, which is a choice (ADR 9050).
    ///
    /// Where the signature does not hold (`holds`), the title says no more than whose it is.
    #[must_use]
    pub fn signed_revision(path: &std::path::Path, signature: &str, holds: bool) -> Self {
        let how = if holds {
            format!(" as {signature} signed it")
        } else {
            format!(", what the signature of {signature} is for")
        };
        Self::earlier(path, &how)
    }

    /// The same for the state called `number`, counted from one (ADR 11332).
    #[must_use]
    pub fn earlier_state(path: &std::path::Path, number: usize) -> Self {
        Self::earlier(path, &format!(" in state {number}"))
    }

    fn earlier(path: &std::path::Path, how: &str) -> Self {
        let file = path.file_name().map_or_else(
            || "document".to_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
        let title = format!("{file}{how} {READ_ONLY}").replace(['/', '\\'], "\u{2215}");
        let single = crate::saving::file_name(&title).map_or_else(
            |_refused| std::path::PathBuf::from("signed version (read-only)"),
            |cleaned| std::path::PathBuf::from(cleaned.name),
        );
        Self {
            path: path
                .parent()
                .map_or_else(|| single.clone(), |directory| directory.join(&single)),
            fragment: None,
        }
    }

    /// A document that came out of another one, named where its tab and its sentences can say so.
    ///
    /// ISO 32000-2 §O.2.1's `ef` opens an embedded file out of the document's `/EmbeddedFiles` name
    /// tree, and that file has no path on this machine: its bytes are the holding document's. What it is given is a name beside the holding document — the directory
    /// §12.7.6.4's import and a save resolve against — made of the last component of the name the
    /// document filed it under, cleaned by [`crate::saving::file_name`] as a saved attachment's is,
    /// because that name is a string the *document* wrote (§7.11.4's `/F` is "a platform-dependent
    /// encoding") and a name that is a path is not followed. A name with no file name in it —
    /// empty, or `..` — is called `embedded file`, which is a choice: no clause says what an
    /// embedded file with no usable name is called. A save from its tab goes through
    /// [`crate::saving::saved`], so it never writes over the container's own update (ADR 4031).
    #[must_use]
    pub fn embedded(
        directory: Option<&std::path::Path>,
        name: &str,
        fragment: Option<String>,
    ) -> Self {
        let single = crate::saving::file_name(name).map_or_else(
            |_refused| std::path::PathBuf::from("embedded file"),
            |cleaned| std::path::PathBuf::from(cleaned.name),
        );
        Self {
            path: directory.map_or_else(|| single.clone(), |directory| directory.join(&single)),
            fragment,
        }
    }
}

/// Whose signature the one at `place` of `document` is, for the title of its tab: the name, once the
/// signatures were checked, and nothing where that says too little to tell two of them apart. With it,
/// whether that signature is known not to fit the file.
#[must_use]
pub fn as_signed(
    viewer: &viewer_core::Viewer,
    document: DocumentId,
    place: usize,
) -> (Option<String>, bool) {
    let signed = viewer
        .facts(document)
        .and_then(|facts| facts.signatures)
        .unwrap_or_default();
    let Some(by) = signed.iter().find(|by| by.place == place) else {
        return (None, true);
    };
    let alone = signed.iter().filter(|other| other.name == by.name).count() == 1;
    let named = by
        .name
        .as_ref()
        .filter(|_| alone)
        .map(crate::message_line::about::named);
    (named, by.fits())
}

/// A document a reader named, on its way to a tab of its own.
///
/// Everything a window needs to answer the events that come back about a document that is not yet
/// in its strip: which name it was opened under, the file (for the sentence, and for §7.6.4.1's
/// second attempt), and its own count of password prompts — the one in the window's fields belongs
/// to the document in front.
#[derive(Debug)]
pub struct Arriving {
    /// The name it is being opened under, handed out by [`Documents::reserve`].
    pub id: DocumentId,
    /// The file and its fragment.
    pub named: Named,
    /// Whether the front is given back once this one has opened, where it was named *behind* the one
    /// showing — a second path on a command line, whose first path is the one the launch was for. To
    /// which is asked as it opens: a person may have chosen another tab meanwhile (ADR 10372).
    pub behind: bool,
    /// §7.6.4.1's prompts, counted for this document.
    pub asking: crate::Asking,
    /// The bytes, where the document is held in memory rather than named on disk — an embedded
    /// file §O.2.1's `ef` opened, whose [`Named::path`] is a name and not a file.
    held: Option<pdf_syntax::FileBytes>,
    /// What the file was supplied to the core for, where it is a file a document named that asked
    /// for §7.6.4.1's password — the document that named it and the purpose, which
    /// [`Arrivals::cancel`] declines it to and under.
    supplied_for: Option<(DocumentId, viewer_core::Purpose)>,
    /// The document whose earlier state this is, and which, where it is one (`doc/questions/A1198`,
    /// ADRs 3992, 11332): opened by `viewer_core::Command::OpenSignedRevision` or
    /// `OpenEarlierState` rather than by `Command::Open`, from the prefix the core holds.
    signed: Option<(DocumentId, Earlier)>,
    /// §7.6.4.1's password, typed while a print held the front: the second attempt is made with it
    /// once the print has ended ([`Arrivals::take_typed`]). Kept here, so that it goes with a
    /// document that will not arrive.
    typed: Option<viewer_core::Secret>,
}

/// Which earlier state of an open document one is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Earlier {
    /// As this signature signed it.
    Signed(usize),
    /// As this save left it.
    Saved(usize),
}

impl Arriving {
    /// The command that opens it, the first time and with §7.6.4.1's `password` after a prompt.
    ///
    /// A signed revision is asked for as one at every attempt: what it was named from is the current
    /// file, and [`Self::bytes`] are that file's (ADR 10043).
    ///
    /// # Errors
    ///
    /// [`Self::bytes`]'s.
    pub fn opening(
        &self,
        password: Option<viewer_core::Secret>,
    ) -> Result<viewer_core::Command, crate::ReadRefusal> {
        let id = self.id;
        match self.signed {
            Some((of, Earlier::Signed(signature))) => {
                return Ok(viewer_core::Command::OpenSignedRevision { id, of, signature });
            }
            Some((of, Earlier::Saved(state))) => {
                return Ok(viewer_core::Command::OpenEarlierState { id, of, state });
            }
            None => {}
        }
        self.bytes().map(|bytes| viewer_core::Command::Open {
            id,
            bytes,
            password,
            fragment: self.named.fragment.clone(),
        })
    }

    /// The bytes to open it from: the ones held, or the file its path names.
    ///
    /// One function for the first open and §7.6.4.1's second attempt, so that a document held in
    /// memory is never looked for on disk under the name it was given.
    ///
    /// # Errors
    ///
    /// [`crate::open_chosen`]'s [`crate::ReadRefusal`], where the path names nothing that can be
    /// opened.
    pub fn bytes(&self) -> Result<pdf_syntax::FileBytes, crate::ReadRefusal> {
        match &self.held {
            Some(bytes) => Ok(bytes.clone()),
            None => crate::open_chosen(&self.named.path),
        }
    }
}

/// One document waiting for a tab: its name, whether it opens behind, the bytes held for it, and
/// the signature whose signed revision it is, where it is one.
type Waiting = (
    Named,
    bool,
    Option<pdf_syntax::FileBytes>,
    Option<(DocumentId, Earlier)>,
);

/// The documents a window has been asked to open beside the one showing, one at a time.
///
/// **One at a time because a document may ask a question on its way in** — §7.6.4.1's password,
/// §12.11.6's requirements at the *ask* level — and a window asking about two documents at once
/// would be asking a person to know which prompt is which. So each waits until the one before it
/// has opened, failed or been declined, and [`Self::start`] is what a window calls at each of those
/// three moments and once after its first frame.
#[derive(Debug, Default)]
pub struct Arrivals {
    /// What is still to be opened, in the order it was named, whether each goes behind, and the
    /// bytes of one held in memory.
    waiting: std::collections::VecDeque<Waiting>,
    /// The one being opened.
    now: Option<Arriving>,
    /// §12.6.4.3's file, under the name held out to `viewer_core::Command::Beside` for it.
    offered: Option<Offered>,
    /// The document that named a file whose password prompt was cancelled, and what for, not yet
    /// declined to the core.
    declining: Option<(DocumentId, viewer_core::Purpose)>,
}

/// A file a document named, supplied to the core under a name held out for it.
///
/// Kept until the core says what became of it: `Event::Opened` under the offered name gives it a
/// tab, `Event::Opened` under the document it was named from makes it that tab's document, and
/// `Event::PasswordRequired` makes it the document being opened, so the prompt and the second
/// attempt are about *it*. The supply it was made for is answered inside one command, so once that
/// command's events have been seen an offer nothing took is spent ([`Arrivals::supplied`]), and no
/// later replacement of the same tab can be mistaken for it (ADRs 1332, 1335).
#[derive(Debug)]
struct Offered {
    /// The name offered.
    id: DocumentId,
    /// The file.
    named: Named,
    /// Its bytes, for the tab and for §7.6.4.1's attempts.
    bytes: pdf_syntax::FileBytes,
    /// The document the action was in — the one a `/NewWindow false` replaces.
    from: DocumentId,
    /// What the file was supplied for.
    purpose: viewer_core::Purpose,
    /// Whether a person is being asked about it, so that the end of the supply does not end it.
    asked: bool,
}

impl Arrivals {
    /// A window with nothing to open.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a document to the end of the queue.
    ///
    /// `behind` is whether the tab in front stays in front once it has opened: `true` for the
    /// command line's later paths, `false` for a file a person has just chosen, who asked to read it.
    pub fn wait(&mut self, named: Named, behind: bool) {
        self.waiting.push_back((named, behind, None, None));
    }

    /// Queues the revision signature `signature` of `of` signed, as a tab of its own named
    /// `named`, in front (`doc/questions/A1198`, ADR 3992). `bytes` are `of`'s own where the
    /// window keeps a tab's file; what is opened is the prefix the core holds.
    pub fn wait_signed(
        &mut self,
        named: Named,
        bytes: Option<pdf_syntax::FileBytes>,
        of: DocumentId,
        signature: usize,
    ) {
        self.waiting
            .push_back((named, false, bytes, Some((of, Earlier::Signed(signature)))));
    }

    /// Queues state `state` of `of`, as [`Self::wait_signed`] does a signed one (ADR 11332).
    pub fn wait_earlier(
        &mut self,
        named: Named,
        bytes: Option<pdf_syntax::FileBytes>,
        of: DocumentId,
        state: usize,
    ) {
        self.waiting
            .push_back((named, false, bytes, Some((of, Earlier::Saved(state)))));
    }

    /// Adds a document held in memory to the end of the queue.
    ///
    /// §O.2.1's `ef`: the fragment asked for the embedded file to be opened, and the document
    /// holding it keeps its own tab rather than being replaced — ISO 32000-2 states no window rule,
    /// and replacing the document a person had open is the one choice that loses something.
    /// `behind` is the holding document's own: an embedded file named by the fragment of a document
    /// in front comes to the front, because a reader following that URI asked to read it, and one
    /// named by a document opened behind stays behind with it.
    pub fn wait_held(&mut self, named: Named, bytes: pdf_syntax::FileBytes, behind: bool) {
        self.waiting.push_back((named, behind, Some(bytes), None));
    }

    /// Holds a name out for a file a document named, and keeps the file beside it.
    ///
    /// The answer is the name to send as `viewer_core::Command::Beside`, before the file is
    /// supplied. The bytes are the file opened again where it lies, which reads nothing but its
    /// length; `read` — what was supplied — is kept instead where that open fails, so the file
    /// the prompt is about is always the one the core was handed. Beside them stand the document
    /// that named the file, which need not be the one in front, and what it is supplied for: a
    /// cancelled prompt declines it to that document and for that purpose ([`Self::cancel`]).
    pub fn offer<T>(
        &mut self,
        documents: &mut Documents<T>,
        path: std::path::PathBuf,
        read: &[u8],
        (asker, purpose): (DocumentId, viewer_core::Purpose),
    ) -> DocumentId {
        let id = documents.reserve();
        let bytes = pdf_syntax::FileBytes::on_disk(&path)
            .unwrap_or_else(|_| pdf_syntax::FileBytes::from(read));
        self.offered = Some(Offered {
            id,
            named: Named::file(path),
            bytes,
            from: asker,
            purpose,
            asked: false,
        });
        id
    }

    /// `Event::PasswordRequired` named a document no arrival was opening: where it is the file
    /// last offered, that file becomes the document being opened, under the name the core asked
    /// about and with the bytes the core was supplied.
    ///
    /// The name is the offered one where the action asked for a window of its own, and the
    /// document the action was in where it did not — `/NewWindow false`'s replacement — so the
    /// second attempt is `viewer_core::Command::Open` under that name either way, from
    /// [`Arriving::bytes`], exactly as for §O.2.1's `ef` (ADR 1332). Answers whether it did: not
    /// for a name the offer does not account for, and not while another document is being opened,
    /// since one prompt stands at a time.
    pub fn locked(&mut self, id: DocumentId) -> bool {
        if self.now.is_some() {
            return false;
        }
        let Some(offered) = self
            .offered
            .take_if(|offered| offered.id == id || offered.from == id)
        else {
            return false;
        };
        self.now = Some(Arriving {
            id,
            named: offered.named,
            behind: false,
            asking: crate::Asking::new(),
            held: Some(offered.bytes),
            supplied_for: Some((offered.from, offered.purpose)),
            signed: None,
            typed: None,
        });
        true
    }

    /// A person cancelled §7.6.4.1's prompt about this name, or ran out of attempts: it settles,
    /// and answers whether anything did.
    ///
    /// Where the name is a file a document named, the core is still holding that file for the
    /// password, and the references a §12.7.8 import made into it are still waiting. What ends
    /// both is `viewer_core::Command::SupplyFor` with no bytes, to the document that named the file
    /// and under the purpose it was supplied for — the file not given after all — which
    /// [`Self::declined`] hands a window to send once it is out of the pump that raised the prompt
    /// (ADR 1345).
    pub fn cancel(&mut self, id: DocumentId) -> bool {
        let Some(arriving) = self.settle(id) else {
            return false;
        };
        self.declining = arriving.supplied_for;
        true
    }

    /// The decline a cancelled prompt owes the core, taken so that it is sent once.
    ///
    /// A window calls it where it starts the next arrival, which each already defers out of the
    /// command loop that is answering events — so the decline is never a command sent from inside
    /// another's events.
    pub fn declined(&mut self) -> Option<viewer_core::Command> {
        self.declining
            .take()
            .map(|(document, purpose)| viewer_core::Command::SupplyFor {
                document,
                purpose,
                bytes: None,
            })
    }

    /// The command the offer was made for has been answered, and every event it caused seen.
    ///
    /// An offer the core took is gone by then — settled, or become the document being opened — so
    /// what is left is one nothing opened under: a declined jump, a named page drawn into the
    /// document that asked for it. Kept, it would name the next replacement of the tab it came
    /// from, which could be a §12.6.4.4 embedded document that is not this file at all.
    ///
    /// One a person is being asked about stays, for the document their answer opens
    /// ([`Self::asked_about`]).
    pub fn supplied(&mut self) {
        self.offered = self.offered.take().filter(|offered| offered.asked);
    }

    /// `Event::Asking` whether a document that has been read may be processed (ISO 32000-2
    /// §12.11.6): where it is the file last offered, the file is kept past the command it was
    /// supplied in, so that a `yes` gives it its tab and a `no` lets it go (ADR 10044).
    pub fn asked_about(&mut self, id: DocumentId) {
        if let Some(offered) = &mut self.offered
            && (offered.id == id || offered.from == id)
        {
            offered.asked = true;
        }
    }

    /// Whether a document is waiting to be opened, which a print standing keeps waiting (ADR
    /// 4363).
    #[must_use]
    pub fn waits(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// Whether [`Self::start`] would start a document that takes the front, which a window asks
    /// before it does: the fields of the one in front are finished with first (ADR 9752).
    #[must_use]
    pub fn next_takes_the_front(&self) -> bool {
        self.now.is_none()
            && self
                .waiting
                .front()
                .is_some_and(|(_, behind, _, _)| !*behind)
    }

    /// Whether the document being opened takes the front, which a window asks before it opens one
    /// again with §7.6.4.1's password: a person went on typing while the prompt stood.
    #[must_use]
    pub fn current_takes_the_front(&self) -> bool {
        self.now.as_ref().is_some_and(|now| !now.behind)
    }

    /// The next document to open, where nothing is being opened and something is waiting.
    ///
    /// Reserves its name from the window's strip, which is what makes the name one no other tab
    /// has or will have.
    pub fn start<T>(&mut self, documents: &mut Documents<T>) -> Option<&Arriving> {
        if self.now.is_some() {
            return None;
        }
        let (named, behind, held, signed) = self.waiting.pop_front()?;
        let arriving = Arriving {
            id: documents.reserve(),
            named,
            behind,
            asking: crate::Asking::new(),
            held,
            supplied_for: None,
            signed,
            typed: None,
        };
        Some(self.now.insert(arriving))
    }

    /// The document being opened, where one is.
    #[must_use]
    pub fn current(&self) -> Option<&Arriving> {
        self.now.as_ref()
    }

    /// Whether this is the name of the document being opened.
    #[must_use]
    pub fn is(&self, id: DocumentId) -> bool {
        self.now.as_ref().is_some_and(|now| now.id == id)
    }

    /// Keeps §7.6.4.1's password for the document being opened until the print that holds the front
    /// has ended (ADRs 4363, 9930).
    pub fn keep_typed(&mut self, password: viewer_core::Secret) {
        if let Some(now) = self.now.as_mut() {
            now.typed = Some(password);
        }
    }

    /// The password [`Self::keep_typed`] kept, taken so that one attempt is made with it.
    pub fn take_typed(&mut self) -> Option<viewer_core::Secret> {
        self.now.as_mut()?.typed.take()
    }

    /// The document being opened, where the name is its name.
    pub fn named_mut(&mut self, id: DocumentId) -> Option<&mut Arriving> {
        self.now.as_mut().filter(|now| now.id == id)
    }

    /// Takes the document being opened out of the queue, where the name is its name — or the
    /// file offered for it, which opened without a prompt: beside, under the offered name, or in
    /// place of the document it was named from, under that document's name.
    ///
    /// The second is Table 203's `/NewWindow false` — "the destination document replaces the
    /// current document in the same window" — and a §12.6.4.7 thread in another file, whose Table
    /// 209 states no window and which this reader shows in place. The tab and a window's fields
    /// become the new file's exactly as after §7.6.4.1's prompt, so one route serves both
    /// (ADR 1335).
    ///
    /// Called when it has opened, when it failed, and when a person declined it; the next one
    /// waiting is then [`Self::start`]'s.
    pub fn settle(&mut self, id: DocumentId) -> Option<Arriving> {
        if self.is(id) {
            return self.now.take();
        }
        let offered = self
            .offered
            .take_if(|offered| offered.id == id || offered.from == id)?;
        Some(Arriving {
            id,
            named: offered.named,
            behind: false,
            asking: crate::Asking::new(),
            held: Some(offered.bytes),
            supplied_for: None,
            signed: None,
            typed: None,
        })
    }
}

/// Whether a window puts §7.6.4.1's prompt up for `Event::PasswordRequired` about this name.
///
/// **The answer decides which bytes the second attempt opens**, which is why three windows ask it
/// here rather than each matching the name for itself. A document on its way to a tab is retried
/// from [`Arriving::bytes`]; a file a document named and this window offered a name for becomes
/// such a document first ([`Arrivals::locked`]); and the window's first document is retried from
/// the window's own fields. A name that is none of the three has no bytes this window could
/// honestly open it from, and reopening the document in front under it would put the wrong file
/// behind the right name (ADR 1332).
pub fn may_ask_about(arrivals: &mut Arrivals, document: DocumentId, first: DocumentId) -> bool {
    arrivals.is(document) || arrivals.locked(document) || document == first
}

/// What a window says instead of a prompt [`may_ask_about`] declined.
#[must_use]
pub fn not_asked(document: DocumentId) -> String {
    format!(
        "a password was asked for document {} while another was being opened, so it was not \
         asked; follow the link again once that one has opened (§7.6.4.1)",
        document.0
    )
}

/// What a window says when a document opens beside the one that was showing.
///
/// Worded once for three windows for [`crate::status`]'s reason: the third copy of a sentence is
/// where two hosts stop agreeing about what they are saying. The count is in it because a person
/// who has just acquired a second tab is owed the fact that they have two.
#[must_use]
pub fn opened_beside(label: &str, open: usize) -> String {
    format!("{label} opened beside — {open} document(s) open")
}

/// What a window says when a tab is closed.
#[must_use]
pub fn closed(label: &str, open: usize) -> String {
    format!("closed {label} — {open} document(s) open")
}

#[cfg(test)]
mod tests {
    /// An outline title laid out on two lines, as `PDF20_AN001-BPC.pdf` states one, is one line of
    /// a caption with both its halves, and a title with no break is the caption it always was
    /// (ADR 1973).
    #[test]
    fn a_caption_is_one_line_whatever_the_outline_title_holds() {
        assert_eq!(
            super::caption(
                2,
                None,
                9,
                Some("PDF 2.0 Application Note 001:  \n Black Point Compensation")
            ),
            "page 3 of 9 — PDF 2.0 Application Note 001: Black Point Compensation"
        );
        assert_eq!(
            super::caption(0, Some("i"), 320, Some("Preface  and  more")),
            "i — page 1 of 320 — Preface  and  more",
            "a title with no break keeps its own spacing"
        );
        assert_eq!(super::caption(0, None, 1, Some("\r\n")), "page 1 of 1");
        assert_eq!(super::one_line("a\u{2028}b\r\nc\u{85}d"), "a b c d");
    }

    use super::{Close, Documents, closed, label, opened_beside};
    use viewer_core::DocumentId;

    /// The focused document's state is the host's and every other document's is parked, which is
    /// the invariant every other method rests on.
    #[test]
    fn exactly_one_document_has_its_state_out_in_the_window() {
        let mut documents = Documents::new(DocumentId(1), "first.pdf".to_owned());
        assert!(documents.is_alone());
        assert_eq!(documents.focused(), DocumentId(1));

        let second = documents.reserve();
        assert_eq!(second, DocumentId(2));
        assert!(documents.add(second, "second.pdf".to_owned(), 22).is_none());
        assert_eq!(documents.len(), 2);
        assert!(!documents.is_alone());
        assert_eq!(
            documents.focused(),
            DocumentId(1),
            "adding a tab does not move the front"
        );

        let mut current = 11;
        assert!(documents.focus(second, &mut current));
        assert_eq!(current, 22, "the window is now holding the second's state");
        assert_eq!(documents.focused(), second);

        assert!(
            !documents.focus(second, &mut current),
            "focusing what is already in front moves nothing"
        );
        assert_eq!(current, 22);
        assert!(!documents.focus(DocumentId(9), &mut current));
        assert_eq!(current, 22, "and a name that is not open leaves it alone");

        assert!(documents.focus(DocumentId(1), &mut current));
        assert_eq!(current, 11, "the first's state came back whole");
    }

    /// A name is handed out once, and a name a host opened for itself is not handed out again.
    #[test]
    fn names_only_ever_increase() {
        let mut documents = Documents::new(DocumentId(0), "a".to_owned());
        assert_eq!(documents.reserve(), DocumentId(1));
        assert_eq!(documents.reserve(), DocumentId(2));
        // A reservation nothing was opened under is skipped rather than reused.
        assert!(documents.add(DocumentId(7), "b".to_owned(), ()).is_none());
        assert_eq!(
            documents.reserve(),
            DocumentId(8),
            "a name opened above the counter pushes it past"
        );
    }

    /// Opening twice under one name relabels rather than adding a second tab, which is
    /// `Command::Open`'s own rule said in a window's vocabulary.
    #[test]
    fn one_name_is_one_tab() {
        let mut documents = Documents::new(DocumentId(1), "a".to_owned());
        assert!(documents.add(DocumentId(2), "b".to_owned(), 2).is_none());
        assert_eq!(documents.add(DocumentId(2), "c".to_owned(), 3), Some(3));
        assert_eq!(documents.len(), 2);
        assert_eq!(documents.iter().last(), Some((DocumentId(2), "c")));
    }

    /// Closing the focused tab hands the window the neighbour's state in the same move.
    #[test]
    fn closing_the_front_tab_puts_its_neighbour_there() {
        let mut documents = Documents::new(DocumentId(1), "a".to_owned());
        documents.add(DocumentId(2), "b".to_owned(), 2);
        documents.add(DocumentId(3), "c".to_owned(), 3);
        let mut current = 1;

        // The tab to the right takes the front.
        match documents.close(DocumentId(1), &mut current) {
            Close::Done { state, focused } => {
                assert_eq!(state, 1, "the closed document's state came back");
                assert_eq!(focused, DocumentId(2));
                assert_eq!(current, 2, "and the window is holding the new front's");
            }
            other => panic!("{other:?}"),
        }

        // A tab that is not in front closes without touching what the window is holding.
        match documents.close(DocumentId(3), &mut current) {
            Close::Done { state, focused } => {
                assert_eq!(state, 3);
                assert_eq!(focused, DocumentId(2));
                assert_eq!(current, 2);
            }
            other => panic!("{other:?}"),
        }

        assert!(matches!(
            documents.close(DocumentId(2), &mut current),
            Close::Last
        ));
        assert!(matches!(
            documents.close(DocumentId(9), &mut current),
            Close::Unknown
        ));
    }

    /// Closing the last tab in the strip falls back to the one on its left.
    #[test]
    fn closing_the_rightmost_tab_falls_back_leftwards() {
        let mut documents = Documents::new(DocumentId(1), "a".to_owned());
        documents.add(DocumentId(2), "b".to_owned(), 2);
        let mut current = 1;
        assert!(documents.focus(DocumentId(2), &mut current));
        match documents.close(DocumentId(2), &mut current) {
            Close::Done { state, focused } => {
                assert_eq!(state, 2);
                assert_eq!(focused, DocumentId(1));
                assert_eq!(current, 1);
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(documents.focused_index(), 0);
    }

    /// The next document wraps, because a strip of tabs has two ends and no clause states one.
    #[test]
    fn the_next_document_wraps_round() {
        let mut documents = Documents::new(DocumentId(1), "a".to_owned());
        assert_eq!(
            documents.next_id(),
            DocumentId(1),
            "one document is its own next"
        );
        documents.add(DocumentId(2), "b".to_owned(), ());
        assert_eq!(documents.next_id(), DocumentId(2));
        let mut current = ();
        documents.focus(DocumentId(2), &mut current);
        assert_eq!(documents.next_id(), DocumentId(1));
    }

    /// Table 349's `/Title` is what a tab says where the document states one it can show.
    ///
    /// §14.3.3's own EXAMPLE is the second case: its document information dictionary holds "just
    /// the creation and last modification date", and its title is in the metadata stream only —
    /// so the tab is the file's name, and a reader that read `dc:title` for the strip would have
    /// written a different function.
    #[test]
    fn a_tab_says_the_documents_title_and_otherwise_its_file_name() {
        use pdf_model::metadata::Information;
        let path = std::path::Path::new("/tmp/a/report.pdf");
        let stated = Information {
            title: Some("Annual report 2014".to_owned()),
            ..Information::default()
        };
        assert_eq!(super::titled(&stated, path), "Annual report 2014");
        // As it was once it has the same title, and its tab has to be told from the first.
        let once = super::Named::earlier_state(path, 2).path;
        assert_eq!(
            super::titled(&stated, &once),
            "report.pdf in state 2 (read-only)"
        );

        let example = Information {
            created: Some("D:20140314124211+01'00".to_owned()),
            modified: Some("D:20140924212303+02'00".to_owned()),
            ..Information::default()
        };
        assert_eq!(super::titled(&example, path), "report.pdf");

        for nothing in ["", "   "] {
            let blank = Information {
                title: Some(nothing.to_owned()),
                ..Information::default()
            };
            assert_eq!(
                super::titled(&blank, path),
                "report.pdf",
                "a title with nothing to read on it is not a name for a tab"
            );
        }
    }

    /// §12.2's `/DisplayDocTitle` names XMP's `dc:title`; `/Info /Title` stands where the stream
    /// states none, or could not be read; and a blank title is no answer (ADR 1429).
    #[test]
    fn a_title_bar_takes_dc_title_first_and_the_information_title_after() {
        use pdf_model::metadata::Information;
        let information = Information {
            title: Some("Info title".to_owned()),
            ..Information::default()
        };
        let packet = br#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title><rdf:Alt><rdf:li xml:lang="x-default">XMP title</rdf:li></rdf:Alt></dc:title></rdf:Description></rdf:RDF></x:xmpmeta>"#;
        let stated = pdf_model::xmp::Xmp::parse(packet);
        assert!(stated.is_ok(), "the packet parses: {stated:?}");
        assert_eq!(
            super::document_title(&information, Some(&stated)).as_deref(),
            Some("XMP title")
        );
        assert_eq!(
            super::document_title(&information, None).as_deref(),
            Some("Info title"),
            "no metadata stream"
        );
        let refused = pdf_model::xmp::Xmp::parse(b"<not xmp");
        assert!(refused.is_err());
        assert_eq!(
            super::document_title(&information, Some(&refused)).as_deref(),
            Some("Info title"),
            "a stream this reader refused"
        );
        let blank = Information {
            title: Some("  ".to_owned()),
            ..Information::default()
        };
        assert_eq!(super::document_title(&blank, None), None);
    }

    /// A `/Title`, a label or a section holding a bidirectional override reaches the title bar
    /// with the override written as its escape, so it cannot reverse what the bar shows
    /// (review 2501-I04, ADR 4040).
    #[test]
    fn a_title_bar_escapes_the_documents_bidirectional_controls() {
        use pdf_model::metadata::Information;
        let information = Information {
            title: Some("a\u{202E}b".to_owned()),
            ..Information::default()
        };
        let shown = super::document_title(&information, None).expect("a title is stated");
        assert!(!shown.chars().any(crate::untrusted::escaped), "{shown:?}");
        assert!(shown.starts_with('a') && shown.ends_with('b'), "{shown:?}");
        let caption = super::caption(0, Some("i\u{2066}v"), 3, Some("x\u{200F}y"));
        assert!(
            !caption.chars().any(crate::untrusted::escaped),
            "{caption:?}"
        );
    }

    /// A file of what was signed is called after the document and who signed it, and is a PDF file by its
    /// name.
    #[test]
    fn a_version_saved_is_named_after_who_signed_it() {
        let path = std::path::Path::new("/letters/the contract.pdf");
        let shown = super::Named::signed_revision(path, "Anna Berg", true).path;
        let name = super::as_it_was_once(&shown);
        assert_eq!(name, "the contract as Anna Berg signed it.pdf");
    }

    /// A signed revision's tab name is one file name in the document's directory whatever the
    /// signer's `/Name` holds: no separator of either kind, no NUL, at most a file name's length
    /// (review 2501-I05, ADR 9050).
    #[test]
    fn a_signed_revisions_name_stays_in_the_documents_directory() {
        use super::Named;
        let named = Named::signed_revision(
            std::path::Path::new("/d/x.pdf"),
            "signature 1 by \\..\\..\\x/../y\0z",
            true,
        );
        assert_eq!(named.path.parent(), Some(std::path::Path::new("/d")));
        let name = named
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a UTF-8 file name");
        assert!(!name.contains(['/', '\\', '\0']), "{name:?}");
        assert!(name.starts_with("x.pdf as signature 1 by "), "{name:?}");
        let long = Named::signed_revision(
            std::path::Path::new("/d/x.pdf"),
            &format!("signature 1 by {}", "é".repeat(400)),
            true,
        );
        let name = long.path.file_name().expect("a file name");
        assert!(name.len() <= crate::saving::NAME_BYTES, "{}", name.len());
        assert_eq!(long.path.parent(), Some(std::path::Path::new("/d")));
    }

    /// A fragment is split off a command-line word, undecoded, unless the whole word is a file.
    #[test]
    fn a_fragment_is_split_off_a_path_that_does_not_exist_whole() {
        use super::Named;
        let read = Named::from_argument(std::ffi::OsStr::new("doc/x.pdf#nameddest=A%26B"));
        assert_eq!(read.path, std::path::PathBuf::from("doc/x.pdf"));
        assert_eq!(read.fragment.as_deref(), Some("nameddest=A%26B"));
        let bare = Named::from_argument(std::ffi::OsStr::new("#page=2"));
        assert_eq!(bare, Named::file(std::path::PathBuf::from("#page=2")));

        let directory = std::env::temp_dir().join(format!("named-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a scratch directory");
        let odd = directory.join("a#b.pdf");
        std::fs::write(&odd, b"%PDF-2.0").expect("a scratch file");
        assert_eq!(
            Named::from_argument(odd.as_os_str()),
            Named::file(odd.clone()),
            "a file whose name has a # in it is that file"
        );
        std::fs::remove_dir_all(&directory).expect("scratch removed");
    }

    /// Documents are opened one at a time, each under a name nobody else has.
    #[test]
    fn documents_named_beside_arrive_one_at_a_time() {
        use super::{Arrivals, Named};
        let mut documents: Documents<()> = Documents::new(DocumentId(1), "first.pdf".to_owned());
        let mut arrivals = Arrivals::new();
        assert!(arrivals.start(&mut documents).is_none(), "nothing waits");
        arrivals.wait(Named::file("b.pdf".into()), true);
        arrivals.wait(Named::file("c.pdf".into()), false);

        let first = arrivals.start(&mut documents).map(|a| (a.id, a.behind));
        assert_eq!(first, Some((DocumentId(2), true)));
        assert!(
            arrivals.start(&mut documents).is_none(),
            "a second does not start while the first is on its way"
        );
        assert!(arrivals.is(DocumentId(2)));
        assert!(arrivals.settle(DocumentId(9)).is_none(), "not its name");
        assert!(arrivals.settle(DocumentId(2)).is_some());

        let second = arrivals.start(&mut documents).map(|a| (a.id, a.behind));
        assert_eq!(
            second,
            Some((DocumentId(3), false)),
            "a chosen file is not put behind: the person asked to read it"
        );
    }

    /// A tab says the file's name and the sentences name the count.
    #[test]
    fn the_wording_names_the_file_and_how_many_are_open() {
        assert_eq!(
            label(std::path::Path::new("/tmp/a/report.pdf")),
            "report.pdf"
        );
        assert_eq!(label(std::path::Path::new("report.pdf")), "report.pdf");
        assert!(opened_beside("b.pdf", 2).contains("b.pdf"));
        assert!(opened_beside("b.pdf", 2).contains('2'));
        assert!(closed("b.pdf", 1).contains("closed b.pdf"));
    }

    /// §O.2.1's `ef` opens an embedded file out of the `/EmbeddedFiles` name tree, and that file
    /// has no path: it is opened from the bytes it came out
    /// in, the first time and on §7.6.4.1's second attempt, and never looked for on disk under the
    /// name it is given.
    #[test]
    fn an_embedded_document_opens_from_its_bytes_under_a_name_beside_its_holder() {
        let mut documents: Documents<()> = Documents::new(DocumentId(1), "holder.pdf".to_owned());
        let mut arrivals = super::Arrivals::new();
        let named = super::Named::embedded(
            Some(std::path::Path::new("/nowhere")),
            "../../etc/destination-doc.pdf",
            Some("page=3".to_owned()),
        );
        assert_eq!(
            named.path,
            std::path::Path::new("/nowhere/destination-doc.pdf"),
            "the document's own name, its last component only, beside the holder"
        );
        assert_eq!(label(&named.path), "destination-doc.pdf");
        arrivals.wait_held(
            named,
            pdf_syntax::FileBytes::from(b"%PDF-2.0\n".to_vec()),
            false,
        );

        let Some(arriving) = arrivals.start(&mut documents) else {
            panic!("the held document starts");
        };
        assert_eq!(arriving.id, DocumentId(2));
        assert!(!arriving.behind, "it comes to the front");
        assert_eq!(arriving.named.fragment.as_deref(), Some("page=3"));
        for attempt in ["first", "second"] {
            let Ok(bytes) = arriving.bytes() else {
                panic!("{attempt}: the held bytes, and no file under /nowhere is asked for");
            };
            assert_eq!(bytes.read(0..5).as_ref(), b"%PDF-", "{attempt}");
        }

        let unnamed = super::Named::embedded(None, "..", None);
        assert_eq!(
            unnamed.path,
            std::path::Path::new("embedded file"),
            "a name with no last component is given one"
        );
    }

    /// §12.6.4.3's file that asks for §7.6.4.1's password is retried as itself: the same name the
    /// core asked about, the same file and the same bytes the core was supplied — never the
    /// document in front, which is the one a window's own second attempt reopens (ADR 1332).
    #[test]
    fn a_remote_document_refused_for_a_password_is_retried_as_itself() {
        let directory = std::env::temp_dir().join(format!("locked-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("scratch directory");
        let path = directory.join("second.pdf");
        std::fs::write(&path, b"%PDF-1.7 second").expect("scratch file");

        for beside in [true, false] {
            let mut documents: Documents<()> =
                Documents::new(DocumentId(0), "first.pdf".to_owned());
            let mut arrivals = super::Arrivals::new();
            let offered = arrivals.offer(
                &mut documents,
                path.clone(),
                b"%PDF-1.7 second",
                (DocumentId(0), viewer_core::Purpose::RemoteDocument),
            );
            assert_ne!(offered, DocumentId(0), "a name of its own");
            let asked = if beside { offered } else { DocumentId(0) };
            assert!(
                !arrivals.locked(DocumentId(7)),
                "a name the offer does not account for"
            );
            assert!(arrivals.locked(asked), "beside: {beside}");
            let Some(arriving) = arrivals.current() else {
                panic!("the offered file is the one being opened");
            };
            assert_eq!(arriving.id, asked, "the name the core asked about");
            assert_eq!(arriving.named, super::Named::file(path.clone()));
            for attempt in ["first", "second"] {
                let Ok(bytes) = arriving.bytes() else {
                    panic!("{attempt}: its own bytes");
                };
                assert_eq!(bytes.read(0..15).as_ref(), b"%PDF-1.7 second", "{attempt}");
            }
            assert!(
                !arrivals.locked(asked),
                "one prompt at a time, and the offer is spent"
            );
            assert!(arrivals.settle(asked).is_some());
        }

        // Opened without a prompt: the offer settles under its own name, once.
        let mut documents: Documents<()> = Documents::new(DocumentId(0), "first.pdf".to_owned());
        let mut arrivals = super::Arrivals::new();
        let offered = arrivals.offer(
            &mut documents,
            path.clone(),
            b"",
            (DocumentId(0), viewer_core::Purpose::RemoteDocument),
        );
        assert!(
            arrivals.settle(DocumentId(5)).is_none(),
            "a name that is neither the offer nor its source"
        );
        let Some(arriving) = arrivals.settle(offered) else {
            panic!("the offered file opened under its name");
        };
        assert_eq!(arriving.named.path, path);
        assert!(arrivals.settle(offered).is_none(), "and only once");
        std::fs::remove_dir_all(&directory).expect("scratch removed");
    }

    /// Table 203's `/NewWindow false` without a prompt: "the destination document replaces the
    /// current document in the same window", so `Event::Opened` comes back under the source's
    /// name and the offer is what says which file that now is — the tab's label and a window's
    /// path follow it. The named wrong answers: the source keeping its old file's name, and an
    /// offer nothing took naming a later replacement of the same tab (ADR 1335).
    #[test]
    fn a_replacement_without_a_prompt_is_the_offered_file() {
        let path = std::path::PathBuf::from("/documents/second.pdf");
        let mut documents: Documents<()> = Documents::new(DocumentId(0), "first.pdf".to_owned());
        let mut arrivals = super::Arrivals::new();
        arrivals.offer(
            &mut documents,
            path.clone(),
            b"%PDF-1.7 second",
            (DocumentId(0), viewer_core::Purpose::RemoteDocument),
        );
        let Some(arriving) = arrivals.settle(DocumentId(0)) else {
            panic!("the source's own name opened, and it is the offered file");
        };
        assert_eq!(arriving.id, DocumentId(0), "the tab it replaces");
        assert_eq!(arriving.named.path, path, "the file the tab now shows");
        assert!(
            arrivals.settle(DocumentId(0)).is_none(),
            "a second replacement of the tab is not this file"
        );

        // An offer the supply did not take is spent once its command is answered.
        arrivals.offer(
            &mut documents,
            path,
            b"%PDF-1.7 second",
            (DocumentId(0), viewer_core::Purpose::RemoteDocument),
        );
        arrivals.supplied();
        assert!(
            arrivals.settle(DocumentId(0)).is_none(),
            "an embedded document replacing the tab later is not the declined file"
        );
        assert!(
            !arrivals.locked(DocumentId(0)),
            "nor is a later prompt about it"
        );
    }

    /// A file §12.11.6 has a person asked about outlives the command it was supplied in, so that the
    /// document a `yes` opens is that file and gets its tab; a `no` lets it go (ADR 10044).
    #[test]
    fn a_file_a_person_is_asked_about_is_kept_for_the_answer() {
        let path = std::path::PathBuf::from("/documents/second.pdf");
        for beside in [true, false] {
            let mut documents: Documents<()> =
                Documents::new(DocumentId(0), "first.pdf".to_owned());
            let mut arrivals = super::Arrivals::new();
            let offered = arrivals.offer(
                &mut documents,
                path.clone(),
                b"%PDF-1.7 second",
                (DocumentId(0), viewer_core::Purpose::RemoteDocument),
            );
            let asked = if beside { offered } else { DocumentId(0) };
            arrivals.asked_about(asked);
            arrivals.supplied();
            let Some(arriving) = arrivals.settle(asked) else {
                panic!("beside: {beside}: the document the answer opened is the offered file");
            };
            assert_eq!(arriving.named.path, path);
            assert!(arrivals.settle(asked).is_none(), "and only once");

            arrivals.offer(
                &mut documents,
                path.clone(),
                b"%PDF-1.7 second",
                (DocumentId(0), viewer_core::Purpose::RemoteDocument),
            );
            arrivals.asked_about(DocumentId(7));
            arrivals.supplied();
            assert!(
                arrivals.settle(DocumentId(0)).is_none(),
                "a question about another document keeps nothing"
            );
        }
    }

    /// A signed revision is asked for as one at both attempts: the bytes beside it are the current
    /// file's, and opened under the signature's title they would show what was not signed
    /// (ADR 10043).
    #[test]
    fn a_signed_revision_is_never_opened_from_the_current_files_bytes() {
        let mut documents: Documents<()> = Documents::new(DocumentId(0), "first.pdf".to_owned());
        let mut arrivals = super::Arrivals::new();
        arrivals.wait_signed(
            super::Named::file("first.pdf as signed".into()),
            Some(b"%PDF-1.7 with later changes".to_vec().into()),
            DocumentId(0),
            3,
        );
        let Some(arriving) = arrivals.start(&mut documents) else {
            panic!("the view is the next one opened");
        };
        for password in [None, Some("reader".to_owned().into())] {
            assert!(matches!(
                arriving.opening(password),
                Ok(viewer_core::Command::OpenSignedRevision {
                    of: DocumentId(0),
                    signature: 3,
                    ..
                })
            ));
        }
    }

    /// A prompt a person cancels about a file a document named owes the core a decline under the
    /// purpose the file was supplied for, once; a prompt about a document a reader named owes
    /// nothing, because the core holds nothing for it. The named wrong answers: the core's hold and
    /// a named page's references left waiting, a decline under the wrong purpose, and one sent
    /// twice (ADR 1345).
    #[test]
    fn a_cancelled_prompt_about_a_named_file_declines_it_under_its_purpose() {
        let path = std::path::PathBuf::from("/documents/library.pdf");
        let mut documents: Documents<()> = Documents::new(DocumentId(0), "form.pdf".to_owned());
        let mut arrivals = super::Arrivals::new();
        // Named by a document whose tab is behind the one in front.
        let offered = arrivals.offer(
            &mut documents,
            path,
            b"%PDF-1.7 library",
            (DocumentId(7), viewer_core::Purpose::NamedPage),
        );
        assert!(arrivals.locked(offered), "the prompt is about the offer");
        assert!(
            arrivals.declined().is_none(),
            "nothing is owed before the cancel"
        );
        assert!(arrivals.cancel(offered), "the arrival settles");
        assert!(
            matches!(
                arrivals.declined(),
                Some(viewer_core::Command::SupplyFor {
                    document: DocumentId(7),
                    purpose: viewer_core::Purpose::NamedPage,
                    bytes: None,
                })
            ),
            "the file is declined to the document that named it, under its purpose"
        );
        assert!(arrivals.declined().is_none(), "and only once");

        // A document a reader named is settled and nothing is declined.
        arrivals.wait(super::Named::file("/documents/other.pdf".into()), false);
        let Some(id) = arrivals.start(&mut documents).map(|arriving| arriving.id) else {
            panic!("the named document is the one being opened");
        };
        assert!(arrivals.cancel(id));
        assert!(arrivals.declined().is_none());
    }
}
