//! `quorra_settings`: the reader's levels and other words a `quorra_window` opens under, stated by
//! a host before the window exists (RFC 0010 section 5, ADRs 2120, 2156).
//!
//! **A handle built one call at a time rather than a struct passed by value**, for ADR 0247's
//! reason: a struct's size is part of the ABI, and a policy added later would change the size of a
//! type every caller has compiled. A host sets what it has a word for and leaves the rest at
//! `viewer_host::policy::Words`' defaults, which are what a window with no command line holds.
//!
//! Two readings arrive at the same value, and both are `viewer-host`'s: a host with a command line
//! hands each word to [`Stated::take`], which is the reading the four windows' own command lines
//! go through (`viewer_host::policy::Words::take`), and a host with a settings page sets a policy
//! at a level with [`Stated::set`] and states each of the reader's other words with
//! [`Stated::state`], [`Stated::accept_unknown_revocation`], [`Stated::accept_phased_out_suites`],
//! [`Stated::real_time_revocation`] and [`Stated::archive`].

use crate::kinds::{LevelKind, PolicyKind, ReaderKind, RestrictKind, RestrictedKind};
use crate::start::Starting;
use crate::status::Status;
use crate::window::{AskedList, HoldsSettings};
use std::sync::Arc;
use std::time::Duration;
use viewer_host::Side;
use viewer_host::kept_settings::{Name, Value};
use viewer_host::settings_dialogue::{Given, Page, Which};
use viewer_host::start::Start;

/// The words of a window that keeps how the person had it: its size, the form of its tools, where its
/// saves go, which note about them it still gives, whether it shows words that have no typeface,
/// whether it remembers files, and the two about the file they are kept in. A handle that no such window stands behind knows none of them.
const OF_A_WINDOW_THAT_KEEPS_ITS_LOOK: [&str; 9] = [
    viewer_host::kept_settings::WINDOW_SIZE,
    viewer_host::kept_settings::TOOLS,
    viewer_host::kept_settings::SAVE,
    viewer_host::kept_settings::EARLIER_TEXT,
    viewer_host::kept_settings::REMEMBER_FILES,
    viewer_host::kept_settings::PRIVATE,
    viewer_host::kept_settings::FONT_SUBSTITUTE,
    viewer_host::kept_settings::AS_DELIVERED,
    viewer_host::kept_settings::SETTINGS,
];

/// What a host stated, and the sentence its last word was refused with.
#[derive(Debug, Default)]
pub struct Stated {
    /// The levels and the reader's other words, as a window opened now would hold them.
    words: viewer_host::policy::Words,
    /// Why the last word or value was refused; `None` once one is taken.
    refused: Option<String>,
    /// Whether the host draws a clip's pictures itself, [`Self::show_pictures`] (ADR 3578).
    shows_pictures: bool,
    /// The person's own settings, for a host whose window keeps them ([`Self::kept`], ADR 11275).
    kept: Option<Kept>,
    /// Who reads a window's documents, where not this process ([`Self::confined`]).
    workers: Option<Workers>,
}

/// How the workers of a window opened under these settings are to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Workers {
    /// Whether they are lent the faces of this machine.
    pub(crate) machine_faces: bool,
    /// How long each call waits for what comes of it.
    pub(crate) patience: Duration,
}

/// What a window that keeps its settings was started with.
#[derive(Debug)]
struct Kept {
    /// The files as they were read, the words typed over them, and where what the person changes goes.
    start: viewer_host::kept_settings::AtLaunch,
    /// The words taken since, for [`Stated::list`].
    typed: Vec<std::ffi::OsString>,
}

impl Stated {
    /// The person's own settings from their file, for a window that keeps them there: its first size is
    /// `delivered` where they left none, in points. With `as_delivered` the file is neither read nor
    /// written, as [`viewer_host::kept_settings::AS_DELIVERED`] asks.
    ///
    /// The one read of settings on the launch path. A file that cannot be read is a window as delivered,
    /// which says so.
    #[must_use]
    pub fn kept(as_delivered: bool, delivered: (u32, u32)) -> Self {
        let words: &[std::ffi::OsString] = if as_delivered {
            &[viewer_host::kept_settings::AS_DELIVERED.into()]
        } else {
            &[]
        };
        Self::beginning(viewer_host::kept_settings::at_launch(
            words,
            Self::delivered(delivered),
        ))
    }

