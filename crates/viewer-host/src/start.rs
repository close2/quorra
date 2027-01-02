//! The window of a program that was started without a document (ADR 11405): *Open…*, a place to drop a
//! file, and beneath them the last documents, where the person wants them remembered.
//!
//! **It is a program of its own as far as the document's window is concerned.** What was chosen in it
//! is opened by starting this program again, in this one's place, with the words it was started with
//! and the file after them. So a document chosen here opens exactly as one named on a command line
//! does, by the one launch path there is and at its cost, and nothing of this stands on that path. Only
//! behind the C interface a caller opens [`Start::chosen`] in the window it already has (ADR 11443).
//!
//! **It comes back when the last document chosen from it is closed** ([`CHOSEN`], [`goes_back`], ADR
//! 11488): whoever began here had no document to begin with, and is there again without one.
//!
//! **Some errands need no document** and stand as tiles between *Open…* and the last documents
//! ([`Errand::ALL`]): a tile asks for its file, and its dialogue comes over this window, which draws no page
//! ([`Start::takes_up`], ADR 11657). Nothing of it is there before the first tile is pressed.
//!
//! What is here is what every toolkit's window of the kind shares: what it shows, and what each press
//! means. How it looks is the toolkit's.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::errand::desk::Desk;
use crate::errand::{Errand, WORD, hands};
use crate::kept_settings::{Keeper, Name, Value};
use crate::list_dialogue::{ListAnswer, ListAsked};
use crate::message_line::{ActDoes, Reply};
use crate::remembered::{self, Files, Listed, Place, Remember};
use crate::step_pictures::Small;

/// What the window is called until it has a document.
pub const TITLE: &str = "Quorra";

/// What the large button says.
pub const OPEN: &str = "Open…";

/// What stands beneath it.
pub const DROP_HERE: &str = "or drop a file here";

/// What stands over the last documents.
pub const LAST_FILES: &str = "The files you opened last";

/// What the button does that opens every document of the window before this one.
pub const LAST_TIME: &str = "Open What Was Open Last Time";

/// What takes one document out of the list.
pub const FORGET_ONE: &str = "Forget This File";

/// What takes the list away.
pub const FORGET_ALL: &str = "Forget All Files";

/// What ends the remembering, beneath the list (ADR 10760).
pub const DO_NOT_REMEMBER: &str = "Do Not Remember Files";

/// What finds a document that is not where it was.
pub const LOOK_FOR_IT: &str = "Look for It…";

/// What stands in the line that searches the list.
pub const SEARCH: &str = "Search by name or folder";

/// What stands where the list was while no document in it is what is searched.
pub const NONE_FOUND: &str = "None of the files you opened is called that.";

/// How many documents a list has before a line to search in stands over it: with fewer, all of it is seen
/// at a glance.
const LONG: usize = 8;

/// The word between those this program was started with and the documents that were chosen in this window.
/// It is written here and read here, and by a window's own reading of its words only to pass over it.
pub const CHOSEN: &str = "--chosen";

/// Whether a window of this process ended because its last document was closed.
static LAST_ONE_CLOSED: AtomicBool = AtomicBool::new(false);

/// The last document of the window was closed, and the window ends with it.
pub fn the_last_one_closed() {
    LAST_ONE_CLOSED.store(true, Ordering::Relaxed);
}

/// Shows this window again, in this process's place, where the document's window has ended because its
/// last document was closed and that was chosen here. Comes back where it was not, and with a sentence
/// where this program could not be started again.
///
/// Nothing of the document's window may be left when it is called.
#[must_use]
pub fn goes_back() -> Option<String> {
    if !LAST_ONE_CLOSED.load(Ordering::Relaxed) {
        return None;
    }
    let words = before_the_choice(std::env::args_os().skip(1))?;
    let again = std::env::current_exe().and_then(|program| started_again(&program, &words));
    again
        .err()
        .map(|error| format!("this program did not start again: {error}"))
}

