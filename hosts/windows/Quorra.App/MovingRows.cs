// The rows of a long list in the side panel (ADRs 11422, 11513). The library holds what they say and tells what
// moved; the window's list has as many places, and reads a row as it draws it.

using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Linq;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;

namespace Quorra.App;

/// <summary>A place in the list and nothing else: what stands there is read as it is drawn.</summary>
internal sealed class ListRow
{
}

/// <summary>The places of one list, kept as many as the library has rows.</summary>
internal sealed class MovingRows
{
    // How many rows may come and go one by one; more are given to the list together.
    private const int OneByOne = 400;

    private readonly ListView list;
    private readonly string name;
    private ObservableCollection<ListRow> rows = new();

    /// <summary>No rows yet in <paramref name="list"/>, which a fault calls <paramref name="name"/>.</summary>
    internal MovingRows(ListView list, string name)
    {
        this.list = list;
        this.name = name;
        list.ItemsSource = rows;
    }

    /// <summary>How many there are.</summary>
    internal int Count => rows.Count;

    /// <summary>The place at <paramref name="at"/>, for the list to bring into sight.</summary>
    internal ListRow this[int at] => rows[at];

    /// <summary>The window's rows brought to the library's <paramref name="now"/>, and those on the screen that say
    /// something else given to <paramref name="paint"/>. Whether the row with the keyboard may have gone.</summary>
    internal bool Take(int now, bool anew, IReadOnlyList<RowsMoved> changes, Action<SelectorItem, int> paint)
    {
        if (anew)
        {
            Give(Enumerable.Range(0, now).Select(_ => new ListRow()));
            return true;
        }
        int many = changes.Sum(move => Math.Abs(move.Added - move.Removed));
        bool lost = many > OneByOne ? MoveTogether(changes) : MoveOneByOne(changes, paint);
        if (rows.Count != now)
        {
            throw new QuorraException($"{name} has {now} rows and the window {rows.Count}");
        }
        return lost;
    }

    private void Give(IEnumerable<ListRow> all)
    {
        rows = new ObservableCollection<ListRow>(all);
        list.ItemsSource = rows;
    }

    // Every row the list is told of one by one costs it a little, and a search that finds one of fifty thousand
    // would hold the window up: the list is given its rows anew, at the row that was at its top.
    private bool MoveTogether(IReadOnlyList<RowsMoved> changes)
    {
        int top = (list.ItemsPanelRoot as ItemsStackPanel)?.FirstVisibleIndex ?? -1;
        ListRow? held = top >= 0 && top < rows.Count ? rows[top] : null;
        var all = new List<ListRow>(rows);
        foreach (RowsMoved move in changes)
        {
            all.RemoveRange(move.At, move.Removed);
            all.InsertRange(move.At, Enumerable.Range(0, move.Added).Select(_ => new ListRow()));
        }
        Give(all);
        if (held is not null && rows.Contains(held))
        {
            list.ScrollIntoView(held, ScrollIntoViewAlignment.Leading);
        }
        return true;
    }

    private bool MoveOneByOne(IReadOnlyList<RowsMoved> changes, Action<SelectorItem, int> paint)
    {
        bool fewer = false;
        var other = new HashSet<ListRow>(ReferenceEqualityComparer.Instance);
        foreach (RowsMoved move in changes)
        {
            int stay = Math.Min(move.Removed, move.Added);
            for (int row = move.At; row < move.At + stay; row++)
            {
                other.Add(rows[row]);
            }
            for (int gone = stay; gone < move.Removed; gone++)
            {
                rows.RemoveAt(move.At + stay);
                fewer = true;
            }
            for (int come = stay; come < move.Added; come++)
            {
                rows.Insert(move.At + come, new ListRow());
            }
        }
        if (other.Count > 0 && list.ItemsPanelRoot is Panel panel)
        {
            foreach (ListViewItem item in panel.Children.OfType<ListViewItem>())
            {
                if (list.ItemFromContainer(item) is ListRow row && other.Contains(row))
                {
                    paint(item, rows.IndexOf(row));
                }
            }
        }
        return fewer;
    }
}
