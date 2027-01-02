//! Answers, viewer to host: their discriminants, encode, and decode with the held lists.
//!
//! The bytes are unchanged by the split that made this module (ADR 2256).

use pdf_render::{DisplayList, RasterFormat, Size};
use viewer_core::{Answer, PageGeometry};

use crate::Reply;

use super::error::{ProtocolError, Uncarried};
use super::last_sent::Sent;
use super::marks::{Marks, Placed};
use super::measurement::{decode_located, decode_traced, encode_located, encode_traced};
use super::payload::{
    HeldLists, decode_list_again, decode_list_payload, decode_raster_payload, decode_window_payload,
};
use super::query::FrameHeld;
use super::view_fields::{
    cut_code, cut_of, decode_viewing, encode_viewing, tagging_code, tagging_of,
};
use super::wire::{Counts, Element, Reader, Writer, read_quads};
use super::{
    PAYLOAD_LIST, PAYLOAD_LIST_AGAIN, PAYLOAD_PIXELS_AGAIN, PAYLOAD_PIXELS_CHANGED, PAYLOAD_RASTER,
    PAYLOAD_WINDOW,
};
use super::{changes, display_list, panels};

/// Answer discriminants. One per variant of [`viewer_core::Answer`] that crosses.
pub(super) mod answer_kind {
    pub(in crate::protocol) const NONE: u8 = 1;
    pub(in crate::protocol) const COUNT: u8 = 2;
    pub(in crate::protocol) const PAGE: u8 = 3;
    pub(in crate::protocol) const GEOMETRY: u8 = 4;
    pub(in crate::protocol) const LABEL: u8 = 5;
    pub(in crate::protocol) const LINK: u8 = 6;
    pub(in crate::protocol) const SELECTED: u8 = 7;
    pub(in crate::protocol) const FIELD: u8 = 8;
    pub(in crate::protocol) const CARET: u8 = 9;
    pub(in crate::protocol) const FOUND: u8 = 10;
    pub(in crate::protocol) const DIRTY: u8 = 11;
    pub(in crate::protocol) const FOCUS: u8 = 12;
    pub(in crate::protocol) const LOGICAL_SELECTION: u8 = 13;
    pub(in crate::protocol) const FRAME: u8 = 14;
    pub(in crate::protocol) const REPORTS: u8 = 15;
    // The eleven a panel is made of. `protocol::panels` is what each of them costs.
    pub(in crate::protocol) const OUTLINE: u8 = 16;
    pub(in crate::protocol) const LAYERS: u8 = 17;
    pub(in crate::protocol) const ATTACHMENTS: u8 = 18;
    pub(in crate::protocol) const COLLECTION: u8 = 19;
    pub(in crate::protocol) const ARTICLES: u8 = 20;
    pub(in crate::protocol) const THUMBNAIL: u8 = 21;
    pub(in crate::protocol) const PROPERTIES: u8 = 22;
    pub(in crate::protocol) const OPENING: u8 = 23;
    pub(in crate::protocol) const PREFERENCES: u8 = 24;
    pub(in crate::protocol) const POPUPS: u8 = 25;
    pub(in crate::protocol) const ACCESSIBILITY: u8 = 26;
    // The caret's inverse and a field selection's shapes. ADR 0225.
    pub(in crate::protocol) const OFFSET: u8 = 27;
    pub(in crate::protocol) const FIELD_SELECTION: u8 = 28;
    // §12.7's form fields, the twelfth answer a panel — or a native form — is made of. ADR 0235.
    pub(in crate::protocol) const FIELDS: u8 = 29;
    // §12.5.6.6's annotation and its `/Contents`. ADR 0238.
    pub(in crate::protocol) const FREE_TEXT: u8 = 30;
    // Annex O's highlighted rectangles. ADR 0357.
    pub(in crate::protocol) const HIGHLIGHTED: u8 = 31;
    // The per-code counts (ADR 0422), four of them (ADR 0764).
    pub(in crate::protocol) const READBACK: u8 = 32;
    // Where the reader is looking. ADR 0737.
    pub(in crate::protocol) const VIEW: u8 = 33;
    // One page of a print operation, as marks and a target — `query_kind::PRINT_PAGE`'s answer.
    pub(in crate::protocol) const PRINT_PAGE: u8 = 34;
    // §12.9's formatted measurement: strings Table 267's arrays produced and §12.10's reading
    // beside them (ADR 1191).
    pub(in crate::protocol) const MEASURED: u8 = 35;
    // `query_kind::TIMER_DUE`'s answer: a flag, and the milliseconds where it is set (ADR 1702).
    pub(in crate::protocol) const TIMER_DUE: u8 = 36;
    // §14.13.2's associated files outside the document: a name and a relationship each (ADR 2799).
    pub(in crate::protocol) const EXTERNAL_FILES: u8 = 37;
    // `query_kind::TEXT`'s answer: a page and its text, per page on the screen (ADR 2836).
    pub(in crate::protocol) const TEXT: u8 = 38;
    // `query_kind::TEXT_AT`'s answer: a flag (ADR 2856).
    pub(in crate::protocol) const OVER_TEXT: u8 = 39;
    // `query_kind::PRINT_SIZE`'s answer: a page's width and height in user space units (ADR 2919).
    pub(in crate::protocol) const PRINT_SIZE: u8 = 40;
    // `query_kind::TRUSTED_LIST_REFERENCES`'s answer: the locations, as strings (ADR 2936).
    pub(in crate::protocol) const TRUSTED_LIST_REFERENCES: u8 = 41;
    pub(in crate::protocol) const SCREEN: u8 = 42;
    pub(in crate::protocol) const SIGNATURES: u8 = 43;
    // `query_kind::REVOCATION_LOCATIONS`'s answer: each certificate's position, serial number and
    // three lists of locations — CRLs, OCSP GETs, list signers' certificates (ADRs 4201, 4247).
    pub(in crate::protocol) const REVOCATION_LOCATIONS: u8 = 44;
    // `query_kind::SAVE_READS_TYPING_LANGUAGE`'s answer: a flag (ADR 5125).
    pub(in crate::protocol) const SAVE_READS_TYPING_LANGUAGE: u8 = 45;
    // `query_kind::ANNOTATION_AT`'s and `ANNOTATION_OBJECT`'s answer: the object and its
    // rectangle in device pixels.
    pub(in crate::protocol) const ANNOTATION: u8 = 46;
    // `query_kind::HIDDEN_ANNOTATIONS`'s answer: objects, each with whether it is hidden.
    pub(in crate::protocol) const HIDDEN_ANNOTATIONS: u8 = 47;
}

