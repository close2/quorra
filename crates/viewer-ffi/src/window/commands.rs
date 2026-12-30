//! The menus, the tools and the find bar of a C caller's window: a command chosen, a field typed
//! into, a copy saved where the person says (ADRs 11172, 11173 and 11204).

use std::path::Path;

use viewer_core::{Answer, Query};
use viewer_host::clean::Copying;
use viewer_host::list_dialogue::ListOf;
use viewer_host::menu::Entry;
use viewer_host::native_window::NativeWindow as _;
use viewer_host::{Key, Mode, Modifiers, tools};

use super::Window;
use crate::keyboard::{ActKind, SYSTEM};
use crate::ribbon::{self, RibbonState, RibbonStep};
use crate::tools::FieldTextKind;
use crate::{Status, menu};

impl Window {
    /// [`Self::press`] with every modifier, answering also whether the window took the press. With
    /// Alt it takes only a chord of the table's and leaves every other to the caller's system, which
    /// has menus and a window of its own to move with them (ADR 11148 point 5).
    pub fn press_held(&mut self, key: Key, held: Modifiers) -> (ActKind, f32, bool) {
        let mode = Mode::of(&self.state.presenting);
        if held.alt && viewer_host::meaning(SYSTEM, key, held, mode, self.waiting()).is_none() {
            return (ActKind::Nothing, 0.0, false);
        }
        let (act, by) = self.press(key, held);
        (act, by, true)
    }

    /// A person chose the row at `index` of the menus, or pressed its button: what its chord means,
    /// done or handed back as [`Self::press`] does.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where the menus have no such row.
    pub fn choose(&mut self, index: usize) -> Result<(ActKind, f32), Status> {
        let entry = menu::rows().get(index).ok_or(Status::OutOfRange)?;
        let answer = self.choose_entry(entry);
        self.settle();
        Ok(answer)
    }

    pub(super) fn choose_entry(&mut self, entry: &Entry) -> (ActKind, f32) {
        // A synchronous sound or movie holds the reader against a menu as against a key (ADR 3343).
        if let Some(held) = self.state.held() {
            self.say(held);
            return (ActKind::Nothing, 0.0);
        }
        if let Some(why) = menu::reason(Some(self), entry) {
            self.say(why);
            return (ActKind::Nothing, 0.0);
        }
        let chosen = viewer_host::menu::chosen(SYSTEM, &mut self.state, entry);
        let answer = self.act_on(chosen.decided);
        if let Some(said) = chosen.said {
            self.say(&said);
        }
        if chosen.notices {
            return (ActKind::Said, 0.0);
        }
        match chosen.files {
            Some(files) => ActKind::of(viewer_host::WindowAct::Files(files)),
            None => answer,
        }
    }

    /// The document that was `shown` as the caller's dialogue opened ([`Self::document_shown`])
    /// saved as another file at `place`. Where another is in front by now nothing is written, which
    /// is said (ADRs 10011 and 10842).
    pub fn save_copy(&mut self, shown: u64, place: &Path) {
        if shown == self.document_shown() {
            match self.copying.take() {
                Some(copying) => self.save_a_made_copy(place.to_owned(), copying),
                None => self.save_a_copy(place.to_owned()),
            }
        } else {
            self.copying = None;
            self.say("Another document is in front by now, so no copy was written.");
        }
        self.settle();
    }

    /// The name a dialogue starts with for a copy: the one a save beside the document takes, so
    /// that a person who only agrees does not aim at the document itself.
    #[must_use]
    pub fn copy_name(&self) -> String {
        if let Some(copying) = &self.copying {
            return copying.begins(&self.state.showing.path).1;
        }
        viewer_host::saving::named_after(&self.state.showing.path, ".edited.pdf")
            .unwrap_or_default()
    }

