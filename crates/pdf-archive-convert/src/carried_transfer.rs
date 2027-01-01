//! A transfer function written into the colours it decides, so that the page keeps its content (ADR 11618).
//!
//! # Why the two draw the same
//!
//! ISO 19005-2 and ISO 19005-4 section 6.2.5 forbid `/TR`, and ISO 32000-2 §10.5 says what one does: "the PDF
//! processor shall apply the transfer function after performing any needed conversions between colour spaces",
//! to each component of the device's colour by itself. On a screen that is the last thing done to an opaque
//! mark's red, green and blue. So where a mark is painted in `DeviceRGB` or `DeviceGray`, the same mark painted
//! in the function's result, with no function in force, sends the screen the same numbers:
//!
//! - **A colour operator stays where it is, and the function's result of its colour is set after it.** The
//!   colour is set again where a `gs` changes the function, since the one in force when a mark is painted
//!   decides and not the one in force when its colour was chosen.
//! - **An image of grey samples, or of an `Indexed` space over one of the two, is given a table of the function's
//!   results** in place of its colour space, so that its samples are the producer's bytes. An image of
//!   `DeviceRGB` samples is given a `/Decode` where each function is a straight line, as an inversion is: §8.9.5.2's
//!   interpolation is one as well.
//!
//! The functions themselves are written out in the file's history, as they are where they are removed
//! (`super::transfer`).
//!
//! # What is left to the rows' other answers
//!
//! The whole file is carried or nothing is, since one graphics state may serve many streams. It is left where a
//! function is in force at a mark in any other colour space, a pattern, a shading, an inline image, a form or a
//! Type 3 glyph; where anything on such a page is transparent, as §11.7.5.2 then gives a point the function of the
//! topmost object and only where that one is opaque; where the resources state a default for either space, which
//! makes it another; where the colour is a form's caller's; and where a halftone states a function.
//!
//! The file so written is converted in the source's place, as one with its nesting brought within the bound is
//! (`super::nesting`).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use pdf_archive::survey::Survey;
use pdf_colour::transfer::{Stated, Transfer};
use pdf_model::Pages;
use pdf_render::Color;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::{Document, Lexer, Token};

use super::content_edits::{Edit, applied};
use super::hexadecimal;
use super::prepare::Spare;
use super::transfer;

/// The rows this answers.
pub(super) const ROWS: [&str; 2] = [
    "graphics/no-transfer-function-in-a-graphics-state",
    "graphics/second-transfer-function-is-default",
];

/// How many bytes of content are written anew for one file, uncompressed.
const MOST_BYTES: usize = 1 << 28;

/// How deep a resource dictionary written inside other objects is looked for.
const MOST_DEPTH: usize = 64;

/// The most images given a table of their own.
const MOST_IMAGES: usize = 4096;

/// How far a function may leave the straight line between its ends and be written as a `/Decode`: a quarter of
/// one step of a screen's 256.
const STRAIGHT: f32 = 0.25 / 255.0;

/// The file with its transfer functions in its colours.
pub(super) struct Carried {
    /// The file converted in the source's place.
    pub(super) document: Document,
    /// The graphics states that stated a function, each with what it said.
    stated: Vec<String>,
    /// How many content streams set colours anew.
    streams: usize,
    /// How many images were given a table or a `/Decode`.
    images: usize,
}

impl Carried {
    /// What was done, for the report and the file's history.
    pub(super) fn sentence(&self) -> String {
        format!(
            "the transfer function(s) stated by {} graphics state(s), which ISO 19005 section 6.2.5 forbids, are \
             carried in the colours of the marks they decided (ISO 32000-2 \u{a7}10.5): {} content stream(s) set \
             the function's result after each colour it applied to, and {} image(s) state it for their samples, \
             so a screen shows what it showed; the function(s), kept here as data: {}",
            self.stated.len(),
            self.streams,
            self.images,
            self.stated.join("; "),
        )
    }
}

/// A colour selected, as far as a function can be written into it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ink {
    /// A `DeviceGray` value.
    Gray(f32),
    /// A `DeviceRGB` colour.
    Rgb([f32; 3]),
    /// Any other, and one set by whoever painted the stream.
    Other,
}

impl Ink {
    /// The colour a screen is sent, before any function.
    const fn shown(self) -> Option<Color> {
        match self {
            Self::Gray(value) => Some(Color {
                r: value,
                g: value,
                b: value,
                a: 1.0,
            }),
            Self::Rgb([r, g, b]) => Some(Color { r, g, b, a: 1.0 }),
            Self::Other => None,
        }
    }
}

/// The colour space selected by `cs` or `CS`, or by an operator that selects one with its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Space {
    Gray,
    Rgb,
    Other,
}

