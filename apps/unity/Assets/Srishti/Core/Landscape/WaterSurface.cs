using System.Collections.Generic;

namespace Srishti.Core.Landscape
{
    /// <summary>
    /// Triangles of the water's surface for one block of the map, in scene metres. It covers everything up
    /// to the shoreline and runs on under the banks, so the ground itself draws the water's edge.
    /// </summary>
    public sealed class WaterSurface
    {
        /// <summary>Vertices as x, height, z.</summary>
        public readonly List<float> Positions = new();
        /// <summary>Speed of the water at each vertex, east and north, in metres per second.</summary>
        public readonly List<float> Flow = new();
        /// <summary>Clockwise seen from above.</summary>
        public readonly List<int> Triangles = new();

        /// <param name="x0">First cell; cells lie between tile centres, from -1 to the map's width - 1.</param>
        /// <param name="x1">One past the last cell.</param>
        public static WaterSurface Build(HeightField field, WaterFlow flow, int x0, int y0, int x1, int y1)
        {
            var surface = new WaterSurface();
            var water = field.Water;
            var vertices = new Dictionary<(int, int), int>();
            for (var y = y0; y < y1; y++)
                for (var x = x0; x < x1; x++)
                {
                    if (!water.IsWater(x, y) && !water.IsWater(x + 1, y) && !water.IsWater(x, y + 1) && !water.IsWater(x + 1, y + 1)) continue;
                    var a = Vertex(x, y);
                    var b = Vertex(x + 1, y);
                    var c = Vertex(x, y + 1);
                    var d = Vertex(x + 1, y + 1);
                    surface.Triangles.AddRange(new[] { a, c, d, a, d, b });
                }
            return surface;

            int Vertex(int x, int y)
            {
                if (vertices.TryGetValue((x, y), out var index)) return index;
                index = vertices[(x, y)] = surface.Positions.Count / 3;
                surface.Positions.Add(TileSpace.ToMetres(Inside(x + 0.5f, field.Width)));
                surface.Positions.Add(water.At(x, y));
                surface.Positions.Add(TileSpace.ToMetres(Inside(y + 0.5f, field.Height)));
                var (east, north) = flow.At(x, y);
                surface.Flow.Add(east);
                surface.Flow.Add(north);
                return index;
            }
        }

        static float Inside(float v, int size) => v < 0 ? 0 : v > size ? size : v;
    }
}
