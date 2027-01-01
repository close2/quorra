//! Derives files from a document: pages as images, embedded images, embedded files.
//!
//! ```sh
//! quorra-transform render      in.pdf --dpi 150 -o 'page-%d.png'
//! quorra-transform render      in.pdf --pages 7 --scale-to 1600 -o -
//! quorra-transform images      in.pdf --pages 1-10 --min-pixels 32 -o 'img-%d.png'
//! quorra-transform images      in.pdf --list --report=json
//! quorra-transform images      in.pdf --native -o 'img-%d'
//! quorra-transform attachments in.pdf --list
//! quorra-transform attachments in.pdf --save-all -o dir/
//! quorra-transform attachments in.pdf --save NAME -o file.bin
//! quorra-transform attachments in.pdf --attach report.csv --description 'Q3' -o out.pdf
//! quorra-transform attachments in.pdf --attach data.csv --to-page 3 --icon Graph -o out.pdf
//! quorra-transform attachments in.pdf --remove report.csv -o out.pdf
//! quorra-transform render      in.pdf --page-box media --no-annotations -o 'page-%d.png'
//! quorra-transform images      in.pdf --no-mask -o 'img-%d.png'
//! quorra-transform split       in.pdf -o 'page-%d.pdf'
//! quorra-transform split       in.pdf --every 10 -o 'part-%d.pdf'
//! quorra-transform split       in.pdf --pages 1-3,7-end -o 'sel-%d.pdf'
//! quorra-transform split       in.pdf --at-bookmarks=1 -o '%d-%t.pdf'
//! quorra-transform merge       a.pdf b.pdf -o out.pdf
//! quorra-transform merge       a.pdf:1-5 b.pdf:end-1 -o out.pdf
//! quorra-transform merge       --collate a.pdf b.pdf -o out.pdf
//! quorra-transform pages       in.pdf --delete r1 --rotate +90:1-end -o out.pdf
//! quorra-transform optimize    in.pdf -o out.pdf
//! quorra-transform optimize    in.pdf --object-streams disable --recompress none -o out.pdf
//! quorra-transform optimize    in.pdf --images quality=80 -o out.pdf
//! quorra-transform optimize    in.pdf --images downsample=150,above=225,quality=80,grey -o out.pdf
//! quorra-transform optimize    in.pdf --at-most 10MB -o out.pdf
//! quorra-transform optimize    in.pdf --what
//! quorra-transform optimize    in.pdf --paths shorten -o out.pdf
//! quorra-transform optimize    in.pdf --draw-heavy=200 -o out.pdf
//! quorra-transform repair      in.pdf -o out.pdf
//! quorra-transform repair      in.pdf --check
//! quorra-transform clean       in.pdf --without-notes --without-who-and-when -o out.pdf
//! quorra-transform protect     in.pdf -o out.pdf
//! quorra-transform protect     in.pdf --owner --forbid copy,change -o out.pdf
//! quorra-transform protect     in.pdf --none -o out.pdf
//! quorra-transform protect     in.pdf --for anna.cer --for ben.cer --forbid change --for-me me.cer -o out.pdf
//! quorra-transform archive     in.pdf --to 4 -o out.pdf
//! quorra-transform archive     in.pdf --to 2b --authorise image-smoothing -o out.pdf
//! quorra-transform archive     in.pdf --to 2b --or-else-to 4 -o out.pdf
//! quorra-transform archive     in.pdf --to 2u --profile as-shown --show-changes -o out.pdf
//! quorra-transform archive     in.pdf --to 4 --output-intent-profile press.icc -o out.pdf
//! ```

//!
//! **Diagnostics go to stderr, always.** stdout carries bytes (under `-o -`) or the report, never
//! prose — the same discipline as `tools/pdf-retrieve`. The exit status is RFC 0002 section 4.4's:
//! 0 clean, 2 the file defeated us, 3 written with warnings — a named loss an archive took is one
//! (ADR 9813), and so is a source that had to be mended (ADR 11065) — 4 refused by name with nothing
//! written, 5 refused in part with files written, 6 this program could not run, 7 a file named is not
//! there or cannot be read, 8 a password is needed, 1 a usage error.
//!
//! **This program is the first consumer of `pdf_transform`'s seam and nothing more**: it turns
//! argv into a [`pdf_transform::Plan`] or a [`pdf_archive_convert::ArchivePlan`], opens paths into [`pdf_transform::Source`]s and [`pdf_transform::Sinks`], and prints what
//! [`pdf_transform::apply`] or [`pdf_archive_convert::convert`] reports. Everything a document means is decided below it.
//!
//! **Passwords never appear on the command line.** An argv password is visible in `/proc` and in
//! every shell history, so there is no `--password` flag — deliberately, and this sentence is
//! why its absence is a decision. A script hands one over by `--password-fd <n>`, one line from an
//! open descriptor, or by `--password-file <file>`, a file's one line. A person at a terminal is
//! asked, and nothing of what they type is shown; nobody is ever asked in a script (ADR 11374).

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pdf_archive_convert::facts as archived;
use pdf_archive_convert::profiles::Contribution;
use pdf_archive_convert::{
    ArchivePlan, Authorisations, CjkPack, Collection, Configuration, Conversion, Converted,
    ExternalData, LgcFace, LgcPack, Loss, PackFiles, sites,
};
use pdf_model::icc::Identification;
use pdf_transform::attachments::{Action, AttachmentsPlan, OnPage, Payload, parse_iso_8601};
use pdf_transform::clean::{CleanPlan, Without};
use pdf_transform::confined::AskedFor;
use pdf_transform::images::ImagesPlan;
use pdf_transform::merge::{Input, MergePlan};
use pdf_transform::optimize::{OptimizePlan, SmallerPlan};
use pdf_transform::optimize_images::ImageRecompression;
use pdf_transform::pages::{Angle, Edit, PagesPlan};
use pdf_transform::passwords::PasswordList;
use pdf_transform::pattern::Pattern;
use pdf_transform::protect::people::{Allowed, People, Person};
use pdf_transform::protect::{Lock, OpensFor, ProtectPlan, Withheld};
use pdf_transform::range::Selection;
use pdf_transform::redact::{BlackOutPlan, OnRefusal, RedactPlan};
use pdf_transform::render::{ImageFormat, RenderPlan, Sizing, parse_boundary};
use pdf_transform::repair::{COMPARE_FOR, RepairPlan};
use pdf_transform::smaller::dots::{FewerDots, PicturePlan};
use pdf_transform::smaller::facts::Fact;
use pdf_transform::smaller::{self, PictureLoss, dots};
use pdf_transform::split::{Pieces, SplitPlan};
use pdf_transform::update::{INFORMATION_KEYS, InfoEntry};
use pdf_transform::weigh::WeighPlan;

use pdf_syntax::serialize::{ObjectStreams, Streams};
use pdf_transform::confined::{Reading, World};
use pdf_transform::{
    Access, Budget, Exit, Level, Listed, Operation, Plan, Policy, Protect, Refusal, Report, Secret,
    Sinks, Source, apply_protected,
};

/// `print!` to the world's standard output.
macro_rules! out {
    ($io:expr, $($argument:tt)*) => {
        $io.print(&format!($($argument)*))
    };
}

/// `println!` to the world's standard output.
macro_rules! outln {
    ($io:expr) => {
        $io.print("\n")
    };
    ($io:expr, $($argument:tt)*) => {
        $io.print(&format!("{}\n", format_args!($($argument)*)))
    };
}

/// `eprint!` to the world's standard error.
macro_rules! err {
    ($io:expr, $($argument:tt)*) => {
        $io.say(&format!($($argument)*))
    };
}

/// `eprintln!` to the world's standard error.
macro_rules! errln {
    ($io:expr, $($argument:tt)*) => {
        $io.say(&format!("{}\n", format_args!($($argument)*)))
    };
}

// Both by path, so that `quorra-transform-worker`, which takes this file by path too, finds them
// where this binary does.
#[path = "quorra-transform/changes.rs"]
mod changes;
#[path = "quorra-transform/files.rs"]
mod files;
#[path = "quorra-transform/here.rs"]
mod here;
#[path = "quorra-transform/route.rs"]
mod route;

/// What went wrong before or while applying the plan.
#[derive(Debug, thiserror::Error)]
enum Failure {
    /// The caller got the arguments wrong; usage is printed.
    #[error("{0}")]
    Usage(String),
    /// A configuration the command line names does not read. The status is a usage error's, and
    /// the usage text is not printed: the arguments were right and the file was not, so the
    /// sentence naming the file, the line and the target is the whole of what helps.
    #[error("{0}")]
    Configuration(String),
    /// A path could not be read.
    #[error("{0}: cannot be read ({1})")]
    Unreadable(PathBuf, std::io::Error),
    /// The password descriptor could not be read.
    #[error("--password-fd {0}: cannot be read ({1})")]
    Password(u32, std::io::Error),
    /// A file with a password could not be read, or holds none.
    #[error("{} {}: {because}", .flag, .named.display())]
    PasswordFile {
        /// The flag that names it.
        flag: &'static str,
        /// The file.
        named: PathBuf,
        /// Why not, which says nothing of what is in it.
        because: std::io::Error,
    },
    /// A password for the copy is needed, and nobody was there to type it or somebody would not.
    #[error(
        "a {0} password for the copy is needed: type it at a terminal, or hand it over with \
         --encrypt-{1}-fd or --encrypt-{1}-file"
    )]
    NoNewPassword(&'static str, &'static str),
    /// The list of passwords could not be read, or is none.
    #[error("--password-list {}: {because}", .named.display())]
    PasswordList {
        /// The file, or `-` for standard input.
        named: PathBuf,
        /// Why: the reading's error, or what is wrong with the list, which holds none of it.
        because: String,
        /// Whether it is the reading that failed: the list is not there or cannot be read.
        unread: bool,
    },
    /// The terminal the question was put on could not be read from.
    #[error("--restrictions=ask: the answer could not be read ({0})")]
    Answer(String),
    /// The seam refused.
    #[error("{0}")]
    Refused(#[from] Refusal),
    /// This program could not go on, whatever the arguments and the document: a tool the
    /// configuration names could not be attempted at all, or the passes did not end (A1412).
    #[error("{0}")]
    CouldNotRun(String),
}

impl Failure {
    /// The exit status.
    fn exit(&self) -> Exit {
        match self {
            Self::Usage(_) | Self::Configuration(_) => Exit::Usage,
            Self::Unreadable(..) | Self::PasswordList { unread: true, .. } => Exit::Unreadable,
            // A file that is there and holds no password is wrong; one that cannot be read is missing.
            Self::PasswordFile { because, .. }
                if because.kind() != std::io::ErrorKind::InvalidData =>
            {
                Exit::Unreadable
            }
            Self::Password(..)
            | Self::PasswordFile { .. }
            | Self::PasswordList { .. }
            | Self::Answer(_) => Exit::Error,
            Self::NoNewPassword(..) => Exit::PasswordNeeded,
            Self::Refused(refusal) => refusal.exit(),
            Self::CouldNotRun(_) => Exit::CouldNotRun,
        }
    }
}

/// `CLAUDE.md` principle 3's *ask* level, on a command line — the first of ADR 0874's two round
/// trips, asked here and answered on the terminal.
///
/// **The level is asked on a terminal, and only on one** (ADR 0875 section 2). RFC 0002 section
/// 13's fourth open question is right that "a pipe cannot 'ask'": with no terminal on standard
/// input the level is left alone and `apply` answers it with
/// [`pdf_transform::Refusal::Unanswered`], which is the honest degradation and not a silent
/// proceed. But this program is not always a pipe, and the suite draws the same distinction for
/// §7.6.4.1's password ("interactive, the default when a document refuses and stdin is a tty"),
/// so where there is a terminal the question is put on it.
///
/// The question is asked before anything is written, of every document the plan reads, and a
/// `yes` lowers the job's operation, and only that one, to `Level::Off` — which is what a person
/// consenting to the operation has chosen for it, and the level `CLAUDE.md` says "shall always be
/// possible". A `no` is
/// [`Exit::Refused`]'s own status with the document's reasons, because a question declined is
/// not the same event as a policy refusing.
///
/// Diagnostics go to stderr, always — the whole file's rule — so the question does too; stdout
/// carries bytes.
fn ask_before_the_operation(
    io: &mut dyn World,

    job: &Job,
    sources: &[Source],
    policy: &mut Policy,
    budget: &Budget,
) -> Result<(), Failure> {
    let Some(operation) = job.operation() else {
        return Ok(());
    };
    if policy.level(operation) != Level::Ask || !io.is_terminal() {
        return Ok(());
    }
    let mut asked = false;
    for at in job.sources() {
        let Some(source) = sources.get(at) else {
            continue;
        };
        let document = source.document(budget.limits)?;
        let consulted = pdf_transform::consult(Level::Ask, &document, operation);
        let Some(question) = consulted.question() else {
            continue;
        };
        err!(io, "{question} [y/N] ");
        let answer = io
            .answer()
            .map_err(|error| Failure::Answer(error.to_string()))?;
        if !matches!(answer.trim(), "y" | "Y" | "yes" | "Yes") {
            return Err(Failure::Refused(Refusal::Declined {
                operation: consulted.operation(),
                reasons: consulted.reasons().to_owned(),
            }));
        }
        asked = true;
    }
    // Only where somebody actually said yes. A run in which nothing was restricted stays at
    // `Ask`, so that a document reached later — a merge's second input — is still asked about.
    if asked {
        *policy = policy.with(operation, Level::Off);
    }
    Ok(())
}

/// The arguments, read once.
struct Arguments {
    /// The verb.
    verb: String,
    /// The positional arguments after it: the input file.
    positional: Vec<String>,
    /// Every `--flag` and `--flag value` / `--flag=value`, in order.
    flags: Vec<(String, Option<String>)>,
}

/// The flags that take a value; every other flag is a switch.
const VALUED: &[&str] = &[
    "-o",
    "--output",
    "--pages",
    "--dpi",
    "--scale-to",
    "--format",
    "--min-pixels",
    "--save",
    "--password-fd",
    "--password-list",
    "--encrypt-owner-fd",
    "--encrypt-user-fd",
    "--password-file",
    "--encrypt-owner-file",
    "--encrypt-user-file",
    "--forbid",
    "--for",
    "--for-me",
    "--restrictions",
    "--report",
    "--max-pixels",
    "--info",
    "--page-box",
    "--attach",
    "--name",
    "--description",
    "--date",
    "--to-page",
    "--rect",
    "--icon",
    "--lang",
    "--remove",
    "--every",
    "--delete",
    "--rotate",
    "--move",
    "--insert",
    "--object-streams",
    "--recompress",
    "--compression-level",
    "--images",
    "--at-most",
    "--paths",
    "--quality",
    "--to",
    "--or-else-to",
    "--authorise",
    "--output-intent-profile",
    "--config",
    "--profile",
    "--font",
    "--cjk-pack",
    "--lgc-pack",
    "--image-samples",
];

/// The flags whose value is optional and, when given, is written inline with `=`.
///
/// `--at-bookmarks[=depth]` is RFC 0002 section 6.1's and `--draw-heavy[=dots]` is ADR 11056's.
/// Neither can be in [`VALUED`]: a flag that consumed the next argument could not tell
/// `--at-bookmarks in.pdf` from a depth.
const OPTIONAL: &[&str] = &["--at-bookmarks", "--draw-heavy"];

/// Every flag this program knows, so an unknown one is a usage error rather than ignored.
const KNOWN: &[&str] = &[
    "-o",
    "--output",
    "--pages",
    "--dpi",
    "--scale-to",
    "--format",
    "--min-pixels",
    "--list",
    "--what",
    "--shares-only",
    "--check",
    "--anyway",
    "--without-notes",
    "--notes-into-pages",
    "--without-who-and-when",
    "--without-hidden-layers",
    "--smaller-pictures",
    "--draw-heavy",
    "--native",
    "--no-mask",
    "--page-box",
    "--no-annotations",
    "--save-all",
    "--save",
    "--attach",
    "--name",
    "--description",
    "--date",
    "--to-page",
    "--rect",
    "--icon",
    "--lang",
    "--remove",
    "--every",
    "--at-bookmarks",
    "--collate",
    "--info",
    "--no-substitute",
    "--show-changes",
    "--font",
    "--cjk-pack",
    "--lgc-pack",
    "--image-samples",
    "--partial-output",
    "--black-out",
    "--delete",
    "--rotate",
    "--move",
    "--insert",
    "--no-prune",
    "--object-streams",
    "--recompress",
    "--compression-level",
    "--linearize",
    "--images",
    "--at-most",
    "--paths",
    "--quality",
    "--to",
    "--or-else-to",
    "--authorise",
    "--output-intent-profile",
    "--config",
    "--profile",
    "--remedy-sites",
    "--claim-conformance",
    "--depart-from-the-standard",
    "--resolve-external-data",
    "--password-fd",
    "--password-list",
    "--encrypt-owner-fd",
    "--encrypt-user-fd",
    "--password-file",
    "--encrypt-owner-file",
    "--encrypt-user-file",
    "--none",
    "--owner",
    "--forbid",
    "--for",
    "--for-me",
    "--restrictions",
    "--report",
    "--max-pixels",
    "--strict",
    "--quiet-warnings",
    "--help",
    "-h",
    "--in-process",
    "--replace-input",
];

/// The valued flags that may be given more than once and mean every value, in the order written.
///
/// `--info` states one of §14.3.3's Table 349 keys each, `--font` one family each, `--authorise`
/// one remedy each, `--for` one person each with the `--forbid` that follows it, and `pages`'s four
/// edits compose in the order they were written. Every other
/// valued flag takes one value, and a second is refused by name rather than read as the last one
/// (2397-C17, ADR 4133): `--to 2b --to 4` names two targets, and choosing either is a guess at
/// the person.
const REPEATABLE: &[&str] = &[
    "--info",
    "--font",
    "--authorise",
    "--delete",
    "--rotate",
    "--move",
    "--insert",
    "--for",
    "--forbid",
];

/// The one name a flag is counted under where it has two spellings.
fn spelling(flag: &str) -> &str {
    match flag {
        "-o" => "--output",
        "-h" => "--help",
        other => other,
    }
}

/// The options every verb reads, or that the code checks against the verb itself with a sentence
/// of its own: the output and the report, the input's password, the reader's restriction level and
/// the budget, the route, and three that their own check refuses outside their verbs — the
/// encryption descriptors (`protection`) and `--or-else-to` (`or_else_target`).
const EVERY_VERB: &[&str] = &[
    "-o",
    "--output",
    "--report",
    "--strict",
    "--quiet-warnings",
    "--password-fd",
    "--restrictions",
    "--max-pixels",
    "--in-process",
    "--replace-input",
    "--help",
    "-h",
    "--remedy-sites",
    "--encrypt-owner-fd",
    "--encrypt-user-fd",
    "--password-file",
    "--encrypt-owner-file",
    "--encrypt-user-file",
    "--or-else-to",
];

/// The options `verb`'s plan reads, besides [`EVERY_VERB`]; `None` for a word that is no verb,
/// which `plan` refuses in its own words.
///
/// **Checked once, before anything is read** (2397-C05): `KNOWN` is one list for every verb, so
/// without this a flag of another verb — `optimize --pages 2`, `split --info Title=x` — would be
/// accepted and read by nobody, and the run would exit 0 having done something other than what was
/// typed. `merge`'s `--pages` is left to `merge_plan`, whose sentence says what to write instead.
fn options_of(verb: &str) -> Option<&'static [&'static str]> {
    Some(match verb {
        "render" => &[
            "--pages",
            "--dpi",
            "--scale-to",
            "--format",
            "--quality",
            "--page-box",
            "--no-annotations",
        ],
        "images" => &[
            "--pages",
            "--list",
            "--min-pixels",
            "--native",
            "--no-mask",
            "--format",
            "--quality",
        ],
        "split" => &["--pages", "--every", "--at-bookmarks"],
        "merge" => &["--pages", "--collate", "--info"],
        "pages" => &["--delete", "--rotate", "--move", "--insert"],
        "optimize" => &[
            "--no-prune",
            "--object-streams",
            "--recompress",
            "--compression-level",
            "--linearize",
            "--images",
            "--at-most",
            "--paths",
            "--draw-heavy",
            "--what",
            "--shares-only",
        ],
        "redact" => &["--black-out", "--image-samples", "--partial-output"],
        "repair" => &["--check", "--anyway"],
        "protect" => &["--none", "--owner", "--forbid", "--for", "--for-me"],
        "clean" => &[
            "--without-notes",
            "--notes-into-pages",
            "--without-who-and-when",
            "--without-hidden-layers",
            "--smaller-pictures",
        ],
        "archive" => &[
            "--to",
            "--authorise",
            "--output-intent-profile",
            "--config",
            "--profile",
            "--claim-conformance",
            "--depart-from-the-standard",
            "--resolve-external-data",
            "--font",
            "--cjk-pack",
            "--lgc-pack",
            "--no-substitute",
            "--password-list",
            "--show-changes",
        ],
        "attachments" => &[
            "--list",
            "--save-all",
            "--save",
            "--attach",
            "--name",
            "--description",
            "--date",
            "--to-page",
            "--rect",
            "--icon",
            "--lang",
            "--remove",
        ],
        _ => return None,
    })
}

impl Arguments {
    /// Refuses a flag the verb does not read ([`options_of`]).
    fn refuse_another_verbs_options(&self) -> Result<(), Failure> {
        let Some(own) = options_of(&self.verb) else {
            return Ok(());
        };
        match self
            .flags
            .iter()
            .find(|(flag, _)| !EVERY_VERB.contains(&flag.as_str()) && !own.contains(&flag.as_str()))
        {
            Some((flag, _)) => Err(Failure::Usage(format!(
                "{flag} is not an option of {}, which reads only the options listed under it",
                self.verb
            ))),
            None => Ok(()),
        }
    }

