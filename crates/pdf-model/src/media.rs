//! ISO 32000-2 §13.2.2's viability, judged for the players a host says it has.
//!
//! `CLAUDE.md`'s clause 13 entry admits what a still page owes a reader about a media object, the
//! media file handed to this machine's own player at the reader's level (`doc/questions/A254`, ADR
//! 1946), and audio and video decoded and presented by this program in a confined worker of its
//! own (`doc/questions/A946`, `doc/questions/A1006`, RFC 0015). This module computes §13.2.2's
//! viability and reports it in the clause's own terms, and is the data every player is handed. It
//! reads §13.2.3's rendition tree as dictionaries — nothing is decoded here; the decoding is
//! `pdf-media-worker`'s — and answers, for each media rendition the walk reaches, whether the
//! clause would call it viable and, if not, every reason it would not.
//!
//! # Whose viability
//!
//! §13.2.2 puts the obligation on the reader in so many words:
//!
//! > In making these decisions, the viewer shall determine the viability of the objects used.
//!
//! Viability is relative to a player and a system, so the question has to name both. **The system
//! is [`Processor`]**, which carries what a host has said about its reader and nothing read off
//! the machine. **The players are [`Players`]**, what the host says it has (ADR 3350). The
//! hand-off is the one every host has: whichever program this machine starts for the clip's
//! content type, passed the clip's bytes or its address and nothing else, so every entry whose
//! honouring needs the player to be *told* something — a volume, a start offset past the clip's
//! beginning, a base URL, a window — is one the hand-off cannot honour, and the clause says
//! exactly what that costs: in an `MH` dictionary, "otherwise, the containing object shall be
//! considered non-viable"; in a `BE` dictionary, "the containing object is still considered
//! viable" (ADR 1960). This program's own player — an embedded RIFF WAVE or MP4 clip of sound,
//! and with [`Players::AlsoVideoHere`] an MP4 clip of H.264 pictures, decoded in the confined
//! media worker and presented in the host's window — is told every play parameter, and is judged
//! for what it honours.
//!
//! # A form `XObject` clip
//!
//! ISO 32000-2 §13.2.4.2, Table 285:
//!
//! > If D references a form XObject, the associated player is implicitly the interactive PDF
//! > processor, and the form XObject shall be rendered as if it were any other data type.
//!
//! So for every host this program is that clip's player, judged for what it honours: the page
//! renderer draws the form in the screen annotation's rectangle ([`FormInRect`]), fitted by Table
//! 291's `/F`, for `/D`'s simple duration repeated `/RC` times ([`Playing::active_seconds`]). It
//! has no window of its own, no controller and no scrolling interface, and a form makes no sound,
//! so `/V` is honoured by the silence a form already is (ADR 4179).

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Arc;

use pdf_syntax::{Dictionary, Document, Object, ObjectId, Stream, Version};

use crate::attachment::Attachment;
use crate::file_spec::FileSpec;

pub mod container;
mod deprecated;
mod form_clip;
mod playing;
pub mod rich_media;
mod screen;
mod wave;

pub use deprecated::{movie, poster_movie, sound};
pub use form_clip::FormInRect;
pub(crate) use form_clip::placement as form_placement;
pub use playing::{Fit, Honoured, Playing, Section, SimpleDuration};
pub use screen::{
    Floating, MonitorSpecifier, Offscreen, Position, Relative, Resize, Screens, Window, WindowKind,
};
pub use wave::{Encoding, SampleFormat, Samples, Wave, wave};

/// The version of multimedia constructs this processor fully supports, which Table 279's `/P`
/// judges a rendition by (§13.2.3.1).
///
/// The last version before the first construct of clause 13 this program does not fully support:
/// §13.4's movies, introduced by PDF 1.2, are partial on the magnitude of Table 307's `/Rate`.
/// The constructs the clause adds later are not all supported either — §13.5's alternate
/// presentations (PDF 1.4) and §13.6's 3D artwork (PDF 1.6) stand on `CLAUDE.md`'s clause 13
/// exclusion — so completing the movie raises this only to 1.3 (ADR 9497).
const MULTIMEDIA_FULLY_SUPPORTED: Version = Version { major: 1, minor: 1 };

/// Most renditions one walk of §13.2.3.3's tree visits.
///
/// A selector's `/R` is a list the file controls, and §13.2.3.3 makes it a tree; a tree with more
/// leaves than this is a file built to make a reader work rather than a document offering a choice.
const MAX_RENDITIONS: usize = 256;

/// Deepest §13.2.3.3 selector nesting, and longest §13.2.4.3 section chain, followed.
///
/// The clause requires the chain of sections to "terminate in a media clip data object"; a chain
/// that does not is a cycle or a file built to exceed any reader, and this bounds both.
const MAX_DEPTH: usize = 32;

/// What this processor knows about itself and its reader when it judges viability.
///
/// Facts a host supplies, never read off the machine — the reason `viewer_host`'s
/// `--interface-language` is the only source of the language (ADR 1106). A fact that is `None` is
/// one nobody stated, and a criterion that needs it cannot be shown to be met.
#[derive(Debug, Clone, Copy, Default)]
pub struct Processor<'a> {
    /// §14.9.2.2's language tag of the application, where a host was told one.
    pub language: Option<&'a str>,
    /// The players the host has, which §13.2.2's viability is judged for (ADR 3350).
    pub players: Players,
    /// What the host's windows can do for Table 294's floating and full-screen windows, judged
    /// for a clip whose pictures its own player shows (ADR 3585).
    pub screens: Screens,
}

/// The players a host has for a media clip (ADR 3350).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Players {
    /// The hand-off alone: every clip goes to this machine's own player, told nothing but the
    /// file. What a host that says nothing has.
    #[default]
    HandOff,
    /// The hand-off, and this program's own player for an embedded RIFF WAVE clip or MP4 clip of
    /// sound alone — the confined media worker decoding it and the host's window sounding it, told
    /// every play parameter.
    AlsoHere,
    /// [`Self::AlsoHere`], and this program's own player for an embedded MP4 clip whose type is
    /// `video/` as well — its H.264 pictures decoded in the same worker and shown in the window,
    /// its sound through the same sink (RFC 0015 section 6; ADR 3538).
    AlsoVideoHere,
}

/// Table 286's `/TF`: when a temporary file may be written to play the clip.
///
/// A permission a document asserts over its reader, so it is not a verdict here:
/// [`crate::restriction::media`] turns it into the reasons the reader's level decides about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemporaryFile {
    /// `(TEMPNEVER)` — "Never allowed", and the default.
    Never,
    /// `(TEMPEXTRACT)` — "Allowed only if the document permissions allow content extraction".
    Extract,
    /// `(TEMPACCESS)` — content extraction, "including for accessibility purposes".
    Access,
    /// `(TEMPALWAYS)` — "Always allowed".
    Always,
}

impl TemporaryFile {
    /// The value as Table 286 spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Never => "TEMPNEVER",
            Self::Extract => "TEMPEXTRACT",
            Self::Access => "TEMPACCESS",
            Self::Always => "TEMPALWAYS",
        }
    }

    /// Table 286's reading of the string: "Default value: (TEMPNEVER). An unrecognised value shall
    /// be treated as (TEMPNEVER)."
    fn read(value: &[u8]) -> Self {
        match value {
            b"TEMPEXTRACT" => Self::Extract,
            b"TEMPACCESS" => Self::Access,
            b"TEMPALWAYS" => Self::Always,
            _ => Self::Never,
        }
    }
}

/// Where a clip's media data is, as Table 285's `/D` states it.
#[derive(Debug, Clone)]
pub enum Data {
    /// §7.11.4's embedded file stream, undecoded: the hand-off decodes it, the judgement does not.
    Embedded(Box<Attachment>),
    /// §7.11.5's URL specification.
    Url(String),
    /// A file outside the document, named by its specification — the name, not a path.
    File(String),
    /// A form `XObject`, whose player "is implicitly the interactive PDF processor": the page
    /// renderer draws it in the screen annotation's rectangle ([`FormInRect`], ADR 4179).
    Form(Arc<Stream>),
    /// §13.3's sound object holding its own samples, which the hand-off decodes and writes as a
    /// RIFF WAVE file ([`wave()`], ADR 2398).
    Samples(Box<Samples>),
}

/// A file the hand-off gives a player, with what it carries: §13.2.4.2's media clip data the clause
/// calls viable, §13.4's movie file, or §13.3's sound file ([`movie`], [`sound`]).
#[derive(Debug, Clone)]
pub struct Clip {
    /// Table 285's `/CT`, which "shall identify the type of data".
    pub content_type: Option<String>,
    /// Table 285's `/D`.
    pub data: Data,
    /// Table 286's `/TF`, and `None` for a movie's or a sound's file, over which no media
    /// permissions dictionary stands: Table 286 belongs to §13.2.4.2's clip alone (ADR 2382).
    pub temporary_file: Option<TemporaryFile>,
    /// Entries the hand-off cannot honour, each named — a clip's `BE` entries, which the clause
    /// keeps viable, and a movie's or a sound's playing parameters — and trap 5 keeps the loss said.
    pub unhonoured: Vec<String>,
    /// How a player that is told — this program, playing a sound object or a RIFF WAVE clip
    /// itself — plays it: Table 212's entries for a sound action's sound, Table 291's for a clip
    /// [`Self::played_here`], the defaults for every other clip (ADRs 3341, 3350). A player handed
    /// only the file is told none of it, which [`Self::unhonoured`] says.
    pub playing: Playing,
    /// Whether §13.2.2's viability was judged for this program's own player, because the host
    /// plays here ([`Players::AlsoHere`]) and the clip is an embedded RIFF WAVE file or MP4 file of
    /// sound alone ([`container::is_played_here`], ADR 3384): such a clip is played in the window
    /// and never handed on, since the hand-off was not the player its `MH` entries were judged
    /// against (ADR 3350).
    pub played_here: bool,
    /// Table 294's background, where this program's player plays the clip in its screen
    /// annotation's rectangle — `/W` 3, the table's default — and `None` for a hidden window and
    /// for every clip handed on (ADRs 3399, 3407).
    pub background: Option<Background>,
    /// Table 294's floating or full-screen window, where this program's player shows the clip's
    /// pictures in a window of its own — `/W` 0 or 1, for a host whose [`Screens`] open one — and
    /// `None` otherwise (ADR 3585).
    pub window: Option<Window>,
}

/// Table 294's `/B` and `/O` for a media object played in the rectangle of its screen annotation
/// (`/W` 3): "the background colour for the rectangle in which the media is being played", which
/// "shall be used if the media object does not entirely cover the rectangle". A sound covers none
/// of it, so a window paints this over the whole rectangle while the sound plays (ADR 3407).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Background {
    /// `/B`'s three `DeviceRGB` components, each in `0.0..=1.0`; [`Self::DEFAULT_COLOUR`] where
    /// the parameters state none.
    pub colour: [f32; 3],
    /// `/O`, "the constant opacity value that shall be used in painting the background colour",
    /// in `0.0..=1.0`; 1.0, the table's default, where none is stated.
    pub opacity: f32,
}

impl Background {
    /// `/B`'s value where the parameters state none: black. Table 294 makes the default
    /// "implementation-defined" and asks for "a reasonable value based on the value of W"; for the
    /// annotation's own rectangle on a page this program chooses black, the colour a player's
    /// surface shows where its media draws nothing, so that the rectangle is seen to be playing
    /// rather than read as part of the page (ADR 3407). A choice, not a reading.
    pub const DEFAULT_COLOUR: [f32; 3] = [0.0, 0.0, 0.0];
}

impl Default for Background {
    fn default() -> Self {
        Self {
            colour: Self::DEFAULT_COLOUR,
            opacity: 1.0,
        }
    }
}

/// One media rendition the walk reached, and the clause's answer about it.
#[derive(Debug, Clone)]
pub struct Considered {
    /// Table 277's `/N`, or the clip's Table 284 `/N` where the rendition names none.
    pub name: Option<String>,
    /// Table 285's or Table 288's `/Alt`, chosen for the reader's language by §14.9.2.4.
    ///
    /// Read whether or not the clip is viable: the table gives it "in case it cannot be played",
    /// and this program plays nothing.
    pub alternate: Option<String>,
    /// The clip, where the rendition is viable; every reason it is not, otherwise.
    pub verdict: Result<Clip, Vec<String>>,
    /// The media player info dictionaries §13.2.7.2.1 treats "as if it were not present in its
    /// original array", each with the reason, said because a removal can be what makes `/MU` empty.
    pub set_aside: Vec<String>,
}

/// §13.2.3's rendition tree, judged: the renditions considered, in the order §13.2.3.3 evaluates
/// them, ending at the first viable one.
#[derive(Debug, Clone, Default)]
pub struct Report {
    /// Every media rendition evaluated, the chosen one last where there is one.
    pub considered: Vec<Considered>,
    /// What stopped a selector or the rendition itself before any clip was reached.
    pub stopped: Vec<String>,
}

impl Report {
    /// The clip §13.2.3.3 says is played: "the first viable media rendition, if any".
    #[must_use]
    pub fn chosen(&self) -> Option<(&Considered, &Clip)> {
        self.considered
            .iter()
            // not a repair: the verdict is this reader's own Result about a clip, not a value the
            // file states.
            .find_map(|considered| Some((considered, considered.verdict.as_ref().ok()?)))
    }

