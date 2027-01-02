//! The command line, and the settings that have to be applied before a document exists.
//!
//! Everything here runs before the window: which driver stack to ask for, whether there is to be
//! a graphics device at all, where the sandbox stands, and what the argument after the flags
//! actually names. The order matters more than the parsing does — a policy applied halfway
//! through is not a policy — which is why the whole of it is one function a reader can follow
//! from the top rather than a table of handlers.

use std::path::PathBuf;

use render_raster::QuorraWindowRenderer;
use viewer_host::errand::{self, Errand};
// `--coverage`'s answer is the device library's type, read by the lane decision (ADR 2052).
pub(crate) use viewer_device::lane::CoverageChoice;

use crate::trace::{Trace, parse_topics, speak_up, topic_names};

/// A driver stack `--backend` can name: what talks to the GPU, not which GPU.
///
/// **The distinction is the whole reason this exists.** One GPU is enumerated once per backend
/// that can drive it, under the *device's* name each time, so a name filter selects hardware and
/// cannot express "this card, through DX12". The set of backends is an instance-level choice and
/// the instance is made before anything else, which is why this is decided on the command line
/// and carried to `QuorraWindowRenderer::instance_with` (raster's ADR 0017; ours is 0221).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Backend {
    /// Vulkan: Linux's and Android's, and one of Windows' two.
    Vulkan,
    /// Direct3D 12, Windows only.
    Dx12,
    /// Metal, macOS and iOS only.
    Metal,
    /// OpenGL / OpenGL ES, everywhere and last.
    Gl,
}

impl Backend {
    /// Every value `--backend` accepts, in the order the usage message lists them.
    ///
    /// Two of wgpu's backends are deliberately absent. `BROWSER_WEBGPU` needs a `wasm32` target,
    /// which this program has none of; `NOOP` is compiled only under a wgpu feature this build
    /// does not enable and refuses to initialise without a second opt-in, so naming it would
    /// offer a choice that cannot be honoured — which is the trap `Device::adapter_names_on`
    /// exists to close one level down.
    const ALL: [Self; 4] = [Self::Vulkan, Self::Dx12, Self::Metal, Self::Gl];

    /// What a person types after `--backend`.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Vulkan => "vulkan",
            Self::Dx12 => "dx12",
            Self::Metal => "metal",
            Self::Gl => "gl",
        }
    }

    /// The value `--backend` names, or `None` for a word that is not one of them.
    fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|backend| backend.name() == word)
    }

    /// The one-backend set this restricts an instance to.
    fn backends(self) -> raster_gpu::wgpu::Backends {
        match self {
            Self::Vulkan => raster_gpu::wgpu::Backends::VULKAN,
            Self::Dx12 => raster_gpu::wgpu::Backends::DX12,
            Self::Metal => raster_gpu::wgpu::Backends::METAL,
            Self::Gl => raster_gpu::wgpu::Backends::GL,
        }
    }
}

/// The backend this program asks for when nobody said, on Windows: **DX12**.
///
/// A choice this project now makes, where it used to be wgpu's hub order making it — which puts
/// Vulkan ahead of DX12 among adapters of equal rank, and is how the project owner's machine
/// reached an Intel Vulkan driver that crashed it. The argument is in ADR 0221, and the honest
/// part of it is that **no machine in this project runs Windows**, so this default is reasoned
/// rather than measured. `--backend vulkan` overrides it, and a machine that has no DX12 adapter
/// falls back to every backend with a note rather than refusing to start.
#[cfg(windows)]
pub(crate) const DEFAULT_BACKEND: Option<Backend> = Some(Backend::Dx12);

/// No default anywhere else: one driver stack is the norm, and where there are two the platform's
/// own ranking is the one this project has evidence for. See the Windows arm above.
#[cfg(not(windows))]
pub(crate) const DEFAULT_BACKEND: Option<Backend> = None;

