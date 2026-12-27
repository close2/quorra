//! RFC 0017 section 4.2's command line: the options silent mode takes, and a stated status for the rest.

use std::num::NonZeroU64;
use std::time::Duration;

use pdf_model::restriction::Operation;
use print_windows::job::{
    DPI_RANGE, Level, PagesPerSheet, RASTER_REFUSES_NOTHING, Route, Scaling, Tray, TrayAsked,
    page_ranges, pages_per_sheet, paper_named, route_named, scaling_named, spool_size, tray_asked,
};
use print_windows::wait::DEFAULT_CEILING;
use print_windows::{Duplex, Paper};

/// The usage line, printed for `--help` and after a usage error.
pub(crate) const USAGE: &str = "usage: quorra-print [--printer NAME] [--choose] [--copies N] \
     [--collate] [--duplex none|long|short] [--pages 1-3,7] \
     [--paper A3|A4|A5|Letter|Legal|Tabloid|auto] [--tray auto|manual|cassette|tractor|sheet-feeder|NAME] \
     [--scale fit|actual|shrink] [--n-up 1|2|4] \
     [--dpi N] [--jpeg-passthrough] [--native-colour] [--restrictions LIST] [--wait[=SECONDS]] \
     [--max-spool SIZE] [--max-cpu-time SECONDS] [--no-fallback] [--raster] [--route auto|xps|gdi] [--password-stdin] [--confined|--unconfined] [--dry-run OUT] [--report text|json] \
     FILE.pdf...\n\
     SIZE is a number of bytes, or one followed by kB, MB, GB (powers of 1000) or KiB, MiB, GiB \
     (powers of 1024); the default is 512MB.\n\
     LIST is a LEVEL (off, warn, ask or on) for every operation and for losses, or comma-separated \
     OPERATION:LEVEL pairs and losses:LEVEL, the level for a page that would print without a \
     mark; with no level for losses a job without --choose refuses such a page.\n\
     On Windows each document is read in a confined worker unless --unconfined is given; \
     `quorra-print --install` lets the AppContainer of each worker in this folder run it, once \
     after each unpacking. --max-cpu-time is the processor time that worker may use over all its \
     threads; without it the time grows with the pages and their resolution.";

/// What the command line asked for.
#[derive(Debug, Default, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one flag RFC 0017 section 4.2's command line states, read once"
)]
pub(crate) struct Options {
    /// `--printer`: the queue; the default printer where absent.
    pub(crate) printer: Option<String>,
    /// `--copies`.
    pub(crate) copies: Option<u32>,
    /// `--duplex`.
    pub(crate) duplex: Option<Duplex>,
    /// `--pages`, one-based and inclusive as Table 147's `/PrintPageRange` is.
    pub(crate) pages: Option<Vec<(usize, usize)>>,
    /// `--paper`.
    pub(crate) paper: Option<Paper>,
    /// `--paper=auto`: each page on paper of its own size (ADR 4870).
    pub(crate) paper_by_page: bool,
    /// `--collate` (ADR 4870).
    pub(crate) collate: bool,
    /// `--tray`: one of the five (ADR 4870), or a tray of the queue's own (ADR 4949).
    pub(crate) tray: Option<TrayAsked>,
    /// `--scale` (ADR 4869).
    pub(crate) scaling: Option<Scaling>,
    /// `--n-up` (ADR 4869).
    pub(crate) per_sheet: PagesPerSheet,
    /// `--dpi`: the resolution of fallback regions.
    pub(crate) dpi: Option<f32>,
    /// `--jpeg-passthrough` (ADR 4493).
    pub(crate) jpeg_passthrough: bool,
    /// `--native-colour` (ADRs 4618 and 4619).
    pub(crate) native_colour: bool,
    /// `--restrictions`' pairs: the reader's level per operation, in the order given (ADR 6637).
    pub(crate) operations: Vec<(Operation, Level)>,
    /// `--restrictions`' [`LOSSES`] key, or its bare level: the reader's level for ADR 4337's
    /// losses; `None` where the reader stated none (ADR 7045).
    pub(crate) losses: Option<Level>,
    /// `--dry-run OUT`: the package to a file instead of a queue.
    pub(crate) dry_run: Option<String>,
    /// `--choose`: the system's print dialog first (RFC 0017 section 4.3, ADR 4541).
    pub(crate) choose: bool,
    /// `--wait[=SECONDS]`: follow each job until it leaves the queue, fails, or this ceiling
    /// passes (ADR 4543).
    pub(crate) wait: Option<Duration>,
    /// `--max-spool SIZE`: the spool budget (RFC 0017 section 3.8, ADR 4709); the job's default
    /// where absent.
    pub(crate) max_spool: Option<NonZeroU64>,
    /// `--max-cpu-time SECONDS`: the confined worker's whole budget of processor time; one that
    /// grows with the job where absent (ADR 10610).
    pub(crate) max_cpu_time: Option<Duration>,
    /// `--no-fallback`: refuse rather than send a region as the oracle's raster (ADR 4710).
    pub(crate) no_fallback: bool,
    /// `--raster`: every page as the oracle's raster, at `--dpi` or the printer's resolution (RFC
    /// 0017 section 3.8, ADR 4975).
    pub(crate) raster: bool,
    /// `--route`: native XPS where absent; `gdi` sends `--raster`'s bands through GDI (ADR 5053).
    pub(crate) route: Route,
    /// `--report json`: the report as one JSON object a document (ADR 4711); text where false.
    pub(crate) json: bool,
    /// `--password-stdin`: §7.6's password, read from standard input once for every document
    /// (ADR 4544).
    pub(crate) password_stdin: bool,
    /// Where each document is read: `--confined`, `--unconfined`, or neither (ADR 5199).
    pub(crate) reading: Reading,
    /// The documents, one job each.
    pub(crate) files: Vec<String>,
}