    /// Reads argv.
    ///
    /// Three edges of the grammar are decided here (2397-C13, ADRs 4132 and 4133). `--` ends the
    /// options, so a file whose name begins with `-` is named as it is. `-` alone is refused by
    /// name: it is the usual spelling of standard input, and this program reads a document only
    /// from a file it can seek in (ADR 0809's window), so taking it as a file named `-` would
    /// answer a request nobody made. And a valued flag whose next argument is itself one of this
    /// program's flags is refused rather than given it as a value — `-o --report=json` is a report
    /// forgotten, not a file named `--report=json` — while the inline spelling `-o=--report=json`
    /// still says that the value is meant.
    fn parse(given: Vec<String>) -> Result<Self, Failure> {
        let mut arguments = given.into_iter();
        let verb = arguments.next().unwrap_or_default();
        let mut positional = Vec::new();
        let mut flags: Vec<(String, Option<String>)> = Vec::new();
        let mut options_ended = false;
        while let Some(argument) = arguments.next() {
            if options_ended || !argument.starts_with('-') {
                positional.push(argument);
                continue;
            }
            if argument == "--" {
                options_ended = true;
                continue;
            }
            if argument == "-" {
                return Err(Failure::Usage(
                    "\"-\" as an input names standard input, and this program reads a document \
                     only from a file, which it can seek in; name the file (after --, if its name \
                     is \"-\")"
                        .to_owned(),
                ));
            }
            let (name, inline) = match argument.split_once('=') {
                Some((name, value)) => (name.to_owned(), Some(value.to_owned())),
                None => (argument.clone(), None),
            };
            if !KNOWN.contains(&name.as_str()) {
                return Err(Failure::Usage(format!("unknown option {name:?}")));
            }
            let value = if VALUED.contains(&name.as_str()) {
                if let Some(value) = inline {
                    Some(value)
                } else {
                    let value = arguments
                        .next()
                        .ok_or_else(|| Failure::Usage(format!("{name} takes a value")))?;
                    let named = value
                        .split_once('=')
                        .map_or(value.as_str(), |(flag, _)| flag);
                    if value.starts_with('-') && KNOWN.contains(&named) {
                        return Err(Failure::Usage(format!(
                            "{name} takes a value, and the argument after it, {value:?}, is \
                             this program's {named}; write {name}={value} if that is the \
                             value meant"
                        )));
                    }
                    Some(value)
                }
            } else if OPTIONAL.contains(&name.as_str()) {
                inline
            } else if inline.is_some() {
                return Err(Failure::Usage(format!("{name} takes no value")));
            } else {
                None
            };
            if value.is_some()
                && !REPEATABLE.contains(&name.as_str())
                && let Some((first, earlier)) = flags
                    .iter()
                    .find(|(flag, _)| spelling(flag) == spelling(&name))
            {
                return Err(Failure::Usage(format!(
                    "{name} is given more than once — {first} {earlier:?}, then {name} {value:?} — \
                     and it takes one value; give it once",
                    earlier = earlier.as_deref().unwrap_or_default(),
                    value = value.as_deref().unwrap_or_default(),
                )));
            }
            flags.push((name, value));
        }
        Ok(Self {
            verb,
            positional,
            flags,
        })
    }

    /// Whether a switch was given.
    fn switch(&self, name: &str) -> bool {
        self.flags.iter().any(|(flag, _)| flag == name)
    }

    /// The value a flag was given, under either of its spellings — its one value, since
    /// [`Self::parse`] refuses a second for every flag outside [`REPEATABLE`].
    fn value(&self, names: &[&str]) -> Option<&str> {
        self.flags
            .iter()
            .rev()
            .find(|(flag, _)| names.contains(&flag.as_str()))
            .and_then(|(_, value)| value.as_deref())
    }

    /// Every value a repeatable flag was given, in the order they were written.
    ///
    /// The flags of [`REPEATABLE`] are the ones a caller may state more than once and mean all of
    /// them: §14.3.3's Table 349 has nine keys and a merge may state any of them, so reading
    /// `--info` by [`Self::value`] would silently drop eight of nine.
    fn every(&self, name: &str) -> Vec<&str> {
        self.flags
            .iter()
            .filter(|(flag, _)| flag == name)
            .filter_map(|(_, value)| value.as_deref())
            .collect()
    }

    /// One positional argument as a path and, for `merge`, the page selection it carries.
    ///
    /// `merge` takes its ranges per input — `a.pdf:1-5` — because one `--pages` cannot say
    /// different things about different files, and RFC 0002 section 4.3 gives the colon form to
    /// `merge` alone: "`merge` interleaves per-input ranges with a colon". So only there is a
    /// positional split, at its **last** colon and only where what follows parses as section 4.2's
    /// range grammar; every other verb opens the file of the whole name, which is what a person who
    /// named `scan:5` meant (2397-C11, ADR 4132). The RFC's long form for a merge input whose name
    /// ends in a colon and a range, `--input a.pdf --range 1-5`, is not built (`doc/todo/57`).
    fn input(&self, spec: &str) -> (PathBuf, Option<Selection>) {
        if self.verb == "merge"
            && let Some((path, range)) = spec.rsplit_once(':')
            && let Ok(selection) = range.parse::<Selection>()
            && !path.is_empty()
        {
            return (PathBuf::from(path), Some(selection));
        }
        (PathBuf::from(spec), None)
    }

    /// A parsed value, with the flag named in the error.
    fn parsed<T: std::str::FromStr>(&self, names: &[&str]) -> Result<Option<T>, Failure>
    where
        T::Err: std::fmt::Display,
    {
        self.value(names)
            .map(|text| {
                text.parse()
                    .map_err(|error| Failure::Usage(format!("{} {text:?}: {error}", names[0])))
            })
            .transpose()
    }
}

fn main() -> std::process::ExitCode {
    // `args_os`, because `args` panics on an argument that is not Unicode (2397-C04). This
    // program's grammar, its output names and the confined worker's protocol are text, so such an
    // argument is a usage error that names it, read lossily, rather than a name read wrongly.
    let mut given = Vec::new();
    for argument in std::env::args_os().skip(1) {
        match argument.into_string() {
            Ok(argument) => given.push(argument),
            Err(argument) => {
                let mut here = here::Here::default();
                err!(here, "{USAGE}");
                errln!(
                    here,
                    "error: {:?} is not Unicode text, which every argument of this program is; \
                     rename the file, or name it by a link whose name is",
                    argument.to_string_lossy()
                );
                return std::process::ExitCode::from(Exit::Usage.code());
            }
        }
    }
    exit_six_on_a_panic();
    std::process::ExitCode::from(route::route(given))
}

/// Makes a panic, on any thread, status 6 with no staged file left behind.
///
/// A panic is this program failing, never the document's word, so it is status 6 rather than the
/// runtime's 101, which no row of RFC 0002 section 4.4 names (A1412, ADR 4048). **The hook is
/// where that is done, because it is the one place that runs under both panic strategies**: the
/// installed build is `[profile.release]`'s `panic = "abort"`, under which `catch_unwind` catches
/// nothing and no destructor runs, so neither a caught panic's status nor `FileSinks`' drop would
/// ever happen there (2472-T03, ADR 4378). The hook runs before the strategy is applied, so it
/// removes the pass's hidden files itself and exits, and a build that would unwind never begins
/// to. What it leaves is what a killed run leaves (ADR 4131): a panic inside a commit can leave a
/// `.kept` file beside a name.
fn exit_six_on_a_panic() {
    let said = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        said(panic);
        files::exit_after_a_panic(Exit::CouldNotRun.code());
    }));
}

/// The whole program over `world`, from its arguments to its exit status — what this binary runs
/// in-process and what `quorra-transform-worker` runs confined (ADR 2140).
pub(crate) fn program(io: &mut dyn World, given: Vec<String>) -> u8 {
    // Whether the failure path owes a JSON report too (2397-C07): the arguments parsed, asked for
    // one, and left stdout free for it.
    let parsed = Arguments::parse(given.clone()).ok();
    let json = parsed.as_ref().is_some_and(|arguments| {
        arguments.value(&["--report"]) == Some("json")
            && arguments.value(&["-o", "--output"]) != Some("-")
    });
    match run(io, given) {
        Ok(exit) => exit.code(),
        Err(failure) => {
            let said = said(&failure, parsed.as_ref());
            if json {
                let unopened = match &failure {
                    Failure::Refused(refusal) => refusal.unopened(),
                    _ => None,
                };
                let report = Report::failure_to_json(failure.exit(), &said, unopened);
                out!(io, "{}", report.render());
            }
            if parsed
                .as_ref()
                .is_some_and(|arguments| arguments.value(&["--report"]) == Some("facts"))
                && let Failure::Refused(refusal) = &failure
                && let Some(fact) = Fact::of_a_refusal(refusal)
            {
                outln!(io, "{}", fact.line());
            }
            // Usage above the message wherever the status is 1 — the seam's own usage refusals
            // (a pattern that cannot name the outputs) included.
            if failure.exit() == Exit::Usage && !matches!(failure, Failure::Configuration(_)) {
                err!(io, "{USAGE}");
            }
            errln!(io, "error: {said}");
            failure.exit().code()
        }
    }
}

/// The failure's sentence, led by the file it is about where the seam refused one input (2397-C16,
/// ADR 4134): the seam counts its sources and this program knows them by the names the person
/// wrote, so `merge a.pdf b.pdf` refusing its second says `b.pdf: input 2: …`.
fn said(failure: &Failure, arguments: Option<&Arguments>) -> String {
    let file = match failure {
        Failure::Refused(refusal) => refusal.source().and_then(|at| {
            let arguments = arguments?;
            let spec = arguments.positional.get(at)?;
            Some(arguments.input(spec).0)
        }),
        _ => None,
    };
    let plainly = match failure {
        Failure::Refused(refusal) if arguments.is_some_and(|given| given.verb == "repair") => {
            pdf_transform::repair::why_not(refusal)
        }
        _ => None,
    };
    let failure = match plainly {
        Some(plainly) => format!("{plainly} ({failure})"),
        None => failure.to_string(),
    };
    match file {
        Some(file) => format!("{}: {failure}", file.display()),
        None => failure,
    }
}

/// How the report is written on standard output.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Told {
    InWords,
    Json,
    /// For this program's own windows, one thing a line (ADR 11585).
    Facts,
}

/// What `--report` asks for, which cannot share standard output with the file itself.
fn told_as(arguments: &Arguments, to_stdout: bool) -> Result<Told, Failure> {
    let Some(stated) = arguments.value(&["--report"]) else {
        return Ok(Told::InWords);
    };
    let told = match stated {
        "json" => Told::Json,
        "facts" if matches!(arguments.verb.as_str(), "optimize" | "archive") => Told::Facts,
        other => {
            return Err(Failure::Usage(format!(
                "--report takes json, and for optimize and archive facts, not {other:?}"
            )));
        }
    };
    if to_stdout {
        return Err(Failure::Usage(format!(
            "--report={stated} and -o - both want stdout"
        )));
    }
    Ok(told)
}

/// Refuses what cannot be asked for together with the file itself on standard output.
fn refuse_what_it_cannot_share(arguments: &Arguments) -> Result<(), Failure> {
    // A partial redaction is told apart by its NOT-FULLY-REDACTED name (ADR 3961), which standard
    // output does not carry, so the two are not asked for together (2387-Y17).
    if arguments.switch("--partial-output") {
        return Err(Failure::Usage(
            "--partial-output and -o -: a partial redaction is named NOT-FULLY-REDACTED, and \
             standard output carries no name"
                .to_owned(),
        ));
    }
    if arguments.switch("--show-changes") {
        return Err(Failure::Usage(
            "--show-changes and -o -: the archive is held against the document once it is written, \
             and standard output keeps no file to read"
                .to_owned(),
        ));
    }
    // A listing is written on stdout and has no bytes to send, so the two cannot share it
    // (2397-C06).
    if arguments.switch("--list") {
        return Err(Failure::Usage(
            "--list and -o -: a listing is printed on standard output, and has no bytes to send"
                .to_owned(),
        ));
    }
    Ok(())
}

/// Reads the arguments, builds the plan, applies it, prints the report.
fn run(io: &mut dyn World, given: Vec<String>) -> Result<Exit, Failure> {
    let arguments = Arguments::parse(given)?;
    if arguments.switch("--help")
        || arguments.switch("-h")
        || matches!(arguments.verb.as_str(), "help" | "--help" | "-h")
    {
        out!(io, "{USAGE}");
        return Ok(Exit::Success);
    }
    if arguments.switch("--remedy-sites") {
        print_remedy_sites(io, &arguments)?;
        return Ok(Exit::Success);
    }
    let output = arguments.value(&["-o", "--output"]);
    let to_stdout = output == Some("-");
    let told = told_as(&arguments, to_stdout)?;
    arguments.refuse_another_verbs_options()?;
    if to_stdout {
        refuse_what_it_cannot_share(&arguments)?;
    }
    let mut job = job(io, &arguments, output)?;
    let or_else = or_else_target(io, &arguments, &job)?;
    let sources = open_inputs(io, &arguments, &job)?;

    let mut policy = policy(&arguments)?;
    let mut budget = Budget::default();
    if let Some(max_pixels) = arguments.parsed::<u64>(&["--max-pixels"])? {
        budget.max_pixels = max_pixels;
    }
    ask_before_the_operation(io, &job, &sources, &mut policy, &budget)?;

    let protect = protection(io, &arguments, &job)?;
    let borrowed: Vec<&Source> = sources.iter().collect();
    let attempt = Attempt {
        arguments: &arguments,
        sources: &borrowed,
        policy: &policy,
        budget: &budget,
        protect: protect.as_ref(),
        to_stdout,
    };

    let mut done = convert(io, &attempt, &mut job)?;
    if let Some(second) = or_else
        && done.report.outputs.is_empty()
        && done.conversion.is_some()
    {
        done = fall_back(io, &attempt, &job, done, second)?;
    }

    name_the_profile(io, &arguments, done.conversion.as_mut())?;
    let report = &done.report;
    for line in warning_lines(report) {
        errln!(io, "warning: {line}");
    }
    for declined in &report.refused {
        errln!(io, "refused: {}: {}", declined.subject, declined.detail);
    }
    print_heavy_pages(io, &arguments, report)?;
    print_pictures(io, &arguments, report)?;
    print_the_clean_copy(io, report);
    say_the_account(io, report);
    print_who_can_open_it(io, report);
    // A removed PDF/UA identification is a loss the output embodies, said where a warning is.
    for settled in &report.accessibility {
        if let Some(loss) = settled.settlement.loss() {
            errln!(io, "accessibility: {}: {loss}", settled.output);
        }
    }
    // The conversion's report is an output rather than a listing (`doc/adr/0927`), and it goes to
    // stderr with the other diagnostics whatever `-o` and `--report` say: stdout carries bytes or
    // the JSON report, so this is the report's one place for a person — and under `--report=json`
    // a host that hands on both, the C library's session, reads its lines here (ADR 4553).
    if let Some(conversion) = &done.conversion {
        err!(io, "{}", conversion.render());
    }
    if arguments.switch("--show-changes") {
        hand_on_to_compare(io, &done, &sources, &budget);
    }
    match told {
        Told::Json => out!(io, "{}", done.to_json().render()),
        Told::Facts => {
            for fact in Fact::of(report) {
                outln!(io, "{}", fact.line());
            }
            if let Some(conversion) = &done.conversion {
                // The conversion has read the document; where it is not to be opened again the facts
                // are told without their pages.
                let source = sources
                    .first()
                    .and_then(|source| source.document(budget.limits).ok());
                let wrote = !report.outputs.is_empty();
                for fact in archived::Fact::of(conversion, wrote, source.as_ref()) {
                    outln!(io, "{}", fact.line());
                }
            }
        }
        Told::InWords if to_stdout => say_the_repair(io, report),
        Told::InWords => print_listing(io, report),
    }
    Ok(report.exit(
        arguments.switch("--strict"),
        arguments.switch("--quiet-warnings"),
    ))
}

/// Hands on what the comparison of `archive --show-changes` has to know, where a file was written.
fn hand_on_to_compare(io: &mut dyn World, done: &Done, sources: &[Source], budget: &Budget) {
    let (Some(conversion), false) = (&done.conversion, done.report.outputs.is_empty()) else {
        return;
    };
    let source = sources.first();
    // Where it is not to be opened again the losses are told without their pages.
    let document = source.and_then(|source| source.document(budget.limits).ok());
    let lost: Vec<String> = archived::Fact::of(conversion, true, document.as_ref())
        .iter()
        .map(archived::Fact::line)
        .collect();
    let password = source.and_then(Source::password).map_or("", Secret::reveal);
    io.to_compare(password, &lost);
}

/// What became of the marks of `redact --black-out`, a line each, which a window reads back.
fn say_the_account(io: &mut dyn World, report: &Report) {
    for line in report
        .redaction
        .iter()
        .flat_map(pdf_transform::redact::Account::lines)
    {
        errln!(io, "{line}");
    }
}

/// The report's warnings as a person reads them: a line each, and one line for what is true of many
/// pieces of a split.
///
/// A split into single pages says the same few things of every page of the document, with other
/// figures in them (ADR 11059): 7903 lines for ISO 32000-2, in which nobody finds the one that
/// matters. So the first is said, with how many more pieces it is true of, and the JSON report has
/// each.
fn warning_lines(report: &Report) -> Vec<String> {
    let line = |warning: &pdf_transform::Warning| match warning.page {
        Some(page) => format!("page {page}: {}", warning.detail),
        None => warning.detail.clone(),
    };
    let pieces: Vec<&str> = report
        .outputs
        .iter()
        .filter(|output| matches!(output.origin, pdf_transform::Origin::Piece { .. }))
        .map(|output| output.name.as_str())
        .collect();
    if pieces.len() < 2 {
        return report.warnings.iter().map(line).collect();
    }
    let names: std::collections::BTreeSet<&str> = pieces.into_iter().collect();
    // What was said, less the piece's name and the figures: two pieces' lines of one kind.
    let kind = |said: &str| -> String {
        let of_a_piece = said
            .split_once(": ")
            .filter(|(name, _)| names.contains(name))
            .map_or(said, |(_, rest)| rest);
        of_a_piece
            .chars()
            .filter(|character| !character.is_ascii_digit())
            .collect()
    };
    let mut lines: Vec<(String, usize)> = Vec::new();
    let mut known: BTreeMap<String, usize> = BTreeMap::new();
    for warning in &report.warnings {
        let said = line(warning);
        let at = *known.entry(kind(&said)).or_insert(lines.len());
        match lines.get_mut(at) {
            Some((_, times)) => *times = times.saturating_add(1),
            None => lines.push((said, 1)),
        }
    }
    lines
        .into_iter()
        .map(|(said, times)| match times {
            1 => said,
            _ => format!(
                "{said} [and {} more like it, with other figures; --report=json has each]",
                times.saturating_sub(1)
            ),
        })
        .collect()
}

/// What one conversion needs besides its plan: the command line, the opened inputs and the limits
/// every attempt of one run shares.
struct Attempt<'a> {
    /// The command line.
    arguments: &'a Arguments,
    /// The inputs, opened once for every attempt.
    sources: &'a [&'a Source],
    /// What the document's own restrictions are held to.
    policy: &'a Policy,
    /// The resource bounds.
    budget: &'a Budget,
    /// The output protection, where the person asked for one.
    protect: Option<&'a Protect>,
    /// Whether the one output goes to standard output.
    to_stdout: bool,
}

/// What the command line asks for: a plan the seam carries out, or a conversion to ISO 19005,
/// which the converter carries out through its own entry and reports through its own type
/// (ADR 5725).
enum Job {
    /// Every verb but `archive`.
    Seam(Plan),
    /// `archive`, whose plan is several times the other's size.
    Archive(Box<ArchivePlan>),
}

impl Job {
    /// Which of Table 22's operations the job performs, if any.
    fn operation(&self) -> Option<Operation> {
        match self {
            Self::Seam(plan) => plan.operation(),
            Self::Archive(_) => Some(ArchivePlan::OPERATION),
        }
    }

    /// Every source the job reads, ascending and without repeats.
    fn sources(&self) -> Vec<usize> {
        match self {
            Self::Seam(plan) => plan.sources(),
            Self::Archive(plan) => vec![plan.source],
        }
    }
}

/// One pass's answer: the seam's report, and the conversion's own where the job was one.
struct Done {
    /// What every verb reports.
    report: Report,
    /// What the conversion decided, where the job was `archive`.
    conversion: Option<Conversion>,
}

impl Done {
    /// RFC 0002 section 4.5's JSON, its `archive` field the conversion's or `null`.
    fn to_json(&self) -> pdf_transform::json::Value {
        match &self.conversion {
            Some(conversion) => self.report.to_json_beside(conversion.to_json()),
            None => self.report.to_json(),
        }
    }
}

/// Carries `job` out until nothing it asked for is outstanding, and answers the last pass.
fn convert(io: &mut dyn World, attempt: &Attempt<'_>, job: &mut Job) -> Result<Done, Failure> {
    let mut passes = 0_usize;
    loop {
        let sinks = io.sinks(attempt.to_stdout);
        let done = match &*job {
            Job::Seam(plan) => Done {
                report: apply_protected(
                    plan,
                    attempt.sources,
                    &*sinks,
                    attempt.policy,
                    attempt.budget,
                    attempt.protect,
                )?,
                conversion: None,
            },
            // No protection reaches here: [`protection`] refused it for `archive` as a usage
            // error before any pass.
            Job::Archive(plan) => {
                let Converted { report, conversion } = pdf_archive_convert::convert(
                    plan,
                    attempt.sources,
                    &*sinks,
                    attempt.policy,
                    attempt.budget,
                )?;
                Done {
                    report,
                    conversion: Some(conversion),
                }
            }
        };
        // The pass answered, so its outputs are whole: put in place now, and not before — a
        // verb that failed returned above, and its sinks, dropped there, keep nothing it wrote
        // (ADR 3812).
        sinks.commit().map_err(|error| Refusal::Sink {
            name: String::from("the pass's outputs"),
            error,
        })?;
        // One pass's outputs, closed — every file — before anything below asks the world for
        // anything else.
        drop(sinks);
        // **`doc/questions/A54`, in one command.** The owner's doubt about the recommendation was
        // that "a normal user would expect it just to happen", and this loop is what makes that
        // true while `apply` itself starts nothing: a pass that needs an external program returns
        // the invocations as data, this program runs them through the one shared executor, puts
        // the results in the plan and applies again. The caller *is* our own converter program.
        if done.report.requested.is_empty() {
            // **The same two-pass shape, for the one other thing `apply` will not do itself.**
            // A conversion whose source keeps a stream's data outside the file needs those bytes
            // handed to it, and `apply` opens no path (`doc/questions/A54`, RFC 0002 section 9).
            // So a pass names the streams, this program resolves what its own rule permits, and
            // the next pass is a pure function of what came back (`doc/adr/1199`).
            if resolve_the_external_data(io, attempt.arguments, &done, job) {
                passes = passes.saturating_add(1);
                if passes > MOST_TOOL_PASSES {
                    return Ok(done);
                }
                continue;
            }
            return Ok(done);
        }
        passes = passes.saturating_add(1);
        if passes > MOST_TOOL_PASSES {
            return Err(Failure::CouldNotRun(format!(
                "this configuration still asks for a tool after {MOST_TOOL_PASSES} passes, which \
                 means a request is being asked for and never answered. That is a defect rather \
                 than a configuration mistake; the bound is here so it stops rather than runs \
                 forever (CLAUDE.md principle 3)"
            )));
        }
        if !carry_out_the_requests(io, &done.report, job)? {
            return Ok(done);
        }
    }
}

