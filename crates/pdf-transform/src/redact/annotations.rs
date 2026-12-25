//! The annotations a region takes with it, ISO 32000-2 §12.5.6.23, judged by where they are drawn.
//!
//! An annotation's `/Rect` is not where every one of them is drawn. Table 167's `NoRotate` turns
//! one about its rectangle's upper-left corner on a rotated page, and §12.5.6.4 makes every note
//! behave so; a line, an ink stroke, a polygon, a text markup and a callout state their marks "in
//! default user space" whatever `/Rect` says; a note's icon has a size of its own. So beside the
//! rectangle this asks the reader itself: the annotation is interpreted alone on its page, and the
//! boxes of what was drawn are held against the region (ADR 9975). An annotation goes where either
//! meets it: the marks are the content, and the rectangle is where it answers the pointer and
//! where another reader may draw it.
//!
//! Whether it is shown is not asked. A layer that is off and a flag that hides are a reader's
//! settings, and what they keep from view is in the file for whoever turns them, so an annotation
//! is interpreted as it is when it is seen as well as when it is not (ADR 9960, ADR 9423). Nor is it
//! asked which of its appearances it shows now: the states `/AS` does not name, and what is drawn
//! while the pointer is over it or a button is down (§12.5.5), are each judged in their turn, with
//! every layer shown (ADR 10159).
//!
//! What goes with an annotation is also what is looked for elsewhere in the file: the words it was
//! drawn in, its `/Contents` and `/RC`, and the text a choice field showed for its value.
//!
//! What the reader could not draw has no place to judge. An annotation that stays with such a mark
//! in it is counted, for the report to say so (ADR 10094).

use std::collections::HashSet;

use pdf_model::Page;
use pdf_model::content::{
    FontCache, Interpretation, Unsupported, base_transform, interpret_with_fonts,
    leaves_content_out,
};
use pdf_model::shown_appearance;
use pdf_model::view::ViewState;
use pdf_render::geom::Rect;
use pdf_render::{Command, DisplayList, Transform, marked_bounds};
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::{Document, StreamRole};

use super::{MAX_DEPTH, map_box, overlaps, traces};

/// The annotations of a page a region takes, the `/Redact` ones and the popups aside.
#[derive(Default)]
pub(super) struct Taken {
    /// Those written as Table 31 asks, by reference.
    pub(super) by_reference: Vec<ObjectId>,
    /// The places in `/Annots` of those written directly in it.
    pub(super) direct: HashSet<usize>,
    /// The words they were drawn in or state, a trimmed line each.
    pub(super) words: Vec<String>,
    /// How many that stay the reader did not draw whole, so that a mark of theirs was judged by
    /// their `/Rect` alone.
    pub(super) undrawn: usize,
}

/// Every annotation of `page` that `/Rect` or its drawing puts in one of `boxes`, which are in
/// default user space.
pub(super) fn taken(
    document: &Document,
    page: &Page,
    boxes: &[[f32; 4]],
    form_entries: Option<u64>,
) -> Taken {
    // One for all of them: a page of fields shows many in one font (ADR 9960). It lives for this
    // reading of this document alone, and only what `Taken` names leaves it.
    taken_reading(document, page, boxes, form_entries, &FontCache::new())
}

