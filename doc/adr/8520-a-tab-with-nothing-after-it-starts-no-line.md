# 8520 — A tab with nothing after it starts no line, whatever its stop

Session 3039. Status: **accepted**; it narrows ADR 7869's choice "a tab whose text cannot start on
its line breaks before it". Context: after ADR 8517, `xfa_issue13597`'s line 9 ("Current quarter's
adjustments for tips and group-term life insurance") still rose over line 8. Its draw is
`w="127mm"` (360 pt) with `vAlign="bottom"`, and its only stop is `xfa-tab-stops:after leader
(dots page 12pt) 5.006in`, 360.43 pt, past the draw's room; nothing follows the tab.

## What the texts state

Page 1206: `xfa-tab-count` advances "by a specific number of tab-stops relative to the current
position". Pages 61–63 and 1205–1207 place the text after a tab against its stop and fill the room
the tab crosses with the stop's leader. No page says what a stop past the line's room does, which
is why ADR 7869 chose that the text after such a tab, where its first unit would pass the room,
starts a new line at the margin rather than being split at the stop.

## Decision

The choice is about where the *text after the tab* starts, and with no text after the tab there is
nothing to start: such a tab advances to its stop on its own line, its leader reaching the stop,
and no empty line is made. A tab followed by text is broken before as ADR 7869 chose.

## Consequences

`layout::rich::tabbed` breaks before a tab only where the text after it holds a unit. Line 9 of
`xfa_issue13597` stands on its own row with its leader.
