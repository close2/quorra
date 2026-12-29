# 11205 — The list of commands crosses the C interface, and on Windows the plain row has its field too

Status: accepted, 2026-12-29. Builds ADR 10751 (point 1) for the window behind the C interface. Amends ADR
[11188](11188-the-ribbon-is-the-same-table-drawn-large.md) (point 9) for Windows. Context: `doc/questions/A2948`. Code:
`crates/viewer-ffi/src/commands.rs`, `src/abi/command_list.rs`, `hosts/windows/Quorra.App/CommandList.cs`.

## The question

*Find a Command…* finds a command by what a person calls it. In GTK and Qt it is a dialogue, and a field in the ribbon. What is it in the Windows window?

## Decision

1. **The library finds, and answers with rows of the menus' table.** `quorra_commands_find` takes what was typed and gives the commands, the likeliest first;
   where nothing is typed, all of them, and those used last first. For each the line beneath its name: the way to it, or why it can do nothing now.
2. **It looks through every row a Windows menu has**, *Save a Copy…* too, which is that system's alone.
3. **The field stands at the right of both forms.** People on Windows meet such a field at the top of the programs they know, and the menu bar's line above the row leaves the
   row its room. It is the first thing to go where the window is narrow.
4. **Where the field has gone, Alt+Q and the menu show the list over the page with a field of its own.** One list serves both, so both look and answer alike.
5. **The keyboard stays in the field.** The arrows move the choice, Enter does it, Escape goes back to the page. Since the keyboard never enters the list, the window tells a
   screen reader the chosen command and the line beneath it.
6. **A command that can do nothing now is found and says why**, dimmed. Hiding it would tell a person that the program cannot do it.
7. **It works without a document**, where *Open…* is what most would look for.

## What it costs

Six functions and an owned handle. The field takes the room of five buttons from the row, and only where that is free.

## Not chosen

*WinUI's `AutoSuggestBox`*: it closes its list at a choice it cannot take and writes the chosen name into the field. *A dialogue*: it dims the window that the command is about.
