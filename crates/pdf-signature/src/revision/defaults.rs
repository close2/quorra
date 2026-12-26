//! What the interactive form states for all its fields, and which of them show it.
//!
//! ISO 32000-2 Table 224 gives the form a `/DA` and a `/Q`, each a "document-wide default value"
//! of variable text fields, a `/DR` whose fonts a default appearance names, and the
//! `/NeedAppearances` by which a reader builds the appearances again. None of them is a field, and
//! a change to one may be a change to what a locked field shows (§12.8.2.4, ADR 9971). Nor is the
//! configuration of the layers, by which a widget's `/OC` shows it or does not, and its
//! appearance's as well ([`Layers`]).

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, Lexer, Name, Object, Token};

use super::{
    MAX_FIELD_ANCESTRY,
    form::Field,
    same_value, steps,
    view::{Drawn, Layers},
};

/// What a change to the form's own entries, or to the layers, did to one field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Effect {
    /// The field takes the changed entry, so what it shows moved with it.
    Moved,
    /// Its appearance is built again, or no longer is: whether the two show the same is not
    /// answered here.
    Unknown,
}

/// The form's own entries that moved, and the fields that rest on them.
#[derive(Debug, Default)]
pub(super) struct Defaults {
    /// By the index of the field: the changed object that carries the change, and what it did.
    rests: BTreeMap<usize, (u32, Effect)>,
}

/// One state's form dictionary, and the object it is written in.
struct Stated<'a> {
    /// The state.
    document: &'a Document,
    /// Its form.
    form: Dictionary,
    /// The form's own object, or the catalog that states it.
    holder: u32,
}

impl<'a> Stated<'a> {
    /// The form of `document`, where it has one.
    fn of(document: &'a Document) -> Option<Self> {
        let catalog = document.catalog().ok()?;
        let entry = catalog.get("AcroForm")?;
        let holder = entry
            .as_reference()
            .or_else(|| document.trailer().get("Root")?.as_reference())
            .map_or(0, |id| id.number);
        let form = document.resolve(entry).as_dict()?.clone();
        Some(Self {
            document,
            form,
            holder,
        })
    }

    /// The font `/DR` files under `name`, as it is written there.
    fn font(&self, name: &[u8]) -> Option<Object> {
        let resources = self.document.get_key(&self.form, "DR");
        let fonts = self.document.get_key(resources.as_dict()?, "Font");
        fonts.as_dict()?.get_by_name(&Name::new(name)).cloned()
    }

    /// Whether the form has a reader build its fields' appearances.
    fn builds(&self) -> bool {
        matches!(
            self.document.get_key(&self.form, "NeedAppearances"),
            Object::Boolean(true)
        )
    }
}

