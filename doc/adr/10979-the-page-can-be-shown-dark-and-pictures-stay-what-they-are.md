# 10979 — The page can be shown dark, and pictures stay what they are

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Night, paper or a colour of one's own behind the text, in the View menu [W-night, F-manual p. 73, K-book, S-new]. It goes wrong
when photographs become negatives, and when a mark in yellow vanishes.

**In special tools.** Okular offers several ways: inverting, paper colour, dark and light, black and white [K-book].

**In ours.** Pages are always drawn as specified; the window's own colours follow the system.

## Decision

Yes: a white page in a dark room hurts, and it takes little.

1. **View > Page colours**: as printed, dark, sepia, with a key that goes from one to the next.
2. Dark turns lightness round and keeps the hue, so red stays red. **Pictures are left as they are**; a page that is one picture is turned whole,
   because it is a scan of text.
3. It is a way of looking: printing, saving, copying a picture and comparing use the page as specified, and the bar says **Colours changed** while it
   is on.
4. It can follow the system's dark setting if the person says so.

**By system.** Dark settings of the system are known by each toolkit.

**Beneath the window.** One step over the finished page in `quorra-draw`, with a mask of where pictures are from the display list. The oracle never
sees it. No clause: the standard defines the page, and this is what a person does with it, a documented choice.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** Two rounds, both backends.

## Not chosen

- Changing colours in the display list: every blend and group would come out differently.
- Following the system without being asked: a page should look as its producer said until somebody wants otherwise.