    /// The report as sentences for a person, the alternate text first where the file gives one.
    #[must_use]
    pub fn notes(&self) -> Vec<String> {
        let mut out = Vec::new();
        for considered in &self.considered {
            let name = considered.name.as_deref().map_or_else(
                || "a rendition".to_owned(),
                |name| format!("rendition {name:?}"),
            );
            if let Some(alternate) = &considered.alternate {
                out.push(format!(
                    "{name} describes itself as {alternate:?} (§14.9.2.4)"
                ));
            }
            match &considered.verdict {
                Ok(clip) => {
                    out.push(format!("{name} is viable (§13.2.2): {}", clip.describe()));
                    out.extend(
                        clip.unhonoured
                            .iter()
                            .map(|entry| format!("{name} plays without {entry}")),
                    );
                }
                Err(reasons) => {
                    for reason in reasons {
                        out.push(format!("{name} is not viable (§13.2.2): {reason}"));
                    }
                }
            }
            out.extend(
                considered
                    .set_aside
                    .iter()
                    .map(|entry| format!("{name} reads {entry}")),
            );
        }
        out.extend(self.stopped.iter().cloned());
        if self.chosen().is_none() {
            out.push(
                "no rendition this action names is viable, so §13.2.2 says the media should not be \
                 played"
                    .to_owned(),
            );
        }
        out
    }
}

impl Clip {
    /// What the clip is, in a phrase.
    #[must_use]
    pub fn describe(&self) -> String {
        let kind = self
            .content_type
            .as_deref()
            .map_or_else(String::new, |kind| format!("{kind}, "));
        match &self.data {
            Data::Embedded(file) => {
                // not a repair: a display name chosen between two names the clip already carries,
                // not a value the file states.
                let name = file.file_name.as_deref().unwrap_or(&file.name);
                match file.size {
                    Some(size) => format!("{kind}{name:?} embedded, {size} bytes"),
                    None => format!("{kind}{name:?} embedded"),
                }
            }
            Data::Url(url) => format!("{kind}at {url}"),
            Data::File(name) => format!("{kind}the file {name:?} outside this document"),
            Data::Form(_) => {
                "a form XObject, drawn by this program's page renderer in its screen annotation's \
                 rectangle"
                    .to_owned()
            }
            Data::Samples(samples) => format!(
                "{kind}{}, written as {:?} for the player",
                samples.format.describe(),
                samples.name
            ),
        }
    }
}

/// Judges the rendition a rendition action's `/R` names, as §13.2.3.3's depth-first search does.
#[must_use]
pub fn judge(document: &Document, rendition: &Object, processor: Processor<'_>) -> Report {
    let mut walk = Walk {
        document,
        processor,
        seen: BTreeSet::new(),
        visited: 0,
        bounded: false,
        report: Report::default(),
        timelines: RefCell::new(Vec::new()),
        codings: RefCell::new(Vec::new()),
    };
    walk.rendition(rendition, 0);
    walk.report
}

/// What the container of the media clip data `data` states about its timeline, read the way the
/// judgement reads it for an offset (§13.2.4.3, ADR 2452).
///
/// This is the census's door onto the same code path: it decodes the embedded file under the
/// document's own limits and reads the header of the container the clip's Table 285 `/CT` names,
/// so a count of clips this returns `Ok` for is a count of clips whose offsets the judgement can
/// decide.
///
/// # Errors
///
/// The sentence the report would give: a data dictionary without a `/CT`, a type whose container is
/// not read, data named by URL or by a file outside the document, a file that decodes only in
/// part, and a container that is cut short or past one of the reader's bounds.
pub fn clip_timeline(
    document: &Document,
    data: &Dictionary,
) -> Result<container::Timeline, String> {
    let walk = Walk {
        document,
        processor: Processor::default(),
        seen: BTreeSet::new(),
        visited: 0,
        bounded: false,
        report: Report::default(),
        timelines: RefCell::new(Vec::new()),
        codings: RefCell::new(Vec::new()),
    };
    walk.timeline(Some(data))
}

/// The state of one walk: the bounds and what has been found.
struct Walk<'a> {
    document: &'a Document,
    processor: Processor<'a>,
    seen: BTreeSet<ObjectId>,
    visited: usize,
    /// Whether the bound below has been said, so that a tree past it is said once rather than once
    /// per rendition it still names.
    bounded: bool,
    report: Report,
    /// Each embedded clip's timeline once read, by its stream, so that a chain of sections reads
    /// its data once. The stream is held, not its address, so no entry can name another stream.
    timelines: RefCell<Vec<(Arc<Stream>, TimelineRead)>>,
    /// What [`undecoded`] said of each embedded clip, by its stream as above.
    codings: RefCell<Vec<(Arc<Stream>, Option<String>)>>,
}

/// How `file`, of the type `content_type`, is coded where this program's own player does not decode it
/// (ADR 11636); `None` where it does, or where the file does not tell.
///
/// The file is decoded whole for it, as [`Walk::timeline`] has it, and only where its type is one the
/// player takes.
fn undecoded(document: &Document, content_type: &str, file: &Attachment) -> Option<String> {
    // not a repair: a file that will not decode is told of where it is taken to be played.
    let decoded = document.decoded_stream_data_reported(&file.stream).ok()?;
    container::undecoded(content_type, &decoded.data)
}

/// What [`Clip::unhonoured`] says of a clip that this program's own player would have taken by its type.
fn without_our_player(coding: &str) -> String {
    format!("this program's own player, which does not decode {coding}")
}

/// What reading one clip's container gave: its timeline, or the sentence a person is told.
type TimelineRead = Result<container::Timeline, String>;

/// What §13.2.4.3's rules make of a section's next-level clip under the hand-off, which plays its
/// file from the beginning to the end: whether the clip begins where the file does, and whether it
/// ends where the file does.
#[derive(Debug, Clone, Copy)]
struct Span {
    starts: bool,
    ends: bool,
}

/// Which of a media clip section's `/B` and `/E` a section above it stated in its `MH`, so that
/// every deeper one is evaluated as must-honour (§13.2.4.3).
#[derive(Debug, Clone, Copy, Default)]
struct Forced {
    begin: bool,
    end: bool,
}

/// A §13.2.6.2 media offset, as Tables 296 to 300 read it.
enum Offset {
    /// Table 297's time, in seconds, over a Table 300 simple timespan.
    Time(f64),
    /// Table 298's frame.
    Frame(i64),
    /// Table 299's marker name.
    Marker(String),
    /// A Table 296 or Table 300 `/S` stated with a value this processor does not recognise, of
    /// which each table says "The rendition is non-viable if the interactive PDF processor does
    /// not recognise the value of this entry" — the rendition, in `MH` or `BE` (ADR 2447); the
    /// table it is.
    Unrecognised(&'static str),
    /// One no player is told: a negative timespan ("\[n\]egative timespans are prohibited in this
    /// context"), a negative frame ("out of range"), or a required entry missing.
    Unviable,
}

impl Walk<'_> {
    /// One rendition; `true` once a viable media rendition is found, which ends the search.
    fn rendition(&mut self, entry: &Object, depth: usize) -> bool {
        if depth > MAX_DEPTH || self.visited >= MAX_RENDITIONS {
            if !self.bounded {
                self.bounded = true;
                self.report.stopped.push(format!(
                    "the rendition tree is deeper than {MAX_DEPTH} or wider than {MAX_RENDITIONS} \
                     renditions, and the rest was not read"
                ));
            }
            return false;
        }
        self.visited = self.visited.saturating_add(1);
        if let Object::Reference(id) = entry
            && !self.seen.insert(*id)
        {
            return false;
        }
        let document = self.document;
        let resolved = document.resolve(entry);
        let Some(dict) = resolved.as_dict() else {
            self.report
                .stopped
                .push("Table 218's /R is not a rendition dictionary".to_owned());
            return false;
        };
        let name = text(document, dict, "N");
        let mut reasons = Vec::new();
        // Table 277's `/S`: "The rendition is non-viable if the interactive PDF processor does not
        // recognise the value of this entry."
        let kind = document.get_key(dict, "S");
        let kind = kind.as_name().map(|name| name.as_bytes().to_vec());
        // Table 278: the rendition's `MH` and `BE` hold one entry, `/C`, a media criteria
        // dictionary, which §13.2.3.1 has evaluated "regardless of whether they are in an MH or a
        // BE dictionary".
        self.criteria(dict, &mut reasons);
        match kind.as_deref() {
            Some(b"MR") => {
                let mut set_aside = Vec::new();
                let verdict = if reasons.is_empty() {
                    self.say_the_coding(dict, self.media_rendition(dict, &mut set_aside))
                } else {
                    Err(reasons)
                };
                let alternate = self.alternate_of(dict);
                let clip_name = || {
                    let clip = document.get_key(dict, "C");
                    clip.as_dict().and_then(|clip| text(document, clip, "N"))
                };
                let viable = verdict.is_ok();
                self.report.considered.push(Considered {
                    name: name.or_else(clip_name),
                    alternate,
                    verdict,
                    set_aside,
                });
                viable
            }
            Some(b"SR") => {
                // §13.2.3.3: "A selector rendition itself may be non-viable; in this case, none of
                // its associated media renditions shall be evaluated".
                if !reasons.is_empty() {
                    let name = name.map_or_else(
                        || "a selector rendition".to_owned(),
                        |name| format!("selector {name:?}"),
                    );
                    self.report.stopped.extend(
                        reasons
                            .into_iter()
                            .map(|reason| format!("{name} is not viable (§13.2.2): {reason}")),
                    );
                    return false;
                }
                let items = document.get_key(dict, "R");
                let items = items.as_array().map_or_default(<[Object]>::to_vec);
                items
                    .iter()
                    .any(|item| self.rendition(item, depth.saturating_add(1)))
            }
            _ => {
                self.report.stopped.push(
                    "a rendition whose Table 277 /S is neither MR nor SR is not viable (§13.2.2)"
                        .to_owned(),
                );
                false
            }
        }
    }

    /// §13.2.3.2: "A media rendition object shall be viable if and only if the objects referenced
    /// by its C , P , and SP entries are viable."
    fn media_rendition(
        &self,
        dict: &Dictionary,
        set_aside: &mut Vec<String>,
    ) -> Result<Clip, Vec<String>> {
        let document = self.document;
        let mut reasons = Vec::new();
        let parameters = document.get_key(dict, "P");
        let parameters = parameters.as_dict();
        let clip = document.get_key(dict, "C");
        // §13.2.2's viability is relative to the player: a clip this program plays itself is
        // judged against what that player honours, every other against the hand-off (ADR 3350).
        let here = clip.as_dict().is_some_and(|clip| self.played_here(clip));
        // Table 291's `/C` controller is drawn over a clip's pictures, and a window of the host's own
        // shows pictures, so both are judged by whether the clip has any. `/F` needs no judgement:
        // every window fits each of its six values, scrolling an overflowing `/F 3` picture (ADR
        // 3901).
        let pictures = here && clip.as_dict().is_some_and(|clip| self.has_pictures(clip));
        // A form `XObject` is drawn by the page renderer in the screen annotation's rectangle,
        // which has no window of its own, no controller and no scrolling interface (ADR 4179).
        let form = here && clip.as_dict().is_some_and(|clip| self.is_form(clip));
        // Table 290's `/PL` takes part in §13.2.7.2.2's algorithm beside the clip's own.
        let play_players = parameters.map(|parameters| document.get_key(parameters, "PL"));
        let mut honoured = None;
        if let Some(parameters) = parameters {
            if here {
                let mut read = Playing::of_play_parameters(document, parameters);
                if read.playing.controls {
                    if form {
                        uncontrolled(
                            &mut read,
                            "the page renderer draws a form XObject clip in its rectangle with no \
                             controller user interface (/C true)",
                        );
                    } else if !pictures {
                        uncontrolled(
                            &mut read,
                            "it shows its controller user interface over a clip's pictures, and \
                             this clip has none (/C true)",
                        );
                    }
                }
                if form && read.playing.fit == Fit::Scroll {
                    unscrolled(document, parameters, &mut read);
                }
                reasons.extend(read.must.iter().cloned());
                honoured = Some(read);
            } else {
                unhonourable(document, parameters, "Table 291", &mut reasons);
            }
            unrecognised_duration(document, parameters, &mut reasons);
        }
        let screen = document.get_key(dict, "SP");
        let mut screen_set_aside = Vec::new();
        // Table 294's `/W` defaults to 3, so a rendition that states no screen parameters plays in
        // its annotation's rectangle too.
        let mut background = Some(Background::default());
        let mut window = None;
        if let Some(screen) = screen.as_dict() {
            if here {
                // A window of the host's own is judged only for a clip with pictures, by a host
                // that opens one (ADR 3585).
                let windows = (pictures && !form && self.processor.screens.windows)
                    .then_some((self.processor.screens, self.processor.language));
                (background, window) = screen_here(
                    document,
                    screen,
                    windows,
                    form,
                    &mut reasons,
                    &mut screen_set_aside,
                );
            } else {
                unhonourable(document, screen, "Table 294", &mut reasons);
            }
        }
        let Some(clip) = clip.as_dict() else {
            // §13.2.3.2: "C may be omitted only in cases where a referenced player takes no
            // meaningful input", which names a player by its software identifier; the hand-off is
            // no such player.
            reasons.push(
                "it names no media clip (Table 282's /C), only a player that takes no input, and \
                 this program hands a clip to a player rather than being one"
                    .to_owned(),
            );
            return Err(reasons);
        };
        let forced = here.then_some(Forced::default());
        let clip = self.clip(
            clip,
            play_players.as_ref(),
            0,
            forced,
            &mut reasons,
            set_aside,
        );
        match clip {
            Some(mut clip) if reasons.is_empty() => {
                if here {
                    clip.played_here = true;
                    // This player writes no file, so Table 286's `/TF` — "a temporary file in
                    // order to play a media clip" — governs nothing it does.
                    clip.temporary_file = None;
                    if let Some(honoured) = honoured {
                        // The section is the clip's, read from its sections; the rest is the
                        // play parameters'.
                        let section = clip.playing.section;
                        clip.playing = honoured.playing;
                        clip.playing.section = section;
                        clip.unhonoured.extend(honoured.set_aside);
                    }
                    clip.unhonoured.extend(screen_set_aside);
                    clip.background = background;
                    clip.window = window;
                }
                Ok(clip)
            }
            _ => Err(reasons),
        }
    }

