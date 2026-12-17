//! What crosses the helper's two pipes: orders on its standard input, replies on its standard output.
//!
//! Each message is a tag byte and its fields, little-endian, with no frame around it: both ends are
//! this crate, built from one tree and installed together, so there is no version to negotiate.
//!
//! | from the window | fields |
//! |---|---|
//! | [`SOUND`] | none: a new sound, whose samples follow, in place of the one held |
//! | [`SAMPLES`] | a count (`u32`) and that many samples (`f32` each), added at the sound's end |
//! | [`COMPLETE`] | none: the sound's last samples have been sent |
//! | [`PLAY`] | a pass's serial (`u64`), the frame of the sound it starts at (`u64`) and how many frames it plays (`u64`, at most) |
//! | [`PAUSE`] | none: stop the pass, and say the frame the device reached |
//! | [`STOP`] | none |
//!
//! A sound is sent a run at a time as it is decoded and held once by the helper, which starts a
//! pass at its first samples and plays a repeat or a resumption from the same copy (ADR 3457).
//!
//! The end of the window's pipe is the order to end: the helper stops what sounds and exits.
//!
//! | from the helper | fields |
//! |---|---|
//! | [`OPENED`] | the device's rate (`u32`) and channel count (`u16`), once, first |
//! | [`FAILED`] | why the device was not opened (text), once, in place of [`OPENED`]; the helper then exits |
//! | [`STARTED`] | the serial of the sound now sounding |
//! | [`REFUSED`] | the serial of a sound the device would not start, and why (text) |
//! | [`PLAYED`] | the serial of a sound and how many of its frames (`u64`) have been written — the media clock's master |
//! | [`ENDED`] | the serial of a pass whose last sample has been written |
//! | [`PAUSED`] | the serial of a pass stopped by [`PAUSE`], and the frames of it the device had reached (`u64`) |
//!
//! Text is a `u32` byte count and that many bytes of UTF-8, at most [`MAX_TEXT`]. Every count is
//! checked against its bound before anything is allocated.

use std::io::{Read, Write};

/// A new sound, its samples to follow, in place of the one held; what sounds is stopped.
pub const SOUND: u8 = 1;
/// An order to stop whatever sounds.
pub const STOP: u8 = 2;
/// Samples added at the end of the sound held.
pub const SAMPLES: u8 = 3;
/// The sound held has had its last samples.
pub const COMPLETE: u8 = 4;
/// An order to play a pass of the sound held in place of whatever sounds.
pub const PLAY: u8 = 5;
/// An order to stop the pass that sounds and say where the device had reached in it.
pub const PAUSE: u8 = 6;

/// The device is open, and this is its format.
pub const OPENED: u8 = 1;
/// The device was not opened, and this is why.
pub const FAILED: u8 = 2;
/// The sound with this serial sounds.
pub const STARTED: u8 = 3;
/// The sound with this serial was not started, and this is why.
pub const REFUSED: u8 = 4;
/// The sound with this serial came to its end.
pub const ENDED: u8 = 5;
/// This many frames of the sound with this serial have been written to the device (ADR 3342).
pub const PLAYED: u8 = 6;
/// The pass with this serial was paused after the device had reached this many of its frames.
pub const PAUSED: u8 = 7;
/// The device had reached this many frames of the pass with this serial as it was reported
/// (ADR 3555).
pub const HEARD: u8 = 8;
/// The pass with this serial ended before its last frame, because the device failed while it
/// sounded, and this is why (ADR 8186).
pub const BROKE: u8 = 9;

/// The most samples one sound may carry: `viewer_host::sound::MAX_PLAYED_SAMPLES`, which bounds
/// what the window holds of a sound, held by the helper as its own bound on what it reads (256 MiB
/// of `f32`, ADR 8184).
pub const MAX_SAMPLES: usize = 1 << 26;

/// The longest text either side reads, in bytes: a sentence from the device, never a document's.
pub const MAX_TEXT: usize = 4096;

/// How many samples cross per write and per read, so that a run is never held twice in full as
/// bytes beside its samples.
const CHUNK: usize = 16 * 1024;

