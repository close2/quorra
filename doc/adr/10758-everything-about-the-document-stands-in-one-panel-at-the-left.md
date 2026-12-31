# 10758 — Everything about the document stands in one panel at the left

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3458. Follows ADR 10750.
Built by ADR 11250; what each leaves open stands in it.

## Context

**Elsewhere.** One panel at the left with a row of buttons in nearly all; new Acrobat and PDFelement at the right. Contents, thumbnails, comments,
attachments, layers, signatures are the usual six ([`menus-compared.md`](../products/menus-compared.md)).

**How it goes wrong.** New Acrobat has tools at the left, panels at the right and page controls below them, and people ask why what belongs together
lies apart. With both sides open the page is a slit on a small screen.

**Better in a specialised tool.** Not found.

**Ours.** Six panels in one place: Contents, Pages, Layers, Files, Read, About (`crates/viewer-host/src/panel.rs:2254`). Comments, signatures and
links have none.

## Decision

1. **One panel, on the side where reading begins**, because one looks there for what leads into the text, and because a second panel would take the page's width. **Nine lists in a fixed order**: Contents, Pages, Comments (10832), Signatures (10903), Layers, Files, Read, Things (10810),
   About. Links (10818) stands in *Things*, *What I Changed* (10840) in *About*.
2. **A list that would be empty is dimmed and says why** (*No layers in this document*). It keeps its place.
3. **One key opens and shuts it** at the list last used. It does not open by itself, unless the document asks (§7.7.2 `/PageMode`) or a certificate
   signature needs a word, which the line above the page says instead (10759).
4. **The look of a held thing is not a panel** but stands on the bar of its task (10752). So nothing is ever at the right.
5. **A click goes there, and the keyboard stays in the list**; Enter goes there and gives the keyboard to the page.
6. **Its width is kept**; narrower than a hand it folds away, and in a narrow window it lies over the page and goes after a choice.

**Systems.** KDE: may be drawn as a dock, which can be moved. GNOME: the split view that folds. macOS: a sidebar with the list of lists at its top.
Right-to-left languages: the other side.

**Beneath.** Existing panels are described once in `viewer-host`; the new ones come with their rounds. **Size:** 1 round for order, names, dimming and
keys.

**Scope.** None.

**Left to the owner.** Nothing.

## Not chosen

*Two panels*: the page loses. *A choice of side*: a setting for something nobody needs, except where the system offers it by itself.
