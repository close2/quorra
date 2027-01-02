# 11652 — A form feed begins a page, and a tab asks for no glyph

Status: accepted, 2027-01-01. Built in `crates/pdf-archive-convert/src/preserve.rs`. Finding 3168-R10. Amends ADR 1025 section 4.
Test: `a_tab_is_set_as_a_space_and_a_form_feed_begins_a_page`.

## The problem

An attached text with a tab or a form feed counts as text, and no page could be made of it. The layout set a tab as a space, but the search for a typeface
asked each one for a glyph for U+0009 and U+000C. None has one, so the file was removed, or the conversion stopped.

## Decision

The search and the layout ask one function what is drawn for a character. A tab is a space. A form feed draws nothing and ends the page: what follows it begins
the next one, as it does where such a text is printed. Two in a row leave no empty page.

A tab is still one space and not the way to the next column. In a typeface whose letters have different widths a column would not
line up by counting spaces, and the archive's page is not the file's own look in any case.

## Cost

A text with many form feeds takes more pages. The bound on appended pages is as it was, and a file past it takes the row's next step.