/// The words of `all` before [`CHOSEN`]; `None` where it is not among them.
fn before_the_choice(all: impl Iterator<Item = OsString>) -> Option<Vec<OsString>> {
    let all: Vec<OsString> = all.collect();
    let end = all.iter().position(|word| word == CHOSEN)?;
    all.get(..end).map(<[OsString]>::to_vec)
}

/// What came of a button of the line at the end.
#[derive(Debug)]
pub enum Came {
    /// The window is done: a document opens.
    Done,
    /// The list of what is next, answered by [`Start::next_chosen`].
    Asks(ListAsked),
    /// Nothing to show but what [`Desk::says`] now.
    Nothing,
}

/// Where a document that is gone is looked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sought {
    /// What the dialogue that looks for it is called.
    pub title: String,
    /// The folder it lay in, or the nearest above that is still there.
    pub folder: PathBuf,
}

/// What stands beneath the button in a private window.
const PRIVATE: &str = "This is a private window: it remembers none of the files you open in it.";

/// The window's own state.
#[derive(Debug)]
pub struct Start {
    keeper: Keeper,
    files: Files,
    remember: Remember,
    /// The whole list.
    all: Vec<Listed>,
    /// What is searched in it, in small letters.
    search: String,
    /// The part of it that is shown.
    listed: Vec<Listed>,
    last_time: Vec<Place>,
    /// What was chosen, once something was.
    chosen: Vec<Place>,
    /// The errand that is chosen for it, where one is done on its pages.
    errand: Option<Errand>,
    /// The levels of this reader, for a document an errand opens.
    settings: crate::Settings,
    /// Whether documents are read by workers, and not by the process an errand is done in.
    over_workers: bool,
    /// The errand done here; `None` until the first is begun.
    desk: Option<Box<Desk>>,
}

impl Start {
    /// Reads what the person wants remembered, and the list. No document is waited for, so there is no
    /// first page this could be in front of.
    ///
    /// What went wrong with either is told on the terminal.
    #[must_use]
    pub fn new(mut keeper: Keeper) -> Self {
        let (_, wrong) = keeper.the_rest();
        for said in keeper.owed().into_iter().chain(wrong) {
            crate::say!("note: {said}");
        }
        let remember = match keeper.value(Name::RememberFiles) {
            Value::RememberFiles(remember) => remember,
            _ => Remember::Ask, // not a repair: a name's value is always one of its own kind.
        };
        let files = keeper.files();
        Self::with(keeper, files, remember)
    }

    /// [`Self::new`] of a list that is already found, for a caller with a place of its own for it.
    #[must_use]
    pub fn of(files: Files, remember: Remember) -> Self {
        Self::with(Keeper::default(), files, remember)
    }

    fn with(keeper: Keeper, files: Files, remember: Remember) -> Self {
        let mut start = Self {
            keeper,
            files,
            remember,
            all: Vec::new(),
            search: String::new(),
            listed: Vec::new(),
            last_time: Vec::new(),
            chosen: Vec::new(),
            errand: None,
            settings: crate::Settings::default(),
            over_workers: false,
            desk: None,
        };
        start.read();
        start
    }

    /// The same window, whose errands open a document under `settings`.
    #[must_use]
    pub fn under(mut self, settings: crate::Settings) -> Self {
        self.settings = settings;
        self
    }

    /// The same window of a program whose documents are read by workers where `are`: its errands are refused in
    /// words, since each would read its document in this process.
    #[must_use]
    pub fn over_workers(mut self, are: bool) -> Self {
        self.over_workers = are;
        self
    }

    /// `errand` begins with the file at `path`, chosen for its tile. Whether the window is done: the
    /// errand is one on the document's pages, which opens with the tool in the hand. Any other is
    /// [`Self::desk`]'s from now on.
    pub fn takes_up(&mut self, errand: Errand, path: PathBuf) -> bool {
        if errand.needs_the_pages() && !self.over_workers {
            self.open(path);
            self.errand = Some(errand);
            return true;
        }
        let desk = self
            .desk
            .get_or_insert_with(|| Box::new(Desk::under(self.settings)));
        if self.over_workers {
            desk.refuses(errand);
            return false;
        }
        desk.begin(errand, &path);
        false
    }

