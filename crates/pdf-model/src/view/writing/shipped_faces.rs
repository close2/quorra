//! The shipped face embedded as the program of a filled field's unembedded `/DA` font, so that a
//! save keeps a document's PDF/UA claim (`doc/questions/A2096`, ADR 5118).
//!
//! ISO 32000-2 §12.7.4.3 builds a field's appearance from the font its `/DA` names in `/DR`: "\[t]he
//! resource dictionary ( Resources ) shall be created using resources from the interactive form
//! dictionary's DR entry". Where that font embeds no program — one of §9.6.2.2's fourteen stated
//! by name alone, another simple font stated without a descriptor, or one whose descriptor names
//! no program — the value is drawn from the face this program ships, and ISO 14289-1 section
//! 7.21.4.1 wants every font used for rendering embedded. So the appearance's own resources name a
//! **new font object beside the producer's**: the producer's dictionary, with the descriptor,
//! widths and encoding [`pdf_font::shipped_program::for_an_unembedded_font`] states, and the face
//! it draws embedded — unmodified where the producer's widths are the face's (ADRs 5118, 5149),
//! and otherwise a copy fitted to them and renamed as this program's own (`doc/questions/A2116`,
//! ADR 5341). The producer's font object is not touched, so every other appearance that names it
//! is as it was, and the producer's bytes stay in the file under §7.5.6's update. Where the
//! viewer drew the font from a face of this machine's, that face is the one embedded, where its
//! `OS/2` `fsType` permits (ADR 5493).

use std::collections::{BTreeMap, BTreeSet};

use pdf_font::shipped_program::{NotEmbedded, ShippedProgram, for_an_unembedded_font};
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::{Document, Lexer, Token};

use super::Update;

/// The font objects one save writes around the shipped face, so that a font shown by many fields
/// is written once and a face's program once per file.
///
/// **A program is a function of the codes its text shows** — which glyphs' advances are restated,
/// and whether any is — so a font is written for the codes of every appearance that names it, after
/// the last of them is built ([`Update::write_shipped_fonts`], ADR 9530).
#[derive(Default)]
pub(super) struct ShippedFaces {
    /// The fonts standing beside each producer's font, by the producer's object, or for a font
    /// held directly in a resource dictionary by its dictionary as `Debug` prints it. More than one
    /// only where no one program can show the text of both: one program states one advance per
    /// glyph, and two codes may reach one glyph at two widths.
    fonts: BTreeMap<Source, Vec<ShippedFont>>,
}

/// One font this save writes beside a producer's.
struct ShippedFont {
    /// The font object's number, which the appearances name before it is written.
    id: ObjectId,
    /// The producer's dictionary, whose entries it keeps.
    producers: Dictionary,
    /// Every code an appearance shows in it.
    codes: BTreeSet<u8>,
    /// The program for exactly those codes.
    program: ShippedProgram,
}

impl ShippedFaces {
    /// Whether `id` is a font object this update writes around the shipped face — embedded, though
    /// its descriptor is an object of this update the document cannot resolve.
    pub(super) fn wrote(&self, id: ObjectId) -> bool {
        self.fonts.values().flatten().any(|font| font.id == id)
    }
}

/// Which producer's font a written font stands beside.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Source {
    /// A font the resources name by reference.
    Object(ObjectId),
    /// A font dictionary held directly.
    Direct(String),
}

/// The single-byte codes a content stream shows in each font, by the resource name `Tf` selected
/// it with: the strings operand to Table 107's four string-showing operators, `TJ`'s array among
/// them.
pub(super) fn shown_codes(content: &[u8]) -> BTreeMap<Vec<u8>, BTreeSet<u8>> {
    let mut lexer = Lexer::new(content);
    let mut last_name: Option<Vec<u8>> = None;
    let mut selected: Option<Vec<u8>> = None;
    let mut strings: Vec<Vec<u8>> = Vec::new();
    let mut shown: BTreeMap<Vec<u8>, BTreeSet<u8>> = BTreeMap::new();
    while let Some(token) = lexer.next_token() {
        match token {
            Token::Name(name) => last_name = Some(name),
            Token::String(bytes) => strings.push(bytes),
            Token::Keyword(word) => {
                match word {
                    b"Tf" => selected = last_name.take(),
                    b"Tj" | b"TJ" | b"'" | b"\"" => {
                        if let Some(font) = &selected {
                            shown
                                .entry(font.clone())
                                .or_default()
                                .extend(strings.iter().flatten().copied());
                        }
                    }
                    _ => {}
                }
                last_name = None;
                strings.clear();
            }
            _ => {}
        }
    }
    shown
}

