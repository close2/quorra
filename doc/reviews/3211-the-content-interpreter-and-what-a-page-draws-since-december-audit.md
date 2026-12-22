# Review 3211 — the content interpreter and what decides a page's marks

2026-12-22. A read-only audit of `crates/pdf-model/src/content/` and of the parts of `pdf-model` that
decide what a page draws: optional content, annotations and their appearances, field text, forms and
groups, soft masks, patterns, images' masks, page boxes and the budgets around them. It audits
`d836292e2`, and was worked in the worktree `pdf-viewer-audit3211`. Nothing was built or run. Each
finding is evidence from reading the code against the clause, and each names the failing test a fix
round writes first.

Findings:
[`3211-the-content-interpreter-and-what-a-page-draws-since-december-audit/findings.json`](3211-the-content-interpreter-and-what-a-page-draws-since-december-audit/findings.json),
`3211-I01` to `I17`: **17 findings: 4 high, 9 medium, 4 low.**

## The question

ISO 32000-2 §6.3.2.2 ranks what a processor that draws owes: the page's contents as defined, the
optional content configuration, and every annotation's appearance. For each of the three, the question
was whether the code does what its cited clause says for every input the sentence covers, and where it
does not, whether it says so. Beside it stood the two questions any reader of untrusted bytes has to
answer: is every recursion bounded, and is every walk's cost.

## A bound that starts again

- **I01.** The reader of an inline dictionary bounds its nesting at eight, and an array inside it
  starts the count at nought. A stream that alternates the two is never stopped, and the stack
  overflows. Every reader of a `<<` in a content stream shares this function: the interpreter, the
  walk of a skipped form, and the archive survey. An overflow ends the process, so no report is made.

## State that outlives, or misses, the place it belongs to

- **I02.** `gs` builds its soft mask at once, inside whatever is open. Inside a hidden layer that
  gives an empty mask, which then removes content that is in no layer.
- **I03.** A shading painted by `sh` in a tiling cell is bounded by the page and not by the cell. Each
  copy of the cell moves its clip away from the bounds, and the pattern shows one tile at most.
- **I05.** A page of a mebibyte or more is read in pieces, and each piece starts from a replayed
  state. The replay differs from the whole read where a statement cannot be read, and where a `cm`,
  `q` or `Q` stands inside a clip's path.
- **I08.** A form that leaves `ReversedChars` open reverses all the text read back after it.

## A field's text

- **I04.** `/Resources << /Font 12 0 R >>` is an ordinary way to write a resource category. The merge
  §12.7.4.3 asks for reads the reference as an absent dictionary, overwrites the stream's own fonts
  with `/DR`'s, and writes the result into the saved file.
- **I10** and **I12** are one subject in two layouts: the space at a line's break. The plain layout
  measures it and shifts right-aligned text, and the rich layout can carry it to the next line.
- **I11.** The box a non-scrolling field is measured in is not the box its text is drawn in, and the
  measuring layout is not always the drawing one.
- **I13.** The character bound drops a whole run of rich text where it says it drops the rest.
- **I16.** An automatic size is chosen by one leading and laid out by another.

## The rest

- **I06.** A number past `f32` in a dictionary becomes an infinity, and one infinite clip makes the
  processor's backend refuse the page.
- **I07.** An annotation a hide action has hidden still answers the pointer.
- **I09.** Two overlap tests are quadratic in a count nothing bounds.
- **I14**, **I15**, **I17**: the choice among target files, an unreadable `/CS` nobody reports, and
  comments on the wrong item.

## The findings

| id | severity | shape | one line |
|---|---|---|---|
| I01 | high | unbounded recursion | Dictionaries and arrays nested in turn in a content stream overflow the stack. |
| I02 | high | state depends on visibility | A soft mask set inside a hidden layer is empty and hides what follows the layer. |
| I03 | high | wrong space, silent | An axial, radial or function shading painted by `sh` in a tiling cell shows one tile at most. |
| I04 | high | reference read as absent | A rebuilt field appearance loses the fonts of a stream whose /Font is a reference, on screen and on disk. |
| I05 | medium | inexact division | A page read in pieces can start a piece in a state the whole read never has. |
| I06 | medium | one number refuses a page | A dictionary's number past f32's range makes the CPU backend refuse the page. |
| I07 | medium | two answers | An annotation hidden by a Hide action still follows a click and a tab. |
| I08 | medium | state past its stream | `ReversedChars` left open in a form reverses all later text read back. |
| I09 | medium | quadratic walk | Two overlap tests compare each element with all before it. |
| I10 | medium | measured, not shown | Right-aligned and centred wrapped lines are placed with their trailing space. |
| I11 | medium | two boxes | A field that may not scroll accepts text its appearance clips. |
| I12 | medium | comment and code differ | A rich text line full at a word's end begins the next line with the space. |
| I13 | medium | more cut than said | A rich text run that crosses the character bound is dropped whole. |
| I14 | low | priority stated | A reference XObject takes a changed target file before the exact one. |
| I15 | low | unreported | A luminosity mask's group with an unreadable /CS is not reported. |
| I16 | low | two leadings | Automatic size ignores the leading the `/DA` states. |
| I17 | low | comments | Doc comments on the wrong item, or no longer true. |

