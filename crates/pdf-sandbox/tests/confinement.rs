//! What the sandbox is for, tested by doing it.
//!
//! **The confinement tests are Linux's and macOS's**, and are `cfg`-gated rather than skipped: they
//! ask whether a *kernel* refuses an `openat` and a `socket`, and Windows, with neither seccomp-BPF
//! nor Seatbelt, has no such question to answer. Those about a filter's *system calls* — a
//! descriptor's flags, a thread, executable memory — are Linux's alone, because a Seatbelt profile
//! decides by operation and has no such refusal to test (ADR 4521). The rest — the specification's own JBIG2 example, both isolation
//! settings agreeing, a worker surviving rubbish — are about the protocol and the decoders and
//! run everywhere the crate does. A test that silently passed by doing nothing off Linux would
//! be worse than one that is not there, which is this project's own rule (ADR 0194).
//!
//! Two kinds of test live here and they answer different questions. The confinement tests
//! ask whether a confined process can still reach the filesystem or the network — the
//! property the whole crate exists to provide, and one that no amount of reading the source
//! establishes, because it is the kernel that decides. The protocol tests ask whether a
//! worker survives being handed rubbish, which is what a corpus of real documents will do
//! to it several hundred times.
//!
//! # The image these tests decode is the specification's own
//!
//! ISO 32000-2 §7.4.7 works a complete JBIG2 example through: a 52×66 image whose symbol
//! dictionary is a global segment, whose page information and text region segments are the
//! image `XObject`'s stream, and whose file header and end-of-page segments are discarded
//! because PDF's embedded organisation forbids them. The bytes below are that example,
//! split exactly where the specification splits it. Nothing here was taken from another
//! implementation's output.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "test code walking a 52x66 fixture whose every index is bounded by the \
              dimensions asserted two lines above it"
)]
// The helpers that unwrap are the Linux and macOS tests' alone, so on Windows the expectation
// would go unfulfilled and fail the build (ADR 3377).
#![cfg_attr(
    any(target_os = "linux", target_os = "macos"),
    expect(
        clippy::unwrap_used,
        reason = "`unwrap` in a helper called only from tests should fail as loudly as it does \
                  inside one"
    )
)]

use std::time::Duration;

use pdf_sandbox::{Decoded, Isolation, Request, Sandbox, SandboxError};

mod symbol_dictionaries;

/// The processor budget the deadline test gives a decode: a small fraction of what the large
/// region costs, and long enough for the ordinary request beside it to be answered.
const DEADLINE: Duration = Duration::from_millis(250);

/// The `/JBIG2Globals` stream: segment 0, a symbol dictionary, page association 0.
///
/// ISO 32000-2 §7.4.7, part (b) of the worked example.
const GLOBALS: &[u8] = &[
    0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x32, 0x00, 0x00, 0x03, 0xFF, 0xFD,
    0xFF, 0x02, 0xFE, 0xFE, 0xFE, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x2A, 0xE2, 0x25,
    0xAE, 0xA9, 0xA5, 0xA5, 0x38, 0xB4, 0xD9, 0x99, 0x9C, 0x5C, 0x8E, 0x56, 0xEF, 0x0F, 0x87, 0x27,
    0xF2, 0xB5, 0x3D, 0x4E, 0x37, 0xEF, 0x79, 0x5C, 0xC5, 0x50, 0x6D, 0xFF, 0xAC,
];

/// The image `XObject`'s stream: segment 1, page information, and segment 2, an immediate
/// text region.
///
/// ISO 32000-2 §7.4.7, part (c) of the worked example.
const IMAGE: &[u8] = &[
    0x00, 0x00, 0x00, 0x01, 0x30, 0x00, 0x01, 0x00, 0x00, 0x00, 0x13, 0x00, 0x00, 0x00, 0x34, 0x00,
    0x00, 0x00, 0x42, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x02, 0x06, 0x20, 0x00, 0x01, 0x00, 0x00, 0x00, 0x1E, 0x00, 0x00, 0x00, 0x34, 0x00, 0x00,
    0x00, 0x42, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x10, 0x00, 0x00, 0x00,
    0x02, 0x31, 0xDB, 0x51, 0xCE, 0x51, 0xFF, 0xAC,
];

/// The dimensions the image dictionary in the same example declares.
const WIDTH: u32 = 52;
const HEIGHT: u32 = 66;

/// Names the probe a re-executed test binary should run.
#[cfg(any(target_os = "linux", target_os = "macos"))]
const PROBE_VARIABLE: &str = "PDF_SANDBOX_TEST_PROBE";

/// A file every user of the machine can read, which a confined probe must not.
///
/// `/proc/self/maps` on Linux, chosen over anything under `/etc` because it cannot be missing.
/// macOS has no `/proc`, and `/etc/hosts` is the file nothing installs and nothing removes.
#[cfg(target_os = "linux")]
const READABLE: &str = "/proc/self/maps";
#[cfg(target_os = "macos")]
const READABLE: &str = "/etc/hosts";

/// Exit code from a probe whose forbidden operation was refused.
#[cfg(any(target_os = "linux", target_os = "macos"))]
const REFUSED: i32 = 17;
/// Exit code from a probe whose forbidden operation *succeeded*, which is the failure.
#[cfg(any(target_os = "linux", target_os = "macos"))]
const ALLOWED: i32 = 18;
/// Exit code from a probe whose arrangement failed before it reached the mechanism it asks about,
/// or from a macOS probe whose operation failed with something other than `EPERM`.
#[cfg(any(target_os = "linux", target_os = "macos"))]
const UNEXPECTED: i32 = 20;
/// Exit code from a probe that decoded an image behind its own filter.
#[cfg(any(target_os = "linux", target_os = "macos"))]
const DECODED: i32 = 19;