/// The second conversion of `--to <first> --or-else-to <second>`, run because the first wrote no
/// file, and the report the person reads (ADR 2498).
///
/// **The first conversion's refusals are kept, not forgotten.** Where the second target wrote the
/// file, they move into the report's `fallback` record, so the exit status is the second's and the
/// report still says why the first target was not the answer; where the second refused too, both targets'
/// refusals are listed, each led by its target, because a person with two refusals needs to see
/// which target said which. The second conversion reads the same inputs under the same policy and
/// budget, and the configuration is read again for the second target, since a profile's answers can
/// differ by target.
fn fall_back(
    io: &mut dyn World,
    attempt: &Attempt<'_>,
    first_job: &Job,
    mut first: Done,
    second: pdf_archive::Target,
) -> Result<Done, Failure> {
    let Job::Archive(archive) = first_job else {
        return Ok(first);
    };
    let refused_first = std::mem::take(&mut first.report.refused);
    errln!(
        io,
        "note: {} refused ({} reason(s)); --or-else-to asks for {second} where it does",
        archive.target,
        refused_first.len()
    );
    let second_plan = archive_plan(io, attempt.arguments, archive.names.clone(), second, false)?;
    refuse_a_tool_across_targets(&second_plan)?;
    let mut second_job = Job::Archive(Box::new(second_plan));
    let mut second_done = convert(io, attempt, &mut second_job)?;
    let written = !second_done.report.outputs.is_empty();
    if !written {
        let led = |target: pdf_archive::Target, declined: pdf_transform::Declined| {
            pdf_transform::Declined {
                subject: format!("at {target}: {}", declined.subject),
                ..declined
            }
        };
        let mut both: Vec<_> = refused_first
            .iter()
            .cloned()
            .map(|declined| led(archive.target, declined))
            .collect();
        both.extend(
            std::mem::take(&mut second_done.report.refused)
                .into_iter()
                .map(|declined| led(second, declined)),
        );
        second_done.report.refused = both;
    }
    if let Some(conversion) = second_done.conversion.as_mut() {
        conversion.fallback = Some(pdf_archive_convert::Fallback {
            requested: archive.target,
            refused: refused_first,
        });
    }
    Ok(second_done)
}

/// `--restrictions`: how much of what the document asserts over its reader this run obeys, one
/// level per operation, `off` for every operation unless the person says otherwise.
///
/// The list is read by `pdf_model::restriction::read_levels`, the grammar every window reads
/// (ADRs 1144, 6637): `copy:on,assemble:off` holds one operation's level apart from another's, and
/// a bare level is every operation's. A word the list does not take is a usage error naming it.
fn policy(arguments: &Arguments) -> Result<Policy, Failure> {
    let Some(list) = arguments.value(&["--restrictions"]) else {
        return Ok(Policy::default());
    };
    let levels = pdf_model::restriction::read_levels(list)
        .map_err(|refused| Failure::Usage(format!("--restrictions: {refused}")))?;
    Ok(levels
        .into_iter()
        .fold(Policy::default(), |policy, (operation, level)| {
            policy.with(operation, level)
        }))
}

/// The JSON report's `profile` field: which configuration answered, by the name it states for
/// itself, read again from the text the plan was built from (ADR 1954).
///
/// The text was read once already in `archive_plan`, where a failure stopped the run, so `ok()`
/// drops nothing.
fn name_the_profile(
    io: &mut dyn World,
    arguments: &Arguments,
    conversion: Option<&mut Conversion>,
) -> Result<(), Failure> {
    if let Some(conversion) = conversion
        && let Some((_, text)) = configuration_text(io, arguments)?
    {
        conversion.configuration = Contribution::read(&text, conversion.target)
            .ok()
            .and_then(|read| read.name);
    }
    Ok(())
}

/// How many times a plan may come back asking for a tool before this program refuses to try again.
///
/// A request's identifier is a function of the document, so the set a conversion asks for is stable
/// and one extra pass is all a correct implementation ever needs. The bound is a ceiling on a
/// defect, not on a configuration: `CLAUDE.md` principle 3's rule that a loop over untrusted input
/// has an explicit budget, applied to a loop whose input is our own.
const MOST_TOOL_PASSES: usize = 4;

/// Runs every invocation the last pass asked for, and puts the results in the plan.
///
/// **The one loop that starts a process, in the one program that ships this verb today.**
/// `doc/questions/A54` puts the executor in every consumer this project ships — this command-line
/// program, the KIO worker and the FUSE filesystem — and all three reach `pdf_transform::apply`
/// the same way, so this loop is what the other two gain when RFC 0003's round comes:
/// `crates/pdf-vfs`'s commit path is where theirs goes, because `pdf-fuse` and `pdf-vfs-ffi` both
/// hold their converter through it rather than calling `apply` themselves.
///
/// `Ok(false)` where nothing new was learned — every request already had a result — which stops the
/// loop rather than repeating a pass that would ask for the same thing again.
fn carry_out_the_requests(
    io: &mut dyn World,
    report: &Report,
    job: &mut Job,
) -> Result<bool, Failure> {
    let Job::Archive(archive) = job else {
        // No other verb asks for one, and a verb that did would need its own field: a request is
        // returned by the plan that wants it, so there is nothing here to guess at.
        return Ok(false);
    };
    let mut new = false;
    for request in &report.requested {
        if archive.tool_outputs.get(&request.id).is_some() {
            continue;
        }
        errln!(
            io,
            "running the tool {:?} ({}) over {} — doc/rfc/0007 section 4.5: {}",
            request.tool,
            request.program.display(),
            request.subject,
            pdf_archive_convert::UNTRUSTED_INPUT_WARNING
        );
        // An invocation that cannot be attempted — no directory to run it in, or a request the
        // broker will not carry — is the machine's or this program's, never the arguments'.
        let result = io.execute(request).map_err(Failure::CouldNotRun)?;
        archive.tool_outputs.insert(result);
        new = true;
    }
    Ok(new)
}

/// Reads the files a source's streams name, where the operator asked for it.
///
/// **The second thing `apply` will not do for itself, in the same shape as the first.**
/// ISO 19005-2 section 6.1.7.1 and ISO 19005-4 section 6.1.6.1 forbid a stream the keys that put
/// its data outside the file; nothing in the document supplies those bytes, and `apply` opens no
/// path (`doc/questions/A54`, RFC 0002 section 9). So a pass names the streams and this program —
/// the caller — reads what its own rule permits.
///
/// **The rule is `doc/adr/1155`'s, and it is narrow on purpose**: a name a document wrote is
/// resolved as a single path component against the directory the document itself is in, and
/// nowhere else. `../`, an absolute path and a drive-relative one are all refused by the same
/// check, and §7.11.5's URL is refused because it is not a file name at all — fetching one
/// would be a network operation this program does not have and `CLAUDE.md` principle 3 will not
/// acquire. Every refusal is said out loud rather than leaving a user with a conversion that
/// quietly did nothing.
///
/// `false` where nothing new was resolved, which stops the loop rather than repeating a pass that
/// would ask for the same thing again. **No error of its own**: every refusal here is one name a
/// document wrote, said out loud and passed over, because a document that points at a file this
/// machine will not hand over is a document to refuse by requirement rather than a command line to
/// reject.
fn resolve_the_external_data(
    io: &mut dyn World,
    arguments: &Arguments,
    done: &Done,
    job: &mut Job,
) -> bool {
    if !arguments.switch("--resolve-external-data") {
        return false;
    }
    let Job::Archive(archive) = job else {
        // No other verb reads a stream's file specification, and a verb that did would name its
        // own field: what a plan needs is returned by the plan that needs it.
        return false;
    };
    let Some(conversion) = &done.conversion else {
        return false;
    };
    let source = arguments
        .positional
        .first()
        .map(|spec| arguments.input(spec).0);
    let directory = source.as_deref().and_then(Path::parent);
    let mut resolved = false;
    for stream in &conversion.external_data {
        if archive.external_data.contains_key(&stream.at) {
            continue;
        }
        let named = match &stream.data {
            ExternalData::Named {
                shown,
                components,
                absolute,
            } => (shown, components, *absolute),
            ExternalData::AtUrl(url) => {
                errln!(
                    io,
                    "--resolve-external-data: object {} names {url}, which is a URL rather than \
                     a file beside the document; this program performs no network request",
                    stream.at.number
                );
                continue;
            }
            // Nothing to read: the stream states the filter keys and no file, so the conversion
            // answers it out of the file's own bytes.
            ExternalData::NoneNamed | ExternalData::Unreadable => continue,
        };
        let path = match beside_the_document(directory, named.1, named.2) {
            Ok(path) => path,
            Err(refusal) => {
                errln!(
                    io,
                    "--resolve-external-data: object {} names {}: {refusal}",
                    stream.at.number,
                    named.0
                );
                continue;
            }
        };
        match io.read_beside(&path) {
            Ok(bytes) => {
                errln!(
                    io,
                    "--resolve-external-data: object {} takes the {} byte(s) of {}",
                    stream.at.number,
                    bytes.len(),
                    path.display()
                );
                archive.external_data.insert(stream.at, Arc::from(bytes));
                resolved = true;
            }
            Err(error) => errln!(
                io,
                "--resolve-external-data: object {}: cannot read {}: {error}",
                stream.at.number,
                path.display()
            ),
        }
    }
    resolved
}

/// `doc/adr/1155`'s rule: one path component, against the directory the document is in.
///
/// Restated here rather than taken from `viewer_host::policy`, and the reason is a layer rather
/// than a preference: this crate is a batch job over documents no window has open, and it names
/// no part of the viewer's vocabulary. What the two share is the *rule*, which is two sentences
/// and is stated in both places with the ADR that decided it.
///
/// **The components are §7.11.2.1's rather than this platform's**, because the clause makes
/// SOLIDUS "a generic component separator that shall be mapped to the appropriate
/// platform-specific separator": a name the standard reads as three components is three
/// components on a system whose own separator is something else, and splitting it here would ask
/// the wrong question. `pdf_model::file_spec::FileSpec` did the splitting; what is left is to
/// insist there was exactly one, that it is neither the directory itself nor its parent, and that
/// it is a name this system can spell.
fn beside_the_document(
    directory: Option<&Path>,
    components: &[Vec<u8>],
    absolute: bool,
) -> Result<PathBuf, String> {
    let directory = directory.ok_or_else(|| {
        "the document is not in a known directory, so there is nothing to resolve against"
            .to_owned()
    })?;
    if absolute {
        return Err(
            "this is an absolute file specification, and only a plain file name beside \
                    the document is read"
                .to_owned(),
        );
    }
    let [single] = components else {
        return Err(format!(
            "this file specification has {} component(s), and only a plain file name beside the \
             document is read",
            components.len()
        ));
    };
    let single = std::str::from_utf8(single)
        .map_err(|_| "this file name is not text this system can spell".to_owned())?;
    if single.is_empty() || single == "." || single == ".." {
        return Err(format!(
            "{single:?} is not a plain file name beside the document"
        ));
    }
    Ok(directory.join(single))
}

/// The job the verb and its flags describe.
fn job(io: &mut dyn World, arguments: &Arguments, output: Option<&str>) -> Result<Job, Failure> {
    let pages = arguments
        .parsed::<Selection>(&["--pages"])?
        .unwrap_or_else(Selection::all);
    let names = |what: &str| -> Result<Pattern, Failure> {
        output
            .ok_or_else(|| Failure::Usage(format!("{what} needs -o <name>")))?
            .parse()
            .map_err(|error| Failure::Usage(format!("-o: {error}")))
    };
    let plan = match arguments.verb.as_str() {
        "render" => render_plan(arguments, pages, names("render")?),
        "images" => {
            let list_only = arguments.switch("--list");
            Ok(Plan::Images(ImagesPlan {
                source: 0,
                pages,
                min_pixels: arguments.parsed::<u64>(&["--min-pixels"])?.unwrap_or(0),
                list_only,
                native: arguments.switch("--native"),
                no_mask: arguments.switch("--no-mask"),
                format: image_format(arguments)?,
                names: if list_only {
                    "%d".parse()
                        .map_err(|error| Failure::Usage(format!("{error}")))?
                } else {
                    names("images")?
                },
            }))
        }
        "split" => split_plan(arguments, pages, names("split")?),
        "merge" => Ok(Plan::Merge(merge_plan(arguments, names("merge")?)?)),
        "pages" => Ok(Plan::Pages(PagesPlan {
            source: 0,
            edits: page_edits(arguments)?,
            names: names("pages")?,
        })),
        "optimize" => optimize_job(arguments, output, || names("optimize")),
        "redact" => redact_plan(arguments, names("redact")?).map(|redaction| {
            if arguments.switch("--black-out") {
                Plan::BlackOut(BlackOutPlan { redaction })
            } else {
                Plan::Redact(redaction)
            }
        }),
        "repair" => repair_plan(arguments, output, || names("repair")).map(Plan::Repair),
        "protect" => Ok(Plan::Protect(ProtectPlan {
            source: 0,
            names: names("protect")?,
            lock: lock(io, arguments)?,
        })),
        "clean" => Ok(Plan::Clean(CleanPlan {
            source: 0,
            names: names("clean")?,
            without: Without {
                notes: arguments.switch("--without-notes"),
                notes_and_fields: arguments.switch("--notes-into-pages"),
                who_and_when: arguments.switch("--without-who-and-when"),
                hidden_layers: arguments.switch("--without-hidden-layers"),
                picture_dots: arguments.switch("--smaller-pictures"),
            },
        })),
        "archive" => {
            let target = archive_target(arguments)?;
            return archive_plan(io, arguments, names("archive")?, target, true)
                .map(|plan| Job::Archive(Box::new(plan)));
        }
        "attachments" => Ok(Plan::Attachments(AttachmentsPlan {
            source: 0,
            action: attachments_action(io, arguments, output)?,
        })),
        "" => Err(Failure::Usage("no verb given".to_owned())),
        other => Err(Failure::Usage(format!("no such verb: {other:?}"))),
    };
    plan.map(Job::Seam)
}

/// `protect`: what opens the copy — nothing, certain people's keys, or a password.
fn lock(io: &mut dyn World, arguments: &Arguments) -> Result<Lock, Failure> {
    let people = !arguments.every("--for").is_empty() || arguments.value(&["--for-me"]).is_some();
    let password = [
        "--owner",
        "--encrypt-owner-fd",
        "--encrypt-owner-file",
        "--encrypt-user-fd",
        "--encrypt-user-file",
    ]
    .into_iter()
    .find(|flag| arguments.switch(flag));
    match (people, arguments.switch("--none"), password) {
        (true, true, _) => Err(Failure::Usage(
            "--none writes a copy that opens for anybody, and --for one that opens for certain \
             people: give one of the two"
                .to_owned(),
        )),
        (true, false, Some(flag)) => Err(Failure::Usage(format!(
            "a copy for certain people has no password, so --for does not go with {flag}"
        ))),
        (true, false, None) => people_chosen(io, arguments).map(Lock::For),
        (false, true, _) => Ok(Lock::Removed),
        (false, false, _) => Ok(Lock::New),
    }
}

/// The people of `--for` and `--for-me`, in the order they were written, each with what the
/// `--forbid` after them keeps back.
fn people_chosen(io: &mut dyn World, arguments: &Arguments) -> Result<People, Failure> {
    let mut chosen: Vec<Allowed> = Vec::new();
    // Whether the person last named may still be followed by a `--forbid`.
    let mut open = false;
    for (flag, value) in &arguments.flags {
        let value = value.as_deref().unwrap_or_default();
        match flag.as_str() {
            "--for" | "--for-me" => {
                let path = PathBuf::from(value);
                let file = io
                    .read(&path, Reading::Bytes)
                    .map_err(|error| Failure::Unreadable(path.clone(), error))?;
                let person = Person::read(&file)
                    .map_err(|why| Refusal::Assembly(format!("{flag} {value}: {why}")))?;
                chosen.push(Allowed {
                    person,
                    withheld: Vec::new(),
                });
                open = flag == "--for";
            }
            "--forbid" => {
                let person = chosen.last_mut().filter(|_| open).ok_or_else(|| {
                    Failure::Usage(
                        "--forbid stands once after the --for of the person it is about; whoever \
                         makes the copy, --for-me, may do everything"
                            .to_owned(),
                    )
                })?;
                person.withheld = withheld(value)?;
                open = false;
            }
            _ => {}
        }
    }
    Ok(People {
        chosen,
        mine: arguments.value(&["--for-me"]).is_some(),
        now: std::time::SystemTime::now(),
    })
}

/// What a `--forbid` keeps back.
fn withheld(list: &str) -> Result<Vec<Withheld>, Failure> {
    Withheld::read(list).map_err(|word| {
        Failure::Usage(format!(
            "--forbid takes {} with commas between them, not {word:?}",
            Withheld::ALL.map(Withheld::word).join(", ")
        ))
    })
}

/// `render`: the size, the format and the box of each picture.
fn render_plan(arguments: &Arguments, pages: Selection, names: Pattern) -> Result<Plan, Failure> {
    let dpi = arguments.parsed::<f32>(&["--dpi"])?;
    let scale_to = arguments.value(&["--scale-to"]);
    let size = match (dpi, scale_to) {
        (Some(_), Some(_)) => {
            return Err(Failure::Usage(
                "--dpi and --scale-to are two answers to one question".to_owned(),
            ));
        }
        (Some(dpi), None) if dpi > 0.0 && dpi.is_finite() => Sizing::Dpi(dpi),
        (Some(dpi), None) => {
            return Err(Failure::Usage(format!(
                "--dpi {dpi}: not a positive number"
            )));
        }
        (None, Some(fit)) => sizing_from(fit)?,
        (None, None) => Sizing::Dpi(150.0),
    };
    let format = image_format(arguments)?;
    let page_box = match arguments.value(&["--page-box"]) {
        None => None,
        Some(word) => Some(parse_boundary(word).ok_or_else(|| {
            Failure::Usage(format!(
                "--page-box takes media, crop, bleed, trim or art, not {word:?}"
            ))
        })?),
    };
    Ok(Plan::Render(RenderPlan {
        source: 0,
        pages,
        size,
        format,
        page_box,
        annotations: !arguments.switch("--no-annotations"),
        names,
        // Stated rather than asked of the machine, because the bytes written must be the
        // plan's: RFC 0002 section 9's first layer makes the same sources under the same
        // plan the same bytes, and a page's pixels follow its strip count (ADR 0219).
        // Sixteen is what every machine of sixteen CPUs or more already drew, and the count
        // `tests/gate.rs` measures its floor at (ADR 1769).
        strips: Some(render_cpu::MAX_STRIPS),
    }))
}

