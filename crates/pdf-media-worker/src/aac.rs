//! An MP4 clip's AAC decoded in the worker, one run of access units at a time (ADR 3382).
//!
//! **ISO/IEC 14496-3**, MPEG-4 audio, which is not held in `doc/`: an `AudioSpecificConfig` — the
//! bytes an MP4 file's `DecoderSpecificInfo` carries ([`crate::mp4`]) — states the audio object type,
//! the sampling rate and the channel configuration, and each access unit of the track is one raw
//! data block of 1 024 samples a channel (960 in the short-frame form). Where the configuration or the
//! stream signals spectral band replication (HE-AAC) the output is at twice the core rate, and where it
//! signals parametric stereo a mono core comes out as two channels.
//!
//! The decoder is `rusty_aac`'s, built without its default `simd` feature (ADR 3382, RFC 0012
//! section 3.3). It is fed the raw access units the sample table names, never ADTS, so nothing in
//! the stream can reconfigure it: the configuration is the one the file's sample entry states.
//!
//! A decoder carries state from one access unit to the next — the transform's overlap, and SBR's
//! envelopes — so a [`Session`] lives for one clip in the worker, from the movie's request to the
//! last run (ADR 3381). An access unit the decoder refuses is played as a frame of silence, counted
//! in [`Pcm::concealed`] for the host to say, and the next is decoded: one damaged block does not
//! end a sound.

use rusty_aac::decode::Decoder;

use crate::mp4::OBJECT_TYPE_MPEG4_AUDIO;

/// The most samples a channel one access unit decodes to: 1 024, doubled by SBR.
pub const MAX_FRAMES_PER_UNIT: usize = 2048;

/// The highest output rate a decoder can put out, in samples a second a channel: an
/// `AudioSpecificConfig` states its sampling frequency as an index into a table that ends at
/// 96 000, or as an explicit frequency of 24 bits, which is what `rusty_aac` reads, and spectral
/// band replication doubles it. The bound is the host's check on what a worker answers (review
/// 2385's W10), not a choice of which streams play.
pub const MAX_RATE: u32 = 2 * 0x00FF_FFFF;

/// The most channels a decoded clip may have.
///
/// A program configuration element names at most fifteen front, fifteen side and fifteen back
/// elements, each a pair at most, three LFE channels and the rest: under a hundred. The bound is the
/// host's check on what a worker answers, not a choice of which streams play.
pub const MAX_CHANNELS: u16 = 128;

/// Why an AAC session does not start, or a run of access units does not decode (ADR 6447).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AacError {
    /// A track of an object type other than ISO/IEC 14496-3 audio.
    #[error(
        "a sound track of object type 0x{0:02x}, where this player decodes ISO/IEC 14496-3 audio \
         (0x{mpeg4:02x})",
        mpeg4 = OBJECT_TYPE_MPEG4_AUDIO
    )]
    ObjectType(u8),
    /// A track with no `AudioSpecificConfig`.
    #[error("a sound track with no AudioSpecificConfig, which an AAC decoder starts from")]
    NoConfiguration,
    /// An `AudioSpecificConfig` the decoder does not read: the decoder's own words.
    #[error("an AudioSpecificConfig the decoder does not read: {0}")]
    ConfigurationUnread(String),
    /// An `AudioSpecificConfig` the decoder reads and does not run: the decoder's own words.
    #[error("an AudioSpecificConfig the decoder does not run: {0}")]
    ConfigurationNotRun(String),
    /// An access unit that decodes to a channel count or rate this player does not hold.
    #[error(
        "an access unit that decodes to {channels} channel(s) at {rate} Hz, where this player \
         holds 1 to {max} channels",
        max = MAX_CHANNELS
    )]
    ChannelsOrRate {
        /// The unit's samples a second a channel.
        rate: u32,
        /// The unit's channels.
        channels: u16,
    },
    /// A stream whose output changes after its first access unit.
    #[error(
        "a stream whose output changes from {} Hz and {} channel(s) to {} Hz and {} channel(s) \
         after its first access unit",
        .first.0, .first.1, .then.0, .then.1
    )]
    FormatChanged {
        /// The rate and channels of the first access unit.
        first: (u32, u16),
        /// The rate and channels of the access unit that differs.
        then: (u32, u16),
    },
    /// An access unit that decodes past `MAX_FRAMES_PER_UNIT` samples a channel.
    #[error(
        "an access unit that decodes to {0} samples a channel, past the {max} one holds",
        max = MAX_FRAMES_PER_UNIT
    )]
    UnitTooLong(usize),
    /// A run of access units that decodes past the samples one reply carries.
    #[error("a run of access units that decodes past the {0} samples one reply carries")]
    PastTheReply(usize),
}

