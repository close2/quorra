//! Table 50's marked-content operators, §14.6, and what the sections they open and close record.

use super::machine::Machine;
use super::operands::name_at;

use pdf_syntax::{Dictionary, Name, Object};

use crate::content::ledger::{Marks, Replaced};
use crate::content::marked::{Accessible, Closed, Marked};
use crate::content::text::Replacement;

use crate::content::reader::Operator;
use crate::content::report::{ArtifactSource, ArtifactSpan, MarkedSpan, Presence, Unsupported};

use crate::content::Interpreter;

/// Most marked-content sections open at once before a further one is opened unread.
///
/// Table 50's `BMC` and `BDC` nest, and the standard sets them no depth: ISO 32000-2 §C.2's Table
/// C.1 leaves every nested construct to the processor, and the one figure it prints is the
/// graphics state's 28, which `MAX_STATE_DEPTH`'s 256 already stands nine times above; this is
/// the same number for the same reason. An open `BDC` holds what it read from its property list —
/// §14.9's replacement text and descriptions, an artifact, associated files — until its `EMC`, so
/// without a depth 4096 sections naming one list with a mebibyte of `/ActualText` held four
/// gibibytes from a stream of kilobytes (review 2491, Q08). Past the bound a section still opens,
/// so that its `EMC` closes it and not an outer one, and §8.11.3.2's optional content is still
/// asked of it, because that decides what is drawn; nothing else is read from its list, and the
/// page reports the bound by name (ADR 4327).
const MAX_MARKED_DEPTH: usize = 256;