/// Where each document is read (RFC 0017 section 4.4, ADRs 5077 and 5199).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reading {
    /// Neither switch: in a confined worker on Windows, `--choose` included, whose dialog the
    /// broker opens (ADR 5238); in this process on another system, where nothing confines one.
    #[default]
    AsDefault,
    /// `--confined`: on Windows, in a worker confined by every requested layer or not at all; off
    /// Windows, in the worker process to exercise the broker protocol, where nothing spools.
    Confined,
    /// `--unconfined`: in this process, and the report says it was asked for.
    Unconfined,
}

impl Options {
    /// Whether each document is read in a confined worker (ADR 5199).
    pub(crate) fn confined(&self) -> bool {
        match self.reading {
            Reading::Confined => true,
            Reading::Unconfined => false,
            Reading::AsDefault => cfg!(windows),
        }
    }

    /// The command line the worker reads its job from: every option but `--max-cpu-time`, which is
    /// its broker's to hold it to. Serializes these options canonically as `--key=value` and boolean flags followed by `--`
    /// and `path`, so option values or paths equal to `--confined` or `--unconfined` cannot
    /// corrupt worker argument parsing.
    pub(crate) fn worker_arguments(&self, path: &str) -> Vec<String> {
        let mut out = Vec::new();
        self.push_selection_args(&mut out);
        self.push_output_args(&mut out);
        out.push("--".to_owned());
        out.push(path.to_owned());
        out
    }

    fn push_selection_args(&self, out: &mut Vec<String>) {
        if let Some(printer) = &self.printer {
            out.push(format!("--printer={printer}"));
        }
        if let Some(copies) = self.copies {
            out.push(format!("--copies={copies}"));
        }
        if let Some(duplex) = self.duplex {
            let word = match duplex {
                Duplex::Simplex => "none",
                Duplex::FlipLongEdge => "long",
                Duplex::FlipShortEdge => "short",
            };
            out.push(format!("--duplex={word}"));
        }
        if let Some(pages) = &self.pages {
            let ranges: Vec<String> = pages
                .iter()
                .map(|&(first, last)| {
                    if first == last {
                        first.to_string()
                    } else {
                        format!("{first}-{last}")
                    }
                })
                .collect();
            out.push(format!("--pages={}", ranges.join(",")));
        }
        if let Some(paper) = self.paper {
            out.push(format!("--paper={paper:?}"));
        } else if self.paper_by_page {
            out.push("--paper=auto".to_owned());
        }
        if self.collate {
            out.push("--collate".to_owned());
        }
        if let Some(tray) = &self.tray {
            let word = match tray {
                TrayAsked::Keyword(Tray::Auto) => "auto",
                TrayAsked::Keyword(Tray::Manual) => "manual",
                TrayAsked::Keyword(Tray::Cassette) => "cassette",
                TrayAsked::Keyword(Tray::Tractor) => "tractor",
                TrayAsked::Keyword(Tray::SheetFeeder) => "sheet-feeder",
                TrayAsked::Keyword(Tray::Offered(bin)) => bin.name.as_str(),
                TrayAsked::Queue(name) => name.as_str(),
            };
            out.push(format!("--tray={word}"));
        }
        if let Some(scaling) = self.scaling {
            let word = match scaling {
                Scaling::FitToPage => "fit",
                Scaling::ActualSize => "actual",
                Scaling::ShrinkToFit => "shrink",
            };
            out.push(format!("--scale={word}"));
        }
        if self.per_sheet != PagesPerSheet::One {
            out.push(format!("--n-up={}", self.per_sheet.count()));
        }
        if let Some(dpi) = self.dpi {
            out.push(format!("--dpi={dpi}"));
        }
    }