/// One run's samples, as the worker answers them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pcm {
    /// The output's samples per second per channel.
    pub rate: u32,
    /// The output's channels.
    pub channels: u16,
    /// How many of the run's access units the decoder refused and were played as silence.
    pub concealed: u32,
    /// The speaker of each output channel as a `WAVE_FORMAT_EXTENSIBLE` channel mask, or `0` where
    /// the decoder states no order ([`Session::new`]).
    pub speakers: u32,
    /// Frames of silence in front of [`Self::samples`]: what the access units refused before the
    /// first one decoded are played as, counted rather than written out, since they are as many as
    /// a damaged clip has and may be from any number of earlier runs (ADR 9888).
    pub before: u64,
    /// The samples, interleaved, each in the most significant bits of an `i32` as `crate::sound`'s.
    pub samples: Vec<i32>,
}

/// One clip's decoder, from its configuration to its last access unit.
pub struct Session {
    decoder: Decoder,
    /// The rate and channels of the first access unit decoded, which every later one must keep.
    output: Option<(u32, u16)>,
    /// Samples a channel of the last access unit decoded: a concealed unit's length.
    last_frames: usize,
    /// Access units refused before the first one decoded, whose silence waits for that unit to
    /// state the format and the length it is to be in.
    unplaced: u64,
    /// The channel mask of the configuration's output order, before it is checked against the
    /// channels a unit decodes to ([`speakers`]).
    layout: u64,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Session")
            .field("output", &self.output)
            .field("last_frames", &self.last_frames)
            .field("unplaced", &self.unplaced)
            .field("layout", &self.layout)
            .finish_non_exhaustive()
    }
}

impl Session {
    /// A decoder for a track of `object_type` whose `DecoderSpecificInfo` is `config`.
    ///
    /// # Errors
    ///
    /// [`AacError`] for an object type other than ISO/IEC 14496-3 audio, a missing configuration,
    /// or one the decoder does not read or does not run.
    pub fn new(object_type: u8, config: &[u8]) -> Result<Self, AacError> {
        if object_type != OBJECT_TYPE_MPEG4_AUDIO {
            return Err(AacError::ObjectType(object_type));
        }
        if config.is_empty() {
            return Err(AacError::NoConfiguration);
        }
        let stream = rusty_aac::config::parse(config)
            .map_err(|error| AacError::ConfigurationUnread(error.to_string()))?;
        let frames = stream
            .frame_length
            .saturating_mul(if stream.sbr { 2 } else { 1 });
        let layout = layout(&stream);
        let decoder = Decoder::with_stream_config(stream)
            .map_err(|error| AacError::ConfigurationNotRun(error.to_string()))?;
        Ok(Self {
            decoder,
            output: None,
            last_frames: frames.min(MAX_FRAMES_PER_UNIT),
            unplaced: 0,
            layout,
        })
    }

    /// Decodes `units`, the next access units of the clip in order, into at most `max_samples`
    /// samples.
    ///
    /// # Errors
    ///
    /// [`AacError`] for output past `max_samples`, an access unit that decodes past
    /// [`MAX_FRAMES_PER_UNIT`] or [`MAX_CHANNELS`], or a stream whose rate or channels change after
    /// its first access unit — the host holds one format a clip.
    pub fn decode(&mut self, units: &[&[u8]], max_samples: usize) -> Result<Pcm, AacError> {
        let mut samples = Vec::new();
        let mut concealed = 0u32;
        let mut before = 0u64;
        for unit in units {
            let Ok(audio) = self.decoder.decode(unit, None) else {
                concealed = concealed.saturating_add(1);
                // Before the first decoded unit the output's format is not yet known — implicit
                // SBR and parametric stereo decide it in the stream, not in the configuration —
                // so the unit's silence waits for that unit and goes in front of it. Left out, the
                // edit list's priming skip, which counts decoded samples, would cut real sound and
                // start the clip, and the pictures on its clock, a unit early (review 2389's S07).
                match self.output {
                    Some((_, channels)) => {
                        let silence = self.last_frames.saturating_mul(usize::from(channels));
                        bounded(samples.len(), silence, max_samples)?;
                        samples.resize(samples.len().saturating_add(silence), 0);
                    }
                    None => self.unplaced = self.unplaced.saturating_add(1),
                }
                continue;
            };
            let format = (audio.sample_rate, audio.channels);
            if format.1 == 0 || format.1 > MAX_CHANNELS || format.0 == 0 {
                return Err(AacError::ChannelsOrRate {
                    rate: format.0,
                    channels: format.1,
                });
            }
            match self.output {
                Some(first) if first != format => {
                    return Err(AacError::FormatChanged {
                        first,
                        then: format,
                    });
                }
                _ => self.output = Some(format),
            }
            let frames = audio.frames();
            if frames > MAX_FRAMES_PER_UNIT {
                return Err(AacError::UnitTooLong(frames));
            }
            self.last_frames = frames;
            if self.unplaced > 0 {
                // No sample is held yet, or the format would have been known: the silence is in
                // front of everything this run hands back.
                before = self
                    .unplaced
                    .saturating_mul(u64::try_from(frames).unwrap_or(u64::MAX));
                self.unplaced = 0;
            }
            bounded(samples.len(), audio.samples.len(), max_samples)?;
            samples.extend(audio.samples.iter().map(|&sample| top_aligned(sample)));
        }
        let (rate, channels) = self.output.unwrap_or((0, 0));
        Ok(Pcm {
            rate,
            channels,
            concealed,
            speakers: speakers(self.layout, channels),
            before,
            samples,
        })
    }
}