    /// *Save a Clean Copy…*: the caller has a dialogue for the place and none for the ticks, so the
    /// copy is the one of a dialogue nobody ticked anything in, and what that dialogue says first is
    /// said (ADR 11330). [`Self::save_copy`] makes it.
    pub(super) fn ask_for_a_clean_copy(&mut self) -> ActKind {
        if let ListOf::CleanCopy(choosing) = self.clean_copy_of_the_front() {
            self.say(&choosing.about().join(" "));
            self.copying = Some(Copying::Clean(choosing.chosen()));
        }
        ActKind::SaveCopy
    }

    /// *Save a Copy without a Password…*: what its dialogue says first is said, and the caller's
    /// dialogue for the place is the answer (ADR 11375).
    pub(super) fn ask_for_an_unlocked_copy(&mut self) -> ActKind {
        let Some(ListOf::UnlockedCopy(told)) = self.locked_copy_of_the_front(true) else {
            return ActKind::Said;
        };
        self.say(&told.asked_without().about.join(" "));
        self.copying = Some(Copying::Unlocked);
        ActKind::SaveCopy
    }

    /// The find bar's words as they are typed: the places on the page shown that hold them are
    /// marked, and nothing further is looked for, as in the toolkit windows.
    pub fn find_words(&mut self, needle: &str) {
        needle.clone_into(&mut self.state.needle);
        self.repaint();
        self.settle();
    }

    /// What the bar says beside its words: how many places on the page hold them, and which of
    /// those is marked, or that there is none.
    #[must_use]
    pub fn find_standing(&self) -> String {
        let viewer = &self.state.viewer;
        let needle = &self.state.needle;
        if needle.is_empty() {
            return String::new();
        }
        let Answer::Page { index: page, .. } = viewer.query(Query::CurrentPage) else {
            return String::new();
        };
        let found = match viewer.query(Query::Find(needle)) {
            Answer::Found(found) => found,
            _ => Vec::new(),
        };
        let marked = match viewer.query(Query::Selection) {
            Answer::Selected(selected) => selected.quads,
            _ => Vec::new(),
        };
        let standing = found.iter().position(|place| *place == marked);
        viewer_host::finding::beside_the_words(
            needle,
            page,
            (found.len(), standing),
            &self.state.showing.search,
        )
    }

    /// Whether what the tools show is another thing than when this was last asked. `panel` is
    /// whether the caller shows the side panel. A tool taken up since brings its bar here, however
    /// it was taken up ([`tools::look`]).
    pub fn tools_moved(&mut self, panel: bool) -> bool {
        let now = tools::look(&mut self.state, SYSTEM, self.scale, panel);
        if self.look.as_ref() == Some(&now) {
            return false;
        }
        self.look = Some(now);
        true
    }

    /// What the fields show, as [`Self::tools_moved`] last looked.
    #[must_use]
    pub fn field_text(&self, field: FieldTextKind) -> &str {
        let look = self.look.as_ref();
        match field {
            FieldTextKind::Page => look.map_or("", |look| &look.page.shown),
            FieldTextKind::Of => look.map_or("", |look| &look.page.beside),
            FieldTextKind::Size => look.map_or("", |look| &look.size.shown),
            FieldTextKind::Refused => &self.typed_wrong,
        }
    }

    /// A person chose the task at `index`.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the last.
    pub fn choose_task(&mut self, index: u32) -> Result<(), Status> {
        self.state.tools.task = crate::tools::task(index).ok_or(Status::OutOfRange)?;
        self.settle();
        Ok(())
    }

    /// A person typed a page into its field: turned to, or `false` with the sentence that says why
    /// there is none, which is said too.
    pub fn type_page(&mut self, typed: &str) -> bool {
        let meant = tools::page_typed(&self.state.viewer, typed);
        self.typed(meant)
    }

    /// A person typed a size into its field, or chose one from its list, answered as
    /// [`Self::type_page`] is.
    pub fn type_size(&mut self, typed: &str) -> bool {
        self.typed(tools::size_typed(typed))
    }