/// The device's format, which the window converts each sound to before it is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    /// Frames per second.
    pub rate: u32,
    /// Samples per frame.
    pub channels: u16,
}

/// An order, as the helper reads it.
#[derive(Debug, PartialEq)]
pub enum Order {
    /// A new sound in place of the one held, its samples to follow; what sounds stops.
    Sound,
    /// Samples, interleaved at the device's format as fractions of full scale, added at the end of
    /// the sound held.
    Samples(Vec<f32>),
    /// The sound held has had its last samples.
    Complete,
    /// Play the sound held from frame `from` for at most `frames` frames, as the pass numbered
    /// `serial`, in place of whatever sounds.
    Play {
        /// The window's number for this pass, which its replies carry back.
        serial: u64,
        /// The frame of the sound the pass starts at.
        from: u64,
        /// The most frames the pass plays; it ends sooner where the sound does.
        frames: u64,
    },
    /// Stop the pass that sounds, and say how far the device had reached in it.
    Pause,
    /// Stop whatever sounds.
    Stop,
}

/// A reply, as the window reads it.
#[derive(Debug, PartialEq, Eq)]
pub enum Reply {
    /// The device is open, in this format.
    Opened(Format),
    /// The device was not opened, for this reason.
    Failed(String),
    /// The sound with this serial sounds.
    Started(u64),
    /// The sound with this serial was not started.
    Refused {
        /// Its serial.
        serial: u64,
        /// Why.
        why: String,
    },
    /// The pass with this serial came to its end.
    Ended(u64),
    /// The pass with this serial was paused.
    Paused {
        /// Its serial.
        serial: u64,
        /// The frames of the pass the device had reached: written, less what the device said it
        /// still held unplayed.
        frames: u64,
    },
    /// This many frames of the sound with this serial have been written to the device.
    Played {
        /// Its serial.
        serial: u64,
        /// Frames written since it started.
        frames: u64,
    },
    /// The device had reached this many frames of the sound with this serial as it was reported.
    Heard {
        /// Its serial.
        serial: u64,
        /// Frames written, less those the device still held unplayed.
        frames: u64,
    },
    /// The pass with this serial ended before its last frame: the device failed while it sounded.
    Broke {
        /// Its serial.
        serial: u64,
        /// The device's failure, as it said it.
        why: String,
    },
}

/// Why a message could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum WireError {
    /// The pipe failed, or ended inside a message.
    #[error("the pipe: {0}")]
    Pipe(#[from] std::io::Error),
    /// A tag neither side writes.
    #[error("a message tagged {0}, which is not one of this wire's")]
    UnknownTag(u8),
    /// A sound longer than [`MAX_SAMPLES`].
    #[error("a sound of {0} samples, past the {MAX_SAMPLES} one sound may carry")]
    TooManySamples(u64),
    /// A text longer than [`MAX_TEXT`].
    #[error("a text of {0} bytes, past the {MAX_TEXT} a reply may carry")]
    TooLong(u64),
    /// A text that is not UTF-8.
    #[error("a text that is not UTF-8")]
    NotText,
}

/// Writes the order to hold a new sound, its samples to follow.
///
/// # Errors
///
/// The pipe's failure.
pub fn write_sound(to: &mut impl Write) -> Result<(), WireError> {
    write_tag(to, SOUND)
}

