// The list of every place of the words in the find bar (ADRs 11481, 11513). What it holds and says is the
// library's; here are WinUI's list, which rows are on the screen, and the keyboard.

using System;
using System.Collections.Generic;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Markup;
using Windows.System;
using DispatcherQueuePriority = Microsoft.UI.Dispatching.DispatcherQueuePriority;

namespace Quorra.App;

/// <summary>The panel of the finds: how many there are, the rows, and what could not be searched.</summary>
internal sealed class FindsPanel
{
    // How far a page of the list is, in finds, and what keeps the parts apart.
    private const int Leap = 8;
    private const double Between = 6;

    private readonly Grid room;
    private readonly Func<QuorraWindow?> window;
    private readonly Action<string, Action> guard;
    private readonly Action<string, Action<QuorraWindow>> commit;
    private readonly Action toTheWords;
    private readonly Action toThePage;

    private readonly TextBlock status;
    private readonly TextBlock lastLine;
    private readonly ListView list = new() { SelectionMode = ListViewSelectionMode.Single };
    private readonly MovingRows rows;

    // The row of the find a person is on, as the library has it.
    private int current = -1;
    // The list is being changed by this window, which is nobody's choice.
    private bool changing;
    // The keyboard is owed to the first row there will be.
    private bool awaited;

    /// <summary>An empty panel in <paramref name="room"/>. Escape in it goes <paramref name="toTheWords"/>, and
    /// Enter <paramref name="toThePage"/>.</summary>
    internal FindsPanel(Grid room, Func<string, Style> look, Func<QuorraWindow?> window,
        Action<string, Action> guard, Action<string, Action<QuorraWindow>> commit, Action toTheWords,
        Action toThePage)
    {
        this.room = room;
        this.window = window;
        this.guard = guard;
        this.commit = commit;
        this.toTheWords = toTheWords;
        this.toThePage = toThePage;
        status = new TextBlock { Style = look("SettingSentence") };
        lastLine = new TextBlock { Style = look("SettingSentence"), Visibility = Visibility.Collapsed };
        rows = new MovingRows(list, "the list of finds");
        AutomationProperties.SetAutomationId(list, "FindRows");
        AutomationProperties.SetName(list, "Finds");
        AutomationProperties.SetAutomationId(status, "FindStatus");
        AutomationProperties.SetAutomationId(lastLine, "FindLastLine");
        Fill();
        TheRows();
    }

    /// <summary>How tall the panel is.</summary>
    internal double Height
    {
        set => room.Height = value;
    }

    internal Visibility Visibility
    {
        set => room.Visibility = value;
    }

