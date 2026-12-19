# 8701 — Every history entry reaches the file, whatever the source already claimed

Session 3063. Status: **accepted**. Rows: ISO 19005-2 and ISO 19005-4 section 6.6.2's packet, through
every row whose remedy writes an `xmpMM:History` entry. Context: ADRs 1187, 1209, 1270, 2502, 2638,
3153, 7093, 8677.

## Context

The preparation builds one packet carrying every history entry the conversion owes, and withdraws a
rewrite whose entry the packet cannot take (`recorded_it`). Whether that packet is *written* is a
second question, `Rewriter::wants_metadata`: a listed rewrite, or `IdentificationSchema`, which
`rewrites_wanted` adds for departures, configured remedies and a list of recorded removals. A source
that does not claim its target always wants the identification, so every gap between the two
questions is hidden there. It shows only on a source that already claims its target and fails a row
whose entry neither question names. The packet then crosses unchanged, and the report says the
history holds an entry the file does not carry.

Round 3060 suspected `NormalAppearanceFromState`. It is covered: an authorised
`unselected-appearance` adds `IdentificationSchema`. Two of the three shapes in
`unselected_appearance.rs` fail only that row, and the test fails when the clause is removed.

## Decision

Each entry is audited against the two questions. Seven were covered by neither:

- `RunWrittenAsDrawn` (ADR 2638) joins the recorded removals.
- What the source itself was joins a new `told` condition beside `configured`. That is a rebuilt
  structure (ADR 2502), what a removed encryption asserted (ADR 1187), data an operator's tool fetched
  (ADR 1209), a file kept as an attachment (ADR 1270), and the embedded-file site's outcomes. The
  preparation alone knows the last of these, and passes it in as `attachments_recorded`.
- A twin code restated in a program the file embeds (ADR 3153) is named in `wants_metadata`, under
  `RestateFontMetrics`. That rewrite writes the entry even where no face is substituted.

The rest were covered already. The transfer function, overprint mode and undecodable-stream entries
are non-empty only where their decision takes the loss-bearing rewrite, which is already listed. The
identity, restating and spelling-out variants write no entry. The header's entry is covered by
`header_recorded`. Every other entry's rewrite is in one list or the other.

## Consequences

Each case except the attachment has a test on a source that claims its target. Each test failed on
the old source. At 2b, the encryption case is hidden by the 2.0 header that §7.6.4.4's handler needs,
so its test runs at part 4. The XFA-as-attachment entry is covered by the same `told` condition and
is not tested. A new history entry belongs in one of the two places, and the comment on
`wants_metadata` says so.