    /// [`Self::takes_up`] of the first file that was dropped on the tile, each named as
    /// [`crate::dropped`] takes it.
    ///
    /// # Errors
    ///
    /// The sentence that refuses it, where it is no file on this machine.
    pub fn dropped_on(&mut self, errand: Errand, named: &[String]) -> Result<bool, String> {
        let first = named.first().map_or("", String::as_str);
        crate::dropped(first).map(|path| self.takes_up(errand, path))
    }

    /// The errand that is done here; `None` before the first.
    #[must_use]
    pub fn desk(&self) -> Option<&Desk> {
        self.desk.as_deref()
    }

    /// [`Self::desk`], for an answer to it and for a look.
    pub fn desk_mut(&mut self) -> Option<&mut Desk> {
        self.desk.as_deref_mut()
    }

    /// A button of the line at the end was pressed ([`Desk::offers`]).
    pub fn offered(&mut self, does: &ActDoes) -> Came {
        let ActDoes::Reply(reply) = does else {
            return Came::Nothing;
        };
        let Some(desk) = self.desk.as_deref_mut() else {
            return Came::Nothing;
        };
        let Some(written) = desk.written() else {
            return Came::Nothing;
        };
        let came = match reply {
            Reply::OpenTheNewFile => {
                return if self.opens_the_written() {
                    Came::Done
                } else {
                    Came::Nothing
                };
            }
            Reply::NextErrand => return Came::Asks(written.next_asked()),
            Reply::ShowInFolder => hands::show_in_folder(&written.path),
            Reply::SendTheFile => hands::send(&written.path),
            _ => return Came::Nothing,
        };
        if let Err(why) = came {
            desk.say(why);
        }
        Came::Nothing
    }

    /// The list of [`Came::Asks`] was answered. Whether the window is done, as [`Self::takes_up`] has it.
    pub fn next_chosen(&mut self, answer: &ListAnswer) -> bool {
        let written = self.desk().and_then(Desk::written);
        let next = written.and_then(|written| {
            let errand = written.next_chosen(answer)?;
            Some((errand, written.path.clone()))
        });
        next.is_some_and(|(errand, path)| self.takes_up(errand, path))
    }

    /// *Open* at the end of an errand. Whether the window is done: a file was written.
    fn opens_the_written(&mut self) -> bool {
        let written = self.desk().and_then(Desk::written);
        let Some(path) = written.map(|written| written.path.clone()) else {
            return false;
        };
        self.open(path);
        true
    }

    fn read(&mut self) {
        self.all = self.files.listed(self.remember);
        self.found();
        self.last_time = self.files.last_time(self.remember);
        if let Some(wrong) = self.files.trouble() {
            crate::say!("note: {wrong}");
        }
    }

    fn found(&mut self) {
        let is_one = |row: &&Listed| {
            let place = row.path.to_string_lossy().to_lowercase();
            self.search
                .split_whitespace()
                .all(|word| place.contains(word))
        };
        self.listed = self.all.iter().filter(is_one).cloned().collect();
    }

    /// Whether a line to search in stands over the list.
    #[must_use]
    pub fn is_long(&self) -> bool {
        self.all.len() > LONG || !self.search.is_empty()
    }

    /// Only the documents are listed whose name and folder have every word of `typed` in them; all of them
    /// where that is empty.
    pub fn search(&mut self, typed: &str) {
        self.search = typed.to_lowercase();
        self.found();
    }

    /// What is searched, as it is compared: empty where nothing is.
    #[must_use]
    pub fn searched(&self) -> &str {
        &self.search
    }

    /// Whether the list has anything in it that may be shown, found by a search or not.
    #[must_use]
    pub fn shows_a_list(&self) -> bool {
        !self.all.is_empty()
    }

    /// Whether there is a list, shown or not: [`FORGET_ALL`] stands where there is.
    pub fn has_a_list(&mut self) -> bool {
        !self.all.is_empty() || !self.files.every_place().is_empty()
    }

    /// Whether [`DO_NOT_REMEMBER`] is there to be pressed: files are remembered, and nobody but the person
    /// has settled that.
    #[must_use]
    pub fn may_stop_remembering(&self) -> bool {
        self.remember == Remember::On
            && !self.files.is_private()
            && self.keeper.fixed(Name::RememberFiles).is_none()
    }

