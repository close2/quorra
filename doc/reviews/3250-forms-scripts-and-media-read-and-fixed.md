# Review 3250 — forms that lay themselves out, scripts and media, read and fixed

2026-12-23. `xfa-form`'s layout and merge and the binding of a form's scripts were read as they stand since reviews 3169 and
3173, with the open entries of the audit queue for the script, media and FormCalc crates. The fixes are in the same change; this
file says what was found, and what was left.

## Found by reading, and fixed

| id | severity | what | where |
|---|---|---|---|
| 3250-F01 | medium | Choosing pages looked through every page area, page set and leader list for each break, and counted none of it: some hours for a template inside its byte bound. | ADR 9890 |
| 3250-F02 | medium | A layout's nodes were bounded and its text was not: a template's text for each instance, a value embedded any number of times, a line held once by each of its runs, a typeface's name for each run, an image's `href`, a barcode's refusal and table columns for each instance. | ADR 9891 |
| 3250-F03 | medium | A chain of leaders with leaders of their own overflowed the call stack, which ends the process that draws the page. | ADR 9891 |
| 3250-F04 | medium | The leaders of one object's tabs were bounded for each tab and not for the object. | ADR 9891 |
| 3250-F05 | medium | A prototype named by each of its own children was walked whole for each; a prototype's white space was gone through for each element naming it. | ADR 9891 |
| 3250-F06 | low | Finding where a script object's function ends was not counted, only the function's own text. | ADR 9892 |
| 3250-F07 | low | A subform named by `id`, an embedded field and its first instance were each looked for among all the template's containers or all the form's nodes, for each name; so were a `draw`'s container and a view of a printed set of views. | ADR 9891 |

## Queue entries fixed

3174-H07 (ADR 9885), 3174-H08 (ADR 9886), 3173-S14, 3173-S15, 3173-S17, 3185-K11 (ADR 9888), 3195-S1 (ADR 9889), and the
flaky test `a_run_the_engines_budgets_stop_answers_inside_the_deadline` (ADR 9887).

## Left open

| id | severity | what | why left |
|---|---|---|---|
| 3250-L01 | low | A script that sets a presence as `this["presence"] =` or by `setAttribute` is not seen to set one, so the generated page may stand where the producer's should. | It changes which pages are generated, and no form at hand writes it so: wants a count over the corpus first. |
| 3250-L02 | low | One object's text just inside its 4 MiB takes some hundreds of megabytes while it is measured. | The confined process's memory bound holds it. A measure that streams its lines is a change of the text module's shape. |
| 3250-L03 | low | What a hidden container would have been declined for is still reported. | A sentence too many, and no page is wrong. |
| 2389-S04 | low | The sound helper runs unconfined. | Its paths differ by sound server, so it has to be tried against real devices. |
| 2339-U08 | low | Output order is not reset at memory management operation 5. | The module says so; no stream at hand has one. |
| 2318-X06 | low | A choice member matched only by its contents needs a trial merge for each member. | As round 3102 left it. |
| 2365-B06 | low | The crate map's row for `pdf-script-worker` omits a dependency. | Another round is changing the file. |
| 2364-D12 | low | Every window links the media decoders. | A feature split across all hosts, for the build lanes. |

## Looked wrong, and holds

- `take_children` clones a prototype's children for each use: every one not overridden is copied and counted, and one overridden is
  the user's own element.
- A prototype's expression is searched for by each element using it: the answers are kept by place, and the searches share a bound.
- The breaks UAX #14 allows are found once for a record, and a line asks for them from its own end back.
- An activation's `exit` events build the listeners anew for each container crossed: the packet's depth bounds how many.
- Step 5's copies and re-normalisation's walks are each counted or go to a node once.