/// [`taken`], its fonts read through `fonts`.
fn taken_reading(
    document: &Document,
    page: &Page,
    boxes: &[[f32; 4]],
    form_entries: Option<u64>,
    fonts: &FontCache,
) -> Taken {
    let mut taken = Taken::default();
    let annots = document.get_key(&page.dict, "Annots");
    let Some(items) = annots.as_array() else {
        return taken;
    };
    let base = base_transform(page);
    let regions: Vec<[f32; 4]> = boxes.iter().map(|user| map_box(base, *user)).collect();
    let mut state = ViewState::of(document);
    state.set_form_entry_allowance(form_entries);
    // Without a configuration no layer hides anything. Turning every group on is less than that:
    // a membership may show what it names where a group is off (§8.11.2.2, Table 97's `/P`).
    let mut every_layer = ViewState::of(document);
    every_layer.set_form_entry_allowance(form_entries);
    let has_layers = every_layer.optional_content().is_some();
    every_layer.restore_optional_content(None);
    for (index, item) in items.iter().enumerate() {
        let resolved = document.resolve(item);
        let Some(annotation) = resolved.as_dict() else {
            continue;
        };
        let subtype = document.get_key(annotation, "Subtype");
        let subtype = subtype.as_name().map(Name::as_bytes);
        if subtype == Some(b"Redact".as_slice()) {
            continue;
        }
        if subtype == Some(b"Popup".as_slice()) && !traces::meets(document, annotation, boxes) {
            continue;
        }
        let mut drawn = vec![interpret_with_fonts(
            document,
            &only(page, item),
            &state,
            fonts,
        )];
        let unhidden = unhidden(document, annotation);
        let others = other_appearances(
            document,
            // not a repair: the annotation as it stands, where nothing in it hides it.
            unhidden.as_ref().unwrap_or(annotation),
        );
        let seen = (unhidden.is_some() || has_layers)
            .then(|| unhidden.map_or_else(|| item.clone(), Object::Dictionary));
        drawn.extend(
            seen.into_iter()
                .chain(others.into_iter().map(Object::Dictionary))
                .map(|item| {
                    interpret_with_fonts(document, &only(page, &item), &every_layer, fonts)
                }),
        );
        let is_taken = traces::meets(document, annotation, boxes)
            || drawn.iter().any(|drawn| {
                let list = &drawn.display_list;
                marks_meet(list, list.commands(), &regions)
            });
        if !is_taken {
            let is_undrawn = drawn
                .iter()
                .any(|drawn| drawn.unsupported.iter().any(leaves_a_mark_out))
                || drawn.iter().all(|drawn| {
                    drawn.display_list.commands().is_empty() && !drawn.unsupported.is_empty()
                });
            taken.undrawn = taken.undrawn.saturating_add(usize::from(is_undrawn));
            continue;
        }
        match item.as_reference() {
            Some(id) => taken.by_reference.push(id),
            None => {
                taken.direct.insert(index);
            }
        }
        for drawn in &drawn {
            taken.words.extend(words(document, annotation, drawn));
        }
    }
    taken.words.sort();
    taken.words.dedup();
    taken
}

/// Whether `note` says that something the file has drawn is missing from the list, rather than
/// there in another colour or grouping, or no mark at all.
///
/// Every kind is written out, so that one added later is decided here.
fn leaves_a_mark_out(note: &Unsupported) -> bool {
    match note {
        Unsupported::Text { .. }
        | Unsupported::Image { .. }
        | Unsupported::MalformedInlineImage { .. }
        | Unsupported::Shading { .. }
        | Unsupported::MalformedMesh { .. }
        | Unsupported::Font { .. }
        | Unsupported::Content { .. }
        | Unsupported::DamagedContentStream { .. }
        | Unsupported::Annotation { .. }
        | Unsupported::NoninvertibleMatrix { .. }
        | Unsupported::UndefinedCurrentPoint { .. }
        | Unsupported::OperandShortfall { .. }
        | Unsupported::LimitReached { .. }
        | Unsupported::FormEntryAllowance(_)
        | Unsupported::NestingCycle { .. }
        | Unsupported::ListBytes { .. }
        | Unsupported::ResidentBytes { .. } => true,
        // Of what a stream names and its resources do not define, a graphics state is no mark.
        Unsupported::MissingResource { category, .. } => *category != "ExtGState",
        // A keyword no table defines draws nothing in any reader. A form that does not decode is
        // told by the same kind, and does.
        Unsupported::Operator { operator } => leaves_content_out(operator),
        // Drawn where the file has it, in another colour, grouping or shape of its own.
        Unsupported::ColourSpace { .. }
        | Unsupported::ShadingBackground { .. }
        | Unsupported::AppearanceRepaired { .. }
        | Unsupported::Guidelines { .. }
        | Unsupported::TextKnockout { .. }
        | Unsupported::CompositedInParts { .. }
        | Unsupported::Overprint { .. }
        | Unsupported::SoftMask { .. }
        | Unsupported::TransparencyGroup { .. }
        | Unsupported::OptionalContent { .. }
        | Unsupported::MediaBox { .. }
        | Unsupported::PageDictionary { .. }
        | Unsupported::ColourOperands { .. }
        | Unsupported::PatternOperands { .. }
        | Unsupported::ReferenceXObject { .. }
        | Unsupported::SpotColourantsWithoutAPlane { .. }
        | Unsupported::SeparationGivenUp { .. }
        | Unsupported::UnreadableBlackGeneration { .. }
        | Unsupported::UnknownBlendMode { .. }
        | Unsupported::FunctionEvaluation { .. } => false,
    }
}

