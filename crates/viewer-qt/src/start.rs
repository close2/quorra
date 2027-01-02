//! The window of `quorra-qt` started without a document (ADR 11405), as `cpp/start.cpp` reads it.
//! What it shows and what each press means is [`viewer_host::start`]'s.

use std::path::PathBuf;

use viewer_host::errand::desk::{Desk, STOP, Stage};
use viewer_host::errand::{Errand, HEADING};
use viewer_host::list_dialogue::ListAsked;
use viewer_host::message_line::ActDoes;
use viewer_host::remembered::pictures;
use viewer_host::smaller::{Did, Id, Shown};
use viewer_host::start::{self, Came, Start};

use crate::asked::AList;
use crate::bridge::ffi::{QtDrawing, QtSmaller};

/// [`Start`], with what the desktop's own list is to be told of it (ADR 11406).
#[derive(Debug)]
pub struct Starting {
    start: Start,
    forgotten: Vec<PathBuf>,
    /// What the last drop on a tile was refused for.
    refusal: String,
    /// The list of what is next, while it is up.
    next: Option<ListAsked>,
}

/// Shows the window until a document is chosen in it, or it is closed, and answers `start` with what
/// was. `quit_after` is [`crate::run`]'s.
#[must_use]
pub fn choose(start: Start, quit_after: i32) -> Start {
    let mut starting = Starting {
        start,
        forgotten: Vec::new(),
        refusal: String::new(),
        next: None,
    };
    crate::bridge::ffi::run_qt_start(&mut starting, quit_after);
    starting.start
}

/// The words that never change, in the order `cpp/start.cpp` names them.
pub(crate) fn start_words() -> Vec<String> {
    [
        start::TITLE,
        start::OPEN,
        start::DROP_HERE,
        start::LAST_FILES,
        start::LAST_TIME,
        start::FORGET_ONE,
        start::FORGET_ALL,
        start::DO_NOT_REMEMBER,
        start::LOOK_FOR_IT,
        start::SEARCH,
        start::NONE_FOUND,
        HEADING,
    ]
    .map(str::to_owned)
    .into()
}

impl Starting {
    pub(crate) fn says(&self) -> String {
        self.start.says().to_owned()
    }

    /// Each document as two lines, its name and what is said of it.
    pub(crate) fn rows(&self) -> Vec<String> {
        let rows = self.start.listed().iter();
        rows.flat_map(start::lines).collect()
    }

    pub(crate) fn gone(&self, row: usize) -> bool {
        self.start.listed().get(row).is_none_or(|row| row.gone)
    }

    pub(crate) fn picture(&self, row: usize) -> crate::bridge::ffi::QtPage {
        let picture = self.start.picture(row).map(|small| small.image());
        crate::host::qt_page(String::new(), picture.as_ref())
    }

    #[expect(clippy::unused_self, reason = "the bridge asks what it is given")]
    pub(crate) const fn picture_extent(&self) -> [u32; 2] {
        [pictures::WIDE, pictures::HIGH]
    }

    pub(crate) fn has_a_last_time(&self) -> bool {
        self.start.has_a_last_time()
    }

    pub(crate) fn shows_a_list(&self) -> bool {
        self.start.shows_a_list()
    }

    pub(crate) fn has_a_list(&mut self) -> bool {
        self.start.has_a_list()
    }

    pub(crate) fn is_long(&self) -> bool {
        self.start.is_long()
    }

    pub(crate) fn search(&mut self, typed: &str) {
        self.start.search(typed);
    }

    pub(crate) fn searched(&self) -> String {
        self.start.searched().to_owned()
    }

    pub(crate) fn may_stop_remembering(&self) -> bool {
        self.start.may_stop_remembering()
    }

    pub(crate) fn do_not_remember(&mut self) -> String {
        self.start.do_not_remember()
    }

    /// What the dialogue that looks for the document in `row` is called, and the folder it begins in;
    /// nothing where that is not gone.
    pub(crate) fn sought(&self, row: usize) -> Vec<String> {
        self.start.sought(row).map_or_else(Vec::new, |sought| {
            vec![sought.title, sought.folder.to_string_lossy().into_owned()]
        })
    }

