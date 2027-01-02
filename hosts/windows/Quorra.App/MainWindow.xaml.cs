// The window's loop, as quorra.h states it for a toolkit (RFC 0010 sections 3.2a and 6, step N3a;
// ADRs 2088, 2136, 2137, 2152, 2153, 2168, 2169): one call into quorra_window for each thing that happened to
// the window, then what the window owes taken and acted on in order, then its timer armed at the
// interval it asks for. Nothing calls back into this file; every record arrives after the call
// that made it.

using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Input;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Quorra.Interop;
using Windows.ApplicationModel.DataTransfer;
using Windows.Graphics;
using Windows.UI.Core;
// Two names from Windows.System, whose DispatcherQueueTimer would otherwise collide with the
// Windows App SDK's in Microsoft.UI.Dispatching, and one from Windows.Storage beside them.
using Launcher = Windows.System.Launcher;
using Point = Windows.Foundation.Point;
using Rect = Windows.Foundation.Rect;
using StorageFile = Windows.Storage.StorageFile;
using VirtualKey = Windows.System.VirtualKey;

namespace Quorra.App;

/// <summary>The window: one quorra_window, its page area and its status line.</summary>
public sealed partial class MainWindow : Window
{
    // The distance a wheel notch moves, in logical pixels: the number viewer-gtk and viewer-qt
    // chose, because a wheel is not a fact about a toolkit.
    private const double ScrollStep = 48.0;

    // One notch, in the units of WinUI's MouseWheelDelta.
    private const double Notch = 120.0;

    // How many batches one settle takes before it says the window never stopped owing: an answer
    // can owe a record and a record an answer, and a loop that never ends would hang the window.
    private const int SettleBound = 64;

    private readonly DispatcherQueueTimer timer;
    private readonly PageControls controls;
    private readonly PageNotes notes;
    private readonly NoteBox noteBox;
    private readonly MarkedBar markedBar;
    private readonly SignatureStrip strip;
    private readonly WindowDialogs dialogs;
    private readonly WindowPanels panels;
    private readonly ChromeState chrome = new();
    private readonly List<string> behind = new();
    private readonly HashSet<uint> named = new();
    private readonly WindowMenus menus;
    private readonly WindowTools tools;
    private readonly Ribbon ribbon;
    private readonly CommandList commandList;
    private readonly StartPage startPage;
    // The words this program was started with, where no document was among them; and whether what closes is a tab.
    private IReadOnlyList<string>? begunWith;
    private bool tabCloses;
    private readonly JumpList jumpList;
    private readonly FindBar find;
    private readonly MessageLine messages;
    // The size of text the person chose in Windows' settings, kept so that it can say when it changes.
    private readonly Windows.UI.ViewManagement.UISettings system = new();
    private IReadOnlyList<Command> commands = Array.Empty<Command>();
    // How the ribbon stands: the library's answer, and what a window without a document keeps itself.
    private quorra_ribbon ribbonStands;
    // What the document in front allows of the window; without one, everything.
    private ChromeLayout allowed = new(true, false, true, false, true, false, false);
    // What the command line stated, which every document this window opens is opened under.
    private QuorraSettings? settings;
    // The dialogue of the settings while it is up, and what hears of another window's changes.
    private SettingsDialogue? settingsUp;
    private SmallerDialogue? smallerUp;
    private SettingsWatch? settingsWatch;
    // Whether the commands are to be shown again once this window is idle.
    private bool showingCommands;
    // Whether a page has been on the screen, which the menus and the tools wait for (ADR 11204), or
    // the window rests without one.
    private bool framed;
    private bool atRest;
    // What is asked again with the next look, because a worker had still to answer it.
    private Action? onceHeard;
    private bool chromed;
    private bool menusBuilt;
    private QuorraWindow? window;
    private readonly PageTelling telling;
    // Set by the --probe word alone, before the first document opens (ADR 2436).
    private WindowProbe? probe;
    private double scale;
    private bool sized;
    // The window's inner size and its page area's, both in logical pixels and both from the one
    // layout pass whose page area size the library was last told: quorra_window_place answers
    // inner - viewport + page against that viewport, so the inner size it is given is read in the
    // same pass, never from AppWindow.ClientSize, which a resize can change before the layout that
    // tells the library has run (ADR 2478). Null until a size has been told.
    private Measure? told;
    // Set from the moment this window carries out a resize the library asked for until the page
    // area's next size has reached the library: until then the answer would be the same resize
    // again, and each answer spends one of the frames the library gives a placement (ADRs 2446,
    // 2478).
    private bool resizing;
    private readonly RestingPress press = new();
    private readonly PointerMenu pointerMenu;
    private bool presentOwed;
    // Whether the controls were given the fields' values since a person's last change to one.
    private bool valuesRead;
    // The inside of the window as it last was while neither full screen nor maximised.
    private (uint Width, uint Height)? lastInside;
    // Where the pictures were when the controls were last placed: a control moves with the page,
    // and reading the field tree again on a repaint that moved nothing is a walk for nothing.
    private string? placedAt;

    /// <summary>A window on the documents <paramref name="arguments"/> name, under the words it states.</summary>
    internal MainWindow(IReadOnlyList<string> arguments)
    {
        InitializeComponent();
        Title = "quorra";
        // The bar follows the look chosen in Windows, as the rest of the window does; left alone it stays light.
        if (AppWindowTitleBar.IsCustomizationSupported())
        {
            AppWindow.TitleBar.PreferredTheme = TitleBarTheme.UseDefaultAppMode;
        }
        dialogs = new WindowDialogs(() => Area.XamlRoot, Commit, act =>
        {
            if (act != Native.QUORRA_ACT_NOTHING && window is QuorraWindow open)
            {
                WindowAct(open, act, 0);
            }
        }, Broke);
        PermissionsButton.Click += (_, _) =>
        {
            if (window is QuorraWindow open)
            {
                Begin("what the document may do", () => ShowSettings(open, Native.QUORRA_ACT_RESTRICTIONS));
            }
        };
        menus = new WindowMenus(Menu, FromAMenu, ShowCommands);
        Style Look(string name) => (Style)Root.Resources[name];
        panels = new WindowPanels(Navigation, PanelChoice, PanelRows, PanelEmpty,
            new PagesPanel(PagesRoom, Look, () => InFront, Guard, Commit, PressHeld, OpenThePagesMenu, ToThePage),
            new CommentsPanel(CommentsRoom, Look, () => InFront, Guard, Commit, Say, ToThePage),
            new FindsPanel(FindsRoom, Look, () => InFront, Guard, Commit, ToTheWords, ToThePage),
            () => InFront, Guard, Commit, ToThePage);
        commandList = new CommandList(CommandsOver, Look, () => Area.ActualHeight, () => InFront, Guard,
            FromAMenu, Say, ToThePage);
        ribbon = new Ribbon(new RibbonRooms(RibbonBar, RibbonLine, RibbonBeneath, RibbonOver), Look,
            StepTheRibbon, ToThePage);
        tools = new WindowTools(ToolRow, TaskBar, TaskOver, ribbon, commandList, () => InFront, Do, Commit, ToThePage);
        system.TextScaleFactorChanged += (_, _) => DispatcherQueue.TryEnqueue(() => Guard("another size of text", () =>
        {
            ribbon.KeepRoom(ribbonStands);
            tools.MakeAgain();
            ShowCommands();
            // The line above the page has another height.
            messages!.Again();
            Resize();
            if (startPage!.Stands)
            {
                startPage.Show();
            }
        }));
        // The line and the bar lie over the page and not over the strip beside it, where a plate would be hidden.
        Area.SizeChanged += (_, room) => Guard("the bar's room",
            () => tools.SetBarRoom(room.NewSize.Width - TaskOver.Padding.Left - TaskOver.Padding.Right));
        messages = new MessageLine(MessageOver, TaskOver, Area, Area, Look, () => window, Commit, FromTheLine,
            () => system.TextScaleFactor);
        pointerMenu = new PointerMenu(Area, () => InFront, () => commands, Guard, FromThePointersMenu);
        find = new FindBar(Find, FindWords, FindStanding, FindPrevious, FindNext, FindClose,
            () => InFront, Commit, Guard, ToThePage, () => panels.Show((int)Native.QUORRA_TAB_FINDS));
        Navigation.PaneOpened += (_, _) => ShowCommands();
        Navigation.PaneClosed += (_, _) => ShowCommands();
        controls = new PageControls(
            Area.ControlLayer,
            new Commits(
                (field, text) => Commit("a field typed into", open => open.SetFieldText(field.Field, text)),
                field => Commit("a field finished with", open => open.CommitField(field.Field)),
                field => Commit("a field committed by Enter", open => open.CommitFieldOnEnter(field.Field)),
                field => Commit("a field's typing abandoned", open => open.CancelField(field.Field)),
                (field, on) => Commit("a button clicked", open => open.ToggleField(field.Number, field.Generation, on)),
                (field, chosen) => Commit("an option chosen", open => open.SetFieldOptions(field.Field, chosen)),
                field => Commit("a drop-down list asked for", open => open.OpeningList(field.Field)),
                field => Commit("a drop-down list displayed", open => open.OpenedList(field.Field)),
                field => Begin("a file for a field", () => ChooseForField(field.Field))),
            () => Area.Focus(FocusState.Programmatic));
        telling = new PageTelling(Area, () => InFront, () => scale, controls.Over, Guard, Commit);
        Area.Telling = telling;
        notes = new PageNotes(
            Area.NoteLayer,
            note => Commit("a popup closed", open => open.Activate(note.Number, note.Generation)),
            note => Commit("a note opened", open => open.OpenNote(note.Number, note.Generation)),
            Log);
        noteBox = new NoteBox(Area, FreeOfRows, Look, () => system.TextScaleFactor, () => InFront, Guard, Commit, Say,
            ToThePage);
        jumpList = new JumpList(DispatcherQueue, () => settings, Guard, Log);
        startPage = new StartPage(StartRoom, Area, Look, () => settings, Guard, () => Begin("a file to open", OpenChosen),
            OpenFromTheStart, said =>
            {
                jumpList.Forgotten(null);
                Say(said);
            },
            () => new ErrandTiles(Errands, Look, system.TextScaleFactor, errand =>
            {
                startPage!.Pressed(errand.Place);
                ChooseFor(errand);
            }, DropFor), StopTheWork);
        // The line lies over the top of what stands there, which begins beneath it.
        void BeneathTheLine() => StartRoom.Margin = new Thickness(
            0, MessageOver.Visibility == Visibility.Visible ? MessageOver.ActualHeight : 0, 0, 0);
        MessageOver.SizeChanged += (_, _) => BeneathTheLine();
        MessageOver.RegisterPropertyChangedCallback(UIElement.VisibilityProperty, (_, _) => BeneathTheLine());
        markedBar = new MarkedBar(Area, FreeOfRows, Look, () => commands, Commit, FromAMenu, ToThePage);
        strip = new SignatureStrip(StripRoom, Area, Look, () => system.TextScaleFactor, Commit);
        // Its lines have colours of their own, for a light window, a dark one and high contrast.
        system.ColorValuesChanged += (_, _) => DispatcherQueue.TryEnqueue(() => Guard("other colours", () =>
        {
            if (InFront is QuorraWindow open)
            {
                strip.Show(open, scale);
            }
        }));
        timer = DispatcherQueue.CreateTimer();
        timer.IsRepeating = false;
        timer.Tick += (_, _) => Guard("the timer", () =>
        {
            window?.Tick();
            Settle();
            Action? again = onceHeard;
            onceHeard = null;
            again?.Invoke();
        });
        Area.Loaded += (_, _) =>
        {
            dialogs.Start();
            ToThePage();
            // A move to a monitor of another scale changes the device pixels and not the size, and
            // a size change, which SizeChanged has already told the window, is not one.
            Area.XamlRoot.Changed += (root, _) =>
            {
                if (root.RasterizationScale != scale)
                {
                    Guard("a change of display", Resize);
                }
            };
        };
        // A minimised or hidden window parks its presentation: §12.4.4.1's /Dur counts the time a
        // page is displayed, and the library's pump decides the rest (ADR 2300).
        VisibilityChanged += (_, changed) => Guard("a change of visibility", () =>
        {
            window?.Shown(changed.Visible);
            Settle();
        });
        // The close button, Alt+F4 and the taskbar's Close ask first about work that is in no file,
        // in any tab; Close(), which a CLOSE record ends in, does not come this way (ADR 10054).
        AppWindow.Closing += (_, closing) => Guard("the window's close", () =>
        {
            tabCloses = false;
            if (StaysForThePrint())
            {
                closing.Cancel = true;
            }
            else if (window is QuorraWindow open && !open.Closing())
            {
                closing.Cancel = true;
                Settle();
            }
        });
        Closed += (_, _) =>
        {
            Guard("the settings kept", KeepTheSize);
            timer.Stop();
            dialogs.Close();
            settingsUp?.Leave();
            smallerUp?.Leave();
            settingsWatch?.Dispose();
            CompositionTarget.Rendered -= OnRendered;
            telling.Leave();
            window?.Dispose();
            window = null;
            startPage.Leave();
            settings?.Dispose();
            settings = null;
        };
        Guard("the open", () => Open(arguments));
    }

