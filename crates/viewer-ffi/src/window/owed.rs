//! What a window owes its host since the host last asked: `quorra_owed *`, an owned batch the
//! caller reads with indexed accessors and frees, in the shape every other batch in this ABI has
//! (ADR 0247 section 2, ADR 2088).
//!
//! **The batch is the window's half of [`viewer_host::native_window::NativeWindow`]'s required
//! methods**: each method a toolkit answers its own way — a sentence for the status line, the page
//! area drawn again, the title, §7.6.4.1's prompt, the one question at `CLAUDE.md`'s *ask* level,
//! the clipboard — leaves one record here, and the caller acts on the records after the call that
//! produced them returns. Nothing calls back into the caller, so nothing the caller does in answer
//! can reach the window while the window is still borrowed.

use viewer_core::DocumentId;

use super::repainted::Repainted;

/// What one record asks of the host: `QUORRA_OWED_*`.
///
/// **Numbered by this ABI and counted**, as an event kind is: a caller switches on the number, a
/// kind it does not know is named by `quorra_owed_kind_name`, and `QUORRA_OWED_KIND_COUNT` against
/// `quorra_owed_kind_count` says at startup that one was added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum OwedKind {
    /// A sentence for where the person reads them: `quorra_owed_text`.
    Said = 0,
    /// The page area is to be drawn again from `quorra_window_frame_count` and its frames, as far
    /// as `quorra_owed_repaint` says it changed (ADR 2168).
    Repaint = 1,
    /// The title bar is to say `quorra_owed_text`.
    Title = 2,
    /// §7.6.4.1's prompt for `quorra_owed_document`, worded as `quorra_owed_text` (the question,
    /// a line feed, then the attempt counted); answered with `quorra_window_password`.
    Password = 3,
    /// The one question at `CLAUDE.md`'s *ask* level, worded as `quorra_owed_text` (the reasons,
    /// an empty line, then the choice) and numbered by `quorra_owed_question`; answered with
    /// `quorra_window_answer_question`.
    Question = 4,
    /// `quorra_owed_text` is to be put on the platform's clipboard.
    Clipboard = 5,
    /// `app.beep`: the display's one system sound.
    Beep = 6,
    /// The panels are to be built again: another document is in front, or the files or the outline
    /// they list moved.
    Panels = 7,
    /// Read effective chrome and apply the optional one-shot `quorra_owed_chrome_panel` request.
    Chrome = 8,
    /// Table 147's `/FitWindow` or `/CenterWindow` is owed at this frame.
    Place = 9,
    /// Controls placed over the page are to be rebuilt from `quorra_window_fields_read` rather
    /// than moved: those `quorra_owed_control_remade` names, so that a control a person is typing
    /// into keeps the keyboard while it stays (ADR 9750).
    Controls = 10,
    /// §12.5.6.14's open popup windows changed, or one moved: `quorra_window_popups_read`.
    Popups = 11,
    /// The strip of open documents changed — one added, one closed, or the one in front moved:
    /// `quorra_window_document_count` and the calls beside it.
    Strip = 12,
    /// ISO 19005's chooser: `quorra_owed_text` is its title, a line feed, and what it says under
    /// the title; `quorra_owed_archive` the target and the profile it starts on, as indices into
    /// `quorra_archive_target`'s list and `quorra_archive_profile`'s; answered with
    /// `quorra_window_archive` (ADRs 1966, 2121).
    Archive = 13,
    /// A script's `app.alert` or `app.response` for `quorra_owed_document`: `quorra_owed_text` is
    /// the dialogue's title, `quorra_owed_script_question` and `quorra_owed_script_text` the rest;
    /// answered with `quorra_window_answer_script` (ADRs 1628, 2121).
    Script = 14,
    /// The script question for `quorra_owed_document` was withdrawn unanswered: its dialogue is to
    /// close, and an answer reaches nothing (ADR 1643).
    ScriptWithdrawn = 15,
    /// §7.6.4.2's bit 3 let a print through: `quorra_owed_print` gives the pages and whether bit 12
    /// limits the quality, `quorra_owed_text` the sentence; ended with `quorra_window_print_finish`
    /// whether the job ran or the person cancelled (ADRs 1180, 2121).
    Print = 16,
    /// A choice field's drop-down list is to be displayed now: `quorra_owed_text` is the field's
    /// fully qualified name, and `quorra_window_opened_list` is called once the list is shown or
    /// could not be (XFA 3.3 page 392; ADR 2791).
    ListOpens = 17,
    /// A file to hand to the platform's own opener — a media clip this window wrote, a media file
    /// beside the document, or §12.6.4.6's launched document — the level or the person having let
    /// it through: `quorra_owed_text` is its path, and `quorra_window_open_failed` is called where
    /// the opener answers that it did not open it (ADR 3217).
    OpenFile = 18,
    /// §7.11.5's URL of a media clip, or §12.6.4.8's resolved URI of a link the level or the
    /// person let through, to hand to the platform's opener for its scheme: `quorra_owed_text` is
    /// the URL, and `quorra_window_open_failed` is called where it was not opened (ADRs 3217,
    /// 3280).
    OpenUri = 19,
    /// The preferences dialogue: `quorra_owed_text` is the annotation author's entry, a line
    /// feed, the memo budget's in mebibytes, a line feed, and the language the reader types in —
    /// a BCP 47 tag, empty for none — and `quorra_window_preferences_typing` is the answer, or
    /// `quorra_window_preferences` for a dialogue of the first two entries (ADRs 4191, 4991, 5039).
    Preferences = 20,
    /// The save chooser a refused update offers: `quorra_owed_text` is the default answer's
    /// label, a line feed, the revision 6 answer's label, a line feed, and what it says — the
    /// refusal, what each copy is and where it goes. `quorra_window_fresh_copy` is the default
    /// answer, the copy under the document's own handler, and
    /// `quorra_window_fresh_copy_revision6` the other; a chooser declined or closed answers
    /// nothing (ADRs 4219 and 4331).
    FreshCopy = 21,
    /// The language question, put once at the first save that would state the language the person
    /// types in, the save held until it is answered: `quorra_owed_text` is the title, a line feed,
    /// what it asks, a line feed, the entry's starting text — the platform's reading, or the answer
    /// a tag of the wrong shape sent back — a line feed, and why it was sent back, empty the first
    /// time. `quorra_window_typing_language` is the answer: a tag, the empty text for none, or null
    /// where the question was closed (ADR 5125). Where the starting text and the reason are both
    /// empty the library read nothing, and a host whose platform states the input language
    /// elsewhere starts the entry on its own reading — on Windows, the window thread's keyboard
    /// layout, which the library does not read (ADR 5181).
    TypingLanguage = 22,
    /// §12.5.6.6's editor, on a free text annotation the person has just drawn or pressed on to
    /// type into again: `quorra_owed_text` is what it says now, and `quorra_window_set_free_text`
    /// is the answer — what it says next, or null where the editor was closed (ADRs 4148, 8430).
    FreeText = 23,
    /// The window is to be closed and freed: the person answered that work in no file is not to
    /// be saved, to the question `quorra_window_closing` or `quorra_window_close_document` owed
    /// (ADR 10054).
    Close = 24,
    /// Another window of this person's changed a setting: a list of settings that is up is read again,
    /// `quorra_window_list_again` (ADR 11347).
    Settings = 25,
    /// The box of a note came, went, says something else or stands elsewhere:
    /// `quorra_window_note_box_read` (ADR 11421).
    NoteBox = 26,
    /// The bar at the marked words comes, goes or is given the keyboard, `quorra_owed_marked_bar`
    /// says which (ADR 11421).
    MarkedBar = 27,
    /// The list of comments has something else to say, `quorra_window_comments_read` (ADR 11422).
    Comments = 28,
    /// A person who wants their files remembered opened the one at `quorra_owed_text`, whose first page
    /// is up: for the list of files the caller's system keeps, if it keeps one (ADR 11444).
    FileOpened = 29,
    /// The file at `quorra_owed_text` is to be gone from that list.
    FileForgotten = 30,
    /// The strip beside the page that says who signed, or what is drawn over the page for it, is another:
    /// `quorra_window_signature_strip_read` (ADR 11471).
    Signatures = 31,
    /// The finds have something else to say, the number beside the words among them:
    /// `quorra_window_find_standing` and `quorra_window_finds_read` (ADR 11513).
    Finds = 32,
    /// The dialogue of *Make Smaller…* came, went or says something else (ADR 11588).
    Smaller = 33,
    /// A file this window wrote is to be shown where it lies: `quorra_owed_text` is its path. Owed, as the
    /// two after it, only to a caller that said it can, `quorra_window_hands` (ADR 11659).
    ShowFile = 34,
    /// A file this window wrote is to go to the person's program for mail, by its path.
    SendFile = 35,
    /// An errand begins with the file at `quorra_owed_text`, beside this window: `quorra_owed_errand` is
    /// which.
    BeginErrand = 36,
}

