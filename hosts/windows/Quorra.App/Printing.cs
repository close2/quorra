// Print…: the printer, the pages, the copies and the sides asked for in a dialogue of this window, and the job
// made of them by the library (ADRs 11757, 11758, 11803 and 11804). Whether the document may be printed, and what the paper would
// leave out, the library has asked before it owes the PRINT record. What is printed is the document as it stands
// here, read again in a worker of its own, so nothing on this page is drawn for the paper.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Threading.Tasks;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>What the dialogue opens with.</summary>
/// <param name="At">The page on the screen, from one.</param>
/// <param name="Copies">The copies the document asks for, 0 for no number.</param>
/// <param name="Sides">The sides it asks for, a QUORRA_DUPLEX_*.</param>
/// <param name="Scaling">The scaling it asks for, a QUORRA_PRINT_SCALING_*.</param>
/// <param name="Pages">The pages it asks for, empty for all.</param>
internal sealed record PrintWishes(int At, uint Copies, uint Sides, uint Scaling, string Pages);

/// <summary>What a person chose.</summary>
/// <param name="Printer">The printer, by Windows' name for it.</param>
/// <param name="Pages">The pages, as 1-3,7.</param>
/// <param name="Copies">How many copies.</param>
/// <param name="Sides">A QUORRA_DUPLEX_*.</param>
/// <param name="Scale">How large each page is, by quorra_print_job_set_scale's word.</param>
internal sealed record PrintChoice(string Printer, string Pages, uint Copies, uint Sides, string Scale);

/// <summary>How a print came out.</summary>
/// <param name="Status">A QUORRA_PRINT_*.</param>
/// <param name="Report">What the job said, a line each.</param>
internal sealed record PrintOutcome(int Status, IReadOnlyList<string> Report)
{
    /// <summary>Whether a printer has it.</summary>
    internal bool Sent => Status is Native.QUORRA_PRINT_PRINTED or Native.QUORRA_PRINT_WARNED
        or Native.QUORRA_PRINT_STILL_QUEUED;

    /// <summary>Why <paramref name="printer"/> has nothing, and what a person can do about it. A job's own last
    /// line is for somebody who looks for the fault: it names the calls that failed.</summary>
    internal string WhyNot(string printer) => Status switch
    {
        Native.QUORRA_PRINT_UNSENT =>
            $"{printer} did not take the document. The printer may be switched off or out of reach, or it may no longer be there. Look for it in Windows' settings, and print again.",
        Native.QUORRA_PRINT_SPOOL_TOO_LARGE =>
            "The print is larger than what is sent to a printer in one piece. Print fewer pages at a time.",
        Native.QUORRA_PRINT_RESTRICTED =>
            "Your settings hold it back: the document does not allow a print, or the paper would leave something out.",
        Native.QUORRA_PRINT_UNOPENED => "The document could not be read again for the print.",
        Native.QUORRA_PRINT_REFUSED => "The paper would leave out something that the screen shows.",
        _ => "The print could not be made.",
    };

    /// <summary>What the job itself said of it: a job that stops says so last.</summary>
    internal string Detail => Report.Count > 0 ? Report[^1] : $"the print ended with {Status}";
}

internal sealed unsafe partial class QuorraWindow
{
    /// <summary>What a print dialogue over the document in front opens with.</summary>
    internal PrintWishes PrintWishes()
    {
        nuint at = 0;
        uint copies = 0, sides = 0, scaling = 0;
        string pages = Library.ReadText("quorra_window_print_wishes", (into, cap, needed) =>
        {
            nuint seen = 0;
            uint many = 0, sided = 0, scaled = 0;
            int status = Native.quorra_window_print_wishes(handle, &seen, &many, &sided, &scaled, into, cap, needed);
            (at, copies, sides, scaling) = (seen, many, sided, scaled);
            return status;
        });
        return new PrintWishes(checked((int)at), copies, sides, scaling, pages);
    }

