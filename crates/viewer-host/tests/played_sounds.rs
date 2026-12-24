//! ISO 32000-2 §13.3's sound played in the window, end to end with a recording sink standing in for
//! the audio device: the document's sound object, `viewer_core`'s `Event::Media`, the reader's
//! level, the confined media worker, the conversion to the device's format, and what reached the
//! device (RFC 0015 section 5, ADR 3301).
//!
//! **No speaker is in this test, and no person has heard a sound through this path**: the build
//! machine has no sound card. What is proved is that the samples the device would be handed are
//! the ones §13.3's arithmetic gives, and that the player's orders end what they should.
//!
//! The worker is the program beside the test binary: `cargo build -p pdf-media-worker --bins`
//! first, as `pdf-sandbox`'s worker is built before `pdf-model`'s tests (trap 10).

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pdf_model::restriction::Operation;
use viewer_core::{
    Command, DocumentId, Event, RestrictionLevel, RestrictionPolicy, RestrictionScope, SoundData,
    Viewer,
};
use viewer_host::sound::{DeviceFormat, Heard, Held, Played, Player, Progress, Report, Sink};
use viewer_host::{Handed, Handing, MediaFiles};

/// The check before a test spawns `pdf-media-worker`, which Cargo does not build for this
/// package's tests (trap 10, ADR 4750).
#[path = "../../../tools/conformance/test-support/worker_programs.rs"]
mod worker_programs;

/// What the recording sink saw.
#[derive(Debug, Default)]
struct Record {
    /// How many times the device was opened.
    opened: usize,
    /// Every sound started, in order.
    started: Vec<Vec<f32>>,
    /// How many stops it was asked for.
    stops: usize,
    /// The sinks opened up to this many have ended, as a helper that crashed has: each answers
    /// its next `load` with the pipe's error.
    ended_up_to: usize,
    /// Where set, the device fails at each pass's start, with this sentence, as `cpal`'s error
    /// callback reports one.
    fails_with: Option<String>,
}

/// The audio device's double: a format, and a record of what reached it.
struct Recording {
    format: DeviceFormat,
    record: Arc<Mutex<Record>>,
    /// Whether a sound reaches its end as soon as it starts.
    ends: bool,
    /// The sound held, which each pass reads.
    held: Held,
    /// Which opening of the device this sink is, counted from one.
    opening: usize,
}

impl Sink for Recording {
    fn format(&self) -> DeviceFormat {
        self.format
    }

    fn load(&mut self) -> Result<(), String> {
        let ended = self
            .record
            .lock()
            .map_err(|_| "the record is poisoned".to_owned())?
            .ended_up_to;
        if self.opening <= ended {
            return Err("the sound helper ended: Broken pipe (os error 32)".to_owned());
        }
        self.held = Held::new();
        Ok(())
    }

    fn append(&mut self, samples: &[f32]) -> Result<(), String> {
        self.held.append(samples.to_vec());
        Ok(())
    }

    fn complete(&mut self) -> Result<(), String> {
        self.held.complete();
        Ok(())
    }

    // The double cannot say where a device reached: the resumption is where the reports put it.
    fn pause(&mut self) -> Option<u64> {
        None
    }

    fn start(&mut self, from: u64, frames: u64, mut report: Report) -> Result<(), String> {
        let channels = usize::from(self.format.channels);
        let at = |frame: u64| {
            usize::try_from(frame)
                .unwrap_or(usize::MAX)
                .saturating_mul(channels)
        };
        let samples = self.held.copied(at(from), at(from.saturating_add(frames)));
        let frames = u64::try_from(
            samples
                .len()
                .checked_div(usize::from(self.format.channels))
                .unwrap_or_default(),
        )
        .unwrap_or(u64::MAX);
        let fails_with = {
            let mut record = self
                .record
                .lock()
                .map_err(|_| "the record is poisoned".to_owned())?;
            record.started.push(samples);
            record.fails_with.clone()
        };
        if let Some(why) = fails_with {
            report(Progress::Played(frames / 2));
            report(Progress::Failed(why));
            return Ok(());
        }
        // The device's count, as the sound helper reports it: half the frames, then all of them,
        // then the end — the media clock's master (ADR 3342).
        if self.ends {
            report(Progress::Played(frames / 2));
            report(Progress::Played(frames));
            report(Progress::Ended);
        }
        Ok(())
    }

