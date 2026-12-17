# 8272 — A keypad key is its main keyboard's twin

Session 3008. Status: **accepted**, built in `crates/viewer-gtk/src/host/input.rs` (`key_pressed`). Context: ADRs 0526,
4139. Answers review 2393's H09 (its non-Latin half was ADR 4139's). Test: `viewer-gtk`
`host::tests::a_keypad_key_is_its_main_keyboards_twin`.

## Decision

GDK reports the keypad's own keysyms (`KP_Add`, and with Num Lock off `KP_Home`, `KP_Left`, `KP_Page_Up`), where Qt
reports the main key with `KeypadModifier` and winit the character. Each keypad keysym whose main-keyboard twin the
table binds is mapped to that twin's key; one whose twin binds nothing (`KP_Insert`, `KP_Delete`, `KP_Begin`) stays
unbound with it.
