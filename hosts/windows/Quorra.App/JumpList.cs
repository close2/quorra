// The files on the taskbar's own menu for this program, its jump list (ADR 11444): the last files, once the
// person said that they are to be remembered, and none that was forgotten.
//
// The list is made of links to this program with the file as its word, so it needs nothing registered with
// Windows, and it is this program's to take back. The interfaces are Windows' own, written out here since
// the Windows App SDK's class for it asks for an installed package.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;
using Microsoft.UI.Dispatching;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>Keeps the jump list to what the library remembers.</summary>
internal sealed class JumpList
{
    private readonly DispatcherQueue queue;
    private readonly Func<QuorraSettings?> settings;
    private readonly Action<string, Action> guard;
    private readonly Action<string> log;
    // Opened a moment ago, which the list on the disk may not have yet.
    private readonly List<string> opened = new();
    private bool due;

    internal JumpList(DispatcherQueue queue, Func<QuorraSettings?> settings, Action<string, Action> guard,
        Action<string> log)
    {
        this.queue = queue;
        this.settings = settings;
        this.guard = guard;
        this.log = log;
    }

    /// <summary>The person opened this file and wants it remembered.</summary>
    internal void Opened(string path)
    {
        opened.Remove(path);
        opened.Insert(0, path);
        Refresh();
    }

    /// <summary>This one is forgotten, or with null whatever the library's list has no more.</summary>
    internal void Forgotten(string? path)
    {
        if (path is null)
        {
            opened.Clear();
        }
        else
        {
            opened.Remove(path);
        }
        Refresh();
    }

    // Once after however many files, when this window has nothing more pressing.
    private void Refresh()
    {
        if (!due)
        {
            due = queue.TryEnqueue(DispatcherQueuePriority.Low, () => guard("the taskbar's list of files", Begin));
        }
    }

    private void Begin()
    {
        due = false;
        if (settings() is not QuorraSettings read || Environment.ProcessPath is not string program)
        {
            return;
        }
        using Starting? starting = Starting.Read(read);
        if (starting is null)
        {
            return;
        }
        string heading = starting.Words(Native.QUORRA_START_LAST_FILES);
        var listed = starting.Files.Where(file => !file.Gone).ToDictionary(file => file.Place, file => file.Name);
        List<(string Place, string Name)> files = opened.Where(listed.ContainsKey)
            .Concat(listed.Keys.Except(opened)).Select(place => (place, listed[place])).ToList();
        // The shell's objects want a thread of their kind, and Explorer may be slow to answer.
        var thread = new Thread(() =>
        {
            try
            {
                IReadOnlyList<string> removed = Shell.Write(program, heading, files);
                if (removed.Count > 0)
                {
                    queue.TryEnqueue(() => guard("files taken off the taskbar's list", () => Forget(removed)));
                }
            }
            catch (Exception failed) when (failed is COMException or UnauthorizedAccessException or InvalidCastException)
            {
                // Windows keeps no such lists where the person switched them off.
                queue.TryEnqueue(() => log($"the taskbar's list of files: {failed.Message}"));
            }
        }) { IsBackground = true };
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
    }

    // Remove from this list, in the jump list's own menu, is a person's word that the file be forgotten.
    // Windows says it once, and a list that had it again would be refused.
    private void Forget(IReadOnlyList<string> removed)
    {
        foreach (string place in removed)
        {
            opened.Remove(place);
            using Starting? starting = settings() is QuorraSettings read ? Starting.Read(read) : null;
            int row = starting?.Files.Select(file => file.Place).ToList().IndexOf(place) ?? -1;
            if (row >= 0)
            {
                log(starting!.Forget(row));
            }
        }
    }

    private static class Shell
    {
        // What a link's words and its tip hold at most (INFOTIPSIZE).
        private const int MostWords = 1023;

        // Writes the list, or takes it away where there are no files; answers what the person took off the
        // last one.
        internal static IReadOnlyList<string> Write(string program, string heading,
            IReadOnlyList<(string Place, string Name)> files)
        {
            var list = (ICustomDestinationList)Made("77f10cf0-3db5-4966-b520-b7c54fd35ed6");
            Guid array = typeof(IObjectArray).GUID;
            var gone = (IObjectArray)list.BeginList(out _, ref array);
            var removed = new List<string>();
            Guid link = typeof(IShellLinkW).GUID;
            for (uint at = 0; at < gone.GetCount(); at++)
            {
                removed.Add(PlaceOf((IShellLinkW)gone.GetAt(at, ref link)));
            }
            var links = (IObjectCollection)Made("2d3468c1-36a7-43b6-ac24-d3f02fd9607a");
            foreach ((string place, string name) in files.Where(file => !removed.Contains(file.Place)))
            {
                if (place.Length + 2 <= MostWords)
                {
                    links.AddObject(Link(program, place, name));
                }
            }
            if (((IObjectArray)links).GetCount() > 0)
            {
                list.AppendCategory(heading, (IObjectArray)links);
                list.CommitList();
            }
            else
            {
                list.AbortList();
                list.DeleteList(null);
            }
            return removed;
        }

