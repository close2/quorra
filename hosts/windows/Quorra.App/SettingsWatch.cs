// What another window of this person's changes is heard here: the folder of the settings is watched from
// the first page on, and the library reads what is different in it (ADRs 11346 and 11419).
using System;
using System.IO;
using System.Threading;
using Microsoft.UI.Dispatching;

namespace Quorra.App;

/// <summary>Says so when a file of settings was written, put in place or taken away.</summary>
internal sealed class SettingsWatch : IDisposable
{
    private readonly string folder;
    private readonly DispatcherQueue queue;
    private readonly Action<string, Action> guard;
    private readonly Action heard;
    private FileSystemWatcher? watcher;
    // 1 while a word of it is under way: one write is several events, and is read once.
    private int told;
    private bool over;

    /// <summary>Watches <paramref name="folder"/>, which need not be there yet, and calls
    /// <paramref name="heard"/> on <paramref name="queue"/>'s thread, whose own this is made on.</summary>
    internal SettingsWatch(string folder, DispatcherQueue queue, Action<string, Action> guard, Action heard)
    {
        this.folder = Path.GetFullPath(folder);
        this.queue = queue;
        this.guard = guard;
        this.heard = heard;
        Begin();
    }

    public void Dispose()
    {
        over = true;
        watcher?.Dispose();
        watcher = null;
    }

    // The folder, or while it is not there the nearest one above it, for the next folder on the way.
    private void Begin()
    {
        string at = folder;
        while (!Directory.Exists(at) && Path.GetDirectoryName(at) is string above)
        {
            at = above;
        }
        bool there = at == folder;
        watcher?.Dispose();
        watcher = there
            ? new FileSystemWatcher(at, "*.txt") { NotifyFilter = NotifyFilters.FileName | NotifyFilters.LastWrite | NotifyFilters.Size }
            : new FileSystemWatcher(at) { NotifyFilter = NotifyFilters.DirectoryName };
        watcher.Created += (_, _) => Tell(!there);
        watcher.Renamed += (_, _) => Tell(!there);
        watcher.Changed += (_, _) => Tell(!there);
        watcher.Deleted += (_, _) => Tell(!there);
        // Too much at once to be told apart, or a folder that went away: looked at from the start.
        watcher.Error += (_, _) => Tell(true);
        watcher.EnableRaisingEvents = true;
        // It came between the look and the watch.
        if (!there && Directory.Exists(folder))
        {
            Tell(true);
        }
    }

    // On a thread of the watcher's.
    private void Tell(bool again)
    {
        if (!again && Interlocked.Exchange(ref told, 1) == 1)
        {
            return;
        }
        queue.TryEnqueue(DispatcherQueuePriority.Low, () =>
        {
            if (!again)
            {
                Volatile.Write(ref told, 0);
            }
            if (over)
            {
                return;
            }
            guard("a change of the settings", () =>
            {
                if (again)
                {
                    Begin();
                }
                heard();
            });
        });
    }
}
