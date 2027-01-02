// A file shown in its folder by the program that shows folders, with the file chosen in it.

using System.Runtime.InteropServices;
using System.Threading.Tasks;

namespace Quorra.App;

internal static partial class ItsFolder
{
    /// <summary>
    /// SHParseDisplayName: the item identifier list of a path, which the caller frees with CoTaskMemFree
    /// (Microsoft Learn, "SHParseDisplayName function (shlobj_core.h)").
    /// </summary>
    [LibraryImport("shell32.dll", StringMarshalling = StringMarshalling.Utf16)]
    private static partial int SHParseDisplayName(string path, nint binding, out nint item, uint asked, out uint found);

    /// <summary>
    /// SHOpenFolderAndSelectItems: with no children named, the item's own folder is opened and the item is
    /// chosen in it (Microsoft Learn, "SHOpenFolderAndSelectItems function (shlobj_core.h)").
    /// </summary>
    [LibraryImport("shell32.dll")]
    private static partial int SHOpenFolderAndSelectItems(nint item, uint count, nint children, uint flags);

    /// <summary>
    /// Opens the folder of a file with the file chosen, or throws what Windows answered. Not on the window's
    /// thread, which would stand still until the folder is there; .NET gives the other the COM both calls need.
    /// </summary>
    internal static Task Show(string path) => Task.Run(() =>
    {
        Marshal.ThrowExceptionForHR(SHParseDisplayName(path, 0, out nint item, 0, out _));
        try
        {
            Marshal.ThrowExceptionForHR(SHOpenFolderAndSelectItems(item, 0, 0, 0));
        }
        finally
        {
            Marshal.FreeCoTaskMem(item);
        }
    });
}