    /// <summary>The document the print that was let through is of, or null where the window said why it cannot be
    /// handed over.</summary>
    internal PrintDocument? PrintDocument()
    {
        nint made = 0;
        int status = Native.quorra_window_print_document(handle, &made);
        if (status is Native.QUORRA_UNREADABLE or Native.QUORRA_NO_ANSWER)
        {
            return null;
        }
        Library.Check("quorra_window_print_document", status);
        return new PrintDocument(made);
    }
}

/// <summary>A document held for its print, apart from its window. Its work is for another thread than the
/// window's.</summary>
internal sealed unsafe class PrintDocument : IDisposable
{
    private nint document;

    internal PrintDocument(nint document) => this.document = document;

    /// <summary>The printers, the default one first; or why Windows does not say.</summary>
    internal static (IReadOnlyList<string> Names, string? Why) Printers()
    {
        int status = 0;
        string text = Library.ReadText("quorra_printers", (into, cap, needed) =>
        {
            int exit = 0;
            int read = Native.quorra_printers(into, cap, needed, &exit);
            status = exit;
            return read;
        });
        return status == Native.QUORRA_PRINT_PRINTED
            ? (text.Split('\n', StringSplitOptions.RemoveEmptyEntries), null)
            : (Array.Empty<string>(), text);
    }

    /// <summary>How many of <paramref name="count"/> pages the words name, 0 where they name none.</summary>
    internal static int PagesNamed(string words, int count)
    {
        nuint named = 0;
        Library.Check("quorra_print_pages_named",
            Native.quorra_print_pages_named(words, checked((nuint)count), &named));
        return checked((int)named);
    }

    /// <summary>The document printed as chosen. <paramref name="ask"/> puts the job's one question, its first line
    /// and the rest, and answers once a person has.</summary>
    internal PrintOutcome Print(PrintChoice chosen, Func<string, string, bool> ask)
    {
        nint made = 0;
        Library.Check("quorra_print_document_job", Native.quorra_print_document_job(document, &made));
        nint job = made;
        try
        {
            Library.Check("quorra_print_job_set_printer", Native.quorra_print_job_set_printer(job, chosen.Printer));
            Library.Check("quorra_print_job_set_pages", Native.quorra_print_job_set_pages(job, chosen.Pages));
            Library.Check("quorra_print_job_set_copies", Native.quorra_print_job_set_copies(job, chosen.Copies));
            Library.Check("quorra_print_job_set_duplex", Native.quorra_print_job_set_duplex(job, chosen.Sides));
            Library.Check("quorra_print_job_set_scale", Native.quorra_print_job_set_scale(job, chosen.Scale));
            int exit = 0;
            Library.Check("quorra_print_job_prepare", Native.quorra_print_job_prepare(job, &exit));
            uint stage = 0;
            Library.Check("quorra_print_job_progress", Native.quorra_print_job_progress(job, &stage));
            if (stage == Native.QUORRA_PRINT_STAGE_ASKING)
            {
                bool yes = ask(
                    Library.ReadText("quorra_print_job_question",
                        (into, cap, needed) => Native.quorra_print_job_question(job, into, cap, needed)),
                    Library.ReadText("quorra_print_job_question_detail",
                        (into, cap, needed) => Native.quorra_print_job_question_detail(job, into, cap, needed)));
                Library.Check("quorra_print_job_answer", Native.quorra_print_job_answer(job, yes, &exit));
                Library.Check("quorra_print_job_progress", Native.quorra_print_job_progress(job, &stage));
            }
            if (stage == Native.QUORRA_PRINT_STAGE_READY)
            {
                Library.Check("quorra_print_job_deliver", Native.quorra_print_job_deliver(job, &exit));
            }
            string report = Library.ReadText("quorra_print_job_report",
                (into, cap, needed) => Native.quorra_print_job_report(job, into, cap, needed));
            return new PrintOutcome(exit, report.Split('\n', StringSplitOptions.RemoveEmptyEntries));
        }
        finally
        {
            Native.quorra_print_job_free(job);
        }
    }

    public void Dispose()
    {
        Native.quorra_print_document_free(document);
        document = 0;
    }
}