    /// The window as delivered: its size, and the form of the tools a person meets first on this system.
    fn delivered(window_size: (u32, u32)) -> viewer_host::kept_settings::Delivered {
        viewer_host::kept_settings::Delivered {
            window_size,
            tools: Some(crate::RibbonState::first().form),
        }
    }

    /// The settings a start begins from.
    fn beginning(start: viewer_host::kept_settings::AtLaunch) -> Self {
        Self {
            words: start.words(),
            kept: Some(Kept {
                start,
                typed: Vec::new(),
            }),
            ..Self::default()
        }
    }

    /// [`Self::kept`] of the file at `path`, for a test that has a file of its own.
    #[cfg(test)]
    pub(crate) fn kept_in(path: std::path::PathBuf, delivered: (u32, u32)) -> Self {
        Self::beginning(viewer_host::kept_settings::AtLaunch::of(
            path,
            Self::delivered(delivered),
        ))
    }

    /// Where a window opened now keeps what the person changes; nowhere for a handle that is not
    /// [`Self::kept`]'s.
    #[must_use]
    pub fn keeper(&self) -> viewer_host::kept_settings::Keeper {
        self.kept
            .as_ref()
            .map_or_else(Default::default, |kept| kept.start.keeper())
    }

    /// The size to make the window at, in points, where the person left or stated one.
    #[must_use]
    pub const fn window_size(&self) -> Option<(u32, u32)> {
        self.words.reader().look.window_size
    }

    /// How the ribbon stands in a window that has no document yet.
    #[must_use]
    pub fn ribbon(&self) -> crate::RibbonState {
        let mut tools = crate::RibbonState::first();
        tools.form = self.words.reader().look.tools.unwrap_or(tools.form); // not a repair: nothing was said.
        crate::RibbonState::of(tools)
    }

    /// The window without a document has `size`, in points, and the person had no part in it.
    pub const fn sized(&mut self, size: (u32, u32)) {
        if let Some(kept) = self.kept.as_mut() {
            kept.start.keeper_mut().sized(size);
        }
    }

    /// The window closes without a document at `size`, in points: kept where the person made it so. Why
    /// it was not is answered, for a caller to say wherever it still can.
    #[must_use]
    pub fn closes_at(&self, size: (u32, u32)) -> Option<String> {
        // On a copy: a window that closes keeps nothing more, and a C caller's handle stays as it is.
        self.kept.as_ref()?.start.keeper().closes_at(size)
    }

    /// Each setting, its value and where that is from, a line each.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] for a handle that is not [`Self::kept`]'s.
    pub fn list(&self) -> Result<String, Status> {
        let kept = self.kept.as_ref().ok_or(Status::NoAnswer)?;
        let mut typed = kept.typed.clone();
        typed.push(viewer_host::kept_settings::SETTINGS.into());
        // Each word was taken before it was kept here, so the list refuses none of them.
        let list = kept.start.list(&typed).map_err(|_| Status::NoAnswer)?;
        list.ok_or(Status::NoAnswer)
    }

    /// *Settings…* while there is no document (ADR 11442): the rows, with what another window has written
    /// since.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] for a handle that is not [`Self::kept`]'s.
    pub fn rows(&mut self) -> Result<AskedList, Status> {
        self.read_again()?;
        Ok(AskedList::of_settings(self, Which::Settings))
    }

