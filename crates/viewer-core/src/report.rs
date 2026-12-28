//! Wording what a page could not draw.
//!
//! Trap 5 says every layer reports what it could not handle. Those reports are structured
//! values, one per clause that could not be honoured, and somewhere they have to become a
//! sentence a person reads. That happens here rather than in a host, for the reason every
//! shared decision in this tree lives one level down from its consumers: three hosts wording
//! [`Unsupported`] three ways would be three answers to one question, and two of them would be
//! out of date.
//!
//! It happens here rather than in `pdf-model` for the opposite reason. A sentence for a person
//! is a presentation decision — it chooses a length, a tone, and what to leave out — and
//! `pdf-model` is where PDF semantics live, not where a status bar is written.

use pdf_model::Unsupported;

/// The sentence for a colour space not read as stated: what the colour layer refused, the bound
/// that refused it or that this reader does not read it, and what stood in (review 2495's L08,
/// ADR 5958).
fn colour_space(name: &str, refusal: Option<&pdf_model::refusal::Refusal>) -> String {
    use pdf_model::refusal::{Fallback, Refused};
    let Some(refusal) = refusal else {
        return format!(
            "the colour space {name} could not be read, and a grey was drawn in its place"
        );
    };
    let what = match refusal.refused {
        Refused::Profile => "its ICC profile",
        Refused::TintTransform | Refused::TintOutputs => "its tint transform",
        Refused::AlternateSpace => "its alternate space",
        Refused::InkDescription => "what its attributes dictionary gives for one of its inks",
        Refused::DefaultSpace => "the default space the page gives for a device space",
    };
    let unread = match refusal.refused {
        Refused::TintOutputs => "does not give the components of its alternate space",
        Refused::AlternateSpace => "is missing or could not be read",
        Refused::Profile
        | Refused::TintTransform
        | Refused::InkDescription
        | Refused::DefaultSpace => "is not one this reader reads",
    };
    let why = refusal.bound.map_or_else(
        || unread.to_owned(),
        |bound| format!("passed this reader's bound {bound}"),
    );
    let instead = match refusal.fallback {
        Fallback::Alternate => "its /Alternate was drawn (§8.6.5.5)",
        Fallback::DeviceOfComponents => "the device space of its /N was drawn (§8.6.5.5)",
        Fallback::Inks => {
            "each of its inks was drawn on its own, as a grey where the file says nothing else of it"
        }
        Fallback::WithoutTheDescription => "it was drawn without that (§8.6.6.5)",
        Fallback::WithoutTheDefault => "the device space itself was drawn (§8.6.5.6)",
        // The name is of the intent's own entry, and of the image, rather than of a space.
        Fallback::WithoutTheIntent => {
            return format!(
                "{name} {why}, and the page's device colours were drawn without it (§14.11.5)"
            );
        }
        Fallback::NextSpecification => {
            return format!(
                "the image {name}: {what} {why}, and its next colour specification, or the device \
                 space of its channels, was drawn (§7.4.9)"
            );
        }
    };
    format!("the colour space {name}: {what} {why}, and {instead}")
}

/// The sentence for a departure the interpreter read past (`Interpretation::repaired`): the file's,
/// and nothing was left undrawn, so the class's clause and what was read in its place are the
/// whole of what a person can act on (review 2194's T05, ADR 6213).
pub(crate) fn describe_repair(class: &pdf_syntax::RepairClass) -> String {
    format!(
        "the page departs from {} and was read past: {}",
        class.clause, class.read_instead
    )
}

/// The sentence for a content stream drawn as far as it decoded: the bytes on the page are the
/// producer's own and what is missing is everything past the damage (§7.8.2, ADR 0359) — or, where
/// the filter reached its end-of-data, nothing is missing and the error is over what was drawn
/// (ADRs 0836, 2438) — or, for deflate data without its zlib wrapper, nothing is missing and no
/// byte is in doubt, only the framing §7.4.4.1 names (ADR 3290).
fn damaged_content_stream(stream: &pdf_model::content::DamagedStream) -> String {
    if matches!(stream.damage, pdf_syntax::Damage::Unframed) {
        format!(
            "{} decoded whole, {} byte(s), as deflate data without the zlib header and checksum              §7.4.4.1 asks it to carry; what is on the page is every byte the data holds",
            stream.detail, stream.kept
        )
    } else if stream.damage.stops_short() {
        format!(
            "{} decoded only {} byte(s) before it was {:?}, and the rest of it is not on the page",
            stream.detail, stream.kept, stream.damage
        )
    } else {
        format!(
            "{} decoded whole, {} byte(s), and its filter reported {:?} over them, so what is on \
             the page may not be what the producer wrote",
            stream.detail, stream.kept, stream.damage
        )
    }
}

