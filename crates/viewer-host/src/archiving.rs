//! A conversion to ISO 19005 (PDF/A) asked for in a window: the word that chooses it, the run in
//! `quorra-transform-worker`, and the file written beside the document.
//!
//! **Why the run is here and not in `viewer-core`.** The converter is `pdf_transform`'s, and that
//! crate depends on `viewer-core`, so the core can only grant the operation:
//! [`viewer_core::Command::Archive`] asks the reader's level for Table 22's bit 11 and answers with
//! [`viewer_core::Event::Archiving`], which carries the file. What follows is the host's, and it is
//! written once here for every window and the C library rather than once each (ADR 1954):
//!
//! - **The profile list is `pdf_archive_convert::profiles`'s**, compiled in once, so a window
//!   offers the profiles `quorra-transform archive --profile` takes and refuses the names it
//!   refuses.
//! - **The run is in the transform suite's confined worker** ([`Converter`], ADR 4441,
//!   `doc/questions/A1751`): the window states the conversion as the command line it is, the
//!   worker parses the document behind the broker's fences, and the window holds a stop that kills
//!   it. The window still answers while it runs, and its lines arrive as the worker says them, on
//!   the timer the window already runs for a server's answers ([`crate::submit::LOOK`]), or by
//!   waking a loop that can be woken.
//! - **One conversion at a time per window**, and a missing worker is a question: only a yes runs
//!   [`convert`] on a thread of the window's own process (ADR 4443).
//! - **A tool a profile declares is run through `pdf_transform::executor::execute`**, the one shared
//!   executor `doc/questions/A54` settled: a pass returns the requests, they are run, and the next
//!   pass has their results — so "it just happens" in a window exactly as on the command line.
//! - **The file goes beside the document**, as `.edited.pdf` does for a save: `<name>.pdfa-2b.pdf`
//!   for PDF/A-2b, never over anything the person has.
//!
//! What a window does *not* do that the command line does: it supplies no font program, adds no
//! output intent profile of its own, fetches no stream data a file keeps outside itself, and
//! departs from the standard never — each is an operator's statement at a call site, which a key
//! press is not. A profile that names a departure is refused with the command that can make it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use pdf_archive::Target;
use pdf_archive_convert::profiles::{self, Contribution};
use pdf_archive_convert::{ArchivePlan, Conversion, UNTRUSTED_INPUT_WARNING};
use pdf_transform::tool::ToolOutputs;
use pdf_transform::{Budget, Level, MemorySinks, Policy, Source};
use viewer_core::{Archiving, Command, DocumentId, Secret};

use crate::WordError;
use crate::errand::ending::{Made, Written};

/// The word that chooses a window's conversion: `--archive <target>:<profile>`.
pub const ARCHIVE: &str = "--archive";

/// What a confined window written for its boundary alone says when its archive key is pressed with nothing
/// chosen: it draws no chooser, so the choice is the command line's (ADR 4444).
pub const CHOOSE_ON_THE_COMMAND_LINE: &str = "nothing was converted: no target and profile were \
     chosen, and this window draws no chooser — start it with --archive <target>:<profile>, \
     2b:at-least-a-scan for one, and press Shift+A";

/// How many passes a conversion may make asking for tools before it stops.
///
/// The command line's bound and its reason: a request's identifier is a function of the
/// document, so one extra pass is all a correct implementation needs, and the bound is a ceiling
/// on a defect rather than on a profile (`CLAUDE.md` principle 3).
const MOST_TOOL_PASSES: usize = 4;

/// Reads `--archive`'s value, `<target>:<profile>` — `2b:at-least-a-scan`.
///
/// The profile is held by the name given, which may be one it no longer has: the conversion says
/// the new name when it starts, and a chooser starts on it.
///
/// # Errors
///
/// [`WordError::NoArchivePair`], [`WordError::NoSuchTarget`] or [`WordError::NoSuchProfile`]: the
/// value names no target this converter writes, or a profile it does not ship, and each sentence
/// names the ones it does.
pub fn chosen(value: &str) -> Result<Archiving, WordError> {
    let Some((target, profile)) = value.split_once(':') else {
        return Err(WordError::NoArchivePair);
    };
    let target = Target::parse(target).ok_or_else(|| WordError::NoSuchTarget {
        value: value.to_owned(),
    })?;
    if profiles::named(profile).is_none() {
        return Err(WordError::NoSuchProfile {
            value: value.to_owned(),
        });
    }
    Ok(Archiving {
        target,
        profile: profile.to_owned(),
    })
}

/// What a window's archive key does: convert as chosen, or put the choice in front of the person.
#[derive(Debug)]
pub enum Pressed {
    /// A target and a profile were chosen — by `--archive`, or by an earlier [`Choosing`] in this
    /// window — and this is the command that asks for the conversion.
    Convert(Command),
    /// Nothing was chosen yet: the window offers the six targets and the shipped profiles, and
    /// the person's choice is [`Choosing::chosen`] (ADR 1966).
    Choose(Choosing),
}

/// The archive key, pressed with `chosen` as the window holds it.
///
/// **No default target**, for `quorra-transform archive`'s reason: which part and level a
/// document has to reach is the one thing this program cannot work out for a person, so a key
/// pressed with nothing chosen asks rather than guessing — with the card or dialogue
/// [`Choosing`] describes, where a person reads each profile's own sentence before choosing it.
#[must_use]
pub fn pressed(chosen: Option<&Archiving>) -> Pressed {
    match chosen {
        Some(asked) => Pressed::Convert(Command::Archive(asked.clone())),
        None => Pressed::Choose(Choosing::new()),
    }
}

/// What such a window says to Control+Shift+A, the other windows' steps again: the choice it holds stays, and
/// another is the command line's (ADR 7198).
pub const CHOOSE_AGAIN_ON_THE_COMMAND_LINE: &str = "nothing was converted, and the \
     choice this window holds stays: this window draws no chooser, so another target or profile \
     is chosen by starting it again with --archive <target>:<profile>";

