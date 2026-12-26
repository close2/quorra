//! The open document's memo of rasters and profiles: what one page decodes and parses, the next
//! page of the same document is answered with, and nothing else changes (review 2327 G1, ADR 3999).
//!
//! The property the device relies on is the first test's: `render_raster` keys an uploaded image
//! by the address of its samples, so a page turn uploads again unless the page turned to draws the
//! *same allocation* the page before drew. Every expected value below follows from that, from
//! `FontCache`'s rule that a cache changes what an interpretation costs and never what it computes,
//! and from §14.11.5's output intent, which every page of a document shares.

#![expect(
    clippy::expect_used,
    reason = "test code: an explanatory panic is the intended failure"
)]

use std::fmt::Write as _;
use std::sync::Arc;

use pdf_model::content::{FontCache, interpret_with_fonts};
use pdf_model::view::ViewState;
use pdf_render::{Command, DisplayList, ImageSource};
use pdf_syntax::Document;

/// `data` as §7.4.2's `ASCIIHexDecode` writes it, so a fixture's binary samples stay text.
fn hex(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().saturating_mul(2).saturating_add(1));
    for byte in data {
        let _ = write!(out, "{byte:02x}");
    }
    out.push('>');
    out
}

/// A stream object of `entries` holding `data` under `ASCIIHexDecode`.
fn stream(entries: &str, data: &[u8]) -> String {
    let body = hex(data);
    format!(
        "<< {entries} /Filter /ASCIIHexDecode /Length {} >>\nstream\n{body}\nendstream",
        body.len()
    )
}

/// A document of `objects`, numbered from 1, the first the catalog.
fn assembled(objects: &[String]) -> Document {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    Document::open(out.into_bytes()).expect("the fixture opens")
}

/// The committed sRGB profile, `data/icc/PROVENANCE.md`'s.
fn screen_profile() -> Vec<u8> {
    std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/icc/sRGB2014.icc"
    ))
    .expect("the committed sRGB profile")
}

/// Two pages drawing one shared resource dictionary: an image under an `/SMask` in an
/// `ICCBased` space, a fill in that space, under a catalogue-level output intent. `shade` is the
/// image's one sample value, so two documents can differ in their image alone.
fn shared(shade: u8) -> Document {
    let profile = screen_profile();
    let side: usize = 16;
    let image: Vec<u8> = (0..side.saturating_mul(side).saturating_mul(3))
        .map(|at| shade.wrapping_add(u8::try_from(at % 7).expect("under seven")))
        .collect();
    let mask: Vec<u8> = (0..side.saturating_mul(side))
        .map(|at| u8::try_from(at % 256).expect("a byte"))
        .collect();
    let content = "q 100 0 0 100 50 50 cm /Im Do Q /Cs cs 0.2 0.4 0.6 sc 10 10 20 20 re f";
    assembled(&[
        "<< /Type /Catalog /Pages 2 0 R /OutputIntents [<< /Type /OutputIntent /S /GTS_PDFA1 \
         /OutputConditionIdentifier (sRGB) /DestOutputProfile 6 0 R >>] >>"
            .to_owned(),
        "<< /Type /Pages /Kids [8 0 R 9 0 R] /Count 2 >>".to_owned(),
        "<< /XObject << /Im 4 0 R >> /ColorSpace << /Cs 7 0 R >> >>".to_owned(),
        stream(
            &format!(
                "/Type /XObject /Subtype /Image /Width {side} /Height {side} \
                 /BitsPerComponent 8 /ColorSpace 7 0 R /SMask 5 0 R"
            ),
            &image,
        ),
        stream(
            &format!(
                "/Type /XObject /Subtype /Image /Width {side} /Height {side} \
                 /BitsPerComponent 8 /ColorSpace /DeviceGray"
            ),
            &mask,
        ),
        stream("/N 3", &profile),
        "[/ICCBased 6 0 R]".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources 3 0 R /Contents 10 0 R >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources 3 0 R /Contents 10 0 R >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
    ])
}

/// Page `index` of `document` interpreted against `fonts`.
fn page(document: &Document, index: usize, fonts: &FontCache) -> DisplayList {
    let state = ViewState::of(document);
    let pages = pdf_model::Pages::new(document);
    let page = pages.get(index).expect("the page exists");
    interpret_with_fonts(document, &page, &state, fonts).display_list
}

