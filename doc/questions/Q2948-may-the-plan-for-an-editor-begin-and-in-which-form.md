# Q2948 — May the plan for an editor begin, and in which form?

Source: rounds 3458 to 3463, 2026-12-28; [the plan](../products/plan.md), [the proposed scope](../products/scope-proposal.md), ADRs 10750 to 11075.
Status: **open** — answered when `A2948-may-the-plan-for-an-editor-begin-and-in-which-form.md` exists beside this file.
Nothing of the plan begins before that. The work already ordered goes on: the backlog into `main`, then the faults.

## The situation

You asked for a plan to finish our programs, an editor among them. Five rounds read the menus, editing, signing and selling features of the common products, and of
our own tools. The plan has fifteen stages, about 460 rounds in all. At last week's use of tokens a round that builds reads about 25 million, so the whole is about
ten times what the 74 rounds of 26 to 28 December read together. A smaller plan of about 150 rounds is written beside it.

**Quick answer:** *"Q2948 agreed"* takes every recommendation below. *"Agreed, except 6"* works too.

## The questions

| | question | recommended | why |
|---|---|---|---|
| 1 | **Go, and how far?** a) the smaller plan, about 150 rounds; b) all 460; c) only faults, headings and windows for what is built (stages 0 to 2), 75 rounds; d) not now | **a**, with a look together after stage 2 | It ends in an editor people can use, and nothing in it is lost if the rest follows |
| 2 | **The order:** faults, headings, windows for what is built, pages and tasks, packages, drawing, editing the page, signing, recognition | yes | Each stage ends in something one can use, and most of the first is built beneath already |
| 3 | **The scope sentence.** Today: *does the operation invent marks?* Proposed: *who gives the marks?* The producer or a person: in. This program: out. That lets in a changed line, moved things, page numbers, watermarks, new fields, pages laid over one another, a picture as a page, and tags | yes, without *a paragraph set again*, which is asked when it comes near | Without it no page can be edited; the paragraph is the one place where we would lay out text |
| 4 | **Money:** a certificate for Windows, Apple's yearly fee. Both need a legal name | Neither now. Linux first, which costs nothing; Windows when stage 5 is near and you have used that window; Apple when there is a Mac | A636 said the same for Windows |
| 5 | **A Mac to look at:** is there one, or will there be? | macOS stays the plain window until then | Its menu bar cannot be judged from here |
| 6 | **Save into the opened file itself?** Until now we write a new file beside it | Yes, asked once for each person; the old bytes stay in the file | Everybody expects it; comments in a second file get lost |
| 7 | **Do we make signatures,** not only check them? | Yes: first with a file or the Windows store; cards later; cloud only if you name a provider | It is why offices pay |
| 8 | **Text recognition with Tesseract,** a large C++ library, in a locked process that gets pixels and gives back letters? | Yes | The commonest reason to pay for an editor; nothing in Rust was looked at closely, so that is checked first |
| 9 | **Two more C libraries:** the driver of a person's signing card (PKCS#11); Enchant for spelling on Linux | Card: yes, in a process of its own. Enchant: no, look for one in Rust | No card works on Linux without its driver; Enchant would run unlocked over a document's words |
| 10 | **The menu *Document* becomes *File*,** and *Document* then holds combine, split, shrink, archive, check | Yes, now and only once | Later it costs more: people complain most about places that moved |
| 11 | **One small file of settings read before page one** (window size, page colours)? Principle 2 forbids it today | Yes, if the counted start stays inside its present bands | Otherwise a dark page flashes white |
| 12 | **The archive converter for many files, from the window's *Do the same to other files…*,** and a look at the changed pages before saving? On 2026-12-23 you kept batch runs and comparisons outside the converter | Yes to both: the converter itself stays one file in, one out | The entry is there for every task; the look writes nothing |
| 13 | **Which trust lists are on as delivered?** a) none, and the first signed document offers the system's and the EU's (ADR 10910 as written); b) the EU's lists are on, with a copy shipped in the program | **b** | With none on, a good signature is shown as *not confirmed* until somebody agrees to a list |

## Decided as proposed, unless you say otherwise

| | proposed |
|---|---|
| Letters alone (Z, H, K …) as keys | stay on, with one switch; Ctrl+Z and the other usual keys work beside them |
| Ctrl+D and Ctrl+Shift+D | become *Details* and *Delete pages*; attaching keeps its menu entry |
| A letter the font lacks | taken from another font only after the person has seen it, each time |
| First change in a signed file | one line says what it costs, and the work goes on; asked only where the signer forbade it |
| Redaction | a black fill of one colour may be drawn after the content is gone; no words on it |
| Sums in forms | written by us only in the few forms every reader knows |
| Changing a word in a scan's picture | not built before stage 11, and asked again then |
| **The signature layer** ([design](../products/signature-layer.md)) | on as delivered; quiet when nothing changed; *View > Signature Layer* turns it off |
| A frame that only looks like a signature | told once, in calm grey, after a round has measured how often it comes up on real files |
| A signed document that asks for full screen | does not get it by its own wish; a person always can |
| Adobe's trust list | left out until somebody asks Adobe |
| Word files out of a PDF | not made; tables and text first |
| Flowing text on the screen | built; it writes no page |
| Agents (your word of 2026-12-28, stage A) | one door for all, off: reading first, then suggestions you accept, one step of undo for a task. Outside agents join by MCP; an optional panel of ours uses the same door with no more rights, and can also start an agent you have installed, such as `claude -p` |
| Agents in the smaller plan | not in it; reading would add 5 rounds, suggesting 5 more, the panel 11 more |
| May an app start your `claude -p` on a Claude plan? | Anthropic's pages do not say; asked before it is shipped, by you or with your leave |
| Companies | may fix our settings, not take a document's restrictions out of the reader's hands |
| Last files | remembered only after a yes |
| Rights services | not supported, and said by name |
| Fields of one name, when files are joined | renamed, and said; refusing stays as an option |
| A damaged file whose page order had to be guessed | *repair* writes it and says so; the other verbs refuse |
| `quorra <verb>` as the one name for all tools | yes; the present names stay |
| Silent printing on Linux and macOS (A1762: later) | in stage 12 |
| The C interface for others | a guide and a version; no promise that it never changes |
| Comments through a shared folder | last, if anybody asks |

PDF/A Parts 1 and 3 are not asked: you answered in A17 and A60.
