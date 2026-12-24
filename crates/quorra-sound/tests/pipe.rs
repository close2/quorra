//! The window's half and the helper's half over real pipes: once in process with a recording device,
//! and once with the helper program itself (ADR 3317), on Linux on devices an ALSA configuration
//! of the test's own names — alsa-lib's `null` PCM, which opens and plays anywhere, and a card no
//! machine has — so that the open and the refusal are each judged rather than either accepted
//! (ADR 8121). Neither is a sound anyone hears.

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

#[cfg(unix)]
#[path = "../../../tools/conformance/test-support/runnable.rs"]
mod runnable;

use quorra_sound::{Device, Format, Helper, HelperError, Pass, Progress, Report};

/// What the recording device saw.
#[derive(Debug, Default)]
struct Record {
    /// Each pass's samples, read from the one copy the helper holds.
    started: Vec<Vec<f32>>,
    stops: usize,
    pauses: usize,
}

/// The frames the double says the device had reached at a pause.
const REACHED: u64 = 7;

/// The device's double: when `ends` holds it plays a pass as fast as its samples arrive — on a
/// thread of its own, as a device does, so that a pass can start before its sound is whole — and
/// reports half its frames, then all of them, then its end. It refuses a pass of no frames.
struct Recording {
    record: Arc<Mutex<Record>>,
    ends: bool,
    playing: Option<std::thread::JoinHandle<()>>,
}

impl Device for Recording {
    fn format(&self) -> Format {
        Format {
            rate: 44_100,
            channels: 2,
        }
    }

