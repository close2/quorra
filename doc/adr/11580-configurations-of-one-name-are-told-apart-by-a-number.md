# 11580 — Configurations of one name are told apart by a number

Status: accepted, 2026-12-31; built in `configuration_names.rs`, `config.rs`, `sites.rs` and
`rewrite/configurations.rs`. Extends ADR 1952, whose template named only a configuration with no name.
Clauses: ISO 19005-2 section 6.9, ISO 19005-4 section 6.10, ISO 32000-2 §8.11.4.3. Tests: `tests/archive.rs`,
`tests/archive/an_answer_at_its_own_site.rs`.

## The problem

ISO 19005 asks each optional content configuration for a name that no other has. A file fails with a name
missing, with one written twice, or with both. Only the first was answered, so one repeated label in a menu
cost a document its archive, or every page its content.

## What can be done, by what each costs

1. **List a configuration once** where the array names the same object twice, or the default one again. Nothing
   is lost: it is one configuration.
2. **Tell the later ones apart by a number.** Every configuration, its states and its order stay; one label
   gains a suffix the producer did not write.
3. **Name each by a template**, the way a missing name is answered. The producer's label is lost.
4. **Remove the later ones.** What the reader could choose is lost.
5. A picture of every page, or no file.

## Decision

The first always; then the second, by `repeated-name-template = "{name} ({n})"` beside `name-template` in the
row's `supply`. The number is the first that makes a name nobody has. The suffix is text the operator states,
as the template is, so a row without the key refuses a repeated name. `keep-everything`, `no-data-loss`,
`state-every-loss`, `as-shown` and `at-least-a-scan` state it. An array of configurations that is an object of
its own is answered as one written in place is.