/// `annotation` without what hides it: its `/OC` (§8.11.3.3) and those of Table 167's flags that
/// keep it from the screen. `None` where it states neither.
fn unhidden(document: &Document, annotation: &Dictionary) -> Option<Dictionary> {
    /// Table 167's Invisible, Hidden, `NoView` and `ToggleNoView`, bits 1, 2, 6 and 9.
    const HIDING: i64 = 1 | 1 << 1 | 1 << 5 | 1 << 8;
    let flags = document.get_key(annotation, "F").as_integer().unwrap_or(0);
    if flags & HIDING == 0 && annotation.get("OC").is_none() {
        return None;
    }
    let mut seen = annotation.clone();
    seen.remove("OC");
    seen.insert(Name::new(&b"F"[..]), Object::Integer(flags & !HIDING));
    Some(seen)
}

/// `annotation` once for each appearance stream its `/AP` holds that it does not show now, stated
/// as the normal appearance: Table 170's `/N`, `/R` and `/D` are each a stream or a subdictionary
/// of streams by state.
///
/// A widget is posed as a stamp, whose stream is drawn as the file has it: the text of a field may
/// be laid out again from its value (§12.7.4.3), and then the stream shown is not the one stored,
/// so of a widget the stream it shows is among these too.
fn other_appearances(document: &Document, annotation: &Dictionary) -> Vec<Dictionary> {
    let value = document.get_key(annotation, "AP");
    let Some(appearances) = value.as_dict() else {
        return Vec::new();
    };
    let subtype = document.get_key(annotation, "Subtype");
    let is_widget = subtype.as_name().map(Name::as_bytes) == Some(b"Widget");
    // One stream is often named by several states, and is judged once.
    let mut judged: HashSet<ObjectId> = HashSet::new();
    if !is_widget && let Some((Some(shown), _)) = shown_appearance(document, annotation) {
        judged.insert(shown);
    }
    let resolved = |entry: &Object| document.resolve_as(entry, StreamRole::Appearance);
    let mut others = Vec::new();
    for entry in ["N", "R", "D"]
        .iter()
        .filter_map(|key| appearances.get(key))
    {
        let streams: Vec<Object> = match resolved(entry) {
            Object::Dictionary(by_state) => {
                by_state.iter().map(|(_, stream)| stream.clone()).collect()
            }
            _ => vec![entry.clone()],
        };
        for stream in streams {
            if resolved(&stream).as_stream().is_none()
                || stream.as_reference().is_some_and(|id| !judged.insert(id))
            {
                continue;
            }
            let mut normal = Dictionary::default();
            normal.insert(Name::new(&b"N"[..]), stream);
            let mut posed = annotation.clone();
            posed.insert(Name::new(&b"AP"[..]), Object::Dictionary(normal));
            posed.remove("AS");
            if is_widget {
                posed.insert(
                    Name::new(&b"Subtype"[..]),
                    Object::Name(Name::new(&b"Stamp"[..])),
                );
            }
            others.push(posed);
        }
    }
    others
}

/// `page` with nothing on it but the annotation `item`.
fn only(page: &Page, item: &Object) -> Page {
    let mut page = page.clone();
    page.dict.remove("Contents");
    page.dict.insert(
        Name::new(&b"Annots"[..]),
        Object::Array(vec![item.clone()].into()),
    );
    page
}

/// Whether a mark of `commands`, inside its clip, lies in one of `regions`, all in the display
/// list's space. A mark whose extent cannot be said may lie anywhere, so it does.
fn marks_meet(list: &DisplayList, commands: &[Command], regions: &[[f32; 4]]) -> bool {
    let corners = |rect: Rect| [rect.min.x, rect.min.y, rect.max.x, rect.max.y];
    commands.iter().any(|command| {
        let clip = command.clip().map(|id| list.clip_bounds(id));
        // A clip that admits nothing leaves no mark.
        if matches!(clip, Some(None)) {
            return false;
        }
        if let Command::Group { commands, .. } = command {
            return marks_meet(list, commands, regions);
        }
        let extent = match (marked_bounds(command, Transform::IDENTITY), clip.flatten()) {
            (Some(own), Some(clip)) => match own.intersection(clip) {
                Some(seen) => Some(seen),
                None => return false,
            },
            (own, clip) => own.or(clip),
        };
        extent.is_none_or(|extent| {
            regions
                .iter()
                .any(|region| overlaps(*region, corners(extent)))
        })
    })
}

/// The words of an annotation the region takes: what the reader drew of it, Table 166's
/// `/Contents`, Table 172's `/RC`, and the text a choice field shows for its value.
fn words(document: &Document, annotation: &Dictionary, drawn: &Interpretation) -> Vec<String> {
    let mut texts = vec![drawn.text.clone()];
    texts.extend(traces::value_text(
        document,
        &document.get_key(annotation, "Contents"),
    ));
    texts.extend(
        traces::value_text(document, &document.get_key(annotation, "RC"))
            .map(|rich| traces::unmarked(&rich)),
    );
    texts.extend(shown_options(document, annotation));
    texts
        .iter()
        .flat_map(|text| text.lines())
        .map(|line| line.trim().to_owned())
        .filter(|line| line.chars().any(char::is_alphanumeric))
        .collect()
}

