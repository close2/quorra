# 7405 — Every command is classified for republishing, by an exhaustive match

Session 2900, an audit round. Status: **accepted**. Row: none (a host-side rule; ADR 0425's).
Context: review 2325's Y04, re-confirmed by audit 2481's A07; ADRs 0425 and 0623.

## The finding

`viewer_accessibility::republishes` was a `matches!` naming the commands after which the published
§14.7 tree is rebuilt. It named an edit, undo, redo, a layer switch and a released pointer, and
missed every other command that changes a field: `Command::Activate` (what Space and Enter on a
focused push button send), `CommitField`, `CancelField`, `Focused` (which commits the field it
leaves), the script answers, a tick (a script's timer), `Audience` and `Clock` (optional content as
`SetGroup` changes it). After any of them a screen reader heard the old value.

## The decision

1. **An exhaustive `match` over `viewer_core::Command`**, two arms and no wildcard, so a new variant
   does not build until somebody has classified it. `Command` is not `#[non_exhaustive]` and
   `viewer-accessibility` is in the workspace, so the compiler holds the rule.
2. **The rule**: a command republishes if it can change a field's value or state, an optional
   content group, an appearance, which document is shown, or whether Table 227's `ReadOnly` binds
   this reader (ADR 7407, which makes `Restrict` one). Anything that can run a document script is
   on that arm, because §12.6.4.17's scripts set values, switch layers and hide fields. View-only
   commands (`Showing` compares them), host configuration, and read-only operations are off it.
3. **Deriving the decision from what the viewer reports was considered and not taken.** The
   counter that would answer it is `Open::ink` (`RenderRequest::ink`), but it crosses only on a
   render request, which a tier-1 host does not receive, and reaching it through `Answering`
   would add a query to the confined wire for one bit. The match costs nothing at run time and
   cannot drift.

## The cost

A tick republishes. A tick can run a script timer, and the command does not say whether one ran.
A host gathers a reading only while an assistive technology has its bridge up, so the cost is one
gather per tick of a running clock: a tenth of a second during a presentation, every frame during
a transition. Only a person listening pays it. The same goes for `Presented`, `Save` and `Print`,
each of which runs document triggers. If the gather is measured as a cost there, the next step is
the ink counter in point 3, answered through `Answering`.