fn request() -> Request<'static> {
    Request::Jbig2 {
        data: IMAGE,
        globals: GLOBALS,
        reduction: 1,
    }
}

#[test]
fn the_specifications_own_example_decodes() {
    let Decoded::Bilevel(image) = Sandbox::shared().decode(&request()).unwrap() else {
        panic!("JBIG2 must decode to bilevel samples");
    };

    assert_eq!((image.width, image.height), (WIDTH, HEIGHT));
    // Packed one bit per pixel with each row starting on a byte boundary: 52 pixels is
    // seven bytes, of which the last carries four used bits.
    assert_eq!(image.rows.len(), 7 * 66);

    // A decoder that returned a blank page would satisfy every check above. This is the one
    // that says something was actually drawn — and the sense of it is the filter's, not
    // JBIG2's: a set bit is white, so an all-ones buffer is the blank page.
    assert!(
        image.rows.iter().any(|byte| *byte != 0xFF),
        "the page came back blank"
    );
    assert!(
        image.rows.iter().any(|byte| *byte != 0x00),
        "the page came back solid black, which is the inversion being wrong"
    );

    // The text region segment's `SBNUMINSTANCES` field is 2 and the symbol dictionary holds
    // one symbol, so the page is the same glyph drawn twice — and it is, a letter C in the
    // upper half and again in the lower. Measuring both boxes is what turns "some ink
    // arrived" into a statement about *placement*: a symbol dictionary read at the wrong
    // offset, or a second instance decoded from exhausted arithmetic-coder state, gives two
    // marks of different sizes.
    let marks = ink_bounds(&image);
    assert_eq!(marks.len(), 2, "the page should carry exactly two marks");
    let [first, second] = marks.as_slice() else {
        unreachable!("just counted")
    };
    assert_eq!(
        (first.width, first.height),
        (second.width, second.height),
        "the two instances of one symbol must be the same size"
    );
    // Not a square: a bounding box that happened to be square could not tell the two axes
    // apart, so this assertion is what makes the previous one about both of them.
    assert_ne!(first.width, first.height);
}

/// Where a mark sits, in pixels.
#[derive(Debug)]
struct Mark {
    width: u32,
    height: u32,
}

/// The bounding box of each horizontal band of black pixels.
///
/// Bands rather than halves: splitting the page down the middle would need a row number
/// chosen by looking at the answer, and this derives the division from the image instead.
fn ink_bounds(image: &pdf_sandbox::Bilevel) -> Vec<Mark> {
    let row_bytes = image.width.div_ceil(8) as usize;
    // Black is a *clear* bit: this is the filter's sense, not JBIG2's.
    let black = |x: u32, y: u32| {
        let byte = image.rows[y as usize * row_bytes + (x / 8) as usize];
        (byte >> (7 - x % 8)) & 1 == 0
    };

    let mut marks: Vec<Mark> = Vec::new();
    let mut band: Option<(u32, u32, u32)> = None;
    for y in 0..=image.height {
        let extent = (y < image.height)
            .then(|| {
                let inked: Vec<u32> = (0..image.width).filter(|x| black(*x, y)).collect();
                inked.iter().min().copied().zip(inked.iter().max().copied())
            })
            .flatten();
        match (extent, band.as_mut()) {
            (Some((left, right)), Some(open)) => {
                open.0 = open.0.min(left);
                open.1 = open.1.max(right);
                open.2 += 1;
            }
            (Some((left, right)), None) => band = Some((left, right, 1)),
            (None, Some(open)) => {
                marks.push(Mark {
                    width: open.1 - open.0 + 1,
                    height: open.2,
                });
                band = None;
            }
            (None, None) => {}
        }
    }
    marks
}

#[test]
fn the_two_isolation_settings_produce_the_same_bytes() {
    // The flag must change where the work happens and nothing else. Both settings call the
    // same two functions, and this is what pins that: a divergence here would mean one of
    // the paths had grown a special case.
    let confined = Sandbox::shared().decode(&request()).unwrap();

    pdf_sandbox::set_isolation(Isolation::InProcess);
    let here = pdf_sandbox::decode(&request()).unwrap();
    pdf_sandbox::set_isolation(Isolation::Sandboxed);
    let confined_again = pdf_sandbox::decode(&request()).unwrap();

    assert_eq!(confined, here);
    assert_eq!(confined, confined_again);
}

#[test]
fn rubbish_is_refused_and_the_worker_survives_it() {
    let sandbox = Sandbox::shared();

    let error = sandbox
        .decode(&Request::Jbig2 {
            data: b"this is not a JBIG2 segment stream",
            globals: b"",
            reduction: 1,
        })
        .unwrap_err();
    assert!(
        matches!(error, SandboxError::Undecodable { .. }),
        "a malformed image must be a refusal, not a transport failure: {error}"
    );

    // The point of the previous assertion: a corpus hands a worker hundreds of malformed
    // images, and if each one cost a process the arrangement would be unusable. The same
    // worker answers the next request.
    assert!(sandbox.decode(&request()).is_ok());
}