/// The archive key in a window that draws no chooser, pressed with `held` as the window holds it; `again` is
/// Control held with it, which never converts under the choice it would change (ADR 7198).
///
/// # Errors
///
/// The sentence to say, where nothing is converted.
pub fn pressed_without_a_chooser(
    held: Option<&Archiving>,
    again: bool,
) -> Result<Archiving, &'static str> {
    match held {
        Some(_) if again => Err(CHOOSE_AGAIN_ON_THE_COMMAND_LINE),
        Some(held) => Ok(held.clone()),
        None => Err(CHOOSE_ON_THE_COMMAND_LINE),
    }
}

/// One profile as a window offers it: the name a person chooses, and the one sentence the
/// profile's file states about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// The `[profile] name`, which is the word `--archive` and `--profile` take.
    pub name: String,
    /// The `[profile] sentence`, or the sentence saying why there is none to show.
    pub sentence: String,
    /// The file an operator's profile was read from; `None` for a shipped one.
    pub from: Option<PathBuf>,
}

/// The word that names the directory of an operator's own profiles: `--archive-profiles <dir>`.
pub const ARCHIVE_PROFILES: &str = "--archive-profiles";

/// The directory [`ARCHIVE_PROFILES`] named, for the process.
///
/// **The host's, once, at launch, and never a document's** (`doc/rfc/0014` section 6): only the
/// path is held here, and nothing in it is read until a chooser opens or a conversion runs, so a
/// launch that names one reads no file it did not read before (`CLAUDE.md` principle 2). One place
/// for the process rather than a field each window threads through, because all three windows and
/// the conversion thread ask the same question of it.
static OPERATORS_DIRECTORY: RwLock<Option<PathBuf>> = RwLock::new(None);

/// Names the directory a window offers an operator's own profiles from, beside the shipped ones.
pub fn offer_profiles_from(directory: PathBuf) {
    // A poisoned lock means a thread panicked while setting the path, which only this function
    // does; the path it was setting is replaced either way.
    let mut held = OPERATORS_DIRECTORY
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *held = Some(directory);
}

/// The operator's profiles, then the person's own ([`own`]), and the files not offered, read now.
fn operators() -> (Vec<profiles::OperatorProfile>, Vec<profiles::NotOffered>) {
    let directory = OPERATORS_DIRECTORY
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let (mut offered, mut refused) = directory.map_or_else(
        || (Vec::new(), Vec::new()),
        |directory| profiles::operators_profiles(&directory),
    );
    let (own, unread) = own::read();
    refused.extend(unread);
    for profile in own {
        if offered.iter().any(|one| one.name == profile.name) {
            refused.push(profiles::NotOffered {
                path: profile.path,
                why: format!(
                    "the profile is named {:?}, which one of {ARCHIVE_PROFILES} already states",
                    profile.name
                ),
            });
        } else {
            offered.push(profile);
        }
    }
    (offered, refused)
}

/// Every shipped profile, in [`profiles::SHIPPED`]'s order, each with its sentence; then every
/// profile of the directory [`ARCHIVE_PROFILES`] named, in file-name order.
///
/// Read from the profiles' own text each time rather than written beside their names here, so
/// that what a window offers is what `doc/profiles/` and the operator's files say and nothing else
/// (ADR 1966). A profile whose text does not read is still offered, with the reason in place of
/// its sentence, because choosing it is how a person reaches the conversion's own refusal of it —
/// and an operator's file that does not read is offered under its file name for the same reason.
#[must_use]
pub fn offered() -> Vec<Offered> {
    let mut offered: Vec<Offered> = profiles::SHIPPED
        .iter()
        .map(|shipped| Offered {
            name: shipped.name.to_owned(),
            sentence: match shipped.sentence() {
                Ok(Some(sentence)) => sentence,
                Ok(None) => "(the profile states no sentence about itself)".to_owned(),
                Err(error) => format!("(the profile does not read: {error})"),
            },
            from: None,
        })
        .collect();
    let (operators, refused) = operators();
    offered.extend(operators.into_iter().map(|profile| Offered {
        name: profile.name,
        sentence: profile.sentence.unwrap_or_else(|| {
            "(the operator's profile states no sentence about itself)".to_owned()
        }),
        from: Some(profile.path),
    }));
    offered.extend(refused.into_iter().map(|file| {
        Offered {
            name: file
                .path
                .file_stem()
                .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned()),
            sentence: format!("(the operator's profile is not offered: {})", file.why),
            from: Some(file.path),
        }
    }));
    offered
}

/// What the chooser is called.
pub const CHOOSING_TITLE: &str = "Convert to an Archive File (PDF/A)";

/// What the chooser says under its title: what a profile is (ADR 1942), so that nobody reads
/// one as an instruction.
pub const CHOOSING: &str =
    "A profile is the least a conversion may lose, never an instruction to lose it.";

/// A target and a profile being chosen after launch: one of [`Target::ALL`] and one of
/// [`offered`], each moved through by the keyboard or set by a press, until the person
/// confirms (ADR 1966).
///
/// **The state is the window's and the lists are this module's**, the shape
/// [`crate::Restrictions`] has: a window of the C interface draws these two lists and sends back two
/// indices; the others have [`steps`] (ADR 11667). A
/// first choice starts on the first of each — PDF/A-2b and `refuse-any-loss`, the profile that
/// loses nothing — and a choice made again starts on the one the window holds (ADR 2001); nothing
/// converts until the person confirms.
#[derive(Debug, Clone)]
pub struct Choosing {
    /// Which of [`Target::ALL`] is chosen.
    target: usize,
    /// Which of [`Self::profiles`] is chosen.
    profile: usize,
    /// The profiles, read when the choice began.
    profiles: Vec<Offered>,
}

