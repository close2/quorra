//! Everything a reader states before a window opens — the window's [`Settings`] and the reader's
//! other words — read by one function for the four binaries and set by number for a host with no
//! command line (ADR 2156).
//!
//! **One value rather than a pair every window keeps in step.** [`Settings::take`] reads the seven
//! settings words and [`ReaderWords::take`] the reader's twelve, and both hold RFC 0008 section
//! 6.3's scripts level: each binary called the two parsers in turn and then copied the level from one
//! into the other, and the C ABI's window copied it back the other way. [`Words::take`] is the
//! two readings in the order every window asked them, and the level is written in both halves in
//! one place, so a window cannot open with its core at one level and its own questions at another.

use std::ffi::{OsStr, OsString};

use super::{
    DOCUMENT_MEMO, INTERFACE_LANGUAGE, READER_NAME, READER_ORGANISATION, READER_TITLE,
    RECIPIENT_CERTIFICATE, RECIPIENT_KEY, REFERENCE_FILES, Scripts, Settings, TRUST_ANCHORS,
};
use super::{Level, Policy, SettingError, WordError};
use crate::{ReaderSupply, ReaderWords};

/// What a word [`Words::take`] took was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    /// One of the reader's words, with its value where it has one ([`ReaderWords::take`]).
    Reader,
    /// One of the settings words, named by its constant ([`Settings::take`]), so that a window
    /// with no level for one can refuse it by name.
    Setting(&'static str),
}

/// One of the reader's words that names a value, for a host that states it without a command line.
///
/// **The same reading as the word's**: [`Words::state`] hands the value to [`ReaderWords::take`]
/// after the word this names, so a directory that is not one is refused in the sentence a command
/// line gets, and a value is kept where the word would have kept it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReaderWord {
    /// [`TRUST_ANCHORS`]: a directory of PEM or DER certificates, RFC 5280 section 6.1.1's input
    /// (d) for §12.8.1's third question.
    TrustAnchors,
    /// [`REFERENCE_FILES`]: a directory of PDF files, §8.10.4's target documents.
    ReferenceFiles,
    /// [`READER_NAME`]: one more of Table 100's `Ind`.
    Name,
    /// [`READER_TITLE`]: one more of Table 100's `Ttl`.
    Title,
    /// [`READER_ORGANISATION`]: one more of Table 100's `Org`.
    Organisation,
    /// [`INTERFACE_LANGUAGE`]: §8.11.4.4's `Language` category, replacing one stated before.
    Language,
    /// [`RECIPIENT_CERTIFICATE`]: the certificate §7.6.5.1's match looks for, one DER or PEM file.
    RecipientCertificate,
    /// [`RECIPIENT_KEY`]: the private key that belongs to it, one DER or PEM file.
    RecipientKey,
    /// [`crate::reader::ANNOTATION_AUTHOR`]: the name Table 172's `/T` carries on the annotations
    /// this reader adds, replacing one stated before (ADR 4175).
    AnnotationAuthor,
    /// [`DOCUMENT_MEMO`]: what each open document may keep of the images and profiles it read,
    /// in whole mebibytes, `0` for none (ADR 4171).
    DocumentMemo,
    /// [`crate::submit::reach::PROXY`]: the proxy the requests a document chooses go through, an
    /// `http://` or `https://` URI, replacing one stated before (ADR 4501).
    Proxy,
}

impl ReaderWord {
    /// The command-line word this states the value of.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::TrustAnchors => TRUST_ANCHORS,
            Self::ReferenceFiles => REFERENCE_FILES,
            Self::Name => READER_NAME,
            Self::Title => READER_TITLE,
            Self::Organisation => READER_ORGANISATION,
            Self::Language => INTERFACE_LANGUAGE,
            Self::RecipientCertificate => RECIPIENT_CERTIFICATE,
            Self::RecipientKey => RECIPIENT_KEY,
            Self::AnnotationAuthor => crate::reader::ANNOTATION_AUTHOR,
            Self::DocumentMemo => DOCUMENT_MEMO,
            Self::Proxy => crate::submit::reach::PROXY,
        }
    }
}

/// What a reader said before a window opened: typed as words, or stated by a host one call at a
/// time.
///
/// The defaults are the words not having been typed: [`Settings`]' own and [`ReaderWords`]' own —
/// no anchor, no target document, nobody reading, no script run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Words {
    /// The levels and policies a window holds.
    settings: Settings,
    /// The reader's other words, which become the four commands sent before the first document.
    reader: ReaderWords,
    /// What an organisation fixed, which no word changes ([`crate::kept_settings::company`]).
    held: Vec<crate::kept_settings::Value>,
}