    fn push_output_args(&self, out: &mut Vec<String>) {
        if self.jpeg_passthrough {
            out.push("--jpeg-passthrough".to_owned());
        }
        if self.native_colour {
            out.push("--native-colour".to_owned());
        }
        if !self.operations.is_empty() || self.losses.is_some() {
            let level_word = |level: Level| match level {
                Level::Off => "off",
                Level::Warn => "warn",
                Level::Ask => "ask",
                Level::On => "on",
            };
            let mut entries: Vec<String> = self
                .operations
                .iter()
                .map(|&(operation, level)| format!("{}:{}", operation.word(), level_word(level)))
                .collect();
            if let Some(losses) = self.losses {
                entries.push(format!("{LOSSES}:{}", level_word(losses)));
            }
            out.push(format!("--restrictions={}", entries.join(",")));
        }
        if let Some(dry_run) = &self.dry_run {
            out.push(format!("--dry-run={dry_run}"));
        }
        if self.choose {
            out.push("--choose".to_owned());
        }
        if let Some(wait) = self.wait {
            out.push(format!("--wait={}", wait.as_secs()));
        }
        if let Some(max_spool) = self.max_spool {
            out.push(format!("--max-spool={}", max_spool.get()));
        }
        if self.no_fallback {
            out.push("--no-fallback".to_owned());
        }
        if self.raster {
            out.push("--raster".to_owned());
        }
        if self.route != Route::Xps {
            out.push(format!("--route={}", self.route.word()));
        }
        if self.json {
            out.push("--report=json".to_owned());
        }
        if self.password_stdin {
            out.push("--password-stdin".to_owned());
        }
    }
}

/// Why the command line is not a job.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// `--help`: the usage, and status 0.
    Help,
    /// A usage error: RFC 0017 section 4.2's status 2.
    Usage(String),
    /// An option of RFC 0017 section 4.2 that a later phase builds: status 9, with the phase.
    NotBuilt {
        /// The option as given.
        option: String,
        /// RFC 0017 section 6's phase that builds it.
        phase: u8,
    },
}

/// The longest `--wait=SECONDS` takes: a day, past which a job is not waited for but forgotten.
const MAX_WAIT_SECONDS: u64 = 86_400;

/// The longest `--max-cpu-time=SECONDS` takes: a week of processor time.
const MAX_CPU_SECONDS: u64 = 604_800;

/// The options RFC 0017 section 4.2 states that a later phase of RFC 0017 section 6 builds, with that
/// phase: the transports past native XPS and GDI, each with its reason in ADR 4869 — a route by
/// its word, `--route=ipp` and `--route=raw`, as a value is matched spelled with its option.
const LATER: [(&str, u8); 4] = [
    ("--route=ipp", 3),
    ("--route=raw", 3),
    ("--uri", 3),
    ("--pdl", 3),
];

/// Reads `arguments` (without the program's name).
///
/// # Errors
///
/// A [`Refusal`] for `--help`, a usage error, or an option a later phase builds.
pub(crate) fn parse(arguments: &[String]) -> Result<Options, Refusal> {
    let mut options = Options::default();
    let mut rest = arguments.iter();
    while let Some(argument) = rest.next() {
        if argument == "--" {
            options.files.extend(rest.cloned());
            break;
        }
        if !argument.starts_with("--") {
            options.files.push(argument.clone());
            continue;
        }
        // `--name=value` and `--name value` are one option.
        let (name, inline) = match argument.split_once('=') {
            Some((name, value)) => (name, Some(value.to_owned())),
            None => (argument.as_str(), None),
        };
        let spelled = |value: &str| format!("{name}={value}");
        if name == "--help" {
            return Err(Refusal::Help);
        }
        if let Some((option, phase)) = LATER.iter().find(|(option, _)| *option == name) {
            return Err(Refusal::NotBuilt {
                option: (*option).to_owned(),
                phase: *phase,
            });
        }
        if flag(name, inline.as_deref(), &mut options)? {
            continue;
        }
        let value = match inline {
            Some(value) => value,
            None => rest
                .next()
                .cloned()
                .ok_or_else(|| Refusal::Usage(format!("{name} takes a value")))?,
        };
        if let Some((option, phase)) = LATER.iter().find(|(option, _)| *option == spelled(&value)) {
            return Err(Refusal::NotBuilt {
                option: (*option).to_owned(),
                phase: *phase,
            });
        }
        if placement(name, &value, &mut options)? {
            continue;
        }
        let bad = || Refusal::Usage(format!("{name} does not take {value:?}"));
        match name {
            "--printer" => options.printer = Some(value),
            "--copies" => {
                options.copies = Some(value.parse().ok().filter(|n| *n > 0).ok_or_else(bad)?);
            }
            "--duplex" => {
                options.duplex = Some(match value.as_str() {
                    "none" => Duplex::Simplex,
                    "long" => Duplex::FlipLongEdge,
                    "short" => Duplex::FlipShortEdge,
                    _ => return Err(bad()),
                });
            }
            "--pages" => options.pages = Some(page_ranges(&value).ok_or_else(bad)?),
            "--paper" => options.paper = Some(paper_named(&value).ok_or_else(bad)?),
            "--dpi" => {
                options.dpi = Some(
                    value
                        .parse::<f32>()
                        .ok()
                        .filter(|dpi| DPI_RANGE.contains(dpi))
                        .ok_or_else(bad)?,
                );
            }
            "--restrictions" => restrictions(&value, &mut options)
                .map_err(|refused| Refusal::Usage(format!("--restrictions: {refused}")))?,
            "--dry-run" => options.dry_run = Some(value),
            "--route" => options.route = route_named(&value).ok_or_else(bad)?,
            "--max-spool" => options.max_spool = Some(spool_size(&value).ok_or_else(bad)?),
            "--max-cpu-time" => options.max_cpu_time = Some(cpu_time(&value).ok_or_else(bad)?),
            "--report" => {
                options.json = match value.as_str() {
                    "text" => false,
                    "json" => true,
                    _ => return Err(bad()),
                };
            }
            _ => return Err(Refusal::Usage(format!("{name} is not an option"))),
        }
    }
    consistent(options)
}

