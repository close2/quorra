# Review 3337 — The scroll, the confined picture and the hatch, read as changes

2026-12-25. A read-only audit of three rounds that joined one train: 3326 (`e30928058`), 3327 (`40d1b8676`) and 3324 (`52c0d7839`), read at
`93981fe0d`. It was worked in the worktree `pdf-viewer-audit3337`. Nothing was built or run: every finding rests on the code read, and
each names the test a fix round writes first. A test named here has not been seen red.

Findings: [findings.json](3337-the-scroll-the-confined-picture-and-the-hatch-read-as-changes-audit/findings.json). **0 high, 4 medium, 4 low.**

| id | severity | what | group |
|---|---|---|---|
| 3337-C01 | medium | GTK and Qt take the tick out of a box whose click waits, and a second click turns it on twice | G1 |
| 3337-C02 | medium | GTK, Qt and the C interface turn a box after its page has gone, and say nothing | G1 |
| 3337-C03 | medium | A press or a key after a waiting change of tab can be carried out in the other document | G1 |
| 3337-C04 | medium | The Windows application writes the older value into the box being typed in, and letters are lost | G2 |
| 3337-C05 | low | A redaction of two or more shadings or patterns still numbers its objects differently from run to run | G4 |
| 3337-C06 | low | A joined tiling whose first band is past the page's bytes draws no row, where some would fit | G3 |
| 3337-C07 | low | One fill wholly outside the cell's box keeps the tiling from being joined, so its upper rows are refused | G3 |
| 3337-C08 | low | A close names the wrong document where an edit waits before a change of tab | G1 |

## Whether the train may carry them

By reading, yes: no finding is high. C01 to C04 are gaps in the rule ADR 10192 states, each at an entry the rule did not reach, and each
needs a second act within the time one slow page takes to read. The device tests the three rounds owe are still owed.

## The joins

One file is touched by two of the three commits, a teaching page. The joins that matter are of contracts:

- **The confined worker and a page read again.** The worker handles each command whole and hands no read out, so it never has a page that
  is behind. The wire's new number and its decoder agree with what 3324 made of the viewer's answers.
- **The confined window and ADR 10192.** It asks its own question about fields whose change waits, and its list is longer than the one the
  other windows use. That difference is C01.
- **The stand-in picture** has one function for the in-process and the confined window, and both give it the page's extent now.

## What was attacked and held

- **Typing, turning, undoing, saving and closing beside a read.** The order in `land_the_turn`, `read_on` and `put_off_the_read`; a password
  around a turn; two fields; the keyboard leaving a field; a close with work that waits, C08's name apart. The accessibility clicks of
  GTK and Qt go through the check C02 finds missing elsewhere.
- **A picture kept.** A lost answer, a wrong claim, a worker started again and an answer that fails half-way all end with the host holding
  nothing or the right page. After a stopped draw the old picture stands only for the same marks, after a refused one not at all.
- **Drawings made while nothing happens.** The held scene's resources keep the stamp that protects them while another scene is built beside it.
- **The hatch.** Sites of one path are apart along both axes, by the box where the box holds the mark, so either fill rule and a translucent
  paint read each site alone. The clause leaves the order of tiles open. A pattern with a skewed matrix is measured in its own space. An image is joined only where it fills
  one step, is not smoothed and has no mask. A hostile step cannot overflow: a lattice index is held to a million either way before the
  blocks are cut, so the loop over bands and the cut of a band both end.
- **The regions of a printed page.** The commands near a region are found with a margin over the rasteriser's own, in the list's order, and
  a list with a plane beside it is drawn whole. Nested and overlapping regions each ask for themselves.
- **The shared array.** An open document does not change, the array is only read, and a redaction writes its own. An element is met once
  in the walk, so the new order holds no element twice.

## Doubts not filed

- A script on a page's `/O` that writes the field a person typed in while the turn waited overwrites the typing. An edit may pass
  a turn on the ground that it does the same before the page is turned as after (`waits` in `loading.rs`), and here it does not. The field has left the screen by then.
- The scan of which sites a fill reaches is spent twice for a joined tiling. Past its bound every site is kept, which is safe.

## Fix groups

1. **G1, what waits behind a read** (C01, C02, C03, C08): `viewer-host`'s `loading.rs`, `in_order.rs`, `native_window.rs` and `closing.rs`, the form entries of
   GTK, Qt and the C interface's window, and quorra's `app.rs` and `typing/in_order.rs`. Round 3333 is changing GTK's lists and zoom; G1 goes after it.
2. **G2, the Windows controls** (C04): `viewer-ffi`'s `form.rs`, its accessor and `quorra.h`, and the application's `Controls.cs`. It asks G1's list which fields
   wait, so it goes after G1.
3. **G3, the joined hatch** (C06, C07): `joined_sites.rs`, `pattern/joined.rs`, `pattern/repeat.rs`.
4. **G4, the redaction's numbers** (C05): `redact.rs` and `redact/located.rs`.

No two share a source file. G3 and G4 can run beside any of the others.

## What was read, and what was not

Read: the diffs of the three commits in the crates named here; whole, `in_order.rs`, `loading.rs`, quorra's `typing/in_order.rs`, `joined.rs`, `pattern/repeat.rs`, `joined_sites.rs`,
`near.rs` but its tests, and ADRs 10181, 10192, 10202 and 10210 to 10213; of `native_window.rs`, `viewer-core`'s editing and reading, the confined window, `redact.rs`, `traces.rs` and
the Windows application, the functions around the changes.

Not read: the bodies of most new tests, the state of play whole, the teaching pages, the older reviews beyond a search by file name, and the redaction and the XPS
writer beyond what the round touched. No macOS window was found in the tree, so that part of the question has no subject here.
