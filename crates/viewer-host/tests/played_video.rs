//! A clip's pictures played through a window's [`VideoPlayer`] end to end: the confined media
//! worker decoding `pdf-media-worker`'s hand-built `I_PCM` stream (ADR 3526), the decoding thread,
//! the clock, and each picture converted on the processor as a window that draws on none converts
//! it (RFC 0015 section 6, rounds 5 and 6; ADRs 3538, 3545).
//!
//! **What a picture must be is known before it is decoded.** Every macroblock is `I_PCM`, which
//! carries its samples as raw bytes (Rec. ITU-T H.264 7.3.5), so picture `k` is the samples the
//! fixture wrote for it, and its pixels are those samples converted by `render-cpu`'s oracle
//! conversion — checked here against the samples, not against the decoder's own output.
//!
//! The worker is the program beside the test binary: `cargo build -p pdf-media-worker --bins`
//! first, as `pdf-sandbox`'s worker is built before `pdf-model`'s tests (trap 10).

#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    reason = "test code: the fixture is a few kilobytes and a failure should fail loudly"
)]

use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use pdf_media_worker::video::Picture;
use pdf_render::video::Planes;
use pdf_syntax::ObjectId;
use viewer_core::{DocumentId, MediaOperation};
use viewer_host::video::{Frame, Seen, Shown, VideoPlayer};

/// The check before a test spawns `pdf-media-worker`, which Cargo does not build for this
/// package's tests (trap 10, ADR 4750).
#[path = "../../../tools/conformance/test-support/worker_programs.rs"]
mod worker_programs;

#[path = "../../pdf-media-worker/tests/support/pcm_stream.rs"]
#[expect(
    dead_code,
    reason = "the fixture's other streams are `pdf-media-worker`'s own tests'"
)]
mod pcm_stream;

/// The screen annotation the pictures are drawn over, and the one the rendition is associated with.
const SCREEN: ObjectId = ObjectId::new(4, 0);

/// One picture's interval: the fixture's `stts` states 1000 ticks a sample at 25 000 a second.
const INTERVAL: Duration = Duration::from_millis(40);

/// The longest any wait here may take before the test says what it was waiting for.
const PATIENCE: Duration = Duration::from_secs(30);

/// An MP4 file of `count` sixteen-by-sixteen pictures and the samples each must decode to.
fn clip(count: u32) -> (Arc<[u8]>, Vec<Picture>) {
    let (sets, units, pictures) =
        pcm_stream::stream(count, 16, 16, pcm_stream::Coding::Progressive);
    (Arc::from(pcm_stream::mp4(&sets, &units, 16, 16)), pictures)
}

/// The clip shown in the screen annotation, started at once and played once.
fn shown(file: Arc<[u8]>) -> Shown {
    Shown {
        document: DocumentId(1),
        label: "the clip".to_owned(),
        file,
        screen: Some(SCREEN),
        associated: Some(SCREEN),
        auto_play: true,
        repeat: 1.0,
        duration: pdf_model::media::SimpleDuration::Intrinsic,
        section: pdf_model::media::Section::WHOLE,
        controls: false,
        fit: pdf_model::media::Fit::PlayersDefault,
        window: None,
        quarter_turns: 0,
        backward: false,
        palindrome: false,
        synchronous: false,
        snapshot: false,
    }
}

/// A player whose wake is a channel the test waits on, as a window's loop waits on its waker.
fn player() -> (VideoPlayer, Receiver<()>) {
    worker_programs::require(&worker_programs::MEDIA);
    let (woken, wakes) = channel();
    let player = VideoPlayer::new(Box::new(move || {
        let _ = woken.send(());
    }));
    (player, wakes)
}

/// What a window's loop does between two looks: rests until the player's next time or its wake,
/// whichever comes first — never longer than a picture's interval, so a lost wake costs a frame.
fn rest(player: &VideoPlayer, wakes: &Receiver<()>) {
    let now = Instant::now();
    let until = player
        .next_due(now)
        .unwrap_or(now + INTERVAL)
        .min(now + INTERVAL);
    let _ = wakes.recv_timeout(until.saturating_duration_since(now));
}

/// The picture's pixels as the oracle converts `samples`, the planes the fixture wrote.
fn converted(samples: &Picture, frame: &Frame) -> pdf_render::Raster {
    let planes = Planes {
        width: samples.width as u32,
        height: samples.height as u32,
        y: &samples.y,
        cb: &samples.u,
        cr: &samples.v,
    };
    render_cpu::video::convert_picture(&planes, &frame.conversion).unwrap()
}

