// What this window does so that a password typed in it stays in it (ADR 11420). WinUI's PasswordBox copies nothing
// to the clipboard, and what is handed to the library is wiped after the call (WipedText.cs). What .NET and
// WinUI hold themselves cannot be wiped: it is kept out of the reports Windows makes of a crash.
using System.Runtime.InteropServices;

namespace Quorra.App;

/// <summary>What is done before the first line for a password is shown.</summary>
internal static partial class Secrets
{
    // WER_FAULT_REPORTING_FLAG_NOHEAP.
    private const uint NoHeap = 1;

    private static bool kept;

    /// <summary>A report of a crash of this program has nothing of its heap in it, from now on.</summary>
    internal static void KeepOutOfReports()
    {
        if (kept)
        {
            return;
        }
        kept = true;
        int refused = WerSetFlags(NoHeap);
        if (refused < 0)
        {
            Library.Keep($"WerSetFlags: 0x{refused:x8}, so a report of a crash may hold what this window held");
        }
    }

    [LibraryImport("kernel32.dll")]
    private static partial int WerSetFlags(uint flags);
}
