//! A sequence of page turns on one device, each frame's wall time beside the pipeline compile it
//! paid and how long after the first frame it began: the instrument ADR 7463 describes and ADRs
//! 7493 and 7494 measured with.
//!
//! `examples/frame_budget` warms its device with a page that draws a line before it times
//! anything, so a kind that compiles on first use never shows in it. This example starts from a
//! device that has drawn nothing: its first argument is page one, and every later argument is a
//! turn. A turn that needs a kind nobody has compiled names the compile in
//! `QuorraRasterizer::last_phases` as `pipeline compile (first use)`, and so does a turn that
//! waited for the warm-up thread's compile of it (ADR 7493).
//!
//! ```sh
//! cargo run --release -p render-raster --example turn_sequence -- a.pdf:1 a.pdf:2 a.pdf:9
//! PROBE_WINDOW=1 PROBE_GAP_MS=1500 cargo run --release -p render-raster --example turn_sequence -- …
//! ```
//!
//! `PROBE_WINDOW` builds the device with `render_raster::window_options()`, which compiles the page
//! lane's lazy kinds after the first frame; without it the device is `render_raster::options()`'s,
//! which leaves them to the turn that needs them. `PROBE_GAP_MS` waits that long before every turn,
//! a reader looking at the page. The lane is the page turn's (`Coverage::Cpu`), the target the
//! 1600 x 900 window `frame_cost` uses, and each page is read with a fresh font cache. The last
//! line is how long dropping the device took, which is the join of a warm-up still compiling.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_precision_loss,
    missing_docs
)]

#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;

use std::sync::Arc;
use std::time::{Duration, Instant};

use pdf_render::{DisplayList, TargetSpec, Transform};
use pdf_syntax::Document;
use render_raster::{PresentFrame, QuorraRasterizer};

const WINDOW: (u32, u32) = (1600, 900);

fn placed(list: &DisplayList) -> TargetSpec {
    let page = TargetSpec::for_page(list, 1.0, 1 << 30).expect("a target");
    let size = list.page_size;
    let centre = Transform::translate(
        (WINDOW.0 as f32).mul_add(0.5, -(size.width * 0.5)),
        (WINDOW.1 as f32).mul_add(0.5, -(size.height * 0.5)),
    );
    TargetSpec {
        width: WINDOW.0,
        height: WINDOW.1,
        transform: page.transform.then(centre),
    }
}

fn read(path: &str, index: usize) -> Arc<DisplayList> {
    let document = Document::open(std::fs::read(path).unwrap()).expect("it opens");
    let pages = pdf_model::Pages::new(&document);
    let state = pdf_model::view::ViewState::of(&document);
    let fonts = pdf_model::content::FontCache::new();
    let page = index
        .checked_sub(1)
        .and_then(|at| pages.get(at))
        .unwrap_or_else(|| panic!("{path} has page {index}"));
    Arc::new(
        pdf_model::content::interpret_with_fonts(&document, &page, &state, &fonts).display_list,
    )
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn main() {
    gpu_lock_hook::install();
    let window = std::env::var_os("PROBE_WINDOW").is_some();
    let gap = Duration::from_millis(
        std::env::var("PROBE_GAP_MS")
            .ok()
            .and_then(|g| g.parse().ok())
            .unwrap_or(0),
    );
    let items: Vec<(String, usize)> = std::env::args()
        .skip(1)
        .map(|a| {
            let (p, n) = a.rsplit_once(':').expect("path:page");
            (p.to_owned(), n.parse().unwrap())
        })
        .collect();
    let lists: Vec<Arc<DisplayList>> = items.iter().map(|(p, n)| read(p, *n)).collect();
    let options = if window {
        render_raster::window_options()
    } else {
        render_raster::options()
    };
    let t0 = Instant::now();
    let mut backend = QuorraRasterizer::with_options(&options).expect("an adapter");
    backend.set_coverage(raster_gpu::Coverage::Cpu);
    println!(
        "adapter {} ; device up in {:.1} ms; window_options {window}; gap {} ms",
        backend.adapter_description(),
        ms(t0.elapsed()),
        gap.as_millis()
    );
    let mut first_end: Option<Instant> = None;
    for (i, ((path, index), list)) in items.iter().zip(&lists).enumerate() {
        if i > 0 {
            std::thread::sleep(gap);
        }
        let target = placed(list);
        let frame = PresentFrame {
            width: target.width,
            height: target.height,
            pages: &[(list, target)],
            raster: None,
            overlays: &[],
        };
        let began = Instant::now();
        backend
            .rasterize_frame(&frame)
            .unwrap_or_else(|e| panic!("refused: {e}"));
        let ended = Instant::now();
        let since = first_end.map_or(0.0, |f| ms(began.saturating_duration_since(f)));
        if first_end.is_none() {
            first_end = Some(ended);
        }
        let compile: f64 = backend
            .last_phases()
            .iter()
            .filter(|(n, _)| n.starts_with("pipeline compile"))
            .map(|(_, d)| ms(*d))
            .sum();
        println!(
            "#{i} {}:{} began +{since:.0} ms | wall {:.1} | compile {compile:.1}",
            std::path::Path::new(path)
                .file_name()
                .unwrap()
                .to_string_lossy(),
            index,
            ms(ended.saturating_duration_since(began))
        );
    }
    let dropped = Instant::now();
    drop(backend);
    println!("drop {:.1} ms", ms(dropped.elapsed()));
}