/// The samples of the list's one decoded image.
fn samples(list: &DisplayList) -> Arc<Vec<u8>> {
    list.commands()
        .iter()
        .find_map(|command| match command {
            Command::Image {
                image: ImageSource::Decoded(image),
                ..
            } => Some(Arc::clone(&image.data)),
            _ => None,
        })
        .expect("the page draws its image")
}

/// The page turned to draws the allocation the page before decoded, which is what lets the
/// device's address-keyed cache find its upload; and a page interpreted without the memo decodes
/// its own, so the test sees the memo and not an accident of the allocator.
#[test]
fn the_page_turned_to_draws_the_raster_the_page_before_decoded() {
    let document = shared(40);
    let fonts = FontCache::new();
    let first = samples(&page(&document, 0, &fonts));
    let second = samples(&page(&document, 1, &fonts));
    assert!(
        Arc::ptr_eq(&first, &second),
        "the second page decoded the image again"
    );
    let alone = samples(&page(&document, 1, &FontCache::new()));
    assert!(!Arc::ptr_eq(&first, &alone));
    assert_eq!(*first, *alone, "the memo answered with other samples");
}

/// The memo is asked for the first time by the first image, space or intent an interpretation
/// meets, and not before: a cache no page has used has no memo, and a page of one path fill in
/// a device space makes none.
#[test]
fn the_memo_is_made_on_first_use() {
    let fonts = FontCache::new();
    assert_eq!(fonts.memo_report(), None);
    let content = "0 0 1 rg 10 10 20 20 re f";
    let plain = assembled(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
    ]);
    drop(page(&plain, 0, &fonts));
    assert_eq!(
        fonts.memo_report(),
        None,
        "a page of a device fill made a memo"
    );
    drop(page(&shared(40), 0, &fonts));
    assert!(fonts.memo_report().is_some());
}

/// Each profile is parsed once a document: the second page answers both its `ICCBased` space and
/// its output intent from the memo, and the image too.
#[test]
fn a_profile_is_kept_across_the_pages_that_share_it() {
    let document = shared(40);
    let fonts = FontCache::new();
    drop(page(&document, 0, &fonts));
    let after_one = fonts.memo_report().expect("the first page made the memo");
    assert_eq!(after_one.rasters, 1);
    assert_eq!(after_one.profiles, 2, "the space and the intent");
    drop(page(&document, 1, &fonts));
    let after_two = fonts.memo_report().expect("still there");
    assert_eq!(after_two.rasters, 1);
    assert_eq!(after_two.profiles, 2);
    assert!(
        after_two.hits >= after_one.hits.saturating_add(3),
        "the second page asked for the intent, the space and the image and was answered: {after_one:?} then {after_two:?}"
    );
    assert!(after_two.bytes <= after_two.budget);
}

/// The memo changes what a page costs and never what it draws: the second page's list is the one
/// it draws with nothing kept.
#[test]
fn a_page_answered_from_the_memo_draws_what_it_draws_alone() {
    let document = shared(40);
    let fonts = FontCache::new();
    drop(page(&document, 0, &fonts));
    let shared_list = page(&document, 1, &fonts);
    let alone = page(&document, 1, &FontCache::new());
    assert_eq!(format!("{shared_list:?}"), format!("{alone:?}"));
}

/// A memo bound to one document answers nothing of another, though its objects carry the same
/// numbers: the binding is the document's bytes.
#[test]
fn another_document_is_not_answered_from_the_memo() {
    let fonts = FontCache::new();
    let first = samples(&page(&shared(40), 0, &fonts));
    let other = samples(&page(&shared(90), 0, &fonts));
    assert_ne!(
        *first, *other,
        "the second document was drawn with the first one's image"
    );
}

/// The budget is a host's setting whose default is `MEMO_BUDGET` (`doc/questions/A1283`): a cache
/// nobody set holds its memo under the 64 MiB the memo was argued at, and setting it makes no
/// memo, so a host that states its setting before page one costs page one nothing.
#[test]
fn the_memo_budget_is_sixty_four_mib_until_a_host_sets_another() {
    let fonts = FontCache::new();
    assert_eq!(fonts.memo_budget(), pdf_model::content::MEMO_BUDGET);
    assert_eq!(pdf_model::content::MEMO_BUDGET, 64 << 20);
    drop(page(&shared(40), 0, &fonts));
    let report = fonts.memo_report().expect("the first page made the memo");
    assert_eq!(report.budget, pdf_model::content::MEMO_BUDGET);
    assert_eq!(report.evicted, 0);

    let set = FontCache::new();
    set.set_memo_budget(1 << 20);
    assert_eq!(set.memo_report(), None, "setting the budget made a memo");
    assert_eq!(set.memo_budget(), 1 << 20);
}