    fn stop(&mut self) {
        if let Ok(mut record) = self.record.lock() {
            record.stops = record.stops.saturating_add(1);
        }
    }
}

/// A player over a recording sink of `format`, and what wakes the test.
fn player(format: DeviceFormat, ends: bool) -> (Player, Arc<Mutex<Record>>, Receiver<()>) {
    worker_programs::require(&worker_programs::MEDIA);
    let record = Arc::new(Mutex::new(Record::default()));
    let shared = Arc::clone(&record);
    let (wake, woken) = channel();
    let player = Player::new(
        Box::new(move || {
            let opening = shared.lock().map_or(0, |mut record| {
                record.opened = record.opened.saturating_add(1);
                record.opened
            });
            Ok(Box::new(Recording {
                format,
                record: Arc::clone(&shared),
                ends,
                held: Held::new(),
                opening,
            }) as Box<dyn Sink>)
        }),
        Box::new(move || {
            let _ = wake.send(());
        }),
    );
    (player, record, woken)
}

/// What the player says, until it has said `count` things or thirty seconds have passed.
fn heard(player: &mut Player, woken: &Receiver<()>, count: usize) -> Vec<Heard> {
    let deadline = Instant::now()
        .checked_add(Duration::from_secs(30))
        .unwrap_or_else(Instant::now);
    let mut heard = player.heard();
    while heard.len() < count {
        if woken
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .is_err()
        {
            break;
        }
        heard.extend(player.heard());
    }
    heard
}

/// Assembles a document from object bodies, with object 1 the catalog.
fn assembled(objects: &[&str]) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(
            format!("{} 0 obj\n{body}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n")
            .as_bytes(),
    );
    out
}

/// A page with a sound annotation (object 4) whose sound object (object 5) holds two 8-bit
/// `Signed` samples at 8000 Hz, mono: `0x40` and `0xC0`, half of full scale up and down (Table
/// 305; §13.3's "Twos-complement values").
fn a_sounding_document() -> Vec<u8> {
    assembled(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Sound /Rect [0 0 9 9] /Sound 5 0 R >>",
        "<< /Type /Sound /R 8000 /E /Signed /Filter /ASCIIHexDecode /Length 5 >>\nstream\n\
         40C0>\nendstream",
    ])
}

/// The events of activating the sound annotation, under a core level that withholds nothing.
fn activated() -> Vec<Event> {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Restrict(RestrictionScope::Window(
            RestrictionPolicy::default().with(Operation::HandOverMedia, RestrictionLevel::Off),
        )))
        .for_each(drop);
    viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: a_sounding_document().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
        .handle(Command::Activate(pdf_syntax::ObjectId::new(4, 0)))
        .collect()
}

/// A sound played directly, without a document: `samples` 8-bit `Signed` at 8000 Hz, mono.
fn played(document: u64, samples: &[u8]) -> Played {
    Played {
        document: DocumentId(document),
        label: format!("sound {document}"),
        sound: SoundData {
            recording: viewer_core::Recording::Samples {
                format: pdf_model::media::SampleFormat {
                    rate: 8000,
                    channels: 1,
                    bits: 8,
                    encoding: pdf_model::media::Encoding::Signed,
                },
                data: samples.to_vec(),
            },
            playing: pdf_model::media::Playing::default(),
            screen: None,
            rendition: None,
            window: None,
        },
    }
}

