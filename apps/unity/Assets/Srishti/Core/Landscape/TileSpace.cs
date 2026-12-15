namespace Srishti.Core.Landscape
{
    /// <summary>
    /// Where simulation places are in the scene: 1 unit is 1 metre, a tile is 10 m, and tile position
    /// (x, y) is at scene (10x, height, 10y). A tile's centre is at +0.5. As on the web map, +x is east
    /// and +y (scene +z) is drawn as north.
    /// </summary>
    public static class TileSpace
    {
        public const float MetresPerTile = 10f;

        public static float ToMetres(float tiles) => tiles * MetresPerTile;
        public static float ToTiles(float metres) => metres / MetresPerTile;
    }
}
