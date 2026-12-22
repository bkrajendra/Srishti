using System;
using System.Numerics;
using Srishti.Core.View;

namespace Srishti.Core.Tour
{
    /// <summary>
    /// The drone and the camera hung under it. Told each frame where to be and what to look at, it goes there
    /// as something with weight does: it never jerks, turns no faster than is pleasant to watch, and stays
    /// over the <see cref="FlightFloor"/>.
    /// </summary>
    public sealed class DroneFlight
    {
        /// <summary>How readily it follows; larger is quicker.</summary>
        const float Agility = 2.2f, TurnAgility = 2f;
        /// <summary>How far it trails behind a goal that moves evenly, in seconds.</summary>
        public const float Lag = 4 / Agility;
        /// <summary>Most metres that the goal is ahead: a far one pulls no harder than a near one. Less upwards.</summary>
        const float Reach = 60, Climb = 24;
        const float DegreesPerSecond = 16;
        /// <summary>Degrees that the camera looks up and down at most.</summary>
        const float HighestLook = -25, LowestLook = 65;
        /// <summary>How far ahead it minds the floor.</summary>
        const float SecondsAhead = 3.6f;
        const int LooksAhead = 10;
        /// <summary>Metres on the way to where it is bound.</summary>
        const float DrawnAhead = 40;
        /// <summary>Metres kept over the low floor, for it trails a little where that rises quickly.</summary>
        const float Spare = 0.8f;
        /// <summary>A frame that took longer is flown as if it had not: a pause in the picture, not a jump.</summary>
        const float LongestStep = 0.05f;

        Vector3 _speed;
        /// <summary>The goal, evened out: the drone follows this, so that not even its pull sets in at once.</summary>
        Vector3 _goal, _goalSpeed;
        float _yaw, _pitch, _yawSpeed, _pitchSpeed;

        public Vector3 Eye { get; private set; }
        /// <summary>Degrees clockwise from north, and downwards.</summary>
        public float Yaw => _yaw;
        public float Pitch => _pitch;
        public Vector3 Speed => _speed;

        public Vector3 Ahead
        {
            get
            {
                double heading = _yaw * Math.PI / 180, down = _pitch * Math.PI / 180;
                return new Vector3((float)(Math.Sin(heading) * Math.Cos(down)), -(float)Math.Sin(down), (float)(Math.Cos(heading) * Math.Cos(down)));
            }
        }

        /// <summary>Takes off from where a camera stands.</summary>
        public DroneFlight(Vector3 eye, float yaw, float pitch)
        {
            Eye = _goal = eye;
            _yaw = yaw;
            _pitch = Boom.Clamp(pitch, HighestLook, LowestLook);
        }

        public static float Step(float seconds) => Boom.Clamp(seconds, 0, LongestStep);

        /// <param name="low">How far it is down on the low floor, between the trees: 0 on its way over the land, 1 while it films.</param>
        /// <param name="bound">Where the way leads in the end, so that it climbs before it sets off towards a steep slope.</param>
        public void Advance(float seconds, Vector3 eye, Vector3 lookAt, FlightFloor floor, float low = 0, Vector3? bound = null)
        {
            var dt = Step(seconds);
            if (dt <= 0) return;
            var least = Floor(eye);
            var drawn = (bound ?? eye) - Eye;
            drawn *= Math.Min(1, DrawnAhead / Math.Max(drawn.Length(), 1e-3f));
            // Close enough together that no tree stands between two of them.
            for (var i = 0; i <= LooksAhead; i++)
            {
                var ahead = Eye + _speed * (SecondsAhead * i / LooksAhead);
                least = Math.Max(least, Floor(ahead));
                // Where it is drawn to, when that is around a bend or it has only just set off.
                least = Math.Max(least, Floor(Eye + drawn * ((float)i / LooksAhead)));
            }
            float Floor(Vector3 at)
            {
                var high = low < 1 ? floor.At(at.X, at.Z) : 0;
                return low > 0 ? high * (1 - low) + (floor.LowAt(at.X, at.Z) + Spare) * low : high;
            }
            eye.Y = Math.Max(eye.Y, least);
            var far = eye - _goal;
            var flatly = MathF.Sqrt(far.X * far.X + far.Z * far.Z);
            if (flatly > Reach) (far.X, far.Z) = (far.X * Reach / flatly, far.Z * Reach / flatly);
            far.Y = Boom.Clamp(far.Y, -Climb, Climb);
            Pull(ref _goal, ref _goalSpeed, _goal + far, Agility, dt);
            var to = Eye;
            Pull(ref to, ref _speed, _goal, Agility, dt);
            // Taking off from the ground it comes up through the floor; no lower than a hand over the grass, though.
            to.Y = Math.Max(to.Y, floor.SurfaceAt(to.X, to.Z) + 1.5f);
            Eye = to;

            var way = lookAt - Eye;
            var flat = Math.Sqrt(way.X * way.X + way.Z * way.Z);
            // Right over what it looks at there is no heading to turn to.
            if (flat > 2)
            {
                var yaw = (float)(Math.Atan2(way.X, way.Z) * 180 / Math.PI);
                Turn(ref _yaw, ref _yawSpeed, _yaw + (float)Math.IEEERemainder(yaw - _yaw, 360), dt);
            }
            var pitch = (float)(Math.Atan2(-way.Y, Math.Max(flat, 1e-3)) * 180 / Math.PI);
            Turn(ref _pitch, ref _pitchSpeed, Boom.Clamp(pitch, HighestLook, LowestLook), dt);
            if (Math.Abs(_yaw) > 360) _yaw = (float)Math.IEEERemainder(_yaw, 360);
        }

        /// <summary>A critically damped spring, solved exactly, so it is the same at any frame rate.</summary>
        internal static void Pull(ref float at, ref float speed, float to, float agility, float dt)
        {
            var off = at - to;
            var push = (speed + agility * off) * dt;
            var left = (float)Math.Exp(-agility * dt);
            at = to + (off + push) * left;
            speed = (speed - agility * push) * left;
        }

        internal static void Pull(ref Vector3 at, ref Vector3 speed, Vector3 to, float agility, float dt)
        {
            Pull(ref at.X, ref speed.X, to.X, agility, dt);
            Pull(ref at.Y, ref speed.Y, to.Y, agility, dt);
            Pull(ref at.Z, ref speed.Z, to.Z, agility, dt);
        }

        /// <summary>The same, but no faster than <see cref="DegreesPerSecond"/>: a far goal pulls no harder than a near one.</summary>
        static void Turn(ref float at, ref float speed, float to, float dt)
        {
            const float most = 2 * DegreesPerSecond / TurnAgility;
            Pull(ref at, ref speed, at + Boom.Clamp(to - at, -most, most), TurnAgility, dt);
        }
    }
}
