//! The language a reader types in, for the text a save writes from what they typed.
//!
//! ISO 14289-1 section 7.2: "Natural language shall be declared as discussed in ISO 32000-1:2008,
//! 14.9.2", and "\[c]hanges in natural language shall be declared". A note a person types into a
//! document claiming the part is filed under an element of its own, and that element states the
//! language as ISO 32000-2 §14.9.2.2's `/Lang` where what it inherits says another or none (ADR
//! 4941). The core knows nothing of the person, so the language is a host's statement,
//! [`viewer_core::Command::TypingLanguage`], and this module is where every window decides it.
//!
//! # Where the language comes from
//!
//! **The reader's own word first**: [`TYPING_LANGUAGE`] on the command line, the preferences
//! dialogue's entry, or the C ABI's `quorra_typing_language`, states a tag or, given the empty
//! text, states none at all — and nothing is asked.
//!
//! **Otherwise the person is asked, once** (`doc/questions/A2092`, ADR 5125): the first save in a
//! window that would read the language — the core answers
//! [`viewer_core::Query::SaveReadsTypingLanguage`], true where the document claims ISO 14289 and
//! the save writes text the person typed — is held, and the window puts [`QUESTION`] to the person
//! with what the platform says text is entered in ([`platform`]) already in the answer. What they
//! answer is the window's for its life: a tag, or none, which takes the claim by name as the empty
//! word does (ADR 4957). A question closed unanswered saves nothing and is asked again by the next
//! save. The platform's reading is never stated without the person having seen it: a person typing
//! German on a machine set to `en_GB` would otherwise save German declared as English.
//!
//! The platform's reading is POSIX's `LC_CTYPE` category, which is the locale an input method is
//! chosen by and the character classes text is typed in, read in the order POSIX gives it —
//! `LC_ALL`, then `LC_CTYPE`, then `LANG`. Never `LC_MESSAGES`, which is the language the menus are
//! shown in (ADRs 4603, 4957). A locale of `C` or `POSIX` names no language, and a platform that
//! sets none of the three offers an empty answer.
//!
//! **Windows states it elsewhere, and its host reads it** ([`Source::KeyboardLayout`], ADR 5181).
//! Windows enters text in the language of the active keyboard layout, which belongs to the thread
//! that owns the window and receives its keystrokes — `GetKeyboardLayout` of that thread, named by
//! `LCIDToLocaleName` — and not in any environment variable, so the library reads no environment
//! there and offers an empty answer. On Windows the window that puts the question is the C ABI's,
//! whose thread and keyboard are the host's: the host reads the layout as it presents the question,
//! which is the first save that states the language, and starts its entry on that.
//!
//! # When it is read
//!
//! **On the way to a save, and never at launch.** [`Typing::ahead`] answers for
//! [`viewer_core::Command::Save`] alone, as `crate::modification::before` answers the clock, and
//! [`platform`] reads the environment the first time a question is put and keeps what it read for
//! the process's life. A window that never saves never reads it, and the launch path sends nothing
//! (`CLAUDE.md` principle 2).
//!
//! # Remembered
//!
//! The answer is held where the window's other preferences are ([`crate::Preferences`]) and kept
//! with the person's settings ([`crate::kept_settings::Name::Typing`]), which are read once page one
//! is up and shown and changed in the dialogue of settings (ADR 11347).

use std::sync::OnceLock;

use pdf_model::view::LanguageTag;
use viewer_core::Command;

/// The word a reader types to state the language they type in: a BCP 47 tag
/// ([`LanguageTag::stated`]), or the empty text to state none and never be asked.
/// Its value reaches the save as [`viewer_core::Command::TypingLanguage`]. ADR 4957.
pub const TYPING_LANGUAGE: &str = "--typing-language";

/// The question's title, in every window.
pub const QUESTION_TITLE: &str = "The language you type in";

/// What every window asks before the first save that would state the language (ADR 5125).
pub const QUESTION: &str = "This document claims PDF/UA (ISO 14289), which asks that the language \
                            of the text you typed into it be stated (section 7.2). Which language \
                            do you type in? A language tag such as en-GB or de-AT; your answer \
                            is kept, and the settings show it. State none, and the \
                            save takes the document's PDF/UA claim and says why.";

