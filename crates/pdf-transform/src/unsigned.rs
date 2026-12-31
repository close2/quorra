//! A document's signatures, taken out of the copies a person sends or goes on working with: the
//! field, its box on the page and everything that leads to either (ADRs 10926 points 3 and 4,
//! 11519).
//!
//! ISO 32000-2 §12.8.1 has a signature cover the bytes it was made over, so no copy written whole
//! carries one. [`pdf_syntax::serialize::Unsigning`] takes the value and leaves the field, which is
//! right for a file whose fields are looked up by name. It leaves the box too, and §12.7.5.5 has its
//! appearance made "at the time of signature creation": the copy would show a signer's name and a
//! date and hold no signature. So here a signed field goes whole:
//!
//! - out of the form's `/Fields`, of its parent's `/Kids` and of `/CO` (§12.7.3, §12.7.4.1); a
//!   parent that held nothing else goes with it;
//! - out of the pages' `/Annots` (§12.5.2), also where the form does not name the box;
//! - out of the structure tree, whose object references would name nothing (§14.7.5.3);
//! - and Table 225's `/SigFlags` are stated as what is left makes them.
//!
//! A field that waits for a signature is no signature, and stays with its box.

use std::collections::BTreeSet;

use pdf_model::Pages;
use pdf_model::view::released_from_structure;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::serialize::{MAX_FIELD_DEPTH, Unsigning};

use crate::Warning;
use crate::clean::notes::listed;
use crate::clean::{Changed, with};
use crate::merge::printable;

/// Table 225's bit 2, `AppendOnly`: "the document contains signatures that may be invalidated".
const APPEND_ONLY: i64 = 1 << 1;

/// What a line says of each signature that went with its field and its box ([`left_out_in`]).
const LEFT_OUT: &str = "so the field and its box on the page are left out";

/// Whether an annotation goes, by the object it is, where it is one, and by what it states.
pub(crate) type Going<'a> = dyn Fn(Option<ObjectId>, &Dictionary) -> bool + 'a;

/// How many signatures `lines`, a run's warnings, say went with their boxes.
#[must_use]
pub fn left_out_in<'a>(lines: impl Iterator<Item = &'a str>) -> usize {
    lines
        .filter(|line| line.trim_end().ends_with(LEFT_OUT))
        .count()
}

/// `document`, whose catalog is `root`, without its signed fields and their boxes.
pub(crate) fn without(document: Document, root: ObjectId) -> Document {
    taken(document, root, None)
}

/// `document` without the annotations `going` answers for, and without the fields whose every box
/// is one of them.
pub(crate) fn without_those(document: Document, root: ObjectId, going: &Going<'_>) -> Document {
    taken(document, root, Some(going))
}

/// Takes the boxes `going` answers for out of `document`, and where it is `None` what is signed.
fn taken(document: Document, root: ObjectId, going: Option<&Going<'_>>) -> Document {
    let mut taking = Taking::of(&document, going);
    taking.form(root);
    taking.boxes();
    if taking.gone.is_empty() && taking.changed.is_empty() {
        return document;
    }
    let Taking { gone, changed, .. } = taking;
    let gone: Vec<ObjectId> = gone.into_iter().collect();
    let shorter = with(&document, changed);
    let released = released_from_structure(&shorter, &gone);
    let released = with(&shorter, released);
    // What an action or a script's document still names is null (§7.3.10), and not the signature.
    with(
        &released,
        gone.into_iter().map(|id| (id, Object::Null)).collect(),
    )
}

/// One warning for each signature `output` is without, and one for each subtree the walk did not
/// reach.
pub(crate) fn warnings(unsigning: &Unsigning, source: usize, output: &str) -> Vec<Warning> {
    let cut = unsigning.cut().iter().map(|name| {
        format!(
            "§12.7.4.1: the field hierarchy under {} runs past {MAX_FIELD_DEPTH} links, so a \
             signature below it was not looked for",
            printable(name.as_bytes())
        )
    });
    let signed = unsigning.signed().iter().map(|field| {
        format!(
            "§12.8.1: the signature on field {} was computed over this source's bytes, which \
             {output} is not, {LEFT_OUT}",
            printable(field.name.as_bytes())
        )
    });
    cut.chain(signed)
        .map(|detail| Warning {
            source,
            page: None,
            detail,
        })
        .collect()
}