impl OwedKind {
    /// How many kinds this build defines: `QUORRA_OWED_KIND_COUNT`.
    pub const COUNT: u32 = 37;

    /// The number the header declares, as C sees it.
    #[must_use]
    pub const fn code(self) -> u32 {
        self as u32
    }

    /// The kind a number names, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Said,
            1 => Self::Repaint,
            2 => Self::Title,
            3 => Self::Password,
            4 => Self::Question,
            5 => Self::Clipboard,
            6 => Self::Beep,
            7 => Self::Panels,
            8 => Self::Chrome,
            9 => Self::Place,
            10 => Self::Controls,
            11 => Self::Popups,
            12 => Self::Strip,
            13 => Self::Archive,
            14 => Self::Script,
            15 => Self::ScriptWithdrawn,
            16 => Self::Print,
            17 => Self::ListOpens,
            18 => Self::OpenFile,
            19 => Self::OpenUri,
            20 => Self::Preferences,
            21 => Self::FreshCopy,
            22 => Self::TypingLanguage,
            23 => Self::FreeText,
            24 => Self::Close,
            25 => Self::Settings,
            26 => Self::NoteBox,
            27 => Self::MarkedBar,
            28 => Self::Comments,
            29 => Self::FileOpened,
            30 => Self::FileForgotten,
            31 => Self::Signatures,
            32 => Self::Finds,
            33 => Self::Smaller,
            34 => Self::ShowFile,
            35 => Self::SendFile,
            36 => Self::BeginErrand,
            _ => return None,
        })
    }

    /// The kind's name, NUL-terminated for `quorra_owed_kind_name`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Said => "said\0",
            Self::Repaint => "repaint\0",
            Self::Title => "title\0",
            Self::Password => "password\0",
            Self::Question => "question\0",
            Self::Clipboard => "clipboard\0",
            Self::Beep => "beep\0",
            Self::Panels => "panels\0",
            Self::Chrome => "chrome\0",
            Self::Place => "place\0",
            Self::Controls => "controls\0",
            Self::Popups => "popups\0",
            Self::Strip => "strip\0",
            Self::Archive => "archive\0",
            Self::Script => "script\0",
            Self::ScriptWithdrawn => "script withdrawn\0",
            Self::Print => "print\0",
            Self::ListOpens => "list opens\0",
            Self::OpenFile => "open file\0",
            Self::OpenUri => "open uri\0",
            Self::Preferences => "preferences\0",
            Self::FreshCopy => "fresh-copy\0",
            Self::TypingLanguage => "typing language\0",
            Self::FreeText => "free text\0",
            Self::Close => "close\0",
            Self::Settings => "settings\0",
            Self::NoteBox => "note box\0",
            Self::Signatures => "signatures\0",
            Self::MarkedBar => "marked bar\0",
            Self::Comments => "comments\0",
            Self::Finds => "finds\0",
            Self::Smaller => "smaller\0",
            Self::ShowFile => "show file\0",
            Self::SendFile => "send file\0",
            Self::BeginErrand => "begin errand\0",
            Self::FileOpened => "file opened\0",
            Self::FileForgotten => "file forgotten\0",
        }
    }
}

