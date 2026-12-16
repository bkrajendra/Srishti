using System;
using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;

namespace Srishti.Core.Landscape
{
    /// <summary>All plants of a world, sorted by square cells so that the ones around a place are found fast.</summary>
    public sealed class PlantMap
    {
        /// <summary>Tiles along a cell's side.</summary>
        public const int CellTiles = 4;

        readonly int[] _starts;

        /// <summary>Trees and bushes cell by cell, then from <see cref="FernsFrom"/> on the ferns cell by cell.</summary>
        public readonly Plant[] Plants;
        /// <summary>The ground under each plant, in metres.</summary>
        public readonly float[] Ground;
        public readonly int FernsFrom;
        public readonly int Columns, Rows;

        public PlantMap(PlantScatter scatter, HeightField heights, CancellationToken stop)
        {
            Columns = (heights.Width + CellTiles - 1) / CellTiles;
            Rows = (heights.Height + CellTiles - 1) / CellTiles;
            var cells = new List<Plant>[Columns * Rows];
            var options = new ParallelOptions { CancellationToken = stop, MaxDegreeOfParallelism = Math.Max(1, Environment.ProcessorCount - 1) };
            Parallel.For(0, cells.Length, options, i =>
            {
                var cell = cells[i] = new List<Plant>();
                int x0 = i % Columns * CellTiles, y0 = i / Columns * CellTiles;
                for (var y = y0; y < Math.Min(y0 + CellTiles, heights.Height); y++)
                    for (var x = x0; x < Math.Min(x0 + CellTiles, heights.Width); x++)
                        scatter.Fill(x, y, cell);
            });

            var all = new List<Plant>();
            _starts = new int[cells.Length * 2 + 1];
            for (var part = 0; part < 2; part++)
                for (var i = 0; i < cells.Length; i++)
                {
                    _starts[part * cells.Length + i] = all.Count;
                    foreach (var plant in cells[i])
                        if (plant.Kind == PlantKind.Fern == (part == 1)) all.Add(plant);
                }
            _starts[cells.Length * 2] = all.Count;
            FernsFrom = _starts[cells.Length];
            Plants = all.ToArray();
            Ground = new float[Plants.Length];
            Parallel.For(0, Plants.Length, options, i => Ground[i] = heights.At(Plants[i].X, Plants[i].Y));
        }

        /// <summary>The plants of a cell: those from Start up to, but not including, End.</summary>
        public (int Start, int End) In(int column, int row, bool ferns)
        {
            var i = row * Columns + column + (ferns ? Columns * Rows : 0);
            return (_starts[i], _starts[i + 1]);
        }

        /// <summary>Adds the plants less than <paramref name="reach"/> tiles away from a place.</summary>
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
                            float dx = Plants[i].X - x, dy = Plants[i].Y - y;
                            if (dx * dx + dy * dy < reach * reach) into.Add(i);
                        }
                    }
        }
    }
}