/// What the command line asked for.
pub(crate) struct Arguments {
    /// The document to open.
    pub(crate) path: PathBuf,
    /// Every document named after the first, each to open as a tab of its own behind it once the
    /// first page is on the screen (ADR 1275).
    pub(crate) also: Vec<viewer_host::Named>,
    /// What to say about what is happening, from `--trace` and `--trace=<topics>`.
    pub(crate) trace: Trace,
    /// Whether to draw with `render-cpu` rather than the graphics device, from `--cpu`.
    ///
    /// **And therefore whether a graphics device is created at all**: this flag decides the
    /// presenter as well as the rasteriser, so a run that asks for the processor opens no driver.
    /// See ADR 0221.
    pub(crate) processor: bool,
    /// The driver stack `--backend` named, or [`DEFAULT_BACKEND`] where it did not.
    pub(crate) backend: Option<Backend>,
    /// Whether [`Arguments::backend`] is a person's answer or this program's default, which is
    /// what decides between a refusal and a fallback when no adapter matches it.
    pub(crate) backend_asked_for: bool,
    /// The page `--page` named, counting from one.
    pub(crate) opens_at: Option<usize>,
    /// Annex O's fragment identifier, where the argument carried one after a `#`.
    pub(crate) fragment: Option<String>,
    /// The reader's levels over what a document asserts and asks, read from the words every
    /// window takes ([`viewer_host::Settings::take`], ADR 2120).
    ///
    /// **Not a user interface for them**, which `CLAUDE.md` says is not to be built yet: the
    /// restrictions are the one policy value `viewer-core` asks for, supplied the way this host
    /// supplies every other one it has. A link, a remote document, an embedded one and a
    /// submission stand at `ask` unless a person said otherwise, the level that hands nothing over
    /// without a press and still performs the act the clause describes (ADRs 1155, 1227, 1331,
    /// 1527); §10.8.3's simulation is a preference and off (ADR 1228). Its `scripts` is the level
    /// `--scripts` named, the one [`viewer_host::ReaderWords`] holds as well (ADR 2156).
    pub(crate) settings: viewer_host::Settings,
    /// §12.8.1's anchors, §8.10.4's target documents and §8.11.4.4's reader: the reader's three
    /// policy words, read by the [`viewer_host::ReaderWords`] every window shares (ADR 1581).
    ///
    /// Each defaults to the word not having been typed — no anchor, every reference `XObject`
    /// drawing §8.10.4.1's proxy, nobody reading — and the two directories are read on the
    /// document's thread rather than this one: nothing about them is needed to show page one
    /// (`CLAUDE.md` principle 2). ADR 1039 decided this program ships no root list and reads no
    /// platform store, and ADR 1106 that no reader's name is taken from a login or a locale, so
    /// what arrives is what a person typed and nothing else.
    pub(crate) reader: viewer_host::ReaderWords,
    /// How many whole pages the window retains a low-resolution picture of, from
    /// `--proxy-pages`, defaulting to [`crate::stale::PROXY_PAGES`].
    ///
    /// **The project owner asked for the extent to be configurable and rule 2 decided where**
    /// (`doc/todo/37`, ADR 0443). The pictures are stand-ins — deliberately wrong pictures — so
    /// everything that makes one lives in a private module of this binary, and the count may not
    /// become a `Command`, a field of a boundary type or anything a gate could link to. So it is
    /// the host's, exactly as `--cpu`, `--backend` and `--no-sandbox` are.
    pub(crate) proxy_pages: usize,
    /// Which coverage lane draws the page, from `--coverage`: the magnification
    /// policy by default, or one lane pinned for a session that measures it.
    ///
    /// A host's setting for `--backend`'s reason: it changes which of several
    /// equally-correct producers runs, and the honest way to compare them is to be
    /// able to hold one still. `compute` is raster's device lane (their ADR 0080/0081)
    /// — bytes identical to the CPU lane's, cost flat across magnifications, no atlas
    /// in front of it — and pinning it is how its zoom behaviour is seen before the
    /// policy that mixes the lanes is designed.
    pub(crate) coverage: CoverageChoice,
    /// The factor the settled frame is drawn above the window's resolution at, from
    /// `--supersample`: 2 by default, 1 for off.
    ///
    /// **The cure `doc/todo/11` item 5 priced and declined — made affordable by scheduling
    /// rather than by a new measurement** (ADR 0699). The objection there was N² on the
    /// latency path; this pass runs on the idle drawing thread only after the real frame
    /// has landed, so the launch path and every gesture pay nothing. Only 2 is offered
    /// beside off, because the presenter's bilinear tap at half scale is an *exact* 2×2
    /// box average and anything higher would be a filter this host does not have.
    pub(crate) supersample: u32,
    /// Where what the person changes is kept (ADR 11240).
    pub(crate) keeper: viewer_host::kept_settings::Keeper,
    /// `--errand`: what is done with the document, from a file manager's menu say (ADR 11657).
    pub(crate) errand: Option<Errand>,
}

/// What the person changed, from their file of settings, read once and before the words that are
/// nearer than it (ADR 11240). Leaves with the list where `--settings` asked for it, and with
/// status 2 where a word of it sets nothing.
pub(crate) fn kept(typed: &[std::ffi::OsString]) -> viewer_host::kept_settings::AtLaunch {
    let start = viewer_host::kept_settings::at_launch(typed, viewer_ui::window_size::DELIVERED);
    match start.list(typed) {
        Ok(None) => start,
        Ok(Some(list)) => {
            print!("{list}");
            std::process::exit(0);
        }
        Err(refused) => {
            viewer_host::say!("{refused}");
            std::process::exit(2);
        }
    }
}

