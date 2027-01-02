//! The reader's policy words, read the same way by every window that takes them.
//!
//! [`crate::policy`] states the words — [`TRUST_ANCHORS`], [`ACCEPT_UNKNOWN_REVOCATION`],
//! [`ACCEPT_PHASED_OUT_SUITES`] and [`REAL_TIME_REVOCATION`] for §12.8.1's third question, [`REFERENCE_FILES`] for §8.10.4's target documents,
//! [`READER_NAME`], [`READER_TITLE`], [`READER_ORGANISATION`] and [`INTERFACE_LANGUAGE`] for
//! §8.11.4.4's two categories about the reader, [`SCRIPTS`] for RFC 0008 section 6.3's level, and
//! [`RECIPIENT_CERTIFICATE`] and [`RECIPIENT_KEY`] for §7.6.5.1's match — and what each value
//! becomes; [`ANNOTATION_AUTHOR`], Table 172's `/T`, is stated here. This is the other half: which words a command line holds, refused
//! where one is mistyped, and the seven commands they become, in the order a window sends them
//! before its first document.
//!
//! **One reading rather than one per window**, because the levelness rule `doc/todo/30` keeps is
//! that a word one window takes and another refuses is a policy that exists in one build. A
//! toolkit's own parser (`GApplication`'s options, `QCommandLineParser`) would give each window a
//! second spelling of the same words and a second set of refusals, and ADR 1581 is the decision
//! not to.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use viewer_core::Command;

use crate::policy::{
    ACCEPT_PHASED_OUT_SUITES, ACCEPT_UNKNOWN_REVOCATION, DOCUMENT_MEMO, INTERFACE_LANGUAGE,
    READER_NAME, READER_ORGANISATION, READER_TITLE, REAL_TIME_REVOCATION, RECIPIENT_CERTIFICATE,
    RECIPIENT_KEY, REFERENCE_FILES, SCRIPTS, Scripts, TRUST_ANCHORS, TRUSTED_LISTS, WordError,
    audience, document_memo, now, recipient_key, reference_files, scripting, scripts,
    trust_anchors, trusted_lists,
};