/// The record, read.
fn record(record: &Arc<Mutex<Record>>) -> std::sync::MutexGuard<'_, Record> {
    match record.lock() {
        Ok(record) => record,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// The whole path. `viewer_core` carries the sound object's samples beside the written file; the
/// level `open` plays it here; the worker decodes `0x40, 0xC0` to `+½, −½` of full scale; the
/// conversion raises 8000 Hz mono to the device's 16,000 Hz stereo — four frames, the second
/// halfway between the first two, the last held, each on both channels; and the device is opened
/// once, at this first sound. The wrong answers excluded: the written WAVE file's bytes decoded as
/// samples, a silent right channel, and every other frame repeated rather than interpolated.
#[test]
fn a_document_s_sound_is_decoded_converted_and_handed_to_the_device() {
    let events = activated();
    let Some((media, sound)) = events.into_iter().find_map(|event| match event {
        Event::Media { media, sound, .. } => Some((media, sound.map(|sound| *sound))),
        _ => None,
    }) else {
        panic!("the sound annotation hands its sound over");
    };
    let handing = viewer_host::handing_here(
        "doc.pdf",
        None,
        None,
        media,
        sound,
        MediaFiles::Open,
        viewer_host::policy::DESKTOP_PORTAL,
    );
    let Handing::Hand {
        handed: Handed::Here { name, sound },
        note: None,
    } = handing
    else {
        panic!("at open a sound holding its samples is played here: {handing:?}");
    };
    let (mut player, recorded, woken) = player(
        DeviceFormat {
            rate: 16_000,
            channels: 2,
        },
        false,
    );
    assert!(!player.started(), "made, the player has started nothing");
    assert_eq!(record(&recorded).opened, 0);
    player.play(Played {
        document: DocumentId(1),
        label: name,
        sound,
    });
    let said = heard(&mut player, &woken, 1);
    assert!(
        matches!(said.as_slice(), [Heard::Playing(_)]),
        "the worker must be built: `cargo build -p pdf-media-worker --bins`; {said:?}"
    );
    let record = record(&recorded);
    assert_eq!(record.opened, 1);
    assert_eq!(
        record.started,
        vec![vec![0.5, 0.5, 0.0, 0.0, -0.5, -0.5, -0.5, -0.5]]
    );
}

/// A second sound stops the first (Table 210's `/Mix` at its default); closing another document
/// leaves the sound; closing its own stops it; a stop with nothing sounding says nothing; and the
/// device is opened once for them all. Each stop that is said is one the device was told of: a
/// player that says a sound was stopped and leaves it playing is what the count refuses.
#[test]
fn a_second_sound_stops_the_first_and_its_document_closing_stops_it() {
    let (mut player, recorded, woken) = player(
        DeviceFormat {
            rate: 8000,
            channels: 1,
        },
        false,
    );
    player.play(played(1, &[0x40]));
    let first = heard(&mut player, &woken, 1);
    assert!(matches!(first.as_slice(), [Heard::Playing(_)]), "{first:?}");
    player.play(played(2, &[0xC0]));
    let second = heard(&mut player, &woken, 2);
    assert!(
        matches!(second.as_slice(), [Heard::Stopped(said), Heard::Playing(_)] if said.contains("sound 1")),
        "{second:?}"
    );
    assert_eq!(
        record(&recorded).stops,
        1,
        "the device is told to stop the first"
    );
    player.closed(DocumentId(1));
    assert_eq!(record(&recorded).stops, 1, "another document's close");
    player.closed(DocumentId(2));
    let closed = heard(&mut player, &woken, 1);
    assert!(
        matches!(closed.as_slice(), [Heard::Stopped(said)] if said.contains("sound 2")),
        "{closed:?}"
    );
    assert_eq!(record(&recorded).stops, 2, "the device is told to stop it");
    player.stop();
    drop(player);
    let record = record(&recorded);
    assert_eq!(record.opened, 1);
    assert_eq!(record.started, vec![vec![0.5], vec![-0.5]]);
}

/// A sound that reaches its end is said to have ended, and a stop after it says nothing more.
#[test]
fn a_sound_at_its_end_is_said_to_have_ended() {
    let (mut player, _, woken) = player(
        DeviceFormat {
            rate: 8000,
            channels: 1,
        },
        true,
    );
    player.play(played(1, &[0x40, 0x00]));
    let said = heard(&mut player, &woken, 2);
    assert!(
        matches!(said.as_slice(), [Heard::Playing(_), Heard::Ended(_)]),
        "{said:?}"
    );
    player.stop();
    player.play(played(1, &[0x40]));
    let again = heard(&mut player, &woken, 2);
    assert!(
        matches!(again.as_slice(), [Heard::Playing(_), Heard::Ended(_)]),
        "no stop is said for a sound that had ended: {again:?}"
    );
}

/// A sound the media worker's client refuses — Table 305's `/B` past 32 bits — is said, and the
/// device is not opened for it: the decode comes before the opening.
#[test]
fn a_refused_sound_is_said_and_opens_no_device() {
    let (mut player, recorded, woken) = player(
        DeviceFormat {
            rate: 8000,
            channels: 1,
        },
        false,
    );
    let mut refused = played(1, &[0; 8]);
    if let viewer_core::Recording::Samples { format, .. } = &mut refused.sound.recording {
        format.bits = 33;
    }
    player.play(refused);
    let said = heard(&mut player, &woken, 1);
    assert!(
        matches!(said.as_slice(), [Heard::Refused(why)] if why.contains("was not played")),
        "{said:?}"
    );
    assert_eq!(record(&recorded).opened, 0);
}

/// A device that will not open is said, and the next sound tries it again.
#[test]
fn a_device_that_will_not_open_is_said_and_tried_again() {
    worker_programs::require(&worker_programs::MEDIA);
    let (wake, woken) = channel();
    let attempts = Arc::new(Mutex::new(0_usize));
    let counted = Arc::clone(&attempts);
    let mut player = Player::new(
        Box::new(move || {
            if let Ok(mut attempts) = counted.lock() {
                *attempts = attempts.saturating_add(1);
            }
            Err("this machine offers no audio output device".to_owned())
        }),
        Box::new(move || {
            let _ = wake.send(());
        }),
    );
    player.play(played(1, &[0x40]));
    player.play(played(1, &[0x40]));
    let said = heard(&mut player, &woken, 2);
    assert!(
        said.iter().all(
            |heard| matches!(heard, Heard::Refused(why) if why.contains("no audio output device"))
        ),
        "{said:?}"
    );
    assert_eq!(said.len(), 2);
    assert_eq!(
        *attempts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
        2
    );
}

/// The level over a sound played here: `refuse` says so and plays nothing, `ask` puts the question
/// with the play-here wording, `warn` plays it and says so afterwards. A clip with no samples of
/// its own is [`viewer_host::handing`]'s, written for this machine's player as before.
#[test]
fn the_four_levels_answer_a_sound_played_here() {
    let sound = played(1, &[0x40]).sound;
    let media = || viewer_core::Media::Embedded {
        name: "sound.wav".to_owned(),
        bytes: b"RIFF".to_vec(),
    };
    let at = |level, sound| {
        viewer_host::handing_here(
            "doc.pdf",
            None,
            Some("audio/wav"),
            media(),
            sound,
            level,
            viewer_host::policy::DESKTOP_PORTAL,
        )
    };
    assert!(matches!(
        at(MediaFiles::Refuse, Some(sound.clone())),
        Handing::Refuse(said) if said.contains("not played") && said.contains("--media-files=refuse")
    ));
    assert!(matches!(
        at(MediaFiles::Ask, Some(sound.clone())),
        Handing::Ask { handed: Handed::Here { .. }, question }
            if question.reasons.contains("play it in this window")
    ));
    assert!(matches!(
        at(MediaFiles::Warn, Some(sound.clone())),
        Handing::Hand { handed: Handed::Here { .. }, note: Some(note) } if note.words().contains("played without asking")
    ));
    assert!(matches!(
        at(MediaFiles::Open, None),
        Handing::Hand {
            handed: Handed::Written { .. },
            note: None
        }
    ));
}

/// A window whose sound helper is missing says so for the sound, opens nothing, and goes on: the
/// next sound is tried again, and the player is still there for it (ADR 3317).
#[test]
fn a_missing_sound_helper_is_said_and_the_player_goes_on() {
    worker_programs::require(&worker_programs::MEDIA);
    let missing = std::env::temp_dir().join("quorra-sound-that-is-not-there");
    let (wake, woken) = channel();
    let mut player = Player::new(
        Box::new(move || viewer_host::sound::helper::open_at(&missing)),
        Box::new(move || {
            let _ = wake.send(());
        }),
    );
    for document in [1, 2] {
        player.play(played(document, &[0x00, 0x40, 0x00, 0xC0]));
        let said = heard(&mut player, &woken, 1);
        assert!(
            matches!(said.as_slice(), [Heard::Refused(sentence)]
                if sentence.contains("the audio device: the sound helper")
                    && sentence.contains("was not found")),
            "{said:?}"
        );
    }
    assert!(player.started());
}

/// A RIFF WAVE file of `samples`, 16-bit mono at 8000 Hz, with one cue point named `name` at the
/// sample `at`: a `cue ` chunk and a `LIST` `adtl` chunk's `labl`, the RIFF form's marker.
fn a_wave_with_a_cue_point(samples: &[i16], name: &str, at: u32) -> Vec<u8> {
    let chunk = |out: &mut Vec<u8>, id: &[u8; 4], bytes: &[u8]| {
        out.extend_from_slice(id);
        out.extend_from_slice(&u32::try_from(bytes.len()).unwrap_or(u32::MAX).to_le_bytes());
        out.extend_from_slice(bytes);
        if bytes.len() % 2 == 1 {
            out.push(0);
        }
    };
    let mut format = Vec::new();
    for field in [1u16, 1] {
        format.extend_from_slice(&field.to_le_bytes());
    }
    format.extend_from_slice(&8000u32.to_le_bytes());
    format.extend_from_slice(&16_000u32.to_le_bytes());
    for field in [2u16, 16] {
        format.extend_from_slice(&field.to_le_bytes());
    }
    let data: Vec<u8> = samples
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect();
    let mut cue = 1u32.to_le_bytes().to_vec();
    for field in [1u32, at] {
        cue.extend_from_slice(&field.to_le_bytes());
    }
    cue.extend_from_slice(b"data");
    cue.extend_from_slice(&[0; 8]);
    cue.extend_from_slice(&at.to_le_bytes());
    let mut label = 1u32.to_le_bytes().to_vec();
    label.extend_from_slice(name.as_bytes());
    label.push(0);
    let mut list = b"adtl".to_vec();
    chunk(&mut list, b"labl", &label);
    let mut body = b"WAVE".to_vec();
    chunk(&mut body, b"fmt ", &format);
    chunk(&mut body, b"data", &data);
    chunk(&mut body, b"cue ", &cue);
    chunk(&mut body, b"LIST", &list);
    let mut file = b"RIFF".to_vec();
    file.extend_from_slice(&u32::try_from(body.len()).unwrap_or(u32::MAX).to_le_bytes());
    file.extend_from_slice(&body);
    file
}

/// ISO 32000-2 §13.2.4.3, Table 289's `/B` by marker, played here (ADRs 3398, 3406): a screen
/// annotation's rendition plays a media clip section that begins at the marker "Chapter One", which
/// the WAVE file's cue point puts at its fifth sample; the section crosses with the sound, the
/// player cuts the converted frames to it, and the device is handed the last four samples alone —
/// `4/8` to `7/8` of full scale. The wrong answers excluded: the whole file from its first sample,
/// and a marker read as a byte offset into the data chunk (which would begin at the third sample).
#[test]
fn a_section_that_begins_at_a_wave_files_cue_point_is_played_from_it() {
    let samples: Vec<i16> = (0..8).map(|k| k * 4096).collect();
    let wave = a_wave_with_a_cue_point(&samples, "Chapter One", 4);
    let hex: String = wave
        .iter()
        .flat_map(|byte| {
            [byte >> 4, byte & 0xF].map(|nibble| char::from_digit(u32::from(nibble), 16))
        })
        .flatten()
        .collect();
    let stream = format!(
        "<< /Type /EmbeddedFile /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\nendstream",
        hex.len().saturating_add(1)
    );
    let document = assembled(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Screen /P 3 0 R /Rect [0 0 50 50] /A 5 0 R >>",
        "<< /Type /Action /S /Rendition /OP 0 /AN 4 0 R /R 6 0 R >>",
        "<< /Type /Rendition /S /MR /N (chapter) /C << /Type /MediaClip /S /MCS /D 7 0 R /MH << \
         /B << /Type /MediaOffset /S /M /M (Chapter One) >> >> >> >>",
        "<< /Type /MediaClip /S /MCD /CT (audio/wav) /D 8 0 R >>",
        "<< /Type /Filespec /F (chapter.wav) /UF (chapter.wav) /EF << /F 9 0 R >> >>",
        &stream,
    ]);
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Restrict(RestrictionScope::Window(
            RestrictionPolicy::default().with(Operation::HandOverMedia, RestrictionLevel::Off),
        )))
        .for_each(drop);
    viewer.handle(Command::PlaysHere(true)).for_each(drop);
    viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: document.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let events: Vec<Event> = viewer
        .handle(Command::Activate(pdf_syntax::ObjectId::new(4, 0)))
        .collect();
    let Some(sound) = events.iter().find_map(|event| match event {
        Event::Media { sound, .. } => sound.clone(),
        _ => None,
    }) else {
        panic!("the rendition plays here: {events:?}");
    };
    assert!(
        (sound.playing.section.begin - 4.0 / 8000.0).abs() < 1e-12,
        "the marker's place, in seconds: {:?}",
        sound.playing.section
    );
    let (mut player, recorded, woken) = player(
        DeviceFormat {
            rate: 8000,
            channels: 1,
        },
        false,
    );
    player.play(Played {
        document: DocumentId(1),
        label: "chapter".to_owned(),
        sound: *sound,
    });
    let said = heard(&mut player, &woken, 1);
    assert!(matches!(said.as_slice(), [Heard::Playing(_)]), "{said:?}");
    assert_eq!(
        record(&recorded).started,
        vec![vec![0.5, 0.625, 0.75, 0.875]]
    );
}

