# 10838 — An attached file can be opened, changed and put back, and says what it is

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §7.11.3, §7.11.4, §12.5.6.15, §14.13.

## Context

**Elsewhere.** Acrobat: *Edit > More > Attach file*, a pane, *Edit description* by a right click; a file on a page as a pin [A-attach]. Opening one
goes through the system after a warning. Whether a changed one comes back: *not found*.

**How it goes wrong.** A person opens the attached table, changes it, saves, and it was a copy in a temporary place. The PDF still holds the old one.

**Better in a specialised tool.** Mail programs lost this fight long ago; compressed archives do it: *the file was changed, put it back?*

**Ours.** Attach to the document or a page, take off, save out (`crates/viewer-host/src/attaching.rs`, `crates/pdf-model/src/view/attachments.rs:24`,
`:75`); an attached PDF opens in a tab. The Files panel lists them. The core writes a description if it is given one; the windows give none, and no
type, *because guessing the type would be writing what the person did not say* (`attaching.rs`, `into_command`).

## Decision

1. **Open, change, put back** with 10812's watched copy: the row says *open in LibreOffice*, and after a save there *changed · Put back · Leave*. It
   is not put back unasked, because a program's autosave is not a decision.
2. **Description and name** are fields in the row, as in 10837. The type is a third, filled in pale from the file's ending and written only when the
   person keeps it: so the rule in `attaching.rs` stands.
3. **Dates and size** are written with the file, as the clause has them.
4. **An associated file** (§14.13) says what it is *for* the document (source, data, …). Its row shows that; it is changed only in *more*, as invoices
   with data inside depend on it, and a warning says so.
5. **Drag** a file onto the panel attaches; drag a row out saves. Several at once.

**Systems.** As 10812.

**Beneath.** One more edit, *replace what it holds*. **Size:** 1 round after 10812.

**Scope.** In scope: files attached are the user's edit already.

**Left to the owner.** Nothing.

## Not chosen

*Handing over attached programs*: the list of endings that are never handed on stands (`crates/viewer-host/src/policy/launched.rs:49`). *A portfolio's
own designs*: another subject.