/// <summary>The dialogue. Everything in it is reached with the keyboard and has a name, and it scrolls where the
/// window or the text leaves it no room.</summary>
internal sealed class PrintDialogue
{
    // Windows' own print dialogues take no more.
    private const int MostCopies = 9999;

    private readonly int count;
    private readonly ContentDialog card;
    private readonly ComboBox printers = new()
    {
        Header = "Printer",
        PlaceholderText = "Looking for printers…",
        HorizontalAlignment = HorizontalAlignment.Stretch,
        IsEnabled = false,
    };
    private readonly TextBlock noPrinter = Words(string.Empty);
    private readonly RadioButtons which = new() { Header = "Pages" };
    private readonly TextBox pages = new()
    {
        Header = "These pages",
        PlaceholderText = "1-3, 7",
        IsSpellCheckEnabled = false,
        HorizontalAlignment = HorizontalAlignment.Stretch,
    };
    private readonly TextBlock counted = Words(string.Empty);
    private readonly NumberBox copies = new()
    {
        Header = "Copies",
        Minimum = 1,
        Maximum = MostCopies,
        SpinButtonPlacementMode = NumberBoxSpinButtonPlacementMode.Inline,
        HorizontalAlignment = HorizontalAlignment.Left,
    };
    private readonly ComboBox sides = new() { Header = "Sides", HorizontalAlignment = HorizontalAlignment.Stretch };
    private readonly List<uint> sided = new();

    // In the order and the words of the other windows' dialogues, each with the job's word for it.
    private static readonly (string Word, string Shown)[] Scales =
    [
        ("actual", "Actual size"),
        ("shrink", "Shrink to fit"),
        ("fit", "Fit to page"),
    ];
    private readonly ComboBox scale = new() { Header = "Size on the paper", HorizontalAlignment = HorizontalAlignment.Stretch };
    private readonly int at;

    private PrintDialogue(XamlRoot root, PrintGrant grant, PrintWishes wishes)
    {
        count = checked((int)grant.Pages);
        at = Math.Clamp(wishes.At, 1, Math.Max(1, count));
        which.Items.Add(count == 1 ? "The one page" : $"All {count} pages");
        which.Items.Add($"Page {at}, the one on the screen");
        which.Items.Add("Some pages");
        which.SelectedIndex = wishes.Pages.Length > 0 ? 2 : 0;
        pages.Text = wishes.Pages;
        copies.Value = Math.Clamp(wishes.Copies, 1, MostCopies);
        // Left to the printer only where the document states nothing, as its own word would stand otherwise.
        if (wishes.Sides == Native.QUORRA_DUPLEX_INHERIT)
        {
            Side(Native.QUORRA_DUPLEX_INHERIT, "As the printer is set");
        }
        Side(Native.QUORRA_DUPLEX_SIMPLEX, "One side");
        Side(Native.QUORRA_DUPLEX_FLIP_LONG_EDGE, "Both sides, turned on the long edge");
        Side(Native.QUORRA_DUPLEX_FLIP_SHORT_EDGE, "Both sides, turned on the short edge");
        sides.SelectedIndex = Math.Max(0, sided.IndexOf(wishes.Sides));
        foreach ((_, string shown) in Scales)
        {
            scale.Items.Add(shown);
        }
        // §12.2's Table 147: /PrintScaling None is no scaling, and AppDefault is this program's own.
        scale.SelectedIndex = wishes.Scaling == Native.QUORRA_PRINT_SCALING_NONE ? 0 : 1;
        scale.IsEnabled = !grant.ScalingHeld;
        // The group of the three is named for a screen reader as its heading is for the eye.
        AutomationProperties.SetName(which, "Pages");
        AutomationProperties.SetName(copies, "Copies");
        Name(printers, "PrintPrinter");
        Name(which, "PrintWhich");
        Name(pages, "PrintPages");
        Name(copies, "PrintCopies");
        Name(sides, "PrintSides");
        Name(scale, "PrintScale");
        Name(counted, "PrintCounted");
        Name(noPrinter, "PrintNoPrinter");
        AutomationProperties.SetLiveSetting(counted, AutomationLiveSetting.Polite);
        AutomationProperties.SetLiveSetting(noPrinter, AutomationLiveSetting.Assertive);
        noPrinter.Visibility = Visibility.Collapsed;
        var column = new StackPanel { Spacing = 12 };
        if (grant.Degraded)
        {
            column.Children.Add(Words("The document allows a print of low quality only, and that is what the paper gets."));
        }
        foreach (UIElement part in new UIElement[] { printers, noPrinter, which, pages, counted, copies, sides, scale })
        {
            column.Children.Add(part);
        }
        if (grant.ScalingHeld)
        {
            column.Children.Add(Words("The document sets the size on the paper, and your settings hold to it."));
        }
        card = new ContentDialog
        {
            XamlRoot = root,
            Title = "Print",
            Content = new ScrollViewer
            {
                Content = column,
                // Room for the scroll bar and for the frame the keyboard has here.
                Margin = new Thickness(-8, -4, 0, -4),
                Padding = new Thickness(8, 4, 16, 4),
                HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
            },
            PrimaryButtonText = "Print",
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Primary,
        };
        printers.SelectionChanged += (_, _) => Stands();
        which.SelectionChanged += (_, _) => Stands();
        pages.TextChanged += (_, _) => Stands();
        copies.ValueChanged += (_, _) => Stands();
        Stands();
    }