/// The graphics state's part this reads.
#[derive(Debug, Clone)]
struct State {
    transfer: Option<Arc<Transfer>>,
    /// The non-stroking colour, then the stroking one.
    inks: [Ink; 2],
    spaces: [Space; 2],
    /// Whether the alpha constants, the blend mode and the soft mask are the initial ones.
    opaque: bool,
    /// §9.3.6's text rendering mode, past its eight for a number that is none of them.
    render: u8,
    type3: bool,
}

/// What one stream was read to.
struct Written {
    content: Vec<u8>,
    /// The images it paints under a function: the name given to each, and the object written for it.
    images: Vec<(String, ObjectId)>,
}

/// What a stream without a fault was found to hold.
enum Read {
    /// No graphics state it sets states a function.
    Nothing,
    /// The stream with the functions in its colours.
    Carried(Written),
}

/// The work over one file.
struct Work<'a> {
    document: &'a Document,
    spare: Spare,
    at: BTreeMap<ObjectId, Object>,
    bytes: usize,
    images: usize,
}

/// `document` with every transfer function a graphics state states written into the colours it decides, or
/// `None` where one cannot be, no graphics state states one, or no second file can be written.
pub(super) fn carried(document: &Document) -> Option<Carried> {
    let stated = stated_by_states(document)?;
    let pages = Pages::new(document);
    let survey = Survey::of(document);
    let mut work = Work {
        document,
        spare: Spare::of(document),
        at: BTreeMap::new(),
        bytes: 0,
        images: 0,
    };
    let mut streams = 0_usize;
    let mut met = BTreeSet::new();
    for (index, page) in pages.every().into_iter().enumerate() {
        let Some(page) = page else { continue };
        let contents: Vec<ObjectId> = hexadecimal::contents_of(document, &page.dict)
            .into_iter()
            .map(|id| document.place_of(id).0)
            .collect();
        met.extend(contents.iter().copied());
        let mut data = Vec::new();
        for id in &contents {
            let object = document.get(*id);
            let Some(stream) = object.as_stream() else {
                continue;
            };
            // §7.8.2 divides content between tokens only, so white space between two streams changes nothing.
            data.extend_from_slice(&document.decoded_stream_data(stream)?);
            data.push(b'\n');
        }
        let black = State::beginning(Ink::Gray(0.0), Space::Gray);
        let opaque = !survey.page_is_transparent(index);
        let Read::Carried(written) = work.read(&data, &page.resources, black, opaque)? else {
            continue;
        };
        streams = streams.saturating_add(1);
        let content = work.spare.take(document)?;
        let stream =
            hexadecimal::repaired(&super::nesting::plain(Dictionary::new()), &written.content)?;
        work.at.insert(content, stream);
        let mut dict = page.dict.clone();
        dict.insert(
            Name::new(&b"Resources"[..]),
            Object::Dictionary(naming(document, &page.resources, &written.images)),
        );
        dict.insert(Name::new(&b"Contents"[..]), Object::Reference(content));
        work.at.insert(page.id?, Object::Dictionary(dict));
    }
    let transparent: BTreeSet<ObjectId> = survey
        .opened_streams()
        .iter()
        .filter(|opened| survey.page_is_transparent(opened.page))
        .filter_map(|opened| opened.object)
        .map(|id| document.place_of(id).0)
        .collect();
    for (id, resources) in hexadecimal::streams(document, &pages, Some(&survey)) {
        // A chain's links are several names of one stream (§7.3.10), which is read and written once.
        let (id, object) = document.place_of(id);
        if !met.insert(id) {
            continue;
        }
        let Some(stream) = object.as_stream() else {
            continue;
        };
        let data = document.decoded_stream_data(stream)?;
        let inherited = State::beginning(Ink::Other, Space::Other);
        let own = stream.dict.get("Resources").is_some();
        let Read::Carried(written) =
            work.read(&data, &resources, inherited, !transparent.contains(&id))?
        else {
            continue;
        };
        // A stream read against somebody else's resources would need the images named there.
        if !own && !written.images.is_empty() {
            return None;
        }
        streams = streams.saturating_add(1);
        let mut dict = stream.dict.clone();
        if own {
            dict.insert(
                Name::new(&b"Resources"[..]),
                Object::Dictionary(naming(document, &resources, &written.images)),
            );
        }
        let repaired = hexadecimal::repaired(
            &Stream {
                dict,
                data: stream.data.clone(),
                decryption_failed: false,
            },
            &written.content,
        )?;
        work.at.insert(id, repaired);
    }
    let images = work.images;
    let at = without_functions(document, work.at);
    Some(Carried {
        document: super::as_drawn::second_file(document, &at)?,
        stated,
        streams,
        images,
    })
}