/// A decode past the deadline is ended by the worker's kill, and the worker that replaces it
/// answers the next request.
///
/// `hayro-jbig2` has no limit to be given and no way to be asked to stop, so what ends a decode in
/// the confined path is the parent's budget of the worker's processor time and the kill that
/// follows it — thirty seconds for the shared worker, and [`DEADLINE`] for this sandbox of the
/// test's own. The decode is the largest bilevel image the filter produces, whose cost is its area.
///
/// **No wall-clock assertion on Linux, because the budget there is not wall clock** (ADR 3133): on
/// a loaded machine a quarter-second of processor time takes longer than a second to spend, and
/// the test would then measure the load. `TimedOut` is returned only by the processor budget — a
/// wall-clock ceiling's refusal is `Stalled` — so the variant is what says the budget, and not the
/// decode's end, ended it.
///
/// **Elsewhere the wall clock is the whole budget, and its refusal says so** (ADR 3133, ADR 3181):
/// with no `/proc` the parent has no reading of the worker's processor time, so it waits
/// [`DEADLINE`] of wall clock and kills the worker as `Stalled` after exactly that. Each platform's
/// answer is stated as its own, so that neither passes by the other's.
#[test]
fn a_decode_past_the_deadline_is_killed_and_the_next_request_answered() {
    let sandbox = Sandbox::with_timeout(DEADLINE);
    let large = symbol_dictionaries::one_region(1 << 14);
    let outcome = sandbox.decode(&Request::Jbig2 {
        data: &large,
        globals: &[],
        reduction: 1,
    });
    if cfg!(target_os = "linux") {
        assert!(
            matches!(outcome, Err(SandboxError::TimedOut)),
            "ended by the processor budget, not {outcome:?}"
        );
    } else {
        assert!(
            matches!(outcome, Err(SandboxError::Stalled { after }) if after == DEADLINE),
            "ended by the wall clock, the whole budget where no processor time is read, not \
             {outcome:?}"
        );
    }
    assert!(
        sandbox.decode(&request()).is_ok(),
        "the next request is answered"
    );
}

/// Each of the seven symbol dictionaries of minutes is refused by the codec's own bound in the
/// confined path, and the worker answers the next request (ADR 1447).
#[test]
fn each_symbol_dictionary_of_minutes_is_refused_by_the_codecs_bound() {
    let sandbox = Sandbox::with_timeout(symbol_dictionaries::BOUND_DEADLINE);
    for (name, framed) in symbol_dictionaries::INPUTS {
        let outcome = sandbox.decode(&symbol_dictionaries::request(framed));
        assert!(
            symbol_dictionaries::refused_by_the_codec(&outcome),
            "{name}: refused by the codec's bound, not {outcome:?}"
        );
        assert!(
            sandbox.decode(&request()).is_ok(),
            "{name}: the next request is answered"
        );
    }
}

#[test]
fn an_empty_image_is_refused_rather_than_returned() {
    let error = Sandbox::shared()
        .decode(&Request::Jpx {
            data: b"",
            indices: false,
        })
        .unwrap_err();
    assert!(matches!(error, SandboxError::Undecodable { .. }), "{error}");
}

#[test]
#[cfg(target_os = "linux")]
fn the_worker_reports_full_landlock_enforcement() {
    // This asserts a property of the machine as much as of the code, and that is deliberate:
    // this kernel supports every Landlock right the ruleset asks for, so anything less than
    // full enforcement here means the ruleset stopped being accepted — a silent weakening
    // that nothing else would notice.
    let confinement = Sandbox::shared().confinement().unwrap();
    assert_eq!(
        confinement.landlock,
        pdf_sandbox::lockdown::LandlockLevel::Enforced,
        "Landlock is not fully enforced on a kernel that supports it"
    );
    assert_eq!(confinement.address_space_limit, 1 << 30);
}

/// A worker started for full-resolution decodes is confined as the ordinary one is, with the
/// ceiling its budget states and no other (ADR 1333).
///
/// The budget is twice the ordinary worker's samples, so the ceiling is twice its gigabyte: the
/// ordinary ratio of sixteen bytes a sample, carried to the larger budget. Landlock and the
/// filter are the decoder's own, and a request over the budget is a refusal naming it rather
/// than a worker killed by its ceiling.
#[test]
#[cfg(target_os = "linux")]
fn a_worker_for_whole_decodes_is_confined_under_the_ceiling_its_budget_states() {
    let samples = 2 * pdf_sandbox::ORDINARY_SAMPLES;
    let sandbox = Sandbox::whole(samples);
    let confinement = sandbox.confinement().unwrap();
    assert_eq!(
        confinement.landlock,
        pdf_sandbox::lockdown::LandlockLevel::Enforced
    );
    assert!(confinement.is_enforced(), "{confinement:?}");
    assert_eq!(confinement.address_space_limit, 2 << 30);
    let error = sandbox
        .decode(&Request::JpxWhole {
            data: b"",
            indices: false,
            samples,
        })
        .unwrap_err();
    assert!(matches!(error, SandboxError::Undecodable { .. }), "{error}");
}

/// On macOS the worker reports a Seatbelt profile and the decoder's ceiling — which the process
/// that started it holds, since no process there can hold one on itself (ADR 4521).
#[test]
#[cfg(target_os = "macos")]
fn the_worker_reports_a_seatbelt_profile_and_its_ceiling() {
    let confinement = Sandbox::shared().confinement().unwrap();
    assert_eq!(
        confinement.system_calls,
        pdf_sandbox::lockdown::SystemCalls::Seatbelt
    );
    assert!(confinement.is_enforced(), "{confinement:?}");
    assert_eq!(confinement.address_space_limit, 1 << 30);
    assert_eq!(confinement.shortfall(), None);
}

/// A worker for full-resolution decodes reports the ceiling its budget states on macOS too, which
/// is the number its starting process then holds it to.
#[test]
#[cfg(target_os = "macos")]
fn a_worker_for_whole_decodes_reports_the_ceiling_its_budget_states() {
    let sandbox = Sandbox::whole(2 * pdf_sandbox::ORDINARY_SAMPLES);
    let confinement = sandbox.confinement().unwrap();
    assert!(confinement.is_enforced(), "{confinement:?}");
    assert_eq!(confinement.address_space_limit, 2 << 30);
}

