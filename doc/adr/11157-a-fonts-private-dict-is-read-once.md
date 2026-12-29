# 11157 — A CFF font's Private DICT is read once, not once a glyph

Status: accepted. Session 3471. Finding 3407-N01. Principle 2, and the rule under "On the tension between 2 and 4". Adobe Technical Note
#5176 sections 15 and 16. Completes ADR 10578.

## Context

A CFF program is opened again for each glyph it draws, since the reader borrows the program's bytes and a loaded font owns them. With it the
Private DICT was read again: the hints' values, the default widths and the offset of the subroutines, the same numbers each time. ADR 10578
left it as the largest saving known on that page.

## Decision

A loaded font keeps what it read of each Private DICT (`cff::Subfonts`). It borrows nothing of the program, and `FDSelect` names at most 256. The
check for defects and the drawing ask the same table. A face that draws for a class or for one borrowed character is another program, and
keeps nothing.

## What it buys and costs

Instructions of this program's own object to page one's render request, in thousands, by the launch gate's own child under callgrind.
Before is a build of the joined backlog, on the day before:

| page one of | before | after |
|---|---|---|
| `PDF20_AN001-BPC.pdf` | 9,883.5 | 9,450.8 |
| `Well-Tagged-PDF-WTPDF-1.0.pdf` | 31,962.9 | 31,641.6 |
| `ISO_32000-2_sponsored_EC3.pdf` | 87,165.9 | 87,116.6 |
| `bug1815476.pdf` | 44,666.5 | 44,306.0 |
| `xfa_filled_imm1344e.pdf` | 3,163.3 | 3,030.8 |
| `opt_demo.pdf` | 2,845.6 | 2,846.6 |

In readability it costs one more table that the drawing functions are handed. In memory it costs one small record for each Private DICT used.

The first and the fifth row are now under the lower edge of their bands. A band is the owner's to move (`doc/questions/Q2949`), so none is moved here.

Test: `a_drawn_font_reads_its_private_dict_once`, which counts the readings over two hundred glyphs.