/// One sentence naming what could not be drawn.
///
/// Deliberately says what is *missing from the page* rather than what the interpreter did,
/// because the question a person has is whether what they are looking at is the document.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per report kind, each a sentence: split, the kinds would be read in two places"
)]
pub(crate) fn describe(item: &Unsupported) -> String {
    match item {
        Unsupported::Text { operations } => {
            format!("{operations} text operation(s) were not drawn")
        }
        Unsupported::Image { name } => format!("an image ({name}) was not drawn"),
        Unsupported::Shading { name } => format!("a shading or pattern ({name}) was not drawn"),
        Unsupported::ColourSpace { name, refusal } => colour_space(name, refusal.as_ref()),
        // Drawn, and worded so: the gradient is on the page and the wash the file asked for
        // around it is not (§8.7.4.3).
        Unsupported::ShadingBackground { detail } => format!(
            "a shading pattern's background colour was not painted around it, so less was \
             painted than asked for: {detail}"
        ),
        Unsupported::Operator { operator } => {
            format!("the operator {operator} is not implemented")
        }
        Unsupported::OperandShortfall {
            operator,
            given,
            takes,
        } => format!(
            "the operator {operator} was given {given} operand(s) where it takes {takes}, so it \
             was not carried out as written (§7.8.2)"
        ),
        Unsupported::ColourOperands {
            stroking,
            given,
            takes,
        } => colour_operands(*stroking, *given, *takes),
        Unsupported::PatternOperands { stroking, given } => {
            let which = if *stroking {
                "stroking"
            } else {
                "non-stroking"
            };
            format!(
                "a {which} colour in a Pattern space was given {given} number(s) and no pattern \
                 name, which names no colour, so the colour in force was kept (§8.6.8)"
            )
        }
        // The file's: §8.7.4.5.5 calls a stream of other than whole triangles an error, and the
        // fault's own sentence names its clause.
        Unsupported::MalformedMesh { name, fault } => {
            format!("the mesh shading {name} was drawn as far as its stream's fault: {fault}")
        }
        Unsupported::MalformedInlineImage { detail } => {
            format!("an inline image was not drawn: {detail} (§8.9.7)")
        }
        Unsupported::Font { detail } => format!("a font was not drawn: {detail}"),
        // §8.10.4: what is on the page is the proxy the producer put there for exactly this
        // case, so the sentence says which page is missing and why rather than calling it a
        // failure — except for the one shape that *did* draw, where what it says is Table 95's
        // own warning.
        Unsupported::ReferenceXObject { detail } => {
            format!("a page imported from another file: {detail}")
        }
        Unsupported::Content { issue } => {
            format!("part of the page's content is missing: {issue:?}")
        }
        // ADR 4337: the object number names which annotation, since a page may hold many of one
        // subtype; the page is the sentence's context, said by whoever carries it.
        Unsupported::Annotation {
            object: Some(object),
            detail,
        } => format!(
            "an annotation (object {}) was not drawn: {detail}",
            object.number
        ),
        Unsupported::Annotation {
            object: None,
            detail,
        } => format!("an annotation was not drawn: {detail}"),
        // ADR 4338 point 3: drawn, and drawn from the value rather than from the stream the
        // file stores, which is what the sentence has to say.
        Unsupported::AppearanceRepaired { object, detail } => match object {
            Some(object) => format!(
                "an annotation (object {}) was drawn from its field's value instead of its \
                 appearance: {detail}",
                object.number
            ),
            None => format!(
                "an annotation was drawn from its field's value instead of its appearance: \
                 {detail}"
            ),
        },
        Unsupported::Guidelines { detail } => format!("a guideline is not as stated: {detail}"),
        // Worded as *something is missing* rather than as *the page stopped*, because both
        // shapes reach here: `MAX_TILE_COPIES` ends a tiling and `MAX_FORM_DEPTH` a nested
        // stream, while `max_clips` and `max_cmap_ranges` leave the page drawn to its end with a
        // clip unapplied or a code sent to CID 0 (ADR 0963). No count of operators reaches here:
        // a page is never refused for its length (ADR 1809).
        Unsupported::LimitReached { limit } => format!(
            "the page reached this program's {limit} bound, so part of what the document asked \
             for is not on it"
        ),
        // The run stopped, so the sentence says so; the two numbers are what tell a bomb from a
        // page that wanted a little more than the bound (ADR 1507).
        Unsupported::ListBytes { charged, bound } => format!(
            "the page built {charged} bytes of drawing and its text where this program allows \
             {bound} (MAX_LIST_BYTES), so it stopped and part of what the document asked for is \
             not on it"
        ),
        // The account's lines are named, so the sentence says which of the page's residents
        // filled the worker's share rather than only that something did (ADR 4485).
        Unsupported::ResidentBytes { lines, total } => format!(
            "the page kept {} bytes alive at once where this program allows {total} \
             (RESIDENT_BYTES) — {} of drawing and text, {} of images, {} of fonts, {} of colour \
             tables and {} of saved graphics states — so it stopped and part of what the document \
             asked for is not on it",
            lines.total(),
            lines.list,
            lines.rasters,
            lines.fonts,
            lines.colour_tables,
            lines.state_stacks
        ),
        // The interactive viewer states no allowance (ADR 1809), so this is a sentence for a
        // host that drew through this crate and stated one (ADR 6709).
        Unsupported::FormEntryAllowance(refusal) => refusal.to_string(),
        Unsupported::NestingCycle { stream } => format!(
            "{stream} draws itself again from inside itself, so the page stopped it at this \
             program's MAX_FORM_DEPTH bound and part of what it asked for is not on it"
        ),
        // Both of these are drawn — they say the picture is *nearly* right, which is a
        // different sentence from the ones above and has to read like one.
        Unsupported::TextKnockout { glyphs } => format!(
            "{glyphs} glyph(s) were composited against the page rather than knocked out of it \
             (§9.3.8)"
        ),
        Unsupported::CompositedInParts { detail } => {
            format!("{detail} was composited in parts, which §11.6.2 makes one object")
        }
        Unsupported::SoftMask { detail } => {
            format!("a soft mask was not applied, so more was painted than asked for: {detail}")
        }
        Unsupported::TransparencyGroup { detail } => {
            format!("a transparency group was drawn as an isolated one: {detail}")
        }
        // The one report whose subject is the *file* rather than this program, which is why it
        // is worded as a statement about the document: §7.8.3 obliges a content stream's
        // resource dictionary to define every name its operators use, and this one did not.
        Unsupported::MissingResource { category, detail } => {
            format!("the document names a /{category} resource it does not define: {detail}")
        }
        Unsupported::UnreadableBlackGeneration { detail } => format!(
            "the document states a black generation or undercolour removal that is not a \
             function, and the one in force was kept: {detail}"
        ),
        Unsupported::UnknownBlendMode { detail } => format!(
            "the document names a blend mode §11.6.3 does not list, drawn as Normal: {detail}"
        ),
        // The file's, like the black generation above: §7.10.5.3 makes the three errors the
        // program's, and the sentence is the fault's own, which names the clause.
        Unsupported::FunctionEvaluation { fault } => {
            format!("the document's function met an error for some inputs: {fault}")
        }
        Unsupported::DamagedContentStream { stream } => damaged_content_stream(stream),
        Unsupported::OptionalContent { detail } => {
            format!(
                "optional content was drawn because its visibility could not be decided: {detail}"
            )
        }
        // Drawn too, and every mark is where the producer put it: what is short is §11.7.4's
        // grouping around the special overprinting blend mode, which decides whether a part's
        // kept components see the other part or the backdrop (ADR 1157).
        Unsupported::Overprint { detail } => {
            format!("this page overprints in a way that was painted without its group: {detail}")
        }
        // Drawn, and on the page a person asked for — the simulated press — except that these
        // inks had no plane on it and were printed in their alternate colours (§10.8.3, §11.7.3;
        // ADR 1317).
        Unsupported::SpotColourantsWithoutAPlane { colourants } => format!(
            "the press simulation had no plane for these spot inks, so they were drawn in their \
             alternate colours: {colourants}"
        ),
        // Drawn, with each painting operation's inks simulated on their own rather than as one
        // press prints them where two meet (§10.8.3; ADRs 1229, 1329).
        Unsupported::SeparationGivenUp { reason } => format!(
            "the press simulation could not separate this page, so each mark's inks were \
             simulated on their own: {reason}"
        ),
        // The second report whose subject is the file, and the first about the page as a whole:
        // everything above says a mark is missing or wrong, and this says the *sheet* the marks
        // were placed on is not the producer's (§7.7.3.3, §7.7.3.4; ADR 0389). The
        // `PageDictionary` sentence below is the other one, and can be the *reason* for this one.
        Unsupported::MediaBox { detail } => {
            format!("the document states no page size, so one was chosen for it: {detail}")
        }
        // The fifth about the file, and the widest: every other one names a mark or the sheet,
        // and this says the *page dictionary* is only as much of itself as the file states
        // readably, so any of Table 31's entries may be a default this reader chose (§7.3.7).
        Unsupported::PageDictionary { detail } => {
            format!("this page's dictionary is damaged and was read only in part: {detail}")
        }
        // The third report whose subject is the file. §8.3.4 NOTE 3 says a noninvertible matrix
        // "can result in unpredictable behaviour" and nothing else; what it means on a screen is
        // that the mark's path lands on a line or a point, so this reads as a statement about
        // what the document asked for rather than about something this program declined.
        Unsupported::NoninvertibleMatrix { commands } => format!(
            "{commands} mark(s) are placed by a matrix with no inverse, which collapses them to \
             no area, so nothing was painted where they stand (§8.3.4)"
        ),
        // The fourth about the file, and the sentence has to name what the alternative would
        // have been: §8.5.2.1 gives such a segment no starting point, so drawing one means
        // choosing a place the document never wrote — which is what every library here does.
        Unsupported::UndefinedCurrentPoint { segments } => format!(
            "{segments} path segment(s) were written with no point to start from, which §8.5.2.1 \
             makes an error, so they were left off the page rather than drawn from a corner of it"
        ),
    }
}