/// [`encode_answer_after`] to a host that holds nothing, for the callers that encode one message and
/// stop.
#[cfg(test)]
pub(crate) fn encode_answer(answer: &Answer<'_>, marks: &Marks) -> Result<Vec<u8>, Uncarried> {
    encode_answer_after(answer, marks, &mut Sent::default(), FrameHeld::default())
}

/// Encodes one answer.
///
/// `marks` is what the confined process decided each page crosses as, and it is a parameter
/// rather than something this function works out because the decision is made where the display
/// list is — see [`Marks`]. An empty one is a viewer whose every page crosses as pixels, which is
/// what the boundary carried before ADR 0607.
///
/// `sent` is what the last frame answer carried, and `held` what the host says it holds
/// ([`OwnedQuery::frame_held`](super::OwnedQuery::frame_held)): a page that is still what is held is
/// named and not sent (ADR 10210).
///
/// # Errors
///
/// [`Uncarried`] in three places, and each names what it refused: a raster in a pixel layout this
/// build cannot spell, a §7.11.6 collection value outside Table 47's three kinds, and a metadata
/// failure `pdf_model::xmp` added after this build. The eleven panel answers all cross (ADR 0223).
#[expect(
    clippy::too_many_lines,
    reason = "one arm per variant of a `viewer-core` enum, and the count is that enum's. Splitting it would put half the vocabulary in another function and lose the property the whole module rests on: the compiler naming the variant nobody handled"
)]
pub(crate) fn encode_answer_after(
    answer: &Answer<'_>,
    marks: &Marks,
    sent: &mut Sent,
    held: FrameHeld,
) -> Result<Vec<u8>, Uncarried> {
    use answer_kind as k;

    let mut writer = Writer::new();
    match answer {
        Answer::None => {
            writer.u8(k::NONE);
        }
        Answer::Count(count) => {
            writer.u8(k::COUNT).usize(*count);
        }
        Answer::View(view) => {
            writer.u8(k::VIEW);
            encode_viewing(&mut writer, *view);
        }
        Answer::Page {
            document,
            index,
            label,
            of,
        } => {
            writer
                .u8(k::PAGE)
                .document(*document)
                .usize(*index)
                .option_str(label.as_deref())
                .usize(*of);
        }
        Answer::Geometry(geometry) => {
            writer
                .u8(k::GEOMETRY)
                .f32(geometry.page.width)
                .f32(geometry.page.height)
                .f32(geometry.scale)
                .u32(geometry.width)
                .u32(geometry.height)
                .point(geometry.origin);
        }
        Answer::Label(label) => {
            writer.u8(k::LABEL).str(label);
        }
        Answer::Link(there) => {
            writer.u8(k::LINK).bool(*there);
        }
        Answer::OverText(there) => {
            writer.u8(k::OVER_TEXT).bool(*there);
        }
        Answer::Selected(selected) => {
            writer.u8(k::SELECTED).str(&selected.text);
            writer.usize(selected.quads.len());
            for quad in &selected.quads {
                writer.quad(*quad);
            }
        }
        Answer::Field { name, value } => {
            writer.u8(k::FIELD);
            panels::encode_qualified(&mut writer, &name.qualified);
            writer.option_str(name.alternative.as_deref());
            panels::encode_shown(&mut writer, value.as_ref());
        }
        Answer::Caret { from, to } => {
            writer.u8(k::CARET).point(*from).point(*to);
        }
        Answer::Offset(offset) => {
            writer.u8(k::OFFSET).usize(*offset);
        }
        Answer::FieldSelection(quads) => {
            writer.u8(k::FIELD_SELECTION).usize(quads.len());
            for quad in quads {
                writer.quad(*quad);
            }
        }
        Answer::Found(occurrences) => {
            writer.u8(k::FOUND).usize(occurrences.len());
            for occurrence in occurrences {
                writer.usize(occurrence.len());
                for quad in occurrence {
                    writer.quad(*quad);
                }
            }
        }
        Answer::Highlighted(quads) => {
            writer.u8(k::HIGHLIGHTED).usize(quads.len());
            for quad in quads {
                writer.quad(*quad);
            }
        }
        Answer::FreeText {
            annotation,
            text,
            ink: [red, green, blue],
        } => {
            writer
                .u8(k::FREE_TEXT)
                .object(*annotation)
                .str(text)
                .f32(*red)
                .f32(*green)
                .f32(*blue);
        }
        Answer::Dirty(dirty) => {
            writer.u8(k::DIRTY).bool(*dirty);
        }
        Answer::SaveReadsTypingLanguage(reads) => {
            writer.u8(k::SAVE_READS_TYPING_LANGUAGE).bool(*reads);
        }
        Answer::HiddenAnnotations(annotations) => {
            writer.u8(k::HIDDEN_ANNOTATIONS).usize(annotations.len());
            for (annotation, hidden) in annotations {
                writer.object(*annotation).bool(*hidden);
            }
        }
        Answer::TimerDue(due) => {
            writer
                .u8(k::TIMER_DUE)
                .bool(due.is_some())
                .u32(due.unwrap_or(0));
        }
        Answer::Screen(quad) => {
            writer.u8(k::SCREEN).quad(*quad);
        }
        Answer::Annotation { annotation, quad } => {
            writer.u8(k::ANNOTATION).object(*annotation).quad(*quad);
        }
        Answer::Focus { object, quad } => {
            writer.u8(k::FOCUS).object(*object).quad(*quad);
        }
        Answer::LogicalSelection(text) => {
            writer.u8(k::LOGICAL_SELECTION).str(text);
        }
        Answer::Frame(frames) => {
            // **A payload choice per page since ADR 0607, made where the two sizes are known.**
            // The marks are what a host holding a graphics device needs, because a process
            // holding one cannot be confined; the pixels stay for the pages where the pixels are
            // smaller, which is a scan, whose decoded samples are its display list.
            //
            // **A list since Table 29's `/PageLayout` was obeyed**: `OneColumn` puts several
            // pages in one window, and a wire that carried the first of them would show the host
            // a continuous view with a hole in it.
            //
            // **The two halves are held in two places since ADR 0640, and this is where they
            // meet.** A page crossing as marks answers `viewer_core::Rendered::Listed`, which is
            // how the worker gets out of drawing a page whose pixels it does not send — so the
            // viewer holds nothing for it and `Answer::Frame` is silent about it, by design.
            // Keyed by page number, so the reply is in the page order this answer already
            // arrives in whichever half a page came from.
            //
            // The pixels are inserted second, so that a page both halves claim crosses as the
            // pixels the viewer is holding *now*. That case is unreachable as the two crates
            // stand — the store forgets a page it did not record marks for — and the tie-break
            // is stated rather than assumed, because it is the older `Marks::of`'s rule and it
            // rested on a size comparison this arm no longer has a second side for.
            let mut placed: std::collections::BTreeMap<usize, Placed<'_>> = marks
                .by_page
                .iter()
                .map(|(page, crossed)| (*page, Placed::Marks(crossed)))
                .collect();
            // A page drawn here as the window shows it crosses once a window of it is drawn;
            // before that the viewport shows none of it (ADR 1986).
            for (page, held) in &marks.windows {
                if let Some((window, raster)) = &held.drawn {
                    placed.insert(*page, Placed::Window(held, *window, raster));
                }
            }
            for frame in frames {
                placed.insert(frame.page, Placed::Pixels(frame));
            }
            writer.u8(k::FRAME).u64(sent.next(held)).usize(placed.len());
            let mut carried = std::collections::BTreeMap::new();
            for (page, entry) in placed {
                writer.usize(page);
                let now = entry.identity();
                let mut again = sent.carried(page, &now, held);
                carried.insert(page, now);
                let pixels = match &entry {
                    Placed::Marks(_) => None,
                    Placed::Pixels(frame) => Some((None, frame.raster)),
                    Placed::Window(held, window, raster) => {
                        Some((Some((held.target, *window)), *raster))
                    }
                };
                let mut changed = None;
                if let Some((of, raster)) = pixels.filter(|_| !again) {
                    changed = sent.changed(page, of, raster);
                    sent.keep(page, of, raster);
                    // Drawn again to the same picture.
                    again = changed.as_ref().is_some_and(Vec::is_empty);
                }
                match entry {
                    Placed::Marks(crossed) if again => {
                        writer
                            .u8(PAYLOAD_LIST_AGAIN)
                            .u32(crossed.target.width)
                            .u32(crossed.target.height);
                        display_list::write_transform(&mut writer, crossed.target.transform);
                        writer
                            .point(crossed.origin)
                            .bool(false)
                            .u64(marks.ink(page));
                    }
                    Placed::Pixels(viewer_core::FrameView { origin, .. })
                    | Placed::Window(super::windowed::Windowed { origin, .. }, ..)
                        if again =>
                    {
                        writer
                            .u8(PAYLOAD_PIXELS_AGAIN)
                            .point(*origin)
                            .bool(marks.declined.contains(&page))
                            .u64(marks.ink(page));
                    }
                    Placed::Pixels(viewer_core::FrameView { origin, .. })
                    | Placed::Window(super::windowed::Windowed { origin, .. }, ..)
                        if changed.is_some() =>
                    {
                        writer.u8(PAYLOAD_PIXELS_CHANGED);
                        if let Some(((_, raster), patches)) = pixels.zip(changed.as_deref()) {
                            changes::write(&mut writer, raster, patches);
                        }
                        writer
                            .point(*origin)
                            .bool(marks.declined.contains(&page))
                            .u64(marks.ink(page));
                    }
                    // The target is written out rather than left to be rebuilt from the list's
                    // page size and a scale: it carries the y flip and any tile offset, and
                    // `doc/traps/the-interactive-loop.md`'s trap 12a is what happens when the two
                    // spaces are assumed to be one.
                    Placed::Marks(crossed) => {
                        writer
                            .u8(PAYLOAD_LIST)
                            .u32(crossed.target.width)
                            .u32(crossed.target.height);
                        display_list::write_transform(&mut writer, crossed.target.transform);
                        writer.bytes(&crossed.bytes);
                        writer
                            .point(crossed.origin)
                            .bool(false)
                            .u64(marks.ink(page));
                    }
                    // `RasterFormat` is written out rather than assumed, because a second format
                    // would otherwise be read as the first. Exhaustive since ADR 0247: it is no
                    // longer `#[non_exhaustive]`, so a second pixel layout fails to compile here
                    // and has to be given a wire byte deliberately. The *reading* side keeps its
                    // refusal, because a byte arriving from the confined process is a claim
                    // rather than a variant.
                    Placed::Pixels(frame) => {
                        let format = match frame.raster.format {
                            RasterFormat::Rgba8 => 0,
                        };
                        writer
                            .u8(PAYLOAD_RASTER)
                            .u32(frame.raster.width)
                            .u32(frame.raster.height)
                            .u8(format)
                            .bytes(&frame.raster.data);
                        writer
                            .point(frame.origin)
                            .bool(marks.declined.contains(&page))
                            .u64(marks.ink(page));
                    }
                    // The whole target, then the window's corner in it and its pixels, so the
                    // host places the window where this process drew it (ADR 1986).
                    Placed::Window(held, window, raster) => {
                        let format = match raster.format {
                            RasterFormat::Rgba8 => 0,
                        };
                        writer
                            .u8(PAYLOAD_WINDOW)
                            .u32(held.target.width)
                            .u32(held.target.height);
                        display_list::write_transform(&mut writer, held.target.transform);
                        writer
                            .u32(window.x)
                            .u32(window.y)
                            .u32(raster.width)
                            .u32(raster.height)
                            .u8(format)
                            .bytes(&raster.data);
                        writer
                            .point(held.origin)
                            .bool(marks.declined.contains(&page))
                            .u64(marks.ink(page));
                    }
                }
            }
            sent.is(carried);
        }
        // One entry per page the arrangement shows, each carrying its page: the same shape
        // `Answer::Frame` takes and for the same reason (ADR 0445).
        Answer::Reports(pages) => {
            writer.u8(k::REPORTS).usize(pages.len());
            for page in pages {
                writer.usize(page.page).usize(page.notes.len());
                for note in page.notes.iter() {
                    writer.str(note);
                }
            }
        }
        Answer::Readback(pages) => {
            writer.u8(k::READBACK).usize(pages.len());
            for page in pages {
                // Destructured rather than written field by field off `shortfall`, so that a
                // field added to either struct fails to compile here instead of crossing as a
                // zero.
                let pdf_model::content::Shortfall {
                    unnamed:
                        pdf_model::content::UnnamedCodes {
                            empty_mapping,
                            incomplete_to_unicode,
                            unlisted_name,
                            unnamed_cid,
                            unaddressable_cid,
                            unnamed_glyph,
                        },
                    without_a_glyph,
                    reaching_a_blank_glyph,
                    without_a_vertical_form,
                } = page.shortfall;
                writer
                    .usize(page.page)
                    .usize(empty_mapping)
                    .usize(incomplete_to_unicode)
                    .usize(unlisted_name)
                    .usize(unnamed_cid)
                    .usize(unaddressable_cid)
                    .usize(unnamed_glyph)
                    .usize(without_a_glyph)
                    .usize(reaching_a_blank_glyph)
                    .usize(without_a_vertical_form);
            }
        }
        Answer::Signatures(named) => {
            writer.u8(k::SIGNATURES).strings(named);
        }
        Answer::TrustedListReferences(locations) => {
            writer.u8(k::TRUSTED_LIST_REFERENCES).strings(locations);
        }
        Answer::RevocationLocations(wanted) => {
            writer.u8(k::REVOCATION_LOCATIONS).usize(wanted.len());
            for certificate in wanted.iter() {
                writer
                    .usize(certificate.position)
                    .bytes(&certificate.serial_number)
                    .strings(&certificate.crls)
                    .strings(&certificate.ocsp)
                    .strings(&certificate.certificates);
            }
        }
        Answer::Text(pages) => {
            writer.u8(k::TEXT).usize(pages.len());
            for page in pages {
                writer.usize(page.page).str(&page.text);
            }
        }
        Answer::Accessibility(pages) => {
            writer.u8(k::ACCESSIBILITY).usize(pages.len());
            for page in pages {
                writer.usize(page.page);
                panels::encode_accessibility(&mut writer, &page.nodes);
                panels::encode_accessibility(&mut writer, &page.widgets);
                writer.u8(tagging_code(page.tagging));
                panels::encode_drawn(&mut writer, page.drawn.as_ref());
                writer.u32(cut_code(page.cut));
            }
        }
        Answer::Outline(outline) => {
            writer.u8(k::OUTLINE);
            panels::encode_outline(&mut writer, outline);
        }
        Answer::Layers(layers) => {
            writer.u8(k::LAYERS);
            panels::encode_layers(&mut writer, layers);
        }
        Answer::Attachments(attachments) => {
            writer.u8(k::ATTACHMENTS);
            panels::encode_attachments(&mut writer, attachments);
        }
        Answer::ExternalFiles(files) => {
            writer.u8(k::EXTERNAL_FILES);
            panels::encode_external_files(&mut writer, files);
        }
        Answer::Articles(threads) => {
            writer.u8(k::ARTICLES);
            panels::encode_articles(&mut writer, threads);
        }
        Answer::Collection {
            collection,
            initial,
            order,
        } => {
            writer.u8(k::COLLECTION);
            panels::encode_collection(&mut writer, collection)?;
            panels::encode_initial(&mut writer, initial);
            // Table 153's `/Sort` applied, as `/EmbeddedFiles` keys: the *answer* crosses rather
            // than the values it was computed from, which is the same division §12.3.5.1's `/D`
            // takes one field up (ADR 1168).
            writer.strings(order);
        }
        Answer::Thumbnail(thumbnail) => {
            writer.u8(k::THUMBNAIL);
            panels::encode_thumbnail(&mut writer, thumbnail);
        }
        // The list is encoded whole rather than through `Marks`: that store exists to keep a
        // *frame* from crossing twice while a reader scrolls, and a print job asks for each page
        // once. A refused target crosses as its absence, with the worker's own sentence among
        // the reports — see `viewer_core::PrintPage`.
        // The side tables ride inside the list's own bytes, each mark an index into its tables,
        // so that the host's marks hold the decoded list's `Arc`s (ADR 4494).
        Answer::PrintPage(page) => {
            let marked = display_list::Marked {
                glyphs: page.glyphs.to_vec(),
                images: page.images.to_vec(),
                unmarked: page.unmarked_glyphs,
                colours: page.colours.to_vec(),
                colours_in_srgb: page.colours_in_srgb,
                tiled_fills: page.tiled_fills.to_vec(),
            };
            let bytes =
                display_list::encode_marked(&page.list, &marked).map_err(|cause| Uncarried {
                    message: "Answer::PrintPage",
                    reason: "the page's marks are a list this format does not carry, which the \
                         cause names, and a print page has no pixel arm to fall \
                         back to: a frame that cannot cross as marks crosses as the raster the \
                         confined process already drew, and a page at the printer's resolution \
                         is not drawn there at all",
                    cause: Some(cause),
                })?;
            writer.u8(k::PRINT_PAGE).usize(page.page);
            match page.target {
                Some(target) => {
                    writer.u8(1).u32(target.width).u32(target.height);
                    display_list::write_transform(&mut writer, target.transform);
                }
                None => {
                    writer.u8(0);
                }
            }
            writer.bytes(&bytes).strings(&page.reports);
            encode_fields(&mut writer, &page.fields);
            writer.strings(&page.annotations_lost);
            encode_press(&mut writer, page.press.as_ref());
        }
        Answer::PrintSize(size) => {
            writer.u8(k::PRINT_SIZE).f32(size.width).f32(size.height);
        }
        Answer::Measured { traced, located } => {
            writer.u8(k::MEASURED);
            encode_traced(&mut writer, traced);
            encode_located(&mut writer, located.as_ref());
        }
        Answer::Popups(popups) => {
            writer.u8(k::POPUPS);
            panels::encode_popups(&mut writer, popups);
        }
        Answer::Fields(fields) => {
            writer.u8(k::FIELDS);
            panels::encode_fields(&mut writer, fields);
        }
        Answer::Properties {
            information,
            metadata,
        } => {
            writer.u8(k::PROPERTIES);
            panels::encode_properties(&mut writer, information, metadata.as_ref())?;
        }
        Answer::Opening(opening) => {
            writer.u8(k::OPENING);
            panels::encode_opening(&mut writer, *opening);
        }
        Answer::Preferences(preferences) => {
            writer.u8(k::PREFERENCES);
            panels::encode_preferences(&mut writer, preferences);
        }
    }
    Ok(writer.finish())
}