/// The signed fields being taken out of one document.
struct Taking<'a> {
    document: &'a Document,
    /// The objects written again, each without what went.
    changed: Changed,
    /// The fields, boxes and signatures that go.
    gone: BTreeSet<ObjectId>,
    /// The fields already walked, which is what stops a cycle.
    seen: BTreeSet<ObjectId>,
    /// Whether a field that waits for a signature stays.
    waiting: bool,
    /// Which boxes go; `None` for those of what is signed.
    going: Option<&'a Going<'a>>,
}

impl<'a> Taking<'a> {
    const fn of(document: &'a Document, going: Option<&'a Going<'a>>) -> Self {
        Self {
            document,
            changed: Changed::new(),
            gone: BTreeSet::new(),
            seen: BTreeSet::new(),
            waiting: false,
            going,
        }
    }

    /// The interactive form, without the signed fields.
    fn form(&mut self, root: ObjectId) {
        let (root, Object::Dictionary(mut catalog)) = self.document.place_of(root) else {
            return;
        };
        let Some(stated) = catalog.get("AcroForm").cloned() else {
            return;
        };
        let Object::Dictionary(mut form) = self.document.resolve(&stated) else {
            return;
        };
        let roots = self.document.get_key(&form, "Fields");
        let Some(kept) = roots
            .as_array()
            .and_then(|roots| self.shorter(roots, false, 0))
        else {
            return;
        };
        form.insert(Name::new(&b"Fields"[..]), Object::Array(kept.into()));
        let order = self.document.get_key(&form, "CO");
        if let Some(order) = order.as_array() {
            let kept: Vec<Object> = order
                .iter()
                .filter(|entry| !self.names_one_gone(entry))
                .cloned()
                .collect();
            if kept.len() < order.len() {
                form.insert(Name::new(&b"CO"[..]), Object::Array(kept.into()));
            }
        }
        if self.going.is_none()
            && let Some(flags) = self.document.get_key(&form, "SigFlags").as_integer()
        {
            if self.waiting {
                let flags = Object::Integer(flags & !APPEND_ONLY);
                form.insert(Name::new(&b"SigFlags"[..]), flags);
            } else {
                form.remove("SigFlags");
            }
        }
        if let Object::Reference(id) = stated {
            let place = self.document.place_of(id).0;
            self.changed.insert(place, Object::Dictionary(form));
        } else {
            catalog.insert(Name::new(&b"AcroForm"[..]), Object::Dictionary(form));
            self.changed.insert(root, Object::Dictionary(catalog));
        }
    }

    /// `entries` of a `/Fields` or a `/Kids` without what is signed, or `None` where nothing in it
    /// changes. `signature` is whether an ancestor's `/FT` makes them signature fields.
    fn shorter(
        &mut self,
        entries: &[Object],
        signature: bool,
        depth: usize,
    ) -> Option<Vec<Object>> {
        let kept: Vec<Object> = entries
            .iter()
            .filter_map(|entry| self.kept(entry, signature, depth))
            .collect();
        (kept != entries).then_some(kept)
    }

    /// `entry` as it stays, or `None` where it goes.
    fn kept(&mut self, entry: &Object, signature: bool, depth: usize) -> Option<Object> {
        let place = entry.as_reference().map(|id| self.document.place_of(id).0);
        if depth >= MAX_FIELD_DEPTH || place.is_some_and(|place| !self.seen.insert(place)) {
            return Some(entry.clone());
        }
        let Object::Dictionary(mut field) = self.document.resolve(entry) else {
            return Some(entry.clone());
        };
        let signature = match self.document.get_key(&field, "FT").as_name() {
            Some(kind) => *kind == "Sig",
            None => signature,
        };
        let goes = match self.going {
            Some(going) => going(place, &field),
            None => signature && field.get("V").is_some(),
        };
        if goes {
            self.goes(entry, depth);
            return None;
        }
        let kids = self.document.get_key(&field, "Kids");
        let Some(kids) = kids.as_array() else {
            self.waiting |= signature;
            return Some(entry.clone());
        };
        self.waiting |= signature;
        let Some(shorter) = self.shorter(kids, signature, depth.saturating_add(1)) else {
            return Some(entry.clone());
        };
        if shorter.is_empty() {
            self.goes(entry, depth);
            return None;
        }
        field.insert(Name::new(&b"Kids"[..]), Object::Array(shorter.into()));
        match place {
            Some(place) => {
                self.changed.insert(place, Object::Dictionary(field));
                Some(entry.clone())
            }
            None => Some(Object::Dictionary(field)),
        }
    }

