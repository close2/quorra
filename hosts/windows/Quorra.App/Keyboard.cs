// The keyboard given to a control that may not be laid out yet.

using System;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;

namespace Quorra.App;

/// <summary>Gives the keyboard away.</summary>
internal static class Keyboard
{
    /// <summary>The keyboard to <paramref name="to"/>. WinUI refuses one that was put up a moment ago and is not
    /// laid out: it is asked again as the window is, until a person has put the keyboard elsewhere.</summary>
    internal static void Give(Control to, FocusState how, Action<string, Action> guard)
    {
        to.UpdateLayout();
        if (to.Focus(how))
        {
            return;
        }
        if (to.XamlRoot is not XamlRoot root)
        {
            // Not in the window at all yet.
            void Come(object sender, RoutedEventArgs e)
            {
                to.Loaded -= Come;
                guard("the keyboard given", () => Give(to, how, guard));
            }
            to.Loaded += Come;
            return;
        }
        object? had = FocusManager.GetFocusedElement(root);
        void Again(object? sender, object e) => guard("the keyboard given", () =>
        {
            if (!ReferenceEquals(FocusManager.GetFocusedElement(root), had) || to.Focus(how))
            {
                to.LayoutUpdated -= Again;
            }
        });
        to.LayoutUpdated += Again;
    }
}