    /// Whether `clip`'s data is an embedded MP4 file of `video/` type, which this program's player
    /// shows pictures of (ADR 3538), or a form `XObject`, which the page renderer draws (ADR 4179).
    fn has_pictures(&self, clip: &Dictionary) -> bool {
        let document = self.document;
        self.is_form(clip)
            || self.terminal(clip, 0).is_some_and(|data| {
                content_type(document, &data).is_some_and(|kind| container::is_mp4_video(&kind))
            })
    }

    /// Whether `clip`'s media clip data, or the data a chain of sections ends in, is Table 285's
    /// form `XObject`, whose player "is implicitly the interactive PDF processor" whatever players
    /// a host has (ADR 4179).
    fn is_form(&self, clip: &Dictionary) -> bool {
        self.terminal(clip, 0)
            .is_some_and(|data| matches!(self.data(&data, &mut Vec::new()), Some(Data::Form(_))))
    }

    /// `verdict` on the rendition `dict`, with the coding that kept its clip from this program's own player
    /// where one did: a person whose clip goes elsewhere, or nowhere, reads why.
    fn say_the_coding(
        &self,
        dict: &Dictionary,
        mut verdict: Result<Clip, Vec<String>>,
    ) -> Result<Clip, Vec<String>> {
        let clip = self.document.get_key(dict, "C");
        let coding = clip
            .as_dict()
            .filter(|clip| self.is_of_our_types(clip))
            .and_then(|clip| self.coding(clip));
        if let Some(coding) = coding {
            match &mut verdict {
                Ok(clip) => clip.unhonoured.push(without_our_player(&coding)),
                Err(reasons) => reasons.push(format!(
                    "this program's own player does not decode {coding}"
                )),
            }
        }
        verdict
    }

    /// Whether this program's own player takes `clip`, by its type and by what is in it.
    fn played_here(&self, clip: &Dictionary) -> bool {
        self.is_form(clip) || self.is_of_our_types(clip) && self.coding(clip).is_none()
    }

    /// Whether `clip` is of a type this program's own player takes: the host plays here, and the clip is
    /// §13.2.4.2's media clip data, or a chain of §13.2.4.3's sections ending in it (ADR 3398),
    /// holding an embedded file whose Table 285 `/CT` names a RIFF WAVE file or an MP4 file of
    /// sound alone (ADR 3384), or, for a host that also shows video, an MP4 file of `video/` type
    /// (ADR 3538) — "If D references a file specification that has an embedded file
    /// stream … the media clip data dictionary's CT entry shall identify the type of data". The
    /// type is a container's, so what is in it is [`Self::coding`]'s to say (ADR 11636).
    ///
    /// A form `XObject` clip is this program's for every host, because Table 285 names this
    /// processor its player and nothing is decoded but the form (ADR 4179).
    fn is_of_our_types(&self, clip: &Dictionary) -> bool {
        let document = self.document;
        let plays = |kind: &str| match self.processor.players {
            Players::HandOff => false,
            Players::AlsoHere => container::is_played_here(kind),
            Players::AlsoVideoHere => {
                container::is_played_here(kind) || container::is_mp4_video(kind)
            }
        };
        self.processor.players != Players::HandOff
            && self.terminal(clip, 0).is_some_and(|data| {
                content_type(document, &data).is_some_and(|kind| plays(&kind))
                    && matches!(self.data(&data, &mut Vec::new()), Some(Data::Embedded(_)))
            })
    }

    /// How the file of `clip` is coded, where this program's own player does not decode it.
    fn coding(&self, clip: &Dictionary) -> Option<String> {
        let data = self.terminal(clip, 0)?;
        let kind = content_type(self.document, &data)?;
        let Some(Data::Embedded(file)) = self.data(&data, &mut Vec::new()) else {
            return None;
        };
        if let Some((_, told)) = self
            .codings
            .borrow()
            .iter()
            .find(|(held, _)| Arc::ptr_eq(held, &file.stream))
        {
            return told.clone();
        }
        let told = undecoded(self.document, &kind, &file);
        self.codings
            .borrow_mut()
            .push((Arc::clone(&file.stream), told.clone()));
        told
    }

    /// Table 284's two subtypes: §13.2.4.2's data and §13.2.4.3's section.
    ///
    /// `here` is `None` where the clip is judged for the hand-off, and where this program's own
    /// player takes it, which `/B` and `/E` a section above stated in its `MH`.
    fn clip(
        &self,
        dict: &Dictionary,
        play_players: Option<&Object>,
        depth: usize,
        here: Option<Forced>,
        reasons: &mut Vec<String>,
        set_aside: &mut Vec<String>,
    ) -> Option<Clip> {
        let document = self.document;
        if depth > MAX_DEPTH {
            reasons.push(format!(
                "its media clip sections do not end in media clip data within {MAX_DEPTH} levels \
                 (§13.2.4.3)"
            ));
            return None;
        }
        let kind = document.get_key(dict, "S");
        match kind.as_name().map(pdf_syntax::Name::as_bytes) {
            Some(b"MCD") => self.clip_data(dict, play_players, here.is_some(), reasons, set_aside),
            Some(b"MCS") if here.is_some() => {
                self.section_here(dict, play_players, depth, here, reasons, set_aside)
            }
            Some(b"MCS") => {
                // The next level is judged first because its content type decides whether this
                // section's offsets count at all; its reasons are said after this section's own.
                let next = document.get_key(dict, "D");
                let mut below = Vec::new();
                let clip = next.as_dict().and_then(|next| {
                    self.clip(
                        next,
                        play_players,
                        depth.saturating_add(1),
                        None,
                        &mut below,
                        set_aside,
                    )
                });
                // §13.2.4.3: "For media types where an offset makes no sense (such as JPEG
                // images), B and E shall be ignored, with no effect on viability."
                let ignored = clip
                    .as_ref()
                    .and_then(|clip| clip.content_type.as_deref())
                    .is_some_and(timeless);
                // Otherwise Table 289's `/B` and `/E` in an `MH` "shall be honoured at play-time in
                // order for the media clip section to be considered viable", and a player handed a
                // file is started at its beginning and stopped at its end. So a `/B` naming that
                // beginning is honoured by the hand-off, and only one: a time or frame `/B` is
                // "relative to the start of the next-level media clip", which is the file's
                // beginning only where every `/B` below it names its own clip's start too.
                let next_span = next
                    .as_dict()
                    .map(|next| self.span(next, depth.saturating_add(1)));
                let mut unhonoured = Vec::new();
                for (key, entry) in [("MH", true), ("BE", false)] {
                    let options = document.get_key(dict, key);
                    let Some(options) = options.as_dict() else {
                        continue;
                    };
                    for (name, _) in options.iter() {
                        let name = String::from_utf8_lossy(name.as_bytes()).into_owned();
                        let known = matches!(name.as_str(), "B" | "E");
                        if known && ignored {
                            continue;
                        }
                        if known
                            && let Offset::Unrecognised(table) =
                                read_offset(document, &document.get_key(options, &name))
                        {
                            // Tables 296 and 300 name the rendition, so a `BE` holding it is no
                            // refuge (ADR 2447).
                            reasons.push(unrecognised(key, &name, table));
                            continue;
                        }
                        let held = match (known, next_span, next.as_dict()) {
                            (true, Some(next_span), Some(next)) => self.bound(
                                &name,
                                &document.get_key(options, &name),
                                next,
                                next_span,
                                depth.saturating_add(1),
                            ),
                            _ => Err(String::new()),
                        };
                        let why = match held {
                            Ok(()) => continue,
                            Err(why) if why.is_empty() => String::new(),
                            Err(why) => format!(": {why}"),
                        };
                        match (entry, known) {
                            (true, true) => reasons.push(format!(
                                "its media clip section must start or end at Table 289's /{name}, \
                                 and a player handed the file plays all of it{why}"
                            )),
                            (true, false) => reasons.push(format!(
                                "its media clip section's MH holds /{name}, which Table 289 does \
                                 not define"
                            )),
                            (false, true) => unhonoured
                                .push(format!("the section's best-effort /{name} (Table 289)")),
                            (false, false) => {}
                        }
                    }
                }
                if next.as_dict().is_none() {
                    reasons.push(
                        "its media clip section names no next-level clip (Table 288's /D)"
                            .to_owned(),
                    );
                    return None;
                }
                // "If the next-level media object is non-viable, the media clip section shall be
                // also non-viable."
                reasons.extend(below);
                let mut clip = clip?;
                clip.unhonoured.extend(unhonoured);
                Some(clip)
            }
            _ => {
                // Table 284's `/S`: "The media clip is non-viable if the interactive PDF processor
                // does not recognise the value of this entry."
                reasons.push("its media clip's Table 284 /S is neither MCD nor MCS".to_owned());
                None
            }
        }
    }

    /// A media clip section this program's own player plays (§13.2.4.3, ADR 3398): its next-level
    /// clip read first, then its `/B` and `/E` placed on that clip's own section, so the chain's
    /// section is the one [`Playing::section`] carries to the player.
    ///
    /// The player plays a stretch of its file, so a time offset is honoured, and so is a marker,
    /// whose place the container states; §13.2.4.3: "If this offset is not within the range
    /// defined by the next-level media clip (if any), or if the marker is not present in the
    /// underlying media clip, the existence of the entry shall be ignored, and there is no effect
    /// on viability." A frame offset is not: a sound's container counts no frames
    /// ([`container::Timeline::frames`]). An entry that cannot be honoured makes the section
    /// non-viable where it is in an `MH`, or where a section above states the same entry in its
    /// `MH` — "all B or E entries, respectively, at deeper levels (closer to the media clip data),
    /// shall be evaluated as if they were in an MH dictionary" — and is set aside and said
    /// otherwise.
    fn section_here(
        &self,
        dict: &Dictionary,
        play_players: Option<&Object>,
        depth: usize,
        here: Option<Forced>,
        reasons: &mut Vec<String>,
        set_aside: &mut Vec<String>,
    ) -> Option<Clip> {
        let document = self.document;
        // not a repair: the recursion's own parameter, not a value the file states.
        let forced = here.unwrap_or_default();
        let must_honour = document.get_key(dict, "MH");
        let best_effort = document.get_key(dict, "BE");
        let names = |options: &Object, key: &str| {
            options
                .as_dict()
                .is_some_and(|options| options.get(key).is_some())
        };
        let below_forced = Forced {
            begin: forced.begin || names(&must_honour, "B"),
            end: forced.end || names(&must_honour, "E"),
        };
        let next = document.get_key(dict, "D");
        let Some(next) = next.as_dict() else {
            reasons.push(
                "its media clip section names no next-level clip (Table 288's /D)".to_owned(),
            );
            return None;
        };
        let mut below = Vec::new();
        let clip = self.clip(
            next,
            play_players,
            depth.saturating_add(1),
            Some(below_forced),
            &mut below,
            set_aside,
        );
        // "If the next-level media object is non-viable, the media clip section shall be also
        // non-viable."
        let mut clip = clip?;
        let terminal = self.terminal(next, depth.saturating_add(1));
        let outer = clip.playing.section;
        let mut section = outer;
        for key in ["B", "E"] {
            let forced_here = if key == "B" { forced.begin } else { forced.end };
            // The `MH` entry where both state one: it is the one that must be honoured.
            let entry = [(&must_honour, true), (&best_effort, false)]
                .into_iter()
                .find_map(|(options, must)| {
                    let options = options.as_dict()?;
                    options
                        .get(key)
                        .map(|_| (document.get_key(options, key), must))
                });
            let Some((offset, must)) = entry else {
                continue;
            };
            let must = must || forced_here;
            let placed = match read_offset(document, &offset) {
                Offset::Unrecognised(table) => {
                    // Tables 296 and 300 name the rendition, in `MH` or `BE` (ADR 2447).
                    let options = if must { "MH" } else { "BE" };
                    reasons.push(unrecognised(options, key, table));
                    continue;
                }
                Offset::Unviable => Err(
                    "it is not an offset Tables 296 to 300 recognise, which they make non-viable"
                        .to_owned(),
                ),
                Offset::Frame(_) => Err(
                    "neither a sound's container nor a form XObject counts frames for Table \
                     298's offset to name"
                        .to_owned(),
                ),
                // "When B or E are specified by time or frames, their value shall be considered
                // to be relative to the start of the next-level media clip."
                Offset::Time(seconds) => Ok(Some(outer.begin + seconds)),
                Offset::Marker(name) => self.timeline(terminal.as_ref()).map(|timeline| {
                    timeline
                        .markers
                        .iter()
                        .find(|marker| marker.name == name)
                        .map(|marker| marker.seconds)
                        .filter(|seconds| {
                            *seconds >= outer.begin && outer.end.is_none_or(|end| *seconds <= end)
                        })
                }),
            };
            match placed {
                Ok(None) => {}
                Ok(Some(seconds)) if key == "B" => section.begin = seconds,
                // "If E specifies an offset beyond the end of the next-level media clip, the end
                // value shall be used instead, and there is no effect on viability."
                Ok(Some(seconds)) => {
                    section.end = Some(outer.end.map_or(seconds, |end| seconds.min(end)));
                }
                Err(why) if must => reasons.push(format!(
                    "its media clip section must start or end at Table 289's /{key}, and this \
                     player cannot place it: {why}"
                )),
                Err(why) => clip.unhonoured.push(format!(
                    "the section's best-effort /{key} (Table 289): {why}"
                )),
            }
        }
        undefined_in_section(&must_honour, reasons);
        reasons.extend(below);
        clip.playing.section = section;
        Some(clip)
    }

