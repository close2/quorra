# 9653 — A metadata stream states both entries its table requires

Status: accepted. Session 3196. Review 3172 finding V15. Clause: ISO 32000-2 §14.3.2, through ISO 19005-2 section 6.6.2.1 and ISO 19005-4 section 6.7.2.1.

The row on every metadata stream but the catalog's read `/Type` alone (ADR 3835). Table 347 makes `/Subtype` required
beside it, with `XML` its one value, and the catalog's own row already asks both. A page's stream with no `/Subtype`
passed.

**The row asks both entries, each a finding of its own.** The remedy states both at the population the row names: each
has one value the table gives, so nothing is decided and nothing is lost. It is one correction in the report, counted
where the `/Type` is written.

Tests: `pdf-archive`'s `interaction_document_rows::a_metadata_stream_states_its_subtype`; `pdf-archive-convert`'s
`archive_described_metadata::a_metadata_stream_is_given_the_two_entries_its_table_requires`.