    /// *Do Not Remember Files*: the sentence that says what became of it.
    pub fn do_not_remember(&mut self) -> String {
        self.remember = Remember::Off;
        self.search.clear();
        self.files.ends();
        let trouble = self.keeper.keep_or_say(Value::RememberFiles(Remember::Off));
        self.read();
        if let Some(trouble) = trouble {
            return trouble;
        }
        if self.has_a_list() {
            format!(
                "No more files are remembered. Those of before are kept until you press {FORGET_ALL}."
            )
        } else {
            "No more files are remembered.".to_owned()
        }
    }

    /// *Look for It…*, for the document in `row`; `None` where that is not gone.
    #[must_use]
    pub fn sought(&self, row: usize) -> Option<Sought> {
        let row = self.listed.get(row).filter(|row| row.gone)?;
        let [name, _] = lines(row);
        let folder = row.path.ancestors().skip(1).find(|above| above.is_dir());
        Some(Sought {
            title: format!("Where is {name} now?"),
            folder: folder.map_or_default(Path::to_owned),
        })
    }

    /// The sentence beneath *Open…*, where there is something to say; empty otherwise.
    #[must_use]
    pub fn says(&self) -> &'static str {
        if self.files.is_private() { PRIVATE } else { "" }
    }

    /// The last documents, the last one opened first.
    #[must_use]
    pub fn listed(&self) -> &[Listed] {
        &self.listed
    }

    /// The small picture of the first page of the document in `row`, where one is kept: one small file read,
    /// which a window asks for once it stands, a row at a time. None for a document that is gone.
    #[must_use]
    pub fn picture(&self, row: usize) -> Option<Small> {
        let row = self.listed.get(row).filter(|row| !row.gone)?;
        self.files.picture_of(&row.path)
    }

    /// Whether the window before this one had documents that are still there.
    #[must_use]
    pub fn has_a_last_time(&self) -> bool {
        !self.last_time.is_empty()
    }

    /// The person chose the document in `row`. Whether it is there to be opened.
    pub fn choose(&mut self, row: usize) -> bool {
        let there = self
            .listed
            .get(row)
            .filter(|row| std::fs::metadata(&row.path).is_ok());
        self.chosen = there
            .map(|row| Place {
                path: row.path.clone(),
                // Its page is offered in the document's window, as for a file opened in any other way.
                page: 0,
            })
            .into_iter()
            .collect();
        !self.chosen.is_empty()
    }

    /// The person chose the file at `path`, in the system's dialogue or by its name.
    pub fn open(&mut self, path: PathBuf) {
        self.errand = None;
        self.chosen = vec![Place { path, page: 0 }];
    }

    /// Files were dropped on the window, each named as [`crate::dropped`] takes it.
    ///
    /// # Errors
    ///
    /// The sentence that refuses the first that is no file on this machine, where none is.
    pub fn dropped(&mut self, named: &[String]) -> Result<(), String> {
        let (mut places, mut refused) = (Vec::new(), None);
        for one in named {
            match crate::dropped(one) {
                Ok(path) => places.push(Place { path, page: 0 }),
                Err(why) => refused = refused.or(Some(why)),
            }
        }
        match refused {
            Some(why) if places.is_empty() => Err(why),
            _ => {
                self.chosen = places;
                Ok(())
            }
        }
    }

    /// *Open What Was Open Last Time*.
    pub fn open_last_time(&mut self) {
        self.chosen.clone_from(&self.last_time);
    }

    /// *Forget This File*, for the document in `row`: the sentence that says so.
    pub fn forget(&mut self, row: usize) -> String {
        let Some(path) = self.listed.get(row).map(|row| row.path.clone()) else {
            return String::new();
        };
        let said = self.files.forget(&path);
        self.read();
        said
    }

    /// *Forget All Files*: the sentence that says so.
    pub fn forget_all(&mut self) -> String {
        let said = self.files.forget_all();
        self.read();
        said
    }

    /// Every place the list names, for a window that has to take them out of the desktop's own list.
    pub fn every_place(&mut self) -> Vec<PathBuf> {
        self.files.every_place()
    }

    /// What was chosen, the first of it to be in front; nothing where nothing was.
    #[must_use]
    pub fn chosen(&self) -> &[Place] {
        &self.chosen
    }

    /// The words this program is started with again: `typed`, with which it was started, and what was
    /// chosen. `None` where nothing was, and the program ends.
    #[must_use]
    pub fn words(&self, typed: &[OsString]) -> Option<Vec<OsString>> {
        if self.chosen.is_empty() {
            return None;
        }
        let errand = self
            .errand
            .map(|errand| [WORD, errand.word()].map(OsString::from));
        let words = typed
            .iter()
            .cloned()
            .chain([OsString::from(CHOSEN)])
            .chain(errand.into_iter().flatten());
        Some(words.chain(self.chosen.iter().map(word)).collect())
    }

    /// Goes on with what was chosen, in this process's place. Comes back where nothing was, and with a
    /// sentence where this program could not be started again.
    #[must_use]
    pub fn goes_on(&self, typed: &[OsString]) -> Option<String> {
        let words = self.words(typed)?;
        let again = std::env::current_exe().and_then(|program| started_again(&program, &words));
        again.err().map(|error| {
            format!("the file was not opened: this program did not start again: {error}")
        })
    }
}

