# 8639 — What an invisible container holds is not drawn

Session 3055. Status: **accepted**. Context: `xfa_hsbc_closure`, generated once its BMP logo decoded
(ADR 8637), drew its French and English texts over each other. Its template holds both in subforms,
`text_en` stated `presence="invisible"` and an `initialize` script that swaps them by language; the
layout read each node's own `presence` alone, so `text_en`'s visible draws were drawn. Code:
`crates/xfa-form/src/layout.rs` (`open`).

## What XFA says

XFA 3.3 page 68, under "Explicitly Concealing Containers": "When an outer container contains inner
containers, and the outer container has a presence value that restricts its behavior, the inner
containers inherit the outer container's restricted behavior regardless of their presence values."
Page 732's table gives `invisible` its behaviour: the object takes part in layout and is not drawn.
`hidden` and `inactive` already kept a container's whole subtree out of layout.

## Decision

A node is drawn where its own `presence` is `visible` and its parent's node is drawn. The space is
unchanged: an invisible container's contents are laid out as before, which is what "takes part in
layout" requires. Scripts still do not run at the reader's default level, so the template's stated
presence is what the page shows (`doc/todo/78` section 5).

## Consequences

`what_an_invisible_container_holds_is_not_drawn` (xfa-form). `xfa_hsbc_closure` shows the French
form its template states; any document whose drawn page changed is the census's to say.