    /// What the next-level clip `dict` spans of its file (§13.2.4.3): media clip data spans the
    /// whole of it, and a section begins where its file does when its own next-level clip does and
    /// each `/B` it states, in `MH` or `BE`, holds at the file's start ([`Self::bound`]), and ends
    /// where its file does on the same terms for each `/E`. Best-effort entries count here because
    /// they move the clip whatever this player does with them, and §13.2.4.3 binds them as must-honour
    /// where a section above states the same entry in its `MH`. A chain past [`MAX_DEPTH`] spans
    /// nothing this judges, and the clip above it is non-viable on its own account.
    fn span(&self, dict: &Dictionary, depth: usize) -> Span {
        let document = self.document;
        if depth > MAX_DEPTH {
            return Span {
                starts: false,
                ends: false,
            };
        }
        match document
            .get_key(dict, "S")
            .as_name()
            .map(pdf_syntax::Name::as_bytes)
        {
            Some(b"MCS") => {
                let next = document.get_key(dict, "D");
                let Some(next) = next.as_dict() else {
                    return Span {
                        starts: false,
                        ends: false,
                    };
                };
                let below = self.span(next, depth.saturating_add(1));
                let holds = |key: &str| {
                    ["MH", "BE"].into_iter().all(|options| {
                        document
                            .get_key(dict, options)
                            .as_dict()
                            .is_none_or(|options| {
                                options.get(key).is_none()
                                    || self
                                        .bound(
                                            key,
                                            &document.get_key(options, key),
                                            next,
                                            below,
                                            depth.saturating_add(1),
                                        )
                                        .is_ok()
                            })
                    })
                };
                Span {
                    starts: below.starts && holds("B"),
                    ends: below.ends && holds("E"),
                }
            }
            _ => Span {
                starts: true,
                ends: true,
            },
        }
    }

    /// Whether a section's `/B` or `/E` (`key`), with the value `offset`, holds for a player that
    /// plays the file from its beginning to its end, where `next` is the section's next-level clip
    /// and `below` what that clip spans; the error says why not, or is empty where the sentence
    /// that follows it in the report is the whole reason.
    ///
    /// §13.2.4.3's rules, in order:
    ///
    /// - "For media types where an offset makes no sense (such as JPEG images), B and E shall be
    ///   ignored, with no effect on viability" ([`timeless`]).
    /// - "When B or E are specified by time or frames, their value shall be considered to be
    ///   relative to the start of the next-level media clip", so a `/B` of zero seconds or frame 0
    ///   is the file's start where the next-level clip begins there. "However, if E specifies an
    ///   offset beyond the end of the next-level media clip, the end value shall be used instead,
    ///   and there is no effect on viability", so an `/E` at or past the next-level clip's length
    ///   is the file's end where that clip is the whole file — its length the container's
    ///   ([`container::timeline`]), in seconds or in frames as the offset is.
    /// - "When B or E are specified by markers, there shall be a corresponding absolute offset into
    ///   the underlying media clip data object. If this offset is not within the range defined by
    ///   the next-level media clip (if any), or if the marker is not present in the underlying
    ///   media clip, the existence of the entry shall be ignored, and there is no effect on
    ///   viability." A marker the container's table does not name holds; one it names holds where
    ///   it falls at the start (a `/B`) or at or past the end (an `/E`) of a next-level clip that
    ///   is the whole file, or past that file's end, outside its range.
    ///
    /// Anything else is a place inside the clip the player would have to be told, and §13.2.4.3's
    /// NOTE 2 says what that is: "The entry cannot be honoured if its value was not viable or if
    /// the player did not support its value". A container this program cannot read is said as the
    /// reason, because whether an end or a marker holds is then a fact nobody here knows (ADR 2452).
    fn bound(
        &self,
        key: &str,
        offset: &Object,
        next: &Dictionary,
        below: Span,
        depth: usize,
    ) -> Result<(), String> {
        let document = self.document;
        let terminal = self.terminal(next, depth);
        if terminal
            .as_ref()
            .and_then(|data| content_type(document, data))
            .is_some_and(|content_type| timeless(&content_type))
        {
            return Ok(());
        }
        let whole = below.starts && below.ends;
        let begin = key == "B";
        match read_offset(document, offset) {
            Offset::Unrecognised(table) => Err(format!(
                "its /{key} states a {table} /S this program does not recognise"
            )),
            Offset::Unviable => Err(format!(
                "its /{key} is not an offset Tables 296 to 300 recognise, which they make \
                 non-viable"
            )),
            Offset::Time(seconds) if begin => (seconds == 0.0 && below.starts)
                .then_some(())
                .ok_or_else(String::new),
            Offset::Frame(frame) if begin => (frame == 0 && below.starts)
                .then_some(())
                .ok_or_else(String::new),
            Offset::Time(seconds) => {
                if !whole {
                    return Err(String::new());
                }
                let timeline = self.timeline(terminal.as_ref())?;
                let length = timeline.seconds.ok_or_else(|| {
                    "its container does not state how long the clip runs".to_owned()
                })?;
                (seconds >= length)
                    .then_some(())
                    .ok_or_else(|| format!("the clip runs {length} s, past its /E"))
            }
            Offset::Frame(frame) => {
                if !whole {
                    return Err(String::new());
                }
                let timeline = self.timeline(terminal.as_ref())?;
                let frames = timeline.frames.ok_or_else(|| {
                    "its container states no frames for a frame offset to count".to_owned()
                })?;
                (u64::try_from(frame).is_ok_and(|frame| frame >= frames))
                    .then_some(())
                    .ok_or_else(|| format!("the clip holds {frames} frames, past its /E"))
            }
            Offset::Marker(name) => {
                let timeline = self.timeline(terminal.as_ref())?;
                let Some(marker) = timeline.markers.iter().find(|marker| marker.name == name)
                else {
                    return Ok(());
                };
                let length = timeline.seconds;
                let past_the_file = length.is_some_and(|length| marker.seconds > length);
                let at_the_bound = if begin {
                    marker.seconds == 0.0
                } else {
                    length.is_some_and(|length| marker.seconds >= length)
                };
                (whole && (past_the_file || at_the_bound))
                    .then_some(())
                    .ok_or_else(|| {
                        format!(
                            "its container places the marker {name:?} at {} s",
                            marker.seconds
                        )
                    })
            }
        }
    }

    /// The media clip data a chain of sections from `dict` ends in, within [`MAX_DEPTH`] levels.
    fn terminal(&self, dict: &Dictionary, depth: usize) -> Option<Dictionary> {
        let document = self.document;
        let mut current = dict.clone();
        for _ in depth..=MAX_DEPTH {
            match document
                .get_key(&current, "S")
                .as_name()
                .map(pdf_syntax::Name::as_bytes)
            {
                Some(b"MCD") => return Some(current),
                Some(b"MCS") => current = document.get_key(&current, "D").as_dict()?.clone(),
                _ => return None,
            }
        }
        None
    }

    /// The timeline of the media clip data `data`, read once per stream.
    ///
    /// Only data the document embeds is read: a URL or a file named outside the document is a
    /// resource this program does not fetch to judge viability (the renderer opens no path and no
    /// connection, `CLAUDE.md` principle 3), and the error says so. The stream is decoded under the
    /// document's own limits, and only once a container this program reads is named, so a clip of
    /// any other type costs nothing.
    fn timeline(&self, data: Option<&Dictionary>) -> Result<container::Timeline, String> {
        let document = self.document;
        let data = data.ok_or_else(|| {
            "its sections do not end in media clip data this program could read".to_owned()
        })?;
        let content_type = content_type(document, data)
            .ok_or_else(|| "its media clip data states no Table 285 /CT".to_owned())?;
        if !container::is_read(&content_type) {
            return Err(container::unread(&content_type));
        }
        let stream = match self.data(data, &mut Vec::new()) {
            Some(Data::Embedded(file)) => file.stream,
            Some(Data::Url(_)) => {
                return Err(
                    "its media data is a URL, which this program does not fetch to judge \
                            it"
                    .to_owned(),
                );
            }
            Some(Data::File(_)) => {
                return Err(
                    "its media data is a file outside the document, which this program does not \
                     open to judge it"
                        .to_owned(),
                );
            }
            _ => return Err("its media data is not a file this program could read".to_owned()),
        };
        if let Some((_, read)) = self
            .timelines
            .borrow()
            .iter()
            .find(|(held, _)| Arc::ptr_eq(held, &stream))
        {
            return read.clone();
        }
        // A decode that kept what it read before damage is not the file, and a container cut short
        // would state a shorter clip than the producer embedded (trap 5).
        let read = match document.decoded_stream_data_reported(&stream) {
            // Deflate data missing only RFC 1950's framing is all there (ADR 3290).
            Ok(decoded)
                if !decoded
                    .damage
                    .is_some_and(pdf_syntax::Damage::questions_the_bytes) =>
            {
                container::timeline(&content_type, &decoded.data)
            }
            Ok(_) => Err("its embedded file decoded only in part".to_owned()),
            Err(pdf_syntax::StreamRefusal::Filter { name, .. }) => Err(format!(
                "its embedded file's /{name} filter would not decode it"
            )),
            Err(_) => Err("its embedded file could not be decrypted or read".to_owned()),
        };
        self.timelines
            .borrow_mut()
            .push((Arc::clone(&stream), read.clone()));
        read
    }

    /// §13.2.4.2's media clip data, against Tables 285 to 287 and §13.2.7.2.2's player algorithm.
    fn clip_data(
        &self,
        dict: &Dictionary,
        play_players: Option<&Object>,
        here: bool,
        reasons: &mut Vec<String>,
        set_aside: &mut Vec<String>,
    ) -> Option<Clip> {
        let document = self.document;
        let content_type = content_type(document, dict);
        let data = self.data(dict, reasons);

        // Table 285's `/P`, with the clause's own rule: "If the dictionary contains unrecognised
        // entries or entries with unrecognised values, it is considered non-viable". Table 286's
        // `/TF` row states the one exception — "An unrecognised value shall be treated as
        // (TEMPNEVER)" — and the row is the more specific statement, so an unknown `/TF` is read as
        // `TEMPNEVER` rather than made non-viable (ADR 1960).
        let mut temporary_file = TemporaryFile::Never;
        let permissions = document.get_key(dict, "P");
        if let Some(permissions) = permissions.as_dict() {
            for (name, value) in permissions.iter() {
                match name.as_bytes() {
                    b"TF" => match document.resolve(value) {
                        Object::String(bytes) => temporary_file = TemporaryFile::read(&bytes),
                        _ => reasons.push(
                            "its media permissions state a /TF that is not a string (Table 286)"
                                .to_owned(),
                        ),
                    },
                    b"Type" => {}
                    other => reasons.push(format!(
                        "its media permissions hold /{}, which Table 286 does not define, and the \
                         clause says such a dictionary is non-viable",
                        String::from_utf8_lossy(other)
                    )),
                }
            }
        }

        // Table 287's `/BU` in an `MH`: "If BU is in the MH dictionary and the base URL is not
        // honoured the media clip data shall be non-viable", and a player handed only the file is
        // told no base URL. This program's own player honours it: §13.2.4.2's base URL is for
        // "resolving any relative URLs found within the media data", and the player resolves none
        // — it plays a WAVE file's samples, and an MP4 file only where every data reference says
        // the media is in the file itself — so nothing it does is relative to any base (ADR 3398).
        let mut unhonoured = Vec::new();
        for (key, must) in [("MH", true), ("BE", false)] {
            let options = document.get_key(dict, key);
            let Some(options) = options.as_dict() else {
                continue;
            };
            for (name, _) in options.iter() {
                let name = String::from_utf8_lossy(name.as_bytes()).into_owned();
                match (must, name == "BU") {
                    (_, true) if here => {}
                    (true, true) => reasons.push(
                        "it must be played against Table 287's base URL /BU, and a player handed \
                         the file is told none"
                            .to_owned(),
                    ),
                    (true, false) => reasons.push(format!(
                        "its media clip data's MH holds /{name}, which Table 287 does not define"
                    )),
                    (false, true) => unhonoured.push("the best-effort base URL /BU".to_owned()),
                    (false, false) => {}
                }
            }
        }

        // §13.2.4.2: "For media other than form XObjects, the media clip object shall provide
        // enough information to allow an interactive PDF processor to locate an appropriate
        // player", and §13.2.7.2.2 decides whether the hand-off may be that player.
        if !matches!(data, Some(Data::Form(_))) {
            let clip_players = document.get_key(dict, "PL");
            players(
                document,
                content_type.as_deref(),
                [Some(&clip_players), play_players],
                reasons,
                set_aside,
            );
        }
        Some(Clip {
            content_type,
            data: data?,
            temporary_file: Some(temporary_file),
            unhonoured,
            playing: Playing::default(),
            played_here: false,
            background: None,
            window: None,
        })
    }

