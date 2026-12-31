# 11420 — A password crosses the C interface line by line and is wiped

Status: accepted, 2026-12-30. Follows [11375](11375-one-dialogue-asks-for-a-password-in-every-window.md) for the window behind the C interface, and [11419](11419-the-settings-cross-the-c-interface-as-the-list-they-are.md) for the shape.
Code: `viewer_ffi::window::lists`, `hosts/windows/Quorra.App/Lists.cs`, `Secrets.cs`, `hosts/windows/Quorra.Interop/WipedText.cs`.

## Decision

*Save a Copy with a Password…* is a list like the others: four lines, a tick that shows them, *More*, and four ticks behind it. Two calls are new.

- `quorra_list_type` says **what stands in one line**, after every key. The list holds it, prints none of it, and wipes it when another word takes its place and when it is freed.
- `quorra_list_judged` answers **the sentence under the lines and whether the button takes them**. A caller judges nothing itself; an answer that is not good is refused if it is given all the same.

The answer is then the one there was, and leads to the place of the copy. *Save a Copy without a Password…* reads the same list, which has sentences and no rows: what it means is read **before** the place is asked for, as in the other windows, and not beside a dialogue of the system that covers it.

## Where a typed password is, in Windows

| place | what is done |
|---|---|
| the line itself | WinUI's `PasswordBox`: it copies nothing, so nothing reaches the clipboard or its history; it is emptied as the dialogue closes |
| the way to the library | .NET's own marshaller puts a short string on the stack, which is in every report of a crash, and gives a longer one back unwiped. `WipedText` uses memory of its own and wipes it after the call. It serves all four functions that may carry a password, and `header_and_interop_agree` holds them to it |
| the library | `Secret`, wiped as it goes; the test looks for the word in everything that was said and printed |
| .NET's and WinUI's own strings | they cannot be wiped. Before the first such line is shown the window asks Windows to leave the heap out of reports about it (`WerSetFlags`) |
| the list of what is not saved | nothing: a copy is no change to the document |

## What it costs

Two functions and two acts, 45 and 46; no structure changes. *Without a password* had asked for the place at once with the act of a plain copy, which a caller of that act no longer meets.

`quorra_window_save_copy` takes NULL for a dialogue closed without a place, so that the password of a copy nobody made does not stay until the next one.
