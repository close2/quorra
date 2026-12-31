//! The window of a program that was started without a document (ADR 11405): *Open…*, a place to drop a
//! file, and beneath them the last documents, where the person wants them remembered.
//!
//! **It is a program of its own as far as the document's window is concerned.** What was chosen in it
//! is opened by starting this program again, in this one's place, with the words it was started with
//! and the file after them. So a document chosen here opens exactly as one named on a command line
//! does, by the one launch path there is and at its cost, and nothing of this stands on that path. Only
//! behind the C interface a caller opens [`Start::chosen`] in the window it already has (ADR 11443).
//!
//! What is here is what every toolkit's window of the kind shares: what it shows, and what each press
//! means. How it looks is the toolkit's.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::kept_settings::{Keeper, Name, Value};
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

/// What stands beneath the button in a private window.
const PRIVATE: &str = "This is a private window: it remembers none of the files you open in it.";

/// The window's own state.
#[derive(Debug)]
pub struct Start {
    files: Files,
    remember: Remember,
    listed: Vec<Listed>,
    last_time: Vec<Place>,
    /// What was chosen, once something was.
    chosen: Vec<Place>,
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
        Self::of(keeper.files(), remember)
    }

    /// [`Self::new`] of a list that is already found, for a caller with a place of its own for it.
    #[must_use]
    pub fn of(files: Files, remember: Remember) -> Self {
        let mut start = Self {
            files,
            remember,
            listed: Vec::new(),
            last_time: Vec::new(),
            chosen: Vec::new(),
        };
        start.read();
        start
    }

    fn read(&mut self) {
        self.listed = self.files.listed(self.remember);
        self.last_time = self.files.last_time(self.remember);
        if let Some(wrong) = self.files.trouble() {
            crate::say!("note: {wrong}");
        }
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
        let words = typed.iter().cloned();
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
        Start {
            files: Files::default(),
            remember: Remember::Ask,
            listed: Vec::new(),
            last_time: Vec::new(),
            chosen,
        }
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
                ["--private", "/a b.pdf", "/c.pdf#page=5", "/d#e.pdf"]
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
        assert_eq!(dropped.words(&[]), Some(vec![OsString::from(here)]));
    }
}
