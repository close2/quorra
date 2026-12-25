//! Table 50's operators that bring other content onto the page: `Do`, `sh` and the inline image's
//! `BI`, `ID` and `EI`.

use std::sync::Arc;

use super::machine::Machine;
use super::operands::name_at;

use pdf_syntax::{Dictionary, Name, Object};

use crate::content::reader::{ContentReader, Operator};
use crate::content::report::Unsupported;
use crate::inline_image::InlineImageError;

use crate::content::Interpreter;

impl Interpreter<'_> {
    /// The `XObject` operator of Table 50 (ISO 32000-2 §8.10.1): `Do`.
    pub(super) fn run_xobject_op(
        &mut self,
        operands: &[Object],
        resources: &Dictionary,
        machine: &mut Machine,
    ) {
        self.draw_xobject(operands, resources, &machine.state);
    }

    /// The shading operator of Table 50 (ISO 32000-2 §8.7.4.2): `sh`.
    pub(super) fn run_shading_op(
        &mut self,
        operands: &[Object],
        resources: &Dictionary,
        machine: &mut Machine,
    ) {
        // not a repair here: an `sh` with no name is logged by the loop
        //   (OPERATOR_SHORT_OF_OPERANDS) or the content survey (OPERAND_OF_THE_WRONG_TYPE); the
        //   empty name names no resource, and `paint_shading` reports it missing and paints
        //   nothing.
        let name = name_at(operands, 0).unwrap_or_else(|| Name::new(Vec::new()));
        self.paint_shading(&name, resources, &machine.state);
    }

    /// The inline image operators of Table 50 (ISO 32000-2 §8.9.7): `BI`, and `ID` and `EI` where
    /// they are met outside one.
    pub(super) fn run_inline_image_op(
        &mut self,
        operator: Operator,
        reader: &mut ContentReader<'_>,
        resources: &Dictionary,
        machine: &mut Machine,
    ) {
        let Machine {
            state,
            compatibility,
            ..
        } = machine;
        match operator {
            // §8.9.7: an image written into the content stream rather than as an
            // `XObject`. `crate::inline_image` turns it into the stream the same image
            // would have been as an `XObject`, so from here on it is an ordinary image —
            // including §8.6.8's rule about an uncoloured figure, which `draw_image`
            // owns and which is what a Type 3 glyph drawn as an inline mask needs.
            //
            // The lexer is moved past the data on every path, error included: the bytes
            // between `ID` and `EI` are not a program, and tokenising them would emit
            // drawing commands from image samples.
            Operator::BeginImage => {
                let scanned = self.inline_image(reader, resources);
                reader.skip(scanned.resume);
                // A hidden layer suppresses the drawing and the report both: an image
                // the document turns off is not one we failed to draw (§8.11.3.1).
                if !self.is_hidden() {
                    match scanned.image {
                        // Table 91 marks `/W` and `/H` required, and the pairs that state them are
                        // the stream's own bytes: an inline image without one is not written as
                        // §8.9.7 writes one, where an image `XObject` without one is an object the
                        // file holds and stays `Unsupported::Image` (ADR 2759).
                        Ok(stream) => {
                            if let Some(key) = missing_extent(&stream.dict) {
                                self.note(Unsupported::MalformedInlineImage {
                                    detail: format!("no /{key}, which Table 91 requires"),
                                });
                                self.image_left_out(state);
                            } else {
                                // The stream is new at every `BI`, so `image::RasterCache` is
                                // told to name it by its content: a hatching states the same
                                // few samples once per tiling cell, and an entry named by this
                                // allocation's address could answer none of them (ADR 0399).
                                let stream = Arc::new(stream);
                                self.draw_image(
                                    crate::image::NamedStream::inline(&stream),
                                    ("<inline>", scanned.colour_space_resource.as_ref()),
                                    resources,
                                    state,
                                );
                            }
                        }
                        // A pair §8.9.7 does not admit, or a stream that ends inside the
                        // image, is the stream's own syntax; the rest are an image this reader
                        // could not read (ADR 2759).
                        Err(
                            error @ (InlineImageError::Malformed { .. }
                            | InlineImageError::Truncated),
                        ) => {
                            self.note(Unsupported::MalformedInlineImage {
                                detail: error.to_string(),
                            });
                            self.image_left_out(state);
                        }
                        Err(error) => self.image_refused("<inline>", &error, state),
                    }
                }
            }
            // Table 90's other two are read by `BI`'s arm, as the inline image's own syntax;
            // met here, outside one, they are a fault of the stream's syntax §8.9.7 names, and
            // the report says so rather than calling a defined operator unknown (ADR 2759).
            Operator::ImageData | Operator::EndImage if *compatibility == 0 => {
                self.note(Unsupported::Operator {
                    operator: format!(
                        "{}{}",
                        String::from_utf8_lossy(operator.name()),
                        crate::content::report::OUTSIDE_AN_INLINE_IMAGE
                    ),
                });
            }
            // Only this family's operators are sent here, by `run_operator`.
            _ => {}
        }
    }
}

/// The first of an inline image's two required extents its pairs did not state, by Table 91's
/// abbreviation.
pub(super) fn missing_extent(dict: &Dictionary) -> Option<&'static str> {
    [("Width", "W"), ("Height", "H")]
        .into_iter()
        .find(|(full, _)| dict.get(full).is_none())
        .map(|(_, abbreviated)| abbreviated)
}
