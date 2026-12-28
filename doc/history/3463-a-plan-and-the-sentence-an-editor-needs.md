# 3463 — A plan, and the sentence an editor needs

Five studies become one plan of thirteen stages, and the question an editor puts to the scope is not who writes the marks but who gives them.

2026-12-28, `pdf-viewer-product3462`, branch `round-3463`, on the five studies joined. Documents only; nothing of the plan is begun.

- **Written.** [`doc/products/plan.md`](../products/plan.md): what finished means, where we stand, the stages with their size and test, what is left out, risks, cost, and a
  plan of a third of the size. [`doc/products/scope-proposal.md`](../products/scope-proposal.md): the amendment word for word; `CLAUDE.md` and `doc/scope-ratifications.md`
  are not touched. `doc/questions/Q2948`: twelve questions with a recommendation each, and the smaller ones as a table.
- **Settled between the rounds.** [`doc/products/one-feature-one-adr.md`](../products/one-feature-one-adr.md) names the ADR in charge of each feature that two studies had
  met; the ADRs concerned are corrected and carry a line *In charge*. Found beyond the known clashes: two meanings for exit status 7 (ADRs 11055, 11065), a copy without
  signatures that kept their pictures in one ADR and not in the other (10843, 10926), a PDF of comments that one ADR wanted and one refused (10832, 10958), and headings in ten ADRs
  that were not the maps'.
- **Looked up in the code before it was called open**: the three signature faults (`crates/viewer-core/src/notes.rs`), the page in the Windows window without a peer for screen
  readers, and a field's keystroke that drops the page's interpretation (`crates/viewer-core/src/open/edits.rs`). The audit queue marks more as open than the
  joined tree still has; the plan counts one round to read it again.
- **Not asked again**: PDF/A Parts 1 and 3, which A17 and A60 answered.

- **Added afterwards the same day**, at the owner's word in chat: agents. ADR 10987 rewritten from *none built in* to one door for all, ADRs 11100 (suggestions, one step of undo) and
  11101 (a panel of ours, or an installed agent such as `claude -p`), stage A of the plan, and the lines of `Q2948` and `scope-proposal.md` that said otherwise. The makers' pages were read for it;
  no command was tried. Conformance was run again over it.

**Gates.** Conformance whole, built from this tree, under the bound: 610 passed, 2 red, exit 101. Red were `records`, which missed this paragraph and passes with it
(run alone afterwards, exit 0), and `teaching`'s stamps, red on the base and naming no file of this round. `adr_status`, `questions` and `documents` passed
over the 150 proposed ADRs. No other gate was run: no source changed.