/// A sound longer than one request starts at its first run: the device's first pass is started
/// while the sound is still arriving, with fewer samples than the whole, and the player says it
/// plays before it has decoded the rest (ADR 3457). 600,000 8-bit samples are three runs of the
/// worker's 262,144 bytes; on a device of the sound's own format nothing is converted.
#[test]
fn a_long_sound_starts_before_it_is_whole() {
    let format = DeviceFormat {
        rate: 8000,
        channels: 1,
    };
    let (mut player, recorded, woken) = player(format, false);
    let samples: Vec<u8> = (0..600_000_u32)
        .map(|n| if n % 2 == 0 { 0x40 } else { 0xC0 })
        .collect();
    player.play(played(1, &samples));
    let said = heard(&mut player, &woken, 1);
    assert!(matches!(said.as_slice(), [Heard::Playing(_)]), "{said:?}");
    let record = record(&recorded);
    let first = record.started.first().map_or(0, Vec::len);
    assert!(
        first > 0 && first < samples.len(),
        "the first pass started on {first} of {} samples",
        samples.len()
    );
}

/// A ramp of `count` 8-bit samples whose value is its own place, and the fractions of full scale
/// the device is handed for it at 8000 Hz mono: sample `k` is `k ÷ 128`.
fn ramp(count: u8) -> (Vec<u8>, Vec<f32>) {
    let bytes: Vec<u8> = (0..count).collect();
    let fractions = bytes.iter().map(|&k| f32::from(k) / 128.0).collect();
    (bytes, fractions)
}