impl Default for Choosing {
    fn default() -> Self {
        Self::new()
    }
}

impl Choosing {
    /// The choice as it begins: the first target and the first profile.
    #[must_use]
    pub fn new() -> Self {
        Self {
            target: 0,
            profile: 0,
            profiles: offered(),
        }
    }

    /// The choice as it begins again in a window that holds one: on the held target and profile,
    /// so that Enter keeps what the window has and an arrow moves from it (ADR 2001). Where nothing
    /// is held, or the held profile is not among those offered now, that half starts on the first.
    #[must_use]
    pub fn starting_on(held: Option<&Archiving>) -> Self {
        let mut choosing = Self::new();
        if let Some(held) = held {
            if let Some(target) = Target::ALL
                .iter()
                .position(|offered| *offered == held.target)
            {
                choosing.set_target(target);
            }
            if let Some(profile) = choosing
                .profiles
                .iter()
                .position(|offered| offered.name == profiles::current_name(&held.profile))
            {
                choosing.set_profile(profile);
            }
        }
        choosing
    }

    /// The targets, in the order offered.
    #[must_use]
    pub const fn targets(&self) -> &'static [Target] {
        &Target::ALL
    }

    /// The profiles, in the order offered.
    #[must_use]
    pub fn profiles(&self) -> &[Offered] {
        &self.profiles
    }

    /// Which target is chosen, as an index into [`Self::targets`].
    #[must_use]
    pub const fn target_index(&self) -> usize {
        self.target
    }

    /// Which profile is chosen, as an index into [`Self::profiles`].
    #[must_use]
    pub const fn profile_index(&self) -> usize {
        self.profile
    }

    /// Chooses the target at `index`; answers whether that changed anything. An index past the
    /// list chooses nothing.
    pub fn set_target(&mut self, index: usize) -> bool {
        let changed = index < Target::ALL.len() && index != self.target;
        if changed {
            self.target = index;
        }
        changed
    }

    /// Chooses the profile at `index`; answers whether that changed anything. An index past the
    /// list chooses nothing.
    pub fn set_profile(&mut self, index: usize) -> bool {
        let changed = index < self.profiles.len() && index != self.profile;
        if changed {
            self.profile = index;
        }
        changed
    }

    /// Moves the target by `by` places, stopping at either end rather than wrapping — what every
    /// other list in these windows does; answers whether it moved.
    pub fn move_target(&mut self, by: isize) -> bool {
        self.set_target(moved(self.target, by, Target::ALL.len()))
    }

    /// Moves the profile by `by` places, stopping at either end; answers whether it moved.
    pub fn move_profile(&mut self, by: isize) -> bool {
        self.set_profile(moved(self.profile, by, self.profiles.len()))
    }

    /// What the person chose, as `--archive` would have said it.
    #[must_use]
    pub fn chosen(&self) -> Archiving {
        Archiving {
            target: Target::ALL
                .get(self.target)
                .copied()
                .unwrap_or(Target::ALL[0]),
            profile: self.profiles.get(self.profile).map_or_else(
                || profiles::SHIPPED[0].name.to_owned(),
                |offered| offered.name.clone(),
            ),
        }
    }
}

/// `at` moved by `by` within `0..len`, held at the ends.
fn moved(at: usize, by: isize, len: usize) -> usize {
    at.saturating_add_signed(by).min(len.saturating_sub(1))
}

/// What a window says once a person has chosen: what it converts to, that the choice holds for
/// the rest of the window's life — the next press of the key converts without asking — and the
/// key that puts the chooser up again (ADR 1985).
#[must_use]
pub fn remembered(asked: &Archiving) -> String {
    format!(
        "chose {} under the profile {:?}; Shift+A converts to it from now on in this window, as \
         {ARCHIVE} {}:{} would have, and Ctrl+Shift+A chooses again",
        asked.target,
        asked.profile,
        target_word(asked.target),
        asked.profile
    )
}

/// The word `--archive` names a target by: `2b`, `4f`.
fn target_word(target: Target) -> String {
    target
        .to_string()
        .to_ascii_lowercase()
        .replace("pdf/a-", "")
}

/// What a window says where the chooser was closed without a choice.
pub const NOT_CHOSEN: &str = "nothing was converted: no target and profile were chosen";

/// Said where the chooser is answered after another file took the front: the choice stands for the next
/// conversion, and the file the person was looking at is not the one shown (ADR 10348).
pub const CHOSEN_FOR_ANOTHER: &str = "nothing was converted: the target was chosen for a document \
                                      that is no longer in front";

/// Where a converted file is written: beside the document, its target in the name.
///
/// `drive.pdf` converted to PDF/A-2b is `drive.pdfa-2b.pdf`, for `.edited.pdf`'s reason —
/// overwriting somebody's document is a decision this program has not been given — and the
/// target is in the name so that a directory's listing says which conversion each file is.
/// [`write_beside`] takes the next free name after it where one is there already.
#[must_use]
pub fn beside(path: &Path, target: Target) -> PathBuf {
    let name = crate::saving::named_after(path, &ending(target));
    path.with_file_name(name.unwrap_or_default())
}

/// What a conversion to `target` puts in the place of its document's extension.
pub(crate) fn ending(target: Target) -> String {
    let word = target
        .to_string()
        .to_ascii_lowercase()
        .replace("pdf/a-", "pdfa-");
    format!(".{word}.pdf")
}

/// One conversion, finished.
#[derive(Debug)]
pub struct Converted {
    /// The document it was asked of.
    pub document: DocumentId,
    /// What was asked for.
    pub asked: Archiving,
    /// The converted file, where one was written; `None` where a requirement was refused, and
    /// [`Self::lines`] says which.
    pub written: Option<Vec<u8>>,
    /// What the window says, in order: the profile once, then the report's lines per site, then
    /// anything the run declined.
    pub lines: Vec<String>,
    /// RFC 0002 section 4.5's JSON for the conversion, with its `profile` field, where the run got
    /// as far as a report.
    pub json: Option<String>,
}