/// Reads one answer.
///
/// # Errors
///
/// [`ProtocolError`] where a field is truncated, a discriminant is not one this build defines,
/// or bytes are left over.
pub(crate) fn decode_answer(bytes: &[u8]) -> Result<Reply, ProtocolError> {
    decode_answer_reusing(bytes, &mut HeldLists::default())
}

/// [`decode_answer`], handing back the same `Arc` for a list whose bytes are unchanged.
///
/// `held` is the caller's across calls — [`crate::Confined`] keeps one per worker — and it is
/// what makes an unchanged page's identity survive two [`Query::Frame`](viewer_core::Query::Frame)s (see [`HeldLists`]).
/// [`decode_answer`] is this with a throwaway, for the callers that decode one message and stop.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per variant of a `viewer-core` enum, and the count is that enum's. Splitting it would put half the vocabulary in another function and lose the property the whole module rests on: the compiler naming the variant nobody handled"
)]
pub(crate) fn decode_answer_reusing(
    bytes: &[u8],
    held: &mut HeldLists,
) -> Result<Reply, ProtocolError> {
    use answer_kind as k;

    let mut reader = Reader::new(bytes);
    let what = "an answer";
    let answer = match reader.u8(what)? {
        k::NONE => Reply::None,
        k::MEASURED => Reply::Measured {
            traced: Box::new(decode_traced(&mut reader)?),
            located: decode_located(&mut reader)?,
        },
        k::COUNT => Reply::Count(reader.pages("a page count")?),
        k::VIEW => Reply::View(decode_viewing(&mut reader)?),
        k::PAGE => Reply::Page {
            document: reader.document(what)?,
            index: reader.usize("a page index")?,
            label: reader.option_string("a page label")?,
            of: reader.pages("a page count")?,
        },
        k::GEOMETRY => Reply::Geometry(PageGeometry {
            page: Size {
                width: reader.f32("a page size")?,
                height: reader.f32("a page size")?,
            },
            scale: reader.f32("a scale")?,
            width: reader.u32("a raster width")?,
            height: reader.u32("a raster height")?,
            origin: reader.point("an origin")?,
        }),
        k::LABEL => Reply::Label(reader.string("a page label")?),
        k::LINK => Reply::Link(reader.bool("a link")?),
        k::OVER_TEXT => Reply::OverText(reader.bool("whether text is under a point")?),
        k::SELECTED => Reply::Selected {
            text: reader.string("the selected text")?,
            quads: read_quads(&mut reader, "a selection's shapes")?,
        },
        k::FIELD => Reply::Field {
            qualified: panels::decode_qualified(&mut reader)?,
            alternative: reader.option_string("a field's alternative name")?,
            value: panels::decode_shown(&mut reader)?,
        },
        k::CARET => Reply::Caret {
            from: reader.point("a caret")?,
            to: reader.point("a caret")?,
        },
        k::OFFSET => Reply::Offset(reader.usize("a caret offset")?),
        k::FIELD_SELECTION => {
            Reply::FieldSelection(read_quads(&mut reader, "a field selection's shapes")?)
        }
        k::FOUND => {
            let what = "a search result";
            Reply::Found(reader.list(what, |reader| read_quads(reader, what))?)
        }
        k::HIGHLIGHTED => {
            Reply::Highlighted(read_quads(&mut reader, "Annex O's highlighted rectangles")?)
        }
        k::FREE_TEXT => Reply::FreeText {
            annotation: reader.object("a free text annotation")?,
            text: reader.string("a free text annotation's contents")?,
            ink: [
                reader.f32("a free text annotation's red")?,
                reader.f32("a free text annotation's green")?,
                reader.f32("a free text annotation's blue")?,
            ],
        },
        k::DIRTY => Reply::Dirty(reader.bool("a dirty flag")?),
        k::SAVE_READS_TYPING_LANGUAGE => {
            Reply::SaveReadsTypingLanguage(reader.bool("whether a save reads the typing language")?)
        }
        k::HIDDEN_ANNOTATIONS => {
            let what = "a hidden annotation";
            Reply::HiddenAnnotations(reader.list(what, |reader| {
                Ok((reader.object(what)?, reader.bool(what)?))
            })?)
        }
        k::TIMER_DUE => {
            let held = reader.bool("whether a timer is held")?;
            let due = reader.u32("a timer's milliseconds")?;
            Reply::TimerDue(held.then_some(due))
        }
        k::SCREEN => Reply::Screen(reader.quad("a screen annotation's rectangle")?),
        k::ANNOTATION => Reply::Annotation {
            annotation: reader.object("an annotation")?,
            quad: reader.quad("an annotation's rectangle")?,
        },
        k::FOCUS => Reply::Focus {
            object: reader.object("an annotation")?,
            quad: reader.quad("a focus ring")?,
        },
        k::LOGICAL_SELECTION => Reply::LogicalSelection(reader.string("the selected text")?),
        k::FRAME => {
            let answer = reader.u64("a frame answer's number")?;
            // The pages whose marks this frame carries: what `held` keeps is bounded by them,
            // and a page that crossed as pixels — or left the frame — is forgotten with the
            // frame that says so.
            let mut listed = std::collections::BTreeSet::new();
            let mut shown = std::collections::BTreeSet::new();
            let element = Element::of::<crate::Framed>().beside::<(Counts, DisplayList)>();
            let frames = reader.table("a frame's pages", element, |reader| {
                let page = reader.usize("a page index")?;
                // Once each: what this side holds of a page may be named again in a few bytes.
                if !shown.insert(page) {
                    return Err(ProtocolError::Unbuildable {
                        what: "a frame",
                        why: "one page is in it twice",
                    });
                }
                let before = reader.remaining();
                let kind = reader.u8("a frame payload")?;
                let payload = match kind {
                    PAYLOAD_RASTER => crate::Payload::Raster(std::sync::Arc::new(
                        decode_raster_payload(reader)?.into(),
                    )),
                    PAYLOAD_LIST => {
                        listed.insert(page);
                        decode_list_payload(reader, page, held)?
                    }
                    PAYLOAD_WINDOW => decode_window_payload(reader, held)?,
                    PAYLOAD_PIXELS_AGAIN => held.pixels_again(page)?,
                    PAYLOAD_PIXELS_CHANGED => held.pixels_changed(page, reader)?,
                    PAYLOAD_LIST_AGAIN => {
                        listed.insert(page);
                        decode_list_again(reader, page, held)?
                    }
                    value => {
                        return Err(ProtocolError::Unrecognised {
                            what: "a frame payload",
                            value: u32::from(value),
                        });
                    }
                };
                let bytes = before.saturating_sub(reader.remaining());
                Ok(crate::Framed {
                    page,
                    payload,
                    bytes,
                    again: matches!(kind, PAYLOAD_PIXELS_AGAIN | PAYLOAD_LIST_AGAIN),
                    origin: reader.point("an origin")?,
                    // After the origin, so `bytes` stays the payload's alone (ADR 2316).
                    declined: reader.bool("whether a draw of the page declined a mark")?,
                    ink: reader.u64("the ink a page was drawn under")?,
                })
            })?;
            held.retain(&listed, &shown);
            held.took(answer, &frames);
            Reply::Frame(frames)
        }
        k::REPORTS => Reply::Reports(reader.list("a page's reports", |reader| {
            Ok(crate::Reported {
                page: reader.usize("a report's page")?,
                notes: reader.strings("a report's notes")?,
            })
        })?),
        k::READBACK => Reply::Readback(reader.list("a page's readback", |reader| {
            Ok(crate::ReadShort {
                page: reader.usize("a readback's page")?,
                shortfall: pdf_model::content::Shortfall {
                    unnamed: pdf_model::content::UnnamedCodes {
                        empty_mapping: reader.usize("an unnamed-code count")?,
                        incomplete_to_unicode: reader.usize("an unnamed-code count")?,
                        unlisted_name: reader.usize("an unnamed-code count")?,
                        unnamed_cid: reader.usize("an unnamed-code count")?,
                        unaddressable_cid: reader.usize("an unnamed-code count")?,
                        unnamed_glyph: reader.usize("an unnamed-code count")?,
                    },
                    without_a_glyph: reader.usize("a missing-glyph count")?,
                    reaching_a_blank_glyph: reader.usize("a blank-glyph count")?,
                    without_a_vertical_form: reader.usize("an upright vertical-form count")?,
                },
            })
        })?),
        k::TEXT => Reply::Text(reader.list("a page's text", |reader| {
            Ok(crate::PageText {
                page: reader.usize("a text's page")?,
                text: reader.string("a page's text")?,
            })
        })?),
        k::SIGNATURES => Reply::Signatures(reader.strings("a signature's sentence")?),
        k::TRUSTED_LIST_REFERENCES => {
            Reply::TrustedListReferences(reader.strings("a trusted list's location")?)
        }
        k::REVOCATION_LOCATIONS => Reply::RevocationLocations(reader.list(
            "a certificate whose status is wanted",
            |reader| {
                Ok(pdf_signature::revocation::wanted::Wanted {
                    position: reader.usize("a wanted certificate's position")?,
                    serial_number: reader
                        .bytes("a wanted certificate's serial number")?
                        .to_vec(),
                    crls: reader.strings("a distribution point")?,
                    ocsp: reader.strings("an OCSP request's location")?,
                    certificates: reader.strings("a list signer's certificate's location")?,
                })
            },
        )?),
        k::OUTLINE => Reply::Outline(panels::decode_outline(&mut reader)?),
        k::LAYERS => Reply::Layers(panels::decode_layers(&mut reader)?),
        k::ATTACHMENTS => Reply::Attachments(panels::decode_attachments(&mut reader)?),
        k::EXTERNAL_FILES => Reply::ExternalFiles(panels::decode_external_files(&mut reader)?),
        k::COLLECTION => Reply::Collection {
            collection: Box::new(panels::decode_collection(&mut reader)?),
            initial: panels::decode_initial(&mut reader)?,
            order: reader.strings("a collection's /Sort order")?,
        },
        k::ARTICLES => Reply::Articles(panels::decode_articles(&mut reader)?),
        k::THUMBNAIL => Reply::Thumbnail(panels::decode_thumbnail(&mut reader)?),
        k::PRINT_SIZE => {
            let width = reader.f32("a printed page's width")?;
            let height = reader.f32("a printed page's height")?;
            // The worker is the untrusted side, so a size it states is a claim: a sheet is chosen
            // from it, and a sheet has a finite, positive extent.
            if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
                return Err(ProtocolError::Unbuildable {
                    what: "a printed page's size",
                    why: "an extent that is not a finite positive number of units",
                });
            }
            Reply::PrintSize(Size::new(width, height))
        }
        k::PRINT_PAGE => {
            let page = reader.usize("a print page's index")?;
            let target = match reader.u8("whether a print page has a target")? {
                0 => None,
                1 => {
                    let width = reader.u32("a print target's width")?;
                    let height = reader.u32("a print target's height")?;
                    // The same bounds every render target crosses under, and for the same
                    // reason: the worker is the untrusted side, so a dimension it states is a
                    // claim rather than a number.
                    if width > pdf_render::MAX_EXTENT || height > pdf_render::MAX_EXTENT {
                        return Err(ProtocolError::Unbuildable {
                            what: "a print target",
                            why: "a dimension past what an f32 resolves to a fraction of a pixel",
                        });
                    }
                    if u64::from(width).saturating_mul(u64::from(height)) > viewer_core::MAX_PIXELS
                    {
                        return Err(ProtocolError::Unbuildable {
                            what: "a print target",
                            why: "more pixels than a render request is held to",
                        });
                    }
                    let transform = display_list::read_transform(&mut reader, "a print target")?;
                    Some(pdf_render::TargetSpec {
                        width,
                        height,
                        transform,
                    })
                }
                value => {
                    return Err(ProtocolError::Unrecognised {
                        what: "whether a print page has a target",
                        value: u32::from(value),
                    });
                }
            };
            let marks = reader.bytes("a print page's display list")?;
            let (list, marked) = display_list::decode_marked(&mut reader, marks)?;
            Reply::PrintPage {
                page,
                list: std::sync::Arc::new(list),
                glyphs: marked.glyphs.into(),
                images: marked.images.into(),
                unmarked_glyphs: marked.unmarked,
                colours: marked.colours.into(),
                colours_in_srgb: marked.colours_in_srgb,
                tiled_fills: marked.tiled_fills.into(),
                target,
                reports: reader.strings("a print page's reports")?,
                fields: decode_fields(&mut reader)?,
                annotations_lost: reader.strings("a print page's lost annotations")?,
                press: decode_press(&mut reader)?,
            }
        }
        k::PROPERTIES => {
            let (information, metadata) = panels::decode_properties(&mut reader)?;
            Reply::Properties {
                information: Box::new(information),
                metadata,
            }
        }
        k::OPENING => Reply::Opening(panels::decode_opening(&mut reader)?),
        k::PREFERENCES => Reply::Preferences(Box::new(panels::decode_preferences(&mut reader)?)),
        k::POPUPS => Reply::Popups(panels::decode_popups(&mut reader)?),
        k::FIELDS => Reply::Fields(panels::decode_fields(&mut reader)?),
        k::ACCESSIBILITY => Reply::Accessibility(reader.list("a page's structure", |reader| {
            Ok(crate::Structured {
                page: reader.usize("a structure tree's page")?,
                nodes: panels::decode_accessibility(reader)?,
                widgets: panels::decode_accessibility(reader)?,
                tagging: tagging_of(reader.u8("which of four answers a page's structure is")?)?,
                drawn: panels::decode_drawn(reader)?,
                cut: cut_of(reader.u32("which bounds cut a page's structure")?)?,
            })
        })?),
        value => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: u32::from(value),
            });
        }
    };
    reader.end(what)?;
    Ok(answer)
}