/// `archive`: the target, and the losses the caller has authorised.
///
/// **`--to` has no default, deliberately.** Section 9 of `doc/pdf-a-conversion-limits.md` is
/// the user
/// whose deposit rule names one part and one level, for whom a converter guessing would be
/// producing a file against a target nobody asked for; and section 1.1 is the user with a free
/// choice, for whom the interesting sentence is "this cannot be PDF/A-2 and can be PDF/A-4f".
/// Neither is served by a default.
fn archive_plan(
    io: &mut dyn World,
    arguments: &Arguments,
    names: Pattern,
    target: pdf_archive::Target,
    announce: bool,
) -> Result<ArchivePlan, Failure> {
    let mut authorised = Authorisations::default();
    for (flag, value) in &arguments.flags {
        if flag != "--authorise" {
            continue;
        }
        let word = value.as_deref().unwrap_or_default();
        let loss = Loss::parse(word).ok_or_else(|| {
            Failure::Usage(format!(
                "--authorise {word:?}: the losses this converter can be authorised are {}",
                Loss::ALL
                    .iter()
                    .map(|loss| loss.word())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        })?;
        authorised.authorise(loss);
    }
    let supplied_fonts = supplied_fonts(io, arguments)?;
    let cjk_pack = cjk_pack(io, arguments)?;
    let lgc_pack = lgc_pack(io, arguments)?;
    // `doc/rfc/0007`: the configuration is read by the *caller* and handed in as data, so `apply`
    // stays the pure function RFC 0002 section 5 tests. What it contributes is the losses each of
    // its sites admits, those that belong to no site — folded into the same `Authorisations` the
    // flags build — and the departures it names.
    let flagged = authorised;
    let read = read_config(io, arguments, target, &mut authorised, announce)?;
    Ok(ArchivePlan {
        source: 0,
        names,
        target,
        authorised,
        profile: output_intent_profile(io, arguments)?,
        press: read.press,
        substitute_fonts: !arguments.switch("--no-substitute"),
        supplied_fonts,
        cjk_pack,
        lgc_pack,
        departures: read.departures,
        claim_conformance: read.claim_conformance,
        forms: read.forms,
        derivations: read.derivations,
        supplies: read.supplies,
        preservations: read.preservations,
        annotation_flags: read.annotation_flags,
        // A loss the command line names is accepted wherever the document costs it, which is the
        // person at the call site speaking after the file.
        stopped: read
            .stopped
            .stopping_only_where(|site| !flagged.grants_the_losses_of(site)),
        resolutions: read.resolutions,
        tool_outputs: pdf_transform::tool::ToolOutputs::new(),
        // Empty until a pass says which streams keep their data outside the file; `run` resolves
        // what `--resolve-external-data` allows it to and applies again (`doc/adr/1199`).
        external_data: BTreeMap::new(),
        clock: pdf_archive_convert::Clock::System,
        // Asked of the one input an archive has; an input nobody can open is said where it is opened.
        source_modified: arguments
            .positional
            .first()
            .and_then(|spec| io.modified(&arguments.input(spec).0)),
        // The name is the one the file arrived under, which only this program knows: the converter
        // is given bytes (`doc/adr/10022`).
        envelope: read
            .envelope
            .then(|| arguments.positional.first())
            .flatten()
            .map(|spec| pdf_archive_convert::Envelope {
                file_name: arguments
                    .input(spec)
                    .0
                    .file_name()
                    .map_or_default(|name| name.to_string_lossy().into_owned()),
            }),
    })
}

/// The target `archive --to` names.
fn archive_target(arguments: &Arguments) -> Result<pdf_archive::Target, Failure> {
    let Some(word) = arguments.value(&["--to"]) else {
        return Err(Failure::Usage(
            "archive needs --to <target>: 2b, 2u, 2a, 4, 4f or 4e. There is no default, because \
             which part and level a document has to reach is the one thing this program cannot \
             work out for you"
                .to_owned(),
        ));
    };
    pdf_archive::Target::parse(word).ok_or_else(|| {
        Failure::Usage(format!(
            "--to {word:?}: the targets are 2b, 2u, 2a, 4, 4f and 4e. Parts 1 and 3 are not \
             targets and will not become ones — doc/questions/A17"
        ))
    })
}

/// The second target of `archive --to <first> --or-else-to <second>`, where the request names one,
/// or else the one the configuration's `[profile] or-else-to` names (ADR 9016).
///
/// **One request, two targets, tried in the order given** (ADR 2498): the second is converted to
/// only where the first wrote no file, so a document that can be the part the person prefers is
/// never made the other. It is read before any conversion so a misspelt target is a usage error
/// whatever the first conversion would have done. The flag outranks the profile's key, the call
/// site being where an operator's intent for this one run is stated (`doc/rfc/0007` section
/// 4.7.3), and a profile's key is held to the same rule as the flag: no tool across two targets.
fn or_else_target(
    io: &mut dyn World,
    arguments: &Arguments,
    job: &Job,
) -> Result<Option<pdf_archive::Target>, Failure> {
    let Some(word) = arguments.value(&["--or-else-to"]) else {
        return profile_fallback(io, arguments, job);
    };
    let Job::Archive(archive) = job else {
        return Err(Failure::Usage(
            "--or-else-to belongs to archive: it names the target to try where --to refuses"
                .to_owned(),
        ));
    };
    let first = archive.target;
    refuse_a_tool_across_targets(archive)?;
    let second = pdf_archive::Target::parse(word).ok_or_else(|| {
        Failure::Usage(format!(
            "--or-else-to {word:?}: the targets are 2b, 2u, 2a, 4, 4f and 4e"
        ))
    })?;
    if second == first {
        return Err(Failure::Usage(format!(
            "--or-else-to {word:?} is the target --to names; a second try at the same target \
             would refuse the same way"
        )));
    }
    Ok(Some(second))
}

/// The target the configuration's `[profile] or-else-to` names for an archive job, where it
/// names one other than the job's own (ADR 9016).
///
/// The text was read and held to all six targets when the job was built, so reading it again at
/// the job's target cannot fail on what it says.
fn profile_fallback(
    io: &mut dyn World,
    arguments: &Arguments,
    job: &Job,
) -> Result<Option<pdf_archive::Target>, Failure> {
    let Job::Archive(archive) = job else {
        return Ok(None);
    };
    let Some((label, text)) = configuration_text(io, arguments)? else {
        return Ok(None);
    };
    let second = Configuration::read(&text, archive.target)
        .map_err(|error| Failure::Configuration(format!("{label}: {error}")))?
        .fallback;
    if second.is_some() {
        refuse_a_tool_across_targets(archive)?;
    }
    Ok(second)
}

/// A usage error where the configuration declares a program for `plan`'s target.
///
/// The confined broker fills a tool's `{target}` with one target, the first one the request names,
/// so a program declared under either target of an `--or-else-to` request would be handed the
/// wrong target in the other (ADR 2498).
fn refuse_a_tool_across_targets(plan: &ArchivePlan) -> Result<(), Failure> {
    if plan.derivations.is_empty() && plan.resolutions.is_empty() {
        return Ok(());
    }
    Err(Failure::Usage(
        "--or-else-to does not combine with a configuration that declares a tool: the tool's \
         {target} names one target, and this request has two"
            .to_owned(),
    ))
}

/// What `--config` contributed to the plan, beyond the authorisations it folded in.
struct FromConfig {
    /// The departures it names.
    departures: Vec<pdf_archive_convert::Departure>,
    /// What it answers at the two interactive form sites (`construct`, `dynamic`).
    forms: pdf_archive_convert::FormAnswers,
    /// Whether the output still claims the target (`--claim-conformance`, `A59`).
    claim_conformance: bool,
    /// The `derive` remedies it names, each with the tool it declares.
    derivations: Vec<pdf_archive_convert::Derivation>,
    /// The `supply` remedies it names.
    supplies: Vec<pdf_archive_convert::Supply>,
    /// The `preserve` remedies it names that append pages.
    preservations: Vec<pdf_archive_convert::Preservation>,
    /// Independent answers to bounded annotation flag shapes.
    annotation_flags: Option<pdf_archive_convert::AnnotationFlagAnswers>,
    /// What it answers site by site.
    stopped: pdf_archive_convert::SiteAnswers,
    /// The `preserve` remedies it names that fetch what a stream keeps outside the file.
    resolutions: Vec<pdf_archive_convert::Resolution>,
    /// The operator's CMYK press its `[profile] press` names, read and checked
    /// ([`configured_press`]).
    press: Option<Arc<[u8]>>,
    /// Whether it asks for an envelope around a file nobody can open.
    envelope: bool,
}

/// Reads every `--font <base-font>=<path>`, one program per `/BaseFont` the operator names.
///
/// **The file is read here, in the binary — the caller** — so `apply` opens no path (RFC 0002
/// section 5, `doc/questions/A54`). What reaches the conversion is bytes.
///
/// **Naming the file is the operator's statement about a licence, and that is the whole reason
/// this is a flag rather than a search.** ISO 32000-2 §9.9.1:
///
/// > One of the conditions may be that the font program cannot be embedded, in which case it
/// > should not be incorporated into a PDF file.
///
/// ISO 19005-2 section 6.2.11.4.1 admits only a program that may lawfully be embedded for
/// unlimited universal rendering. Nothing in the document says whether a given program may be,
/// and neither does the program on somebody's disk; the operator does. So the run records whose
/// authority it was, in the report and in the output's own `xmpMM:History`, and this program
/// never goes looking for a face by itself (`doc/adr/1209`, `doc/adr/1200` section 4).
fn supplied_fonts(
    io: &mut dyn World,
    arguments: &Arguments,
) -> Result<BTreeMap<String, Arc<[u8]>>, Failure> {
    let mut out: BTreeMap<String, Arc<[u8]>> = BTreeMap::new();
    for stated in arguments.every("--font") {
        let Some((base_font, path)) = stated.split_once('=') else {
            return Err(Failure::Usage(format!(
                "--font {stated:?}: the form is --font <base-font>=<path>, naming the /BaseFont \
                 the document states and a file holding the program to embed for it"
            )));
        };
        if base_font.is_empty() || path.is_empty() {
            return Err(Failure::Usage(format!(
                "--font {stated:?}: both halves are needed — the /BaseFont on the left of the \
                 equals sign and the font program's path on the right"
            )));
        }
        // One program per /BaseFont: a second is two answers to one question (2397-C17).
        if out.contains_key(base_font) {
            return Err(Failure::Usage(format!(
                "--font names {base_font} more than once, and one /BaseFont is embedded from one \
                 program; give it once"
            )));
        }
        let path = PathBuf::from(path);
        let bytes = io
            .read(&path, Reading::Bytes)
            .map_err(|error| Failure::Unreadable(path.clone(), error))?;
        errln!(
            io,
            "note: --font states that {} may lawfully be embedded for unlimited, universal \
             rendering (ISO 19005-2 section 6.2.11.4.1); that is your statement, not this \
             program's, and the report and the output's xmpMM:History record it as yours",
            path.display()
        );
        out.insert(base_font.to_owned(), Arc::from(bytes));
    }
    Ok(out)
}

/// Where the CJK pack is looked for: the directory `--cjk-pack` names, which [`with_the_pack_beside`]
/// has already made the one beside this executable where the person named none
/// (`doc/cjk-pack.md`, `doc/adr/2303`).
///
/// **Looked for, never fetched.** A569 ships the four collections' faces as a download a person
/// chooses to make; this program reads the directory if it is there and reports a collection's
/// font as the pack's absence if it is not.
fn cjk_pack_directory(arguments: &Arguments) -> Option<PathBuf> {
    arguments.value(&["--cjk-pack"]).map(PathBuf::from)
}

/// The command line with `--cjk-pack` naming the directory `cjk-pack` beside this executable, for
/// an `archive` run that named none where that directory is there.
///
/// **Decided before any worker exists**, because the confined worker may not ask where its own
/// executable is — the system call is outside its filter — and both routes then read the same
/// argument, so the in-process and the confined run convert alike.
fn with_the_pack_beside(mut given: Vec<String>) -> Vec<String> {
    let Ok(arguments) = Arguments::parse(given.clone()) else {
        return given;
    };
    if arguments.verb != "archive" {
        return given;
    }
    // The two packs, each by its own flag and its own directory (`doc/cjk-pack.md`,
    // `doc/lgc-pack.md`).
    for (flag, name) in [("--cjk-pack", "cjk-pack"), ("--lgc-pack", "lgc-pack")] {
        if arguments.value(&[flag]).is_some() {
            continue;
        }
        let beside = std::env::current_exe()
            .ok()
            .and_then(|executable| executable.parent().map(|parent| parent.join(name)))
            .filter(|directory| directory.is_dir());
        if let Some(directory) = beside.as_deref().and_then(Path::to_str) {
            given.push(flag.to_owned());
            given.push(directory.to_owned());
        }
    }
    given
}

/// The pack files the directory holds, read through `io` so that a confined run reads them by the
/// same broker as every other input; their digests are checked where a font first asks for one.
///
/// **Read whole when the directory is there**, because `apply` opens no path and a confined worker
/// cannot reach the disk later: the cost is the read of five files on an `archive` run whose pack
/// is installed, and the hash is paid only for a collection a font asks for (`doc/adr/2303`).
fn cjk_pack(io: &mut dyn World, arguments: &Arguments) -> Result<Option<CjkPack>, Failure> {
    let Some(directory) = cjk_pack_directory(arguments) else {
        return Ok(None);
    };
    let files = pack_files(
        io,
        "--cjk-pack",
        &directory,
        Collection::ALL.into_iter().map(Collection::file),
    )?;
    Ok(Some(CjkPack::new(Arc::new(ReadPack(files)))))
}

/// The files of a pack directory, each read whole where it is there (2397-C15, ADR 4134).
///
/// **Only a file that is not there is the pack's absence**, which the font that needed it
/// reports by name: a person may install some of a pack's files and not others. Anything else is
/// a failure naming the path — a directory that is not there or is not a directory, a file that
/// is there and does not read — because each of those would otherwise reach the person as "the
/// pack is not installed" when they named one. The directory is asked about as itself: read as a
/// file, a directory answers `IsADirectory`, and what is not there answers `NotFound`, which is a
/// question the confined route's broker answers for a path the command line named
/// (`route::fences`) without a request of its own.
fn pack_files(
    io: &mut dyn World,
    flag: &str,
    directory: &Path,
    files: impl IntoIterator<Item = &'static str>,
) -> Result<BTreeMap<&'static str, Arc<[u8]>>, Failure> {
    match io.read(directory, Reading::Bytes) {
        Err(error) if error.kind() == std::io::ErrorKind::IsADirectory => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(Failure::Usage(format!(
                "{flag} {}: there is no such directory",
                directory.display()
            )));
        }
        Ok(_) => {
            return Err(Failure::Usage(format!(
                "{flag} {}: a file, where a directory holding the pack is meant",
                directory.display()
            )));
        }
        Err(error) => return Err(Failure::Unreadable(directory.to_path_buf(), error)),
    }
    let mut read = BTreeMap::new();
    for file in files {
        let path = directory.join(file);
        match io.read(&path, Reading::Bytes) {
            Ok(bytes) => {
                read.insert(file, Arc::<[u8]>::from(bytes));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(Failure::Unreadable(path, error)),
        }
    }
    Ok(read)
}

/// Where the Latin-Greek-Cyrillic pack is looked for: the directory `--lgc-pack` names, which
/// [`with_the_pack_beside`] has already made the one beside this executable where the person named
/// none (`doc/lgc-pack.md`, `doc/adr/2934`). Looked for, never fetched, as the CJK pack is.
fn lgc_pack_directory(arguments: &Arguments) -> Option<PathBuf> {
    arguments.value(&["--lgc-pack"]).map(PathBuf::from)
}

/// The Latin-Greek-Cyrillic pack's files the directory holds, read through `io` as [`cjk_pack`]
/// reads the CJK pack's, their digests checked where a font first asks for one.
fn lgc_pack(io: &mut dyn World, arguments: &Arguments) -> Result<Option<LgcPack>, Failure> {
    let Some(directory) = lgc_pack_directory(arguments) else {
        return Ok(None);
    };
    let files = pack_files(
        io,
        "--lgc-pack",
        &directory,
        LgcFace::ALL.into_iter().map(LgcFace::file),
    )?;
    Ok(Some(LgcPack::new(Arc::new(ReadPack(files)))))
}

/// The pack files this run read, handed to the conversion as data.
#[derive(Debug)]
struct ReadPack(BTreeMap<&'static str, Arc<[u8]>>);

impl PackFiles for ReadPack {
    fn read(&self, file: &str) -> Option<Vec<u8>> {
        self.0.get(file).map(|bytes| bytes.to_vec())
    }
}

/// Reads `--config <file>`, folds the losses it accepts everywhere into `authorised`, and returns its
/// departures and whether the output claims conformance.
///
/// **The file is read here, in the binary — the caller** — so `apply` opens no path (RFC 0002
/// section 5). A configuration that names a departure is refused unless `--depart-from-the-standard`
/// is also on the command line: `doc/rfc/0007` section 4.7.3 puts the operator's intent to go
/// against the standard at the call site rather than only in a file that can be inherited or copied
/// between teams. Sites whose remedy this version cannot yet carry out are named on stderr, so an
/// operator sees their intent was read rather than ignored.
fn read_config(
    io: &mut dyn World,

    arguments: &Arguments,
    target: pdf_archive::Target,
    authorised: &mut Authorisations,
    announce: bool,
) -> Result<FromConfig, Failure> {
    let claim = arguments.switch("--claim-conformance");
    let Some((label, text)) = configuration_text(io, arguments)? else {
        return Ok(FromConfig {
            departures: Vec::new(),
            forms: pdf_archive_convert::FormAnswers::default(),
            claim_conformance: claim,
            derivations: Vec::new(),
            supplies: Vec::new(),
            preservations: Vec::new(),
            annotation_flags: None,
            stopped: pdf_archive_convert::SiteAnswers::default(),
            resolutions: Vec::new(),
            press: None,
            envelope: false,
        });
    };
    every_target(&label, &text)?;
    // Read by the library, which a window's archive command reads it through too (ADR 1954).
    let config = Contribution::read(&text, target)
        .map_err(|error| Failure::Configuration(format!("{label}: {error}")))?;
    // The report's per-site lines say "this configuration answered it"; this is the line that
    // says which configuration that was, once, where a person reading the run meets it.
    if announce && let Some(name) = &config.name {
        errln!(
            io,
            "note: the sites below marked as answered by this configuration were answered by \
             the profile {name:?} ({label})"
        );
    }
    // A name a shipped profile no longer has goes on naming it, and the run says the new one once
    // (ADR 9845): typed as `--profile`, or written as the file's `[profile] base`.
    if announce {
        let typed = arguments
            .value(&["--profile"])
            .and_then(pdf_archive_convert::profiles::renamed);
        for said in typed.iter().chain(&config.renamed_base) {
            errln!(io, "note: {said}");
        }
    }
    let departures = config.departures;
    if !departures.is_empty() && !arguments.switch("--depart-from-the-standard") {
        return Err(Failure::Usage(format!(
            "{label} names a departure from ISO 19005, which produces a file that does not \
             conform on purpose. Add --depart-from-the-standard to say so at the call site — \
             doc/rfc/0007 section 4.7.3"
        )));
    }
    for loss in Loss::ALL {
        if config.authorised.grants(loss) {
            authorised.authorise(loss);
        }
    }
    // Where the file takes `page-not-held` or `recovered-structure`, it also says whether the loss
    // is stated on the appended page, which is no loss of its own (`doc/adr/2596`,
    // `doc/adr/2669`).
    authorised.page_not_held_stated |= config.authorised.page_not_held_stated;
    authorised.recovered_structure_stated |= config.authorised.recovered_structure_stated;
    authorised.tagging_of_preserved_marks_stated |=
        config.authorised.tagging_of_preserved_marks_stated;
    authorised.unmapped_structure_type_stated |= config.authorised.unmapped_structure_type_stated;
    authorised.program_redrawn_stated |= config.authorised.program_redrawn_stated;
    authorised.picture_incomplete_stated |= config.authorised.picture_incomplete_stated;
    authorised.document_as_images_stated |= config.authorised.document_as_images_stated;
    for unbuilt in config.unbuilt.iter().filter(|_| announce) {
        errln!(
            io,
            "note: the configuration answers {:?} with `{}`, which this version does not carry out \
             yet; that site stays refused with the sentence it names",
            unbuilt.site,
            unbuilt.remedy.word()
        );
    }
    // An answer is its own site's (ADR 9869), so a file that admits a loss at one site and leaves
    // another that costs it unanswered is told which site to name.
    for elsewhere in config.elsewhere.iter().filter(|_| announce) {
        errln!(io, "note: {label}: {}", elsewhere.sentence());
    }
    // **`doc/questions/A56`'s warning, where the operator meets it.** The answer put it at the
    // configuration site rather than in a security document nobody opens, and the two places an
    // operator meets a tool are the `[tool.…]` block they wrote and this line: a run that is about
    // to start somebody else's program over an untrusted document says so before it does.
    for tool in config.tools.iter().filter(|_| announce) {
        errln!(
            io,
            "note: {label} declares the tool {:?} as {} — {}",
            tool.name,
            tool.program.display(),
            pdf_archive_convert::UNTRUSTED_INPUT_WARNING
        );
    }
    let press = match config.press {
        Some(named) => Some(configured_press(
            io,
            arguments.value(&["--config"]),
            &label,
            &named,
            target,
            announce,
        )?),
        None => None,
    };
    Ok(FromConfig {
        press,
        departures,
        forms: config.forms,
        claim_conformance: claim,
        derivations: config.derivations,
        supplies: config.supplies,
        preservations: config.preservations,
        annotation_flags: config.annotation_flags,
        stopped: config.stopped,
        resolutions: config.resolutions,
        envelope: config.envelope,
    })
}

/// `[profile] press = "<file>"`: the operator's CMYK press, named once in their configuration and
/// used by every conversion that reads it (`doc/questions/A784`, `doc/adr/2704`).
///
/// **The file is read here, in the binary — the caller** — so `apply` opens no path (RFC 0002
/// section 5), and a relative path is taken from the configuration file's own directory, so a
/// company's profile and its press travel together whatever directory a run starts in. What it is
/// held to is the library's ([`pdf_archive_convert::configured_press`]), so a window reading an
/// operator's profile holds it to the same; a refusal names the configuration, the file and the
/// reason. Its `desc` and `cprt` are printed before the run for the reason
/// [`output_intent_profile`] prints a supplied profile's: whose profile is embedded is the
/// operator's to know (`doc/pdf-a-conversion-limits.md` section 10.1).
fn configured_press(
    io: &mut dyn World,
    file: Option<&str>,
    label: &str,
    named: &str,
    target: pdf_archive::Target,
    announce: bool,
) -> Result<Arc<[u8]>, Failure> {
    // A shipped profile names no press, which `tests/profiles.rs` holds; one that did would name
    // a path relative to no file, so it is refused rather than read from wherever the run started.
    let Some(file) = file else {
        return Err(Failure::Configuration(format!(
            "{label}: [profile] press {named:?} names a file, and only a configuration read from a \
             file can name one, relative to that file"
        )));
    };
    let path = press_path(file, named);
    let bytes = io.read(&path, Reading::Bytes).map_err(|error| {
        Failure::Configuration(format!(
            "{label}: [profile] press names {}, which cannot be read ({error})",
            path.display()
        ))
    })?;
    let press = pdf_archive_convert::configured_press(&bytes, target).map_err(|refused| {
        Failure::Configuration(format!(
            "{label}: [profile] press names {}, which is not a press this conversion can state: \
             {refused}",
            path.display()
        ))
    })?;
    if announce && let Some(stated) = Identification::read(&press) {
        errln!(
            io,
            "note: {label} names the press {}{}, used where no --output-intent-profile is given \
             and the profile in force assumes a press (press-assumed); its copyright tag says: {}",
            path.display(),
            stated
                .description
                .map_or_else(String::new, |name| format!(" ({name})")),
            stated.copyright.as_deref().unwrap_or("nothing")
        );
    }
    Ok(press)
}

/// Where `[profile] press = "<named>"` in the configuration `file` points: `named` taken from the
/// configuration file's own directory, or as it is where it is absolute.
fn press_path(file: &str, named: &str) -> PathBuf {
    Path::new(file)
        .parent()
        .map_or_else(|| PathBuf::from(named), |directory| directory.join(named))
}

/// `--remedy-sites --to <target>`: every refusal site the target binds, from the decision table.
///
/// `doc/rfc/0007` section 3.1: the list is generated from the same table the converter decides
/// from, so a site cannot exist undocumented and a configuration naming one that does not exist is
/// an error rather than a silently ignored line.
///
/// **With a configuration and no `--to`, the six listings in [`pdf_archive::Target::ALL`]'s
/// order**, the configuration read at each, and the first target it does not read at ends the
/// run with that target named and a non-zero exit — the operator's way of checking a file once,
/// without a document (`doc/rfc/0014` section 6, `doc/questions/A706` item 5).
fn print_remedy_sites(io: &mut dyn World, arguments: &Arguments) -> Result<(), Failure> {
    let Some(word) = arguments.value(&["--to"]) else {
        if arguments.value(&["--config"]).is_none() && arguments.value(&["--profile"]).is_none() {
            return Err(Failure::Usage(
                "--remedy-sites needs --to <target>, or a configuration to read at all six: a \
                 site's remedies depend on the target, so the list is the target's — \
                 doc/rfc/0007 section 4.6"
                    .to_owned(),
            ));
        }
        for target in pdf_archive::Target::ALL {
            outln!(io, "== {target} ==");
            print_remedy_sites_at(io, arguments, target)?;
            outln!(io);
        }
        return Ok(());
    };
    let target = pdf_archive::Target::parse(word).ok_or_else(|| {
        Failure::Usage(format!(
            "--to {word:?}: the targets are 2b, 2u, 2a, 4, 4f, 4e"
        ))
    })?;
    print_remedy_sites_at(io, arguments, target)
}

/// One target's listing: every site it binds, and what the configuration given answers there.
fn print_remedy_sites_at(
    io: &mut dyn World,
    arguments: &Arguments,
    target: pdf_archive::Target,
) -> Result<(), Failure> {
    let sites = sites(target);
    outln!(
        io,
        "{} refusal site(s) a configuration may answer for {target}. Every site's default is \
         `stop`; a remedy a target does not admit is an error naming both.",
        sites.len()
    );
    let mut takes_a_tool = 0_usize;
    let mut not_built = 0_usize;
    for site in &sites {
        // The gap is a property of the site rather than of the sentence printed for it, and the
        // site answers it (`Site::is_a_gap`): counting the predicate rather than the words means
        // the trailer cannot disagree with the listing when a sentence is reworded
        // (`doc/todo/66`).
        if site.is_a_gap() {
            not_built = not_built.saturating_add(1);
        }
        let mut remedy = first_answer(site);
        // **`doc/adr/1209`, in the listing an operator reads.** A site whose built answer the
        // decision table does not settle by itself still refuses documents, so the line says what
        // that answer waits on rather than leaving the site looking finished.
        if let Some(waits_on) = site.conditional {
            remedy.push_str("\n      ");
            remedy.push_str(waits_on.describe());
        }
        // **`doc/adr/1014`'s amendment, in the listing an operator reads.** A site may take more
        // than one remedy, and the page is the one that keeps what a `discard` at the same site
        // would lose — so it is named beside it rather than instead of it.
        if site.takes_a_page {
            remedy.push_str(
                "\n      preserve, with `placement = \"append\"` — the content is kept on a page \
                 appended to the document, which every target admits (doc/rfc/0007 section 4.6.1) \
                 and doc/adr/1014 permits; every page is named in the report and recorded in the \
                 file's own xmpMM:History",
            );
        }
        // `doc/adr/1285`: at a site where `preserve` keeps the object where it is beside a built
        // `discard`, the line names both, since the operator is choosing between them.
        if let Some(kept) = site
            .preserves_in_place
            .filter(|_| site.built_discard.is_some())
        {
            remedy.push_str("\n      ");
            remedy.push_str(kept);
        }
        // ADR 9870: the step that keeps least, beside whatever keeps more.
        if site.photographed && remedy != PICTURE_OF_THE_PAGE {
            remedy.push_str("\n      ");
            remedy.push_str(PICTURE_OF_THE_PAGE);
        }
        // `doc/adr/1673`: a requirement that splits into two shapes is answered half by half, and
        // the listing names both halves and which one a row is carried out for — the operator
        // meets the distinction here, before writing the row, rather than in an error after it.
        if !site.shapes.is_empty() {
            let halves: Vec<String> = site
                .shapes
                .iter()
                .map(|shape| {
                    format!(
                        "{} ({})",
                        shape.name,
                        if shape.answered {
                            "answered"
                        } else {
                            "keeps its refusal"
                        }
                    )
                })
                .collect();
            remedy.push_str("\n      shapes: ");
            remedy.push_str(&halves.join(", "));
            remedy.push_str(" — a [site.\"");
            remedy.push_str(site.requirement);
            remedy.push_str("\".shape.\"<name>\"] row answers one half (doc/adr/1211)");
        }
        let line = format!("  {} ({})\n      {remedy}", site.requirement, site.citation);
        outln!(io, "{line}");
        if site.takes_a_tool || site.takes_a_fetched_file {
            // **`doc/questions/A56`.** The warning lives where an operator configures a tool rather
            // than in a security document nobody opens, and this listing is one of the two places
            // they meet one — the `[tool.…]` block they write is the other.
            outln!(
                io,
                "      warning: {} — doc/rfc/0007 section 4.5",
                pdf_archive_convert::UNTRUSTED_INPUT_WARNING
            );
            takes_a_tool = takes_a_tool.saturating_add(1);
        }
    }
    if takes_a_tool > 0 {
        outln!(
            io,
            "\n{takes_a_tool} of these sites can be answered with an external program. \
             {}: no confinement is offered for it, because a profile written against no \
             particular program is a guess (doc/questions/A56).",
            pdf_archive_convert::UNTRUSTED_INPUT_WARNING
        );
    }
    // **The program prints its own total**, which is what `doc/todo/66` asks for: a count taken
    // beside a program's output goes stale the moment the program's words change, and this one is
    // computed from the same walk it summarises.
    outln!(io, "\n{not_built} of {} sites not built yet.", sites.len());
    if let Some((label, text)) = configuration_text(io, arguments)? {
        print_unbuilt_answers(io, &label, &text, target, sites.len())?;
    }
    Ok(())
}

/// What `--remedy-sites` prints of the step `picture:page` at a site it answers (ADR 9870).
const PICTURE_OF_THE_PAGE: &str = "picture:page, the last step of a `try` list, at 2b, 4, 4f and \
     4e — each page holding the fault becomes a picture as this reader draws it, its text named in \
     the report and no longer text in the file; tried only where nothing named before it answers";

/// The first line `--remedy-sites` prints under a site: the answer built there, or that none is.
///
/// One site at a time so the listing's loop reads as the listing; the order of the arms is the
/// order an operator weighs the answers in (`doc/todo/66`).
fn first_answer(site: &pdf_archive_convert::Site) -> String {
    match site.built_discard {
        Some(losses) => format!(
            "discard (authorises {})",
            losses
                .iter()
                .map(|loss| format!("--authorise {}", loss.word()))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        None if site.takes_a_tool => {
            "derive, with `tool = \"<name>\"` and a [tool.<name>] block — never a default, and \
             refused unless the configuration names the site AND the tool (doc/questions/A55); \
             departable (doc/rfc/0007 section 4.7)"
                .to_owned()
        }
        // One word, three facts: what the operator supplies differs per site, so the line
        // names the key that site actually reads rather than one key for all.
        None if site.takes_a_supplied_fact => {
            if site.requirement == "fonts/embedded-cmap-states-its-own-write-mode" {
                "supply, with `write-mode = \"program\"` or `write-mode = \"stream\"` — the \
                 operator states which of an embedded CMap's two statements of its writing \
                 mode its producer meant, and the other is made to agree; reported and \
                 recorded as theirs (doc/adr/1286)"
                    .to_owned()
            } else if site.requirement == "graphics/separations-of-one-name-agree" {
                "supply, with `winner = \"first\"` or `winner = \"most-used\"` — the operator \
                 states which of the file's own definitions of an ink the archive means, \
                 reported and recorded as theirs (doc/adr/1188)"
                    .to_owned()
            } else {
                "supply, with `media-types = { \".ext\" = \"type/subtype\" }` — the operator \
                 states what their own attachments are, reported and recorded as theirs"
                    .to_owned()
            }
        }
        // **`doc/adr/1209`.** A stream whose data the file keeps outside itself is brought
        // inside by bytes somebody fetched, and §7.11.5's URL is what the operator's own
        // program reaches: `--resolve-external-data` is this program's own rule and reads
        // only a plain file name beside the document (`doc/adr/1155`).
        None if site.takes_a_fetched_file => {
            "preserve, with `tool = \"<name>\"` and a [tool.<name>] block — the program is \
             handed the file specification the document wrote, on standard input, and what \
             it returns is written into the stream; every fetch is named in the report and \
             recorded in the file's own xmpMM:History. --resolve-external-data reads a plain \
             file name beside the document without any tool (doc/adr/1155)"
                .to_owned()
        }
        // `doc/adr/1285`: a site whose one built answer keeps the object where it is.
        None if site.preserves_in_place.is_some() => {
            site.preserves_in_place.map_or_default(str::to_owned)
        }
        // ADR 7294: a site only a profile's own key answers names that key.
        None if site.answered_by_profile.is_some() => {
            site.answered_by_profile.map_or_default(str::to_owned)
        }
        // `doc/adr/2516`: a fault nothing repairs on the page has the picture as its one answer.
        None if site.photographed => PICTURE_OF_THE_PAGE.to_owned(),
        None if site.departable => {
            "stop; discard/preserve/derive not built yet; departable (doc/rfc/0007 section 4.7)"
                .to_owned()
        }
        // A refusal nothing later builds says its own kind rather than "not built yet", which
        // `Because`'s documentation keeps for the gap (review 2320, L09).
        None => match site.refusal {
            Some(refusal) if refusal.settled => {
                format!("stop; {}: {}", refusal.word, refusal.sentence)
            }
            _ => "stop; the catalogued remedy is not built yet".to_owned(),
        },
    }
}

/// The second half of `doc/todo/66`'s done condition: what a profile answers and this version does
/// not carry out.
///
/// **It needs no document, and that is the finding rather than a shortcut.**
/// `Configuration::unbuilt` is a function of the profile and the target alone — it reads the
/// answers the file gives and asks which of them have code behind them — so a conversion prints
/// the same notes for every document it is handed. Counting them over a corpus would count the
/// corpus. `doc/todo/66`.
fn print_unbuilt_answers(
    io: &mut dyn World,

    label: &str,
    text: &str,
    target: pdf_archive::Target,
    bound: usize,
) -> Result<(), Failure> {
    let config = Configuration::read(text, target)
        .map_err(|error| Failure::Usage(format!("{label} does not read at {target}: {error}")))?;
    let named = config.name.clone().unwrap_or_else(|| label.to_owned());
    let unbuilt = config.unbuilt(target);
    outln!(io);
    // `doc/rfc/0014` section 6: each answered site says which file it was read from, so an
    // operator whose file names a base sees which answers are theirs and which the base's.
    for (site, remedy, read_from) in config.answered() {
        let from = match read_from {
            pdf_archive_convert::ReadFrom::ThisFile => "this file".to_owned(),
            pdf_archive_convert::ReadFrom::Base(base) => format!("from {base}"),
        };
        outln!(
            io,
            "  {site:?} is answered with `{}` ({from})",
            remedy.word()
        );
    }
    // A site answered for one of its losses, or by a picture of its page, keeps its refusal for the
    // rest, so the line above says `stop` of it and this says what it does take (ADR 9869, 9870).
    for (site, steps) in config.answered_in_part() {
        outln!(io, "  {site:?} takes {} before it stops", steps.join(", "));
    }
    for elsewhere in config.admitted_only_elsewhere(target) {
        outln!(io, "  {}", elsewhere.sentence());
    }
    for answer in &unbuilt {
        outln!(
            io,
            "  {:?} is answered with `{}`, which this version does not carry out yet",
            answer.site,
            answer.remedy.word()
        );
    }
    outln!(
        io,
        "\n{} of {bound} sites answered with a remedy not carried out yet, for {named} at {target}.",
        unbuilt.len()
    );
    Ok(())
}

/// The configuration read at all six targets, before the run reads any document.
///
/// `doc/rfc/0014` section 6 and `doc/questions/A706` item 5: a file whose answer one target does
/// not admit is refused here, naming that target, rather than at whichever document first reaches
/// the site — so a batch of documents never stops part-way over the operator's own file, and a
/// file written for one target is known to be one before it is copied to another run.
fn every_target(label: &str, text: &str) -> Result<(), Failure> {
    pdf_archive_convert::profiles::read_at_every_target(text).map_err(|(target, error)| {
        Failure::Configuration(format!(
            "{label} does not read at {target}: {error} — a configuration is read at all six \
             targets before any document is (doc/rfc/0014 section 6); \
             `--remedy-sites {label}` reads it at each without a document"
        ))
    })
}

/// `--config <file>` or `--profile <name>`: where the configuration came from, and its text.
///
/// The two are one choice, so naming both is a usage error rather than a precedence a reader has
/// to remember; naming neither is a run with no configuration at all.
fn configuration_text(
    io: &mut dyn World,
    arguments: &Arguments,
) -> Result<Option<(String, String)>, Failure> {
    match (
        arguments.value(&["--config"]),
        arguments.value(&["--profile"]),
    ) {
        (Some(_), Some(_)) => Err(Failure::Usage(
            "--config and --profile each name the one configuration a run answers its refusals \
             from; give one of them"
                .to_owned(),
        )),
        (Some(path), None) => {
            let path = PathBuf::from(path);
            let text = io
                .read(&path, Reading::Bytes)
                .and_then(text)
                .map_err(|error| Failure::Unreadable(path.clone(), error))?;
            Ok(Some((format!("--config {}", path.display()), text)))
        }
        // The list is the library's, so a window's archive command offers the same profiles
        // (ADR 1954).
        (None, Some(name)) => pdf_archive_convert::profiles::named(name)
            .map(|shipped| {
                Some((
                    format!("--profile {}", shipped.name),
                    shipped.text.to_owned(),
                ))
            })
            .ok_or_else(|| {
                Failure::Usage(format!(
                    "--profile {name:?}: the profiles this program ships are {}",
                    pdf_archive_convert::profiles::names()
                ))
            }),
        (None, None) => Ok(None),
    }
}

/// Bytes as text, refused in `std::fs::read_to_string`'s own words where they are not UTF-8.
fn text(bytes: Vec<u8>) -> std::io::Result<String> {
    String::from_utf8(bytes).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "stream did not contain valid UTF-8",
        )
    })
}

