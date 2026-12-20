//! A rendition's clip, a movie's file and a sound's file, asked of the reader's level and handed to
//! the host.

use super::editing::ask;
use super::{DocumentId, Viewer};
#[cfg(doc)]
use crate::Command;
use crate::event::{Event, Extraction};

impl Viewer {
    /// A chain's media requests in its order: each clip through [`Self::media`], and each of
    /// §12.6.4.14's stop, pause and resume to the window that holds the association (ADR 3433).
    pub(super) fn media_requests(
        &mut self,
        id: DocumentId,
        requests: Vec<crate::interact::MediaRequest>,
        events: &mut Vec<Event>,
    ) {
        for request in requests {
            match request {
                crate::interact::MediaRequest::Play(clip, rendition) => {
                    self.media(id, *clip, rendition, events);
                }
                crate::interact::MediaRequest::Operate(annotation, operation) => {
                    if !self.operate_form_clip(id, annotation, operation, events) {
                        events.push(Event::OperateMedia {
                            document: id,
                            annotation,
                            operation,
                        });
                    }
                }
            }
        }
    }

    /// §13.2.4.2's clip, asked of the reader's level for Table 286's `/TF` and handed over if it is
    /// let through — the four verdicts as [`Self::edit`] has them.
    ///
    /// **Only an embedded clip asks**: `/TF` governs "a temporary file in order to play a media
    /// clip", a player handed a URL or a named file is given no file this program wrote, and a
    /// movie's or a sound's file has no Table 286 standing over it at all (ADRs 1961, 2382).
    pub(super) fn media(
        &mut self,
        id: DocumentId,
        clip: pdf_model::media::Clip,
        rendition: Option<crate::Associated>,
        events: &mut Vec<Event>,
    ) {
        use crate::notes::{Standing as Worded, restricted};
        use pdf_model::restriction::{Operation, Verdict};
        if matches!(clip.data, pdf_model::media::Data::Form(_)) {
            // Nothing is handed over and no file is written, so no level is asked (ADR 4179).
            return self.play_form_clip(id, &clip, rendition, events);
        }
        // Table 218's `/OP` 0 stops the rendition already associated with the annotation, and a
        // form clip's is this crate's to stop.
        if let Some(associated) = rendition
            && !associated.or_resume
        {
            self.end_form_clip(id, associated.annotation, events);
        }
        let operation = Operation::HandOverMedia;
        let level = self.restrictions;
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        let level = level.under(open.restrictions).level(operation).level();
        let asserted = match (&clip.data, clip.temporary_file) {
            (pdf_model::media::Data::Embedded(_), Some(temporary_file)) => {
                pdf_model::restriction::media(&open.document, temporary_file)
            }
            _ => Vec::new(),
        };
        let verdict = level.verdict(asserted);
        if let Verdict::Refuse(restrictions) = verdict {
            events.push(Event::Refused {
                document: id,
                operation,
                notes: restricted(operation, &restrictions, Worded::Refused),
            });
            return;
        }
        let Some((media, sound)) = media_of(id, &open.document, &clip, rendition, events) else {
            return;
        };
        let content_type = clip.content_type;
        match verdict {
            // `Refuse` returned above, before anything was decoded.
            Verdict::Proceed | Verdict::Refuse(_) => events.push(Event::Media {
                document: id,
                content_type,
                media,
                sound,
            }),
            Verdict::Warn(restrictions) => {
                events.push(Event::Media {
                    document: id,
                    content_type,
                    media,
                    sound,
                });
                events.push(Event::Warned {
                    document: id,
                    operation,
                    notes: restricted(operation, &restrictions, Worded::Warned),
                });
            }
            Verdict::Ask(restrictions) => {
                ask(
                    id,
                    open,
                    crate::open::Held::Media {
                        content_type,
                        media,
                        sound,
                    },
                    operation,
                    restricted(operation, &restrictions, Worded::Asked),
                    events,
                );
            }
        }
    }
}