    fn start(&mut self, pass: Pass, mut report: Report) -> Result<(), String> {
        if pass.frames == 0 {
            return Err("nothing to play".to_owned());
        }
        let from = usize::try_from(pass.from)
            .unwrap_or(usize::MAX)
            .saturating_mul(2);
        let end = usize::try_from(pass.frames)
            .unwrap_or(usize::MAX)
            .saturating_mul(2)
            .saturating_add(from);
        let mut reader = pass.held.reader(from, end);
        let record = Arc::clone(&self.record);
        if !self.ends {
            recorded(&record).started.push(Vec::new());
            return Ok(());
        }
        self.playing = Some(std::thread::spawn(move || {
            let mut samples = Vec::new();
            let mut buffer = [0.0_f32; 64];
            let deadline = std::time::Instant::now().checked_add(Duration::from_secs(10));
            loop {
                let read = reader.read(&mut buffer);
                samples.extend_from_slice(buffer.get(..read.copied).unwrap_or_default());
                if read.over || deadline.is_none_or(|deadline| std::time::Instant::now() > deadline)
                {
                    break;
                }
                if read.copied == 0 {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            let frames = u64::try_from(samples.len() / 2).unwrap_or(u64::MAX);
            recorded(&record).started.push(samples);
            report(Progress::Played(frames / 2));
            report(Progress::Played(frames));
            report(Progress::Ended);
        }));
        Ok(())
    }

    fn pause(&mut self) -> Option<u64> {
        let mut record = recorded(&self.record);
        record.pauses = record.pauses.saturating_add(1);
        Some(REACHED)
    }

    fn stop(&mut self) {
        if let Some(playing) = self.playing.take() {
            let _ = playing.join();
        }
        let mut record = recorded(&self.record);
        record.stops = record.stops.saturating_add(1);
    }
}

/// The record, read.
fn recorded(record: &Arc<Mutex<Record>>) -> std::sync::MutexGuard<'_, Record> {
    record.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The helper's half, serving on a thread.
type Serving = std::thread::JoinHandle<Result<(), quorra_sound::wire::WireError>>;

/// A helper, its device's record, and its serving thread.
type Served = (Helper, Arc<Mutex<Record>>, Serving);

/// A helper served on a thread over two pipes, and what its device recorded.
fn served(ends: bool) -> Result<Served, Box<dyn std::error::Error>> {
    let (orders_read, orders_write) = std::io::pipe()?;
    let (replies_read, replies_write) = std::io::pipe()?;
    let record = Arc::new(Mutex::new(Record::default()));
    let device = Recording {
        record: Arc::clone(&record),
        ends,
        playing: None,
    };
    let serving = std::thread::spawn(move || {
        quorra_sound::serve(orders_read, replies_write, move || Ok(device))
    });
    let helper = Helper::over(orders_write, replies_read)?;
    Ok((helper, record, serving))
}

/// What a pass's report said, and of which pass.
type Said = (u32, Progress);

/// A report that sends everything it is told, with `which`.
fn ended_into(sender: std::sync::mpsc::Sender<Said>, which: u32) -> Report {
    Box::new(move |said| {
        let _ = sender.send((which, said));
    })
}

/// The next sound to reach its end, with the frame counts reported for it on the way; the reason,
/// where it failed or said nothing for ten seconds.
fn next(ends: &Receiver<Said>) -> Result<(u32, Vec<u64>), String> {
    let mut played = Vec::new();
    loop {
        let said = ends.recv_timeout(Duration::from_secs(10));
        match said.map_err(|error| error.to_string())? {
            (which, Progress::Ended) => return Ok((which, played)),
            (which, Progress::Failed(why)) => return Err(format!("pass {which} failed: {why}")),
            (_, Progress::Played(frames) | Progress::Heard(frames)) => played.push(frames),
        }
    }
}

/// The sound whole, then complete: what [`Helper::load`], [`Helper::append`] and
/// [`Helper::complete`] send for a sound already in hand.
fn sent(helper: &mut Helper, samples: &[f32]) -> Result<(), HelperError> {
    helper.load()?;
    helper.append(samples)?;
    helper.complete()
}

#[test]
fn a_sound_is_held_once_and_each_pass_reads_it() {
    let (mut helper, record, serving) = served(true).expect("served");
    assert_eq!(
        helper.format(),
        Format {
            rate: 44_100,
            channels: 2
        }
    );
    let samples: Vec<f32> = (0..100_000_u32)
        .map(|n| if n % 2 == 0 { 0.25 } else { -0.25 })
        .collect();
    sent(&mut helper, &samples).expect("sent");
    let (ends, ended) = channel();
    helper
        .play(0, u64::MAX, ended_into(ends.clone(), 1))
        .expect("started");
    // 100,000 samples of two channels are 50,000 frames: the device's counts cross the wire as
    // the media clock reads them (ADR 3342).
    assert_eq!(next(&ended), Ok((1, vec![25_000, 50_000])));
    // A repeat is a pass over the same copy, which nothing sends again (ADR 3457).
    helper
        .play(49_999, 10, ended_into(ends.clone(), 2))
        .expect("started");
    assert_eq!(next(&ended), Ok((2, vec![0, 1])));
    sent(&mut helper, &[0.5, -0.5]).expect("sent");
    helper
        .play(0, u64::MAX, ended_into(ends, 3))
        .expect("started");
    assert_eq!(next(&ended), Ok((3, vec![0, 1])));
    drop(helper);
    serving
        .join()
        .expect("the helper's half ended at the pipe's end")
        .expect("every order was read");
    let record = recorded(&record);
    assert_eq!(
        record.started,
        vec![samples, vec![0.25, -0.25], vec![0.5, -0.5]]
    );
}

/// A pass starts on the first run and plays the runs that follow as they arrive; it ends only once
/// the sound is said complete (ADR 3457).
#[test]
fn a_pass_starts_before_its_sound_is_whole() {
    let (mut helper, record, serving) = served(true).expect("served");
    helper.load().expect("a new sound");
    helper.append(&[0.1, 0.2]).expect("the first run");
    let (ends, ended) = channel();
    helper
        .play(0, u64::MAX, ended_into(ends, 1))
        .expect("started on the first run");
    helper
        .append(&[0.3, 0.4, 0.5, 0.6])
        .expect("the second run");
    helper.complete().expect("its end");
    assert_eq!(next(&ended), Ok((1, vec![1, 3])));
    drop(helper);
    serving
        .join()
        .expect("ended")
        .expect("every order was read");
    assert_eq!(
        recorded(&record).started,
        vec![vec![0.1, 0.2, 0.3, 0.4, 0.5, 0.6]]
    );
}

#[test]
fn a_stop_is_carried_and_a_stopped_sound_s_end_is_not_called() {
    let (mut helper, record, serving) = served(false).expect("served");
    sent(&mut helper, &[0.25; 64]).expect("sent");
    let (ends, ended) = channel();
    helper
        .play(0, u64::MAX, ended_into(ends, 1))
        .expect("started");
    helper.stop();
    drop(helper);
    serving
        .join()
        .expect("ended")
        .expect("every order was read");
    assert_eq!(ended.try_recv().ok(), None);
    // One at the new sound, one before the pass, the order's, and one at the end of the input.
    assert_eq!(recorded(&record).stops, 4);
}

/// A pause stops the pass and brings back the frame the device reached; a pause with nothing
/// sounding brings back nothing (ADR 3458).
#[test]
fn a_pause_says_where_the_device_reached() {
    let (mut helper, record, serving) = served(false).expect("served");
    sent(&mut helper, &[0.25; 64]).expect("sent");
    let (ends, ended) = channel();
    helper
        .play(0, u64::MAX, ended_into(ends, 1))
        .expect("started");
    assert_eq!(helper.pause().expect("answered"), Some(REACHED));
    assert_eq!(helper.pause().expect("answered"), None);
    drop(helper);
    serving
        .join()
        .expect("ended")
        .expect("every order was read");
    assert_eq!(ended.try_recv().ok(), None);
    assert_eq!(recorded(&record).pauses, 2);
}

#[test]
fn a_sound_the_device_refuses_is_said() {
    let (mut helper, _record, serving) = served(true).expect("served");
    sent(&mut helper, &[1.0, 1.0]).expect("sent");
    let (ends, ended) = channel();
    let refused = helper.play(0, 0, ended_into(ends.clone(), 1));
    assert!(
        matches!(&refused, Err(HelperError::Refused(why)) if why == "nothing to play"),
        "{refused:?}"
    );
    // The helper is still there for the next pass.
    helper
        .play(0, u64::MAX, ended_into(ends, 2))
        .expect("started");
    assert_eq!(next(&ended), Ok((2, vec![0, 1])));
    drop(helper);
    serving
        .join()
        .expect("ended")
        .expect("every order was read");
}

/// A pass's report, whose terminal word is sent on: its end, or why it failed.
fn terminal_into(sender: std::sync::mpsc::Sender<Result<(), String>>) -> Report {
    Box::new(move |said| match said {
        Progress::Ended => {
            let _ = sender.send(Ok(()));
        }
        Progress::Failed(why) => {
            let _ = sender.send(Err(why));
        }
        Progress::Played(_) | Progress::Heard(_) => {}
    })
}

/// A helper's pipe that ends while a pass sounds ends that pass: its report is told it failed,
/// rather than left waiting for an end no reply will bring (2389-S03, ADR 8186). The helper's half
/// is written by hand here: it opens, answers the pass's start, and ends.
#[test]
fn a_helper_that_dies_mid_pass_ends_the_pass() {
    use quorra_sound::wire::{Order, Reply, read_order, write_reply};
    let (mut orders_read, orders_write) = std::io::pipe().expect("a pipe");
    let (replies_read, mut replies_write) = std::io::pipe().expect("a pipe");
    let dying = std::thread::spawn(move || {
        write_reply(
            &mut replies_write,
            &Reply::Opened(Format {
                rate: 8000,
                channels: 1,
            }),
        )?;
        while let Some(order) = read_order(&mut orders_read)? {
            if let Order::Play { serial, .. } = order {
                write_reply(&mut replies_write, &Reply::Started(serial))?;
                break;
            }
        }
        // The pipe ends here, as a helper's does when it crashes or is killed mid-pass.
        drop(replies_write);
        Ok::<_, quorra_sound::wire::WireError>(orders_read)
    });
    let mut helper = Helper::over(orders_write, replies_read).expect("the helper opened");
    sent(&mut helper, &[0.0; 800]).expect("the sound is sent");
    let (told, terminal) = channel();
    helper
        .play(0, 800, terminal_into(told))
        .expect("the pass started");
    let ended = terminal.recv_timeout(Duration::from_secs(1));
    assert!(
        matches!(&ended, Ok(Err(why)) if why.contains("ended")),
        "the pass's report hears why it ended: {ended:?}"
    );
    let _ = dying.join();
}

/// A device that fails while a pass sounds ends the pass through the wire's own reply, with the
/// device's sentence (2389-S03, ADR 8186).
#[test]
fn a_device_that_fails_mid_pass_ends_the_pass_with_its_reason() {
    let (orders_read, orders_write) = std::io::pipe().expect("a pipe");
    let (replies_read, replies_write) = std::io::pipe().expect("a pipe");
    let serving =
        std::thread::spawn(move || quorra_sound::serve(orders_read, replies_write, || Ok(Failing)));
    let mut helper = Helper::over(orders_write, replies_read).expect("the helper opened");
    sent(&mut helper, &[0.0; 800]).expect("the sound is sent");
    let (told, terminal) = channel();
    helper
        .play(0, 400, terminal_into(told))
        .expect("the pass started");
    let ended = terminal.recv_timeout(Duration::from_secs(1));
    assert!(
        matches!(&ended, Ok(Err(why)) if why.contains("the device was unplugged")),
        "{ended:?}"
    );
    drop(helper);
    serving
        .join()
        .expect("ended")
        .expect("every order was read");
}

/// A device that starts a pass and fails at once, as `cpal`'s error callback reports one.
struct Failing;

impl Device for Failing {
    fn format(&self) -> Format {
        Format {
            rate: 8000,
            channels: 1,
        }
    }

    fn start(&mut self, _pass: Pass, mut report: Report) -> Result<(), String> {
        report(Progress::Failed("the device was unplugged".to_owned()));
        Ok(())
    }

    fn pause(&mut self) -> Option<u64> {
        None
    }

    fn stop(&mut self) {}
}

#[test]
fn a_device_that_will_not_open_is_said_and_the_helper_ends() {
    let (orders_read, orders_write) = std::io::pipe().expect("a pipe");
    let (replies_read, replies_write) = std::io::pipe().expect("a pipe");
    let serving = std::thread::spawn(move || {
        quorra_sound::serve(orders_read, replies_write, || {
            Err::<Recording, _>("no device here".to_owned())
        })
    });
    let opened = Helper::over(orders_write, replies_read);
    assert!(
        matches!(&opened, Err(HelperError::NoDevice(why)) if why == "no device here"),
        "{opened:?}"
    );
    serving
        .join()
        .expect("ended")
        .expect("every order was read");
}

/// The helper program started on an ALSA configuration this test writes, through a stand-in that
/// sets `ALSA_CONFIG_PATH` and runs the real program: the device the program opens is the one the
/// configuration names, never whatever this machine's default output is (ADR 8121).
///
/// alsa-lib reads the configuration again when a stream opens, so the directory that holds it is
/// returned with the helper and removed when that is dropped, after the helper.
#[cfg(target_os = "linux")]
#[expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot be written fails the test that asked for it"
)]
fn helper_on(configuration: &str, name: &str) -> (Result<Helper, HelperError>, Written) {
    let program = std::path::PathBuf::from(env!("CARGO_BIN_EXE_quorra-sound"));
    let directory =
        std::env::temp_dir().join(format!("quorra-sound-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let directory = Written(directory);
    let alsa = directory.0.join("alsa.conf");
    std::fs::write(&alsa, configuration).expect("the configuration is written");
    let stand_in = directory.0.join("quorra-sound");
    runnable::write_runnable(
        &stand_in,
        format!(
            "#!/bin/sh\nALSA_CONFIG_PATH='{}' exec '{}'\n",
            alsa.display(),
            program.display()
        ),
    )
    .expect("written runnable");
    (Helper::spawn(&stand_in), directory)
}

/// A directory this test wrote, removed when it is dropped.
#[cfg(target_os = "linux")]
struct Written(std::path::PathBuf);

#[cfg(target_os = "linux")]
impl Drop for Written {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The program itself opens the device it is given, says its format, and plays a pass to its end.
///
/// The device is alsa-lib's own `null` PCM, which takes whatever is written and discards it, so
/// the run is the same on a desktop with a card and on a build machine with none: the open is
/// judged, not one of two outcomes accepted (review 2482's I03, ADR 8121).
#[cfg(target_os = "linux")]
#[test]
fn the_helper_program_opens_the_device_it_is_given_and_plays_on_it() {
    let (helper, _written) = helper_on("pcm.!default { type null }\n", "null");
    let mut helper = helper.expect("the null device opens");
    let format = helper.format();
    assert!(format.rate > 0 && format.channels > 0, "{format:?}");
    let samples = vec![0.0_f32; usize::from(format.channels) * 512];
    sent(&mut helper, &samples).expect("sent");
    let (ends, ended) = channel();
    helper
        .play(0, u64::MAX, ended_into(ends, 1))
        .expect("the pass starts on the null device");
    let (which, _) = next(&ended).expect("the pass ends");
    assert_eq!(which, 1);
}

/// And a device that cannot be opened is said in a sentence of the program's, rather than a
/// pass: the configuration names a card no machine has.
#[cfg(target_os = "linux")]
#[test]
fn the_helper_program_says_why_a_device_it_is_given_does_not_open() {
    let (refused, _written) = helper_on("pcm.!default { type hw card 31 device 31 }\n", "absent");
    match refused {
        Err(HelperError::NoDevice(why)) => {
            assert!(why.contains("audio output device"), "{why}");
        }
        other => panic!("a card that is not there opened: {other:?}"),
    }
}

#[test]
fn a_missing_helper_is_said_by_name() {
    let missing = std::env::temp_dir().join("quorra-sound-that-is-not-there");
    let error = Helper::spawn(&missing).expect_err("there is no such program");
    assert!(matches!(error, HelperError::Missing { .. }), "{error:?}");
    assert!(error.to_string().contains("was not found"), "{error}");
}

/// What a machine without `libasound.so.2` does to the helper: its loader exits with 127 before
/// `main`. A stand-in that exits the same way is said as a missing library.
#[cfg(unix)]
#[test]
fn a_helper_the_loader_refuses_is_said_as_a_missing_library() {
    let directory =
        std::env::temp_dir().join(format!("quorra-sound-loader-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let stand_in = directory.join("quorra-sound");
    runnable::write_runnable(&stand_in, "#!/bin/sh\nexit 127\n").expect("written runnable");
    let error = Helper::spawn(&stand_in).expect_err("the stand-in says nothing");
    let _ = std::fs::remove_dir_all(&directory);
    assert!(
        matches!(error, HelperError::Ended(Some(status)) if status.code() == Some(127)),
        "{error:?}"
    );
    assert!(error.to_string().contains("libasound.so.2"), "{error}");
}

/// The positive half of `viewer-ui`'s `no_audio_library` test: the helper is where `libasound` is
/// linked, so the same reading of the dynamic section finds it here.
#[cfg(target_os = "linux")]
#[test]
fn the_helper_is_where_libasound_is_linked() {
    let program = env!("CARGO_BIN_EXE_quorra-sound");
    let dynamic = std::process::Command::new("readelf")
        .args(["-d", program])
        .output()
        .expect("readelf runs (binutils)");
    assert!(dynamic.status.success());
    let text = String::from_utf8_lossy(&dynamic.stdout);
    assert!(
        text.lines()
            .any(|line| line.contains("(NEEDED)") && line.contains("libasound")),
        "{text}"
    );
}
