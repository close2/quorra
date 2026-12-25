//! The PDF object model: ISO 32000-2 §7.3.1's nine basic types, plus indirect references.
//!
//! > PDF syntax includes nine basic types of objects: boolean values, integers, real
//! > numbers, strings, names, arrays, dictionaries, streams, and the null object.
//!
//! Integer and real are two of the nine, which is §7.3.3's own division and the reason
//! [`Object::as_number`] exists beside [`Object::as_integer`].
//!
//! This is deliberately a *syntactic* model. A dictionary here is a dictionary, not a
//! page or a font — giving objects meaning is `pdf-model`'s job. Keeping the split sharp
//! means the fuzzing surface is a pure bytes-to-object-graph function with no
//! higher-level state to configure.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

use crate::shared_bytes::SharedBytes;

/// An object number and generation, identifying an indirect object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectId {
    /// The object number. Zero is reserved for the head of the free list.
    pub number: u32,
    /// The generation number, incremented when an object number is reused.
    pub generation: u16,
}

impl ObjectId {
    /// Creates an identifier.
    #[must_use]
    pub const fn new(number: u32, generation: u16) -> Self {
        Self { number, generation }
    }
}

impl std::fmt::Display for ObjectId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {} R", self.number, self.generation)
    }
}

/// A PDF name, such as `/Type`.
///
/// Stored decoded: `#`-escapes are resolved at parse time, so a comparison against
/// `"Type"` is a plain byte comparison. Names are compared as bytes rather than as text
/// because the specification defines them that way and a name is not required to be
/// valid UTF-8.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Name(pub Arc<[u8]>);

impl Name {
    /// Creates a name from already-decoded bytes.
    #[must_use]
    pub fn new(bytes: impl Into<Arc<[u8]>>) -> Self {
        Self(bytes.into())
    }

    /// Returns the decoded bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Returns the name as text, if it happens to be valid UTF-8.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        // not a repair: invalid UTF-8 is answered with `None` for the caller to decide; no value
        // stands in.
        std::str::from_utf8(&self.0).ok()
    }

    /// ISO 32000-2 §7.3.5's written form of this name: what follows the SOLIDUS in a PDF file.
    ///
    /// > When writing a name in a PDF file, a SOLIDUS (2Fh) (/) shall be used to introduce a
    /// > name. The SOLIDUS is not part of the name but is a prefix indicating that what follows
    /// > is a sequence of characters representing the name in the PDF file and shall follow these
    /// > rules:
    ///
    /// The three rules, verbatim:
    ///
    /// > a) A NUMBER SIGN (23h) (#) in a name shall be written by using its 2-digit hexadecimal
    /// > code (23), preceded by the NUMBER SIGN.
    ///
    /// > b) Any character in a name that is a regular character (other than NUMBER SIGN) shall be
    /// > written as itself or by using its 2-digit hexadecimal code, preceded by the NUMBER SIGN.
    ///
    /// > c) Any character that is not a regular character shall be written using its 2-digit
    /// > hexadecimal code, preceded by the NUMBER SIGN only.
    ///
    /// The SOLIDUS is the caller's, because the clause says it is not part of the name — which is
    /// also why a name written into a *dictionary key* and one written into a *content stream*
    /// can share this one function and differ only in what surrounds it.
    ///
    /// Rule b) offers a choice, and the clause narrows it two paragraphs later:
    ///
    /// > Regular characters that are outside the range EXCLAMATION MARK(21h) (!) to TILDE (7Eh)
    /// > (~) should be written using the hexadecimal notation.
    ///
    /// So a byte goes out as itself exactly when it is regular by §7.2.3, lies inside that range,
    /// and is not the number sign; the eight delimiters, the six white-space bytes, `#` and every
    /// byte above 126 go out as `#xx`. Whitespace is not a choice at all — "\[w]hite-space used as
    /// part of a name shall always be coded using the 2-digit hexadecimal notation" — and it falls
    /// out of the same test rather than being a second rule.
    ///
    /// **The two braces are escaped as well, and that is a choice rather than the rule.** They are
    /// regular characters outside a type 4 program (§7.2.3, and `lexer::is_delimiter` for the
    /// erratum that says so in Table 2 itself), so rule b) lets this writer put either out as
    /// itself — and rule b) equally lets it write the hexadecimal code, which is what it does. The
    /// cost is two bytes in a name almost no document has; what it buys is that a name this program
    /// writes is read the same way by a reader that takes Table 2's ten delimiters
    /// unconditionally.
    ///
    /// **What comes back is therefore always ASCII**, which is what lets a content stream this
    /// program builds be a `String` while the name inside it is bytes.
    ///
    /// The inverse is [`crate::Lexer`], which expands `#xx` as it reads a name, so this function
    /// and that one are §7.3.5 written down once in each direction. Nothing else in this tree
    /// spells either of them.
    #[must_use]
    pub fn escaped(&self) -> String {
        let mut out = String::with_capacity(self.0.len());
        for byte in self.0.iter().copied() {
            if byte != b'#'
                && !matches!(byte, b'{' | b'}')
                && (0x21..=0x7e).contains(&byte)
                && crate::lexer::is_regular(byte)
            {
                out.push(char::from(byte));
            } else {
                // Infallible: a `String` sink never fails, and every byte written here is ASCII.
                let _ = write!(out, "#{byte:02X}");
            }
        }
        out
    }
}

