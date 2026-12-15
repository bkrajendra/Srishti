using System;
using System.Numerics;

namespace Srishti.Core.Landscape
{
    /// <summary>
    /// Where the sun and moon stand. The host's day is light from 06:00 to 18:00 all year, so the sun
    /// always rises due east and sets due west at those times; the season only changes how high it climbs.
    /// The moon is always full and opposite the sun.
    /// </summary>
    public static class SunPath
    {
        const double DaysPerYear = 365;
        /// <summary>Degrees from straight overhead at noon: the yearly middle, and the swing to either side.</summary>
        const double NoonTilt = 34, SeasonTilt = 20;

        /// <summary>Unit vector from the ground to the sun: x east, y up, z north.</summary>
        /// <param name="dayOfYear">0 is the first day of spring.</param>
        public static Vector3 SunDirection(double minuteOfDay, double dayOfYear) => On(minuteOfDay, dayOfYear, -1);

        /// <summary>Unit vector from the ground to the moon.</summary>
        public static Vector3 MoonDirection(double minuteOfDay, double dayOfYear) => On(minuteOfDay + 720, dayOfYear, 1);

        static Vector3 On(double minute, double day, int season)
        {
            var along = (minute - 360) / 720 * Math.PI;
            var tilt = (NoonTilt + season * SeasonTilt * Math.Sin(day / DaysPerYear * 2 * Math.PI)) * Math.PI / 180;
            return new Vector3(
                (float)Math.Cos(along),
                (float)(Math.Sin(along) * Math.Cos(tilt)),
                (float)(-Math.Sin(along) * Math.Sin(tilt)));
        }

        /// <summary>How light the sky is: 0 at night, 1 in full day, in between at dawn and dusk.</summary>
        public static float Daylight(Vector3 sun) => HeightField.Smooth((sun.Y + 0.12f) / 0.4f);
    }
}