/// A process that grows past the ceiling it is watched against is killed, and the watch says at
/// what footprint (ADR 4521).
///
/// The process is this test binary again, asked to write memory in 32 MiB steps until something
/// stops it; the watch is the only thing that will. A probe that is never stopped exits `ALLOWED`
/// after a few seconds, so the test cannot hang.
#[test]
#[cfg(target_os = "macos")]
fn a_process_past_its_watched_ceiling_is_killed() {
    use std::os::unix::process::ExitStatusExt as _;

    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "confined_probe", "--test-threads=1"])
        .env(PROBE_VARIABLE, "grow")
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let watch = pdf_sandbox::watch::Watch::start(child.id(), GROW_CEILING)
        .unwrap()
        .expect("a running child is watched");
    let status = child.wait().unwrap();
    assert_eq!(
        status.signal(),
        Some(9),
        "the child was not killed by its watch: {status:?}"
    );
    let footprint = watch.exceeded().expect("the watch says it killed");
    assert!(footprint > GROW_CEILING, "{footprint}");
    assert!(
        watch
            .sentence()
            .is_some_and(|sentence| sentence.contains("ceiling"))
    );
}

/// The ceiling [`a_process_past_its_watched_ceiling_is_killed`] watches its child against.
#[cfg(target_os = "macos")]
const GROW_CEILING: u64 = 256 << 20;

#[test]
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn a_confined_process_cannot_open_a_file() {
    // The same file opens unconfined, so a refusal below is the confinement's.
    assert!(
        std::fs::File::open(READABLE).is_ok(),
        "{READABLE} is not readable here"
    );
    assert_the_confinement_refuses("open");
}

#[test]
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn a_confined_process_cannot_reach_the_network() {
    assert_the_confinement_refuses("socket");
}

/// Asserts that `probe` was stopped by this platform's confinement and by nothing else: the
/// filter's kill on Linux ([`assert_the_filter_kills`]), and on macOS the profile's `EPERM`, which
/// leaves the process running to say so ([`refused`]).
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn assert_the_confinement_refuses(probe: &str) {
    #[cfg(target_os = "linux")]
    assert_the_filter_kills(probe);
    #[cfg(target_os = "macos")]
    {
        let status = run_probe(probe);
        assert_ne!(status.code(), Some(ALLOWED), "{probe}: permitted");
        assert!(
            refused(status),
            "{probe}: expected the profile's refusal, got {status:?}"
        );
    }
}

/// And a confined *decoder* cannot ask about a descriptor at all.
///
/// **The negative half of ADR 0888, and the one that says the widening is narrow.** The
/// interpreter profile admits `fcntl(fd, F_GETFD)` — one command of one call, because it is what
/// `OwnedFd::drop` asks before `close` and an interpreter is handed a descriptor per document.
/// A decoder is handed none and closes none, so [`Profile::Decoder`]'s list did not move, and this
/// is what fails if somebody ever "tidies" the rule into the shared list.
///
/// The descriptor asked about is standard input, which every child of [`run_probe`] holds: the
/// question is about the *filter* rather than about the descriptor, so the one that is certain to
/// exist is the right one to use.
///
/// [`Profile::Decoder`]: pdf_sandbox::lockdown::Profile::Decoder
#[test]
#[cfg(target_os = "linux")]
fn a_confined_decoder_cannot_ask_about_a_descriptor_at_all() {
    assert_the_filter_kills("fcntl");
}

/// Asserts that `probe` was killed by the seccomp filter, and by nothing else.
///
/// **The filter's `SIGSYS` is the only outcome that passes**, because it is the only one the
/// sandbox alone can produce. A probe that ends with a refusal it chose itself — an exit after its
/// call failed — proves nothing about the filter: under the profile's `RLIMIT_AS` an allocation the
/// probe makes on the way to the forbidden call can fail with `ENOMEM` first, and the probe then
/// reports "refused" for a call the filter never saw. That is how a filter that admitted the call
/// could pass (ADR 3525). Every call these probes make is absent from its profile's list, so the
/// kill is what the sandbox owes; a planted rule that admits one turns the kill into an exit, and
/// the test fails.
#[cfg(target_os = "linux")]
fn assert_the_filter_kills(probe: &str) {
    use std::os::unix::process::ExitStatusExt as _;
    let status = run_probe(probe);
    assert_ne!(status.code(), Some(ALLOWED), "{probe}: permitted");
    assert_eq!(
        status.signal(),
        Some(libc::SIGSYS),
        "{probe}: expected the filter's kill, got {status:?}"
    );
}

/// Whether a probe was stopped rather than served, on macOS.
///
/// One outcome counts: a Seatbelt profile answers an operation it does not name with `EPERM` and
/// leaves the process running, so the probe exits `REFUSED`. There is no signal to look for.
#[cfg(target_os = "macos")]
fn refused(status: std::process::ExitStatus) -> bool {
    status.code() == Some(REFUSED)
}

/// A process behind its own filter decodes in process on its own thread, and is not killed.
///
/// The in-process deadline decodes on a thread it starts, and starting one asks for `prctl`
/// (the thread's name), which the filter kills for: every JPEG 2000 and JBIG2 document the
/// confined viewer opened died of `SIGSYS` until a confined process took the synchronous path
/// (ADR 1447).
#[test]
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn a_confined_process_decodes_in_process_on_its_own_thread() {
    let status = run_probe("decode");
    assert_eq!(
        status.code(),
        Some(DECODED),
        "a confined in-process decode was killed or refused: {status:?}"
    );
}

/// **A confined interpreter makes threads and cannot fork** (review 2387 Y06, ADR 4060). Its filter
/// admits `clone` only with `CLONE_THREAD` set, so `clone(SIGCHLD)` — what `fork` is — is the
/// filter's kill; and a thread still starts, through `glibc`'s fallback from the `clone3` the
/// filter answers with `ENOSYS`. The thread is the control: a filter that refused every `clone`
/// would pass the first half and fail this one.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_interpreter_starts_threads_and_no_process() {
    assert_the_filter_kills("interpreter-fork");
    let status = run_probe("interpreter-thread");
    assert_eq!(
        status.code(),
        Some(ALLOWED),
        "a thread was refused: {status:?}"
    );
}

