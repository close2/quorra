//! ISO 19005-2 section 6.1.13's bound on nesting `q` and `Q`, met by moving what is nested too deep into
//! a form `XObject` of its own (ADR 10629).
//!
//! # Why this draws the same
//!
//! `TechNote 0010` A004 reads the bound of each content stream by itself: what a form nests is not added to
//! the depth it is painted at. ISO 32000-2 §8.10.1 says what `Do` does with a form: it saves the graphics
//! state, concatenates `/Matrix`, clips to `/BBox`, paints the form's content and restores the state. The
//! content moved here begins with a `q` and ends with its `Q`, so it saved and restored the state
//! already; the form states no `/Matrix`, so nothing is concatenated; it states no `/Group`, so nothing
//! is composited apart; and its `/BBox` ([`REACH`]) is past anything a page of this part holds. Every other
//! state — colour, font, clip — is the one the form is painted in, as it was the one the content
//! stood in.
//!
//! # What stays where it is
//!
//! Content nested too deep that holds half of a marked-content sequence or of a text object, that the
//! structure tree reaches by its `/MCID` (§14.7.5.2 has an identifier of a form's content name the
//! form as well), or in one of several streams a page reads as one: moving any of these would say
//! something else. The row then keeps the answer it had, a picture of the page where the profile takes one.
//!
//! The file with the forms is written in memory and converted in the source's place, as a font drawn
//! again is (`super::redrawn`), so that every other rewrite finds the forms' resources as it finds a
//! page's.

use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::survey::Survey;
use pdf_model::Pages;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::{Document, Lexer, Token};

use super::content_edits::{Edit, applied};
use super::hexadecimal;
use super::prepare::Spare;

/// The requirement this answers.
pub(super) const ROW: &str = "implementation-limits/graphics-state-nesting";

/// ISO 19005-2 section 6.1.13's deepest nesting.
const DEEPEST: usize = 28;

/// How far a form's `/BBox` reaches from its origin: ISO 19005-2 section 6.1.13 has no page past 14 400
/// units, and this leaves a scale of one in sixty thousand between a page's units and the form's.
const REACH: i64 = 1_000_000_000;

/// The most references followed from one to the next, which ends a cycle of them.
const MOST_REFERENCES: usize = 32;

/// How many forms one file is given. A stream nested past the bound more often keeps the row's refusal.
const MOST_FORMS: usize = 4096;

/// The beginning of a form's resource name: a third-class name of ISO 32000-2 Annex E.
const NAMED: &str = "XXDeep";

/// The file with its deepest content in forms.
pub(super) struct Unnested {
    /// The file converted in the source's place.
    pub(super) document: Document,
    /// How many forms were made.
    forms: usize,
    /// How many content streams they were taken out of.
    streams: usize,
}

impl Unnested {
    /// What was done, for the report and the file's history.
    pub(super) fn sentence(&self) -> String {
        format!(
            "what {} content stream(s) nested past 28 q operators stands in {} form XObject(s) of its own, \
             painted where it stood (ISO 19005-2 section 6.1.13)",
            self.streams, self.forms
        )
    }
}

/// What is written for the file.
struct Forms<'a> {
    /// The source.
    document: &'a Document,
    /// Whether the document has a structure tree, which reaches content by its identifiers.
    tagged: bool,
    /// The numbers of the forms.
    spare: Spare,
    /// Every object changed or added.
    at: BTreeMap<ObjectId, Object>,
    /// How many forms were made.
    made: usize,
}