## What holds

- **The graphics state.** `q` and `Q` past the bound pair with each other; the text matrices, a
  pending `W`, the current point after `h` and `re`, dashes, caps and joins are the clauses'.
- **Reading.** The window delivers each token once and whole across its refills, and a token or
  stream past a bound is said. Table 50's operators, inline images and `d0`/`d1` are read as stated.
- **Forms and groups.** Resource fallback, the imported page's swap, group flattening, knockout,
  the mask's backdrop, transfer functions, overprint and the press pairs.
- **Text.** Font selection and its reports, spacing, the text clip under hidden layers, readback.
- **Optional content.** The base state, membership policies, `/VE`, intent, usage events, radio
  groups and locks. A hidden form's walk still finds what later content depends on, but for I02.
- **Annotations.** The flags for screen and print, `/AS`, §12.5.5's algorithm, `NoZoom`, `NoRotate`,
  the borders, the line endings and leaders, the text markup quadrilaterals, the icons, a widget's
  rotation and a push button's icon fit.
- **Images.** The mask's precedence, colour key domains and grids; `/Decode`; the window and cache.
- **Pages.** The tree walk, the boxes' defaults and intersection, rotation, `/UserUnit`, guidelines.

## What was read, and what was not

About 66 000 lines, tests inside the files included. Read whole, against the clause text:

- `content.rs` and all of `content/` but for `colour_marks.rs`.
- `appearance.rs`, `annotation.rs`, `annotation_state.rs`, `optional_content.rs`,
  `view/optional_content.rs`, `soft_mask.rs`, `type3.rs`, `inline_image.rs`, `page.rs`, `form.rs`,
  `guidelines.rs`, `markup.rs`, `inheritance.rs`, `resource_walk.rs`, `reference.rs`, `icon.rs`,
  `cloud.rs`, `rich_text.rs`, `rich_text/{layout,span}.rs`,
  `image/{visible,ahead,cache,space,convert}.rs`.
- `variable_text.rs` but for its tests' tail.

Read in part, for a finding or its refutation: `image.rs`, `image/{mask,dispatch}.rs`,
`view/annotations.rs`; `pdf-render`'s `repeat.rs` and `shading.rs`; `render-cpu`'s `mask_cache.rs`;
`pdf-colour`'s `colour/press.rs`.

**Not read**, and no claim is made of it: `image/jpx.rs`, which the brief leaves out; `popup.rs` and
the rest of `image/`, which review 3170 read; `content/colour_marks.rs`, which another round's audit
read; the parser of rich text's markup and style in `xfa-form`.

Nothing here was executed. The repetition count in I01 and the time in I09 are arithmetic, and each
says so.

## Not re-filed

The findings of 2333, 2343, 2367, 2369, 2384, 2491, 2493, 2496 and 3170, those of the audits beside
this one, and the open audit queue were searched for each finding here. None states one of these.
I01's function was in the part of `content/reader.rs` that 3170 lists as mostly read.

## Fix groups, in order

No file is in two groups, so the groups can run beside each other. A comment of I17 in a file another
group owns is moved by that group.

1. **F12-the-inline-dictionary**: I01. `content/reader.rs`.
2. **F1-hidden-content**: I02, I15. `content/transparency/soft_mask.rs`, `soft_mask.rs`.
3. **F6-field-text**: I04, I10, I11, I16. `appearance.rs`, `variable_text.rs`. I04 first.
4. **F2-shading-in-a-cell**: I03. `content/pattern/{shading,colouring}.rs`.
5. **F3-the-divided-read**: I05. `content/divide.rs`.
6. **F4-numbers-past-f32**: I06. `content/{xobject,path,ext_gstate,font}.rs`,
   `content/run/{graphics,text_ops}.rs`, `content/pattern/initial.rs`, `page.rs`, `type3.rs`.
7. **F5-annotations**: I07. `annotation.rs`.
8. **F11-rich-text-lines**: I12, I13. `rich_text/layout.rs`.
9. **F7-the-run-s-end**: I08. `content/run.rs`.
10. **F8-overlap-tests**: I09. `content/text.rs`, `content/transparency/knockout.rs`.
11. **F9-reference-xobjects**: I14. `reference.rs`.
12. **F10-doc-comments**: I17. `content.rs`,
    `content/{annotations,overprint,list_budget,grammar}.rs`, `content/run/machine.rs`,
    `optional_content.rs`, `inheritance.rs`, `image/mask.rs`, `markup.rs`.

## Questions

None. Each fix is the clause's or a bound's.
