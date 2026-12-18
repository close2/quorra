//! Fuzzes the BMP decoder an XFA `image` of type `image/bmp` reaches (`pdf_model::xfa::bmp`).
//!
//! The data is the document's, base64 inside its template or its data, and reaches the decoder
//! unchecked. **It never panics, never allocates past its bound, and a bitmap it returns is four
//! bytes a pixel**: what the module's budget and its row arithmetic claim.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_model::xfa::bmp;

/// A bound small enough that a header claiming more is refused before any row is read.
const MAX_PIXELS: u64 = 1 << 22;

fuzz_target!(|data: &[u8]| {
    if let Ok(bitmap) = bmp::decode(data, MAX_PIXELS) {
        let pixels = u64::from(bitmap.width) * u64::from(bitmap.height);
        assert!(pixels <= MAX_PIXELS);
        assert_eq!(bitmap.rgba.len() as u64, pixels * 4);
    }
});
