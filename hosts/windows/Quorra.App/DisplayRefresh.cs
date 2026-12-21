// How often the display refreshes, for the one place the window needs it: how long a zoom command's
// old picture is held before the scaled stand-in takes over (A657, ADR 2510).

using System.Runtime.InteropServices;

namespace Quorra.App;

/// <summary>The refresh rate of the screen the window is on, in the unit the library takes it in.</summary>
internal static unsafe partial class DisplayRefresh
{
    /// <summary>MonitorFromWindow's MONITOR_DEFAULTTONEAREST: a window off every screen is given the nearest.</summary>
    private const uint DefaultToNearest = 2;

    /// <summary>EnumDisplaySettings' ENUM_CURRENT_SETTINGS: the mode the screen is in now.</summary>
    private const int CurrentSettings = -1;

    /// <summary>RECT.</summary>
    [StructLayout(LayoutKind.Sequential)]
    private struct Rect
    {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
    }

    /// <summary>MONITORINFOEXW: the monitor's rectangles and the device name EnumDisplaySettings takes.</summary>
    [StructLayout(LayoutKind.Sequential)]
    private struct MonitorInfo
    {
        public uint Size;
        public Rect Monitor;
        public Rect Work;
        public uint Flags;
        public fixed char Device[32];
    }

    /// <summary>
    /// DEVMODEW, 220 bytes: only the display frequency is read, and every field before it is laid
    /// out so that it lands where the structure puts it.
    /// </summary>
    [StructLayout(LayoutKind.Sequential)]
    private struct DisplayMode
    {
        public fixed char DeviceName[32];
        public ushort SpecVersion;
        public ushort DriverVersion;
        public ushort Size;
        public ushort DriverExtra;
        public uint Fields;
        public int PositionX;
        public int PositionY;
        public uint DisplayOrientation;
        public uint DisplayFixedOutput;
        public short Color;
        public short Duplex;
        public short YResolution;
        public short TrueTypeOption;
        public short Collate;
        public fixed char FormName[32];
        public ushort LogPixels;
        public uint BitsPerPel;
        public uint PelsWidth;
        public uint PelsHeight;
        public uint DisplayFlags;
        public uint DisplayFrequency;
        public uint IcmMethod;
        public uint IcmIntent;
        public uint MediaType;
        public uint DitherType;
        public uint Reserved1;
        public uint Reserved2;
        public uint PanningWidth;
        public uint PanningHeight;
    }

    [LibraryImport("user32.dll")]
    private static partial nint MonitorFromWindow(nint window, uint flags);

    [LibraryImport("user32.dll", EntryPoint = "GetMonitorInfoW")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool GetMonitorInfo(nint monitor, MonitorInfo* info);

    [LibraryImport("user32.dll", EntryPoint = "EnumDisplaySettingsW")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool EnumDisplaySettings(char* device, int mode, DisplayMode* settings);

    /// <summary>
    /// The refresh in millihertz of the screen <paramref name="window"/> is on — the monitor
    /// MonitorFromWindow names, its current mode's frequency — or 0 where Windows states none (it
    /// answers 0 or 1 for "the hardware's default", which is no rate), and the library then holds
    /// for a sixtieth of a second. Read from the window's own monitor rather than the primary, so
    /// that a window on a 144 Hz screen beside a 60 Hz one holds for its own refresh (review 2396, I06).
    /// </summary>
    internal static uint Millihertz(nint window)
    {
        nint monitor = MonitorFromWindow(window, DefaultToNearest);
        if (monitor == 0)
        {
            return 0;
        }
        var info = new MonitorInfo { Size = (uint)sizeof(MonitorInfo) };
        if (!GetMonitorInfo(monitor, &info))
        {
            return 0;
        }
        var mode = new DisplayMode { Size = (ushort)sizeof(DisplayMode) };
        if (!EnumDisplaySettings(info.Device, CurrentSettings, &mode))
        {
            return 0;
        }
        uint hertz = mode.DisplayFrequency;
        return hertz > 1 ? hertz * 1000u : 0u;
    }
}
