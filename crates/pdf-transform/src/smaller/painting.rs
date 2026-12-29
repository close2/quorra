//! A content stream read as the things it paints, in their order (ISO 32000-2 §8.2, §8.5).
//!
//! What draws a heavy page asks three things of its content: which instructions belong to paths,
//! which stretch of them has nothing else in between, and what a stretch may not hold. A path is
//! one [`Item`] here, from its first construction operator to its painting one, so a page of two
//! million instructions is a list of a few hundred thousand.

use std::collections::BTreeMap;

use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::{Document, Lexer, Token};

/// How deep forms are looked into; a form below that is taken for one that holds letters.
const MAX_FORM_DEPTH: usize = 8;

/// How deep the parts of a colour space are looked into.
const MAX_SPACE_DEPTH: usize = 4;

/// The operands of one instruction that are kept. §8.3.4's `cm` has six, and none this module
/// reads has more.
const MOST_NUMBERS: usize = 6;

/// Which parameter of the graphics state an instruction sets, so that a later one can be known to
/// replace it (§8.4.1's Table 51).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Setter {
    /// `w`, `J`, `j`, `M`, `d`, `ri` and `i`, each by its own first byte and length.
    Line([u8; 2]),
    /// `g`, `rg`, `k`, `cs`: the colour other than for strokes, with its space.
    Fill,
    /// `sc`, `scn`: that colour in the space it is in.
    FillWithin,
    /// `G`, `RG`, `K`, `CS`: the colour of strokes, with its space.
    Stroke,
    /// `SC`, `SCN`: that colour in the space it is in.
    StrokeWithin,
    /// `gs`: the parameters one dictionary names.
    Dictionary,
}

/// What one item is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Kind {
    /// A path from its construction to its painting operator.
    Path {
        /// Whether it leaves a mark: false for `n`.
        paints: bool,
        /// Whether it also narrows the clip (§8.5.4).
        clips: bool,
        /// Whether what it is painted with may not go into a picture ([`Bars`]).
        held: bool,
    },
    /// `sh`.
    Shading {
        /// See [`Kind::Path`].
        held: bool,
    },
    /// `Do` of a form that holds paths and shadings and nothing else.
    Form,
    /// `Do` of any other form.
    Mixed,
    /// An image: `Do` of one, or an inline one.
    Picture,
    /// A text-showing operator (§9.4.3).
    Show,
    /// `q`.
    Save,
    /// `Q`.
    Restore,
    /// `BT`.
    BeginText,
    /// `ET`.
    EndText,
    /// `BMC` or `BDC`.
    Mark {
        /// Whether it is optional content (§8.11.3.2).
        optional: bool,
    },
    /// `EMC`.
    Unmark {
        /// Whether what it closes is optional content.
        optional: bool,
    },
    /// `cm`, with its matrix.
    Matrix([f64; 6]),
    /// Something that sets one parameter of the graphics state.
    Set(Setter),
    /// `Tr`: the text rendering mode (§9.3.6).
    Mode(i64),
    /// The operators that move to where the next text is shown (§9.4.2).
    Move,
    /// Everything else, which leaves no mark.
    Other,
}

/// One item: where its first operand, its last operator and its end are in the content.
#[derive(Debug, Clone, Copy)]
pub(super) struct Item {
    /// The first byte.
    pub(super) start: usize,
    /// The first byte of its last operator.
    pub(super) operator: usize,
    /// The byte after it.
    pub(super) end: usize,
    /// What it is.
    pub(super) kind: Kind,
}

/// No partner: a `q` nothing closes.
pub(super) const ALONE: usize = usize::MAX;

/// What there is in a content that a picture cannot hold: it has one colour a dot, and no layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Bars {
    /// A mark in a spot colour: a `Separation` or `DeviceN` space naming a colourant that is not
    /// one of the four process ones (§8.6.6.4, §8.6.6.5).
    pub(super) spot: bool,
    /// A mark made with overprint in a way that keeps what is beneath it (§8.6.7).
    pub(super) overprint: bool,
    /// Optional content (§8.11.3).
    pub(super) optional: bool,
}