/// `document` with every content stream it can answer brought within the bound, or `None` where it can answer
/// none, or no second file can be written.
pub(super) fn unnested(document: &Document) -> Option<Unnested> {
    let pages = Pages::new(document);
    let survey = Survey::of(document);
    // A stream two pages read stands under the resources of both.
    let mut read_by: BTreeMap<ObjectId, Vec<ObjectId>> = BTreeMap::new();
    let mut apart: BTreeSet<ObjectId> = BTreeSet::new();
    for page in pages.every().into_iter().flatten() {
        let contents = hexadecimal::contents_of(document, &page.dict);
        for stream in contents.iter().map(|stream| ending(document, *stream)) {
            match page.id.map(|id| ending(document, id)) {
                Some(id) if contents.len() == 1 => read_by.entry(stream).or_default().push(id),
                _ => {
                    apart.insert(stream);
                }
            }
        }
    }
    let mut forms = Forms {
        document,
        tagged: document
            .catalog()
            .is_ok_and(|catalog| catalog.get("StructTreeRoot").is_some()),
        spare: Spare::of(document),
        at: BTreeMap::new(),
        made: 0,
    };
    let mut streams = 0_usize;
    for (id, resources) in hexadecimal::streams(document, &pages, Some(&survey)) {
        let id = ending(document, id);
        if apart.contains(&id) {
            continue;
        }
        let holder = match read_by.get(&id).map(Vec::as_slice) {
            Some([page]) => Some(*page),
            Some(_) => continue,
            None => None,
        };
        if forms.stream(id, holder, resources).is_some() {
            streams = streams.saturating_add(1);
        }
    }
    if streams == 0 {
        return None;
    }
    Some(Unnested {
        document: super::as_drawn::second_file(document, &forms.at)?,
        forms: forms.made,
        streams,
    })
}

/// The object at the end of the references that begin at `id`, so that a stream named through another
/// reference is written where it stands and not over the reference.
fn ending(document: &Document, id: ObjectId) -> ObjectId {
    let mut at = id;
    for _ in 0..MOST_REFERENCES {
        match document.get(at) {
            Object::Reference(next) => at = next,
            _ => break,
        }
    }
    at
}