    // The library checked, the words read, the first document opened; the rest open beside it
    // once the first resize has joined the first, as drive_a_window.c opens its second.
    private void Open(IReadOnlyList<string> arguments)
    {
        string? refusal = Library.Refusal();
        if (refusal is not null)
        {
            Broke(refusal, "Quorra cannot show a document: viewer_ffi.dll beside it is missing or of another version. "
                + "Unpack or install Quorra again.");
            return;
        }
        string? differences = Library.Differences();
        if (differences is not null)
        {
            Log(differences);
        }
        commands = CommandTable.Read();
        tools.Reads(commands);
        commandList.Reads(commands);
        // Kept with the window: a document opened from its menu opens under the same words.
        Stated stated = Stated.Read(arguments);
        settings = stated.Settings;
        besides = stated.Besides;
        // This window draws a clip's pictures over its screen annotation (ADR 3578).
        settings.ShowPictures();
        if (stated.Probed)
        {
            probe = new WindowProbe(Log);
        }
        ribbonStands = settings.Ribbon();
        ribbon.KeepRoom(ribbonStands);
        ShowRooms(false);
        double at = WindowRoom.Scale(WinRT.Interop.WindowNative.GetWindowHandle(this));
        WindowRoom.Take(AppWindow, at, settings.WindowSize());
        IReadOnlyList<string> paths = stated.Paths;
        Errand? asked = stated.Errand is null ? null : Errands.FirstOrDefault(one => one.Word == stated.Errand);
        string? refused = stated.Refused ?? (stated.Errand is null || (asked is not null && paths.Count > 0) ? null
            : $"{ErrandTable.CommandWord} is followed by one of these, and by a file: {string.Join(", ", Errands.Select(one => one.Word))}");
        if (paths.Count == 0 || refused is not null || asked is { OnThePages: false })
        {
            // No document is opened under fewer words than were stated: the person who reads why goes on
            // from here (ADR 11530). A window begun anew would only refuse the same word again.
            begunWith = refused is null ? besides : null;
            ShowCommands();
            Say(refused ?? "No document is open. Open… in the File menu opens one.");
            // The window first, and then what the disk has to say.
            DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () => Guard("the last files", () =>
            {
                if (window is null)
                {
                    startPage.Show();
                    if (refused is null && asked is Errand errand)
                    {
                        startPage.Pressed(errand.Place);
                        BeginHere(errand, paths[0]);
                    }
                    ToThePage();
                }
            }));
            return;
        }
        window = QuorraWindow.Open(paths[0], settings);
        if (asked is not null)
        {
            window.Begin(asked);
        }
        behind.AddRange(paths.Skip(1));
        // Before the first layout, so that a document with something to say has its first page drawn once.
        messages.Foresee(at);
        Settle();
    }

    private void NavigationInvoked(Microsoft.UI.Xaml.Controls.NavigationView sender,
        Microsoft.UI.Xaml.Controls.NavigationViewItemInvokedEventArgs args)
    {
        // The settings item is the preferences chord pressed, so the window owes the dialogue
        // holding what it holds now, as the menu and the key put it up in GTK and Qt (ADR 4191).
        if (args.IsSettingsInvoked && InFront is QuorraWindow open)
        {
            Guard("the preferences opened", () => Press(open, Native.QUORRA_KEY_P, true, true));
        }
    }

    private void OnPageSizeChanged(object sender, SizeChangedEventArgs e) => Guard("a resize", Resize);

    private void Resize()
    {
        if (InFront is null || window is null || Area.XamlRoot is null)
        {
            return;
        }
        double now = Area.XamlRoot.RasterizationScale;
        uint width = (uint)Math.Round(Area.ActualWidth * now);
        uint height = (uint)Math.Round(Area.ActualHeight * now);
        // A minimised window has no viewport, and quorra_window_resize refuses an empty one.
        if (width == 0 || height == 0)
        {
            probe?.Empty(width, height);
            return;
        }
        scale = now;
        told = new Measure(
            (int)Math.Round(Root.ActualWidth), (int)Math.Round(Root.ActualHeight),
            (int)Math.Round(Area.ActualWidth), (int)Math.Round(Area.ActualHeight));
        probe?.Told();
        messages.Foresee(now);
        window.Resize(width, height, (float)now);
        // The display's own refresh is how long a zoom command's old picture is held (ADR 2510).
        window.Refresh(DisplayRefresh.Millihertz(WinRT.Interop.WindowNative.GetWindowHandle(this)));
        resizing = false;
        if (!sized)
        {
            sized = true;
            foreach (string path in behind)
            {
                window.OpenBehind(path);
            }
            behind.Clear();
        }
        Settle();
        if (window is QuorraWindow still)
        {
            noteBox.Place(still, now);
        }
    }

    // The part of the page nothing of the window's lies over, in its logical pixels: beneath the bar of the
    // task and the line, where they stand over the strip at its top.
    private Rect FreeOfRows()
    {
        double top = 0;
        foreach (FrameworkElement lies in new FrameworkElement[] { TaskOver, MessageOver })
        {
            if (lies.Visibility == Visibility.Visible)
            {
                top = Math.Max(top, lies.TransformToVisual(Area)
                    .TransformBounds(new Rect(0, 0, lies.ActualWidth, lies.ActualHeight)).Bottom);
            }
        }
        return new Rect(0, top, Area.ActualWidth, Math.Max(0, Area.ActualHeight - top));
    }

    // What the window owes, until it owes nothing, then its timer armed or stopped.
    private void Settle()
    {
        for (int batch = 0; batch < SettleBound; batch++)
        {
            if (window is null)
            {
                return;
            }
            // First, so that the page's area has the room the line leaves it before a picture is shown there.
            messages.Refresh();
            List<Owed> owed = window.TakeOwed(Broke);
            if (owed.Count == 0)
            {
                // Nothing is owed: the loop rests, which is when the next page is read ahead, and
                // the interval read below then includes the look that takes the read in (ADR 4243).
                // An errand has no next page.
                if (InFront is not null)
                {
                    window.Idle();
                }
                timer.Stop();
                int interval = window.Interval;
                if (interval >= 0)
                {
                    timer.Interval = TimeSpan.FromMilliseconds(interval);
                    timer.Start();
                }
                atRest = sized && interval < 0 && !presentOwed;
                telling.Look();
                if (InFront is QuorraWindow shown)
                {
                    probe?.ReadBy(shown);
                    panels.ThePagesChosen(shown);
                }
                ShowTheWork();
                ShowCommands();
                return;
            }
            // Each record is acted on under its own guard, so a throw acting on one is said and
            // the records after it are still acted on (review 2396, I02).
            foreach (Owed record in owed)
            {
                Guard("a record the window owed", () => Act(record));
            }
        }
        Broke($"the window was still owing records after {SettleBound} batches, so this window stopped taking them");
    }

    private void ApplyChrome(WindowChrome state, int? panel)
    {
        // Until a document stands here the pane is hidden, and what it says of itself is no person's choice.
        ChromeLayout shown = allowed = chrome.Apply(state, chromed && Navigation.IsPaneOpen, panel);
        chromed = true;
        PermissionsButton.Visibility = shown.Permissions ? Visibility.Visible : Visibility.Collapsed;
        ShowRooms(false);
        if (!shown.Tools)
        {
            find.Close();
        }
        ShowCommands();
        StatusLine.Visibility = shown.Status ? Visibility.Visible : Visibility.Collapsed;
        Navigation.IsPaneToggleButtonVisible = shown.Navigation;
        panels.SetAvailable(shown.Panels, shown.PaneOpen, panel);
        probe?.Pane(Navigation.IsPaneOpen, (PanelChoice.SelectedItem as Microsoft.UI.Xaml.Controls.ComboBoxItem)?.Content as string);
        probe?.Controls(StatusLine.Visibility == Visibility.Visible, Navigation.IsPaneToggleButtonVisible);
    }

    // Table 29's FullScreen, "with no menu bar, window controls, or any other window visible": the
    // platform's full-screen presenter takes the title bar and the frame, and the library has
    // already decided whether the window presents and which chrome it shows (ADR 2308).
    private void Present(QuorraWindow open)
    {
        AppWindowPresenterKind wanted = open.FullScreen
            ? AppWindowPresenterKind.FullScreen
            : AppWindowPresenterKind.Default;
        if (AppWindow.Presenter.Kind != wanted)
        {
            AppWindow.SetPresenter(wanted);
        }
        probe?.Presenting(AppWindow.Presenter.Kind);
    }

    // Table 147's /FitWindow and /CenterWindow. The library decides from this window's own
    // extents (quorra_window_place, the decision quorra-qt takes too) and this window carries the
    // answer out through its AppWindow, whose sizes are physical pixels: they cross as logical
    // ones at the scale the page area is drawn at. Windows lets a program move its own window, so
    // `positions` is one (ADR 2308).
    private void Place(QuorraWindow open)
    {
        // The library owes this record again when the page area's new size reaches it, so the
        // record waits for that size rather than being answered from either side of it (ADR 2446).
        if (resizing || told is not Measure measured)
        {
            probe?.Waiting();
            return;
        }
        AppWindow app = AppWindow;
        RectInt32 work = DisplayArea.GetFromWindowId(app.Id, DisplayAreaFallback.Nearest).WorkArea;
        double at = scale > 0 ? scale : 1.0;
        int Logical(int physical) => (int)Math.Round(physical / at);
        int Physical(int logical) => (int)Math.Round(logical * at);
        probe?.Measured(measured, Logical(app.ClientSize.Width), Logical(app.ClientSize.Height));
        quorra_window_extents extents = new()
        {
            // The frame is the outer size less the client size, read together from AppWindow,
            // and a resize of the client leaves it as it was.
            window_width = measured.Width,
            window_height = measured.Height,
            frame_width = Logical(app.Size.Width - app.ClientSize.Width),
            frame_height = Logical(app.Size.Height - app.ClientSize.Height),
            screen_left = Logical(work.X),
            screen_top = Logical(work.Y),
            screen_width = Logical(work.Width),
            screen_height = Logical(work.Height),
            positions = 1,
        };
        if (open.Place(extents) is not quorra_window_placement placed)
        {
            return;
        }
        if (placed.resize != 0)
        {
            probe?.AskedToResize(placed.width, placed.height);
            // Set before the act, so that a page area told its size during the act clears it.
            SizeInt32 before = app.ClientSize;
            resizing = true;
            app.ResizeClient(new SizeInt32(Physical(placed.width), Physical(placed.height)));
            probe?.ClientAfterResize(Logical(app.ClientSize.Width), Logical(app.ClientSize.Height));
            // A platform that leaves the client size as it was gives the page area no new size;
            // where the read lags the act instead, the wait is given up early, and the next answer
            // is the same resize again from the same measured pair (ADR 2478).
            if (app.ClientSize.Equals(before))
            {
                resizing = false;
            }
        }
        if (placed.move_to != 0)
        {
            app.Move(new PointInt32(Physical(placed.x), Physical(placed.y)));
        }
        // A resize is asked again at the next record; any other answer is the library's last, and
        // the probe reads where the window is once the act's own messages and layout have been
        // handled, after this batch, rather than inside the act (ADR 2478).
        if (placed.resize == 0 && probe is WindowProbe saying)
        {
            bool queued = DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low,
                () => Guard("the placement's read-back", () => ReadBackPlacement(saying, at)));
            // A queue that is shutting down takes nothing, and the read is then taken at once.
            if (!queued)
            {
                ReadBackPlacement(saying, at);
            }
        }
    }

    // Where the window is after Table 147's placement, read from its own AppWindow and page area.
    private void ReadBackPlacement(WindowProbe saying, double at)
    {
        AppWindow app = AppWindow;
        RectInt32 work = DisplayArea.GetFromWindowId(app.Id, DisplayAreaFallback.Nearest).WorkArea;
        int Logical(int physical) => (int)Math.Round(physical / at);
        saying.Placed(new ReadBack(
            (int)Math.Round(Area.ActualWidth), (int)Math.Round(Area.ActualHeight),
            Logical(app.Size.Width), Logical(app.Size.Height),
            Logical(app.Position.X), Logical(app.Position.Y),
            (Logical(work.X), Logical(work.Y), Logical(work.Width), Logical(work.Height))));
    }

    private void Act(Owed owed)
    {
        if (window is not QuorraWindow open || (errandStands && !IsForAnErrand(owed.Kind)))
        {
            return;
        }
        switch (owed.Kind)
        {
            case Native.QUORRA_OWED_SAID:
                Say(owed.Text);
                break;
            case Native.QUORRA_OWED_TITLE:
                Title = owed.Text;
                break;
            case Native.QUORRA_OWED_REPAINT:
                Repaint(open, owed);
                if (probe?.LeaveNow(open.FullScreen) == true)
                {
                    // After the batch this record is in, as a key would come.
                    DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low,
                        () => Guard("the probe's Escape", () => Press(open, Native.QUORRA_KEY_ESCAPE, false, false)));
                }
                break;
            case Native.QUORRA_OWED_CHROME:
                ApplyChrome(open.Chrome, owed.Panel);
                Present(open);
                break;
            case Native.QUORRA_OWED_CONTROLS:
                valuesRead = true;
                if (owed.Fresh.Count > 0 && !owed.Fresh.Contains(true) && controls.Place(open.Controls(), scale))
                {
                    // The same controls, each showing what its field holds now (ADR 11386).
                    break;
                }
                controls.Rebuild(open.Controls(), scale, owed.Fresh);
                placedAt = null;
                Measured(open);
                break;
            case Native.QUORRA_OWED_PANELS:
                panels.Changed(owed.Fresh);
                break;
            case Native.QUORRA_OWED_POPUPS:
                notes.Show(open.Popups(), scale);
                break;
            case Native.QUORRA_OWED_NOTE_BOX:
                noteBox.Show(open, scale);
                break;
            case Native.QUORRA_OWED_SIGNATURE_STRIP:
                strip.Show(open, scale);
                break;
            case Native.QUORRA_OWED_MARKED_BAR:
                markedBar.Become(open, owed.Changed, scale);
                break;
            case Native.QUORRA_OWED_COMMENTS:
                panels.CommentsMoved(open);
                break;
            case Native.QUORRA_OWED_FINDS:
                find.Refresh();
                panels.FindsMoved(open);
                break;
            case Native.QUORRA_OWED_CLIPBOARD:
                Copy(owed.Text);
                break;
            case Native.QUORRA_OWED_PASSWORD:
            case Native.QUORRA_OWED_QUESTION:
            case Native.QUORRA_OWED_SCRIPT:
            case Native.QUORRA_OWED_FRESH_COPY:
            case Native.QUORRA_OWED_TYPING_LANGUAGE:
            case Native.QUORRA_OWED_FREE_TEXT:
                dialogs.Enqueue(owed);
                break;
            case Native.QUORRA_OWED_PRINT:
                PrintGrant granted = owed.Print ?? throw new QuorraException("a print without its pages");
                Begin("a print", () => Print(open, granted));
                break;
            case Native.QUORRA_OWED_PREFERENCES:
                Begin("the settings", () => ShowSettings(open, Native.QUORRA_ACT_PREFERENCES));
                break;
            case Native.QUORRA_OWED_SETTINGS:
                settingsUp?.Heard(open);
                break;
            case Native.QUORRA_OWED_ARCHIVE:
                open.OpenArchiveSteps();
                break;
            case Native.QUORRA_OWED_SMALLER:
                ChangeTheSmaller(open);
                break;
            case Native.QUORRA_OWED_FILE_OPENED:
                jumpList.Opened(owed.Text);
                break;
            case Native.QUORRA_OWED_FILE_FORGOTTEN:
                jumpList.Forgotten(owed.Text);
                break;
            case Native.QUORRA_OWED_SCRIPT_WITHDRAWN:
                dialogs.Withdraw(owed.Document);
                break;
            case Native.QUORRA_OWED_PLACE:
                Place(open);
                break;
            case Native.QUORRA_OWED_CLOSE:
                // From the queue: Closed frees the window whose records are being read here.
                DispatcherQueue.TryEnqueue(CloseWithTheTab);
                break;
            // The grant of a drop-down list asked for; a control gone since the press is a display
            // that failed, which XFA 3.3 page 392 fires postOpen for too (ADR 2791).
            case Native.QUORRA_OWED_LIST_OPENS:
                if (!controls.OpenList(owed.Text))
                {
                    Commit("a drop-down list gone", window => window.OpenedList(owed.Text));
                }
                break;
            // A clip, a launched document or a §12.6.4.8 link the level or the person let through,
            // decided by the library as every window's is, and handed here to the platform's own
            // opener, which this window has and the library does not: Windows has no xdg-open
            // (ADRs 3217, 3280).
            case Native.QUORRA_OWED_OPEN_FILE:
            case Native.QUORRA_OWED_OPEN_URI:
                Launch(owed.Kind, owed.Text);
                break;
            case Native.QUORRA_OWED_SHOW_FILE:
                Begin("a file shown in its folder", () => ShowInFolder(owed.Text));
                break;
            case Native.QUORRA_OWED_SEND_FILE:
                Begin("a file sent", () => Send(owed.Text));
                break;
            case Native.QUORRA_OWED_BEGIN_ERRAND:
                GoOnWith(owed.Errand, owed.Text);
                break;
            // The strip of tabs and the system sound are later steps
            // (RFC 0010 step N3a). Each is named in the log the first time it is owed rather
            // than dropped.
            default:
                if (named.Add(owed.Kind))
                {
                    Log($"owed {Library.OwedName(owed.Kind)}, which this window does not show yet");
                }
                break;
        }
    }

    // What the record says changed and nothing else: the pictures read where they or their places
    // did and copied where they are new, then the marks over them where those moved (quorra.h), and
    // the controls moved where the page did (ADR 2168).
    private void Repaint(QuorraWindow open, Owed owed)
    {
        if (scale <= 0)
        {
            return;
        }
        if ((owed.Changed & (Native.QUORRA_REPAINT_FRAMES | Native.QUORRA_REPAINT_PLACES)) != 0)
        {
            List<Picture> pictures = open.Pictures(owed.Fresh);
            Area.Show(pictures, scale);
            string at = Geometry(pictures, scale);
            if (controls.Count > 0 && at != placedAt && controls.Place(open.Controls(), scale))
            {
                placedAt = at;
                Measured(open);
            }
        }
        if ((owed.Changed & Native.QUORRA_REPAINT_MARKS) != 0)
        {
            Area.ShowMarks(open.Marks(), scale);
        }
        if ((owed.Changed & Native.QUORRA_REPAINT_PICTURE) != 0)
        {
            Area.ShowClip(open.ClipPicture(), scale);
        }
        if (!presentOwed)
        {
            presentOwed = true;
            CompositionTarget.Rendered += OnRendered;
        }
    }

    // Each control's size against its rectangle told to the window, which is what W's fit sends; the
    // finding said in the log, as viewer-qt says it in its trace (ADR 2169).
    private void Measured(QuorraWindow open)
    {
        List<int> sizes = controls.Measure();
        float fits = open.ControlsMeasured(sizes);
        if (fits > 0)
        {
            Log($"{sizes.Count / 4} control(s) measured; every one fits its /Rect at {fits:0.000}, which W sends");
        }
    }

    // Where each picture is and how large it is shown, which a control over the page follows.
    private static string Geometry(List<Picture> pictures, double scale)
    {
        var at = new System.Text.StringBuilder();
        at.Append(scale);
        foreach (Picture picture in pictures)
        {
            at.Append(' ').Append(picture.OriginX).Append(',').Append(picture.OriginY)
                .Append(',').Append(picture.ShownWidth).Append(',').Append(picture.ShownHeight);
        }
        return at.ToString();
    }

    // A file to attach, to the document or to a page (ADR 4147): this host's picker names the file and
    // the library reads it, and for a page carries it to the next press there, where §12.5.6.15's
    // annotation goes (ADR 8430). A picker dismissed names nothing. The window
    // goes on while the picker is up, so the file is for the document in front as it opened, and for
    // no other (ADR 10011).
    private async Task Attach(QuorraWindow over, bool toPage)
    {
        ulong shown = over.DocumentShown();
        if (await ChosenFile("*") is string path)
        {
            Commit("a file chosen to attach", open => open.AttachChosen(shown, path, toPage));
            ToThePage();
        }
    }

    // Open…: the file a person chooses, in the strip beside the others, or the window's first.
    private async Task OpenChosen()
    {
        if (await ChosenFile(".pdf") is not string path)
        {
            return;
        }
        OpenAll(new[] { path });
        ToThePage();
    }

    // Files a person named here, beside what is open, or the first of them as the window's first.
    private void OpenAll(IReadOnlyList<string> paths)
    {
        if (InFront is null && settings is QuorraSettings words)
        {
            if (StillAtWork())
            {
                return;
            }
            Guard("the open", () =>
            {
                QuorraWindow opened = QuorraWindow.Open(paths[0], words);
                behind.AddRange(paths.Skip(1));
                Stand(opened);
            });
            return;
        }
        foreach (string path in paths)
        {
            Commit("a file chosen to open", open => open.OpenBeside(path));
        }
    }

    // The window goes with its last tab, and where it was begun without a document it comes back without one:
    // a program of its own, as everything here belongs to a document from the first on (ADR 11488).
    private void CloseWithTheTab()
    {
        if (tabCloses && begunWith is IReadOnlyList<string> words && Environment.ProcessPath is string program)
        {
            Guard("the window without a document", () =>
                System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(program, words))?.Dispose());
        }
        Close();
    }

    // The window's first document, once the window itself has stood without one.
    private void Stand(QuorraWindow opened)
    {
        if (!ReferenceEquals(window, opened))
        {
            PutTheErrandAway();
        }
        window = opened;
        startPage.Leave();
        // The tools go on as they stood without a document.
        ribbonStands = QuorraWindow.RibbonStep(window, ribbonStands, Native.QUORRA_STEP_BEGIN, 0);
        // The first resize joins the open, and nothing else would make one now.
        Resize();
    }

    // One of the last files, or all that were open the last time.
    private void OpenFromTheStart(Func<QuorraWindow?> opens) => Guard("the open", () =>
    {
        if (StillAtWork())
        {
            return;
        }
        if (InFront is null && opens() is QuorraWindow opened)
        {
            Stand(opened);
        }
        else
        {
            // Read again, so that the file that is gone says so in its row.
            startPage.Show();
            Say("This file cannot be opened.");
        }
        ToThePage();
    });

    // Files held over the page, and let go there: each opens as one chosen with Open….
    private void OnDragOver(object sender, DragEventArgs e)
    {
        if (e.DataView.Contains(StandardDataFormats.StorageItems))
        {
            e.AcceptedOperation = DataPackageOperation.Copy;
        }
    }

    private void OnDrop(object sender, DragEventArgs e) => Begin("a file dropped", async () =>
    {
        IReadOnlyList<string> paths = await Dropped(e);
        if (paths.Count > 0)
        {
            OpenAll(paths);
            ToThePage();
        }
    });

    // The files among what was let go.
    private static async Task<IReadOnlyList<string>> Dropped(DragEventArgs e)
    {
        if (!e.DataView.Contains(StandardDataFormats.StorageItems))
        {
            return Array.Empty<string>();
        }
        IReadOnlyList<Windows.Storage.IStorageItem> items = await e.DataView.GetStorageItemsAsync();
        return items.OfType<StorageFile>().Select(file => file.Path).Where(path => path.Length > 0).ToList();
    }

    // §12.7.5.3's file field: the path chosen goes in as typed text does and is committed at once, where
    // the library reads the file. Dismissed, the field keeps what it held. The dialogue stays open while
    // the window goes on, so a path chosen for a document no longer in front goes nowhere (ADR 11756).
    private async Task ChooseForField(string field)
    {
        if (window is not QuorraWindow over)
        {
            return;
        }
        ulong shown = over.DocumentShown();
        if (await ChosenFile("*") is not string path)
        {
            return;
        }
        if (!ReferenceEquals(window, over) || over.DocumentShown() != shown)
        {
            Say("The file was chosen for a document that is no longer in front, and its field is as it was.");
            return;
        }
        Commit("a file chosen for a field", open =>
        {
            open.SetFieldText(field, path);
            open.CommitField(field);
        });
    }

    // Save a Copy…: where the person says, by the system's own dialogue, which asks before it names a
    // file that is there. The document is the one in front as the dialogue opened, and no other.
    private async Task SaveCopy(QuorraWindow over)
    {
        ulong shown = over.DocumentShown();
        var picker = new Windows.Storage.Pickers.FileSavePicker
        {
            SuggestedFileName = Path.GetFileNameWithoutExtension(over.CopyName()),
            DefaultFileExtension = ".pdf",
        };
        picker.FileTypeChoices.Add("PDF document", new List<string> { ".pdf" });
        WinRT.Interop.InitializeWithWindow.Initialize(picker, WinRT.Interop.WindowNative.GetWindowHandle(this));
        if (await picker.PickSaveFileAsync() is StorageFile chosen)
        {
            // The dialogue leaves an empty file under a new name. Taken away again, so that a copy the
            // library refuses to write leaves nothing that looks like one.
            var placed = new FileInfo(chosen.Path);
            if (placed.Exists && placed.Length == 0)
            {
                placed.Delete();
            }
            Commit("a copy saved", open => open.SaveCopy(shown, chosen.Path));
        }
        else
        {
            Commit("no copy after all", open => open.SaveCopy(shown, null));
        }
        // The dialogue it was asked from can still be up.
        if (smallerUp is null)
        {
            ToThePage();
        }
    }

    // The dialogue of Make Smaller… or of an archive's three steps as the library has it now: put up, changed, or
    // taken down.
    private void ChangeTheSmaller(QuorraWindow open)
    {
        if (open.Smaller() is not SmallerShown shown)
        {
            SmallerDialogue? gone = smallerUp;
            smallerUp = null;
            gone?.Leave();
        }
        else if (smallerUp is not null)
        {
            smallerUp.Become(shown);
        }
        else
        {
            Begin("the dialogue for a copy", () => ShowSmaller(open, shown));
        }
    }

    private async Task ShowSmaller(QuorraWindow over, SmallerShown shown)
    {
        SmallerDialogue? up = null;
        try
        {
            if (Area.XamlRoot is not null)
            {
                up = new SmallerDialogue(Area.XamlRoot, shown, name => (Style)Root.Resources[name],
                    () => system.TextScaleFactor, Guard, Commit, asksWhere => GoOn(over, asksWhere));
                smallerUp = up;
                await dialogs.Alone(up.Show);
            }
        }
        finally
        {
            // Where the library took it down there is nothing left to put away, and another can be up by now.
            if (ReferenceEquals(smallerUp, up))
            {
                smallerUp = null;
                Commit("the dialogue for a copy closed", open => open.CloseSmaller());
            }
        }
        ToThePage();
    }

    // The button that goes on, which is to the place for the file or to the next step.
    private void GoOn(QuorraWindow over, bool asksWhere)
    {
        if (!asksWhere)
        {
            Commit("the next step", open => open.SmallerGoes());
            return;
        }
        Begin("a copy from a dialogue", async () =>
        {
            if (over.SmallerGoes())
            {
                await SaveCopy(over);
            }
        });
    }

    // The dialogue that is a list, and what its answer leaves this window to do: the place of a copy that is made,
    // or the next step of the same one.
    private async Task AskAList(QuorraWindow over, uint act)
    {
        if (Area.XamlRoot is null)
        {
            return;
        }
        uint next = act;
        do
        {
            using AskedList? asked = over.ListOf(next);
            // Where there is none, the library has said why.
            Settle();
            if (asked is null)
            {
                return;
            }
            next = await AskOnce(over, asked, next);
        }
        while (next == Native.QUORRA_ACT_COPY_FOR_PEOPLE);
        if (next == Native.QUORRA_ACT_SAVE_COPY)
        {
            await SaveCopy(over);
            return;
        }
        ToThePage();
    }

    // One list, as often as files are chosen for it, and what is next to do.
    private async Task<uint> AskOnce(QuorraWindow over, AskedList asked, uint act)
    {
        uint next = Native.QUORRA_ACT_NOTHING;
        while (true)
        {
            ListAnswer? answer = null;
            await dialogs.Alone(async () => answer = await ListDialogue.Ask(Area.XamlRoot, asked,
                name => (Style)Root.Resources[name]));
            if (answer is { Other: true } && asked.FilesTitle.Length > 0)
            {
                IReadOnlyList<string> files = await ChosenFiles(asked.FilesEndings);
                over.AnsweredWithFiles(asked, answer.Ticks, files);
                continue;
            }
            if (answer is { Other: true })
            {
                Commit("a list answered", open => open.AnsweredOther(asked, answer.Row));
                // Of the people who are kept, the rest are shown again.
                return act == Native.QUORRA_ACT_COPY_FOR_PEOPLE ? act : next;
            }
            if (answer is not null)
            {
                Commit("a list answered", open => next = open.Answered(asked, answer.Ticks, answer.Row));
            }
            return next;
        }
    }

    // The settings before there is a document: what is changed holds here at once and in what is opened next.
    private void ChangeWithoutADocument(string what, Action<IHoldsSettings> change) => Guard(what, () =>
    {
        if (settings is not QuorraSettings kept)
        {
            return;
        }
        change(kept);
        quorra_ribbon begins = kept.Ribbon();
        if (begins.form != ribbonStands.form)
        {
            ribbonStands = begins;
            ribbon.KeepRoom(ribbonStands);
        }
        ShowCommands();
        // Whether files are remembered may have changed.
        startPage.Show();
    });

    // The settings, or what the document in front may do; the button of the second leads to the first. Without
    // a document there is the first alone.
    private async Task ShowSettings(QuorraWindow? over, uint act)
    {
        if (Area.XamlRoot is null || settingsUp is not null)
        {
            return;
        }
        int page = 0;
        while (act != Native.QUORRA_ACT_NOTHING)
        {
            using AskedList? asked = over is null ? settings?.Rows() : over.ListOf(act);
            if (asked is null)
            {
                break;
            }
            settingsUp = new SettingsDialogue(Area.XamlRoot, asked, page, name => (Style)Root.Resources[name],
                () => system.TextScaleFactor, Guard, over is null ? ChangeWithoutADocument : (what, change) => Commit(what, change),
                ChosenFolder);
            try
            {
                await dialogs.Alone(settingsUp.Show);
                (act, page) = settingsUp.Next;
            }
            finally
            {
                settingsUp = null;
            }
        }
        ToThePage();
    }

    // Another window's changes are heard from the first page on, which none of it waits for.
    private void WatchTheSettings()
    {
        if (settingsWatch is null && window?.SettingsFolder() is string folder)
        {
            settingsWatch = new SettingsWatch(folder, DispatcherQueue, Guard, () =>
            {
                window?.SettingsHeard();
                Settle();
            });
        }
    }

    // A folder chosen in the system's dialogue, or null where it was dismissed.
    private async Task<string?> ChosenFolder(string title)
    {
        var picker = new Windows.Storage.Pickers.FolderPicker { CommitButtonText = title };
        picker.FileTypeFilter.Add("*");
        WinRT.Interop.InitializeWithWindow.Initialize(picker, WinRT.Interop.WindowNative.GetWindowHandle(this));
        return (await picker.PickSingleFolderAsync())?.Path;
    }

    // A file of a kind chosen in the system's dialogue, or null where it was dismissed.
    private async Task<string?> ChosenFile(string kind)
    {
        var picker = new Windows.Storage.Pickers.FileOpenPicker();
        picker.FileTypeFilter.Add(kind);
        WinRT.Interop.InitializeWithWindow.Initialize(picker, WinRT.Interop.WindowNative.GetWindowHandle(this));
        StorageFile? chosen = await picker.PickSingleFileAsync();
        return chosen?.Path;
    }

    // Files of these kinds chosen in the system's dialogue; none where it was dismissed.
    private async Task<IReadOnlyList<string>> ChosenFiles(IReadOnlyList<string> kinds)
    {
        var picker = new Windows.Storage.Pickers.FileOpenPicker();
        foreach (string kind in kinds)
        {
            picker.FileTypeFilter.Add(kind);
        }
        WinRT.Interop.InitializeWithWindow.Initialize(picker, WinRT.Interop.WindowNative.GetWindowHandle(this));
        return (await picker.PickMultipleFilesAsync()).Select(file => file.Path).ToList();
    }

    // The notices this program is distributed under, whose words are the library's.
    private Task ShowNotices() => ShowACard("Third-Party Notices", new Microsoft.UI.Xaml.Controls.ScrollViewer
    {
        Content = new Microsoft.UI.Xaml.Controls.TextBlock
        {
            Text = CommandTable.Notices(),
            TextWrapping = TextWrapping.Wrap,
            IsTextSelectionEnabled = true,
        },
    });

    // Notices: what this program said, beginning at `about`, the line whose button asked for it.
    private Task ShowSaid(string? about) =>
        ShowACard("Notices", Notices.Page(Notices.Read(), about, name => (Style)Root.Resources[name]));

    // Words to read, and one button that puts them away.
    private async Task ShowACard(string title, FrameworkElement words)
    {
        if (Area.XamlRoot is null)
        {
            return;
        }
        var card = new Microsoft.UI.Xaml.Controls.ContentDialog
        {
            XamlRoot = Area.XamlRoot,
            Title = title,
            Content = words,
            CloseButtonText = "Close",
            DefaultButton = Microsoft.UI.Xaml.Controls.ContentDialogButton.Close,
        };
        await dialogs.Alone(async () => await Faces.WithWholeWords(card).ShowAsync());
        ToThePage();
    }

    // A dialogue's work begun from an event, which has nobody to hand an exception to: said as Guard
    // says one.
    private async void Begin(string what, Func<Task> work)
    {
        try
        {
            await work();
        }
        catch (QuorraException refused)
        {
            Broke($"{what}: {refused.Message}");
        }
        catch (Exception failed)
        {
            Broke($"{what}: {Inner(failed)}");
        }
    }

    // "Remove an Attached File…", the in-process windows' Edit menu entry (ADR 4147): the library
    // offers the names, as every window lists them (ADR 8494), this host's dialogue shows them, and
    // the one chosen is answered by its position. An empty offer was said by the library.
    private async Task RemoveAttached()
    {
        IReadOnlyList<string> names = Array.Empty<string>();
        Commit("a removal offered", open => names = open.OfferDetach());
        if (names.Count > 0 && Area.XamlRoot is not null)
        {
            var list = new Microsoft.UI.Xaml.Controls.ComboBox
            {
                Header = "The file to remove",
                ItemsSource = names,
                SelectedIndex = 0,
                HorizontalAlignment = HorizontalAlignment.Stretch,
            };
            var card = new Microsoft.UI.Xaml.Controls.ContentDialog
            {
                XamlRoot = Area.XamlRoot,
                Title = "Remove an Attached File",
                Content = list,
                PrimaryButtonText = "Remove",
                CloseButtonText = "Cancel",
                DefaultButton = Microsoft.UI.Xaml.Controls.ContentDialogButton.Close,
            };
            var result = Microsoft.UI.Xaml.Controls.ContentDialogResult.None;
            await dialogs.Alone(async () => result = await Faces.WithWholeWords(card).ShowAsync());
            int index = list.SelectedIndex;
            if (result == Microsoft.UI.Xaml.Controls.ContentDialogResult.Primary && index >= 0)
            {
                Commit("a file chosen to remove", open => open.Detach(index));
            }
        }
        ToThePage();
    }

    // What a person did to a control, carried to the window, and then what it owes: the controls
    // show what the fields took, which a format, a keystroke script or /MaxLen can make differ
    // from what was typed, and a calculation can change another field's.
    private void Commit(string what, Action<QuorraWindow> commit)
    {
        if (window is not QuorraWindow open)
        {
            return;
        }
        Guard(what, () =>
        {
            valuesRead = false;
            commit(open);
            Settle();
            // A value refused leaves the field as it was, of which nothing is owed, and the control beside it.
            if (InFront is QuorraWindow still && !valuesRead)
            {
                controls.Place(still.Controls(), scale);
            }
        });
    }

    // The frame XAML composes after the pictures changed is the one that shows them, so the
    // window is told they are on the screen from there and not from the line that set them.
    private void OnRendered(object? sender, object e)
    {
        CompositionTarget.Rendered -= OnRendered;
        presentOwed = false;
        Guard("a frame shown", () =>
        {
            window?.Presented();
            bool first = !framed;
            framed = true;
            Settle();
            if (first)
            {
                DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () => Guard("the settings watched", WatchTheSettings));
            }
        });
    }

    private void OnPageKeyDown(object sender, KeyRoutedEventArgs e)
    {
        // A key typed into a control over the page is the control's.
        if (Area.IsPage(e.OriginalSource) && !OwnKey(e))
        {
            tools.GiveUpWords();
            PressHeld(e);
        }
    }

    private void OnPageKeyUp(object sender, KeyRoutedEventArgs e) => LetGo();

    private void OnPageLostFocus(object sender, RoutedEventArgs e) => LetGo();

    private void LetGo() => Guard("a key let go", () =>
    {
        if (InFront is not null && window is not null)
        {
            window.LetGo();
            Settle();
        }
    });

    // A key pressed while the menus, the tools, the find bar or a panel have the keyboard: a chord
    // with Control or Alt, or a function key, means there what it means over the page. A plain key is
    // that control's, and so is every key typed into a control over the page.
    private void OnWindowKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (!e.Handled && OwnKey(e))
        {
            return;
        }
        bool chord = Held(VirtualKey.Control) || Held(VirtualKey.Menu)
            || (e.Key >= VirtualKey.F1 && e.Key <= VirtualKey.F24);
        if (!e.Handled && chord && !Area.Holds(e.OriginalSource))
        {
            PressHeld(e);
        }
    }

    // The keys that are about this window's own parts: F6 goes round them, Ctrl+F1 folds the ribbon, and
    // Alt with a letter reaches a tab that is not in sight. Whether the press was one of them.
    private bool OwnKey(KeyRoutedEventArgs e)
    {
        bool control = Held(VirtualKey.Control);
        bool alt = Held(VirtualKey.Menu);
        bool taken = false;
        Guard("a key of the tools", () =>
        {
            if (e.Key == VirtualKey.F6 && !control && !alt)
            {
                GoRound(Held(VirtualKey.Shift));
                taken = true;
            }
            else if (e.Key == VirtualKey.F1 && control && !alt && RibbonBar.Visibility == Visibility.Visible)
            {
                StepTheRibbon(Native.QUORRA_STEP_FOLD, 0);
                taken = true;
            }
            else if (alt && !control && e.Key is >= VirtualKey.A and <= VirtualKey.Z)
            {
                taken = ribbon.Reach((char)e.Key);
            }
        });
        e.Handled |= taken;
        return taken;
    }

    // F6: the keyboard goes from the tools to the bar of the task, to the panel, to the page, to the strip
    // beside it, to the line above it and round again, and backwards with Shift.
    private void GoRound(bool backwards)
    {
        bool Tool() => RibbonBar.Visibility == Visibility.Visible
            ? ribbon.TakeKeyboard()
            : (FocusManager.FindFirstFocusableElement(Tools.Visibility == Visibility.Visible ? Tools : Menu)
                as Microsoft.UI.Xaml.Controls.Control)?.Focus(FocusState.Keyboard) == true;
        bool Bar() => TaskOver.Visibility == Visibility.Visible
            && (FocusManager.FindFirstFocusableElement(TaskOver) as Microsoft.UI.Xaml.Controls.Control)
                ?.Focus(FocusState.Keyboard) == true;
        bool Panel() => Navigation.IsPaneOpen && PanelChoice.Focus(FocusState.Keyboard);
        bool Page() => startPage.Stands ? startPage.TakeKeyboard(FocusState.Keyboard) : Area.Focus(FocusState.Keyboard);
        var stops = new Func<bool>[] { Tool, Bar, Panel, Page, strip.TakeKeyboard, messages.TakeKeyboard };
        var at = FocusManager.GetFocusedElement(Root.XamlRoot) as DependencyObject;
        int from = 3;
        for (; at is not null; at = VisualTreeHelper.GetParent(at))
        {
            if (at == RibbonBar || at == RibbonOver || at == Tools || at == Menu)
            {
                from = 0;
                break;
            }
            if (at == TaskOver)
            {
                from = 1;
                break;
            }
            if (at == PanelChoice || at == PanelRows)
            {
                from = 2;
                break;
            }
            if (at == strip.Element)
            {
                from = 4;
                break;
            }
            if (at == messages.Element)
            {
                from = 5;
                break;
            }
        }
        for (int gone = 1; gone <= stops.Length; gone++)
        {
            if (stops[(from + (backwards ? stops.Length - gone : gone)) % stops.Length]())
            {
                return;
            }
        }
    }

    // A step the ribbon takes by itself, shown at once: a letter typed next is looked for in what stands.
    private void StepTheRibbon(uint step, int tab) => Guard("a tab of the tools", () =>
    {
        ribbonStands = QuorraWindow.RibbonStep(InFront, ribbonStands, step, tab);
        ribbon.Show(ribbonStands);
        Settle();
        ShowCommands();
    });

    // The menu bar, the row or the ribbon, as the document allows and the person chose. With `fill` what
    // stands there is made too; without, its room is kept and nothing more.
    private void ShowRooms(bool fill)
    {
        static Visibility If(bool there) => there ? Visibility.Visible : Visibility.Collapsed;
        ToolRooms rooms = ToolRooms.Of(allowed.Menu, allowed.Tools, tools.Hidden, ribbonStands.form == 1);
        bool back = (rooms.Row && Tools.Visibility == Visibility.Collapsed)
            || (rooms.Ribbon && RibbonBar.Visibility == Visibility.Collapsed);
        if (fill && (rooms.Row || rooms.Ribbon))
        {
            tools.Stand(rooms.Ribbon);
        }
        Menu.Visibility = If(rooms.Menu);
        Tools.Visibility = If(rooms.Row);
        tools.RowStands(rooms.Row);
        RibbonBar.Visibility = If(rooms.Ribbon);
        if (rooms.Menu && fill)
        {
            if (!menusBuilt)
            {
                menusBuilt = true;
                menus.Build(commands);
            }
            menus.Fill();
        }
        if (rooms.Ribbon)
        {
            ribbon.Show(ribbonStands);
        }
        else
        {
            RibbonOver.Visibility = Visibility.Collapsed;
        }
        if (back)
        {
            tools.Fit();
        }
    }

    // The press with all that is held, carried to the library's table. With Alt the library takes a
    // chord of that table alone, so that Alt+F4 still closes the window and Alt with a heading's
    // letter still opens its menu.
    private void PressHeld(KeyRoutedEventArgs e)
    {
        bool shift = Held(VirtualKey.Shift);
        if (Keys.Of(e.Key, shift) is not uint key)
        {
            return;
        }
        Guard("a key", () =>
        {
            uint? act = QuorraWindow.Press(
                InFront, key, shift, Held(VirtualKey.Control), Held(VirtualKey.Menu), out float by);
            if (act is uint left)
            {
                e.Handled = true;
                Settle();
                WindowAct(left, by);
            }
        });
    }

    // A key this window presses itself, then what only a window can do with what it left.
    private void Press(QuorraWindow open, uint key, bool shift, bool command)
    {
        uint act = open.Press(key, shift, command, out float by);
        Settle();
        WindowAct(act, by);
    }

    // A command chosen in a menu, or its button pressed.
    private void Do(int row) => Guard("a command", () =>
    {
        if (QuorraWindow.Choose(InFront, row, out float by) is uint act)
        {
            Settle();
            WindowAct(act, by);
        }
        else if (QuorraWindow.WhyNot(InFront, row) is string why)
        {
            Say(why);
        }
        ShowCommands();
    });

    // The same once the menu has closed, which gives the keyboard back to what had it: the page has it
    // next, and a command that opens the find bar or a dialogue moves it after that.
    private void FromAMenu(int row) => DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () =>
    {
        ToThePage();
        Do(row);
    });

    private void ToThePage()
    {
        if (!startPage.Stands || !startPage.TakeKeyboard(FocusState.Programmatic))
        {
            Area.Focus(FocusState.Programmatic);
        }
    }

    private void OnRootSizeChanged(object sender, SizeChangedEventArgs e) => Guard("the tools' room", () =>
    {
        tools.SetRoom(e.NewSize.Width - Tools.Padding.Left - Tools.Padding.Right);
        TakeTheSize(e.NewSize);
    });

    // The size a person gives the window is kept, which one that fills the screen has not (ADR 11275).
    private void TakeTheSize(Windows.Foundation.Size inside)
    {
        if (settings is not QuorraSettings kept
            || AppWindow.Presenter is not OverlappedPresenter { State: OverlappedPresenterState.Restored })
        {
            return;
        }
        bool first = lastInside is null;
        (uint width, uint height) = ((uint)Math.Round(inside.Width), (uint)Math.Round(inside.Height));
        lastInside = (width, height);
        if (InFront is not null || first)
        {
            kept.TakesSize(InFront, width, height);
        }
    }

    private void KeepTheSize()
    {
        if (settings is QuorraSettings kept && lastInside is (uint width, uint height))
        {
            string why = kept.ClosesAt(InFront, width, height);
            if (why.Length > 0)
            {
                Log(why);
            }
        }
    }

    // The menus, the tools and the find bar as the library says they stand, once after however many
    // calls came before it, and after what a frame needs.
    private void ShowCommands()
    {
        if (showingCommands)
        {
            return;
        }
        showingCommands = DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () =>
        {
            showingCommands = false;
            Guard("the commands shown", () =>
            {
                if (framed || atRest)
                {
                    TellTheHands();
                }
                QuorraWindow? front = InFront;
                ToolsShown? moved = front?.ToolsMoved(Navigation.IsPaneOpen);
                tools.Know(moved, front?.Strip ?? default);
                if (front is not null)
                {
                    ribbonStands = QuorraWindow.Ribbon(front);
                }
                ShowRooms(ToolRooms.MayBeFilled(front is not null, framed, atRest));
                byte[] states = QuorraWindow.CommandStates(front);
                menus.Show(states, new WordsNow(() => InFront));
                tools.Show(moved, states);
                find.Refresh();
            });
        });
    }

    // Something the line above the page offered: Notices opens at what that line said.
    private void FromTheLine(uint act, float by, string sentence)
    {
        if (act == Native.QUORRA_ACT_SAID)
        {
            Begin("what was said", () => ShowSaid(sentence));
            return;
        }
        StandOnWhatWasWritten();
        WindowAct(act, by);
    }

    // What only a window can do, after the library has done the rest.
    private void WindowAct(uint act, float by)
    {
        switch (act)
        {
            case Native.QUORRA_ACT_NOTHING:
                return;
            // The five a window without a document has too.
            case Native.QUORRA_ACT_OPEN_DOCUMENT:
                Begin("a file to open", OpenChosen);
                return;
            case Native.QUORRA_ACT_NOTICES:
                Begin("the notices", ShowNotices);
                return;
            case Native.QUORRA_ACT_SAID:
                Begin("what was said", () => ShowSaid(null));
                return;
            case Native.QUORRA_ACT_FIND_COMMAND:
                Guard("the list of commands", commandList.Open);
                return;
            case Native.QUORRA_ACT_PREFERENCES when InFront is null:
                Begin("the settings", () => ShowSettings(null, act));
                return;
            default:
                if (window is QuorraWindow open)
                {
                    WindowAct(open, act, by);
                }
                return;
        }
    }

    private void WindowAct(QuorraWindow open, uint act, float by)
    {
        switch (act)
        {
            case Native.QUORRA_ACT_SAVE_COPY:
                Begin("a copy", () => SaveCopy(open));
                return;
            case Native.QUORRA_ACT_CLEAN_COPY:
            case Native.QUORRA_ACT_EARLIER_STATES:
            case Native.QUORRA_ACT_LOCKED_COPY:
            case Native.QUORRA_ACT_UNLOCKED_COPY:
            case Native.QUORRA_ACT_COPY_FOR_PEOPLE:
            case Native.QUORRA_ACT_OPEN_RECENT:
            case Native.QUORRA_ACT_NEXT_ERRAND:
            case Native.QUORRA_ACT_PAGE_RANGE:
                Begin("a list to answer", () => AskAList(open, act));
                return;
            case Native.QUORRA_ACT_MAKE_SMALLER:
                // The window owes a SMALLER record once it has the bytes, at which Act puts the dialogue up.
                open.OpenSmaller();
                break;
            case Native.QUORRA_ACT_GO_TO_PAGE:
                // Tools that were hidden stand again by now, and a field is given the keyboard once it is
                // laid out.
                Settle();
                Root.UpdateLayout();
                tools.TypeAPage();
                return;
            case Native.QUORRA_ACT_FIND:
                find.Open();
                return;
            case Native.QUORRA_ACT_ATTACH_TO_DOCUMENT:
                Begin("a file to attach", () => Attach(open, false));
                return;
            case Native.QUORRA_ACT_ATTACH_TO_PAGE:
                Begin("a file to attach", () => Attach(open, true));
                return;
            case Native.QUORRA_ACT_DETACH:
                Begin("a file to remove", RemoveAttached);
                return;
            case Native.QUORRA_ACT_PRESENT:
            case Native.QUORRA_ACT_LEAVE_FULL_SCREEN:
                Present(open);
                break;
            case Native.QUORRA_ACT_RESTRICTIONS:
                Begin("what the document may do", () => ShowSettings(open, act));
                return;
            case Native.QUORRA_ACT_PANEL:
                panels.Toggle();
                break;
            case Native.QUORRA_ACT_SHOW_PANEL:
                panels.Show((int)by);
                break;
            case Native.QUORRA_ACT_SHOW_CHANGES:
                panels.ShowTheChanges((int)by);
                break;
            case Native.QUORRA_ACT_NEXT_DOCUMENT:
                (nuint count, nuint focused) = open.Strip;
                if (count > 0)
                {
                    open.Choose((focused + 1) % count);
                }
                break;
            case Native.QUORRA_ACT_CLOSE_DOCUMENT:
                tabCloses = true;
                if (open.CloseDocument())
                {
                    CloseWithTheTab();
                    return;
                }
                break;
            case Native.QUORRA_ACT_PREFERENCES:
                // The window owes a PREFERENCES record, at which Act puts the settings up.
                break;
            default:
                Broke($"no arm for the act {Library.ActName(act)}", "This window cannot do that yet.");
                return;
        }
        Settle();
    }

    private void OnPagePointerPressed(object sender, PointerRoutedEventArgs e)
    {
        if (!e.GetCurrentPoint(Area).Properties.IsLeftButtonPressed || !Area.IsPage(e.OriginalSource))
        {
            return;
        }
        if (ribbon.IsOverThePage)
        {
            StepTheRibbon(Native.QUORRA_STEP_PUT_AWAY, 0);
        }
        // Who goes on with the page has given up what they were typing in its field (ADR 11204).
        tools.GiveUpWords();
        Area.Focus(FocusState.Pointer);
        // The capture keeps a drag that leaves the area reporting to it; a capture refused, as
        // another element holding the pointer can refuse it, only shortens what the drag reports.
        Area.CapturePointer(e.Pointer);
        Point at = e.GetCurrentPoint(Area).Position;
        // The resting press of a finger or a pen is left unhandled, so that WinUI can make a long one of it.
        if (press.Begins(e.Pointer.PointerDeviceType is PointerDeviceType.Touch or PointerDeviceType.Pen, at.X, at.Y))
        {
            e.Handled = true;
            Pointer(at, Native.QUORRA_POINTER_PRESSED);
        }
    }

    private void OnPagePointerMoved(object sender, PointerRoutedEventArgs e)
    {
        Point at = e.GetCurrentPoint(Area).Position;
        if (press.IsDown)
        {
            GoesOn(e, at, Native.QUORRA_POINTER_DRAGGED);
            return;
        }
        e.Handled = true;
        Pointer(at, Native.QUORRA_POINTER_MOVED);
    }

    private void OnPagePointerReleased(object sender, PointerRoutedEventArgs e)
    {
        if (press.IsDown)
        {
            GoesOn(e, e.GetCurrentPoint(Area).Position, Native.QUORRA_POINTER_RELEASED);
            // Last, since the capture given back says that the press is lost.
            Area.ReleasePointerCapture(e.Pointer);
        }
    }

    // A press given back, or taken by another window or a menu: it is over, and the page is told no more of it.
    private void OnPagePointerLost(object sender, PointerRoutedEventArgs e) => press.Lost();

    private void GoesOn(PointerRoutedEventArgs e, Point at, uint action)
    {
        Tells tells = press.GoesOn(at.X, at.Y, action == Native.QUORRA_POINTER_RELEASED);
        if (tells == Tells.Nothing)
        {
            return;
        }
        e.Handled = true;
        if (tells == Tells.PressedFirst)
        {
            Pointer(new Point(press.Began.X, press.Began.Y), Native.QUORRA_POINTER_PRESSED);
        }
        Pointer(at, action);
    }

    // A right click, a long press of a finger or a pen, the menu key or Shift+F10: WinUI has one event for
    // them all, and says no point where it was a key. A field that is typed into has answered with its own
    // menu before it comes here.
    private void OnMenuAsked(UIElement sender, ContextRequestedEventArgs e)
    {
        if (InFront is not QuorraWindow open || scale <= 0)
        {
            return;
        }
        e.Handled = true;
        bool pointed = e.TryGetPosition(Area, out Point at);
        bool rested = press.IsDown;
        if (pointed && !press.GivesWayToAMenu())
        {
            return;
        }
        Guard("the menu under the pointer", () => Opens());
        void Opens()
        {
            Faces.PutTipsAway(Area);
            Rect? place = pointed ? new Rect(at.X, at.Y, 0, 0) : null;
            // The keyboard in a control over the page: what lies there is asked for, and the menu stands beside it.
            if (!pointed && !Area.IsPage(e.OriginalSource) && e.OriginalSource is FrameworkElement control)
            {
                Rect room = control.TransformToVisual(Area).TransformBounds(new Rect(0, 0, control.ActualWidth, control.ActualHeight));
                at = new Point(room.X + room.Width / 2, room.Y + room.Height / 2);
                place = room;
            }
            OfferedMenu? offered = place is null
                ? open.OpenMenu(Native.QUORRA_ASKED_WITH_THE_KEYBOARD, 0, 0, out bool waits)
                : open.OpenMenu(Native.QUORRA_ASKED_AT_POINT, (float)(at.X * scale), (float)(at.Y * scale), out waits);
            onceHeard = waits ? () => OnTheSame(open, Opens) : null;
            Settle();
            if (pointed && offered is { Pictured: > 0 })
            {
                place = pointerMenu.AtTheLine(open.Marks().Selection, at, scale);
            }
            if (offered is not null)
            {
                pointerMenu.Show(offered, place ?? pointerMenu.Beside(offered.Beside, scale), above: rested);
            }
        }
    }

    // A menu a worker had still to answer for, asked for again: not of another window's document.
    private void OnTheSame(QuorraWindow asked, Action again)
    {
        if (ReferenceEquals(InFront, asked))
        {
            again();
        }
    }

    // The menu for the pages chosen in the list of them. The keyboard goes back to the list, where the next
    // pages are chosen.
    private void OpenThePagesMenu(FrameworkElement beside, Point? at)
    {
        if (InFront is not QuorraWindow open)
        {
            return;
        }
        OfferedMenu? offered = open.OpenMenu(Native.QUORRA_ASKED_IN_THE_PAGES, 0, 0, out bool waits);
        onceHeard = waits ? () => OnTheSame(open, () => OpenThePagesMenu(beside, at)) : null;
        if (offered is not null)
        {
            pointerMenu.Show(offered, beside, at, row => FromAMenuUnderThePointer(row, () => panels.ToThePages()));
        }
    }

    // From the list of finds, which is made before the bar is.
    private void ToTheWords() => find.Open();

    // A line of that menu, once it has closed and the keyboard is the page's.
    private void FromThePointersMenu(int row) => FromAMenuUnderThePointer(row, ToThePage);

    // A line of a menu under the pointer, and where the keyboard goes: a command that opens a dialogue moves it
    // after that.
    private void FromAMenuUnderThePointer(int row, Action keyboard) => DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () =>
    {
        keyboard();
        Guard("a command", () =>
        {
            if (window is QuorraWindow open && open.ChooseInMenu(row, out float by) is uint act)
            {
                string? words = act == Native.QUORRA_ACT_FIND ? open.Needle() : null;
                Settle();
                if (words is not null)
                {
                    find.Open(words);
                }
                else
                {
                    WindowAct(act, by);
                }
            }
            ShowCommands();
        });
    });

    // The pointer in the area's logical pixels, told in device pixels as quorra_window_pointer takes it.
    private void Pointer(Point at, uint action)
    {
        if (window is not QuorraWindow open || scale <= 0)
        {
            return;
        }
        Guard("the pointer", () =>
        {
            // A script reads the keys held at the pointer's event (ADRs 1762, 2732).
            open.Keys(Held(VirtualKey.Shift), Held(VirtualKey.Control));
            Area.ShowCursor(open.Pointer((float)(at.X * scale), (float)(at.Y * scale), action), tools.Aim);
            Settle();
        });
    }

    private void OnPageWheel(object sender, PointerRoutedEventArgs e)
    {
        if (window is not QuorraWindow open || scale <= 0)
        {
            return;
        }
        e.Handled = true;
        PointerPoint point = e.GetCurrentPoint(Area);
        PointerPointProperties wheel = point.Properties;
        // Control and the wheel magnify about the pointer, as in the other three windows; a notch
        // is one line, and the window carries the fraction a high-resolution wheel or a precision
        // touchpad's pinch leaves (ADR 2152).
        if (Held(VirtualKey.Control) && !wheel.IsHorizontalMouseWheel)
        {
            float travel = (float)(wheel.MouseWheelDelta / Notch);
            float x = (float)(point.Position.X * scale);
            float y = (float)(point.Position.Y * scale);
            Guard("Control and the wheel", () =>
            {
                open.ZoomWheel(travel, Native.QUORRA_WHEEL_LINES, x, y);
                Settle();
            });
            return;
        }
        float distance = (float)(wheel.MouseWheelDelta / Notch * ScrollStep * scale);
        float atX = (float)(point.Position.X * scale);
        float atY = (float)(point.Position.Y * scale);
        Guard("the wheel", () =>
        {
            // A vertical notch away from the person is a positive delta and shows what is above,
            // which is a negative dy (quorra.h: a positive dy moves the content up); a horizontal
            // tilt to the right is a positive delta and shows what is to the right. Over an /F 3
            // picture that overflows its rectangle the wheel scrolls the picture (ADR 3901).
            if (wheel.IsHorizontalMouseWheel)
            {
                open.Wheel(distance, 0, atX, atY);
            }
            else
            {
                open.Wheel(0, -distance, atX, atY);
            }
            Settle();
        });
    }

    /// <summary>Whether a key is down as the event now handled came.</summary>
    internal static bool Held(VirtualKey key) =>
        InputKeyboardSource.GetKeyStateForCurrentThread(key).HasFlag(CoreVirtualKeyStates.Down);

    private void Copy(string text)
    {
        var package = new DataPackage();
        package.SetText(text);
        try
        {
            Clipboard.SetContent(package);
        }
        // Another program holding the clipboard open is the one failure the platform reports
        // here, and it is said rather than ended on.
        catch (COMException busy)
        {
            Broke($"the clipboard refused the copy: {busy.Message}", "This was not copied: another program is using the clipboard. Try it again.");
        }
    }

    // The one place a refusal from the library is handled: said, and the window carries on. Any
    // other exception an event handler meets — a COMException from WinUI, an overflow from a
    // checked cast, a viewer_ffi.dll of the wrong architecture (BadImageFormatException) — is said
    // the same way, its type in the inner words, where it used to end the process without a word (review 2396,
    // I03). App.UnhandledException says what escapes every Guard.
    private void Guard(string what, Action action)
    {
        try
        {
            action();
        }
        catch (QuorraException refused) when (refused.Status == Native.QUORRA_NO_WORKER)
        {
            Broke($"{what}: {refused.Message}",
                "The part of this program that reads documents is not there. Installing the program again brings it back.");
        }
        catch (QuorraException refused)
        {
            Broke($"{what}: {refused.Message}");
        }
        catch (Exception failed)
        {
            Broke($"{what}: {Inner(failed)}");
        }
    }

    /// <summary>The inner words of an exception: its message, and before it the type of one the library did
    /// not raise.</summary>
    internal static string Inner(Exception failed) =>
        failed is QuorraException ? failed.Message : $"{failed.GetType().Name}: {failed.Message}";

    /// <summary>Something went wrong inside this window. The person reads that it did, and the
    /// <paramref name="inner"/> words, which name functions, stand in the list of notices and the log
    /// (ADR 11276).</summary>
    internal void Broke(string inner) => Broke(inner, "Something in this window did not work. Notices has the details.");

    // The same where it is known what a person can no longer do, or can do about it.
    private void Broke(string inner, string sentence)
    {
        Library.Keep(inner);
        StatusLine.Text = sentence;
    }

    // Windows.System.Launcher on what an OPEN_FILE or OPEN_URI record named. Its answer comes after
    // this batch, so a file or a URL it did not open is handed back through
    // quorra_window_open_failed as a later call, and the library says it as the other windows
    // say a portal's failure after its call (ADRs 3217, 3219). The event-facing async void
    // contains its exceptions, as Dialogs.Start does.
    private async void Launch(uint kind, string handed)
    {
        string? why;
        try
        {
            bool launched = kind == Native.QUORRA_OWED_OPEN_FILE
                ? await Launcher.LaunchFileAsync(await StorageFile.GetFileFromPathAsync(handed))
                : await Launcher.LaunchUriAsync(new Uri(handed));
            why = launched ? null : "Windows has no program for it";
        }
        catch (Exception error)
        {
            Library.Keep($"a file or a link handed to Windows: {Inner(error)}");
            why = "Windows could not open it";
        }
        if (why is string refused)
        {
            Commit("the platform's opener", open => open.OpenFailed(handed, refused));
        }
    }

    // The status line, and the log beside it, which is the console as every window's is.
    private void Say(string sentence)
    {
        StatusLine.Text = sentence;
        Log(sentence);
    }

    private static void Log(string sentence) => Console.Error.WriteLine(sentence);
}