    fn typed(&mut self, meant: Result<viewer_core::Command, String>) -> bool {
        self.typed_wrong = match meant {
            Ok(command) => {
                self.dispatch(command);
                String::new()
            }
            Err(said) => {
                self.say(&said);
                said
            }
        };
        self.settle();
        self.typed_wrong.is_empty()
    }

    /// How the ribbon stands.
    #[must_use]
    pub fn ribbon(&self) -> RibbonState {
        RibbonState::of(self.state.tools)
    }

    /// The ribbon takes `of_it`, and is put as `state` says first where it begins there.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] for a state or a tab that states nothing.
    pub fn step_the_ribbon(
        &mut self,
        state: RibbonState,
        of_it: RibbonStep,
        tab: u32,
    ) -> Result<(), Status> {
        if of_it == RibbonStep::Begin {
            state.put(&mut self.state.tools)?;
        }
        if let Some(said) = ribbon::step(&mut self.state.tools, of_it, tab)? {
            self.say(said);
        }
        self.settle();
        Ok(())
    }

    /// The tool of the row at `index` is taken up and stays in the hand after each use: a double
    /// click on its button, whose first click may have put it down.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where the menus have no such row.
    pub fn keep_tool(&mut self, index: usize) -> Result<(), Status> {
        if index >= menu::rows().len() {
            return Err(Status::OutOfRange);
        }
        if !self.state.showing.annotating.is_armed() {
            self.choose(index)?;
        }
        tools::keep_in_the_hand(&mut self.state);
        if self.state.showing.annotating.is_armed() {
            self.say("The tool stays until you put it down with Escape.");
        }
        self.settle();
        Ok(())
    }

    /// Whatever is in the hand is put down: the button that shows it was pressed.
    pub fn put_tool_down(&mut self) {
        if let Some(said) = tools::put_down(&mut self.state) {
            self.say(said);
            self.repaint();
        }
        self.settle();
    }

    /// Escape's step back among the tools: the thing begun, the tool, the bar, one at a press
    /// (ADR 10752). `false` where there was none, so that the key keeps its other meanings.
    pub(super) fn step_back(&mut self) -> bool {
        let Some(said) = tools::step_back(&mut self.state) else {
            return false;
        };
        self.say(said);
        self.repaint();
        true
    }
}

#[cfg(test)]
mod tests {
    use viewer_host::menu::ENTRIES;

    use super::*;

    /// The entry of the table a test names, as the menus count it.
    fn row(label: &str) -> usize {
        menu::rows()
            .iter()
            .position(|entry| entry.label == label)
            .expect("a row of that name")
    }

    /// Without a window two rows can be used and every other says why not, and none is ticked.
    #[test]
    fn a_caller_without_a_window_is_told_what_opens_one() {
        let states = menu::states(None);
        // Where Save goes is no choice in a window whose system has no way built of putting a file in place.
        assert_eq!(states.len(), menu::rows().len());
        assert_eq!(states.len(), ENTRIES.len());
        let usable: Vec<_> = states
            .iter()
            .zip(menu::rows())
            .filter(|(state, _)| **state == 0)
            .map(|(_, entry)| entry.label)
            .collect();
        assert_eq!(usable, ["Open…", "Find a Command…", "Third-Party Notices"]);
        let print = &menu::rows()[row("Print…")];
        assert!(menu::reason(None, print).is_some_and(|said| said.contains("No document")));
        let chosen = menu::chosen_without_a_document;
        assert_eq!(chosen(row("Open…")), Ok(ActKind::OpenDocument));
        assert_eq!(chosen(row("Find a Command…")), Ok(ActKind::FindCommand));
        assert_eq!(chosen(row("Print…")), Err(Status::NoAnswer));
        let ctrl = |key| {
            let held = Modifiers {
                shift: false,
                ctrl: true,
                alt: false,
            };
            menu::pressed_without_a_document(key, held)
        };
        assert_eq!(ctrl(Key::O), Some(ActKind::OpenDocument));
        assert_eq!(ctrl(Key::P), None);
    }