impl PartialEq<&str> for Name {
    fn eq(&self, other: &&str) -> bool {
        self.0.as_ref() == other.as_bytes()
    }
}

/// Lets a [`Dictionary`] be probed with a borrowed `&[u8]` instead of an allocated key.
///
/// `Borrow` demands that the borrowed and the owned form agree on `Eq`, `Ord` and `Hash`. The
/// equality half is what ISO 32000-2 §7.3.5 says a name *is*:
///
/// > any two name objects that, after all escaping is expanded (see below), and the resulting
/// > sequences of bytes are not an exact binary match denote different objects
///
/// and the ordering and hashing halves hold by construction rather than by inspection: every one
/// of those five traits on [`Name`] is derived, a derive on a one-field tuple struct delegates to
/// the field, and `Arc<[u8]>` delegates to `[u8]`. So a name's ordering *is* its bytes' ordering,
/// the `BTreeMap`'s invariant is untouched, and `borrows_exactly_as_it_compares` is the standing
/// check that a later hand-written impl of any of the five does not break it silently.
///
/// What it buys, which is why a four-line impl earns a comment this long: [`Dictionary::get`] used
/// to build a heap-allocated `Name` for the key on **every dictionary lookup in the program** —
/// a `Vec`, then the `Arc<[u8]>` it is copied into, then both freed. One cold search of
/// ISO 32000-2's 1023 pages makes **3 278 302** calls to it, and callgrind over two binaries from
/// one tree puts the whole sweep at **37 642 044 068 → 36 920 639 974 instructions, −1.92%** —
/// about 220 instructions a call, with `malloc` down 19.1% and `free` down 15.7%. The readback of
/// every page is byte-identical, which is what says this is a speed-up and not a change. ADR 0335;
/// `doc/performance.md` has the rest of the table.
impl std::borrow::Borrow<[u8]> for Name {
    fn borrow(&self) -> &[u8] {
        &self.0
    }
}

impl std::fmt::Display for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // not a repair: display text for a person; nothing reads the name back from it.
        write!(f, "/{}", self.as_str().unwrap_or("<non-utf8>"))
    }
}

/// A PDF dictionary.
///
/// Ordered by key so that iteration is deterministic — which matters because a
/// non-deterministic order would make golden-image and fuzz-crash reproduction
/// unreliable. A `BTreeMap` also keeps worst-case lookup logarithmic on hostile input,
/// where a hash map could be driven into collisions.
///
/// # Why the map is behind an `Arc`
///
/// ISO 32000-2 §7.3.10 makes an indirect object one object that any number of references may
/// name, and a file chooses that number. [`crate::Document::get`] hands out what its cache holds,
/// so a dictionary that owned its map made every reference a deep copy of it: one dictionary of
/// k entries named k times held k² entries at once (review 2498's shape R04, construction C1).
/// Sharing the map makes a clone a reference-count increment, so k references to one object
/// cost k handles and one map. [`Self::insert`] and [`Self::remove`] copy on write — the map is
/// copied only if another handle still shares it — so a caller that edits its dictionary sees
/// value semantics exactly as before, and no other holder sees the edit. ADR 4413.
///
/// An empty dictionary holds no map at all (`None`), so it costs no allocation: the invariant is
/// that the field is `Some` only around a non-empty map, which [`Self::remove`] restores when it
/// takes the last entry, and every reader sees one shared empty map, `EMPTY_MAP`, in its place
/// (ADR 4416).
#[derive(Clone, Default)]
pub struct Dictionary(Option<Arc<BTreeMap<Name, Object>>>);