/// What a person typed of the reader's policy words.
///
/// Every field defaults to the word not having been typed, under which the seven commands
/// [`ReaderWords::commands`] makes are the ones a host that never sent them would have meant: no
/// anchor, no target document, nobody reading, no script run, no recipient key, no author, and the
/// memo at its default budget.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReaderWords {
    /// The directory [`TRUST_ANCHORS`] named: RFC 5280 section 6.1.1's input (d).
    pub trust_anchors: Option<PathBuf>,
    /// The directory [`TRUSTED_LISTS`] named: ETSI TS 119 612 lists beside the anchors.
    pub trusted_lists: Option<PathBuf>,
    /// Whether [`ACCEPT_UNKNOWN_REVOCATION`] was typed.
    pub accept_unknown_revocation: bool,
    /// Whether [`ACCEPT_PHASED_OUT_SUITES`] was typed.
    pub accept_phased_out_suites: bool,
    /// Whether [`REAL_TIME_REVOCATION`] was typed.
    pub real_time_revocation: bool,
    /// The directory [`REFERENCE_FILES`] named: §8.10.4's target documents.
    pub reference_files: Option<PathBuf>,
    /// Every value of [`READER_NAME`], in the order typed — Table 100's `Ind`.
    pub names: Vec<String>,
    /// Every value of [`READER_TITLE`] — Table 100's `Ttl`.
    pub titles: Vec<String>,
    /// Every value of [`READER_ORGANISATION`] — Table 100's `Org`.
    pub organisations: Vec<String>,
    /// The value of [`INTERFACE_LANGUAGE`], the last one typed where it was typed twice.
    pub language: Option<String>,
    /// The level [`SCRIPTS`] named, the last one typed where it was typed twice: `off` where none
    /// was (`doc/questions/A193`).
    pub scripts: Scripts,
    /// The conversion [`crate::archiving::ARCHIVE`] chose, the last one typed where it was typed
    /// twice: what the archive key asks for (ADR 1954). Not a command sent at launch — a
    /// conversion is something a person asks for later, by the key.
    pub archive: Option<viewer_core::Archiving>,
    /// The file [`RECIPIENT_CERTIFICATE`] named: the certificate §7.6.5.1's match looks for.
    pub recipient_certificate: Option<PathBuf>,
    /// The file [`RECIPIENT_KEY`] named: the private key that belongs to it.
    pub recipient_key: Option<PathBuf>,
    /// The value of [`ANNOTATION_AUTHOR`], the last one typed where it was typed twice: Table
    /// 172's `/T` on the annotations this reader adds. `None` where none was, which is the
    /// default `doc/questions/A1346` chose (ADR 4175).
    pub annotation_author: Option<String>,
    /// What [`crate::typing::TYPING_LANGUAGE`] stated, the last one typed where it was typed
    /// twice: the language a save states for what this reader types. Where it was not typed, the
    /// first save that reads it asks the person (ADRs 4957, 5125).
    pub typing_language: crate::typing::Typing,
    /// The bytes [`DOCUMENT_MEMO`] named, the last one typed where it was typed twice; `None`
    /// where it was not, which is `pdf_model::content::MEMO_BUDGET` (ADR 4171).
    pub document_memo: Option<usize>,
    /// The proxy [`crate::submit::reach::PROXY`] named, the last one typed where it was typed
    /// twice: the requests a document chooses go through it once a person agreed to each. Not a
    /// command sent at launch — the window's submitter holds it (`doc/questions/A1845`, ADR 4501).
    pub proxy: Option<crate::submit::reach::Proxy>,
    /// The window's size, the form of its tools and the arrangement of a document that states none,
    /// where the person said, in words or in their file of settings (ADR 11240).
    pub look: crate::kept_settings::Look,
    /// Which process reads the documents.
    pub side: crate::Side,
}

/// The word a person types to be named on the annotations they add — ISO 32000-2 §12.5.6.2,
/// Table 172's `/T`, "the text label that shall be displayed in the title bar of the annotation's popup
/// window when open and active".
///
/// **Not [`READER_NAME`]**, though both are a person's name: that one answers §8.11.4.4's
/// question about who is *reading*, which changes which layers are drawn and is never written,
/// and this one is written into the file by every save. A reader may want the first without the
/// second, so each is its own preference. Unset by default (`doc/questions/A1346`): nothing is
/// read from the operating system's account, because a name a save writes stays in every
/// later revision §7.5.6 appends. Its value reaches the save as
/// [`viewer_core::Command::Author`]. ADR 4175.
pub const ANNOTATION_AUTHOR: &str = "--annotation-author";

/// The reader's words that decide whom this reader believes: [`TRUST_ANCHORS`],
/// [`TRUSTED_LISTS`], [`ACCEPT_UNKNOWN_REVOCATION`], [`ACCEPT_PHASED_OUT_SUITES`] and
/// [`REAL_TIME_REVOCATION`].
///
/// **Apart from [`ReaderWords`] because a window keeps them after its first document**: the
/// directory [`TRUSTED_LISTS`] names is one a window may fetch into (`doc/todo/77` item 4, ADR
/// 2886), and [`Command::Trust`] read from it again is how the verdicts come to be worded from the
/// lists fetched rather than from the ones the window started with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Trusting {
    /// The directory [`TRUST_ANCHORS`] named.
    pub trust_anchors: Option<PathBuf>,
    /// The directory [`TRUSTED_LISTS`] named.
    pub trusted_lists: Option<PathBuf>,
    /// Whether [`ACCEPT_UNKNOWN_REVOCATION`] was typed.
    pub accept_unknown_revocation: bool,
    /// Whether [`ACCEPT_PHASED_OUT_SUITES`] was typed.
    pub accept_phased_out_suites: bool,
    /// Whether [`REAL_TIME_REVOCATION`] was typed.
    pub real_time_revocation: bool,
}

