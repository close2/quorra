# 7253 — A script's launch and submit are the link's and the submit-form action's requests

Session 2881. Status: **accepted**, built in `crates/pdf-script/src/engine/requests.rs` (`app.launchURL`,
`this.getURL`, `this.submitForm`), `crates/pdf-model/src/view/script_model.rs` (`ScriptEdit::Launch`,
`ScriptEdit::Submit`), `crates/pdf-model/src/view/script_requests.rs` (`ScriptRequest`, `MAX_SCRIPT_REQUESTS`,
`ViewState::take_script_requests`), `crates/pdf-script/src/wire.rs` (version 16, edit tags 17 and 18) and
`crates/viewer-core/src/viewer/scripts.rs` (`carry_out_script_requests`). Context: review 2316 finding R06;
`doc/questions/A193` answers 4 and 7; RFC 0008 sections 4.3 and 4.4; ADRs 1062, 1155, 1291, 1591, 1934, 2738.

## What the owner answered, and what was refused

A193's answer 4: "`app.launchURL` and `this.submitForm` through the existing link and submission policies, a script
raising the question a link raises and never more". RFC 0008 section 4.3's table already said so; the code refused
both at every level, because no request crossed from a script to a host. Now one does.

## The route

The engine records the call as a `ScriptEdit`, as `Bookmark.execute()` does (ADR 1934): the worker opens nothing and
sends nothing, and what leaves it is data. The view state holds each as a `ScriptRequest`, at most four before a host
takes them (a click raises one; a script asking for a fifth is said and not carried). After every command, and before
a closing document goes, the viewer raises each as the event the action it stands for raises: `Event::OpenUri` for a
URL, and for a submission `interact::submitted` — the composition a widget's §12.7.6.2 action has, its XFA
`preSubmit`/`postSubmit` included — then `Event::Submit`. Each is said first ("a script of the document asks…"), since
the person clicked nothing. Every host then decides it by the level it already applies to a link or a submission; no
host changes. `quorra-confined` keeps scripts pinned `off` (A193 answer 1), so nothing reaches its link card from a
script.

## The arguments, from Adobe's reference at `ab3b42a7`

- `launchURL(cURL, bNewFrame)`: `bNewFrame` carries nothing — a window of the browser is the browser's.
- `getURL(cURL, bAppend)`: the reference has `bAppend` count as false without the Web Capture plug-in, which this
  processor lacks, so it is the "open a web page" its page likens it to: the same request as `launchURL`.
- Both: the reference runs `file` and `javascript` URLs only in a privileged context; none is privileged here (RFC
  0008 section 4.3), so they are refused by name. That is "never more".
- `submitForm`: the format by the reference's priority (`cSubmitAs`, `bPDF`, `bXML`, `bFDF`) onto Table 240's bits 3,
  6 and 9; `bEmpty`, `bGet`, `bAnnotations`, `bIncrChanges`, `bCanonical`, `bExclNonUserAnnots`, `bExclFKey`,
  `bEmbedForm` onto bits 2, 4, 8, 7, 10, 11, 12, 14; `aFields` onto `/Fields` by name with Include/Exclude clear;
  `cCharset` onto `/CharSet`. Two choices: `bXML` is XFDF, the one XML format an action states; `cSubmitAs` is matched
  without regard to case. `XDP`, `XML` and `XFD` are packagings no submit-form action states, so they are refused by
  name; the arguments Table 239 has no entry for (`cPassword`, `oJavaScript`, `bInclNMKey`, `aPackets`, `oXML`,
  `cPermID`, `cInstID`, `cUsageRights`) are said and not carried.

## Cost

The script wire's version moves to 16. A `print` row of RFC 0008's table is unchanged: printing stays Tier 2 (Q1157).
