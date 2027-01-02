//! The eleven answers a panel is made of, as bytes.
//!
//! §12.3.3's outline, §8.11.4.3's layer order, §7.11.4's embedded files, §12.3.5's portable
//! collection, §12.4.3's article threads, §12.3.4's thumbnail, §14.3.3's document information and
//! §14.3.2's metadata beside it, Table 29's opening pair, Table 147 whole, §12.5.6.14's popups and
//! §14.7's structure. Each of them answers with a `pdf-model` type rather than with a number, which
//! is why they were the half of this boundary ADR 0218 left; this module is that half.
//!
//! # The property every encoder here holds, and how
//!
//! **A field added to one of these types must fail to compile rather than stop crossing.** The
//! parent module gets that from `match` arms over enums nobody made `#[non_exhaustive]`; a
//! *struct* has no such match, so every encoder here opens with a `let` that names every field:
//!
//! ```ignore
//! let Item { id, title, destination, open, italic, bold, colour, children } = item;
//! ```
//!
//! A pattern with no `..` is exhaustive in exactly the way an arm list is, so a field added in
//! `pdf-model` breaks this build. That is the whole reason the destructuring is written out
//! instead of the fields being read through `item.id`, and it is worth the extra line: an encoding
//! that quietly dropped a field would be a panel showing less on the confined path than off it,
//! and no gate in this tree would see it.
//!
//! # What does not cross, and where it is said
//!
//! One thing is deliberately not carried and it is named in the *type* rather than in a comment:
//! an [`crate::Attachment`] has no stream. §7.11.4's bytes cross by
//! [`viewer_core::Command::Extract`] and come back as [`viewer_core::Event::Extracted`], which is
//! a channel that already existed — and a panel that listed five attachments would otherwise have
//! pulled every one of their payloads across the pipe to draw five rows.
//!
//! Two things are refused rather than approximated, each with the variant's name in the refusal:
//! a §7.11.6 collection value whose object is not one of Table 47's three kinds — see
//! [`encode_collection_data`] — and an [`XmpError`] variant this build does not name, `XmpError`
//! being the one `#[non_exhaustive]` type in this vocabulary.

use pdf_model::article::{Bead, Thread};
use pdf_model::attachment::{Attachment as FileAttachment, ExternalAssociatedFile, Relationship};
use pdf_model::collection::{
    Collection, Colours, Field, FieldKind, Folder, Initial, Item as CollectionItem, Layout,
    NameDefect, NameRestriction, Named, Navigator, Sort, Split, SplitDirection,
    Value as CollectionValue, View as CollectionView,
};
use pdf_model::destination::{Destination, Target, View};
use pdf_model::form::{Choice, ChoiceControl, Control, TextControl};
use pdf_model::metadata::{Information, Trapped};
use pdf_model::outline::{Item as OutlineItem, Outline};
use pdf_model::page::Boundary;
use pdf_model::popup::Comment;
use pdf_model::structure::{
    Artifact, ArtifactKind, BlockProgression, CellPlacement, Checked, FieldRole, HeaderScope,
    Nonstandard, PrintField, StandardType, TextDecoration, TextPosition,
};
use pdf_model::thumbnail::Thumbnail;
use pdf_model::view::{
    FieldName, NameLinks, NameLinksReader, QualifiedName, ShownValue, UnwrittenLink,
};
use pdf_model::viewer_preferences::{
    Direction, Duplex, Opening, PageLayout, PageMode, PrintScaling, ViewerPreferences,
};
use pdf_model::xmp::{Name as XmpName, Value as XmpValue, Xmp, XmpError};
use pdf_render::{Color, Image};
use pdf_syntax::{Name, Object};
use viewer_core::{
    AccessibilityNode, Character, DrawnOrder, DrawnText, FormField, FormWidget, Layer,
    LineAlignment, LinkTarget, PopupWindow, TableCell, TextLine,
};

use super::wire::{Counts, Element};
use super::{ProtocolError, Reader, Uncarried, Writer};
use crate::Attachment;

/// How deep a tree from the other side of the pipe is followed.
///
/// Four of these answers nest — an outline, a layer order, a folder hierarchy — and each of the
/// readers that *produces* one bounds itself well inside this: `pdf_model::outline`'s walk stops
/// at 32, and §8.11.4.3's `/Order` and §12.3.5.2's folders are bounded the same way. So this is a
/// bound on a *message*, not on a document, and reaching it means the bytes did not come from one
/// of those readers. Sixty-four stack frames of decoding is nothing; the number a hostile message
/// would otherwise choose is what this is here for.
pub(super) const MAX_TREE_DEPTH: usize = 64;

/// How many elements deep a page's structure crosses: as deep as `viewer_core` walks it, and one
/// more, because a set of widgets under one element is an element each below it (ADR 9759).
pub(super) const MOST_LEVELS: usize = viewer_core::StructureCut::DEPTH + 1;