/// `--output-intent-profile <file>`: the destination profile an added output intent names.
///
/// **Read and checked here rather than per document**, because a profile that is not one is the
/// caller's mistake and belongs in usage rather than in a conversion report. What it is checked
/// against is what ISO 19005-2 section 6.2.3 and ISO 19005-4 section 6.2.3 require of a
/// destination profile: an output or a monitor profile, over grey, RGB or CMYK.
///
/// Its `cprt` tag is printed at the same time, and that is not decoration:
/// `doc/pdf-a-conversion-limits.md` section 10.1 records the ICC's own guidance that a profile's
/// terms of use live in its header's creator field and that tag, so a user embedding somebody
/// else's press profile is told whose it is before the run rather than after.
fn output_intent_profile(
    io: &mut dyn World,
    arguments: &Arguments,
) -> Result<Option<Arc<[u8]>>, Failure> {
    let Some(path) = arguments.value(&["--output-intent-profile"]) else {
        return Ok(None);
    };
    let path = PathBuf::from(path);
    let bytes = io
        .read(&path, Reading::Bytes)
        .map_err(|error| Failure::Unreadable(path.clone(), error))?;
    let stated = Identification::read(&bytes).ok_or_else(|| {
        Failure::Usage(format!(
            "--output-intent-profile {}: this file is not an ICC profile",
            path.display()
        ))
    })?;
    let class = stated.class_name();
    let space = stated.space_name();
    if !matches!(class.as_str(), "prtr" | "mntr")
        || !matches!(space.as_str(), "GRAY" | "RGB" | "CMYK")
    {
        return Err(Failure::Usage(format!(
            "--output-intent-profile {}: ISO 19005 admits an output or a monitor profile over \
             grey, RGB or CMYK as a destination profile, and this one is a {class} profile over \
             {space}",
            path.display()
        )));
    }
    Ok(Some(bytes.into()))
}

/// `redact`'s plan: `--image-samples` is the JPEG 2000 decode budget, and `--partial-output` asks
/// for a file even where a page is refused (A1188, ADR 3961), which is otherwise not written.
fn redact_plan(arguments: &Arguments, names: Pattern) -> Result<RedactPlan, Failure> {
    Ok(RedactPlan {
        source: 0,
        names,
        image_samples: match arguments.parsed::<u64>(&["--image-samples"])? {
            Some(0) => {
                return Err(Failure::Usage(
                    "--image-samples 0: a budget must admit at least one sample".to_owned(),
                ));
            }
            other => other,
        },
        on_refusal: if arguments.switch("--partial-output") {
            OnRefusal::WritePartial
        } else {
            OnRefusal::WriteNothing
        },
    })
}

/// `repair`: a copy under `-o`, or the account alone under `--check`.
fn repair_plan(
    arguments: &Arguments,
    output: Option<&str>,
    names: impl Fn() -> Result<Pattern, Failure>,
) -> Result<RepairPlan, Failure> {
    let check = arguments.switch("--check");
    if check && (output.is_some() || arguments.switch("--anyway")) {
        return Err(Failure::Usage(
            "--check says what a repair would do and writes nothing, so it takes neither -o nor \
             --anyway"
                .to_owned(),
        ));
    }
    Ok(RepairPlan {
        source: 0,
        names: if check { None } else { Some(names()?) },
        whole_too: arguments.switch("--anyway"),
        compare_for: COMPARE_FOR,
    })
}

/// `optimize`: the knobs RFC 0002 section 6.5 names.
///
/// The lossless default is every pass on, `--linearize` included when it is asked for: Annex F's
/// linearised file packs §7.5.7's object streams under §F.3.1's conditions, and
/// `--object-streams disable` writes it with its two cross-reference sections in the form the
/// source's own last one has (ADR 1309).
fn optimize_plan(arguments: &Arguments, names: Pattern) -> Result<OptimizePlan, Failure> {
    let linearize = arguments.switch("--linearize");
    // Quality alone is asked of the images' own bytes; the rest needs the pages read.
    let images = match picture_plan(arguments)? {
        Some(PicturePlan {
            fewer: None,
            quality: Some(quality),
            grey: false,
        }) => Some(ImageRecompression { quality }),
        _ => None,
    };
    let object_streams = match arguments.value(&["--object-streams"]) {
        None | Some("generate") => ObjectStreams::DEFAULT,
        Some("disable") => ObjectStreams::Disable,
        Some(other) => {
            return Err(Failure::Usage(format!(
                "--object-streams takes generate or disable, not {other:?}"
            )));
        }
    };
    let streams = match arguments.value(&["--recompress"]) {
        None | Some("all") => Streams::DEFAULT,
        Some("none") => Streams::Carry,
        Some(other) => {
            return Err(Failure::Usage(format!(
                "--recompress takes all or none, not {other:?}"
            )));
        }
    };
    let streams = match (streams, arguments.parsed::<u32>(&["--compression-level"])?) {
        (Streams::Carry, _) => Streams::Carry,
        (Streams::Recompress { .. }, Some(level)) if level > 9 => {
            return Err(Failure::Usage(
                "--compression-level takes zlib's 0 to 9".to_owned(),
            ));
        }
        (Streams::Recompress { .. }, Some(level)) => Streams::Recompress { level },
        (kept, None) => kept,
    };
    Ok(OptimizePlan {
        source: 0,
        names,
        prune: !arguments.switch("--no-prune"),
        object_streams,
        streams,
        linearize,
        images,
    })
}

/// `optimize`: a weighing under `--what`, a rewrite with a loss under `--draw-heavy`, `--images`,
/// `--paths` or `--at-most`, and the plain rewrite otherwise.
fn optimize_job(
    arguments: &Arguments,
    output: Option<&str>,
    names: impl Fn() -> Result<Pattern, Failure>,
) -> Result<Plan, Failure> {
    let shares_only = arguments.switch("--shares-only");
    if shares_only && !arguments.switch("--what") {
        return Err(Failure::Usage(
            "--shares-only is a shorter --what, and goes beside it".to_owned(),
        ));
    }
    if arguments.switch("--what") {
        if output.is_some() {
            return Err(Failure::Usage(
                "--what says what takes the room and writes nothing, so it takes no -o".to_owned(),
            ));
        }
        if arguments.value(&["--at-most"]).is_some() {
            return Err(Failure::Usage(
                "--what writes nothing, so it takes no --at-most; it says what each setting of \
                 --images would give"
                    .to_owned(),
            ));
        }
        if arguments.value(&["--paths"]).is_some() {
            return Err(Failure::Usage(
                "--what says what --paths shorten would give without being asked, so it takes no \
                 --paths"
                    .to_owned(),
            ));
        }
        return Ok(Plan::Weigh(WeighPlan {
            source: 0,
            dots: heavy_dots(arguments)?.unwrap_or(smaller::DOTS),
            pictures: picture_plan(arguments)?,
            shares_only,
        }));
    }
    let rewrite = optimize_plan(arguments, names()?)?;
    let draw_heavy = heavy_dots(arguments)?;
    let shorten_paths = shortens_paths(arguments)?;
    let pictures = match (at_most(arguments)?, picture_plan(arguments)?) {
        (Some(_), Some(_)) => {
            return Err(Failure::Usage(
                "--at-most finds the least loss of the pictures itself, so it takes no --images"
                    .to_owned(),
            ));
        }
        (Some(_), None) if shorten_paths => {
            return Err(Failure::Usage(
                "--at-most shortens the numbers of paths itself where that is needed, so it takes no \
                 --paths"
                    .to_owned(),
            ));
        }
        (Some(most), None) => PictureLoss::ToFit(most),
        (None, Some(plan)) if rewrite.images.is_none() => PictureLoss::Stated(plan),
        (None, _) => PictureLoss::Nothing,
    };
    Ok(
        if draw_heavy.is_none() && pictures == PictureLoss::Nothing && !shorten_paths {
            Plan::Optimize(rewrite)
        } else {
            Plan::Smaller(Box::new(SmallerPlan {
                rewrite,
                draw_heavy,
                shorten_paths,
                pictures,
            }))
        },
    )
}

/// `optimize --paths shorten`: whether the numbers of paths lose digits (ADR 11056 point 7).
fn shortens_paths(arguments: &Arguments) -> Result<bool, Failure> {
    match arguments.value(&["--paths"]) {
        None => Ok(false),
        Some("shorten") => Ok(true),
        Some(other) => Err(Failure::Usage(format!(
            "--paths takes shorten, not {other:?}"
        ))),
    }
}

/// `optimize --at-most <size>`: how many bytes the file may have.
///
/// `kB` and `MB` are thousands and millions, as this program writes sizes and as a portal that
/// states a limit in either accepts them; a number alone is bytes.
fn at_most(arguments: &Arguments) -> Result<Option<u64>, Failure> {
    let Some(word) = arguments.value(&["--at-most"]) else {
        return Ok(None);
    };
    let lower = word.trim().to_ascii_lowercase();
    let (number, unit) = [("mb", 1_000_000), ("kb", 1000), ("b", 1)]
        .into_iter()
        .find_map(|(name, unit)| Some((lower.strip_suffix(name)?, unit)))
        .unwrap_or((lower.as_str(), 1u64));
    let (whole, part) = number.trim().split_once('.').unwrap_or((number.trim(), ""));
    let digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    // Three places of a million are whole thousands; more than the unit has are not bytes.
    let places = u32::try_from(part.len())
        .ok()
        .and_then(|n| 10u64.checked_pow(n));
    let bytes = (!whole.is_empty() && digits(whole) && digits(part))
        .then(|| {
            let scale = places.filter(|scale| unit.checked_rem(*scale) == Some(0))?;
            let whole = whole.parse::<u64>().ok()?.checked_mul(unit)?;
            let part = if part.is_empty() {
                0
            } else {
                part.parse::<u64>().ok()?
            };
            whole.checked_add(part.checked_mul(unit.checked_div(scale)?)?)
        })
        .flatten()
        .filter(|bytes| *bytes > 0);
    bytes.map(Some).ok_or_else(|| {
        Failure::Usage(format!(
            "--at-most takes a size such as 10MB, 800kB or 1.5MB, not {word:?}"
        ))
    })
}