impl State {
    /// The state a stream begins in, its two colours `ink` in `space`.
    const fn beginning(ink: Ink, space: Space) -> Self {
        Self {
            transfer: None,
            inks: [ink; 2],
            spaces: [space; 2],
            opaque: true,
            render: 0,
            type3: false,
        }
    }

    /// Reads what a `gs` of `state` sets.
    fn set(&mut self, document: &Document, state: &Dictionary) {
        match Transfer::read(document, state) {
            Stated::Unsaid => {}
            Stated::Set(transfer) if transfer.maps_anything() => {
                self.transfer = Some(Arc::new(transfer));
            }
            Stated::Set(_) | Stated::None => self.transfer = None,
        }
        for key in ["ca", "CA"] {
            let value = document.get_key(state, key);
            self.opaque &= value.is_null() || value.as_number().is_some_and(|value| value >= 1.0);
        }
        let blend = document.get_key(state, "BM");
        self.opaque &= blend.is_null()
            || blend
                .as_name()
                .is_some_and(|name| matches!(name.as_bytes(), b"Normal" | b"Compatible"));
        let mask = document.get_key(state, "SMask");
        self.opaque &= mask.is_null()
            || mask
                .as_name()
                .is_some_and(|name| name.as_bytes() == b"None");
        if let Some(font) = document.get_key(state, "Font").as_array() {
            self.type3 = font
                .first()
                .is_some_and(|font| is_type3(document, &document.resolve(font)));
        }
    }

    /// The operators that set both colours to what the function in force makes of them.
    fn both(&self) -> String {
        let [fill, stroke] = [self.set_to(0), self.set_to(1)];
        format!("{fill}{stroke}")
    }

    /// The operator that sets the colour `which` to what the function in force makes of it; the colour as the
    /// producer chose it where none is, and nothing for a colour this does not read.
    fn set_to(&self, which: usize) -> String {
        let Some(shown) = self.inks.get(which).and_then(|ink| ink.shown()) else {
            return String::new();
        };
        let sent = self
            .transfer
            .as_ref()
            .map_or(shown, |transfer| transfer.apply(shown));
        let grey = matches!(self.inks.get(which), Some(Ink::Gray(_)))
            && sent.r.to_bits() == sent.g.to_bits()
            && sent.g.to_bits() == sent.b.to_bits();
        let (one, three) = if which == 0 { ("g", "rg") } else { ("G", "RG") };
        if grey {
            format!(" {} {one}", number(sent.r))
        } else {
            format!(
                " {} {} {} {three}",
                number(sent.r),
                number(sent.g),
                number(sent.b)
            )
        }
    }
}

