//! Fuzzes the general-purpose stream filters, ISO 32000-2 §7.4: `FlateDecode` (§7.4.4),
//! `LZWDecode` (§7.4.4.2), `ASCIIHexDecode` and `ASCII85Decode` (§7.4.2, §7.4.3),
//! `RunLengthDecode` (§7.4.5) and the predictors of §7.4.4.4.
//!
//! Every stream of every document runs through these, so they read the bytes a stranger wrote
//! and expand them; the budget that bounds the expansion is the property that matters most. The
//! first byte chooses the filter and `/EarlyChange`, the next four choose `/Predictor`,
//! `/Colors`, `/BitsPerComponent` and `/Columns`, and the rest is the encoded stream. Beyond
//! never panicking, four properties are under test:
//!
//! - **The budget holds**: no decode, whole or windowed, emits more than the bound it was given,
//!   and one that stopped at it says `TooLarge` rather than handing the prefix on as the stream.
//! - **The two routes read the same bytes**: the whole-buffer decode and the resumable pump are
//!   one decoder run two ways (`doc/todo/14`), so where both reach the filter's end they agree.
//! - **A predictor never grows data without bound**: a reversed predictor answers at most what
//!   the rows it was given can state, or declines.
//! - **It terminates**: libFuzzer's timeout finds a decoder that stops consuming input.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_syntax::filter::{apply_predictor, decode_reported, decode_with_parms_reported, stage};
use pdf_syntax::{Dictionary, Limits, Name, Object, Pump, Pumped, Pumping};

/// The bytes any decode may emit here, in place of the product's gibibyte: an input stays fast
/// and the bomb a few bytes encode reaches the bound at once, which is the property under test.
const BUDGET: usize = 1 << 20;

/// The window a pump is driven through, small enough that a stream takes several turns.
const WINDOW: usize = 4096;

/// The filters, in the order the first byte indexes them, each with the `/EarlyChange` it is
/// decoded under: Table 8's default of one, and zero for the second `LZWDecode` entry.
const FILTERS: [(&[u8], i64); 6] = [
    (b"FlateDecode", 1),
    (b"LZWDecode", 1),
    (b"LZWDecode", 0),
    (b"ASCIIHexDecode", 1),
    (b"ASCII85Decode", 1),
    (b"RunLengthDecode", 1),
];

/// A decode parameter dictionary stating one integer per key.
fn parameters(entries: &[(&str, i64)]) -> Dictionary {
    let mut parms = Dictionary::new();
    for (key, value) in entries {
        parms.insert(Name::new(key.as_bytes()), Object::Integer(*value));
    }
    parms
}

fuzz_target!(|data: &[u8]| {
    let Some((head, encoded)) = data.split_first_chunk::<5>() else {
        return;
    };
    let [choice, predictor, colors, bits, columns] = *head;
    let (filter, early_change) = FILTERS
        .get(usize::from(choice).rem_euclid(FILTERS.len()))
        .copied()
        .unwrap_or((b"FlateDecode", 1));
    let mut limits = Limits::DEFAULT;
    limits.max_stream_len = BUDGET;

    let parms = parameters(&[
        ("EarlyChange", early_change),
        ("Predictor", i64::from(predictor % 16)),
        ("Colors", i64::from(colors % 5)),
        ("BitsPerComponent", i64::from(bits % 17)),
        ("Columns", i64::from(columns)),
    ]);

    // The whole-buffer route, with and without the predictor the parameters state.
    let whole = decode_reported(filter, encoded, Some(&parms), limits);
    if let Ok(decoded) = &whole {
        assert!(decoded.data.len() <= BUDGET, "a decode past its budget");
    }
    let _ = decode_with_parms_reported(filter, encoded, Some(&parms), limits);
    if let Ok(decoded) = &whole {
        let unpredicted = apply_predictor(
            &decoded.data,
            i64::from(predictor % 16),
            usize::from(colors % 5),
            usize::from(bits % 17),
            usize::from(columns),
        );
        if let Some(rows) = unpredicted {
            // Rows are rebuilt from the bytes given; a predictor adds none of its own.
            assert!(
                rows.len() <= decoded.data.len(),
                "a predictor grew {} bytes into {}",
                decoded.data.len(),
                rows.len()
            );
        }
    }

    // The resumable route, over the same bytes and the same bound.
    let Some(stage) = stage(filter, Some(&parms)) else {
        return;
    };
    let mut pump = Pump::new(Pumping::single(stage), encoded.to_vec().into(), BUDGET);
    let mut windowed = Vec::new();
    let mut window = [0_u8; WINDOW];
    let ended = loop {
        match pump.pump(&mut window) {
            Pumped::Wrote(written) => {
                windowed.extend_from_slice(window.get(..written).unwrap_or_default());
            }
            Pumped::Ended(written) => {
                windowed.extend_from_slice(window.get(..written).unwrap_or_default());
                break true;
            }
            Pumped::Damaged(written, _) => {
                windowed.extend_from_slice(window.get(..written).unwrap_or_default());
                break false;
            }
            Pumped::TooLarge { limit } => {
                assert_eq!(limit, BUDGET, "the pump named a bound it was not given");
                break false;
            }
        }
        assert!(windowed.len() <= BUDGET, "a pump past its budget");
    };
    assert!(windowed.len() <= BUDGET, "a pump past its budget");
    if let (true, Ok(decoded)) = (ended, &whole)
        && decoded.damage.is_none()
    {
        assert_eq!(
            windowed.as_slice(),
            &*decoded.data,
            "the two routes read the same stream differently"
        );
    }
});