impl Words {
    /// Takes `word` if it is one of the reader's words or one of the settings words, reading a
    /// value from `rest` where the word wants one, and answers which it was.
    ///
    /// `Ok(None)` where it is neither, which leaves it to the window's own parser.
    ///
    /// # Errors
    ///
    /// The [`WordError`] the word's own parser refuses it with: a value missing, a directory that
    /// is not one, a level its word does not take ([`WordError::Setting`]). Nothing changes.
    pub fn take<W: Into<OsString>>(
        &mut self,
        word: &OsStr,
        rest: &mut impl Iterator<Item = W>,
    ) -> Result<Option<Taken>, WordError> {
        let taken = self.take_one(word, rest)?;
        self.hold();
        Ok(taken)
    }

    /// [`Self::take`], as though no organisation had a say.
    fn take_one<W: Into<OsString>>(
        &mut self,
        word: &OsStr,
        rest: &mut impl Iterator<Item = W>,
    ) -> Result<Option<Taken>, WordError> {
        if self.reader.take(word, rest)? {
            self.settings.scripts = self.reader.scripts;
            return Ok(Some(Taken::Reader));
        }
        let spelt = word.to_string_lossy();
        if let Some((constant, value)) = crate::kept_settings::look(&spelt) {
            // How the window looks before its document is known (ADR 11240).
            self.stands(&value?);
            return Ok(Some(Taken::Setting(constant)));
        }
        // Obeyed before any word is read ([`crate::kept_settings::at_launch`] and its `list`), so
        // here each is known and sets nothing.
        for known in [
            crate::kept_settings::AS_DELIVERED,
            crate::kept_settings::SETTINGS,
            crate::kept_settings::PRIVATE,
        ] {
            if word == known {
                return Ok(Some(Taken::Setting(known)));
            }
        }
        Ok(self.settings.take(&spelt)?.map(Taken::Setting))
    }

    /// What a file of settings says, before the words are read that are nearer than it; and what a person
    /// changed before there is a window.
    pub fn stands(&mut self, value: &crate::kept_settings::Value) {
        value.put(&mut self.settings, &mut self.reader);
    }

    /// What an organisation fixed: every word from now on leaves it as it is.
    pub(crate) fn held_to(&mut self, held: Vec<crate::kept_settings::Value>) {
        self.held = held;
        self.hold();
    }

    /// Puts back what an organisation fixed. What page one does not need waits for it as it always
    /// does ([`crate::kept_settings::Keeper::the_rest`]), save where a word just stated another.
    fn hold(&mut self) {
        for value in self.held.clone() {
            let name = value.name();
            if !name.waits_for_page_one() || crate::kept_settings::is_stated(self, name) {
                self.stands(&value);
            }
        }
    }

    /// One of the reader's words with its value, as [`Self::take`] reads it after the word.
    ///
    /// # Errors
    ///
    /// The [`WordError`] [`ReaderWords::take`] refuses the word and value with; nothing changes.
    pub fn state(&mut self, word: ReaderWord, value: &OsStr) -> Result<(), WordError> {
        self.reader
            .take(OsStr::new(word.word()), &mut std::iter::once(value))?;
        self.hold();
        Ok(())
    }

    /// Whether a revocation status nobody could establish is accepted
    /// (`super::ACCEPT_UNKNOWN_REVOCATION`).
    pub fn accept_unknown_revocation(&mut self, accept: bool) {
        self.reader.accept_unknown_revocation = accept;
        self.hold();
    }

    /// Whether a signature is called valid where ETSI TS 119 312 no longer admits its suite
    /// (`super::ACCEPT_PHASED_OUT_SUITES`).
    pub const fn accept_phased_out_suites(&mut self, accept: bool) {
        self.reader.accept_phased_out_suites = accept;
    }

    /// Whether the EU qualified level is decided under the 24-hour `id-etsi-sarc-realTimeReq`
    /// rules (`super::REAL_TIME_REVOCATION`).
    pub const fn real_time_revocation(&mut self, required: bool) {
        self.reader.real_time_revocation = required;
    }

    /// The conversion the archive key asks for, or none for the chooser (ADR 1954).
    pub fn archive(&mut self, chosen: Option<viewer_core::Archiving>) {
        self.reader.archive = chosen;
    }

    /// One policy at one level, as [`Settings::set`] puts it.
    ///
    /// # Errors
    ///
    /// [`Settings::set`]'s [`SettingError`]; nothing changes.
    pub fn set(&mut self, policy: Policy, level: Level) -> Result<(), SettingError> {
        self.settings.set(policy, level)?;
        self.reader.scripts = self.settings.scripts;
        self.hold();
        Ok(())
    }

    /// RFC 0008 section 6.3's level, in both halves.
    pub fn scripts(&mut self, level: Scripts) {
        self.settings.scripts = level;
        self.reader.scripts = level;
        self.hold();
    }

    /// One restriction's level, every other operation's where it stood.
    pub const fn restrict(
        &mut self,
        operation: pdf_model::restriction::Operation,
        level: viewer_core::RestrictionLevel,
    ) {
        self.settings.restrictions = self.settings.restrictions.with(operation, level);
    }