impl Defaults {
    /// What `current`'s form states otherwise than `signed`'s, for the fields of `fields`,
    /// `changed` being the objects that changed.
    pub(super) fn of(
        signed: &Document,
        current: &Document,
        fields: &[Field],
        changed: &BTreeSet<u32>,
    ) -> Self {
        let mut found = Self::default();
        let (Some(was), Some(now)) = (Stated::of(signed), Stated::of(current)) else {
            return found;
        };
        if changed.is_empty() {
            return found;
        }
        let moved = |key: &str| {
            !same_value(
                Some(&signed.get_key(&was.form, key)),
                Some(&current.get_key(&now.form, key)),
            )
        };
        let (appearance, quadding) = (moved("DA"), moved("Q"));
        let builds = (was.builds(), now.builds());
        let layers = Layers::of(signed, current, changed);
        let drawn: BTreeMap<usize, Drawn> = fields
            .iter()
            .enumerate()
            .filter_map(|(index, field)| {
                steps::step();
                let dict = field.dictionary(current)?;
                Some((
                    index,
                    Drawn {
                        appearance: appearance_of(current, &dict)?,
                        widget: field.own_number(),
                        page: dict.get("P").and_then(Object::as_reference),
                    },
                ))
            })
            .collect();
        let drawn_otherwise = layers.drawn_otherwise(current, &drawn, changed);
        let mut fonts: BTreeMap<Vec<u8>, Option<u32>> = BTreeMap::new();
        for (index, field) in fields.iter().enumerate() {
            steps::step();
            let Some(dict) = field.dictionary(current) else {
                continue;
            };
            let membership = dict.get("OC");
            let hidden = [
                membership.and_then(|membership| layers.effect(current, membership, changed)),
                drawn_otherwise.get(&index).map(|&effect| {
                    // An appearance nobody saw, under a widget its own layer hides, changed for
                    // nobody. Whoever turns that layer on sees the difference, so it is undecided
                    // (ADR 10093).
                    if membership.is_none_or(|membership| layers.shows_in_both(current, membership))
                    {
                        effect
                    } else {
                        Effect::Unknown
                    }
                }),
            ];
            for effect in hidden.into_iter().flatten() {
                let rests = found.rests.entry(index).or_insert((layers.holder, effect));
                if effect == Effect::Moved {
                    *rests = (layers.holder, effect);
                }
            }
            if matches!(found.rests.get(&index), Some((_, Effect::Moved))) {
                continue;
            }
            let kind = inherited(current, &dict, "FT");
            if !kind
                .as_name()
                .is_some_and(|kind| [&b"Tx"[..], b"Ch", b"Btn"].contains(&kind.as_bytes()))
            {
                continue;
            }
            let stated = inherited(current, &dict, "DA");
            let takes_the_forms = stated.is_null();
            if (appearance && takes_the_forms)
                || (quadding && inherited(current, &dict, "Q").is_null())
            {
                found.rests.insert(index, (now.holder, Effect::Moved));
                continue;
            }
            // Asked last: it reads the appearance.
            let stored = || shows_its_value(current, &dict);
            let default = if takes_the_forms {
                current.get_key(&now.form, "DA")
            } else {
                stated
            };
            if let Some(font) = font_of(&default) {
                let carrier = *fonts
                    .entry(font)
                    .or_insert_with_key(|font| replaced(&was, &now, font, changed));
                if let Some(carrier) = carrier
                    && (builds.1 || !stored())
                {
                    found.rests.insert(index, (carrier, Effect::Moved));
                    continue;
                }
            }
            if builds.0 != builds.1 && !inherited(current, &dict, "V").is_null() && stored() {
                found.rests.insert(index, (now.holder, Effect::Unknown));
            }
        }
        found
    }

    /// The first field `wanted` holds of for each object that carries a change to it, and what
    /// that change did; one that moved a field goes before one whose effect is unknown.
    pub(super) fn carried_to<'f>(
        &self,
        fields: &'f [Field],
        wanted: impl Fn(&Field) -> bool,
    ) -> BTreeMap<u32, (&'f Field, Effect)> {
        let mut carried: BTreeMap<u32, (&Field, Effect)> = BTreeMap::new();
        for (&index, &(number, effect)) in &self.rests {
            let Some(field) = fields.get(index).filter(|field| wanted(field)) else {
                continue;
            };
            let entry = carried.entry(number).or_insert((field, effect));
            if entry.1 == Effect::Unknown && effect == Effect::Moved {
                *entry = (field, effect);
            }
        }
        carried
    }
}

/// The value of `key` that `dict`, or the nearest field above it, states; null where none does.
pub(super) fn inherited(document: &Document, dict: &Dictionary, key: &str) -> Object {
    let mut here = dict.clone();
    for _ in 0..MAX_FIELD_ANCESTRY {
        steps::step();
        let stated = document.get_key(&here, key);
        if !stated.is_null() {
            return stated;
        }
        let Some(parent) = document.get_key(&here, "Parent").as_dict().cloned() else {
            break;
        };
        here = parent;
    }
    Object::Null
}

/// The font the last `Tf` of a default appearance string selects (§12.7.4.3).
fn font_of(appearance: &Object) -> Option<Vec<u8>> {
    let Object::String(bytes) = appearance else {
        return None;
    };
    let mut lexer = Lexer::new(bytes);
    let (mut name, mut selected) = (None, None);
    while let Some(token) = lexer.next_token() {
        match token {
            Token::Name(font) => name = Some(font),
            Token::Keyword(b"Tf") => selected = name.take(),
            _ => {}
        }
    }
    selected
}

