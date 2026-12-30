// A list as the library asks it (ADR 11389), and the two dialogues with one answer: the ticks of Save a Clean
// Copy… and the states of Earlier States… (ADRs 11330 and 11332). The two whose rows hold as they are changed
// are Settings.cs'. Their words, and what an answer means, are the library's.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>What a row is, as the library numbers it.</summary>
/// <param name="Kind">A QUORRA_LISTED_*.</param>
/// <param name="Page">The page it stands on.</param>
/// <param name="Further">Whether it is out of sight until the person asks for more.</param>
/// <param name="Held">1 where it is ticked or on, or the place of the word that stands.</param>
/// <param name="Words">How many words it chooses from.</param>
internal readonly record struct Listed(uint Kind, int Page, bool Further, int Held, int Words);

/// <summary>A row of a list with one answer.</summary>
/// <param name="Title">Its name.</param>
/// <param name="Sentence">The sentence under it.</param>
/// <param name="Is">What it is.</param>
internal sealed record ListedRow(string Title, string Sentence, Listed Is);

/// <summary>A list as it was asked, which knows the document it was asked of.</summary>
internal sealed unsafe class AskedList : IDisposable
{
    private nint list;

    internal AskedList(nint list) => this.list = list;

    internal string Title => Read(Native.QUORRA_LIST_TITLE);

    /// <summary>The sentences over the list, one on a line.</summary>
    internal string About => Read(Native.QUORRA_LIST_ABOUT);

    /// <summary>What the button says that takes the answer.</summary>
    internal string Go => Read(Native.QUORRA_LIST_GO);

    internal int Count => checked((int)Native.quorra_list_len(list));

    internal nint Handle => list;

    /// <summary>The rows, as a dialogue with one answer shows them.</summary>
    internal IReadOnlyList<ListedRow> Rows() => Enumerable.Range(0, Count)
        .Select(row => new ListedRow(Read(Native.QUORRA_LIST_ROW, row), Read(Native.QUORRA_LIST_ROW_SENTENCE, row), Row(row)))
        .ToList();

    internal Listed Row(int row)
    {
        uint kind = 0;
        nuint page = 0, held = 0, words = 0;
        byte further = 0;
        Library.Check("quorra_list_row",
            Native.quorra_list_row(list, checked((nuint)row), &kind, &page, &further, &held, &words));
        return new Listed(kind, checked((int)page), further != 0, checked((int)held), checked((int)words));
    }

    /// <summary>The words of <paramref name="part"/>, a QUORRA_LIST_*, of a row or of the whole.</summary>
    internal string Read(uint part, int row = 0) => Library.ReadText("quorra_list_text",
        (into, cap, needed) => Native.quorra_list_text(list, part, checked((nuint)row), into, cap, needed));

    /// <summary>The names of the pages.</summary>
    internal IReadOnlyList<string> Pages()
    {
        var pages = new List<string>();
        while (Library.ReadTextUntilTheEnd("quorra_list_text", (into, cap, needed) => Native.quorra_list_text(
            list, Native.QUORRA_LIST_PAGE, (nuint)pages.Count, into, cap, needed)) is string page)
        {
            pages.Add(page);
        }
        return pages;
    }

    /// <summary>One of the words the row chooses from.</summary>
    internal string Word(int row, int word) => Library.ReadText("quorra_list_word",
        (into, cap, needed) => Native.quorra_list_word(list, checked((nuint)row), checked((nuint)word), into, cap, needed));

    /// <summary>Where the button of QUORRA_LIST_LEADS leads, an act and a page.</summary>
    internal (uint Act, int Page) Leads()
    {
        uint act = 0;
        nuint page = 0;
        Library.Check("quorra_list_leads", Native.quorra_list_leads(list, &act, &page));
        return (act, checked((int)page));
    }

    public void Dispose()
    {
        Native.quorra_list_free(list);
        list = 0;
    }
}