/// Reads the command line, applies the two settings that must be applied before anything opens a
/// document, and exits where it cannot.
///
/// Separate from `main` because the sandbox decision is one of them: it decides *where* this
/// document's images are decoded, and a policy applied halfway through is not a policy.
#[expect(
    clippy::too_many_lines,
    reason = "one loop, one arm per flag: the length is the option count, and a split would put half the command line out of sight of the other"
)]
pub(crate) fn arguments(began: std::time::Instant) -> Arguments {
    let mut documents: Vec<std::ffi::OsString> = Vec::new();
    let mut sandbox = true;
    let mut trace = Trace::off(began);
    let mut processor = false;
    let mut backend = DEFAULT_BACKEND;
    let mut backend_asked_for = false;
    let mut opens_at = None;
    let mut errand = None;
    let typed: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let start = kept(&typed);
    let mut said = start.words();
    let mut proxy_pages = crate::stale::PROXY_PAGES;
    let mut supersample = 2_u32;
    let mut coverage = CoverageChoice::Auto;
    let mut arguments = typed.iter().cloned();
    while let Some(argument) = arguments.next() {
        if argument == "--licences" || argument == "--licenses" {
            print_licences();
        } else if argument == "--no-sandbox" {
            sandbox = false;
        } else if argument == "--trace" || argument.to_string_lossy().starts_with("--trace=") {
            // `--trace=<topics>` rather than `--trace <topics>`, because the bare flag takes no
            // value and a document is what follows it: `--trace doc.pdf` must keep meaning what it
            // means, and only the equals form can promise that.
            let list = argument.to_string_lossy();
            let list = list.split_once('=').map_or("", |(_, rest)| rest);
            match parse_topics(list) {
                Ok(topics) => trace.topics = topics,
                Err(word) => {
                    viewer_host::say!(
                        "--trace={word}: not a topic. One of: {}, or all — each optionally \
                         prefixed with - to leave it out.",
                        topic_names()
                    );
                    std::process::exit(2);
                }
            }
            // The graphics stack's own voice, which is silent until something receives it.
            if trace.any() {
                speak_up();
            }
        } else if argument == "--cpu" {
            processor = true;
        } else if argument == "--backend" {
            // Refused here rather than carried as a string and refused later: a word that names
            // no backend is a typing mistake, and the list of what would have worked is a better
            // answer than a launch that quietly ignored the flag.
            let Some(word) = arguments.next() else {
                viewer_host::say!("--backend wants one of: {}", backend_names());
                std::process::exit(2);
            };
            let Some(named) = Backend::parse(&word.to_string_lossy()) else {
                viewer_host::say!(
                    "--backend {}: not a backend. One of: {}",
                    word.to_string_lossy(),
                    backend_names()
                );
                std::process::exit(2);
            };
            backend = Some(named);
            backend_asked_for = true;
        } else if argument == "--proxy-pages" {
            proxy_pages = retained_pages(arguments.next());
        } else if argument == "--supersample" {
            supersample = supersample_factor(arguments.next());
        } else if argument == "--coverage" {
            coverage = coverage_choice(arguments.next());
        } else if match said.take(&argument, &mut arguments) {
            Ok(taken) => taken.is_some(),
            Err(complaint) => {
                // Refused here rather than carried and refused later, for `--backend`'s reason: a
                // word with nothing after it, a directory that is not one, or a level its word
                // does not take is a typing mistake.
                viewer_host::say!("{complaint}");
                std::process::exit(2);
            }
        } {
            // One of the reader's words, with its value taken from the words after it, or one of
            // the words a window's settings are read from, read as every window reads them (ADRs
            // 1581, 2120, 2156).
        } else if argument == "--page" {
            // A page number as the title bar shows it, which is one-based. §12.3.2.1's
            // `/OpenAction` is the document's own answer to the same question and wins where
            // this is absent; where both are stated, the person asking now wins.
            opens_at = arguments
                .next()
                .and_then(|value| value.to_string_lossy().parse::<usize>().ok())
                .filter(|page| *page > 0);
            if opens_at.is_none() {
                eprintln!("--page wants a page number, counting from 1");
                std::process::exit(2);
            }
        } else if argument == errand::WORD {
            let named = arguments.next();
            match Errand::named(named.as_ref().and_then(|named| named.to_str())) {
                Ok(named) => errand = Some(named),
                Err(refused) => {
                    viewer_host::say!("{refused}");
                    std::process::exit(2);
                }
            }
        } else if argument == viewer_host::start::CHOSEN {
            // What follows was chosen in the window without a document (ADR 11488).
        } else if argument.to_string_lossy().starts_with("--") {
            viewer_host::say!(
                "{} is not an option this program has",
                argument.to_string_lossy()
            );
            std::process::exit(2);
        } else {
            documents.push(argument);
        }
    }
    // `viewer_host::Named` is the one reading of a document word for three windows, Annex O's
    // fragment and a file with a `#` in its name included.
    let mut documents = documents
        .iter()
        .map(|word| viewer_host::Named::from_argument(word));
    let Some(viewer_host::Named { path, fragment }) = documents.next() else {
        if let Some(errand) = errand {
            viewer_host::say!("{} {} needs a file after it", errand::WORD, errand.word());
            std::process::exit(2);
        }
        usage();
        without_a_document(&start, &typed, said.into_parts().0, None);
    };
    if let Some(errand) = errand.filter(|errand| !errand.needs_the_pages()) {
        let typed = errand::without_it(&typed, Some(&path));
        without_a_document(&start, &typed, said.into_parts().0, Some((errand, path)));
    }
    let also = documents.collect();

    say_what_this_build_cannot_do();

    if !sandbox {
        pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
        // Said out loud, once, on the way past. Turning the sandbox off is a reasonable choice
        // for documents you produced yourself and a bad one for documents that arrived by
        // email, and the difference is not visible from inside the program.
        println!(
            "note: --no-sandbox — JBIG2 and JPEG 2000 will be decoded in this process, with no \
             memory ceiling, and a decoder failure will take the viewer down with it"
        );
    }

    let (settings, reader) = said.into_parts();
    Arguments {
        path,
        also,
        trace,
        processor,
        backend,
        backend_asked_for,
        opens_at,
        fragment,
        settings,
        reader,
        proxy_pages,
        coverage,
        supersample,
        keeper: start.keeper(),
        errand,
    }
}