/// One thing the window owes its host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Owed {
    /// A sentence for the status line.
    Said(String),
    /// The page area drawn again, and what of it changed.
    Repaint(Repainted),
    /// The title bar's text.
    Title(String),
    /// §7.6.4.1's prompt, about one document.
    Password {
        /// The document the prompt is about.
        document: DocumentId,
        /// What the prompt says.
        words: String,
    },
    /// The one question at the *ask* level.
    Question {
        /// The number the answer names it by (ADR 9741).
        number: u64,
        /// What the dialogue is called (ADR 9793).
        title: &'static str,
        /// What its two buttons say.
        answers: viewer_host::restriction::Answers,
        /// What it says.
        text: String,
    },
    /// Text for the clipboard.
    Clipboard(String),
    /// The system sound.
    Beep,
    /// Which of the panels are built again, in [`crate::TABS`]'s order.
    Panels([bool; crate::TABS.len()]),
    /// The chrome as Table 29 and §12.2 now permit it.
    Chrome(Option<i32>),
    /// Table 147's placement.
    Place,
    /// The controls over the page, and whether each of them is rebuilt: every one where the set is
    /// another page's or another file's, and none where a field holds another value or a change that
    /// waited is made or given up, and the values are to be read again.
    Controls(Vec<bool>),
    /// The popups rebuilt.
    Popups,
    /// The strip of open documents read again.
    Strip,
    /// ISO 19005's chooser, on the target and the profile it starts on.
    Archive {
        /// Which of `pdf_archive::Target::ALL` it starts on.
        target: usize,
        /// Which of the shipped profiles it starts on.
        profile: usize,
        /// Its title, a line feed, and what it says under the title.
        words: String,
    },
    /// A script's question.
    Script {
        /// The document whose script asks.
        document: DocumentId,
        /// The dialogue's title, naming that document.
        title: String,
        /// What the script asked.
        question: viewer_core::ScriptQuestion,
    },
    /// A script's question withdrawn.
    ScriptWithdrawn {
        /// The document whose question it was.
        document: DocumentId,
    },
    /// A print let through.
    Print {
        /// How many pages the document has.
        pages: usize,
        /// Whether §7.6.4.2's bit 12 limits the quality.
        degraded: bool,
        /// §12.2's `/Enforce` where the reader's level holds it: the document's `/PrintScaling`,
        /// which the caller's dialogue keeps (ADR 2908). `None` leaves the scaling the reader's.
        held: Option<pdf_model::viewer_preferences::PrintScaling>,
        /// What the window says about it.
        words: String,
    },
    /// A drop-down list granted, by its field's fully qualified name as the field tree links it,
    /// written out only into a caller's room by `quorra_owed_text` (ADR 4933).
    ListOpens(pdf_model::view::QualifiedName),
    /// A file for the platform's opener, by its path.
    OpenFile(String),
    /// A URL for the platform's opener.
    OpenUri(String),
    /// The preferences dialogue's two entries, a line feed between them.
    Preferences(String),
    /// The save chooser's words.
    FreshCopy(String),
    /// The language question's words.
    TypingLanguage(String),
    /// The free text editor, on what the annotation says now.
    FreeText(String),
    /// The window closed by its caller.
    Close,
    /// The settings read again.
    Settings,
    /// The box of a note read again.
    NoteBox,
    /// See [`OwedKind::Signatures`].
    Signatures,
    /// What becomes of the bar at the marked words.
    MarkedBar(super::noting::BarKind),
    /// The list of comments read again.
    Comments,
    /// The finds read again.
    Finds,
    /// The dialogue of *Make Smaller…* is another.
    Smaller,
    /// A file for the list the caller's system keeps.
    FileOpened(String),
    /// A file to be gone from it.
    FileForgotten(String),
    /// A file to be shown where it lies.
    ShowFile(String),
    /// A file for the program for mail.
    SendFile(String),
    /// An errand, as its place in `Errand::ALL`, and the file it begins with.
    BeginErrand(usize, String),
}

