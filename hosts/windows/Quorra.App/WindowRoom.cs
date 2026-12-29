// The size the window comes up at (ADR 11275): as the person left it, or as delivered, held to the screen
// there is now.

using System;
using System.Runtime.InteropServices;
using Microsoft.UI.Windowing;
using Windows.Graphics;

namespace Quorra.App;

/// <summary>The room the window takes on its screen.</summary>
internal static partial class WindowRoom
{
    /// <summary>The inside of the window as delivered, in logical pixels, as the GTK and Qt windows have it.</summary>
    internal const uint DeliveredWidth = 1000;

    /// <summary>The other side of <see cref="DeliveredWidth"/>.</summary>
    internal const uint DeliveredHeight = 1100;

    // The DPI at which a logical pixel is a device pixel.
    private const double Unscaled = 96;

    /// <summary>The scale of the screen <paramref name="window"/> is on, before XAML has laid anything out.</summary>
    internal static double Scale(nint window) => GetDpiForWindow(window) is uint dpi and > 0 ? dpi / Unscaled : 1;

    /// <summary>Gives <paramref name="app"/> the size <paramref name="kept"/>, or the delivered one, and
    /// moves it so that all of it is in sight.</summary>
    internal static void Take(AppWindow app, double scale, (uint Width, uint Height)? kept)
    {
        (uint width, uint height) = kept ?? (DeliveredWidth, DeliveredHeight);
        RectInt32 work = DisplayArea.GetFromWindowId(app.Id, DisplayAreaFallback.Nearest).WorkArea;
        int frameWidth = app.Size.Width - app.ClientSize.Width;
        int frameHeight = app.Size.Height - app.ClientSize.Height;
        app.ResizeClient(new SizeInt32(
            (int)Math.Clamp(Math.Round(width * scale), 1, Math.Max(1, work.Width - frameWidth)),
            (int)Math.Clamp(Math.Round(height * scale), 1, Math.Max(1, work.Height - frameHeight))));
        // Moved last, by the size it then has: Windows places a new window without knowing it.
        int Within(int at, int size, int from, int room) => Math.Max(from, Math.Min(at, from + room - size));
        app.Move(new PointInt32(
            Within(app.Position.X, app.Size.Width, work.X, work.Width),
            Within(app.Position.Y, app.Size.Height, work.Y, work.Height)));
    }

    [LibraryImport("user32.dll")]
    private static partial uint GetDpiForWindow(nint window);
}