/// ADR 4340's verdicts as they cross: the field, its widget, the two strings compared and how
/// they compared. The fields' names cross as one table of links (ADRs 4741, 4761), so a verdict
/// naming every field of a deep chain carries each name as one link and not as its text.
/// The press a print page converts into (§14.11.5's "from CIE" table, ADR 9054): its
/// `/DestOutputProfile` as the stream decodes, the two strings a person recognises it by, and
/// whether the page's group composites in it (ADR 9142). The parsed profile does not cross; the
/// side that holds the printer parses the bytes itself.
fn encode_press(writer: &mut Writer, press: Option<&pdf_model::output_intent::PrintPress>) {
    match press {
        Some(press) => {
            writer
                .u8(1)
                .bytes(&press.bytes)
                .option_str(press.intent.subtype.as_deref())
                .option_str(press.intent.condition.as_deref())
                .bool(press.drawn_in);
        }
        None => {
            writer.u8(0);
        }
    }
}

/// [`encode_press`]'s reading. **The profile is a claim**, as every dimension the worker states
/// is: bytes that do not parse as an ICC profile, or one that is not of four components — the only
/// press `pdf_model::output_intent::press_on_page` ever names — refuse the answer rather than send
/// a spool converted through a profile nobody chose.
fn decode_press(
    reader: &mut Reader<'_>,
) -> Result<Option<Box<crate::CrossedPress>>, ProtocolError> {
    match reader.u8("whether a print page names a press")? {
        0 => Ok(None),
        1 => {
            let bytes: std::sync::Arc<[u8]> = reader.bytes("a press's profile")?.into();
            let profile = pdf_model::icc::Profile::parse(&bytes)
                .filter(|profile| profile.channels() == 4)
                .ok_or(ProtocolError::Unbuildable {
                    what: "a press's profile",
                    why: "not an ICC profile of four components",
                })?;
            let subtype = reader.option_string("a press's output intent subtype")?;
            let condition = reader.option_string("a press's output condition")?;
            // The worker's claim, as every mark it states is: `render_cpu`'s press ending still
            // refuses a list that is not four components (ADR 9142).
            let drawn_in = reader.bool("whether a print page is drawn in its press")?;
            Ok(Some(Box::new(crate::CrossedPress(
                pdf_model::output_intent::PrintPress {
                    profile: std::sync::Arc::new(profile),
                    bytes,
                    intent: pdf_model::output_intent::OutputIntent { subtype, condition },
                    drawn_in,
                },
            ))))
        }
        value => Err(ProtocolError::Unrecognised {
            what: "whether a print page names a press",
            value: u32::from(value),
        }),
    }
}