    /// Table 285's `/D`, with the clause's condition on it.
    fn data(&self, dict: &Dictionary, reasons: &mut Vec<String>) -> Option<Data> {
        let document = self.document;
        let target = document.get_key(dict, "D");
        // "The media clip data object is non-viable if the object referenced by the D entry does
        // not contain a Type entry, the Type entry is unrecognised, or the referenced object is not
        // a dictionary or stream. This shall effectively exclude the use of simple file
        // specifications".
        let (target_dict, stream) = match &target {
            Object::Dictionary(dict) => (dict.clone(), None),
            Object::Stream(stream) => (stream.dict.clone(), Some(stream)),
            _ => {
                reasons.push(
                    "its Table 285 /D is not a dictionary or a stream, which §13.2.4.2 makes \
                     non-viable"
                        .to_owned(),
                );
                return None;
            }
        };
        let kind = document.get_key(&target_dict, "Type");
        match (kind.as_name().map(pdf_syntax::Name::as_bytes), stream) {
            (Some(b"Filespec"), None) => {
                let specification = FileSpec::from_dictionary(document, &target_dict);
                let name = specification
                    .display_name()
                    // not a repair: the label this reader gives a file specification that names no
                    // file, shown to a person only.
                    .unwrap_or_else(|| "media".to_owned());
                if let Some(file) = crate::attachment::read(document, &target_dict, name.clone()) {
                    return Some(Data::Embedded(Box::new(file)));
                }
                if let Some(url) = specification.url() {
                    return Some(Data::Url(url));
                }
                Some(Data::File(name))
            }
            (Some(b"XObject"), Some(stream))
                if document
                    .get_key(&target_dict, "Subtype")
                    .as_name()
                    .is_some_and(|name| name.as_bytes() == b"Form") =>
            {
                Some(Data::Form(Arc::clone(stream)))
            }
            (None, _) => {
                reasons.push(
                    "its Table 285 /D states no /Type, which §13.2.4.2 makes non-viable".to_owned(),
                );
                None
            }
            _ => {
                reasons.push(
                    "its Table 285 /D has a /Type that is neither a file specification nor a form \
                     XObject, which §13.2.4.2 makes non-viable"
                        .to_owned(),
                );
                None
            }
        }
    }

    /// Table 279's media criteria, from the rendition's `MH` and `BE` (§13.2.3.1).
    ///
    /// "The criteria specified by all of its entries shall be met regardless of whether they are in
    /// an MH or a BE dictionary. The only exception is that if an entry in a BE dictionary is
    /// unrecognised by the interactive PDF processor, it shall not affect the viability of the
    /// object." And where both state one entry, "MH taking precedence (corresponding BE entries
    /// shall be ignored)".
    fn criteria(&self, rendition: &Dictionary, reasons: &mut Vec<String>) {
        let document = self.document;
        let mut decided = BTreeSet::new();
        for (key, must) in [("MH", true), ("BE", false)] {
            let options = document.get_key(rendition, key);
            let Some(options) = options.as_dict() else {
                continue;
            };
            for (name, value) in options.iter() {
                if name.as_bytes() != b"C" {
                    if must {
                        reasons.push(format!(
                            "its rendition MH holds /{}, which Table 278 does not define",
                            String::from_utf8_lossy(name.as_bytes())
                        ));
                    }
                    continue;
                }
                let criteria = document.resolve(value);
                let Some(criteria) = criteria.as_dict() else {
                    // §13.2.2: an unrecognised value for a recognised key in MH makes the object
                    // non-viable; §13.2.3.1 excepts only an unrecognised entry in BE.
                    if must {
                        reasons.push(
                            "its rendition MH's /C is no media criteria dictionary, an \
                             unrecognised value §13.2.2 makes non-viable"
                                .to_owned(),
                        );
                    }
                    continue;
                };
                for (entry, value) in criteria.iter() {
                    let entry = String::from_utf8_lossy(entry.as_bytes()).into_owned();
                    if entry == "Type" || !decided.insert(entry.clone()) {
                        continue;
                    }
                    if let Some(reason) = self.criterion(&entry, &document.resolve(value), must) {
                        reasons.push(reason);
                    }
                }
            }
        }
    }

    /// One Table 279 entry: `None` where it is met, the reason where it is not.
    fn criterion(&self, entry: &str, value: &Object, must: bool) -> Option<String> {
        Some(match entry {
            "A" | "C" | "O" | "S" => {
                let preference = match entry {
                    "A" => "hear audio descriptions",
                    "C" => "see text captions",
                    "O" => "hear audio overdubs",
                    _ => "see subtitles",
                };
                format!(
                    "Table 279's /{entry} asks whether the reader prefers to {preference}, a \
                     preference this program does not hold"
                )
            }
            "R" => "Table 279's /R needs the system's bandwidth, which this program does not \
                    measure"
                .to_owned(),
            "D" | "Z" => format!(
                "Table 279's /{entry} needs a monitor's {}, which a host has not stated",
                if entry == "D" { "depth" } else { "size" }
            ),
            // Table 279's /V and /P are arrays, /L an array of text strings: a value of another
            // type is §13.2.2's "unrecognised value for a recognised key", non-viable in MH and
            // read past in BE, which §13.2.3.1 excepts.
            "V" | "P" | "L" if value.as_array().is_none() => {
                if !must {
                    self.media_criterion_unusable();
                    return None;
                }
                format!(
                    "its media criteria's MH holds a /{entry} that is no array, an unrecognised \
                     value §13.2.2 makes non-viable"
                )
            }
            // Table 279's /V and /P each bind only "[i]f this entry is present and non-empty".
            "V" | "P" if value.as_array().is_some_and(<[Object]>::is_empty) => return None,
            // "If this entry is present and non-empty, the interactive PDF processor shall be
            // identified by one or more of the objects in the array". §13.2.7.4.3's names are
            // registered second-class names, and this program has none.
            "V" => "Table 279's /V names the processors that may play it, and this program is \
                    identified by no software name"
                .to_owned(),
            "P" => return self.version_criterion(value, must),
            "L" => return self.language_criterion(value, must),
            _ if must => {
                format!("its media criteria's MH holds /{entry}, which Table 279 does not define")
            }
            _ => return None,
        })
    }

    /// Table 279's `/L`: "the language in which the interactive PDF processor is running shall
    /// exactly match a language identifier, or consist only of a primary code that matches the
    /// primary code of an identifier".
    ///
    /// An element that is no text string is §13.2.2's unrecognised value: in `MH` (`must`) it makes
    /// the rendition non-viable, in `BE` it is read past and logged (`MEDIA_CRITERION_UNUSABLE`).
    /// An empty array is the clause's own "present and non-empty" condition unmet, and decides
    /// nothing. The caller has already judged an `/L` that is no array.
    fn language_criterion(&self, value: &Object, must: bool) -> Option<String> {
        let items = value.as_array().unwrap_or_default();
        let mut tags = Vec::with_capacity(items.len());
        for item in items {
            match self.document.resolve(item) {
                Object::String(bytes) => tags.push(pdf_syntax::text_string(&bytes)),
                _ if must => {
                    return Some(
                        "its media criteria's MH holds an /L element that is no text string, an \
                         unrecognised value §13.2.2 makes non-viable"
                            .to_owned(),
                    );
                }
                _ => self.media_criterion_unusable(),
            }
        }
        if tags.is_empty() {
            return None;
        }
        let Some(running) = self.processor.language else {
            return Some(format!(
                "Table 279's /L asks for a processor running in {}, and no language was stated \
                 for this one",
                tags.join(" or ")
            ));
        };
        let matches = tags.iter().any(|tag| {
            tag.eq_ignore_ascii_case(running)
                || (!running.contains('-')
                    && tag
                        .split('-')
                        .next()
                        .is_some_and(|primary| primary.eq_ignore_ascii_case(running)))
        });
        (!matches).then(|| {
            format!(
                "Table 279's /L asks for a processor running in {}, and this one runs in {running}",
                tags.join(" or ")
            )
        })
    }

    /// Table 279's `/P`, a non-empty array: "the version of multimedia constructs fully supported
    /// by the interactive PDF processor shall be within the specified range", stated as "one or
    /// two name objects specifying a minimum and optionally a maximum PDF language version, in
    /// the same format as the Version entry in the document catalog dictionary".
    ///
    /// An element that is no such name, or a third one, is §13.2.2's unrecognised value: in `MH`
    /// (`must`) the rendition is non-viable, in `BE` it is read past and logged. The version met
    /// is [`MULTIMEDIA_FULLY_SUPPORTED`].
    fn version_criterion(&self, value: &Object, must: bool) -> Option<String> {
        // not a repair: the caller has judged a /P that is no array (§13.2.2).
        let items = value.as_array().unwrap_or_default();
        let versions: Option<Vec<Version>> = items
            .iter()
            .map(|item| {
                let name = self.document.resolve(item);
                let bytes = name.as_name()?.as_bytes();
                Version::parse(bytes).filter(|_| bytes.len() == 3)
            })
            .collect();
        let (minimum, maximum) = match versions.as_deref() {
            Some([minimum]) => (*minimum, None),
            Some([minimum, maximum]) => (*minimum, Some(*maximum)),
            _ if must => {
                return Some(
                    "its media criteria's MH holds a /P that is not one or two version names, an \
                     unrecognised value §13.2.2 makes non-viable"
                        .to_owned(),
                );
            }
            _ => {
                self.media_criterion_unusable();
                return None;
            }
        };
        let supported = MULTIMEDIA_FULLY_SUPPORTED;
        let within = minimum <= supported && maximum.is_none_or(|maximum| supported <= maximum);
        (!within).then(|| {
            let range = maximum.map_or_else(
                || format!("{minimum} or later"),
                |maximum| format!("{minimum} to {maximum}"),
            );
            format!(
                "Table 279's /P asks for multimedia constructs fully supported to a version of \
                 {range}, and this program's are to {supported}: §13.4's movies, which PDF 1.2 \
                 introduced, are partial on Table 307's /Rate"
            )
        })
    }

    /// Logs a media criterion read past. A criteria dictionary is often direct and the walk is
    /// handed no object to name, so the repair is placed at the file.
    #[cold]
    fn media_criterion_unusable(&self) {
        self.document.record_repair(
            &crate::repair::MEDIA_CRITERION_UNUSABLE,
            pdf_syntax::Site::WholeFile,
        );
    }

    /// The `/Alt` of the clip a media rendition names, through any sections to its data.
    fn alternate_of(&self, rendition: &Dictionary) -> Option<String> {
        let document = self.document;
        let mut clip = document.get_key(rendition, "C");
        for _ in 0..=MAX_DEPTH {
            let dict = clip.as_dict()?.clone();
            let alt = document.get_key(&dict, "Alt");
            if let Some(items) = alt.as_array()
                && let Some(text) = alternate(document, items, self.processor.language)
            {
                return Some(text);
            }
            clip = document.get_key(&dict, "D");
        }
        None
    }
}

/// Table 291's `/C` true where this program shows no controller: the controller user interface
/// this player shows is the bar a window draws over a clip's pictures (ADR 3610), and a sound has
/// none to draw it over, and the page renderer drawing a form `XObject` clip draws none (ADR 4179).
/// An `MH` `/C` makes the rendition non-viable and a `BE` one is set aside and said, as `why`.
fn uncontrolled(read: &mut Honoured, why: &str) {
    read.playing.controls = false;
    if read.controls_must {
        read.must.push(format!(
            "it must be played with Table 291's /C honoured, and this program's player cannot: \
             {why}"
        ));
    } else {
        read.set_aside
            .push(format!("Table 291's best-effort /C, because {why}"));
    }
}

/// Table 291's `/F` 3 for a form `XObject` clip, which the page renderer draws in the screen
/// annotation's rectangle: "A scrolling user interface shall be provided if the media rectangle is
/// wider or taller than the play rectangle", and a rectangle on a page has none (ADR 4179). In
/// `MH` the rendition is non-viable; in `BE` the entry is set aside, said, and the form drawn
/// unscaled and cut at the rectangle, which is `/F` 4.
fn unscrolled(document: &Document, parameters: &Dictionary, read: &mut Honoured) {
    let must = document
        .get_key(parameters, "MH")
        .as_dict()
        .is_some_and(|must| must.get("F").is_some());
    read.playing.fit = Fit::Hidden;
    let why = "the page renderer draws a form XObject clip in its screen annotation's rectangle, \
               which has no scrolling user interface (/F 3)";
    if must {
        read.must.push(format!(
            "it must be played with Table 291's /F honoured, and this program's player cannot: \
             {why}"
        ));
    } else {
        read.set_aside.push(format!(
            "Table 291's best-effort /F, because {why}; it is drawn unscaled and cut at the \
             rectangle"
        ));
    }
}

/// A dictionary of options the hand-off cannot pass to a player, judged by §13.2.2's rules.
///
/// Tables 291 and 294 define what may be asked — volume, controls, fit, duration, a window, a
/// monitor — and every one of them is something a player would have to be *told*. In `MH` each is
/// a reason the object is non-viable; in `BE` each is ignored, which §13.2.2 permits.
fn unhonourable(document: &Document, dict: &Dictionary, table: &str, reasons: &mut Vec<String>) {
    let options = document.get_key(dict, "MH");
    let Some(options) = options.as_dict() else {
        return;
    };
    for (name, _) in options.iter() {
        reasons.push(format!(
            "it must be played with {table}'s /{} honoured, and a player handed only the file is \
             told nothing about how to play it",
            String::from_utf8_lossy(name.as_bytes())
        ));
    }
}