/// `place` as a word of a command line: with its page, unless its name has the sign in it that would
/// begin one.
fn word(place: &Place) -> OsString {
    let mut word = place.path.clone().into_os_string();
    let ambiguous = word.as_encoded_bytes().contains(&b'#');
    if place.page > 0 && !ambiguous {
        word.push(format!("#page={}", place.page.saturating_add(1)));
    }
    word
}

/// `program` with `words`, in this one's place.
#[cfg(unix)]
fn started_again(program: &Path, words: &[OsString]) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt as _;
    Err(std::process::Command::new(program).args(words).exec())
}

/// `program` with `words`, beside this one, which ends.
#[cfg(not(unix))]
fn started_again(program: &Path, words: &[OsString]) -> std::io::Result<()> {
    std::process::Command::new(program).args(words).spawn()?;
    Ok(())
}

/// `row` as two lines, as in *Open Recent…*.
#[must_use]
pub fn lines(row: &Listed) -> [String; 2] {
    remembered::lines(row)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start(chosen: Vec<Place>) -> Start {
        let mut start = Start::of(Files::default(), Remember::Ask);
        start.chosen = chosen;
        start
    }

    /// What was typed at the start stands before the file, and a page goes with the file except where
    /// the file's name could be read as one.
    #[test]
    fn the_program_goes_on_with_the_words_it_was_started_with() {
        let place = |path: &str, page| Place {
            path: PathBuf::from(path),
            page,
        };
        let typed = [OsString::from("--private")];
        assert_eq!(start(Vec::new()).words(&typed), None);
        let chosen = vec![
            place("/a b.pdf", 0),
            place("/c.pdf", 4),
            place("/d#e.pdf", 4),
        ];
        assert_eq!(
            start(chosen).words(&typed),
            Some(
                ["--private", CHOSEN, "/a b.pdf", "/c.pdf#page=5", "/d#e.pdf"]
                    .map(OsString::from)
                    .to_vec()
            )
        );
    }

    /// One file of several that is on this machine is opened; an address alone is refused.
    #[test]
    fn a_drop_is_held_to_the_rule_of_every_drop() {
        let mut dropped = start(Vec::new());
        let address = "https://example.org/a.pdf".to_owned();
        assert!(dropped.dropped(std::slice::from_ref(&address)).is_err());
        assert_eq!(dropped.words(&[]), None);
        let here = std::env::temp_dir().join("a.pdf").display().to_string();
        assert_eq!(dropped.dropped(&[address, here.clone()]), Ok(()));
        assert_eq!(
            dropped.words(&[]),
            Some([OsString::from(CHOSEN), OsString::from(here)].into())
        );
    }

    /// The pages' own errand is handed to the document's window in words; the others are done here, and a
    /// file dropped on a tile is held to the rule of every drop.
    #[test]
    fn an_errand_on_the_pages_goes_with_the_document_and_any_other_stays() {
        let here = std::env::temp_dir().join("none.pdf");
        let mut pages = start(Vec::new());
        assert_eq!(pages.dropped_on(Errand::BlackOut, &[]).ok(), None);
        assert!(pages.takes_up(Errand::BlackOut, here.clone()));
        assert_eq!(
            pages.words(&[]),
            Some(vec![
                OsString::from(CHOSEN),
                OsString::from(WORD),
                OsString::from("black-out"),
                here.clone().into_os_string(),
            ])
        );
        let mut stays = start(Vec::new());
        assert!(stays.desk().is_none());
        let named = [here.display().to_string()];
        assert_eq!(stays.dropped_on(Errand::Smaller, &named), Ok(false));
        assert!(stays.desk().is_some());
        assert_eq!(stays.words(&[]), None);
    }

    /// Closing what was chosen here leads back here with the words of the beginning, and closing a
    /// document that was named on a command line leads nowhere.
    #[test]
    fn it_goes_back_only_to_where_it_came_from() {
        let mut typed = start(vec![Place {
            path: PathBuf::from("/a.pdf"),
            page: 0,
        }]);
        typed.chosen.push(Place {
            path: PathBuf::from("/b.pdf"),
            page: 0,
        });
        let private = [OsString::from("--private")];
        let again = typed.words(&private).expect("two were chosen");
        assert_eq!(before_the_choice(again.into_iter()), Some(private.to_vec()));
        let named = ["--private", "/a.pdf"].map(OsString::from);
        assert_eq!(before_the_choice(named.into_iter()), None);
    }

    /// A window without a document whose list, in a folder of this test's own, names `names`; none of
    /// them is there.
    fn listing(folder: &Path, names: &[String]) -> Start {
        let _ = std::fs::remove_dir_all(folder);
        std::fs::create_dir_all(folder).expect("a folder");
        let mut files = Files::kept_at(Some(folder.join("files.txt")), false);
        for (document, name) in (1..).zip(names) {
            let path = folder.join("moved away").join(name);
            files.arrived(viewer_core::DocumentId(document), &path, Remember::On, None);
        }
        files.window_closed();
        Start::of(files, Remember::On)
    }

    /// A list that is long is searched by every word of a name or a folder, in any letters.
    #[test]
    fn a_long_list_is_searched() {
        let folder = std::env::temp_dir().join(format!("quorra-search-{}", std::process::id()));
        let mut names: Vec<String> = (0..8).map(|at| format!("letter {at}.pdf")).collect();
        assert!(!listing(&folder, &names).is_long());
        names.push("Rent of May.pdf".to_owned());
        let mut start = listing(&folder, &names);
        assert!(start.is_long());
        start.search("may RENT");
        assert_eq!(start.listed().len(), 1);
        assert!(
            start.is_long(),
            "the line stays while something is searched"
        );
        start.search("moved letter");
        assert_eq!(start.listed().len(), 8);
        start.search("nothing of it");
        assert_eq!(start.listed().len(), 0);
        start.search("");
        assert_eq!(start.listed().len(), 9);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A document that is gone is looked for from the nearest folder that is still there, and no more are
    /// remembered once the person said so, while the list of before waits to be forgotten.
    #[test]
    fn what_is_gone_is_looked_for_and_remembering_ends() {
        let folder = std::env::temp_dir().join(format!("quorra-sought-{}", std::process::id()));
        let mut start = listing(&folder, &["letter.pdf".to_owned()]);
        assert_eq!(
            start.sought(0),
            Some(Sought {
                title: "Where is letter.pdf now?".to_owned(),
                folder: folder.clone(),
            })
        );
        assert_eq!(start.sought(1), None);
        assert!(start.may_stop_remembering());
        let said = start.do_not_remember();
        assert!(!start.may_stop_remembering() && start.listed().is_empty());
        assert!(start.has_a_list(), "{said}");
        start.forget_all();
        assert!(!start.has_a_list());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