    /// What a window without a document shows (ADR 11443).
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] for a handle that is not [`Self::kept`]'s.
    pub fn starting(&mut self) -> Result<Starting, Status> {
        self.read_again()?;
        let side = self.words.reader().side.clone();
        Ok(Starting::of(Start::new(self.keeper()).read_by(side)))
    }

    /// Takes in what another window has written of the settings.
    fn read_again(&mut self) -> Result<(), Status> {
        let kept = self.kept.as_mut().ok_or(Status::NoAnswer)?;
        for value in kept.start.keeper_mut().read_again() {
            self.words.stands(&value);
        }
        Ok(())
    }

    /// A person changed the row at `row` of [`Self::rows`], as [`crate::Window::list_given`] has it. A window
    /// opened from now on has it.
    ///
    /// # Errors
    ///
    /// Those of [`crate::Window::list_given`]. Where it holds and was not kept, the row says why.
    pub fn row_given(
        &mut self,
        list: &mut AskedList,
        row: usize,
        held: usize,
        typed: Option<&str>,
    ) -> Result<(), Status> {
        list.given(self, row, held, typed)
    }

    /// Every row on the page at `page` as it was before anybody changed it.
    ///
    /// # Errors
    ///
    /// Those of [`crate::Window::list_back`].
    pub fn rows_back(&mut self, list: &mut AskedList, page: usize) -> Result<(), Status> {
        list.back(self, page)
    }

    /// `value` holds from now on and is kept; why it was not, where it was not.
    fn chosen(&mut self, value: &Value) -> Option<String> {
        self.words.stands(value);
        let keeper = self.kept.as_mut()?.start.keeper_mut();
        keeper.keep_or_say(value.clone())
    }

    /// The levels as they now stand.
    #[must_use]
    pub const fn settings(&self) -> viewer_host::Settings {
        self.words.settings()
    }

    /// Everything stated, as a window opened now takes it.
    #[must_use]
    pub fn words(&self) -> viewer_host::policy::Words {
        self.words.clone()
    }

    /// A window opened now has each of its documents read by a confined worker (ADR 11807), lent the faces
    /// of this machine where `machine_faces` says so, and each call waits up to `patience` for what comes
    /// of it; with `workers` false it is read in this process, as in a new handle.
    pub fn confined(&mut self, workers: bool, machine_faces: bool, patience: Duration) {
        self.workers = workers.then_some(Workers {
            machine_faces,
            patience,
        });
        // Nobody is woken: the window asks for a look while it waits (`Window::interval`).
        self.words.read_by(if workers {
            Side::Confined {
                wake: Arc::new(|| {}),
                machine_faces,
            }
        } else {
            Side::Here
        });
    }

    /// How the workers are to be, where workers read.
    pub(crate) const fn workers(&self) -> Option<Workers> {
        self.workers
    }

    /// The host draws a clip's pictures itself, from `quorra_window_picture` (RFC 0015 section 6,
    /// ADR 3578): a window opened now plays a clip's sound through the sound helper found beside
    /// the host's program and shows its pictures, where the helper is there. Off unless a host
    /// turns it on, because a host that draws no picture would show a clip that is never seen —
    /// such a window hands every clip to the host's opener, as before (ADR 3217).
    pub const fn show_pictures(&mut self, shows: bool) {
        self.shows_pictures = shows;
    }

    /// Who plays a window's clips, as a window opened now settles it: the host's opener, or
    /// this program where the host draws the pictures and the sound helper is there
    /// ([`viewer_host::sound::Hearing::of_a_showing_window`]).
    #[must_use]
    pub fn hearing(&self) -> viewer_host::sound::Hearing {
        if self.shows_pictures {
            viewer_host::sound::Hearing::of_a_showing_window()
        } else {
            viewer_host::sound::Hearing::HandsOn
        }
    }

    /// One policy at one level: `QUORRA_POLICY_*` and `QUORRA_LEVEL_*`.
    ///
    /// # Errors
    ///
    /// [`Status::WrongKind`] for a number neither names, and for §10.8.3's simulation at a level
    /// between off and on; nothing changes.
    pub fn set(&mut self, policy: u32, level: u32) -> Result<(), Status> {
        let (Some(policy), Some(level)) =
            (PolicyKind::from_code(policy), LevelKind::from_code(level))
        else {
            return Err(Status::WrongKind);
        };
        // `set` refuses only `NoLevelBetween`: a level the policy has no setting for, which a
        // `Status` names as the kind it is not.
        self.words
            .set(policy.policy(), level.level())
            .map_err(|_| Status::WrongKind)
    }

    /// One restriction's level: `QUORRA_RESTRICTED_*` and `QUORRA_RESTRICT_*`, as
    /// `quorra_restrict_operation` takes them.
    ///
    /// # Errors
    ///
    /// [`Status::WrongKind`] for a number neither names; nothing changes.
    pub fn restrict(&mut self, operation: u32, level: u32) -> Result<(), Status> {
        let (Some(operation), Some(level)) = (
            RestrictedKind::from_code(operation),
            RestrictKind::from_code(level),
        ) else {
            return Err(Status::WrongKind);
        };
        self.words.restrict(operation.operation(), level.level());
        Ok(())
    }

    /// A word of a command line and the word after it, read as the four windows read theirs: how
    /// many of the two were taken — `0` where `word` is none of the words, `1` where it is one
    /// that takes no value, `2` where its value was `next`. With `next` `None`, a word that wants
    /// a value is refused as a command line ending at it is.
    ///
    /// The words that only a window which keeps its own look can follow are none of the words unless
    /// the handle is [`Self::kept`]'s: a caller told that one was taken would believe in a size or a form
    /// of the tools it never gets (ADR 11240).
    ///
    /// # Errors
    ///
    /// [`Status::WrongKind`] where it is one of the words and is refused — a value missing, a
    /// directory that is not one, a level its word does not take; the sentence is
    /// [`Self::refusal`], and nothing changes.
    pub fn take(&mut self, word: &str, next: Option<&str>) -> Result<usize, Status> {
        let for_a_kept_look = OF_A_WINDOW_THAT_KEEPS_ITS_LOOK
            .iter()
            .any(|own| word.starts_with(own));
        if self.kept.is_none() && for_a_kept_look {
            return Ok(0);
        }
        let mut rest = next.into_iter();
        match self.words.take(std::ffi::OsStr::new(word), &mut rest) {
            Ok(taken) => {
                self.refused = None;
                let used = match taken {
                    None => 0,
                    Some(_) if next.is_some() && rest.next().is_none() => 2,
                    Some(_) => 1,
                };
                if let Some(kept) = self.kept.as_mut() {
                    let words = std::iter::once(word).chain(next).take(used);
                    let words: Vec<_> = words.map(std::ffi::OsString::from).collect();
                    kept.start.hears(&words);
                    kept.typed.extend(words);
                }
                Ok(used)
            }
            Err(refused) => Err(self.refuse(&refused)),
        }
    }

    /// One of the reader's words that names a value, `QUORRA_READER_*`, with the value: a
    /// directory for the anchors and the target documents, a name, title, organisation or
    /// language tag for the reader.
    ///
    /// # Errors
    ///
    /// [`Status::WrongKind`] for a number that names none, or where the value is refused as the
    /// word's would be — a directory that is not one; the sentence is [`Self::refusal`], and
    /// nothing changes.
    pub fn state(&mut self, word: u32, value: &str) -> Result<(), Status> {
        let word = ReaderKind::from_code(word).ok_or(Status::WrongKind)?;
        match self.words.state(word.word(), std::ffi::OsStr::new(value)) {
            Ok(()) => {
                self.refused = None;
                Ok(())
            }
            Err(refused) => Err(self.refuse(&refused)),
        }
    }

    /// Whether a revocation status nobody could establish is accepted, as
    /// `--accept-unknown-revocation` says it is.
    pub fn accept_unknown_revocation(&mut self, accept: bool) {
        self.words.accept_unknown_revocation(accept);
    }

    /// Whether a signature is called valid where ETSI TS 119 312 no longer admits its suite, as
    /// `--accept-phased-out-suites` says it is (ADR 4011).
    pub const fn accept_phased_out_suites(&mut self, accept: bool) {
        self.words.accept_phased_out_suites(accept);
    }

    /// Whether the EU qualified level is decided under the 24-hour `id-etsi-sarc-realTimeReq`
    /// rules, as `--real-time-revocation` says it is (ADR 4012).
    pub const fn real_time_revocation(&mut self, required: bool) {
        self.words.real_time_revocation(required);
    }

    /// The conversion the archive key asks for, as indices into `quorra_archive_target`'s and
    /// `quorra_archive_profile`'s lists — the chooser's own, as `--archive` names them; either
    /// negative for none, so that the key puts up the chooser.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] for an index past either list; nothing changes.
    pub fn archive(&mut self, target: i32, profile: i32) -> Result<(), Status> {
        let (Ok(target), Ok(profile)) = (usize::try_from(target), usize::try_from(profile)) else {
            self.words.archive(None);
            return Ok(());
        };
        let mut choosing = viewer_host::archiving::Choosing::starting_on(None);
        if target >= choosing.targets().len() || profile >= choosing.profiles().len() {
            return Err(Status::OutOfRange);
        }
        choosing.set_target(target);
        choosing.set_profile(profile);
        self.words.archive(Some(choosing.chosen()));
        Ok(())
    }

    /// Keeps the refusal's sentence for [`Self::refusal`], the text the C ABI hands its caller,
    /// and answers the status every refusal here is.
    fn refuse(&mut self, refused: &viewer_host::WordError) -> Status {
        self.refused = Some(refused.to_string());
        Status::WrongKind
    }

    /// Why the last word was refused, in the sentence each window prints for it.
    #[must_use]
    pub fn refusal(&self) -> Option<&str> {
        self.refused.as_deref()
    }
}