/// Refuses a tree that nests past [`MAX_TREE_DEPTH`].
fn depth(what: &'static str, at: usize) -> Result<(), ProtocolError> {
    if at > MAX_TREE_DEPTH {
        return Err(ProtocolError::TooDeep {
            what,
            limit: MAX_TREE_DEPTH,
        });
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// §12.3.3, the outline
// ---------------------------------------------------------------------------------------------

/// Encodes §12.3.3's outline, whole.
pub(super) fn encode_outline(writer: &mut Writer, outline: &Outline) {
    let Outline {
        items,
        stated_count,
        language,
    } = outline;
    writer.usize(items.len());
    for item in items {
        encode_outline_item(writer, item);
    }
    writer.option_i64(*stated_count);
    writer.option_str(language.as_deref());
}

/// Reads §12.3.3's outline.
pub(super) fn decode_outline(reader: &mut Reader<'_>) -> Result<Outline, ProtocolError> {
    let what = "an outline";
    Ok(Outline {
        items: reader.list(what, |reader| decode_outline_item(reader, 0))?,
        stated_count: reader.option_i64("an outline's stated count")?,
        language: reader.option_string("an outline's language")?,
    })
}

fn encode_outline_item(writer: &mut Writer, item: &OutlineItem) {
    let OutlineItem {
        id,
        title,
        title_languages,
        destination,
        open,
        italic,
        bold,
        colour,
        children,
    } = item;
    writer.object(*id).str(title);
    encode_languages(writer, title_languages);
    encode_option_destination(writer, *destination);
    writer
        .bool(*open)
        .bool(*italic)
        .bool(*bold)
        .numbers(colour)
        .usize(children.len());
    for child in children {
        encode_outline_item(writer, child);
    }
}

fn decode_outline_item(reader: &mut Reader<'_>, at: usize) -> Result<OutlineItem, ProtocolError> {
    let what = "an outline item";
    depth(what, at)?;
    Ok(OutlineItem {
        id: reader.object(what)?,
        title: reader.string("an outline item's title")?,
        title_languages: decode_languages(reader, "an outline item's title languages")?,
        destination: decode_option_destination(reader)?,
        open: reader.bool("an outline item's open flag")?,
        italic: reader.bool("an outline item's italic flag")?,
        bold: reader.bool("an outline item's bold flag")?,
        colour: reader.colour("an outline item's colour")?,
        children: reader.list(what, |reader| {
            decode_outline_item(reader, at.saturating_add(1))
        })?,
    })
}

// ---------------------------------------------------------------------------------------------
// §12.3.2's destinations, which an outline item and an article bead both reach for
// ---------------------------------------------------------------------------------------------

fn encode_option_destination(writer: &mut Writer, destination: Option<Destination>) {
    match destination {
        Some(destination) => {
            writer.u8(1);
            encode_destination(writer, destination);
        }
        None => {
            writer.u8(0);
        }
    }
}

fn decode_option_destination(
    reader: &mut Reader<'_>,
) -> Result<Option<Destination>, ProtocolError> {
    if reader.bool("a destination")? {
        Ok(Some(decode_destination(reader)?))
    } else {
        Ok(None)
    }
}

fn encode_destination(writer: &mut Writer, destination: Destination) {
    let Destination { target, view } = destination;
    match target {
        Target::Object(id) => {
            writer.u8(0).object(id);
        }
        Target::Number(number) => {
            writer.u8(1).i64(number);
        }
    }
    encode_view(writer, view);
}

/// Table 149's view of a page.
pub(super) fn encode_view(writer: &mut Writer, view: View) {
    match view {
        View::Xyz { left, top, zoom } => {
            writer
                .u8(0)
                .option_f32(left)
                .option_f32(top)
                .option_f32(zoom);
        }
        View::Fit => {
            writer.u8(1);
        }
        View::FitH { top } => {
            writer.u8(2).option_f32(top);
        }
        View::FitV { left } => {
            writer.u8(3).option_f32(left);
        }
        View::FitR { rect } => {
            writer.u8(4).numbers(&rect);
        }
        View::FitB => {
            writer.u8(5);
        }
        View::FitBH { top } => {
            writer.u8(6).option_f32(top);
        }
        View::FitBV { left } => {
            writer.u8(7).option_f32(left);
        }
    }
}

fn decode_destination(reader: &mut Reader<'_>) -> Result<Destination, ProtocolError> {
    let what = "a destination's target";
    let target = match reader.u8(what)? {
        0 => Target::Object(reader.object(what)?),
        1 => Target::Number(reader.i64(what)?),
        value => return Err(unrecognised(what, value)),
    };
    Ok(Destination {
        target,
        view: decode_view(reader)?,
    })
}

/// [`encode_view`]'s inverse.
pub(super) fn decode_view(reader: &mut Reader<'_>) -> Result<View, ProtocolError> {
    let what = "a destination's view";
    Ok(match reader.u8(what)? {
        0 => View::Xyz {
            left: reader.option_f32(what)?,
            top: reader.option_f32(what)?,
            zoom: reader.option_f32(what)?,
        },
        1 => View::Fit,
        2 => View::FitH {
            top: reader.option_f32(what)?,
        },
        3 => View::FitV {
            left: reader.option_f32(what)?,
        },
        4 => View::FitR {
            rect: reader.rect(what)?,
        },
        5 => View::FitB,
        6 => View::FitBH {
            top: reader.option_f32(what)?,
        },
        7 => View::FitBV {
            left: reader.option_f32(what)?,
        },
        value => return Err(unrecognised(what, value)),
    })
}

// ---------------------------------------------------------------------------------------------
// §8.11.4.3, the layer order
// ---------------------------------------------------------------------------------------------

/// Encodes §8.11.4.3's `/Order`, as a layer panel would show it.
pub(super) fn encode_layers(writer: &mut Writer, layers: &[Layer]) {
    writer.usize(layers.len());
    for layer in layers {
        encode_layer(writer, layer);
    }
}

/// The languages a text is in, as runs: each a byte offset into the text and a BCP 47 tag
/// (§14.9.2.1 and §7.9.2.2.2, `pdf_model::structure::language_runs`).
fn encode_languages(writer: &mut Writer, languages: &[(usize, String)]) {
    writer.usize(languages.len());
    for (offset, tag) in languages {
        writer.usize(*offset).str(tag);
    }
}

fn decode_languages(
    reader: &mut Reader<'_>,
    what: &'static str,
) -> Result<Vec<(usize, String)>, ProtocolError> {
    reader.list(what, |reader| {
        Ok((reader.usize(what)?, reader.string(what)?))
    })
}

/// Reads §8.11.4.3's `/Order`.
pub(super) fn decode_layers(reader: &mut Reader<'_>) -> Result<Vec<Layer>, ProtocolError> {
    reader.list("a layer order", |reader| decode_layer(reader, 0))
}

fn encode_layer(writer: &mut Writer, layer: &Layer) {
    match layer {
        Layer::Group {
            group,
            name,
            languages,
            on,
            locked,
        } => {
            writer.u8(0).object(*group);
            writer.option_str(name.as_deref());
            encode_languages(writer, languages);
            writer.bool(*on).bool(*locked);
        }
        Layer::Collection {
            label,
            languages,
            children,
        } => {
            writer.u8(1).option_str(label.as_deref());
            encode_languages(writer, languages);
            writer.usize(children.len());
            for child in children {
                encode_layer(writer, child);
            }
        }
    }
}

fn decode_layer(reader: &mut Reader<'_>, at: usize) -> Result<Layer, ProtocolError> {
    let what = "a layer";
    depth(what, at)?;
    Ok(match reader.u8(what)? {
        0 => Layer::Group {
            group: reader.object("an optional content group")?,
            name: reader.option_string("a group's name")?,
            languages: decode_languages(reader, "a group's name languages")?,
            on: reader.bool("a group's state")?,
            locked: reader.bool("a group's lock")?,
        },
        1 => Layer::Collection {
            label: reader.option_string("a layer collection's label")?,
            languages: decode_languages(reader, "a layer collection's label languages")?,
            children: reader.list(what, |reader| decode_layer(reader, at.saturating_add(1)))?,
        },
        value => return Err(unrecognised(what, value)),
    })
}

// ---------------------------------------------------------------------------------------------
// §7.11.4, the embedded files
// ---------------------------------------------------------------------------------------------

/// Encodes §7.11.4's embedded files, as a panel lists them.
///
/// **The stream does not cross, and the asymmetry of this pair is where that is said.** What goes
/// in is [`pdf_model::attachment::Attachment`], whose last field is the bytes; what comes out is
/// [`crate::Attachment`], which has no such field. §7.11.4's payload leaves the confinement by
/// [`viewer_core::Command::Extract`] and [`viewer_core::Event::Extracted`], a channel that
/// already existed and that a host asks for one file at a time — where listing five attachments
/// this way would have pulled all five payloads across the pipe to draw five rows.
pub(super) fn encode_attachments(writer: &mut Writer, attachments: &[FileAttachment]) {
    writer.usize(attachments.len());
    for attachment in attachments {
        let FileAttachment {
            name,
            file_name,
            description,
            media_type,
            size,
            created,
            modified,
            checksum,
            relationship,
            stream,
            // The fields this encoding does not carry, named so that the pattern stays
            // exhaustive: a field added to `Attachment` still fails to compile here. The stream
            // is the payload, which crosses one file at a time by `Command::Extract`, and only its
            // Table 155 `CompressedSize` crosses with the list; Table 43's
            // `/Thumb` is a second stream and would cross the same way for the same reason; and
            // `/EP` is read by nothing on this side of the pipe, because §7.6.7's answer for a
            // handler this program does not have is to name it where a person is looking. §7.11.4.2's
            // related files are streams too, and cross beside the file when it is extracted.
            thumbnail: _,
            payload: _,
            related: _,
        } = attachment;
        writer
            .str(name)
            .option_str(file_name.as_deref())
            .option_str(description.as_deref())
            .option_str(media_type.as_deref())
            .option_i64(*size)
            .option_str(created.as_deref())
            .option_str(modified.as_deref())
            .option_bytes(checksum.as_deref());
        encode_relationship(writer, relationship);
        writer.i64(pdf_model::attachment::compressed_size(stream));
    }
}

/// Reads §7.11.4's embedded files.
pub(super) fn decode_attachments(
    reader: &mut Reader<'_>,
) -> Result<Vec<Attachment>, ProtocolError> {
    reader.list("an attachment list", |reader| {
        Ok(Attachment {
            name: reader.string("an attachment's name")?,
            file_name: reader.option_string("an attachment's file name")?,
            description: reader.option_string("an attachment's description")?,
            media_type: reader.option_string("an attachment's media type")?,
            size: reader.option_i64("an attachment's size")?,
            created: reader.option_string("an attachment's creation date")?,
            modified: reader.option_string("an attachment's modification date")?,
            checksum: reader.option_bytes("an attachment's checksum")?,
            relationship: decode_relationship(reader)?,
            compressed_size: reader.i64("an attachment's compressed size")?,
        })
    })
}

/// §14.13.2's associated files outside the document.
///
/// Both fields cross whole: unlike [`encode_attachments`]'s, the type holds no stream, because
/// the form it is for has none — a name and Table 43's `/AFRelationship` are everything the
/// producer stated (ADR 2799).
pub(super) fn encode_external_files(writer: &mut Writer, files: &[ExternalAssociatedFile]) {
    writer.usize(files.len());
    for ExternalAssociatedFile { name, relationship } in files {
        writer.str(name);
        encode_relationship(writer, relationship);
    }
}

/// Reads §14.13.2's associated files outside the document.
pub(super) fn decode_external_files(
    reader: &mut Reader<'_>,
) -> Result<Vec<ExternalAssociatedFile>, ProtocolError> {
    reader.list("an external file list", |reader| {
        Ok(ExternalAssociatedFile {
            name: reader.string("an external file's name")?,
            relationship: decode_relationship(reader)?,
        })
    })
}

/// Table 43's `/AFRelationship`, §14.13.
fn encode_relationship(writer: &mut Writer, relationship: &Relationship) {
    match relationship {
        Relationship::Source => writer.u8(0),
        Relationship::Data => writer.u8(1),
        Relationship::Alternative => writer.u8(2),
        Relationship::Supplement => writer.u8(3),
        Relationship::EncryptedPayload => writer.u8(4),
        Relationship::FormData => writer.u8(5),
        Relationship::Schema => writer.u8(6),
        Relationship::Unspecified => writer.u8(7),
        Relationship::Other(name) => writer.u8(8).str(name),
    };
}

fn decode_relationship(reader: &mut Reader<'_>) -> Result<Relationship, ProtocolError> {
    let what = "a file relationship";
    Ok(match reader.u8(what)? {
        0 => Relationship::Source,
        1 => Relationship::Data,
        2 => Relationship::Alternative,
        3 => Relationship::Supplement,
        4 => Relationship::EncryptedPayload,
        5 => Relationship::FormData,
        6 => Relationship::Schema,
        7 => Relationship::Unspecified,
        8 => Relationship::Other(reader.string(what)?),
        value => return Err(unrecognised(what, value)),
    })
}

// ---------------------------------------------------------------------------------------------
// §12.4.3, the article threads
// ---------------------------------------------------------------------------------------------

/// Encodes §12.4.3's article threads, in the `/Threads` array's own order.
pub(super) fn encode_articles(writer: &mut Writer, threads: &[Thread]) {
    writer.usize(threads.len());
    for thread in threads {
        let Thread { id, title, beads } = thread;
        writer
            .object(*id)
            .option_str(title.as_deref())
            .usize(beads.len());
        for bead in beads {
            let Bead { id, page, rect } = bead;
            writer.object(*id).option_object(*page);
            match rect {
                Some(rect) => {
                    writer.u8(1).numbers(rect);
                }
                None => {
                    writer.u8(0);
                }
            }
        }
    }
}

/// Reads §12.4.3's article threads.
pub(super) fn decode_articles(reader: &mut Reader<'_>) -> Result<Vec<Thread>, ProtocolError> {
    reader.list("an article thread list", |reader| {
        Ok(Thread {
            id: reader.object("a thread")?,
            title: reader.option_string("a thread's title")?,
            beads: reader.list("a bead list", |reader| {
                Ok(Bead {
                    id: reader.object("a bead")?,
                    page: reader.option_object("a bead's page")?,
                    rect: reader.option_rect("a bead's rectangle")?,
                })
            })?,
        })
    })
}

// ---------------------------------------------------------------------------------------------
// §12.3.5, the portable collection
// ---------------------------------------------------------------------------------------------

/// Encodes §12.3.5's collection dictionary, whole.
///
/// # Errors
///
/// [`Uncarried`] where a §7.11.6 collection value carries an object Table 47 does not describe.
#[expect(
    clippy::too_many_lines,
    reason = "one wire field per struct field, in order, from an exhaustive destructure — \
the destructure is what makes a forgotten field a compile error, and splitting the function \
would put one message's format in two places"
)]
pub(super) fn encode_collection(
    writer: &mut Writer,
    collection: &Collection,
) -> Result<(), Uncarried> {
    let Collection {
        schema,
        initial,
        view,
        sort,
        navigator,
        colours,
        split,
        folders,
        invalid_names,
        items,
    } = collection;

    writer.usize(schema.len());
    for (key, field) in schema {
        let Field {
            kind,
            name,
            order,
            visible,
            editable,
        } = field;
        writer.str(key);
        encode_field_kind(writer, kind);
        writer
            .str(name)
            .option_i64(*order)
            .bool(*visible)
            .bool(*editable);
    }

    writer.option_str(initial.as_deref());
    encode_collection_view(writer, *view);

    match sort {
        Some(Sort { fields, ascending }) => {
            writer.u8(1).strings(fields).usize(ascending.len());
            for flag in ascending {
                writer.bool(*flag);
            }
        }
        None => {
            writer.u8(0);
        }
    }

    match navigator {
        Some(Navigator { layouts }) => {
            writer.u8(1).usize(layouts.len());
            for layout in layouts {
                encode_layout(writer, layout);
            }
        }
        None => {
            writer.u8(0);
        }
    }

    let Colours {
        background,
        card_background,
        card_border,
        primary_text,
        secondary_text,
    } = colours;
    writer
        .option_numbers(background.as_ref().map(<[f32; 3]>::as_slice))
        .option_numbers(card_background.as_ref().map(<[f32; 3]>::as_slice))
        .option_numbers(card_border.as_ref().map(<[f32; 3]>::as_slice))
        .option_numbers(primary_text.as_ref().map(<[f32; 3]>::as_slice))
        .option_numbers(secondary_text.as_ref().map(<[f32; 3]>::as_slice));

    match split {
        Some(Split {
            direction,
            position,
        }) => {
            writer.u8(1).u8(match direction {
                SplitDirection::Horizontal => 0,
                SplitDirection::Vertical => 1,
                SplitDirection::None => 2,
            });
            writer.option_f32(*position);
        }
        None => {
            writer.u8(0);
        }
    }

    match folders {
        Some(folder) => {
            writer.u8(1);
            encode_folder(writer, folder)?;
        }
        None => {
            writer.u8(0);
        }
    }

    // §12.3.5.2's restricted names, which cross with the tree because the choice this program
    // made about them — support them, and say so — is a *presentation's* to carry out and a
    // confined host holds nothing else to derive them from: the first restriction is about bytes
    // the decoded folder name no longer has.
    writer.usize(invalid_names.len());
    for defect in invalid_names {
        let NameDefect {
            name,
            owner,
            restriction,
        } = defect;
        writer.str(name);
        match owner {
            Named::Folder { id } => {
                writer.u8(0).u32(*id);
            }
            Named::File { key } => {
                writer.u8(1).str(key);
            }
        }
        match restriction {
            NameRestriction::TextString => {
                writer.u8(0);
            }
            NameRestriction::EmbeddedNull => {
                writer.u8(1);
            }
            NameRestriction::Length { characters } => {
                writer.u8(2).usize(*characters);
            }
            NameRestriction::Special { character } => {
                writer.u8(3).u32(*character as u32);
            }
            NameRestriction::TrailingFullStop => {
                writer.u8(4);
            }
            NameRestriction::Duplicate { normalised } => {
                writer.u8(5).str(normalised);
            }
        }
    }

    // §7.11.6's items cross for the reason the schema does: Table 155's `S`, `D` and `N` columns
    // read them, and the file specifications they are on stay on this side of the boundary.
    writer.usize(items.len());
    for (key, item) in items {
        writer.str(key);
        encode_collection_item(writer, item)?;
    }
    Ok(())
}

/// One of §12.3.5.2's six restrictions, and what broke it.
fn decode_name_defect(reader: &mut Reader<'_>) -> Result<NameDefect, ProtocolError> {
    let name = reader.string("a restricted name")?;
    let what = "a restricted name's owner";
    let owner = match reader.u8(what)? {
        0 => Named::Folder {
            id: reader.u32("a folder's identifier")?,
        },
        1 => Named::File {
            key: reader.string("an embedded file's key")?,
        },
        value => return Err(unrecognised(what, value)),
    };
    let what = "a name restriction";
    let restriction = match reader.u8(what)? {
        0 => NameRestriction::TextString,
        1 => NameRestriction::EmbeddedNull,
        2 => NameRestriction::Length {
            characters: reader.usize("a name's length")?,
        },
        3 => {
            let code = reader.u32("a special character")?;
            let Some(character) = char::from_u32(code) else {
                return Err(ProtocolError::Unrecognised {
                    what: "a special character",
                    value: code,
                });
            };
            NameRestriction::Special { character }
        }
        4 => NameRestriction::TrailingFullStop,
        5 => NameRestriction::Duplicate {
            normalised: reader.string("a normalised name")?,
        },
        value => return Err(unrecognised(what, value)),
    };
    Ok(NameDefect {
        name,
        owner,
        restriction,
    })
}

/// Reads §12.3.5's collection dictionary.
pub(super) fn decode_collection(reader: &mut Reader<'_>) -> Result<Collection, ProtocolError> {
    let schema = reader
        .list("a collection schema", |reader| {
            let key = reader.string("a schema key")?;
            let field = Field {
                kind: decode_field_kind(reader)?,
                name: reader.string("a column's name")?,
                order: reader.option_i64("a column's order")?,
                visible: reader.bool("a column's visibility")?,
                editable: reader.bool("a column's editability")?,
            };
            Ok((key, field))
        })?
        .into_iter()
        .collect();

    let initial = reader.option_string("a collection's initial document")?;
    let view = decode_collection_view(reader)?;

    let sort = if reader.bool("a collection's sort")? {
        Some(Sort {
            fields: reader.strings("a sort's fields")?,
            ascending: reader.list("a sort's directions", |reader| {
                reader.bool("a sort's direction")
            })?,
        })
    } else {
        None
    };

    let navigator = if reader.bool("a collection's navigator")? {
        Some(Navigator {
            layouts: reader.list("a navigator's layouts", decode_layout)?,
        })
    } else {
        None
    };

    let colours = Colours {
        background: reader.option_colour("a collection's colour")?,
        card_background: reader.option_colour("a collection's colour")?,
        card_border: reader.option_colour("a collection's colour")?,
        primary_text: reader.option_colour("a collection's colour")?,
        secondary_text: reader.option_colour("a collection's colour")?,
    };

    let split = if reader.bool("a collection's split")? {
        let what = "a split's direction";
        Some(Split {
            direction: match reader.u8(what)? {
                0 => SplitDirection::Horizontal,
                1 => SplitDirection::Vertical,
                2 => SplitDirection::None,
                value => return Err(unrecognised(what, value)),
            },
            position: reader.option_f32("a split's position")?,
        })
    } else {
        None
    };

    let folders = if reader.bool("a collection's folders")? {
        Some(decode_folder(reader, 0)?)
    } else {
        None
    };

    let invalid_names = reader.list("a collection's restricted names", decode_name_defect)?;
    let items = reader
        .list("a collection's items", |reader| {
            let key = reader.string("a collection item's file key")?;
            Ok((key, decode_collection_item(reader)?))
        })?
        .into_iter()
        .collect();

    Ok(Collection {
        schema,
        initial,
        view,
        sort,
        navigator,
        colours,
        split,
        folders,
        invalid_names,
        items,
    })
}

/// Encodes §12.3.5.1's resolved `/D`: which document the collection opens on.
///
/// Four instructions rather than an optional name, because the clause states four outcomes for
/// one entry and a host that received `None` would have to consult the `/EmbeddedFiles` tree to
/// tell "no `/D`" from "a `/D` naming nothing" — which is the tree a confined host does not have.
pub(super) fn encode_initial(writer: &mut Writer, initial: &Initial) {
    match initial {
        Initial::Container => {
            writer.u8(0);
        }
        Initial::Embedded(name) => {
            writer.u8(1);
            writer.str(name);
        }
        Initial::FirstFile => {
            writer.u8(2);
        }
        Initial::Empty => {
            writer.u8(3);
        }
    }
}

