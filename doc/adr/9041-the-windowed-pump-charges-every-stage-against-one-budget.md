# 9041 — The windowed pump charges every stage against one budget

Session 3105. Status: **accepted, built** (`pdf-syntax`'s `filter::Pump`, `Pumped::TooLarge`;
`Document::stream_source`, `nested_content_source`, `decoded_prefix`; `pdf-model`'s
`content::reader`). Context: review 2387 finding Y04; ADRs 0306, 1809, 3949; ISO 32000-2 §7.3.8.2
Table 5, §7.4.2, §7.7.3.3 Table 31; `CLAUDE.md` principle 3.

## The question

ADR 3949 made `max_stream_len` bound the bytes every stage of a chain emits, summed, on the
whole-buffer route, and left the windowed route alone, its bound the reader's over what reaches it.
It said whether an intermediate stage could spend unbounded work under an output-bounded last stage
was not read. It can: `[/FlateDecode /FlateDecode /ASCIIHexDecode]` over white space hands the
reader nothing on every turn (§7.4.2's filter ignores white space), so the reader's bound never
comes while the middle stage inflates every byte a double deflate names, about a million to one.

## The decision

`Pump::new` takes the budget, and the pump charges every stage's output against it: no stage's room
passes what is left, and a chain that has emitted the budget before its end answers
`Pumped::TooLarge { limit }`, a refusal rather than damage. Every caller passes the document's
`max_stream_len`, the number `ChainBudget` spends. The reader reports it as `ContentIssue::TooLarge`,
naming the part of a page's `/Contents` (as `push` does for a part the whole route refuses) and no
part for one of the other four, as the window's own bound does, so the memo of ADR 0646 replays the
same words. `decoded_prefix` returns the refusal the whole-buffer attempt before it made.

## The cost

A chain whose stages sum to exactly the budget and whose end needs one more turn is refused, as the
reader already refuses at its own bound. The bytes of a page's part delivered before the refusal
stand, where the whole route drops the part; the reader's own bound has always worked that way.