/// `--max-cpu-time`'s whole number of seconds, from 1 to [`MAX_CPU_SECONDS`].
fn cpu_time(value: &str) -> Option<Duration> {
    let seconds = value.parse::<u64>().ok()?;
    (1..=MAX_CPU_SECONDS)
        .contains(&seconds)
        .then(|| Duration::from_secs(seconds))
}

/// The key `--restrictions`' list sets a loss's level under: an annotation a printed page would
/// leave out (ADR 4337 point 5).
///
/// It is not one of Table 22's operations — a loss is not something the document asserts over its
/// reader but the reader's own guard against a page printed without a mark — so
/// `pdf_model::restriction::read_levels` does not know the word, every other host refuses it as
/// one it does not know, and this tool reads it before handing the rest to the grammar (ADR 7045).
const LOSSES: &str = "losses";

/// Reads `--restrictions`' list onto `options`, a later entry over an earlier one: each
/// operation's pair as `pdf_model::restriction::read_levels` reads it, [`LOSSES`]'s pair, and a
/// bare level, which sets every operation and the losses with them (ADR 6637's grammar, ADR 7045's
/// key).
///
/// # Errors
///
/// The sentence for the wrong word, which names the words that would have been right.
fn restrictions(list: &str, options: &mut Options) -> Result<(), String> {
    use pdf_model::restriction::{ListError, read_levels};

    if list.is_empty() {
        return Err(ListError::Empty.to_string());
    }
    for entry in list.split(',') {
        if let Some(word) = entry
            .split_once(':')
            .and_then(|(key, word)| (key == LOSSES).then_some(word))
        {
            let level = pdf_model::restriction::Level::parse(word).ok_or_else(|| {
                ListError::NotALevel {
                    word: word.to_owned(),
                }
                .to_string()
            })?;
            options.losses = Some(job_level(level));
            continue;
        }
        // An empty entry between two commas is a missing level, as the grammar reads it in a list.
        let levels = read_levels(entry).map_err(|refused| match refused {
            ListError::Empty => ListError::NotALevel {
                word: String::new(),
            }
            .to_string(),
            ListError::NotAnOperation { .. } => format!("{refused}, or {LOSSES}"),
            ListError::NotALevel { .. } => refused.to_string(),
        })?;
        if let Some(bare) = pdf_model::restriction::Level::parse(entry) {
            options.losses = Some(job_level(bare));
        }
        options.operations.extend(
            levels
                .into_iter()
                .map(|(operation, level)| (operation, job_level(level))),
        );
    }
    Ok(())
}

/// The grammar's level as the job's: `CLAUDE.md`'s four, in both.
fn job_level(level: pdf_model::restriction::Level) -> Level {
    match level {
        pdf_model::restriction::Level::Off => Level::Off,
        pdf_model::restriction::Level::Warn => Level::Warn,
        pdf_model::restriction::Level::Ask => Level::Ask,
        pdf_model::restriction::Level::On => Level::On,
    }
}