/// What a window that cannot put the question says where it would have put it: it states none,
/// and the reader's word states one (ADR 5125).
pub const CANNOT_ASK: &str = "this window has no text entry to ask the language you type in, so \
                              what you type states none and the save takes the document's PDF/UA \
                              claim; --typing-language <tag> states one";

/// The answer that states a tag.
pub const STATE_IT: &str = "State this language";

/// The answer that states none.
pub const STATE_NONE: &str = "State none";

/// Where a window's typing language comes from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Typing {
    /// Nothing was said: the person is asked at the first save that reads it.
    #[default]
    Unasked,
    /// The question is up, and the save that asked it is held until it is answered.
    Asking,
    /// The reader stated it, by word or by answer — a tag, or `None` for no language at all.
    Stated(Option<LanguageTag>),
}

/// What a host does with a command before it runs it ([`crate::native_window::NativeWindow::typing_ahead`]).
#[derive(Debug)]
pub enum Ahead {
    /// Runs the command, after this one where there is one.
    Run(Option<Command>),
    /// Holds the command: the person is being asked, and their answer sends the save again.
    Held,
}

/// What [`Typing::ahead`] decided.
#[derive(Debug)]
pub enum Step {
    /// Runs the command, after this one where there is one.
    Run(Option<Command>),
    /// Puts the question, offering `offered`; the command is held.
    Ask(Question),
    /// The question is already up; the command is held and the person is told so.
    Waiting,
}

/// The question a window puts, with the answer it starts on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Question {
    /// The text the answer's entry holds when it is put: the platform's reading the first time,
    /// and what the person typed when a tag of the wrong shape sent it back.
    pub offered: String,
    /// Why it is put again, empty the first time.
    pub refused: String,
}

impl Question {
    /// The question the first time, offering what the platform says text is entered in.
    #[must_use]
    pub fn offering_the_platform() -> Self {
        Self {
            offered: platform().map_or_default(|tag| tag.as_str().to_owned()),
            refused: String::new(),
        }
    }
}

impl Typing {
    /// The value after [`TYPING_LANGUAGE`].
    ///
    /// # Errors
    ///
    /// [`crate::WordError::NotALanguageTag`]: the value is not a language tag's shape.
    pub fn word(value: &str) -> Result<Self, crate::WordError> {
        LanguageTag::stated(value)
            .map(Self::Stated)
            .map_err(|source| crate::WordError::NotALanguageTag { source })
    }

    /// The value after [`TYPING_LANGUAGE`] on a command line, where one follows it.
    ///
    /// # Errors
    ///
    /// [`crate::WordError::NoValue`] where no value follows, and [`Self::word`]'s refusal where it
    /// is not a language tag's shape.
    pub fn after<W: Into<std::ffi::OsString>>(value: Option<W>) -> Result<Self, crate::WordError> {
        let value = value
            .map(|value| value.into().to_string_lossy().into_owned())
            .ok_or(crate::WordError::NoValue {
                word: TYPING_LANGUAGE,
                wants: "a language tag, or the empty text for none",
            })?;
        Self::word(&value)
    }

    /// The language this states: the tag the reader stated, and none where they stated none or
    /// have not been asked.
    #[must_use]
    pub fn language(&self) -> Option<LanguageTag> {
        match self {
            Self::Stated(language) => language.clone(),
            Self::Unasked | Self::Asking => None,
        }
    }

    /// What a host does before `command`, where the language is what that one writes: for
    /// [`viewer_core::Command::Save`], [`viewer_core::Command::TypingLanguage`] first where the
    /// reader stated one; the question, where nothing was stated and `reads` — the core's
    /// [`viewer_core::Query::SaveReadsTypingLanguage`] — says this save would read it; and the
    /// save alone otherwise. Nothing before any other command.
    ///
    /// The stated language is sent before every save rather than once, so that a document opened
    /// later and a preference changed in between all hear the same answer — a save is rare.
    pub fn ahead(&mut self, command: &Command, reads: impl FnOnce() -> bool) -> Step {
        if !matches!(command, Command::Save) {
            return Step::Run(None);
        }
        match self {
            Self::Stated(language) => Step::Run(Some(Command::TypingLanguage(language.clone()))),
            Self::Asking => Step::Waiting,
            Self::Unasked if reads() => {
                *self = Self::Asking;
                Step::Ask(Question::offering_the_platform())
            }
            Self::Unasked => Step::Run(None),
        }
    }

