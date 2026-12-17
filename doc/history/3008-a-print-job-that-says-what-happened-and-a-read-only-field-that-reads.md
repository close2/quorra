# 3008 — A print job that says what happened, and a read-only field that reads

An audit round, lane 6: queue Q045 (review 2393, H01, H02, H04, H06, H09, H10, H11). All seven still held on main
(H09's non-Latin half was ADR 4139's) and are fixed.

- **H01, H02** (ADR 8269): one `Ending` cell the print operation's closures share. A refused file destination
  (Table 22 bit 12) is what the job ends on instead of "printing cancelled"; a page that cannot be drawn, painted or
  answered stops the job before its deferred sheet is finished, so nothing blank is spooled, and the job ends on
  "printing stopped and nothing was sent: <reason>". Both GTK windows. Tests `host::printing::ending_tests::*`.
- **H04** (ADR 8270): an assistive technology's refused click, an action not carried out and a field with no control
  are said through the status line in both GTK windows. Test `access::tests::an_action_not_carried_out_is_said_by_name`.
- **H06** (ADR 8271): `viewer_host::shown_in_a_question` writes a document's URI or name through `untrusted::said`,
  uncut, inside a first-strong isolate, in the link and remote-document questions. Tests `viewer-host` `link_question`.
- **H09** (ADR 8272): keypad keysyms map to their main-keyboard twins. Test
  `host::tests::a_keypad_key_is_its_main_keyboards_twin`.
- **H10** (ADR 8273): §12.7.4.1 Table 227 bit 1 forbids the change and asks for no answer to a click, not a dimmed
  control: every control takes no pointer, text controls are not editable
  and stay focusable, a selection is put back, and `ReadOnly`/`Required` reach GTK's accessibility tree. Tests
  `controls::read_only::*`.
- **H11** (ADR 8274): Table 295's `/D` is bounded to the monitor (65 536 without one) at the fractional scale, and a
  bounded window is resizable whatever `/R` says. `pdf_model`'s `media/screen.rs` is unchanged: the model keeps the
  document's value. Tests `host::media_window::tests::*`.
- Ledger: §7.6.4.2, §12.6.4.8, §12.7.3, §13.2.2 `implemented`, unchanged.

**Gates.** `final.sh` on the final source (stamps equal at start and end), -p set viewer-accessibility, viewer-confined,
viewer-device, viewer-ffi, viewer-gtk, viewer-host, viewer-qt, viewer-ui: fmt 0, clippy 0, bins 0, windows 0, nextest
0 (1559 passed, 9 skipped; audit-diff: failed 0, expected 0), doc 0, fuzz 0. conf 100: this paragraph's placeholder
alone (558 of 559 passed); conformance rerun on it: exit 0, 559 passed.

H10 was read against Table 227 bit 1 whole (§12.7.4.1, not the §12.7.3.1 the brief named): its second sentence asks
that widgets not respond to clicks, so the control also takes no pointer (ADR 8273). Re-read whole and stamped,
unchanged: the form walk's stages 2 and 4, the signature walk's 3, the text walk's 3.

**Left.** H04's AccessKit live announcement (`viewer-accessibility`, both toolkits); viewer-qt's twins of H02, H04
and H10; Q044's low findings S04 to S07.
