// Things side by side that go on in another line where the room ends, which no panel of WinUI's does for
// things of different widths.

using System;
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
        foreach (UIElement child in Children)
        {
            Size size = child.DesiredSize;
            if (x > 0 && x + size.Width > wide)
            {
                x = 0;
                y += line + Gap;
                line = 0;
            }
            place?.Invoke(child, new Rect(x, y, size.Width, size.Height));
            widest = Math.Max(widest, x + size.Width);
            line = Math.Max(line, size.Height);
            x += size.Width + Gap;
        }
        return new Size(widest, y + line);
    }
}