/// Plays until the player says something matching `done`, checking every picture on the way;
/// answers the indices of the pictures shown and everything said.
fn play_until(
    player: &mut VideoPlayer,
    wakes: &Receiver<()>,
    samples: &[Picture],
    done: impl Fn(&Seen) -> bool,
) -> (Vec<usize>, Vec<Seen>) {
    let began = Instant::now();
    let mut indices = Vec::new();
    let mut said = Vec::new();
    loop {
        if let Some(frame) = player.due(Instant::now()) {
            let index = (frame.at.as_millis() / INTERVAL.as_millis()) as usize;
            assert_eq!(
                frame.at,
                INTERVAL * index as u32,
                "a picture at its sample's time"
            );
            assert_eq!(
                frame.picture, samples[index],
                "picture {index} is the samples its slice carries"
            );
            let raster = viewer_host::video::on_the_processor(&frame).unwrap();
            assert_eq!(
                raster,
                converted(&samples[index], &frame),
                "picture {index}'s pixels are its samples converted"
            );
            indices.push(index);
        }
        let seen = player.seen();
        let finished = seen.iter().any(&done);
        said.extend(seen);
        if finished {
            return (indices, said);
        }
        assert!(
            began.elapsed() < PATIENCE,
            "the worker must be built: `cargo build -p pdf-media-worker --bins`; said {said:?}"
        );
        rest(player, wakes);
    }
}

/// **A clip plays to its end**: each picture handed on is the one its time names, its pixels are
/// its samples converted, the pictures come in order, every picture is shown or counted as
/// dropped late, the end is said with those two counts, and the rectangle is the page's again.
/// The wrong answers excluded: a picture shown out of its time, a stream decoded into other
/// samples, a clip whose last picture is never taken down (a pass end nothing wakes the window
/// for), and an end counted short.
#[test]
fn a_clip_plays_to_its_end_with_every_picture_its_samples() {
    let (file, samples) = clip(6);
    let (mut player, wakes) = player();
    player.play(shown(file));
    assert!(player.holds_a_picture());
    let (indices, said) = play_until(&mut player, &wakes, &samples, |seen| {
        matches!(seen, Seen::Ended(_) | Seen::Refused(_) | Seen::Stopped(_))
    });
    assert!(!indices.is_empty(), "a picture was shown; said {said:?}");
    assert!(
        indices.windows(2).all(|pair| pair[0] < pair[1]),
        "in order: {indices:?}"
    );
    let Some(Seen::Ended(ended)) = said.last() else {
        panic!("the clip ended: {said:?}");
    };
    let dropped = 6 - indices.len();
    assert_eq!(
        ended,
        &format!(
            "the clip: ended after {} pictures, {dropped} dropped late",
            indices.len()
        )
    );
    assert!(
        !player.holds_a_picture(),
        "the rectangle is the page's again"
    );
    assert!(player.due(Instant::now()).is_none());
}

/// **A stop mid-clip ends it at once**: Table 218's `/OP` 1 on the associated annotation stops
/// the pictures, says so, and leaves nothing to show; the same operation on an annotation the clip
/// is not associated with reaches nothing.
#[test]
fn a_stop_mid_clip_ends_its_pictures() {
    let (file, samples) = clip(40);
    let (mut player, wakes) = player();
    player.play(shown(file));
    let (indices, _) = play_until(&mut player, &wakes, &samples, |seen| {
        matches!(seen, Seen::Showing(_))
    });
    let began = Instant::now();
    let mut shown = indices.len();
    while shown == 0 {
        assert!(began.elapsed() < PATIENCE, "a first picture");
        rest(&player, &wakes);
        shown += usize::from(player.due(Instant::now()).is_some());
    }
    assert!(
        !player.operate(DocumentId(1), ObjectId::new(9, 0), MediaOperation::Stop),
        "another annotation's stop reaches nothing"
    );
    assert!(player.operate(DocumentId(1), SCREEN, MediaOperation::Stop));
    let said = player.seen();
    assert!(
        matches!(said.as_slice(), [Seen::Stopped(stopped)] if stopped.starts_with("the clip: stopped after")),
        "{said:?}"
    );
    assert!(!player.holds_a_picture());
    std::thread::sleep(INTERVAL * 3);
    assert!(
        player.due(Instant::now()).is_none(),
        "no picture after a stop"
    );
    assert!(player.next_due(Instant::now()).is_none());
}