/// **A confined decoder makes threads and no process, and names none** (`doc/questions/A1609`
/// construction 1, ADR 4303). Its filter admits `clone` only with `CLONE_THREAD` set, as the
/// interpreter's does (ADR 4060), so every other flag set — `fork`'s bare exit signal, and the same
/// with a descriptor table or a parent shared — is the filter's kill, and a thread still starts and
/// joins. The thread is the control: a filter that refused every `clone` would pass the kills.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_decoder_starts_threads_and_no_process() {
    for probe in [
        "decoder-fork",
        "decoder-clone-files",
        "decoder-clone-parent",
    ] {
        assert_the_filter_kills(probe);
    }
    let status = run_probe("decoder-thread");
    assert_eq!(
        status.code(),
        Some(ALLOWED),
        "a thread was refused: {status:?}"
    );
}

/// **Neither a confined decoder nor a confined interpreter makes memory executable** (audit 2466
/// B02): an anonymous mapping asked for `PROT_EXEC`, and a written one made executable by
/// `mprotect`, are each the filter's kill, as they are the script worker's (ADR 1608). Both run
/// codecs with `unsafe` of their own, `zune-jpeg` among them (ADR 4305).
#[test]
#[cfg(target_os = "linux")]
fn neither_a_decoder_nor_an_interpreter_makes_memory_executable() {
    for probe in [
        "decoder-exec-map",
        "decoder-exec-protect",
        "interpreter-exec-map",
        "interpreter-exec-protect",
    ] {
        assert_the_filter_kills(probe);
    }
}

/// **No confined worker signals another process**, whatever kernel it runs on: `tgkill` naming the
/// process that started it is the filter's kill under every profile, and the `abort` a failed
/// allocation ends in, which is the same call naming the worker itself, still ends it as `SIGABRT`
/// (ADR 9737).
///
/// The signal is number 0, which asks whether one could be sent and sends none. The filter answers
/// before the call begins, so a kernel whose Landlock scopes refuse the signal as well answers
/// nothing here: without the filter's rule the probe ends with that refusal, or with the signal
/// permitted, and either fails.
#[test]
#[cfg(target_os = "linux")]
fn no_confined_worker_signals_another_process() {
    use std::os::unix::process::ExitStatusExt as _;
    for profile in ["decoder", "interpreter", "script", "media"] {
        assert_the_filter_kills(&format!("signals-{profile}-parent"));
        let status = run_probe(&format!("signals-{profile}-itself"));
        assert_eq!(
            status.signal(),
            Some(libc::SIGABRT),
            "{profile}: an abort was not one: {status:?}"
        );
    }
}

/// A confined decoder's thread has no name: naming one is `prctl(PR_SET_NAME)`, which its filter
/// does not admit, so a named thread is the filter's kill (ADR 4303). The pool the worker builds
/// for its bands names none, which is why it lives.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_decoder_names_no_thread() {
    assert_the_filter_kills("decoder-named-thread");
}

/// None of what a script worker is denied is reachable: a file, a socket, a descriptor's flags, a
/// thread, or memory made executable after it was written (ADR 1608).
///
/// The positive half — that the engine allocates, grows, frees and seeds inside the filter — is
/// `pdf-script-worker`'s own `end_to_end.rs`, run in the worker itself: a probe here runs on the
/// test harness's thread, whose allocator arena is not the single one the worker keeps, and asks
/// for calls the worker never makes.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_script_worker_reaches_none_of_what_its_profile_denies() {
    for probe in [
        "script-open",
        "script-socket",
        "script-fcntl",
        "script-thread",
        "script-exec",
    ] {
        assert_the_filter_kills(probe);
    }
}

/// None of what a media worker is denied is reachable either: the same file, socket, descriptor,
/// thread and executable memory, under `Profile::Media` (ADR 3297).
///
/// The positive half — that the worker reads, allocates, decodes and writes inside the filter — is
/// `pdf-media-worker`'s own `end_to_end.rs`, run in the worker itself.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_media_worker_reaches_none_of_what_its_profile_denies() {
    for probe in [
        "media-open",
        "media-socket",
        "media-fcntl",
        "media-thread",
        "media-exec",
    ] {
        assert_the_filter_kills(probe);
    }
}

/// The media worker's one widening is the ring's, and it is exactly that wide (ADR 3514): a
/// descriptor received on standard input maps shared and read-write; the same descriptor mapped
/// executable, or read-only, is the filter's kill; and a second descriptor, sent while the first is
/// held, never arrives — the profile's ceiling leaves one slot and the first fills it.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_media_worker_maps_its_ring_and_nothing_wider() {
    use std::os::unix::process::ExitStatusExt as _;

    let ring = run_probe;
    let status = ring("media-ring");
    assert_eq!(
        status.code(),
        Some(ALLOWED),
        "the ring maps shared and read-write: {status:?}"
    );
    for probe in ["media-ring-exec", "media-ring-read-only"] {
        let status = ring(probe);
        assert_eq!(
            status.signal(),
            Some(libc::SIGSYS),
            "{probe}: the filter's kill, got {status:?}"
        );
    }
    let status = ring("media-ring-second");
    assert_eq!(
        status.code(),
        Some(REFUSED),
        "a second descriptor is dropped by the kernel under the descriptor ceiling: {status:?}"
    );
}

