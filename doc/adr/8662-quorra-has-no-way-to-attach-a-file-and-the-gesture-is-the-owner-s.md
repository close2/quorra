# 8662 — `quorra` has no way to attach a file, and the gesture is the owner's

Session 3058. Status: **accepted** (the statement; the gesture, `doc/questions/A2558`, is built by ADR 8887 in session 3086). Finding 2473-W04. Context: ADR 4147; ADR 4141; ADR 0814; review 2392-Q08.

Re-read: the three `Does::Files` entries have no chord by ADR 4147's own reason, and `grep -rn 'Edit::Attach\|AttachHome' crates/viewer-ui/src`
finds nothing outside the confined worker's decode. `quorra` therefore cannot attach or detach, and, unlike Preferences, says nothing.
The Preferences sentence is printed by a `WindowAct` a key reaches, and these commands have no key, so a sentence cannot be added without
the gesture it would be reached by. That gesture (a chord and a typed-path line, or none) is a behaviour decision about the default
window's input, so it is asked (Q2558) and not taken. What this round changed is the statement: `menu.rs`'s module comment says that `quorra`
reaches none of the three and why.
