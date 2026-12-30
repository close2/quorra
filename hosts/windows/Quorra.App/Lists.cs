// The two dialogues that are a list: the ticks of Save a Clean Copy… and the states of Earlier States…
// (ADRs 11330, 11332 and 11389). Their words, and what an answer means, are the library's.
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

/// <summary>A row of such a list.</summary>
/// <param name="Title">Its name.</param>
/// <param name="Sentence">The sentence under it.</param>
/// <param name="Ticked">Whether it starts ticked, or null in a list one row is chosen from.</param>
internal sealed record ListedRow(string Title, string Sentence, bool? Ticked);

/// <summary>A list as it was asked, which knows the document it was asked of.</summary>
internal sealed unsafe class AskedList : IDisposable
{
    private nint list;

    internal AskedList(nint list)
    {
        this.list = list;
        Title = Read(Native.QUORRA_LIST_TITLE, 0);
        About = Read(Native.QUORRA_LIST_ABOUT, 0);
        Go = Read(Native.QUORRA_LIST_GO, 0);
        var rows = new List<ListedRow>();
        for (nuint row = 0; row < Native.quorra_list_len(list); row++)
        {
            byte isTick = 0, ticked = 0;
            Library.Check("quorra_list_tick", Native.quorra_list_tick(list, row, &isTick, &ticked));
            rows.Add(new ListedRow(Read(Native.QUORRA_LIST_ROW, row), Read(Native.QUORRA_LIST_ROW_SENTENCE, row),
                isTick == 0 ? null : ticked != 0));
        }
        Rows = rows;
    }

    internal string Title { get; }

    /// <summary>The sentences over the list, one on a line.</summary>
    internal string About { get; }

    /// <summary>What the button says that takes the answer.</summary>
    internal string Go { get; }

    internal IReadOnlyList<ListedRow> Rows { get; }

    internal nint Handle => list;

    public void Dispose()
    {
        Native.quorra_list_free(list);
        list = 0;
    }

    private string Read(uint part, nuint row) => Library.ReadText("quorra_list_text",
        (into, cap, needed) => Native.quorra_list_text(list, part, row, into, cap, needed));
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
        foreach (ListedRow row in asked.Rows)
        {
            if (row.Ticked is bool ticked)
            {
                var tick = new CheckBox { Content = Row(row), IsChecked = ticked };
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
