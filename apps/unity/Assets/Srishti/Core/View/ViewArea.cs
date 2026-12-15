using System;
using System.Collections.Generic;
using System.Numerics;
using Srishti.Core.Landscape;

namespace Srishti.Core.View
{
    /// <summary>
    /// The part of the map a camera can see, in tiles. The host only sends movement inside it (and 24
    /// tiles around), so it must never be too small; every change costs a full frame, so small ones are
    /// not worth reporting.
    /// </summary>
    public readonly struct ViewArea
    {
        /// <summary>Beyond this, people and animals are too small to see from the ground.</summary>
        const float SightMetres = 1200;

        public readonly float X0, Y0, X1, Y1;

        public ViewArea(float x0, float y0, float x1, float y1)
        {
            X0 = x0;
            Y0 = y0;
            X1 = x1;
            Y1 = y1;
        }

        /// <param name="corners">Directions through the corners of the screen.</param>
        /// <param name="lowest">Height of the lowest ground, which is seen farthest out.</param>
        public static ViewArea Of(Vector3 eye, IReadOnlyList<Vector3> corners, float lowest, int mapWidth, int mapHeight)
        {
            float x0 = eye.X, x1 = eye.X, z0 = eye.Z, z1 = eye.Z;
            var above = Math.Max(eye.Y - lowest, 0);
            var sight = SightMetres + 4 * above;
            foreach (var d in corners)
            {
                var flat = (float)Math.Sqrt(d.X * d.X + d.Z * d.Z);
                if (flat < 1e-5f) continue;
                var far = d.Y < 0 ? Math.Min(sight, above / -d.Y * flat) : sight;
                float x = eye.X + d.X / flat * far, z = eye.Z + d.Z / flat * far;
                x0 = Math.Min(x0, x);
                x1 = Math.Max(x1, x);
                z0 = Math.Min(z0, z);
                z1 = Math.Max(z1, z);
            }
            return new ViewArea(
                Boom.Clamp(TileSpace.ToTiles(x0), 0, mapWidth), Boom.Clamp(TileSpace.ToTiles(z0), 0, mapHeight),
                Boom.Clamp(TileSpace.ToTiles(x1), 0, mapWidth), Boom.Clamp(TileSpace.ToTiles(z1), 0, mapHeight));
        }

        /// <summary>Whether moving here from an area already reported is worth telling the host.</summary>
        public bool DiffersFrom(in ViewArea reported)
        {
            var step = Math.Max(4, 0.12f * Math.Max(X1 - X0, Y1 - Y0));
            return Math.Abs(X0 - reported.X0) > step || Math.Abs(Y0 - reported.Y0) > step
                || Math.Abs(X1 - reported.X1) > step || Math.Abs(Y1 - reported.Y1) > step;
        }
    }
}
