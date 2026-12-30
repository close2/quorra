//! The reader's preferences a window sets while it is up: the name written on the annotations this
//! reader adds, how much each open document may keep of what it decoded, and the language they type
//! in.
//!
//! Each starts from the command line's word, moves with the window's settings
//! ([`Preferences::take`], ADR 11346), and reaches every document the window has open and every later
//! one. The window of the C interface still puts up one dialogue with the first three
//! ([`Preferences::set_with_typing`], ADRs 4191, 4991), read as the command line's words are: the same
//! parser for the budget ([`crate::policy::document_memo`]), the same commands sent. Its entry for the
//! language, left as it was shown, changes nothing, so a dialogue accepted for the name's sake neither
//! answers the question of the first save (ADR 5125) nor states no language.

use viewer_core::Command;

/// The preferences, as the window last sent them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preferences {
    /// Table 172's `/T` on what this reader adds: `None` until a name is given, the default
    /// `doc/questions/A1346` chose (ADR 4175).
    author: Option<String>,
    /// Whether a person was asked for the name and answered, with one or with none.
    asked_for_a_name: bool,
    /// The document memo's budget in bytes: `None` for the default,
    /// `pdf_model::content::MEMO_BUDGET` (ADR 4171).
    memo: Option<usize>,
    /// Where the language a save states for what this reader types comes from: the command
    /// line's word, the dialogue's entry, or the person's answer at the first save that reads it
    /// (ADRs 4957, 5125).
    typing: crate::typing::Typing,
    /// Who reads and in what language, for §8.11.4.4's two categories about the reader: the names,
    /// titles and organisations of the command line, and the language of either.
    audience: (Vec<String>, Vec<String>, Vec<String>, Option<String>),
    /// Whether the dialogue has set them since the launch read the command line, so that the
    /// opening thread's viewer, which heard only the command line, is told again when it is
    /// joined.
    moved: bool,
}

impl Preferences {
    /// What the command line's words stated, which is what the launch sent.
    #[must_use]
    pub fn stated(words: &crate::ReaderWords) -> Self {
        Self {
            author: words.annotation_author.as_deref().and_then(label),
            asked_for_a_name: false,
            memo: words.document_memo,
            typing: words.typing_language.clone(),
            audience: (
                words.names.clone(),
                words.titles.clone(),
                words.organisations.clone(),
                words.language.clone(),
            ),
            moved: false,
        }
    }