/// Reads §12.3.5.1's resolved `/D`.
pub(super) fn decode_initial(reader: &mut Reader<'_>) -> Result<Initial, ProtocolError> {
    let what = "a collection's initial document";
    Ok(match reader.u8(what)? {
        0 => Initial::Container,
        1 => Initial::Embedded(reader.string("an initial document's name")?),
        2 => Initial::FirstFile,
        3 => Initial::Empty,
        value => return Err(unrecognised(what, value)),
    })
}

/// Table 155's `/Subtype`.
fn encode_field_kind(writer: &mut Writer, kind: &FieldKind) {
    match kind {
        FieldKind::Text => writer.u8(0),
        FieldKind::Date => writer.u8(1),
        FieldKind::Number => writer.u8(2),
        FieldKind::FileName => writer.u8(3),
        FieldKind::Description => writer.u8(4),
        FieldKind::ModificationDate => writer.u8(5),
        FieldKind::CreationDate => writer.u8(6),
        FieldKind::Size => writer.u8(7),
        FieldKind::CompressedSize => writer.u8(8),
        FieldKind::Other(name) => writer.u8(9).str(name),
    };
}

fn decode_field_kind(reader: &mut Reader<'_>) -> Result<FieldKind, ProtocolError> {
    let what = "a collection column's subtype";
    Ok(match reader.u8(what)? {
        0 => FieldKind::Text,
        1 => FieldKind::Date,
        2 => FieldKind::Number,
        3 => FieldKind::FileName,
        4 => FieldKind::Description,
        5 => FieldKind::ModificationDate,
        6 => FieldKind::CreationDate,
        7 => FieldKind::Size,
        8 => FieldKind::CompressedSize,
        9 => FieldKind::Other(reader.string(what)?),
        value => return Err(unrecognised(what, value)),
    })
}

/// Table 153's `/View`.
fn encode_collection_view(writer: &mut Writer, view: CollectionView) {
    writer.u8(match view {
        CollectionView::Details => 0,
        CollectionView::Tile => 1,
        CollectionView::Hidden => 2,
        CollectionView::Navigator => 3,
    });
}

fn decode_collection_view(reader: &mut Reader<'_>) -> Result<CollectionView, ProtocolError> {
    let what = "a collection's view";
    Ok(match reader.u8(what)? {
        0 => CollectionView::Details,
        1 => CollectionView::Tile,
        2 => CollectionView::Hidden,
        3 => CollectionView::Navigator,
        value => return Err(unrecognised(what, value)),
    })
}

/// Table 160's named layouts.
fn encode_layout(writer: &mut Writer, layout: &Layout) {
    match layout {
        Layout::View(view) => {
            writer.u8(0);
            encode_collection_view(writer, *view);
        }
        Layout::FilmStrip => {
            writer.u8(1);
        }
        Layout::FreeForm => {
            writer.u8(2);
        }
        Layout::Linear => {
            writer.u8(3);
        }
        Layout::Tree => {
            writer.u8(4);
        }
        Layout::Custom(name) => {
            writer.u8(5).str(name);
        }
    }
}

fn decode_layout(reader: &mut Reader<'_>) -> Result<Layout, ProtocolError> {
    let what = "a collection layout";
    Ok(match reader.u8(what)? {
        0 => Layout::View(decode_collection_view(reader)?),
        1 => Layout::FilmStrip,
        2 => Layout::FreeForm,
        3 => Layout::Linear,
        4 => Layout::Tree,
        5 => Layout::Custom(reader.string(what)?),
        value => return Err(unrecognised(what, value)),
    })
}

/// Table 159's folder, and the ones below it.
fn encode_folder(writer: &mut Writer, folder: &Folder) -> Result<(), Uncarried> {
    let Folder {
        id,
        name,
        description,
        item,
        has_thumbnail,
        children,
    } = folder;
    writer.u32(*id).str(name).option_str(description.as_deref());
    encode_collection_item(writer, item)?;
    writer.bool(*has_thumbnail).usize(children.len());
    for child in children {
        encode_folder(writer, child)?;
    }
    Ok(())
}

fn decode_folder(reader: &mut Reader<'_>, at: usize) -> Result<Folder, ProtocolError> {
    let what = "a collection folder";
    depth(what, at)?;
    Ok(Folder {
        id: reader.u32("a folder's identifier")?,
        name: reader.string("a folder's name")?,
        description: reader.option_string("a folder's description")?,
        item: decode_collection_item(reader)?,
        has_thumbnail: reader.bool("a folder's thumbnail flag")?,
        children: reader.list(what, |reader| decode_folder(reader, at.saturating_add(1)))?,
    })
}

/// §7.11.6's collection item: Table 46's user-defined columns.
fn encode_collection_item(writer: &mut Writer, item: &CollectionItem) -> Result<(), Uncarried> {
    let CollectionItem { values } = item;
    writer.usize(values.len());
    for (key, value) in values {
        let CollectionValue { data, prefix } = value;
        writer.str(key);
        encode_collection_data(writer, data)?;
        writer.option_str(prefix.as_deref());
    }
    Ok(())
}

fn decode_collection_item(reader: &mut Reader<'_>) -> Result<CollectionItem, ProtocolError> {
    Ok(CollectionItem {
        values: reader
            .list("a collection item", |reader| {
                let key = reader.string("a collection item's key")?;
                let value = CollectionValue {
                    data: decode_collection_data(reader)?,
                    prefix: reader.option_string("a collection value's prefix")?,
                };
                Ok((key, value))
            })?
            .into_iter()
            .collect(),
    })
}

/// Table 47's `/D`, which the clause bounds to three kinds.
///
/// [`CollectionValue::data`] is Table 47's `/D` — `pdf_model::collection::item` unwraps a
/// collection subitem dictionary into its `/D` and its `/P` before this ever sees it, so the
/// dictionary Table 46 permits as an *entry* is already gone. What is left is the subitem's own
/// data, whose type ISO 32000-2 §7.11.6, Table 47 gives as "text string, date, or number":
///
/// > The type of data shall match the data type identified by the corresponding collection field
/// > dictionary.
///
/// and Table 155's three item subtypes are `S` a text string, `D` a date string and `N` a number.
/// So the scalars are what this carries; an array, a dictionary, a stream or a reference is a file
/// that has written something the clause does not describe, and it is **refused by name** rather
/// than flattened into a string that would then be indistinguishable from one the file wrote.
pub(super) fn encode_collection_data(writer: &mut Writer, data: &Object) -> Result<(), Uncarried> {
    match data {
        Object::Null => {
            writer.u8(0);
        }
        Object::Boolean(flag) => {
            writer.u8(1).bool(*flag);
        }
        Object::Integer(number) => {
            writer.u8(2).i64(*number);
        }
        Object::Real(number) => {
            writer.u8(3).f64(*number);
        }
        Object::String(bytes) => {
            writer.u8(4).bytes(bytes);
        }
        Object::Name(name) => {
            writer.u8(5).bytes(name.as_bytes());
        }
        Object::Array(_) | Object::Dictionary(_) | Object::Stream(_) | Object::Reference(_) => {
            return Err(Uncarried {
                message: "Answer::Collection",
                reason: "a collection subitem's /D is not the text string, date or number \
                         Table 47 describes",
                cause: None,
            });
        }
    }
    Ok(())
}

pub(super) fn decode_collection_data(reader: &mut Reader<'_>) -> Result<Object, ProtocolError> {
    let what = "a collection value";
    Ok(match reader.u8(what)? {
        0 => Object::Null,
        1 => Object::Boolean(reader.bool(what)?),
        2 => Object::Integer(reader.i64(what)?),
        3 => Object::Real(reader.f64(what)?),
        4 => Object::String(reader.bytes(what)?.into()),
        5 => Object::Name(Name::new(reader.bytes(what)?.to_vec())),
        value => return Err(unrecognised(what, value)),
    })
}

// ---------------------------------------------------------------------------------------------
// §12.3.4, a page's thumbnail
// ---------------------------------------------------------------------------------------------

/// Encodes §12.3.4's thumbnail, decoded.
pub(super) fn encode_thumbnail(writer: &mut Writer, thumbnail: &Thumbnail) {
    let Thumbnail {
        image,
        permitted_colour_space,
        permitted_subtype,
    } = thumbnail;
    let Image {
        width,
        height,
        // Four bytes a sample cross whatever the layout holds them as: a thumbnail is a few
        // thousand samples, so a one-byte layout saves nothing worth a byte an untrusted side
        // could contradict, and the host reads one layout (ADR 6453).
        data: _,
        layout: _,
        interpolate,
        // §12.3.4's thumbnail is a picture of a page, not a page's image: nothing in §11
        // composites it, so its alpha states the rectangle it covers and nothing else. Read
        // out of the pattern rather than ignored with `..`, so that a field added to the
        // struct is a build failure here and a decision rather than a silent default.
        sample_alpha: _,
    } = image;
    writer
        .u32(*width)
        .u32(*height)
        .bytes(&image.rgba_samples())
        .bool(*interpolate)
        .bool(*permitted_colour_space)
        .bool(*permitted_subtype);
}

/// Reads §12.3.4's thumbnail.
pub(super) fn decode_thumbnail(reader: &mut Reader<'_>) -> Result<Thumbnail, ProtocolError> {
    let width = reader.u32("a thumbnail's width")?;
    let height = reader.u32("a thumbnail's height")?;
    let data = reader.owned_bytes("a thumbnail's samples")?;
    // The confined side is the untrusted side, so its dimensions are checked against the samples
    // it actually sent — the same rule `Answer::Frame` applies to a page's raster, and for the
    // same reason: a host that indexed a short buffer by a stated width would read whatever
    // followed it.
    let expected = usize::try_from(width)
        .ok()
        .zip(usize::try_from(height).ok())
        .and_then(|(width, height)| width.checked_mul(height))
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or(ProtocolError::Overlong {
            what: "a thumbnail's samples",
            claimed: usize::MAX,
            available: data.len(),
        })?;
    if data.len() != expected {
        return Err(ProtocolError::Overlong {
            what: "a thumbnail's samples",
            claimed: expected,
            available: data.len(),
        });
    }
    Ok(Thumbnail {
        image: Image {
            width,
            height,
            data: data.into(),
            interpolate: reader.bool("a thumbnail's interpolation")?,
            // Not on the wire, for the reason the encoder gives: a thumbnail's alpha is the
            // rectangle it covers, which is what `Shape` says, and a byte carrying one
            // constant would be a byte an untrusted side could contradict.
            sample_alpha: pdf_render::SampleAlpha::Shape,
            layout: pdf_render::SampleLayout::Rgba,
        },
        permitted_colour_space: reader.bool("a thumbnail's colour space flag")?,
        permitted_subtype: reader.bool("a thumbnail's subtype flag")?,
    })
}

// ---------------------------------------------------------------------------------------------
// §14.3.3 and §14.3.2, what a properties panel shows
// ---------------------------------------------------------------------------------------------

/// Encodes Table 349's information dictionary and §14.3.2's metadata beside it.
///
/// # Errors
///
/// [`Uncarried`] for an [`XmpError`] this build does not name. `XmpError` is the one
/// `#[non_exhaustive]` type in this vocabulary, so its `match` cannot be made exhaustive from
/// here — and a refusal is the honest answer, in the same shape `Answer::Frame` gives for a
/// raster format this build cannot name.
pub(super) fn encode_properties(
    writer: &mut Writer,
    information: &Information,
    metadata: Option<&Result<Xmp, XmpError>>,
) -> Result<(), Uncarried> {
    let Information {
        title,
        author,
        subject,
        keywords,
        creator,
        producer,
        created,
        modified,
        trapped,
        own,
    } = information;
    writer
        .option_str(title.as_deref())
        .option_str(author.as_deref())
        .option_str(subject.as_deref())
        .option_str(keywords.as_deref())
        .option_str(creator.as_deref())
        .option_str(producer.as_deref())
        .option_str(created.as_deref())
        .option_str(modified.as_deref())
        .u8(match trapped {
            Trapped::Fully => 0,
            Trapped::NotYet => 1,
            Trapped::Unknown => 2,
        })
        .usize(own.len());
    for (key, value) in own {
        writer.str(key).str(value);
    }

    match metadata {
        None => {
            writer.u8(0);
        }
        Some(Ok(xmp)) => {
            writer.u8(1).usize(xmp.properties().len());
            for (name, value) in xmp.properties() {
                let XmpName { namespace, local } = name;
                writer.str(namespace).str(local);
                encode_xmp_value(writer, value);
            }
        }
        Some(Err(error)) => {
            writer.u8(2);
            encode_xmp_error(writer, error)?;
        }
    }
    Ok(())
}

/// Reads Table 349's information dictionary and §14.3.2's metadata.
pub(super) fn decode_properties(
    reader: &mut Reader<'_>,
) -> Result<(Information, Option<Result<Xmp, XmpError>>), ProtocolError> {
    let what = "a document's trapping";
    let information = Information {
        title: reader.option_string("a title")?,
        author: reader.option_string("an author")?,
        subject: reader.option_string("a subject")?,
        keywords: reader.option_string("keywords")?,
        creator: reader.option_string("a creator")?,
        producer: reader.option_string("a producer")?,
        created: reader.option_string("a creation date")?,
        modified: reader.option_string("a modification date")?,
        trapped: match reader.u8(what)? {
            0 => Trapped::Fully,
            1 => Trapped::NotYet,
            2 => Trapped::Unknown,
            value => return Err(unrecognised(what, value)),
        },
        own: reader.list("an entry of the producer's own", |reader| {
            Ok((
                reader.string("an entry's name")?,
                reader.string("an entry's value")?,
            ))
        })?,
    };

    let what = "a metadata stream";
    let metadata = match reader.u8(what)? {
        0 => None,
        1 => Some(Ok(Xmp::from_properties(reader.list(what, |reader| {
            let name = XmpName {
                namespace: reader.string("a property's namespace")?,
                local: reader.string("a property's local name")?,
            };
            Ok((name, decode_xmp_value(reader)?))
        })?))),
        2 => Some(Err(decode_xmp_error(reader)?)),
        value => return Err(unrecognised(what, value)),
    };
    Ok((information, metadata))
}