/// The window without a document, with the errand that is `begun` done in it, and then the end of this
/// program.
fn without_a_document(
    start: &viewer_host::kept_settings::AtLaunch,
    typed: &[std::ffi::OsString],
    settings: viewer_host::Settings,
    begun: Option<(Errand, PathBuf)>,
) -> ! {
    let shown = crate::start::without_a_document(start.keeper(), typed, settings, begun);
    std::process::exit(match shown {
        Ok(()) => 0,
        Err(refused) => {
            viewer_host::say!("{refused}");
            2
        }
    })
}

/// The four words that answer ISO 32000-2 §8.11.4.4's two categories about the reader.
///
/// Its own function because [`usage`] is at the line count `clippy::pedantic` allows, and because
/// these four are one paragraph about one decision rather than four unrelated words.
/// The name of the file beside the executable that holds the notices of the crates linked into
/// it, as the release archive's Package step writes it (ADR 6877).
const THIRD_PARTY_NOTICES: &str = "THIRD-PARTY-NOTICES";

/// Prints `NOTICE`, then the [`THIRD_PARTY_NOTICES`] file beside this executable, and exits: 0
/// when both were printed, 1 when the second could not be, with the reason on standard error.
///
/// **The second is read from beside the executable rather than compiled in** (ADR 6934). It is
/// written per target from `Cargo.lock` by `tools/third-party-notices.py` when an archive is
/// packaged, after the build, and every archive and the Windows App SDK folder put it beside the
/// program; compiling it in would mean running that script, with `cargo metadata`, inside every
/// build. The cost is that a binary taken out of its archive cannot print it, and says so rather
/// than printing half of what was asked for as though it were all.
fn print_licences() -> ! {
    print!("{}", crate::NOTICE);
    let beside = std::env::current_exe().map(|program| {
        program
            .parent()
            .map_or_else(PathBuf::new, std::path::Path::to_path_buf)
            .join(THIRD_PARTY_NOTICES)
    });
    let read = beside
        .as_ref()
        .map_err(ToString::to_string)
        .and_then(|path| std::fs::read_to_string(path).map_err(|error| error.to_string()));
    match read {
        Ok(notices) => {
            print!("\n{notices}");
            std::process::exit(0);
        }
        Err(error) => {
            let place = beside.map_or_else(
                |_| format!("beside this executable ({THIRD_PARTY_NOTICES})"),
                |path| path.display().to_string(),
            );
            viewer_host::say!(
                "{place}: {error}. The notices of the crates linked into this program travel in \
                 that file beside it in every release archive; for a build of your own, \
                 tools/third-party-notices.py --target <triple> --out <that path> writes it."
            );
            std::process::exit(1);
        }
    }
}

fn audience_usage() {
    viewer_host::say!(
        "  {} N | {} T | {} O | {} TAG",
        viewer_host::READER_NAME,
        viewer_host::READER_TITLE,
        viewer_host::READER_ORGANISATION,
        viewer_host::INTERFACE_LANGUAGE
    );
    eprintln!("                say who is reading and in what language, for the two §8.11.4.4");
    eprintln!("                usage categories that ask about this reader rather than about the");
    eprintln!("                document: a group may be intended for a named individual, title");
    eprintln!("                or organisation, or carry one language's content. Repeat the");
    eprintln!("                first three to give several. Without these words neither category");
    eprintln!("                is answered and every layer stands where the file's own");
    eprintln!("                configuration put it; nothing is read off this machine.");
}

