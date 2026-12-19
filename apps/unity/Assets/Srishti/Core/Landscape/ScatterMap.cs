using System;
using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;

namespace Srishti.Core.Landscape
{
    public interface IScattered
    {
        /// <summary>Place in tiles.</summary>
        float X { get; }
        float Y { get; }
        /// <summary>Seen only from close by.</summary>
        bool IsSmall { get; }
    }

    /// <summary>Everything of one sort that is strewn over a world, sorted by square cells so that what lies around a
    /// place is found fast.</summary>
    public sealed class ScatterMap<T> where T : struct, IScattered
    {
        /// <summary>Tiles along a cell's side.</summary>
        public const int CellTiles = 4;

        readonly int[] _starts;

        /// <summary>The large ones cell by cell, then from <see cref="SmallFrom"/> on the small ones cell by cell.</summary>
        public readonly T[] All;
        /// <summary>The ground under each, in metres.</summary>
        public readonly float[] Ground;
        public readonly int SmallFrom;
        public readonly int Columns, Rows;

        ScatterMap(HeightField heights, List<T>[] cells)
        {
            (Columns, Rows) = Grid(heights);
            var all = new List<T>();
            _starts = new int[cells.Length * 2 + 1];
            for (var part = 0; part < 2; part++)
                for (var i = 0; i < cells.Length; i++)
                {
                    _starts[part * cells.Length + i] = all.Count;
                    foreach (var one in cells[i])
                        if (one.IsSmall == (part == 1)) all.Add(one);
                }
            _starts[cells.Length * 2] = all.Count;
            SmallFrom = _starts[cells.Length];
            All = all.ToArray();
            Ground = new float[All.Length];
        }

        static (int Columns, int Rows) Grid(HeightField heights) =>
            ((heights.Width + CellTiles - 1) / CellTiles, (heights.Height + CellTiles - 1) / CellTiles);

        /// <param name="fill">Adds what lies on one tile. Called from several threads.</param>
        /// <param name="strewn">Told how much of the world is done, from 0 to 1. Called from several threads.</param>
        public static async Task<ScatterMap<T>> Build(Action<int, int, ICollection<T>> fill, HeightField heights, CancellationToken stop, Action<float> strewn = null)
        {
            var (columns, rows) = Grid(heights);
            var cells = new List<T>[columns * rows];
            await Work.For(cells.Length, i =>
            {
                var cell = cells[i] = new List<T>();
                int x0 = i % columns * CellTiles, y0 = i / columns * CellTiles;
                for (var y = y0; y < Math.Min(y0 + CellTiles, heights.Height); y++)
                    for (var x = x0; x < Math.Min(x0 + CellTiles, heights.Width); x++)
                        fill(x, y, cell);
            }, stop, strewn);
            var map = await Work.Run(() => new ScatterMap<T>(heights, cells), stop);
            await Work.For(map.All.Length, i => map.Ground[i] = heights.At(map.All[i].X, map.All[i].Y), stop);
            return map;
        }

        /// <summary>The large or the small ones of a cell: those from Start up to, but not including, End.</summary>
        public (int Start, int End) In(int column, int row, bool small)
        {
            var i = row * Columns + column + (small ? Columns * Rows : 0);
            return (_starts[i], _starts[i + 1]);
        }

        /// <summary>Adds the numbers of the large ones on one tile, in the order in which they were strewn.</summary>
        public void OnTile(int x, int y, ICollection<int> into)
        {
            var (start, end) = In(x / CellTiles, y / CellTiles, false);
            for (var i = start; i < end; i++)
                if ((int)All[i].X == x && (int)All[i].Y == y) into.Add(i);
        }

        /// <summary>Adds the numbers of those less than <paramref name="reach"/> tiles away from a place.</summary>
        public void Around(float x, float y, float reach, ICollection<int> into)
        {
            int Cell(float v, int count) => Math.Min(Math.Max((int)Math.Floor(v / CellTiles), 0), count - 1);
            for (var row = Cell(y - reach, Rows); row <= Cell(y + reach, Rows); row++)
                for (var column = Cell(x - reach, Columns); column <= Cell(x + reach, Columns); column++)
                    for (var part = 0; part < 2; part++)
                    {
                        var (start, end) = In(column, row, part == 1);
                        for (var i = start; i < end; i++)
                        {
                            float dx = All[i].X - x, dy = All[i].Y - y;
                            if (dx * dx + dy * dy < reach * reach) into.Add(i);
                        }
                    }
        }
    }
}