    /// A chord is written as Windows writes one, and a picture as path data that begins a figure
    /// and closes one.
    #[test]
    fn a_row_says_its_chord_and_its_picture() {
        use crate::menu::MenuTextKind;
        let said = |label: &str, kind: MenuTextKind| kind.of(&menu::rows()[row(label)]);
        assert_eq!(said("Save a Copy…", MenuTextKind::Chord), "Ctrl+Shift+S");
        assert_eq!(said("Details…", MenuTextKind::Heading), "File");
        assert_eq!(said("Single Page", MenuTextKind::Submenu), "Page Layout");
        assert_eq!(said("Find Next", MenuTextKind::Chord), "F3");
        let picture = said("Save", MenuTextKind::Picture);
        assert!(picture.starts_with("F1 M"), "{picture}");
        assert!(picture.ends_with(" Z"), "{picture}");
        let large = said("Next Page", MenuTextKind::LargePicture);
        assert!(large.starts_with("F1 M") && large != said("Next Page", MenuTextKind::Picture));
        assert_eq!(said("Previous Page", MenuTextKind::Lines), "Previous\nPage");
        assert_eq!(
            said("Single Page", MenuTextKind::SubmenuLines),
            "Page\nLayout"
        );
        let of_the_menu = said("Single Page", MenuTextKind::SubmenuLargePicture);
        assert!(of_the_menu.starts_with("F1 M"), "{of_the_menu}");
        assert_eq!(said("Save", MenuTextKind::SubmenuPicture), "");
    }

    /// One command changes the form, and what the person was doing stays: the page, the task and
    /// the tool in the hand.
    #[test]
    fn a_change_of_form_loses_nothing() {
        let mut window = three_pages("form.pdf");
        assert!(window.type_page("2"));
        window.choose(row("Text Box")).expect("a row");
        for (label, form) in [("Large with Words", 1), ("Small in One Row", 0)] {
            window.choose(row(label)).expect("a row");
            assert!(window.tools_moved(false) || form == u32::from(cfg!(windows)));
            assert_eq!(window.ribbon().form, form, "{label}");
            assert_eq!(page_shown(&window), 1);
            assert!(window.state.showing.annotating.is_armed(), "{label}");
            assert_eq!(window.state.tools.task, viewer_host::menu::Task::Comment);
        }
    }

    /// A command chosen from the list stands at its head the next time.
    #[test]
    fn a_command_used_comes_first() {
        let mut window = three_pages("used.pdf");
        let print = row("Print…");
        window.command_used(print).expect("a row");
        let found = crate::FoundCommands::look(Some(&window), String::new());
        assert_eq!(found.row(0).map(|(row, _)| row), Some(print));
        assert_eq!(
            window.command_used(menu::rows().len()),
            Err(Status::OutOfRange)
        );
    }