impl Bars {
    /// Whether there is any.
    pub(super) fn any(self) -> bool {
        self.spot || self.overprint || self.optional
    }

    /// Both.
    fn and(self, other: Self) -> Self {
        Self {
            spot: self.spot || other.spot,
            overprint: self.overprint || other.overprint,
            optional: self.optional || other.optional,
        }
    }
}

/// What a form a page places is, as far as drawing it is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct FormFacts {
    /// Whether it holds paths and shadings and nothing else that marks.
    pub(super) only_paths: bool,
    /// Whether text is shown in it, at any depth.
    pub(super) shows: bool,
    /// What of it may not go into a picture.
    pub(super) bars: Bars,
}

impl FormFacts {
    /// What is said of a form this program could not read: that it holds everything.
    const UNKNOWN: Self = Self {
        only_paths: false,
        shows: true,
        bars: Bars {
            spot: false,
            overprint: false,
            optional: false,
        },
    };
}

/// The forms of one document, each read once.
#[derive(Debug, Default)]
pub(super) struct Forms {
    /// By the object each is.
    known: BTreeMap<ObjectId, FormFacts>,
}

/// One content stream read.
#[derive(Debug, Clone)]
pub(super) struct Painting {
    /// What it holds, in order.
    pub(super) items: Vec<Item>,
    /// For each `q` and `BT` the item that closes it, or [`ALONE`].
    pub(super) partner: Vec<usize>,
    /// For each `q` and `BT` whether something other than paths is inside it.
    pub(super) divided: Vec<bool>,
    /// How many instructions it has.
    pub(super) instructions: usize,
    /// How many paths and shadings leave a mark.
    pub(super) paths: usize,
    /// What of it may not go into a picture, its forms included.
    pub(super) bars: Bars,
    /// Whether text becomes a clip (§9.3.6's modes 4 to 7).
    pub(super) clips_by_text: bool,
    /// Whether text is shown, forms included.
    pub(super) shows: bool,
    /// Whether an operator stands inside a path's construction that may not (§8.2's Figure 9).
    pub(super) irregular: bool,
    /// The forms placed that hold nothing but paths, by the name they have here.
    pub(super) forms: BTreeMap<Vec<u8>, ObjectId>,
}

impl Painting {
    /// The same with no mark held back: what the page would be if all of it could be drawn, which
    /// says how much of it is paths.
    pub(super) fn all_free(&self) -> Self {
        let mut free = self.clone();
        for item in &mut free.items {
            match &mut item.kind {
                Kind::Path { held, .. } | Kind::Shading { held } => *held = false,
                _ => {}
            }
        }
        free
    }
}

/// The ink one colour is painted with.
#[derive(Debug, Clone, Copy, Default)]
struct Ink {
    /// A colourant that is no process one.
    spot: bool,
    /// A space that names some process colourants and not all of them.
    part: bool,
    /// `DeviceCMYK` stated directly.
    cmyk: bool,
}

/// The parameters that decide whether a mark may go into a picture.
#[derive(Debug, Clone, Copy, Default)]
struct State {
    /// The colour of everything but strokes.
    fill: Ink,
    /// The colour of strokes.
    stroke: Ink,
    /// Table 57's `/op`.
    over_fill: bool,
    /// Table 57's `/OP`.
    over_stroke: bool,
    /// Table 57's `/OPM` is 1.
    nonzero: bool,
}

impl State {
    /// Whether a mark by `ink` overprints: §8.6.7 has it leave alone the colourants a
    /// `Separation` or `DeviceN` space does not name, and under a mode of 1 those `DeviceCMYK`
    /// states as zero. A colour that states all four paints all four.
    fn overprints(self, ink: Ink, over: bool) -> bool {
        over && (ink.spot || ink.part || (ink.cmyk && self.nonzero))
    }
}

