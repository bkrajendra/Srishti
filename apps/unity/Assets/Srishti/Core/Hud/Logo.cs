// The only statics here are lookup tables that never change, so Play mode has nothing to reset.
#pragma warning disable UAL0010, UAL0013

using System;
using System.Collections.Generic;
using System.Numerics;

namespace Srishti.Core.Hud
{
    /// <summary>
    /// The Srishti mark: the yellow drop of the web pages (the icon in site/index.html) with seven leaves
    /// around it, green at the foot to yellow at the top. Measures are shares of the mark's
    /// radius, with y down. assets/logo/build.py draws the program's icon from the same numbers.
    /// </summary>
    public static class Logo
    {
        public const int Leaves = 7;

        /// <summary>The drop, on the web icon's grid.</summary>
        public const string DropPath = "M32 12c6 10 14 14 14 24a14 14 0 0 1-28 0c0-10 8-14 14-24z";
        public static readonly Vector2 DropMiddle = new(32, 33);
        /// <summary>Radius of the mark for each unit of the drop's grid.</summary>
        public const float DropScale = 0.0155f;

        /// <summary>How far the leaves' feet and tips are from the middle, and how wide a leaf is.</summary>
        public const float Foot = 0.16f, Tip = 0.98f, Width = 0.44f;

        public readonly struct Leaf
        {
            /// <summary>Degrees clockwise from straight up.</summary>
            public readonly float Angle;
            /// <summary>Red, green and blue from 0 to 1, of the lighter half; the other half is <see cref="Shade"/> times that.</summary>
            public readonly Vector3 Colour;

            public Leaf(float angle, Vector3 colour) => (Angle, Colour) = (angle, colour);
        }

        public const float Shade = 0.8f;

        static readonly Vector3 Green = Rgb(0x2f, 0x7d, 0x4f), Lime = Rgb(0x9c, 0xb8, 0x3f), Yellow = Rgb(0xf7, 0xcf, 0x4a);

        /// <summary>In the order in which they grow: from the foot up, one side and then the other, and the top one last.</summary>
        public static readonly IReadOnlyList<Leaf> All = Grow();

        static Leaf[] Grow()
        {
            var leaves = new Leaf[Leaves];
            for (var i = 0; i < Leaves; i++)
            {
                var up = (Leaves - i) / 2; // 3, 3, 2, 2, 1, 1, 0 steps from the top
                var t = i / (Leaves - 1f);
                var colour = t < 0.5f ? Vector3.Lerp(Green, Lime, t * 2) : Vector3.Lerp(Lime, Yellow, t * 2 - 1);
                leaves[i] = new Leaf((i % 2 == 0 ? -1 : 1) * up * 360f / Leaves, colour);
            }
            return leaves;
        }

        /// <summary>How far leaf <paramref name="i"/> has grown, from 0 to 1: it appears at i/7 and is full at (i+1)/7.</summary>
        public static float Growth(int i, float progress) => Math.Clamp(progress * Leaves - i, 0, 1);

        /// <summary>Length, width and turn of a leaf: it shoots up first, then opens while it swings into place.</summary>
        public static (float Length, float Width, float Turn) Unfurl(float growth)
        {
            var length = EaseOut(growth);
            var width = EaseOut(Math.Clamp((growth - 0.15f) / 0.85f, 0, 1));
            return (length, length * (0.25f + 0.75f * width), -28 * (1 - EaseOut(growth)));
        }

        public static float EaseOut(float t)
        {
            t = 1 - Math.Clamp(t, 0, 1);
            return 1 - t * t * t;
        }

        static Vector3 Rgb(int r, int g, int b) => new(r / 255f, g / 255f, b / 255f);
    }
}