/// Runs one probe in a fresh child and waits for it.
///
/// The child is this same test binary, re-executed with a filter that selects the one test
/// below. Confinement cannot be tested in the process doing the testing: it is irreversible
/// and process-wide, so the first thing it would break is the test harness.
///
/// **Under one allocator arena** (ADR 3525): the harness runs the probe on a thread of its own,
/// whose arena reserves more address space than the media worker's whole ceiling, so without it
/// every allocation after the confinement could fail for want of room — a refusal that is not the
/// filter's, and a permission that could never be seen (trap 13).
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn run_probe(probe: &str) -> std::process::ExitStatus {
    run_probe_with(probe, &[("MALLOC_ARENA_MAX", "1")])
}

/// [`run_probe`], with `variables` set in the child's environment.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn run_probe_with(probe: &str, variables: &[(&str, &str)]) -> std::process::ExitStatus {
    std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "confined_probe", "--test-threads=1"])
        .env(PROBE_VARIABLE, probe)
        .envs(variables.iter().copied())
        .output()
        .unwrap()
        .status
}

/// The child half of the two confinement tests, and not a test of anything by itself.
///
/// Run normally it does nothing, because the variable is unset. Run by [`run_probe`] it
/// confines itself and then attempts the thing the sandbox exists to prevent, reporting the
/// answer as an exit code — the only channel it has left.
#[test]
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn confined_probe() {
    let Ok(probe) = std::env::var(PROBE_VARIABLE) else {
        return;
    };

    if probe == "decode" {
        // The confined viewer's arrangement: the interpreter's profile, and its images decoded
        // in process because it can start no worker (ADR 0218).
        pdf_sandbox::lockdown::apply_for(pdf_sandbox::lockdown::Profile::Interpreter)
            .expect("a probe that cannot confine itself proves nothing");
        pdf_sandbox::set_isolation(Isolation::InProcess);
        let decoded = pdf_sandbox::decode(&request()).is_ok();
        std::process::exit(if decoded { DECODED } else { REFUSED });
    }

    #[cfg(target_os = "linux")]
    if let Some(denied) = probe.strip_prefix("script-") {
        script_probe(pdf_sandbox::lockdown::Profile::Script, denied);
    }
    #[cfg(target_os = "linux")]
    if let Some(ring) = probe.strip_prefix("media-ring") {
        ring_probe(ring);
    }
    #[cfg(target_os = "linux")]
    if let Some(denied) = probe.strip_prefix("media-") {
        script_probe(pdf_sandbox::lockdown::Profile::Media, denied);
    }
    #[cfg(target_os = "linux")]
    if let Some(probe) = probe.strip_prefix("interpreter-") {
        interpreter_probe(probe);
    }
    #[cfg(target_os = "linux")]
    if let Some(probe) = probe.strip_prefix("signals-") {
        signal_probe(probe);
    }
    #[cfg(target_os = "linux")]
    if let Some(probe) = probe.strip_prefix("decoder-") {
        decoder_probe(probe);
    }

    #[cfg(target_os = "macos")]
    if probe == "grow" {
        grow();
    }

    pdf_sandbox::lockdown::apply().expect("a probe that cannot confine itself proves nothing");

    let attempt: std::io::Result<()> = match probe.as_str() {
        // A file guaranteed to exist and to be readable by this user: a failure here has to be the
        // sandbox, not a missing file.
        "open" => std::fs::File::open(READABLE).map(drop),
        "socket" => std::net::UdpSocket::bind("127.0.0.1:0").map(drop),
        // `fcntl(0, F_GETFD)`. ADR 0888 admits exactly this for the *interpreter*; here it must
        // still be a kill, which is what makes that rule a narrowing rather than a habit.
        #[cfg(target_os = "linux")]
        "fcntl" => rustix::io::fcntl_getfd(std::io::stdin())
            .map(drop)
            .map_err(std::io::Error::from),
        other => panic!("no probe named {other}"),
    };

    std::process::exit(match attempt {
        Ok(()) => ALLOWED,
        // A Seatbelt profile refuses with `EPERM` and nothing else; any other error is the probe
        // failing for a reason of its own, which must not pass for the sandbox working.
        #[cfg(target_os = "macos")]
        Err(error) if error.kind() != std::io::ErrorKind::PermissionDenied => {
            eprintln!("probe {probe}: not a refusal: {error}");
            UNEXPECTED
        }
        Err(_) => REFUSED,
    });
}

/// Writes memory in 32 MiB steps, holding every step, until it is stopped — or exits `ALLOWED`
/// after [`GROW_FOR`], which only an unwatched process reaches.
///
/// Bounded by time rather than by bytes, so that a watch thread starved by a loaded test run still
/// has seconds to act; and the steps stop growing past eight times the ceiling, so an unwatched run
/// costs two gibibytes at most.
#[cfg(target_os = "macos")]
fn grow() -> ! {
    let started = std::time::Instant::now();
    let mut held = Vec::new();
    let step = 32 << 20;
    let mut total: u64 = 0;
    while started.elapsed() < GROW_FOR {
        if total < 8 * GROW_CEILING {
            // `black_box`, or an optimised build removes buffers nothing reads.
            held.push(std::hint::black_box(vec![1u8; step]));
            total += step as u64;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    std::hint::black_box(&held);
    std::process::exit(ALLOWED);
}

/// How long [`grow`] runs before it gives up on being stopped.
#[cfg(target_os = "macos")]
const GROW_FOR: Duration = Duration::from_secs(5);

/// The interpreter's process-creation probes: confine with `Profile::Interpreter`, then start a
/// thread, or fork, and say how it went in the exit code.
#[cfg(target_os = "linux")]
#[expect(
    clippy::expect_used,
    clippy::panic,
    reason = "the child half of a test, called only from `confined_probe`: a probe that cannot \
              confine itself, or is asked for a probe it does not have, should fail as loudly as \
              the test that started it"
)]
fn interpreter_probe(probe: &str) -> ! {
    pdf_sandbox::lockdown::apply_for(pdf_sandbox::lockdown::Profile::Interpreter)
        .expect("a probe that cannot confine itself proves nothing");
    let permitted = match probe {
        "thread" => std::thread::Builder::new()
            .spawn(|| ())
            .is_ok_and(|thread| thread.join().is_ok()),
        // `fork` as the kernel sees it: `clone` with no flag but the exit signal.
        "fork" => clone_with(libc::c_long::from(libc::SIGCHLD)),
        "exec-map" => executable_mapping(),
        "exec-protect" => memmap2::MmapMut::map_anon(4096)
            .and_then(memmap2::MmapMut::make_exec)
            .map(std::mem::forget)
            .is_ok(),
        other => panic!("no interpreter probe named {other}"),
    };
    std::process::exit(if permitted { ALLOWED } else { REFUSED });
}

