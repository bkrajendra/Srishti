using System;
using System.Numerics;

namespace Srishti.Core.View
{
    /// <summary>Where a camera is and what it looks at, in scene metres.</summary>
    public readonly struct CameraPose
    {
        public readonly Vector3 Eye, LookAt;

        public CameraPose(Vector3 eye, Vector3 lookAt)
        {
            Eye = eye;
            LookAt = lookAt;
        }
    }

    /// <summary>A camera on an arm around a point, raised where the land would be in the way.</summary>
    public static class Boom
    {
        const int Samples = 12;
        const double Steepest = 88 * Math.PI / 180;

        /// <param name="yaw">Degrees the camera faces, clockwise from north (+z).</param>
        /// <param name="pitch">Degrees it looks down.</param>
        /// <param name="ground">Height of the ground at scene x, z.</param>
        /// <param name="clearance">Least height of the camera above the ground.</param>
        public static CameraPose Place(Vector3 target, float yaw, float pitch, float length, Func<float, float, float> ground, float clearance)
        {
            var heading = yaw * Math.PI / 180;
            float backX = -(float)Math.Sin(heading), backZ = -(float)Math.Cos(heading);
            var down = pitch * Math.PI / 180;
            // Raising the arm brings the camera nearer the target, over other ground, so look again.
            for (var round = 0; round < 3; round++)
            {
                var flat = length * Math.Cos(down);
                var needed = down;
                for (var i = 2; i <= Samples; i++)
                {
                    var share = i / (double)Samples;
                    var away = (float)(flat * share);
                    // The view passes just over ridges on the way and well over the ground at the camera.
                    var over = ground(target.X + backX * away, target.Z + backZ * away) + clearance * share - target.Y;
                    needed = Math.Max(needed, Math.Atan2(over, Math.Max(away, 1e-3)));
                }
                if (needed <= down) break;
                down = Math.Min(needed, Steepest);
            }
            var reach = (float)(length * Math.Cos(down));
            var eye = new Vector3(target.X + backX * reach, target.Y + (float)(length * Math.Sin(down)), target.Z + backZ * reach);
            eye.Y = Math.Max(eye.Y, ground(eye.X, eye.Z) + clearance);
            return new CameraPose(eye, target);
        }

        /// <summary>The share of a gap to close in a time step, so that motion looks the same at any frame rate.</summary>
        internal static float Ease(float seconds, float time) => 1 - (float)Math.Exp(-Math.Max(seconds, 0) / time);

        internal static float Clamp(float v, float min, float max) => v < min ? min : v > max ? max : v;
    }
}
