//! What a number a script states may be, asked on both sides of the wire.
//!
//! The realm asks, so that a script is told what it may set; the reader of an outcome asks again
//! ([`crate::wire`]), because the realm runs in the confined worker and nothing it checked holds
//! once that process is not trusted. ISO 32000-2 §7.3.3 has no syntax for an infinity or a NaN, so
//! one stored on a field would make every later save of the document fail, the person's own edits
//! with it (ADR 9735).

/// `Field.lineWidth`: any width in points, 0 for none, widths past 5 distorting the field.
pub(crate) fn is_line_width(width: f64) -> bool {
    width.is_finite() && width >= 0.0
}

/// `Field.textSize`: 0 to 32767 inclusive, 0 the auto-size.
pub(crate) fn is_text_size(size: f64) -> bool {
    (0.0..=32767.0).contains(&size)
}

/// `Doc.zoom`: the reference's bounds, in per cent, "between 8.33% and 6400%".
pub(crate) fn is_zoom_percent(percent: f64) -> bool {
    (8.33..=6400.0).contains(&percent)
}