/// Writes `samples` to be added at the end of the sound held.
///
/// # Errors
///
/// [`WireError::TooManySamples`] past [`MAX_SAMPLES`], before anything is written; otherwise the
/// pipe's failure.
pub fn write_samples(to: &mut impl Write, samples: &[f32]) -> Result<(), WireError> {
    let count = u32::try_from(samples.len())
        .ok()
        .filter(|count| usize::try_from(*count).is_ok_and(|count| count <= MAX_SAMPLES))
        .ok_or_else(|| {
            WireError::TooManySamples(u64::try_from(samples.len()).unwrap_or(u64::MAX))
        })?;
    to.write_all(&[SAMPLES])?;
    to.write_all(&count.to_le_bytes())?;
    let mut bytes = Vec::with_capacity(CHUNK.saturating_mul(4));
    for chunk in samples.chunks(CHUNK) {
        bytes.clear();
        for sample in chunk {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        to.write_all(&bytes)?;
    }
    to.flush()?;
    Ok(())
}

/// Writes that the sound held has had its last samples.
///
/// # Errors
///
/// The pipe's failure.
pub fn write_complete(to: &mut impl Write) -> Result<(), WireError> {
    write_tag(to, COMPLETE)
}

/// Writes the order to play the sound held from frame `from` for at most `frames` frames, as the
/// pass numbered `serial`.
///
/// # Errors
///
/// The pipe's failure.
pub fn write_play(
    to: &mut impl Write,
    serial: u64,
    from: u64,
    frames: u64,
) -> Result<(), WireError> {
    to.write_all(&[PLAY])?;
    to.write_all(&serial.to_le_bytes())?;
    to.write_all(&from.to_le_bytes())?;
    to.write_all(&frames.to_le_bytes())?;
    to.flush()?;
    Ok(())
}

/// Writes the order to pause the pass that sounds.
///
/// # Errors
///
/// The pipe's failure.
pub fn write_pause(to: &mut impl Write) -> Result<(), WireError> {
    write_tag(to, PAUSE)
}

/// Writes an order of a tag alone, and flushes it.
fn write_tag(to: &mut impl Write, tag: u8) -> Result<(), WireError> {
    to.write_all(&[tag])?;
    to.flush()?;
    Ok(())
}

/// Writes the order to stop whatever sounds.
///
/// # Errors
///
/// The pipe's failure.
pub fn write_stop(to: &mut impl Write) -> Result<(), WireError> {
    write_tag(to, STOP)
}

/// Reads the next order; `None` where the window's pipe ended between orders.
///
/// # Errors
///
/// The pipe's failure, an end inside an order, an unknown tag, or a run past [`MAX_SAMPLES`].
pub fn read_order(from: &mut impl Read) -> Result<Option<Order>, WireError> {
    let Some(tag) = read_tag(from)? else {
        return Ok(None);
    };
    match tag {
        SOUND => Ok(Some(Order::Sound)),
        COMPLETE => Ok(Some(Order::Complete)),
        PAUSE => Ok(Some(Order::Pause)),
        PLAY => Ok(Some(Order::Play {
            serial: u64::from_le_bytes(read_array(from)?),
            from: u64::from_le_bytes(read_array(from)?),
            frames: u64::from_le_bytes(read_array(from)?),
        })),
        SAMPLES => {
            let count = u32::from_le_bytes(read_array(from)?);
            let count = usize::try_from(count)
                .ok()
                .filter(|count| *count <= MAX_SAMPLES)
                .ok_or(WireError::TooManySamples(u64::from(count)))?;
            let mut samples = Vec::with_capacity(count);
            let mut bytes = vec![0_u8; CHUNK.saturating_mul(4)];
            while samples.len() < count {
                let wanted = count.saturating_sub(samples.len()).min(CHUNK);
                let Some(part) = bytes.get_mut(..wanted.saturating_mul(4)) else {
                    break;
                };
                from.read_exact(part)?;
                samples.extend(
                    part.as_chunks::<4>()
                        .0
                        .iter()
                        .map(|word| f32::from_le_bytes(*word)),
                );
            }
            Ok(Some(Order::Samples(samples)))
        }
        STOP => Ok(Some(Order::Stop)),
        other => Err(WireError::UnknownTag(other)),
    }
}

/// Writes one reply and flushes it.
///
/// # Errors
///
/// The pipe's failure.
pub fn write_reply(to: &mut impl Write, reply: &Reply) -> Result<(), WireError> {
    match reply {
        Reply::Opened(format) => {
            to.write_all(&[OPENED])?;
            to.write_all(&format.rate.to_le_bytes())?;
            to.write_all(&format.channels.to_le_bytes())?;
        }
        Reply::Failed(why) => {
            to.write_all(&[FAILED])?;
            write_text(to, why)?;
        }
        Reply::Started(serial) => {
            to.write_all(&[STARTED])?;
            to.write_all(&serial.to_le_bytes())?;
        }
        Reply::Refused { serial, why } => {
            to.write_all(&[REFUSED])?;
            to.write_all(&serial.to_le_bytes())?;
            write_text(to, why)?;
        }
        Reply::Ended(serial) => {
            to.write_all(&[ENDED])?;
            to.write_all(&serial.to_le_bytes())?;
        }
        Reply::Played { serial, frames } => {
            to.write_all(&[PLAYED])?;
            to.write_all(&serial.to_le_bytes())?;
            to.write_all(&frames.to_le_bytes())?;
        }
        Reply::Heard { serial, frames } => {
            to.write_all(&[HEARD])?;
            to.write_all(&serial.to_le_bytes())?;
            to.write_all(&frames.to_le_bytes())?;
        }
        Reply::Paused { serial, frames } => {
            to.write_all(&[PAUSED])?;
            to.write_all(&serial.to_le_bytes())?;
            to.write_all(&frames.to_le_bytes())?;
        }
        Reply::Broke { serial, why } => {
            to.write_all(&[BROKE])?;
            to.write_all(&serial.to_le_bytes())?;
            write_text(to, why)?;
        }
    }
    to.flush()?;
    Ok(())
}

/// Reads the next reply; `None` where the helper's pipe ended between replies.
///
/// # Errors
///
/// The pipe's failure, an end inside a reply, an unknown tag, or a text past [`MAX_TEXT`] or not
/// UTF-8.
pub fn read_reply(from: &mut impl Read) -> Result<Option<Reply>, WireError> {
    let Some(tag) = read_tag(from)? else {
        return Ok(None);
    };
    let reply = match tag {
        OPENED => Reply::Opened(Format {
            rate: u32::from_le_bytes(read_array(from)?),
            channels: u16::from_le_bytes(read_array(from)?),
        }),
        FAILED => Reply::Failed(read_text(from)?),
        STARTED => Reply::Started(u64::from_le_bytes(read_array(from)?)),
        REFUSED => Reply::Refused {
            serial: u64::from_le_bytes(read_array(from)?),
            why: read_text(from)?,
        },
        ENDED => Reply::Ended(u64::from_le_bytes(read_array(from)?)),
        PLAYED => Reply::Played {
            serial: u64::from_le_bytes(read_array(from)?),
            frames: u64::from_le_bytes(read_array(from)?),
        },
        HEARD => Reply::Heard {
            serial: u64::from_le_bytes(read_array(from)?),
            frames: u64::from_le_bytes(read_array(from)?),
        },
        PAUSED => Reply::Paused {
            serial: u64::from_le_bytes(read_array(from)?),
            frames: u64::from_le_bytes(read_array(from)?),
        },
        BROKE => Reply::Broke {
            serial: u64::from_le_bytes(read_array(from)?),
            why: read_text(from)?,
        },
        other => return Err(WireError::UnknownTag(other)),
    };
    Ok(Some(reply))
}

/// The tag byte, or `None` at an end between messages.
fn read_tag(from: &mut impl Read) -> Result<Option<u8>, WireError> {
    let mut tag = [0_u8; 1];
    loop {
        match from.read(&mut tag) {
            Ok(0) => return Ok(None),
            Ok(_) => return Ok(Some(tag[0])),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error.into()),
        }
    }
}

