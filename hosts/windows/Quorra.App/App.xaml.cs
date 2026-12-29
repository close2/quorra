// The application object: one window, opened on what the command line names (RFC 0010 step N3a,
// ADR 2136).

using System;
using System.Linq;
using Microsoft.UI.Xaml;

namespace Quorra.App;

/// <summary>The WinUI application, whose one job is to open the window.</summary>
public partial class App : Application
{
    // Held so that the window outlives OnLaunched, as WinUI's own templates hold it.
    private MainWindow? window;

    /// <summary>Loads App.xaml's resources.</summary>
    public App()
    {
        InitializeComponent();
        // What escapes every Guard is said, on the status line and the console, and the window
        // carries on, where an unhandled exception used to end the process without a word (review
        // 2396, I03).
        UnhandledException += (_, unhandled) =>
        {
            string said = MainWindow.Failed("the window", unhandled.Exception);
            if (window is MainWindow open)
            {
                open.SayFailure(said);
            }
            else
            {
                Console.Error.WriteLine(said);
            }
            unhandled.Handled = true;
        };
    }

    /// <summary>Opens the window on the command line's words and documents.</summary>
    /// <remarks>
    /// An unpackaged application's command line is the process's, and the launch arguments WinUI
    /// passes carry nothing for it, so the words are read from <see cref="Environment"/>; the
    /// first is the executable and is skipped.
    /// </remarks>
    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        var arguments = Environment.GetCommandLineArgs().Skip(1).ToList();
        if (arguments.Contains(Stated.ListWord))
        {
            // Ended here rather than by Exit, which first runs the queue of a window that is never made.
            Environment.Exit(Stated.PrintTheList(arguments));
        }
        window = new MainWindow(arguments);
        window.Activate();
    }
}