impl Trusting {
    /// The policy [`Command::Trust`] carries, read from the two directories now, and one sentence
    /// per file in either that did not take.
    ///
    /// Reads the disk, so a window calls it off its event thread.
    #[must_use]
    pub fn policy(&self) -> (viewer_core::TrustPolicy, Vec<String>) {
        let (mut trust, anchors_refused) = trust_anchors(
            self.trust_anchors.as_deref(),
            self.accept_unknown_revocation,
        );
        let (lists, lists_refused) = trusted_lists(self.trusted_lists.as_deref());
        // The applicability rules travel with the lists they are applied with (ADR 4003).
        let lists = lists.under(if self.real_time_revocation {
            pdf_signature::trusted_list::Rules::RealTimeRequired
        } else {
            pdf_signature::trusted_list::Rules::RealTimeNotRequired
        });
        trust.suites = if self.accept_phased_out_suites {
            pdf_signature::verdict::SuiteConstraint::PhasedOutAccepted
        } else {
            pdf_signature::verdict::SuiteConstraint::PhasedOutWithheld
        };
        // A verdict through a list, and ETSI TS 119 615 clause 4.1's "has passed", are asked at
        // the instant the anchors carry; with no anchor directory named the anchors carry none,
        // so the lists bring this machine's clock with them.
        if trust.anchors.is_empty() && !lists.is_empty() {
            trust.anchors = pdf_signature::trust::Supply::of(Vec::new(), String::new(), now());
        }
        trust.lists = lists;
        let refused = anchors_refused
            .iter()
            .chain(lists_refused.iter())
            .map(ToString::to_string)
            .collect();
        (trust, refused)
    }
}

/// The eight commands the words became, and every file a person named that did not take.
#[derive(Debug)]
pub struct ReaderSupply {
    /// `Command::Trust`, `Command::References`, `Command::Audience`, `Command::Scripts`,
    /// `Command::Recipient`, `Command::Author`, `Command::MemoBudget` and
    /// `Command::LayoutWhereUnstated`, in that order, each sent before the window's first
    /// `Command::Open`.
    pub commands: [Command; 8],
    /// One sentence per file in a named directory that is not an anchor or not a target document.
    ///
    /// Said rather than dropped: a person who named six files and got four would otherwise read
    /// verdicts and pages computed under a supply they did not make (trap 5).
    pub refused: Vec<String>,
}

impl ReaderWords {
    /// The words as a usage line spells them, for a window's own usage message.
    pub const USAGE: &'static str = "[--trust-anchors <dir>] [--trusted-lists <dir>] [--accept-unknown-revocation] \
         [--reference-files <dir>] [--reader-name <name>] [--reader-title <title>] \
         [--reader-organisation <organisation>] [--interface-language <tag>] \
         [--scripts off|ask|warn|on] [--archive <target>:<profile>] \
         [--archive-profiles <dir>] [--recipient-certificate <file>] \
         [--recipient-key <file>] [--accept-phased-out-suites] [--real-time-revocation] \
         [--annotation-author <name>] [--document-memo <MiB>] [--proxy <http://host:port>] \
         [--window-size=<width>x<height>] [--tools=ribbon|row] [--page-layout=<layout>] \
         [--save=ask|into-the-file|beside] [--earlier-text-note=on|off] \
         [--remember-files=ask|on|off] [--private] [--as-delivered] [--settings]";