fn read_array<const N: usize>(from: &mut impl Read) -> Result<[u8; N], WireError> {
    let mut bytes = [0_u8; N];
    from.read_exact(&mut bytes)?;
    Ok(bytes)
}

/// A text, cut at [`MAX_TEXT`] bytes on a character boundary so that a long sentence is still said.
fn write_text(to: &mut impl Write, text: &str) -> Result<(), WireError> {
    let mut end = text.len().min(MAX_TEXT);
    while !text.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    let bytes = text.as_bytes().get(..end).unwrap_or_default();
    // At most `MAX_TEXT`, which a `u32` holds.
    let length = u32::try_from(bytes.len()).unwrap_or(0);
    to.write_all(&length.to_le_bytes())?;
    to.write_all(bytes)?;
    Ok(())
}

fn read_text(from: &mut impl Read) -> Result<String, WireError> {
    let length = u32::from_le_bytes(read_array(from)?);
    let length = usize::try_from(length)
        .ok()
        .filter(|length| *length <= MAX_TEXT)
        .ok_or(WireError::TooLong(u64::from(length)))?;
    let mut bytes = vec![0_u8; length];
    from.read_exact(&mut bytes)?;
    String::from_utf8(bytes).map_err(|_| WireError::NotText)
}

#[cfg(test)]
mod tests {
    use super::{
        Format, MAX_SAMPLES, MAX_TEXT, Order, Reply, WireError, read_order, read_reply,
        write_complete, write_pause, write_play, write_reply, write_samples, write_sound,
        write_stop,
    };