pub(super) fn encode_fields(writer: &mut Writer, fields: &[pdf_model::printed::FieldOnPaper]) {
    use pdf_model::printed::Verdict;
    let places = panels::encode_name_links(writer, fields.iter().map(|field| field.field.link()));
    writer.usize(fields.len());
    for (field, place) in fields.iter().zip(places) {
        writer
            .usize(place)
            .object(field.widget)
            .str(&field.expected)
            .str(&field.printed)
            .u8(match field.verdict {
                Verdict::Printed => 0,
                Verdict::Clipped => 1,
                Verdict::Missing => 2,
                Verdict::Different => 3,
            })
            .u8(u8::from(field.is_text));
        match field.area {
            Some(area) => {
                writer.u8(1);
                for value in area {
                    writer.f32(value);
                }
            }
            None => {
                writer.u8(0);
            }
        }
    }
}

/// [`encode_fields`]' reading, refusing a verdict it does not know rather than guessing one.
pub(super) fn decode_fields(
    reader: &mut Reader<'_>,
) -> Result<Vec<pdf_model::printed::FieldOnPaper>, ProtocolError> {
    use pdf_model::printed::{FieldOnPaper, NameOnPaper, Verdict};
    let names = panels::decode_name_links(reader)?;
    reader.list("a print page's fields", |reader| {
        Ok(FieldOnPaper {
            field: NameOnPaper::new(
                names
                    .name(reader.usize("a printed field's name link")?)
                    .map_err(panels::unwritten)?,
            ),
            widget: reader.object("a printed field's widget")?,
            expected: reader.string("a printed field's value")?,
            printed: reader.string("what a printed field printed")?,
            verdict: match reader.u8("a printed field's verdict")? {
                0 => Verdict::Printed,
                1 => Verdict::Clipped,
                2 => Verdict::Missing,
                3 => Verdict::Different,
                value => {
                    return Err(ProtocolError::Unrecognised {
                        what: "a printed field's verdict",
                        value: u32::from(value),
                    });
                }
            },
            is_text: reader.u8("whether a printed field is text")? != 0,
            area: match reader.u8("whether a printed field has an area")? {
                0 => None,
                _ => Some([
                    reader.f32("a printed field's area")?,
                    reader.f32("a printed field's area")?,
                    reader.f32("a printed field's area")?,
                    reader.f32("a printed field's area")?,
                ]),
            },
        })
    })
}