/// Each entry of a media clip section's `MH` that Table 289 does not define, as a reason the section
/// is non-viable.
fn undefined_in_section(must_honour: &Object, reasons: &mut Vec<String>) {
    let Some(options) = must_honour.as_dict() else {
        return;
    };
    for (name, _) in options.iter() {
        if !matches!(name.as_bytes(), b"B" | b"E") {
            reasons.push(format!(
                "its media clip section's MH holds /{}, which Table 289 does not define",
                String::from_utf8_lossy(name.as_bytes())
            ));
        }
    }
}

/// Table 294's media screen parameters for a rendition this program's own player plays: a sound,
/// heard and never shown in a window of its own (ADRs 3399, 3407), and the background it paints.
///
/// An entry of `MH` the table does not define makes the rendition non-viable before anything else is
/// read, by §13.2.2: "If an entry that is unrecognised by the viewer is in the MH dictionary, the
/// object shall be considered non-viable."
///
/// The window type settles as `MH`'s `/W`, else `BE`'s, else the default 3; Table 294's own rule
/// for `/W` stands: "Unrecognised value in MH : object is non-viable; in BE : treat as default
/// value."
///
/// - **2, "\[a] hidden window"**: the player opens no window and paints nothing, and the table
///   sets the rest aside — `/B` "shall be ignored for hidden windows", `/O` "shall be ignored for
///   full-screen and hidden windows", `/M` is "\[i]gnored for other types" than floating or
///   full-screen, and `/F` is "\[r]equired if the value of W is 0; otherwise ignored". Those are
///   ignored silently because the clause says so; the answer is `None`.
/// - **3, "\[t]he rectangle occupied by the screen annotation"**: the media plays in the
///   rectangle, and `/B` "shall be used if the media object does not entirely cover the
///   rectangle" — which a sound never covers — painted at `/O`'s opacity. Both are read, `MH`'s
///   before `BE`'s; `/M` and `/F` are ignored as for 2. A `/B` that is not three numbers in
///   `0.0..=1.0`, or an `/O` that is not one, cannot be honoured: in `MH` the parameters are
///   non-viable, and in `BE` the entry is set aside, said, and its default painted. The answer is
///   the background a window paints while the sound plays.
/// - **0 and 1**, "\[a] floating window" and "\[a] full-screen window that obscures all other
///   windows": for a clip with pictures, where `windows` carries what the host's windows can do
///   and the reader's language, the window is read and each of its entries judged
///   ([`screen::window`], ADR 3585), and the answer is that window. Otherwise — a sound, which
///   shows nothing, or a host that opens no window — in `MH` the parameters are non-viable, and in
///   `BE` the entry is set aside and said. A floating window `BE` asks for whose Table 295 `/D`
///   is unusable cannot be made, so the clip plays in the rectangle, said. A form `XObject` clip,
///   `drawn` by the page renderer, has no window of its own: `MH`'s 0 or 1 is non-viable, and
///   `BE`'s is set aside for the rectangle, said (ADR 4179).
fn screen_here(
    document: &Document,
    screen: &Dictionary,
    windows: Option<(Screens, Option<&str>)>,
    drawn: bool,
    reasons: &mut Vec<String>,
    set_aside: &mut Vec<String>,
) -> (Option<Background>, Option<Window>) {
    const FLOATING: i64 = 0;
    const HIDDEN: i64 = 2;
    const RECTANGLE: i64 = 3;
    let window_type = |key: &str| -> Option<Option<i64>> {
        let options = document.get_key(screen, key);
        let options = options.as_dict()?;
        options.get("W")?;
        Some(
            document
                .integer_key(options, "W")
                .filter(|value| (0..=3).contains(value)),
        )
    };
    if let Some(reason) = undefined_in_the_screen(document, screen) {
        reasons.push(reason);
        return (None, None);
    }
    let must = window_type("MH");
    if must == Some(None) {
        reasons.push(
            "its media screen parameters' MH states a Table 294 /W this program does not \
             recognise"
                .to_owned(),
        );
        return (None, None);
    }
    // A `BE` value the table does not recognise is the default, 3.
    // not a repair: ISO 32000-2 §13.2.6 (Table 294) defaults an absent /W to 3, and BE treats an
    // unrecognised value as the default.
    let best = window_type("BE").map(|value| value.unwrap_or(RECTANGLE));
    let settled = must.flatten().or(best).unwrap_or(RECTANGLE);
    if settled == HIDDEN {
        return (None, None);
    }
    if settled == FLOATING
        && let Some(reason) = undefined_in_the_floating_window(document, screen)
    {
        reasons.push(reason);
        return (None, None);
    }
    if settled == RECTANGLE {
        return (Some(background(document, screen, reasons, set_aside)), None);
    }
    if let Some((screens, language)) = windows {
        let floating = settled == FLOATING;
        let before = reasons.len();
        let window = screen::window(
            document, screen, floating, screens, language, reasons, set_aside,
        );
        if window.is_some() || reasons.len() > before {
            return (None, window);
        }
        // Only a floating window with no usable `/D` reaches here, said by `screen::window`.
        if must.flatten().is_some() {
            reasons.push(
                "its media screen parameters' MH asks for a floating window (Table 294's /W 0), \
                 and Table 295's required /D states no size for it"
                    .to_owned(),
            );
            return (None, None);
        }
        return (Some(background(document, screen, reasons, set_aside)), None);
    }
    // A form `XObject` clip is drawn in the rectangle or nowhere (ADR 4179): a window type only
    // `BE` asks for is set aside for Table 294's default, `/W` 3.
    if drawn && must.flatten().is_none() {
        set_aside.push(format!(
            "the best-effort window type /W {settled} (Table 294): the page renderer draws a form \
             XObject clip only in its screen annotation's rectangle, the table's default /W 3"
        ));
        return (Some(background(document, screen, reasons, set_aside)), None);
    }
    let player = if drawn {
        "draws a form XObject clip in no window of its own"
    } else {
        "plays a sound in no window"
    };
    for (key, is_must) in [("MH", true), ("BE", false)] {
        let options = document.get_key(screen, key);
        let Some(options) = options.as_dict() else {
            continue;
        };
        for (name, _) in options.iter() {
            let name = String::from_utf8_lossy(name.as_bytes()).into_owned();
            if is_must {
                reasons.push(format!(
                    "it must be played with Table 294's /{name} honoured in a window of type \
                     {settled}, and this program's player {player}"
                ));
            } else {
                set_aside.push(format!(
                    "the best-effort screen parameter /{name} (Table 294): this program's player \
                     {player}, as Table 294's hidden window does"
                ));
            }
        }
    }
    (None, None)
}

/// The first entry of `options` whose key is none of `defined`, as a person reads it.
fn undefined_entry(options: &Dictionary, defined: &[&[u8]]) -> Option<String> {
    options
        .iter()
        .find(|(name, _)| !defined.contains(&name.as_bytes()))
        .map(|(name, _)| String::from_utf8_lossy(name.as_bytes()).into_owned())
}

/// Why the screen parameters' `MH` makes the rendition non-viable, where it holds an entry Table
/// 294 does not define.
fn undefined_in_the_screen(document: &Document, screen: &Dictionary) -> Option<String> {
    let defined: [&[u8]; 5] = [b"W", b"B", b"O", b"M", b"F"];
    let options = document.get_key(screen, "MH");
    let name = undefined_entry(options.as_dict()?, &defined)?;
    Some(non_viable_entry(
        "Table 294",
        "media screen parameters",
        &name,
    ))
}

/// The same for the floating window parameters `MH` states, whose entries §13.2.6 has "be treated
/// as if they were present in the MH or BE dictionaries that they are referenced from". Table 294
/// ignores its `/F` for every other type of window.
fn undefined_in_the_floating_window(document: &Document, screen: &Dictionary) -> Option<String> {
    let defined: [&[u8]; 9] = [b"Type", b"D", b"RT", b"P", b"O", b"T", b"UC", b"R", b"TT"];
    let options = document.get_key(screen, "MH");
    let floating = document.get_key(options.as_dict()?, "F");
    let name = undefined_entry(floating.as_dict()?, &defined)?;
    Some(non_viable_entry(
        "Table 295",
        "floating window parameters",
        &name,
    ))
}

/// Why an `MH` with the undefined entry `name` makes the rendition non-viable (§13.2.2).
fn non_viable_entry(table: &str, parameters: &str, name: &str) -> String {
    format!(
        "{table} does not define its {parameters}' /{name}, and §13.2.2 makes an MH holding an \
         unrecognised entry non-viable"
    )
}

/// Table 294's `/B` and `/O` for a sound played in its annotation's rectangle, `MH`'s entry before
/// `BE`'s ([`screen_here`]).
fn background(
    document: &Document,
    screen: &Dictionary,
    reasons: &mut Vec<String>,
    set_aside: &mut Vec<String>,
) -> Background {
    let unit = |value: f64| (0.0..=1.0).contains(&value);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a value already held to 0.0..=1.0 is narrowed to the paint's `f32`"
    )]
    let colour = |object: &Object| -> Option<[f32; 3]> {
        let array = document.resolve(object);
        let array = array.as_array()?;
        let values: Vec<f64> = array
            .iter()
            .map(|value| document.resolve(value).as_number())
            .collect::<Option<_>>()?;
        match values.as_slice() {
            [r, g, b] if [r, g, b].iter().all(|value| unit(**value)) => {
                Some([*r as f32, *g as f32, *b as f32])
            }
            _ => None,
        }
    };
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a value already held to 0.0..=1.0 is narrowed to the paint's `f32`"
    )]
    let opacity = |object: &Object| -> Option<f32> {
        document
            .resolve(object)
            .as_number()
            .filter(|value| unit(*value))
            .map(|value| value as f32)
    };
    let mut painted = Background::default();
    for (name, what) in [
        ("B", "three numbers from 0.0 to 1.0"),
        ("O", "a number from 0.0 to 1.0"),
    ] {
        for (key, is_must) in [("MH", true), ("BE", false)] {
            let options = document.get_key(screen, key);
            let Some(value) = options.as_dict().and_then(|options| options.get(name)) else {
                continue;
            };
            let read = if name == "B" {
                colour(value).map(|colour| painted.colour = colour)
            } else {
                opacity(value).map(|opacity| painted.opacity = opacity)
            };
            match (read, is_must) {
                (Some(()), _) => {}
                (None, true) => reasons.push(format!(
                    "its media screen parameters' MH states a Table 294 /{name} that is not \
                     {what}"
                )),
                (None, false) => set_aside.push(format!(
                    "the best-effort screen parameter /{name} (Table 294), which is not {what}; \
                     its default is painted"
                )),
            }
            // `MH`'s entry is the one that must be honoured, where both state one.
            break;
        }
    }
    painted
}

/// ISO 32000-2 §13.2.5's Table 292 media duration `/D` under the play parameters' `BE`, whose
/// explicit duration `/T` is a §13.2.6.3 Table 300 timespan.
///
/// Table 291's `BE` entries are honoured in a best-effort sense only, so a duration this program
/// cannot be told leaves the rendition chosen. One sentence is not about the entry but about the
/// rendition, and a `BE` does not set it aside (ADR 2447, ADR 2472): Table 300's, of a timespan's
/// `/S`,
///
/// > The rendition is non-viable if the interactive PDF processor does not recognise the value of
/// > this entry.
///
/// Table 292 reaches a timespan only when its own `/S` is `T`; otherwise `/T` is ignored. A duration
/// whose own `/S` is not recognised is a non-viable duration dictionary, and so is a timespan with
/// a negative or a missing `/V`; a `BE` sets those aside. An `MH` duration is read by
/// [`unhonourable`] already, as every `MH` entry is.
fn unrecognised_duration(document: &Document, parameters: &Dictionary, reasons: &mut Vec<String>) {
    let best_effort = document.get_key(parameters, "BE");
    let Some(best_effort) = best_effort.as_dict() else {
        return;
    };
    let duration = document.get_key(best_effort, "D");
    let Some(duration) = duration.as_dict() else {
        return;
    };
    let explicit = document
        .get_key(duration, "S")
        .as_name()
        .is_some_and(|subtype| subtype.as_bytes() == b"T");
    if explicit
        && matches!(
            read_timespan(document, &document.get_key(duration, "T")),
            Timespan::Unrecognised
        )
    {
        reasons.push(
            "its media play parameters' BE /D states a Table 300 /S this program does not \
             recognise, and \"The rendition is non-viable if the interactive PDF processor does \
             not recognise the value of this entry\""
                .to_owned(),
        );
    }
}