/// The clock of a form `XObject` clip playing in a screen annotation's rectangle (ADR 4179).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FormClock {
    /// Milliseconds of ticks until §13.2.5's active duration ends, or `None` for a clip that plays
    /// until it is stopped ([`pdf_model::media::Playing::active_seconds`]).
    left: Option<f64>,
    /// Whether the clock runs: Table 291's `/A` false starts it paused — "the media shall be
    /// initially paused when activated" — and Table 218's `/OP` 2 and 3 pause and resume it.
    running: bool,
}

/// Milliseconds of ticks until the soonest running form clip of `open` ends, for
/// [`crate::Query::TimerDue`].
pub(super) fn form_clip_due(open: &crate::open::Open) -> Option<u32> {
    open.form_clocks
        .values()
        .filter(|clock| clock.running)
        .filter_map(|clock| clock.left)
        .map(|left| {
            // Rounded up, so that the tick a host sends when this is due ends the clip.
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "held to 0..=u32::MAX before the cast"
            )]
            let millis = left.ceil().clamp(0.0, f64::from(u32::MAX)) as u32;
            millis
        })
        .min()
}

impl Viewer {
    /// ISO 32000-2 Table 285's form `XObject` clip, played by this processor: the page renderer
    /// draws it in the rectangle of the annotation the rendition action names, under Table 291's
    /// `/F`, until §13.2.5's active duration — `/D` repeated `/RC` times — has passed in ticks
    /// (ADR 4179).
    ///
    /// Table 218's `/OP` 4 resumes a form clip already associated with the annotation and does
    /// nothing else where one is; `/OP` 0 replaces it. A clip Table 294 plays in a hidden window
    /// draws nothing, and is said.
    fn play_form_clip(
        &mut self,
        id: DocumentId,
        clip: &pdf_model::media::Clip,
        rendition: Option<crate::Associated>,
        events: &mut Vec<Event>,
    ) {
        let viewport = self.viewport;
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        let report = |note: &str, events: &mut Vec<Event>| {
            events.push(Event::Reported {
                document: id,
                page: None,
                notes: vec![note.to_owned()],
            });
        };
        // `interact::rendered` makes every play request with the annotation `/AN` names.
        let Some(associated) = rendition else {
            return;
        };
        let annotation = associated.annotation;
        if associated.or_resume
            && let Some(clock) = open.form_clocks.get_mut(&annotation)
        {
            clock.running = true;
            return;
        }
        let Some(form) = pdf_model::media::FormInRect::of(clip) else {
            open.form_clocks.remove(&annotation);
            if open.view.set_form_in(annotation, None) {
                open.stale();
                events.push(super::layout::damage(viewport));
            }
            return report(
                "the form XObject clip plays in Table 294's hidden window, so nothing is drawn",
                events,
            );
        };
        let left = clip
            .playing
            .active_seconds()
            .map(|seconds| seconds * 1000.0);
        if left.is_some_and(|left| left <= 0.0) {
            return report(
                "the form XObject clip's active duration (Table 291's /D times /RC) is zero, so \
                 nothing is drawn",
                events,
            );
        }
        open.form_clocks.insert(
            annotation,
            FormClock {
                left,
                running: clip.playing.auto_play,
            },
        );
        open.view.set_form_in(annotation, Some(form));
        open.stale();
        events.push(super::layout::damage(viewport));
    }

    /// Table 218's `/OP` 1, 2 and 3 for a form `XObject` clip associated with `annotation`:
    /// answers whether one was, so that every other is the window's to perform (ADR 4179).
    fn operate_form_clip(
        &mut self,
        id: DocumentId,
        annotation: pdf_syntax::ObjectId,
        operation: crate::MediaOperation,
        events: &mut Vec<Event>,
    ) -> bool {
        let Some(open) = self.documents.get_mut(&id) else {
            return false;
        };
        let Some(clock) = open.form_clocks.get_mut(&annotation) else {
            return false;
        };
        match operation {
            crate::MediaOperation::Stop => self.end_form_clip(id, annotation, events),
            crate::MediaOperation::Pause => clock.running = false,
            crate::MediaOperation::Resume => clock.running = true,
        }
        true
    }