/// ISO 16684-1's three shapes of value, and the structured one this reader does not enter.
fn encode_xmp_value(writer: &mut Writer, value: &XmpValue) {
    match value {
        XmpValue::Text(text) => {
            writer.u8(0).str(text);
        }
        XmpValue::Alt(items) => {
            writer.u8(1).usize(items.len());
            for (language, text) in items {
                writer.option_str(language.as_deref()).str(text);
            }
        }
        XmpValue::Seq(items) => {
            writer.u8(2).strings(items);
        }
        XmpValue::Bag(items) => {
            writer.u8(3).strings(items);
        }
        XmpValue::Structure => {
            writer.u8(4);
        }
    }
}

fn decode_xmp_value(reader: &mut Reader<'_>) -> Result<XmpValue, ProtocolError> {
    let what = "a metadata value";
    Ok(match reader.u8(what)? {
        0 => XmpValue::Text(reader.string(what)?),
        1 => XmpValue::Alt(reader.list(what, |reader| {
            let language = reader.option_string("a language")?;
            Ok((language, reader.string(what)?))
        })?),
        2 => XmpValue::Seq(reader.strings(what)?),
        3 => XmpValue::Bag(reader.strings(what)?),
        4 => XmpValue::Structure,
        value => return Err(unrecognised(what, value)),
    })
}

fn encode_xmp_error(writer: &mut Writer, error: &XmpError) -> Result<(), Uncarried> {
    match error {
        XmpError::Undecodable => {
            writer.u8(0);
        }
        XmpError::TooLarge { bytes } => {
            writer.u8(1).usize(*bytes);
        }
        XmpError::NotText => {
            writer.u8(2);
        }
        XmpError::Malformed {
            line,
            column,
            detail,
        } => {
            writer.u8(3).u32(*line).u32(*column).str(detail);
        }
        XmpError::Unbalanced { detail } => {
            writer.u8(4).str(detail);
        }
        XmpError::TooMuch { what } => {
            writer.u8(5).str(what);
        }
        // `XmpError` is `#[non_exhaustive]`, so a variant can arrive without this crate being
        // rebuilt against it. Refusing names the answer rather than turning an error this build
        // cannot spell into one it can.
        _ => {
            return Err(Uncarried {
                message: "Answer::Properties",
                reason: "the metadata stream failed in a way this build does not name",
                cause: None,
            });
        }
    }
    Ok(())
}

fn decode_xmp_error(reader: &mut Reader<'_>) -> Result<XmpError, ProtocolError> {
    let what = "a metadata failure";
    Ok(match reader.u8(what)? {
        0 => XmpError::Undecodable,
        1 => XmpError::TooLarge {
            bytes: reader.usize(what)?,
        },
        2 => XmpError::NotText,
        3 => XmpError::Malformed {
            line: reader.u32(what)?,
            column: reader.u32(what)?,
            detail: reader.string(what)?,
        },
        4 => XmpError::Unbalanced {
            detail: reader.string(what)?,
        },
        // `TooMuch`'s `what` is a `&'static str` naming one of `pdf_model::xmp`'s four budgets,
        // and a `&'static str` cannot be made from bytes that arrived at run time. The four are
        // therefore named here rather than reconstructed, which also means a fifth budget is a
        // refusal rather than a leaked allocation.
        5 => XmpError::TooMuch {
            what: match reader.string(what)?.as_str() {
                "nesting depth" => "nesting depth",
                "properties" => "properties",
                "array items" => "array items",
                "value length" => "value length",
                _ => {
                    return Err(ProtocolError::Unrecognised {
                        what: "a metadata budget",
                        value: u32::MAX,
                    });
                }
            },
        },
        value => return Err(unrecognised(what, value)),
    })
}

// ---------------------------------------------------------------------------------------------
// Table 29 and Table 147, what the document asks of the window
// ---------------------------------------------------------------------------------------------

/// One wire byte per value of Table 29's `/PageLayout`, in the order the table states them.
///
/// Named rather than written twice since `Command::Layout` crossed: the entry travels as an
/// *answer* about what the document asked for and as a *command* saying what the reader chose,
/// and two codings of one table would be two chances to disagree.
pub(super) const fn layout_code(layout: PageLayout) -> u8 {
    match layout {
        PageLayout::SinglePage => 0,
        PageLayout::OneColumn => 1,
        PageLayout::TwoColumnLeft => 2,
        PageLayout::TwoColumnRight => 3,
        PageLayout::TwoPageLeft => 4,
        PageLayout::TwoPageRight => 5,
    }
}

/// That coding read back, refusing a byte Table 29 does not define.
pub(super) fn layout_of(value: u8) -> Result<PageLayout, ProtocolError> {
    Ok(match value {
        0 => PageLayout::SinglePage,
        1 => PageLayout::OneColumn,
        2 => PageLayout::TwoColumnLeft,
        3 => PageLayout::TwoColumnRight,
        4 => PageLayout::TwoPageLeft,
        5 => PageLayout::TwoPageRight,
        value => return Err(unrecognised("a page layout", value)),
    })
}

/// Encodes Table 29's `/PageMode` and `/PageLayout`.
pub(super) fn encode_opening(writer: &mut Writer, opening: Opening) {
    let Opening { mode, layout } = opening;
    encode_page_mode(writer, mode);
    writer.u8(layout_code(layout));
}

/// Reads Table 29's two display entries.
pub(super) fn decode_opening(reader: &mut Reader<'_>) -> Result<Opening, ProtocolError> {
    let mode = decode_page_mode(reader)?;
    Ok(Opening {
        mode,
        layout: layout_of(reader.u8("a page layout")?)?,
    })
}

fn encode_page_mode(writer: &mut Writer, mode: PageMode) {
    writer.u8(match mode {
        PageMode::UseNone => 0,
        PageMode::UseOutlines => 1,
        PageMode::UseThumbs => 2,
        PageMode::UseOptionalContent => 3,
        PageMode::FullScreen => 4,
        PageMode::UseAttachments => 5,
    });
}

fn decode_page_mode(reader: &mut Reader<'_>) -> Result<PageMode, ProtocolError> {
    let what = "a page mode";
    Ok(match reader.u8(what)? {
        0 => PageMode::UseNone,
        1 => PageMode::UseOutlines,
        2 => PageMode::UseThumbs,
        3 => PageMode::UseOptionalContent,
        4 => PageMode::FullScreen,
        5 => PageMode::UseAttachments,
        value => return Err(unrecognised(what, value)),
    })
}

/// Encodes §12.2's Table 147, whole.
pub(super) fn encode_preferences(writer: &mut Writer, preferences: &ViewerPreferences) {
    let ViewerPreferences {
        hide_toolbar,
        hide_menubar,
        hide_window_ui,
        fit_window,
        center_window,
        display_doc_title,
        non_full_screen_page_mode,
        direction,
        view_area,
        view_clip,
        print_area,
        print_clip,
        print_scaling,
        duplex,
        pick_tray_by_pdf_size,
        print_page_range,
        num_copies,
        enforce_print_scaling,
    } = preferences;
    writer
        .bool(*hide_toolbar)
        .bool(*hide_menubar)
        .bool(*hide_window_ui)
        .bool(*fit_window)
        .bool(*center_window)
        .bool(*display_doc_title);
    encode_page_mode(writer, *non_full_screen_page_mode);
    writer.u8(match direction {
        Direction::LeftToRight => 0,
        Direction::RightToLeft => 1,
    });
    for boundary in [view_area, view_clip, print_area, print_clip] {
        encode_boundary(writer, *boundary);
    }
    writer.u8(match print_scaling {
        PrintScaling::AppDefault => 0,
        PrintScaling::NoScaling => 1,
    });
    match duplex {
        Some(duplex) => {
            writer.u8(1).u8(match duplex {
                Duplex::Simplex => 0,
                Duplex::FlipShortEdge => 1,
                Duplex::FlipLongEdge => 2,
            });
        }
        None => {
            writer.u8(0);
        }
    }
    writer
        .option_bool(*pick_tray_by_pdf_size)
        .usize(print_page_range.len());
    for (first, last) in print_page_range {
        writer.i64(*first).i64(*last);
    }
    writer.option_i64(*num_copies).bool(*enforce_print_scaling);
}

/// Reads §12.2's Table 147.
pub(super) fn decode_preferences(
    reader: &mut Reader<'_>,
) -> Result<ViewerPreferences, ProtocolError> {
    let hide_toolbar = reader.bool("a preference")?;
    let hide_menubar = reader.bool("a preference")?;
    let hide_window_ui = reader.bool("a preference")?;
    let fit_window = reader.bool("a preference")?;
    let center_window = reader.bool("a preference")?;
    let display_doc_title = reader.bool("a preference")?;
    let non_full_screen_page_mode = decode_page_mode(reader)?;
    let what = "a reading direction";
    let direction = match reader.u8(what)? {
        0 => Direction::LeftToRight,
        1 => Direction::RightToLeft,
        value => return Err(unrecognised(what, value)),
    };
    let view_area = decode_boundary(reader)?;
    let view_clip = decode_boundary(reader)?;
    let print_area = decode_boundary(reader)?;
    let print_clip = decode_boundary(reader)?;
    let what = "a print scaling";
    let print_scaling = match reader.u8(what)? {
        0 => PrintScaling::AppDefault,
        1 => PrintScaling::NoScaling,
        value => return Err(unrecognised(what, value)),
    };
    let what = "a duplex setting";
    let duplex = if reader.bool(what)? {
        Some(match reader.u8(what)? {
            0 => Duplex::Simplex,
            1 => Duplex::FlipShortEdge,
            2 => Duplex::FlipLongEdge,
            value => return Err(unrecognised(what, value)),
        })
    } else {
        None
    };
    Ok(ViewerPreferences {
        hide_toolbar,
        hide_menubar,
        hide_window_ui,
        fit_window,
        center_window,
        display_doc_title,
        non_full_screen_page_mode,
        direction,
        view_area,
        view_clip,
        print_area,
        print_clip,
        print_scaling,
        duplex,
        pick_tray_by_pdf_size: reader.option_bool("a paper tray choice")?,
        print_page_range: reader.list("a print page range", |reader| {
            Ok((reader.i64("a page number")?, reader.i64("a page number")?))
        })?,
        num_copies: reader.option_i64("a copy count")?,
        enforce_print_scaling: reader.bool("an enforced preference")?,
    })
}

/// Table 31's five page boundaries.
fn encode_boundary(writer: &mut Writer, boundary: Boundary) {
    writer.u8(match boundary {
        Boundary::Media => 0,
        Boundary::Crop => 1,
        Boundary::Bleed => 2,
        Boundary::Trim => 3,
        Boundary::Art => 4,
    });
}

fn decode_boundary(reader: &mut Reader<'_>) -> Result<Boundary, ProtocolError> {
    let what = "a page boundary";
    Ok(match reader.u8(what)? {
        0 => Boundary::Media,
        1 => Boundary::Crop,
        2 => Boundary::Bleed,
        3 => Boundary::Trim,
        4 => Boundary::Art,
        value => return Err(unrecognised(what, value)),
    })
}

// ---------------------------------------------------------------------------------------------
// §12.5.6.14's popups and §14.7's structure
// ---------------------------------------------------------------------------------------------

/// Encodes §12.5.6.14's open popup windows, placed on the screen.
pub(super) fn encode_popups(writer: &mut Writer, popups: &[PopupWindow]) {
    writer.usize(popups.len());
    for popup in popups {
        let PopupWindow {
            annotation,
            parent,
            note,
            quad,
            title,
            text,
            modified,
            subject,
            created,
            colour,
            rich,
            replies,
        } = popup;
        writer
            .object(*annotation)
            .option_object(*parent)
            .option_object(*note)
            .quad(*quad);
        // Table 172's `/Subj` and `/CreationDate` cross with the rest of the window: a panel on
        // the far side of the confinement that received less than the direct one would be the
        // one place in this program showing a smaller answer for the same document.
        writer
            .option_str(title.as_deref())
            .option_str(text.as_deref())
            .option_str(modified.as_deref())
            .option_str(subject.as_deref())
            .option_str(created.as_deref());
        match colour {
            Some(Color { r, g, b, a }) => {
                writer.u8(1).f32(*r).f32(*g).f32(*b).f32(*a);
            }
            None => {
                writer.u8(0);
            }
        }
        encode_rich(writer, rich.as_ref());
        // §12.5.6.2's thread. It crosses the boundary with the window because Table 172 makes
        // showing it there a `shall` — replies are not displayed "individually but together in
        // the form of threaded comments" — so a panel that received the window without them
        // would be the one place in this program that still breaks the sentence.
        encode_replies(writer, replies);
    }
}

/// Encodes what was answered to an annotation (§12.5.6.2).
pub(super) fn encode_replies(writer: &mut Writer, replies: &[Comment]) {
    writer.usize(replies.len());
    for reply in replies {
        let Comment {
            annotation,
            parent,
            depth,
            title,
            text,
            modified,
            subject,
            created,
            rich,
            answers,
            state,
        } = reply;
        writer.object(*annotation).option_object(*parent);
        writer.usize(*depth);
        writer
            .option_str(title.as_deref())
            .option_str(text.as_deref())
            .option_str(modified.as_deref())
            .option_str(subject.as_deref())
            .option_str(created.as_deref());
        encode_rich(writer, rich.as_ref());
        writer.option_object(*answers).option_str(state.as_deref());
    }
}

