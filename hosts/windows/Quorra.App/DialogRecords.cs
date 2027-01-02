// Owned copies of the dialogue records: their strings cannot outlive quorra_owed on the C side.
using System;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>A script's alert or response, copied before its owed batch is freed.</summary>
internal sealed record ScriptQuestion(uint Kind, uint Icon, uint Buttons, uint Dismissed,
    bool Password, string Message, string? Title, string Default, string? Label);

/// <summary>The print the library let through: the pages, and whether the document holds the quality down.</summary>
internal sealed record PrintGrant(nuint Pages, bool Degraded, bool ScalingHeld);

internal sealed unsafe partial class QuorraWindow
{
    private static ScriptQuestion ReadScript(nint owed, nuint at)
    {
        uint kind = 0, icon = 0, buttons = 0, dismissed = 0;
        byte password = 0;
        Library.Check("quorra_owed_script_question",
            Native.quorra_owed_script_question(owed, at, &kind, &icon, &buttons, &dismissed, &password));
        string? Text(uint part) => Library.ReadTextOrNone("quorra_owed_script_text",
            (into, cap, needed) => Native.quorra_owed_script_text(owed, at, part, into, cap, needed));
        return new ScriptQuestion(kind, icon, buttons, dismissed, password != 0,
            Text(Native.QUORRA_SCRIPT_TEXT_MESSAGE) ?? string.Empty,
            Text(Native.QUORRA_SCRIPT_TEXT_TITLE),
            kind == Native.QUORRA_SCRIPT_QUESTION_RESPONSE
                ? Text(Native.QUORRA_SCRIPT_TEXT_DEFAULT) ?? string.Empty : string.Empty,
            kind == Native.QUORRA_SCRIPT_QUESTION_RESPONSE ? Text(Native.QUORRA_SCRIPT_TEXT_LABEL) : null);
    }

    private static PrintGrant ReadPrint(nint owed, nuint at)
    {
        nuint pages = 0;
        byte degraded = 0;
        Library.Check("quorra_owed_print", Native.quorra_owed_print(owed, at, &pages, &degraded));
        byte held = 0;
        uint scaling = 0;
        Library.Check("quorra_owed_print_scaling", Native.quorra_owed_print_scaling(owed, at, &held, &scaling));
        return new PrintGrant(pages, degraded != 0, held != 0);
    }

    /// <summary>A script answer carrying the actual pressed button or typed response.</summary>
    internal void AnswerScript(ulong document, uint how, uint button, string? text) =>
        Library.CheckStillThere("quorra_window_answer_script",
            Native.quorra_window_answer_script(handle, document, how, button, text));
}
