using System;
using System.Numerics;

namespace Srishti.Core.Landscape
{
    /// <summary>
    /// Colours and brightness of the sky and of everything it lights, for one moment. Colours are linear
    /// red, green and blue. They depend only on how high the sun stands, so dawn and dusk mirror each other;
    /// only the mist belongs to the morning.
    /// </summary>
    public readonly struct SkyLook
    {
        /// <summary>Light from the sun and from the moon; black for one that is down.</summary>
        public Vector3 Sun { get; }
        public Vector3 Moon { get; }
        /// <summary>The sky overhead, at the horizon, and what the sun adds to the sky around it.</summary>
        public Vector3 Zenith { get; }
        public Vector3 Horizon { get; }
        public Vector3 Glow { get; }
        /// <summary>Light on shaded surfaces that face up, sideways and down.</summary>
        public Vector3 FromSky { get; }
        public Vector3 FromSide { get; }
        public Vector3 FromGround { get; }
        /// <summary>Brightness of the stars, 0 to 1.</summary>
        public float Stars { get; }
        /// <summary>Share of light lost per metre in the air near the ground, and in the mist of valley floors.</summary>
        public float Haze { get; }
        public float Mist { get; }
        /// <summary>How much colour an eye loses in the dark, 0 to 1.</summary>
        public float Dimness { get; }
        /// <summary>How far an eye opens, in photographic stops.</summary>
        public float Exposure { get; }

        static readonly Vector3 FullMoon = new(0.2f, 0.25f, 0.34f);

        sealed class Moment
        {
            public float Height;
            public Vector3 Sun, Zenith, Horizon, Glow, FromSky, FromSide, FromGround;
            public float Exposure;
        }

        // By height of the sun: the Y of its direction.
        static readonly Moment[] Moments =
        {
            new()
            {
                Height = -0.3f, Zenith = new(0.006f, 0.011f, 0.026f), Horizon = new(0.02f, 0.03f, 0.052f),
                FromSky = new(0.046f, 0.064f, 0.108f), FromSide = new(0.036f, 0.048f, 0.076f), FromGround = new(0.018f, 0.022f, 0.03f), Exposure = 1.65f,
            },
            new()
            {
                Height = -0.12f, Zenith = new(0.018f, 0.032f, 0.08f), Horizon = new(0.085f, 0.075f, 0.11f), Glow = new(0.2f, 0.07f, 0.04f),
                FromSky = new(0.085f, 0.105f, 0.18f), FromSide = new(0.075f, 0.08f, 0.115f), FromGround = new(0.03f, 0.033f, 0.04f), Exposure = 1.45f,
            },
            new()
            {
                Height = 0, Zenith = new(0.06f, 0.1f, 0.22f), Horizon = new(0.34f, 0.23f, 0.2f), Glow = new(0.95f, 0.34f, 0.1f),
                FromSky = new(0.2f, 0.21f, 0.28f), FromSide = new(0.21f, 0.19f, 0.2f), FromGround = new(0.08f, 0.07f, 0.065f), Exposure = 1.05f,
            },
            new()
            {
                Height = 0.14f, Sun = new(1.6f, 0.92f, 0.47f), Zenith = new(0.1f, 0.19f, 0.42f), Horizon = new(0.52f, 0.46f, 0.43f), Glow = new(0.9f, 0.5f, 0.22f),
                FromSky = new(0.25f, 0.29f, 0.39f), FromSide = new(0.25f, 0.245f, 0.25f), FromGround = new(0.11f, 0.1f, 0.08f), Exposure = 0.65f,
            },
            new()
            {
                Height = 0.45f, Sun = new(2.15f, 1.97f, 1.7f), Zenith = new(0.1f, 0.23f, 0.56f), Horizon = new(0.55f, 0.67f, 0.82f), Glow = new(0.4f, 0.36f, 0.3f),
                FromSky = new(0.25f, 0.32f, 0.43f), FromSide = new(0.21f, 0.235f, 0.25f), FromGround = new(0.13f, 0.125f, 0.09f), Exposure = 0.4f,
            },
        };

        /// <param name="sun">Unit vectors from the ground to the sun and the moon.</param>
        /// <param name="minuteOfDay">The host's; mist lies in the valleys in the morning.</param>
        public SkyLook(Vector3 sun, Vector3 moon, double minuteOfDay)
        {
            var i = 1;
            while (i < Moments.Length - 1 && sun.Y > Moments[i].Height) i++;
            Moment a = Moments[i - 1], b = Moments[i];
            var t = HeightField.Smooth((sun.Y - a.Height) / (b.Height - a.Height));
            Sun = Vector3.Lerp(a.Sun, b.Sun, t);
            Moon = FullMoon * HeightField.Smooth(moon.Y / 0.2f);
            Zenith = Vector3.Lerp(a.Zenith, b.Zenith, t);
            Horizon = Vector3.Lerp(a.Horizon, b.Horizon, t);
            Glow = Vector3.Lerp(a.Glow, b.Glow, t);
            FromSky = Vector3.Lerp(a.FromSky, b.FromSky, t);
            FromSide = Vector3.Lerp(a.FromSide, b.FromSide, t);
            FromGround = Vector3.Lerp(a.FromGround, b.FromGround, t);
            Exposure = a.Exposure + (b.Exposure - a.Exposure) * t;
            Stars = 1 - HeightField.Smooth((sun.Y + 0.22f) / 0.2f);
            Dimness = 1 - HeightField.Smooth((sun.Y + 0.25f) / 0.25f);
            Haze = 0.00012f;
            // Gathers before sunrise, thickest at half past six, gone by ten.
            var morning = (float)(minuteOfDay < 390 ? (minuteOfDay - 210) / 180 : (600 - minuteOfDay) / 210);
            Mist = 0.0016f * HeightField.Smooth(morning);
        }
    }
}