impl Work<'_> {
    /// `data` with the functions its graphics states set written into its colours. `None` where one decides a mark this cannot write it into.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each operator that sets a colour or paints, beside the state they share"
    )]
    fn read(
        &mut self,
        data: &[u8],
        resources: &Dictionary,
        beginning: State,
        opaque: bool,
    ) -> Option<Read> {
        let document = self.document;
        let spaces = document.get_key(resources, "ColorSpace");
        let defaulted = spaces.as_dict().is_some_and(|spaces| {
            ["DefaultGray", "DefaultRGB"]
                .iter()
                .any(|key| !document.get_key(spaces, key).is_null())
        });
        let mut now = beginning;
        let mut saved: Vec<State> = Vec::new();
        let mut edits: Vec<Edit> = Vec::new();
        let mut images: BTreeMap<(Vec<u8>, usize), (String, ObjectId)> = BTreeMap::new();
        // A function is kept as long as the stream is read, so that one address is one function.
        let mut functions: Vec<Arc<Transfer>> = Vec::new();
        let mut numbers: Vec<f32> = Vec::new();
        let mut name: (usize, usize, Vec<u8>) = (0, 0, Vec::new());
        // Where the operands of the operator being read begin.
        let mut operands: Option<usize> = None;
        let mut lexer = Lexer::new(data);
        loop {
            lexer.skip_whitespace();
            let start = lexer.position();
            let begins = *operands.get_or_insert(start);
            let Some(token) = lexer.next_token() else {
                break;
            };
            let operator = match token {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "a colour's component is a real in 0 to 1 whatever form it is written in (§7.3.3)"
                )]
                Token::Integer(value) => {
                    numbers.push(value as f32);
                    continue;
                }
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a colour's component is held in single precision everywhere in this program"
                )]
                Token::Real(value) => {
                    numbers.push(value as f32);
                    continue;
                }
                Token::Name(bytes) => {
                    name = (start, lexer.position(), bytes);
                    continue;
                }
                Token::Keyword(operator) => operator,
                _ => continue,
            };
            let end = lexer.position();
            let applies = now.transfer.is_some();
            let mut painted: &[usize] = &[];
            match operator {
                b"q" => saved.push(now.clone()),
                b"Q" => now = saved.pop().unwrap_or(now),
                b"gs" => {
                    let states = document.get_key(resources, "ExtGState");
                    let state = states
                        .as_dict()
                        .and_then(|states| states.get_bytes(&name.2))
                        .map(|state| document.resolve(state));
                    let Some(state) = state.as_ref().and_then(Object::as_dict) else {
                        // A state nobody can find may be the one that sets a function.
                        return None;
                    };
                    let before = now.transfer.clone();
                    now.set(document, state);
                    let same = match (&before, &now.transfer) {
                        (None, None) => true,
                        (Some(one), Some(two)) => Arc::ptr_eq(one, two),
                        _ => false,
                    };
                    if !same {
                        functions.extend(now.transfer.clone());
                        edits.push(Edit::added(end, now.both().as_bytes()));
                    }
                }
                b"g" | b"G" | b"rg" | b"RG" | b"k" | b"K" | b"cs" | b"CS" | b"sc" | b"SC"
                | b"scn" | b"SCN" => {
                    let which = usize::from(operator.iter().any(u8::is_ascii_uppercase));
                    let named = operator.eq_ignore_ascii_case(b"cs");
                    let space = match operator {
                        b"g" | b"G" => Space::Gray,
                        b"rg" | b"RG" => Space::Rgb,
                        b"k" | b"K" => Space::Other,
                        b"cs" | b"CS" => space_named(document, &spaces, &name.2),
                        _ => *now.spaces.get(which)?,
                    };
                    let components: &[f32] = if named { &[0.0; 3] } else { &numbers };
                    let ink = match (space, components) {
                        _ if defaulted => Ink::Other,
                        (Space::Gray, [value, ..]) => Ink::Gray(value.clamp(0.0, 1.0)),
                        (Space::Rgb, [r, g, b, ..]) => {
                            Ink::Rgb([r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0)])
                        }
                        _ => Ink::Other,
                    };
                    *now.spaces.get_mut(which)? = space;
                    *now.inks.get_mut(which)? = ink;
                    if applies {
                        let sets = now.set_to(which);
                        // `sc` chooses in the space selected, which the colour set before this one left
                        // another device space.
                        let selects = matches!(operator, b"sc" | b"SC" | b"scn" | b"SCN");
                        if selects && !sets.is_empty() {
                            let space = if space == Space::Gray { "Gray" } else { "RGB" };
                            let cs = if which == 0 { "cs" } else { "CS" };
                            edits.push(Edit::added(
                                begins,
                                format!("/Device{space} {cs} ").as_bytes(),
                            ));
                        }
                        edits.push(Edit::added(end, sets.as_bytes()));
                    }
                }
                b"Tr" => {
                    now.render = (0..=7)
                        .find(|mode| numbers.first() == Some(&f32::from(*mode)))
                        .unwrap_or(u8::MAX);
                }
                b"Tf" => {
                    let fonts = document.get_key(resources, "Font");
                    now.type3 = fonts
                        .as_dict()
                        .and_then(|fonts| fonts.get_bytes(&name.2))
                        .is_some_and(|font| is_type3(document, &document.resolve(font)));
                }
                b"f" | b"F" | b"f*" => painted = &[0],
                b"S" | b"s" => painted = &[1],
                b"B" | b"B*" | b"b" | b"b*" => painted = &[0, 1],
                b"Tj" | b"TJ" | b"'" | b"\"" => {
                    if applies && now.type3 {
                        return None;
                    }
                    painted = match now.render {
                        0 | 4 => &[0],
                        1 | 5 => &[1],
                        2 | 6 => &[0, 1],
                        3 | 7 => &[],
                        _ if applies => return None,
                        _ => &[],
                    };
                }
                b"sh" if applies => return None,
                b"BI" => {
                    if applies {
                        return None;
                    }
                    let scan = pdf_model::inline_image::scan(document, data, end, resources, true);
                    lexer.seek(scan.resume);
                }
                b"Do" if applies => {
                    let held = document.get_key(resources, "XObject");
                    let held = held
                        .as_dict()
                        .and_then(|held| held.get_bytes(&name.2))
                        .map(|held| document.resolve(held));
                    let held = held.as_ref().and_then(Object::as_stream)?;
                    if document.get_key(&held.dict, "ImageMask") == Object::Boolean(true) {
                        painted = &[0];
                    } else {
                        let function = now.transfer.as_ref()?;
                        if !(opaque && now.opaque) {
                            return None;
                        }
                        let key = (name.2.clone(), Arc::as_ptr(function).addr());
                        let count = images.len();
                        if let std::collections::btree_map::Entry::Vacant(entry) =
                            images.entry(key.clone())
                        {
                            let image = self.image(held, function, defaulted)?;
                            let given = free_name(document, resources, count);
                            entry.insert((given, image));
                        }
                        let (given, _) = images.get(&key)?;
                        edits.push(Edit {
                            start: name.0,
                            end: name.1,
                            with: format!("/{given}").into_bytes(),
                        });
                    }
                }
                _ => {}
            }
            if applies
                && !painted.is_empty()
                && (!(opaque && now.opaque)
                    || painted
                        .iter()
                        .any(|which| now.inks.get(*which) == Some(&Ink::Other)))
            {
                return None;
            }
            numbers.clear();
            operands = None;
        }
        if functions.is_empty() {
            return Some(Read::Nothing);
        }
        let content = applied(data, &edits);
        self.bytes = self.bytes.saturating_add(content.len());
        if self.bytes > MOST_BYTES {
            return None;
        }
        Some(Read::Carried(Written {
            content,
            images: images.into_values().collect(),
        }))
    }

    /// The image `held` with `function` stated for its samples, `None` where its colours cannot hold it.
    fn image(&mut self, held: &Stream, function: &Transfer, defaulted: bool) -> Option<ObjectId> {
        let document = self.document;
        let dict = &held.dict;
        let is = |key: &str| !document.get_key(dict, key).is_null();
        // §8.9.5.4: what a soft mask says of an image is transparency, and JPEG 2000 states its own space.
        if defaulted
            || self.images >= MOST_IMAGES
            || is("SMask")
            || is("SMaskInData")
            || is("Alternates")
            || held_by_jpeg2000(document, dict)
            || document
                .get_key(dict, "Subtype")
                .as_name()
                .is_none_or(|name| name.as_bytes() != b"Image")
        {
            return None;
        }
        let bits = document.get_key(dict, "BitsPerComponent").as_integer();
        let bits = match (bits, is("Filter")) {
            (Some(bits @ (1 | 2 | 4 | 8)), _) => u32::try_from(bits).ok()?,
            _ => return None,
        };
        let highest = (1_usize << bits).saturating_sub(1);
        let decode: Option<Vec<f32>> = document.get_key(dict, "Decode").as_array().map(|decode| {
            decode
                .iter()
                .filter_map(|value| single(&document.resolve(value)))
                .collect()
        });
        let space = document.get_key(dict, "ColorSpace");
        let mut dict = dict.clone();
        match space_of(document, &space) {
            Space::Gray => {
                let [low, high] = match decode.as_deref() {
                    None => [0.0, 1.0],
                    Some([low, high, ..]) => [*low, *high],
                    Some(_) => return None,
                };
                let table = (0..=highest).map(|sample| {
                    let value = low + fraction(sample, highest) * (high - low);
                    Ink::Gray(value.clamp(0.0, 1.0))
                });
                dict.insert(Name::new(&b"ColorSpace"[..]), looked_up(table, function)?);
                dict.remove("Decode");
            }
            Space::Rgb => {
                let decode = decode.unwrap_or_else(|| vec![0.0, 1.0, 0.0, 1.0, 0.0, 1.0]);
                let written = straight(function, &decode)?;
                dict.insert(
                    Name::new(&b"Decode"[..]),
                    Object::Array(
                        written
                            .into_iter()
                            .map(|value| Object::Real(f64::from(value)))
                            .collect::<Vec<_>>()
                            .into(),
                    ),
                );
            }
            Space::Other => {
                if decode.is_some() {
                    return None;
                }
                let table = table_of(document, &space)?;
                dict.insert(
                    Name::new(&b"ColorSpace"[..]),
                    looked_up(table.into_iter(), function)?,
                );
            }
        }
        let id = self.spare.take(document)?;
        self.images = self.images.saturating_add(1);
        self.at.insert(
            id,
            Object::Stream(Arc::new(Stream {
                dict,
                data: held.data.clone(),
                decryption_failed: false,
            })),
        );
        Some(id)
    }
}

