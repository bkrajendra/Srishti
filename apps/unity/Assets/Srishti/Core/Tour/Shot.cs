using System;
using System.Collections.Generic;
using System.Numerics;
using Srishti.Core.View;

namespace Srishti.Core.Tour
{
    /// <summary>How the camera moves in a shot.</summary>
    public enum ShotKind { Orbit, Approach, Rise, Follow, River, Woods, Vista }

    /// <summary>What a stop of the tour is about.</summary>
    public enum StopKind { Settlement, Building, Person, Animal, River, Lake, Mountain, Woods, Land }

    /// <summary>One shot: where the camera should be and what it should look at as time goes by.</summary>
    public sealed class Shot
    {
        public ShotKind Kind;
        public StopKind About;
        /// <summary>Who or what it is about, where that is one thing: an entity's id, or a settlement's.</summary>
        public long? Subject;
        /// <summary>Middle of the place, in scene metres.</summary>
        public Vector3 Place;
        public float Seconds;
        /// <summary>At this many seconds; also a little before 0 and past the end, where shots run into each other.</summary>
        public Func<float, CameraPose> Pose;
        public string Title = "", Detail = "";
        /// <summary>It is shown for what has just happened there.</summary>
        public bool IsNews;
    }

    /// <summary>The moves of the drone. All distances are in metres and all angles in degrees; a bearing is the way from the place to the camera.</summary>
    public static class Moves
    {
        /// <summary>Slowly around a place.</summary>
        public static Func<float, CameraPose> Orbit(Vector3 place, float bearing, float away, float up, float degreesPerSecond, Func<Vector3> now = null) => t =>
        {
            var at = now?.Invoke() ?? place;
            return new CameraPose(at + Out(bearing + degreesPerSecond * t, away) + Vector3.UnitY * up, at);
        };

        /// <summary>From one distance and height to another, turning a little on the way: in from afar, or up and away.</summary>
        public static Func<float, CameraPose> Glide(Vector3 place, float bearing, float turn, (float Away, float Up) from, (float Away, float Up) to, float seconds) => t =>
        {
            var share = t / seconds;
            var eased = Ease(share);
            // In proportion, so that the last metres don't rush by.
            var away = from.Away * MathF.Pow(to.Away / from.Away, eased);
            var up = from.Up * MathF.Pow(to.Up / from.Up, eased);
            return new CameraPose(place + Out(bearing + turn * share, away) + Vector3.UnitY * up, place);
        };

        /// <summary>Along a course, looking ahead over it.</summary>
        public static Func<float, CameraPose> Along(IReadOnlyList<Vector3> course, float up, float ahead, float metresPerSecond) => t =>
        {
            var eye = On(course, metresPerSecond * t);
            return new CameraPose(eye + Vector3.UnitY * up, On(course, metresPerSecond * t + ahead));
        };

        /// <summary>Hangs in the air, drifts, and looks slowly across the land.</summary>
        /// <param name="yaw">Where it looks in the middle of the shot.</param>
        public static Func<float, CameraPose> Pan(Vector3 eye, float yaw, float pitch, float sweep, float drift, float seconds) => t =>
        {
            var share = t / seconds - 0.5f;
            var at = eye + Out(yaw + 90, drift * (t - seconds / 2));
            var look = Out(yaw + sweep * share, 1000);
            return new CameraPose(at, at + look - Vector3.UnitY * (1000 * MathF.Tan(pitch * MathF.PI / 180)));
        };

        public static Vector3 Out(float bearing, float metres)
        {
            var way = bearing * MathF.PI / 180;
            return new Vector3(MathF.Sin(way) * metres, 0, MathF.Cos(way) * metres);
        }

        /// <summary>Starts and ends gently and is even in between. Goes on evenly outside 0 to 1, but slowly.</summary>
        internal static float Ease(float share)
        {
            const float ramp = 0.25f, slow = 0.15f;
            if (share < 0) return share * slow;
            if (share > 1) return 1 + (share - 1) * slow;
            if (share < ramp) return share * share / (2 * ramp * (1 - ramp));
            if (share > 1 - ramp) return 1 - (1 - share) * (1 - share) / (2 * ramp * (1 - ramp));
            return (share - ramp / 2) / (1 - ramp);
        }

        /// <summary>The place this many metres along a course; before and beyond it, straight on.</summary>
        internal static Vector3 On(IReadOnlyList<Vector3> course, float metres)
        {
            for (var i = 1; ; i++)
            {
                var step = course[i] - course[i - 1];
                var length = step.Length();
                if (metres <= length || i == course.Count - 1) return course[i - 1] + step * (metres / MathF.Max(length, 1e-3f));
                metres -= length;
            }
        }
    }
}