/// The decoder's thread and process-creation probes: confine with `Profile::Decoder`, then start a
/// thread, a named thread, or a process by one of three flag sets, and say how it went in the exit
/// code (ADR 4303).
#[cfg(target_os = "linux")]
#[expect(
    clippy::panic,
    reason = "the child half of a test, called only from `confined_probe`: a probe it does not \
              have should fail as loudly as the test that started it"
)]
fn decoder_probe(probe: &str) -> ! {
    if pdf_sandbox::lockdown::apply().is_err() {
        std::process::exit(UNEXPECTED);
    }
    let signal = libc::c_long::from(libc::SIGCHLD);
    let permitted = match probe {
        "thread" => std::thread::Builder::new()
            .spawn(|| ())
            .is_ok_and(|thread| thread.join().is_ok()),
        "named-thread" => std::thread::Builder::new()
            .name("named".to_owned())
            .spawn(|| ())
            .is_ok_and(|thread| thread.join().is_ok()),
        "fork" => clone_with(signal),
        "clone-files" => clone_with(signal | libc::c_long::from(libc::CLONE_FILES)),
        "clone-parent" => clone_with(signal | libc::c_long::from(libc::CLONE_PARENT)),
        "exec-map" => executable_mapping(),
        "exec-protect" => memmap2::MmapMut::map_anon(4096)
            .and_then(memmap2::MmapMut::make_exec)
            .map(std::mem::forget)
            .is_ok(),
        other => panic!("no decoder probe named {other}"),
    };
    std::process::exit(if permitted { ALLOWED } else { REFUSED });
}

/// An anonymous mapping asked for executable from the start: `mmap` with `PROT_EXEC`, which no safe
/// call asks for, so this holds the third `unsafe` of this file. The mapping is never touched.
#[cfg(target_os = "linux")]
fn executable_mapping() -> bool {
    // SAFETY: a fresh anonymous mapping at an address the kernel chooses overlaps nothing this
    // process holds, and nothing reads, writes or runs it.
    let mapped = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            4096,
            libc::PROT_READ | libc::PROT_EXEC,
            libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
            -1,
            0,
        )
    };
    mapped != libc::MAP_FAILED
}

/// `<profile>-parent` signals the process that started this one, and `<profile>-itself` aborts.
#[cfg(target_os = "linux")]
#[expect(
    clippy::expect_used,
    clippy::panic,
    reason = "the child half of a test, called only from `confined_probe`: a probe that cannot \
              confine itself, or is asked for a probe it does not have, should fail as loudly as \
              the test that started it"
)]
fn signal_probe(probe: &str) -> ! {
    use pdf_sandbox::lockdown::Profile;
    // Asked before the confinement, which admits no `getppid`.
    let parent = std::os::unix::process::parent_id();
    let (profile, target) = probe
        .split_once('-')
        .expect("a probe names a profile and a target");
    pdf_sandbox::lockdown::apply_for(match profile {
        "decoder" => Profile::Decoder,
        "interpreter" => Profile::Interpreter,
        "script" => Profile::Script,
        "media" => Profile::Media,
        other => panic!("no profile named {other}"),
    })
    .expect("a probe that cannot confine itself proves nothing");
    let permitted = match target {
        "itself" => std::process::abort(),
        "parent" => {
            let parent = libc::c_long::from(parent);
            let nothing: libc::c_long = 0;
            // SAFETY: signal 0 is delivered to nobody, and the call reads no memory.
            unsafe { libc::syscall(libc::SYS_tgkill, parent, parent, nothing) == 0 }
        }
        other => panic!("no target named {other}"),
    };
    std::process::exit(if permitted { ALLOWED } else { REFUSED });
}

/// `clone` with `flags` and nothing else, as the kernel sees it, answering whether a child began.
///
/// No safe call asks for exactly this — `std::process::Command` opens and pipes before it clones,
/// and the filter would kill one of those first — so this holds the second `unsafe` of this file.
/// Every flag set a probe passes leaves out `CLONE_VM`, so a child that a wrong filter let through
/// has its own copy of the address space and does nothing in it but exit.
#[cfg(target_os = "linux")]
fn clone_with(flags: libc::c_long) -> bool {
    let none: libc::c_long = 0;
    // SAFETY: without `CLONE_VM` the child gets its own copy of the address space, as `fork` does;
    // the child does nothing but exit.
    let child = unsafe { libc::syscall(libc::SYS_clone, flags, none, none, none, none) };
    if child == 0 {
        std::process::exit(ALLOWED);
    }
    child > 0
}