/// `at` of `highest`, as a number from 0 to 1.
#[expect(
    clippy::cast_precision_loss,
    reason = "both are at most 255, which single precision holds"
)]
fn fraction(at: usize, highest: usize) -> f32 {
    at as f32 / highest.max(1) as f32
}

/// §8.6.6.3's `Indexed` space over `DeviceRGB` whose entry for each of `colours` is the function's result.
fn looked_up(colours: impl Iterator<Item = Ink>, function: &Transfer) -> Option<Object> {
    let mut table = Vec::new();
    for colour in colours {
        let sent = function.apply(colour.shown()?);
        table.extend([sent.r, sent.g, sent.b].map(byte));
    }
    let highest = i64::try_from((table.len() / 3).checked_sub(1)?).ok()?;
    Some(Object::Array(
        vec![
            Object::Name(Name::new(&b"Indexed"[..])),
            Object::Name(Name::new(&b"DeviceRGB"[..])),
            Object::Integer(highest),
            Object::String(table.into()),
        ]
        .into(),
    ))
}

/// The colours of an `Indexed` space over `DeviceGray` or `DeviceRGB`, in order; `None` for any other space.
fn table_of(document: &Document, space: &Object) -> Option<Vec<Ink>> {
    let parts = space.as_array()?;
    let [kind, base, highest, table, ..] = parts else {
        return None;
    };
    if document
        .resolve(kind)
        .as_name()
        .is_none_or(|kind| kind.as_bytes() != b"Indexed")
    {
        return None;
    }
    let width = match space_of(document, &document.resolve(base)) {
        Space::Gray => 1,
        Space::Rgb => 3,
        Space::Other => return None,
    };
    let count = usize::try_from(document.resolve(highest).as_integer()?)
        .ok()
        .filter(|highest| *highest <= 255)?
        .saturating_add(1);
    let held = document.resolve(table);
    let bytes: Vec<u8> = match &held {
        Object::String(bytes) => bytes.to_vec(),
        Object::Stream(stream) => document.decoded_stream_data(stream)?.to_vec(),
        _ => return None,
    };
    let bytes = bytes.get(..count.checked_mul(width)?)?;
    let value = |byte: u8| f32::from(byte) / 255.0;
    Some(
        bytes
            .chunks_exact(width)
            .filter_map(|entry| match entry {
                [grey] => Some(Ink::Gray(value(*grey))),
                [r, g, b] => Some(Ink::Rgb([value(*r), value(*g), value(*b)])),
                _ => None,
            })
            .collect(),
    )
}