/// **A movie's sound played backward** — ISO 32000-2 §13.4, Table 307: "If the value of this
/// entry is negative, the movie shall be played backward with respect to Start and Duration" (ADR
/// 3841): sixteen samples, each carrying its own place, reach the device last first, and a section
/// of them (§13.2.4.3) is turned from its own end. The wrong answers excluded: the sound declined,
/// played forward, and turned before it was cut (which would sound the section's mirror image).
#[test]
fn a_sound_played_backward_reaches_the_device_last_sample_first() {
    let format = DeviceFormat {
        rate: 8000,
        channels: 1,
    };
    let (bytes, fractions) = ramp(16);
    let (mut whole, recorded, woken) = player(format, true);
    let mut backward = played(1, &bytes);
    backward.sound.playing.backward = true;
    whole.play(backward);
    let said = heard(&mut whole, &woken, 2);
    assert!(
        matches!(said.as_slice(), [Heard::Playing(_), Heard::Ended(_)]),
        "the worker must be built: `cargo build -p pdf-media-worker --bins`; {said:?}"
    );
    let reversed: Vec<f32> = fractions.iter().rev().copied().collect();
    assert_eq!(record(&recorded).started, vec![reversed]);
    // Samples 4 to 11 — half a millisecond to a millisecond and a half at 8000 Hz — turned.
    let (mut cut_player, recorded, woken) = player(format, true);
    let mut section = played(2, &bytes);
    section.sound.playing.backward = true;
    section.sound.playing.section = pdf_model::media::Section {
        begin: 0.0005,
        end: Some(0.0015),
    };
    cut_player.play(section);
    let said = heard(&mut cut_player, &woken, 2);
    assert!(
        matches!(said.as_slice(), [Heard::Playing(_), Heard::Ended(_)]),
        "{said:?}"
    );
    let cut: Vec<f32> = fractions[4..12].iter().rev().copied().collect();
    assert_eq!(record(&recorded).started, vec![cut]);
}

