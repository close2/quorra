//! Fuzzes the media worker's movie and video wire: the requests a host sends and the replies a
//! confined worker sends back, as the unconfined host reads them (RFC 0015 section 4.7).
//!
//! **Every reply is a parser over bytes a subverted worker chose.** `pdf-media-worker` runs behind
//! `pdf_sandbox::lockdown::Profile::Media` and what it writes is read by a host that holds no
//! confinement, so `decode_boxed`, `decode_track`, `decode_pcm`, `decode_video_track`,
//! `decode_picture` and `decode_run_end` are the host's, and each checks the reply against the file
//! or the track the host holds. The requests are the worker's mirror: `decode_box_request`,
//! `decode_movie_request`, `decode_units` and `decode_video_run` read whatever reached its
//! standard input. `media_sound` reaches the sample and layout half of this module; this target
//! reaches the rest (review 2307, S12).
//!
//! The input is `[decoder, parameters, parameters, payload...]`. The first byte, taken modulo the
//! number of decoders, picks one, so that a mutation stays on the layout it is exploring; the
//! second is the file's length as a power of two (`1 << (b % 56)`, the figure `total` the host
//! checks a reply against, and half of it the place `at` of the box a reply answers); the third's
//! high nibble is the picture size the host's track declares (`3 n + 1` on a side) and the count of
//! units a run reply answers, its low nibble the same for height. Beyond never panicking —
//! overflow checks stay on in this profile — three properties:
//!
//! - **What decodes once decodes again to the same.**
//! - **What decodes re-encodes to the bytes it came from**, where the encoder writes every field
//!   the decoder reads (the requests, the box, PCM and video track replies, a picture, a run
//!   request), and to what decodes the same where it does not (a sound track's and a closing's
//!   sentences, which are cut and escaped on the way).
//! - **A decoded value lies inside the bounds its decoder documents**: units inside the file and
//!   inside `MAX_UNIT_BYTES` or `MAX_VIDEO_UNIT_BYTES`, no more than `MAX_UNITS_PER_RUN` units in
//!   a run, a movie inside `MAX_MOVIE_BYTES` and the file, a picture inside the track's size with
//!   planes of exactly the sizes its own say, a video track inside `MAX_PICTURE_PIXELS` with at
//!   most `MAX_ACCESS_UNITS` units.

#![no_main]
#![expect(
    clippy::expect_used,
    reason = "a fuzz target states its properties by failing: `expect` is how a violated one reaches libFuzzer, and each message names the property"
)]

use libfuzzer_sys::fuzz_target;
use pdf_media_worker::mp4::{MAX_ACCESS_UNITS, TOP_HEADER_BYTES};
use pdf_media_worker::video::MAX_PICTURE_PIXELS;
use pdf_media_worker::wire::{
    MAX_MOVIE_BYTES, MAX_UNIT_BYTES, MAX_UNITS_PER_RUN, MAX_VIDEO_UNIT_BYTES, RunEnd,
    decode_box_request, decode_boxed, decode_movie_request, decode_pcm, decode_picture,
    decode_run_end, decode_track, decode_units, decode_video_run, decode_video_track,
    encode_box_request, encode_boxed, encode_movie_request, encode_pcm, encode_picture_into,
    encode_run_end, encode_units, encode_video_run, encode_video_track, picture_bytes,
};

/// How many decoders the first byte chooses among.
const DECODERS: u8 = 10;

