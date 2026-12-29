// What a press on the page is about, from its beginning to its end (ADR 11212 point 11). A press takes
// the marking away, and a long press asks what can be done with the marked words, so a finger's or a
// pen's press is not told to the page before it moves or is lifted. No XAML here, so that
// hosts/windows/Quorra.Chrome.Tests runs it on any host.
using System;

namespace Quorra.App;

/// <summary>What the page is told when a press goes on.</summary>
internal enum Tells
{
    /// <summary>Nothing.</summary>
    Nothing,
    /// <summary>The press that waited, where it began, and then this.</summary>
    PressedFirst,
    /// <summary>This.</summary>
    This,
}

/// <summary>The press that is down on the page.</summary>
internal sealed class RestingPress
{
    /// <summary>How far a finger may stray, in logical pixels, and still be resting. The GTK and the Qt
    /// window's number.</summary>
    internal const double Stray = 12;

    private enum State
    {
        None,
        Told,
        Waits,
    }

    private State state;

    /// <summary>Where the press began, in logical pixels.</summary>
    internal (double X, double Y) Began { get; private set; }

    /// <summary>Whether a press is down that is the page's.</summary>
    internal bool IsDown => state != State.None;

    /// <summary>A press begins; whether the page is told of it now.</summary>
    internal bool Begins(bool byTouch, double x, double y)
    {
        Began = (x, y);
        state = byTouch ? State.Waits : State.Told;
        return !byTouch;
    }

    /// <summary>The press has moved to a point or is lifted there.</summary>
    internal Tells GoesOn(double x, double y, bool lifted)
    {
        State was = state;
        if (was == State.Waits && !lifted && Math.Sqrt(Math.Pow(x - Began.X, 2) + Math.Pow(y - Began.Y, 2)) < Stray)
        {
            return Tells.Nothing;
        }
        if (was != State.None)
        {
            state = lifted ? State.None : State.Told;
        }
        return was switch
        {
            State.Told => Tells.This,
            State.Waits => Tells.PressedFirst,
            _ => Tells.Nothing,
        };
    }

    /// <summary>A menu is asked for at a point: whether it opens. A press that rests becomes that menu and
    /// is none of the page's any more; one that drags goes on dragging.</summary>
    internal bool GivesWayToAMenu()
    {
        if (state == State.Told)
        {
            return false;
        }
        state = State.None;
        return true;
    }

    /// <summary>The press went to another window or to nobody.</summary>
    internal void Lost() => state = State.None;
}