    /// The setting `value` is this window's from now on, where it is one of these: the commands that say
    /// so to the viewer.
    pub fn take(&mut self, value: &crate::kept_settings::Value) -> Vec<Command> {
        use crate::kept_settings::Value;
        match value {
            Value::Author(name) => {
                self.author = name.as_deref().and_then(label);
                self.moved = true;
                vec![Command::Author(self.author.clone())]
            }
            Value::Memory(mebibytes) => {
                let bytes = mebibytes << 20;
                self.memo = Some(bytes);
                self.moved = true;
                vec![Command::MemoBudget(bytes)]
            }
            Value::Language(tag) => {
                self.audience.3.clone_from(tag);
                let (names, titles, organisations, tag) = &self.audience;
                let audience =
                    crate::policy::audience(names, titles, organisations, tag.as_deref());
                vec![Command::Audience(audience)]
            }
            Value::Typing(typing) => {
                // A save that waits for the answer goes on waiting for it: the question is up.
                if self.typing != crate::typing::Typing::Asking {
                    self.typing.clone_from(typing);
                }
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// The three of the dialogue, as the settings they are.
    #[must_use]
    pub fn values(&self) -> [crate::kept_settings::Value; 3] {
        use crate::kept_settings::Value;
        [
            Value::Author(self.author.clone()),
            // not a repair: no budget stated is the default it names.
            Value::Memory(self.memo.unwrap_or(pdf_model::content::MEMO_BUDGET) >> 20),
            Value::Typing(self.typing.clone()),
        ]
    }

    /// The name the dialogue shows, empty where none is given.
    #[must_use]
    pub fn author_text(&self) -> String {
        self.author.clone().unwrap_or_default()
    }

    /// The budget the dialogue shows, in whole mebibytes: the default's 64 where none was stated.
    #[must_use]
    pub fn memo_text(&self) -> String {
        (self.memo.unwrap_or(pdf_model::content::MEMO_BUDGET) >> 20).to_string()
    }

    /// The language the dialogue shows: the tag a save would state now, and empty where none is
    /// stated or the person has not yet been asked.
    #[must_use]
    pub fn typing_text(&self) -> String {
        self.typing
            .language()
            .map_or_default(|tag| tag.as_str().to_owned())
    }

    /// [`Self::set`], with the language the reader types in from the dialogue's third entry: a BCP
    /// 47 tag, or the empty text for none, read as [`crate::typing::TYPING_LANGUAGE`]'s word is
    /// (ADR 4991).
    ///
    /// # Errors
    ///
    /// The language is not a tag's shape ([`crate::WordError::NotALanguageTag`]) or the budget is
    /// not a whole number of mebibytes ([`crate::WordError::Setting`]), and none of the three
    /// changes.
    pub fn set_with_typing(
        &mut self,
        author: &str,
        memo: &str,
        typing: &str,
    ) -> Result<(Vec<Command>, String), crate::WordError> {
        // An entry left as it was shown says nothing new: an unasked window stays unasked rather
        // than taking the empty entry as "none" (ADR 5125).
        let unchanged = typing.trim() == self.typing_text();
        let typing = crate::typing::Typing::word(typing.trim())?;
        let (commands, said) = self.set(author, memo)?;
        if unchanged {
            return Ok((commands, said));
        }
        self.typing = typing;
        Ok((commands, format!("{said}; {}", self.typing.sentence())))
    }

    /// The reader typed `author` and `memo` into the dialogue and accepted it: the commands that
    /// carry both to every open document and every later one, and the sentence the window says.
    ///
    /// An empty name is no name, which is how the reader takes one back. A whitespace-only name is
    /// no name either, because Table 172's `/T` is "the text label that shall be displayed in the
    /// title bar", and a blank label labels nothing. A control character inside the name — a line
    /// feed, a tab — is a space, for the same clause: a title bar's label is one line, and the
    /// name is carried to a host as one line of a record whose lines are its fields
    /// (`QUORRA_OWED_PREFERENCES`), which a line feed inside it would split (review 2470-V10,
    /// ADR 8633).
    ///
    /// # Errors
    ///
    /// The budget is not a whole number of mebibytes: [`crate::policy::document_memo`]'s
    /// [`crate::SettingError::NotABudget`], whose sentence the window says, and neither preference
    /// changes, because a dialogue accepted with one bad field has not said what the reader wanted
    /// of the other.
    pub fn set(
        &mut self,
        author: &str,
        memo: &str,
    ) -> Result<(Vec<Command>, String), crate::SettingError> {
        let bytes = crate::policy::document_memo(memo)?;
        self.author = label(author);
        self.memo = Some(bytes);
        self.moved = true;
        Ok((self.commands(), self.sentence()))
    }

    /// Whether whoever writes an answer is to be asked for a name first: none is set, and nobody was
    /// asked in this window (`doc/questions/A1346` lets no host fill one in by itself).
    #[must_use]
    pub fn asks_for_a_name(&self) -> bool {
        self.author.is_none() && !self.asked_for_a_name
    }

    /// The name a person gave where they were asked for one: the message that carries it to every
    /// document, or nothing where they gave none. Nobody is asked again.
    pub fn name_the_reader(&mut self, name: &str) -> Option<Command> {
        self.asked_for_a_name = true;
        self.author = label(name);
        self.moved = self.moved || self.author.is_some();
        self.author
            .is_some()
            .then(|| Command::Author(self.author.clone()))
    }

    /// What a host does before `command`: the language this reader types in before a save, or the
    /// question where nothing is stated and `reads` says the save would read it
    /// ([`crate::typing::Typing::ahead`], ADRs 4957, 5125).
    pub fn typing_ahead(
        &mut self,
        command: &Command,
        reads: impl FnOnce() -> bool,
    ) -> crate::typing::Step {
        self.typing.ahead(command, reads)
    }

    /// Where this window's typing language stands, for the question's answers to change.
    pub fn typing_mut(&mut self) -> &mut crate::typing::Typing {
        &mut self.typing
    }

    /// What the opening thread's viewer did not hear: both commands where the dialogue moved
    /// them, and nothing where the launch's own sending still holds.
    #[must_use]
    pub fn again(&self) -> Vec<Command> {
        if self.moved {
            self.commands()
        } else {
            Vec::new()
        }
    }

    /// Both preferences as the core's two commands.
    fn commands(&self) -> Vec<Command> {
        vec![
            Command::Author(self.author.clone()),
            // not a repair: no budget stated is the default it names.
            Command::MemoBudget(self.memo.unwrap_or(pdf_model::content::MEMO_BUDGET)),
        ]
    }

    /// What the window says once both are set. The name itself is not repeated, as the trace
    /// does not print it (ADR 4175): the dialogue shows it to the person who typed it.
    fn sentence(&self) -> String {
        let named = if self.author.is_some() {
            "the annotations you add are labelled with the name you gave (Table 172's /T)"
        } else {
            "the annotations you add carry no author's name (Table 172's /T)"
        };
        let memo = self.memo.unwrap_or(pdf_model::content::MEMO_BUDGET) >> 20;
        if memo == 0 {
            format!("{named}; each open document keeps none of the images it decoded")
        } else {
            format!("{named}; each open document keeps up to {memo} MiB of the images it decoded")
        }
    }
}

/// `name` as Table 172's `/T` holds it: one line, its ends trimmed, and `None` where nothing is
/// left. Every control character (Unicode's `Cc`) and the two line and paragraph separators
/// (U+2028, U+2029) become a space, so a name typed or pasted with a line break keeps its words
/// and loses the break.
fn label(name: &str) -> Option<String> {
    let line: String = name
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') {
                ' '
            } else {
                c
            }
        })
        .collect();
    Some(line.trim().to_owned()).filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A name is one line** (review 2470-V10, ADR 8633): a line feed, a tab or a line separator
    /// in the name the dialogue or the command line gives becomes a space, so the record the host
    /// reads back (`author`, a line feed, the budget) still has the budget on its second line, and
    /// `/T` holds no break. A name of control characters alone is no name.
    #[test]
    fn a_name_with_a_line_break_is_one_line() {
        let mut preferences = Preferences::default();
        let (commands, _) = preferences.set("Ada\nReader", "8").expect("a budget");
        assert_eq!(preferences.author_text(), "Ada Reader");
        assert!(matches!(
            commands.as_slice(),
            [Command::Author(Some(name)), _] if name == "Ada Reader"
        ));
        let record = format!("{}\n{}", preferences.author_text(), preferences.memo_text());
        assert_eq!(record.lines().collect::<Vec<_>>(), ["Ada Reader", "8"]);
        preferences
            .set("Grace\tHopper\u{2028}\r", "8")
            .expect("a budget");
        assert_eq!(preferences.author_text(), "Grace Hopper");
        preferences.set("\n\u{7}\t", "8").expect("a budget");
        assert_eq!(preferences.author_text(), "");
        let stated = Preferences::stated(&crate::ReaderWords {
            annotation_author: Some("Ada\r\nReader".to_owned()),
            ..crate::ReaderWords::default()
        });
        assert_eq!(stated.author_text(), "Ada  Reader");
    }

