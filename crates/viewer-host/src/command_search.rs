//! *Find a Command…*: a person types what they want, in their own words, and is shown the command
//! that does it, the way to it in the menus and its key (ADRs 10751, 11166).
//!
//! The answer is a list of [`Line`]s over the one table of commands ([`crate::menu::ENTRIES`]), and
//! [`found`] is the whole of the search: which lines, and in what order. A toolkit window shows them in
//! its own list; a window that draws its controls keeps a [`Search`], which holds what was typed and
//! which line is chosen. With nothing typed the list is every command in the menus' order, so that in a
//! window without menus it is the menu (ADR 10761).
//!
//! **A command that can do nothing now is found too, with the reason**, or a person looking for it
//! would take it for missing. Which those are is the window's to say, for a window may lack what a
//! command needs.
//!
//! It searches commands and nothing else: not the document, which is *Find…*, and not the net.

use crate::keys::{Key, System, WindowAct};
use crate::menu::{Chord, ENTRIES, Entry};

/// How many of the commands used from the list stand at its head.
const REMEMBERED: usize = 5;

/// Words that single out no command, which a person types in "print the document" and no name need
/// have.
const SMALL_WORDS: [&str; 17] = [
    "a", "an", "and", "the", "to", "of", "my", "this", "in", "on", "for", "how", "do", "i",
    "document", "file", "pdf",
];

/// What stands in the empty field.
pub const PROMPT: &str = "What do you want to do? Type a word, like “print” or “bookmarks”.";

/// What the keys do while the list is up.
pub const KEYS: &str = "Enter does it  ·  ↑ ↓ choose  ·  Esc closes";

/// One command in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Its place in [`ENTRIES`].
    pub entry: usize,
    /// Its name.
    pub name: &'static str,
    /// The way to it in the menus: *View ▸ Panel*.
    pub way: String,
    /// Its key on this system, or nothing.
    pub key: Option<String>,
    /// The other word for it that was typed, where its own name has not that word: a person who
    /// typed *bookmarks* is told that these are the *Contents*.
    pub also: Option<&'static str>,
    /// Why it can do nothing now, or nothing where it can.
    pub dimmed: Option<&'static str>,
}

impl Line {
    /// The line beneath the name: why the command can do nothing now, or the way to it.
    #[must_use]
    pub fn beneath(&self) -> String {
        match (self.dimmed, self.also) {
            (Some(reason), _) => reason.to_owned(),
            (None, Some(also)) => format!("{}  ·  “{also}”", self.way),
            (None, None) => self.way.clone(),
        }
    }
}

/// What the list says where no command has the words that were typed.
#[must_use]
pub fn nothing_found(typed: &str) -> String {
    format!(
        "No command is called “{}”. Try another word. Words in the document are looked for with Find… instead.",
        typed.trim()
    )
}

/// The commands used from the list, the last one first. Kept while the window is up and no longer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recent(Vec<usize>);

impl Recent {
    /// The command at `entry` was used.
    pub fn used(&mut self, entry: usize) {
        self.0.retain(|other| *other != entry);
        self.0.insert(0, entry);
        self.0.truncate(REMEMBERED);
    }
}

/// The commands that `typed` may mean on `system`, the likeliest first; all of them, `recent` before
/// the others, where nothing is typed. `dimmed` says why a command can do nothing in the window now.
///
/// Every word that was typed must be found, at the beginning of a word: in the command's name before
/// the other words for it, those before the names of the menus it stands in, and inside a word last of
/// all. Between two that fit alike the one that can be used now comes first, and then the menus' order
/// decides.
#[must_use]
pub fn found(
    system: System,
    typed: &str,
    recent: &Recent,
    dimmed: &dyn Fn(&Entry) -> Option<&'static str>,
) -> Vec<Line> {
    let whole = plain(typed);
    let words = wanted(&whole);
    let offered = ENTRIES
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.acts(system) != Some(WindowAct::FindCommand));
    if words.is_empty() {
        let first = recent
            .0
            .iter()
            .filter_map(|&index| Some((index, ENTRIES.get(index)?)));
        let others = offered.filter(|(index, _)| !recent.0.contains(index));
        return first
            .chain(others)
            .map(|(index, entry)| line(system, index, entry, None, dimmed(entry)))
            .collect();
    }
    let mut lines: Vec<_> = offered
        .filter_map(|(index, entry)| {
            let (rank, also) = fits(entry, &whole, &words)?;
            let line = line(system, index, entry, also, dimmed(entry));
            Some(((rank, line.dimmed.is_some(), index), line))
        })
        .collect();
    lines.sort_by_key(|(order, _)| *order);
    lines.into_iter().map(|(_, line)| line).collect()
}

