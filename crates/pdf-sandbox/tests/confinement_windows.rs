//! What Windows' layers refuse, tested by doing it (ADR 5285).
//!
//! `confinement.rs`'s probes confine themselves, which is how Linux's filter and macOS's profile
//! are had. On Windows only the process that starts a worker can lay its layers on, so here the
//! test binary is started *as a worker is* — `pdf_sandbox::lockdown::run_as_a_worker`, the start
//! `pdf-sandbox` gives its own decoder — and asked to do one thing a layer exists to refuse. Each
//! test is a pair: the same probe started as an ordinary process is the control, and must succeed,
//! so that a refusal is the layer's and not the machine's.
//!
//! | probe | refused by |
//! |---|---|
//! | a file in this user's temporary folder opened | the `AppContainer`: "Access to files ... is restricted" |
//! | a connection to a listener on the loopback address | the `AppContainer` with no capability: no network |
//! | a device context created (`CreateDCW`, a GUI call) | win32k's system calls refused |
//! | `SeIncreaseWorkingSetPrivilege` enabled | the restricted token, which holds no privilege but the traverse check's |
//! | a program started | the job object, which admits one process, and the child-process policy |
//! | more memory committed than the decoder's ceiling | the job object's committed-memory ceiling |
//!
//! Every profile is started this way and gets the same pairs (ADR 5309): each runs in a container
//! of its own (`lockdown::container_for`) under its own ceiling (`lockdown::ceiling_of`), so the
//! commit pair is asked past *that* ceiling, and a third probe commits half of it, which the layers
//! must allow — the ceiling is the profile's, not a smaller one.
//!
//! **The container is had only where the program's folder grants it** (ADR 5197): CI's Windows
//! job grants its build directory, as it does for the print worker, and a machine that has not is
//! answered by [`the_worker_greets_with_every_windows_layer`] naming the grant.

#![cfg(windows)]
#![expect(
    clippy::expect_used,
    reason = "`expect` in a helper called only from tests should fail as loudly as it does inside \
              one"
)]

use std::ffi::OsStr;
use std::path::PathBuf;

use pdf_sandbox::lockdown::{Confinement, Profile, SystemCalls, WindowsLayers};

/// The argument that names the probe a re-started test binary runs; libtest reads it as a second
/// filter, which no test's name matches.
const PROBE: &str = "PROBE=";

/// Exit code from a probe whose operation was refused.
const REFUSED: u32 = 17;
/// Exit code from a probe whose operation succeeded, which under the layers is the failure.
const ALLOWED: u32 = 18;
/// Exit code from a probe that was not one this file knows.
const UNKNOWN: u32 = 20;

/// The decoder's own ceiling, which the probe's job object is given (`lockdown::ceiling`).
const CEILING: u64 = 1 << 30;

/// `winnt.h`'s `SE_INC_WORKING_SET_PRIVILEGE`, which every user holds and which a token made with
/// `DISABLE_MAX_PRIVILEGE` does not (ADR 5221).
const INCREASE_WORKING_SET_PRIVILEGE: u32 = 33;

fn this_binary() -> PathBuf {
    std::env::current_exe().expect("the test binary's own path")
}

/// `probe` run by a test binary started as `profile`'s worker is, and as an ordinary process.
fn confined_and_not_under(profile: Profile, probe: &str) -> (u32, u32) {
    let program = this_binary();
    let named = format!("{PROBE}{probe}");
    let arguments: [&OsStr; 4] = [
        OsStr::new("windows_probe"),
        OsStr::new("--exact"),
        OsStr::new("--test-threads=1"),
        OsStr::new(&named),
    ];
    let confined = pdf_sandbox::lockdown::run_under(profile, &program, &arguments)
        .expect("the probe was started as a worker is");
    let open = std::process::Command::new(&program)
        .args(arguments)
        .output()
        .expect("the probe was started")
        .status
        .code()
        .map_or(u32::MAX, i32::cast_unsigned);
    (confined, open)
}

/// Asserts the pair: refused under the layers, and allowed without them.
fn assert_refused_and_allowed(probe: &str) {
    assert_refused_and_allowed_under(Profile::Decoder, probe);
}

/// Asserts the pair for `profile`'s layers.
fn assert_refused_and_allowed_under(profile: Profile, probe: &str) {
    let (confined, open) = confined_and_not_under(profile, probe);
    assert_eq!(
        open, ALLOWED,
        "{probe}: the control was not allowed ({open:#x})"
    );
    assert_eq!(
        confined, REFUSED,
        "{probe}: not refused under {profile:?}'s layers ({confined:#x})"
    );
}