/// Encodes Table 172's `/RC` as a window shows it, which crosses with the window for the reason
/// the thread does: the formatting is a `shall` about the popup window (ADR 1642).
fn encode_rich(writer: &mut Writer, rich: Option<&pdf_model::popup::RichNote>) {
    let Some(note) = rich else {
        writer.u8(0);
        return;
    };
    writer.u8(1).usize(note.paragraphs.len());
    for paragraph in &note.paragraphs {
        writer.u8(match paragraph.align {
            None => 0,
            Some(pdf_model::popup::RichAlign::Left) => 1,
            Some(pdf_model::popup::RichAlign::Centre) => 2,
            Some(pdf_model::popup::RichAlign::Right) => 3,
            Some(pdf_model::popup::RichAlign::Justify) => 4,
        });
        writer.u32(u32::from(paragraph.level));
        match &paragraph.tag {
            Some(tag) => {
                writer.u8(1);
                encode_run(writer, tag);
            }
            None => {
                writer.u8(0);
            }
        }
        writer.usize(paragraph.runs.len());
        for run in &paragraph.runs {
            encode_run(writer, run);
        }
        match paragraph.tab_interval {
            Some(interval) => {
                writer.u8(1).f32(interval.per_base).f32(interval.points);
            }
            None => {
                writer.u8(0);
            }
        }
        writer.usize(paragraph.tab_stops.len());
        for stop in &paragraph.tab_stops {
            writer.u8(match stop.align {
                pdf_model::popup::RichTabAlign::Left => 0,
                pdf_model::popup::RichTabAlign::Centre => 1,
                pdf_model::popup::RichTabAlign::Right => 2,
                pdf_model::popup::RichTabAlign::Decimal => 3,
                pdf_model::popup::RichTabAlign::After => 4,
                pdf_model::popup::RichTabAlign::Before => 5,
            });
            writer.f32(stop.at.per_base).f32(stop.at.points);
            encode_leader(writer, stop.leader.as_ref());
        }
    }
    writer.strings(&note.unapplied);
}

/// A tab stop's leader, which crosses with its stop so that a window draws it (ADR 1679).
fn encode_leader(writer: &mut Writer, leader: Option<&pdf_model::popup::RichLeader>) {
    use pdf_model::popup::{RichLeaderPattern, RichRuleStyle};
    let measure = |writer: &mut Writer, measure: Option<pdf_model::popup::Measure>| match measure {
        Some(measure) => {
            writer.u8(1).f32(measure.per_base).f32(measure.points);
        }
        None => {
            writer.u8(0);
        }
    };
    let Some(leader) = leader else {
        writer.u8(0);
        return;
    };
    match &leader.pattern {
        RichLeaderPattern::Dots => {
            writer.u8(1);
        }
        RichLeaderPattern::Rule { style, thickness } => {
            writer.u8(2).u8(match style {
                RichRuleStyle::Solid => 0,
                RichRuleStyle::Dashed => 1,
                RichRuleStyle::Dotted => 2,
            });
            measure(writer, *thickness);
        }
        RichLeaderPattern::Content(content) => {
            writer.u8(3).str(content);
        }
    }
    measure(writer, leader.width);
}

/// [`encode_leader`]'s inverse.
fn decode_leader(
    reader: &mut Reader<'_>,
) -> Result<Option<pdf_model::popup::RichLeader>, ProtocolError> {
    use pdf_model::popup::{Measure, RichLeader, RichLeaderPattern, RichRuleStyle};
    let measure = |reader: &mut Reader<'_>, what: &'static str| -> Result<_, ProtocolError> {
        Ok(match reader.u8(what)? {
            0 => None,
            1 => Some(Measure {
                per_base: reader.f32(what)?,
                points: reader.f32(what)?,
            }),
            value => return Err(unrecognised(what, value)),
        })
    };
    let what = "a tab leader's pattern";
    let pattern = match reader.u8(what)? {
        0 => return Ok(None),
        1 => RichLeaderPattern::Dots,
        2 => {
            let what = "a rule leader's style";
            let style = match reader.u8(what)? {
                0 => RichRuleStyle::Solid,
                1 => RichRuleStyle::Dashed,
                2 => RichRuleStyle::Dotted,
                value => return Err(unrecognised(what, value)),
            };
            RichLeaderPattern::Rule {
                style,
                thickness: measure(reader, "a rule leader's thickness")?,
            }
        }
        3 => RichLeaderPattern::Content(reader.string("a leader's content")?),
        value => return Err(unrecognised(what, value)),
    };
    Ok(Some(RichLeader {
        pattern,
        width: measure(reader, "a leader's pattern width")?,
    }))
}

/// One run of a rich note, every field of it.
fn encode_run(writer: &mut Writer, run: &pdf_model::popup::RichRun) {
    let pdf_model::popup::RichRun {
        text,
        families,
        size,
        bold,
        italic,
        colour,
        underlines,
        underline_by_word,
        line_through,
        rise,
        letter_spacing,
        horizontal_scale,
        vertical_scale,
    } = run;
    writer.str(text).strings(families);
    writer.f32(size.per_base).f32(size.points);
    writer.bool(*bold).bool(*italic);
    match colour {
        Some(Color { r, g, b, a }) => {
            writer.u8(1).f32(*r).f32(*g).f32(*b).f32(*a);
        }
        None => {
            writer.u8(0);
        }
    }
    writer
        .u8(*underlines)
        .bool(*underline_by_word)
        .bool(*line_through);
    writer.f32(rise.per_base).f32(rise.points);
    match letter_spacing {
        pdf_model::popup::RichSpacing::Length(length) => {
            writer.u8(0).f32(length.per_base).f32(length.points);
        }
        pdf_model::popup::RichSpacing::OfSpace(share) => {
            writer.u8(1).f32(*share);
        }
    }
    writer.f32(*horizontal_scale).f32(*vertical_scale);
}

/// Reads what [`encode_rich`] wrote.
fn decode_rich(
    reader: &mut Reader<'_>,
) -> Result<Option<pdf_model::popup::RichNote>, ProtocolError> {
    if !reader.bool("a popup's rich text")? {
        return Ok(None);
    }
    let paragraphs = reader.list("a rich note's paragraphs", |reader| {
        let what = "a rich paragraph's alignment";
        let align = match reader.u8(what)? {
            0 => None,
            1 => Some(pdf_model::popup::RichAlign::Left),
            2 => Some(pdf_model::popup::RichAlign::Centre),
            3 => Some(pdf_model::popup::RichAlign::Right),
            4 => Some(pdf_model::popup::RichAlign::Justify),
            value => return Err(unrecognised(what, value)),
        };
        let what = "a rich paragraph's list level";
        let level = reader.u32(what)?;
        // Past a `u16`'s width is the one refusal; the value is carried.
        let level =
            u16::try_from(level).map_err(|_| ProtocolError::Unrecognised { what, value: level })?;
        let tag = if reader.bool("a list item's tag")? {
            Some(decode_run(reader)?)
        } else {
            None
        };
        let runs = reader.list("a rich paragraph's runs", decode_run)?;
        let what = "a rich paragraph's tab interval";
        let tab_interval = if reader.bool(what)? {
            Some(pdf_model::popup::Measure {
                per_base: reader.f32(what)?,
                points: reader.f32(what)?,
            })
        } else {
            None
        };
        let tab_stops = reader.list("a rich paragraph's tab stops", |reader| {
            let what = "a tab stop's alignment";
            let align = match reader.u8(what)? {
                0 => pdf_model::popup::RichTabAlign::Left,
                1 => pdf_model::popup::RichTabAlign::Centre,
                2 => pdf_model::popup::RichTabAlign::Right,
                3 => pdf_model::popup::RichTabAlign::Decimal,
                4 => pdf_model::popup::RichTabAlign::After,
                5 => pdf_model::popup::RichTabAlign::Before,
                value => return Err(unrecognised(what, value)),
            };
            let what = "a tab stop's position";
            Ok(pdf_model::popup::RichTabStop {
                align,
                at: pdf_model::popup::Measure {
                    per_base: reader.f32(what)?,
                    points: reader.f32(what)?,
                },
                leader: decode_leader(reader)?,
            })
        })?;
        Ok(pdf_model::popup::RichParagraph {
            align,
            level,
            tag,
            runs,
            tab_interval,
            tab_stops,
        })
    })?;
    Ok(Some(pdf_model::popup::RichNote {
        paragraphs,
        unapplied: reader.strings("a rich note's unapplied properties")?,
    }))
}

/// Reads what [`encode_run`] wrote.
fn decode_run(reader: &mut Reader<'_>) -> Result<pdf_model::popup::RichRun, ProtocolError> {
    Ok(pdf_model::popup::RichRun {
        text: reader.string("a rich run's text")?,
        families: reader.strings("a rich run's families")?,
        size: pdf_model::popup::Measure {
            per_base: reader.f32("a rich run's size")?,
            points: reader.f32("a rich run's size")?,
        },
        bold: reader.bool("a rich run's weight")?,
        italic: reader.bool("a rich run's posture")?,
        colour: if reader.bool("a rich run's colour")? {
            Some(Color {
                r: reader.f32("a rich run's colour")?,
                g: reader.f32("a rich run's colour")?,
                b: reader.f32("a rich run's colour")?,
                a: reader.f32("a rich run's colour")?,
            })
        } else {
            None
        },
        underlines: reader.u8("a rich run's underline")?,
        underline_by_word: reader.bool("a rich run's underline")?,
        line_through: reader.bool("a rich run's line through")?,
        rise: pdf_model::popup::Measure {
            per_base: reader.f32("a rich run's rise")?,
            points: reader.f32("a rich run's rise")?,
        },
        letter_spacing: {
            let what = "a rich run's letter spacing";
            match reader.u8(what)? {
                0 => pdf_model::popup::RichSpacing::Length(pdf_model::popup::Measure {
                    per_base: reader.f32(what)?,
                    points: reader.f32(what)?,
                }),
                1 => pdf_model::popup::RichSpacing::OfSpace(reader.f32(what)?),
                value => return Err(unrecognised(what, value)),
            }
        },
        horizontal_scale: reader.f32("a rich run's horizontal scale")?,
        vertical_scale: reader.f32("a rich run's vertical scale")?,
    })
}

/// Reads §12.5.6.14's open popup windows.
pub(super) fn decode_popups(reader: &mut Reader<'_>) -> Result<Vec<PopupWindow>, ProtocolError> {
    reader.list("a popup list", |reader| {
        Ok(PopupWindow {
            annotation: reader.object("a popup")?,
            parent: reader.option_object("a popup's parent")?,
            note: reader.option_object("a popup's text note")?,
            quad: reader.quad("a popup's rectangle")?,
            title: reader.option_string("a popup's title")?,
            text: reader.option_string("a popup's text")?,
            modified: reader.option_string("a popup's modification date")?,
            subject: reader.option_string("a popup's subject")?,
            created: reader.option_string("a popup's creation date")?,
            colour: if reader.bool("a popup's colour")? {
                Some(Color {
                    r: reader.f32("a popup's colour")?,
                    g: reader.f32("a popup's colour")?,
                    b: reader.f32("a popup's colour")?,
                    a: reader.f32("a popup's colour")?,
                })
            } else {
                None
            },
            rich: decode_rich(reader)?,
            replies: decode_replies(reader)?,
        })
    })
}

/// [`encode_replies`] read back.
pub(super) fn decode_replies(reader: &mut Reader<'_>) -> Result<Vec<Comment>, ProtocolError> {
    reader.list("a popup's thread", |reader| {
        Ok(Comment {
            annotation: reader.object("a reply")?,
            parent: reader.option_object("a reply's parent")?,
            depth: reader.usize("a reply's depth")?,
            title: reader.option_string("a reply's author")?,
            text: reader.option_string("a reply's text")?,
            modified: reader.option_string("a reply's modification date")?,
            subject: reader.option_string("a reply's subject")?,
            created: reader.option_string("a reply's creation date")?,
            rich: decode_rich(reader)?,
            answers: reader.option_object("what a reply answers")?,
            state: reader.option_string("the state a reply sets")?,
        })
    })
}

/// Encodes §14.7's structure for one page, parent-first.
pub(super) fn encode_accessibility(writer: &mut Writer, nodes: &[AccessibilityNode]) {
    writer.usize(nodes.len());
    for node in nodes {
        let AccessibilityNode {
            parent,
            role,
            standard,
            name,
            titled,
            substituted,
            language,
            name_languages,
            quads,
            header_scope,
            cell,
            summary,
            short,
            bounds,
            allocation,
            artifact,
            print_field,
            control,
            field_flags,
            value,
            value_lines,
            annotation,
            annotation_place,
            link_target,
            headers,
            continues_a_list,
            continued_from,
            lines,
            interleaving,
            drawn,
            enclosed_a_refusal,
            decoration,
            decoration_colour,
            position,
            alignment,
            background,
        } = node;
        writer
            .option_usize(*parent)
            .str(role)
            .u8(standard_kind(standard))
            .str(name)
            .bool(*titled)
            .bool(*substituted)
            .option_str(language.as_deref())
            .u8(scope_kind(*header_scope));
        // §14.9.2.3's changes of language inside the name, which only this side read from the
        // marked-content sequences (ADR 8950).
        encode_languages(writer, name_languages);
        // §14.8.5.4.5's operand: where the cell sits in its table's grid. A host cannot derive
        // any of the three — the column is a fact about the whole grid, Table 384's spans are in
        // §14.7.6's attribute objects, and Table 378's writing mode is inherited down the tree.
        encode_cell(writer, cell.as_ref());
        // §14.8.5.7's two spoken entries — a `Table`'s `/Summary` and a `TH`'s `/Short` — which
        // a host cannot derive: both are the author's words, held in attribute objects only the
        // confined side reads.
        writer
            .option_str(summary.as_deref())
            .option_str(short.as_deref());
        encode_rectangle(writer, bounds.as_ref());
        // §14.8.3.3's content rectangle, beside the stated one rather than folded into it: the
        // two are different kinds of fact and the host decides between them (`tree::place`).
        encode_rectangle(writer, drawn.as_ref());
        // §14.8.3.3's *other* rectangle. Table 379's spacing and Table 378's writing mode are both
        // in §14.7.6's attribute objects, so nothing on the far side could add it to the first.
        encode_rectangle(writer, allocation.as_ref());
        // Table 385's artifact attributes, for an element §14.8.4.8.7 makes an `Artifact`: which
        // kind of artifact it is, which decides what §14.8.2.2.1's text-to-speech engine does
        // about it.
        encode_artifact(writer, artifact.as_ref());
        // Table 383's attributes of a non-interactive form field (§14.8.5.6).
        encode_print_field(writer, print_field.as_ref());
        // Whether the element encloses content this program refused to draw, which is the one
        // thing a host cannot join for itself: it has `Query::Reports` per page and this tree per
        // element, and the join runs through §14.7.5.2's identifiers, which do not cross.
        writer.bool(*enclosed_a_refusal);
        // §12.7's control for the widget behind §14.7.5.3's object reference, where the element
        // names one. `control_kind::NONE` is the absence, so the discriminant carries the option
        // rather than a flag byte in front of it.
        match control {
            Some(control) => encode_control(writer, control),
            None => {
                writer.u8(control_kind::NONE);
            }
        }
        // Table 227's `ReadOnly` and `Required` of that control's field, read through this view's
        // state and the reader's restriction level, which only this side holds (ADR 7407).
        writer
            .bool(field_flags.read_only)
            .bool(field_flags.required);
        // §12.7.4.3's text of that control's field, in the shape `Answer::Fields` gives it: the
        // field's value is read through this view's state, which only this side holds (ADR 1489).
        encode_shown(writer, value.as_ref());
        // §12.5's annotation the element's own object reference names, which is what says the
        // element *is* one — the fact an action request needs and neither the rectangle nor the
        // control carries.
        writer.option_object(*annotation);
        // Where that annotation itself is on the screen, which only this side can say: it is the
        // page's `/Rect` and `/QuadPoints`, read here (ADR 8567).
        encode_rectangle(writer, annotation_place.as_ref());
        // Where a link leads, which is in the action dictionary only this side reads (ADR 10606).
        encode_link_target(writer, link_target.as_ref());
        writer.usize(headers.len());
        for header in headers {
            writer.usize(*header);
        }
        // §14.8.5.5's two entries: that this list carries on an earlier one, and — where the
        // predecessor is in this answer at all — which. Both are in §14.7.6's attribute objects,
        // which only this side reads, and nothing a host can see says a list is a continuation.
        writer.bool(*continues_a_list).option_usize(*continued_from);
        encode_drawn_as(
            writer,
            *decoration,
            decoration_colour.as_ref(),
            *position,
            *alignment,
            background.as_ref(),
        );
        writer.usize(quads.len());
        for quad in quads {
            writer.quad(*quad);
        }
        encode_lines(writer, lines);
        // Where the children stand among those lines, which §14.8.2.5's order needs and the lines
        // alone cannot say.
        writer.usize(interleaving.len());
        for before in interleaving {
            writer.usize(*before);
        }
        // Where §12.7.4.3's layout placed each character of the value above, in the same shape
        // and under the same invariant as the element's own lines (ADR 1501).
        encode_lines(writer, value_lines);
    }
}