/// The one empty array every parsed `[]` shares, so that an empty array costs a reference count
/// rather than an allocation of its own `Arc` (ADR 4416).
static EMPTY_ARRAY: std::sync::LazyLock<Arc<[Object]>> = std::sync::LazyLock::new(|| Arc::new([]));

/// `items` as the array variant's slice, sharing [`EMPTY_ARRAY`] where there are none.
pub(crate) fn shared_items(items: Vec<Object>) -> Arc<[Object]> {
    if items.is_empty() {
        Arc::clone(&EMPTY_ARRAY)
    } else {
        items.into()
    }
}

/// What an empty [`Dictionary`] reads as: one map for every empty dictionary, built at compile
/// time, so that the empty case is a pointer rather than an allocation.
static EMPTY_MAP: BTreeMap<Name, Object> = BTreeMap::new();

impl PartialEq for Dictionary {
    fn eq(&self, other: &Self) -> bool {
        self.map() == other.map()
    }
}

impl std::fmt::Debug for Dictionary {
    /// The map's own rendering, as when the dictionary owned it, so that a `Debug` digest of
    /// anything holding a dictionary does not depend on how the map is held.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Dictionary").field(self.map()).finish()
    }
}

impl Dictionary {
    /// Creates an empty dictionary.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The entries, or [`EMPTY_MAP`] where there are none.
    fn map(&self) -> &BTreeMap<Name, Object> {
        // not a repair: `None` is how an empty dictionary is held, so its entries are none.
        self.0.as_deref().unwrap_or(&EMPTY_MAP)
    }

    /// Inserts a key, returning the previous value if the key was already present.
    ///
    /// A duplicate key is malformed but occurs in real files; the specification does not
    /// say which wins, and the returned value lets a caller notice and decide. The map is copied
    /// first if another handle shares it (copy on write, ADR 4413).
    pub fn insert(&mut self, key: Name, value: Object) -> Option<Object> {
        Arc::make_mut(self.0.get_or_insert_with(Arc::default)).insert(key, value)
    }

    /// Looks up a key by name.
    ///
    /// Probes the map with the caller's own bytes through [`Name`]'s `Borrow<[u8]>`, which is
    /// what keeps the hottest path in the program allocation-free; the impl carries the number.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Object> {
        self.map().get(key.as_bytes())
    }

    /// Removes a key, returning its value if it was present.
    ///
    /// Nothing in this crate removes an entry — a parsed dictionary is what the file says. The
    /// caller is §12.3.4, where the standard itself takes entries away: a thumbnail image's
    /// dictionary keeps five of Table 87's entries and "all of the other entries … shall be
    /// ignored if present". The map is copied first if another handle shares it and the key is
    /// present (copy on write, ADR 4413); removing an absent key copies nothing.
    pub fn remove(&mut self, key: &str) -> Option<Object> {
        let shared = self.0.as_mut()?;
        if !shared.contains_key(key.as_bytes()) {
            return None;
        }
        let map = Arc::make_mut(shared);
        let removed = map.remove(key.as_bytes());
        if map.is_empty() {
            self.0 = None;
        }
        removed
    }

    /// Looks up a key by an already-constructed name.
    ///
    /// Avoids allocating a `Name` when the caller already holds one, which the parser does
    /// on every entry.
    #[must_use]
    pub fn get_by_name(&self, key: &Name) -> Option<&Object> {
        self.map().get(key)
    }

    /// Looks up a key by a name's decoded bytes, which need not be UTF-8.
    ///
    /// [`Self::get`] takes a `&str` because the keys a reader asks for are the standard's own,
    /// all ASCII; a key a *file* states — §12.3.2.4's catalog `/Dests` is keyed by whatever names
    /// the document chose — is bytes, and asking for it this way borrows them rather than copying
    /// them into a [`Name`] first.
    #[must_use]
    pub fn get_bytes(&self, key: &[u8]) -> Option<&Object> {
        self.map().get(key)
    }

    /// Returns the number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.map().len()
    }

    /// Returns `true` if the dictionary has no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.map().is_empty()
    }

    /// Whether `other` is a handle on this dictionary's own map, or both are empty: the identity a
    /// memo of what a dictionary answered is keyed by, one address compared where equality would
    /// walk both.
    ///
    /// `false` says nothing about the entries: two dictionaries written alike are two maps. A caller
    /// that keeps an answer keeps a clone of the dictionary with it, so that the map it compares
    /// against is neither freed, nor written (copy on write, ADR 4413), while the answer stands.
    #[must_use]
    pub fn is_the_same_map(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (None, None) => true,
            (Some(one), Some(two)) => Arc::ptr_eq(one, two),
            _ => false,
        }
    }

    /// Iterates over the entries in key order.
    pub fn iter(&self) -> impl Iterator<Item = (&Name, &Object)> {
        self.map().iter()
    }
}