    /// Takes the form clip associated with `annotation` off the page, where one is.
    fn end_form_clip(
        &mut self,
        id: DocumentId,
        annotation: pdf_syntax::ObjectId,
        events: &mut Vec<Event>,
    ) {
        let viewport = self.viewport;
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        open.form_clocks.remove(&annotation);
        if open.view.set_form_in(annotation, None) {
            open.stale();
            events.push(super::layout::damage(viewport));
        }
    }

    /// Counts every running form clip's clock down by `millis` of ticks, and takes each whose
    /// active duration has passed off its page (ADR 4179).
    pub(super) fn elapse_form_clips(&mut self, millis: u32, events: &mut Vec<Event>) {
        let viewport = self.viewport;
        let mut changed = false;
        for open in self.documents.values_mut() {
            let mut ended = Vec::new();
            for (annotation, clock) in &mut open.form_clocks {
                if let (true, Some(left)) = (clock.running, clock.left.as_mut()) {
                    *left -= f64::from(millis);
                    if *left <= 0.0 {
                        ended.push(*annotation);
                    }
                }
            }
            for annotation in ended {
                open.form_clocks.remove(&annotation);
                if open.view.set_form_in(annotation, None) {
                    open.stale();
                    changed = true;
                }
            }
        }
        if changed {
            events.push(super::layout::damage(viewport));
        }
    }
}

/// The sentence for an embedded file whose stream decoded with damage: how many bytes came out, and
/// whether the rest of the file is missing or every byte is there under a reported error (ADR 7961).
fn damaged_attachment(name: &str, damage: pdf_syntax::Damage, kept: usize) -> String {
    if matches!(damage, pdf_syntax::Damage::Unframed) {
        format!(
            "the embedded file {name:?} decoded whole, {kept} byte(s), as deflate data without the \
             zlib header and checksum §7.4.4.1 asks it to carry"
        )
    } else if damage.stops_short() {
        format!(
            "the embedded file {name:?} is damaged: its stream decoded only {kept} byte(s) before \
             it was {damage:?}, so what is saved is the start of the file and not the whole of it"
        )
    } else {
        format!(
            "the embedded file {name:?} decoded whole, {kept} byte(s), and its filter reported \
             {damage:?} over them, so what is saved may not be what the producer embedded"
        )
    }
}