    /// [`Self::ahead`] for a window that cannot put the question: where it would be put, none is
    /// stated instead — never the platform's reading unseen — and [`CANNOT_ASK`] is answered for
    /// the window to say. The statement is kept, so it is said once.
    pub fn ahead_without_asking(
        &mut self,
        command: &Command,
        reads: impl FnOnce() -> bool,
    ) -> (Option<Command>, Option<&'static str>) {
        match self.ahead(command, reads) {
            Step::Run(first) => (first, None),
            Step::Ask(_) | Step::Waiting => {
                *self = Self::Stated(None);
                (Some(Command::TypingLanguage(None)), Some(CANNOT_ASK))
            }
        }
    }

    /// The person answered the question with `answer`, a tag or the empty text for none: what the
    /// window says, and whether a save was held for it.
    ///
    /// # Errors
    ///
    /// The answer is not a tag's shape: the question to put again, holding what they typed and
    /// why it was refused; the save stays held.
    pub fn answered(&mut self, answer: &str) -> Result<(String, bool), Question> {
        let held = *self == Self::Asking;
        match Self::word(answer.trim()) {
            Ok(stated) => {
                *self = stated;
                Ok((self.sentence(), held))
            }
            // The question is put again whatever the refusal was, so its sentence is all the
            // dialogue holds of it.
            Err(refused) => Err(Question {
                offered: answer.to_owned(),
                refused: refused.to_string(),
            }),
        }
    }

    /// The question was closed without an answer: nothing is stated, the held save is not made,
    /// and the next save asks again. Whether a save was held.
    pub fn withdrawn(&mut self) -> bool {
        let held = *self == Self::Asking;
        if held {
            *self = Self::Unasked;
        }
        held
    }

    /// What the window says of the language once it is stated.
    #[must_use]
    pub fn sentence(&self) -> String {
        match self {
            Self::Stated(Some(tag)) => format!(
                "what you type is stated as {} where a document asks (ISO 32000-2 §14.9.2.2)",
                tag.as_str()
            ),
            Self::Stated(None) => "what you type states no language; a save into a document \
                                   claiming PDF/UA takes the claim and says why"
                .to_owned(),
            Self::Unasked | Self::Asking => {
                "the language you type in is asked at the first save that states one".to_owned()
            }
        }
    }
}

/// Where a platform states the language text is entered in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// POSIX's `LC_CTYPE` category, from the environment: what the library reads.
    Locale,
    /// Windows' active keyboard layout, a property of the window's thread: what the window's
    /// host reads, so the library offers nothing (ADR 5181).
    KeyboardLayout,
}

impl Source {
    /// The source of the platform this library was built for.
    pub const HERE: Self = if cfg!(windows) {
        Self::KeyboardLayout
    } else {
        Self::Locale
    };
}

/// What this machine's platform says text is entered in, read the first time it is asked:
/// [`from_environment`] over [`Source::HERE`] and this process's environment.
#[must_use]
pub fn platform() -> Option<&'static LanguageTag> {
    static READ: OnceLock<Option<LanguageTag>> = OnceLock::new();
    READ.get_or_init(|| from_environment(Source::HERE, |name| std::env::var(name).ok()))
        .as_ref()
}