    /// Takes `word` if it is one of [`Self::USAGE`]'s, reading the value after it from `rest`.
    ///
    /// `Ok(false)` where `word` is none of them, which leaves it to the window's own parser.
    ///
    /// # Errors
    ///
    /// The [`WordError`] whose sentence a window prints: a word that wants a value and has none, a
    /// file or a directory word that names something else, or a value its own parser refuses.
    /// Refused rather than ignored: a launch that swallowed the word would answer every
    /// signature's third question with *nobody*, draw every proxy, or choose layers for an
    /// audience nobody named, while the person who typed it believed otherwise.
    pub fn take<W: Into<OsString>>(
        &mut self,
        word: &OsStr,
        rest: &mut impl Iterator<Item = W>,
    ) -> Result<bool, WordError> {
        if word == ACCEPT_UNKNOWN_REVOCATION {
            self.accept_unknown_revocation = true;
        } else if word == ACCEPT_PHASED_OUT_SUITES {
            self.accept_phased_out_suites = true;
        } else if word == REAL_TIME_REVOCATION {
            self.real_time_revocation = true;
        } else if word == TRUST_ANCHORS {
            self.trust_anchors = Some(directory(
                TRUST_ANCHORS,
                "a directory of PEM or DER certificates",
                rest.next(),
            )?);
        } else if word == TRUSTED_LISTS {
            self.trusted_lists = Some(directory(
                TRUSTED_LISTS,
                "a directory of ETSI TS 119 612 trusted lists",
                rest.next(),
            )?);
        } else if word == RECIPIENT_CERTIFICATE {
            self.recipient_certificate = Some(file(
                RECIPIENT_CERTIFICATE,
                "a DER or PEM certificate",
                rest.next(),
            )?);
        } else if word == RECIPIENT_KEY {
            self.recipient_key = Some(file(
                RECIPIENT_KEY,
                "a DER or PEM private key",
                rest.next(),
            )?);
        } else if word == REFERENCE_FILES {
            self.reference_files = Some(directory(
                REFERENCE_FILES,
                "a directory of PDF files",
                rest.next(),
            )?);
        } else if word == crate::archiving::ARCHIVE_PROFILES {
            crate::archiving::offer_profiles_from(directory(
                crate::archiving::ARCHIVE_PROFILES,
                "a directory of archive profiles (.toml)",
                rest.next(),
            )?);
        } else if word == crate::archiving::ARCHIVE {
            let value = text(
                crate::archiving::ARCHIVE,
                "<target>:<profile>, as in 2b:at-least-a-scan",
                rest.next(),
            )?;
            self.archive = Some(crate::archiving::chosen(&value)?);
        } else if word == DOCUMENT_MEMO {
            let value = text(DOCUMENT_MEMO, "a whole number of mebibytes", rest.next())?;
            self.document_memo = Some(document_memo(&value)?);
        } else if word == SCRIPTS {
            let level = text(SCRIPTS, "one of off, ask, warn, on", rest.next())?;
            self.scripts = scripts(&level)?;
        } else if word == crate::submit::reach::PROXY {
            let value = text(crate::submit::reach::PROXY, "http://host:port", rest.next())?;
            self.proxy = Some(crate::submit::reach::proxy(&value)?);
        } else if word == crate::typing::TYPING_LANGUAGE {
            self.typing_language = crate::typing::Typing::after(rest.next())?;
        } else if word == ANNOTATION_AUTHOR {
            self.annotation_author = Some(text(ANNOTATION_AUTHOR, "a name", rest.next())?);
        } else if let Some(named) = [
            READER_NAME,
            READER_TITLE,
            READER_ORGANISATION,
            INTERFACE_LANGUAGE,
        ]
        .into_iter()
        .find(|named| word == *named)
        {
            let value = text(named, "a value", rest.next())?;
            if named == READER_NAME {
                self.names.push(value);
            } else if named == READER_TITLE {
                self.titles.push(value);
            } else if named == READER_ORGANISATION {
                self.organisations.push(value);
            } else {
                self.language = Some(value);
            }
        } else {
            return Ok(false);
        }
        Ok(true)
    }

    /// The five words [`Command::Trust`] is read from, kept by a window that reads them again:
    /// once its trusted lists have been fetched ([`crate::trusted_list_fetch::Refresher`]).
    #[must_use]
    pub fn trusting(&self) -> Trusting {
        Trusting {
            trust_anchors: self.trust_anchors.clone(),
            trusted_lists: self.trusted_lists.clone(),
            accept_unknown_revocation: self.accept_unknown_revocation,
            accept_phased_out_suites: self.accept_phased_out_suites,
            real_time_revocation: self.real_time_revocation,
        }
    }