    /// Takes `entry` out with its signature and everything beneath it.
    fn goes(&mut self, entry: &Object, depth: usize) {
        if let Some(id) = entry.as_reference() {
            let place = self.document.place_of(id).0;
            let new = self.gone.insert(id);
            if !(self.gone.insert(place) || new) {
                return;
            }
        }
        let resolved = self.document.resolve(entry);
        let Some(field) = resolved.as_dict() else {
            return;
        };
        // The value of another field may be another's as well.
        if self.going.is_none()
            && let Some(signature) = field.get("V").and_then(Object::as_reference)
        {
            self.gone.insert(signature);
            self.gone.insert(self.document.place_of(signature).0);
        }
        if depth >= MAX_FIELD_DEPTH {
            return;
        }
        if let Some(kids) = self.document.get_key(field, "Kids").as_array() {
            for kid in kids {
                self.goes(kid, depth.saturating_add(1));
            }
        }
    }

    /// The pages' lists without the boxes of what is signed.
    fn boxes(&mut self) {
        for page in Pages::new(self.document).every().iter().flatten() {
            let list = listed(self.document, &page.dict);
            let kept: Vec<Object> = list
                .iter()
                .filter(|entry| {
                    let goes = self.names_one_gone(entry) || self.is_one_to_go(entry);
                    if goes {
                        self.goes(entry, 0);
                    }
                    !goes
                })
                .cloned()
                .collect();
            if kept.len() == list.len() {
                continue;
            }
            let Some(place) = page.id.map(|id| self.document.place_of(id).0) else {
                continue;
            };
            if let Object::Dictionary(mut dict) = self.document.get(place) {
                dict.insert(Name::new(&b"Annots"[..]), Object::Array(kept.into()));
                self.changed.insert(place, Object::Dictionary(dict));
            }
        }
    }

    /// Whether `entry` refers to what goes.
    fn names_one_gone(&self, entry: &Object) -> bool {
        entry.as_reference().is_some_and(|id| {
            self.gone.contains(&id) || self.gone.contains(&self.document.place_of(id).0)
        })
    }

    /// Whether `entry` of a page's list is one [`Self::going`] answers for, or the box of a
    /// signature, whether or not the form names it: §12.7.4.1 has both entries stand in the box or in a field above it.
    fn is_one_to_go(&self, entry: &Object) -> bool {
        let Object::Dictionary(mut at) = self.document.resolve(entry) else {
            return false;
        };
        if let Some(going) = self.going {
            return going(
                entry.as_reference().map(|id| self.document.place_of(id).0),
                &at,
            );
        }
        let subtype = self.document.get_key(&at, "Subtype");
        if subtype.as_name().is_none_or(|name| *name != "Widget") {
            return false;
        }
        let (mut kind, mut signed) = (None, false);
        for _ in 0..MAX_FIELD_DEPTH {
            kind = kind.or_else(|| self.signature_kind(&at));
            signed |= at.get("V").is_some();
            match self.document.get_key(&at, "Parent") {
                Object::Dictionary(parent) => at = parent,
                _ => break,
            }
        }
        signed && kind == Some(true)
    }

    /// Whether the field type `field` itself states is a signature's.
    fn signature_kind(&self, field: &Dictionary) -> Option<bool> {
        let kind = self.document.get_key(field, "FT");
        kind.as_name().map(|kind| *kind == "Sig")
    }
}