/// Says on stderr what the pictures lost and which stay, what the numbers of paths lost, and what was
/// tried where a size was asked for.
fn print_pictures(
    io: &mut dyn World,
    arguments: &Arguments,
    report: &Report,
) -> Result<(), Failure> {
    let stated = picture_plan(arguments)?;
    for output in &report.outputs {
        let pdf_transform::Origin::Optimized {
            pictures,
            paths,
            tried,
            ..
        } = &output.origin
        else {
            continue;
        };
        for (at, one) in tried.iter().enumerate() {
            let taken = if at.saturating_add(1) == tried.len() {
                ", which fits and was written"
            } else {
                ", which is too large"
            };
            errln!(io, "at most: {}{taken}", one.sentence());
        }
        // Under `--at-most` the last step tried is the one that was taken.
        let taken = tried
            .last()
            .and_then(|last| last.setting.as_ref())
            .and_then(|setting| dots::STEPS.iter().find(|step| step.setting() == *setting));
        if let Some(plan) = stated.as_ref().or(taken)
            && !pictures.is_empty()
        {
            for line in dots::lines(pictures, plan) {
                errln!(io, "pictures: {line}");
            }
        }
        for line in paths.iter().flat_map(|paths| paths.lines()) {
            errln!(io, "paths: {line}");
        }
    }
    Ok(())
}

/// Says on stderr what the clean copy is and what it still says, a line for each: what a window reads
/// and what a person at a terminal does.
fn print_the_clean_copy(io: &mut dyn World, report: &Report) {
    for output in &report.outputs {
        if let pdf_transform::Origin::Cleaned { account, .. } = &output.origin {
            for line in account.lines() {
                errln!(io, "{line}");
            }
        }
    }
}

/// Says on stderr what became of each heavy page: the loss a person chose, page by page, whatever
/// else is printed.
fn print_heavy_pages(
    io: &mut dyn World,
    arguments: &Arguments,
    report: &Report,
) -> Result<(), Failure> {
    let dots = heavy_dots(arguments)?.unwrap_or(smaller::DOTS);
    for output in &report.outputs {
        if let pdf_transform::Origin::Optimized { heavy, .. } = &output.origin {
            for page in heavy {
                errln!(io, "heavy: {}", page.sentence(dots));
            }
        }
    }
    Ok(())
}

/// `optimize --draw-heavy[=<dots>]`: the dots an inch, [`smaller::DOTS`] where the flag states
/// none, or `None` without the flag.
fn heavy_dots(arguments: &Arguments) -> Result<Option<u16>, Failure> {
    let stated = arguments.parsed::<u16>(&["--draw-heavy"])?;
    let allowed = smaller::FEWEST_DOTS..=smaller::MOST_DOTS;
    match stated {
        Some(dots) if !allowed.contains(&dots) => Err(Failure::Usage(format!(
            "--draw-heavy takes {} to {} dots an inch, not {dots}",
            smaller::FEWEST_DOTS,
            smaller::MOST_DOTS
        ))),
        Some(dots) => Ok(Some(dots)),
        None => Ok(arguments.switch("--draw-heavy").then_some(smaller::DOTS)),
    }
}

/// `optimize --images`: what may be lost of the pictures, each asked for by its own word (RFC 0002
/// section 6.5, ADR 11056): `downsample=<dots>`, `above=<dots>`, `quality=<n>` and `grey`.
fn picture_plan(arguments: &Arguments) -> Result<Option<PicturePlan>, Failure> {
    let Some(word) = arguments.value(&["--images"]) else {
        return Ok(None);
    };
    let dots_an_inch = |key: &str, value: &str| {
        value
            .parse::<u16>()
            .ok()
            .filter(|stated| (dots::FEWEST..=dots::MOST).contains(stated))
            .ok_or_else(|| {
                Failure::Usage(format!(
                    "--images {key}={value}: {} to {} dots an inch",
                    dots::FEWEST,
                    dots::MOST
                ))
            })
    };
    let (mut to, mut above, mut quality, mut grey) = (None, None, None, false);
    for setting in word.split(',') {
        match setting.split_once('=') {
            Some(("downsample", value)) => to = Some(dots_an_inch("downsample", value)?),
            Some(("above", value)) => above = Some(dots_an_inch("above", value)?),
            Some(("quality", value)) => {
                quality = Some(
                    value
                        .parse::<u8>()
                        .ok()
                        .filter(|quality| (1..=100).contains(quality))
                        .ok_or_else(|| {
                            Failure::Usage(format!(
                                "--images quality={value}: a JPEG quality is 1 to 100"
                            ))
                        })?,
                );
            }
            None if setting == "grey" => grey = true,
            _ => {
                return Err(Failure::Usage(format!(
                    "--images takes downsample=<dots>, above=<dots>, quality=<1-100> and grey, \
                     not {setting:?}"
                )));
            }
        }
    }
    let fewer = match (to, above) {
        (Some(dots), None) => Some(FewerDots::to(dots)),
        (Some(dots), Some(above)) if above >= dots => Some(FewerDots { dots, above }),
        (Some(dots), Some(above)) => {
            return Err(Failure::Usage(format!(
                "--images above={above} is under downsample={dots}, which would ask for more dots \
                 than a picture has"
            )));
        }
        (None, Some(_)) => {
            return Err(Failure::Usage(
                "--images above= says which pictures downsample= is for, and stands with it"
                    .to_owned(),
            ));
        }
        (None, None) => None,
    };
    Ok(Some(PicturePlan {
        fewer,
        quality,
        grey,
    }))
}

/// `pages`: the edit flags in the order they were written on the command line.
///
/// RFC 0002 section 6.2's composition rule is left to right over the current page list, so the
/// *order* of the flags is data and `Arguments::value` — which takes the last of a repeated
/// flag — is the wrong accessor for all four. They are read off `flags` instead, which is argv
/// order.
fn page_edits(arguments: &Arguments) -> Result<Vec<Edit>, Failure> {
    let mut edits = Vec::new();
    for (flag, value) in &arguments.flags {
        let Some(value) = value.as_deref() else {
            continue;
        };
        edits.push(match flag.as_str() {
            "--delete" => Edit::Delete(selection(value, flag)?),
            "--rotate" => rotation(value)?,
            "--move" => {
                let (pages, to) = at_position(value, ':', "--move")?;
                Edit::Move {
                    pages: selection(pages, flag)?,
                    to,
                }
            }
            "--insert" => {
                // One input, and the boundary between this verb and `merge` is the count of
                // files rather than the kind of edit (RFC 0002 sections 4.1 and 6.2). A
                // path here is the other verb's request, said by name.
                if value.contains(".pdf") || value.contains('/') {
                    return Err(Failure::Usage(format!(
                        "--insert {value:?}: pages takes one input, so --insert takes a range \
                         of this document; another file's pages are what merge is for"
                    )));
                }
                let (pages, at) = at_position(value, '@', "--insert")?;
                Edit::Insert {
                    pages: selection(pages, flag)?,
                    at,
                }
            }
            _ => continue,
        });
    }
    if edits.is_empty() {
        return Err(Failure::Usage(
            "pages needs at least one of --delete, --rotate, --move or --insert".to_owned(),
        ));
    }
    Ok(edits)
}

/// One range, with the flag named in the error.
fn selection(text: &str, flag: &str) -> Result<Selection, Failure> {
    text.parse()
        .map_err(|error| Failure::Usage(format!("{flag} {text:?}: {error}")))
}

/// RFC 0002 section 6.1's `split`: where the cuts are, and how the pieces are named.
fn split_plan(arguments: &Arguments, pages: Selection, names: Pattern) -> Result<Plan, Failure> {
    let every = arguments.parsed::<usize>(&["--every"])?;
    if every == Some(0) {
        return Err(Failure::Usage("--every counts from 1".to_owned()));
    }
    let at_bookmarks = arguments.switch("--at-bookmarks");
    // §12.3.3's levels count from 1, so the default is its top-level items.
    let depth = arguments.parsed::<usize>(&["--at-bookmarks"])?.unwrap_or(1);
    if at_bookmarks && depth == 0 {
        return Err(Failure::Usage(
            "--at-bookmarks counts §12.3.3's outline levels from 1".to_owned(),
        ));
    }
    // Four ways of saying where the cuts are, and the default is the one every
    // toolbox has: one file per page (pdftk's `burst`, poppler's `pdfseparate`).
    // `--pages` without `--every` cuts at the selection's own commas, which is RFC
    // 0002 section 6.1's `--pages 1-3,7-end` writing two files.
    let pieces = match (every, at_bookmarks, arguments.value(&["--pages"])) {
        (Some(_), true, _) => {
            return Err(Failure::Usage(
                "--every and --at-bookmarks are two different places to cut".to_owned(),
            ));
        }
        (_, true, _) => Pieces::AtBookmarks(depth),
        (Some(every), false, _) => Pieces::Every(every),
        (None, false, Some(_)) => Pieces::Groups,
        (None, false, None) => Pieces::EachPage,
    };
    Ok(Plan::Split(SplitPlan {
        source: 0,
        pages,
        pieces,
        names,
    }))
}

/// `range<sep>position`, split at the **last** separator so a range may contain one.
fn at_position<'a>(
    value: &'a str,
    separator: char,
    flag: &str,
) -> Result<(&'a str, usize), Failure> {
    let (pages, position) = value.rsplit_once(separator).ok_or_else(|| {
        Failure::Usage(format!(
            "{flag} {value:?}: takes a range and a position, as 5{separator}1"
        ))
    })?;
    let position = position
        .parse::<usize>()
        .map_err(|error| Failure::Usage(format!("{flag} {value:?}: {position:?}: {error}")))?;
    Ok((pages, position))
}

/// `[+|-]angle:range` — qpdf's spelling, and RFC 0002 section 6.2's.
///
/// A sign makes the angle relative to the page's effective §7.7.3.3 rotation; no sign makes it
/// absolute. The split is at the **first** colon, because the range after it may hold colons of
/// its own (`:odd`).
fn rotation(value: &str) -> Result<Edit, Failure> {
    let (angle, range) = value.split_once(':').ok_or_else(|| {
        Failure::Usage(format!(
            "--rotate {value:?}: takes an angle and a range, as +90:1-end"
        ))
    })?;
    let relative = angle.starts_with('+') || angle.starts_with('-');
    let degrees = angle
        .parse::<i64>()
        .map_err(|error| Failure::Usage(format!("--rotate {value:?}: {angle:?}: {error}")))?;
    Ok(Edit::Rotate {
        angle: if relative {
            Angle::Relative(degrees)
        } else {
            Angle::Absolute(degrees)
        },
        pages: selection(range, "--rotate")?,
    })
}

/// `merge`: one input per positional argument, in the order their pages appear.
fn merge_plan(arguments: &Arguments, names: Pattern) -> Result<MergePlan, Failure> {
    if arguments.value(&["--pages"]).is_some() {
        return Err(Failure::Usage(
            "merge takes a range per input, as file.pdf:1-5, rather than one --pages for all of \
             them"
                .to_owned(),
        ));
    }
    if arguments.positional.is_empty() {
        return Err(Failure::Usage(
            "merge needs at least one input file".to_owned(),
        ));
    }
    let mut inputs = Vec::new();
    for (source, spec) in arguments.positional.iter().enumerate() {
        let (_, selection) = arguments.input(spec);
        inputs.push(Input {
            source,
            pages: selection.unwrap_or_else(Selection::all),
        });
    }
    Ok(MergePlan {
        inputs,
        collate: arguments.switch("--collate"),
        information: information_entries(arguments)?,
        names,
    })
}

/// `--info Key=value`, repeated: §14.3.3's entries the merged document states.
///
/// **Never derived from the inputs**, which is the merge's own rule (ADR 0821 section 9) and
/// `doc/questions/A55`'s: the entries a merged document states are the operator's statement
/// about a document no producer wrote, and stating none leaves it with no `/Info` at all. A key
/// outside Table 349, or a value the table's type refuses, is an error naming both rather than a
/// quietly dropped flag. `--info Key=` with nothing after the `=` states no entry and removes
/// none, because a merged document begins with none to remove.
fn information_entries(arguments: &Arguments) -> Result<Vec<InfoEntry>, Failure> {
    let mut out = Vec::new();
    for text in arguments.every("--info") {
        let Some((key, value)) = text.split_once('=') else {
            return Err(Failure::Usage(format!(
                "--info takes Key=value, one of §14.3.3's Table 349 keys ({}), and {text:?} has                  no =",
                INFORMATION_KEYS.join(", ")
            )));
        };
        if value.is_empty() {
            continue;
        }
        out.push(InfoEntry {
            key: key.to_owned(),
            value: Some(value.to_owned()),
        });
    }
    Ok(out)
}

/// The files the plan reads, opened into [`pdf_transform::Source`]s.
///
/// **One `--password-fd` opens one document**, which is `pdf_syntax::Secret`'s own rule: it is
/// deliberately not `Clone`, because "\[a] copy is a second buffer to clear and a second lifetime
/// to reason about". So a merge of more than one input with a password is a usage error rather
/// than a password quietly used for a file it was not typed for; a per-input fd is what would
/// lift it and nobody has asked for one.
///
/// `archive` may be given a list instead (`doc/questions/A2797`), which is tried on its one
/// document and is no second way to say one password: the two together are a usage error, because
/// which of them is asked first would be a rule to remember.
fn open_inputs(
    io: &mut dyn World,
    arguments: &Arguments,
    job: &Job,
) -> Result<Vec<Source>, Failure> {
    let wanted = if matches!(job, Job::Seam(Plan::Merge(_))) {
        arguments.positional.len()
    } else {
        1
    };
    if arguments.positional.len() != wanted {
        return Err(Failure::Usage(format!(
            "exactly {wanted} input file(s), and {} were given",
            arguments.positional.len()
        )));
    }
    let mut password = handed_over(io, arguments, "--password-fd", "--password-file")?;
    if password.is_some() && wanted > 1 {
        return Err(Failure::Usage(
            "--password-fd and --password-file open one document, and this merge reads several; a \
             password is one file's"
                .to_owned(),
        ));
    }
    let mut list = arguments.value(&["--password-list"]).map(PathBuf::from);
    if password.is_some() && list.is_some() {
        return Err(Failure::Usage(
            "--password-fd or --password-file, and --password-list: a document is opened with one password or tried \
             with a list, not both; put the one in the list"
                .to_owned(),
        ));
    }
    let mut sources = Vec::with_capacity(wanted);
    for spec in &arguments.positional {
        let (path, _) = arguments.input(spec);
        // On disk rather than read whole: ADR 0809's window, so that a merge of six-gigabyte
        // inputs costs each one's trailer, table and selected pages rather than its bytes.
        let bytes = io
            .document(&path)
            .map_err(|error| Failure::Unreadable(path.clone(), error))?;
        sources.push(match (password.take(), list.take()) {
            (Some(password), _) => Source::with_password(bytes, password),
            (None, Some(named)) => Source::with_passwords(bytes, password_list_from(io, named)?),
            (None, None) => asked_to_open(io, &path, &bytes)?,
        });
    }
    Ok(sources)
}

/// The source `bytes` are, and where they need a password and a person is at a terminal, the one that
/// person types, asked for three times at most (ADR 11063). Where nobody is there, or none of the
/// three opened it, the run says that a password is needed, as it does for a script.
fn asked_to_open(
    io: &mut dyn World,
    path: &Path,
    bytes: &pdf_syntax::FileBytes,
) -> Result<Source, Failure> {
    let limits = Budget::default().limits;
    let locked = |source: &Source| {
        matches!(
            source.document(limits),
            Err(Refusal::PasswordRequired { .. })
        )
    };
    let source = Source::new(bytes.clone());
    if !io.is_terminal() || !locked(&source) {
        return Ok(source);
    }
    for _ in 0..terminal_password::ATTEMPTS {
        let Some(typed) = typed(io, &AskedFor::ToOpen(path.to_owned()))? else {
            break;
        };
        let source = Source::with_password(bytes.clone(), typed);
        if !locked(&source) {
            return Ok(source);
        }
        errln!(io, "This password does not open it.");
    }
    Ok(source)
}

/// What a person typed for `which`; `None` where nobody is there or they would not say.
fn typed(io: &mut dyn World, which: &AskedFor) -> Result<Option<Secret>, Failure> {
    io.ask_for_password(which)
        .map(|typed| typed.map(Secret::from))
        .map_err(|error| Failure::Answer(error.to_string()))
}

/// `attachments`: exactly one of its five actions, from the flags.
fn attachments_action(
    io: &mut dyn World,
    arguments: &Arguments,
    output: Option<&str>,
) -> Result<Action, Failure> {
    Ok(
        match (
            arguments.switch("--list"),
            arguments.switch("--save-all"),
            arguments.value(&["--save"]),
            arguments.value(&["--attach"]),
            arguments.value(&["--remove"]),
        ) {
            (true, false, None, None, None) => Action::List,
            (false, true, None, None, None) => Action::SaveAll {
                names: directory_or_pattern(output, "--save-all")?,
            },
            (false, false, Some(name), None, None) => Action::Save {
                name: name.to_owned(),
                names: directory_or_pattern(output, "--save")?,
            },
            (false, false, None, Some(file), None) => attach_action(io, arguments, output, file)?,
            (false, false, None, None, Some(name)) => Action::Remove {
                name: name.to_owned(),
                names: output
                    .ok_or_else(|| Failure::Usage("--remove needs -o <name>".to_owned()))?
                    .parse()
                    .map_err(|error| Failure::Usage(format!("-o: {error}")))?,
            },
            _ => {
                return Err(Failure::Usage(
                    "attachments takes exactly one of --list, --save-all, --save <name>, \
                 --attach <file>, --remove <name>"
                        .to_owned(),
                ));
            }
        },
    )
}

/// `--attach <file>`: the file read, its filing name decided, the date read where given.
fn attach_action(
    io: &mut dyn World,

    arguments: &Arguments,
    output: Option<&str>,
    file: &str,
) -> Result<Action, Failure> {
    let names = |what: &str| -> Result<Pattern, Failure> {
        output
            .ok_or_else(|| Failure::Usage(format!("{what} needs -o <name>")))?
            .parse()
            .map_err(|error| Failure::Usage(format!("-o: {error}")))
    };
    let path = PathBuf::from(file);
    // The payload is *attached*, so every byte of it is written into the document: read whole,
    // with the room asked for first, rather than opened on disk.
    let bytes = io
        .read(&path, Reading::Whole)
        .map_err(|error| Failure::Unreadable(path.clone(), error))?;
    // The filing name is the file's own unless `--name` says otherwise, and
    // it has to be a name: a path with no final component names nothing.
    let name = match arguments.value(&["--name"]) {
        Some(name) if !name.is_empty() => name.to_owned(),
        Some(_) => return Err(Failure::Usage("--name is empty".to_owned())),
        None => path
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned)
            .ok_or_else(|| {
                Failure::Usage(format!(
                    "--attach {file:?} has no file name to file it under; \
                     give one with --name"
                ))
            })?,
    };
    let date = arguments
        .value(&["--date"])
        .map(|text| {
            parse_iso_8601(text).ok_or_else(|| {
                Failure::Usage(format!(
                    "--date takes YYYY-MM-DDTHH:MM:SS with an optional Z or \
                     ±HH:MM, not {text:?}"
                ))
            })
        })
        .transpose()?;
    let on_page = match arguments.parsed::<usize>(&["--to-page"])? {
        None => {
            for flag in ["--rect", "--icon", "--lang"] {
                if arguments.value(&[flag]).is_some() {
                    return Err(Failure::Usage(format!(
                        "{flag} places an annotation, which needs --to-page <n>"
                    )));
                }
            }
            None
        }
        Some(0) => return Err(Failure::Usage("--to-page counts from 1".to_owned())),
        Some(page) => Some(OnPage {
            page,
            rect: arguments.value(&["--rect"]).map(parse_rect).transpose()?,
            icon: match arguments.value(&["--icon"]) {
                None => None,
                Some(icon) if OnPage::ICONS.contains(&icon) => Some(icon.to_owned()),
                Some(other) => {
                    return Err(Failure::Usage(format!(
                        "--icon takes Graph, PushPin, Paperclip or Tag, not {other:?}"
                    )));
                }
            },
            language: arguments.value(&["--lang"]).map(str::to_owned),
        }),
    };
    Ok(Action::Attach {
        payload: Payload::new(bytes),
        name,
        description: arguments.value(&["--description"]).map(str::to_owned),
        date,
        names: names("--attach")?,
        on_page,
    })
}

/// `--rect 'x y w h'`: the annotation's lower-left corner and its size, in user-space units,
/// separated by spaces or commas — Table 166's `/Rect` is `[x0 y0 x1 y1]`, and a person states
/// a box by where it is and how big.
fn parse_rect(text: &str) -> Result<[f32; 4], Failure> {
    let bad = || {
        Failure::Usage(format!(
            "--rect takes 'x y w h' in page units, not {text:?}"
        ))
    };
    let fields: Vec<f32> = text
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|field| !field.is_empty())
        .map(|field| field.parse::<f32>().map_err(|_error| bad()))
        .collect::<Result<_, _>>()?;
    let [x, y, w, h] = fields[..] else {
        return Err(bad());
    };
    if !(x.is_finite() && y.is_finite() && w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite()) {
        return Err(bad());
    }
    Ok([x, y, x + w, y + h])
}

/// `--format png|jpeg|ppm|pgm`, PNG where nothing is said, and `--quality` for the one lossy one.
///
/// JPEG only where the word asks for it: nothing is re-encoded unless a format is explicitly
/// requested (`doc/questions/A01`), and `--quality` without `--format jpeg` is a usage error
/// rather than a setting nothing reads.
fn image_format(arguments: &Arguments) -> Result<ImageFormat, Failure> {
    let format = match arguments.value(&["--format"]) {
        None => ImageFormat::Png,
        Some(word) => ImageFormat::parse(word).ok_or_else(|| {
            Failure::Usage(format!(
                "--format takes png, jpeg, ppm or pgm, not {word:?}"
            ))
        })?,
    };
    match (format, arguments.parsed::<u8>(&["--quality"])?) {
        (_, None) => Ok(format),
        (ImageFormat::Jpeg { .. }, Some(quality)) if (1..=100).contains(&quality) => {
            Ok(ImageFormat::Jpeg { quality })
        }
        (ImageFormat::Jpeg { .. }, Some(quality)) => Err(Failure::Usage(format!(
            "--quality {quality}: a JPEG quality is 1 to 100"
        ))),
        (_, Some(_)) => Err(Failure::Usage(
            "--quality is JPEG's, and only --format jpeg reads it".to_owned(),
        )),
    }
}

