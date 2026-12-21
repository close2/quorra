//! A teaching example: renders one page at a chosen scale and writes a PNG.
//!
//! `doc/todo/00-ambiguous-bucket.md` step 6 measures ink at rising resolution to find the
//! geometry a page states. Doing that with *this* renderer as well as with a reference is what
//! separates "our scan conversion differs" from "we draw different shapes".
//!
//! `cargo run -p pdf-model --example render_at -- <file.pdf> <page> <scale> <out.png> [--delegate]`
//!
//! `--delegate` draws the page as a host that places its own form controls asks for it: §6.3.2.2's
//! "unless otherwise instructed", which takes §12.7's widget appearances off the page and leaves
//! everything else (`pdf_model::view::WidgetAppearances`, ADR 0245). It is here rather than in a
//! test because the two pages side by side are what a person reads.
//!
//! `--magnified` says that `scale` is the magnification the page is being drawn at, rather than
//! leaving it unstated. Two clauses read that: §12.5.3's `NoZoom` annotations and §8.7.3.1's
//! Table 74 lattice, whose constant-spacing codes need a device pixel grid before they can snap
//! to one (ADR 1080). It is the flag that draws what a *viewer* at this scale would show, and the
//! two pages side by side are again what a person reads.
//!
//! `--simulate` draws the page as a reader who asked for §10.8.3's simulation of the separation
//! process sees it — the press view, with overprint and spot colourants combined on their planes
//! (`pdf_model::view::ViewState::set_separation_simulation`, ADR 1228). The Ghent PDF Output
//! Suite is judged in both views (`doc/gwg-output-suite.md`, ADR 2728).

#![expect(
    clippy::print_stdout,
    clippy::expect_used,
    reason = "a diagnostic binary: its output is the point, and a bad argument or an \
              unopenable file should stop it loudly rather than be handled"
)]
fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("a pdf");
    let page: usize = args
        .next()
        .expect("a page number")
        .parse()
        .expect("a number");
    let scale: f32 = args.next().expect("a scale").parse().expect("a number");
    let out = args.next().expect("an output png");
    let flags: Vec<String> = args.collect();
    let delegate = flags.iter().any(|word| word == "--delegate");
    let magnified = flags.iter().any(|word| word == "--magnified");
    let simulate = flags.iter().any(|word| word == "--simulate");

    let document =
        pdf_syntax::Document::open(std::fs::read(&path).expect("readable")).expect("a PDF");
    let pages = pdf_model::Pages::new(&document);
    let page = pages.get(page.saturating_sub(1)).expect("that page");
    let mut view = pdf_model::view::ViewState::of(&document);
    if delegate {
        view.set_widget_appearances(pdf_model::view::WidgetAppearances::Delegated);
    }
    if magnified {
        view.set_magnification(Some(scale));
    }
    if simulate {
        view.set_separation_simulation(true);
    }
    let interpretation = pdf_model::content::interpret_with(&document, &page, &view);
    let list = interpretation.display_list;
    let target = pdf_render::TargetSpec::for_page(&list, scale, 1 << 34).expect("a target");
    let mut rasterizer = render_cpu::CpuRasterizer::new();
    let raster = <render_cpu::CpuRasterizer as pdf_render::Rasterizer>::rasterize(
        &mut rasterizer,
        &list,
        target,
    )
    .expect("drawn");
    println!("{}x{}", raster.width, raster.height);
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, raster.width, raster.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("header");
        writer.write_image_data(&raster.data).expect("data");
    }
    std::fs::write(out, png).expect("written");
}