impl Owed {
    /// Which kind of record this is.
    #[must_use]
    pub(crate) const fn kind(&self) -> OwedKind {
        match self {
            Self::Said(_) => OwedKind::Said,
            Self::Repaint(_) => OwedKind::Repaint,
            Self::Title(_) => OwedKind::Title,
            Self::Password { .. } => OwedKind::Password,
            Self::Question { .. } => OwedKind::Question,
            Self::Clipboard(_) => OwedKind::Clipboard,
            Self::Beep => OwedKind::Beep,
            Self::Panels(_) => OwedKind::Panels,
            Self::Chrome(_) => OwedKind::Chrome,
            Self::Place => OwedKind::Place,
            Self::Controls(_) => OwedKind::Controls,
            Self::Popups => OwedKind::Popups,
            Self::Strip => OwedKind::Strip,
            Self::Archive { .. } => OwedKind::Archive,
            Self::Script { .. } => OwedKind::Script,
            Self::ScriptWithdrawn { .. } => OwedKind::ScriptWithdrawn,
            Self::Print { .. } => OwedKind::Print,
            Self::ListOpens(_) => OwedKind::ListOpens,
            Self::OpenFile(_) => OwedKind::OpenFile,
            Self::OpenUri(_) => OwedKind::OpenUri,
            Self::Preferences(_) => OwedKind::Preferences,
            Self::FreshCopy(_) => OwedKind::FreshCopy,
            Self::TypingLanguage(_) => OwedKind::TypingLanguage,
            Self::FreeText(_) => OwedKind::FreeText,
            Self::Close => OwedKind::Close,
            Self::Settings => OwedKind::Settings,
            Self::NoteBox => OwedKind::NoteBox,
            Self::Signatures => OwedKind::Signatures,
            Self::MarkedBar(_) => OwedKind::MarkedBar,
            Self::Comments => OwedKind::Comments,
            Self::Finds => OwedKind::Finds,
            Self::Smaller => OwedKind::Smaller,
            Self::ShowFile(_) => OwedKind::ShowFile,
            Self::SendFile(_) => OwedKind::SendFile,
            Self::BeginErrand(..) => OwedKind::BeginErrand,
            Self::FileOpened(_) => OwedKind::FileOpened,
            Self::FileForgotten(_) => OwedKind::FileForgotten,
        }
    }

    /// The record's text, for the kinds that carry one.
    #[must_use]
    fn text(&self) -> Option<&str> {
        match self {
            Self::Said(text)
            | Self::Title(text)
            | Self::Clipboard(text)
            | Self::OpenFile(text)
            | Self::ShowFile(text)
            | Self::SendFile(text)
            | Self::BeginErrand(_, text)
            | Self::FileOpened(text)
            | Self::FileForgotten(text)
            | Self::OpenUri(text)
            | Self::Preferences(text)
            | Self::FreshCopy(text)
            | Self::TypingLanguage(text)
            | Self::FreeText(text)
            | Self::Question { text, .. }
            | Self::Password { words: text, .. }
            | Self::Script { title: text, .. }
            | Self::Print { words: text, .. }
            | Self::Archive { words: text, .. } => Some(text),
            Self::ScriptWithdrawn { .. }
            | Self::ListOpens(_)
            | Self::Repaint(_)
            | Self::Beep
            | Self::Panels(_)
            | Self::Chrome(_)
            | Self::Place
            | Self::Controls(_)
            | Self::Popups
            | Self::Close
            | Self::Settings
            | Self::Strip
            | Self::NoteBox
            | Self::Signatures
            | Self::MarkedBar(_)
            | Self::Comments
            | Self::Finds
            | Self::Smaller => None,
        }
    }
}

/// What the window owed, in the order it came to owe it, as `quorra_window_take_owed` hands it
/// over.
///
/// **A record that only says "again" is kept once**: the page area drawn again twice in one call
/// is drawn once, where the first stood and saying what either changed, and a second title
/// replaces the first where it stands, so a caller acting on every record in order never draws a
/// page or sets a title it is about to replace.
#[derive(Debug, Default)]
pub struct Owing {
    /// The records.
    records: Vec<Owed>,
}

