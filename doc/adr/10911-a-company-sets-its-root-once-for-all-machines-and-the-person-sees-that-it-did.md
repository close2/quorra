# 10911 — A company sets its root once for all machines, and the person sees that it did

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3460. Clauses: RFC 5280 section 6.1.1.

## Context

**Elsewhere.** Acrobat: registry values, some of them locked; the same as a plist; an address book file put beside the program; a settings file
from a server, accepted only when signed with a certificate named beforehand [A-reg, A-plist, A-plan]. Edge: one policy for the check, none found
for the roots [E-policy].

**How it goes wrong.** The most read question of all found is exactly this [A-forum2], and the answer is a binary file. On a Mac the system's
device management installs a root [Y-mdm], and Acrobat was not found to look there.

**Better in a specialised tool.** The served, signed settings file is the best idea seen: no visit to a machine, and no one in between can change
it.

**Ours.** `--trust-anchors DIR` in whatever starts the program; the interface for hosts has `quorra_trust_anchors`
(`crates/viewer-ffi/src/abi/host.rs:502`).

## Decision

1. **The first way costs the company nothing new**: roots it already gives its machines. With *This computer* set to *company roots only*, those
   the group policy or device management installed count, and the roots that came with the system do not.
2. **A policy file for everything else**, the same names on each system:

| system | where |
|---|---|
| Windows | `Software\Policies\Quorra` for the machine and the person, with an administrative template |
| macOS | managed preferences, by a configuration profile |
| Linux | a file under `/etc/quorra/policies.d/` |

3. **Its keys**: `TrustAnchors` (files or the certificates themselves), `TrustSources` (which of 10910 are on, off, or left to the person),
   `Revocation` (`ask`, `always`, `never`, 10912), `OldAlgorithms`, `TimeStampServer` (10922), `PolicyUrl` with `PolicySigner`, each with *fixed*
   or *proposed*.
4. **A served policy** must be signed with `PolicySigner`, is loaded at most daily, never at the start of the program, and keeps working offline.
5. **The person sees it**: a fixed switch is grey with *Set by your administrator*; the card says *Confirmed by: Example Root, set by your
   company*.
6. **A policy may be stricter than ours, and never quieter**: it cannot hide the line, or that a page was changed.
7. *Copy the settings in force*, for the call to the help desk, names each value and where it came from.

**Beneath.** A reader per system in the host. The confined worker gets anchors as data, as today. **Size:** 3 rounds, one per system.

**Scope.** In scope. CLAUDE.md lets a reader switch off a document's restrictions; a company's rule over its own machines is another matter, and
point 6 is its limit.

**Left to the owner.** Is there to be a company's rule that a person cannot change at all? Proposed: only for trust and time stamps.

## Not chosen

*A directory (LDAP) as a source of trust*: it finds certificates, it does not vouch. *Acrobat's file format.*