fuzz_target!(|data: &[u8]| {
    let [decoder, length, sizes, payload @ ..] = data else {
        return;
    };
    let total = 1_u64 << (length % 56);
    let at = total / 2;
    let (width, height, units) = (
        usize::from(sizes >> 4).saturating_mul(3).saturating_add(1),
        usize::from(sizes & 15).saturating_mul(3).saturating_add(1),
        usize::from(sizes >> 4),
    );
    match decoder % DECODERS {
        0 => {
            if let Ok((read_total, read_at, header)) = decode_box_request(payload) {
                assert!(
                    header.len() <= TOP_HEADER_BYTES,
                    "a box header past the bound"
                );
                assert_eq!(encode_box_request(read_total, read_at, header), payload);
            }
        }
        1 => {
            if let Ok(found) = decode_boxed(payload, at, total) {
                assert!(
                    found.payload >= at.saturating_add(8)
                        && found.end >= found.payload
                        && found.end <= total
                );
                assert_eq!(
                    encode_boxed(&found),
                    payload,
                    "a box reply changed in the encoder"
                );
                assert_eq!(decode_boxed(payload, at, total), Ok(found));
            }
        }
        2 => {
            if let Ok((read_total, movie)) = decode_movie_request(payload) {
                assert!(movie.len() <= MAX_MOVIE_BYTES, "a movie past its bound");
                assert!(
                    movie.len() as u64 <= read_total,
                    "a movie longer than its file"
                );
                assert_eq!(encode_movie_request(read_total, movie), payload);
            }
        }
        3 => {
            if let Ok(track) = decode_track(payload, total) {
                assert!(track.time_scale != 0 && track.units.len() <= MAX_ACCESS_UNITS);
                for &(offset, size) in &track.units {
                    assert!(size as usize <= MAX_UNIT_BYTES, "a unit past a run");
                    assert!(
                        offset.saturating_add(u64::from(size)) <= total,
                        "a unit outside the file"
                    );
                }
                let again = decode_track(payload, total).expect("bytes that decoded decode again");
                assert_eq!(track, again);
                let trip = decode_track(&pdf_media_worker::wire::encode_track(&track), total)
                    .expect("a decoded track re-encodes to a track");
                assert_eq!(track, trip, "a track changed in the encoder");
            }
        }
        4 => {
            if let Ok(units) = decode_units(payload) {
                assert!(
                    units.len() <= MAX_UNITS_PER_RUN,
                    "a run past its unit count"
                );
                assert_eq!(
                    encode_units(&units),
                    payload,
                    "a run changed in the encoder"
                );
            }
        }
        5 => {
            if let Ok(pcm) = decode_pcm(payload, units, units.saturating_mul(4)) {
                assert!(
                    pcm.concealed as usize <= units,
                    "more units concealed than sent"
                );
                assert_eq!(
                    encode_pcm(&pcm),
                    payload,
                    "a run reply changed in the encoder"
                );
            }
        }
        6 => {
            if let Ok(track) = decode_video_track(payload, total) {
                assert!(
                    usize::from(track.width).saturating_mul(usize::from(track.height))
                        <= MAX_PICTURE_PIXELS
                        && track.time_scale != 0
                        && track.units.len() <= MAX_ACCESS_UNITS
                );
                for &(offset, size, _) in &track.units {
                    assert!(size as usize <= MAX_VIDEO_UNIT_BYTES, "a unit past a run");
                    assert!(
                        offset.saturating_add(u64::from(size)) <= total,
                        "a unit outside the file"
                    );
                }
                assert_eq!(track.units.len(), track.sync.len());
                assert_eq!(track.units.len(), track.composition_offsets.len());
                assert_eq!(
                    encode_video_track(&track),
                    payload,
                    "a track changed in the encoder"
                );
            }
        }
        7 => {
            if let Ok((run, units)) = decode_video_run(payload) {
                assert!(
                    units.len() <= MAX_UNITS_PER_RUN,
                    "a run past its unit count"
                );
                assert_eq!(
                    encode_video_run(run, &units),
                    payload,
                    "a run changed in the encoder"
                );
            }
        }
        8 => {
            if let Ok(picture) = decode_picture(payload, width, height) {
                assert!(picture.width <= width && picture.height <= height);
                assert_eq!(
                    picture.y.len(),
                    picture.width.saturating_mul(picture.height)
                );
                let mut slot = vec![0; picture_bytes(picture.width, picture.height)];
                let written = encode_picture_into(&mut slot, &picture)
                    .expect("a decoded picture re-encodes into a slot of its size");
                assert_eq!(
                    slot.get(..written),
                    Some(payload),
                    "a picture changed in the encoder"
                );
            }
        }
        _ => {
            if let Ok(end) = decode_run_end(payload) {
                let again = decode_run_end(payload).expect("bytes that decoded decode again");
                assert_eq!(end, again);
                // A sentence is cut for the closing at a bound below the one it is read to, so
                // only one inside the closing's bound survives the encoder whole.
                let fits = match &end {
                    RunEnd::Decoded => true,
                    RunEnd::Interlaced(text) | RunEnd::Refused(text) => {
                        text.len() <= pdf_media_worker::wire::MAX_RUN_END_SENTENCE_BYTES
                    }
                };
                if fits {
                    let trip = decode_run_end(&encode_run_end(&end))
                        .expect("a decoded closing re-encodes to a closing");
                    assert_eq!(end, trip, "a closing changed in the encoder");
                }
            }
        }
    }
});