/// **`Palindrome`** — Table 307's `/Mode`, "Play continuously forward and backward until stopped"
/// (ADR 3842): three passes of a sound whose samples carry their place sound forward, backward and
/// forward again from one decode, and with a negative `/Rate` the first pass is the backward one.
/// The wrong answers excluded: every pass forward (`Repeat`), and a second pass that reads the
/// first copy again.
#[test]
fn a_palindrome_s_sound_alternates_pass_by_pass() {
    let format = DeviceFormat {
        rate: 8000,
        channels: 1,
    };
    let (bytes, forward) = ramp(16);
    let backward: Vec<f32> = forward.iter().rev().copied().collect();
    for (first_backward, expected) in [
        (
            false,
            vec![forward.clone(), backward.clone(), forward.clone()],
        ),
        (
            true,
            vec![backward.clone(), forward.clone(), backward.clone()],
        ),
    ] {
        let (mut sounding, recorded, woken) = player(format, true);
        let mut palindrome = played(1, &bytes);
        palindrome.sound.playing.palindrome = true;
        palindrome.sound.playing.backward = first_backward;
        palindrome.sound.playing.repeat = 3.0;
        sounding.play(palindrome);
        let said = heard(&mut sounding, &woken, 2);
        assert!(
            matches!(said.as_slice(), [Heard::Playing(_), Heard::Ended(_)]),
            "{said:?}"
        );
        assert_eq!(
            record(&recorded).started,
            expected,
            "first backward: {first_backward}"
        );
    }
}