/// §13.2.7.2.2's algorithm, for the one player this program has: whichever program this machine
/// starts for the content type, which no software identifier names.
///
/// Of the four conditions under which "\[t]he player may not be used", (a) cannot hold — that
/// player is chosen by the type — and (b) cannot either, because a player is "found" in an array
/// only by §13.2.7.4's software identifier. So (c) and (d) decide it: a non-empty `/MU` in either
/// dictionary names the players "one of which shall be used", and with no `/MU` and no content type
/// the player must be found in an `/A`, which it cannot be.
///
/// An array's emptiness is read after its entries' own viability, as §13.2.7.2.1 orders:
///
/// > If a non-viable media player info dictionary is referenced by MU , NU , or A , it shall be
/// > treated as if it were not present in its original array
///
/// The same sentence goes on to place a dictionary holding the same software identifier "present
/// in NU", which decides nothing here, since condition (b) needs the player found by that
/// identifier and no software identifier names this one.
fn players(
    document: &Document,
    content_type: Option<&str>,
    dictionaries: [Option<&Object>; 2],
    reasons: &mut Vec<String>,
    set_aside: &mut Vec<String>,
) {
    let mut must_use = false;
    for players in dictionaries.iter().flatten() {
        let Some(players) = players.as_dict() else {
            continue;
        };
        for key in ["MU", "A", "NU"] {
            let items = document.get_key(players, key);
            let Some(items) = items.as_array() else {
                continue;
            };
            for (index, item) in items.iter().enumerate() {
                match player_info_set_aside(document, item) {
                    Some(reason) => set_aside.push(format!(
                        "a media players dictionary's /{key} entry {} as not present \
                         (§13.2.7.2.1): {reason}",
                        index.saturating_add(1)
                    )),
                    None => must_use |= key == "MU",
                }
            }
        }
    }
    if must_use {
        reasons.push(
            "a media players dictionary's /MU names the players that must play it (§13.2.7.2.2 \
             condition c), and the program this machine would start is identified by none of them"
                .to_owned(),
        );
    } else if content_type.is_none() {
        reasons.push(
            "it states no content type (Table 285's /CT) and names no player this program could \
             start (§13.2.7.2.2 condition d)"
                .to_owned(),
        );
    }
}

/// Why §13.2.7.2.1 treats a media players array's entry as not present, or `None` where it stays.
///
/// §13.2.7.3's own rules come first: Table 302's `/PID` is required, and of its `MH`, "Currently,
/// there are no defined entries for this dictionary", so by §13.2.2 — "If an entry that is
/// unrecognised by the viewer is in the MH dictionary, the object shall be considered non-viable"
/// — any entry there makes it non-viable. Then its software identifier, which §13.2.7.2.1 binds by
/// the same rule: "The same rule shall apply to a media player info dictionary that contains a
/// partially unrecognised software identifier dictionary." A required entry's absence is read as
/// non-viability, the reading this module gives Table 288's `/D` (ADR 2392).
fn player_info_set_aside(document: &Document, entry: &Object) -> Option<String> {
    let entry = document.resolve(entry);
    let Some(info) = entry.as_dict() else {
        return Some("it is not a media player info dictionary (Table 302)".to_owned());
    };
    let must = document.get_key(info, "MH");
    if let Some((name, _)) = must.as_dict().and_then(|must| must.iter().next()) {
        return Some(format!(
            "its MH holds /{}, and Table 302 defines no entry for that dictionary",
            String::from_utf8_lossy(name.as_bytes())
        ));
    }
    let identifier = document.get_key(info, "PID");
    let Some(identifier) = identifier.as_dict() else {
        return Some("it has no software identifier, which Table 302's /PID requires".to_owned());
    };
    software_identifier_set_aside(document, identifier)
}

/// Why a software identifier makes the media player info dictionary holding it non-viable, by
/// §13.2.7.4.1 and §13.2.7.4.4, or `None`.
///
/// §13.2.7.4.1: "If the dictionary contains keys that are unrecognised by the interactive PDF
/// processor, it shall be considered to be partially recognised", and §13.2.7.2.1 decides for this
/// context what the general clause leaves open. §13.2.7.4.4: "If a version array contains negative
/// numbers, it is non-viable, as is the enclosing software identifier." The comparison the arrays
/// feed is never reached here, because §13.2.7.4.2's first step needs a software name and the
/// hand-off has none (ADR 2376), so a negative number is the one thing in them that decides.
fn software_identifier_set_aside(document: &Document, identifier: &Dictionary) -> Option<String> {
    if let Some((name, _)) = identifier.iter().find(|(name, _)| {
        !matches!(
            name.as_bytes(),
            b"Type" | b"U" | b"L" | b"LI" | b"H" | b"HI" | b"OS"
        )
    }) {
        return Some(format!(
            "its software identifier holds /{}, which Table 303 does not define, so it is \
             partially recognised (§13.2.7.4.1)",
            String::from_utf8_lossy(name.as_bytes())
        ));
    }
    if identifier.get("U").is_none() {
        return Some("its software identifier has no /U, which Table 303 requires".to_owned());
    }
    for key in ["L", "H"] {
        let versions = document.get_key(identifier, key);
        let negative = versions.as_array().is_some_and(|versions| {
            versions.iter().any(|version| {
                document
                    .resolve(version)
                    .as_number()
                    .is_some_and(|version| version < 0.0)
            })
        });
        if negative {
            return Some(format!(
                "its software identifier's /{key} version array holds a negative number, which \
                 makes it non-viable (§13.2.7.4.4)"
            ));
        }
    }
    None
}

/// §13.2.4.3's "media types where an offset makes no sense (such as JPEG images)", by Table 285's
/// `/CT`: the registered still-image types whose format holds one picture and no timeline. A type
/// whose format can animate — `image/gif`, `image/webp`, `image/svg+xml` — is not one, and nor is
/// a type this list does not name, whose offsets keep their effect on viability (ADR 2392).
fn timeless(content_type: &str) -> bool {
    const STILL: [&str; 4] = ["image/jpeg", "image/png", "image/bmp", "image/jp2"];
    // RFC 2045 section 5.1: a type and subtype are matched case-insensitively, and parameters
    // follow `;`.
    let essence = content_type
        .split(';')
        .next()
        // not a repair: splitting a content type at its first semicolon, not a value the file
        // states.
        .unwrap_or(content_type)
        .trim();
    STILL
        .iter()
        .any(|still| essence.eq_ignore_ascii_case(still))
}

/// The reason a section's `/B` or `/E` stating an unrecognised Table 296 or Table 300 `/S` gives,
/// from the `options` dictionary (`MH` or `BE`) that holds it.
fn unrecognised(options: &str, key: &str, table: &str) -> String {
    format!(
        "its media clip section's {options} /{key} states a {table} /S this program does not \
         recognise, and \"The rendition is non-viable if the interactive PDF processor does not \
         recognise the value of this entry\""
    )
}

/// What Table 300 makes of a §13.2.6.3 timespan dictionary.
enum Timespan {
    /// A simple timespan, in seconds: `/S` is `S` and `/V` a number that is not negative.
    Seconds(f64),
    /// A `/S` stated with a value this processor does not recognise, of which Table 300 says "The
    /// rendition is non-viable if the interactive PDF processor does not recognise the value of
    /// this entry".
    Unrecognised,
    /// A timespan no player is told: no dictionary, no `/S`, a negative `/V` ("\[n\]egative values
    /// shall not be used") or none at all.
    Unviable,
}

/// §13.2.6.3's timespan dictionary `timespan`, read by Table 300. It is the one reading a media
/// offset's `/T` (Table 297) and a media duration's `/T` (Table 292) share, so that the two give the
/// same answer for the same dictionary (ADR 2472).
///
/// > The value shall be S (simple timespan).
///
/// And of `/V`, "Non-integral values shall be allowed."
fn read_timespan(document: &Document, timespan: &Object) -> Timespan {
    let Some(timespan) = timespan.as_dict() else {
        return Timespan::Unviable;
    };
    let simple = match document.get_key(timespan, "S") {
        Object::Null => false,
        kind if kind.as_name().is_some_and(|kind| kind.as_bytes() == b"S") => true,
        _ => return Timespan::Unrecognised,
    };
    match document.get_key(timespan, "V").as_number() {
        Some(seconds) if simple && seconds.is_finite() && seconds >= 0.0 => {
            Timespan::Seconds(seconds)
        }
        _ => Timespan::Unviable,
    }
}

/// §13.2.6.2's media offset dictionary `offset`, read by Tables 296 to 300.
///
/// Of an unrecognised `/S` in either table, "\[t\]he rendition is non-viable if the interactive PDF
/// processor does not recognise the value of this entry"; Table 297 says "Negative timespans are
/// prohibited in this context", and Table 298 "\[f\]rame numbers begin at 0; negative frame numbers
/// are out of range".
fn read_offset(document: &Document, offset: &Object) -> Offset {
    let Some(offset) = offset.as_dict() else {
        return Offset::Unviable;
    };
    match document
        .get_key(offset, "S")
        .as_name()
        .map(pdf_syntax::Name::as_bytes)
    {
        Some(b"T") => match read_timespan(document, &document.get_key(offset, "T")) {
            Timespan::Seconds(seconds) => Offset::Time(seconds),
            Timespan::Unrecognised => Offset::Unrecognised("Table 300"),
            Timespan::Unviable => Offset::Unviable,
        },
        Some(b"F") => match document.integer_key(offset, "F") {
            Some(frame) if frame >= 0 => Offset::Frame(frame),
            _ => Offset::Unviable,
        },
        Some(b"M") => match document.get_key(offset, "M") {
            Object::String(bytes) => Offset::Marker(pdf_syntax::text_string(&bytes)),
            _ => Offset::Unviable,
        },
        // An absent `/S` is not a value the processor fails to recognise (ADR 2447).
        None if matches!(document.get_key(offset, "S"), Object::Null) => Offset::Unviable,
        _ => Offset::Unrecognised("Table 296"),
    }
}