/// An untagged page's text, as [`viewer_core::PageStructure::drawn`] carries it (ADRs 3993,
/// 5214): absent, or its order, its lines under `read_lines`' invariant and the catalog's
/// language they were told against (ADR 9192).
pub(super) fn encode_drawn(writer: &mut Writer, drawn: Option<&DrawnText>) {
    match drawn {
        None => {
            writer.u8(0);
        }
        Some(drawn) => {
            writer.u8(match drawn.order {
                DrawnOrder::PageContent => 1,
                DrawnOrder::ArticleThreads => 2,
            });
            encode_lines(writer, &drawn.lines);
            writer.option_str(drawn.language.as_deref());
        }
    }
}

/// [`encode_drawn`]'s inverse, refusing an order it does not write.
pub(super) fn decode_drawn(reader: &mut Reader<'_>) -> Result<Option<DrawnText>, ProtocolError> {
    let order = match reader.u8("which order a page's drawn text is in")? {
        0 => return Ok(None),
        1 => DrawnOrder::PageContent,
        2 => DrawnOrder::ArticleThreads,
        value => {
            return Err(ProtocolError::Unrecognised {
                what: "which order a page's drawn text is in",
                value: u32::from(value),
            });
        }
    };
    Ok(Some(DrawnText {
        order,
        lines: read_lines(reader)?,
        language: reader.option_string("the language of a page's drawn text")?,
    }))
}

/// Each line's text, then one character at a time: how many bytes of that text it produced and
/// where it is. The invariant the far side checks is that the two agree — see `read_lines`.
fn encode_lines(writer: &mut Writer, lines: &[TextLine]) {
    writer.usize(lines.len());
    for line in lines {
        writer.str(&line.text).usize(line.characters.len());
        for character in &line.characters {
            writer.usize(character.bytes).numbers(&character.bounds);
        }
        encode_languages(writer, &line.languages);
    }
}

/// Reads a text's language runs, as [`viewer_core::AccessibilityNode::name_languages`] states
/// them, and refuses runs a host could not slice the text by.
///
/// Every offset must fall on a character boundary of `text` and the offsets must rise, the first
/// at 0: a host turns each into a slice of the string, and a confined side that sent one inside a
/// character would put that slice in the middle of a code point.
fn read_language_runs(
    reader: &mut Reader<'_>,
    text: &str,
    what: &'static str,
) -> Result<Vec<(usize, String)>, ProtocolError> {
    let runs = decode_languages(reader, what)?;
    let mut previous: Option<usize> = None;
    for (offset, _) in &runs {
        let rises = previous.map_or(*offset == 0, |before| *offset > before);
        if !rises || !text.is_char_boundary(*offset) {
            return Err(ProtocolError::Unrecognised {
                what,
                value: u32::try_from(*offset).unwrap_or(u32::MAX),
            });
        }
        previous = Some(*offset);
    }
    Ok(runs)
}

/// Reads §14.7's structure for one page.
///
/// The parent links are checked against the list they index: a node whose parent is itself, or is
/// a node that has not been read yet, is not a tree, and a host walking one would loop. The answer
/// is parent-first by construction on the confined side, which is what makes the check a single
/// comparison rather than a graph traversal.
///
/// Held to what `viewer_core` answers with, by this side: what a host builds from the elements has
/// room for no more ([`MOST_LEVELS`], [`viewer_core::StructureCut::NODES`]).
pub(super) fn decode_accessibility(
    reader: &mut Reader<'_>,
) -> Result<Vec<AccessibilityNode>, ProtocolError> {
    let what = "an accessibility tree";
    let mut at = 0usize;
    // How many elements stand above each one read, itself counted.
    let mut deep: Vec<usize> = Vec::new();
    reader.list_of_at_most(what, viewer_core::StructureCut::NODES, |reader| {
        let parent = reader.option_usize("a node's parent")?;
        if let Some(parent) = parent
            && parent >= at
        {
            return Err(ProtocolError::Unrecognised {
                what: "a node's parent, which must be a node already read",
                value: u32::try_from(parent).unwrap_or(u32::MAX),
            });
        }
        let levels = parent
            .and_then(|parent| deep.get(parent))
            .map_or(1, |above| above.saturating_add(1));
        if levels > MOST_LEVELS {
            return Err(ProtocolError::TooDeep {
                what,
                limit: MOST_LEVELS,
            });
        }
        deep.push(levels);
        let index = at;
        at = at.saturating_add(1);
        let role = reader.string("a node's role")?;
        let standard = read_standard(reader, &role)?;
        let name = reader.string("a node's name")?;
        let titled = reader.bool("a node's title flag")?;
        let substituted = reader.bool("a node's substitution flag")?;
        let language = reader.option_string("a node's language")?;
        let header_scope = read_scope(reader)?;
        let name_languages = read_language_runs(reader, &name, "a node's name languages")?;
        Ok(AccessibilityNode {
            parent,
            role,
            standard,
            name,
            titled,
            substituted,
            language,
            name_languages,
            header_scope,
            cell: decode_cell(reader)?,
            summary: reader.option_string("a table's summary")?,
            short: reader.option_string("a header's short form")?,
            bounds: reader.option_rect("a node's stated bounding box")?,
            drawn: reader.option_rect("a node's drawn extent")?,
            allocation: reader.option_rect("a node's allocation rectangle")?,
            artifact: decode_artifact(reader)?,
            print_field: decode_print_field(reader)?,
            enclosed_a_refusal: reader.bool("a node's refusal flag")?,
            control: decode_optional_control(reader)?,
            field_flags: viewer_core::FieldFlags {
                read_only: reader.bool("a field's read-only flag")?,
                required: reader.bool("a field's required flag")?,
            },
            value: decode_shown(reader)?,
            annotation: reader.option_object("a node's annotation")?,
            annotation_place: reader.option_rect("a node's annotation's place")?,
            link_target: decode_link_target(reader)?,
            // §14.8.4.8.3's header cells, checked the same way the parent link is: a header is a
            // cell the search walked *out to*, so it is always a node already read, and one that
            // is not would be a confined side pointing a host at something it has not been given.
            headers: reader.list("a node's header cells", |reader| {
                let header = reader.usize("a node's header cell")?;
                if header >= index {
                    return Err(ProtocolError::Unrecognised {
                        what: "a node's header cell, which must be a node already read",
                        value: u32::try_from(header).unwrap_or(u32::MAX),
                    });
                }
                Ok(header)
            })?,
            continues_a_list: reader.bool("a node's list-continuation flag")?,
            // §14.8.5.5's predecessor, checked exactly as the parent link and the header cells
            // are: `pdf_model::structure::list_predecessors` only ever answers with a list the
            // walk had already passed, so a forward index is a confined side pointing a host at
            // something it has not been given.
            continued_from: match reader.option_usize("a node's continued-from list")? {
                Some(from) if from >= index => {
                    return Err(ProtocolError::Unrecognised {
                        what: "a node's continued-from list, which must be a node already read",
                        value: u32::try_from(from).unwrap_or(u32::MAX),
                    });
                }
                other => other,
            },
            decoration: read_decoration(reader)?,
            decoration_colour: read_colour(reader, "a node's text decoration colour")?,
            position: read_position(reader)?,
            alignment: read_alignment(reader)?,
            background: read_colour(reader, "a node's background colour")?,
            quads: super::wire::read_quads(reader, "a node's shapes")?,
            lines: read_lines(reader)?,
            interleaving: reader.list("a node's child positions", |reader| {
                reader.usize("a child's position among the lines")
            })?,
            value_lines: read_lines(reader)?,
        })
    })
}

/// Reads the lines of one element's own text, with the invariant a text interface indexes by.
///
/// [`viewer_core::TextLine`] states that its text is exactly the readback of its characters, and
/// every platform's text interface turns an offset into the string into an index into the
/// characters by walking their byte counts. A confined side that sent the two out of step would
/// put a host's caret arithmetic past the end of its own string, so the sum is checked here —
/// which is the side of the wire where the producer is not to be trusted.
fn read_lines(reader: &mut Reader<'_>) -> Result<Vec<TextLine>, ProtocolError> {
    reader.list("a node's lines", |reader| {
        let text = reader.string("a line's text")?;
        let characters = reader.list("a line's characters", |reader| {
            Ok(Character {
                bytes: reader.usize("a character's bytes")?,
                bounds: reader.rect("a character's box")?,
            })
        })?;
        let stated = characters
            .iter()
            .try_fold(0usize, |sum, character| sum.checked_add(character.bytes));
        if stated != Some(text.len()) {
            return Err(ProtocolError::Unrecognised {
                what: "a line whose characters and text disagree",
                value: u32::try_from(stated.unwrap_or(usize::MAX)).unwrap_or(u32::MAX),
            });
        }
        let languages = read_language_runs(reader, &text, "a line's languages")?;
        Ok(TextLine {
            text,
            characters,
            languages,
        })
    })
}

/// What a node's role means, as one byte: `0` for a standard type, then one per
/// [`Nonstandard`] reason.
///
/// A standard type crosses as the flag alone and is read back from the role name beside it,
/// because `pdf_model::structure::Tree::mapped_role` answers a standard type only for a name
/// that reads as exactly that type in either standard structure namespace — the name is the
/// type's spelling, and a second statement of it on the wire could only disagree with the first.
/// What cannot be read back from the name is the *refusal*, which is why it crosses (ADR 2028).
fn standard_kind(standard: &Result<StandardType, Nonstandard>) -> u8 {
    match standard {
        Ok(_) => 0,
        Err(Nonstandard::Unstated) => 1,
        Err(Nonstandard::Undefined) => 2,
        Err(Nonstandard::Foreign) => 3,
        Err(Nonstandard::Circular) => 4,
        Err(Nonstandard::MathMl) => 5,
    }
}

/// The inverse of [`standard_kind`], given the role name it was written beside.
fn read_standard(
    reader: &mut Reader<'_>,
    role: &str,
) -> Result<Result<StandardType, Nonstandard>, ProtocolError> {
    let kind = reader.u8("a node's standard type")?;
    Ok(match kind {
        0 => Ok(StandardType::read(role).ok_or_else(|| {
            unrecognised(
                "a node's standard type, which its role name does not read as",
                kind,
            )
        })?),
        1 => Err(Nonstandard::Unstated),
        2 => Err(Nonstandard::Undefined),
        3 => Err(Nonstandard::Foreign),
        4 => Err(Nonstandard::Circular),
        5 => Err(Nonstandard::MathMl),
        value => return Err(unrecognised("a node's standard type", value)),
    })
}

/// One of a node's three rectangles, behind a flag byte that says whether there is one.
fn encode_rectangle(writer: &mut Writer, rectangle: Option<&[f32; 4]>) {
    match rectangle {
        Some(rectangle) => {
            writer.u8(1).numbers(rectangle);
        }
        None => {
            writer.u8(0);
        }
    }
}

/// Table 380's decoration, its colour and the text's position, Table 379's alignment and Table
/// 378's background, which `viewer_core` resolves down the tree by each cell's own reach —
/// §14.8.4.1's categories and §14.7.6's attribute objects, neither of which a host holds (ADRs
/// 2384, 3191, 3278).
fn encode_drawn_as(
    writer: &mut Writer,
    decoration: TextDecoration,
    colour: Option<&[f32; 3]>,
    position: TextPosition,
    alignment: Option<LineAlignment>,
    background: Option<&[f32; 3]>,
) {
    writer.u8(decoration_kind(decoration));
    encode_colour(writer, colour);
    writer.u8(position_kind(position));
    writer.u8(alignment_kind(alignment));
    encode_colour(writer, background);
}

