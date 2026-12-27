//! Marked-content sequences: a `BDC` operand read as a property list, and the language and replacement text it states.

use pdf_syntax::Dictionary;
use pdf_syntax::Object;
use pdf_syntax::Site;
use std::borrow::Cow;

use crate::repairs;

use super::{
    Context, MAX_MARK_DEPTH, Mark, MarkedIdentifier, MarkedLanguage, Observation, Operands,
    PropertyList, Walk,
};

impl Walk<'_> {
    /// Opens one of §14.6.1's marked-content sequences, with what its property list says.
    pub(super) fn begin_marked(&mut self, operands: &Operands<'_>, context: &Context<'_>) {
        let mark = match self.property_list(operands, context) {
            // `BMC`, whose sequence carries no property list at all: §14.6.1 gives it a tag and
            // nothing else, so nothing it encloses is covered by anything.
            PropertyList::Absent => Mark::default(),
            PropertyList::Unreadable => Mark {
                settles: true,
                ..Mark::default()
            },
            PropertyList::Read(list) => {
                self.note_language(&list, context.page);
                let replacement = self.document.get_key(&list, "ActualText");
                Mark {
                    // §14.9.4 puts the entry in the property list of a sequence, and what it
                    // replaces is everything the sequence encloses. The *value* is not read
                    // here: whether it is a text string or a name is that rule's question, and
                    // this one is only whether the entry stands.
                    settles: !replacement.is_null(),
                    //
                    // The clause attaches it "with a Span tag", and Errata Collection 3 with an
                    // Artifact one: under another tag a reader need not take it (ADR 10150).
                    replaces: matches!(replacement, Object::String(_))
                        && operands
                            .first()
                            .is_some_and(|tag| matches!(tag.as_slice(), b"Span" | b"Artifact")),
                    identifier: self
                        .document
                        .get_key(&list, "MCID")
                        .as_integer()
                        .map(|mcid| MarkedIdentifier {
                            page: context.page,
                            stream: context.object,
                            mcid,
                        }),
                    suppressed: 0,
                }
            }
        };
        if self.marks.len() < MAX_MARK_DEPTH {
            self.marks.push(mark);
        } else if let Some(top) = self.marks.last_mut() {
            top.suppressed = top.suppressed.saturating_add(1);
            top.settles = true;
            self.cut(
                &repairs::SURVEY_MARK_DEPTH,
                Site::Content(context.object),
                MAX_MARK_DEPTH,
            );
        }
    }

    /// §14.6.2's property list, written into the operands or named through the resources.
    ///
    /// **A named list is read through [`Walk::look_up`]**, so a name the `/Properties`
    /// subdictionary does not define is recorded as a miss and the stream as having referenced a
    /// resource — the two facts ISO 19005 section 6.2.2's rows read. ISO 32000-2 §7.8.3's
    /// Table 34 lists `/Properties` among a resource dictionary's categories, and §14.6.2 makes
    /// the name form of a property list "a named resource" of it, so the clause's "all named
    /// resources referenced by this content stream" includes it. `issue14438`'s annotation
    /// appearance, `/OC /MC0 BDC` with no `/Properties` at all, is the document this was missing
    /// (`doc/adr/2684`).
    pub(super) fn property_list<'o>(
        &mut self,
        operands: &Operands<'o>,
        context: &Context<'_>,
    ) -> PropertyList<'o> {
        if let Some(inline) = operands.property {
            return PropertyList::Read(Cow::Borrowed(inline));
        }
        // §14.6.2's second form: the tag and then a name, so the name is the last of the two —
        // whatever the tag was written as, because the operand the operator reads as its
        // property list is the last one, and a tag written as a number does not make the name
        // after it any less a named resource (`issue17679_2`'s `123 /oc1 BDC`, ADR 3396).
        if !operands.named_property {
            return PropertyList::Absent;
        }
        let Some(name) = operands.names.last() else {
            return PropertyList::Absent;
        };
        let found = self.look_up("Properties", name, context, context.what);
        let Some(found) = found else {
            return PropertyList::Unreadable;
        };
        let direct = crate::named(self.document, &found).is_none();
        match self.document.resolve(&found) {
            Object::Dictionary(dict) => {
                // A list written straight into the `Properties` table is no object, so nothing
                // that walks the cross-reference table reads its `/ActualText` (ADR 9587).
                if direct && let Some(text) = self.document.get_key(&dict, "ActualText").as_string()
                {
                    self.note_actual_text(text, context.page);
                }
                PropertyList::Read(Cow::Owned(dict))
            }
            _ => PropertyList::Unreadable,
        }
    }

    /// Keeps a `/Lang` a marked-content property list stated, once per page and value.
    ///
    /// ISO 19005-2 section 6.7.4 requires a `/Lang` that is present to be a language identifier
    /// wherever it stands, and a property list is one of the three places it can stand.
    pub(super) fn note_language(&mut self, list: &Dictionary, page: usize) {
        let stated = self.document.get_key(list, "Lang");
        if stated.is_null() {
            return;
        }
        let value = stated
            .as_string()
            .map(<[u8]>::to_vec)
            .ok_or_else(|| stated.type_name());
        if !self.first_time(Observation::Language(page, value.clone())) {
            return;
        }
        self.survey.languages.push(MarkedLanguage { page, value });
    }
}
