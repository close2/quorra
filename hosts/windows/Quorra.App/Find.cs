// The find bar (ADR 11172): the words, the next and the previous place, and the library's sentence
// for how many there are and which one is marked. The search is quorra_window_find's, the same the
// other windows make; F3 and its Shift reach it through the library's keys.

using System;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using VirtualKey = Windows.System.VirtualKey;

namespace Quorra.App;

/// <summary>The bar over the page that a person types what to look for into.</summary>
internal sealed class FindBar
{
    private readonly Grid bar;
    private readonly TextBox words;
    private readonly TextBlock standing;
    private readonly Func<QuorraWindow?> window;
    private readonly Action<string, Action<QuorraWindow>> commit;
    private readonly Action leave;

    /// <summary>The bar, whose <paramref name="leave"/> gives the page the keyboard again.</summary>
    internal FindBar(Grid bar, TextBox words, TextBlock standing, Button previous, Button next, Button close,
        Func<QuorraWindow?> window, Action<string, Action<QuorraWindow>> commit, Action leave)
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
            commit("the find bar opened", open => open.FindWords(words.Text));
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
        FrameworkElementAutomationPeer.CreatePeerForElement(standing)
            ?.RaiseAutomationEvent(AutomationEvents.LiveRegionChanged);
    }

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