impl Owing {
    /// One more record, kept once where its kind says only "again".
    pub(crate) fn owe(&mut self, owed: Owed) {
        match owed {
            Owed::Repaint(later) => {
                match self.records.iter_mut().find_map(|record| match record {
                    Owed::Repaint(earlier) => Some(earlier),
                    _ => None,
                }) {
                    Some(earlier) => earlier.merge(later),
                    None => self.records.push(Owed::Repaint(later)),
                }
            }
            Owed::Controls(later) => {
                match self.records.iter_mut().find_map(|record| match record {
                    Owed::Controls(earlier) => Some(earlier),
                    _ => None,
                }) {
                    // As many controls are the same ones, or others and all rebuilt; another number
                    // is another set, and all of it is rebuilt.
                    Some(earlier) if earlier.len() == later.len() => {
                        for (was, is) in earlier.iter_mut().zip(later) {
                            *was |= is;
                        }
                    }
                    Some(earlier) => *earlier = later,
                    None => self.records.push(Owed::Controls(later)),
                }
            }
            Owed::Panels(later) => {
                match self.records.iter_mut().find_map(|record| match record {
                    Owed::Panels(earlier) => Some(earlier),
                    _ => None,
                }) {
                    Some(earlier) => {
                        for (was, is) in earlier.iter_mut().zip(later) {
                            *was |= is;
                        }
                    }
                    None => self.records.push(Owed::Panels(later)),
                }
            }
            Owed::Place
            | Owed::Popups
            | Owed::Strip
            | Owed::Settings
            | Owed::NoteBox
            | Owed::Signatures
            | Owed::Comments
            | Owed::Finds
            | Owed::Smaller
                if self.records.contains(&owed) => {}
            Owed::Title(title) => {
                match self
                    .records
                    .iter_mut()
                    .find(|record| matches!(record, Owed::Title(_)))
                {
                    Some(record) => *record = Owed::Title(title),
                    None => self.records.push(Owed::Title(title)),
                }
            }
            Owed::MarkedBar(kind) => {
                // What came last stands: a bar that comes and goes again is not made for nothing.
                self.records
                    .retain(|record| !matches!(record, Owed::MarkedBar(_)));
                self.records.push(Owed::MarkedBar(kind));
            }
            owed => self.records.push(owed),
        }
    }

    /// A real document activation supersedes the previous document's pending chrome commands.
    pub(crate) fn forget_chrome(&mut self) {
        self.records
            .retain(|record| !matches!(record, Owed::Chrome(_)));
    }

    /// Everything owed so far, leaving nothing owed.
    #[must_use]
    pub(crate) fn take(&mut self) -> Self {
        std::mem::take(self)
    }

    /// How many records there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Whether nothing is owed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// The kind of the record at `index`, or `None` past the end.
    #[must_use]
    pub fn kind(&self, index: usize) -> Option<OwedKind> {
        self.records.get(index).map(Owed::kind)
    }

    /// A chrome notification's one-shot panel request: -1 closes, a tab index opens it.
    ///
    /// # Errors
    ///
    /// `NoAnswer` preserves the reader's pane choice; `WrongKind` names another record,
    /// and `OutOfRange` is past the batch. Reading does not consume the immutable record.
    pub fn chrome_panel(&self, index: usize) -> Result<i32, crate::Status> {
        match self.records.get(index).ok_or(crate::Status::OutOfRange)? {
            Owed::Chrome(Some(panel)) => Ok(*panel),
            Owed::Chrome(None) => Err(crate::Status::NoAnswer),
            _ => Err(crate::Status::WrongKind),
        }
    }

    /// The text of the record at `index`.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`](crate::Status::OutOfRange) past the end, and
    /// [`Status::WrongKind`](crate::Status::WrongKind) for a kind that carries no text.
    pub fn text(&self, index: usize) -> Result<&str, crate::Status> {
        let record = self.records.get(index).ok_or(crate::Status::OutOfRange)?;
        record.text().ok_or(crate::Status::WrongKind)
    }

