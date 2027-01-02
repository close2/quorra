# 11053 — An archive is made in three steps, and a refusal is a question

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3462. Carried out by ADRs 11666, 11667, 11697 and, in the Windows window, 11725.
Clauses: ISO 19005-2 section 6.6.4; ISO 19005-4 section 6.7.3.
Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** Acrobat: *Use print production > Preflight*, a tree of profiles, *Analyze* or *Analyze and fix*; it warns that a fixup changes the
document for good, and reports in a tree [adobe-pre] [a-correct]. pdfaPilot puts it as *PDF/A in one click* and gives return codes and reasons to
scripts [pilot-toc] [pp-switch]. LibreOffice has one box in its export dialogue, for Parts 1, 2 and 3 [lo-params]. PDF Tools names the workflow by
the target [pdftools-conv].

**How it goes wrong.** Ghostscript, by default, keeps the mark that says *this is PDF/A* where a feature made the file not conform [gs-vector]; run here
without the definition file its manual asks for, it wrote such a file, with six rules broken. A person sees *conversion failed* and a rule's number.

**Better in a specialised tool.** pdfaPilot, for the breadth of its settings. None found lets a person answer the one thing that stands in the way.

**Ours.** A target and a profile, chosen by key, then the conversion; a refusal is a list of sentences (`crates/viewer-host/src/archiving.rs:223`, `:425`).
Every place that can refuse is known with the answers it admits (`--remedy-sites`).

## Decision

*Document > Make an archive copy…* opens three steps in one dialogue; Enter goes through all three with what was chosen last.

1. **For what?** Three choices in words: *so that it looks the same in fifty years* (2b), *and its text can be found* (2u), *and it can be read aloud* (2a).
   Part 4 and its two variants under *More*. A target the document cannot reach is shown grey with the reason.
2. **What may be lost?** The profiles, each with one sentence from its file. *No loss at all*, *as shown*, *whatever it takes* first; the rest under
   *More*.
3. **What will be lost**: the conversion runs into memory now, with a stop, and this step is its result: *2 fonts replaced · 1 film becomes its
   picture · 3 comments become part of the page.* A click on a line shows the page (ADR 11054). *Save* writes the file.
4. **Where the profile refuses, step 3 asks instead**: the problem in a sentence, and the answers this place admits, each with what it costs.
   An answer runs it again and is kept for this document, or, if ticked, as a profile of the person's own.
5. **Command line**: exactly this is `archive --to 2u --profile as-shown`; the answers of point 4 are written as a `--config` file, and *Copy as a
   command* gives both.

Better than theirs, because the loss is known before the file exists, and a refusal has a way on in the same place.

**Systems.** GTK, Qt and WinUI have the dialogue today and gain a step. The confined window has no dialogues and keeps `--archive`.

**Beneath.** `crates/pdf-archive-convert` as it is: profiles, remedies, report. The host writes a configuration. No new mitigation.

**Scope.** None. The converter's principles hold: a profile is a list of problems and answers, and nothing is written but the archive itself.

**Size.** 3 rounds.

**Left to the owner.** Nothing.

## Not chosen

- *One button that chooses everything*: it is what Enter does here, with the losses still shown.
- *Offering departures from the standard*: such a file is no archive; that stays the command line's.
