//! What a JPEG 2000 picture costs to decode, whole and one resolution level coarser: the
//! measurement behind `pdf-model`'s judgement of a slow one (ADR 10664).
//!
//! ```sh
//! cargo build --profile gates -p pdf-sandbox --example jpx_level_cost
//! perf stat -e instructions:u target/gates/examples/jpx_level_cost <file.jp2> whole
//! perf stat -e instructions:u target/gates/examples/jpx_level_cost <file.jp2> coarser
//! ```
#![allow(clippy::expect_used, clippy::print_stdout, missing_docs)]

use pdf_sandbox::{Decoded, Request, decode_here};

fn main() {
    let mut arguments = std::env::args().skip(1);
    let file = arguments.next().expect("a JP2 file or codestream");
    let coarser = arguments.next().is_some_and(|level| level == "coarser");
    let data = std::fs::read(&file).expect("readable");
    let request = if coarser {
        Request::JpxCoarser { data: &data }
    } else {
        Request::Jpx {
            data: &data,
            indices: false,
        }
    };
    match decode_here(&request) {
        Ok(Decoded::Raster(raster)) => println!(
            "{}x{}x{} of {}x{}, {} bytes",
            raster.width,
            raster.height,
            raster.components,
            raster.stated_width,
            raster.stated_height,
            data.len()
        ),
        Ok(_) => println!("not a raster"),
        Err(error) => println!("{error}"),
    }
}