/// The lane `--coverage` asked for. Refused rather than defaulted, for
/// `retained_pages`'s reason.
fn coverage_choice(word: Option<std::ffi::OsString>) -> CoverageChoice {
    match word.and_then(|value| value.into_string().ok()).as_deref() {
        Some("auto") => CoverageChoice::Auto,
        Some("cpu") => CoverageChoice::Fixed(raster_gpu::Coverage::Cpu),
        Some("gpu") => CoverageChoice::Fixed(raster_gpu::Coverage::Gpu),
        Some("compute") => CoverageChoice::Fixed(raster_gpu::Coverage::Compute),
        _ => {
            eprintln!("--coverage wants auto, cpu, gpu or compute (default auto)");
            std::process::exit(2);
        }
    }
}

/// How many pages `--proxy-pages` asked the window to retain a low-resolution picture of.
///
/// **Refused rather than defaulted, for the reason `--backend` is**: a number this program could
/// not read is a typing mistake, and a launch that quietly ignored it would leave a person
/// measuring the default while believing they had changed it — which for a knob whose whole purpose
/// is to be measured against its own absence is the worst failure it could have.
fn retained_pages(word: Option<std::ffi::OsString>) -> usize {
    let read = word.and_then(|value| value.to_string_lossy().parse::<usize>().ok());
    let Some(pages) = read else {
        viewer_host::say!(
            "--proxy-pages wants a count of pages, 0 or more (default {})",
            crate::stale::PROXY_PAGES
        );
        std::process::exit(2);
    };
    pages
}

/// The factor `--supersample` asked the settled frame to be drawn at: 1 (off) or 2.
///
/// Refused rather than defaulted, for `retained_pages`'s reason — and refused for any
/// other number too, because only a factor of 2 has an exact downfilter in the presenter
/// (one bilinear tap at half scale is a 2×2 box average; at 4 it would silently skip
/// samples and *look* like the feature working).
fn supersample_factor(word: Option<std::ffi::OsString>) -> u32 {
    let read = word.and_then(|value| value.to_string_lossy().parse::<u32>().ok());
    if let Some(factor @ (1 | 2)) = read {
        factor
    } else {
        eprintln!("--supersample wants 1 (off) or 2 (default 2)");
        std::process::exit(2);
    }
}

/// What this *build* cannot do, said before anything is opened.
///
/// Both are facts about the executable rather than about a document, and a person choosing a viewer
/// for untrusted files deserves them in the first line rather than in a release note. Linux has
/// seccomp-BPF and Landlock, and macOS a Seatbelt profile (ADR 4521); Windows has a job object,
/// win32k refused and a restricted token wherever a worker starts, and the `AppContainer` that
/// keeps it from files and the network only where its file grants one (ADRs 5285, 5309, 5350,
/// 5389, 10612) — which is a fact about the installation rather than the build, so the sentence names the
/// condition and the worker's own greeting says which held. AT-SPI is Linux's too, and
/// AccessKit's other two adapters are not wired in here — a build that quietly exposed nothing
/// would look exactly like one whose bridge is broken (ADR 0214).
///
/// A function of its own rather than two blocks inside the command line, because neither of them
/// reads an argument: they are what this executable says about itself, whatever it was asked for.
fn say_what_this_build_cannot_do() {
    if cfg!(windows) {
        println!(
            "note: the image decoder's, the scripts', the media's, the confined window's and the \
             archiving conversion's workers are each held to their own memory ceiling in a job \
             object, with win32k's system calls refused and a restricted token; each is kept from \
             files and the network by an AppContainer only where ALL APPLICATION PACKAGES may read \
             and execute it, which `quorra-print --install` grants each worker in its own folder, \
             once after each unpacking."
        );
    }
    if !pdf_sandbox::lockdown::ENFORCED_BY_THIS_BUILD && !cfg!(windows) {
        println!(
            "note: this build has no kernel confinement for the image decoder — seccomp-BPF, \
             Landlock and Seatbelt are Linux's and macOS's interfaces. JBIG2 and JPEG 2000 are still decoded in a \
             separate process, so a decoder failure costs one image rather than the viewer, \
             and there is no address-space ceiling on that process."
        );
    }
    if let Some(missing) = viewer_accessibility::Bridge::shortfall() {
        viewer_host::tell!("note: {missing}");
    }
}

/// The thread that creates the graphics instance, or `None` where this run will not have one.
///
/// **A function rather than three lines in `main`, so that the promise `--cpu` makes has a
/// test.** Creating a `wgpu::Instance` *is* loading the driver — it is where raster measured
/// roughly 80% of what bring-up blocks for, and it is where the project owner's machine crashed —
/// so a flag that means "no graphics device" has to mean this thread is not spawned. The
/// difference between a flag that chooses a rasteriser and a flag that avoids a driver is exactly
/// the `None` below, and `cpu_creates_no_graphics_instance` is what keeps it there.
pub(crate) fn spawn_instancing(
    processor: bool,
    backend: Option<Backend>,
) -> Option<std::thread::JoinHandle<raster_gpu::LaunchInstance>> {
    (!processor).then(|| {
        std::thread::spawn(move || match backend {
            Some(named) => QuorraWindowRenderer::instance_with(named.backends()),
            None => QuorraWindowRenderer::instance(),
        })
    })
}

