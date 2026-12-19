//! Fuzzes the TIFF decoder an XFA `image` of type `image/tiff` reaches (`pdf_model::xfa::tiff`).
//!
//! The data is the document's, base64 inside its template or its data, and reaches the decoder
//! unchecked. **It never panics, never allocates past its bound, and an image it returns is four
//! bytes a pixel**: what the module's budget and its strip arithmetic claim.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_model::xfa::tiff;

/// A bound small enough that a directory claiming more is refused before any strip is read.
const MAX_PIXELS: u64 = 1 << 22;

fuzz_target!(|data: &[u8]| {
    if let Ok(image) = tiff::decode(data, MAX_PIXELS) {
        let pixels = u64::from(image.width) * u64::from(image.height);
        assert!(pixels <= MAX_PIXELS);
        assert_eq!(image.rgba.len() as u64, pixels * 4);
    }
});