/// What [`Event::Media`] hands over for one clip, its embedded data decoded here for
/// [`hand_over`]'s reason: a host that had to undo §7.4's filters would be a second reader of the
/// document. A sound holding its own samples also answers them as they stand, for a window that
/// plays the sound itself (ADR 3301).
fn media_of(
    id: DocumentId,
    document: &pdf_syntax::Document,
    clip: &pdf_model::media::Clip,
    rendition: Option<crate::Associated>,
    events: &mut Vec<Event>,
) -> Option<(crate::Media, Option<Box<crate::SoundData>>)> {
    use pdf_model::media::Data;
    let media = match &clip.data {
        Data::Embedded(file) => {
            let name = file.file_name.clone().unwrap_or_else(|| file.name.clone());
            // Trap 5, as `hand_over` has it: a stream that will not decode is said, never handed
            // over empty.
            let Some(bytes) = document.decoded_stream_data(&file.stream) else {
                events.push(Event::Reported {
                    document: id,
                    page: None,
                    notes: vec![format!(
                        "the media clip {name:?} states a filter or an encryption this program \
                         cannot undo, so nothing was handed over"
                    )],
                });
                return None;
            };
            if clip.played_here {
                // Judged for this program's own player (ADR 3350): the file goes to the window's
                // player with Table 291's parameters, and the clip beside it names what it is.
                // `played_here` admits a WAVE file and an MP4 file of sound alone, and the clip's
                // `/CT` says which (ADR 3384).
                let wave = clip
                    .content_type
                    .as_deref()
                    .is_some_and(pdf_model::media::container::is_wave);
                let video = clip
                    .content_type
                    .as_deref()
                    .is_some_and(pdf_model::media::container::is_mp4_video);
                let recording = if wave {
                    crate::Recording::Wave(bytes.to_vec())
                } else if video {
                    // Judged here only for a host that shows video (ADR 3538).
                    crate::Recording::Mp4Video(bytes.to_vec())
                } else {
                    crate::Recording::Mp4(bytes.to_vec())
                };
                // Table 294's `/W` 3 plays it in the rectangle of the annotation the rendition
                // action names (ADR 3407).
                let screen = rendition
                    .map(|associated| associated.annotation)
                    .zip(clip.background)
                    .map(|(annotation, background)| crate::Screen {
                        annotation,
                        background,
                    });
                let sound = crate::SoundData {
                    recording,
                    playing: clip.playing,
                    screen,
                    rendition,
                    // Table 294's `/W` 0 or 1, for a host whose windows open (ADR 3585).
                    window: clip.window.clone(),
                };
                let media = crate::Media::Embedded {
                    name,
                    bytes: bytes.to_vec(),
                };
                return Some((media, Some(Box::new(sound))));
            }
            crate::Media::Embedded {
                name,
                bytes: bytes.to_vec(),
            }
        }
        Data::Samples(samples) => {
            let (wave, data) = wrapped(id, document, samples, events)?;
            let sound = crate::SoundData {
                recording: crate::Recording::Samples {
                    format: samples.format,
                    data,
                },
                playing: clip.playing,
                screen: None,
                rendition,
                window: None,
            };
            let media = crate::Media::Embedded {
                name: samples.name.clone(),
                bytes: wave,
            };
            return Some((media, Some(Box::new(sound))));
        }
        Data::Url(url) => crate::Media::Url(url.clone()),
        Data::File(name) => crate::Media::File(name.clone()),
        // `Viewer::media` plays a form XObject clip itself before anything is handed over.
        Data::Form(_) => return None,
    };
    Some((media, None))
}

/// §13.3's samples, decoded and written as the RIFF WAVE file a player is handed (ADR 2398), with
/// the stream's data after its filters, which a window playing the sound itself decodes (ADR 3301).
///
/// Here rather than in the judgement for [`media_of`]'s reason: the stream is decoded only once
/// the reader's level has let the file through. Every sentence the writer owes is reported, and a
/// stream that will not decode or will not wrap hands nothing over and says why (trap 5).
fn wrapped(
    id: DocumentId,
    document: &pdf_syntax::Document,
    samples: &pdf_model::media::Samples,
    events: &mut Vec<Event>,
) -> Option<(Vec<u8>, Vec<u8>)> {
    let report = |notes: Vec<String>, events: &mut Vec<Event>| {
        events.push(Event::Reported {
            document: id,
            page: None,
            notes,
        });
    };
    let Some(decoded) = document.decoded_stream_data(&samples.stream) else {
        report(
            vec![
                "the sound object's samples state a filter or an encryption this program cannot \
                 undo, so nothing was handed over"
                    .to_owned(),
            ],
            events,
        );
        return None;
    };
    match pdf_model::media::wave(&samples.format, &decoded, document.limits().max_stream_len) {
        Ok(wave) => {
            if !wave.notes.is_empty() {
                report(wave.notes, events);
            }
            Some((wave.bytes, decoded.to_vec()))
        }
        Err(why) => {
            report(vec![format!("{why}, so nothing was handed over")], events);
            None
        }
    }
}