/// A structure attribute's RGB colour, or its absence, as [`read_colour`] reads it.
fn encode_colour(writer: &mut Writer, colour: Option<&[f32; 3]>) {
    match colour {
        Some(colour) => {
            writer.u8(1).numbers(colour);
        }
        None => {
            writer.u8(0);
        }
    }
}

/// Table 380's `/TextDecorationType`, as one byte: the standard's closed set of four.
fn decoration_kind(decoration: TextDecoration) -> u8 {
    match decoration {
        TextDecoration::None => 0,
        TextDecoration::Underline => 1,
        TextDecoration::Overline => 2,
        TextDecoration::LineThrough => 3,
    }
}

/// The inverse of [`decoration_kind`].
fn read_decoration(reader: &mut Reader<'_>) -> Result<TextDecoration, ProtocolError> {
    Ok(match reader.u8("a node's text decoration")? {
        0 => TextDecoration::None,
        1 => TextDecoration::Underline,
        2 => TextDecoration::Overline,
        3 => TextDecoration::LineThrough,
        value => return Err(unrecognised("a node's text decoration", value)),
    })
}

/// Table 380's `/TextDecorationColor` or Table 378's `/BackgroundColor`, held to the entries' own
/// range on the side of the wire where the producer is not trusted: "three numbers in the range
/// 0.0 to 1.0".
fn read_colour(
    reader: &mut Reader<'_>,
    what: &'static str,
) -> Result<Option<[f32; 3]>, ProtocolError> {
    match reader.u8(what)? {
        0 => Ok(None),
        1 => {
            let colour = [reader.f32(what)?, reader.f32(what)?, reader.f32(what)?];
            if colour
                .iter()
                .all(|component| (0.0..=1.0).contains(component))
            {
                Ok(Some(colour))
            } else {
                Err(unrecognised(
                    "a node's colour, which must lie in 0.0 to 1.0",
                    1,
                ))
            }
        }
        value => Err(unrecognised(what, value)),
    }
}

/// Table 380's `/TextPosition`, as `viewer_core` resolved it, as one byte.
fn position_kind(position: TextPosition) -> u8 {
    match position {
        TextPosition::Normal => 0,
        TextPosition::Sup => 1,
        TextPosition::Sub => 2,
    }
}

/// The inverse of [`position_kind`].
fn read_position(reader: &mut Reader<'_>) -> Result<TextPosition, ProtocolError> {
    Ok(match reader.u8("a node's text position")? {
        0 => TextPosition::Normal,
        1 => TextPosition::Sup,
        2 => TextPosition::Sub,
        value => return Err(unrecognised("a node's text position", value)),
    })
}

/// Table 379's `/TextAlign` as `viewer_core` turned it into a page edge, as one byte: like
/// [`decoration_kind`], resolved on this side, because the attribute objects and the writing mode
/// that turn it are §14.7.6's and only this side reads them (ADR 3191).
fn alignment_kind(alignment: Option<LineAlignment>) -> u8 {
    match alignment {
        None => 0,
        Some(LineAlignment::Left) => 1,
        Some(LineAlignment::Right) => 2,
        Some(LineAlignment::Center) => 3,
        Some(LineAlignment::Justify) => 4,
    }
}

/// The inverse of [`alignment_kind`].
fn read_alignment(reader: &mut Reader<'_>) -> Result<Option<LineAlignment>, ProtocolError> {
    Ok(match reader.u8("a node's text alignment")? {
        0 => None,
        1 => Some(LineAlignment::Left),
        2 => Some(LineAlignment::Right),
        3 => Some(LineAlignment::Center),
        4 => Some(LineAlignment::Justify),
        value => return Err(unrecognised("a node's text alignment", value)),
    })
}

/// Table 384's `/Scope`, as one byte.
///
/// A discriminant of its own rather than an `Option` of a name: the three values are the
/// standard's closed set, and a name would let the confined side send a fourth.
fn scope_kind(scope: Option<HeaderScope>) -> u8 {
    match scope {
        None => 0,
        Some(HeaderScope::Row) => 1,
        Some(HeaderScope::Column) => 2,
        Some(HeaderScope::Both) => 3,
    }
}

/// Table 385's artifact attributes, or one byte saying the element is not an artifact.
///
/// The kind is a discriminant with `0` for "states none", which §14.8.2.2.2 calls a generic
/// artifact; `/Attached` is written even though Table 385 has no such entry, because the value
/// crossing is [`pdf_model::structure::Artifact`] and a member silently dropped here is a member
/// a later reader of the property list form would find missing.
fn encode_artifact(writer: &mut Writer, artifact: Option<&Artifact>) {
    let Some(artifact) = artifact else {
        writer.bool(false);
        return;
    };
    writer
        .bool(true)
        .u8(artifact_kind(artifact.kind))
        .option_str(artifact.subtype.as_deref());
    match artifact.bbox {
        Some(rect) => {
            writer.u8(1).numbers(&rect);
        }
        None => {
            writer.u8(0);
        }
    }
    for edge in artifact.attached {
        writer.bool(edge);
    }
}

/// What a link does: which kind of act as one byte, `0` where the element is no link or does nothing, and
/// then the address, the file or the page. A link that does several is their number and each of them.
fn encode_link_target(writer: &mut Writer, target: Option<&LinkTarget>) {
    let Some(target) = target else {
        writer.u8(0);
        return;
    };
    if let LinkTarget::InTurn(acts) = target {
        writer.u8(IN_TURN).usize(acts.len());
        for act in acts {
            encode_link_act(writer, act);
        }
    } else {
        encode_link_act(writer, target);
    }
}

/// The byte that says a link does several things.
const IN_TURN: u8 = 11;

/// One thing a link does. A list inside a list, which the core never answers, crosses as
/// [`LinkTarget::More`].
fn encode_link_act(writer: &mut Writer, act: &LinkTarget) {
    match act {
        LinkTarget::Uri(uri) => writer.u8(1).str(uri),
        LinkTarget::Page(page) => writer.u8(2).usize(*page),
        LinkTarget::File(file) => writer.u8(3).str(file),
        LinkTarget::Submission(url) => writer.u8(4).str(url),
        LinkTarget::Import(file) => writer.u8(5).str(file),
        LinkTarget::Embedded(file) => writer.u8(6).option_str(file.as_deref()),
        LinkTarget::Article(file) => writer.u8(7).option_str(file.as_deref()),
        LinkTarget::Script => writer.u8(8),
        LinkTarget::Here => writer.u8(9),
        LinkTarget::More | LinkTarget::InTurn(_) => writer.u8(10),
    };
}

/// Reads what [`encode_link_target`] wrote. The strings are the document's and are carried as they
/// stand; what shows them escapes them.
fn decode_link_target(reader: &mut Reader<'_>) -> Result<Option<LinkTarget>, ProtocolError> {
    Ok(match reader.u8("what a link does")? {
        0 => None,
        IN_TURN => Some(LinkTarget::InTurn(reader.list_of_at_most(
            "what a link does in turn",
            LinkTarget::MOST_TOLD.saturating_add(1),
            |reader| {
                let kind = reader.u8("what a link does")?;
                decode_link_act(reader, kind)
            },
        )?)),
        kind => Some(decode_link_act(reader, kind)?),
    })
}

/// Reads what [`encode_link_act`] wrote behind the byte `kind`.
fn decode_link_act(reader: &mut Reader<'_>, kind: u8) -> Result<LinkTarget, ProtocolError> {
    Ok(match kind {
        1 => LinkTarget::Uri(reader.string("a link's address")?),
        2 => LinkTarget::Page(reader.usize("a link's page")?),
        3 => LinkTarget::File(reader.string("a link's file")?),
        4 => LinkTarget::Submission(reader.string("the address a link sends to")?),
        5 => LinkTarget::Import(reader.string("the file a link takes data from")?),
        6 => LinkTarget::Embedded(reader.option_string("the file a link's embedded file is in")?),
        7 => LinkTarget::Article(reader.option_string("the file a link's article is in")?),
        8 => LinkTarget::Script,
        9 => LinkTarget::Here,
        10 => LinkTarget::More,
        other => {
            return Err(ProtocolError::Unrecognised {
                what: "what a link does",
                value: u32::from(other),
            });
        }
    })
}

/// Table 383's three entries: the role as one byte (`0` where none is stated), the state as one
/// byte, and the alternate name.
fn encode_print_field(writer: &mut Writer, field: Option<&PrintField>) {
    let Some(field) = field else {
        writer.bool(false);
        return;
    };
    let role = match field.role {
        None => 0,
        Some(FieldRole::RadioButton) => 1,
        Some(FieldRole::CheckBox) => 2,
        Some(FieldRole::PushButton) => 3,
        Some(FieldRole::TextValue) => 4,
        Some(FieldRole::ListBox) => 5,
    };
    let checked = match field.checked {
        Checked::On => 0,
        Checked::Off => 1,
        Checked::Neutral => 2,
    };
    writer
        .bool(true)
        .u8(role)
        .u8(checked)
        .option_str(field.description.as_deref());
}

/// Reads what [`encode_print_field`] wrote, refusing a role or a state this build does not define.
fn decode_print_field(reader: &mut Reader<'_>) -> Result<Option<PrintField>, ProtocolError> {
    if !reader.bool("a node's print-field attributes")? {
        return Ok(None);
    }
    let role = match reader.u8("a print field's role")? {
        0 => None,
        1 => Some(FieldRole::RadioButton),
        2 => Some(FieldRole::CheckBox),
        3 => Some(FieldRole::PushButton),
        4 => Some(FieldRole::TextValue),
        5 => Some(FieldRole::ListBox),
        value => return Err(unrecognised("a print field's role", value)),
    };
    let checked = match reader.u8("a print field's state")? {
        0 => Checked::On,
        1 => Checked::Off,
        2 => Checked::Neutral,
        value => return Err(unrecognised("a print field's state", value)),
    };
    let description = reader.option_string("a print field's alternate name")?;
    Ok(Some(PrintField {
        role,
        checked,
        description,
    }))
}

/// §14.8.2.2's artifact types, as one byte. `0` is an artifact that states no type.
fn artifact_kind(kind: Option<ArtifactKind>) -> u8 {
    match kind {
        None => 0,
        Some(ArtifactKind::Pagination) => 1,
        Some(ArtifactKind::Layout) => 2,
        Some(ArtifactKind::Page) => 3,
        Some(ArtifactKind::Background) => 4,
        Some(ArtifactKind::Inline) => 5,
    }
}

/// Reads what [`encode_artifact`] wrote, refusing a type this build does not define.
fn decode_artifact(reader: &mut Reader<'_>) -> Result<Option<Artifact>, ProtocolError> {
    if !reader.bool("a node's artifact")? {
        return Ok(None);
    }
    let kind = match reader.u8("an artifact's type")? {
        0 => None,
        1 => Some(ArtifactKind::Pagination),
        2 => Some(ArtifactKind::Layout),
        3 => Some(ArtifactKind::Page),
        4 => Some(ArtifactKind::Background),
        5 => Some(ArtifactKind::Inline),
        value => return Err(unrecognised("an artifact's type", value)),
    };
    let subtype = reader.option_string("an artifact's subtype")?;
    let bbox = reader.option_rect("an artifact's bounding box")?;
    let mut attached = [false; 4];
    for edge in &mut attached {
        *edge = reader.bool("an artifact's attached edge")?;
    }
    Ok(Some(Artifact {
        kind,
        subtype,
        bbox,
        attached,
    }))
}

/// §14.8.5.4.5's grid place for a cell, or one byte saying the element is not one.
///
/// Every number is a `usize` a document decided — Table 384's two spans are read off the file —
/// so nothing here is range-checked beyond what the reader already does: the arithmetic that
/// consumes them saturates, and a row index no cell shares is a cell alone in its row.
fn encode_cell(writer: &mut Writer, cell: Option<&TableCell>) {
    let Some(cell) = cell else {
        writer.bool(false);
        return;
    };
    writer
        .bool(true)
        .usize(cell.table)
        .usize(cell.place.row)
        .usize(cell.place.column)
        .usize(cell.place.row_span)
        .usize(cell.place.column_span)
        .u8(progression_kind(cell.progression));
}

/// §14.8.3.3's block progression, as one byte.
fn progression_kind(progression: BlockProgression) -> u8 {
    match progression {
        BlockProgression::TopToBottom => 0,
        BlockProgression::BottomToTop => 1,
        BlockProgression::RightToLeft => 2,
        BlockProgression::LeftToRight => 3,
    }
}

/// Reads what [`encode_cell`] wrote, refusing a progression this build does not define.
fn decode_cell(reader: &mut Reader<'_>) -> Result<Option<TableCell>, ProtocolError> {
    if !reader.bool("a node's table cell")? {
        return Ok(None);
    }
    let table = reader.usize("a cell's table")?;
    let place = CellPlacement {
        row: reader.usize("a cell's row")?,
        column: reader.usize("a cell's column")?,
        row_span: reader.usize("a cell's row span")?,
        column_span: reader.usize("a cell's column span")?,
    };
    let progression = match reader.u8("a cell's block progression")? {
        0 => BlockProgression::TopToBottom,
        1 => BlockProgression::BottomToTop,
        2 => BlockProgression::RightToLeft,
        3 => BlockProgression::LeftToRight,
        value => return Err(unrecognised("a cell's block progression", value)),
    };
    Ok(Some(TableCell {
        table,
        place,
        progression,
    }))
}

/// Reads what [`scope_kind`] wrote, refusing a value this build does not define.
fn read_scope(reader: &mut Reader<'_>) -> Result<Option<HeaderScope>, ProtocolError> {
    Ok(match reader.u8("a header cell's axis")? {
        0 => None,
        1 => Some(HeaderScope::Row),
        2 => Some(HeaderScope::Column),
        3 => Some(HeaderScope::Both),
        value => return Err(unrecognised("a header cell's axis", value)),
    })
}

