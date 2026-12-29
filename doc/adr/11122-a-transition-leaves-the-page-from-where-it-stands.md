# 11122 — A transition leaves the page from where the window shows it

Session 3466. Status: **accepted**. Context: ISO 32000-2 §12.4.4.1; ADR 1865 (a face stands at the
settled page's whole pixel); the window drive's step 83, which photographs a transition.

The toolkit windows keep the page on the screen as the face a transition moves from, with the place
it stood at when its frame was asked for. A window that grows round a page whose size does not change
moves the page and asks for no frame. Presenting does exactly that to a page as wide as the window:
the header and the status line go, and the page stands lower. The transition then drew the page being
left at its old place, so it jumped by half the chrome's height as the effect began.

**The place is read again before each command that may turn the page**, while the page is still the
one on the screen. It is one geometry query for a command a person sends. Reading it after the turn is
too late: the page has gone, or in a continuous layout has moved with it.