/// The backends `--backend` accepts on this build, for a message that has to list them.
pub(crate) fn backend_names() -> String {
    Backend::ALL
        .iter()
        .map(|backend| backend.name())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The two policies a reader sets over a document, worded for a person.
///
/// Its own function because they are one subject and they run in two directions: what a document
/// asserts over its reader, which `CLAUDE.md` says is always the reader's to turn off, and what a
/// document may ask this machine to start, which is `viewer_host::Links`.
fn policy_usage() {
    viewer_host::say!("  {}", viewer_host::IGNORE_RESTRICTIONS);
    eprintln!("                perform every operation a document says its reader may not —");
    eprintln!("                filling in a field or copying text under §7.6.4.2's permission");
    eprintln!("                flags, or an author's §12.8.2.2 certification. This is the");
    eprintln!("                default, because CLAUDE.md says a document's restrictions are the");
    eprintln!("                reader's and that turning them off shall always be possible.");
    viewer_host::say!(
        "  {}L or {}O:L,O:L",
        viewer_host::RESTRICTIONS,
        viewer_host::RESTRICTIONS
    );
    eprintln!("                obey them, per operation: O is copy, annotate, fill, print,");
    eprintln!("                modify or assemble and L is off, on, ask or warn — ask holds the");
    eprintln!("                operation until it is answered, warn does it and says what the");
    eprintln!("                document said. --restrictions=copy:ask,annotate:on.");
    viewer_host::say!("  {}L", viewer_host::LINKS);
    eprintln!("                what §12.6.4.8's link does: L is refuse, ask, warn or open.");
    eprintln!("                Opening one hands a URI the *document* chose to xdg-open, which");
    eprintln!("                starts whichever program this machine opens that scheme with, so");
    eprintln!("                ask is the default — nothing is handed over without a keypress —");
    eprintln!("                and only http, https and mailto are handed over at all.");
    viewer_host::say!("  {}L", viewer_host::REMOTE_DOCUMENTS);
    eprintln!("                what §12.6.4.3's remote go-to does: L is refuse, ask, warn or");
    eprintln!("                open. The file a document names is looked for beside the document");
    eprintln!("                and nowhere else, at every level; ask is the default, so nothing");
    eprintln!("                is opened in place of what you are reading without a keypress.");
    viewer_host::say!("  {}L", viewer_host::EMBEDDED_DOCUMENTS);
    eprintln!("                what §O.2.1's ef does when a URI's fragment names a file carried");
    eprintln!("                inside the document: L is refuse, ask, warn or open; ask is the");
    eprintln!("                default, so nothing is unpacked and opened without a keypress.");
    viewer_host::say!("  {}L", viewer_host::SUBMISSIONS);
    eprintln!("                what a document may send to a server: §12.7.6.2's form, and");
    eprintln!("                Annex O's fdf naming an absolute URI, which is fetched. L is");
    eprintln!("                refuse, ask, warn or send; ask is the default.");
    viewer_host::say!("  {}S", viewer_host::SEPARATIONS);
    eprintln!("                §10.8.3's separation simulation: S is on or off. Off is what a");
    eprintln!("                screen does — §10.8.2's alternate space and tint transform — and");
    eprintln!("                on asks for the colours a press making separations would produce.");
}

/// The words of the person's file of settings, and of what it holds beside the levels above.
fn kept_usage() {
    use viewer_host::kept_settings::{
        AS_DELIVERED, EARLIER_TEXT, PAGE_LAYOUT, PRIVATE, REMEMBER_FILES, SAVE, SETTINGS,
        WINDOW_SIZE,
    };
    viewer_host::say!("  {WINDOW_SIZE}W");
    eprintln!("                the window's first size, as 1000x800. A size you give the window");
    eprintln!("                yourself is kept for the next one.");
    viewer_host::say!("  {PAGE_LAYOUT}L");
    eprintln!("                how the pages of a document that asks for no arrangement lie:");
    eprintln!("                single-page, continuous, two-pages, two-pages-continuous,");
    eprintln!("                two-pages-cover-alone or two-pages-cover-alone-continuous. The one");
    eprintln!("                you change to with l is kept for the next window.");
    viewer_host::say!("  {SAVE}W");
    eprintln!("                where Save writes: W is ask, into-the-file or beside. ask is the");
    eprintln!("                default, and what you answer is kept.");
    viewer_host::say!("  {EARLIER_TEXT}S");
    eprintln!("                whether a save says that what was in the file before is still in");
    eprintln!("                it: S is on or off, and on is the default.");
    viewer_host::say!("  {REMEMBER_FILES}R");
    eprintln!("                whether the files you open and the page you stop at are");
    eprintln!("                remembered: R is ask, on or off. ask is the default, and what you");
    eprintln!("                answer is kept.");
    viewer_host::say!("  {PRIVATE}");
    eprintln!("                remember nothing of what is opened in this window.");
    viewer_host::say!("  {AS_DELIVERED}");
    eprintln!("                read no settings of yours and keep none: the program as it came.");
    viewer_host::say!("  {SETTINGS}");
    eprintln!("                print each setting, its value and where that is from, and exit.");
}

/// What the program does when it is given nothing to open.
fn usage() {
    eprintln!("usage: quorra [--no-sandbox] <document.pdf>...");
    eprintln!("       quorra --licences");
    eprintln!();
    // The bindings are `viewer_host::keys`', shared with the two native hosts since ADR 0526,
    // and this is the one place they are worded for a person.
    eprintln!("Left/Right, Page Up/Down or Space turn pages; Up and Down scroll; Home and End");
    eprintln!("jump; + and - zoom, 0 fits; Tab walks the annotations; o shows the sidebar,");
    eprintln!("f or / the find bar, ? the third-party notices, p presents full screen and l");
    eprintln!("moves to the next page arrangement; drag to select text, a selects the page,");
    eprintln!("c copies it, h highlights and k strikes out, z and y undo and redo, t draws a");
    eprintln!("text box, s saves, and Escape clears the selection.");
    eprintln!();
    eprintln!("  --no-sandbox  decode JBIG2 and JPEG 2000 images in this process rather than");
    eprintln!("                in a confined worker. Faster by a process spawn and a pipe");
    eprintln!("                round trip; appropriate only for documents you trust.");
    eprintln!("  --page N      open at page N, counting from 1 as the title bar does.");
    eprintln!("  a.pdf b.pdf   every document after the first opens as a tab beside it, once the");
    eprintln!("                first page is on the screen; Ctrl + O types the path of another.");
    eprintln!("  --errand E F  do one thing with the file F: smaller, archive or black-out.");
    eprintln!("  doc.pdf#...   ISO 32000-2 Annex O's fragment identifier, which says where to");
    eprintln!("                open: page=5, nameddest=Chapter3, zoom=150,0,792, view=FitH,700,");
    eprintln!("                viewrect=..., comment=..., structelem=.... Parameters are");
    eprintln!("                separated by & and carried out left to right; whatever this");
    eprintln!("                program cannot do is named rather than ignored.");
    eprintln!("  --cpu         draw with the processor rather than the graphics device, and open");
    eprintln!("                no graphics driver at all: no instance, no adapter, no device. The");
    eprintln!("                page reaches the window through a software surface instead.");
    eprintln!("                Slower, and the same rasteriser the reference comparison is built");
    eprintln!("                on: a page that appears with this and not without it is the");
    eprintln!("                device's, and so is a launch that only works with it.");
    eprintln!("  --proxy-pages N");
    eprintln!("                how many whole pages the window keeps a low-resolution picture of,");
    eprintln!("                so that a view change reaching area the last frame has no pixels");
    eprintln!("                for — a zoom out, a scroll, a page turn — shows something rather");
    eprintln!("                than the window's background. 0 turns it off; each page costs one");
    eprintln!("                render on the idle drawing thread and under a megabyte. It works");
    eprintln!("                the same way with --cpu, which has a thread of its own.");
    eprintln!("  --supersample N");
    eprintln!("                1 or 2 (default 2): once a view has settled, draw it again at N");
    eprintln!("                times the window's resolution and show that, box-filtered down —");
    eprintln!("                so abutting fills stop leaking backdrop at their shared edges");
    eprintln!("                when a page is viewed small. Costs one extra render per settled");
    eprintln!("                view and a texture four times the window; gestures, the launch");
    eprintln!("                path and --cpu are untouched.");
    eprintln!("  --coverage L  which lane rasterises coverage: auto (the magnification policy),");
    eprintln!("                cpu (exact area with the glyph atlas), gpu (sampled winding), or");
    eprintln!("                compute (the device runs the exact rasteriser from resident");
    eprintln!("                outlines - the same bytes as cpu, at a cost that does not grow");
    eprintln!("                with the magnification). For measuring; auto is right otherwise.");
    eprintln!("  --backend B   which driver stack talks to the GPU, not which GPU: vulkan, dx12,");
    eprintln!("                metal or gl. What to reach for when one stack on this machine is");
    eprintln!("                broken and another is not. Refused, rather than quietly ignored,");
    eprintln!("                where this machine has no adapter behind the one named.");
    eprintln!("  --trace       print every command, every event and every frame, each line");
    eprintln!("                stamped with the seconds since this process started, and");
    eprintln!("                whatever the graphics stack has to say. What to run when a page");
    eprintln!("                will not appear: the last line printed is the step that did not");
    eprintln!("                finish. A frame's line names its stages — host, scene, device,");
    eprintln!("                settle — and the percentiles over every frame are printed on the");
    eprintln!("                way out. PDFVIEWER_LOG=error|warn|info|debug sets how much of");
    eprintln!(
        "                the graphics stack's own logging comes with it, defaulting to warn."
    );
    eprintln!("  --trace=T,U   only the topics named, of: launch, frames, events, window,");
    eprintln!("                pointer, access, selection — or all. A topic prefixed with -");
    eprintln!("                is left out, and a list that starts with one means everything");
    eprintln!("                else: --trace=frames to chase a slow page, --trace=-pointer for");
    eprintln!("                everything but the flood a moving mouse makes.");
    policy_usage();
    kept_usage();
    viewer_host::say!("  {} D", viewer_host::TRUST_ANCHORS);
    eprintln!("                believe the certification authorities in directory D, as PEM or");
    eprintln!("                DER, when answering the third of the three questions a signature");
    eprintln!("                asks (§12.8.1): is the signer anyone to believe. This program");
    eprintln!("                ships no root list and reads no platform store, so without this");
    eprintln!("                word the answer is that nobody named one — which is a statement");
    eprintln!("                about this program and not about any document.");
    audience_usage();
    viewer_host::say!("  {}", viewer_host::ACCEPT_UNKNOWN_REVOCATION);
    eprintln!("                act on a signature whose revocation status the document's own");
    eprintln!("                §12.8.4 material does not settle. Nothing computes a clean answer");
    eprintln!("                from an absent one either way; this decides what to do with one.");
    viewer_host::say!("  {} D", viewer_host::REFERENCE_FILES);
    eprintln!("                let a reference XObject import its page from the PDF files in");
    eprintln!("                directory D (§8.10.4). Which file a reference names is decided by");
    eprintln!("                §14.4's identifier and never by the path the document states, so");
    eprintln!("                nothing in D is opened on a document's say-so and a file whose");
    eprintln!("                identifier does not match is refused by name. Without this word");
    eprintln!("                such a form draws the proxy its producer put there for exactly");
    eprintln!("                that case, which is what §8.10.4.1 asks of a reader with no");
    eprintln!("                target file.");
    eprintln!("  --licences    print the third-party notices this binary carries, and exit.");
}

#[cfg(test)]
mod tests {
    use render_raster::QuorraWindowRenderer;

    use super::{Backend, DEFAULT_BACKEND, backend_names, spawn_instancing};

    /// **The whole of what `--cpu` promises.** A run on the processor creates no `wgpu::Instance`,
    /// which is what loads the driver, so a driver that faults while loading cannot take the run
    /// down when the flag is given. That is the defect the project owner hit on Windows (ADR 0221),
    /// and this test is what stops it coming back.
    ///
    /// A backend named alongside `--cpu` changes nothing: there is nothing to name a backend
    /// *for*.
    #[test]
    fn cpu_creates_no_graphics_instance() {
        assert!(spawn_instancing(true, None).is_none());
        assert!(spawn_instancing(true, Some(Backend::Vulkan)).is_none());
        assert!(spawn_instancing(true, Some(Backend::Dx12)).is_none());
    }

    /// And the control, without which the test above passes on a function that never spawns:
    /// a run that did *not* ask for the processor makes one, and it is a real instance.
    #[test]
    fn without_cpu_an_instance_is_created() {
        let thread = spawn_instancing(false, None).expect("a run without --cpu creates one");
        let instance = thread.join().expect("the thread creating the instance");
        // Enumerating proves the instance is usable rather than merely constructed. The list
        // may be empty on a machine with no adapter at all, which is not what is being asked.
        let _ = QuorraWindowRenderer::adapters_on(instance.instance());
    }

    /// Every value `--backend` accepts is parsed by the name it prints, and nothing else is.
    #[test]
    fn a_backend_is_named_by_the_word_it_prints() {
        for backend in Backend::ALL {
            assert_eq!(Backend::parse(backend.name()), Some(backend));
        }
        assert_eq!(Backend::parse("Vulkan"), None, "the match is exact");
        assert_eq!(Backend::parse("webgpu"), None, "not a value on this build");
        assert_eq!(Backend::parse(""), None);
        assert_eq!(backend_names(), "vulkan, dx12, metal, gl");
    }

    /// The platform default, stated as a test because it is a decision rather than a detail:
    /// on Windows this project asks for DX12 first, and everywhere else it asks for nothing and
    /// leaves the choice where it was. ADR 0221 argues it; no machine in this project can run
    /// the Windows arm, which is why the arm is written down here as well as there.
    #[test]
    fn the_default_backend_is_dx12_on_windows_and_nothing_elsewhere() {
        #[cfg(windows)]
        assert_eq!(DEFAULT_BACKEND, Some(Backend::Dx12));
        #[cfg(not(windows))]
        assert_eq!(DEFAULT_BACKEND, None);
    }
}