/// §12.7's form fields on the page being shown, with their widgets placed.
///
/// The twelfth answer, and the one ADR 0235's audit called the gap. Every field of every type is
/// named in a destructuring pattern for this module's stated reason: a field added in
/// `pdf-model` or `viewer-core` has to fail to compile rather than stop crossing, and a control
/// that lost its `/MaxLen` on the confined path would be a form a host built differently
/// depending on which side of the pipe it was on.
/// §12.7.4.3's value, with Table 231 bit 14's answer to whether it *is* the value.
///
/// One function for every place a field's value crosses — [`viewer_core::Answer::Field`], this
/// module's `Fields` and [`viewer_core::AccessibilityNode::value`] — so that they cannot come to
/// disagree about the flag. ADRs 0247 and 1489.
pub(super) fn encode_shown(writer: &mut Writer, value: Option<&ShownValue>) {
    match value {
        Some(shown) => {
            writer.bool(true).str(&shown.text).bool(shown.obscured);
        }
        None => {
            writer.bool(false);
        }
    }
}

/// Reads one back.
///
/// # Errors
///
/// [`ProtocolError::Truncated`] where the message ends inside it.
pub(super) fn decode_shown(reader: &mut Reader<'_>) -> Result<Option<ShownValue>, ProtocolError> {
    if !reader.bool("whether a field has a text value")? {
        return Ok(None);
    }
    Ok(Some(ShownValue {
        text: reader.string("a field's value")?,
        obscured: reader.bool("whether a field's value is Table 231 bit 14's echo")?,
    }))
}

/// Writes a page's fields, their names first as one table of links (ADR 4741): every distinct
/// partial name once, then every link as its parent's place and its partial name's, then each
/// field naming its link. The other side rebuilds each name from names already rebuilt, so a chain
/// `d` deep crosses as `d` links and not as `d²/2` partial names.
pub(super) fn encode_fields(writer: &mut Writer, fields: &[FormField]) {
    let places = encode_name_links(writer, fields.iter().map(|field| &field.name.qualified));
    writer.usize(fields.len());
    for (field, place) in fields.iter().zip(places) {
        let FormField {
            name,
            control,
            value,
            displayed,
            read_only,
            required,
            no_export,
            widgets,
        } = field;
        writer.usize(place).option_str(name.alternative.as_deref());
        encode_shown(writer, value.as_ref());
        writer.option_str(displayed.as_deref());
        writer.bool(*read_only).bool(*required).bool(*no_export);
        encode_control(writer, control);
        writer.usize(widgets.len());
        for widget in widgets {
            let FormWidget {
                annotation,
                quad,
                on_state,
                export,
                on,
                words_turned,
            } = widget;
            writer.object(*annotation).quad(*quad);
            writer
                .option_str(on_state.as_deref())
                .option_str(export.as_deref())
                .bool(*on)
                .bool(*words_turned);
        }
    }
}

/// Writes `names` as one table of links (ADR 4741): every distinct partial name once, then every
/// link as its parent's place and its partial name's. Answers each name's place, in order, for the
/// list that follows the table to name it by.
pub(super) fn encode_name_links<'a>(
    writer: &mut Writer,
    names: impl Iterator<Item = &'a QualifiedName>,
) -> Vec<usize> {
    let mut links = NameLinks::new();
    let places: Vec<usize> = names.map(|name| links.place(name)).collect();
    writer.usize(links.partials().len());
    for partial in links.partials() {
        writer.str(partial);
    }
    writer.usize(links.len());
    for (parent, partial) in links.links() {
        writer.option_usize(parent).usize(partial);
    }
    places
}

/// Writes one field's name as [`encode_name_links`] writes a page's, followed by its place: what a
/// command, an event or an answer naming a single field carries, so that the name of a field deep
/// in a chain whose partial names share one string crosses as that string once and a link a level
/// rather than as its text (ADR 4933).
pub(super) fn encode_qualified(writer: &mut Writer, name: &QualifiedName) {
    let places = encode_name_links(writer, std::iter::once(name));
    // not a repair: one name placed answers one place, so the default is never taken.
    writer.usize(places.first().copied().unwrap_or_default());
}

/// Reads [`encode_qualified`]'s name back, refusing a place outside its own table.
pub(super) fn decode_qualified(reader: &mut Reader<'_>) -> Result<QualifiedName, ProtocolError> {
    let names = decode_name_links(reader)?;
    names
        .name(reader.usize("a field's name link")?)
        .map_err(unwritten)
}

/// Reads [`encode_name_links`]' table back, each link from links already read.
pub(super) fn decode_name_links(reader: &mut Reader<'_>) -> Result<NameLinksReader, ProtocolError> {
    let counted = Element::of::<std::sync::Arc<str>>().beside::<Counts>();
    let partials = reader.table("a field name's partial names", counted, |reader| {
        Ok(std::sync::Arc::<str>::from(
            reader.string("a field's partial name")?,
        ))
    })?;
    let mut names = NameLinksReader::new(partials);
    let what = "the links a page's field names hold";
    // A parent's presence and a partial name's index; and a name is an `Arc` of its own link, which
    // holds its parent, its partial name and two numbers.
    let link = Element::of::<QualifiedName>().at_least(1 + 8).beside::<(
        Counts,
        Option<QualifiedName>,
        std::sync::Arc<str>,
        [usize; 2],
    )>();
    reader.each(what, link, |reader| {
        let parent = reader.option_usize("a field name's parent link")?;
        let partial = reader.usize("a field name's partial name")?;
        names.push(parent, partial).map_err(unwritten)
    })?;
    Ok(names)
}

/// A link naming an entry not written before it, as the wire's own refusal of an index past a
/// table it has read.
pub(super) fn unwritten(error: UnwrittenLink) -> ProtocolError {
    ProtocolError::OutOfTable {
        what: error.what,
        index: error.index,
        held: error.held,
    }
}

/// Reads them back.
pub(super) fn decode_fields(reader: &mut Reader<'_>) -> Result<Vec<FormField>, ProtocolError> {
    let names = decode_name_links(reader)?;
    reader.list("a form field list", |reader| {
        Ok(FormField {
            name: FieldName {
                qualified: names
                    .name(reader.usize("a field's name link")?)
                    .map_err(unwritten)?,
                alternative: reader.option_string("a field's alternative name")?,
            },
            value: decode_shown(reader)?,
            displayed: reader.option_string("what a field displays")?,
            read_only: reader.bool("a field's ReadOnly flag")?,
            required: reader.bool("a field's Required flag")?,
            no_export: reader.bool("a field's NoExport flag")?,
            control: decode_control(reader)?,
            widgets: reader.list("a field's widgets", |reader| {
                Ok(FormWidget {
                    annotation: reader.object("a widget")?,
                    quad: reader.quad("a widget's rectangle")?,
                    on_state: reader.option_string("a widget's on state")?,
                    export: reader.option_string("a widget's export value")?,
                    on: reader.bool("a widget's state")?,
                    words_turned: reader.bool("whether a widget's words lie turned")?,
                })
            })?,
        })
    })
}

/// Which of §12.7.5's types the field is, and its own table's flags.
fn encode_control(writer: &mut Writer, control: &Control) {
    match control {
        Control::PushButton => {
            writer.u8(control_kind::PUSH_BUTTON);
        }
        Control::CheckBox { on } => {
            writer.u8(control_kind::CHECK_BOX).bool(*on);
        }
        Control::RadioButton {
            on,
            no_toggle_to_off,
            in_unison,
        } => {
            writer
                .u8(control_kind::RADIO_BUTTON)
                .bool(*on)
                .bool(*no_toggle_to_off)
                .bool(*in_unison);
        }
        Control::Text(text) => {
            let TextControl {
                multiline,
                password,
                file_select,
                do_not_spell_check,
                do_not_scroll,
                comb,
                max_len,
                rich_text,
            } = text;
            writer
                .u8(control_kind::TEXT)
                .bool(*multiline)
                .bool(*password)
                .bool(*file_select)
                .bool(*do_not_spell_check)
                .bool(*do_not_scroll)
                .bool(*rich_text);
            encode_count(writer, *comb);
            encode_count(writer, *max_len);
        }
        Control::Choice(choice) => {
            let ChoiceControl {
                combo,
                editable,
                multi_select,
                do_not_spell_check,
                commit_on_selection,
                options,
                selected,
                top,
            } = choice;
            writer
                .u8(control_kind::CHOICE)
                .bool(*combo)
                .bool(*editable)
                .bool(*multi_select)
                .bool(*do_not_spell_check)
                .bool(*commit_on_selection)
                .usize(*top);
            writer.usize(options.len());
            for option in options {
                let Choice { export, label } = option;
                writer.option_str(export.as_deref()).str(label);
            }
            writer.usize(selected.len());
            for index in selected {
                writer.usize(*index);
            }
        }
        Control::Signature => {
            writer.u8(control_kind::SIGNATURE);
        }
        Control::Unstated => {
            writer.u8(control_kind::UNSTATED);
        }
    }
}

/// Reads one back.
fn decode_control(reader: &mut Reader<'_>) -> Result<Control, ProtocolError> {
    let kind = reader.u8("a form control")?;
    decode_control_kind(reader, kind)?.ok_or_else(|| unrecognised("a form control", kind))
}

/// Reads a control that may be absent, which is what an element naming no widget encodes as.
///
/// `control_kind::NONE` is the absence rather than a flag byte in front of the discriminant: the
/// enumeration already needs one byte and a field's control is never optional on the wire, so the
/// two callers differ only in whether zero is a value they accept.
fn decode_optional_control(reader: &mut Reader<'_>) -> Result<Option<Control>, ProtocolError> {
    let what = "a structure element's form control";
    let kind = reader.u8(what)?;
    if kind == control_kind::NONE {
        return Ok(None);
    }
    match decode_control_kind(reader, kind)? {
        Some(control) => Ok(Some(control)),
        None => Err(unrecognised(what, kind)),
    }
}

/// One control's body, given the discriminant already read.
///
/// `None` for a discriminant this build does not define, which each caller reports in its own
/// words — the two describe different things and a shared message would name the wrong one.
fn decode_control_kind(
    reader: &mut Reader<'_>,
    kind: u8,
) -> Result<Option<Control>, ProtocolError> {
    Ok(Some(match kind {
        control_kind::PUSH_BUTTON => Control::PushButton,
        control_kind::CHECK_BOX => Control::CheckBox {
            on: reader.bool("a check box's state")?,
        },
        control_kind::RADIO_BUTTON => Control::RadioButton {
            on: reader.bool("a radio set's state")?,
            no_toggle_to_off: reader.bool("a radio set's NoToggleToOff flag")?,
            in_unison: reader.bool("a radio set's RadiosInUnison flag")?,
        },
        control_kind::TEXT => Control::Text(TextControl {
            multiline: reader.bool("a text field's Multiline flag")?,
            password: reader.bool("a text field's Password flag")?,
            file_select: reader.bool("a text field's FileSelect flag")?,
            do_not_spell_check: reader.bool("a text field's DoNotSpellCheck flag")?,
            do_not_scroll: reader.bool("a text field's DoNotScroll flag")?,
            rich_text: reader.bool("a text field's RichText flag")?,
            comb: decode_count(reader, "a comb field's cell count")?,
            max_len: decode_count(reader, "a text field's /MaxLen")?,
        }),
        control_kind::CHOICE => Control::Choice(ChoiceControl {
            combo: reader.bool("a choice field's Combo flag")?,
            editable: reader.bool("a choice field's Edit flag")?,
            multi_select: reader.bool("a choice field's MultiSelect flag")?,
            do_not_spell_check: reader.bool("a choice field's DoNotSpellCheck flag")?,
            commit_on_selection: reader.bool("a choice field's CommitOnSelChange flag")?,
            top: reader.usize("a list box's /TI")?,
            options: reader.list("a choice field's /Opt", |reader| {
                Ok(Choice {
                    export: reader.option_string("an option's export value")?,
                    label: reader.string("an option's label")?,
                })
            })?,
            selected: reader.list("a choice field's selection", |reader| {
                reader.usize("a selected option")
            })?,
        }),
        control_kind::SIGNATURE => Control::Signature,
        control_kind::UNSTATED => Control::Unstated,
        _ => return Ok(None),
    }))
}

/// An optional count, as a flag and a fixed-width number.
///
/// `Option<u32>` rather than `Option<usize>`, because Table 232's `/MaxLen` and Table 231 bit 25's
/// cell count are what the file states and both are bounded by the entry's own type. A flag beside
/// a fixed-width number rather than a length prefix keeps the absent case one byte and the present
/// case five, with no arithmetic on either side.
fn encode_count(writer: &mut Writer, count: Option<u32>) {
    writer.bool(count.is_some()).u32(count.unwrap_or_default());
}

/// Reads one back.
fn decode_count(reader: &mut Reader<'_>, what: &'static str) -> Result<Option<u32>, ProtocolError> {
    let stated = reader.bool(what)?;
    let count = reader.u32(what)?;
    Ok(stated.then_some(count))
}

/// [`Control`]'s discriminants: §12.7.5's four types, with buttons split as §12.7.5.2 splits them.
mod control_kind {
    /// No control at all, which is every structure element that names no widget annotation.
    ///
    /// Never written for a [`super::Control`] itself: a field always has one of the seven below,
    /// `UNSTATED` included.
    pub(super) const NONE: u8 = 0;
    pub(super) const PUSH_BUTTON: u8 = 1;
    pub(super) const CHECK_BOX: u8 = 2;
    pub(super) const RADIO_BUTTON: u8 = 3;
    pub(super) const TEXT: u8 = 4;
    pub(super) const CHOICE: u8 = 5;
    pub(super) const SIGNATURE: u8 = 6;
    /// Table 226 makes `/FT` required and this is a field that states none.
    pub(super) const UNSTATED: u8 = 7;
}

/// A discriminant this build does not define.
pub(super) fn unrecognised(what: &'static str, value: u8) -> ProtocolError {
    ProtocolError::Unrecognised {
        what,
        value: u32::from(value),
    }
}
