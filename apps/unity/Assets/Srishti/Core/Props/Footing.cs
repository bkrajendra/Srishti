using System;
using System.Collections.Generic;

namespace Srishti.Core.Props
{
    /// <summary>
    /// Sets buildings level on sloping ground: the floor is as high as the highest ground under it, and
    /// courses of stone carry it down to the lowest.
    /// </summary>
    public static class Footing
    {
        /// <summary>The highest ground may stand this far above the floor, in metres.</summary>
        public const float Sunk = 0.05f;
        /// <summary>Courses go at least this far into the lowest ground.</summary>
        public const float Buried = 0.25f;
        /// <summary>The floor may stand this far above the lowest ground without any courses.</summary>
        public const float Bare = 0.15f;
        /// <summary>Ground steeper than this decides which way a building faces.</summary>
        public const float Steep = 0.2f;
        /// <summary>Each course is this much larger than the one on it, so that the wall leans into the slope.</summary>
        public const float Spread = 1.05f;
        const float Apart = 0.4f;

        /// <summary>The ground one building covers: half its width and depth, and how far north its middle lies.</summary>
        public readonly struct Base
        {
            public readonly PropShape Course;
            public readonly float Wide, Deep, North;

            public Base(PropShape course, float north = 0)
            {
                Course = course;
                (Wide, Deep) = PropShapes.CourseSize(course);
                North = north;
            }
        }

        /// <summary>What carries this shape, or null for what stands on the ground as it is.</summary>
        public static Base? Of(PropShape shape) => shape switch
        {
            PropShape.BrickHut or PropShape.Workshop or PropShape.Frame or PropShape.BrokenWalls => new Base(PropShape.Course),
            PropShape.RecordHouse => new Base(PropShape.WideCourse),
            // Its roof comes down behind it.
            PropShape.LeanTo => new Base(PropShape.Course, 0.2f),
            PropShape.Kiln or PropShape.StorePit => new Base(PropShape.RoundCourse),
            _ => null,
        };

        /// <summary>Which of <paramref name="ways"/> looks uphill, so that the door is at the ground; or null where it is not steep.</summary>
        /// <param name="groundAt">Height of the ground at metres east and north of the entity.</param>
        public static float? Uphill(Func<float, float, float> groundAt, int ways)
        {
            const float reach = 2.5f;
            float east = (groundAt(reach, 0) - groundAt(-reach, 0)) / (2 * reach), north = (groundAt(0, reach) - groundAt(0, -reach)) / (2 * reach);
            if (east * east + north * north < Steep * Steep) return null;
            // Doors look south before they are turned.
            var step = 2 * MathF.PI / ways;
            var way = MathF.Round(MathF.Atan2(-east, -north) / step);
            return (way < 0 ? way + ways : way) * step;
        }

        /// <summary>Raises each building to its floor, with everything on that floor, and puts courses under it.</summary>
        public static void Set(List<Prop> props, Func<float, float, float> groundAt)
        {
            var count = props.Count;
            for (var i = 0; i < count; i++)
            {
                if (Of(props[i].Shape) is not { } under) continue;
                var building = props[i];
                float wide = under.Wide * building.Size, deep = under.Deep * building.Size;
                float cos = MathF.Cos(building.Turn), sin = MathF.Sin(building.Turn), off = under.North * building.Size;
                float east = building.East + off * sin, north = building.North + off * cos;

                float lowest = float.MaxValue, highest = float.MinValue;
                int across = (int)MathF.Ceiling(2 * wide / Apart), along = (int)MathF.Ceiling(2 * deep / Apart);
                for (var j = 0; j <= along; j++)
                    for (var k = 0; k <= across; k++)
                    {
                        float x = wide * (2f * k / across - 1), z = deep * (2f * j / along - 1);
                        var ground = groundAt(east + x * cos + z * sin, north + z * cos - x * sin);
                        lowest = MathF.Min(lowest, ground);
                        highest = MathF.Max(highest, ground);
                    }

                var floor = highest - Sunk;
                for (var k = 0; k < count; k++)
                {
                    var p = props[k];
                    float x = p.East - east, z = p.North - north;
                    if (k != i && (MathF.Abs(x * cos - z * sin) > wide || MathF.Abs(x * sin + z * cos) > deep)) continue;
                    p.Floor = floor;
                    p.Lies = false;
                    props[k] = p;
                }

                if (floor - lowest <= Bare) continue;
                var size = building.Size;
                for (var top = floor; top > lowest - Buried; size *= Spread)
                {
                    props.Add(new Prop(under.Course, east, north, building.Turn, size) { Floor = top });
                    top -= PropShapes.CourseHeight * size;
                }
            }
        }
    }
}