    /// The dialogue's two fields reach the core as the command line's two words do (ADRs 4171,
    /// 4175, 4191): a name, and a budget read in mebibytes.
    #[test]
    fn the_dialogue_sets_the_author_and_the_memo_budget() {
        let mut preferences = Preferences::default();
        assert_eq!(preferences.author_text(), "");
        assert_eq!(preferences.memo_text(), "64");
        assert!(preferences.again().is_empty(), "nothing moved yet");
        let (commands, said) = preferences.set(" Ada Reader ", "8").expect("a budget");
        assert!(matches!(
            commands.as_slice(),
            [Command::Author(Some(name)), Command::MemoBudget(bytes)]
                if name == "Ada Reader" && *bytes == 8 << 20
        ));
        assert!(!said.contains("Ada"), "the name is not said: {said}");
        assert_eq!(preferences.memo_text(), "8");
        assert_eq!(preferences.again().len(), 2, "the join hears it again");
    }

    /// The dialogue's third entry states the language a save hears, overriding the platform's; the
    /// empty entry states none; and a tag of the wrong shape is refused with the budget and the name
    /// beside it untaken (ADR 4991).
    #[test]
    fn the_dialogue_states_the_typing_language_a_save_hears() {
        let mut preferences = Preferences::default();
        let (_, said) = preferences
            .set_with_typing("Ada", "8", " de-AT ")
            .expect("a tag and a budget");
        assert!(said.contains("de-AT"), "{said}");
        assert_eq!(preferences.typing_text(), "de-AT");
        assert!(matches!(
            preferences.typing_ahead(&Command::Save, || true),
            crate::typing::Step::Run(Some(Command::TypingLanguage(Some(tag))))
                if tag.as_str() == "de-AT"
        ));
        preferences.set("Ada", "8").expect("a budget");
        assert_eq!(preferences.typing_text(), "de-AT", "two entries leave it");
        let refused = preferences
            .set_with_typing("Grace", "4", "not a tag")
            .expect_err("no tag");
        assert!(
            refused.to_string().contains("--typing-language"),
            "{refused}"
        );
        assert_eq!(preferences.author_text(), "Ada");
        assert_eq!(preferences.memo_text(), "8");
        assert_eq!(preferences.typing_text(), "de-AT");
        preferences
            .set_with_typing("Ada", "8", "")
            .expect("none is a statement");
        assert_eq!(preferences.typing_text(), "");
        assert!(matches!(
            preferences.typing_ahead(&Command::Save, || true),
            crate::typing::Step::Run(Some(Command::TypingLanguage(None)))
        ));
    }

