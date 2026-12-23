# 9873 — A press an operator names is stated where its loss is taken

Status: accepted, 2026-12-23. Context: ADRs 6973, 9846, 9849. Code: `lib.rs`
(`losses_decided_per_document`), `statement/requirements.rs` (`RequirementStated::press`). Test:
`tests/archive/configured_press.rs`,
`a_press_named_over_state_every_loss_is_stated_on_the_page_with_its_profile`.

## The question

A configuration that names a press takes the loss `press-assumed` at the `DeviceCMYK` rows. Under
`state-every-loss` such a row borrows the overprint row's statement, and only the overprint loss was kept
for the page. The page then left out the larger loss: the colours are read by another press than the one
the window drew through.

## Decision

`press-assumed` is listed beside the borrowed loss, and alone where the overprint loss was not taken. The
entry names the profile and whether the operator's configuration named it or this program ships it.

At part 2 with no output intent of the file's own, the press goes into the output intent. That is not
listed: the decision there takes no loss, and changing it is a question about the output intent's row and
not about the page.