/// Reads `content`, whose names `resources` answers.
pub(super) fn read(
    document: &Document,
    content: &[u8],
    resources: &Dictionary,
    forms: &mut Forms,
) -> Painting {
    read_at(document, content, resources, forms, 0)
}

/// [`read`], `depth` forms down.
fn read_at(
    document: &Document,
    content: &[u8],
    resources: &Dictionary,
    forms: &mut Forms,
    depth: usize,
) -> Painting {
    let mut reader = Reader {
        document,
        resources,
        forms,
        depth,
        inks: BTreeMap::new(),
        state: State::default(),
        saved: Vec::new(),
        open: Vec::new(),
        marks: Vec::new(),
        path: None,
        clips: false,
        painting: Painting {
            items: Vec::new(),
            partner: Vec::new(),
            divided: Vec::new(),
            instructions: 0,
            paths: 0,
            bars: Bars::default(),
            clips_by_text: false,
            shows: false,
            irregular: false,
            forms: BTreeMap::new(),
        },
    };
    reader.run(content);
    reader.painting
}

/// The operands of the instruction being read.
#[derive(Default)]
struct Operands {
    /// Where the first is.
    start: Option<usize>,
    /// The numbers outside any array or dictionary.
    numbers: Vec<f64>,
    /// The first name.
    first: Option<Vec<u8>>,
    /// The last name outside any array or dictionary.
    last: Option<Vec<u8>>,
    /// How many arrays and dictionaries are open.
    depth: usize,
}

/// The walk over one content stream.
struct Reader<'a> {
    /// The document.
    document: &'a Document,
    /// What answers the content's names.
    resources: &'a Dictionary,
    /// The forms read so far.
    forms: &'a mut Forms,
    /// How many forms down this content is.
    depth: usize,
    /// The colour spaces read so far.
    inks: BTreeMap<Vec<u8>, Ink>,
    /// The parameters now.
    state: State,
    /// Those a `Q` brings back.
    saved: Vec<State>,
    /// The `q` and `BT` items not closed yet.
    open: Vec<usize>,
    /// The marked-content sequences open: whether each is optional content.
    marks: Vec<bool>,
    /// Where the path being constructed began.
    path: Option<usize>,
    /// Whether `W` or `W*` stands in it.
    clips: bool,
    /// What is read.
    painting: Painting,
}