/// The script and media workers' probes: confine with `profile` — `Profile::Script`, or
/// `Profile::Media`, which shares its list (ADR 3297) — then do one thing and say how it went in the
/// exit code.
#[cfg(target_os = "linux")]
#[expect(
    clippy::expect_used,
    clippy::panic,
    reason = "the child half of a test, called only from `confined_probe`: a probe that cannot \
              confine itself, or is asked for a probe it does not have, should fail as loudly as \
              the test that started it"
)]
fn script_probe(profile: pdf_sandbox::lockdown::Profile, probe: &str) -> ! {
    pdf_sandbox::lockdown::apply_for(profile)
        .expect("a probe that cannot confine itself proves nothing");
    // What a call that succeeded returns is forgotten rather than dropped: neither profile admits
    // `close`, so a drop would be the filter's kill *after* the forbidden call was served, and a
    // probe that read that kill as a refusal could not see the call admitted.
    let permitted = match probe {
        "open" => std::fs::File::open("/proc/self/maps")
            .map(std::mem::forget)
            .is_ok(),
        "socket" => std::net::UdpSocket::bind("127.0.0.1:0")
            .map(std::mem::forget)
            .is_ok(),
        "fcntl" => rustix::io::fcntl_getfd(std::io::stdin()).is_ok(),
        "thread" => std::thread::Builder::new()
            .spawn(|| ())
            .map(std::mem::forget)
            .is_ok(),
        // A written mapping made executable: `mprotect`, which the profile does not admit.
        "exec" => memmap2::MmapMut::map_anon(4096)
            .and_then(memmap2::MmapMut::make_exec)
            .map(std::mem::forget)
            .is_ok(),
        other => panic!("no script probe named {other}"),
    };
    std::process::exit(if permitted { ALLOWED } else { REFUSED });
}

/// The ring probes: two `memfd`s sent over a socket pair, the receiving end put on standard input,
/// everything else closed — the arrangement a host makes — then `Profile::Media`, then one thing.
///
/// No descriptor is dropped once confined, because `close` is not on the profile: a received one is
/// released from its owner, and the process exits before anything else would close it.
#[cfg(target_os = "linux")]
#[expect(
    clippy::expect_used,
    clippy::panic,
    reason = "the child half of a test, called only from `confined_probe`: a probe that cannot \
              arrange itself, or is asked for a probe it does not have, should fail as loudly as \
              the test that started it"
)]
fn ring_probe(probe: &str) -> ! {
    use std::os::fd::AsFd as _;

    use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags};

    /// One byte from standard input, the descriptor beside it released from its owner, and whether
    /// the kernel truncated what came beside it (`MSG_CTRUNC`); `None` where the read failed.
    fn receive_one() -> Option<(Option<std::os::fd::RawFd>, bool)> {
        use rustix::net::{RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, ReturnFlags};

        let mut byte = [0u8; 1];
        let mut space = [std::mem::MaybeUninit::<u8>::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut ancillary = RecvAncillaryBuffer::new(&mut space);
        let received = rustix::net::recvmsg(
            std::io::stdin(),
            &mut [std::io::IoSliceMut::new(&mut byte)],
            &mut ancillary,
            RecvFlags::empty(),
        )
        .ok()?;
        let mut arrived = None;
        for message in ancillary.drain() {
            if let RecvAncillaryMessage::ScmRights(mut rights) = message {
                arrived = rights.next().map(std::os::fd::IntoRawFd::into_raw_fd);
            }
        }
        Some((arrived, received.flags.contains(ReturnFlags::CTRUNC)))
    }

    let (sender, receiver) = std::os::unix::net::UnixStream::pair().expect("a socket pair");
    for _ in 0..2 {
        let object = rustix::fs::memfd_create("probe-ring", rustix::fs::MemfdFlags::CLOEXEC)
            .expect("a memfd");
        rustix::fs::ftruncate(&object, 4096).expect("sized");
        let rights = [object.as_fd()];
        let mut space = [std::mem::MaybeUninit::<u8>::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut ancillary = SendAncillaryBuffer::new(&mut space);
        assert!(ancillary.push(SendAncillaryMessage::ScmRights(&rights)));
        rustix::net::sendmsg(
            &sender,
            &[std::io::IoSlice::new(b"r")],
            &mut ancillary,
            SendFlags::empty(),
        )
        .expect("sent");
    }
    rustix::stdio::dup2_stdin(&receiver).expect("the socket as standard input");
    drop((sender, receiver));

    pdf_sandbox::lockdown::apply_for(pdf_sandbox::lockdown::Profile::Media)
        .expect("a probe that cannot confine itself proves nothing");
    let first = receive_one().and_then(|(arrived, _)| arrived);
    let permitted = match probe {
        "" => first.is_some_and(|object| {
            memmap2::MmapOptions::new()
                .len(4096)
                .map_raw(object)
                .is_ok()
        }),
        "-read-only" => first.is_some_and(|object| {
            memmap2::MmapOptions::new()
                .len(4096)
                .map_raw_read_only(object)
                .is_ok()
        }),
        // `PROT_READ | PROT_EXEC` of the ring itself. No safe call asks for an executable mapping
        // of a descriptor, so this probe holds the first `unsafe` of this file (ADR 3514).
        "-exec" => first.is_some_and(|object| {
            // SAFETY: the mapping is never dereferenced — the probe asks only whether the filter
            // admits the call — and the process exits on the next line either way.
            unsafe { memmap2::MmapOptions::new().len(4096).map_exec(object) }.is_ok()
        }),
        // The second descriptor's refusal is `RLIMIT_NOFILE`'s: the kernel drops it and says so
        // with `MSG_CTRUNC`. Anything else — the first not arriving, the read failing — is not that
        // mechanism, and says so with its own exit rather than passing as a refusal.
        "-second" => match (first, receive_one()) {
            (Some(_), Some((None, true))) => false,
            (Some(_), Some((Some(_), _))) => true,
            _ => std::process::exit(UNEXPECTED),
        },
        other => panic!("no ring probe named {other}"),
    };
    std::process::exit(if permitted { ALLOWED } else { REFUSED });
}