impl Interpreter<'_> {
    /// The marked-content operators of Table 50 (ISO 32000-2 §14.6): `MP`, `DP`, `BMC`, `BDC` and
    /// `EMC`.
    pub(super) fn run_marked_content_op(
        &mut self,
        operator: Operator,
        operands: &[Object],
        resources: &Dictionary,
        machine: &mut Machine,
    ) {
        let Machine {
            marked,
            replaced_ends_at,
            ..
        } = machine;
        match operator {
            // §8.11.3.2: a marked-content section is optional content when its tag is
            // `OC` and its property list names a group or a membership dictionary.
            // Because a group is an indirect object, the operand is a *name* into the
            // resource dictionary's `/Properties`; an inline dictionary cannot carry
            // one, so it governs nothing.
            Operator::BeginMarkedProperties => {
                self.begin_marked_properties(operands, resources, marked, *replaced_ends_at);
            }
            Operator::BeginMarked if marked.len() >= MAX_MARKED_DEPTH => {
                self.note(Unsupported::LimitReached {
                    limit: "MAX_MARKED_DEPTH",
                });
                marked.push(Marked {
                    starts_at: self.text.len(),
                    ..Marked::default()
                });
            }
            Operator::BeginMarked => {
                let tag = name_at(operands, 0);
                let tag = tag.as_ref().map_or(&[][..], Name::as_bytes);
                // The generic forms: `/Artifact BMC` states an artifact with no property
                // list, and `/ReversedChars BMC` is the form §14.8.2.5.3's own EXAMPLE uses.
                let reversed = tag == b"ReversedChars";
                marked.push(Marked {
                    starts_at: self.text.len(),
                    artifact: (tag == b"Artifact").then(crate::structure::Artifact::default),
                    reversed,
                    ..Marked::default()
                });
                if reversed {
                    self.reversed_chars = self.reversed_chars.saturating_add(1);
                }
            }
            Operator::EndMarked => self.end_marked_content(marked, replaced_ends_at),
            // `MP` and `DP` mark a point in the stream and carry structure rather than drawing.
            _ => {}
        }
    }

    /// `BDC`: opens a marked-content section whose property list may govern optional content
    /// (§8.11.3.2), name an artifact (§14.8.2.2.2), reverse its characters (§14.8.2.5.3), carry
    /// replacement text and descriptions (§14.9), an identifier (§14.7.5.2) or associated files
    /// (§14.13.5).
    ///
    /// §14.6.2 gives the operand two forms, a dictionary inline or a name under `/Properties`,
    /// and every entry below is read from the one list that resolves to; it is looked up once,
    /// here, rather than once for each entry that wants it (ADR 8685).
    fn begin_marked_properties(
        &mut self,
        operands: &[Object],
        resources: &Dictionary,
        marked: &mut Vec<Marked>,
        replaced_ends_at: Option<usize>,
    ) {
        // A *tag* is one of the standard's own names rather than a resource name, so
        // it is compared against an ASCII literal — as bytes, which §7.3.5 makes the
        // comparison a name has ("an exact binary match") and which costs nothing.
        let tag = name_at(operands, 0);
        let tag = tag.as_ref().map_or(&[][..], Name::as_bytes);
        let hides = self.hides_optional_content(tag, operands, resources);
        if marked.len() >= MAX_MARKED_DEPTH {
            self.note(Unsupported::LimitReached {
                limit: "MAX_MARKED_DEPTH",
            });
            marked.push(Marked {
                hides,
                starts_at: self.text.len(),
                ..Marked::default()
            });
            if hides {
                self.hidden = self.hidden.saturating_add(1);
            }
            return;
        }
        let operand = operands.get(1);
        let list = self.property_list(resources, operand);
        let mut section = self.read_property_list(tag, hides, list.as_ref(), resources, operand);
        section.follows = replaced_ends_at;
        // §14.6.2: a property list named by the operand "shall be defined as a named resource
        // in the Properties subdictionary"; one the resources do not hold states nothing, and an
        // optional-content sequence naming it is shown (`hides` above). A resource that is an
        // array is no property list either — Issue #374's NOTE 4: "a marked-content property list
        // is always a dictionary" — so an `AF` section naming §14.13.10's EXAMPLE 2 array is told
        // this too, while `associated_files` keeps the files the array names (ADR 8728).
        if list.is_none() && matches!(operand, Some(Object::Name(_))) {
            self.say_repair(&crate::repair::PROPERTY_LIST_UNRESOLVED);
        }
        self.open_marking(section.mcid, section.records.is_some());
        let reversed = section.reversed;
        marked.push(section);
        if hides {
            self.hidden = self.hidden.saturating_add(1);
        }
        if reversed {
            self.reversed_chars = self.reversed_chars.saturating_add(1);
        }
    }

    /// Whether a `BDC` hides what it encloses: §8.11.3.2's optional content, a section tagged
    /// `OC` whose property list is a group or a membership dictionary the configuration turns
    /// off.
    ///
    /// The one lookup that does not read the list's value: a group is an indirect object, and
    /// what decides its state is which object it is, so the operand is resolved to its
    /// reference and not to the dictionary [`Self::property_list`] returns.
    fn hides_optional_content(
        &mut self,
        tag: &[u8],
        operands: &[Object],
        resources: &Dictionary,
    ) -> bool {
        tag == b"OC"
            && name_at(operands, 1).is_some_and(|name| {
                self.unresolved_resource(resources, "Properties", &name)
                    .is_some_and(|oc| !self.shows_optional_content(&oc))
            })
    }

    /// The section a `BDC` opens: what its tag and property list (§14.6.2) say of it, each entry
    /// read from `list`, the one dictionary the operand resolved to, beside whether it `hides`
    /// what it encloses and where in the readback it starts.
    ///
    /// Every field is written here rather than over a `Marked::default()`, whose fields this
    /// would replace and so drop: an empty drop is still a call per `BDC`, and it measured as
    /// more instructions than the lookups this function saves (ADR 8685).
    fn read_property_list(
        &self,
        tag: &[u8],
        hides: bool,
        list: Option<&Dictionary>,
        resources: &Dictionary,
        operand: Option<&Object>,
    ) -> Marked {
        // §14.9's four entries, from this list and, where it states none, from the structure
        // element its `/MCID` names.
        let (actual_text, described) = self.accessibility(list);
        // §14.8.2.2.2's two forms of an artifact are `/Artifact BMC` and
        // `/Artifact <<propertyList>> BDC`; this is the second, and the property
        // list is Table 363's.
        let artifact = (tag == b"Artifact").then(|| {
            list.map_or_default(|list| crate::structure::Artifact::read(self.document, list))
        });
        // §14.13.5: "One or more files may be associated with sections of content in
        // a content stream by enclosing those sections between the marked-content
        // operators BDC and EMC … with a marked-content tag of AF." NOTE 2 is why
        // this is on `BDC` alone: "[t]he BMC operator does not take properties and
        // therefore cannot be used with the AF key." The *tag* is `AF`; the key
        // inside the property list is `/MCAF` since Errata Collection 3, and the
        // two are not the same word by accident — see
        // `attachment::associated_in_property_list`. A named resource that is the
        // array itself is the clause's own example's form (ADR 1461).
        let associated = if tag == b"AF" {
            self.associated_files(resources, operand, list)
        } else {
            Vec::new()
        };
        Marked {
            hides,
            presence: Presence::of(hides || self.is_hidden()),
            starts_at: self.text.len(),
            follows: None,
            mcid: list.and_then(|list| self.marked_content_identifier(list)),
            // §14.9.4's replacement text, which belongs to *extraction* and not to
            // drawing: the marks are unchanged and what a reader copies is not.
            actual_text_owner: actual_text.as_ref().and_then(|(_, owner)| *owner),
            actual_text_languages: actual_text
                .as_ref()
                .map_or_default(|((_, languages), _)| languages.clone()),
            // Taken for such a section alone, so that every other one pays nothing for it.
            records: actual_text.as_ref().map(|_| self.records_mark()),
            actual_text: actual_text.map(|((text, _), _)| text),
            described,
            descriptions_before: self.described.len(),
            described_elements_before: self.described_elements.len(),
            artifact,
            reversed: tag == b"ReversedChars",
            associated,
        }
    }

    /// §14.7.5.2's `/MCID`, as a property list states it.
    pub(in crate::content) fn marked_content_identifier(&self, list: &Dictionary) -> Option<i64> {
        self.document
            .integer(&self.document.get_key(list, "MCID"), self.content_site())
    }

    /// `EMC`: closes the innermost marked-content section, and records what it enclosed over the
    /// range of the readback it covered.
    fn end_marked_content(
        &mut self,
        marked: &mut Vec<Marked>,
        replaced_ends_at: &mut Option<usize>,
    ) {
        if let Some(mut section) = marked.pop() {
            if section.hides {
                self.hidden = self.hidden.saturating_sub(1);
            }
            if section.reversed {
                self.reversed_chars = self.reversed_chars.saturating_sub(1);
            }
            // "The ActualText value shall be used as a replacement, not a
            // description, for the content" — so whatever the enclosed operators
            // read back is discarded and the stated text stands in its place.
            let replaced_here = section.actual_text.is_some();
            // Before this section's own element is asked for, which one inside may have named.
            if let Some(records) = section.records {
                self.forget_replaced_elements(records);
            }
            let mut replacement_languages = Vec::new();
            let mut replaced = None;
            // §14.9.4 substitutes a structure element's `/ActualText` for the whole of the
            // content the element encloses, so where the element owns several content items
            // the first one met carries the replacement and the rest are replaced by nothing
            // rather than repeating it (ADR 2976).
            let repeated = section
                .actual_text_owner
                .is_some_and(|owner| !self.replaced_elements.insert(owner));
            if let Some(replacement) = section.actual_text.take()
                && let Some(records) = section.records
                && section.starts_at <= self.text.len()
            {
                let replacement = if repeated { String::new() } else { replacement };
                // "If each of two (or more) consecutive structure or marked-content
                // sequences has an ActualText entry, they shall be treated as if no
                // word break is present between them." The space between them is no
                // content of either sequence — it is what the *placement* pass
                // inferred from the gap the glyphs left, which the cut above kept at
                // this section's start (ADR 1948) — so the clause is asking for it to
                // go. Only whitespace is removed, and only where the replacement before
                // this section ended where this one's text began: a real character between
                // the two means they are not consecutive. A replaced section inside this one
                // is no such replacement, since this one's text takes its place.
                let replaced_from = self.replace_content(&Replacement {
                    text: &replacement,
                    starts_at: section.starts_at,
                    records,
                    follows: section.follows,
                });
                // A space shown before the section and taken away with the word break is no longer
                // text of the page, so nothing still open begins after it.
                for open in marked.iter_mut().chain(std::iter::once(&mut section)) {
                    open.starts_at = open.starts_at.min(replaced_from);
                }
                *replaced_ends_at = Some(self.text.len());
                replaced = Some(replaced_from..self.text.len());
                replacement_languages = language_runs(
                    replaced_from,
                    self.text.len(),
                    &section.actual_text_languages,
                );
            } else if !replaced_here && self.text.len() > section.starts_at {
                // Marks were made that no `/ActualText` replaced, so whatever came
                // before is no longer adjacent to whatever comes next.
                *replaced_ends_at = None;
            }
            // Before the section's own description, because the list holds the inner statement
            // first and a run its replacement text states a language for is inside the section:
            // §7.9.2.2.2's escape overrides "the prevailing Lang entry", the section's included,
            // even where the run is the whole replacement and the two ranges are equal.
            self.described.extend(replacement_languages);
            // §14.9.3's and §14.9.5's substitutions are recorded over the range
            // rather than applied to it: they are what the page is *spoken* as,
            // and the text a person copies is unchanged by either.
            if let Some(described) = section.described {
                self.record_description(
                    described,
                    section.starts_at,
                    (
                        section.descriptions_before,
                        section.described_elements_before,
                    ),
                );
            }
            // Last, because the range is over the readback *as it now stands*:
            // an artifact whose section also states an `/ActualText` has had its
            // text replaced by the block above, and a range taken before that
            // would name the text the replacement removed.
            if let Some(artifact) = section.artifact {
                self.artifacts.push(ArtifactSpan {
                    range: section.starts_at..self.text.len(),
                    artifact,
                    // §14.8.2.2.2's first sentence: the producer said so, with one of
                    // the two methods it names.
                    found: ArtifactSource::Declared,
                });
            }
            // §14.7.5.2's identifier over the same range, for the same reason and
            // after the same replacements: this is where a structure element's
            // content actually is in the readback.
            let closed = self.close_marking(section.mcid, section.records.is_some());
            if let Some(ledger) = self.ledger
                && let Some(span) = replaced
            {
                ledger.borrow_mut().replaced_by(Replaced {
                    span,
                    marks: closed.as_ref().map_or(Marks::Nothing, Closed::marks),
                });
            }
            if let Some(mcid) = section.mcid
                && let Some(closed) = closed
            {
                self.marked.push(MarkedSpan {
                    mcid,
                    // The identifier is unique "within its content stream" and no
                    // further, so which stream this is is half the key.
                    stream: self.stream,
                    range: section.starts_at..self.text.len(),
                    drawn: closed.drawn,
                    enclosed_a_refusal: closed.enclosed_a_refusal,
                    presence: section.presence,
                });
            }
            // §14.13.5's files belong to the graphics objects the section enclosed,
            // so like an artifact they are recorded over the range rather than
            // changing anything drawn.
            for attachment in section.associated {
                self.associated
                    .push((section.starts_at..self.text.len(), attachment));
            }
        } else {
            // Table 352's `BMC` and `BDC` are each "terminated by a balancing EMC operator",
            // and this one balances nothing.
            self.say_repair(&crate::repair::MARKED_CONTENT_UNBALANCED);
        }
    }
}