impl HoldsSettings for Stated {
    fn pages_now(&mut self, _which: Which) -> Vec<Page> {
        let Some(kept) = self.kept.as_mut() else {
            return Vec::new();
        };
        // What page one does not need is read here, so a window has to be told of it by the words.
        let (news, troubles) = kept.start.keeper_mut().the_rest();
        for value in &news {
            self.words.stands(value);
        }
        for said in troubles {
            viewer_host::say!("note: {said}");
        }
        viewer_host::settings_dialogue::pages(&kept.start.keeper(), |_| None)
    }

    fn changed(
        &mut self,
        _which: Which,
        name: Name,
        given: Given<'_>,
    ) -> Result<Option<String>, String> {
        let value = viewer_host::settings_dialogue::answered(name, given)?;
        let keeper = self.keeper();
        if let Some(fixed) = keeper.fixed(name) {
            return Err(fixed.sentence());
        }
        if keeper.value(name) == value {
            return Ok(None);
        }
        Ok(self.chosen(&value))
    }

    fn given_back(&mut self, which: Which, page: usize) -> Option<String> {
        let page = self.pages_now(which).into_iter().nth(page)?;
        let mut said = None;
        for row in page.rows.iter().filter(|row| row.fixed.is_none()) {
            let keeper = self.keeper();
            let value = keeper.given(row.name);
            if keeper.value(row.name) != value {
                said = said.or(self.chosen(&value));
            }
        }
        said
    }
}