/// **A pause mid-clip holds its place**: while paused no picture comes however long the wait, and
/// a resume goes on from where the pause left it — no picture before that place is shown again —
/// to the clip's end.
#[test]
fn a_pause_mid_clip_holds_its_place_and_a_resume_goes_on() {
    let (file, samples) = clip(20);
    let (mut player, wakes) = player();
    player.play(shown(file));
    let mut before = Vec::new();
    let began = Instant::now();
    while before.len() < 3 {
        assert!(
            began.elapsed() < PATIENCE,
            "three pictures before the pause"
        );
        rest(&player, &wakes);
        if let Some(frame) = player.due(Instant::now()) {
            before.push((frame.at.as_millis() / INTERVAL.as_millis()) as usize);
        }
    }
    assert!(player.pause());
    std::thread::sleep(INTERVAL * 5);
    assert!(
        player.due(Instant::now()).is_none(),
        "no picture while paused"
    );
    assert!(player.next_due(Instant::now()).is_none());
    assert!(player.resume());
    let (after, said) = play_until(&mut player, &wakes, &samples, |seen| {
        matches!(seen, Seen::Ended(_) | Seen::Refused(_))
    });
    assert!(
        matches!(said.last(), Some(Seen::Ended(_))),
        "the resumed clip ended: {said:?}"
    );
    let paused_at = *before.last().unwrap();
    assert!(
        after.iter().all(|index| *index > paused_at),
        "nothing before the pause's place again: paused at {paused_at}, then {after:?}"
    );
}

/// **A section cuts the pictures through the real worker** (§13.2.4.3, ADR 3593): a clip of ten
/// pictures 40 ms apart with a section from 120 ms to 280 ms shows pictures 3 to 6 and no other —
/// the decode starts at the section's beginning and stops at its end — and its end is said with
/// those four. The wrong answer excluded: the whole clip shown from picture 0, as it was while
/// only the sound was cut.
#[test]
fn a_section_shows_only_its_pictures() {
    let (file, samples) = clip(10);
    let (mut player, wakes) = player();
    let mut cut = shown(file);
    cut.section = pdf_model::media::Section {
        begin: 0.12,
        end: Some(0.28),
    };
    player.play(cut);
    let (indices, said) = play_until(&mut player, &wakes, &samples, |seen| {
        matches!(seen, Seen::Ended(_) | Seen::Refused(_) | Seen::Stopped(_))
    });
    assert!(
        indices.iter().all(|index| (3..=6).contains(index)),
        "only the section's pictures: {indices:?}"
    );
    assert!(!indices.is_empty(), "a picture was shown; said {said:?}");
    let Some(Seen::Ended(ended)) = said.last() else {
        panic!("the clip ended: {said:?}");
    };
    let dropped = 4 - indices.len();
    assert_eq!(
        ended,
        &format!(
            "the clip: ended after {} pictures, {dropped} dropped late",
            indices.len()
        )
    );
}

/// **A movie played backward** — Table 307's negative `/Rate`, "the movie shall be played backward
/// with respect to Start and Duration" (ISO 32000-2 §13.4, ADR 3837): its pictures come last first,
/// picture `k` of six at `(5 − k) × 40` ms into the pass — the time from the track's end down to the
/// picture's end — each its own samples, and the end is said with the counts. The wrong answers
/// excluded: the pictures in their recorded order, and a pass timed on the movie's own clock, which
/// would hold the first picture shown for the length of the clip.
#[test]
fn a_movie_played_backward_shows_its_pictures_last_first() {
    let (file, samples) = clip(6);
    let (mut player, wakes) = player();
    player.play(Shown {
        backward: true,
        ..shown(file)
    });
    let began = Instant::now();
    let mut indices = Vec::new();
    let mut said = Vec::new();
    loop {
        if let Some(frame) = player.due(Instant::now()) {
            let index = samples
                .iter()
                .position(|known| *known == frame.picture)
                .expect("a picture of the clip");
            assert_eq!(
                frame.at,
                INTERVAL * (5 - index as u32),
                "picture {index}'s time"
            );
            indices.push(index);
        }
        let seen = player.seen();
        let finished = seen
            .iter()
            .any(|seen| matches!(seen, Seen::Ended(_) | Seen::Refused(_) | Seen::Stopped(_)));
        said.extend(seen);
        if finished {
            break;
        }
        assert!(
            began.elapsed() < PATIENCE,
            "the worker must be built: `cargo build -p pdf-media-worker --bins`; said {said:?}"
        );
        rest(&player, &wakes);
    }
    assert!(!indices.is_empty(), "a picture was shown; said {said:?}");
    assert!(
        indices.windows(2).all(|pair| pair[0] > pair[1]),
        "last first: {indices:?}"
    );
    let Some(Seen::Ended(ended)) = said.last() else {
        panic!("the clip ended: {said:?}");
    };
    assert!(ended.starts_with("the clip: ended after"), "{ended}");
}