    /// <summary>What a person chose, or null where the dialogue was put away.</summary>
    internal static async Task<PrintChoice?> Ask(XamlRoot root, PrintGrant grant, PrintWishes wishes)
    {
        var up = new PrintDialogue(root, grant, wishes);
        // The dialogue is there at once. A print server that is slow to answer holds the list and nothing else.
        Task looking = up.Look();
        ContentDialogResult result = await Faces.WithWholeWords(up.card).ShowAsync();
        if (looking.IsCompleted)
        {
            await looking;
        }
        return result == ContentDialogResult.Primary ? up.Chosen() : null;
    }

    private async Task Look()
    {
        (IReadOnlyList<string> names, string? why) = await Task.Run(PrintDocument.Printers);
        foreach (string name in names)
        {
            printers.Items.Add(name);
        }
        printers.IsEnabled = names.Count > 0;
        if (names.Count > 0)
        {
            printers.SelectedIndex = 0;
            _ = printers.Focus(FocusState.Programmatic);
            return;
        }
        printers.PlaceholderText = "No printer";
        noPrinter.Text = why is null
            ? "Windows has no printer. One is added in Windows' settings."
            : $"Windows does not say which printers there are: {why}";
        noPrinter.Visibility = Visibility.Visible;
    }

    // What is chosen as it stands: the button that prints is there only for what can be printed.
    private void Stands()
    {
        bool some = which.SelectedIndex == 2;
        pages.Visibility = some ? Visibility.Visible : Visibility.Collapsed;
        counted.Visibility = pages.Visibility;
        int named = PrintDocument.PagesNamed(Typed(), count);
        counted.Text = named switch
        {
            0 => $"Type pages from 1 to {count}, as 1-3, 7.",
            1 => "1 page",
            _ => $"{named} pages",
        };
        if (some && counted.IsLoaded)
        {
            // Large text leaves the line beneath out of sight, and it says why nothing can be printed.
            counted.StartBringIntoView();
        }
        card.IsPrimaryButtonEnabled = printers.SelectedIndex >= 0 && named > 0 && copies.Value is >= 1 and <= MostCopies;
    }

    // All of them are named too: a job told of no pages takes those the document asks for.
    private string Typed() => which.SelectedIndex switch
    {
        0 => $"1-{count}",
        1 => at.ToString(CultureInfo.InvariantCulture),
        _ => pages.Text,
    };

    private PrintChoice? Chosen() => printers.SelectedItem is string printer
        ? new PrintChoice(printer, Typed(), (uint)copies.Value, sided[Math.Max(0, sides.SelectedIndex)],
            Scales[Math.Max(0, scale.SelectedIndex)].Word)
        : null;

    private void Side(uint code, string words)
    {
        sided.Add(code);
        sides.Items.Add(words);
    }

