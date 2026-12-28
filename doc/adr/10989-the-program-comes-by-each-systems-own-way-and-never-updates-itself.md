# 10989 — The program comes by each system's own way and never updates itself

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3461. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Installers for one and for a thousand machines, silent, with a serial number or an account; an updater that runs in the
background [A-admin, F-price]. Power PDF delivers its updater switched off and says so as a merit [T-home]. People complain of the size, of updates at
the wrong moment and of cloud programs that come along [R-slow].

**In special tools.** SumatraPDF is a small installer or a program without one [S-new].

**In ours.** Archives for each system, unpacked by hand (`.github/workflows/snapshot.yml`), and an installation for this machine (`tools/batch.sh`).
No package, no entry in a menu of programs made by one.

## Decision

Yes to packages; nothing else decides so early whether anybody tries us.

1. **Linux**: a Flatpak first, then what distributions take. **Windows**: a signed MSIX and an MSI for companies. **macOS**: a signed disk image.
2. One install for one person, without an administrator. No program beside it, no service, no start with the system, no question about being the
   standard program more than once.
3. **No updater.** The system's shop or package tool does it. The window can say that a version is old by its own date, without asking a network.
4. No licence key, no account, no counting of use. If there is ever a price, it is asked for outside the program.
5. The size of the package is written on the page where one gets it.

**By system.** This is all by system. In a Flatpak the workers' own confinement must hold inside another one: to be tried first.

**Beneath the window.** No crate; build work and signing keys.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** Flatpak two, Windows two, macOS two.

**Answered** (`doc/questions/A2948`). No money now. Linux first; Windows when stage 5 is near and the owner has used that window; Apple when there is a Mac (item 4).

## Not chosen

- An updater of our own that is off when delivered.
- One package with all windows: the person wants one.