    /// <summary>The keyboard into the list, on the find a person is on or the first; into the bar while there is
    /// nothing in it to look for.</summary>
    internal void TakeTheKeyboard() => room.DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low,
        () => guard("the keyboard in the finds", () =>
        {
            if (window()?.Needle().Length is not > 0)
            {
                toTheWords();
            }
            else if (rows.Count > 0)
            {
                // The first row is the name of a page, and its first find is beneath it.
                Reach(current >= 0 ? current : 1);
            }
            else
            {
                awaited = true;
            }
        }));

    /// <summary>The list as the library has it now.</summary>
    internal void Show(QuorraWindow open)
    {
        FindsRead now = open.Finds();
        bool had = Holds();
        bool lost;
        changing = true;
        try
        {
            lost = rows.Take(now.Rows, now.Anew, now.Changes, (item, at) => Paint(open, item, at));
            current = now.Current;
            if (list.SelectedIndex != current)
            {
                list.SelectedIndex = current;
            }
        }
        finally { changing = false; }
        status.Text = now.Status;
        lastLine.Text = now.LastLine;
        lastLine.Visibility = now.LastLine.Length == 0 ? Visibility.Collapsed : Visibility.Visible;
        if (now.Top >= 0 && now.Top < rows.Count)
        {
            list.ScrollIntoView(rows[now.Top]);
        }
        if (rows.Count > 0 && (awaited || (had && lost)))
        {
            awaited = false;
            Reach(current >= 0 ? current : 1);
        }
    }

    /// <summary>The list is no longer seen, so no row of it waits for the keyboard.</summary>
    internal void Leave() => awaited = false;

    // How many above, what could not be searched beneath, and the rows with what the two leave.
    private void Fill()
    {
        room.Padding = new Thickness(12, 0, 4, 8);
        room.RowSpacing = Between;
        room.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        room.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        room.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        Grid.SetRow(list, 1);
        Grid.SetRow(lastLine, 2);
        room.Children.Add(status);
        room.Children.Add(list);
        room.Children.Add(lastLine);
    }

    private void TheRows()
    {
        list.ItemTemplate = (DataTemplate)XamlReader.Load(
            "<DataTemplate xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\"><Grid Padding=\"0,4\" /></DataTemplate>");
        list.ContainerContentChanging += (_, args) => guard("a find shown", () =>
        {
            args.Handled = true;
            if (args.InRecycleQueue)
            {
                (args.ItemContainer.ContentTemplateRoot as Grid)?.Children.Clear();
            }
            else if (window() is QuorraWindow open)
            {
                Paint(open, args.ItemContainer, args.ItemIndex);
            }
        });
        list.SelectionChanged += (_, _) =>
        {
            int row = list.SelectedIndex;
            if (changing || row < 0 || row == current)
            {
                return;
            }
            // Once the list has done with the press: the answer changes the list.
            list.DispatcherQueue.TryEnqueue(() => commit("a find chosen", open => open.ChooseFind(row)));
        };
        list.PreviewKeyDown += (_, e) => e.Handled = Pressed(e.Key);
    }

    // A key in the rows: the library knows which of them are finds, so the arrows are its. Whether it meant
    // something here.
    private bool Pressed(VirtualKey key)
    {
        int by = key switch
        {
            VirtualKey.Down => 1,
            VirtualKey.Up => -1,
            VirtualKey.PageDown => Leap,
            VirtualKey.PageUp => -Leap,
            VirtualKey.Home => -int.MaxValue,
            VirtualKey.End => int.MaxValue,
            _ => 0,
        };
        if (by != 0 || key == VirtualKey.Enter)
        {
            int row = -1;
            commit("the next find", open => row = open.StepFinds(by));
            if (key == VirtualKey.Enter)
            {
                toThePage();
            }
            else
            {
                Reach(row);
            }
            return true;
        }
        if (key == VirtualKey.Escape)
        {
            toTheWords();
            return true;
        }
        return false;
    }

    // The keyboard on a row, once it is in sight.
    private void Reach(int row) => list.DispatcherQueue.TryEnqueue(() => guard("a find reached", () =>
    {
        if (row < 0 || row >= rows.Count)
        {
            return;
        }
        list.ScrollIntoView(rows[row]);
        list.UpdateLayout();
        (list.ContainerFromIndex(row) as Control)?.Focus(FocusState.Keyboard);
    }));

    private void Paint(QuorraWindow open, SelectorItem item, int at)
    {
        if (item.ContentTemplateRoot is not Grid content)
        {
            return;
        }
        content.Children.Clear();
        if (open.FindAt(at) is not FindRead row)
        {
            return;
        }
        item.HorizontalContentAlignment = HorizontalAlignment.Stretch;
        // A page's name is passed over by the keyboard and chosen by nobody.
        item.IsHitTestVisible = !row.Heading;
        item.IsTabStop = !row.Heading;
        AutomationProperties.SetName(item, row.Spoken);
        AutomationProperties.SetHeadingLevel(item,
            row.Heading ? AutomationHeadingLevel.Level3 : AutomationHeadingLevel.None);
        var words = new TextBlock { TextWrapping = TextWrapping.Wrap };
        if (row.Heading)
        {
            words.Text = row.Before;
            words.FontWeight = FontWeights.SemiBold;
        }
        else
        {
            // Bold and underlined, so that no colour has to tell which word it is.
            var found = new Underline();
            found.Inlines.Add(new Run { Text = row.Found, FontWeight = FontWeights.Bold });
            words.Inlines.Add(new Run { Text = row.Before });
            words.Inlines.Add(found);
            words.Inlines.Add(new Run { Text = row.After });
        }
        // The row is heard as one, by its name, so its words are not heard again.
        AutomationProperties.SetAccessibilityView(words, AccessibilityView.Raw);
        content.Children.Add(words);
    }

    private bool Holds() => room.XamlRoot is not null
        && Faces.IsWithin(FocusManager.GetFocusedElement(room.XamlRoot) as DependencyObject, list);
}