impl Update {
    /// `stream` with each unembedded simple font it shows text in replaced, in its own
    /// resources, by a font object embedding the face the viewer drew it from.
    ///
    /// A font [`pdf_font::shipped_program::for_an_unembedded_font`] refuses — one drawn from a
    /// machine's face whose licence forbids embedding it, or one whose widths are not those of a
    /// face it can fit — is left as the producer named it, and the caller's check then names the
    /// claim's loss (ADR 4989); the answer's second half says whether a licence was the reason, so
    /// the loss can say so (ADR 5493).
    pub(super) fn embed_shipped_faces(
        &mut self,
        document: &Document,
        stream: Object,
    ) -> (Object, bool) {
        let Object::Stream(written) = &stream else {
            return (stream, false);
        };
        let Some(Object::Dictionary(mut resources)) = written.dict.get("Resources").cloned() else {
            return (stream, false);
        };
        let fonts_entry = resources.get("Font").cloned();
        let Some(Object::Dictionary(mut fonts)) = self.resolved(document, fonts_entry.as_ref())
        else {
            return (stream, false);
        };
        let mut forbidden = false;
        let mut changed = false;
        for (name, codes) in shown_codes(&written.data) {
            let key = Name::new(name.as_slice());
            let entry = fonts.get_by_name(&key).cloned();
            let Some(Object::Dictionary(font)) = self.resolved(document, entry.as_ref()) else {
                continue;
            };
            if !matches!(
                pdf_font::shown::embedding(document, &font),
                pdf_font::shown::Embedding::NoDescriptor | pdf_font::shown::Embedding::NoProgram
            ) {
                continue;
            }
            let resource = String::from_utf8_lossy(&name).into_owned();
            let source = match entry {
                Some(Object::Reference(id)) => Source::Object(id),
                _ => Source::Direct(format!("{:?}", Object::Dictionary(font.clone()))),
            };
            let written_font = match self.shipped_font(document, source, &font, (&resource, &codes))
            {
                Ok(id) => id,
                Err(refused) => {
                    forbidden |= refused == NotEmbedded::EmbeddingForbidden;
                    continue;
                }
            };
            fonts.insert(key, Object::Reference(written_font));
            changed = true;
        }
        if !changed {
            return (stream, forbidden);
        }
        resources.insert(Name::new(&b"Font"[..]), Object::Dictionary(fonts));
        let mut dict = written.dict.clone();
        dict.insert(Name::new(&b"Resources"[..]), Object::Dictionary(resources));
        let embedded = Object::Stream(std::sync::Arc::new(pdf_syntax::Stream {
            dict,
            data: written.data.clone(),
            decryption_failed: false,
        }));
        (embedded, forbidden)
    }

    /// An entry of a resource dictionary as this update stands, a reference followed once.
    fn resolved(&self, document: &Document, entry: Option<&Object>) -> Option<Object> {
        match entry? {
            Object::Reference(id) => Some(self.current_object(document, *id)),
            direct => Some(direct.clone()),
        }
    }