/// The `/Decode` that makes `function`'s result of what `decode` made of an RGB sample; `None` where a
/// component's function is no straight line over the values `decode` gives.
fn straight(function: &Transfer, decode: &[f32]) -> Option<[f32; 6]> {
    let [r0, r1, g0, g1, b0, b1, ..] = decode else {
        return None;
    };
    if ![r0, r1, g0, g1, b0, b1]
        .iter()
        .all(|value| (0.0..=1.0).contains(*value))
    {
        return None;
    }
    let at = |share: f32| {
        let between = |low: &f32, high: &f32| low + share * (high - low);
        function.apply(Color {
            r: between(r0, r1),
            g: between(g0, g1),
            b: between(b0, b1),
            a: 1.0,
        })
    };
    let (low, high) = (at(0.0), at(1.0));
    for sample in 0..=255 {
        let share = fraction(sample, 255);
        let sent = at(share);
        for (sent, low, high) in [
            (sent.r, low.r, high.r),
            (sent.g, low.g, high.g),
            (sent.b, low.b, high.b),
        ] {
            if (sent - (low + share * (high - low))).abs() > STRAIGHT {
                return None;
            }
        }
    }
    Some([low.r, high.r, low.g, high.g, low.b, high.b])
}

/// A component as a byte of an `Indexed` table.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is between 0 and 255 once clamped and scaled"
)]
fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A component as an operand, to a hundredth of a screen's step.
fn number(value: f32) -> String {
    let written = format!("{value:.5}");
    let short = written.trim_end_matches('0').trim_end_matches('.');
    if short.is_empty() || short == "-0" {
        "0".to_owned()
    } else {
        short.to_owned()
    }
}

/// A number an object holds, in single precision.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a colour's component is held in single precision everywhere in this program"
)]
fn single(value: &Object) -> Option<f32> {
    value.as_number().map(|value| value as f32)
}

/// Whether the object is a Type 3 font, or nothing that could be told from one.
fn is_type3(document: &Document, font: &Object) -> bool {
    font.as_dict().is_none_or(|font| {
        document
            .get_key(font, "Subtype")
            .as_name()
            .is_none_or(|name| name.as_bytes() == b"Type3")
    })
}

/// Whether one of the stream's filters is `JPXDecode`.
fn held_by_jpeg2000(document: &Document, dict: &Dictionary) -> bool {
    let filters = document.get_key(dict, "Filter");
    let is = |filter: &Object| {
        document
            .resolve(filter)
            .as_name()
            .is_some_and(|name| name.as_bytes() == b"JPXDecode")
    };
    is(&filters) || filters.as_array().is_some_and(|all| all.iter().any(is))
}