/// Table 285's `/CT` of the media clip data `data`.
fn content_type(document: &Document, data: &Dictionary) -> Option<String> {
    match document.get_key(data, "CT") {
        Object::String(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
        _ => None,
    }
}

/// §14.9.2.4's search of a multi-language text array for the reader's language.
///
/// > When a PDF processor searches a multi-language text array to find text for a given language,
/// > it shall look for an exact (though case-insensitive) match between the given language's
/// > identifier and the language identifiers in the array.
///
/// Then prefix matching "in increasing array order: a match shall be declared if the given
/// identifier is a leading, case-insensitive, substring of an identifier in the array, and the
/// first post-substring character in the array identifier is a hyphen", and last the default text,
/// the pair whose identifier is the empty string. With no language stated only the default answers.
#[must_use]
pub fn alternate(document: &Document, items: &[Object], language: Option<&str>) -> Option<String> {
    let pairs: Vec<(String, String)> = items
        .as_chunks::<2>()
        .0
        .iter()
        .filter_map(|pair| {
            let [tag, text] = pair;
            match (document.resolve(tag), document.resolve(text)) {
                (Object::String(tag), Object::String(text)) => Some((
                    pdf_syntax::text_string(&tag),
                    pdf_syntax::text_string(&text),
                )),
                _ => None,
            }
        })
        .collect();
    if let Some(language) = language.filter(|language| !language.is_empty()) {
        if let Some((_, text)) = pairs
            .iter()
            .find(|(tag, _)| tag.eq_ignore_ascii_case(language))
        {
            return Some(text.clone());
        }
        let prefix = |tag: &str| {
            tag.len() > language.len()
                && tag.is_char_boundary(language.len())
                && tag[..language.len()].eq_ignore_ascii_case(language)
                && tag.as_bytes().get(language.len()) == Some(&b'-')
        };
        if let Some((_, text)) = pairs.iter().find(|(tag, _)| prefix(tag)) {
            return Some(text.clone());
        }
    }
    pairs
        .into_iter()
        .find(|(tag, _)| tag.is_empty())
        .map(|(_, text)| text)
}

/// A text string entry, decoded, where it is one and not empty.
fn text(document: &Document, dict: &Dictionary, key: &str) -> Option<String> {
    match document.get_key(dict, key) {
        Object::String(bytes) => {
            let text = document.text_string(&bytes, pdf_syntax::Site::WholeFile);
            (!text.is_empty()).then_some(text)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Data, Processor, TemporaryFile, alternate, judge};
    use pdf_syntax::{Document, Object, ObjectId};

    /// Builds a document from object bodies numbered from 1.
    fn document(objects: &[&str]) -> Document {
        use std::fmt::Write as _;
        let mut out = String::from("%PDF-2.0\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let xref_at = out.len();
        let _ = write!(
            out,
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len().saturating_add(1)
        );
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
            objects.len().saturating_add(1)
        );
        Document::open(out.into_bytes()).expect("a valid file")
    }

    fn rendition(number: u32) -> Object {
        Object::Reference(ObjectId {
            number,
            generation: 0,
        })
    }

    const EMBEDDED: &str = "<< /Type /Filespec /F (clip.mp4) /UF (clip.mp4) /EF << /F 4 0 R >> >>";
    const FILE: &str = "<< /Length 4 /Type /EmbeddedFile >>\nstream\nmoov\nendstream";

    /// §14.9.2.4's EXAMPLE, searched as the clause states: `en` finds `en-US` by prefix, `en-US`
    /// does not find `en`, and a language the array lacks gets the default text.
    #[test]
    fn a_multi_language_text_array_is_searched_as_the_clause_states() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            "[(en-US) (My vacation) (fr) (mes vacances) () (default text)]",
        ]);
        let items = doc.get(ObjectId {
            number: 2,
            generation: 0,
        });
        let items = items.as_array().expect("an array");
        assert_eq!(
            alternate(&doc, items, Some("EN-us")).as_deref(),
            Some("My vacation")
        );
        assert_eq!(
            alternate(&doc, items, Some("en")).as_deref(),
            Some("My vacation")
        );
        assert_eq!(
            alternate(&doc, items, Some("fr")).as_deref(),
            Some("mes vacances")
        );
        // "given identifier en-US matches neither en nor en-GB": only the default is left.
        assert_eq!(
            alternate(&doc, items, Some("fr-CA")).as_deref(),
            Some("default text")
        );
        assert_eq!(
            alternate(&doc, items, None).as_deref(),
            Some("default text")
        );
    }

    /// An embedded clip with a content type, no options and no players is viable for the hand-off,
    /// and Table 286's `/TF` defaults to `TEMPNEVER`.
    #[test]
    fn an_embedded_clip_with_a_content_type_is_viable_and_never_permits_a_temporary_file() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            "<< /S /MR /C 3 0 R >>",
            &format!("<< /S /MCD /CT (video/mp4) /D {EMBEDDED} /Alt [() (A clip)] >>"),
            FILE,
        ]);
        let report = judge(&doc, &rendition(2), Processor::default());
        let (considered, clip) = report.chosen().expect("viable");
        assert_eq!(considered.alternate.as_deref(), Some("A clip"));
        assert_eq!(clip.content_type.as_deref(), Some("video/mp4"));
        assert_eq!(clip.temporary_file, Some(TemporaryFile::Never));
        assert!(matches!(clip.data, Data::Embedded(_)), "{:?}", clip.data);
    }

    /// §13.2.3.3's depth-first search: the first viable media rendition is played, and a
    /// non-viable one before it is reported with its reasons.
    #[test]
    fn a_selector_plays_the_first_viable_rendition_and_says_why_the_others_were_passed() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            "<< /S /SR /R [5 0 R 3 0 R] >>",
            &format!("<< /S /MR /N (small) /C << /S /MCD /CT (video/mp4) /D {EMBEDDED} >> >>"),
            FILE,
            // Table 279's /R needs a bandwidth, which this program does not measure.
            &format!(
                "<< /S /MR /N (large) /MH << /C << /R 1000000 >> >> /C << /S /MCD /CT (video/mp4) \
                 /D {EMBEDDED} >> >>"
            ),
        ]);
        let report = judge(&doc, &rendition(2), Processor::default());
        assert_eq!(report.considered.len(), 2, "{report:?}");
        assert_eq!(report.considered[0].name.as_deref(), Some("large"));
        assert!(report.considered[0].verdict.is_err());
        let (chosen, _) = report.chosen().expect("the second is viable");
        assert_eq!(chosen.name.as_deref(), Some("small"));
    }

    /// §13.2.2's rule on the two dictionaries, as its EXAMPLE states it for Table 291's `/V`: in
    /// `MH` a volume the player cannot be told makes the rendition non-viable; in `BE` it does not.
    #[test]
    fn an_option_must_honour_makes_the_rendition_non_viable_and_best_effort_does_not() {
        let clip = format!("<< /S /MCD /CT (audio/mpeg) /D {EMBEDDED} >>");
        let must = document(&[
            "<< /Type /Catalog >>",
            &format!("<< /S /MR /C {clip} /P << /MH << /V 50 >> >> >>"),
            "null",
            FILE,
        ]);
        let report = judge(&must, &rendition(2), Processor::default());
        assert!(report.chosen().is_none(), "{report:?}");
        let best = document(&[
            "<< /Type /Catalog >>",
            &format!("<< /S /MR /C {clip} /P << /BE << /V 50 >> >> >>"),
            "null",
            FILE,
        ]);
        assert!(
            judge(&best, &rendition(2), Processor::default())
                .chosen()
                .is_some()
        );
    }

    /// Table 286's rule for an unrecognised `/P` entry, and its own row's rule for an unrecognised
    /// `/TF` value.
    #[test]
    fn media_permissions_are_read_as_table_286_states() {
        let with = |permissions: &str| {
            let doc = document(&[
                "<< /Type /Catalog >>",
                &format!(
                    "<< /S /MR /C << /S /MCD /CT (video/mp4) /D {EMBEDDED} /P {permissions} >> >>"
                ),
                "null",
                FILE,
            ]);
            judge(&doc, &rendition(2), Processor::default())
        };
        let report = with("<< /TF (TEMPACCESS) >>");
        let (_, clip) = report.chosen().expect("viable");
        assert_eq!(clip.temporary_file, Some(TemporaryFile::Access));
        let report = with("<< /TF (TEMPSOMETIMES) >>");
        let (_, clip) = report.chosen().expect("viable");
        assert_eq!(clip.temporary_file, Some(TemporaryFile::Never));
        assert!(with("<< /Copy true >>").chosen().is_none());
    }

    /// §13.2.4.2: "The media clip data object is non-viable if the object referenced by the D
    /// entry does not contain a Type entry", which "shall effectively exclude the use of simple
    /// file specifications".
    #[test]
    fn a_simple_file_specification_makes_the_clip_non_viable() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            "<< /S /MR /C << /S /MCD /CT (video/mp4) /D (clip.mp4) >> >>",
        ]);
        assert!(
            judge(&doc, &rendition(2), Processor::default())
                .chosen()
                .is_none()
        );
    }

    /// §13.2.7.2.2's condition (d): no `/MU`, no content type, and a player this program starts is
    /// found in no `/A`.
    #[test]
    fn a_clip_with_no_content_type_names_no_player_this_program_could_start() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            &format!("<< /S /MR /C << /S /MCD /D {EMBEDDED} >> >>"),
            "null",
            FILE,
        ]);
        assert!(
            judge(&doc, &rendition(2), Processor::default())
                .chosen()
                .is_none()
        );
    }

    /// Table 279's `/L`, matched against the language a host stated, by its primary code too.
    #[test]
    fn a_language_criterion_is_met_by_the_stated_language_or_its_primary_code() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            &format!(
                "<< /S /MR /BE << /C << /L [(de-AT)] >> >> /C << /S /MCD /CT (video/mp4) /D \
                 {EMBEDDED} >> >>"
            ),
            "null",
            FILE,
        ]);
        let judged = |language| {
            judge(
                &doc,
                &rendition(2),
                Processor {
                    language,
                    players: super::Players::HandOff,
                    screens: super::Screens::default(),
                },
            )
            .chosen()
            .is_some()
        };
        assert!(judged(Some("de")));
        assert!(judged(Some("de-AT")));
        assert!(!judged(Some("fr")));
        assert!(!judged(None));
    }

    /// §13.2.2: "an object shall be considered non-viable if its MH dictionary contains an
    /// unrecognised key or an unrecognised value for a recognised key". Table 279's `/V`, `/P` and
    /// `/L` are arrays and a rendition's `/C` a media criteria dictionary, so a value of another type
    /// in `MH` makes the rendition non-viable; in `BE` §13.2.3.1 lets it be read past.
    #[test]
    fn a_criterion_of_the_wrong_type_is_non_viable_in_must_honour_only() {
        let viable = |options: &str| {
            let doc = document(&[
                "<< /Type /Catalog >>",
                &format!("<< /S /MR {options} /C << /S /MCD /CT (video/mp4) /D {EMBEDDED} >> >>"),
                "null",
                FILE,
            ]);
            judge(&doc, &rendition(2), Processor::default())
                .chosen()
                .is_some()
        };
        assert!(viable(""));
        for value in [
            "/C << /V 5 >>",
            "/C << /P /2.0 >>",
            "/C << /L (en) >>",
            "/C << /L [5] >>",
            "/C 5",
        ] {
            assert!(!viable(&format!("/MH << {value} >>")), "MH {value}");
            assert!(viable(&format!("/BE << {value} >>")), "BE {value}");
        }
    }

    /// Table 285's form `XObject` clip is named rather than handed: its player is this processor.
    #[test]
    fn a_form_xobject_clip_is_reported_as_this_processors_to_play() {
        let doc = document(&[
            "<< /Type /Catalog >>",
            "<< /S /MR /C << /S /MCD /D 3 0 R >> >>",
            "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length 0 >>\nstream\n\nendstream",
        ]);
        let report = judge(&doc, &rendition(2), Processor::default());
        let (_, clip) = report.chosen().expect("viable");
        assert!(matches!(clip.data, Data::Form(_)));
        // Table 285 names this processor the player for every host, the one that hands every
        // other clip on included, and its default `/W` 3 plays it in the rectangle (ADR 4179).
        assert!(clip.played_here);
        assert_eq!(clip.temporary_file, None);
        assert!(clip.background.is_some());
        assert!(super::FormInRect::of(clip).is_some());
    }

    /// The form clip whose rendition states play parameters `parameters` and screen parameters
    /// `screen`, judged for a host that says nothing: the clip, or every reason it is not viable.
    fn form_clip(parameters: &str, screen: &str) -> Result<super::Clip, Vec<String>> {
        let doc = document(&[
            "<< /Type /Catalog >>",
            &format!(
                "<< /S /MR /C << /S /MCD /D 3 0 R >> /P << {parameters} >> /SP << {screen} >> >>"
            ),
            "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length 0 >>\nstream\n\nendstream",
        ]);
        let report = judge(&doc, &rendition(2), Processor::default());
        let found = report.considered.first().expect("one rendition");
        found.verdict.clone()
    }

    /// Table 291 for a form clip drawn by the page renderer (ADR 4179): `/D` and `/RC` make the
    /// clock, `/F` the fit and `/A` the start; `/V` is honoured by a form's silence. What the
    /// rectangle cannot give is judged by §13.2.2's rule — `/F 3`'s "scrolling user interface" and
    /// `/C`'s "controller user interface", non-viable in `MH` and set aside in `BE`, and so is
    /// Table 294's floating window, which `BE` sets aside for the rectangle.
    #[test]
    fn a_form_clips_play_parameters_are_judged_for_the_page_renderer() {
        use super::{Fit, SimpleDuration};
        let clip = form_clip(
            "/MH << /D << /S /T /T << /S /S /V 1.5 >> >> /RC 2 /F 1 /V 0 /A false >>",
            "",
        )
        .expect("viable");
        assert_eq!(clip.playing.duration, SimpleDuration::Seconds(1.5));
        assert_eq!(clip.playing.active_seconds(), Some(3.0));
        assert_eq!(clip.playing.fit, Fit::Slice);
        assert!(!clip.playing.auto_play);
        // Intrinsic, for a form with "no notion of time", is infinity: it plays until stopped.
        assert_eq!(
            form_clip("", "").expect("viable").playing.active_seconds(),
            None
        );
        assert_eq!(
            form_clip("/BE << /RC 0 /D << /S /T /T << /S /S /V 1 >> >> >>", "")
                .expect("viable")
                .playing
                .active_seconds(),
            None,
            "/RC 0 repeats forever"
        );

        let refused = form_clip("/MH << /F 3 >>", "").expect_err("MH /F 3");
        assert!(
            refused.iter().any(|why| why.contains("scrolling")),
            "{refused:?}"
        );
        let set_aside = form_clip("/BE << /F 3 >>", "").expect("BE /F 3");
        assert_eq!(set_aside.playing.fit, Fit::Hidden);
        assert!(
            set_aside
                .unhonoured
                .iter()
                .any(|why| why.contains("scrolling"))
        );

        let refused = form_clip("/MH << /C true >>", "").expect_err("MH /C");
        assert!(
            refused.iter().any(|why| why.contains("controller")),
            "{refused:?}"
        );
        let set_aside = form_clip("/BE << /C true >>", "").expect("BE /C");
        assert!(!set_aside.playing.controls);

        assert!(
            form_clip("", "/MH << /W 0 >>").is_err(),
            "MH floating window"
        );
        // §13.2.2: "If an entry that is unrecognised by the viewer is in the MH dictionary, the
        // object shall be considered non-viable", whatever window the entry stands beside; and
        // the entries of a floating window's /F are the MH's own. In BE it "shall be ignored".
        for screen in [
            "/MH << /Foo 1 >>",
            "/MH << /W 2 /Foo 1 >>",
            "/MH << /W 3 /B [0 0 1] /Foo 1 >>",
            "/MH << /F << /D [9 9] /Foo 1 >> >> /BE << /W 0 >>",
        ] {
            let refused = form_clip("", screen).expect_err(screen);
            assert!(
                refused.iter().any(|why| why.contains("/Foo")),
                "{refused:?}"
            );
        }
        for screen in ["/BE << /Foo 1 >>", "/MH << /W 3 /F << /Foo 1 >> >>"] {
            assert!(form_clip("", screen).is_ok(), "{screen}");
        }
        let in_rectangle = form_clip("", "/BE << /W 1 /B [0 0 1] >>").expect("BE window");
        assert!(in_rectangle.window.is_none());
        assert_eq!(
            in_rectangle.background.map(|background| background.colour),
            Some([0.0, 0.0, 1.0])
        );
        let hidden = form_clip("", "/MH << /W 2 >>").expect("hidden window");
        assert!(
            super::FormInRect::of(&hidden).is_none(),
            "a hidden window draws nothing"
        );
    }

    /// A selector naming more renditions than the walk visits is said once, not once per rendition.
    #[test]
    fn a_tree_past_the_bound_is_said_once() {
        let items = "<< /S /MR >> ".repeat(super::MAX_RENDITIONS.saturating_add(10));
        let doc = document(&[
            "<< /Type /Catalog >>",
            &format!("<< /S /SR /R [{items}] >>"),
        ]);
        let report = judge(&doc, &rendition(2), Processor::default());
        let said = report
            .stopped
            .iter()
            .filter(|line| line.contains("the rest was not read"))
            .count();
        assert_eq!(said, 1, "{:?}", report.stopped);
    }

    /// A selector whose `/R` refers back to itself is visited once.
    #[test]
    fn a_selector_that_names_itself_ends() {
        let doc = document(&["<< /Type /Catalog >>", "<< /S /SR /R [2 0 R] >>"]);
        let report = judge(&doc, &rendition(2), Processor::default());
        assert!(report.chosen().is_none());
        assert_ne!(report.notes(), [] as [String; 0]);
    }
}