    /// The levels and policies a window opened now would hold.
    #[must_use]
    pub const fn settings(&self) -> Settings {
        self.settings
    }

    /// The reader's other words, as a window hands them to its document thread.
    #[must_use]
    pub const fn reader(&self) -> &ReaderWords {
        &self.reader
    }

    /// The documents of a window opened with these words are read by whom `side` says.
    pub fn read_by(&mut self, side: crate::Side) {
        self.reader.side = side;
    }

    /// The two halves, for a window that hands its settings to the window and the reader's words
    /// to its document thread.
    #[must_use]
    pub fn into_parts(self) -> (Settings, ReaderWords) {
        (self.settings, self.reader)
    }

    /// What the reader's words become ([`ReaderWords::commands`]): read on the document's thread.
    #[must_use]
    pub fn commands(&self) -> ReaderSupply {
        self.reader.commands()
    }
}

#[cfg(test)]
mod tests {
    use super::{ReaderWord, Taken, Words};
    use crate::policy::{LINKS, Level, Links, Policy, SCRIPTS, Scripts};
    use std::ffi::OsStr;

    /// Reads a whole command line through [`Words::take`], keeping what no word took.
    fn read(line: &[&str]) -> Result<(Words, Vec<String>), crate::WordError> {
        let mut words = Words::default();
        let mut left = Vec::new();
        let mut line = line.iter().map(|word| (*word).to_owned());
        while let Some(word) = line.next() {
            if words.take(OsStr::new(&word), &mut line)?.is_none() {
                left.push(word);
            }
        }
        Ok((words, left))
    }

    /// Both readings in one pass, each word answering which it was, and the window's own left.
    #[test]
    fn a_reader_word_and_a_settings_word_are_both_taken_and_named() {
        let mut words = Words::default();
        let mut rest = ["Ada".to_owned()].into_iter();
        assert_eq!(
            words.take(OsStr::new("--reader-name"), &mut rest),
            Ok(Some(Taken::Reader))
        );
        assert_eq!(
            words.take(
                OsStr::new("--links=open"),
                &mut std::iter::empty::<String>()
            ),
            Ok(Some(Taken::Setting(LINKS)))
        );
        assert_eq!(
            words.take(OsStr::new("--cpu"), &mut std::iter::empty::<String>()),
            Ok(None)
        );
        assert_eq!(words.reader().names, ["Ada"]);
        assert_eq!(words.settings().links, Links::Open);
    }

    /// The level `--scripts` names is the core's and the window's at once, and so is the level a
    /// host sets by number.
    #[test]
    fn the_scripts_level_is_one_value_however_it_is_stated() {
        let (words, left) = read(&[SCRIPTS, "warn", "doc.pdf"]).expect("a level");
        assert_eq!(left, ["doc.pdf"]);
        assert_eq!(words.settings().scripts, Scripts::Warn);
        assert_eq!(words.reader().scripts, Scripts::Warn);
        let mut set = Words::default();
        set.set(Policy::Scripts, Level::Ask).expect("four levels");
        assert_eq!(set.reader().scripts, Scripts::Ask);
        assert_eq!(set.settings().scripts, Scripts::Ask);
        set.scripts(Scripts::Off);
        assert_eq!(set.reader().scripts, Scripts::Off);
        assert_eq!(set.settings().scripts, Scripts::Off);
    }

    /// A value stated by a host lands where the word with that value would have put it, and a
    /// directory that is not one is the command line's sentence.
    #[test]
    fn a_stated_value_is_the_word_s_value() {
        let mut stated = Words::default();
        for (word, value) in [
            (ReaderWord::Name, "Ada"),
            (ReaderWord::Title, "Editor"),
            (ReaderWord::Organisation, "Acme"),
            (ReaderWord::Name, "Grace"),
            (ReaderWord::Language, "es-MX"),
        ] {
            stated.state(word, OsStr::new(value)).expect("a value");
        }
        let (typed, _) = read(&[
            "--reader-name",
            "Ada",
            "--reader-title",
            "Editor",
            "--reader-organisation",
            "Acme",
            "--reader-name",
            "Grace",
            "--interface-language",
            "es-MX",
        ])
        .expect("every word has its value");
        assert_eq!(stated, typed);
        let refused = stated
            .state(ReaderWord::TrustAnchors, OsStr::new("/nowhere/at/all"))
            .expect_err("not a directory");
        assert!(refused.to_string().contains("--trust-anchors"), "{refused}");
        assert_eq!(stated, typed, "a refused value changes nothing");
        let directory = std::env::temp_dir();
        stated
            .state(ReaderWord::ReferenceFiles, directory.as_os_str())
            .expect("a directory");
        assert_eq!(
            stated.reader().reference_files.as_deref(),
            Some(directory.as_path())
        );
    }
}