/// [`describe`]'s sentence for a colour operator given operands its space does not take (§8.6.8,
/// ADR 2759).
fn colour_operands(stroking: bool, given: usize, takes: usize) -> String {
    let which = if stroking { "stroking" } else { "non-stroking" };
    format!(
        "a {which} colour was given {given} operand(s) where its colour space takes {takes}, so \
         the colour in force was kept (§8.6.8)"
    )
}

#[cfg(test)]
mod tests {
    use super::{colour_space, damaged_content_stream, describe_repair};
    use pdf_model::content::DamagedStream;
    use pdf_syntax::Damage;

    fn stream(damage: Damage) -> DamagedStream {
        DamagedStream {
            detail: String::from("content stream 1 of page 1"),
            damage,
            kept: 120,
        }
    }

    /// ADR 3290: an unframed stream's bytes are not in doubt, so its sentence says what is
    /// missing — the wrapper — in words, never the variant's Debug name, and never the "may not
    /// be what the producer wrote" another whole decode's error earns.
    #[test]
    fn an_unframed_stream_has_a_sentence_of_its_own() {
        let unframed = damaged_content_stream(&stream(Damage::Unframed));
        assert!(!unframed.contains("Unframed"), "{unframed}");
        assert!(unframed.contains("without the zlib header"), "{unframed}");
        assert!(!unframed.contains("may not be"), "{unframed}");
        let checked = damaged_content_stream(&stream(Damage::CheckValue));
        assert!(
            checked.contains("may not be what the producer wrote"),
            "{checked}"
        );
    }