impl Reader<'_> {
    /// Reads the whole.
    fn run(&mut self, content: &[u8]) {
        let mut lexer = Lexer::new(content);
        let mut operands = Operands::default();
        loop {
            lexer.skip_whitespace();
            let at = lexer.position();
            let Some(token) = lexer.next_token() else {
                break;
            };
            let word = match token {
                Token::Keyword(word @ (b"true" | b"false" | b"null")) => {
                    operands.start.get_or_insert(at);
                    let _ = word;
                    continue;
                }
                Token::Keyword(word) => word,
                operand => {
                    operands.start.get_or_insert(at);
                    take_operand(&mut operands, operand);
                    continue;
                }
            };
            self.painting.instructions = self.painting.instructions.saturating_add(1);
            let mut end = lexer.position();
            if word == b"BI" {
                let scan = pdf_model::inline_image::scan(
                    self.document,
                    content,
                    end,
                    self.resources,
                    true,
                );
                end = scan.resume.max(end);
                lexer.seek(end);
            }
            // not a repair: an instruction without operands begins at its operator.
            let start = operands.start.unwrap_or(at);
            self.instruction(word, &operands, (start, at, end));
            operands = Operands::default();
        }
    }

    /// One instruction.
    fn instruction(&mut self, word: &[u8], operands: &Operands, at: (usize, usize, usize)) {
        let (start, operator, end) = at;
        match word {
            b"m" | b"l" | b"c" | b"v" | b"y" | b"h" | b"re" => {
                self.path.get_or_insert(start);
                return;
            }
            b"W" | b"W*" => {
                self.path.get_or_insert(start);
                self.clips = true;
                return;
            }
            _ => {}
        }
        let painted = painting_operator(word);
        if painted.is_none() && self.path.take().is_some() {
            // The construction is left out of the items, so nothing may rest on this reading.
            self.painting.irregular = true;
            self.clips = false;
        }
        let kind = if let Some((fills, strokes)) = painted {
            let start = self.path.take().unwrap_or(start);
            let clips = std::mem::take(&mut self.clips);
            let held = self.held(fills, strokes);
            let paints = fills || strokes;
            self.painting.paths = self.painting.paths.saturating_add(usize::from(paints));
            self.push(
                (start, operator, end),
                Kind::Path {
                    paints,
                    clips,
                    held,
                },
            );
            return;
        } else {
            self.kind_of(word, operands)
        };
        self.push(at, kind);
    }

    /// Whether a mark that fills or strokes may not go into a picture, told to the whole.
    fn held(&mut self, fills: bool, strokes: bool) -> bool {
        let state = self.state;
        let spot = (fills && state.fill.spot) || (strokes && state.stroke.spot);
        let over = (fills && state.overprints(state.fill, state.over_fill))
            || (strokes && state.overprints(state.stroke, state.over_stroke));
        self.painting.bars.spot |= spot;
        self.painting.bars.overprint |= over;
        spot || over
    }

    /// What an instruction that is no part of a path is.
    fn kind_of(&mut self, word: &[u8], operands: &Operands) -> Kind {
        let line = |word: &[u8]| {
            Kind::Set(Setter::Line([
                word.first().copied().unwrap_or(0),
                word.get(1).copied().unwrap_or(0),
            ]))
        };
        match word {
            b"q" => {
                self.saved.push(self.state);
                Kind::Save
            }
            b"Q" => match self.saved.pop() {
                Some(state) => {
                    self.state = state;
                    Kind::Restore
                }
                // §8.4.2 has them balanced; one that closes nothing does nothing.
                None => Kind::Other,
            },
            b"cm" => {
                <[f64; 6]>::try_from(operands.numbers.as_slice()).map_or(Kind::Other, Kind::Matrix)
            }
            b"BT" => Kind::BeginText,
            b"ET" => Kind::EndText,
            b"Tj" | b"TJ" | b"'" | b"\"" => {
                self.painting.shows = true;
                Kind::Show
            }
            b"Td" | b"TD" | b"Tm" | b"T*" => Kind::Move,
            b"Tr" => {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a mode is 0 to 7, and a saturated cast is still none of them"
                )]
                let mode = operands.numbers.first().map_or(0, |mode| *mode as i64);
                self.painting.clips_by_text |= mode >= 4;
                Kind::Mode(mode)
            }
            b"w" | b"J" | b"j" | b"M" | b"d" | b"ri" | b"i" => line(word),
            b"g" | b"rg" | b"k" => {
                self.state.fill = Ink {
                    cmyk: word == b"k",
                    ..Ink::default()
                };
                Kind::Set(Setter::Fill)
            }
            b"G" | b"RG" | b"K" => {
                self.state.stroke = Ink {
                    cmyk: word == b"K",
                    ..Ink::default()
                };
                Kind::Set(Setter::Stroke)
            }
            b"cs" => {
                self.state.fill = self.ink_named(operands);
                Kind::Set(Setter::Fill)
            }
            b"CS" => {
                self.state.stroke = self.ink_named(operands);
                Kind::Set(Setter::Stroke)
            }
            b"sc" | b"scn" => {
                if let Some(pattern) = &operands.last {
                    self.state.fill = self.ink_of_pattern(pattern);
                }
                Kind::Set(Setter::FillWithin)
            }
            b"SC" | b"SCN" => {
                if let Some(pattern) = &operands.last {
                    self.state.stroke = self.ink_of_pattern(pattern);
                }
                Kind::Set(Setter::StrokeWithin)
            }
            b"gs" => {
                self.parameters(operands);
                Kind::Set(Setter::Dictionary)
            }
            b"sh" => self.shading(operands),
            b"BI" => Kind::Picture,
            b"Do" => self.external(operands),
            b"BMC" | b"BDC" => {
                let optional = operands.first.as_deref() == Some(b"OC");
                self.painting.bars.optional |= optional;
                self.marks.push(optional);
                Kind::Mark { optional }
            }
            b"EMC" => match self.marks.pop() {
                Some(optional) => Kind::Unmark { optional },
                None => Kind::Other,
            },
            _ => Kind::Other,
        }
    }

    /// Files one item, and tells what it stands in whether it divides a run.
    fn push(&mut self, at: (usize, usize, usize), kind: Kind) {
        let index = self.painting.items.len();
        self.painting.items.push(Item {
            start: at.0,
            operator: at.1,
            end: at.2,
            kind,
        });
        self.painting.partner.push(ALONE);
        self.painting.divided.push(false);
        match kind {
            Kind::Save | Kind::BeginText => self.open.push(index),
            Kind::Restore | Kind::EndText => {
                // A `q` inside a text object, or a `BT` left open, is closed by nothing.
                let wanted = if kind == Kind::Restore {
                    Kind::Save
                } else {
                    Kind::BeginText
                };
                let same = |open: &usize| {
                    self.painting
                        .items
                        .get(*open)
                        .is_some_and(|item| item.kind == wanted)
                };
                if let Some(place) = self.open.iter().rposition(same) {
                    if let Some(opened) = self.open.get(place).copied()
                        && let Some(partner) = self.painting.partner.get_mut(opened)
                    {
                        *partner = index;
                    }
                    self.open.truncate(place);
                }
            }
            _ => {}
        }
        if divides(kind) {
            for open in &self.open {
                if let Some(divided) = self.painting.divided.get_mut(*open) {
                    *divided = true;
                }
            }
        }
    }

    /// One entry of one category of the resources.
    fn resource(&self, category: &str, name: &[u8]) -> Object {
        let entries = self.document.get_key(self.resources, category);
        entries.as_dict().map_or(Object::Null, |entries| {
            self.document.get_key_by_name(entries, &Name::new(name))
        })
    }

    /// The ink of the space `cs` names.
    fn ink_named(&mut self, operands: &Operands) -> Ink {
        let Some(name) = &operands.last else {
            return Ink::default();
        };
        if let Some(known) = self.inks.get(name) {
            return *known;
        }
        let ink = if name == b"DeviceCMYK" {
            Ink {
                cmyk: true,
                ..Ink::default()
            }
        } else {
            ink_of(self.document, &self.resource("ColorSpace", name), 0)
        };
        self.inks.insert(name.clone(), ink);
        ink
    }

    /// The ink of what a pattern paints: its shading's space, or any its cell could name.
    fn ink_of_pattern(&self, name: &[u8]) -> Ink {
        let pattern = self.resource("Pattern", name);
        let Some(dict) = dictionary_of(&pattern) else {
            return Ink::default();
        };
        let shading = self.document.get_key(dict, "Shading");
        if let Some(shading) = dictionary_of(&shading) {
            return ink_of(
                self.document,
                &self.document.get_key(shading, "ColorSpace"),
                0,
            );
        }
        let resources = self.document.get_key(dict, "Resources");
        let spaces = resources.as_dict().map_or(Object::Null, |held| {
            self.document.get_key(held, "ColorSpace")
        });
        let mut ink = Ink::default();
        for (_, space) in spaces.as_dict().into_iter().flat_map(Dictionary::iter) {
            let one = ink_of(self.document, &self.document.resolve(space), 0);
            ink.spot |= one.spot;
            ink.part |= one.part;
        }
        ink
    }

    /// `gs`: Table 57's three entries on overprint. A dictionary stating `/OP` alone states both.
    fn parameters(&mut self, operands: &Operands) {
        let Some(name) = &operands.last else {
            return;
        };
        let held = self.resource("ExtGState", name);
        let Some(dict) = held.as_dict() else {
            return;
        };
        let stated = |key: &str| match self.document.get_key(dict, key) {
            Object::Boolean(value) => Some(value),
            _ => None,
        };
        let (strokes, others) = (stated("OP"), stated("op"));
        if let Some(value) = strokes {
            self.state.over_stroke = value;
        }
        if let Some(value) = others.or(strokes) {
            self.state.over_fill = value;
        }
        if let Some(mode) = self.document.integer_key(dict, "OPM") {
            self.state.nonzero = mode == 1;
        }
    }

    /// `sh`, painted in the space its dictionary states.
    fn shading(&mut self, operands: &Operands) -> Kind {
        self.painting.paths = self.painting.paths.saturating_add(1);
        let shading = operands
            .last
            .as_ref()
            .map_or(Object::Null, |name| self.resource("Shading", name));
        let ink = dictionary_of(&shading).map_or_else(Ink::default, |dict| {
            ink_of(self.document, &self.document.get_key(dict, "ColorSpace"), 0)
        });
        let over = self.state.overprints(ink, self.state.over_fill);
        self.painting.bars.spot |= ink.spot;
        self.painting.bars.overprint |= over;
        Kind::Shading {
            held: ink.spot || over,
        }
    }

    /// `Do`.
    fn external(&mut self, operands: &Operands) -> Kind {
        let Some(name) = operands.last.clone() else {
            return Kind::Other;
        };
        let entries = self.document.get_key(self.resources, "XObject");
        let stated = entries
            .as_dict()
            .and_then(|entries| entries.get_by_name(&Name::new(name.as_slice())))
            .cloned();
        let Some(stated) = stated else {
            return Kind::Other;
        };
        let object = self.document.resolve(&stated);
        let Some(stream) = object.as_stream() else {
            return Kind::Other;
        };
        let subtype = self.document.get_key(&stream.dict, "Subtype");
        let optional = stream.dict.get("OC").is_some();
        self.painting.bars.optional |= optional;
        if subtype.as_name().map(Name::as_bytes) != Some(b"Form") {
            return Kind::Picture;
        }
        let id = stated.as_reference().map(|id| self.document.place_of(id).0);
        let facts = self.facts_of(id, stream);
        self.painting.bars = self.painting.bars.and(facts.bars);
        self.painting.shows |= facts.shows;
        // A form paints with the colour in force where it states none (§8.10.1).
        let inherits = self.held(true, true);
        let plain = facts.only_paths && !(optional || facts.bars.any() || inherits);
        match id {
            Some(id) if plain => {
                self.painting.paths = self.painting.paths.saturating_add(1);
                self.painting.forms.insert(name, id);
                Kind::Form
            }
            _ => Kind::Mixed,
        }
    }

    /// What a form is, read once however often it is placed.
    fn facts_of(&mut self, id: Option<ObjectId>, stream: &Stream) -> FormFacts {
        if let Some(known) = id.and_then(|id| self.forms.known.get(&id)) {
            return *known;
        }
        // While it is being read it is unknown, which ends a form that places itself.
        if let Some(id) = id {
            self.forms.known.insert(id, FormFacts::UNKNOWN);
        }
        let facts = self.read_form(stream);
        if let Some(id) = id {
            self.forms.known.insert(id, facts);
        }
        facts
    }

    /// Reads a form's own content.
    fn read_form(&mut self, stream: &Stream) -> FormFacts {
        if self.depth >= MAX_FORM_DEPTH {
            return FormFacts::UNKNOWN;
        }
        let Ok(content) = self.document.decoded_stream_data_reported(stream) else {
            return FormFacts::UNKNOWN;
        };
        let own = self.document.get_key(&stream.dict, "Resources");
        // Table 93: a form without resources has its names looked up in the page's.
        let resources = own.as_dict().unwrap_or(self.resources);
        let within = read_at(
            self.document,
            &content.data,
            resources,
            self.forms,
            self.depth.saturating_add(1),
        );
        let other = within
            .items
            .iter()
            .any(|item| matches!(item.kind, Kind::Picture | Kind::Mixed | Kind::Show));
        FormFacts {
            only_paths: !other && !within.irregular,
            shows: within.shows,
            bars: within.bars,
        }
    }
}