#[cfg(test)]
mod tests {
    use super::Stated;
    use crate::Status;

    /// A level set by number, a restriction set by number and a word taken arrive where the
    /// window's own command line would have put them.
    #[test]
    fn a_number_and_a_word_arrive_at_the_same_settings() {
        let mut by_number = Stated::default();
        by_number.set(0, 3).expect("links at proceed");
        by_number.set(3, 0).expect("submissions at refuse");
        by_number.set(5, 3).expect("separations on");
        by_number.restrict(0, 2).expect("copy at ask");
        let mut by_word = Stated::default();
        for word in [
            "--links=open",
            "--submissions=refuse",
            "--separations=on",
            "--restrictions=copy:ask",
        ] {
            assert_eq!(by_word.take(word, None), Ok(1), "{word}");
        }
        assert_eq!(by_number.settings(), by_word.settings());
    }

    /// A word that would change nothing for a caller is not taken, and is not called wrong either;
    /// the arrangement of pages is a command, and does reach one.
    #[test]
    fn a_word_only_a_window_can_follow_is_none_of_the_words() {
        let mut stated = Stated::default();
        for word in [
            "--window-size=800x600",
            "--window-size=wide",
            "--tools=row",
            "--save=beside",
            "--earlier-text-note=off",
            "--remember-files=on",
            "--private",
            "--as-delivered",
            "--settings",
        ] {
            assert_eq!(stated.take(word, None), Ok(0), "{word}");
        }
        assert_eq!(stated.words(), Stated::default().words());
        assert_eq!(
            stated.take("--page-layout=two-pages-continuous", None),
            Ok(1)
        );
    }

    /// The document memo's budget arrives by number where the word puts it, in mebibytes, and a
    /// value that is not one is refused with the word's own sentence (ADR 4171).
    #[test]
    fn the_document_memo_crosses_the_settings_boundary() {
        let mut by_number = Stated::default();
        by_number.state(9, "16").expect("sixteen mebibytes");
        let mut by_word = Stated::default();
        assert_eq!(by_word.take("--document-memo", Some("16")), Ok(2));
        assert_eq!(by_number.words(), by_word.words());
        assert_eq!(by_number.words().reader().document_memo, Some(16 << 20));
        assert_eq!(by_number.state(9, "lots"), Err(Status::WrongKind));
        assert!(
            by_number
                .refusal()
                .is_some_and(|sentence| sentence.contains("whole number of mebibytes")),
            "{:?}",
            by_number.refusal()
        );
        assert_eq!(by_number.words().reader().document_memo, Some(16 << 20));
    }