    /// ADR 5125: a dialogue accepted with the language's entry as it was shown leaves an unasked
    /// window unasked, so the first save that reads the language still asks; a tag typed there
    /// answers it in advance.
    #[test]
    fn an_entry_left_as_shown_does_not_answer_the_question() {
        let mut preferences = Preferences::default();
        assert_eq!(preferences.typing_text(), "", "nothing is read to be shown");
        let (_, said) = preferences
            .set_with_typing("Ada", "8", "")
            .expect("a budget");
        assert!(!said.contains("language"), "{said}");
        assert!(matches!(
            preferences.typing_ahead(&Command::Save, || true),
            crate::typing::Step::Ask(_)
        ));
    }

    /// An empty name takes the name back, and 0 keeps nothing.
    #[test]
    fn an_empty_name_is_none_and_zero_keeps_nothing() {
        let mut preferences = Preferences::stated(&crate::ReaderWords {
            annotation_author: Some("Ada".to_owned()),
            ..crate::ReaderWords::default()
        });
        assert_eq!(preferences.author_text(), "Ada");
        let (commands, said) = preferences.set("  ", "0").expect("a budget");
        assert!(matches!(
            commands.as_slice(),
            [Command::Author(None), Command::MemoBudget(0)]
        ));
        assert!(said.contains("none of the images"), "{said}");
    }

    /// A budget that is not a number is refused, and the name typed beside it is not taken.
    #[test]
    fn a_budget_that_is_no_number_changes_neither() {
        let mut preferences = Preferences::default();
        let refused = preferences.set("Ada", "lots").expect_err("no budget");
        assert!(
            refused.to_string().contains("--document-memo lots"),
            "{refused}"
        );
        assert_eq!(preferences.author_text(), "");
        assert!(preferences.again().is_empty());
    }

    /// The dialogue has a key on any layout (ADRs 4139, 4191): Control, Shift and the key a United
    /// States layout writes P on, which a Cyrillic layout writes `З` on; a menu entry names it, beside the comma other programs have it on.
    #[test]
    fn the_dialogue_has_a_key_on_any_layout_and_an_entry() {
        use crate::keys::{
            Key, Meaning, Mode, Modifiers, Position, System, Waiting, latin_letter, meaning,
        };
        let both = Modifiers::CTRL_SHIFT;
        for position in [Position::Xkb(33), Position::WindowsVirtualKey(0x50)] {
            let key = latin_letter(position).expect("a letter's place");
            assert!(matches!(
                meaning(System::Plain, key, both, Mode::Reading, Waiting::Nothing),
                Some(Meaning::Window(crate::WindowAct::Preferences))
            ));
            assert!(
                meaning(System::Plain, key, both, Mode::Presenting, Waiting::Nothing).is_none()
            );
        }
        assert!(crate::menu::ENTRIES.iter().any(|entry| {
            entry.label == "Settings…"
                && entry.chord(System::Plain) == Some((Key::Comma, Modifiers::CTRL))
        }));
    }
}
