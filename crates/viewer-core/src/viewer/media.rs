//! A rendition's clip, a movie's file and a sound's file, asked of the reader's level and handed to
//! the host.

use super::allowance::{Allowance, KeptBack, Untaken};
use super::editing::ask;
use super::{DocumentId, Viewer};
#[cfg(doc)]
use crate::Command;
use crate::event::{Event, Extraction};

impl Viewer {
    /// A chain's media requests in its order: each clip through [`Self::media`], and each of
    /// §12.6.4.14's stop, pause and resume to the window that holds the association (ADR 3433).
    ///
    /// The clips' files share one [`Allowance`], and those past it are said once with their count:
    /// a chain may name one clip in thousands of actions (ADR 9604).
    pub(super) fn media_requests(
        &mut self,
        id: DocumentId,
        requests: Vec<crate::interact::MediaRequest>,
        events: &mut Vec<Event>,
    ) {
        let mut kept = KeptBack::default();
        for request in requests {
            match request {
                crate::interact::MediaRequest::Play(clip, rendition) => {
                    let name = clip_name(&clip);
                    let past = self.media(id, *clip, rendition, events);
                    kept.count(past, || name);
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
        if let Some(open) = self.documents.get(&id) {
            kept.said(id, "media clips", &open.allowance, events);
        }
    }

    /// §13.2.4.2's clip, asked of the reader's level for Table 286's `/TF` and handed over if it is
    /// let through — the four verdicts as [`Self::edit`] has them.
    ///
    /// **Only an embedded clip asks**: `/TF` governs "a temporary file in order to play a media
    /// clip", a player handed a URL or a named file is given no file this program wrote, and a
    /// movie's or a sound's file has no Table 286 standing over it at all (ADRs 1961, 2382).
    ///
    /// Answers whether the clip was kept back for want of what the document's [`Allowance`] has
    /// left, which the caller says.
    fn media(
        &mut self,
        id: DocumentId,
        clip: pdf_model::media::Clip,
        rendition: Option<crate::Associated>,
        events: &mut Vec<Event>,
    ) -> bool {
        use crate::notes::{Standing as Worded, restricted};
        use pdf_model::restriction::{Operation, Verdict};
        if matches!(clip.data, pdf_model::media::Data::Form(_)) {
            // Nothing is handed over and no file is written, so no level is asked (ADR 4179).
            self.play_form_clip(id, &clip, rendition, events);
            return false;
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
            return false;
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
            return false;
        }
        let from = (&*open.document, &mut open.allowance);
        let (media, sound) = match media_of(id, from, &clip, rendition, events) {
            Clip::Given(media, sound) => (media, sound),
            Clip::Said => return false,
            Clip::Past => return true,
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
        false
    }
}

/// What [`media_of`] made of one clip.
enum Clip {
    /// What [`Event::Media`] carries.
    Given(crate::Media, Option<Box<crate::SoundData>>),
    /// Nothing, and why was said.
    Said,
    /// Nothing, and nothing said: its file would pass what the command may still hand over.
    Past,
}

/// What a sentence calls a clip kept back: its file's name where it has one.
fn clip_name(clip: &pdf_model::media::Clip) -> String {
    use pdf_model::media::Data;
    match &clip.data {
        Data::Embedded(file) => file.file_name.clone().unwrap_or_else(|| file.name.clone()),
        Data::Samples(samples) => samples.name.clone(),
        _ => clip.describe(),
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
                "the clip is to play in a hidden window, so nothing is drawn (ISO 32000-2 Table \
                 294: a form XObject clip)",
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
            "the attached file {name:?} was read whole, {kept} byte(s), though it is not wrapped \
             as it should be (ISO 32000-2 §7.4.4.1 asks for the zlib header and checksum, and \
             this is bare deflate data)"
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
    (document, allowance): (&pdf_syntax::Document, &mut Allowance),
    clip: &pdf_model::media::Clip,
    rendition: Option<crate::Associated>,
    events: &mut Vec<Event>,
) -> Clip {
    use pdf_model::media::Data;
    let media = match &clip.data {
        Data::Embedded(file) => {
            let name = file.file_name.clone().unwrap_or_else(|| file.name.clone());
            // Trap 5, as `hand_over` has it: a stream that will not decode is said, never handed
            // over empty.
            let bytes = match allowance.take(document, &file.stream) {
                Ok(decoded) => decoded.data,
                Err(Untaken::Past) => return Clip::Past,
                Err(Untaken::Refused(refusal)) => {
                    events.push(Event::Reported {
                        document: id,
                        page: None,
                        notes: vec![format!(
                            "the media clip {name:?} {}, so nothing was handed over",
                            refused(&refusal)
                        )],
                    });
                    return Clip::Said;
                }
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
                return Clip::Given(media, Some(Box::new(sound)));
            }
            crate::Media::Embedded {
                name,
                bytes: bytes.to_vec(),
            }
        }
        Data::Samples(samples) => {
            let decoded = match allowance.take(document, &samples.stream) {
                Ok(decoded) => Some(decoded.data),
                Err(Untaken::Past) => return Clip::Past,
                Err(Untaken::Refused(_)) => None,
            };
            let most = document.limits().max_stream_len;
            let Some((wave, data)) = wrapped(id, samples, decoded, most, events) else {
                return Clip::Said;
            };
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
            return Clip::Given(media, Some(Box::new(sound)));
        }
        Data::Url(url) => crate::Media::Url(url.clone()),
        Data::File(name) => crate::Media::File(name.clone()),
        // `Viewer::media` plays a form XObject clip itself before anything is handed over.
        Data::Form(_) => return Clip::Said,
    };
    Clip::Given(media, None)
}

/// §13.3's samples as `decoded`, written as the RIFF WAVE file of at most `most` bytes a player is
/// handed (ADR 2398), with the stream's data after its filters, which a window playing the sound
/// itself decodes (ADR 3301).
///
/// Here rather than in the judgement for [`media_of`]'s reason: the stream is decoded only once
/// the reader's level has let the file through. Every sentence the writer owes is reported, and a
/// stream that did not decode or will not wrap hands nothing over and says why (trap 5).
fn wrapped(
    id: DocumentId,
    samples: &pdf_model::media::Samples,
    decoded: Option<std::sync::Arc<[u8]>>,
    most: usize,
    events: &mut Vec<Event>,
) -> Option<(Vec<u8>, Vec<u8>)> {
    let report = |notes: Vec<String>, events: &mut Vec<Event>| {
        events.push(Event::Reported {
            document: id,
            page: None,
            notes,
        });
    };
    let Some(decoded) = decoded else {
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
    match pdf_model::media::wave(&samples.format, &decoded, most) {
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
/// [`Handed::Past`] where the file would pass what the command may still hand over, which the
/// caller says once for all the files it hands on. [`Handed::Withheld`] where the stream refused because the document opened without the key its
/// crypt filter wants (§7.6.6's `EFOpen`): nothing is said, because the caller asks for the
/// credential instead, or says [`undecodable`] where it cannot hold the file for the answer.
#[must_use]
pub(super) fn hand_over(
    id: DocumentId,
    (asked, fragment): (Extraction, Option<String>),
    (document, allowance): (&pdf_syntax::Document, &mut Allowance),
    file: &pdf_model::attachment::Attachment,
    events: &mut Vec<Event>,
) -> Handed {
    let name = file.file_name.clone().unwrap_or_else(|| file.name.clone());
    // Trap 5 on the one path where a *stream* can refuse: §7.6.6 makes a crypt filter's absent
    // key the stream's answer rather than the file's, and two of the corpus's twenty-three
    // attachments are exactly that. A silent empty file would be worse than none.
    let decoded = match allowance.take(document, &file.stream) {
        Ok(decoded) => decoded,
        Err(Untaken::Past) => return Handed::Past,
        Err(Untaken::Refused(refusal)) => {
            if refusal == pdf_syntax::StreamRefusal::DecryptionFailed
                && let Some(credential) = document.key_withheld()
            {
                return Handed::Withheld(credential);
            }
            events.push(undecodable(id, file, &refusal));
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
    // Table 44's `/Size` is "the size of the uncompressed embedded file, in bytes", the integrity
    // statement producers write most often; said beside the bytes, for `/CheckSum`'s reason.
    if let Some(stated) = file.size
        && usize::try_from(stated).ok() != Some(bytes.len())
    {
        events.push(Event::Reported {
            document: id,
            page: None,
            notes: vec![format!(
                "the embedded file {name:?} decoded to {} byte(s), and the document states its \
                 size as {stated} (§7.11.4, Table 44's /Size)",
                bytes.len()
            )],
        });
    }
    events.push(Event::Extracted {
        document: id,
        asked,
        // Table 43's own name for the file where it states one, because that is what a person
        // would call it; the tree's key otherwise, which is all there is.
        name: name.clone(),
        bytes: bytes.to_vec(),
        // §O.2.1's remaining parameters, for the one caller that has a URI behind it.
        fragment,
    });
    if asked == Extraction::Fragment {
        name_related(id, document, (&name, file), events);
    } else {
        hand_over_related(id, asked, (document, allowance), (&name, file), events);
    }
    Handed::Done
}

/// Says that the file a URI's fragment named has related files, and hands none of them over.
///
/// Annex O's `ef` names one file, and a host may open what arrives as [`Extraction::Fragment`]:
/// §O.2.1 has the processor open the embedded file the name identifies, and no other. The files §7.11.4.2 relates to it were named by the document and by nobody
/// else, so a person takes them with the file, from the list of the document's files (ADR 10537).
fn name_related(
    id: DocumentId,
    document: &pdf_syntax::Document,
    (name, file): (&str, &pdf_model::attachment::Attachment),
    events: &mut Vec<Event>,
) {
    let related = file
        .related_files(document)
        .iter()
        .filter(|(related, _)| related != name)
        .count();
    if related > 0 {
        events.push(Event::Reported {
            document: id,
            page: None,
            notes: vec![format!(
                "the embedded file {name:?} has {related} file(s) related to it (§7.11.4.2), which \
                 the address does not name, so they were not handed over; extracting {name:?} from \
                 the document's files hands over them too"
            )],
        });
    }
}

/// Hands over §7.11.4.2's related files beside `named` — the file they belong to, by its name and
/// the length it was handed over at — each under its own name.
///
/// > In some circumstances, a PDF file can refer to a group of related files, such as the set of
/// > five files that make up a DCS 1.0 colour-separated image.
///
/// The set is one file to the clause, so the file named alone would be a fifth of the image; each
/// related file goes to the host as the named one did, and one that will not decode is said by
/// its name and its cause. The array is the whole set — the clause's EXAMPLE lists `Sunset.eps`,
/// the file the specification names, as its first pair — so a pair under the named file's own name
/// is the file already handed over, and is passed over.
///
/// **The set shares the command's one [`Allowance`]**, the named file included: the clause lets
/// thousands of pairs name one stream, so a bound on each stream bounds nothing the set does (ADR
/// 9600). The first file past the budget ends the set, and what was left out is said with its count.
fn hand_over_related(
    id: DocumentId,
    asked: Extraction,
    (document, allowance): (&pdf_syntax::Document, &mut Allowance),
    (name, file): (&str, &pdf_model::attachment::Attachment),
    events: &mut Vec<Event>,
) {
    let mut kept = KeptBack::default();
    let set = file.related_files(document);
    for (related, stream) in set.iter().filter(|(related, _)| related != name) {
        let taken = allowance.take(document, stream);
        kept.count(matches!(taken, Err(Untaken::Past)), || related.clone());
        let (note, bytes) = match taken {
            Ok(whole) => (
                whole
                    .damage
                    .map(|damage| damaged_attachment(related, damage, whole.data.len())),
                Some(whole.data),
            ),
            Err(Untaken::Past) => (None, None),
            Err(Untaken::Refused(refusal)) => (
                Some(format!(
                    "the file {related:?}, related to the embedded file {name:?} (§7.11.4.2), {}, \
                     so it was not handed over beside it",
                    refused(&refusal)
                )),
                None,
            ),
        };
        events.extend(note.map(|note| Event::Reported {
            document: id,
            page: None,
            notes: vec![note],
        }));
        events.extend(bytes.map(|bytes| Event::Extracted {
            document: id,
            asked,
            name: related.clone(),
            bytes: bytes.to_vec(),
            fragment: None,
        }));
    }
    let files = format!("files related to the embedded file {name:?} (§7.11.4.2)");
    kept.said(id, &files, allowance, events);
}

/// What [`hand_over`] did with one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Handed {
    /// The bytes went to the host, or why not was said.
    Done,
    /// Nothing was handed over or said: the stream is under a crypt filter whose key the
    /// document opened without, and this is the credential that authorizes it.
    Withheld(pdf_syntax::Credential),
    /// Nothing was handed over or said: the file would pass what the command may still hand over.
    Past,
}

/// The sentence for an embedded file whose stream this program did not decode, by its cause.
pub(super) fn undecodable(
    id: DocumentId,
    file: &pdf_model::attachment::Attachment,
    refusal: &pdf_syntax::StreamRefusal,
) -> Event {
    let name = file.file_name.as_ref().unwrap_or(&file.name);
    Event::Reported {
        document: id,
        page: None,
        notes: vec![format!("the embedded file {name:?} {}", refused(refusal))],
    }
}

/// What a stream's refusal says about the file, as the end of a sentence whose subject is the
/// file: each of [`pdf_syntax::StreamRefusal`]'s causes in its own words, because a budget this
/// program set and a filter it lacks are opposite statements about the same bytes (trap 5).
fn refused(refusal: &pdf_syntax::StreamRefusal) -> String {
    use pdf_syntax::{FilterRefusal, StreamRefusal};
    match refusal {
        StreamRefusal::DecryptionFailed => {
            "is encrypted and could not be decrypted (ISO 32000-2 §7.6)".to_owned()
        }
        StreamRefusal::External => {
            "keeps its bytes in an external file (§7.3.8.1), which this program does not open"
                .to_owned()
        }
        StreamRefusal::Chain(malformed) => format!(
            "says how it is packed in a way that cannot be read (ISO 32000-2 Table 5's /Filter or \
             /DecodeParms: {malformed:?}), so it was not unpacked"
        ),
        StreamRefusal::Filter {
            name,
            why: FilterRefusal::TooLarge { limit },
        } => format!(
            "decodes through /{name} past this program's stream budget of {limit} byte(s), so it \
             was declined rather than cut short"
        ),
        StreamRefusal::Filter {
            name,
            why: FilterRefusal::Unsupported,
        } => format!("states the filter /{name}, which this program does not decode"),
        StreamRefusal::Filter {
            name,
            why: FilterRefusal::Corrupt,
        } => format!("is not data /{name} can decode, and nothing of it survived"),
        StreamRefusal::Filter { name, why } => {
            format!("was refused by its filter /{name}: {why:?}")
        }
        StreamRefusal::Cut(cut) => format!(
            "was not decoded: this document's refused streams had already reached the bound {} \
             ({} of {})",
            cut.bound.name, cut.spent, cut.limit
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use flate2::Compression;
    use flate2::write::ZlibEncoder;
    use pdf_model::attachment::Attachment;
    use pdf_syntax::{Document, FilterRefusal, Limits, ObjectId, StreamRefusal};

    use crate::DocumentId;
    use crate::event::{Event, Extraction};
    use crate::viewer::allowance::Allowance;

    /// Review 2378's A08: a stream declined at this program's budget is said as that budget, and
    /// not as a filter or an encryption this program lacks — `FilterRefusal::TooLarge` is a stream
    /// that had more to give.
    #[test]
    fn a_stream_past_the_budget_is_said_as_the_budget() {
        let sentence = super::refused(&StreamRefusal::Filter {
            name: "FlateDecode".to_owned(),
            why: FilterRefusal::TooLarge { limit: 1024 },
        });
        assert!(
            sentence.contains("stream budget of 1024 byte(s)"),
            "{sentence}"
        );
        assert!(!sentence.contains("does not decode"), "{sentence}");
        assert!(
            super::refused(&StreamRefusal::DecryptionFailed).contains("could not be decrypted"),
            "the encryption is its own cause"
        );
    }

    /// A plain file whose `/RF` array is `pairs`, over `streams` as `FlateDecode` streams from
    /// object 5 on, opened under a stream budget of [`BUDGET`]; and the attachment that has it.
    fn with_related(pairs: &str, streams: &[&[u8]]) -> (Document, Attachment) {
        let mut out = b"%PDF-2.0\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AF [3 0 R] >>\nendobj\n\
            2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n\
            4 0 obj\n<< /Type /EmbeddedFile /Length 4 >>\nstream\nmain\nendstream\nendobj\n"
            .to_vec();
        write!(
            out,
            "3 0 obj\n<< /Type /Filespec /F (a.eps) /UF (a.eps) /EF << /F 4 0 R >> \
             /RF << /F [{pairs}] >> >>\nendobj\n"
        )
        .expect("a vector takes every byte");
        for (number, data) in (5..).zip(streams) {
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
            encoder.write_all(data).expect("a vector takes every byte");
            let packed = encoder.finish().expect("a vector takes every byte");
            write!(
                out,
                "{number} 0 obj\n<< /Type /EmbeddedFile /Filter /FlateDecode /Length {} >>\nstream\n",
                packed.len()
            )
            .expect("a vector takes every byte");
            out.extend_from_slice(&packed);
            out.extend_from_slice(b"\nendstream\nendobj\n");
        }
        out.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n");
        let limits = Limits {
            max_stream_len: BUDGET,
            ..Limits::DEFAULT
        };
        let document = Document::open_with_limits(out, limits).expect("the fixture opens");
        let specification = document.get(ObjectId::new(3, 0));
        let specification = specification.as_dict().expect("object 3 is a dictionary");
        let file = pdf_model::attachment::read(&document, specification, "a.eps".to_owned())
            .expect("object 3 names an embedded file");
        (document, file)
    }

    /// What one extraction of `file` sends: each file's name and length, and every sentence.
    fn extracted(document: &Document, file: &Attachment) -> (Vec<(String, usize)>, Vec<String>) {
        let mut events = Vec::new();
        let handed = super::hand_over(
            DocumentId(1),
            (Extraction::Asked, None),
            (document, &mut Allowance::of(document)),
            file,
            &mut events,
        );
        assert_eq!(handed, super::Handed::Done);
        let mut files = Vec::new();
        let mut said = Vec::new();
        for event in events {
            match event {
                Event::Extracted { name, bytes, .. } => files.push((name, bytes.len())),
                Event::Reported { notes, .. } => said.extend(notes),
                other => panic!("an extraction hands over and reports, and sent {other:?}"),
            }
        }
        (files, said)
    }

    /// The stream budget the documents below are opened under.
    const BUDGET: usize = 1 << 20;

    /// Review 3185's K09: sixty-four names of one stream ask for sixteen times the budget. The
    /// set is handed over up to the budget and what was left out is said once, with its count.
    #[test]
    fn a_related_set_is_handed_over_up_to_one_budget_and_the_cut_is_said() {
        let quarter = vec![0u8; BUDGET / 4];
        let pairs: Vec<String> = (0..64).map(|at| format!("(p{at}) 5 0 R")).collect();
        let (document, file) = with_related(&pairs.join(" "), &[&quarter]);
        let (files, said) = extracted(&document, &file);
        let total: usize = files.iter().map(|(_, length)| length).sum();
        assert!(total <= BUDGET, "{total} byte(s) crossed for one choice");
        // The named file's four bytes are part of the set, so three quarters fit and not four.
        assert_eq!(files.len(), 4, "{files:?}");
        assert_eq!(said.len(), 1, "{said:?}");
        for part in ["61 of the 64", "\"a.eps\"", "\"p3\"", "1048576 byte(s)"] {
            assert!(said[0].contains(part), "{part} in {said:?}");
        }
    }

    /// §7.11.4.2 pairs a name with a stream and says nothing against two names of one stream: a
    /// set within the budget is handed over whole, each file under its own name, and its shared
    /// stream is decoded once.
    #[test]
    fn a_shared_stream_is_handed_over_under_each_name_and_decoded_once() {
        let (document, file) = with_related("(a) 5 0 R (b) 6 0 R (c) 5 0 R", &[b"one", b"other"]);
        let (files, said) = extracted(&document, &file);
        let expected = [("a.eps", 4), ("a", 3), ("b", 5), ("c", 3)];
        assert_eq!(
            files,
            expected.map(|(name, length)| (name.to_owned(), length))
        );
        assert!(said.is_empty(), "{said:?}");
        let asked = document.decoded_streams();
        assert_eq!((asked.hits, asked.misses), (0, 3), "{asked:?}");
    }

    /// The first stream past the budget is the last one decoded: the names after it are counted
    /// in the sentence, and their streams are not touched.
    #[test]
    fn nothing_is_decoded_after_the_stream_that_passes_the_budget() {
        let most = vec![0u8; BUDGET - 8];
        let (document, file) = with_related(
            "(a) 5 0 R (b) 6 0 R (c) 7 0 R (d) 8 0 R",
            &[&most, b"past it", b"c", b"d"],
        );
        let (files, said) = extracted(&document, &file);
        assert_eq!(files.len(), 2, "{files:?}");
        assert!(
            said.iter().any(|note| note.contains("3 of the 4")),
            "{said:?}"
        );
        let before = document.decoded_streams().misses;
        let last = document.get(ObjectId::new(8, 0));
        let last = last.as_stream().expect("object 8 is a stream");
        assert!(document.decoded_stream_data(last).is_some());
        assert_eq!(document.decoded_streams().misses, before + 1);
    }
}
