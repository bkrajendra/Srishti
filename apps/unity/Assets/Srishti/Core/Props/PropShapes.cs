using System;
using System.Numerics;

namespace Srishti.Core.Props
{
    /// <summary>Simple things that resources and buildings are put together from.</summary>
    public enum PropShape
    {
        // The land's own rocks and its wild bush.
        Cobble, Stone, Boulder, OreStone, OreBoulder, Bush,
        // Drawn by PropShapes from here on.
        Fruit, Stump, Log, Fibre, Stubble, ClayPit, ClayLump, Basket,
        LeanTo, BrickHut, StorePit, RecordHouse, Workshop, Kiln,
        Stakes, BrokenStakes, Fence, Furrow, Post, Frame,
        LogPile, StonePile, BrickPile, ClayPile, FibrePile,
        BrokenWalls, FallenPoles, Rubble,
        // Stonework that carries a building on a slope, its top at 0.
        Course, WideCourse, RoundCourse,
        Hearth,
    }

    /// <summary>
    /// The shapes that are made by code: plain stand-ins at true size until real models exist. Doors and
    /// open sides face south, which is -z. Buildings reach below the ground, so they can stand on slopes.
    /// </summary>
    public static class PropShapes
    {
        public static readonly int Count = Enum.GetValues(typeof(PropShape)).Length;

        public static bool IsDrawn(PropShape shape) => shape > PropShape.Bush;

        /// <summary>How far down one course of a footing goes, in metres.</summary>
        public const float CourseHeight = 0.6f;

        /// <summary>Half the width and depth of a course, in metres.</summary>
        public static (float Wide, float Deep) CourseSize(PropShape course) => course switch
        {
            PropShape.Course => (2.42f, 2.06f),
            PropShape.WideCourse => (3.05f, 2.5f),
            PropShape.RoundCourse => (1.9f, 1.9f),
            _ => throw new ArgumentOutOfRangeException(nameof(course), course, "not a course"),
        };

        /// <summary>How deep the feet of buildings go, in metres.</summary>
        public const float Feet = 1.6f;

        static Vector3 V(float x, float y, float z) => new(x, y, z);

        static Sketch Wood(Sketch s) => s.Use(Surface.Wood, 0.17f, 0.11f, 0.065f);
        static Sketch PaleWood(Sketch s) => s.Use(Surface.Wood, 0.34f, 0.24f, 0.14f);
        static Sketch Thatch(Sketch s) => s.Use(Surface.Thatch, 0.24f, 0.18f, 0.095f);
        static Sketch Brick(Sketch s) => s.Use(Surface.Brick, 0.36f, 0.19f, 0.11f);
        static Sketch PaleBrick(Sketch s) => s.Use(Surface.Brick, 0.42f, 0.29f, 0.18f);
        static Sketch Earth(Sketch s) => s.Use(Surface.Earth, 0.12f, 0.085f, 0.058f);
        static Sketch Clay(Sketch s) => s.Use(Surface.Earth, 0.36f, 0.19f, 0.11f);
        static Sketch Rock(Sketch s) => s.Use(Surface.Stone, 0.1f, 0.095f, 0.085f);
        static Sketch Dark(Sketch s) => s.Use(Surface.Dark, 0.012f, 0.01f, 0.008f);