/// Whether each stretch of `indices` rises or falls, a stretch ending where the next index turns
/// back or repeats: `[0, 1, 2, 2, 1, 0]` is `[true, false]`.
fn stretches(indices: &[usize]) -> Vec<bool> {
    let mut rising: Vec<bool> = Vec::new();
    let mut last: Option<bool> = None;
    for pair in indices.windows(2) {
        let direction = match pair[1].cmp(&pair[0]) {
            std::cmp::Ordering::Greater => Some(true),
            std::cmp::Ordering::Less => Some(false),
            std::cmp::Ordering::Equal => None,
        };
        if let Some(direction) = direction
            && last != Some(direction)
        {
            rising.push(direction);
        }
        last = direction;
    }
    rising
}

/// **`Palindrome`** — Table 307's `/Mode`, "Play continuously forward and backward until stopped"
/// (ISO 32000-2 §13.4, ADR 3842): three passes of six pictures come first to last, then last to
/// first, then first to last again, from one open of the clip. The wrong answers excluded: every
/// pass forward (`Repeat`), every pass backward, and a turn only at the first pass.
#[test]
fn a_palindrome_alternates_its_direction_pass_by_pass() {
    let (file, samples) = clip(6);
    let (mut player, wakes) = player();
    player.play(Shown {
        palindrome: true,
        repeat: 3.0,
        ..shown(file)
    });
    let began = Instant::now();
    let mut indices = Vec::new();
    let mut said = Vec::new();
    loop {
        if let Some(frame) = player.due(Instant::now()) {
            indices.push(
                samples
                    .iter()
                    .position(|known| *known == frame.picture)
                    .expect("a picture of the clip"),
            );
        }
        let seen = player.seen();
        let finished = seen
            .iter()
            .any(|seen| matches!(seen, Seen::Ended(_) | Seen::Refused(_) | Seen::Stopped(_)));
        said.extend(seen);
        if finished {
            break;
        }
        assert!(
            began.elapsed() < PATIENCE,
            "the worker must be built: `cargo build -p pdf-media-worker --bins`; said {said:?}"
        );
        rest(&player, &wakes);
    }
    assert_eq!(
        stretches(&indices),
        vec![true, false, true],
        "forward, backward, forward: {indices:?}; said {said:?}"
    );
    let Some(Seen::Ended(ended)) = said.last() else {
        panic!("the clip ended: {said:?}");
    };
    assert!(ended.starts_with("the clip: ended after"), "{ended}");
}

/// What the judgement of a clip reads of its file is what the worker then refuses (ADR 11636): a sequence of
/// frames is this program's, one of MBAFF and one of fields (Rec. ITU-T H.264 7.3.2.1.1 and 7.3.3) are not, and
/// neither is another coding, which the sample entry names (ISO/IEC 14496-12, 8.5.2).
#[test]
fn a_film_the_worker_does_not_decode_is_known_before_it_is_played() {
    let coded = |film: &[u8]| pdf_model::media::container::undecoded("video/mp4", film);
    let film = |coding| {
        let (sets, units, _) = pcm_stream::stream(2, 32, 32, coding);
        pcm_stream::mp4(&sets, &units, 32, 32)
    };
    let mut frames = film(pcm_stream::Coding::Progressive);
    assert_eq!(coded(&frames), None);
    let fields = coded(&film(pcm_stream::Coding::Fields)).expect("fields");
    assert!(fields.contains("coded as fields"), "{fields}");
    let mixed = coded(&film(pcm_stream::Coding::Mbaff)).expect("MBAFF");
    assert!(mixed.contains("fields among their blocks"), "{mixed}");
    // The last of them is the sample entry; the first is a brand of the file.
    let at = frames.windows(4).rposition(|four| four == b"avc1").unwrap();
    frames[at..at + 4].copy_from_slice(b"hvc1");
    let other = coded(&frames).expect("another coding");
    assert!(other.contains("pictures coded as hvc1"), "{other}");
}

/// A sequence that allows fields over pictures that are all frames is frames: each slice says so.
#[test]
fn a_film_that_only_allows_fields_is_shown_here() {
    let sets = [
        pcm_stream::sequence(2, 2, pcm_stream::Coding::Fields, 1),
        pcm_stream::picture_set(),
    ];
    // `first_mb_in_slice` 0, `slice_type` 7, picture set 0, `frame_num` 0 in four bits, `field_pic_flag` 0.
    let slice = [&[0, 0, 0, 3][..], &[0x65, 0b1000_1000, 0b1000_0010]].concat();
    let film = pcm_stream::mp4(&sets, &[slice], 32, 32);
    assert_eq!(
        pdf_model::media::container::undecoded("video/mp4", &film),
        None
    );
}