/// Asserts that `profile`'s layers allow a commit of half its ceiling, which the ceiling's being
/// the profile's own and not a smaller one requires.
fn assert_half_the_ceiling_is_allowed(profile: Profile) {
    let half = pdf_sandbox::lockdown::ceiling_of(profile) / 2;
    let (confined, open) = confined_and_not_under(profile, &format!("commit:{half}"));
    assert_eq!(open, ALLOWED, "the control was not allowed ({open:#x})");
    assert_eq!(
        confined, ALLOWED,
        "{profile:?}'s layers refused half its ceiling ({confined:#x})"
    );
}

/// The pairs every profile other than the decoder's is held to, the decoder's being the tests
/// above: a test per refused thing, and the half-ceiling commit the layers allow (ADR 5309).
macro_rules! a_profile_s_pairs {
    ($module:ident, $profile:expr) => {
        mod $module {
            use super::*;

            #[test]
            fn cannot_open_a_file() {
                let folder = tempfile::tempdir().expect("a folder of this user's");
                let file = folder.path().join("readable.txt");
                std::fs::write(&file, b"this user's").expect("written");
                assert_refused_and_allowed_under($profile, &format!("open:{}", file.display()));
            }

            #[test]
            fn cannot_reach_the_network() {
                let listener =
                    std::net::TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
                let port = listener.local_addr().expect("its address").port();
                assert_refused_and_allowed_under($profile, &format!("connect:{port}"));
            }

            #[test]
            fn cannot_make_a_gui_call() {
                assert_refused_and_allowed_under($profile, "device-context");
            }

            #[test]
            fn cannot_enable_a_privilege() {
                assert_refused_and_allowed_under($profile, "privilege");
            }

            #[test]
            fn cannot_start_a_program() {
                assert_refused_and_allowed_under($profile, "process");
            }

            #[test]
            fn cannot_commit_past_its_ceiling() {
                let past = pdf_sandbox::lockdown::ceiling_of($profile);
                assert_refused_and_allowed_under($profile, &format!("commit:{}", past + past / 4));
            }

            #[test]
            fn may_commit_half_its_ceiling() {
                assert_half_the_ceiling_is_allowed($profile);
            }
        }
    };
}

a_profile_s_pairs!(interpreter, Profile::Interpreter);
a_profile_s_pairs!(script, Profile::Script);
a_profile_s_pairs!(media, Profile::Media);

#[test]
fn the_decoder_may_commit_half_its_ceiling() {
    assert_half_the_ceiling_is_allowed(Profile::Decoder);
}

#[test]
fn the_worker_greets_with_every_windows_layer() {
    let program = this_binary();
    let folder_grants =
        windows_sandbox::container_may_run(program.as_os_str(), pdf_sandbox::lockdown::CONTAINER);
    assert_eq!(
        folder_grants,
        Ok(true),
        "this build directory does not grant ALL APPLICATION PACKAGES read and execute, so no \
         worker in it can be started in its AppContainer: `icacls <dir> /grant \
         *S-1-15-2-1:(OI)(CI)(RX) /T` grants it (ADR 5197)"
    );
    let confinement = pdf_sandbox::Sandbox::shared()
        .confinement()
        .expect("a worker greeted");
    assert_eq!(
        confinement,
        Confinement {
            landlock: pdf_sandbox::lockdown::LandlockLevel::Unavailable,
            address_space_limit: CEILING,
            system_calls: SystemCalls::Windows(WindowsLayers {
                app_container: true,
                win32k_refused: true,
                restricted_token: true,
                sole_process: true,
            }),
        }
    );
    assert!(confinement.is_enforced());
    assert_eq!(confinement.shortfall(), None);
}

#[test]
fn a_confined_process_cannot_open_a_file() {
    let folder = tempfile::tempdir().expect("a folder of this user's");
    let file = folder.path().join("readable.txt");
    std::fs::write(&file, b"this user's").expect("written");
    assert_refused_and_allowed(&format!("open:{}", file.display()));
}

#[test]
fn a_confined_process_cannot_reach_the_network() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
    let port = listener.local_addr().expect("its address").port();
    assert_refused_and_allowed(&format!("connect:{port}"));
}

#[test]
fn a_confined_process_cannot_make_a_gui_call() {
    assert_refused_and_allowed("device-context");
}

#[test]
fn a_confined_process_cannot_enable_a_privilege() {
    assert_refused_and_allowed("privilege");
}

#[test]
fn a_confined_process_cannot_start_a_program() {
    assert_refused_and_allowed("process");
}

#[test]
fn a_confined_process_cannot_commit_past_its_ceiling() {
    assert_refused_and_allowed("commit");
}