        private static object Made(string of) =>
            Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid(of), true)!)!;

        private static IShellLinkW Link(string program, string place, string name)
        {
            var link = (IShellLinkW)Made("00021401-0000-0000-C000-000000000046");
            link.SetPath(program);
            // No file on Windows has a quotation mark in its name.
            link.SetArguments($"\"{place}\"");
            link.SetDescription(place);
            link.SetIconLocation(program, 0);
            // PKEY_Title, the words the menu shows.
            var title = new PropertyKey { Of = new Guid("F29F85E0-4FF9-1068-AB91-08002B27B3D9"), Number = 2 };
            // VT_LPWSTR; the store takes a copy.
            var value = new PropertyValue { Kind = 31, Words = Marshal.StringToCoTaskMemUni(name) };
            try
            {
                var store = (IPropertyStore)link;
                store.SetValue(ref title, ref value);
                store.Commit();
            }
            finally
            {
                Marshal.FreeCoTaskMem(value.Words);
            }
            return link;
        }

        private static string PlaceOf(IShellLinkW link)
        {
            var words = new char[MostWords + 1];
            link.GetArguments(words, words.Length);
            return new string(words, 0, Math.Max(0, Array.IndexOf(words, '\0'))).Trim('"');
        }
    }

    [ComImport, Guid("6332debf-87b5-4670-90c0-5e57b408a49e"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface ICustomDestinationList
    {
        void SetAppID([MarshalAs(UnmanagedType.LPWStr)] string name);
        [return: MarshalAs(UnmanagedType.Interface)]
        object BeginList(out uint slots, ref Guid kind);
        void AppendCategory([MarshalAs(UnmanagedType.LPWStr)] string heading, IObjectArray links);
        void AppendKnownCategory(int category);
        void AddUserTasks(IObjectArray tasks);
        void CommitList();
        [return: MarshalAs(UnmanagedType.Interface)]
        object GetRemovedDestinations(ref Guid kind);
        void DeleteList([MarshalAs(UnmanagedType.LPWStr)] string? name);
        void AbortList();
    }

    [ComImport, Guid("92CA9DCD-5622-4bba-A805-5E9F541BD8C9"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IObjectArray
    {
        uint GetCount();
        [return: MarshalAs(UnmanagedType.Interface)]
        object GetAt(uint at, ref Guid kind);
    }

    // IObjectArray's two calls stand before its own.
    [ComImport, Guid("5632b1a4-e38a-400a-928a-d4cd63230295"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IObjectCollection
    {
        uint GetCount();
        [return: MarshalAs(UnmanagedType.Interface)]
        object GetAt(uint at, ref Guid kind);
        void AddObject([MarshalAs(UnmanagedType.Interface)] object one);
        void AddFromArray(IObjectArray from);
        void RemoveObjectAt(uint at);
        void Clear();
    }

    [ComImport, Guid("000214F9-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IShellLinkW
    {
        void GetPath([Out, MarshalAs(UnmanagedType.LPArray)] char[] into, int room, nint found, uint how);
        nint GetIDList();
        void SetIDList(nint list);
        void GetDescription([Out, MarshalAs(UnmanagedType.LPArray)] char[] into, int room);
        void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string words);
        void GetWorkingDirectory([Out, MarshalAs(UnmanagedType.LPArray)] char[] into, int room);
        void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string folder);
        void GetArguments([Out, MarshalAs(UnmanagedType.LPArray)] char[] into, int room);
        void SetArguments([MarshalAs(UnmanagedType.LPWStr)] string words);
        ushort GetHotkey();
        void SetHotkey(ushort key);
        int GetShowCmd();
        void SetShowCmd(int how);
        void GetIconLocation([Out, MarshalAs(UnmanagedType.LPArray)] char[] into, int room, out int index);
        void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string file, int index);
        void SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string path, uint reserved);
        void Resolve(nint window, uint how);
        void SetPath([MarshalAs(UnmanagedType.LPWStr)] string path);
    }

    [ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IPropertyStore
    {
        uint GetCount();
        void GetAt(uint at, out PropertyKey key);
        void GetValue(ref PropertyKey key, out PropertyValue value);
        void SetValue(ref PropertyKey key, ref PropertyValue value);
        void Commit();
    }

    [StructLayout(LayoutKind.Sequential, Pack = 4)]
    private struct PropertyKey
    {
        internal Guid Of;
        internal uint Number;
    }

    // PROPVARIANT: the kind, three words that are nothing, and a union of two pointers' size.
    [StructLayout(LayoutKind.Sequential)]
    private struct PropertyValue
    {
        internal ushort Kind;
        private readonly ushort first;
        private readonly ushort second;
        private readonly ushort third;
        internal nint Words;
        private readonly nint rest;
    }
}
