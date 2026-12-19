# 8842 — A remedy site says whether it is a gap

Session 3080. Status: **accepted** and **built**. Context: `doc/todo/66`; ADRs 2516 (the
photograph), 7294 (a profile's own key); review 2320 finding L09. Code:
`crates/pdf-archive-convert/src/config.rs` (`Site::photographed`, `Site::refusal`, `SiteRefusal`,
`Site::has_a_built_answer`, `Site::is_a_gap`), `crates/quorra-transform/src/bin/quorra-transform.rs`
(`print_remedy_sites_at`, `first_answer`), `crates/pdf-archive-convert/examples/archive_unbuilt.rs`.
Test: `pdf-archive-convert` `config::tests::a_photographed_or_settled_site_is_no_gap`.

## Context

`--remedy-sites` and `archive_unbuilt` each held a copy of one predicate: a site is "not built yet"
unless a discard, tool, supplied fact, fetched file, in-place `preserve`, profile key or condition
answers it. It could not see the photograph, which `decide` takes before the table for every
content-stream fault in `fenced::ROWS` — `bound-names-are-valid-utf8` among them, also answered by
the restated font names — and it printed the fence and "no conforming file for this target" with
the words "not built yet", which `Because`'s documentation keeps for the gap. The example's doc
said its validator count was the population the converter refuses over, which a route taken
before the table makes untrue.

## Decision

The site answers both questions itself. `has_a_built_answer` is the listing's question, and counts
the photograph (`photographed`, read from `fenced::ROWS`). `is_a_gap` is the trailer's and the
example's: no built answer, and a refusal (`refusal`, the table's `Because` as word and sentence)
that is not one of the two kinds nothing later builds. The listing prints the photograph's
conditions at a photographed site and a settled refusal's own word and sentence. The example asks
`is_a_gap` and says that it counts the documents that *reach* a site; the converter's refusals by
site are the corpus sweeps' (`tests/archive_corpus.rs`, `the_shipped_profiles_*`), which convert
each document under each profile, and the example does not duplicate them.

## Consequences

The trailer's count falls by the photographed sites and the settled refusals; the listing still
names every site. A route `decide` takes before the table that is neither the photograph nor a
profile key would again be invisible to `has_a_built_answer`; the test holds the two known kinds
at every target.