/// The space an image's `/ColorSpace` or an `Indexed` base states.
fn space_of(document: &Document, space: &Object) -> Space {
    let first = match space {
        Object::Array(parts) if parts.len() == 1 => {
            parts.first().map(|part| document.resolve(part))
        }
        other => Some(other.clone()),
    };
    match first.as_ref().and_then(Object::as_name) {
        Some(name) if name.as_bytes() == b"DeviceGray" => Space::Gray,
        Some(name) if name.as_bytes() == b"DeviceRGB" => Space::Rgb,
        _ => Space::Other,
    }
}

/// The space `cs` selects by `name`: a device's own, or what the resources define.
fn space_named(document: &Document, spaces: &Object, name: &[u8]) -> Space {
    match name {
        b"DeviceGray" => Space::Gray,
        b"DeviceRGB" => Space::Rgb,
        _ => spaces
            .as_dict()
            .and_then(|spaces| spaces.get_bytes(name))
            .map_or(Space::Other, |space| {
                space_of(document, &document.resolve(space))
            }),
    }
}

/// An image's name that `resources` do not use.
fn free_name(document: &Document, resources: &Dictionary, from: usize) -> String {
    let held = document.get_key(resources, "XObject");
    let taken = |name: &str| {
        held.as_dict()
            .is_some_and(|held| held.get_bytes(name.as_bytes()).is_some())
    };
    let mut name = format!("XXSent{from}");
    while taken(&name) {
        name.push('X');
    }
    name
}

/// `resources` naming each of `images` too.
fn naming(
    document: &Document,
    resources: &Dictionary,
    images: &[(String, ObjectId)],
) -> Dictionary {
    let mut out = resources.clone();
    if images.is_empty() {
        return out;
    }
    let mut held = document
        .get_key(resources, "XObject")
        .as_dict()
        .cloned()
        .unwrap_or_default();
    for (name, id) in images {
        held.insert(Name::new(name.as_bytes()), Object::Reference(*id));
    }
    out.insert(Name::new(&b"XObject"[..]), Object::Dictionary(held));
    out
}

/// What every graphics state in the file says of a function that is not the identity. `None` where none says
/// anything, a halftone does, or one cannot be read or written out whole.
fn stated_by_states(document: &Document) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut budget = transfer::Budget::default();
    for (id, state) in graphics_states(document)? {
        let stated = ["TR2", "TR"].into_iter().find_map(|key| {
            let value = state.get(key)?;
            (!document.resolve(value).is_null()).then_some((key, value))
        });
        let Some((key, value)) = stated else {
            continue;
        };
        match Transfer::read(document, &state) {
            Stated::Set(transfer) if transfer.maps_anything() => {}
            Stated::Set(_) | Stated::None => continue,
            // An entry that is none of the forms Table 57 gives is no function this can write into a colour.
            Stated::Unsaid => return None,
        }
        let said = transfer::stated_whole(document, key, value, &mut budget).ok()?;
        out.push(match id {
            Some(id) => format!("graphics state {} {} R: {said}", id.number, id.generation),
            None => format!("a graphics state: {said}"),
        });
    }
    (!out.is_empty()).then_some(out)
}

/// Every graphics state a resource dictionary of the file names, with its object where it is one. `None`
/// where a halftone states a function, which overrides a graphics state's.
fn graphics_states(document: &Document) -> Option<Vec<(Option<ObjectId>, Dictionary)>> {
    let mut out = Vec::new();
    let mut named = BTreeSet::new();
    for number in document.xref().object_numbers() {
        let object = document.get(document.defined_id(number));
        let mut states = Vec::new();
        if !states_in(document, &object, 0, &mut states) {
            return None;
        }
        for state in states {
            match state {
                Object::Reference(id) => {
                    let (id, held) = document.place_of(id);
                    if named.insert(id)
                        && let Some(held) = held.as_dict()
                    {
                        out.push((Some(id), held.clone()));
                    }
                }
                Object::Dictionary(held) => out.push((None, held)),
                _ => {}
            }
        }
    }
    Some(out)
}

/// The entries of every `/ExtGState` written in `object`; `false` where a halftone's function is.
fn states_in(document: &Document, object: &Object, depth: usize, out: &mut Vec<Object>) -> bool {
    if depth > MOST_DEPTH {
        return false;
    }
    let deeper = depth.saturating_add(1);
    match object {
        Object::Array(items) => items
            .iter()
            .all(|item| states_in(document, item, deeper, out)),
        Object::Dictionary(dict) => in_dictionary(document, dict, deeper, out),
        Object::Stream(stream) => in_dictionary(document, &stream.dict, deeper, out),
        _ => true,
    }
}