/// A lowered budget evicts sooner: what the default holds whole does not fit a budget a byte
/// short of it, so the memo gives up its least recently used entries and stays inside the bound
/// — whether the budget was set before the pages or lowered after them.
#[test]
fn a_lowered_memo_budget_evicts_sooner() {
    let document = shared(40);
    let whole = FontCache::new();
    drop(page(&document, 0, &whole));
    drop(page(&document, 1, &whole));
    let held = whole.memo_report().expect("made");
    assert_eq!(held.evicted, 0, "the default held both pages' entries");

    let lowered = FontCache::new();
    lowered.set_memo_budget(held.bytes.saturating_sub(1));
    drop(page(&document, 0, &lowered));
    drop(page(&document, 1, &lowered));
    let under = lowered.memo_report().expect("made");
    assert!(under.evicted > 0, "nothing was evicted: {under:?}");
    assert!(
        under.bytes < held.bytes && under.bytes <= under.budget,
        "{under:?}"
    );

    whole.set_memo_budget(held.bytes / 2);
    let after = whole.memo_report().expect("still made");
    assert!(
        after.evicted > 0,
        "lowering the budget evicted nothing: {after:?}"
    );
    assert!(after.bytes <= held.bytes / 2, "{after:?}");
}

/// A budget of zero holds nothing: the page turned to decodes its own image, the memo keeps no
/// entry of any kind, and what the page draws is what it draws with the memo on. Set on a memo
/// already holding entries, it empties it.
#[test]
fn a_memo_budget_of_zero_holds_nothing() {
    let document = shared(40);
    let off = FontCache::new();
    off.set_memo_budget(0);
    let first = samples(&page(&document, 0, &off));
    let second_list = page(&document, 1, &off);
    let report = off.memo_report().expect("asked for, and made");
    assert_eq!(
        (report.rasters, report.profiles, report.bytes, report.hits),
        (0, 0, 0, 0),
        "{report:?}"
    );
    assert!(!Arc::ptr_eq(&first, &samples(&second_list)));
    let on = FontCache::new();
    drop(page(&document, 0, &on));
    assert_eq!(
        format!("{second_list:?}"),
        format!("{:?}", page(&document, 1, &on))
    );

    on.set_memo_budget(0);
    let emptied = on.memo_report().expect("made");
    assert_eq!(
        (emptied.rasters, emptied.profiles, emptied.bytes),
        (0, 0, 0)
    );
    assert!(emptied.evicted > 0);
}

/// A page of `count` distinct 1×1 `DeviceGray` images, each its own object.
fn distinct_images(count: usize) -> Document {
    let mut names = String::from("<< /XObject <<");
    let mut content = String::new();
    for at in 0..count {
        let _ = write!(names, " /I{at} {} 0 R", at.saturating_add(6));
        let _ = writeln!(content, "q 1 0 0 1 {} 0 cm /I{at} Do Q", at % 200);
    }
    names.push_str(" >> >>");
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources 4 0 R /Contents 5 0 R >>"
            .to_owned(),
        names,
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
    ];
    for at in 0..count {
        objects.push(stream(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
             /ColorSpace /DeviceGray",
            &[u8::try_from(at % 256).expect("a byte")],
        ));
    }
    assembled(&objects)
}

/// The memo files its entries by stream (review 2388's Y08, ADR 9403): every one of a page's
/// distinct images is found again on the turn back, each by its raster and by its reports, and
/// a lowered budget still evicts down to its bound.
#[test]
fn every_distinct_image_is_found_again_and_a_lowered_budget_still_holds() {
    let count = 300;
    let document = distinct_images(count);
    let fonts = FontCache::new();
    drop(page(&document, 0, &fonts));
    let first = fonts.memo_report().expect("made");
    assert_eq!(first.rasters, count, "{first:?}");
    drop(page(&document, 0, &fonts));
    let again = fonts.memo_report().expect("made");
    assert_eq!(
        again.hits.saturating_sub(first.hits),
        u64::try_from(count.saturating_mul(2)).expect("small"),
        "each image's raster and its reports: {again:?}"
    );
    fonts.set_memo_budget(again.bytes / 3);
    let lowered = fonts.memo_report().expect("made");
    assert!(lowered.bytes <= again.bytes / 3, "{lowered:?}");
    assert!(
        lowered.evicted > 0 && lowered.rasters < count,
        "{lowered:?}"
    );
}