    /// A562's launched-document policy has the same four levels by word and by number.
    #[test]
    fn launched_document_levels_cross_the_settings_boundary() {
        for (level, word) in ["refuse", "ask", "warn", "open"].into_iter().enumerate() {
            let mut by_number = Stated::default();
            let mut by_word = Stated::default();
            by_number
                .set(6, u32::try_from(level).expect("four levels"))
                .expect("a level");
            by_word
                .take(&format!("--launched-documents={word}"), None)
                .expect("a word");
            assert_eq!(by_number.settings(), by_word.settings(), "{word}");
        }
    }

    /// A word that is none of them is not taken, one that names no level is refused with its
    /// parser's sentence, and a number that names nothing changes nothing.
    #[test]
    fn what_names_nothing_changes_nothing_and_says_why() {
        let mut stated = Stated::default();
        assert_eq!(stated.take("--cpu", Some("doc.pdf")), Ok(0));
        assert_eq!(stated.refusal(), None);
        assert_eq!(
            stated.take("--links=sometimes", None),
            Err(Status::WrongKind)
        );
        assert!(
            stated
                .refusal()
                .is_some_and(|said| said.contains("--links=sometimes"))
        );
        assert_eq!(stated.set(11, 0), Err(Status::WrongKind));
        assert_eq!(stated.set(0, 4), Err(Status::WrongKind));
        assert_eq!(
            stated.set(5, 1),
            Err(Status::WrongKind),
            "separations has no ask"
        );
        assert_eq!(stated.restrict(99, 0), Err(Status::WrongKind));
        assert_eq!(stated.state(6, "Ada"), Err(Status::WrongKind));
        assert_eq!(stated.archive(99, 0), Err(Status::OutOfRange));
        assert_eq!(
            stated.state(0, "/nowhere/at/all"),
            Err(Status::WrongKind),
            "not a directory"
        );
        assert!(
            stated
                .refusal()
                .is_some_and(|said| said.contains("not a directory"))
        );
        assert_eq!(stated.words(), viewer_host::policy::Words::default());
    }

    /// The reader's words arrive by number where the command line puts them by word, and a word
    /// with a value says it took the word after it.
    #[test]
    fn the_reader_s_words_arrive_by_number_where_the_words_put_them() {
        let mut by_number = Stated::default();
        by_number.state(2, "Ada").expect("a name");
        by_number.state(4, "Acme").expect("an organisation");
        by_number.state(5, "es-MX").expect("a language");
        by_number.accept_unknown_revocation(true);
        by_number.accept_phased_out_suites(true);
        by_number.real_time_revocation(true);
        by_number
            .archive(0, 0)
            .expect("the first target and profile");
        let mut by_word = Stated::default();
        assert_eq!(by_word.take("--reader-name", Some("Ada")), Ok(2));
        assert_eq!(by_word.take("--reader-organisation", Some("Acme")), Ok(2));
        assert_eq!(by_word.take("--interface-language", Some("es-MX")), Ok(2));
        assert_eq!(
            by_word.take("--accept-unknown-revocation", Some("doc.pdf")),
            Ok(1),
            "a flag leaves the word after it"
        );
        assert_eq!(by_word.take("--accept-phased-out-suites", None), Ok(1));
        assert_eq!(by_word.take("--real-time-revocation", None), Ok(1));
        assert_ne!(by_number.words(), by_word.words(), "no conversion yet");
        let mut choosing = viewer_host::archiving::Choosing::starting_on(None);
        choosing.set_target(0);
        choosing.set_profile(0);
        by_word.words.archive(Some(choosing.chosen()));
        assert_eq!(by_number.words(), by_word.words());
        assert_eq!(by_word.take("--reader-title", None), Err(Status::WrongKind));
        assert!(
            by_word
                .refusal()
                .is_some_and(|said| said.contains("--reader-title wants a value"))
        );
        by_number.archive(-1, 0).expect("none");
        assert_eq!(by_number.words().reader().archive, None);
    }
}
