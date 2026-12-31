// Things side by side that go on in another line where the room ends, which no panel of WinUI's does for
// things of different widths.

using System;
using System.Collections.Generic;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace Quorra.App;

/// <summary>Things side by side, in as many lines as they need.</summary>
internal sealed partial class WrapLine : Panel
{
    private const double Gap = 4;

    /// <inheritdoc/>
    protected override Size MeasureOverride(Size availableSize)
    {
        foreach (UIElement child in Children)
        {
            child.Measure(new Size(availableSize.Width, double.PositiveInfinity));
        }
        return Laid(availableSize.Width, null);
    }

    /// <inheritdoc/>
    protected override Size ArrangeOverride(Size finalSize)
    {
        Laid(finalSize.Width, (child, at) => child.Arrange(at));
        return finalSize;
    }

    // The lines within `wide`, each thing given its place; how much room they take.
    private Size Laid(double wide, Action<UIElement, Rect>? place)
    {
        double x = 0;
        double y = 0;
        double line = 0;
        double widest = 0;
        var beside = new List<(UIElement Child, double Left)>();
        foreach (UIElement child in Children)
        {
            Size size = child.DesiredSize;
            if (x > 0 && x + size.Width > wide)
            {
                Place(place, beside, y, line);
                beside.Clear();
                x = 0;
                y += line + Gap;
                line = 0;
            }
            beside.Add((child, x));
            widest = Math.Max(widest, x + size.Width);
            line = Math.Max(line, size.Height);
            x += size.Width + Gap;
        }
        Place(place, beside, y, line);
        return new Size(widest, y + line);
    }

    // Each has the height of its line, in which it stands as it is aligned: words in the middle beside buttons.
    private static void Place(Action<UIElement, Rect>? place, List<(UIElement Child, double Left)> beside,
        double top, double line)
    {
        foreach ((UIElement child, double left) in beside)
        {
            place?.Invoke(child, new Rect(left, top, child.DesiredSize.Width, line));
        }
    }
}