/// A stream: a dictionary plus raw, still-encoded data.
///
/// The data is kept encoded. Decoding needs the filter chain, which needs the document
/// to resolve indirect `/Length` and `/DecodeParms` values, so it happens a layer up.
/// Storing raw bytes also means a stream can be re-encoded byte-for-byte, which matters
/// for incremental update.
#[derive(Debug, Clone, PartialEq)]
pub struct Stream {
    /// The stream dictionary.
    pub dict: Dictionary,
    /// The raw bytes between `stream` and `endstream`: a view of the file where the file is held
    /// in memory, so that streams whose extents overlap hold its bytes once (ISO 32000-2 §7.3.8.1;
    /// ADR 4593).
    pub data: SharedBytes,
    /// True when the document is encrypted and this stream's data could not be decrypted,
    /// in which case [`Self::data`] is empty rather than ciphertext.
    ///
    /// Encryption is syntax — ISO 32000-2 puts it in clause 7 — but the reason this flag is
    /// on the object rather than handled where it arises is principle 3's: a stream that
    /// silently became empty is a page that draws blank and reports nothing, which is
    /// indistinguishable from a page that *is* blank. Carrying the fact means
    /// [`crate::Document::decoded_stream_data`] can refuse, and every caller already treats
    /// a refusal as something to report.
    pub decryption_failed: bool,
}

/// Any PDF object.
#[derive(Debug, Clone, PartialEq)]
pub enum Object {
    /// The null object, and the value of a dangling reference.
    Null,
    /// A boolean.
    Boolean(bool),
    /// An integer.
    ///
    /// `i64` rather than `i32`: the specification's limit is 2^31-1, but real files
    /// exceed it and a viewer that refused them would be less useful than one that
    /// carries the value and lets a validator complain.
    Integer(i64),
    /// A real number.
    Real(f64),
    /// A string, in its decoded byte form.
    String(Arc<[u8]>),
    /// A name.
    Name(Name),
    /// An array, shared rather than owned for the reason [`Dictionary`] shares its map: one
    /// indirect array named k times is one array and k handles (ISO 32000-2 §7.3.10; ADR 4414).
    /// An array a caller builds is a `Vec` turned into this with `into()`, and one it edits is
    /// copied out with `to_vec()`, so a value the document holds is never changed through it.
    Array(Arc<[Object]>),
    /// A dictionary.
    Dictionary(Dictionary),
    /// A stream.
    Stream(Arc<Stream>),
    /// A reference to an indirect object.
    Reference(ObjectId),
}

impl Object {
    /// Returns the integer value, if this is an integer.
    #[must_use]
    pub fn as_integer(&self) -> Option<i64> {
        match self {
            Self::Integer(value) => Some(*value),
            _ => None,
        }
    }

