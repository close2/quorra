// What a button of the tools shows: the library's picture, with words beside it or beneath it.

using System;
using System.Collections.Generic;
using System.Linq;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;

namespace Quorra.App;

/// <summary>The faces of the buttons.</summary>
internal static class Faces
{
    /// <summary>The side of a picture in the row, in a menu's button and beside words.</summary>
    internal const double Small = 20;

    // The side of one over its words.
    private const double Large = 32;

    // The words of the ribbon, the smallest Windows' guide allows; they grow with the system's own setting.
    private const double WordsSize = 12;

    /// <summary>A picture in a square of <paramref name="side"/>, in the ink of the button it stands in,
    /// which follows every theme and high contrast; the square alone where there is none.</summary>
    internal static FrameworkElement Picture(string data, double side = Small) => data.Length == 0
        ? new Border { Width = side, Height = side }
        : new PathIcon
        {
            Data = (Geometry)XamlBindingHelper.ConvertValue(typeof(Geometry), data),
            Width = side,
            Height = side,
        };

    /// <summary>A small picture with <paramref name="words"/> beside it.</summary>
    internal static StackPanel Beside(string data, string words, bool small = false)
    {
        var face = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        face.Children.Add(Picture(data));
        var said = new TextBlock { Text = words, VerticalAlignment = VerticalAlignment.Center };
        if (small)
        {
            said.FontSize = WordsSize;
        }
        face.Children.Add(said);
        return face;
    }

    /// <summary>A large picture over <paramref name="lines"/>.</summary>
    internal static StackPanel Over(string data, string lines)
    {
        var face = new StackPanel { Spacing = 2 };
        face.Children.Add(Picture(data, Large));
        face.Children.Add(Words(lines));
        return face;
    }

    /// <summary>Words of the ribbon, in the middle of what they stand under.</summary>
    internal static TextBlock Words(string words) => new()
    {
        Text = words,
        FontSize = WordsSize,
        TextAlignment = TextAlignment.Center,
        HorizontalAlignment = HorizontalAlignment.Center,
        VerticalAlignment = VerticalAlignment.Center,
    };

    /// <summary>The buttons of <paramref name="card"/> show every word, on as many lines as they need: WinUI cuts
    /// the words of a dialogue's button at its edge. The three stand as high as the highest.</summary>
    internal static ContentDialog WithWholeWords(ContentDialog card)
    {
        var buttons = new List<Button>();
        void Find()
        {
            if (buttons.Count > 0)
            {
                return;
            }
            Each(card, one =>
            {
                if (one is Button { Name: "PrimaryButton" or "SecondaryButton" or "CloseButton" } button)
                {
                    buttons.Add(button);
                }
            });
            if (buttons.Count == 0)
            {
                return;
            }
            var words = (DataTemplate)XamlReader.Load(
                "<DataTemplate xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\">"
                + "<TextBlock Text=\"{Binding}\" TextWrapping=\"Wrap\" TextAlignment=\"Center\" /></DataTemplate>");
            foreach (Button button in buttons)
            {
                button.ContentTemplate = words;
                button.SizeChanged += (_, _) => Level(buttons);
                // One that says something else by now can need another height at the same width.
                button.RegisterPropertyChangedCallback(ContentControl.ContentProperty, (_, _) => Level(buttons));
            }
            Level(buttons);
        }
        // The buttons are there with the dialogue's first layout, which comes before or after it is said to be open.
        card.LayoutUpdated += (_, _) => Find();
        card.Opened += (_, _) => Find();
        return card;
    }

    // Each of the buttons as high as the highest has to be for its words at the width it has. A dialogue gives its
    // buttons their height before their width is settled, and does not always ask again: the height is worked out
    // from the width here, whenever that changes.
    private static void Level(IReadOnlyList<Button> buttons)
    {
        double high = buttons.Max(HighFor);
        foreach (Button button in buttons.Where(button => Math.Abs(button.MinHeight - high) > 0.5))
        {
            button.MinHeight = high;
        }
    }

    // How high the button has to be for its words at its width; WinUI's own least height where it has none yet.
    private static double HighFor(Button button)
    {
        const double Least = 32;
        double beside = button.Padding.Left + button.Padding.Right + button.BorderThickness.Left + button.BorderThickness.Right;
        double room = button.ActualWidth - beside;
        if (button.Content is not string { Length: > 0 } said || button.Visibility != Visibility.Visible || room <= 0)
        {
            return Least;
        }
        var words = new TextBlock
        {
            Text = said,
            TextWrapping = TextWrapping.Wrap,
            FontFamily = button.FontFamily,
            FontSize = button.FontSize,
            FontWeight = button.FontWeight,
        };
        words.Measure(new Windows.Foundation.Size(room, double.PositiveInfinity));
        double over = button.Padding.Top + button.Padding.Bottom + button.BorderThickness.Top + button.BorderThickness.Bottom;
        return Math.Max(Least, Math.Ceiling(words.DesiredSize.Height + over));
    }

    // Everything drawn in what stands under `root`.
    private static void Each(DependencyObject root, Action<DependencyObject> with)
    {
        for (int at = 0; at < VisualTreeHelper.GetChildrenCount(root); at++)
        {
            DependencyObject one = VisualTreeHelper.GetChild(root, at);
            with(one);
            Each(one, with);
        }
    }

    /// <summary>The picture in the face of <paramref name="button"/>, or nothing where it has words alone.</summary>
    internal static FrameworkElement? PictureOf(ButtonBase button) => button.Content switch
    {
        Panel face => face.Children[0] as FrameworkElement,
        IconElement icon => icon,
        _ => null,
    };

    /// <summary>Every tip in sight in the window of <paramref name="shown"/> put away. A tip that came with
    /// the keyboard stays until the keyboard goes, over whatever a person asks for next.</summary>
    internal static void PutTipsAway(FrameworkElement shown)
    {
        if (shown.XamlRoot is null)
        {
            return;
        }
        foreach (Popup popup in VisualTreeHelper.GetOpenPopupsForXamlRoot(shown.XamlRoot))
        {
            if (popup.Child is ToolTip tip)
            {
                tip.IsOpen = false;
            }
        }
    }

    /// <summary>Whether <paramref name="one"/> is one of <paramref name="rooms"/> or stands in one.</summary>
    internal static bool IsWithin(DependencyObject? one, params DependencyObject?[] rooms)
    {
        while (one is not null && Array.IndexOf(rooms, one) < 0)
        {
            one = VisualTreeHelper.GetParent(one);
        }
        return one is not null;
    }

    /// <summary>A button of the ribbon: no edge and no ground of its own until it is pointed at, pressed
    /// or on, since fifty edges side by side are what one would see first.</summary>
    internal static T Flat<T>(T button)
        where T : ButtonBase
    {
        button.Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent);
        button.BorderThickness = new Thickness(0);
        button.Padding = new Thickness(6, 2, 6, 2);
        button.MinWidth = 0;
        button.MinHeight = 0;
        // A press with the mouse leaves the keyboard with the page; Tab still reaches the button.
        button.AllowFocusOnInteraction = false;
        return button;
    }
}