/// `--scale-to WxH` or `--scale-to N`.
fn sizing_from(text: &str) -> Result<Sizing, Failure> {
    let bad = || Failure::Usage(format!("--scale-to takes N or WxH, not {text:?}"));
    if let Some((width, height)) = text.split_once('x') {
        let width: u32 = width.parse().map_err(|_error| bad())?;
        let height: u32 = height.parse().map_err(|_error| bad())?;
        if width == 0 || height == 0 {
            return Err(bad());
        }
        return Ok(Sizing::Within { width, height });
    }
    let longest: u32 = text.parse().map_err(|_error| bad())?;
    if longest == 0 {
        return Err(bad());
    }
    Ok(Sizing::Longest(longest))
}

/// `-o dir/` becomes `dir/%t`, and anything else is the pattern it says.
fn directory_or_pattern(output: Option<&str>, what: &str) -> Result<Pattern, Failure> {
    let output = output.ok_or_else(|| Failure::Usage(format!("{what} needs -o <name>")))?;
    let pattern = if output.ends_with('/') {
        format!("{output}%t")
    } else {
        output.to_owned()
    };
    pattern
        .parse()
        .map_err(|error| Failure::Usage(format!("-o: {error}")))
}

/// §7.6.4's protection over whatever whole file the verb writes, from the two descriptor flags.
///
/// **There is no `--encrypt-owner`, for the reason there is no `--password`**: argv is public,
/// and a password on a command line is in every process listing and every shell history. The
/// flags name a descriptor and this reads one line from it, exactly as `--password-fd` does.
///
/// **Every permission is granted, and that is a decision rather than a gap.** `CLAUDE.md`
/// principle 3 makes a document's restrictions the reader's to set and ranks them low; a program
/// encrypting a file on somebody's behalf has no business withholding from its next reader what
/// the person running it did not ask to withhold. Table 22's seven bits are
/// `pdf_transform::Access`, so a caller of the library can state them; a flag that spells them
/// on a command line is a separate argument nobody has made.
fn protection(
    io: &mut dyn World,
    arguments: &Arguments,
    job: &Job,
) -> Result<Option<Protect>, Failure> {
    let owner = handed_over(io, arguments, "--encrypt-owner-fd", "--encrypt-owner-file")?;
    let user = handed_over(io, arguments, "--encrypt-user-fd", "--encrypt-user-file")?;
    if let Job::Seam(Plan::Protect(plan)) = job {
        return new_passwords(io, arguments, &plan.lock, user, owner);
    }
    if owner.is_none() && user.is_none() {
        return Ok(None);
    }
    // The verbs that write a whole file are the ones the serializer writes for; every other verb
    // produces a PNG, a listing or an appended update, none of which an encryption dictionary
    // belongs in. A flag that was silently ignored would be worse than one refused.
    if !matches!(
        job,
        Job::Seam(
            Plan::Split(_)
                | Plan::Merge(_)
                | Plan::Pages(_)
                | Plan::Optimize(_)
                | Plan::Smaller(_)
                | Plan::Redact(_)
                | Plan::BlackOut(_)
                | Plan::Repair(_)
        )
    ) {
        return Err(Failure::Usage(
            "--encrypt-owner-fd, --encrypt-user-fd and their -file forms apply to split, merge, \
             pages, optimize, redact and repair, and to protect: the verbs that write a whole file"
                .to_owned(),
        ));
    }
    Ok(Some(Protect {
        // §7.6.4.1: the empty string is the default user password, which every reader tries
        // first, so a file given only an owner password opens without a prompt.
        user_password: user.unwrap_or_default(),
        owner_password: owner.unwrap_or_default(),
        access: Access::ALL,
        encrypt_metadata: true,
    }))
}

/// `protect`'s passwords: handed over, or typed twice by a person at a terminal, who hears how long
/// guessing takes (ADRs 11063, 11372).
fn new_passwords(
    io: &mut dyn World,
    arguments: &Arguments,
    lock: &Lock,
    user: Option<Secret>,
    owner: Option<Secret>,
) -> Result<Option<Protect>, Failure> {
    // [`lock`] refused a password beside the people, and read their `--forbid`s.
    if matches!(lock, Lock::For(_)) {
        return Ok(None);
    }
    let forbidden = match arguments.every("--forbid")[..] {
        [] => None,
        [forbidden] => Some(forbidden),
        _ => {
            return Err(Failure::Usage(
                "--forbid is given more than once, and a copy with a password takes one list"
                    .to_owned(),
            ));
        }
    };
    let second = owner.is_some() || arguments.switch("--owner");
    if *lock == Lock::Removed {
        if user.is_some() || second || forbidden.is_some() {
            return Err(Failure::Usage(
                "--none writes a copy without a password, so it takes no new one and forbids nothing"
                    .to_owned(),
            ));
        }
        return Ok(None);
    }
    if forbidden.is_some() && !second {
        return Err(Failure::Usage(
            "--forbid asks something of whoever opens the copy with the first password, and only a \
             second one, --owner, lets anybody do it after all"
                .to_owned(),
        ));
    }
    let access = Withheld::access(&forbidden.map(withheld).transpose()?.unwrap_or_default());
    let user_password = match user {
        Some(user) => user,
        None => chosen(
            io,
            [&AskedFor::New, &AskedFor::NewAgain],
            ("new", "user"),
            "",
        )?,
    };
    let owner_password = match owner {
        Some(owner) => owner,
        None if second => chosen(
            io,
            [&AskedFor::Second, &AskedFor::SecondAgain],
            ("second", "owner"),
            user_password.reveal(),
        )?,
        None => Secret::new(),
    };
    Ok(Some(Protect {
        user_password,
        owner_password,
        access,
        encrypt_metadata: true,
    }))
}

/// A password a person chooses, typed twice, three times at most; `other` is one it may not be.
fn chosen(
    io: &mut dyn World,
    [first, again]: [&AskedFor; 2],
    (which, flag): (&'static str, &'static str),
    other: &str,
) -> Result<Secret, Failure> {
    use pdf_transform::{guessing, protect};
    for _ in 0..terminal_password::ATTEMPTS {
        let Some(password) = typed(io, first)? else {
            break;
        };
        let why_not = if password.reveal() == other && !other.is_empty() {
            Some(protect::SAME)
        } else {
            protect::why_not(password.reveal())
        };
        if let Some(why_not) = why_not {
            errln!(io, "{why_not}");
            continue;
        }
        errln!(io, "{}", guessing::sentence(password.reveal()));
        if let Some(beware) = protect::beware(password.reveal()) {
            errln!(io, "{beware}");
        }
        let Some(repeated) = typed(io, again)? else {
            break;
        };
        if repeated.reveal() == password.reveal() {
            return Ok(password);
        }
        errln!(io, "{}", protect::DIFFERENT);
    }
    Err(Failure::NoNewPassword(which, flag))
}

/// The password a script handed over by the descriptor `by_number` or the file `by_name`, of which it
/// may name one.
fn handed_over(
    io: &mut dyn World,
    arguments: &Arguments,
    by_number: &'static str,
    by_name: &'static str,
) -> Result<Option<Secret>, Failure> {
    let number = arguments.parsed::<u32>(&[by_number])?;
    match (number, arguments.value(&[by_name])) {
        (Some(_), Some(_)) => Err(Failure::Usage(format!(
            "{by_number} and {by_name} both hand over one password; name one of them"
        ))),
        (Some(number), None) => password_from(io, number).map(Some),
        (None, Some(named)) => {
            let named = PathBuf::from(named);
            io.read(&named, Reading::Bytes)
                .and_then(terminal_password::from_bytes)
                .map(Some)
                .map_err(|because| Failure::PasswordFile {
                    flag: by_name,
                    named,
                    because,
                })
        }
        (None, None) => Ok(None),
    }
}

/// One line from an open descriptor, without its line ending — what a script hands over.
fn password_from(io: &mut dyn World, fd: u32) -> Result<Secret, Failure> {
    io.password(fd)
        .map(Secret::from)
        .map_err(|error| Failure::Password(fd, error))
}

/// The list of passwords `named` holds.
fn password_list_from(io: &mut dyn World, named: PathBuf) -> Result<PasswordList, Failure> {
    let read = io
        .password_list(&named)
        .map_err(|error| (format!("cannot be read ({error})"), true))
        .and_then(|bytes| PasswordList::read(bytes).map_err(|error| (error.to_string(), false)));
    read.map_err(|(because, unread)| Failure::PasswordList {
        named,
        because,
        unread,
    })
}

/// What `protect` found when it opened its copy again.
fn print_who_can_open_it(io: &mut dyn World, report: &Report) {
    for output in &report.outputs {
        let pdf_transform::Origin::Protected { opens_for, .. } = &output.origin else {
            continue;
        };
        let name = &output.name;
        match opens_for {
            OpensFor::ThePassword => errln!(
                io,
                "{name}: opened again with the password, and not without it. Nobody can open this \
                 copy without it. We cannot either."
            ),
            OpensFor::Anybody => errln!(
                io,
                "{name}: opened again without a password. Anybody can open this copy."
            ),
            OpensFor::People(people) => {
                errln!(
                    io,
                    "{name}: opened again, and not without a key. Only these people can open this \
                     copy, each with the key that belongs to their certificate. We cannot either."
                );
                for Allowed { person, withheld } in people {
                    let by = match person.made_out_by() {
                        by if by == person.name() => "made out by nobody else".to_owned(),
                        by => format!("made out by {by}"),
                    };
                    let asked = if withheld.is_empty() {
                        "may do everything".to_owned()
                    } else {
                        let words: Vec<_> = withheld.iter().map(|one| one.word()).collect();
                        format!("asked not to: {}", words.join(", "))
                    };
                    errln!(io, "  {} (certificate {by}): {asked}", person.name());
                }
                errln!(
                    io,
                    "Nobody has checked that a certificate belongs to the person it names. Be sure \
                     that each came from them."
                );
            }
        }
    }
}

/// A repair's account on stderr, where stdout carries the copy: what a file lost is for a person
/// whichever way the copy goes.
fn say_the_repair(io: &mut dyn World, report: &Report) {
    for listed in &report.listed {
        if let Listed::Repair(account) = listed {
            for line in account.lines() {
                errln!(io, "{line}");
            }
        }
    }
}

/// A listing on stdout, one line per entry, for a person; `--report=json` is for a program.
fn print_listing(io: &mut dyn World, report: &Report) {
    for listed in &report.listed {
        match listed {
            Listed::Weighing(weighing) => {
                for line in weighing.lines() {
                    outln!(io, "{line}");
                }
            }
            Listed::Repair(account) => {
                for line in account.lines() {
                    outln!(io, "{line}");
                }
            }
            Listed::Image(image) => outln!(
                io,
                "page {}\t{}x{}\t{} bpc\t{}\t{}{}{}",
                image.page,
                image.width,
                image.height,
                image
                    .bits_per_component
                    .map_or_else(|| "?".to_owned(), |bits| bits.to_string()),
                image.colour_space.as_deref().unwrap_or("-"),
                if image.filters.is_empty() {
                    "raw".to_owned()
                } else {
                    image.filters.join("+")
                },
                if image.stencil { "\tstencil" } else { "" },
                if image.masked { "\tmasked" } else { "" },
            ),
            Listed::Attachment(file) => outln!(
                io,
                "{}\t{}\t{}\t{}",
                file.name,
                file.file_name.as_deref().unwrap_or("-"),
                file.size
                    .map_or_else(|| "?".to_owned(), |size| size.to_string()),
                file.media_type.as_deref().unwrap_or("-"),
            ),
        }
    }
}

/// Sinks for `-o -`: the one output goes to stdout, and a second is an error.
#[derive(Debug, Default)]
struct StdoutSinks {
    /// Whether stdout has been handed out already.
    taken: Mutex<bool>,
}

impl Sinks for StdoutSinks {
    fn open(&self, _name: &str) -> std::io::Result<Box<dyn Write + Send + '_>> {
        let mut taken = self
            .taken
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *taken {
            return Err(std::io::Error::other(
                "only one output can be written to stdout",
            ));
        }
        *taken = true;
        // The handle rather than its lock: `StdoutLock` is not `Send`, and the one writer a
        // verb opens here may be written from a worker thread.
        Ok(Box::new(std::io::stdout()))
    }
}

/// What the tool takes, printed by `--help` on stdout and above a usage error on stderr — one
/// text, so the two say the same words.
const USAGE: &str = "\
usage: quorra-transform <verb> <file.pdf> [options] -o <name>

verbs:
  render       pages to raster images        -o 'page-%d.png' | -o -
  images       the images the pages embed     -o 'img-%d.png' | --list
  split        one document into many        -o 'page-%d.pdf'
  merge        several documents into one    a.pdf b.pdf [--collate] -o out.pdf
  pages        one document's pages edited   --delete | --rotate | --move | --insert
  optimize     one document rewritten smaller, losslessly   -o out.pdf | --what
  redact       one document's /Redact annotations applied (ISO 32000-2 §12.5.6.23):
               the marked content removed from the content stream and the annotations
               taken away, written as a new file   -o out.pdf
               --image-samples <n>   the most samples (pixels times channels) a JPEG 2000
                                     image is decoded to at full resolution; default
                                     67108864, the viewer's own. A larger one is refused,
                                     never reduced, since its grid is written back
               --black-out           paint the colour each mark states over its emptied
                                     place, black where it states none, and look for the
                                     words that went in the new file: a line for each page
                                     and for each place one still stands in
               --partial-output      where a page is refused, write the rest anyway, named
                                     out.NOT-FULLY-REDACTED.pdf: the refused pages keep
                                     their content under unapplied /Redact covers. Without
                                     it a refused page writes no file at all
  repair       a damaged document saved whole, and what was lost said   -o out.pdf | --check
  clean        one document without what it still says of its past   -o out.pdf
  protect      a copy that opens only with a password, or only for certain people, or one that
               needs neither   -o out.pdf
  archive      one document converted to ISO 19005 (PDF/A)   --to <target> -o out.pdf
  attachments  embedded files (ISO 32000-2 §7.11.4), from the name tree, every page's file
               attachment annotations, and the /AF (§14.13) of the document, its pages,
               annotations, forms, images, marked content and structure elements
               --list | --save-all -o dir/ | --save <name> -o <file>
               --attach <file> -o out.pdf   the file added to the document's name tree by
                                            §7.5.6's incremental update: the input's bytes,
                                            byte for byte, and the new objects after them
               --remove <name> -o out.pdf   the file taken out of the name tree by the same
                                            update; its objects are marked free, never erased

render:
  --pages <selection>   which pages (default: all)
  --dpi <n>             dots per inch, 72 units to the inch (default 150)
  --scale-to <N|WxH>    fit the longer side to N pixels, or the page inside WxH
  --format <form>       png (default), jpeg, ppm or pgm. PPM is binary RGB with no alpha;
                        PGM the grey of the RGB by ISO 32000-2 §10.4.2.2's rule, 0.3 R +
                        0.59 G + 0.11 B; JPEG is baseline (§7.4.8) and lossy, encoded in the
                        confined worker, and only ever written where it is asked for
  --quality <n>         JPEG's quality, 1 to 100 (default 90); --format jpeg only
  --max-pixels <n>      refuse a page larger than this (default 2^28)
  --page-box <box>      media, crop, bleed, trim or art (§7.7.3.3): the box is the raster's
                        extent and its clip; default is the viewer's own display boundary,
                        the crop box unless §12.2's /ViewArea names another
  --no-annotations      the page contents alone, without §12.5.3's annotation pass
images:

  --pages <selection>   which pages to look on (default: all)
  --min-pixels <n>      leave out images with fewer samples
  --list                inventory only; nothing decoded, nothing written
  --native              the embedded stream as it is where it is a file on its own: DCT as
                        .jpg, JPX as .jp2, the rest decoded to PNG (JBIG2 and CCITT say so);
                        the extension is appended to the name, so -o 'img-%d'. A native
                        JPEG is the JPEG: its /Decode is not in it, and its mask is
                        written beside it as <name>.mask.png
  --no-mask             the image with no mask applied, and its mask beside it as
                        <name>.mask.png — an 8-bit grey PNG on the mask's own grid whose
                        value is the opacity it gives the image
  --format <form>       the file form of every image that is decoded: png (default), jpeg,
                        ppm, or pgm by §10.4.2.2's rule over the decoded RGB, whatever the
                        image's own colour space; a native stream is never converted. A
                        netpbm file has no alpha, so the mask goes beside it as
                        <name>.mask.pgm; beside a JPEG it is <name>.mask.png
  --quality <n>         JPEG's quality, 1 to 100 (default 90); --format jpeg only
  every image is decoded to PNG with its mask in the alpha; an XObject once, an inline
  image (BI … ID … EI) at every placement
split:
  --pages <selection>   which pages (default: all), and without --every the selection's own
                        commas are where the cuts are: --pages 1-3,7-end writes two files
  --every <n>           pieces of n pages; --every 1 is one file per page, the default
  --at-bookmarks[=n]    a piece begins at every page a §12.3.3 outline item at level n or
                        shallower lands on (default 1, the top-level items), and runs to the
                        next such page; the pages before the first one are a piece with no
                        title. %t in the output name is that item's /Title
  each piece is a new document: the source's page objects, their whole object closure and
  their content streams carried byte for byte, under a new one-level page tree and a new
  catalog. §7.7.3.4's inherited /Resources, /MediaBox, /CropBox and /Rotate are written onto
  each page, because the ancestors that carried them are not coming along. A reference to a
  page outside the piece becomes §7.3.10's null and is reported (exit 3). Carried and cut to
  the piece: §14.7's structure tree, §12.3.3's outline, §12.4.2's page labels (recomputed —
  a label is a position) and §12.3.2.4's named destinations that resolve inside it. /Metadata
  and the rest are **not** carried and every one the document states is named in a warning.
  A piece of an encrypted document is not encrypted, and says so.