/// Converts `bytes` as `asked` says, on the calling thread, opened with `password` where the
/// window holds the one the document opened with ([`crate::password::Kept`], ADR 1967).
///
/// The level is off because the reader's level was asked already: [`viewer_core::Event::Archiving`]
/// is the grant, and arrives only once `viewer-core` asked Table 22's bit 11 at that level.
#[must_use]
pub fn convert(
    document: DocumentId,
    bytes: pdf_syntax::FileBytes,
    mut asked: Archiving,
    password: Option<Secret>,
) -> Converted {
    let mut lines = Vec::new();
    // Not a repair: a file system that says nothing leaves the plan without a date, and an
    // archive that needs one is refused by name.
    let modified = bytes
        .metadata()
        .ok()
        .flatten()
        .and_then(|metadata| metadata.modified().ok());
    let source = match password {
        Some(password) => Source::with_password(bytes, password),
        None => Source::new(bytes),
    };
    let (written, json) = match planned(&asked, &mut lines) {
        Some(mut planned) => {
            planned.plan.source_modified = modified;
            asked.profile.clone_from(&planned.name);
            lines.extend(planned.renamed_base);
            lines.extend(planned.elsewhere);
            match passes(planned.plan, &source, &mut lines) {
                Some((done, sinks)) => said(&done, sinks, &planned.name, &mut lines),
                None => (None, None),
            }
        }
        None => (None, None),
    };
    Converted {
        document,
        asked,
        written,
        lines,
        json,
    }
}

/// The profile `asked` names — its name, its text, and the operator's file it was read from —
/// shipped or the operator's; `None` where it is neither or the operator's file is not offered, and
/// the last line says why.
fn the_profile(
    asked: &Archiving,
    lines: &mut Vec<String>,
) -> Option<(String, String, Option<PathBuf>)> {
    if let Some(shipped) = profiles::named(&asked.profile) {
        // A choice made or stored by a name the profile no longer has still names it, and the
        // conversion says the new one once (ADR 9845).
        lines.extend(profiles::renamed(&asked.profile));
        return Some((shipped.name.to_owned(), shipped.text.to_owned(), None));
    }
    // An operator's profile is read again as the conversion starts, and held to the check a
    // chooser held it to, so a file edited since it was offered is converted under what it now
    // says or refused with why (`doc/rfc/0014` section 6).
    let (operators, refused) = operators();
    if let Some(file) = refused.iter().find(|file| {
        file.path
            .file_stem()
            .is_some_and(|stem| stem.to_string_lossy() == asked.profile)
    }) {
        lines.push(format!(
            "cannot convert: the operator's profile {} is not offered: {}",
            file.path.display(),
            file.why
        ));
        return None;
    }
    let found = operators
        .into_iter()
        .find(|profile| profile.name == asked.profile)
        .map(|profile| (profile.name, profile.text, Some(profile.path)));
    if found.is_none() {
        lines.push(format!(
            "cannot convert: {:?} is not a profile this program ships or the operator's directory \
             holds; the shipped ones are {}",
            asked.profile,
            profiles::names()
        ));
    }
    found
}

/// A conversion's plan, and what the worker's command line names to state it again.
struct Planned {
    /// The plan, as the in-process route applies it.
    plan: ArchivePlan,
    /// The profile's own name.
    name: String,
    /// The operator's file the profile was read from; `None` for a shipped one.
    file: Option<PathBuf>,
    /// The operator's press, where the profile names one, as a path beside its file.
    press: Option<PathBuf>,
    /// What is said where the profile's `base` is a name a shipped one no longer has (ADR 9845);
    /// the worker says it for itself, so only the conversion in this process does here.
    renamed_base: Option<String>,
    /// The sites the profile leaves unanswered for a loss it takes at another, each with the line to
    /// add (ADR 9869); said by the worker for itself, as [`Self::renamed_base`] is.
    elsewhere: Vec<String>,
}

/// The plan `asked` names, with the profile's own name, after the lines that say what the profile
/// contributes; `None` where it cannot be made, and the last line says why.
fn planned(asked: &Archiving, lines: &mut Vec<String>) -> Option<Planned> {
    let profile = the_profile(asked, lines)?;
    planned_by(asked, profile, lines)
}

/// [`planned`], for a profile whose name, text and file are in hand.
fn planned_by(
    asked: &Archiving,
    (name, text, file): (String, String, Option<PathBuf>),
    lines: &mut Vec<String>,
) -> Option<Planned> {
    let contribution = match Contribution::read(&text, asked.target) {
        Ok(contribution) => contribution,
        Err(error) => {
            lines.push(format!(
                "cannot convert: the profile {name:?} does not read: {error}"
            ));
            return None;
        }
    };
    if !contribution.departures.is_empty() {
        lines.push(format!(
            "this cannot be converted: the profile {name:?} leaves out something the archive \
             standard asks for, which a window does not do (ISO 19005: quorra-transform archive \
             --depart-from-the-standard does it)"
        ));
        return None;
    }
    lines.push(format!(
        "converting to {} under the profile {name:?}: the sites below marked as answered by this \
         configuration were answered by it",
        asked.target
    ));
    for unbuilt in &contribution.unbuilt {
        lines.push(format!(
            "the profile answers {:?} with `{}`, which this version does not carry out yet; that \
             site stays refused with the sentence it names",
            unbuilt.site,
            unbuilt.remedy.word()
        ));
    }
    for tool in &contribution.tools {
        lines.push(format!(
            "the profile declares the tool {:?} as {} — {UNTRUSTED_INPUT_WARNING}",
            tool.name,
            tool.program.display()
        ));
    }
    let elsewhere = contribution
        .elsewhere
        .iter()
        .map(|elsewhere| format!("the profile: {}", elsewhere.sentence()))
        .collect();
    let press = match contribution.press.as_deref() {
        Some(named) => Some(configured_press(
            &name,
            file.as_deref(),
            named,
            asked.target,
            lines,
        )?),
        None => None,
    };
    let press_file = press.as_ref().map(|(_, path)| path.clone());
    let press = press.map(|(bytes, _)| bytes);
    let names = match "archive.pdf".parse() {
        Ok(names) => names,
        Err(error) => {
            lines.push(format!("cannot convert: the output's name: {error}"));
            return None;
        }
    };
    let plan = ArchivePlan {
        source: 0,
        names,
        target: asked.target,
        authorised: contribution.authorised,
        profile: None,
        press,
        substitute_fonts: true,
        supplied_fonts: BTreeMap::new(),
        cjk_pack: None,
        lgc_pack: None,
        departures: Vec::new(),
        claim_conformance: false,
        forms: contribution.forms,
        derivations: contribution.derivations,
        supplies: contribution.supplies,
        preservations: contribution.preservations,
        annotation_flags: contribution.annotation_flags,
        stopped: contribution.stopped,
        resolutions: contribution.resolutions,
        tool_outputs: ToolOutputs::new(),
        external_data: BTreeMap::new(),
        clock: pdf_archive_convert::Clock::System,
        source_modified: None,
        // What a window archives is a document it has open.
        envelope: None,
    };
    Some(Planned {
        plan,
        name,
        file,
        press: press_file,
        renamed_base: contribution.renamed_base,
        elsewhere,
    })
}