/// Takes one operand.
fn take_operand(operands: &mut Operands, token: Token<'_>) {
    match token {
        Token::ArrayOpen | Token::DictOpen => operands.depth = operands.depth.saturating_add(1),
        Token::ArrayClose | Token::DictClose => operands.depth = operands.depth.saturating_sub(1),
        _ if operands.depth > 0 => {}
        Token::Integer(value) => {
            #[expect(
                clippy::cast_precision_loss,
                reason = "a matrix entry or a mode, and no page is 2^53 units wide"
            )]
            push_number(operands, value as f64);
        }
        Token::Real(value) => push_number(operands, value),
        Token::Name(name) => {
            if operands.first.is_none() {
                operands.first = Some(name.clone());
            }
            operands.last = Some(name);
        }
        _ => {}
    }
}

/// Keeps one number, while there is an operator that could take it.
fn push_number(operands: &mut Operands, value: f64) {
    if operands.numbers.len() < MOST_NUMBERS {
        operands.numbers.push(value);
    }
}

/// Whether a path-painting operator fills, and whether it strokes; `None` for any other operator.
fn painting_operator(word: &[u8]) -> Option<(bool, bool)> {
    match word {
        b"S" | b"s" => Some((false, true)),
        b"f" | b"F" | b"f*" => Some((true, false)),
        b"B" | b"B*" | b"b" | b"b*" => Some((true, true)),
        b"n" => Some((false, false)),
        _ => None,
    }
}

