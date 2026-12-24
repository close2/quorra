# 10002 — Content a bound left unread leaves no font wholly known

Status: accepted, 2026-12-24; built in `crates/pdf-archive/src/survey.rs` (`content_unread`),
`survey/records.rs` (`leave_unread`), `survey/fonts.rs` (`settle_shown`) and
`crates/pdf-model/src/content/reader.rs` (`was_cut`).
Context: ADRs 5625, 9630, 9901; review 3277, findings C01 and C06.

## The question

A rewrite that drops, renumbers or restates part of a font must know every code the document shows in
it. The survey answered with two facts: `SelectedFont::shown_complete`, about the budget of kept
strings, and `Survey::stopped_short`, about every bound of the walk. Most callers asked the first and
none of the messages told them the second mattered. A document whose content ran past the walk's
token or stream bound had fonts called complete whose later text nobody had read.

## Decision

1. **`shown_complete` answers the whole question.** Where content was left unread, it is `false` for
   every font, because what was not read may show any of them. A caller asks one flag.
2. **Content is unread** where the walk stopped at its bound on tokens, on streams or on nesting, or
   where a content reader stopped at a bound of its own: a stream too long to decode, a token no
   buffer holds, an array or an inline image past its limit.
3. **A bound on observations is not that.** When the lists of observations are full, every stream is
   still read and every string still kept with its font.
4. **A font in no list is known by `Survey::content_unread`.** A font the survey never met shows
   nothing only if everything was read. A caller that takes absence for an answer asks this first.

## Cost

A document past one of these bounds loses the font rewrites that rest on a complete list, and is
refused by name where it was converted before. The bounds are large (`TOKEN_BUDGET`,
`MAX_STREAMS`), so it is a document of extreme size, and what it was given before was unproved.
