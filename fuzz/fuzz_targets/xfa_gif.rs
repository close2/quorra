//! Fuzzes the GIF decoder an XFA `image` of type `image/gif` reaches (`pdf_model::xfa::gif`).
//!
//! The data is the document's, base64 inside its template or its data, and reaches the decoder
//! unchecked. **It never panics, never allocates past its bound, and a picture it returns is four
//! bytes a pixel of its logical screen**: what the module's budget, its LZW table and its
//! disposal arithmetic claim.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_model::xfa::gif;

/// A bound small enough that a screen or images claiming more are refused.
const MAX_PIXELS: u64 = 1 << 22;

fuzz_target!(|data: &[u8]| {
    if let Ok(picture) = gif::decode(data, MAX_PIXELS) {
        let pixels = u64::from(picture.width) * u64::from(picture.height);
        assert!(pixels <= MAX_PIXELS);
        assert_eq!(picture.rgba.len() as u64, pixels * 4);
        assert!(picture.images >= 1);
    }
});
