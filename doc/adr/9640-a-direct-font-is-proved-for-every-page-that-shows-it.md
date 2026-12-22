# 9640 — A direct font is proved for every page that shows it

Status: accepted. Session 3193. Review 3167 finding F10. Clauses: ISO 32000-2 §7.7.3.4, §7.8.3. Builds on ADR
2162.

## Context

The survey keys a font that is an object by the object, and one written directly inside a resource dictionary by the
page and the name. The rewriter keys the second kind by value: one object is written for all equal dictionaries (ADR
2162). A `/Resources` inherited by ten pages is therefore one font to the output and ten entries to the survey, and the
passes proved the face, its widths and its subset over the first entry and skipped the rest. A code only a later page
shows was never asked about.

## Decision

The passes that write programs read the survey through one view, in which equal direct dictionaries are one entry
showing everything any of them shows. It stands where the first of them that renders text stood, so files with no such
font are read in the order they were. Where one of them was kept only in part, so is the entry, and the routes that
need every string refuse as they do for a font object.

**What this refuses that was written before.** A font with no descriptor is given a shipped face unmodified or not at
all, as `doc/questions/A550` leaves it. Where the width the face does not have stood on a later page only, the first
page's proof let the face in and a second pass then restated it, which that answer does not allow. It is refused now,
as it was where one page shows both codes. The finding expected this shape to convert; it does with a descriptor.

Tests: `direct_fonts_on_pages::a_program_the_file_embeds_is_restated_for_every_pages_codes_at_once`,
`a_code_only_a_later_page_shows_is_asked_of_the_face` and
`a_font_with_no_descriptor_is_refused_for_the_width_a_later_page_shows`.