/// The channel mask of the order the decoder puts `stream`'s channels out in, or `0`.
///
/// `rusty_aac` orders a configuration's channels by speaker, the order a
/// `WAVE_FORMAT_EXTENSIBLE` channel mask names them in (its layout module, from the channel
/// configuration's elements or the program configuration element's), and states that order as a
/// mask whose low eighteen bits are the WAVE mask's speakers bit for bit; it states `0` where a
/// program configuration names speakers it cannot order, which keeps the element order. A
/// configuration learned from a program configuration element inside the stream is not known
/// here, and is `0` too (ADR 3405). ISO/IEC 14496-3, which assigns the speakers, is not held.
fn layout(stream: &rusty_aac::config::StreamConfig) -> u64 {
    use rusty_aac::decode::layout::{OutputConfig, default_layout, pce_layout};
    let map = match (&stream.pce, stream.channel_config) {
        (Some(pce), _) => pce_layout(pce),
        (None, 0) => return 0,
        (None, configuration) => match default_layout(configuration, false) {
            Some(map) => map,
            None => return 0,
        },
    };
    OutputConfig::configure(map, false).mask
}

/// The speakers of `channels` decoded channels under `layout`, as a WAVE channel mask: the layout's
/// where it names exactly one speaker a channel within the WAVE mask's thirty-two bits, and `0` —
/// the channels by their order — otherwise, as for a mono core that parametric stereo made two
/// channels.
fn speakers(layout: u64, channels: u16) -> u32 {
    u32::try_from(layout)
        .ok()
        .filter(|mask| mask.count_ones() == u32::from(channels))
        .unwrap_or(0)
}

/// Refuses `adding` samples to `held` past `max`.
fn bounded(held: usize, adding: usize, max: usize) -> Result<(), AacError> {
    if held.saturating_add(adding) > max {
        return Err(AacError::PastTheReply(max));
    }
    Ok(())
}