merge:
  a.pdf b.pdf …         the inputs, in the order their pages appear; a range per input, as
                        a.pdf:1-5 or b.pdf:end-1, using the same grammar as --pages; the
                        colon is read so only here, and every other verb opens the whole name
  --collate             interleave the inputs a page at a time (pdftk's shuffle) instead of
                        concatenating them
  --info Key=value      one of §14.3.3's Table 349 entries the merged document states, repeat
                        for more: Title, Author, Subject, Keywords, Creator, Producer,
                        CreationDate, ModDate, Trapped. Nothing is taken from the inputs — the
                        merged document was made by no input's producer at no input's creation
                        time — so with no --info it states no /Info at all, which is what it did
                        before this flag existed. Where CreationDate, ModDate or Creator is
                        stated, §14.3.2's metadata stream is written beside the dictionary with
                        the same values, because §14.3.4 requires the two fully equivalent where
                        both are written
  the merged document is a new file: every page's object closure and content streams carried
  byte for byte under one page tree, with §7.7.3.4's inherited /Resources, /MediaBox, /CropBox
  and /Rotate written onto each page. What is reconciled, and where each choice comes from:
  §8.11's optional content groups and their initial states are unioned; §7.9.6's name trees
  are merged and a colliding key is renamed, with every /Dest and /GoTo naming a renamed
  destination rewritten to match; §12.3.3's outlines are spliced into one chain; §12.4.2's
  labels are written one entry per page; and §14.11.5's output intent goes onto each source's
  own pages where the sources disagree, which is the home the clause gives it. §12.7.4.2's
  fully qualified field names must not collide with a different /FT, /V or /DV — a merge that
  would write two such fields is refused by name (exit 4). A signature crosses without its /V
  (§12.8.1), the outline destinations that leave the merge become §7.3.10's null, and
  /Info and /Metadata are not carried and are named in a warning. §14.7's structure tree is
  carried: the elements the merged pages reach, under one root with the output's own
  §14.7.5.4 parent-tree keys, and a cross-source /ID collision is refused by name (exit 4).

pages:
  one input, one output, and every flag may repeat; the edits compose left to right over the
  running page list, so each range is read against the list as the edits before it left it
  --delete <selection>       take these pages out
  --rotate [+|-]angle:range  §7.7.3.3's /Rotate, a multiple of 90, clockwise when displayed:
                             90:1 sets page 1 to 90, +90:1-end turns every page a quarter
                             further than it is displayed now — the sign is what makes it
                             relative, and a relative angle composes with the rotation
                             §7.7.3.4 gives the page rather than with what it states itself
  --move <range>:<position>  move these pages so the first lands at that position,
                             counted from 1; one past the end appends
  --insert <range>@<position>  a second copy of these pages before that position. This
                             verb reads one file, so the range is this document's; another
                             file's pages are merge's. A page that appears twice is two page
                             objects (Table 31 gives a page one /Parent) with its content and
                             resources shared, and its annotations copied with it — a page
                             carrying a §12.7 widget is refused by name (exit 4), because a
                             field's fully qualified name is its identity (§12.7.4.2)
  the output is a new document on the same construction as merge, so the same reconciliations
  apply when a page leaves: a destination to a deleted page becomes §7.3.10's null (exit 3),
  §12.4.2's labels are written one entry per surviving page, and §12.3.3's outline, §7.9.6's
  name trees, §8.11's groups and §12.7's fields cross as they do there. §14.7's structure tree
  is carried by this verb as by the other two, pruned to the pages the output holds, with the
  parent-tree keys and each page's /StructParents restated as the output's own.

optimize:
  one input, one output, and nothing on the page changes. Four lossless passes, all on by
  default, each reported by --report=json with what it saved:
  --no-prune                 keep every object the file holds. By default an object no path
                             from §7.5.5's /Root reaches is not written, and neither is one
                             whose value is §7.3.10's null nor the object a stream stated its
                             /Length in — the writer re-derives /Length as a direct integer
  --object-streams <mode>    generate (default) or disable: §7.5.7's object streams, every
                             object the clause permits packed into a FlateDecode carrier.
                             Generating them makes the cross-reference section a §7.5.8
                             stream, because Table 18's type 2 entry is the only way to say
                             where a compressed object is, and raises the header to 1.5
  --recompress <mode>        all (default) or none: every stream decoded through the filters
                             this tree reads and re-encoded as one FlateDecode, kept only
                             where it is smaller. The decoded bytes are identical, so no mark
                             changes; an image codec stops the walk and its bytes are carried
                             inside the new outer filter
  --compression-level <n>    zlib's 0 to 9 (default 9)
  --linearize                write ISO 32000-2 Annex F's linearised file: the first page's
                             objects at the front, every other page's after it in page order,
                             the page offset and shared object hint tables and every other
                             table Table F.2 requires of this document. Object streams and
                             passwords compose with it; --object-streams disable writes its
                             two cross-reference sections in the form the input's last one
                             has, §7.5.4's table or §7.5.8's stream
  --what                     say what takes the room and write nothing: the shares of the
                             pictures, the fonts, the painting, the attached files and the
                             rest, the ten largest of each with their page, and what four
                             settings of --images, --paths shorten and --draw-heavy would give
  --shares-only              with --what: the shares and the ten largest alone, which is quick,
                             since no page's painting is read for it
  --draw-heavy[=<dots>]      a loss, off unless asked for: where the lines and areas of a page
                             take more than 200 kB, they are drawn as a picture at so many dots
                             an inch (default 200), if that takes less than half and the page
                             looks the same. Letters, photographs, links, fields, notes and
                             tags stay. The lines no longer stay sharp when enlarged, and cannot
                             be taken out or edited. Each heavy page is named on stderr, drawn
                             or not and why
  --paths shorten            a loss, off unless asked for: the numbers of lines and areas are
                             written with fewer digits, no point moved by more than 0.005 of a
                             point (two thousandths of a millimetre) on the page, however much
                             the drawing is enlarged there. Lines stay lines and sharp. A page
                             that would look different keeps its numbers and is named
  --images <settings>        losses, off unless asked for; one or more of these, with commas:
    downsample=<dots>        a picture with more dots an inch, where it stands largest on any
                             page, than above=<dots> (half as many again where unstated) is
                             brought to so many. Its colour space and its mask stay. One-bit
                             scans stay, and pictures with a colour key, mixed with their mask
                             or in a named ink, and any whose size on a page cannot be known.
                             Under --what: what this setting would give, and nothing written
    grey                     pictures in colour become grey; not in a file made for a press
    quality=<n>              an image of 8-bit grey
                             or RGB samples behind lossless filters is re-encoded as baseline
                             JPEG (§7.4.8) at quality n, 1 to 100, in the confined worker, and
                             replaces the producer's stream only where it is smaller. Indexed,
                             CMYK, stencil and colour-keyed images, and every image already
                             under a codec, are kept as written. The quality of what the other
                             two change, 80 where unstated
  --at-most <size>           no more than so much, 10MB or 800kB: without loss, else the first
                             that fits of --paths shorten and, with it, downsample=300, 200,
                             150 and 110. What was tried is said on stderr. Where none fits
                             nothing is written, and the exit status is 10
  Optimising an encrypted document produces an unencrypted one, and says so.

repair:
  everything of a damaged file that can still be reached, written as a new file. The new file is
  opened again and each of its pages drawn beside the damaged file's. What was put right, what
  is lost, and which pages are incomplete or empty is said on stdout. Nothing is made up: what
  cannot be read is left out and said. A file with no damage is said to be whole, and nothing
  is written.
  --check                    say all of it and write nothing; takes no -o
  --anyway                   write the copy even of a file with no damage
  Where the list of the pages is lost, the pages are written in the order they stand in the
  file, and the account says that this order is a guess. The other verbs refuse such a file.
  A repaired copy has no password; --encrypt-owner-fd and --encrypt-user-fd give it one. A
  signature no longer holds in the copy, and this is said. The exit status is 3 for a damaged
  file, under --check as well, and 4 where not one page is left.

clean:
  the document as it stands now, written as a new file with one end: no earlier state of it, no
  object nothing leads to, none of the private data programs leave for themselves (ISO 32000-2
  §14.5), and no small pictures of the pages. What stands on the pages crosses as it is. The copy
  is then opened again and looked through; what was to go and is still there is said in a line
  that begins with the words still there, and the exit status is 3.
  --without-notes            and without notes, marks, drawings, stamps and text boxes put on the
                             pages, with their replies
  --notes-into-pages         and with notes and fields as part of their page, which looks the same on
                             the screen and on paper: nobody can change, fill or answer them. The
                             words of a note that has to be opened are gone. What stays a note or a
                             field, and why, is said in lines that begin with the words still notes
                             or fields
  --without-who-and-when     and without the author, the programs and the dates: the title, the
                             subject and the keywords stay, and so does a claim to an ISO standard
  --without-hidden-layers    and without what is on layers that are off when the document is opened,
                             on the screen and on paper, and without their names
  --smaller-pictures         and with the pictures at 150 dots an inch where they have more
  A password stays, the same one. A signature no longer holds in the copy, and this is said.
  Attached files go along as they are, whatever they say of their own past.

protect:
  the document as it stands, written as a new file under a password (AES with 256 bits, ISO 32000-2
  §7.6.4). Nobody can open this copy without it. We cannot either. At a terminal the password is
  asked for twice and not shown; in a script it comes by --encrypt-user-fd or --encrypt-user-file,
  and without one the exit status is 8. The copy is opened again, with its password and without one,
  before the run says that it is written. A signature no longer holds in the copy, and this is said.
  --none                 a copy that needs no password, of a document that needs one
  --owner                a second password, which opens the copy with nothing held back; asked for as
                         the first is, or handed over by --encrypt-owner-fd or --encrypt-owner-file
  --forbid <list>        what the first password alone does not allow: print, copy, change, fill,
                         with commas between; needs the second password. Every program decides for
                         itself whether it keeps to this, and many let the reader switch it off
  --for <file>           a copy without a password, which only this person can open, with the key that
                         belongs to the certificate in the file (.cer, .crt, .pem, .p7b); given again
                         for each person more. They hand you the certificate; the key stays with them.
                         A --forbid after it is for this person alone. Whose certificate it is nobody
                         has checked, so be sure that it came from them
  --for-me <file>        your own certificate, so that you can open the copy too. Without it the run
                         warns that you may not be able to, and the exit status is 3

archive:
  --to <target>            2b, 2u, 2a (ISO 19005-2), 4, 4f, 4e (ISO 19005-4). Required: which
                           part and level a document has to reach is the one thing this program
                           cannot work out for you. Parts 1 and 3 are not targets and will not
                           become ones, because their text is not held and a requirement may not
                           be implemented from somebody else's reading of it
  --or-else-to <target>    the target to try where --to refuses the document, written only then:
                           `--to 2b --or-else-to 4` is one request, and the report and the
                           file's pdfaid:part say which part was written. Both refusing lists
                           each part's reasons and exits 4. Not with a configuration that
                           declares a tool, whose {target} is the first part's alone
  --show-changes           once the archive is written, draw each page of it and of the document
                           and say which look different, in how many places, how large the
                           largest is, and whether a loss in the report says so. A place is
                           different where a square of a point and a half is an eighth lighter
                           or darker on the whole, or one of three points has as much another
                           colour. The exit status is the archive's and does not change
  --authorise <what>       may repeat. What the conversion may throw away: image-smoothing turns
                           /Interpolate off, so a low-resolution image looks blockier;
                           metadata-property removes an XMP property whose own predefined schema
                           does not define the value it holds, naming each one and what it held;
                           annotation-printing gives an annotation that stated no flags the Print
                           bit ISO 19005 requires, so one whose appearance never printed now
                           prints; jpeg2000-colour-fallback keeps only the colour space
                           specification a JPEG 2000 image uses, so a processor that cannot use
                           that one falls back to a device space rather than to the producer's
                           next specification, no image sample being touched;
                           forbidden-annotation takes an annotation of a subtype ISO 19005 does
                           not admit off the page it was on, and with it the sound, movie,
                           rendition or 3D artwork it named and its own Contents description,
                           the report naming each and whether it drew anything — answer the site
                           with a preserve remedy in a --config file and its normal appearance
                           is kept on a page appended to the document instead;
                           encryption writes the document out with no encryption, which both
                           parts forbid outright: nothing in the document changes, every string
                           and stream having been decrypted when the source was opened, but the
                           archived copy is readable by anybody holding it and ISO 32000-2
                           §7.6.4.2's Table 22 permission flags stop being asserted — the report
                           and the output's own xmpMM:History name every flag the source stated;
                           signature-assertion lets a signed document be rewritten at all — a
                           signature covers the bytes of one file and a conversion moves every
                           one of them, so each signature field loses its value and keeps its
                           widget and appearance, and the report names each signature, its
                           signer, its time and what verifying it over the source found;
                           metadata-packet replaces a metadata stream's packet where this
                           program cannot read the one the file holds — it does not parse, it
                           states more than one rdf:RDF element, or it breaks the XMP data
                           model — so everything the producer recorded in it stops being
                           metadata, the report naming each stream and what its packet broke;
                           answer the site with a preserve remedy in a --config file and the
                           producer's own packet is laid out on a page appended to the document
                           instead.
                           Giving a word this program does not know prints every loss it can be
                           authorised, which is more than this paragraph names.
                           Anything not authorised stops the conversion instead of happening
                           quietly
  --output-intent-profile <file>
                           the ICC profile a PDF/A output intent added by this conversion names
                           as its destination profile. The default is one of the two profiles
                           this program ships, picked by the colour the document actually draws
                           in: the GRACoL 2006 CMYK profile where its unlicensed device colour
                           is CMYK and none of it is RGB, the sRGB profile otherwise. Supply
                           your own for a document produced for a particular press — which
                           press a document was made for is the one thing nobody but its owner
                           knows. Where the file already states an output intent of another
                           colour family, a CMYK profile supplied here becomes the DefaultCMYK
                           its DeviceCMYK is read through instead, recorded as your statement.
                           Supplied none, a part 4 file in that position is refused unless the
                           loss press-assumed is authorised (no shipped profile does), which writes
                           the GRACoL 2006 profile as that DefaultCMYK and names it in the report
                           and in the file's own xmpMM:History
                           The profile's own copyright tag is printed either way, because
                           embedding somebody's profile means shipping their terms with it.
                           This flag outranks a press the --config file names
  --no-substitute          a font the file renders and does not embed is refused by name instead
                           of being given a face: the one this viewer draws it from, where that
                           face's licence and form permit, or else one this program ships. Machines
                           with other fonts may so write other archives; --font names one face for
                           every machine. The default is to
                           substitute, because a PDF whose font is not embedded has no appearance
                           of its own — every reader picks a face at display time and they pick
                           different ones — so embedding one removes that indeterminacy, which is
                           what the format is for. The report names, per font, what was asked
                           for, what was embedded, and whether the face's own advances were used
                           or restated to the widths the file states; no glyph moves either way.
                           Batch archiving wants the default; a curator checking one document
                           may want the flag
  --cjk-pack <dir>         where the CJK pack is, the second download holding one program per
                           Adobe character collection (doc/cjk-pack.md); without it, the
                           directory cjk-pack beside this program. A composite font the file does
                           not embed whose descendant names Adobe-Japan1, -GB1, -CNS1, -Korea1 or
                           -KR is given a subset of that collection's program, named as the
                           machine-face loss; nothing is ever downloaded by this program
  --password-list <file>   passwords to try on a document that asks for one, a line each and in
                           order, after the empty one; - reads standard input. UTF-8, at most
                           1000 lines; a space or a # is part of a password. The report says
                           which line opened the document and never the password. A whole list
                           that opens nothing takes some four to ten seconds a document under
                           AES-256 (revision 6), and a tenth of a second under the older ones.
                           Not with --password-fd
  --lgc-pack <dir>         where the Latin-Greek-Cyrillic pack is, the download holding Noto Serif
                           and Noto Sans Mono (doc/lgc-pack.md); without it, the directory
                           lgc-pack beside this program. A serif or upright fixed-pitch font the
                           file does not embed that shows a character the shipped face lacks is
                           given that pack's face, named as the machine-face loss
  --font <base>=<path>     embed the font program in <path> for the /BaseFont <base>, instead of
                           one of the shipped faces. Repeatable, one per font; §9.9.2's six-letter
                           subset tag is passed over, so /ABCDEF+Garamond is named as Garamond.
                           This is the answer where no shipped face covers a document's
                           characters, and it is a statement you are making rather than a setting:
                           ISO 19005-2 section 6.2.11.4.1 admits only a program that may lawfully
                           be embedded for unlimited, universal rendering, and ISO 32000-2 §9.9.1
                           makes that a fact about a licence which nothing in a document or on a
                           disk states. So the report and the output's own xmpMM:History record
                           the face as the operator's. The program's advances are restated to the
                           widths the file already states, so no glyph moves; a face without a
                           glyph for every code the document shows is refused by name rather than
                           embedded with holes in it
  --resolve-external-data  a stream whose dictionary states F keeps its data in another file, and
                           both parts of ISO 19005 forbid that outright. With this flag the bytes
                           are read and written into the stream, its Filter and DecodeParms taken
                           from the FFilter and FDecodeParms that described them, so the archive
                           holds what the producer pointed at. Only a plain file name beside the
                           document itself is read — never ../, never an absolute path, and never
                           a URL, which would be a network request this program does not make.
                           Each name refused is printed. A stream stating the filter keys and no
                           F names no file at all: those keys describe filters for a file that is
                           not there, no reader consults them, and they are removed with no flag
  --remedy-sites           print every refusal site this target binds, with the remedy each one
                           admits, and stop. The list is generated from the same table the
                           converter decides from, so a site cannot exist undocumented and a
                           configuration naming one that does not exist is an error rather than
                           an ignored line. It ends with its own total, 'N of M sites not built
                           yet'; add --config <file> and it also names every answer that profile
                           gives which this version does not carry out, with a second total. That
                           second question needs no document: what a profile asks for and what
                           has code behind it are both properties of the profile and the target.
                           With --config <file> and no --to it prints all six targets' listings
                           and exits non-zero at the first the file does not read at
  --profile <name>         one of the remedy configurations this program ships, by name, in place
                           of --config: at-least-a-scan (convert whenever a mitigation exists,
                           keeping at least what a scan of the pages would keep, and more wherever
                           that costs nothing; as-if-printed still names it),
                           as-shown (lose only what this viewer's window would not have
                           shown of a page), refuse-any-loss, only-metadata-loss, keep-everything
                           derive-attachments, no-data-loss (no information lost: kept, else
                           stop; a presentation loss discarded and stated) and state-every-loss
                           (every loss taken stated). Each is a lower bound on what may be lost,
                           never an instruction to lose it (doc/profiles/)
  --config <file>          a remedy configuration: a refusal answered in advance, per site, so a
                           queue does not stop for a person (doc/rfc/0007). A site absent from
                           the file behaves exactly as without it, so installing one changes no
                           pipeline until it names a site. The remedy words are stop (the default
                           everywhere), discard, preserve, derive and supply; --remedy-sites says
                           which of them each site admits, and a site whose remedy this version
                           cannot carry out is named on stderr and stays refused. The file is
                           read at all six targets before any document is, and one that does not
                           read at a target is refused naming it (doc/rfc/0014 section 6).
                           A `derive` site names a program in a [tool.<name>] block and is
                           refused unless it names the site AND the tool. THE PROGRAM IS YOUR
                           CHOICE AND THE DOCUMENT IS NOT: this runs a program you chose, on a
                           document you did not write. No confinement is offered for it. This
                           program never starts it from inside the conversion — the conversion
                           returns the invocation as data and this program runs it between two
                           passes, so one command still does the whole thing. What a tool made is
                           reported per document in the words 'this is derived, not original',
                           with the tool, the program and a SHA-256 of what came back, and the
                           same is written into the file's own xmpMM:History.
                           A `supply` site states a fact the document does not — an attachment's
                           media type — which is recorded as the operator's in both places too.
                           doc/profiles/ ships eight configurations; derive-attachments.toml is the
                           worked example of a tool.
                           [profile] unopenable-source = \"envelope\" writes, at 4f alone, a
                           one-page archive that says what arrived and holds it, for a file whose
                           password nobody gave, one that is no PDF, and one without a page. Such a
                           document still needs a person, and the exit status is 5.
                           [profile] press = \"<file.icc>\" names your CMYK press once, for every
                           conversion that reads the file (a FOGRA profile from ECI, say): a
                           relative path is taken from the configuration file's own directory.
                           It stands in for the GRACoL 2006 profile this program ships, and
                           naming it takes the loss press-assumed, which no shipped profile does; a
                           file that names a press and answers that loss's site stop is refused. It
                           must be an output (prtr) ICC
                           profile over CMYK of an edition the target admits; the report and the
                           file's own xmpMM:History name it as your press, and its copyright tag
                           is printed before the run. --output-intent-profile outranks it
  --depart-from-the-standard
                           required before a configuration's departure is carried out: a departure
                           produces a file that does NOT conform, on purpose, and the intent to go
                           against the standard belongs at the call site rather than only in a
                           file that can be inherited or copied between teams
  --claim-conformance      a departed file keeps the PDF/A identification anyway. By default it is
                           left off, so the file does not claim what it has not earned; a
                           downstream validator fails it either way, and the only difference is
                           whether the file lied before it failed
  the document is validated against the target, one decision is taken per requirement it fails,
  and the rewrites those decisions call for are applied — then the output is validated again and
  is **not written** if it fails a requirement the source met. The report says, per document,
  what already conformed, what was changed and under which clause, what was refused and why, and
  which requirements the verdict does not cover; --report=json carries all of it. Adding an
  output intent is reported as what it is: it states an interpretation, so every device colour
  in the file afterwards means what that profile says it means to a conforming reader. A font
  the file does not embed is given one of the faces this program ships unless --no-substitute
  says otherwise or --font names a program of your own, and an embedded program whose stated
  advances disagree with its own font
  dictionary has the program's numbers restated, never the dictionary's — /Widths is what
  positions the glyphs. The structure tree, encryption, attachments, a composite font nothing
  embedded, and a page that draws a glyph its own program has not got are refused **by name**,
  with the clause they could not meet, and no file is written.
  doc/pdf-a-conversion-limits.md is the whole list.

attachments --attach:
  --name <name>         the name the file is filed under (default: the file's own name)
  --description <text>  Table 43's /Desc
  --date <iso-8601>     YYYY-MM-DDTHH:MM:SS[Z|±HH:MM] written as the file's creation and
                        modification date; none is written otherwise, so the same
                        attachment is the same bytes on every run
  --to-page <n>         filed by a §12.5.6.15 file attachment annotation on page n instead
                        of by the name tree; the icon is drawn by this tree's own artwork
  --rect 'x y w h'      the annotation's box in page units (default: a 20-unit square
                        20 units in from the crop box's upper-left corner)
  --icon <name>         Graph, PushPin (default), Paperclip or Tag — §12.5.6.15's four
  --lang <tag>          the language the description (or the file's name) is written in,
                        a BCP 47 tag such as en-US, stated on the annotation's element

options for every verb:
  --report=json         the report on stdout (not with -o -)
  --report=facts        optimize and archive: what the window of this program draws, one thing a line
                        with tabs between its words (not with -o -)
  --strict              exit 2 rather than 3 on a warning
  --quiet-warnings      exit 0 rather than 3 on a warning
  --password-fd <n>     read the password, one line, from descriptor n;
                        there is no --password, because argv is public
  --password-file <file>  read the password, one line, from a file. With neither, a person at a
                        terminal is asked, three times at most; a script never is, and ends
                        with status 8 where a document needs a password
  --encrypt-owner-fd <n>  encrypt the output (ISO 32000-2 §7.6.4, /V 5 /R 6) with the
  --encrypt-user-fd <n>   owner and user passwords read from those descriptors, or from the
  --encrypt-owner-file <file>, --encrypt-user-file <file>   files named;
                        split, merge, pages, optimize, redact, repair and protect only
  --in-process          parse the document in this process, unconfined, rather than in the
                        confined worker quorra-transform-worker (the default; ADR 2140)
  --replace-input       let -o name an input (the same file by any path or link), which is
                        otherwise a usage error; a name -o gives that is not an input is
                        replaced without asking
  --restrictions=LEVEL|OPERATION:LEVEL,...
                        whether what the document asserts over its reader — Table 22's /P bits,
                        §12.8.2.2's certification — is honoured, read as every window reads it:
                        one level for every operation, or operation:level pairs, a later one
                        replacing an earlier (copy:on,assemble:off). The verbs here ask copy
                        (images, attachments saved), modify (attachments added or removed,
                        redact), assemble (split, merge, pages, optimize, repair, clean,
                        archive) and print (render); a wrong word is named with the list. A level says what
                        happens where the document forbids it: off allows it anyway (the default:
                        the program is the reader's), on obeys the document and
                        refuses with exit 4, warn allows it and reports, ask puts
                        the question on stderr before anything is written and reads the answer
                        from the terminal, going on only on a yes, and with no terminal on
                        standard input it is unanswered and refuses with exit 4

arguments: -- ends the options, so a file whose name begins with - follows it; an input is a
  file, never standard input; a flag that takes one value is given it once
page selection (RFC 0002 section 4.2): 5  3-7  7-3  1-end  r1  r3-r1  a,b,c  x3-4  3-7:odd  @iv
  @{A-3}  @iv-@ix — parity is the page number's; a label is §12.4.2's, first match where the
  document repeats one
output names: %d ordinal (zero-padded to the count; %03d for a width), %p first source page,
  %l its label, %t a title (an embedded file's name); more than one output needs %d. A label
  or title in a name has /, \\, control and bidi-control characters and <>:\"|?* replaced by
  _, and the report says so.
  A name a label or a title fills never replaces a file: one that is taken is refused by name.
exit: 0 clean, 1 usage, 2 the file defeated this program, 3 written with warnings (an archive
  that took a named loss is one, each loss named on standard error), 4 refused by name with
  nothing written, 5 refused in part with files written, 6 this program could not run (no
  confined worker, a broker that stopped, no thread): the installation, not the document, 7 no
  such file or it cannot be read, 8 a password is needed, 10 nothing is as small as --at-most
";

#[cfg(test)]
mod tests {
    use super::USAGE;

    /// 2397-C10: the usage says what `--restrictions=ask` does — the question put on a terminal,
    /// and exit 4 where there is none ([`super::ask_before_the_operation`]).
    #[test]
    fn the_usage_says_what_ask_does() {
        let paragraph = USAGE
            .split("--restrictions=")
            .nth(1)
            .and_then(|rest| rest.split("\n\n").next())
            .unwrap_or_default();
        assert!(
            !paragraph.contains("nobody to ask"),
            "the usage denies the question the code asks: {paragraph}"
        );
        assert!(
            paragraph.contains("terminal") && paragraph.contains("exit 4"),
            "the usage names the terminal and the status without one: {paragraph}"
        );
    }

    /// 2397-C12: every example in this program's documentation runs this program.
    #[test]
    fn every_example_names_this_program() {
        let source = include_str!("quorra-transform.rs");
        let examples: Vec<&str> = source
            .lines()
            .skip_while(|line| *line != "//! ```sh")
            .skip(1)
            .take_while(|line| *line != "//! ```")
            .collect();
        assert!(!examples.is_empty(), "the documentation shows examples");
        for line in examples {
            assert!(
                line.starts_with("//! quorra-transform "),
                "an example runs another program: {line}"
            );
        }
    }
}