    /// The font object beside the producer's font `font` for an appearance showing `codes` in it:
    /// one already begun for the font, its program made for these codes as well, or a new one where
    /// none is begun or no program can show both texts.
    fn shipped_font(
        &mut self,
        document: &Document,
        source: Source,
        font: &Dictionary,
        (resource, codes): (&str, &BTreeSet<u8>),
    ) -> Result<ObjectId, NotEmbedded> {
        for begun in self.shipped.fonts.get_mut(&source).into_iter().flatten() {
            if codes.is_subset(&begun.codes) {
                return Ok(begun.id);
            }
            let both: BTreeSet<u8> = begun.codes.union(codes).copied().collect();
            // A refusal here is of the two texts together; the text alone is asked below.
            if let Ok(program) = for_an_unembedded_font(document, font, resource, &both) {
                begun.codes = both;
                begun.program = program;
                return Ok(begun.id);
            }
        }
        let program = for_an_unembedded_font(document, font, resource, codes)?;
        let id = self.allocate();
        self.shipped
            .fonts
            .entry(source)
            .or_default()
            .push(ShippedFont {
                id,
                producers: font.clone(),
                codes: codes.clone(),
                program,
            });
        Ok(id)
    }

    /// Writes every font the save's appearances name beside a producer's: the dictionary, its
    /// descriptor, and its program — once per face embedded unmodified, and once per font where it
    /// is a copy fitted to that font's widths.
    ///
    /// After the last appearance is built, because the program is made for the codes of all of
    /// them.
    pub(super) fn write_shipped_fonts(&mut self) {
        let mut programs: BTreeMap<&'static str, ObjectId> = BTreeMap::new();
        let fonts: Vec<(ObjectId, Dictionary, ShippedProgram)> = self
            .shipped
            .fonts
            .values()
            .flatten()
            .map(|font| (font.id, font.producers.clone(), font.program.clone()))
            .collect();
        for (id, mut font, program) in fonts {
            let shared = matches!(program.program, std::borrow::Cow::Borrowed(_));
            let held = shared
                .then(|| programs.get(program.face))
                .flatten()
                .copied();
            // not a repair: the first font of a face writes its program, and the rest name it.
            let program_at = held.unwrap_or_else(|| {
                let at = self.allocate();
                self.put(at, program_stream(&program));
                at
            });
            if shared {
                programs.insert(program.face, program_at);
            }
            let descriptor_at = self.allocate();
            let mut descriptor = program.descriptor;
            descriptor.insert(
                Name::new(program.key.as_bytes()),
                Object::Reference(program_at),
            );
            self.put(descriptor_at, Object::Dictionary(descriptor));
            for (key, value) in program.entries.iter() {
                font.insert(key.clone(), value.clone());
            }
            font.insert(
                Name::new(&b"FontDescriptor"[..]),
                Object::Reference(descriptor_at),
            );
            self.put(id, Object::Dictionary(font));
        }
    }
}

/// The face's program as §9.9's embedded font stream: `FlateDecode`d where the encoder answers,
/// Table 125's `/Length1` on a `/FontFile2` and its `/Subtype` on a `/FontFile3`.
fn program_stream(program: &ShippedProgram) -> Object {
    let mut dict = Dictionary::new();
    if let Some(subtype) = program.stream_subtype {
        dict.insert(
            Name::new(&b"Subtype"[..]),
            Object::Name(Name::new(subtype.as_bytes())),
        );
    }
    if program.length1 {
        dict.insert(
            Name::new(&b"Length1"[..]),
            // not a repair: a length of bytes this writer holds, which no file states.
            Object::Integer(i64::try_from(program.program.len()).unwrap_or(i64::MAX)),
        );
    }
    let data: Vec<u8> = match pdf_syntax::serialize::flate_encode(&program.program, 9) {
        Some(encoded) => {
            dict.insert(
                Name::new(&b"Filter"[..]),
                Object::Name(Name::new(&b"FlateDecode"[..])),
            );
            encoded
        }
        None => program.program.to_vec(),
    };
    dict.insert(
        Name::new(&b"Length"[..]),
        // not a repair: a length of bytes this writer holds, which no file states.
        Object::Integer(i64::try_from(data.len()).unwrap_or(i64::MAX)),
    );
    Object::Stream(std::sync::Arc::new(pdf_syntax::Stream {
        dict,
        data: data.into(),
        decryption_failed: false,
    }))
}