/// `seconds` of 8-bit samples at 8000 Hz, mono, alternating `+½` and `−½` of full scale.
fn seconds_of_sound(seconds: u32) -> Vec<u8> {
    (0..seconds.saturating_mul(8000))
        .map(|n| if n % 2 == 0 { 0x40 } else { 0xC0 })
        .collect()
}

/// A four-minute sound on a 48,000 Hz stereo device is §13.2.3.3's viable rendition and is played:
/// it converts to 23,040,000 samples, under `MAX_PLAYED_SAMPLES` (2²⁶, ADR 8184; review 2389,
/// S01), where the bound of 2²⁴ refused it.
#[test]
fn a_four_minute_sound_on_a_stereo_48k_device_is_played() {
    let (mut player, _recorded, woken) = player(
        DeviceFormat {
            rate: 48_000,
            channels: 2,
        },
        false,
    );
    player.play(played(1, &seconds_of_sound(240)));
    let said = heard(&mut player, &woken, 1);
    assert!(matches!(said.as_slice(), [Heard::Playing(_)]), "{said:?}");
}

/// The bound is counted on Table 291's section, which is what the device holds: fifteen minutes
/// convert to 86,400,000 samples at 48,000 Hz stereo, past `MAX_PLAYED_SAMPLES`, and are refused
/// whole; their first ten seconds are 960,000 samples and are played (ADR 8184; review 2389, S01).
#[test]
fn a_short_section_of_a_long_clip_is_played() {
    let format = DeviceFormat {
        rate: 48_000,
        channels: 2,
    };
    let long = seconds_of_sound(900);
    let (mut whole, _recorded, woken) = player(format, false);
    whole.play(played(1, &long));
    let said = heard(&mut whole, &woken, 1);
    assert!(
        matches!(said.as_slice(), [Heard::Refused(why)] if why.contains("86400000")),
        "the whole sound is past the bound: {said:?}"
    );
    let (mut cut, recorded, woken) = player(format, true);
    let mut section = played(2, &long);
    section.sound.playing.section = pdf_model::media::Section {
        begin: 0.0,
        end: Some(10.0),
    };
    cut.play(section);
    let said = heard(&mut cut, &woken, 1);
    assert!(matches!(said.first(), Some(Heard::Playing(_))), "{said:?}");
    let held = record(&recorded).started.first().map_or(0, Vec::len);
    assert!(
        held > 0 && held <= 960_000,
        "the pass holds the section: {held} samples"
    );
}