    /// What the words become: reads the two directories and the two recipient files, and builds
    /// the seven commands.
    ///
    /// Called on a window's document thread rather than before its window, because nothing in it
    /// is needed to show page one (`CLAUDE.md` principle 2), and with no directory named it reads
    /// nothing at all. A window sends the commands before its first `Command::Open`, for
    /// `Command::Restrict`'s reason — a policy applied halfway through is not a policy — and once:
    /// each applies to every document opened afterwards.
    #[must_use]
    pub fn commands(&self) -> ReaderSupply {
        let (trust, trust_refused) = self.trusting().policy();
        let (files, files_refused) = reference_files(self.reference_files.as_deref());
        // §7.6.5.1's two files, read on this side of the confinement and carried as bytes (ADR
        // 2822); nothing is read where neither word was typed.
        let (recipient, recipient_refused) = recipient_key(
            self.recipient_certificate.as_deref(),
            self.recipient_key.as_deref(),
        );
        let refused = trust_refused
            .into_iter()
            .chain(files_refused.iter().map(ToString::to_string))
            .chain(recipient_refused.iter().map(ToString::to_string))
            .collect();
        ReaderSupply {
            commands: [
                Command::Trust(trust),
                Command::References(files),
                Command::Audience(audience(
                    &self.names,
                    &self.titles,
                    &self.organisations,
                    self.language.as_deref(),
                )),
                Command::Scripts(scripting(self.scripts)),
                Command::Recipient(recipient),
                // Table 172's `/T`, which a save writes only where a name was typed (ADR 4175).
                Command::Author(self.annotation_author.clone()),
                // not a repair: the word not typed is the default it names.
                Command::MemoBudget(
                    self.document_memo
                        .unwrap_or(pdf_model::content::MEMO_BUDGET),
                ),
                // not a repair: nothing said is Table 29's own default (ADR 11241).
                Command::LayoutWhereUnstated(self.look.layout.unwrap_or_default()),
            ],
            refused,
        }
    }
}

/// The value after `word` as text, or [`WordError::NoValue`] naming what it `wants`.
fn text<W: Into<OsString>>(
    word: &'static str,
    wants: &'static str,
    value: Option<W>,
) -> Result<String, WordError> {
    value
        .map(|value| value.into().to_string_lossy().into_owned())
        .ok_or(WordError::NoValue { word, wants })
}

/// The file after a file word, or the [`WordError`] that refuses it.
fn file<W: Into<OsString>>(
    word: &'static str,
    wants: &'static str,
    value: Option<W>,
) -> Result<PathBuf, WordError> {
    let file = PathBuf::from(value.ok_or(WordError::NoValue { word, wants })?.into());
    if file.is_file() {
        Ok(file)
    } else {
        Err(WordError::NotAFile { word, path: file })
    }
}