/// A document of one page drawing `count` pictures of 1 024 × 1 024 grey samples, 1 MiB each.
fn photographs(count: usize) -> Document {
    let mut names = String::from("<< /XObject <<");
    let mut content = String::new();
    for at in 0..count {
        let _ = write!(names, " /I{at} {} 0 R", at.saturating_add(6));
        let _ = writeln!(
            content,
            "q 40 0 0 40 {} 0 cm /I{at} Do Q",
            at.saturating_mul(40)
        );
    }
    names.push_str(" >> >>");
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources 4 0 R /Contents 5 0 R >>"
            .to_owned(),
        names,
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
    ];
    for at in 0..count {
        objects.push(stream(
            "/Type /XObject /Subtype /Image /Width 1024 /Height 1024 /BitsPerComponent 8 \
             /ColorSpace /DeviceGray",
            &vec![u8::try_from(at % 256).expect("a byte"); 1 << 20],
        ));
    }
    assembled(&objects)
}

/// Every decoded image's samples, in the order the list draws them.
fn all_samples(list: &DisplayList) -> Vec<Arc<Vec<u8>>> {
    list.commands()
        .iter()
        .filter_map(|command| match command {
            Command::Image {
                image: ImageSource::Decoded(image),
                ..
            } => Some(Arc::clone(&image.data)),
            _ => None,
        })
        .collect()
}

/// How many of `again`'s images are the very allocations `first` draws.
fn shared_with(first: &DisplayList, again: &DisplayList) -> usize {
    all_samples(first)
        .iter()
        .zip(all_samples(again))
        .filter(|(before, now)| Arc::ptr_eq(before, now))
        .count()
}

/// A raster past the whole budget is not kept, and a second reading made while the first list
/// draws it decodes nothing; once no list does, its samples are gone and the page decodes it again
/// (review 3303's P18, ADR 10294).
#[test]
fn a_raster_past_the_budget_is_answered_while_a_list_draws_it() {
    let document = photographs(1);
    let fonts = FontCache::new();
    fonts.set_memo_budget(1 << 19);
    let first = page(&document, 0, &fonts);
    let again = page(&document, 0, &fonts);
    assert_eq!(
        shared_with(&first, &again),
        1,
        "the image was decoded again"
    );
    let report = fonts.memo_report().expect("made");
    assert_eq!(report.rasters, 0, "the budget kept it: {report:?}");
    assert!(report.bytes < 1 << 19, "{report:?}");

    let samples = Arc::downgrade(&all_samples(&first)[0]);
    drop((first, again));
    assert_eq!(samples.strong_count(), 0, "the memo kept the samples alive");
    let hits = fonts.memo_report().expect("made").hits;
    drop(page(&document, 0, &fonts));
    let after = fonts.memo_report().expect("made").hits;
    assert_eq!(after - hits, 1, "its reports alone are answered");
}

/// A page whose images together pass the budget evicts each before the next reading asks for it,
/// and the reading is answered all the same while the list draws them.
#[test]
fn images_that_evict_each_other_are_answered_while_a_list_draws_them() {
    let document = photographs(4);
    let fonts = FontCache::new();
    fonts.set_memo_budget(5 << 19);
    let first = page(&document, 0, &fonts);
    let again = page(&document, 0, &fonts);
    assert_eq!(shared_with(&first, &again), 4, "an image was decoded again");
    let report = fonts.memo_report().expect("made");
    assert!(report.evicted > 0, "nothing was evicted: {report:?}");
    assert!(report.bytes <= 5 << 19, "{report:?}");
}

/// A memo turned off answers nothing, a raster a list still draws included.
#[test]
fn a_memo_turned_off_knows_no_raster_a_list_draws() {
    let document = photographs(1);
    let fonts = FontCache::new();
    fonts.set_memo_budget(0);
    let first = page(&document, 0, &fonts);
    let again = page(&document, 0, &fonts);
    assert_eq!(shared_with(&first, &again), 0);
}