/// `[profile] press`: the operator's CMYK press, read from beside their profile's file and held to
/// the target by the check the command line's `--config` applies (`doc/adr/2704`); `None` where it
/// cannot be used, and the last line says why. A shipped profile names none. The path is the
/// worker's to be allowed to read (`runner`'s fences).
fn configured_press(
    name: &str,
    file: Option<&Path>,
    named: &str,
    target: Target,
    lines: &mut Vec<String>,
) -> Option<(std::sync::Arc<[u8]>, PathBuf)> {
    let Some(file) = file else {
        lines.push(format!(
            "cannot convert: the profile {name:?} names the press {named:?}, and only an \
             operator's profile, read from a file, can name one relative to that file"
        ));
        return None;
    };
    let path = file
        .parent()
        .map_or_else(|| PathBuf::from(named), |directory| directory.join(named));
    let checked = std::fs::read(&path)
        .map_err(|error| format!("it cannot be read ({error})"))
        .and_then(|bytes| {
            pdf_archive_convert::configured_press(&bytes, target)
                .map_err(|refused| refused.to_string())
        });
    match checked {
        Ok(press) => Some((press, path)),
        Err(why) => {
            lines.push(format!(
                "cannot convert: the profile {name:?} names the press {}, and {why}",
                path.display()
            ));
            None
        }
    }
}

/// Converts until no pass asks for a tool it has not had, running each request through the one
/// shared executor (`doc/questions/A54`); `None` where the converter refused outright, and the
/// last line says why.
fn passes(
    mut plan: ArchivePlan,
    source: &Source,
    lines: &mut Vec<String>,
) -> Option<(pdf_archive_convert::Converted, MemorySinks)> {
    let sources = [source];
    let policy = Policy::uniform(Level::Off);
    let budget = Budget::default();
    let mut passes = 0_usize;
    loop {
        let sinks = MemorySinks::new();
        let done = match pdf_archive_convert::convert(&plan, &sources, &sinks, &policy, &budget) {
            Ok(done) => done,
            Err(refusal) => {
                lines.push(format!("cannot convert: {refusal}"));
                return None;
            }
        };
        passes = passes.saturating_add(1);
        if done.report.requested.is_empty() || passes > MOST_TOOL_PASSES {
            return Some((done, sinks));
        }
        let mut learned = false;
        for request in &done.report.requested {
            if plan.tool_outputs.get(&request.id).is_some() {
                continue;
            }
            lines.push(format!(
                "running the tool {:?} ({}) over {} — doc/rfc/0007 section 4.5",
                request.tool,
                request.program.display(),
                request.subject
            ));
            match pdf_transform::executor::execute(request) {
                Ok(result) => {
                    plan.tool_outputs.insert(result);
                    learned = true;
                }
                Err(error) => lines.push(format!("the tool did not run: {error}")),
            }
        }
        if !learned {
            return Some((done, sinks));
        }
    }
}

/// The report's lines, the file where one was written, and the JSON with its `profile` field.
fn said(
    done: &pdf_archive_convert::Converted,
    sinks: MemorySinks,
    profile: &str,
    lines: &mut Vec<String>,
) -> (Option<Vec<u8>>, Option<String>) {
    let report = &done.report;
    let conversion = &done.conversion;
    let mut named: Conversion = conversion.clone();
    named.configuration = Some(profile.to_owned());
    lines.extend(
        conversion
            .render()
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_owned),
    );
    let json = Some(named.to_json().render());
    for warning in &report.warnings {
        match warning.page {
            Some(page) => lines.push(format!("page {page}: {}", warning.detail)),
            None => lines.push(warning.detail.clone()),
        }
    }
    for declined in &report.refused {
        lines.push(format!(
            "refused: {}: {}",
            declined.subject, declined.detail
        ));
    }
    let written = if conversion.achieved.is_some() {
        sinks
            .into_outputs()
            .into_iter()
            .next()
            .map(|(_, bytes)| bytes)
    } else {
        None
    };
    (written, json)
}

/// Writes a finished conversion beside the document, and says what happened.
///
/// Rule 2's other half: the converter produced the bytes and the window owns the filesystem. A
/// file already there under the name is somebody's, so the next free name is taken and said, as
/// `crate::saving::write_after` does for a save (ADR 10550).
#[must_use]
pub fn write_beside(path: &Path, converted: &Converted) -> String {
    put_beside(path, converted).map_or_else(|refusal| refusal, |written| wrote(&written, converted))
}