/// The changed object that makes `/DR`'s font `name` another than it was, where one does.
fn replaced(was: &Stated, now: &Stated, name: &[u8], changed: &BTreeSet<u32>) -> Option<u32> {
    let (before, after) = (was.font(name), now.font(name));
    if !same_value(before.as_ref(), after.as_ref()) {
        return Some(now.holder);
    }
    // Filed as it was; the font's own objects, its file and its encoding may have changed.
    let mut names = Vec::new();
    super::all_named(&after?, &mut names);
    let mut entered: BTreeSet<u32> = names.iter().copied().collect();
    while let Some(number) = names.pop() {
        steps::step();
        if changed.contains(&number) {
            return Some(number);
        }
        let mut further = Vec::new();
        let object = now.document.get(now.document.defined_id(number));
        super::all_named(&object, &mut further);
        names.extend(further.into_iter().filter(|&number| entered.insert(number)));
    }
    None
}

/// The appearance stream the widget `dict` shows where nothing points at it (§12.5.5): the `/N` of
/// its `/AP`, or that dictionary's entry for the state the widget is in.
///
/// `/AS` names that state, and where the file states none the value of a check box or a radio
/// button does (§12.7.5.2.3, ADR 9798), `Off` where there is no such state.
fn appearance_of(document: &Document, dict: &Dictionary) -> Option<u32> {
    /// Table 229's Pushbutton, bit 17: such a button holds no value.
    const PUSHBUTTON: i64 = 1 << 16;
    let shown = document.get_key(dict, "AP");
    let normal = shown.as_dict()?.get("N")?;
    let Object::Dictionary(states) = document.resolve(normal) else {
        return last_named(document, normal);
    };
    if let Some(state) = document.get_key(dict, "AS").as_name() {
        return last_named(document, states.get_by_name(state)?);
    }
    let flags = inherited(document, dict, "Ff").as_integer().unwrap_or(0);
    let is_button = inherited(document, dict, "FT")
        .as_name()
        .is_some_and(|kind| kind.as_bytes() == b"Btn");
    if !is_button || flags & PUSHBUTTON != 0 {
        return None;
    }
    let value = match inherited(document, dict, "V") {
        Object::Name(name) => Some(name),
        Object::String(text) => Some(Name::new(pdf_syntax::text_string(&text).into_bytes())),
        _ => None,
    };
    let state = value
        .and_then(|value| states.get_by_name(&value))
        .or_else(|| states.get("Off"))?;
    last_named(document, state)
}

/// The number of the object `named` leads to, the last of a chain of references to references
/// (§7.3.10), `None` where it is no reference or the chain is longer than one is followed.
fn last_named(document: &Document, named: &Object) -> Option<u32> {
    /// As many as [`Document::resolve`] follows.
    const LONGEST_CHAIN: usize = 64;
    let mut id = named.as_reference()?;
    for _ in 0..LONGEST_CHAIN {
        steps::step();
        let Object::Reference(next) = document.get(id) else {
            return Some(id.number);
        };
        id = next;
    }
    None
}

/// Whether the widget `dict` stores an appearance that shows text, so that a reader has no cause
/// to build one from the field's value.
fn shows_its_value(document: &Document, dict: &Dictionary) -> bool {
    let shown = document.get_key(dict, "AP");
    let normal = shown
        .as_dict()
        .map_or(Object::Null, |shown| document.get_key(shown, "N"));
    match normal {
        // The states of a button, each of them drawn as it stands.
        Object::Dictionary(_) => true,
        Object::Stream(stream) => document.decoded_stream_data(&stream).is_some_and(|data| {
            let mut lexer = Lexer::new(&data);
            std::iter::from_fn(|| lexer.next_token())
                .any(|token| matches!(token, Token::Keyword(b"Tj" | b"TJ" | b"'" | b"\"" | b"Do")))
        }),
        _ => false,
    }
}
