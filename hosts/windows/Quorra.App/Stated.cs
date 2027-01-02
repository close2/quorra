// What the command line states, over what the person keeps in their settings file (ADR 11275): the words
// are the library's, and this window tells its own two, the probe's and the documents, from them.

using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;

namespace Quorra.App;

/// <summary>A command line, read.</summary>
/// <param name="Settings">What is kept and stated.</param>
/// <param name="Paths">The documents, in order.</param>
/// <param name="Probed">Whether the window says what it does as it goes (ADR 2436).</param>
/// <param name="Errand">The word of the errand that is done with the first document, or null.</param>
/// <param name="Besides">The words that are neither a document nor an errand.</param>
/// <param name="Refused">The sentence about the first word that was not taken, or null.</param>
internal sealed partial record Stated(QuorraSettings Settings, IReadOnlyList<string> Paths, bool Probed, string? Errand,
    IReadOnlyList<string> Besides, string? Refused)
{
    /// <summary>The word that asks for the list of the settings instead of a window.</summary>
    internal const string ListWord = "--settings";

    // Asked before the file is read, since it says not to read it.
    private const string AsDelivered = "--as-delivered";

    // The words of the other windows that have the documents read by confined workers (ADR 11810).
    private const string ConfinedWord = "--confined";
    private const string NoMachineFonts = "--no-machine-fonts";

    // ATTACH_PARENT_PROCESS.
    private const uint WhoeverStartedThis = uint.MaxValue;

    /// <summary>The settings file once, and then <paramref name="arguments"/>.</summary>
    internal static Stated Read(IReadOnlyList<string> arguments)
    {
        QuorraSettings settings = QuorraSettings.Kept(arguments.Contains(AsDelivered));
        var paths = new List<string>();
        bool probed = false;
        string? errand = null;
        string? refused = null;
        var besides = new List<string>();
        for (int at = 0; at < arguments.Count; at++)
        {
            string argument = arguments[at];
            if (!argument.StartsWith("--", StringComparison.Ordinal))
            {
                paths.Add(argument);
            }
            else if (argument == ErrandTable.CommandWord)
            {
                at++;
                errand = at < arguments.Count ? arguments[at] : string.Empty;
            }
            else if (argument == WindowProbe.Word)
            {
                probed = true;
                besides.Add(argument);
            }
            else if (argument is ConfinedWord or NoMachineFonts)
            {
                besides.Add(argument);
            }
            else
            {
                (int used, string? why) = settings.Take(argument, at + 1 < arguments.Count ? arguments[at + 1] : null);
                refused ??= why;
                // The word after it was its value.
                used = Math.Max(used, 1);
                besides.AddRange(arguments.Skip(at).Take(used));
                at += used - 1;
            }
        }
        bool confined = besides.Contains(ConfinedWord);
        bool machineFonts = !besides.Contains(NoMachineFonts);
        if (confined)
        {
            settings.Confined(machineFonts);
        }
        else if (!machineFonts)
        {
            refused ??= $"{NoMachineFonts} is about the workers that {ConfinedWord} starts";
        }
        return new Stated(settings, paths, probed, errand, besides, refused);
    }

    /// <summary>Each setting, its value and where that is from, on the terminal this was
    /// started from. What the program ends with: nought where they were listed.</summary>
    internal static int PrintTheList(IReadOnlyList<string> arguments)
    {
        // A program with a window has no terminal of its own; output already sent to a file or a pipe stays
        // there, and without either the words go nowhere.
        _ = AttachConsole(WhoeverStartedThis);
        try
        {
            string? refusal = Library.Refusal();
            if (refusal is not null)
            {
                Console.Error.WriteLine(refusal);
                return 1;
            }
            Stated stated = Read(arguments);
            using QuorraSettings settings = stated.Settings;
            if (stated.Refused is string refused)
            {
                Console.Error.WriteLine(refused);
                return 1;
            }
            Console.Out.WriteLine((settings.List() ?? "No settings file is read.").TrimEnd());
            return 0;
        }
        catch (QuorraException failed)
        {
            Console.Error.WriteLine(failed.Message);
            return 1;
        }
    }

    [LibraryImport("kernel32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool AttachConsole(uint process);
}