/// `options` where they make one job, else the usage error that says why not.
fn consistent(options: Options) -> Result<Options, Refusal> {
    if options.files.is_empty() {
        return Err(Refusal::Usage("no document named".to_owned()));
    }
    // `--paper=auto` and `--tray auto` both give each page paper of its own size (§12.2 Table
    // 147's `/PickTrayByPDFSize`), which one named paper contradicts, and which leaves no one
    // paper for `--n-up` to divide.
    let by_page = options.paper_by_page || options.tray.as_ref().is_some_and(TrayAsked::is_auto);
    if by_page && options.paper.is_some() {
        return Err(Refusal::Usage(
            "--paper=auto and --tray auto take each page's paper from the page, so they take no \
             named --paper"
                .to_owned(),
        ));
    }
    if by_page && options.per_sheet != PagesPerSheet::One {
        return Err(Refusal::Usage(
            "--n-up divides one paper, and --paper=auto and --tray auto give each page its own"
                .to_owned(),
        ));
    }
    if options.raster && options.no_fallback {
        return Err(Refusal::Usage(RASTER_REFUSES_NOTHING.to_owned()));
    }
    if options.max_cpu_time.is_some() && options.reading == Reading::Unconfined {
        return Err(Refusal::Usage(
            "--max-cpu-time holds the confined worker, and --unconfined starts none".to_owned(),
        ));
    }
    if options.dry_run.is_some() && options.files.len() > 1 {
        return Err(Refusal::Usage(
            "--dry-run writes one package, so it takes one document".to_owned(),
        ));
    }
    if options.dry_run.is_some() && (options.choose || options.wait.is_some()) {
        return Err(Refusal::Usage(
            "--dry-run spools nothing, so it has no printer to choose and no job to wait for"
                .to_owned(),
        ));
    }
    Ok(options)
}

