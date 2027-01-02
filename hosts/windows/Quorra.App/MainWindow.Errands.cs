// An errand done where no document is on the screen, and what this program does with a file that was written
// (ADRs 11657 to 11659 and 11685).
//
// The errand has a quorra_window of its own that is never given a size, so that no page of it is drawn. It
// stands in `window`, where its dialogues and its line are served from as a document's are, and everything that
// is about a document on the screen asks `InFront`, which has none meanwhile.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Quorra.Interop;
using Windows.ApplicationModel.DataTransfer;
using StorageFile = Windows.Storage.StorageFile;
using StorageFolder = Windows.Storage.StorageFolder;
using FolderLauncherOptions = Windows.System.FolderLauncherOptions;
using Launcher = Windows.System.Launcher;

namespace Quorra.App;

public sealed partial class MainWindow
{
    private IReadOnlyList<Errand>? errands;
    // Whether `window` is an errand's and no document's.
    private bool errandStands;
    // The words this program was started with, without an errand and its file: another begins under the same.
    private IReadOnlyList<string> besides = Array.Empty<string>();
    // Windows' own sheet for sending, and the file it is asked for.
    private DataTransferManager? sharing;
    // The window that was told what this program does with a file.
    private QuorraWindow? toldHands;
    private StorageFile? shared;

    // The document's window, or null while there is none or an errand is done without one.
    private QuorraWindow? InFront => errandStands ? null : window;

    // Read for the first tile or the first word that names one, and for no document.
    private IReadOnlyList<Errand> Errands => errands ??= ErrandTable.Read();

    // A tile was pressed: which file?
    private void ChooseFor(Errand errand) => Begin(errand.Name, async () =>
    {
        if (!StillAtWork() && await ChosenFile(".pdf") is string path)
        {
            BeginHere(errand, path);
        }
        ToThePage();
    });

    private void DropFor(Errand errand, DragEventArgs e) => Begin(errand.Name, async () =>
    {
        if (!StillAtWork() && (await Dropped(e)).FirstOrDefault() is string path)
        {
            BeginHere(errand, path);
        }
    });

    // The errand with this file, in the place of the one before it.
    private void BeginHere(Errand errand, string path) => Guard(errand.Name, () =>
    {
        if (settings is not QuorraSettings words || InFront is not null)
        {
            return;
        }
        QuorraWindow opened;
        try
        {
            opened = QuorraWindow.Open(path, words);
        }
        catch (QuorraException refused)
        {
            Broke($"{errand.Name}: {refused.Message}", $"{Path.GetFileName(path)} cannot be opened.");
            return;
        }
        opened.Begin(errand);
        if (errand.OnThePages)
        {
            Stand(opened);
            return;
        }
        PutTheErrandAway();
        window = opened;
        errandStands = true;
        TellTheHands();
        messages.Foresee(WindowRoom.Scale(WinRT.Interop.WindowNative.GetWindowHandle(this)));
        Settle();
    });

    // The window of an errand that is over, with the line at its end.
    private void PutTheErrandAway()
    {
        if (!errandStands)
        {
            return;
        }
        errandStands = false;
        timer.Stop();
        window?.Dispose();
        window = null;
        messages.PutAway();
        ShowTheWork();
    }

    // Whether a copy is being made that another errand or a document here would end, which is then said.
    private bool StillAtWork()
    {
        bool works = errandStands && window is { Work: not Native.QUORRA_WORK_NOTHING };
        if (works)
        {
            Say(ErrandTable.Words(Native.QUORRA_ERRAND_ONE_AT_A_TIME));
        }
        return works;
    }

    // What the start page says while an archive copy is made; any other has a line of its own above the page.
    private void ShowTheWork() =>
        startPage.Works(errandStands && window is { Work: Native.QUORRA_WORK_ARCHIVE });

    private void StopTheWork() => Guard("the work stopped", () =>
    {
        if (errandStands && window is QuorraWindow open)
        {
            Press(open, Native.QUORRA_KEY_ESCAPE, true, false);
            ToThePage();
        }
    });