    private static void Name(DependencyObject part, string id) => AutomationProperties.SetAutomationId(part, id);

    private static TextBlock Words(string text) => new() { Text = text, TextWrapping = TextWrapping.Wrap };
}

public sealed partial class MainWindow
{
    // The printer a job is on its way to, and whether the person was told that closing the window ends it.
    private string? printsTo;
    private bool toldOfThePrint;

    // The PRINT record carried out. However it comes out the print is over at the end, and the layers and the tabs are
    // the window's again.
    private async Task Print(QuorraWindow over, PrintGrant grant)
    {
        try
        {
            if (Area.XamlRoot is not XamlRoot root)
            {
                return;
            }
            PrintChoice? chosen = null;
            await dialogs.Alone(async () => chosen = await PrintDialogue.Ask(root, grant, over.PrintWishes()));
            if (chosen is null || !ReferenceEquals(window, over))
            {
                return;
            }
            PrintDocument? held = null;
            Commit("a document to print", open => held = open.PrintDocument());
            if (held is null)
            {
                await ShowACard("Nothing was printed", ReadWords(StatusLine.Text));
                return;
            }
            printsTo = chosen.Printer;
            toldOfThePrint = false;
            Say($"Printing on {chosen.Printer}…");
            PrintOutcome outcome;
            using (held)
            {
                outcome = await Task.Run(() => held.Print(chosen, AskOnThePrint));
            }
            printsTo = null;
            foreach (string line in outcome.Report)
            {
                Library.Keep($"print: {line}");
            }
            if (outcome.Sent)
            {
                Say($"Sent to {chosen.Printer}.");
            }
            else if (outcome.Status is Native.QUORRA_PRINT_CANCELLED)
            {
                Say("Nothing was printed.");
            }
            else
            {
                string why = outcome.WhyNot(chosen.Printer);
                Say($"Nothing was printed: {why}");
                var card = new StackPanel { Spacing = 12 };
                card.Children.Add(ReadWords(why));
                var detail = new Expander
                {
                    Header = "Details",
                    Content = ReadWords(outcome.Detail),
                    HorizontalAlignment = HorizontalAlignment.Stretch,
                };
                AutomationProperties.SetAutomationId(detail, "PrintDetails");
                card.Children.Add(detail);
                await ShowACard("Nothing was printed", new ScrollViewer { Content = card });
            }
        }
        finally
        {
            printsTo = null;
            if (ReferenceEquals(window, over))
            {
                Commit("a print over", open => open.PrintFinished());
                ToThePage();
            }
        }
    }

    // The job's one question, from its thread: put in this window, and waited for there. With the window gone nobody
    // can answer, and that prints nothing.
    private bool AskOnThePrint(string headline, string detail)
    {
        var answered = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        bool put = DispatcherQueue.TryEnqueue(() => Begin("a question about the print", async () =>
        {
            bool yes = false;
            try
            {
                if (Area.XamlRoot is XamlRoot root)
                {
                    var card = new ContentDialog
                    {
                        XamlRoot = root,
                        Title = headline,
                        Content = new ScrollViewer { Content = ReadWords(detail) },
                        PrimaryButtonText = "Print Anyway",
                        CloseButtonText = "Do Not Print",
                        DefaultButton = ContentDialogButton.Close,
                    };
                    await dialogs.Alone(async () =>
                        yes = await Faces.WithWholeWords(card).ShowAsync() == ContentDialogResult.Primary);
                }
            }
            finally
            {
                answered.TrySetResult(yes);
            }
        }));
        return put && answered.Task.GetAwaiter().GetResult();
    }

    // Whether the window stays: a job half sent would be cut off with it. Asked to close a second time it does.
    private bool StaysForThePrint()
    {
        if (printsTo is not string printer || toldOfThePrint)
        {
            return false;
        }
        toldOfThePrint = true;
        Say($"The document is still on its way to {printer}. Closing the window again ends the print.");
        return true;
    }

    private static TextBlock ReadWords(string text) =>
        new() { Text = text, TextWrapping = TextWrapping.Wrap, IsTextSelectionEnabled = true };
}