/// What the terminal says of `written`, the file of `converted`.
#[must_use]
pub fn wrote(written: &Written, converted: &Converted) -> String {
    format!(
        "converted to {} under the profile {:?}: wrote {} bytes to {}",
        converted.asked.target,
        converted.asked.profile,
        written.bytes,
        crate::place::shown(&written.path)
    )
}

/// What is said where the worker that would convert is missing, in a window whose own process reads no
/// document: the reason, and that the archive is not made there either.
#[must_use]
pub fn not_converted_here(question: &crate::restriction::Question) -> String {
    format!(
        "{} This window reads no document in its own process, so it does not make the archive there either.",
        question.reasons
    )
}

/// What kind of an archive `converted` is, for the line that says it is written.
#[must_use]
pub fn kind_of(converted: &Converted) -> String {
    format!(
        "It is an archive file of the kind {}, made by the profile {}.",
        converted.asked.target, converted.asked.profile
    )
}

/// [`write_beside`], for a window that goes on with the file.
///
/// # Errors
///
/// The sentence to say, where nothing was written.
pub fn put_beside(path: &Path, converted: &Converted) -> Result<Written, String> {
    let Some(bytes) = &converted.written else {
        return Err(format!(
            "no {} file was written: the lines above say which requirement refused",
            converted.asked.target
        ));
    };
    let written = crate::saving::write_after(path, &ending(converted.asked.target), bytes)?;
    // A document that came out of another file has none of its own there to be measured.
    let before = std::fs::metadata(path)
        .ok()
        .and_then(|found| usize::try_from(found.len()).ok());
    Ok(Written {
        path: written,
        bytes: bytes.len(),
        before,
        made: Made::Archive,
    })
}

mod own;
pub(crate) mod runner;
pub mod steps;