/// The line of `entry`, which stands at `index`.
fn line(
    system: System,
    index: usize,
    entry: &'static Entry,
    also: Option<&'static str>,
    dimmed: Option<&'static str>,
) -> Line {
    let heading = entry.heading.title();
    Line {
        entry: index,
        name: entry.label,
        way: entry.within.map_or_else(
            || heading.to_owned(),
            |within| format!("{heading} ▸ {}", within.label),
        ),
        key: entry.chord(system).map(chord_words),
        also,
        dimmed,
    }
}

/// `text` in lower case with nothing but letters, digits and single spaces.
fn plain(text: &str) -> String {
    let spaced: String = text
        .chars()
        .map(|one| if one.is_alphanumeric() { one } else { ' ' })
        .flat_map(char::to_lowercase)
        .collect();
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The words of `whole` that name something, or all of them where none does.
fn wanted(whole: &str) -> Vec<&str> {
    let naming: Vec<_> = whole
        .split(' ')
        .filter(|word| !word.is_empty() && !SMALL_WORDS.contains(word))
        .collect();
    if naming.is_empty() {
        whole.split(' ').filter(|word| !word.is_empty()).collect()
    } else {
        naming
    }
}

/// How well `entry` fits, smaller being better, with the other word for it that was typed; nothing
/// where a word of `words` is nowhere in it.
fn fits(entry: &Entry, whole: &str, words: &[&str]) -> Option<(usize, Option<&'static str>)> {
    let name = plain(entry.label);
    let begins = |text: &str, word: &str| text.split(' ').any(|one| one.starts_with(word));
    let mut also = None;
    let mut worst = 0;
    let mut sum = 0_usize;
    for word in words {
        let place = if begins(&name, word) {
            0
        } else if let Some(other) = entry.also.iter().find(|other| begins(&plain(other), word)) {
            also = also.or(Some(*other));
            1
        } else if begins(&plain(entry.heading.title()), word)
            || entry.within.is_some_and(|within| {
                begins(&plain(within.label), word)
                    || within.also.iter().any(|other| begins(&plain(other), word))
            })
        {
            2
        } else if entry.is_about_pages() && word.chars().all(|one| one.is_ascii_digit()) {
            // A menu calls it *Delete 3 Pages* while three are chosen; the line says how many are.
            2
        } else if word.chars().count() > 2 && name.contains(word) {
            3
        } else {
            return None;
        };
        worst = worst.max(place);
        sum = sum.saturating_add(place);
    }
    // The name itself, then a name that begins so, before one that has the words somewhere.
    let begun = usize::from(name != whole).saturating_add(usize::from(!name.starts_with(whole)));
    let rank = worst
        .saturating_mul(100)
        .saturating_add(begun.saturating_mul(30))
        .saturating_add(sum.min(29));
    Some((rank, also))
}

/// A chord as a person reads it on a key and in a menu: *Ctrl+Shift+P*. For the windows that draw
/// their own menus; a toolkit spells its own.
#[must_use]
pub fn chord_words((key, held): Chord) -> String {
    let mut words = String::new();
    for (down, name) in [
        (
            held.ctrl,
            if cfg!(target_os = "macos") {
                "Cmd+"
            } else {
                "Ctrl+"
            },
        ),
        (held.alt, "Alt+"),
        (held.shift, "Shift+"),
    ] {
        if down {
            words.push_str(name);
        }
    }
    let key = match key {
        Key::Zero => "0".to_owned(),
        Key::One => "1".to_owned(),
        Key::Two => "2".to_owned(),
        Key::Nine => "9".to_owned(),
        Key::Plus => "+".to_owned(),
        Key::Minus => "-".to_owned(),
        Key::Equals => "=".to_owned(),
        Key::Comma => ",".to_owned(),
        Key::Slash => "/".to_owned(),
        Key::Question => "?".to_owned(),
        Key::Escape => "Esc".to_owned(),
        Key::Delete => "Del".to_owned(),
        Key::PageUp => "Page Up".to_owned(),
        Key::PageDown => "Page Down".to_owned(),
        // A letter, a function key or an arrow, whose name here is the one on the key.
        other => format!("{other:?}"),
    };
    words + &key
}

/// The list as a window that draws its own controls holds it.
#[derive(Debug, Clone, Default)]
pub struct Search {
    /// Whether it is over the page.
    pub shown: bool,
    /// What was typed.
    typed: String,
    /// Which line is chosen, counted from the first.
    at: usize,
    /// What was used from it before.
    recent: Recent,
}

impl Search {
    /// Puts the list up with nothing typed, or takes it away.
    pub fn toggle(&mut self) {
        self.shown = !self.shown;
        self.typed.clear();
        self.at = 0;
    }

    /// What was typed.
    #[must_use]
    pub fn typed(&self) -> &str {
        &self.typed
    }

    /// A key wrote `text`: the likeliest of the new lines is chosen. What writes nothing, like the
    /// character of a control key, is left out.
    pub fn write(&mut self, text: &str) {
        self.typed
            .extend(text.chars().filter(|one| !one.is_control()));
        self.at = 0;
    }

    /// The last character is taken back.
    pub fn backspace(&mut self) {
        self.typed.pop();
        self.at = 0;
    }

    /// The choice moves `by` lines among `lines` of them, and stops at either end.
    pub fn step(&mut self, by: isize, lines: usize) {
        self.at = self.at(lines).saturating_add_signed(by);
        self.at = self.at(lines);
    }

    /// The choice goes to line `at`.
    pub fn point_at(&mut self, at: usize) {
        self.at = at;
    }

    /// Which of `lines` lines is chosen.
    #[must_use]
    pub fn at(&self, lines: usize) -> usize {
        self.at.min(lines.saturating_sub(1))
    }

    /// The lines there are now ([`found`]).
    #[must_use]
    pub fn lines(
        &self,
        system: System,
        dimmed: &dyn Fn(&Entry) -> Option<&'static str>,
    ) -> Vec<Line> {
        found(system, &self.typed, &self.recent, dimmed)
    }

    /// The line was chosen: its command, and the list goes away. Nothing, and the list stays, for
    /// one that can do nothing now: its line says why.
    pub fn choose(&mut self, line: &Line) -> Option<&'static Entry> {
        if line.dimmed.is_some() {
            return None;
        }
        let entry = ENTRIES.get(line.entry)?;
        self.recent.used(line.entry);
        self.toggle();
        Some(entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::Modifiers;

    /// The names found for `typed` where every command can be used.
    fn names(typed: &str) -> Vec<&'static str> {
        found(System::Plain, typed, &Recent::default(), &|_| None)
            .iter()
            .map(|line| line.name)
            .collect()
    }

    /// Nothing typed is the whole menu, in its order; what was used stands before it.
    #[test]
    fn nothing_typed_is_every_command_and_the_last_used_come_first() {
        let all = names("");
        assert_eq!(all.len(), ENTRIES.len() - 1, "all but the search itself");
        assert_eq!(all[0], ENTRIES[0].label);
        let mut recent = Recent::default();
        for index in [3, 9, 3, 4, 5, 6, 7] {
            recent.used(index);
        }
        let lines = found(System::Plain, " ", &recent, &|_| None);
        assert_eq!(lines.len(), all.len());
        let first: Vec<_> = lines.iter().take(6).map(|line| line.entry).collect();
        assert_eq!(first, [7, 6, 5, 4, 3, 0]);
    }

    /// A menu says *Delete 3 Pages* while three are chosen, and who types that is understood.
    #[test]
    fn a_command_about_pages_is_found_by_the_name_that_says_how_many() {
        assert_eq!(names("delete 3 pages").first(), Some(&"Delete Pages"));
        assert_eq!(names("move 12 pages down").first(), Some(&"Move Page Down"));
        assert_eq!(names("3 bookmarks"), Vec::<&str>::new());
    }

    /// Every command is the first line for its own name, in either case and with or without its dots.
    #[test]
    fn a_command_is_found_first_by_its_name() {
        for entry in ENTRIES {
            if entry.acts(System::Plain) == Some(WindowAct::FindCommand) {
                continue;
            }
            assert_eq!(names(entry.label).first(), Some(&entry.label));
            let typed = entry.label.to_uppercase().replace('…', "");
            assert_eq!(names(&typed).first(), Some(&entry.label));
        }
    }

    /// Every other word for a command leads to it, and the line says which word that was.
    #[test]
    fn other_people_s_words_lead_to_the_command() {
        for (index, entry) in ENTRIES.iter().enumerate() {
            if entry.acts(System::Plain) == Some(WindowAct::FindCommand) {
                continue;
            }
            for also in entry.also {
                assert!(
                    found(System::Plain, also, &Recent::default(), &|_| None)
                        .iter()
                        .any(|line| line.entry == index),
                    "{also} does not lead to {}",
                    entry.label
                );
            }
        }
        for (typed, wanted) in [
            ("bookmarks", "Contents"),
            ("options", "Settings…"),
            ("properties", "Details…"),
            ("quit", "Close Tab"),
            ("licences", "Third-Party Notices"),
            ("attach a file", "Attach a File…"),
            ("print the document", "Print…"),
        ] {
            assert!(
                names(typed).contains(&wanted),
                "{typed}: {:?}",
                names(typed)
            );
        }
        let line = &found(System::Plain, "options", &Recent::default(), &|_| None)[0];
        assert_eq!((line.name, line.also), ("Settings…", Some("options")));
        assert_eq!(names("xyzzy"), [] as [&str; 0]);
    }

    /// A command that can do nothing is found, after those that can and fit as well, and says why
    /// instead of where it stands.
    #[test]
    fn a_dimmed_command_is_found_and_says_why() {
        let dimmed = |entry: &Entry| (entry.label == "Zoom In").then_some("Not now.");
        let lines = found(System::Plain, "zoom", &Recent::default(), &dimmed);
        assert_eq!(lines[0].name, "Zoom Out");
        let zoom_in = lines.iter().find(|line| line.name == "Zoom In");
        assert_eq!(zoom_in.expect("found").beneath(), "Not now.");

        let mut search = Search::default();
        search.toggle();
        search.write("zoom in");
        let line = search.lines(System::Plain, &dimmed)[0].clone();
        assert!(search.choose(&line).is_none() && search.shown);
    }

    /// The choice moves among the lines there are, begins again with each letter, and a command
    /// chosen takes the list away and is remembered.
    #[test]
    fn the_list_is_walked_and_a_command_chosen() {
        let mut search = Search::default();
        search.toggle();
        search.write("page");
        let lines = search.lines(System::Plain, &|_| None);
        assert!(lines.len() > 3);
        search.step(2, lines.len());
        assert_eq!(search.at(lines.len()), 2);
        search.step(isize::MAX, lines.len());
        assert_eq!(search.at(lines.len()), lines.len() - 1);
        search.step(isize::MIN, lines.len());
        assert_eq!(search.at(lines.len()), 0);
        search.step(1, lines.len());
        search.write("\u{8}s");
        assert_eq!((search.typed(), search.at(9)), ("pages", 0));
        search.backspace();
        let line = lines[1].clone();
        assert_eq!(
            search.choose(&line).map(|entry| entry.label),
            Some(line.name)
        );
        assert!(!search.shown);
        search.toggle();
        assert_eq!(search.lines(System::Plain, &|_| None)[0].entry, line.entry);
    }

    #[test]
    fn a_chord_is_written_as_on_the_keys() {
        assert_eq!(chord_words((Key::F4, Modifiers::NONE)), "F4");
        assert_eq!(chord_words((Key::Escape, Modifiers::SHIFT)), "Shift+Esc");
        assert_eq!(chord_words((Key::Left, Modifiers::ALT)), "Alt+Left");
        assert!(chord_words((Key::P, Modifiers::CTRL_SHIFT)).ends_with("+Shift+P"));
    }
}
