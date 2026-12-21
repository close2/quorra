# Retrieving the standard from the standard, and an API a machine can drive

Note from the human after this file had been created: ignore the rest-api!

Status: **the CLI is built and the three joins are closed** — ADR 0257 — and the pipe's one
message is built (ADR 2836). What is left is the substitution itself, below with its measured size.
Priority: 30-band — capability. It was the last consumer `viewer-core` was built for and had never
had: not a person, not a toolkit, but a program asking a document questions. **This file was
`doc/todo/36`, as `36-a-retrieval-api.md`,** until ADR 0983, which resolved a live duplicate: `36`
was also `36-a-frame-every-refresh.md`, and that one keeps the number because the grep across
`doc/` and `crates/` found the overwhelming majority of citations of `doc/todo/36` to be about the
frame cadence — including every one of them written from `crates/`. So **an ADR citing
`doc/todo/36` for the retrieval CLI, the three joins or the `Query` for a page's text means this
file**; ADR 0257 is the one that does. The number is 63 rather than a free slot in the 30s
because that band is full, which is the same reason `60`–`62` are 50-band items.
Corpus: —, the first consumer is the fourteen documents under `doc/`
Code: `tools/pdf-retrieve` (built), `crates/pdf-model/src/retrieval.rs` (built),
`crates/viewer-core`, `tools/spec-errata`, `tools/conformance`

## What is built

`tools/pdf-retrieve`, a library and a binary, JSON on stdout and nothing else there:

```sh
pdf-retrieve <document|outline|sections|page|section> <file.pdf> [<n>|<address>] \
             [--annotations] [--subtype <Name,Name>] [--no-artifacts] [--logical]
```

**The three gaps this file named are closed**, each with its argument in ADR 0257:

1. **Addressing by section.** `pdf_model::retrieval::sections` turns §12.3.3's outline into one
   `Section` per item carrying the pages its text occupies — from its own destination to that of the
   next item which is *not* one of its descendants. All 988 of ISO 32000-2's items resolve in 23 ms;
   946 carry a clause number. The text is cut at the two headings with the spaces squeezed out of
   both sides, which is ADR 0253's comparison and for its reason. Two halves of this are **choices**
   and are documented as choices: that a number is the title's leading token, and where a section
   ends.
2. **`Tree::walk`'s bound: fixed, not routed around.** It was worse than this file recorded — 65 536
   *items* over the whole tree, so the 71 371 once counted was the bound rather than the tree, which is
   **129 389** — and the walk was quadratic besides, at **16.8 s** for ISO 32000-2. It is 151 ms,
   bounded at 2²⁰, and `Reading::truncated` says when the bound is reached; `logical_text` (now
   `Option<String>`) and `logical_range` refuse rather than answer a prefix. `doc/todo/49` item 5.
3. **Text with annotations.** §12.5.6.10's `/QuadPoints` read back through
   `pdf_model::retrieval::text_under` — moved out of `spec-errata`, 104 lines, two callers — and an
   annotation belongs to the section **any of the text it covers is in**, rather than to the pages
   the section touches. `--subtype` narrows it to the errata.

Demonstration, on the release binary, 66 ms: §9.6.5.4 comes back as pages 339–341, trimmed at both
headings, 1077 words, and **no erratum touches it**; §12.5.2 comes back with 23 strikeouts and
carets including the `BM, ` that ADR 0253 found this tree implementing from retired text.

## The pipe: one message, not a transport — built

`viewer-confined`'s length-prefixed stdio transport carries every question `viewer-core` states and
is fuzzed, so **no second transport was built and none should be**. What was missing was a
*vocabulary* entry rather than a channel, and it is `Query::Text` (ADR 2836): the text of the pages
on the screen, one entry per page, the same characters `Query::Find` searches, on the pipe as
query and answer kind 38, and to a C caller as `quorra_text_pages`, `quorra_text_page` and
`quorra_page_text`. It is a reading, answered at every restriction level; a copy of it is still
`Command::Copy`'s, at the reader's level for Table 22's bit 5 (ADR 2844).

## The substitution: measured, and deliberately not done here

The success condition this file used to state is that `tools/conformance` stops needing `doc/md/`.
`tools/pdf-retrieve/examples/substitution_cost.rs` asks the gate's own two questions of both
substrates and prints the figures; ADR 9342 records them and proposes the order — the PDF first,
`doc/md/` second under a ceiling that may only fall — and `doc/questions/Q2643` asks the owner,
because it reverses ADR 0252's rule that `conformance` depends on no extraction. Clause existence
needs one rule beside the outline; the quotation half's residue is mostly the conversion's markup
copied into quotations, and two of it are misquotations only the PDF can let anyone correct.

**Doing it is still a separate round, after the answer**: a gate that changes what it compares
against on the same day the comparison is written has nothing independent left to check it.

## The bootstrapping hazard, and what keeps it honest

The owner's answer to it is a compiler compiling itself, and what that needs is two things this
round did not touch and the next must not either:

- **`pdf-model/tests/text_extraction.rs`**, which compares this reader's readback against
  `pdftotext` over 974 documents at 99.2% and over the fourteen specification PDFs at 100% of its
  words. It is the *foreign* second opinion and it is what makes trusting our extraction different
  from asserting it.
- **`pdf-retrieve`'s default answer being that same string, byte for byte.** A test asserts it. Any
  helpfulness added here — smart quotes, joined hyphens, dropped headers by default — would put this
  tool between a caller and that measurement, silently.

## What would make this item done

The substitution, on Q2643's answer; the pipe's message is built (ADR 2836). It is not blocked
and it has a size. When it lands, this file goes.
