//! What a page of a file looks like in this reader, for the tests that hold an archive to its source.

use super::*;

/// A page, counted from zero, as this reader draws it, in the eight bits of a channel a window shows. The
/// output states an intent the source did not, and a colour through it may end a rounding apart.
pub(crate) fn shown_page(bytes: &[u8], index: usize) -> Vec<u8> {
    drawn_page(bytes, index).data
}

/// The colour the first page shows at (`x`, `y`) of its own units, its page box starting at the origin.
pub(crate) fn shown_at(bytes: &[u8], x: usize, y: usize) -> Vec<u8> {
    let raster = drawn_page(bytes, 0);
    let row = usize::try_from(raster.width)
        .expect("a small page")
        .saturating_mul(4);
    let line = raster
        .data
        .chunks_exact(row)
        .rev()
        .nth(y)
        .expect("on the page");
    line.as_chunks::<4>().0[x][..3].to_vec()
}

/// A page, counted from zero, as this reader draws it.
fn drawn_page(bytes: &[u8], index: usize) -> pdf_render::Raster {
    use pdf_render::Rasterizer as _;
    let document = Document::open(bytes).expect("it opens");
    let page = pdf_model::Pages::new(&document)
        .get(index)
        .expect("the page exists");
    let list = pdf_model::interpret(&document, &page).display_list;
    let target = pdf_render::TargetSpec::for_page(&list, 1.0, 16 << 20).expect("a target");
    render_cpu::CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("a raster")
}

/// [`shown_page`] for the first page.
pub(crate) fn shown(bytes: &[u8]) -> Vec<u8> {
    shown_page(bytes, 0)
}

/// The subtype of each annotation of the first page, in order.
pub(crate) fn annotation_subtypes(bytes: &[u8]) -> Vec<String> {
    let document = Document::open(bytes).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("a page");
    let listed = pdf_model::page_annots(&document, &page.dict);
    let listed = listed.as_array().map_or_default(<[_]>::to_vec);
    listed
        .iter()
        .filter_map(|annotation| {
            let annotation = document.resolve(annotation);
            let subtype = document.get_key(annotation.as_dict()?, "Subtype");
            Some(subtype.as_name()?.as_str()?.to_owned())
        })
        .collect()
}