impl Interpreter<'_> {
    /// Records what a section that began at `starts_at` of the readback and closes here is spoken as.
    /// `before` is how many descriptions, and how many elements' phrases, the page had when it opened.
    fn record_description(
        &mut self,
        mut described: Accessible,
        starts_at: usize,
        (descriptions, elements): (usize, usize),
    ) {
        // A phrase is spoken for all this section encloses, so a phrase inside it is not spoken, and
        // the next item of that one's element outside is the first again (ADR 10603).
        if described.alt.is_some() || described.expansion.is_some() {
            self.described_elements.truncate(elements);
        }
        // §14.9.3 makes an element's description "a complete (or whole) word or phrase
        // substitution for the current element", so where the element owns several content items the
        // first one met is spoken as it and the rest as nothing — the construction §14.9.4's
        // `/ActualText` takes (ADR 3625).
        if described
            .phrase_owner
            .is_some_and(|owner| !self.described_elements.insert(owner))
        {
            described.alt = Some((String::new(), Vec::new()));
            described.expansion = None;
        }
        // `Described::phrase` speaks `/Alt` over `/E`, so the languages its escapes state are the
        // chosen string's.
        let phrase_languages = described
            .alt
            .as_ref()
            .or(described.expansion.as_ref())
            .map_or_default(|(_, languages)| languages.clone());
        if self.text.len() == starts_at {
            self.nest_descriptions_of_no_text(descriptions, &described);
        }
        self.described.push(crate::accessibility::Described {
            range: starts_at..self.text.len(),
            alt: described.alt.map(|(text, _)| text),
            expansion: described.expansion.map(|(text, _)| text),
            language: described.language,
            phrase_languages,
        });
    }

    /// Applies to the descriptions recorded since `from` what the section `outer` around them
    /// states, where neither it nor they enclose any text: a described group of paths inside a
    /// described figure.
    ///
    /// Their ranges are one empty range, so the list alone reads them as sequences in a row
    /// (ADR 9758), and the nesting is known here only. A phrase of the outer one is spoken "for the
    /// current element", all it encloses included, and its language governs what states none.
    fn nest_descriptions_of_no_text(&mut self, from: usize, outer: &Accessible) {
        if outer.alt.is_some() || outer.expansion.is_some() {
            self.described.truncate(from.min(self.described.len()));
            return;
        }
        if outer.language.is_none() {
            return;
        }
        for inner in self.described.iter_mut().skip(from) {
            if inner.language.is_none() {
                inner.language.clone_from(&outer.language);
            }
        }
    }
}

/// The §14.9.2 spans a replacement text's §7.9.2.2.2 language escapes describe, once it sits in
/// the readback at `from..to`: each escape's language governs from its offset to the next one's,
/// the last to the end of the replacement.
fn language_runs(
    from: usize,
    to: usize,
    languages: &[(usize, String)],
) -> Vec<crate::accessibility::Described> {
    languages
        .iter()
        .enumerate()
        .map(|(index, (offset, language))| {
            let end = languages
                .get(index.saturating_add(1))
                .map_or(to, |(next, _)| from.saturating_add(*next).min(to));
            crate::accessibility::Described {
                range: from.saturating_add(*offset).min(to)..end,
                alt: None,
                expansion: None,
                language: Some(language.clone()),
                phrase_languages: Vec::new(),
            }
        })
        .collect()
}
