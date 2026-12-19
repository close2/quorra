# 8717 — An H.264 sequence that would size the decoder past the worker's ceiling is refused before it is read

Session 3065. Status: **accepted**. Context: review 2484's P01, ADR 3528 (`Profile::Media`'s 256 MiB set
from a 1080-line clip's sixteen reference frames), ADR 3529 (`vui.rs` walks every sequence parameter set
before the decoder does), trap 5.

ITU-T H.264 (V16) 7.4.2.1.1: "The value of max_num_ref_frames shall be in the range of 0 to MaxDpbFrames
(as specified in clause A.3.1 or A.3.2), inclusive", and A.3.1 item h sets MaxDpbFrames to "Min(
MaxDpbMbs / ( PicWidthInMbs * FrameHeightInMbs ), 16 )". `rusty_h264-decoder` reads the field unbounded
and keeps that many frames (its sliding window, its MMCO cap, its frame-number gap fill), and the worker
checked a picture's size only after the decoder had allocated for the sequence's. So the ceiling's
premise — sixteen frames of at most 1920 by 1088 — was assumed of every stream, not held: a clip stating
1000 references grew the worker until an allocation aborted it, a death where a refusal was due.

`vui::sequence` now reads `max_num_ref_frames`, `pic_width_in_mbs_minus1`,
`pic_height_in_map_units_minus1` and `frame_mbs_only_flag` instead of passing them, and `vui::bounded`
refuses, by name and before `Decoder::decode` sees the set, more than `MAX_REFERENCE_FRAMES` (16) or a
frame (7-13, 7-18) past `MAX_PICTURE_PIXELS`. `Session::decode` calls `Parameters::observe` before the
decoder on every access unit and on the track's own parameter sets, so a set sent mid-stream is held to
the same bound.

**The stated level's `MaxDpbMbs` is not applied, as a choice.** Every picture the worker admits is at most
8 160 macroblocks; at the largest level (6.x, `MaxDpbMbs` 696 320) the quotient is past sixteen, so
sixteen is the bound at every level for those pictures, and it is what the memory budget needs. A stream
whose `level_idc` understates its pictures and references is outside its level but inside the budget;
refusing it would trade a clip that plays for no safety.

**The ceiling re-derived**: with both refused, a decoder holds at most sixteen reference frames of at
most 1920 by 1088 — exactly the 129.6 MiB peak ADR 3528 measured and doubled — so 256 MiB now rests on a
bound the worker enforces. `pdf_sandbox::lockdown`'s comment on the ceiling says so instead of naming a
death.

Tests: `pdf-media-worker` `vui::tests::more_reference_frames_than_any_level_allows_are_refused_by_name`,
`a_sequence_frame_past_the_worker_s_picture_is_refused_before_decoding`,
`sixteen_reference_frames_of_a_1080_line_frame_are_read`, and `tests/video.rs`
`a_sequence_past_the_worker_s_reference_frames_is_refused_by_name` (session, elementary stream and the
confined worker). The first three of those fail with the bound removed.