/// A decoded sample — `rusty_aac`'s `f32`, full scale at ±1 — in the most significant bits of an
/// `i32`, as every sample the worker answers is (`crate::sound`): `x · 2³¹`, held to the type's
/// range, so that a sample at or past full scale is the largest the type holds.
#[must_use]
pub fn top_aligned(sample: f32) -> i32 {
    let scaled = f64::from(sample) * 2_147_483_648.0;
    // `as` saturates at the type's bounds and maps NaN to 0, which is the whole of what this
    // conversion asks of a value outside the range.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a float to integer `as` saturates; that saturation is the clamp"
    )]
    let word = scaled as i32;
    word
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_scale_and_past_it_are_the_largest_words() {
        assert_eq!(top_aligned(0.0), 0);
        assert_eq!(top_aligned(0.5), 1 << 30);
        assert_eq!(top_aligned(-1.0), i32::MIN);
        assert_eq!(top_aligned(1.0), i32::MAX);
        assert_eq!(top_aligned(7.0), i32::MAX);
        assert_eq!(top_aligned(f32::NAN), 0);
    }

    #[test]
    fn a_track_that_is_not_mpeg4_audio_or_has_no_configuration_is_refused() {
        assert!(Session::new(0x6b, &[0x12, 0x10]).is_err());
        assert!(Session::new(OBJECT_TYPE_MPEG4_AUDIO, &[]).is_err());
    }

    #[test]
    fn a_unit_the_decoder_refuses_is_counted_and_the_session_goes_on() {
        // AAC LC, 44.1 kHz, two channels (ISO/IEC 14496-3's AudioSpecificConfig: object type 2,
        // frequency index 4, channel configuration 2).
        let mut session = Session::new(OBJECT_TYPE_MPEG4_AUDIO, &[0x12, 0x10]).expect("LC");
        // An empty unit, and a single channel element cut short after its element tag.
        let pcm = session.decode(&[&[], &[0x00]], 1 << 20).expect("a run");
        assert_eq!(pcm.concealed, 2);
        assert_eq!(pcm.samples, Vec::<i32>::new());
    }

    /// Review 2389's S07: a unit refused before the first one decoded is a unit of silence in front
    /// of it, in the format that unit states — in the same run or a later one — so the clip's
    /// timeline, and the priming skip that counts its samples, is a unit long per refused unit
    /// exactly as it is after the first.
    #[test]
    fn a_refused_first_unit_is_a_frame_of_silence() {
        let rate = 48_000;
        let input: Vec<f32> = (0..4096_u16)
            .flat_map(|n| {
                let value = (f32::from(n) * 0.05).sin() * 0.5;
                [value, value]
            })
            .collect();
        let mut encoder = rusty_aac::AacEncoder::new(rusty_aac::AacEncoderConfig::default());
        encoder.push_pcm(&input, 2, rate).expect("encoded");
        encoder.finish();
        let mut units = Vec::new();
        while let Ok(packet) = encoder.next_packet() {
            units.push(packet.data);
        }
        let config = rusty_aac::audio_specific_config_bytes(rate, 2);
        let whole: Vec<&[u8]> = units.iter().map(Vec::as_slice).collect();
        let alone = Session::new(OBJECT_TYPE_MPEG4_AUDIO, &config)
            .expect("LC")
            .decode(&whole, 1 << 22)
            .expect("the run");
        // One unit of silence is 1024 frames, stated and not written out (ADR 9888); what follows it
        // is the clip's own units, whose samples need not equal a clean session's bit for bit,
        // because a refused unit may leave its mark on the decoder's state.
        let timeline = |pcm: &Pcm| (pcm.before, pcm.samples.len());
        let expected = (1024, alone.samples.len());

        let mut damaged: Vec<&[u8]> = vec![&[0x00]];
        damaged.extend(&whole);
        let pcm = Session::new(OBJECT_TYPE_MPEG4_AUDIO, &config)
            .expect("LC")
            .decode(&damaged, 1 << 22)
            .expect("the run");
        assert_eq!(pcm.concealed, 1);
        assert_eq!(
            timeline(&pcm),
            expected,
            "one unit of silence, then the clip"
        );

        let mut session = Session::new(OBJECT_TYPE_MPEG4_AUDIO, &config).expect("LC");
        let first = session.decode(&[&[0x00]], 1 << 22).expect("a run");
        assert_eq!(
            first.samples,
            Vec::<i32>::new(),
            "no format to be silent in yet"
        );
        let then = session.decode(&whole, 1 << 22).expect("the run after");
        assert_eq!(
            timeline(&then),
            expected,
            "the silence waits for the next run's first unit"
        );
    }

    /// The speakers each channel configuration's output order names (ADR 3405): mono is the front
    /// centre, stereo the front pair, 5.1 the six of the WAVE mask's first six bits — the order the
    /// decoder puts them out in — and a count the layout does not match, as parametric stereo makes
    /// of a mono core, is no speaker at all.
    #[test]
    fn a_channel_configuration_names_its_speakers_in_the_decoders_order() {
        // AudioSpecificConfig: object type 2, frequency index 4, channel configuration 1, 2, 6.
        for (config, channels, mask) in [
            ([0x12, 0x08], 1, 0x4),
            ([0x12, 0x10], 2, 0x3),
            ([0x12, 0x30], 6, 0x3f),
        ] {
            let stream = rusty_aac::config::parse(&config).expect("a configuration");
            assert_eq!(speakers(layout(&stream), channels), mask, "{config:x?}");
        }
        assert_eq!(speakers(0x4, 2), 0, "a mono layout decoded to two channels");
        assert_eq!(
            speakers(1 << 35, 1),
            0,
            "a speaker past the WAVE mask's bits"
        );
    }
}