    /// A window on a document of three pages that shows one word twice on its first page, once on
    /// its last.
    fn three_pages(name: &str) -> Window {
        use std::fmt::Write as _;
        let shown = |words: &[&str]| {
            let mut content = String::from("BT /F0 20 Tf 20 300 Td ");
            for word in words {
                write!(content, "({word}) Tj 0 -40 Td ").expect("write");
            }
            content.push_str("ET");
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            )
        };
        let page = |contents: u32| {
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents {contents} 0 R \
                 /Resources << /Font << /F0 9 0 R >> >> >>"
            )
        };
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_owned(),
            page(6),
            page(7),
            page(8),
            shown(&["harbour", "and", "harbour"]),
            shown(&["nothing"]),
            shown(&["harbour"]),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        ];
        let mut pdf = String::from("%PDF-1.7\n");
        let mut table = String::from("xref\n0 10\n0000000000 65535 f \n");
        for (number, object) in (1..).zip(&objects) {
            writeln!(table, "{:010} 00000 n ", pdf.len()).expect("write");
            writeln!(pdf, "{number} 0 obj\n{object}\nendobj").expect("write");
        }
        let start = pdf.len();
        // A document called broken has no table, so that an update has nothing to follow.
        if !name.starts_with("broken") {
            pdf.push_str(&table);
        }
        write!(
            pdf,
            "trailer\n<< /Size 10 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
        )
        .expect("write");
        let path = std::env::temp_dir().join(format!("quorra-ffi-{}-{name}", std::process::id()));
        std::fs::write(&path, pdf).expect("the document is written");
        let mut window =
            Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
        window.resize(400, 400, 1.0).expect("resize");
        let _ = window.take_owed();
        std::fs::remove_file(path).expect("the document is removed");
        window
    }

    /// The page in front, counted from zero.
    fn page_shown(window: &Window) -> usize {
        match window.state.viewer.query(Query::CurrentPage) {
            Answer::Page { index, .. } => index,
            other => panic!("a page is in front, not {other:?}"),
        }
    }

    /// Every sentence the window owes, taken.
    fn said(window: &mut Window) -> Vec<String> {
        let owed = window.take_owed();
        (0..owed.len())
            .filter(|index| owed.kind(*index) == Some(crate::OwedKind::Said))
            .filter_map(|index| owed.text(index).ok().map(str::to_owned))
            .collect()
    }

    /// A row does what its chord does: the page turns, and what is the caller's comes back as an
    /// act; a dimmed one says why and does nothing.
    #[test]
    fn a_chosen_row_does_what_its_chord_does() {
        let mut window = three_pages("chosen.pdf");
        assert_eq!(
            window.choose(row("Next Page")).expect("a row").0,
            ActKind::Nothing
        );
        assert_eq!(page_shown(&window), 1);
        for (label, act) in [
            ("Open…", ActKind::OpenDocument),
            ("Find…", ActKind::Find),
            ("Save a Copy…", ActKind::SaveCopy),
            ("Third-Party Notices", ActKind::Notices),
        ] {
            assert_eq!(window.choose(row(label)).expect("a row").0, act, "{label}");
        }
        let (dimmed, why) = (0..menu::rows().len())
            .find_map(|index| {
                let why = menu::reason(Some(&window), &menu::rows()[index])?;
                Some((index, why))
            })
            .expect("something needs what this document has not");
        let _ = said(&mut window);
        assert_eq!(
            window.choose(dimmed).expect("a row").0,
            ActKind::Nothing,
            "{why}"
        );
        assert!(
            said(&mut window).iter().any(|sentence| sentence == why),
            "{why}"
        );
        assert_eq!(
            window.choose(menu::rows().len()).err(),
            Some(Status::OutOfRange)
        );
    }

    /// *Save a Clean Copy…* is the caller's save dialogue, with a name of its own, and the copy its
    /// answer makes is the clean one; a plain copy asked for afterwards is a plain one (ADR 11330).
    #[test]
    fn a_clean_copy_goes_through_the_callers_save_dialogue() {
        let mut window = three_pages("cleaned.pdf");
        let directory =
            std::env::temp_dir().join(format!("quorra-ffi-clean-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a directory");
        let place = directory.join("copy.pdf");
        let _ = said(&mut window);
        let clean = row(viewer_host::clean::COMMAND);
        assert_eq!(window.choose(clean).expect("a row").0, ActKind::SaveCopy);
        assert!(window.copy_name().ends_with(".clean.pdf"));
        assert!(
            said(&mut window)
                .iter()
                .any(|words| words.contains("Layers that are hidden"))
        );
        window.save_copy(window.document_shown(), &place);
        let begun = std::time::Instant::now();
        while window.state.cleaner.is_running() {
            assert!(begun.elapsed() < std::time::Duration::from_mins(1));
            std::thread::sleep(std::time::Duration::from_millis(5));
            window.tick();
        }
        let words = said(&mut window);
        assert!(
            words
                .iter()
                .any(|words| words.contains("The clean copy is written")),
            "{words:?}"
        );
        assert!(
            std::fs::read(&place)
                .expect("the copy")
                .starts_with(b"%PDF-")
        );
        window.choose(clean).expect("a row");
        window.choose(row("Save a Copy…")).expect("a row");
        assert!(window.copy_name().ends_with(".edited.pdf"));
        std::fs::remove_dir_all(directory).expect("removed");
    }

    /// No call gives a caller the list of states, so the row is dimmed and says so (ADR 11332).
    #[test]
    fn the_earlier_states_are_dimmed_with_their_reason() {
        let mut window = three_pages("states.pdf");
        let states = row("Earlier States…");
        assert!(menu::reason(Some(&window), &menu::rows()[states]).is_some());
        assert_eq!(window.choose(states).expect("a row").0, ActKind::Nothing);
        let entry = &menu::rows()[states];
        assert!(menu::not_here(entry).is_some_and(|why| why.contains("cannot list")));
    }

    /// Alt with a key of the table's is the window's; every other is the system's, and nothing is
    /// done for it.
    #[test]
    fn alt_is_taken_only_for_a_chord_of_the_table() {
        let mut window = three_pages("alt.pdf");
        let alt = Modifiers {
            shift: false,
            ctrl: false,
            alt: true,
        };
        let table: Vec<_> = menu::rows()
            .iter()
            .filter_map(|entry| entry.chord(SYSTEM))
            .filter(|(_, held)| *held == alt)
            .collect();
        for key in [Key::F4, Key::Escape, Key::Space, Key::F] {
            let ours = table.iter().any(|(theirs, _)| *theirs == key);
            let (act, _, taken) = window.press_held(key, alt);
            assert_eq!(taken, ours, "{key:?}");
            assert_eq!(act, ActKind::Nothing, "{key:?}");
        }
        let (act, _, taken) = window.press_held(
            Key::S,
            Modifiers {
                shift: true,
                ctrl: true,
                alt: false,
            },
        );
        assert_eq!((act, taken), (ActKind::SaveCopy, true));
    }

    /// The bar counts the page's places as the words are typed, says which is marked once the
    /// search has gone to one, and says plainly that a word is nowhere.
    #[test]
    fn the_find_bar_says_where_one_stands() {
        let mut window = three_pages("found.pdf");
        assert_eq!(window.find_standing(), "");
        window.find_words("harbour");
        assert_eq!(window.find_standing(), "2 on page 1");
        window.find("harbour", false);
        assert_eq!(window.find_standing(), "1 of 2 on page 1");
        window.find("harbour", false);
        assert_eq!(window.find_standing(), "2 of 2 on page 1");
        window.find("lighthouse", false);
        for _ in 0..8 {
            window.tick();
        }
        assert_eq!(window.find_standing(), "Not in this document");
    }

    /// A copy goes where the person said, the document keeps its own bytes, and a document that has
    /// left the front meanwhile is not the one written.
    #[test]
    fn a_copy_goes_where_the_person_said() {
        let mut window = three_pages("copied.pdf");
        assert!(
            window.copy_name().ends_with("copied.edited.pdf"),
            "{}",
            window.copy_name()
        );
        let place =
            std::env::temp_dir().join(format!("quorra-ffi-{}-the-copy.pdf", std::process::id()));
        let shown = window.document_shown();
        window.save_copy(shown.wrapping_add(1), &place);
        assert!(!place.exists(), "another document was in front");
        let _ = window.take_owed();
        window.save_copy(shown, &place);
        let copy = std::fs::read(&place).unwrap_or_else(|error| {
            panic!(
                "no copy, and the window owes {:?}: {error}",
                window.take_owed()
            )
        });
        assert!(copy.starts_with(b"%PDF-1.7"));
        std::fs::remove_file(place).expect("the copy is removed");
    }

    /// A document an update cannot follow is offered as a whole copy, and the offer names the place
    /// chosen, which is where its yes writes.
    #[test]
    fn a_whole_copy_goes_where_the_person_said() {
        let mut window = three_pages("broken.pdf");
        let place =
            std::env::temp_dir().join(format!("quorra-ffi-{}-whole.pdf", std::process::id()));
        window.save_copy(window.document_shown(), &place);
        let owed = window.take_owed();
        let offer = (0..owed.len())
            .find(|index| owed.kind(*index) == Some(crate::OwedKind::FreshCopy))
            .and_then(|index| owed.text(index).ok())
            .expect("a whole copy is offered");
        assert!(offer.contains("quorra-ffi-"), "{offer}");
        assert!(!offer.contains("beside the document"), "{offer}");
        assert!(!place.exists(), "nothing is written before the yes");
        window.fresh_copy_chosen();
        assert!(place.exists());
        std::fs::remove_file(place).expect("the copy is removed");
    }

    /// The fields are what the tools last looked at; a page typed is turned to, and one there is
    /// not is refused with a sentence that stands until the next is right.
    #[test]
    fn a_page_typed_is_turned_to_or_refused() {
        let mut window = three_pages("typed.pdf");
        assert!(window.tools_moved(false), "the first look is new");
        assert!(!window.tools_moved(false), "and nothing moved since");
        assert_eq!(window.field_text(FieldTextKind::Page), "1");
        assert!(window.type_page("3"));
        assert_eq!(page_shown(&window), 2);
        assert!(window.tools_moved(false));
        assert_eq!(window.field_text(FieldTextKind::Page), "3");
        assert!(!window.type_page("9"));
        assert_ne!(window.field_text(FieldTextKind::Refused), "");
        assert_eq!(page_shown(&window), 2);
        assert!(window.type_size("200"));
        assert_eq!(window.field_text(FieldTextKind::Refused), "");
        assert!(!window.type_size("large"));
    }

    /// The tool in the hand is let go first, then the task's bar, one step a press of Escape.
    #[test]
    fn escape_puts_a_tool_down_before_the_bar() {
        let mut window = three_pages("escape.pdf");
        window.choose(row("Small in One Row")).expect("a row");
        window.choose(row("Text Box")).expect("a row");
        assert!(window.state.showing.annotating.is_armed());
        assert!(window.tools_moved(false));
        let task =
            |window: &Window| crate::tools::numbers(window.look.as_ref().expect("looked")).task;
        assert_ne!(task(&window), 0, "the tool brought its bar");
        let none = Modifiers {
            shift: false,
            ctrl: false,
            alt: false,
        };
        window.press(Key::Escape, none);
        assert!(!window.state.showing.annotating.is_armed());
        assert!(window.tools_moved(false));
        assert_ne!(task(&window), 0);
        window.press(Key::Escape, none);
        window.tools_moved(false);
        assert_eq!(task(&window), 0);
    }

    /// Every place of every list names a row of the menus where it is about one, and the row keeps
    /// the page's field and the size's.
    #[test]
    fn the_lists_name_rows_of_the_menus() {
        use crate::tools::{PlaceKind, ToolsKind, placed, places, task};
        let row_of_buttons: Vec<_> = places(ToolsKind::Row, task(0).expect("a task"))
            .into_iter()
            .map(placed)
            .collect();
        for kind in [
            PlaceKind::Page,
            PlaceKind::Size,
            PlaceKind::Task,
            PlaceKind::Search,
        ] {
            assert!(
                row_of_buttons.iter().any(|(holds, _)| *holds == kind),
                "{kind:?}"
            );
        }
        let find = row("Find…");
        assert!(row_of_buttons.contains(&(PlaceKind::Command, find)));
    }
}