        /// <summary>The same shape every time.</summary>
        public static Sketch Draw(PropShape shape)
        {
            var s = new Sketch();
            var dice = new Random((int)shape);
            float Next(float from, float to) => from + (to - from) * (float)dice.NextDouble();
            Vector3 Around(float turn, float r, float y) => V(MathF.Sin(turn) * r, y, MathF.Cos(turn) * r);

            // Walls with a doorway in the south one, and a floor.
            void Walls(float w, float d, float high, float door)
            {
                const float thick = 0.35f;
                s.Box(V(-w, -Feet, d - thick), V(w, high, d));
                s.Box(V(-w, -Feet, -d), V(-w + thick, high, d - thick)).Box(V(w - thick, -Feet, -d), V(w, high, d - thick));
                s.Box(V(-w + thick, -Feet, -d), V(-door, high, -d + thick)).Box(V(door, -Feet, -d), V(w - thick, high, -d + thick));
                s.Box(V(-door, 1.85f, -d), V(door, high, -d + thick));
            }

            switch (shape)
            {
                case PropShape.Fruit:
                    // Over the outside of a bush 1.7 m high.
                    s.Use(Surface.Fruit, 0.3f, 0.012f, 0.05f);
                    for (var i = 0; i < 34; i++)
                    {
                        float turn = i * 2.4f, up = Next(0.15f, 1.15f);
                        var at = V(MathF.Cos(turn) * MathF.Cos(up) * 0.78f, 0.45f + MathF.Sin(up), MathF.Sin(turn) * MathF.Cos(up) * 0.78f);
                        s.Ball(at, new Vector3(Next(0.03f, 0.045f)), 5, 2, false);
                    }
                    break;

                case PropShape.Stump:
                    Wood(s).Pole(V(0, -0.3f, 0), V(0, 0.38f, 0), 0.27f, 0.21f, 9);
                    PaleWood(s).Pole(V(0, 0.37f, 0), V(0, 0.4f, 0), 0.2f, 0.19f, 9);
                    break;

                case PropShape.Log:
                    Wood(s).Pole(V(0, 0.14f, -1.3f), V(0, 0.14f, 1.3f), 0.17f, 0.14f, 8);
                    PaleWood(s).Pole(V(0, 0.14f, -1.32f), V(0, 0.14f, -1.28f), 0.15f, 0.16f, 8);
                    break;

                case PropShape.Fibre:
                case PropShape.Stubble:
                    var tall = shape == PropShape.Fibre;
                    for (var i = 0; i < 22; i++)
                    {
                        var turn = i * 2.4f;
                        var root = Around(turn, Next(0, 0.2f), -0.05f);
                        var high = tall ? Next(0.9f, 1.45f) : Next(0.08f, 0.16f);
                        s.Use(Surface.Leaf, Next(0.2f, 0.3f), Next(0.21f, 0.28f), 0.07f);
                        var tip = root + Around(turn, high * Next(0.1f, 0.4f), high);
                        s.Blade(root, tip, Around(turn + 1.57f, 0.016f, 0));
                        if (tall && i % 3 == 0)
                            s.Use(Surface.Thatch, 0.42f, 0.32f, 0.17f).Pole(tip - V(0, 0.16f, 0), tip + V(0, 0.07f, 0), 0.022f, 0.006f, 4);
                    }
                    break;

                case PropShape.ClayPit:
                    // Wet clay dug out in front of a low bank.
                    Clay(s).Ball(V(0, -0.25f, 0.35f), V(1.75f, 0.75f, 1.15f), 14, 4, true);
                    s.Use(Surface.Earth, 0.2f, 0.1f, 0.06f).Ball(V(0, -0.2f, -0.55f), V(1.2f, 0.24f, 0.75f), 12, 3, true);
                    break;

                case PropShape.ClayLump:
                    Clay(s).Ball(V(0, 0.05f, 0), V(0.32f, 0.24f, 0.26f), 7, 4, false);
                    break;

                case PropShape.Basket:
                    s.Use(Surface.Thatch, 0.3f, 0.2f, 0.1f).Pole(V(0, 0, 0), V(0, 0.42f, 0), 0.24f, 0.31f, 10);
                    Dark(s).Pole(V(0, 0.4f, 0), V(0, 0.425f, 0), 0.27f, 0.27f, 10);
                    break;

                case PropShape.LeanTo:
                    Wood(s);
                    foreach (var x in new[] { -1.7f, 1.7f })
                    {
                        s.Pole(V(x, -Feet, -0.9f), V(x, 2.1f, -0.9f), 0.08f, 0.065f);
                        s.Pole(V(x, 2, -0.9f), V(x - 0.12f, 2.25f, -0.95f), 0.05f, 0.035f).Pole(V(x, 2, -0.9f), V(x + 0.12f, 2.25f, -0.85f), 0.05f, 0.035f);
                        s.Pole(V(x, 2.12f, -0.95f), V(x * 1.03f, -0.3f, 1.75f), 0.06f, 0.06f);
                    }
                    s.Pole(V(-2.1f, 2.12f, -0.9f), V(2.1f, 2.12f, -0.9f), 0.07f, 0.06f);
                    Thatch(s).Sheet(0.16f, V(-2, 2.32f, -1.2f), V(2, 2.32f, -1.2f), V(2.1f, 0.05f, 1.75f), V(-2.1f, 0.05f, 1.75f));
                    // Bedding inside.
                    s.Use(Surface.Thatch, 0.24f, 0.2f, 0.09f).Ball(V(0, -0.04f, 0.3f), V(1.4f, 0.2f, 0.7f), 10, 3, true);
                    break;

                case PropShape.Hearth:
                    Rock(s);
                    for (var i = 0; i < 8; i++) s.Ball(Around(i * 0.785f, 0.42f, 0.02f), V(0.14f, 0.11f, 0.13f), 6, 3, false);
                    Dark(s).Ball(V(0, -0.05f, 0), V(0.35f, 0.1f, 0.35f), 8, 2, true);
                    break;

                case PropShape.BrickHut:
                    Rock(s).Box(V(-2.35f, -Feet, -2), V(2.35f, 0.12f, 2));
                    Brick(s);
                    Walls(2.2f, 1.85f, 2.1f, 0.48f);
                    foreach (var x in new[] { -2.2f, 1.85f })
                    {
                        // The gables.
                        Vector3 a = V(x, 2.1f, -1.85f), b = V(x, 2.1f, 1.85f), c = V(x, 3.4f, 0), off = V(0.35f, 0, 0), inside = V(x + 0.175f, 2.5f, 0);
                        s.Face(inside, a, b, c, c).Face(inside, a + off, b + off, c + off, c + off);
                    }
                    Thatch(s);
                    foreach (var side in new[] { -1, 1 })
                        s.Sheet(0.2f, V(-2.6f, 1.8f, side * 2.25f), V(2.6f, 1.8f, side * 2.25f), V(2.6f, 3.5f, 0), V(-2.6f, 3.5f, 0));
                    Wood(s).Pole(V(-2.75f, 3.5f, 0), V(2.75f, 3.5f, 0), 0.08f, 0.07f);
                    s.Box(V(-0.62f, 1.82f, -1.95f), V(0.62f, 1.98f, -1.8f));
                    Dark(s).Box(V(1.1f, 1.15f, -1.87f), V(1.5f, 1.5f, -1.8f));
                    break;

                case PropShape.StorePit:
                    // A lined pit under a low roof, open all around.
                    Earth(s).Ball(V(0, -0.18f, 0), V(1.9f, 0.45f, 1.9f), 16, 3, true);
                    Rock(s);
                    for (var i = 0; i < 14; i++) s.Ball(Around(i * 0.449f, 1.12f, 0.27f), V(Next(0.2f, 0.28f), 0.17f, Next(0.18f, 0.26f)), 6, 3, false);
                    Dark(s).Pole(V(0, 0.1f, 0), V(0, 0.3f, 0), 1, 1, 14);
                    Wood(s);
                    for (var i = 0; i < 4; i++) s.Pole(Around(0.785f + i * 1.571f, 1.75f, -Feet), Around(0.785f + i * 1.571f, 1.75f, 1.3f), 0.075f, 0.06f);
                    Thatch(s);
                    for (var i = 0; i < 8; i++)
                        s.Sheet(0.14f, Around(i * 0.785f, 2.2f, 1.15f), Around((i + 1) * 0.785f, 2.2f, 1.15f), V(0, 2.3f, 0), V(0, 2.3f, 0));
                    break;

                case PropShape.RecordHouse:
                    Rock(s).Box(V(-3, -Feet, -2.45f), V(3, 0.2f, 2.3f));
                    PaleBrick(s);
                    Walls(2.7f, 2, 2.7f, 0.6f);
                    // A flat roof with a raised edge.
                    Clay(s).Box(V(-2.85f, 2.7f, -2.15f), V(2.85f, 2.9f, 2.15f));
                    PaleBrick(s);
                    foreach (var z in new[] { -2.15f, 1.9f }) s.Box(V(-2.85f, 2.9f, z), V(2.85f, 3.2f, z + 0.25f));
                    foreach (var x in new[] { -2.85f, 2.6f }) s.Box(V(x, 2.9f, -1.9f), V(x + 0.25f, 3.2f, 1.9f));
                    Wood(s);
                    for (var i = 0; i < 6; i++) s.Pole(V(-2.25f + i * 0.9f, 2.6f, -2.4f), V(-2.25f + i * 0.9f, 2.6f, -1.9f), 0.06f, 0.06f);
                    // Marked tablets beside the door.
                    foreach (var x in new[] { -2.2f, -1.4f, 1.4f, 2.2f })
                    {
                        Clay(s).Box(V(x - 0.25f, 0.2f, -2.4f), V(x + 0.25f, 1.15f, -2.28f));
                        Dark(s);
                        for (var k = 0; k < 5; k++) s.Box(V(x - 0.17f, 0.4f + k * 0.14f, -2.41f), V(x + Next(0.02f, 0.17f), 0.43f + k * 0.14f, -2.39f));
                    }
                    break;

                case PropShape.Workshop:
                    Wood(s);
                    foreach (var x in new[] { -2.1f, 0, 2.1f })
                    {
                        s.Pole(V(x, -Feet, -1.5f), V(x, 2.35f, -1.5f), 0.09f, 0.075f).Pole(V(x, -Feet, 1.5f), V(x, 1.75f, 1.5f), 0.09f, 0.075f);
                        s.Pole(V(x, 2.38f, -1.85f), V(x, 1.65f, 1.9f), 0.06f, 0.06f);
                    }
                    Thatch(s).Sheet(0.16f, V(-2.6f, 2.62f, -2), V(2.6f, 2.62f, -2), V(2.6f, 1.82f, 2.05f), V(-2.6f, 1.82f, 2.05f));
                    // Bench, chopping block and stones being worked.
                    PaleWood(s).Box(V(-1.6f, 0.72f, 0.35f), V(0.9f, 0.82f, 1.05f));
                    Wood(s);
                    foreach (var x in new[] { -1.4f, 0.7f }) s.Box(V(x - 0.08f, -0.4f, 0.45f), V(x + 0.08f, 0.72f, 0.95f));
                    s.Pole(V(1.3f, -0.3f, -0.6f), V(1.3f, 0.5f, -0.6f), 0.28f, 0.26f, 9);
                    PaleWood(s).Pole(V(1.3f, 0.49f, -0.6f), V(1.3f, 0.52f, -0.6f), 0.25f, 0.25f, 9);
                    Rock(s);
                    for (var i = 0; i < 6; i++) s.Ball(V(Next(-1.4f, 0.7f), 0.86f, Next(0.5f, 0.9f)), V(0.1f, 0.05f, 0.07f), 5, 3, false);
                    for (var i = 0; i < 5; i++) s.Ball(V(-1.4f, 0.05f, -0.9f) + Around(i * 1.3f, 0.3f, 0), V(0.18f, 0.13f, 0.15f), 6, 3, false);
                    break;

                case PropShape.Kiln:
                    Rock(s).Pole(V(0, -Feet, 0), V(0, 0.3f, 0), 1.55f, 1.45f, 14);
                    Brick(s).Ball(V(0, 0.28f, 0), V(1.3f, 1.5f, 1.3f), 14, 5, true);
                    s.Pole(V(0, 1.6f, 0), V(0, 2.25f, 0), 0.36f, 0.27f, 10);
                    Dark(s).Pole(V(0, 2.23f, 0), V(0, 2.26f, 0), 0.2f, 0.2f, 10);
                    Brick(s).Box(V(-0.6f, 0, -1.6f), V(-0.35f, 1.05f, -0.9f)).Box(V(0.35f, 0, -1.6f), V(0.6f, 1.05f, -0.9f)).Box(V(-0.6f, 1.05f, -1.6f), V(0.6f, 1.25f, -0.9f));
                    // The fire hole, and ash raked out of it.
                    Dark(s).Box(V(-0.35f, 0.3f, -1.4f), V(0.35f, 1.05f, -0.95f));
                    s.Ball(V(0, 0.02f, -2), V(0.6f, 0.1f, 0.4f), 10, 2, true);
                    break;

                case PropShape.Stakes:
                case PropShape.BrokenStakes:
                    var whole = shape == PropShape.Stakes;
                    for (var i = 0; i < 7; i++)
                    {
                        if (!whole && i % 3 == 1) continue;
                        float x = -0.66f + i * 0.22f, high = whole ? Next(2.5f, 2.85f) : Next(0.4f, 1.3f), lean = whole ? 0.02f : 0.25f;
                        var top = V(x + Next(-lean, lean), high, Next(-lean, lean));
                        Wood(s).Pole(V(x, -0.8f, 0), top, 0.115f, 0.1f);
                        PaleWood(s).Pole(top, top + V(0, whole ? 0.34f : 0.08f, 0), 0.1f, 0.01f);
                    }
                    if (whole) Wood(s).Pole(V(-0.8f, 1.75f, 0.13f), V(0.8f, 1.75f, 0.13f), 0.05f, 0.05f, 5).Pole(V(-0.8f, 0.7f, 0.13f), V(0.8f, 0.7f, 0.13f), 0.05f, 0.05f, 5);
                    break;

                case PropShape.Fence:
                    Wood(s).Pole(V(-1.4f, -0.7f, 0), V(-1.4f, 1.35f, 0), 0.08f, 0.07f).Pole(V(1.4f, -0.7f, 0), V(1.4f, 1.35f, 0), 0.08f, 0.07f);
                    PaleWood(s);
                    for (var i = 0; i < 3; i++)
                        s.Pole(V(-1.55f, 0.35f + i * 0.38f + Next(-0.05f, 0.05f), 0.07f), V(1.55f, 0.35f + i * 0.38f + Next(-0.05f, 0.05f), 0.07f), 0.045f, 0.038f, 5);
                    break;

                case PropShape.Furrow:
                    // A ridge of dug soil along z, its sides running out below the ground.
                    Earth(s);
                    for (var i = 0; i < 4; i++)
                    {
                        float z = -1.08f + i * 0.54f, h = 0.16f + 0.03f * (i % 2), h2 = 0.16f + 0.03f * ((i + 1) % 2);
                        var inside = V(0, -1, z + 0.27f);
                        s.Face(inside, V(-0.66f, -0.1f, z), V(-0.66f, -0.1f, z + 0.54f), V(-0.14f, h2, z + 0.54f), V(-0.14f, h, z));
                        s.Face(inside, V(0.66f, -0.1f, z), V(0.66f, -0.1f, z + 0.54f), V(0.14f, h2, z + 0.54f), V(0.14f, h, z));
                        s.Face(inside, V(-0.14f, h, z), V(-0.14f, h2, z + 0.54f), V(0.14f, h2, z + 0.54f), V(0.14f, h, z));
                    }
                    break;

                case PropShape.Post:
                    Wood(s).Pole(V(0, -0.8f, 0), V(0.03f, 1.2f, 0.02f), 0.07f, 0.06f);
                    break;

                case PropShape.Frame:
                    PaleWood(s);
                    foreach (var x in new[] { -1.8f, 1.8f })
                    {
                        foreach (var z in new[] { -1.5f, 1.5f }) s.Pole(V(x, -Feet, z), V(x, 2.1f, z), 0.08f, 0.07f);
                        s.Pole(V(x, 2.16f, -1.7f), V(x, 2.16f, 1.7f), 0.055f, 0.055f);
                    }
                    foreach (var z in new[] { -1.5f, 1.5f }) s.Pole(V(-2, 2.1f, z), V(2, 2.1f, z), 0.06f, 0.06f);
                    break;

                case PropShape.LogPile:
                    foreach (var (x, y) in new[] { (-0.34f, 0.12f), (0, 0.12f), (0.34f, 0.12f), (-0.17f, 0.41f), (0.17f, 0.41f), (0, 0.7f) })
                    {
                        float from = -1 + Next(-0.12f, 0.12f), to = 1 + Next(-0.12f, 0.12f);
                        Wood(s).Pole(V(x, y, from), V(x, y, to), 0.165f, 0.15f, 7);
                        PaleWood(s).Pole(V(x, y, from - 0.01f), V(x, y, from + 0.02f), 0.14f, 0.15f, 7).Pole(V(x, y, to - 0.02f), V(x, y, to + 0.01f), 0.135f, 0.13f, 7);
                    }
                    break;

                case PropShape.StonePile:
                    Rock(s);
                    Heap(14, 0.65f, 0.55f, (at, _) => s.Ball(at + V(0, 0.05f, 0), V(Next(0.16f, 0.25f), Next(0.12f, 0.18f), Next(0.15f, 0.22f)), 6, 3, false));
                    break;

                case PropShape.BrickPile:
                    Brick(s);
                    for (var y = 0; y < 4; y++)
                        for (var i = 0; i < 3 - y / 3; i++)
                            s.Box(V(-0.6f + i * 0.4f + y * 0.03f, y * 0.16f, -0.4f), V(-0.24f + i * 0.4f + y * 0.03f, y * 0.16f + 0.15f, 0.4f - 0.05f * i));
                    break;

                case PropShape.ClayPile:
                    Clay(s).Ball(V(0, -0.05f, 0), V(0.75f, 0.5f, 0.6f), 10, 3, true).Ball(V(0.6f, 0.05f, 0.35f), V(0.25f, 0.18f, 0.2f), 7, 3, false);
                    break;

                case PropShape.FibrePile:
                    Thatch(s);
                    foreach (var (x, y) in new[] { (-0.3f, 0.15f), (0, 0.15f), (0.3f, 0.15f), (0, 0.41f) })
                        s.Pole(V(x, y, -0.6f), V(x + 0.04f, y, 0.65f), 0.15f, 0.19f, 7);
                    break;

                case PropShape.BrokenWalls:
                    Rock(s).Box(V(-2.35f, -Feet, -2), V(2.35f, 0.1f, 2));
                    Brick(s);
                    for (var i = 0; i < 9; i++)
                    {
                        // Each wall has crumbled to steps.
                        var x = -2.2f + i * 0.49f;
                        s.Box(V(x, 0, 1.5f), V(x + 0.49f, Next(0.3f, 1.5f), 1.85f));
                        if (i is < 3 or > 6) s.Box(V(x, 0, -1.85f), V(x + 0.49f, Next(0.15f, 0.7f), -1.5f));
                        if (i < 6) s.Box(V(-2.2f, 0, -1.5f + i * 0.5f), V(-1.85f, Next(0.4f, 1.7f), -1 + i * 0.5f)).Box(V(1.85f, 0, -1.5f + i * 0.5f), V(2.2f, Next(0.15f, 0.9f), -1 + i * 0.5f));
                    }
                    break;

                case PropShape.FallenPoles:
                    Wood(s);
                    for (var i = 0; i < 7; i++)
                    {
                        var middle = Around(Next(0, 6.28f), Next(0, 0.8f), 0.08f + i * 0.05f);
                        var way = Around(Next(0, 6.28f), Next(0.9f, 1.5f), Next(-0.08f, 0.2f));
                        s.Pole(middle - way, middle + way, 0.07f, 0.055f, 5);
                    }
                    s.Use(Surface.Thatch, 0.2f, 0.16f, 0.09f).Ball(V(0.3f, -0.08f, 0.1f), V(1.25f, 0.34f, 0.9f), 9, 3, true);
                    break;

                case PropShape.Rubble:
                    Brick(s);
                    Heap(12, 0.9f, 0.25f, (at, turn) => s.Box(at - V(0.17f, 0.08f, 0.11f), at + V(0.17f, 0.08f, 0.11f), turn));
                    break;

                case PropShape.Course:
                case PropShape.WideCourse:
                case PropShape.RoundCourse:
                {
                    // Two rows of rough blocks around a core with trodden earth on top.
                    const float row = CourseHeight / 2, thick = 0.4f;
                    var (wide, deep) = CourseSize(shape);
                    if (shape == PropShape.RoundCourse)
                    {
                        Earth(s).Pole(V(0, -CourseHeight, 0), V(0, 0, 0), wide - 0.12f, wide - 0.12f, 18);
                        const int around = 20;
                        for (var y = 0; y < 2; y++)
                            for (var i = 0; i < around; i++)
                            {
                                var turn = (i + y * 0.5f) * 2 * MathF.PI / around;
                                var half = MathF.PI * wide / around * Next(0.93f, 0.99f);
                                var at = Around(turn, wide - thick / 2 + Next(-0.04f, 0.03f), -(y + 0.5f) * row);
                                Block(at, half, thick / 2, turn);
                            }
                        break;
                    }
                    Earth(s).Box(V(-wide + 0.12f, -CourseHeight, -deep + 0.12f), V(wide - 0.12f, 0, deep - 0.12f));
                    for (var y = 0; y < 2; y++)
                        for (var side = 0; side < 4; side++)
                        {
                            float length = side % 2 == 0 ? wide : deep, off = side % 2 == 0 ? deep : wide;
                            for (var from = -length; from < length - 0.01f;)
                            {
                                var to = from + Next(0.42f, 0.85f);
                                if (length - to < 0.3f) to = length;
                                float middle = (from + to) / 2, outward = off - thick / 2 + Next(-0.05f, 0.03f), turn = side * MathF.PI / 2;
                                Block(V(MathF.Sin(turn) * outward + MathF.Cos(turn) * middle, -(y + 0.5f) * row, MathF.Cos(turn) * outward - MathF.Sin(turn) * middle),
                                    (to - from) / 2 - 0.012f, thick / 2, turn + Next(-0.02f, 0.02f));
                                from = to;
                            }
                        }
                    break;

                    void Block(Vector3 at, float half, float deepHalf, float turn)
                    {
                        var tone = Next(0.8f, 1.25f);
                        s.Use(Surface.Stone, 0.2f * tone, 0.175f * tone, 0.14f * tone);
                        s.Box(at - V(half, row / 2 - 0.008f, deepHalf), at + V(half, row / 2 - Next(0.008f, 0.03f), deepHalf), turn);
                    }
                }

                default:
                    throw new ArgumentOutOfRangeException(nameof(shape), shape, "not drawn by code");
            }
            return s;

            void Heap(int count, float spread, float height, Action<Vector3, float> one)
            {
                for (var i = 0; i < count; i++)
                {
                    var share = i / (float)count;
                    one(Around(Next(0, 6.28f), spread * (1 - share) * Next(0.3f, 1), height * share), Next(0, 3.14f));
                }
            }
        }
    }
}
