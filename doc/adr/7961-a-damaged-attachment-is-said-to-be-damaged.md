# 7961 — A damaged attachment is said to be damaged when it is saved

Session 2969. Status: **accepted and built** (`hand_over` and `damaged_attachment` in
`crates/viewer-core/src/viewer/media.rs`; test
`a_damaged_attachment_is_said_to_be_damaged_when_it_is_saved` in
`crates/viewer-core/tests/attachment_offers.rs`). Answers
`doc/reviews/2378-attachments-and-collections-audit` A07.

§7.11.4's embedded file is its stream's decoded data. `hand_over` read it with
`decoded_stream_data`, which keeps `Decoded::data` and drops `Decoded::damage`, so a Flate stream
that ended early was saved under the file's name as if it were the file; only Table 45's optional
`/CheckSum` could have told.

`hand_over` now reads `decoded_stream_data_reported` and, where the decode has a damage, sends an
`Event::Reported` beside the bytes: for a damage that stops short, how many bytes came out and that
what is saved is the start of the file; for one reported over a whole decode (a check value, an
alphabet), that the bytes may not be what the producer embedded; for deflate data without its zlib
frame, that every byte is there. The bytes are still handed over, as `quorra-transform attachments`
hands them with its warning: the part before the damage is the producer's, and a person told so can
judge it, where a refusal would leave nothing to judge.