/// Hands one embedded file's decoded bytes to the host, saying what §7.11.4 lets a file get wrong.
///
/// Two routes and one set of sentences: [`Command::Extract`], which names a file the attachments
/// list holds, and a click on an annotation carrying files — §12.5.6.15's file attachment, an
/// `/AF`, §13.7.2.3.2's rich media assets (ADR 2399). Every route owes the same three statements,
/// which is why this is one function rather than several that drifted.
///
/// [`Handed::Withheld`] where the stream refused because the document opened without the key its
/// crypt filter wants (§7.6.6's `EFOpen`): nothing is said, because the caller asks for the
/// credential instead, or says [`undecodable`] where it cannot hold the file for the answer.
#[must_use]
pub(super) fn hand_over(
    id: DocumentId,
    asked: Extraction,
    document: &pdf_syntax::Document,
    file: &pdf_model::attachment::Attachment,
    fragment: Option<String>,
    events: &mut Vec<Event>,
) -> Handed {
    let name = file.file_name.clone().unwrap_or_else(|| file.name.clone());
    // Trap 5 on the one path where a *stream* can refuse: §7.6.6 makes a crypt filter's absent
    // key the stream's answer rather than the file's, and two of the corpus's twenty-three
    // attachments are exactly that. A silent empty file would be worse than none.
    let decoded = match document.decoded_stream_data_reported(&file.stream) {
        Ok(decoded) => decoded,
        Err(refusal) => {
            if refusal == pdf_syntax::StreamRefusal::DecryptionFailed
                && let Some(credential) = document.key_withheld()
            {
                return Handed::Withheld(credential);
            }
            events.push(undecodable(id, file));
            return Handed::Done;
        }
    };
    // A decode that stopped short, or whose filter reported an error over what it gave, is said
    // beside the bytes rather than handed over as the whole file (§7.11.4's file is the stream's
    // decoded data, ADR 7961). Handed over still, as `quorra-transform attachments` hands it: the
    // bytes before the damage are the producer's, and a person told so can judge what part of a
    // file is of use where a refusal would leave them nothing to judge.
    if let Some(damage) = decoded.damage {
        events.push(Event::Reported {
            document: id,
            page: None,
            notes: vec![damaged_attachment(&name, damage, decoded.data.len())],
        });
    }
    let bytes = decoded.data;
    // Table 45's `/CheckSum` is the one entry of §7.11.4 that can only be answered by somebody
    // holding the decoded bytes, and this is the only place in the program that does. Said and
    // not acted on: the clause calls it "strictly a checksum, and … not used for security
    // purposes", so a mismatch is the producer's mistake and withholding the file would tell a
    // person less than handing it over with a sentence.
    if file.checksum_matches(&bytes) == Some(false) {
        events.push(Event::Reported {
            document: id,
            page: None,
            notes: vec![format!(
                "the embedded file {name:?} does not match the MD5 checksum the document states \
                 for it (§7.11.4, Table 45)"
            )],
        });
    }
    events.push(Event::Extracted {
        document: id,
        asked,
        // Table 43's own name for the file where it states one, because that is what a person
        // would call it; the tree's key otherwise, which is all there is.
        name,
        bytes: bytes.to_vec(),
        // §O.2.1's remaining parameters, for the one caller that has a URI behind it.
        fragment,
    });
    Handed::Done
}

/// What [`hand_over`] did with one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Handed {
    /// The bytes went to the host, or why not was said.
    Done,
    /// Nothing was handed over or said: the stream is under a crypt filter whose key the
    /// document opened without, and this is the credential that authorizes it.
    Withheld(pdf_syntax::Credential),
}

/// The sentence for an embedded file whose stream this program cannot decode.
pub(super) fn undecodable(id: DocumentId, file: &pdf_model::attachment::Attachment) -> Event {
    let name = file.file_name.as_ref().unwrap_or(&file.name);
    Event::Reported {
        document: id,
        page: None,
        notes: vec![format!(
            "the embedded file {name:?} states a filter or an encryption this program cannot undo"
        )],
    }
}