    #[test]
    fn every_order_reads_back_as_written() {
        let samples: Vec<f32> = (0..40_000_u16).map(|n| f32::from(n) / 40_000.0).collect();
        let mut pipe = Vec::new();
        write_sound(&mut pipe).expect("a vector takes it");
        write_samples(&mut pipe, &samples).expect("a vector takes it");
        write_complete(&mut pipe).expect("a vector takes it");
        write_play(&mut pipe, 7, 3, u64::MAX).expect("a vector takes it");
        write_pause(&mut pipe).expect("a vector takes it");
        write_stop(&mut pipe).expect("a vector takes it");
        let mut from = pipe.as_slice();
        for order in [
            Order::Sound,
            Order::Samples(samples),
            Order::Complete,
            Order::Play {
                serial: 7,
                from: 3,
                frames: u64::MAX,
            },
            Order::Pause,
            Order::Stop,
        ] {
            assert_eq!(read_order(&mut from).expect("well formed"), Some(order));
        }
        assert_eq!(read_order(&mut from).expect("an end between orders"), None);
    }

    #[test]
    fn every_reply_reads_back_as_written() {
        let replies = [
            Reply::Opened(Format {
                rate: 48_000,
                channels: 2,
            }),
            Reply::Failed("no device".to_owned()),
            Reply::Started(3),
            Reply::Refused {
                serial: 4,
                why: "busy".to_owned(),
            },
            Reply::Ended(3),
            Reply::Played {
                serial: 3,
                frames: 4800,
            },
            Reply::Paused {
                serial: 3,
                frames: 4321,
            },
            Reply::Heard {
                serial: 3,
                frames: 4000,
            },
            Reply::Broke {
                serial: 3,
                why: "the device was unplugged".to_owned(),
            },
        ];
        let mut pipe = Vec::new();
        for reply in &replies {
            write_reply(&mut pipe, reply).expect("a vector takes it");
        }
        let mut from = pipe.as_slice();
        for reply in replies {
            assert_eq!(read_reply(&mut from).expect("well formed"), Some(reply));
        }
        assert_eq!(read_reply(&mut from).expect("an end"), None);
    }

    /// A count past the bound is refused before its samples are allocated.
    #[test]
    fn a_run_past_the_bound_is_refused_unread() {
        let mut pipe = vec![super::SAMPLES];
        pipe.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(
            read_order(&mut pipe.as_slice()),
            Err(WireError::TooManySamples(count)) if count == u64::from(u32::MAX)
        ));
        let too_many = vec![0.0_f32; MAX_SAMPLES + 1];
        assert!(matches!(
            write_samples(&mut Vec::new(), &too_many),
            Err(WireError::TooManySamples(_))
        ));
    }

    /// A long sentence is cut on a character boundary, and a short read inside a message is the
    /// pipe's error rather than an end.
    #[test]
    fn a_long_text_is_cut_and_a_cut_message_is_an_error() {
        let long = "é".repeat(MAX_TEXT);
        let mut pipe = Vec::new();
        write_reply(&mut pipe, &Reply::Failed(long)).expect("a vector takes it");
        let Some(Reply::Failed(said)) = read_reply(&mut pipe.as_slice()).expect("well formed")
        else {
            panic!("not the reply written");
        };
        assert!(said.len() <= MAX_TEXT && said.chars().all(|c| c == 'é'));
        let cut = pipe.get(..3).expect("longer than three bytes");
        assert!(matches!(read_reply(&mut &cut[..]), Err(WireError::Pipe(_))));
        assert!(matches!(
            read_reply(&mut &[0xFF_u8][..]),
            Err(WireError::UnknownTag(0xFF))
        ));
    }
}