internal sealed unsafe partial class QuorraWindow
{
    /// <summary>The list that <paramref name="act"/> asks for, to be disposed of.</summary>
    internal AskedList ListOf(uint act)
    {
        nint list = 0;
        Library.Check("quorra_window_list_read", Native.quorra_window_list_read(handle, act, &list));
        return new AskedList(list);
    }

    /// <summary>The list was answered: a tick for each row, or the row chosen. What is next to do comes
    /// back, a QUORRA_ACT_*.</summary>
    internal uint Answered(AskedList list, IReadOnlyList<bool> ticks, int row)
    {
        uint act = 0;
        byte[] ticked = ticks.Select(tick => tick ? (byte)1 : (byte)0).ToArray();
        fixed (byte* from = ticked)
        {
            Library.Check("quorra_window_list_answer", Native.quorra_window_list_answer(handle, list.Handle,
                from, (nuint)ticked.Length, checked((nuint)row), &act));
        }
        return act;
    }
}

/// <summary>The dialogue itself.</summary>
internal static class ListDialogue
{
    // The most room the states take before they scroll.
    private const double Tallest = 320;

    /// <summary>Shows <paramref name="asked"/> over <paramref name="root"/> and answers which rows are ticked and
    /// which is chosen, or null where it was dismissed.</summary>
    internal static async Task<(IReadOnlyList<bool> Ticks, int Row)?> Ask(XamlRoot root, AskedList asked)
    {
        var column = new StackPanel { Spacing = 12 };
        column.Children.Add(Words(asked.About));
        var ticks = new List<CheckBox>();
        var states = new ListView
        {
            SelectionMode = ListViewSelectionMode.Single,
            IsItemClickEnabled = false,
            MaxHeight = Tallest,
        };
        foreach (ListedRow row in asked.Rows())
        {
            if (row.Is.Kind == Native.QUORRA_LISTED_TICK)
            {
                var tick = new CheckBox { Content = Row(row), IsChecked = row.Is.Held != 0 };
                Say(tick, row);
                ticks.Add(tick);
                column.Children.Add(tick);
            }
            else
            {
                var state = new ListViewItem { Content = Row(row), Padding = new Thickness(12, 6, 12, 6) };
                Say(state, row);
                states.Items.Add(state);
            }
        }
        var card = new ContentDialog
        {
            XamlRoot = root,
            Title = asked.Title,
            PrimaryButtonText = asked.Go,
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Primary,
        };
        bool chosen = false;
        if (ticks.Count == 0)
        {
            states.SelectedIndex = 0;
            AutomationProperties.SetName(states, asked.Title);
            // Two clicks open what they are on, as in any list of files.
            states.DoubleTapped += (_, _) =>
            {
                chosen = true;
                card.Hide();
            };
            // The list scrolls by itself; a scroll view around it would give it all the room it asks for.
            column.Children.Add(states);
            card.Content = column;
        }
        else
        {
            card.Content = new ScrollViewer { Content = column, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled };
        }
        card.Opened += (_, _) =>
        {
            Control first = ticks.Count > 0 ? ticks[0] : states;
            first.Focus(FocusState.Programmatic);
        };
        ContentDialogResult result = await card.ShowAsync();
        if (result != ContentDialogResult.Primary && !chosen)
        {
            return null;
        }
        return (ticks.ConvertAll(tick => tick.IsChecked == true), Math.Max(0, states.SelectedIndex));
    }

    private static StackPanel Row(ListedRow row)
    {
        var words = new StackPanel { Spacing = 2 };
        TextBlock title = Words(row.Title);
        title.FontWeight = Microsoft.UI.Text.FontWeights.SemiBold;
        words.Children.Add(title);
        words.Children.Add(Words(row.Sentence));
        return words;
    }

    // A row whose content is made of parts has no name of its own for a screen reader.
    private static void Say(DependencyObject control, ListedRow row)
    {
        AutomationProperties.SetName(control, row.Title);
        AutomationProperties.SetHelpText(control, row.Sentence);
    }

    private static TextBlock Words(string text) => new() { Text = text, TextWrapping = TextWrapping.Wrap };
}