/// Whether an item ends a run of paths: something else that marks, a mark that may not go into a
/// picture, or an edge of optional content.
pub(super) fn divides(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Path { held: true, .. }
            | Kind::Shading { held: true }
            | Kind::Mixed
            | Kind::Picture
            | Kind::Show
            | Kind::Mark { optional: true }
            | Kind::Unmark { optional: true }
    )
}

/// The dictionary of a dictionary or a stream.
fn dictionary_of(object: &Object) -> Option<&Dictionary> {
    object
        .as_dict()
        .or_else(|| object.as_stream().map(|stream| &stream.dict))
}

/// What a colour space paints with.
fn ink_of(document: &Document, space: &Object, depth: usize) -> Ink {
    if let Some(name) = space.as_name() {
        return Ink {
            cmyk: name.as_bytes() == b"DeviceCMYK",
            ..Ink::default()
        };
    }
    let Some(parts) = space.as_array().filter(|_| depth < MAX_SPACE_DEPTH) else {
        return Ink::default();
    };
    let part = |at: usize| {
        parts
            .get(at)
            .map_or(Object::Null, |part| document.resolve(part))
    };
    let family = part(0);
    match family.as_name().map(Name::as_bytes) {
        Some(b"Separation") => ink_naming(&[part(1)]),
        Some(b"DeviceN") => {
            let names: Vec<Object> = part(1)
                .as_array()
                .unwrap_or_default()
                .iter()
                .map(|name| document.resolve(name))
                .collect();
            ink_naming(&names)
        }
        Some(b"Indexed" | b"Pattern") => ink_of(document, &part(1), depth.saturating_add(1)),
        _ => Ink::default(),
    }
}

/// The ink of a space that names these colourants.
fn ink_naming(names: &[Object]) -> Ink {
    let mut process = 0usize;
    let mut spot = false;
    for name in names {
        match name.as_name().map(Name::as_bytes) {
            Some(b"Cyan" | b"Magenta" | b"Yellow" | b"Black") => {
                process = process.saturating_add(1);
            }
            Some(b"None") => {}
            _ => spot = true,
        }
    }
    Ink {
        spot,
        part: process < 4,
        cmyk: false,
    }
}