    // The records an errand's window owes that are for a person; the others are about pages nobody sees.
    private static bool IsForAnErrand(uint kind) => kind
        is Native.QUORRA_OWED_SAID
        or Native.QUORRA_OWED_PASSWORD
        or Native.QUORRA_OWED_QUESTION
        or Native.QUORRA_OWED_ARCHIVE
        or Native.QUORRA_OWED_SMALLER
        or Native.QUORRA_OWED_CLIPBOARD
        or Native.QUORRA_OWED_SHOW_FILE
        or Native.QUORRA_OWED_SEND_FILE
        or Native.QUORRA_OWED_BEGIN_ERRAND
        or Native.QUORRA_OWED_CLOSE;

    // Open, at the end of an errand, has the library open the new file beside the one it was made of. That one
    // was never to be seen: it goes, and the window is the new file's.
    private void StandOnWhatWasWritten()
    {
        if (!errandStands || window is not QuorraWindow open || open.Strip.Count < 2)
        {
            return;
        }
        open.Choose(0);
        _ = open.CloseDocument();
        errandStands = false;
        ShowTheWork();
        ApplyChrome(open.Chrome, null);
        Title = open.Title;
        Stand(open);
        ToThePage();
    }

    // What this program does with a written file, said once of each window. Asking Windows whether it has a
    // sheet for sending is no part of a launch: a document's window is told once its first page is there.
    private void TellTheHands()
    {
        if (window is not QuorraWindow open || ReferenceEquals(open, toldHands))
        {
            return;
        }
        toldHands = open;
        open.Hands(Native.QUORRA_HAND_SHOWS | Native.QUORRA_HAND_GOES_ON
            | (DataTransferManager.IsSupported() ? Native.QUORRA_HAND_SENDS : 0u));
    }

    // Next…: here where no document is open, and otherwise in a window beside this one, whose document stays.
    private void GoOnWith(int place, string path)
    {
        Errand errand = Errands[place];
        if (errandStands)
        {
            // From the queue: the window whose records are being read here goes.
            DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () =>
            {
                if (!StillAtWork())
                {
                    BeginHere(errand, path);
                }
            });
            return;
        }
        Another(besides.Append(ErrandTable.CommandWord).Append(errand.Word).Append(path));
    }

    // This program once more, with these words.
    private static void Another(IEnumerable<string> words)
    {
        if (Environment.ProcessPath is string program)
        {
            Process.Start(new ProcessStartInfo(program, words))?.Dispose();
        }
    }

    private async Task ShowInFolder(string path)
    {
        try
        {
            StorageFile file = await StorageFile.GetFileFromPathAsync(path);
            StorageFolder folder = await StorageFolder.GetFolderFromPathAsync(Path.GetDirectoryName(path));
            var marks = new FolderLauncherOptions();
            marks.ItemsToSelect.Add(file);
            if (await Launcher.LaunchFolderAsync(folder, marks))
            {
                return;
            }
            Library.Keep($"{folder.Path}: Windows did not open it");
        }
        catch (Exception failed)
        {
            Library.Keep($"{path}: {Inner(failed)}");
        }
        Say($"The folder of {Path.GetFileName(path)} was not shown.");
    }

    // The sheet of Windows with which a file is sent, over this window.
    private async Task Send(string path)
    {
        nint own = WinRT.Interop.WindowNative.GetWindowHandle(this);
        try
        {
            shared = await StorageFile.GetFileFromPathAsync(path);
            if (sharing is null)
            {
                sharing = DataTransferManagerInterop.GetForWindow(own);
                sharing.DataRequested += (_, asked) =>
                {
                    if (shared is StorageFile file)
                    {
                        // A sheet without a title is refused by Windows.
                        asked.Request.Data.Properties.Title = file.Name;
                        asked.Request.Data.SetStorageItems(new[] { file });
                    }
                };
            }
            DataTransferManagerInterop.ShowShareUIForWindow(own);
        }
        catch (Exception failed)
        {
            Broke($"{path}: {Inner(failed)}", $"{Path.GetFileName(path)} was not sent: Windows showed no way to do it.");
        }
    }
}
