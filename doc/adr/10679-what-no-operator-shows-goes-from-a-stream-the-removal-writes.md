# 10679 — What no operator shows goes from a stream the removal writes

Status: accepted. Session 3431. Review 3428's C02, finding 3420-N02. Clauses: ISO 32000-2 §12.5.6.23, §7.2.4, §7.8.2, §14.6. Extends ADRs 3725
and 10637. Amended by ADR 10698 (a removed word is each word that tells something, and names are asked). Code: `redact/unread.rs`, `redact/traces.rs` (`searched`), `redact/text.rs` (`show_array`).

## Context

A content stream may hold words that nothing draws: a comment, a string before an operator that takes none, the list of a marked-content
point. The removal kept each in the very stream it wrote, and the search for the removed words does not read content streams, because what
they show is the reader's to see.

## Decision

1. **In a stream that the removal writes, comments and strings that no operator takes go.** A comment goes because "PDF writers do not need
   to preserve comments" (§7.2.4). A string or a name is written as `()`, so each operand keeps its place and the page is drawn as before.
   In page content that lost nothing itself, only those go that hold a removed word.
2. **The list of a marked-content point, and what stands before a word that is no operator, loses the strings that hold a removed word**
   and nothing else. A program may have a use for the rest.
3. **What a sequence that stays says of itself is not changed.** It describes what is still shown. Where it holds a removed word it is
   named, once for each page or form.
4. **Every content stream that is written as the producer wrote it is searched in the same way**, and named where it holds such a word.
5. **Behind a bracket that nothing closes nothing is changed**, since readers differ on where it ends. It is searched.
6. **`TJ` takes the last array before it**, as the interpreter does. The removal's walk took the first.

## Not chosen

Naming a page that shows the word somewhere else. The person sees it, and the line would come with every common word.

## What it costs

Each content stream of the document is read once more where a redaction took words. A stream that was cut loses the comments of its
producer.