pub use runner::{Arrived, Converter, NotStarted, STOP_KEY, Wake};

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A window without a chooser converts to what it holds, and to nothing it would have to choose first.
    #[test]
    fn a_window_without_a_chooser_says_how_to_choose() {
        let held = chosen("2b:at-least-a-scan").expect("a target and a shipped profile");
        assert_eq!(
            pressed_without_a_chooser(Some(&held), false),
            Ok(held.clone())
        );
        assert_eq!(
            pressed_without_a_chooser(Some(&held), true),
            Err(CHOOSE_AGAIN_ON_THE_COMMAND_LINE)
        );
        for again in [false, true] {
            assert_eq!(
                pressed_without_a_chooser(None, again),
                Err(CHOOSE_ON_THE_COMMAND_LINE)
            );
        }
    }

    #[test]
    fn the_word_names_a_target_and_a_shipped_profile() {
        let asked = chosen("2b:at-least-a-scan").expect("a target and a profile");
        assert_eq!(asked.target, Target::Two(pdf_archive::Level::B));
        assert_eq!(asked.profile, "at-least-a-scan");
        let wrong = chosen("2b:as-printed").expect_err("no such profile");
        assert!(wrong.to_string().contains("as-shown"), "{wrong}");
        let wrong = chosen("1b:as-shown").expect_err("no such target");
        assert!(wrong.to_string().contains("A17"), "{wrong}");
        let wrong = chosen("2b").expect_err("no profile");
        assert!(wrong.to_string().contains("2b:at-least-a-scan"), "{wrong}");
    }

    /// A name a profile no longer has goes on naming it (ADR 9845): the word is taken, the chooser
    /// put up again starts on the profile, and a conversion asked for by it — by a window that
    /// holds the choice, or by a caller of the C library — runs under the profile, says the new
    /// name once and reports under it.
    #[test]
    fn a_former_name_still_converts_and_says_the_new_one_once() {
        let held = chosen("2b:as-if-printed").expect("the old name is taken");
        let again = Choosing::starting_on(Some(&held));
        assert_eq!(again.chosen().profile, "at-least-a-scan");
        let converted = convert(DocumentId(1), test_document().into(), held, None);
        assert!(converted.written.is_some(), "{:?}", converted.lines);
        let said = converted
            .lines
            .iter()
            .filter(|line| line.contains("as-if-printed"))
            .count();
        assert_eq!(said, 1, "{:?}", converted.lines);
        assert_eq!(converted.asked.profile, "at-least-a-scan");
        let json = converted.json.expect("a report");
        assert!(json.contains("\"profile\": \"at-least-a-scan\""), "{json}");
    }

    /// With nothing chosen the key offers the six targets and every shipped profile with the
    /// sentence its file states; with something chosen it converts without asking.
    #[test]
    fn nothing_chosen_offers_the_choice_and_a_choice_converts() {
        let Pressed::Choose(mut choosing) = pressed(None) else {
            panic!("no default target: the key asks")
        };
        assert_eq!(choosing.targets(), &Target::ALL);
        // The shipped ones, first: a directory another test names adds its profiles after them.
        let names: Vec<&str> = choosing
            .profiles()
            .iter()
            .filter(|offered| offered.from.is_none())
            .map(|offered| offered.name.as_str())
            .collect();
        let shipped: Vec<&str> = profiles::SHIPPED
            .iter()
            .map(|shipped| shipped.name)
            .collect();
        assert_eq!(names, shipped);
        assert_eq!(
            choosing.profiles()[1].sentence,
            "Convert whenever a mitigation exists. Keep at least what a scan of the pages would \
             keep, and more wherever that costs nothing."
        );
        assert_eq!(choosing.chosen().profile, "refuse-any-loss");
        assert!(!choosing.move_profile(-1), "held at the top, never wrapped");
        assert!(choosing.move_profile(1));
        assert!(choosing.move_target(5));
        assert!(!choosing.set_target(6), "past the list chooses nothing");
        let asked = choosing.chosen();
        assert_eq!(
            asked,
            chosen("4e:at-least-a-scan").expect("the same choice, typed")
        );
        assert!(
            remembered(&asked).contains("--archive 4e:at-least-a-scan"),
            "{}",
            remembered(&asked)
        );
        assert!(remembered(&asked).ends_with("Ctrl+Shift+A chooses again"));
        assert!(
            matches!(pressed(Some(&asked)), Pressed::Convert(Command::Archive(again)) if again == asked)
        );
    }

    /// The chooser put up again starts on the choice the window holds, so Enter keeps it; with
    /// nothing held it starts where a first choice does (ADR 2001).
    #[test]
    fn a_choice_made_again_starts_on_the_one_held() {
        let held = chosen("4e:at-least-a-scan").expect("a shipped profile");
        let again = Choosing::starting_on(Some(&held));
        assert_eq!(again.chosen(), held);
        assert_eq!(again.target_index(), 5);
        assert_eq!(again.profile_index(), 1);
        let first = Choosing::starting_on(None);
        assert_eq!((first.target_index(), first.profile_index()), (0, 0));
        assert_eq!(first.chosen().profile, "refuse-any-loss");
    }

    #[test]
    fn the_file_goes_beside_the_document_with_its_target_in_the_name() {
        assert_eq!(
            beside(
                Path::new("/tmp/drive.pdf"),
                Target::Two(pdf_archive::Level::B)
            ),
            PathBuf::from("/tmp/drive.pdfa-2b.pdf")
        );
        assert_eq!(
            beside(
                Path::new("a.pdf"),
                Target::Four(pdf_archive::Flavour::Plain)
            ),
            PathBuf::from("a.pdfa-4.pdf")
        );
    }

    /// A file that is not a PDF refuses with the converter's sentence, said, and writes nothing.
    #[test]
    fn a_file_that_does_not_open_is_said_and_writes_nothing() {
        let asked = chosen("2b:at-least-a-scan").expect("chosen");
        let converted = convert(DocumentId(1), b"not a pdf".to_vec().into(), asked, None);
        assert!(converted.written.is_none());
        assert!(
            converted
                .lines
                .iter()
                .any(|line| line.starts_with("cannot convert")),
            "{:?}",
            converted.lines
        );
    }

    /// A one-page document this tree writes converts to PDF/A-2b under `at-least-a-scan`, and the
    /// JSON names the profile.
    #[test]
    fn a_small_document_converts_and_the_json_names_the_profile() {
        let bytes = test_document();
        let asked = chosen("2b:at-least-a-scan").expect("chosen");
        let converted = convert(DocumentId(1), bytes.into(), asked, None);
        assert!(converted.written.is_some(), "{:#?}", converted.lines);
        let json = converted.json.expect("a report");
        assert!(json.contains("\"profile\": \"at-least-a-scan\""), "{json}");
        assert!(
            converted.lines[0].contains("under the profile \"at-least-a-scan\""),
            "{:?}",
            converted.lines
        );
    }

    /// The operator's profiles the next test offers: one that converts, one that does not read, two
    /// that name a press and one written before an answer belonged to its site.
    fn write_an_operators_files(directory: &Path) {
        std::fs::write(
            directory.join("mine.toml"),
            "[profile]\nname = \"mine-as-printed\"\nsentence = \"mine\"\nbase = \"at-least-a-scan\"\n",
        )
        .expect("written");
        std::fs::write(directory.join("broken.toml"), "[profile\n").expect("written");
        // An operator's press beside their profile, and a profile naming one that is not there
        // (`doc/adr/2704`).
        std::fs::write(
            directory.join("inks.icc"),
            include_bytes!("../../../data/icc/quorra-assumed-inks.icc"),
        )
        .expect("written");
        for (file, press) in [
            ("pressed.toml", "inks.icc"),
            ("unpressed.toml", "missing.icc"),
        ] {
            std::fs::write(
                directory.join(file),
                format!(
                    "[profile]\nname = \"{}\"\nbase = \"at-least-a-scan\"\npress = \"{press}\"\n",
                    file.trim_end_matches(".toml")
                ),
            )
            .expect("written");
        }
        std::fs::write(
            directory.join("older.toml"),
            "[profile]\nname = \"older\"\n\
             [site.\"graphics/only-operators-the-base-standard-defines\"]\nremedy = \"discard\"\n",
        )
        .expect("written");
    }

    /// A profile that takes a loss at one site and leaves another that costs it is told the line to
    /// add, once (ADR 9869). The C interface's archiving is this function.
    fn assert_the_older_profile_is_told_the_line_to_add_once(asked: &Archiving) {
        let older = convert(DocumentId(1), test_document().into(), asked.clone(), None);
        let line = "[site.\"graphics/graphics-state-blend-modes-are-defined\"] try = \
                    [\"discard:content-as-drawn\"]";
        let told = older
            .lines
            .iter()
            .filter(|said| said.contains(line))
            .count();
        assert_eq!(told, 1, "{:#?}", older.lines);
        // Where a worker converts, it says the line itself, so the window adds none.
        let mut before_the_worker = Vec::new();
        assert!(planned(asked, &mut before_the_worker).is_some());
        assert!(!before_the_worker.iter().any(|said| said.contains(line)));
    }

    /// `doc/rfc/0014` section 6: the directory the host names is offered beside the shipped list,
    /// a file that does not read is offered with why, and choosing the operator's profile converts
    /// under it, the JSON naming it.
    #[test]
    fn an_operators_profile_is_offered_after_the_shipped_ones_and_converts() {
        let directory =
            std::env::temp_dir().join(format!("archive-profiles-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a directory");
        write_an_operators_files(&directory);
        offer_profiles_from(directory.clone());
        let offered = offered();
        let shipped = profiles::SHIPPED.len();
        assert!(
            offered[..shipped]
                .iter()
                .all(|offered| offered.from.is_none())
        );
        let mine = offered
            .iter()
            .find(|offered| offered.name == "mine-as-printed")
            .expect("offered");
        assert_eq!(mine.sentence, "mine");
        let broken = offered
            .iter()
            .find(|offered| offered.name == "broken")
            .expect("offered with why");
        assert!(
            broken.sentence.contains("is not offered"),
            "{}",
            broken.sentence
        );
        let asked = Archiving {
            target: Target::Two(pdf_archive::Level::B),
            profile: "mine-as-printed".to_owned(),
        };
        let converted = convert(DocumentId(1), test_document().into(), asked, None);
        assert!(converted.written.is_some(), "{:#?}", converted.lines);
        let json = converted.json.expect("a report");
        assert!(json.contains("\"profile\": \"mine-as-printed\""), "{json}");
        let asked = Archiving {
            target: Target::Two(pdf_archive::Level::B),
            profile: "broken".to_owned(),
        };
        let refused = convert(DocumentId(1), test_document().into(), asked, None);
        assert!(refused.written.is_none());
        assert!(
            refused
                .lines
                .iter()
                .any(|line| line.contains("is not offered")),
            "{:?}",
            refused.lines
        );
        let asked = |profile: &str| Archiving {
            target: Target::Two(pdf_archive::Level::B),
            profile: profile.to_owned(),
        };
        assert_the_older_profile_is_told_the_line_to_add_once(&asked("older"));
        let pressed = convert(
            DocumentId(1),
            test_document().into(),
            asked("pressed"),
            None,
        );
        assert!(pressed.written.is_some(), "{:#?}", pressed.lines);
        let unpressed = convert(
            DocumentId(1),
            test_document().into(),
            asked("unpressed"),
            None,
        );
        assert!(unpressed.written.is_none());
        assert!(
            unpressed
                .lines
                .last()
                .is_some_and(|line| line.contains("names the press")
                    && line.contains("missing.icc")
                    && line.contains("cannot be read")),
            "{:?}",
            unpressed.lines
        );
        let _ = std::fs::remove_dir_all(&directory);
    }

    /// A document behind §7.6.4.1's user password converts with the password the window kept,
    /// and is refused at the open without it — which is the whole of what the window owes it
    /// (ADR 1967). What the conversion then does about the encryption is the converter's.
    #[test]
    fn an_encrypted_document_converts_under_the_password_it_opened_with() {
        let bytes = encrypted(&test_document(), "user");
        let asked = chosen("2b:at-least-a-scan").expect("chosen");
        let refused = convert(DocumentId(1), bytes.clone().into(), asked.clone(), None);
        assert!(refused.written.is_none());
        assert!(
            refused
                .lines
                .iter()
                .any(|line| line.starts_with("cannot convert") && line.contains("password")),
            "{:?}",
            refused.lines
        );
        let opened = convert(
            DocumentId(1),
            bytes.into(),
            asked,
            Some(Secret::from("user".to_owned())),
        );
        // Past the open: the report reaches ISO 19005-2 section 6.1.3's site, which only a file
        // that was decrypted can be judged at.
        assert!(
            !opened
                .lines
                .iter()
                .any(|line| line.starts_with("cannot convert")),
            "{:?}",
            opened.lines
        );
        assert!(
            opened
                .lines
                .iter()
                .any(|line| line.contains("file-structure/no-encryption")),
            "{:?}",
            opened.lines
        );
        assert!(opened.json.is_some(), "{:?}", opened.lines);
    }

    /// `plain` under §7.6.4's standard security handler, with `user` as its user password.
    pub(crate) fn encrypted(plain: &[u8], user: &str) -> Vec<u8> {
        use pdf_syntax::serialize::{
            Access, Assembly, Entropy, Form, Options, Protection, serialize_encrypted,
        };
        /// A fixed source, so the file is a function of the test.
        struct Counting(u8);
        impl Entropy for Counting {
            fn fill(&mut self, out: &mut [u8]) -> bool {
                for byte in out.iter_mut() {
                    *byte = self.0;
                    self.0 = self.0.wrapping_add(1);
                }
                true
            }
        }
        let source = pdf_syntax::Document::open(plain.to_vec()).expect("the plain file opens");
        let mut assembly = Assembly::new(vec![&source]);
        for number in 1..=4 {
            assembly
                .copy(0, pdf_syntax::object::ObjectId::new(number, 0))
                .expect("the assembly takes the object");
        }
        assembly.set_root(pdf_syntax::object::ObjectId::new(1, 0));
        let mut out = Vec::new();
        serialize_encrypted(
            &assembly,
            pdf_syntax::Version { major: 1, minor: 7 },
            Options::new(Form::Table),
            &Protection {
                user_password: user,
                owner_password: "owner",
                access: Access::ALL,
                encrypt_metadata: true,
            },
            &mut Counting(0),
            &mut out,
        )
        .expect("the file is written");
        out
    }

    /// One page with one filled rectangle, its cross-reference table at the offsets it states:
    /// nothing in it a conversion to PDF/A-2b has to refuse.
    pub(crate) fn test_document() -> Vec<u8> {
        test_document_with("")
    }

    /// The same with `catalog` in its catalog.
    pub(crate) fn test_document_with(catalog: &str) -> Vec<u8> {
        let content = b"0 0 1 rg 10 10 50 50 re f";
        let objects = [
            format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>"),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>".to_owned(),
            format!(
                "<< /Length {} >>\nstream\n{}\nendstream",
                content.len(),
                String::from_utf8_lossy(content)
            ),
        ];
        let mut file = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(file.len());
            file.extend_from_slice(
                format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
            );
        }
        let table = file.len();
        file.extend_from_slice(
            format!(
                "xref\n0 {}\n0000000000 65535 f \n",
                objects.len().saturating_add(1)
            )
            .as_bytes(),
        );
        for offset in offsets {
            file.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        file.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n",
                objects.len().saturating_add(1)
            )
            .as_bytes(),
        );
        file
    }
}
