//! The indirect objects of an FDF file being written, and the push-button appearances copied
//! among them (ISO 32000-2 §12.7.6.2, Table 249's `/AP`; ADR 9913).

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId, Stream};

/// How many objects one button's appearance may add to the file.
///
/// The number the importer follows for one entry (`crate::forms_data`'s allowance, ADR 1223), so
/// that what is sent is what this program would read back. A bound on work: §12.7.6.2 states none.
const MAX_APPEARANCE_OBJECTS: usize = 4096;

/// How many bytes of stream data the appearances of one submission may add between them.
///
/// The importer's allowance for one entry, spent here by all of them: each object is written once
/// however many buttons name it, but a file's streams may overlap, and without a total the bytes
/// of the file could be sent once for every stream that spans them.
const MAX_APPEARANCE_BYTES: usize = 16 * 1024 * 1024;

/// How deep the direct structure of one copied object is followed, as the importer follows it.
const MAX_DIRECT_DEPTH: usize = 32;

/// The body of an FDF file after its catalog, which is object 1.
pub(super) struct Body<'a> {
    /// The document whose objects are copied.
    document: &'a Document,
    /// The objects, the first of which is object 2.
    pub(super) objects: Vec<Object>,
    /// The number each copied object of `document` has in this file.
    copied: HashMap<ObjectId, ObjectId>,
    /// What is left of [`MAX_APPEARANCE_BYTES`].
    bytes: usize,
}

/// Why an appearance was not copied, as the clause a sentence ends with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Uncopied {
    /// Past [`MAX_APPEARANCE_OBJECTS`], [`MAX_APPEARANCE_BYTES`] or [`MAX_DIRECT_DEPTH`].
    TooLarge,
    /// It reaches a stream that could not be decrypted.
    Undecrypted,
}

impl Uncopied {
    /// The reason, in the words the submission reports it by.
    pub(super) const fn sentence(self) -> &'static str {
        match self {
            Self::TooLarge => "it is larger than this program copies into an FDF",
            Self::Undecrypted => "it holds a stream that could not be decrypted",
        }
    }
}

impl<'a> Body<'a> {
    /// A body with nothing in it.
    pub(super) fn new(document: &'a Document) -> Self {
        Self {
            document,
            objects: Vec::new(),
            copied: HashMap::new(),
            bytes: MAX_APPEARANCE_BYTES,
        }
    }

    /// Adds one object and says which it is.
    pub(super) fn add(&mut self, object: Object) -> ObjectId {
        // not a repair: an object number this reader counted for the file it writes, not a value
        // the file states.
        let number = u32::try_from(self.objects.len())
            .unwrap_or(u32::MAX)
            .saturating_add(2);
        self.objects.push(object);
        ObjectId::new(number, 0)
    }

    /// `appearance` as a value of this file, with every object it reaches copied into the body
    /// once.
    ///
    /// All of it or none: half an appearance is a button drawn wrong, so what a refused copy had
    /// added is taken out again.
    pub(super) fn copy(&mut self, appearance: &Dictionary) -> Result<Dictionary, Uncopied> {
        let (before, bytes) = (self.objects.len(), self.bytes);
        let result = self.copy_reached(appearance);
        if result.is_err() {
            self.objects.truncate(before);
            self.bytes = bytes;
            let kept = before.saturating_add(2);
            self.copied
                .retain(|_, id| usize::try_from(id.number).is_ok_and(|number| number < kept));
        }
        result
    }

    /// [`Self::copy`], leaving behind what it had added when it stops.
    fn copy_reached(&mut self, appearance: &Dictionary) -> Result<Dictionary, Uncopied> {
        let before = self.objects.len();
        // The objects named and not yet written, each with the place kept for it.
        let mut named = VecDeque::new();
        let out = self.dictionary(appearance, &mut named, 0)?;
        while let Some((source, place)) = named.pop_front() {
            if self.objects.len().saturating_sub(before) > MAX_APPEARANCE_OBJECTS {
                return Err(Uncopied::TooLarge);
            }
            let object = self.document.value_of(source);
            let written = match &object {
                Object::Stream(stream) => Object::Stream(self.stream(stream, &mut named, 0)?),
                other => self.value(other, &mut named, 0)?,
            };
            if let Some(slot) = self.objects.get_mut(place) {
                *slot = written;
            }
        }
        Ok(out)
    }

    /// One value, its references renumbered and its direct streams made objects, which §7.3.8.1
    /// has every stream be.
    fn value(
        &mut self,
        value: &Object,
        named: &mut VecDeque<(ObjectId, usize)>,
        depth: usize,
    ) -> Result<Object, Uncopied> {
        if depth >= MAX_DIRECT_DEPTH {
            return Err(Uncopied::TooLarge);
        }
        let deeper = depth.saturating_add(1);
        Ok(match value {
            Object::Reference(source) => {
                if let Some(copied) = self.copied.get(source) {
                    return Ok(Object::Reference(*copied));
                }
                let place = self.objects.len();
                let id = self.add(Object::Null);
                self.copied.insert(*source, id);
                named.push_back((*source, place));
                Object::Reference(id)
            }
            Object::Array(items) => Object::Array(
                items
                    .iter()
                    .map(|item| self.value(item, named, deeper))
                    .collect::<Result<Arc<[Object]>, _>>()?,
            ),
            Object::Dictionary(dict) => Object::Dictionary(self.dictionary(dict, named, deeper)?),
            Object::Stream(stream) => {
                let stream = self.stream(stream, named, deeper)?;
                Object::Reference(self.add(Object::Stream(stream)))
            }
            other => other.clone(),
        })
    }

    /// [`Self::value`] over a dictionary's values, keys unchanged.
    fn dictionary(
        &mut self,
        dict: &Dictionary,
        named: &mut VecDeque<(ObjectId, usize)>,
        depth: usize,
    ) -> Result<Dictionary, Uncopied> {
        let mut out = Dictionary::new();
        for (key, value) in dict.iter() {
            out.insert(key.clone(), self.value(value, named, depth)?);
        }
        Ok(out)
    }

    /// One stream with its bytes as the document stores them, decrypted, and without the stage of
    /// the document's own crypt filter, which names nothing in this file.
    fn stream(
        &mut self,
        stream: &Stream,
        named: &mut VecDeque<(ObjectId, usize)>,
        depth: usize,
    ) -> Result<Arc<Stream>, Uncopied> {
        if stream.decryption_failed {
            return Err(Uncopied::Undecrypted);
        }
        self.bytes = self
            .bytes
            .checked_sub(stream.data.len())
            .ok_or(Uncopied::TooLarge)?;
        let mut source =
            pdf_syntax::serialize::carried_stream_dictionary(self.document, &stream.dict);
        // §7.3.8.2: the length of the bytes that are written. The document's own may be an object
        // of its own, which would be copied for nothing, and a decrypted stream's is another
        // number.
        source.remove("Length");
        let mut dict = self.dictionary(&source, named, depth)?;
        dict.insert(
            // not a repair: a length of data this reader holds, widened to the integer a
            // dictionary holds.
            Name::new(&b"Length"[..]),
            Object::Integer(i64::try_from(stream.data.len()).unwrap_or(i64::MAX)),
        );
        Ok(Arc::new(Stream {
            dict,
            data: stream.data.clone(),
            decryption_failed: false,
        }))
    }
}
