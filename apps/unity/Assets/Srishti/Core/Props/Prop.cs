using System;

namespace Srishti.Core.Props
{
    /// <summary>One thing at a resource or building: which shape, and where around the entity's place.</summary>
    public struct Prop
    {
        public PropShape Shape;
        /// <summary>Which of the shape's looks it has, for rocks and bushes.</summary>
        public int Variant;
        /// <summary>Metres from the entity.</summary>
        public float East, North;
        /// <summary>Metres above the ground under it.</summary>
        public float Lift;
        /// <summary>Clockwise from north, in radians.</summary>
        public float Turn;
        public float Size;
        /// <summary>Follows the slope of the ground rather than standing upright.</summary>
        public bool Lies;
        /// <summary>Metres around it over which the mean height of the ground counts; 0 takes the height under its middle.</summary>
        public float Base;
        /// <summary>It is there while the resource holds more than Above and no more than UpTo, as shares of what fits.</summary>
        public float Above, UpTo;

        public Prop(PropShape shape, float east, float north, float turn = 0, float size = 1)
        {
            Shape = shape;
            Variant = 0;
            East = east;
            North = north;
            Lift = 0;
            Turn = turn;
            Size = size;
            Lies = false;
            Base = 0;
            Above = -1;
            UpTo = float.MaxValue;
        }

        public readonly bool ShownAt(float share) => share > Above && share <= UpTo;

        /// <summary>The same thing after everything at the entity's place has turned about it.</summary>
        public readonly Prop Turned(float turn)
        {
            var p = this;
            float cos = MathF.Cos(turn), sin = MathF.Sin(turn);
            p.East = East * cos + North * sin;
            p.North = North * cos - East * sin;
            p.Turn = Turn + turn;
            return p;
        }
    }
}
