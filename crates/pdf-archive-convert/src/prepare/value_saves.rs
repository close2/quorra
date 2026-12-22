//! The saves and restores a field's old value held, kept where its new one is laid out.
//!
//! ISO 32000-2 §12.7.4.3 has a processor replace what stands from `/Tx BMC` to the matching `EMC`,
//! and §8.4.2 wants every `Q` to have its `q`. Nothing makes the two nest: a producer that writes
//! `/Tx BMC q … EMC Q` keeps the save inside the region and its restore outside it, so replacing
//! the region alone leaves a `Q` that restores nothing, which a reader has to repair and
//! ISO 19005's section 5.1 does not admit (`doc/adr/9773`).

use std::sync::Arc;

use pdf_model::inline_image;
use pdf_syntax::object::{Dictionary, Name, Object, Stream};
use pdf_syntax::{Document, Lexer, Token};

/// `laid`, the appearance `stored` with its value region replaced, with the operators the region
/// took with it put back: a `q` first in the region for each `Q` that has lost its own, and a `Q`
/// last in it for each `q` that has.
pub(super) fn kept(document: &Document, stored: &Object, laid: Object) -> Object {
    let Some((before, after)) = stored.as_stream().zip(laid.as_stream()) else {
        return laid;
    };
    let (Some(old), Some(new)) = (
        document.decoded_stream_data(before),
        document.decoded_stream_data(after),
    ) else {
        return laid;
    };
    let was = Unpaired::of(document, &old, &before.dict);
    let is = Unpaired::of(document, &new, &after.dict);
    let saves = is.restores.saturating_sub(was.restores);
    let restores = is.saves.saturating_sub(was.saves);
    let Some((start, end)) = is.value.filter(|_| saves > 0 || restores > 0) else {
        return laid;
    };
    let (Some(ahead), Some(region), Some(behind)) =
        (new.get(..start), new.get(start..end), new.get(end..))
    else {
        return laid;
    };
    let mut data = ahead.to_vec();
    data.extend(b"\nq".repeat(saves));
    data.extend_from_slice(region);
    data.extend(b"\nQ".repeat(restores));
    data.extend_from_slice(behind);
    let mut dict = after.dict.clone();
    for encoding in ["Filter", "DecodeParms"] {
        dict.remove(encoding);
    }
    dict.insert(
        Name::new(&b"Length"[..]),
        // not a repair: a stream held in memory is far shorter than the integer's range.
        Object::Integer(i64::try_from(data.len()).unwrap_or(i64::MAX)),
    );
    Object::Stream(Arc::new(Stream {
        dict,
        data: data.into(),
        decryption_failed: false,
    }))
}

/// What one content stream's `q` and `Q` leave without a partner, and where its value stands.
#[derive(Debug, Default)]
struct Unpaired {
    /// The `Q`s with nothing saved.
    restores: usize,
    /// The `q`s nothing restores.
    saves: usize,
    /// The bytes between the first `/Tx BMC` and its matching `EMC`.
    value: Option<(usize, usize)>,
}

impl Unpaired {
    /// Reads `content`, whose resources are in its stream dictionary `form`.
    fn of(document: &Document, content: &[u8], form: &Dictionary) -> Self {
        let resources = document.get_key(form, "Resources");
        let resources = resources.as_dict().cloned().unwrap_or_default();
        let mut out = Self::default();
        let mut lexer = Lexer::new(content);
        let mut tagged = false;
        // The region being read: where it starts, and how many marked contents are open in it.
        let mut open: Option<(usize, usize)> = None;
        loop {
            let at = lexer.position();
            let Some(token) = lexer.next_token() else {
                return out;
            };
            let value = matches!(&token, Token::Name(name) if *name == b"Tx");
            match token {
                Token::Keyword(b"q") => out.saves = out.saves.saturating_add(1),
                Token::Keyword(b"Q") if out.saves == 0 => {
                    out.restores = out.restores.saturating_add(1);
                }
                Token::Keyword(b"Q") => out.saves = out.saves.saturating_sub(1),
                Token::Keyword(b"BI") => {
                    let scan =
                        inline_image::scan(document, content, lexer.position(), &resources, true);
                    lexer.seek(scan.resume);
                }
                Token::Keyword(b"BMC" | b"BDC") => match &mut open {
                    Some((_, depth)) => *depth = depth.saturating_add(1),
                    None if tagged && out.value.is_none() => open = Some((lexer.position(), 1)),
                    None => {}
                },
                Token::Keyword(b"EMC") => {
                    if let Some((start, depth)) = &mut open {
                        *depth = depth.saturating_sub(1);
                        if *depth == 0 {
                            out.value = Some((*start, at));
                            open = None;
                        }
                    }
                }
                _ => {}
            }
            tagged = value;
        }
    }
}
