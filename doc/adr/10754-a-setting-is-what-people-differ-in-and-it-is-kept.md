# 10754 — A setting is what people differ in, and it is kept

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3458. Reopens ADR 4191's "nothing written to disk" together with ADR 10988; touches ADRs 1145, 2120, 4141, 4991.

## Context

**Elsewhere.** Foxit has about 33 pages of settings, PDF-XChange 34, Power PDF 17; Okular 7, Preview 4; SumatraPDF ten options and a text file; Papers
and the browsers' viewers none ([`menus-compared.md`](../products/menus-compared.md)).

**How it goes wrong.** Nobody finds the one switch among thirty pages; pages exist to turn off what the maker put in (messages, offers). 

**Better in a specialised tool.** SumatraPDF: a file one can read, copy to another machine and mend with an editor.

**Ours.** Three settings in a dialogue: name on comments, memory for pictures, language typed in forms (`crates/viewer-host/src/preferences.rs`). They
are gone when the window closes. About twenty more exist only as words on the command line. The ten questions about what a document may do are asked
for one document at a time.

## Decision

1. **A thing becomes a setting only if people truly differ in it, for good, and the program cannot know.** The whole list is in the maps: *Opening and
   View; Comments and Forms; What a Document May Do; Signatures; Keys and Row; Language and Memory*. Six pages of about four lines.
2. **What is not a setting**: what a tool does (on its bar, and the last look comes back, 10831); what is measured (threads, cache, graphics,
   smoothing); messages and offers, because there are none; how a panel looked (it stays as it was left).
3. **They are kept**, as ADR 10988 has it, in one readable file. It is read **after page one is on the screen**, save for the few things page one
   needs: the window's size, the page colours, the layout, and with them a level the person has changed. Principle 2 forbids reading configuration on the launch path, so those wait for a
   measurement and an answer; until then page one is drawn as delivered.
4. **A change holds at once**, is seen at once, and has no *Apply*. *As Delivered* stands on each page.
5. **What a document may do** has two places and one meaning: the setting is for all documents, the entry in *Document* for this one, and the nearer
   one wins. The four levels stay (Off, On, Ask, Warn), and Off always switches a document's restriction off.
6. **A company's setting shows as such** (10988) and says who set it.

**Systems.** Place: *File ▸ Preferences…* on Windows, *Settings ▸ Configure Quorra…* on KDE, application menu on macOS, main menu on GNOME; Ctrl+, or
⌘, everywhere. The file lies where each system keeps settings.

**Beneath.** `viewer_host::policy` already holds nearly all of these values. **Size:** 2 rounds with 10988.

**Scope.** No sentence of `doc/scope-ratifications.md`. Principle 2 of `CLAUDE.md`: "no configuration or recent-file scanning" on the launch path;
point 3 keeps to it and asks for one small exception.

**Left to the owner.** May one file of a few hundred bytes be read before page one, if a measurement shows what it costs? Without it a dark page
flashes white first.

**In charge.** This ADR for what is a setting and where it stands. ADR 10988 has the files it is kept in and what a company can fix; ADR 11050 is
about tasks, not about the program.

## Not chosen

*A setting for everything*: each doubles what must be tested and explained. *None at all*, as the browsers: the name on comments and the trust in
signatures are not ours to choose. *Advanced* as a page: KDE's guidance warns of the word, and people open it first.