/// [`states_in`] one dictionary.
fn in_dictionary(
    document: &Document,
    dict: &Dictionary,
    depth: usize,
    out: &mut Vec<Object>,
) -> bool {
    let function = document.get_key(dict, "TransferFunction");
    let of_a_halftone = !function.is_null()
        && function
            .as_name()
            .is_none_or(|name| name.as_bytes() != b"Identity");
    if of_a_halftone {
        return false;
    }
    if let Some(states) = document.get_key(dict, "ExtGState").as_dict() {
        out.extend(states.iter().map(|(_, state)| state.clone()));
    }
    dict.iter()
        .all(|(_, value)| states_in(document, value, depth, out))
}

/// `at` and the objects it leaves, with no graphics state of a resource dictionary stating a function.
fn without_functions(
    document: &Document,
    mut at: BTreeMap<ObjectId, Object>,
) -> BTreeMap<ObjectId, Object> {
    let mut queue: VecDeque<ObjectId> = document
        .xref()
        .object_numbers()
        .map(|number| document.defined_id(number))
        .collect();
    let written: Vec<ObjectId> = at.keys().copied().collect();
    queue.extend(written);
    let mut states = BTreeSet::new();
    let mut seen = BTreeSet::new();
    while let Some(id) = queue.pop_front() {
        if !seen.insert(id) {
            continue;
        }
        let held = at.get(&id).cloned().unwrap_or_else(|| document.get(id));
        if let Some(cleared) = cleared(document, &held, 0, &mut states) {
            at.insert(id, cleared);
        }
    }
    for id in states {
        let held = at.get(&id).cloned().unwrap_or_else(|| document.get(id));
        if let Object::Dictionary(mut state) = held
            && forget(&mut state)
        {
            at.insert(id, Object::Dictionary(state));
        }
    }
    at
}

/// Takes the two entries out of a graphics state; whether it stated one.
fn forget(state: &mut Dictionary) -> bool {
    let first = state.remove("TR").is_some();
    state.remove("TR2").is_some() || first
}

/// `object` with every state written in an `/ExtGState` of it cleared, and the objects such an entry names
/// put in `states`; `None` where nothing in it changes.
fn cleared(
    document: &Document,
    object: &Object,
    depth: usize,
    states: &mut BTreeSet<ObjectId>,
) -> Option<Object> {
    if depth > MOST_DEPTH {
        return None;
    }
    let deeper = depth.saturating_add(1);
    match object {
        Object::Array(items) => {
            let mut changed = false;
            let written: Vec<Object> = items
                .iter()
                .map(|item| match cleared(document, item, deeper, states) {
                    Some(item) => {
                        changed = true;
                        item
                    }
                    None => item.clone(),
                })
                .collect();
            changed.then(|| Object::Array(written.into()))
        }
        Object::Dictionary(dict) => {
            cleared_dictionary(document, dict, deeper, states).map(Object::Dictionary)
        }
        Object::Stream(stream) => {
            cleared_dictionary(document, &stream.dict, deeper, states).map(|dict| {
                Object::Stream(Arc::new(Stream {
                    dict,
                    data: stream.data.clone(),
                    decryption_failed: stream.decryption_failed,
                }))
            })
        }
        _ => None,
    }
}

/// [`cleared`] for one dictionary. An `/ExtGState` that is an object of its own is written into the dictionary.
fn cleared_dictionary(
    document: &Document,
    dict: &Dictionary,
    depth: usize,
    states: &mut BTreeSet<ObjectId>,
) -> Option<Dictionary> {
    let mut out = dict.clone();
    let mut changed = false;
    for (key, value) in dict.iter() {
        if key.as_bytes() != b"ExtGState"
            && let Some(value) = cleared(document, value, depth, states)
        {
            out.insert(key.clone(), value);
            changed = true;
        }
    }
    if let Some(named) = document.get_key(dict, "ExtGState").as_dict() {
        let mut table = named.clone();
        let mut inline = false;
        for (key, state) in named.iter() {
            match state {
                Object::Reference(id) => {
                    states.insert(document.place_of(*id).0);
                }
                Object::Dictionary(state) => {
                    let mut state = state.clone();
                    if forget(&mut state) {
                        table.insert(key.clone(), Object::Dictionary(state));
                        inline = true;
                    }
                }
                _ => {}
            }
        }
        if inline {
            out.insert(Name::new(&b"ExtGState"[..]), Object::Dictionary(table));
            changed = true;
        }
    }
    changed.then_some(out)
}