/// The language `source` states, given the environment `variable` reads: for
/// [`Source::Locale`], [`from_locale`] of the first of `LC_ALL`, `LC_CTYPE` and `LANG` that is
/// set and not empty, POSIX's order for the `LC_CTYPE` category; for
/// [`Source::KeyboardLayout`], nothing, whatever the environment holds — a variable a Unix-like
/// shell left on Windows is not the keyboard the person types on.
#[must_use]
pub fn from_environment(
    source: Source,
    variable: impl Fn(&str) -> Option<String>,
) -> Option<LanguageTag> {
    match source {
        Source::Locale => ["LC_ALL", "LC_CTYPE", "LANG"]
            .into_iter()
            .filter_map(variable)
            .find(|value| !value.is_empty())
            .and_then(|value| from_locale(&value)),
        Source::KeyboardLayout => None,
    }
}

/// The language a POSIX locale name states, as a BCP 47 tag: `language[_territory][.codeset]
/// [@modifier]`, the language and territory joined by a hyphen, the codeset and the modifier
/// dropped. `None` for `C` and `POSIX`, which name no language, and for a name that does not make
/// a tag's shape.
///
/// **The modifier is dropped, and that is a choice.** BCP 47 writes a script where some modifiers
/// name one (`sr_RS@latin` is `sr-Latn-RS`) and nothing where others do not (`de_DE@euro` names a
/// currency); no clause maps the one vocabulary onto the other, and the language and territory are
/// what §14.9.2.2's tag is read for.
#[must_use]
pub fn from_locale(name: &str) -> Option<LanguageTag> {
    let name = name.split(['.', '@']).next().unwrap_or_default();
    if name == "C" || name == "POSIX" {
        return None;
    }
    LanguageTag::stated(&name.replace('_', "-")).ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A locale's language and territory are the tag; its codeset and modifier are not, and the
    /// locales that name no language state none.
    #[test]
    fn a_locale_names_its_language_and_territory() {
        let tag = |name: &str| from_locale(name).map(|tag| tag.as_str().to_owned());
        assert_eq!(tag("de_AT.UTF-8").as_deref(), Some("de-AT"));
        assert_eq!(tag("fr").as_deref(), Some("fr"));
        assert_eq!(tag("sr_RS@latin").as_deref(), Some("sr-RS"));
        assert_eq!(tag("C.UTF-8"), None);
        assert_eq!(tag("POSIX"), None);
        assert_eq!(tag(""), None);
        assert_eq!(tag("not a locale"), None);
    }

    /// POSIX's order decides among the three variables and passes over an empty one; Windows'
    /// keyboard layout is not in the environment, so its source reads none from it (ADR 5181).
    #[test]
    fn the_platform_s_reading_follows_its_source() {
        let environment = |set: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                set.iter()
                    .find(|(variable, _)| *variable == name)
                    .map(|(_, value)| (*value).to_owned())
            }
        };
        let read = |source, set| {
            from_environment(source, environment(set)).map(|tag| tag.as_str().to_owned())
        };
        let posix: &[(&str, &str)] = &[("LANG", "fr_FR.UTF-8"), ("LC_CTYPE", "de_AT.UTF-8")];
        assert_eq!(read(Source::Locale, posix).as_deref(), Some("de-AT"));
        let empty_first: &[(&str, &str)] = &[("LC_ALL", ""), ("LANG", "fr_FR.UTF-8")];
        assert_eq!(read(Source::Locale, empty_first).as_deref(), Some("fr-FR"));
        assert_eq!(read(Source::Locale, &[("LC_ALL", "C")]), None);
        assert_eq!(read(Source::KeyboardLayout, posix), None);
        assert_eq!(Source::HERE == Source::KeyboardLayout, cfg!(windows));
    }

    /// The reader's word is the language a save hears, and only a save hears it; the empty word
    /// states none, and a word of the wrong shape is refused by name. Neither asks.
    #[test]
    fn the_word_states_the_language_a_save_hears() {
        let mut typing = Typing::word("en-GB").expect("a tag");
        assert!(matches!(
            typing.ahead(&Command::Save, || panic!("a stated language asks the core nothing")),
            Step::Run(Some(Command::TypingLanguage(Some(tag)))) if tag.as_str() == "en-GB"
        ));
        assert!(matches!(
            typing.ahead(&Command::Close(viewer_core::DocumentId(1)), || true),
            Step::Run(None)
        ));
        assert!(matches!(
            Typing::word("")
                .expect("none")
                .ahead(&Command::Save, || true),
            Step::Run(Some(Command::TypingLanguage(None)))
        ));
        let refused = Typing::word("en GB").expect_err("not a tag");
        assert!(refused.to_string().contains(TYPING_LANGUAGE), "{refused}");
    }

    /// ADR 5125: with nothing stated, a save that would read the language asks, once; a save that
    /// would not sends nothing and asks nothing; a second save while the question is up waits; the
    /// answer is what every later save hears, and nothing asks again.
    #[test]
    fn the_first_save_that_reads_the_language_asks_once() {
        let mut typing = Typing::default();
        assert!(matches!(
            typing.ahead(&Command::Save, || false),
            Step::Run(None)
        ));
        assert_eq!(
            typing,
            Typing::Unasked,
            "a save that reads none asks nothing"
        );
        assert!(matches!(
            typing.ahead(&Command::Save, || true),
            Step::Ask(_)
        ));
        assert!(matches!(
            typing.ahead(&Command::Save, || true),
            Step::Waiting
        ));
        let (said, held) = typing.answered(" de-AT ").expect("a tag");
        assert!(held, "the answer releases the held save");
        assert!(said.contains("de-AT"), "{said}");
        assert!(matches!(
            typing.ahead(&Command::Save, || panic!("an answered question is not asked again")),
            Step::Run(Some(Command::TypingLanguage(Some(tag)))) if tag.as_str() == "de-AT"
        ));
        assert_eq!(
            typing
                .language()
                .map(|tag| tag.as_str().to_owned())
                .as_deref(),
            Some("de-AT")
        );
    }

    /// ADR 5125: the answer is held to BCP 47's shape — one of the wrong shape puts the question
    /// again holding what was typed, with the reason, and the save stays held; the empty answer
    /// states none and is remembered as an answer; a question closed unanswered saves nothing and
    /// the next save asks again.
    #[test]
    fn a_declined_or_malformed_or_closed_answer() {
        let mut typing = Typing::default();
        assert!(matches!(
            typing.ahead(&Command::Save, || true),
            Step::Ask(_)
        ));
        let again = typing.answered("de AT").expect_err("not a tag");
        assert_eq!(again.offered, "de AT");
        assert!(again.refused.contains("de AT"), "{}", again.refused);
        assert_eq!(typing, Typing::Asking, "the save is still held");
        assert!(
            typing.answered("en-GB-oxendict-x-a-b").is_ok(),
            "a tag with subtags is a tag"
        );

        let mut declined = Typing::default();
        assert!(matches!(
            declined.ahead(&Command::Save, || true),
            Step::Ask(_)
        ));
        let (said, held) = declined.answered("").expect("none is an answer");
        assert!(held && said.contains("no language"), "{said}");
        assert!(matches!(
            declined.ahead(&Command::Save, || panic!("none was the answer")),
            Step::Run(Some(Command::TypingLanguage(None)))
        ));

        let mut closed = Typing::default();
        assert!(matches!(
            closed.ahead(&Command::Save, || true),
            Step::Ask(_)
        ));
        assert!(closed.withdrawn(), "a save was held");
        assert_eq!(closed, Typing::Unasked);
        assert!(matches!(
            closed.ahead(&Command::Save, || true),
            Step::Ask(_)
        ));
    }

    /// ADR 5125: a window that cannot ask states none where it would have asked, says so once,
    /// and never states the platform's reading; a save that reads nothing hears nothing.
    #[test]
    fn a_window_that_cannot_ask_states_none_and_says_so_once() {
        let mut typing = Typing::default();
        assert!(matches!(
            typing.ahead_without_asking(&Command::Save, || false),
            (None, None)
        ));
        assert!(matches!(
            typing.ahead_without_asking(&Command::Save, || true),
            (Some(Command::TypingLanguage(None)), Some(CANNOT_ASK))
        ));
        assert!(matches!(
            typing.ahead_without_asking(&Command::Save, || true),
            (Some(Command::TypingLanguage(None)), None)
        ));
    }
}
