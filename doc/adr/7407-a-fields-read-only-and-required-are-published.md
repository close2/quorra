# 7407 — A field's read-only and required flags are published

Session 2900, an audit round. Status: **accepted**. Row: §12.7.4.1 (`implemented`).
Context: review 2325's Y10, re-confirmed by audit 2481; ADRs 3413 and 4007.

## The finding

`pdf_model::form::FormField` carries Table 227's `read_only` and `required`, already resolved
through scripts. Neither reached `AccessibilityNode` or the AccessKit node. A read-only text field
was announced as editable, and a required field was not announced as required.

## The decision

1. **`viewer_core::FieldFlags { read_only, required }` on `AccessibilityNode`**, filled from the
   field on both routes a widget takes into the tree: a `Form` element's object reference and an
   unreached widget. It is one value and not two more bools, because the node already carries four.
2. **`read_only` is the flag that still binds this reader.** It is false where the reader's level
   for `Operation::ChangeReadOnly` is not `on`, because `ViewState::reaches_read_only` then lets
   the fill through (ADR 4007). A field the reader may fill is not announced as one they cannot.
   `required` restricts the export and not the reader, so it stands as the document states it.
3. **`viewer-accessibility` sets AccessKit's `read_only` and `required`**, which AT-SPI publishes
   as the `read-only` and `required` states, on any control and not only a text field. Table 227's
   flags are common to all field types.
4. **The confined wire carries both** after the control. `Command::Restrict` now republishes
   (ADR 7405), because it changes what point 2 publishes.

## The cost

`viewer-ffi`'s structure answer publishes no control at all, so it does not carry these either.
When the ABI gains the control, the flags go beside it.