/// The directory after a directory word, or the [`WordError`] that refuses it.
fn directory<W: Into<OsString>>(
    word: &'static str,
    wants: &'static str,
    value: Option<W>,
) -> Result<PathBuf, WordError> {
    let directory = PathBuf::from(value.ok_or(WordError::NoValue { word, wants })?.into());
    if directory.is_dir() {
        Ok(directory)
    } else {
        Err(WordError::NotADirectory {
            word,
            path: directory,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ReaderWords;

    /// Reads a whole command line the way a window's loop does, keeping what no word took.
    fn read(line: &[&str]) -> Result<(ReaderWords, Vec<String>), crate::WordError> {
        let mut words = ReaderWords::default();
        let mut left = Vec::new();
        let mut line = line.iter().map(|word| (*word).to_owned());
        while let Some(word) = line.next() {
            if !words.take(std::ffi::OsStr::new(&word), &mut line)? {
                left.push(word);
            }
        }
        Ok((words, left))
    }

    /// §8.11.4.4's two categories: three lists kept apart, as Table 100's `/Type` keeps them.
    #[test]
    fn the_audience_words_are_kept_apart_by_what_they_name() {
        let (words, left) = read(&[
            "--reader-name",
            "Ada",
            "doc.pdf",
            "--reader-organisation",
            "Acme",
            "--reader-name",
            "Grace",
            "--reader-title",
            "Editor",
            "--interface-language",
            "es-MX",
        ])
        .expect("every word has its value");
        assert_eq!(left, ["doc.pdf"], "a document word is the window's");
        assert_eq!(words.names, ["Ada", "Grace"]);
        assert_eq!(words.titles, ["Editor"]);
        assert_eq!(words.organisations, ["Acme"]);
        assert_eq!(words.language.as_deref(), Some("es-MX"));
        let supply = words.commands();
        let viewer_core::Command::Audience(audience) = &supply.commands[2] else {
            panic!(
                "the third command is the audience: {:?}",
                supply.commands[2]
            );
        };
        assert_eq!(audience.reader.individual, ["Ada", "Grace"]);
        assert_eq!(audience.reader.organisation, ["Acme"]);
    }

    /// A word with nothing after it, or a directory that is not one, is a sentence and not a run.
    #[test]
    fn a_mistyped_word_is_refused_rather_than_ignored() {
        let complaint = read(&["doc.pdf", "--reader-name"]).expect_err("a name is wanted");
        assert!(
            complaint
                .to_string()
                .contains("--reader-name wants a value"),
            "{complaint}"
        );
        let complaint =
            read(&["--trust-anchors", "/nowhere/at/all", "doc.pdf"]).expect_err("not a directory");
        assert!(
            complaint.to_string().contains("not a directory"),
            "{complaint}"
        );
        let complaint = read(&["--reference-files"]).expect_err("a directory is wanted");
        assert!(
            complaint.to_string().contains("a directory of PDF files"),
            "{complaint}"
        );
    }

    /// Nothing typed is nothing supplied, and the eight commands say so in their own defaults.
    #[test]
    fn no_word_is_no_anchor_no_target_and_nobody_reading() {
        let (words, left) = read(&["doc.pdf"]).expect("a document alone");
        assert_eq!(words, ReaderWords::default());
        assert_eq!(left, ["doc.pdf"]);
        let supply = words.commands();
        assert_eq!(supply.refused, [] as [String; 0]);
        match &supply.commands {
            [
                viewer_core::Command::Trust(trust),
                viewer_core::Command::References(files),
                viewer_core::Command::Audience(audience),
                viewer_core::Command::Scripts(viewer_core::Scripting::Off),
                viewer_core::Command::Recipient(None),
                viewer_core::Command::Author(None),
                viewer_core::Command::MemoBudget(pdf_model::content::MEMO_BUDGET),
                viewer_core::Command::LayoutWhereUnstated(
                    pdf_model::viewer_preferences::PageLayout::SinglePage,
                ),
            ] => {
                assert!(trust.anchors.is_empty(), "no anchor");
                assert!(files.files.is_empty(), "no target document");
                assert!(audience.is_empty(), "nobody reading");
            }
            other => panic!(
                "Trust, References, Audience, Scripts off, no Recipient, no Author, the default memo, \
                 Table 29's arrangement in that order: {other:?}"
            ),
        }
    }

    /// The typing-language word is what a window's save states for what the reader types, sent
    /// before the save and never at launch, and skips the question (ADRs 4957, 5125); not typed,
    /// the window is unasked.
    #[test]
    fn the_typing_language_word_reaches_the_save_and_not_the_launch() {
        let (words, left) =
            read(&["--typing-language", "de-AT", "doc.pdf"]).expect("a tag and a document");
        assert_eq!(left, ["doc.pdf"]);
        assert!(
            !words
                .commands()
                .commands
                .iter()
                .any(|command| matches!(command, viewer_core::Command::TypingLanguage(_))),
            "nothing about it at launch"
        );
        assert!(matches!(
            crate::Preferences::stated(&words).typing_ahead(&viewer_core::Command::Save, || {
                panic!("the word skips the question")
            }),
            crate::typing::Step::Run(Some(viewer_core::Command::TypingLanguage(Some(tag))))
                if tag.as_str() == "de-AT"
        ));
        assert_eq!(
            read(&["doc.pdf"]).expect("a document").0.typing_language,
            crate::typing::Typing::Unasked
        );
        let complaint = read(&["--typing-language", "de AT"]).expect_err("not a tag");
        assert!(
            complaint.to_string().contains("--typing-language"),
            "{complaint}"
        );
    }

    /// The author word names the reader on the annotations they add, and only where it was typed
    /// (A1346, ADR 4175).
    #[test]
    fn the_annotation_author_word_is_the_saves_label() {
        let (words, left) =
            read(&["--annotation-author", "Ada Reader", "doc.pdf"]).expect("a name and a document");
        assert_eq!(left, ["doc.pdf"]);
        assert_eq!(words.annotation_author.as_deref(), Some("Ada Reader"));
        assert!(
            words.commands().commands.iter().any(|command| matches!(
                command,
                viewer_core::Command::Author(Some(name)) if name == "Ada Reader"
            )),
            "the name reaches the core"
        );
        assert_eq!(
            read(&["doc.pdf"]).expect("a document").0.annotation_author,
            None
        );
        let complaint = read(&["--annotation-author"]).expect_err("a name is wanted");
        assert!(
            complaint
                .to_string()
                .contains("--annotation-author wants a name"),
            "{complaint}"
        );
    }

    /// The archive word chooses a target and a shipped profile, and a profile not shipped is refused
    /// by naming the ones that are (ADR 1954).
    #[test]
    fn the_archive_word_chooses_what_the_archive_key_asks_for() {
        let (words, left) = read(&["--archive", "2b:at-least-a-scan", "doc.pdf"]).expect("chosen");
        assert_eq!(left, ["doc.pdf"]);
        let chosen = words.archive.expect("a conversion chosen");
        assert_eq!(chosen.profile, "at-least-a-scan");
        let complaint = read(&["--archive", "2b:nothing-lost"]).expect_err("no such profile");
        assert!(complaint.to_string().contains("as-shown"), "{complaint}");
        let complaint = read(&["--archive"]).expect_err("a value is wanted");
        assert!(
            complaint.to_string().contains("2b:at-least-a-scan"),
            "{complaint}"
        );
    }

    /// RFC 0008 section 6.3's four words, the last one typed standing, and a fifth refused by name.
    #[test]
    fn the_scripts_word_takes_one_of_four_levels() {
        let (words, left) =
            read(&["--scripts", "ask", "doc.pdf", "--scripts", "warn"]).expect("two levels");
        assert_eq!(words.scripts, crate::Scripts::Warn);
        assert_eq!(left, ["doc.pdf"]);
        assert!(matches!(
            words.commands().commands[3],
            viewer_core::Command::Scripts(viewer_core::Scripting::Run(_))
        ));
        let (words, _) = read(&["--scripts", "ask"]).expect("one level");
        assert!(matches!(
            words.commands().commands[3],
            viewer_core::Command::Scripts(viewer_core::Scripting::Ask(_))
        ));
        let complaint = read(&["--scripts", "maybe"]).expect_err("no such level");
        assert!(
            complaint.to_string().contains("off, ask, warn, on"),
            "{complaint}"
        );
        let complaint = read(&["--scripts"]).expect_err("a level is wanted");
        assert!(
            complaint.to_string().contains("--scripts wants"),
            "{complaint}"
        );
    }

    /// The proxy word keeps the last proxy typed for the window's submitter and sends no command;
    /// only an `http` or `https` proxy is taken (`doc/questions/A1845`, ADR 4501).
    #[test]
    fn the_proxy_word_is_kept_for_the_submitter_and_sends_no_command() {
        let (words, left) = read(&[
            "--proxy",
            "http://first.example:3128",
            "doc.pdf",
            "--proxy",
            "http://127.0.0.1:8080",
        ])
        .expect("two proxies");
        assert_eq!(
            words
                .proxy
                .as_ref()
                .map(crate::submit::reach::Proxy::reached),
            Some("127.0.0.1:8080")
        );
        assert_eq!(left, ["doc.pdf"]);
        assert_eq!(words.commands().commands.len(), 8);
        assert!(read(&["doc.pdf"]).expect("a document").0.proxy.is_none());
        let complaint = read(&["--proxy", "socks4://127.0.0.1:1080"]).expect_err("not http");
        assert!(
            complaint.to_string().starts_with("--proxy socks4"),
            "{complaint}"
        );
        let complaint = read(&["--proxy"]).expect_err("a proxy is wanted");
        assert!(
            complaint.to_string().contains("--proxy wants"),
            "{complaint}"
        );
    }

    /// The memo word takes whole mebibytes, the last typed wins, `0` is a budget of none, and
    /// anything else is refused by name; not typed, the memo keeps its default
    /// (`doc/questions/A1283`, ADR 4171).
    #[test]
    fn the_document_memo_word_sets_the_budget_in_mebibytes() {
        let (words, left) = read(&["--document-memo", "16", "doc.pdf", "--document-memo", "8"])
            .expect("two budgets");
        assert_eq!(words.document_memo, Some(8 << 20));
        assert_eq!(left, ["doc.pdf"]);
        assert!(matches!(
            words.commands().commands[6],
            viewer_core::Command::MemoBudget(bytes) if bytes == 8 << 20
        ));
        let (words, _) = read(&["--document-memo", "0"]).expect("none");
        assert!(matches!(
            words.commands().commands[6],
            viewer_core::Command::MemoBudget(0)
        ));
        for refused in ["lots", "-1", "1.5"] {
            let complaint = read(&["--document-memo", refused]).expect_err("not a budget");
            assert!(
                complaint.to_string().contains("whole number of mebibytes"),
                "{complaint}"
            );
        }
        let complaint = read(&["--document-memo"]).expect_err("a budget is wanted");
        assert!(
            complaint.to_string().contains("--document-memo wants"),
            "{complaint}"
        );
    }

    /// The revocation word takes no value, so the word after it is still the window's.
    #[test]
    fn the_revocation_word_takes_no_value() {
        let (words, left) =
            read(&["--accept-unknown-revocation", "doc.pdf"]).expect("a flag and a document");
        assert!(words.accept_unknown_revocation);
        assert_eq!(left, ["doc.pdf"]);
    }

    /// The suite word and the real-time word take no value either, and each reaches the policy
    /// `Command::Trust` carries — the suite constraint on the policy, the rule set on its lists
    /// (ADRs 4011, 4012); untyped, both are the defaults.
    #[test]
    fn the_suite_and_real_time_words_reach_the_trust_policy() {
        let (untyped, _) = read(&["doc.pdf"]).expect("a document");
        let (policy, _) = untyped.trusting().policy();
        assert_eq!(
            policy.suites,
            pdf_signature::verdict::SuiteConstraint::PhasedOutWithheld
        );
        assert_eq!(
            policy.lists.rules(),
            pdf_signature::trusted_list::Rules::RealTimeNotRequired
        );
        let (words, left) = read(&[
            "--accept-phased-out-suites",
            "--real-time-revocation",
            "doc.pdf",
        ])
        .expect("two flags and a document");
        assert!(words.accept_phased_out_suites && words.real_time_revocation);
        assert_eq!(left, ["doc.pdf"]);
        let (policy, refused) = words.trusting().policy();
        assert_eq!(refused, Vec::<String>::new());
        assert_eq!(
            policy.suites,
            pdf_signature::verdict::SuiteConstraint::PhasedOutAccepted
        );
        assert_eq!(
            policy.lists.rules(),
            pdf_signature::trusted_list::Rules::RealTimeRequired
        );
    }
}