/// No worker of this crate's is ended for the processor time it has used (ADR 10610): a page worker
/// lives as long as its window, and a film as long as it plays. The starter is the one place a time
/// is stated, so each profile's own job object is read from inside it.
#[test]
fn no_profile_s_worker_is_held_to_a_processor_time() {
    for profile in [
        Profile::Decoder,
        Profile::Interpreter,
        Profile::Script,
        Profile::Media,
    ] {
        let ended = pdf_sandbox::lockdown::run_under(
            profile,
            &this_binary(),
            &[
                OsStr::new("windows_probe"),
                OsStr::new("--exact"),
                OsStr::new("--nocapture"),
                OsStr::new("--test-threads=1"),
                OsStr::new(&format!("{PROBE}no-processor-time")),
            ],
        )
        .expect("the probe runs");
        assert_eq!(ended, ALLOWED, "{profile:?}");
    }
}

/// A program started beside a worker holds none of the worker's pipes (ADR 9740): each worker's
/// output ends when the worker does, however many programs that outlive it another thread is
/// starting. One that held an end would keep [`run_under`]'s read waiting until it closed.
///
/// [`run_under`]: pdf_sandbox::lockdown::run_under
#[test]
fn a_program_started_beside_a_worker_holds_none_of_its_pipes() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    const SLEEPS: Duration = Duration::from_secs(60);
    let done = AtomicBool::new(false);
    let program = this_binary();
    let waited = std::thread::scope(|scope| {
        scope.spawn(|| {
            let mut started = Vec::new();
            while !done.load(Ordering::Acquire) && started.len() < 200 {
                let mut sleeper = std::process::Command::new(&program);
                sleeper
                    .args(["windows_probe", "--exact", "--test-threads=1"])
                    .arg(format!("{PROBE}sleep:{}", SLEEPS.as_secs()))
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null());
                started.push(windows_sandbox::spawn_apart(&mut sleeper).expect("a sleeper"));
            }
            while !done.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(10));
            }
            for mut sleeper in started {
                let _ = sleeper.kill();
                let _ = sleeper.wait();
            }
        });
        let arguments: [&OsStr; 2] = [OsStr::new("no_test_has_this_name"), OsStr::new("--exact")];
        let longest = (0..20)
            .map(|_| {
                let began = Instant::now();
                let ran = pdf_sandbox::lockdown::run_under(Profile::Decoder, &program, &arguments);
                (ran.is_ok(), began.elapsed())
            })
            .collect::<Vec<_>>();
        done.store(true, Ordering::Release);
        longest
    });
    assert!(waited.iter().all(|(ran, _)| *ran), "{waited:?}");
    assert!(
        waited.iter().all(|(_, took)| *took < SLEEPS / 2),
        "a worker's output outlived it: {waited:?}"
    );
}

/// The child half of the pairs above, and not a test of anything by itself: run without a
/// [`PROBE`] argument it does nothing.
#[test]
fn windows_probe() {
    let Some(probe) =
        std::env::args().find_map(|argument| argument.strip_prefix(PROBE).map(str::to_owned))
    else {
        return;
    };
    let allowed = if let Some(path) = probe.strip_prefix("open:") {
        std::fs::File::open(path).is_ok()
    } else if let Some(port) = probe.strip_prefix("connect:") {
        let port: u16 = port.parse().unwrap_or(0);
        std::net::TcpStream::connect(("127.0.0.1", port)).is_ok()
    } else if probe == "device-context" {
        windows_sandbox::opens_device_context("DISPLAY", None).is_ok()
    } else if probe == "privilege" {
        windows_sandbox::enables_privilege(INCREASE_WORKING_SET_PRIVILEGE).is_ok()
    } else if let Some(seconds) = probe.strip_prefix("sleep:") {
        std::thread::sleep(std::time::Duration::from_secs(seconds.parse().unwrap_or(0)));
        true
    } else if probe == "process" {
        // This program again, which every layer lets the probe read and execute, asked for its list
        // of tests and nothing else.
        std::process::Command::new(this_binary())
            .arg("--list")
            .output()
            .is_ok_and(|listed| listed.status.success())
    } else if probe == "no-processor-time" {
        windows_sandbox::job_processor_time() == Ok(None)
    } else if probe == "commit" {
        // A quarter more than the ceiling, committed by the allocator in one reservation.
        let past = usize::try_from(CEILING + CEILING / 4).unwrap_or(usize::MAX);
        Vec::<u8>::new().try_reserve_exact(past).is_ok()
    } else if let Some(bytes) = probe.strip_prefix("commit:") {
        // The bytes named, committed by the allocator in one reservation.
        let bytes = bytes.parse::<usize>().unwrap_or(usize::MAX);
        Vec::<u8>::new().try_reserve_exact(bytes).is_ok()
    } else {
        std::process::exit(i32::try_from(UNKNOWN).unwrap_or(i32::MAX));
    };
    let code = if allowed { ALLOWED } else { REFUSED };
    std::process::exit(i32::try_from(code).unwrap_or(i32::MAX));
}