    /// The integer an entry typed as one states, written as an integer or as a real of integral
    /// value: `90` and `90.0` are both 90, and `90.5` is none.
    ///
    /// ISO 32000-2 §7.3.3 forbids the second to a writer — "A real number shall not be present when
    /// an integer is expected" — and says nothing of what a reader does with one. That it is read
    /// as the integer it spells is the project owner's choice (`doc/questions/A31`, `A39`). The
    /// file has still broken a `shall`, so a caller with somewhere to say it says it, and one that
    /// judges the file asks [`Self::as_integer`].
    #[must_use]
    pub fn as_integral(&self) -> Option<i64> {
        /// The largest magnitude below which every integer is a double of its own.
        const EXACT: f64 = 9_007_199_254_740_992.0;
        match self {
            Self::Integer(value) => Some(*value),
            #[expect(
                clippy::cast_possible_truncation,
                reason = "the guard admits only an integral value inside 2^53, which i64 holds"
            )]
            Self::Real(value) if value.fract() == 0.0 && value.abs() < EXACT => Some(*value as i64),
            _ => None,
        }
    }

    /// Returns the numeric value, accepting either an integer or a real.
    ///
    /// PDF's `number` type covers both, and a file may write `0` where `0.0` is meant,
    /// so most callers want this rather than [`Self::as_integer`].
    #[must_use]
    pub fn as_number(&self) -> Option<f64> {
        match self {
            #[expect(
                clippy::cast_precision_loss,
                reason = "an integer beyond 2^53 cannot be represented exactly, but such \
                          a value is already far outside any coordinate or count a \
                          document can meaningfully use"
            )]
            Self::Integer(value) => Some(*value as f64),
            Self::Real(value) => Some(*value),
            _ => None,
        }
    }

    /// Returns the name, if this is a name.
    #[must_use]
    pub fn as_name(&self) -> Option<&Name> {
        match self {
            Self::Name(name) => Some(name),
            _ => None,
        }
    }

    /// Returns the array, if this is an array.
    #[must_use]
    pub fn as_array(&self) -> Option<&[Object]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    /// Returns the dictionary, if this is a dictionary *or* a stream.
    ///
    /// Streams are included because a stream is a dictionary with data attached, and
    /// nearly every caller wanting a dictionary will accept either.
    #[must_use]
    pub fn as_dict(&self) -> Option<&Dictionary> {
        match self {
            Self::Dictionary(dict) => Some(dict),
            Self::Stream(stream) => Some(&stream.dict),
            _ => None,
        }
    }

    /// Returns the stream, if this is a stream.
    #[must_use]
    pub fn as_stream(&self) -> Option<&Arc<Stream>> {
        match self {
            Self::Stream(stream) => Some(stream),
            _ => None,
        }
    }

    /// Returns the referenced identifier, if this is a reference.
    #[must_use]
    pub fn as_reference(&self) -> Option<ObjectId> {
        match self {
            Self::Reference(id) => Some(*id),
            _ => None,
        }
    }

    /// Returns the string bytes, if this is a string.
    #[must_use]
    pub fn as_string(&self) -> Option<&[u8]> {
        match self {
            Self::String(bytes) => Some(bytes),
            _ => None,
        }
    }

    /// Returns `true` for the null object.
    #[must_use]
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// Returns a short name for this object's type, for diagnostics.
    #[must_use]
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Boolean(_) => "boolean",
            Self::Integer(_) => "integer",
            Self::Real(_) => "real",
            Self::String(_) => "string",
            Self::Name(_) => "name",
            Self::Array(_) => "array",
            Self::Dictionary(_) => "dictionary",
            Self::Stream(_) => "stream",
            Self::Reference(_) => "reference",
        }
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Borrow;
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    use super::{Dictionary, Name, Object};

    /// Names chosen for the three ways a byte-wise order can be got wrong: a prefix against what
    /// extends it (`Type` / `TypeX`), a byte above 127 against one below it — names are bytes and
    /// `#`-escapes are decoded, so a `/#80` is a real key — and the empty name, which ISO 32000-2
    /// §7.3.5 admits outright:
    ///
    /// > The token SOLIDUS (a slash followed by no regular characters) introduces a unique valid
    /// > name defined by the empty sequence of characters.
    const SAMPLES: [&[u8]; 8] = [
        b"",
        b"A",
        b"AA",
        b"Type",
        b"TypeX",
        b"\x7f",
        b"\x80",
        b"\xff\x00",
    ];

    fn hash_of(value: &impl Hash) -> u64 {
        let mut hasher = DefaultHasher::new();
        value.hash(&mut hasher);
        hasher.finish()
    }

    /// `Borrow<[u8]>` is only sound while `Eq`, `Ord` and `Hash` agree between the two forms, and
    /// [`Dictionary`]'s `BTreeMap` is probed through it on every lookup in the program. The
    /// agreement is by construction — all five traits are derived — so what this guards against is
    /// a later hand-written impl of any of them, which would break the map's invariant silently.
    #[test]
    fn borrows_exactly_as_it_compares() {
        for left in SAMPLES {
            let name = Name::new(left);
            assert_eq!(Borrow::<[u8]>::borrow(&name), left);
            assert_eq!(hash_of(&name), hash_of(&left));
            for right in SAMPLES {
                assert_eq!(
                    name.cmp(&Name::new(right)),
                    left.cmp(right),
                    "{left:?} against {right:?}"
                );
                assert_eq!(name == Name::new(right), left == right);
            }
        }
    }

    /// The lookup itself, over the same samples: what was inserted under a `Name` is what a
    /// `&str` key finds, and no neighbouring key answers for it.
    #[test]
    fn a_borrowed_key_finds_what_an_owned_one_stored() {
        let mut dict = Dictionary::new();
        for (index, key) in SAMPLES.iter().enumerate() {
            dict.insert(
                Name::new(*key),
                Object::Integer(i64::try_from(index).expect("eight fits")),
            );
        }
        for (index, key) in SAMPLES.iter().enumerate() {
            let text = std::str::from_utf8(key);
            let Ok(text) = text else {
                // Two samples are not UTF-8, which is exactly why `Name` is bytes; they are
                // reachable through `get_by_name` and are covered by the ordering test above.
                assert!(dict.get_by_name(&Name::new(*key)).is_some());
                continue;
            };
            assert_eq!(
                dict.get(text),
                Some(&Object::Integer(i64::try_from(index).expect("eight fits"))),
                "{text:?}"
            );
        }
        assert_eq!(dict.get("Typ"), None);
        assert_eq!(dict.get("TypeXY"), None);
        assert_eq!(dict.remove("Type"), Some(Object::Integer(3)));
        assert_eq!(dict.get("Type"), None);
        assert_eq!(dict.get("TypeX"), Some(&Object::Integer(4)));
    }

    /// A clone shares its map (ADR 4413), so the value semantics a caller relies on rest on copy
    /// on write: an edit through one handle — an insert, or a removal of a present key — is never
    /// seen through another, in either direction.
    #[test]
    fn an_edit_through_one_handle_is_not_seen_through_another() {
        let mut original = Dictionary::new();
        original.insert(Name::new(*b"Type"), Object::Name(Name::new(*b"Page")));
        original.insert(Name::new(*b"Rotate"), Object::Integer(90));
        let shared = original.clone();

        let mut inserted = shared.clone();
        inserted.insert(Name::new(*b"Rotate"), Object::Integer(180));
        let mut removed = shared.clone();
        assert_eq!(
            removed.remove("Type"),
            Some(Object::Name(Name::new(*b"Page")))
        );
        assert_eq!(removed.remove("Absent"), None);
        original.insert(Name::new(*b"UserUnit"), Object::Integer(2));

        assert_eq!(shared.get("Rotate"), Some(&Object::Integer(90)));
        assert!(shared.get("Type").is_some());
        assert_eq!(shared.get("UserUnit"), None);
        assert_eq!(shared.len(), 2);
        assert_eq!(inserted.get("Rotate"), Some(&Object::Integer(180)));
        assert_eq!(removed.get("Type"), None);
        assert_eq!(removed.len(), 1);
        assert_eq!(original.len(), 3);
    }

    /// An empty dictionary holds no map (ADR 4416), so emptiness reached by removal must read
    /// exactly as emptiness from the start: equal, empty, and rendered alike.
    #[test]
    fn a_dictionary_emptied_by_removal_is_the_empty_dictionary() {
        let mut dict = Dictionary::new();
        dict.insert(Name::new(*b"Type"), Object::Integer(1));
        assert_eq!(dict.remove("Type"), Some(Object::Integer(1)));
        assert!(dict.is_empty());
        assert_eq!(dict.len(), 0);
        assert_eq!(dict, Dictionary::new());
        assert_eq!(format!("{dict:?}"), format!("{:?}", Dictionary::new()));
        assert_eq!(format!("{dict:?}"), "Dictionary({})");
        assert_eq!(dict.iter().count(), 0);
    }
}
