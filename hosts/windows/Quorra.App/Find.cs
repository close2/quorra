// The find bar (ADRs 11172, 11513): the words, the next and the previous place, how strictly the words are read,
// the way to the list, and the library's sentence for how many there are and which one is marked. The search is quorra_window_find's, the same the
// other windows make; F3 and its Shift reach it through the library's keys.

using System;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Quorra.Interop;
using VirtualKey = Windows.System.VirtualKey;

namespace Quorra.App;

/// <summary>The bar over the page that a person types what to look for into.</summary>
internal sealed class FindBar
{
    // How long the number has to stand before a screen reader is told of it: it goes up with every page read.
    private static readonly TimeSpan Rested = TimeSpan.FromMilliseconds(700);

    private readonly Grid bar;
    private readonly TextBox words;
    private readonly TextBlock standing;
    private readonly ToggleButton wholeWords = new();
    private readonly ToggleButton sameCapitals = new();
    private readonly DispatcherQueueTimer rests;
    private readonly Func<QuorraWindow?> window;
    private readonly Action<string, Action<QuorraWindow>> commit;
    private readonly Action leave;

    /// <summary>The bar, whose <paramref name="leave"/> gives the page the keyboard again and whose
    /// <paramref name="list"/> shows every place beside it.</summary>
    internal FindBar(Grid bar, TextBox words, TextBlock standing, Button previous, Button next, Button close,
        Func<QuorraWindow?> window, Action<string, Action<QuorraWindow>> commit,
        Action<string, Action> guard, Action leave, Action list)
    {
        this.bar = bar;
        this.words = words;
        this.standing = standing;
        this.window = window;
        this.commit = commit;
        this.leave = leave;
        words.TextChanged += (_, _) =>
        {
            if (Shown)
            {
                commit("the words to find", open => open.FindWords(words.Text));
            }
        };
        previous.Click += (_, _) => Go(true);
        next.Click += (_, _) => Go(false);
        close.Click += (_, _) => Close();
        wholeWords.Click += (_, _) => Switched();
        sameCapitals.Click += (_, _) => Switched();
        var every = new Button();
        every.Click += (_, _) => list();
        rests = bar.DispatcherQueue.CreateTimer();
        rests.IsRepeating = false;
        rests.Interval = Rested;
        rests.Tick += (_, _) => guard("the number of finds", () => FrameworkElementAutomationPeer
            .CreatePeerForElement(standing)?.RaiseAutomationEvent(AutomationEvents.LiveRegionChanged));
        Says(wholeWords, "FindWholeWords", Native.QUORRA_FIND_BAR_WHOLE_WORDS, Native.QUORRA_FIND_BAR_WHOLE_WORDS_TIP);
        Says(sameCapitals, "FindSameCapitals", Native.QUORRA_FIND_BAR_SAME_CAPITALS,
            Native.QUORRA_FIND_BAR_SAME_CAPITALS_TIP);
        Says(every, "FindList", Native.QUORRA_FIND_BAR_LIST, Native.QUORRA_FIND_BAR_LIST_TIP);
        // In a narrow window and with large text the bar goes on in another line. Tab goes as they stand.
        bar.Children.Clear();
        var line = new WrapLine();
        foreach (UIElement part in new UIElement[]
            { words, previous, next, wholeWords, sameCapitals, every, close, standing })
        {
            line.Children.Add(part);
        }
        bar.Children.Add(line);
        bar.KeyDown += OnKeyDown;
    }

    private bool Shown => bar.Visibility == Visibility.Visible;

    /// <summary>The bar shown with its words ready to be typed over, or with <paramref name="these"/>.</summary>
    internal void Open(string? these = null)
    {
        if (these is not null)
        {
            words.Text = these;
        }
        if (!Shown)
        {
            bar.Visibility = Visibility.Visible;
            commit("the find bar opened", open =>
            {
                FindSwitches now = open.FindSwitches;
                wholeWords.IsChecked = now.WholeWords;
                sameCapitals.IsChecked = now.SameCapitals;
                open.FindWords(words.Text);
            });
        }
        words.Focus(FocusState.Programmatic);
        words.SelectAll();
    }

    /// <summary>The bar put away, the search ended and its marks gone.</summary>
    internal void Close()
    {
        if (!Shown)
        {
            return;
        }
        bar.Visibility = Visibility.Collapsed;
        commit("the find bar closed", open => open.FindStop());
        leave();
    }

    /// <summary>The library's sentence, told to a screen reader where it is another one.</summary>
    internal void Refresh()
    {
        if (!Shown || window() is not QuorraWindow open)
        {
            return;
        }
        string said = open.FindStanding();
        if (standing.Text == said)
        {
            return;
        }
        standing.Text = said;
        rests.Stop();
        rests.Start();
    }

    private static void Says(ButtonBase one, string id, uint name, uint tip)
    {
        one.Content = QuorraWindow.FindBarText(name);
        string does = QuorraWindow.FindBarText(tip);
        ToolTipService.SetToolTip(one, does);
        AutomationProperties.SetHelpText(one, does);
        AutomationProperties.SetAutomationId(one, id);
    }

    private void Switched() => commit("how the words are read", open => open.FindSwitches =
        new FindSwitches(wholeWords.IsChecked == true, sameCapitals.IsChecked == true));

    private void Go(bool backward)
    {
        if (words.Text.Length != 0)
        {
            commit("a search", open => open.Find(words.Text, backward));
        }
    }

    private void OnKeyDown(object sender, KeyRoutedEventArgs e)
    {
        switch (e.Key)
        {
            // Enter on a button of the bar is that button's.
            case VirtualKey.Enter when ReferenceEquals(e.OriginalSource, words):
                e.Handled = true;
                Go(MainWindow.Held(VirtualKey.Shift));
                break;
            case VirtualKey.Escape:
                e.Handled = true;
                Close();
                break;
            default:
                break;
        }
    }
}