/// A sound helper that ended after it served a sound is replaced at the next sound, which is
/// played and says so, rather than every later sound being refused until the window restarts
/// (ADR 3317 decision 5, ADR 8185; review 2389, S02).
#[test]
fn a_sound_after_the_helper_ended_starts_a_new_one() {
    let (mut player, recorded, woken) = player(
        DeviceFormat {
            rate: 8000,
            channels: 1,
        },
        false,
    );
    player.play(played(1, &[0x40, 0xC0]));
    let said = heard(&mut player, &woken, 1);
    assert!(matches!(said.as_slice(), [Heard::Playing(_)]), "{said:?}");
    record(&recorded).ended_up_to = 1;
    player.play(played(2, &[0x40, 0xC0]));
    // The second sound stops the first (Table 210's `/Mix` at its default), then plays.
    let said = heard(&mut player, &woken, 2);
    assert!(
        matches!(
            said.as_slice(),
            [Heard::Stopped(_), Heard::Playing(playing)] if playing.contains("a new one was started")
        ),
        "{said:?}"
    );
    assert_eq!(record(&recorded).opened, 2, "a second helper was started");
}

/// A device that fails during a pass ends the sound, said to the window with the device's own
/// sentence, rather than holding the sound as playing for ever (ADR 8186; review 2389, S03).
#[test]
fn a_device_that_fails_mid_pass_ends_the_sound_and_says_why() {
    let (mut player, recorded, woken) = player(
        DeviceFormat {
            rate: 8000,
            channels: 1,
        },
        false,
    );
    record(&recorded).fails_with = Some("the device was unplugged".to_owned());
    player.play(played(1, &[0x40, 0xC0, 0x40, 0xC0]));
    let said = heard(&mut player, &woken, 2);
    assert!(
        matches!(
            said.as_slice(),
            [Heard::Playing(_), Heard::Stopped(why)] if why.contains("the device was unplugged")
        ),
        "{said:?}"
    );
}
