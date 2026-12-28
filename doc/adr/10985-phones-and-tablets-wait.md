# 10985 — Phones and tablets wait

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3461. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Acrobat, Foxit, Xodo, PDF Expert and others have programs for phones, often in the dearer edition [A-versions, F-price, O-expert,
O-xodo]. They sell reading, filling, signing with a finger, scanning with the camera.

**In ours.** None. The core is without a window and has a C interface (`crates/viewer-ffi/`).

## Decision

**Not now.** Both systems open PDFs by themselves, and well enough that a review sends owners of a Mac and a phone to what is there [R-pcworld]. A
phone program is a second product: another way of touching everything, two shops with rules, another sandbox. What we would bring, fidelity and
lockdown, weighs least where the system locks away each program already.

**What would reopen it**: the desktop's features above are there, and people ask to go on reading on a tablet, which is nearer to a desktop than a
phone is. A tablet with pen and comments would be first.

**Beneath the window.** The confinement by workers does not carry over: iOS lets a program start none.

**Scope.** None of `CLAUDE.md` needs to change: it names no device.

**Size.** Not sized; tens of rounds.

## Not chosen

- A reader in a browser as a substitute: it would be a server, or the whole program sent to each visitor.