impl Forms<'_> {
    /// Brings the stream `id` within the bound, its resources stated by the page `holder` or by itself.
    /// `None`, with nothing written, where it is within it already or cannot be brought.
    fn stream(
        &mut self,
        id: ObjectId,
        holder: Option<ObjectId>,
        resources: Dictionary,
    ) -> Option<()> {
        let object = self.document.get(id);
        let stream = object.as_stream()?;
        let data = self.document.decoded_stream_data(stream)?;
        if holder.is_none() && stream.dict.get("Resources").is_none() {
            return None;
        }
        let segments = self.too_deep(&data, &resources)?;
        if segments.is_empty() {
            return None;
        }
        let mut written = Vec::new();
        let (content, resources) = self.moved(&data, &segments, resources, &mut written, 0)?;
        let mut stated = hexadecimal::repaired(stream, &content)?;
        if holder.is_none() {
            let replacement = stated.as_stream()?;
            let mut dict = replacement.dict.clone();
            dict.insert(
                Name::new(&b"Resources"[..]),
                Object::Dictionary(resources.clone()),
            );
            stated = Object::Stream(std::sync::Arc::new(Stream {
                dict,
                data: replacement.data.clone(),
                decryption_failed: false,
            }));
        }
        if let Some(page) = holder {
            let mut dict = match self.at.get(&page) {
                Some(changed) => changed.as_dict()?.clone(),
                None => self.document.get(page).as_dict()?.clone(),
            };
            dict.insert(Name::new(&b"Resources"[..]), Object::Dictionary(resources));
            self.at.insert(page, Object::Dictionary(dict));
        }
        self.made = self.made.saturating_add(written.len());
        self.at.insert(id, stated);
        self.at.extend(written);
        Some(())
    }

    /// `data` with each of `segments` painted from a form, and the resources that name the forms. What a
    /// form itself nests too deep goes into forms of its own.
    fn moved(
        &mut self,
        data: &[u8],
        segments: &[(usize, usize)],
        resources: Dictionary,
        written: &mut Vec<(ObjectId, Object)>,
        depth: usize,
    ) -> Option<(Vec<u8>, Dictionary)> {
        if depth > DEEPEST {
            return None;
        }
        let mut named = match self.document.get_key(&resources, "XObject") {
            Object::Dictionary(named) => named,
            Object::Null => Dictionary::new(),
            _ => return None,
        };
        let mut edits = Vec::new();
        let mut number = 0_usize;
        for (start, end) in segments {
            if self.made.saturating_add(written.len()) >= MOST_FORMS {
                return None;
            }
            let inner = data.get(*start..*end)?;
            let deeper = self.too_deep(inner, &resources)?;
            let (content, own) = if deeper.is_empty() {
                (inner.to_vec(), resources.clone())
            } else {
                self.moved(
                    inner,
                    &deeper,
                    resources.clone(),
                    written,
                    depth.saturating_add(1),
                )?
            };
            let name = loop {
                number = number.saturating_add(1);
                let name = format!("{NAMED}{number}");
                if named.get(&name).is_none() {
                    break name;
                }
            };
            let id = self.spare.take(self.document)?;
            written.push((id, form(own, content)));
            named.insert(Name::new(name.as_bytes()), Object::Reference(id));
            edits.push(Edit {
                start: *start,
                end: *end,
                with: format!("/{name} Do").into_bytes(),
            });
        }
        let mut resources = resources;
        resources.insert(Name::new(&b"XObject"[..]), Object::Dictionary(named));
        Some((applied(data, &edits), resources))
    }

    /// The spans of `data` nested past the bound, each from its `q` to the `Q` of it or to the end of the
    /// stream; `None` where one of them does not stand by itself.
    fn too_deep(&self, data: &[u8], resources: &Dictionary) -> Option<Vec<(usize, usize)>> {
        let mut lexer = Lexer::new(data);
        let mut out = Vec::new();
        let mut nested = 0_usize;
        let mut marked = 0_usize;
        let mut in_text = false;
        // The span being read: where it began, and how many marked sequences were open.
        let mut open: Option<(usize, usize)> = None;
        loop {
            lexer.skip_whitespace();
            let start = lexer.position();
            let Some(token) = lexer.next_token() else {
                break;
            };
            match token {
                Token::Keyword(b"BI") => {
                    let scan = pdf_model::inline_image::scan(
                        self.document,
                        data,
                        lexer.position(),
                        resources,
                        true,
                    );
                    lexer.seek(scan.resume);
                }
                Token::Keyword(b"q") => {
                    if nested == DEEPEST {
                        if in_text {
                            return None;
                        }
                        open = Some((start, marked));
                    }
                    nested = nested.saturating_add(1);
                }
                Token::Keyword(b"Q") => {
                    nested = nested.saturating_sub(1);
                    if nested == DEEPEST
                        && let Some((from, marks)) = open.take()
                    {
                        if in_text || marks != marked {
                            return None;
                        }
                        out.push((from, lexer.position()));
                    }
                }
                Token::Keyword(b"BT") => in_text = true,
                Token::Keyword(b"ET") => in_text = false,
                Token::Keyword(b"BDC" | b"BMC") => {
                    if self.tagged && open.is_some() {
                        return None;
                    }
                    marked = marked.saturating_add(1);
                }
                Token::Keyword(b"EMC") => {
                    marked = marked.saturating_sub(1);
                    if open.is_some_and(|(_, marks)| marked < marks) {
                        return None;
                    }
                }
                _ => {}
            }
        }
        if let Some((from, marks)) = open {
            // The end of a stream restores what it left saved, and so does the form's.
            if in_text || marks != marked {
                return None;
            }
            out.push((from, data.len()));
        }
        Some(out)
    }
}

/// A form of `content` under `resources`.
fn form(resources: Dictionary, content: Vec<u8>) -> Object {
    let mut dict = Dictionary::new();
    let name = |text: &str| Name::new(text.as_bytes());
    dict.insert(name("Type"), Object::Name(name("XObject")));
    dict.insert(name("Subtype"), Object::Name(name("Form")));
    dict.insert(
        name("BBox"),
        Object::Array(
            [-REACH, -REACH, REACH, REACH]
                .into_iter()
                .map(Object::Integer)
                .collect(),
        ),
    );
    dict.insert(name("Resources"), Object::Dictionary(resources));
    Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: content.into(),
        decryption_failed: false,
    }))
}