    /// The field a `LIST_OPENS` record names, as the field tree links its name: what
    /// `quorra_owed_text` writes for that kind, and the reason [`Self::text`] has no text for it
    /// (ADR 4933).
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`](crate::Status::OutOfRange) past the end, and
    /// [`Status::WrongKind`](crate::Status::WrongKind) for any other kind.
    pub fn field_name(
        &self,
        index: usize,
    ) -> Result<&pdf_model::view::QualifiedName, crate::Status> {
        match self.records.get(index).ok_or(crate::Status::OutOfRange)? {
            Owed::ListOpens(name) => Ok(name),
            _ => Err(crate::Status::WrongKind),
        }
    }

    /// The document the record at `index` is about: §7.6.4.1's prompt's, or a script's.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`](crate::Status::OutOfRange) past the end, and
    /// [`Status::WrongKind`](crate::Status::WrongKind) for a kind that names no document.
    pub fn document(&self, index: usize) -> Result<u64, crate::Status> {
        match self.records.get(index) {
            None => Err(crate::Status::OutOfRange),
            Some(
                Owed::Password { document, .. }
                | Owed::Script { document, .. }
                | Owed::ScriptWithdrawn { document },
            ) => Ok(document.0),
            Some(_) => Err(crate::Status::WrongKind),
        }
    }

    /// The target and the profile ISO 19005's chooser at `index` starts on.
    ///
    /// # Errors
    ///
    /// As [`Self::document`], for a kind that is not the chooser.
    pub fn archive(&self, index: usize) -> Result<(usize, usize), crate::Status> {
        match self.records.get(index) {
            None => Err(crate::Status::OutOfRange),
            Some(Owed::Archive {
                target, profile, ..
            }) => Ok((*target, *profile)),
            Some(_) => Err(crate::Status::WrongKind),
        }
    }

    /// Which errand begins with the record at `index`, as its place among `quorra_errand_count`.
    ///
    /// # Errors
    ///
    /// As [`Self::document`], for a kind that begins none.
    pub fn errand(&self, index: usize) -> Result<usize, crate::Status> {
        match self.records.get(index) {
            None => Err(crate::Status::OutOfRange),
            Some(Owed::BeginErrand(errand, _)) => Ok(*errand),
            Some(_) => Err(crate::Status::WrongKind),
        }
    }

    /// The number of the question at `index`, which `quorra_window_answer_question` names it by.
    ///
    /// # Errors
    ///
    /// As [`Self::document`], for a kind that is not a question at the *ask* level.
    pub fn question(&self, index: usize) -> Result<u64, crate::Status> {
        match self.records.get(index) {
            None => Err(crate::Status::OutOfRange),
            Some(Owed::Question { number, .. }) => Ok(*number),
            Some(_) => Err(crate::Status::WrongKind),
        }
    }

    /// One of the labels of the question at `index`: its title, and the two buttons' words, which
    /// are every window's ([`viewer_host::Subject::answers`]), because the question's own text goes with
    /// them (ADR 9793).
    ///
    /// # Errors
    ///
    /// As [`Self::document`], for a kind that is not a question at the *ask* level.
    pub fn question_label(
        &self,
        index: usize,
        part: crate::kinds::QuestionLabelKind,
    ) -> Result<&'static str, crate::Status> {
        use crate::kinds::QuestionLabelKind;
        match self.records.get(index) {
            None => Err(crate::Status::OutOfRange),
            Some(Owed::Question { title, answers, .. }) => Ok(match part {
                QuestionLabelKind::Title => title,
                QuestionLabelKind::GoAhead => answers.yes,
                QuestionLabelKind::DoNot => answers.no,
                // not a repair: most questions have two answers.
                QuestionLabelKind::Instead => answers.instead.unwrap_or_default(),
            }),
            Some(_) => Err(crate::Status::WrongKind),
        }
    }

    /// The script question at `index`.
    ///
    /// # Errors
    ///
    /// As [`Self::document`], for a kind that is not a script's question.
    pub fn script(&self, index: usize) -> Result<&viewer_core::ScriptQuestion, crate::Status> {
        match self.records.get(index) {
            None => Err(crate::Status::OutOfRange),
            Some(Owed::Script { question, .. }) => Ok(question),
            Some(_) => Err(crate::Status::WrongKind),
        }
    }

    /// What becomes of the bar at the marked words, as the record at `index` says.
    ///
    /// # Errors
    ///
    /// As [`Self::document`], for a kind that is not the bar's.
    pub fn marked_bar(&self, index: usize) -> Result<super::noting::BarKind, crate::Status> {
        match self.records.get(index).ok_or(crate::Status::OutOfRange)? {
            Owed::MarkedBar(kind) => Ok(*kind),
            _ => Err(crate::Status::WrongKind),
        }
    }

    /// What the repaint at `index` changed.
    ///
    /// # Errors
    ///
    /// As [`Self::document`], for a kind that is not a repaint.
    pub fn repaint(&self, index: usize) -> Result<&Repainted, crate::Status> {
        match self.records.get(index) {
            None => Err(crate::Status::OutOfRange),
            Some(Owed::Repaint(repainted)) => Ok(repainted),
            Some(_) => Err(crate::Status::WrongKind),
        }
    }

    /// Whether the control at `control`, counted among the page's widgets a control is placed for,
    /// is rebuilt by the record at `index`.
    ///
    /// # Errors
    ///
    /// As [`Self::document`], for a kind that is not the controls', and
    /// [`Status::OutOfRange`](crate::Status::OutOfRange) past the controls too.
    pub fn control_remade(&self, index: usize, control: usize) -> Result<bool, crate::Status> {
        match self.records.get(index) {
            None => Err(crate::Status::OutOfRange),
            Some(Owed::Controls(remade)) => remade
                .get(control)
                .copied()
                .ok_or(crate::Status::OutOfRange),
            Some(_) => Err(crate::Status::WrongKind),
        }
    }

    /// Whether the panel at `tab`, counted in the order the panels are offered, is built again by
    /// the record at `index`.
    ///
    /// # Errors
    ///
    /// As [`Self::document`], for a kind that is not the panels', and
    /// [`Status::OutOfRange`](crate::Status::OutOfRange) past the panels too.
    pub fn panel_remade(&self, index: usize, tab: usize) -> Result<bool, crate::Status> {
        match self.records.get(index) {
            None => Err(crate::Status::OutOfRange),
            Some(Owed::Panels(remade)) => remade.get(tab).copied().ok_or(crate::Status::OutOfRange),
            Some(_) => Err(crate::Status::WrongKind),
        }
    }

    /// Whether the print let through at `index` holds its scaling, and the scaling it holds —
    /// `AppDefault` where it holds none, the caller's own default and the reader's choice.
    ///
    /// # Errors
    ///
    /// As [`Self::document`], for a kind that is not a print.
    pub fn print_scaling(
        &self,
        index: usize,
    ) -> Result<(bool, crate::kinds::PrintScalingKind), crate::Status> {
        match self.records.get(index) {
            None => Err(crate::Status::OutOfRange),
            Some(Owed::Print { held, .. }) => Ok((
                held.is_some(),
                held.map_or(
                    crate::kinds::PrintScalingKind::AppDefault,
                    crate::kinds::PrintScalingKind::of,
                ),
            )),
            Some(_) => Err(crate::Status::WrongKind),
        }
    }

    /// The pages and the quality limit of the print let through at `index`.
    ///
    /// # Errors
    ///
    /// As [`Self::document`], for a kind that is not a print.
    pub fn print(&self, index: usize) -> Result<(usize, bool), crate::Status> {
        match self.records.get(index) {
            None => Err(crate::Status::OutOfRange),
            Some(Owed::Print {
                pages, degraded, ..
            }) => Ok((*pages, *degraded)),
            Some(_) => Err(crate::Status::WrongKind),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Owed, OwedKind, Owing, Repainted};

    /// Every kind's number names it back, and the count is one past the last.
    #[test]
    fn every_kind_is_its_own_number_and_the_count_is_one_past_the_last() {
        let mut seen = 0;
        for code in 0..OwedKind::COUNT {
            let kind = OwedKind::from_code(code).expect("every number below the count is a kind");
            assert_eq!(kind.code(), code);
            assert_eq!(kind.name().matches('\0').count(), 1);
            seen += 1;
        }
        assert_eq!(seen, OwedKind::COUNT);
        assert_eq!(OwedKind::from_code(OwedKind::COUNT), None);
    }

    /// A record of `kind`, with the least each carries.
    fn record(kind: OwedKind) -> Owed {
        let words = || "words".to_owned();
        let document = viewer_core::DocumentId(1);
        match kind {
            OwedKind::Said => Owed::Said(words()),
            OwedKind::Repaint => Owed::Repaint(Repainted::default()),
            OwedKind::Title => Owed::Title(words()),
            OwedKind::Password => Owed::Password {
                document,
                words: words(),
            },
            OwedKind::Question => Owed::Question {
                number: 1,
                title: "title",
                answers: viewer_host::restriction::Answers::GO_AHEAD_OR_NOT,
                text: words(),
            },
            OwedKind::Clipboard => Owed::Clipboard(words()),
            OwedKind::Beep => Owed::Beep,
            OwedKind::Panels => Owed::Panels([true; crate::TABS.len()]),
            OwedKind::Chrome => Owed::Chrome(None),
            OwedKind::Place => Owed::Place,
            OwedKind::Controls => Owed::Controls(Vec::new()),
            OwedKind::Popups => Owed::Popups,
            OwedKind::Strip => Owed::Strip,
            OwedKind::Archive => Owed::Archive {
                target: 0,
                profile: 0,
                words: words(),
            },
            OwedKind::Script => Owed::Script {
                document,
                title: words(),
                question: viewer_core::ScriptQuestion::Alert {
                    message: words(),
                    icon: viewer_core::AlertIcon::Error,
                    buttons: viewer_core::AlertButtons::Ok,
                    title: None,
                },
            },
            OwedKind::ScriptWithdrawn => Owed::ScriptWithdrawn { document },
            OwedKind::Print => Owed::Print {
                pages: 1,
                degraded: false,
                held: None,
                words: words(),
            },
            OwedKind::ListOpens => Owed::ListOpens("words".into()),
            OwedKind::OpenFile => Owed::OpenFile(words()),
            OwedKind::OpenUri => Owed::OpenUri(words()),
            OwedKind::Preferences => Owed::Preferences(words()),
            OwedKind::FreshCopy => Owed::FreshCopy(words()),
            OwedKind::TypingLanguage => Owed::TypingLanguage(words()),
            OwedKind::FreeText => Owed::FreeText(words()),
            OwedKind::Close => Owed::Close,
            OwedKind::Settings => Owed::Settings,
            OwedKind::NoteBox => Owed::NoteBox,
            OwedKind::Signatures => Owed::Signatures,
            OwedKind::MarkedBar => Owed::MarkedBar(super::super::noting::BarKind::Comes),
            OwedKind::Comments => Owed::Comments,
            OwedKind::Finds => Owed::Finds,
            OwedKind::Smaller => Owed::Smaller,
            OwedKind::ShowFile => Owed::ShowFile(words()),
            OwedKind::SendFile => Owed::SendFile(words()),
            OwedKind::BeginErrand => Owed::BeginErrand(0, words()),
            OwedKind::FileOpened => Owed::FileOpened(words()),
            OwedKind::FileForgotten => Owed::FileForgotten(words()),
        }
    }

    /// The kinds `quorra_owed_text` writes a text for, by the names the header gives them.
    fn kinds_with_a_text() -> std::collections::BTreeSet<String> {
        (0..OwedKind::COUNT)
            .filter_map(OwedKind::from_code)
            .filter(|&kind| {
                let mut owing = Owing::default();
                owing.owe(record(kind));
                let batch = owing.take();
                batch.text(0).is_ok() || batch.field_name(0).is_ok()
            })
            .map(|kind| {
                kind.name()
                    .trim_end_matches('\0')
                    .replace([' ', '-'], "_")
                    .to_uppercase()
            })
            .collect()
    }

    /// The header is the only documentation a C host has, so the kinds it says carry a text are
    /// the ones that do: a host that believes a shorter list hands its opener an empty path.
    #[test]
    fn the_header_names_every_kind_that_carries_a_text() {
        let header = include_str!("../../include/quorra.h");
        let (before, _) = header
            .split_once("int32_t quorra_owed_text(")
            .expect("the header declares it");
        let comment = before.rsplit_once("/*").expect("and explains it").1;
        let named: std::collections::BTreeSet<String> = comment
            .split(|letter: char| !(letter.is_ascii_uppercase() || letter == '_'))
            .filter(|word| word.len() > 1 && !word.starts_with("QUORRA_"))
            .map(str::to_owned)
            .collect();
        assert_eq!(named, kinds_with_a_text());
    }

    /// The Windows application asks for the text of every record and takes the library's
    /// `QUORRA_WRONG_KIND` for none: a list of kinds of its own is a second copy of
    /// [`Owed::text`], and one that falls behind hands an allowed link on as an empty string.
    #[test]
    fn the_windows_application_keeps_no_list_of_the_kinds_with_a_text() {
        let window = include_str!("../../../../hosts/windows/Quorra.App/QuorraWindow.cs");
        let (before, after) = window
            .split_once("Native.quorra_owed_text(")
            .expect("it reads a record's text");
        let around = format!(
            "{}{}",
            &before[before.len().saturating_sub(400)..],
            after.get(..200).unwrap_or(after)
        );
        assert!(around.contains("ReadTextOfAnyKind"), "{around}");
        assert!(!window.contains("CarriesText"));
    }

    /// A repaint asked twice is one record, and a second title replaces the first where it stood.
    #[test]
    fn a_record_that_only_says_again_is_kept_once() {
        let mut owing = Owing::default();
        owing.owe(Owed::Title("one".to_owned()));
        owing.owe(Owed::Repaint(Repainted::default()));
        owing.owe(Owed::Said("a sentence".to_owned()));
        owing.owe(Owed::Repaint(Repainted::default()));
        owing.owe(Owed::Title("two".to_owned()));
        let taken = owing.take();
        assert!(owing.is_empty());
        assert_eq!(taken.len(), 3);
        assert_eq!(taken.kind(0), Some(OwedKind::Title));
        assert_eq!(taken.text(0), Ok("two"));
        assert_eq!(taken.kind(1), Some(OwedKind::Repaint));
        assert_eq!(taken.text(1), Err(crate::Status::WrongKind));
        assert_eq!(taken.text(2), Ok("a sentence"));
        assert_eq!(taken.document(2), Err(crate::Status::WrongKind));
        assert_eq!(taken.kind(3), None);
    }

    /// Two changes to one page's controls ask for both; the controls of another page ask for all of
    /// theirs, whatever was asked before (ADR 9750).
    #[test]
    fn controls_owed_twice_are_rebuilt_where_either_asked() {
        let mut owing = Owing::default();
        owing.owe(Owed::Controls(vec![true, false, false]));
        owing.owe(Owed::Controls(vec![false, false, true]));
        let taken = owing.take();
        assert_eq!(taken.len(), 1);
        assert_eq!(taken.control_remade(0, 0), Ok(true));
        assert_eq!(taken.control_remade(0, 1), Ok(false));
        assert_eq!(taken.control_remade(0, 2), Ok(true));
        assert_eq!(taken.control_remade(0, 3), Err(crate::Status::OutOfRange));

        owing.owe(Owed::Controls(vec![true, false, false]));
        owing.owe(Owed::Controls(vec![true, true]));
        let taken = owing.take();
        assert_eq!(taken.control_remade(0, 1), Ok(true));
        assert_eq!(taken.control_remade(0, 2), Err(crate::Status::OutOfRange));
    }

    /// Two panels that moved in one call are both built again, and no other.
    #[test]
    fn panels_owed_twice_are_built_where_either_asked() {
        let only = |place: usize| Owed::Panels(std::array::from_fn(|at| at == place));
        let mut owing = Owing::default();
        owing.owe(only(2));
        owing.owe(only(3));
        let taken = owing.take();
        assert_eq!(taken.len(), 1);
        let remade: Vec<_> = (0..4).map(|tab| taken.panel_remade(0, tab)).collect();
        assert_eq!(remade, [Ok(false), Ok(false), Ok(true), Ok(true)]);
    }

    #[test]
    fn chrome_commands_survive_refresh_and_are_consumed_with_the_batch() {
        let mut owing = Owing::default();
        owing.owe(Owed::Chrome(Some(1)));
        owing.owe(Owed::Chrome(None));
        owing.owe(Owed::Chrome(Some(-1)));
        let taken = owing.take();
        assert_eq!(taken.chrome_panel(0), Ok(1));
        assert_eq!(taken.chrome_panel(1), Err(crate::Status::NoAnswer));
        assert_eq!(taken.chrome_panel(2), Ok(-1));
        assert_eq!(taken.chrome_panel(0), Ok(1));
        assert!(owing.is_empty());
        owing.owe(Owed::Chrome(None));
        assert_eq!(owing.take().chrome_panel(0), Err(crate::Status::NoAnswer));
    }
}