/// The text a choice field shows for the value it holds: §12.7.5.4's Table 234 lets an element of
/// `/Opt` be a pair, "the option's export value and the text that shall be displayed as the name
/// of the option", so where `/V`, `/DV` or `/I` names the first the page showed the second.
fn shown_options(document: &Document, widget: &Dictionary) -> Vec<String> {
    let mut values: Vec<String> = Vec::new();
    let mut indices: Vec<usize> = Vec::new();
    let mut options: Vec<Object> = Vec::new();
    let mut at = Some(widget.clone());
    let mut depth = 0usize;
    while let Some(field) = at.take()
        && depth < MAX_DEPTH
    {
        depth = depth.saturating_add(1);
        for key in ["V", "DV", "I"] {
            let stated = document.get_key(&field, key);
            let items = match &stated {
                Object::Array(items) => items.to_vec(),
                other => vec![other.clone()],
            };
            for item in items {
                let item = document.resolve(&item);
                values.extend(traces::value_text(document, &item));
                indices.extend(
                    item.as_integer()
                        .and_then(|index| usize::try_from(index).ok()),
                );
            }
        }
        if options.is_empty()
            && let Some(items) = document.get_key(&field, "Opt").as_array()
        {
            options = items.to_vec();
        }
        at = document.get_key(&field, "Parent").as_dict().cloned();
    }
    options
        .iter()
        .enumerate()
        .filter_map(|(index, option)| {
            let option = document.resolve(option);
            let text = |object: &Object| traces::value_text(document, &document.resolve(object));
            let (export, shown) = match option.as_array() {
                Some([export, shown, ..]) => (text(export), text(shown)),
                _ => (text(&option), text(&option)),
            };
            let is_named = export.is_some_and(|export| values.contains(&export));
            (is_named || indices.contains(&index)).then_some(shown)?
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::arithmetic_side_effects,
        reason = "test code: the arithmetic is on the numbers of a small file's objects"
    )]

    use std::fmt::Write as _;

    use pdf_model::Pages;
    use pdf_syntax::Limits;

    use super::*;

    /// A page of `count` stamps, each with an appearance stream of its own that shows a letter in
    /// the page's one font.
    fn stamps(count: usize) -> Document {
        let first = 5;
        let annots = (0..count).fold(String::new(), |mut out, stamp| {
            let _ = write!(out, "{} 0 R ", first + stamp);
            out
        });
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 600] /Annots [{annots}] >>"),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        ];
        for stamp in 0..count {
            let left = stamp * 10;
            objects.push(format!(
                "<< /Type /Annot /Subtype /Stamp /Rect [{left} 0 {} 10] /AP << /N {} 0 R >> >>",
                left + 10,
                first + count + stamp
            ));
        }
        for _ in 0..count {
            let content = "BT /F 8 Tf 1 1 Td (A) Tj ET";
            objects.push(format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Resources << /Font << /F 4 0 \
                 R >> >> /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ));
        }
        let mut out = String::from("%PDF-1.7\n");
        let mut table = String::from("0000000000 65535 f \n");
        for (index, object) in objects.iter().enumerate() {
            let _ = writeln!(table, "{:010} 00000 n ", out.len());
            let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index + 1);
        }
        let (at, size) = (out.len(), objects.len() + 1);
        let _ = write!(
            out,
            "xref\n0 {size}\n{table}trailer\n<< /Size {size} /Root 1 0 R \
             >>\nstartxref\n{at}\n%%EOF\n"
        );
        Document::open_with_limits(out.into_bytes(), Limits::DEFAULT).expect("the fixture opens")
    }

    /// A page's annotations are interpreted one at a time, and a font they share is loaded for
    /// the first and found for the rest, those the region takes and those it leaves alike.
    #[test]
    fn a_font_every_annotation_shows_is_loaded_once() {
        let document = stamps(50);
        let page = Pages::new(&document).get(0).expect("the page");
        let fonts = FontCache::new();
        let taken = taken_reading(&document, &page, &[[0.0, 0.0, 95.0, 10.0]], None, &fonts);
        assert_eq!(
            taken.by_reference.len(),
            10,
            "the first ten stand in the region"
        );
        let report = fonts.report();
        // The interpreter asks before the load and again as it loads, so one load is two misses.
        assert_eq!((report.misses, report.hits), (2, 49), "{report:?}");
    }
}
