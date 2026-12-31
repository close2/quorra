# 10974 — A copy with a password is saved from the window

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3461. Clauses: ISO 32000-2 §7.6.4, §7.6.5. Keys in square brackets are rows of `doc/products/selling-features-sources.md`. Points 1 to 3 are built by ADRs 11370, 11372, 11373 and 11375; point 4 by ADRs 11543 to 11546, the writer and the command line, and 11547 to 11550, the windows.

## Context

**In the products.** Protect: a password to open, one for permissions with a list of what is allowed, and a security message to confirm [A-password].
With certificates, a list of people instead. It goes wrong when the password is lost.

**In ours.** Opening asks for a password (`crates/viewer-host/src/password.rs:5`) and takes certificates by the host. Writing under AES with 256 bits
is there by command line, passwords handed over as descriptors (`crates/quorra-transform/src/bin/quorra-transform.rs:263`).

## Decision

Yes to the first password, in one dialogue.

1. **File > Save a copy with a password…**: twice the password, a button that shows it, and a sentence: **Nobody can open this copy without it. We
   cannot either.** The strength is said in time to guess, not in colours.
2. **Save a copy without a password** for a file one has opened with it.
3. The password for permissions is not offered as protection. Under **More** it can be set, with the sentence that a reader may ignore it, as ours
   does when its owner says so.
4. For certificates: choose the people from files; the copy opens for each and for oneself, which is ticked.

**Beneath the window.** §7.6.4 revision 6 is written already; §7.6.5 is read, writing it is new.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** One round for passwords, two for certificates.

**In charge.** This ADR for the window; ADR 11063 for the command line and for how a password is asked for. The place is *File*, beside the other ways
to save a copy.

## Not chosen

- Older kinds of encryption for old readers.
- Keeping passwords for the person: the system's key store does it, asked by the person.