/// Sets the option `name` names where it is one of ADRs 4869 and 4870's — where each page lands,
/// and on what paper from which tray — and answers whether it was one.
fn placement(name: &str, value: &str, options: &mut Options) -> Result<bool, Refusal> {
    let bad = || Refusal::Usage(format!("{name} does not take {value:?}"));
    match name {
        "--paper" if value.eq_ignore_ascii_case("auto") => options.paper_by_page = true,
        "--tray" => options.tray = Some(tray_asked(value).ok_or_else(bad)?),
        "--scale" => options.scaling = Some(scaling_named(value).ok_or_else(bad)?),
        "--n-up" => {
            options.per_sheet = value
                .parse()
                .ok()
                .and_then(pages_per_sheet)
                .ok_or_else(bad)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// Sets the option `name` names where it is a flag — `--wait` alone is a flag and with `=SECONDS`
/// a ceiling — and answers whether it was one.
fn flag(name: &str, inline: Option<&str>, options: &mut Options) -> Result<bool, Refusal> {
    match (name, inline) {
        ("--jpeg-passthrough", None) => options.jpeg_passthrough = true,
        ("--native-colour", None) => options.native_colour = true,
        ("--collate", None) => options.collate = true,
        ("--choose", None) => options.choose = true,
        ("--password-stdin", None) => options.password_stdin = true,
        ("--confined" | "--unconfined", None) => {
            let asked = if name == "--confined" {
                Reading::Confined
            } else {
                Reading::Unconfined
            };
            if options.reading != Reading::AsDefault && options.reading != asked {
                return Err(Refusal::Usage(
                    "--confined and --unconfined ask for opposite things".to_owned(),
                ));
            }
            options.reading = asked;
        }
        ("--no-fallback", None) => options.no_fallback = true,
        ("--raster", None) => options.raster = true,
        ("--wait", None) => options.wait = Some(DEFAULT_CEILING),
        ("--wait", Some(seconds)) => {
            options.wait = Some(
                seconds
                    .parse::<u64>()
                    .ok()
                    .filter(|seconds| (1..=MAX_WAIT_SECONDS).contains(seconds))
                    .map(Duration::from_secs)
                    .ok_or_else(|| {
                        Refusal::Usage(format!(
                            "--wait takes a whole number of seconds from 1 to \
                             {MAX_WAIT_SECONDS}, not {seconds:?}"
                        ))
                    })?,
            );
        }
        (
            "--jpeg-passthrough" | "--native-colour" | "--collate" | "--choose"
            | "--password-stdin" | "--confined" | "--unconfined" | "--no-fallback" | "--raster",
            Some(_),
        ) => {
            return Err(Refusal::Usage(format!("{name} takes no value")));
        }
        _ => return Ok(false),
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use print_windows::job::Tray;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn silent_modes_options_are_read_in_both_spellings() {
        let Ok(options) = parse(&words(
            "--printer Office --copies=2 --duplex long --pages 1-3,7 --paper a4 \
             --restrictions=warn --dry-run out.xps a.pdf",
        )) else {
            unreachable!("the line is well formed")
        };
        assert_eq!(options.printer.as_deref(), Some("Office"));
        assert_eq!(options.copies, Some(2));
        assert_eq!(options.duplex, Some(Duplex::FlipLongEdge));
        assert_eq!(options.pages, Some(vec![(1, 3), (7, 7)]));
        assert_eq!(options.paper, Some(Paper::A4));
        assert_eq!(options.losses, Some(Level::Warn));
        assert_eq!(
            options.operations,
            Operation::ALL.map(|operation| (operation, Level::Warn))
        );
        assert_eq!(options.dry_run.as_deref(), Some("out.xps"));
        assert_eq!(options.files, vec!["a.pdf".to_owned()]);
    }

    #[test]
    fn the_dialog_the_wait_and_the_password_are_read() {
        let Ok(options) = parse(&words("--choose --wait --password-stdin a.pdf")) else {
            unreachable!("the line is well formed")
        };
        assert!(options.choose);
        assert_eq!(options.wait, Some(DEFAULT_CEILING));
        assert!(options.password_stdin);
        let Ok(options) = parse(&words("--wait=30 a.pdf")) else {
            unreachable!("the line is well formed")
        };
        assert_eq!(options.wait, Some(Duration::from_secs(30)));
        assert!(!options.choose);
        assert!(!options.password_stdin);
        for line in [
            "--wait=0 a.pdf",
            "--wait=soon a.pdf",
            "--choose --dry-run x a.pdf",
        ] {
            assert!(
                matches!(parse(&words(line)), Err(Refusal::Usage(_))),
                "{line}"
            );
        }
    }

    /// ADR 4975: `--raster` is a flag, and it and `--no-fallback` contradict each other.
    #[test]
    fn raster_is_a_flag_that_no_fallback_contradicts() {
        let Ok(options) = parse(&words("--raster --dpi 300 a.pdf")) else {
            unreachable!("the line is well formed")
        };
        assert!(options.raster);
        for line in ["--raster=yes a.pdf", "--raster --no-fallback a.pdf"] {
            assert!(
                matches!(parse(&words(line)), Err(Refusal::Usage(_))),
                "{line}"
            );
        }
    }

    #[test]
    fn a_later_phases_option_is_named_and_never_ignored() {
        assert_eq!(
            parse(&words("--uri ipp://printer a.pdf")).err(),
            Some(Refusal::NotBuilt {
                option: "--uri".to_owned(),
                phase: 3
            })
        );
        assert_eq!(
            parse(&words("--route ipp a.pdf")).err(),
            Some(Refusal::NotBuilt {
                option: "--route=ipp".to_owned(),
                phase: 3
            })
        );
        assert_eq!(
            parse(&words("--route=raw a.pdf")).err(),
            Some(Refusal::NotBuilt {
                option: "--route=raw".to_owned(),
                phase: 3
            })
        );
    }

    /// ADR 5199: confined is Windows' default, `--unconfined` the said choice of this process, and
    /// the two switches contradict each other; `--choose` is confined as any job is, its dialog the
    /// broker's (ADR 5238).
    #[test]
    fn the_worker_is_the_default_on_windows_and_unconfined_is_asked_for() {
        let confined = |line: &str| parse(&words(line)).map(|options| options.confined());
        assert_eq!(confined("a.pdf").ok(), Some(cfg!(windows)));
        assert_eq!(confined("--confined a.pdf").ok(), Some(true));
        assert_eq!(confined("--unconfined a.pdf").ok(), Some(false));
        assert_eq!(confined("--choose a.pdf").ok(), Some(cfg!(windows)));
        assert!(matches!(
            confined("--confined --unconfined a.pdf"),
            Err(Refusal::Usage(_))
        ));
        assert!(matches!(
            confined("--unconfined=1 a.pdf"),
            Err(Refusal::Usage(_))
        ));
        assert_eq!(confined("--choose --confined a.pdf").ok(), Some(true));
    }

    #[test]
    fn the_route_is_xps_unless_gdi_is_named() {
        let route = |line: &str| parse(&words(line)).map(|options| options.route);
        assert_eq!(route("a.pdf").ok(), Some(Route::Xps));
        assert_eq!(route("--route auto a.pdf").ok(), Some(Route::Xps));
        assert_eq!(route("--route=xps a.pdf").ok(), Some(Route::Xps));
        assert_eq!(route("--raster --route=gdi a.pdf").ok(), Some(Route::Gdi));
        assert!(matches!(
            parse(&words("--route pcl a.pdf")).err(),
            Some(Refusal::Usage(_))
        ));
    }

    #[test]
    fn the_placement_paper_tray_and_collation_options_are_read() {
        let Ok(options) = parse(&words(
            "--scale fit --n-up=4 --collate --tray cassette --paper A4 a.pdf",
        )) else {
            unreachable!("the line is well formed")
        };
        assert_eq!(options.scaling, Some(Scaling::FitToPage));
        assert_eq!(options.per_sheet, PagesPerSheet::Four);
        assert!(options.collate);
        assert_eq!(options.tray, Some(TrayAsked::Keyword(Tray::Cassette)));
        // A word that is not one of the five is a tray of the queue's own, looked up when the job
        // is prepared (ADR 4949), so the line reads.
        let Ok(own) = parse(&words("--tray=Tray2 a.pdf")) else {
            unreachable!("the line is well formed")
        };
        assert_eq!(own.tray, Some(TrayAsked::Queue("Tray2".to_owned())));
        let Ok(auto) = parse(&words("--paper auto a.pdf")) else {
            unreachable!("the line is well formed")
        };
        assert!(auto.paper_by_page && auto.paper.is_none());
        for line in [
            "--paper=auto --paper A4 a.pdf",
            "--tray auto --paper Letter a.pdf",
            "--tray auto --n-up 2 a.pdf",
            "--n-up 3 a.pdf",
            "--scale half a.pdf",
        ] {
            assert!(
                matches!(parse(&words(line)), Err(Refusal::Usage(_))),
                "{line}"
            );
        }
    }

    #[test]
    fn phase_3s_budget_fallback_and_report_options_are_read() {
        let Ok(options) = parse(&words(
            "--max-spool 64MiB --no-fallback --report=json a.pdf",
        )) else {
            unreachable!("the line is well formed")
        };
        assert_eq!(options.max_spool.map(NonZeroU64::get), Some(64 << 20));
        assert!(options.no_fallback);
        assert!(options.json);
        let Ok(options) = parse(&words("--max-spool=512MB --report text a.pdf")) else {
            unreachable!("the line is well formed")
        };
        assert_eq!(options.max_spool.map(NonZeroU64::get), Some(512_000_000));
        assert!(!options.no_fallback);
        assert!(!options.json);
        for line in [
            "--max-spool 0 a.pdf",
            "--max-spool 5TB a.pdf",
            "--max-spool 99999999999GB a.pdf",
            "--no-fallback=yes a.pdf",
            "--report xml a.pdf",
        ] {
            assert!(
                matches!(parse(&words(line)), Err(Refusal::Usage(_))),
                "{line}"
            );
        }
    }

    /// ADR 7045: `losses:<level>` sets a loss's level at each of the four levels and leaves every
    /// operation where it was; absent, nothing is stated, which a silent job refuses a loss under.
    #[test]
    fn the_losses_key_sets_a_losses_level_and_no_operations() {
        let read =
            |line: &str| parse(&words(line)).map(|options| (options.operations, options.losses));
        for (word, level) in [
            ("off", Level::Off),
            ("warn", Level::Warn),
            ("ask", Level::Ask),
            ("on", Level::On),
        ] {
            assert_eq!(
                read(&format!("--restrictions=losses:{word} a.pdf")),
                Ok((Vec::new(), Some(level))),
                "{word}"
            );
        }
        assert_eq!(read("a.pdf"), Ok((Vec::new(), None)));
        assert_eq!(
            read("--restrictions=print:off,print-quality:warn a.pdf"),
            Ok((
                vec![
                    (Operation::Print, Level::Off),
                    (Operation::PrintFaithfully, Level::Warn)
                ],
                None
            ))
        );
    }

    /// A bare level is every operation's and the losses' (ADR 6637's grammar); a later entry is
    /// over an earlier one, whether it is the key, a bare level or a repeated key.
    #[test]
    fn a_bare_level_sets_the_losses_with_the_rest_and_a_later_entry_wins() {
        let losses = |line: &str| parse(&words(line)).map(|options| options.losses);
        assert_eq!(losses("--restrictions off a.pdf"), Ok(Some(Level::Off)));
        assert_eq!(
            losses("--restrictions=losses:warn,losses:on a.pdf"),
            Ok(Some(Level::On))
        );
        assert_eq!(
            losses("--restrictions=losses:warn --restrictions=losses:ask a.pdf"),
            Ok(Some(Level::Ask))
        );
        assert_eq!(
            losses("--restrictions=off,losses:on a.pdf"),
            Ok(Some(Level::On))
        );
        assert_eq!(
            losses("--restrictions=losses:on,off a.pdf"),
            Ok(Some(Level::Off))
        );
        let Ok(options) = parse(&words("--restrictions=on,losses:warn,print:off a.pdf")) else {
            panic!("the list is well formed");
        };
        assert_eq!(options.losses, Some(Level::Warn));
        assert_eq!(options.operations.len(), Operation::ALL.len() + 1);
        assert_eq!(
            options.operations.last(),
            Some(&(Operation::Print, Level::Off))
        );
    }

    /// A wrong word is a usage error naming it; the key is this tool's alone, so the grammar every
    /// other host reads refuses it as an operation it does not know (ADR 7045).
    #[test]
    fn a_wrong_restriction_word_is_named_and_the_grammar_does_not_know_losses() {
        let refused = |line: &str| match parse(&words(line)) {
            Err(Refusal::Usage(sentence)) => sentence,
            other => format!("not a usage error: {other:?}"),
        };
        assert_eq!(
            refused("--restrictions=losses:maybe a.pdf"),
            "--restrictions: \"maybe\" is not off, on, ask or warn"
        );
        assert!(
            refused("--restrictions=loss:off a.pdf").ends_with(", or losses"),
            "{}",
            refused("--restrictions=loss:off a.pdf")
        );
        assert_eq!(
            refused("--restrictions=off,,on a.pdf"),
            "--restrictions: \"\" is not off, on, ask or warn"
        );
        assert!(refused("--restrictions= a.pdf").starts_with("--restrictions: nothing is listed"));
        assert_eq!(
            pdf_model::restriction::read_levels("losses:off"),
            Err(pdf_model::restriction::ListError::NotAnOperation {
                word: LOSSES.to_owned()
            })
        );
    }

    /// The usage line names the list and the key, and what an absent key does.
    #[test]
    fn the_usage_names_the_restriction_list_and_the_losses_key() {
        assert!(USAGE.contains("[--restrictions LIST]"));
        assert!(USAGE.contains("losses:LEVEL"));
        assert!(USAGE.contains("without --choose refuses"));
    }

    #[test]
    fn a_malformed_line_is_a_usage_error() {
        for line in [
            "a.pdf --copies 0",
            "a.pdf --max-cpu-time 0",
            "a.pdf --max-cpu-time 604801",
            "a.pdf --max-cpu-time 1.5",
            "a.pdf --max-cpu-time 60 --unconfined",
            "a.pdf --duplex sideways",
            "a.pdf --pages 3-1",
            "a.pdf --pages 0",
            "a.pdf --colour",
            "--copies 2",
            "--dry-run x a.pdf b.pdf",
        ] {
            assert!(
                matches!(parse(&words(line)), Err(Refusal::Usage(_))),
                "{line}"
            );
        }
    }

    #[test]
    fn collate_takes_no_value() {
        assert_eq!(
            parse(&words("--collate=yes a.pdf")).err(),
            Some(Refusal::Usage("--collate takes no value".to_owned()))
        );
    }

    /// ADR 10610: the budget is the broker's, which holds the worker to it; the worker is not told.
    #[test]
    fn the_processor_time_stated_stays_with_the_broker() {
        let options = parse(&words("--max-cpu-time=90 a.pdf")).expect("parses");
        assert_eq!(options.max_cpu_time, Some(Duration::from_secs(90)));
        assert!(
            !options
                .worker_arguments("a.pdf")
                .iter()
                .any(|argument| argument.contains("cpu"))
        );
        assert_eq!(parse(&words("a.pdf")).expect("parses").max_cpu_time, None);
    }

    #[test]
    fn end_of_options_and_worker_arguments_preserve_flag_shaped_values() {
        let parsed = parse(&[
            "--printer=--confined".to_owned(),
            "--tray=--unconfined".to_owned(),
            "--copies=3".to_owned(),
            "--duplex=short".to_owned(),
            "--pages=1-2,5".to_owned(),
            "--paper=A4".to_owned(),
            "--collate".to_owned(),
            "--scale=fit".to_owned(),
            "--n-up=2".to_owned(),
            "--dpi=300".to_owned(),
            "--jpeg-passthrough".to_owned(),
            "--native-colour".to_owned(),
            "--restrictions=print:warn,losses:ask".to_owned(),
            "--dry-run=--confined.xps".to_owned(),
            "--max-spool=1000000".to_owned(),
            "--raster".to_owned(),
            "--route=gdi".to_owned(),
            "--report=json".to_owned(),
            "--password-stdin".to_owned(),
            "--".to_owned(),
            "--unconfined.pdf".to_owned(),
        ])
        .expect("parses adversarial options");
        assert_eq!(parsed.printer.as_deref(), Some("--confined"));
        assert_eq!(
            parsed.tray,
            Some(TrayAsked::Queue("--unconfined".to_owned()))
        );
        assert_eq!(parsed.dry_run.as_deref(), Some("--confined.xps"));
        assert_eq!(parsed.files, vec!["--unconfined.pdf".to_owned()]);

        let forwarded = parsed.worker_arguments("--unconfined.pdf");
        let reparsed = parse(&forwarded).expect("worker arguments round-trip");
        assert_eq!(reparsed, parsed);

        let choosing =
            parse(&words("--choose --wait=45 -- --confined.pdf")).expect("parses choose options");
        let reparsed = parse(&choosing.worker_arguments("--confined.pdf"))
            .expect("choose worker arguments round-trip");
        assert_eq!(reparsed, choosing);
    }
}