    pub(crate) fn choose(&mut self, row: usize) -> bool {
        self.start.choose(row)
    }

    pub(crate) fn open(&mut self, path: &str) {
        self.start.open(PathBuf::from(path));
    }

    pub(crate) fn dropped(&mut self, named: &str) -> String {
        let named: Vec<String> = named.lines().map(str::to_owned).collect();
        self.start.dropped(&named).err().unwrap_or_default()
    }

    pub(crate) fn open_last_time(&mut self) {
        self.start.open_last_time();
    }

    pub(crate) fn forget(&mut self, row: usize) -> String {
        let listed = self.start.listed().get(row);
        self.forgotten = listed.map(|row| row.path.clone()).into_iter().collect();
        self.start.forget(row)
    }

    pub(crate) fn forget_all(&mut self) -> String {
        self.forgotten = self.start.every_place();
        self.start.forget_all()
    }

    /// What the last press took out of the list, for the desktop's.
    pub(crate) fn take_forgotten(&mut self) -> Vec<String> {
        let gone = std::mem::take(&mut self.forgotten);
        gone.iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect()
    }
}

/// The errands that need no document on the screen (ADR 11657). What each call is for stands at its
/// declaration in `crate::bridge`.
#[expect(clippy::unused_self, reason = "the bridge calls them so")]
impl Starting {
    pub(crate) fn tiles(&self) -> Vec<String> {
        let words = |one: Errand| [one.command(), one.sentence(), one.asks_for()];
        let all = Errand::ALL.into_iter().flat_map(words);
        all.map(str::to_owned).collect()
    }

    pub(crate) fn tile_picture(&self, row: usize, right_to_left: bool) -> Vec<f32> {
        Errand::ALL.get(row).map_or_default(|errand| {
            crate::host::picture_steps(errand.command(), true, right_to_left)
        })
    }

    pub(crate) fn takes_up(&mut self, row: usize, path: &str) -> bool {
        let errand = Errand::ALL.get(row).copied();
        errand.is_some_and(|errand| self.start.takes_up(errand, PathBuf::from(path)))
    }

    pub(crate) fn dropped_on(&mut self, row: usize, named: &str) -> bool {
        self.refusal.clear();
        let Some(errand) = Errand::ALL.get(row).copied() else {
            return false;
        };
        let named: Vec<String> = named.lines().map(str::to_owned).collect();
        match self.start.dropped_on(errand, &named) {
            Ok(done) => done,
            Err(why) => {
                self.refusal = why;
                false
            }
        }
    }

    pub(crate) fn refusal(&self) -> String {
        self.refusal.clone()
    }

    pub(crate) fn stage(&self) -> u8 {
        match self.start.desk().map(Desk::stage) {
            None | Some(Stage::Nothing) => 0,
            Some(Stage::Asks(_)) => 1,
            Some(Stage::InRows(_)) => 2,
        }
    }

    pub(crate) fn stage_number(&self) -> u64 {
        self.start.desk().map_or(0, Desk::number)
    }

    pub(crate) fn errand_says(&self) -> [String; 2] {
        let desk = self.start.desk();
        desk.map_or_default(|desk| [desk.says(), desk.longer()].map(str::to_owned))
    }

    pub(crate) fn errand_acts(&self) -> Vec<String> {
        let Some(desk) = self.start.desk() else {
            return Vec::new();
        };
        let offers = desk.offers().into_iter().map(|act| act.label);
        let stop = desk.can_stop().then_some(STOP);
        offers.chain(stop).map(str::to_owned).collect()
    }

    pub(crate) fn errand_act(&mut self, act: usize) -> u8 {
        let Some(desk) = self.start.desk_mut() else {
            return 0;
        };
        let does: Option<ActDoes> = desk.offers().get(act).map(|act| act.does);
        let Some(does) = does else {
            desk.stop();
            return 0;
        };
        match self.start.offered(&does) {
            Came::Nothing => 0,
            Came::Done => 1,
            Came::Asks(asked) => {
                self.next = Some(asked);
                2
            }
        }
    }

