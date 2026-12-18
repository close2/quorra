# 8421 — `DeviceCMYK` with no intent is drawn by the ICC route, and the assumed press says why part 2 takes it

Session 3027. Status: **accepted, built**. Answers `doc/todo/72` section 3's two Pol.pdf items,
written beside ADR 1942. Context: ADRs 1942, 2518, 2700, 2747, 4065, 5974.
Clauses: ISO 32000-2 §8.6.5.6, §9.10.2, §10.3.2, §10.4.2.1, §10.4.2.5, Annex D; ISO 19005-2
sections 6.2.4.3 and 6.2.11.7.2.

## The question

ADR 1942 recorded that Pol.pdf's `DeviceCMYK` text moved by up to 34 of 255 when converted to 2b,
because the converter wrote §10.4.2.5's `DeviceN` default and said this renderer already drew those
colours that way. It does not draw them that way. One of two things had to change: what the renderer
draws for `DeviceCMYK` when there is no output intent, or what the converter says.

## The decision

1. **The renderer's route stays.** §10.3.2 says a processor "should establish CIE-based colour
   specifications for device colour spaces", and its NOTE lists assumptions the processor makes as
   one way to do it. §10.4.2.1 says an ICC enabled processor "should always follow" §10.3. It
   allows the formulas from §10.4.2.2 onward only to "a less-capable PDF processor", and calls them
   "crude approximations". Drawing through the assumed inks is the §10.3 route, so no pixel and no
   raster_golden band moves.
2. **The converter half was fixed by ADR 4065, not here.** Part 2 now takes the inks' `ICCBased`
   default. The loss `cmyk-by-formula` names the `DeviceN` default wherever that default is still
   written.
3. **One sentence was still false.** The loss `press-assumed` gave part 4's reason, that a device
   independent default is the only licence. That loss is also taken at part 2, where section 6.2.4.3
   admits a `DeviceN` default too. The sentence now gives part 2's reason as well: that default would
   be `cmyk-by-formula`. Test: `press_assumed.rs`
   `at_part_two_the_assumed_press_says_why_part_two_takes_it`, which failed on the old sentence.
4. **Pol.pdf at 2u keeps its refusal** (ADR 5974). Annex D gives the digit glyphs the names `zero` to
   `seven`. `/0` to `/7` are names the producer gave its glyph procedures, so §9.10.2 derives no
   character from them. Test: `archive.rs`
   `a_type_three_fonts_digit_names_state_no_character_and_the_row_is_refused_by_name`, with 2b
   converting as the control.

## Consequences

Pol.pdf itself is no longer on this machine, so both tests are built in its shape. Converting it
moves nothing new. At part 4, a mixed RGB and CMYK page takes ADR 2747's default.