    /// Review 3384's C06 and C04 (ADRs 10474 and 10477): the sentence names the part that was not
    /// used and what was drawn, and of an output intent or an image it speaks as of one.
    #[test]
    fn a_refused_space_is_said_with_what_was_drawn_in_its_place() {
        use pdf_model::refusal::{Fallback, Refusal, Refused};
        let said = |name: &str, refused, fallback| {
            let refusal = Refusal {
                refused,
                bound: None,
                fallback,
            };
            colour_space(name, Some(&refusal))
        };
        assert_eq!(
            said("/Cs1", Refused::AlternateSpace, Fallback::Inks),
            "the colour space /Cs1: its alternate space is missing or could not be read, and each \
             of its inks was drawn on its own, as a grey where the file says nothing else of it"
        );
        assert_eq!(
            said(
                "the output intent's /DestOutputProfile",
                Refused::Profile,
                Fallback::WithoutTheIntent
            ),
            "the output intent's /DestOutputProfile is not one this reader reads, and the page's \
             device colours were drawn without it (§14.11.5)"
        );
        assert_eq!(
            said("/Cs1", Refused::DefaultSpace, Fallback::WithoutTheDefault),
            "the colour space /Cs1: the default space the page gives for a device space is not one \
             this reader reads, and the device space itself was drawn (§8.6.5.6)"
        );
        assert_eq!(
            said("/Im1", Refused::Profile, Fallback::NextSpecification),
            "the image /Im1: its ICC profile is not one this reader reads, and its next colour \
             specification, or the device space of its channels, was drawn (§7.4.9)"
        );
    }

    /// Review 2194's T05 (ADR 6213): a tolerance the interpreter read past is said with the clause
    /// the page departs from and what was read in its place, from the class itself.
    #[test]
    fn a_repair_is_said_with_its_clause_and_what_was_read() {
        let class = &pdf_model::repair::OPERANDS_LEFT_OVER;
        let said = describe_repair(class);
        assert!(said.contains(class.clause), "{said}");
        assert!(said.contains(class.read_instead), "{said}");
    }
}