    pub(crate) fn next(&self) -> Box<AList> {
        Box::new(AList::of(self.next.clone().unwrap_or_default()))
    }

    pub(crate) fn next_chosen(&mut self, list: Box<AList>) -> bool {
        self.start.next_chosen(&list.into_parts().0)
    }

    pub(crate) fn errand_interval(&self) -> i32 {
        let wait = self.start.desk().and_then(Desk::interval);
        wait.map_or(-1, |wait| {
            i32::try_from(wait.as_millis()).unwrap_or(i32::MAX)
        })
    }

    /// Does `what` with the errand, where one was begun.
    fn desk(&mut self, what: impl FnOnce(&mut Desk)) {
        if let Some(desk) = self.start.desk_mut() {
            what(desk);
        }
    }

    pub(crate) fn errand_look(&mut self) {
        self.desk(|desk| {
            let _all_is_read_again = desk.look(|| None);
        });
    }

    pub(crate) fn errand_list(&self) -> Box<AList> {
        let asked = match self.start.desk().map(Desk::stage) {
            Some(Stage::Asks(asked)) => asked.clone(),
            _ => ListAsked::default(),
        };
        Box::new(AList::of(asked))
    }

    pub(crate) fn errand_answered(&mut self, list: Box<AList>, answered: bool) {
        self.desk(|desk| {
            if answered {
                desk.answered(list.into_parts().0);
            } else {
                desk.put_away();
            }
        });
    }

    pub(crate) fn smaller(&self) -> QtSmaller {
        crate::host::stated_smaller(self.in_rows())
    }

    /// The dialogue that is rows, where it is up.
    fn in_rows(&self) -> Option<Shown> {
        match self.start.desk().map(Desk::stage) {
            Some(Stage::InRows(shown)) => Some(*shown),
            _ => None,
        }
    }

    fn smaller_did(&mut self, did: Did) {
        self.desk(|desk| desk.did(did, || None));
    }

    pub(crate) fn smaller_pressed(&mut self, id: u32) {
        if let Some(id) = Id::numbered(id) {
            self.smaller_did(Did::Pressed(id));
        }
    }

    pub(crate) fn smaller_typed(&mut self, id: u32, typed: &str) {
        if let Some(id) = Id::numbered(id) {
            self.smaller_did(Did::Typed(id, typed.to_owned()));
        }
    }

    pub(crate) fn smaller_held(&mut self, id: u32, down: bool) {
        if let Some(id) = Id::numbered(id) {
            self.smaller_did(Did::Held(id, down));
        }
    }

    pub(crate) fn smaller_drawing(&self, original: bool) -> QtDrawing {
        crate::host::stated_drawing(self.in_rows().as_ref(), original)
    }

    pub(crate) fn smaller_goes_back(&mut self) -> bool {
        self.start.desk_mut().is_some_and(Desk::goes_back)
    }

    pub(crate) fn smaller_goes_on(&mut self) -> bool {
        let desk = self.start.desk_mut();
        desk.is_some_and(|desk| desk.goes_on(|| None))
    }

    pub(crate) fn smaller_copied(&mut self) -> String {
        let desk = self.start.desk_mut();
        desk.and_then(Desk::for_the_clipboard).unwrap_or_default()
    }

    pub(crate) fn smaller_stopped(&mut self) {
        self.smaller_did(Did::Stopped);
    }

    pub(crate) fn smaller_closed(&mut self) {
        self.desk(Desk::put_away);
    }

    pub(crate) fn asks_where(&self) -> [String; 2] {
        let asked = self.start.desk().and_then(Desk::asks_where);
        asked.map_or_default(|(title, folder, name)| {
            let begins = folder.unwrap_or_default().join(name);
            [title.to_owned(), begins.to_string_lossy().into_owned()]
        })
    }

    pub(crate) fn save(&mut self, path: &str) {
        self.desk(|desk| desk.save(std::path::Path::new(path)));
    }
}
