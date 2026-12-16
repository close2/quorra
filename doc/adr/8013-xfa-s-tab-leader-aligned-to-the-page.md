# 8013 — XFA's tab leader aligned to the page: a room carried to the last pass

Session 2976. Status: **accepted**. Context: ADR 7869 (tabs at their stops), ADR 7941 (the rule
leader as a run), ADR 1722 (the leaders' margin grid). It reads XFA 3.3 pages 63–65 and moves no
ISO 32000-2 ledger row.

## What the clause states

`leaderAlignment` "controls alignment of the leader pattern. This is used to ensure that leaders on
different lines of the page line up vertically"; `none` leaves it "up to the XFA processor", and
with `page` "[f]or unrotated text the leader is aligned as though it started at the right edge of
the page. If the text is rotated by a multiple of 90 degrees it aligns with the edge that
corresponds", and "Leader alignment is not defined for other text rotation angles". Partial
cycles at either end are not rendered, and "[t]he value of leaderAlignment may affect whether and
where these blank regions appear" (page 65).

**The reading.** A leader that started at the page's right edge has a cycle starting there and at
every whole number of cycles from it; the room's whole cycles are laid on that grid. Every leader
of one cycle on a page then lines up, whatever its paragraph's margin, which is what the clause
says the alignment is for.

## The carrier and the pass

- **Each leader says its own alignment**: `rich_text::style::Leader` gains `to_page`. The template's
  one flag for a whole `tabStops` value (`Para::leader_to_page`) is gone; a blank leader (`space()`,
  `rule(none)`) aligns nothing and no longer reports an alignment.
- **The room is the carrier.** A page-aligned leader of any pattern is one run holding no text
  across its room, as ADR 7941 made a rule's, so pagination and moves carry it as any run. The run
  holds a crate-private `page_leader` (`layout::page_aligned::PageLeader`): for text, the pattern,
  its own width, the cycle and the room's distance from its margin; for a rule, nothing more,
  since the run's `LeaderRule` already holds the rest. A public field was not needed, and a private
  one cannot leak a half-laid leader: no finished layout holds one.
- **The pass runs where placement is final**: after `paginate` in `lay_out_counting`, when every
  node is on its page in page coordinates. The edge is the page area's sheet (its `medium`). A text
  leader's room is replaced by its repetitions, built by the same `tabs::repetitions` the margin
  grid uses. A rule keeps its run, and `LeaderRule::from_margin` becomes `from_grid`: the room's
  distance from its grid's origin, negative where that origin is the page's right edge. The host
  (`pdf_model::xfa::generated`) counts dashes and dots from that origin, by ADR 1660's choices.
- **Rotated text is declined by name.** This layout lays rotated content unturned, so it has no
  corresponding edge to take. A page-aligned leader in rotated content, or in anything it lies in,
  keeps its margin's grid and is declined.
- **A field's rich text** (`pdf_model::rich_text`) still notes the alignment as unapplied: an
  appearance stream does not know the page's edge. The form's layout no longer declines that note.

## Fixtures

**A census document states it, and the census could not see it.** `xfa_issue13597` (Form 941,
in the pdf.js-linked set) states `leader (dots page 12pt)` in 22 rich-text tab stops. Each was
declined under rich text's generic "states a rich text property chapter 27 names", not under the
alignment's own name, so ADR 7941's "no census document states one" was a count of the wrong
message. Those 22 declines are gone and no other document's decisions moved. The page was drawn
and looked at: the 12-point dots now line up from line to line down the form's column.

No example in the chapter states a leader alignment. The tests use
Example 2.17 with `page` added: the dots on the 612-point page's grid start at 7 where the margin's
grid starts at 5; two draws whose margins lie 1 and 3 from the page edge line up under `page` and
not under `none`; `use-content` padded to a 14-point cycle; a rule's `from_grid`; rich text; the
rotated decline; and the host's dashes for a draw at 73 points. Each value is derived from the
page edge and the cycle, and each test was seen to fail with the origin forced back to the margin.
