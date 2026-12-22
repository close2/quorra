# 9734 — A span of time a document states is held to what a span counts

Session 3221. Status: **accepted**, built in `crates/viewer-host/src/video/timeline.rs`. Context: review 3208's B17; ADR 3593;
ISO 32000-2 §13.2.5, §13.2.6.3.

A simple timespan's `/V` is any number that is not negative, and nothing bounds it. The clip's timeline already read one past
what a `Duration` holds as `Duration::MAX`, and then took a pass's share of it with `Duration::mul_f64`, which panics where the
product is past the range. As an `f64` that length rounds up to 2⁶⁴ seconds, so even a whole pass was past it, and the release
profile ends the process on a panic.

A whole pass is now its length unmultiplied, which is also exact where the product rounded; a share is taken with
`Duration::try_from_secs_f64` and held to `Duration::MAX`. The clip plays, and its last picture is held up until it is stopped,
which is what the document asks for.

Refusing such a duration in `pdf_model::media` was the other choice. It would make a rendition the standard calls valid not
viable, and would leave the length the media worker answers, which reaches the same multiplication, unchecked.
