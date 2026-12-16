namespace Srishti.Core.Landscape
{
    /// <summary>How far plants are through the year, each from 0 to 1. Day 0 is the first day of spring.</summary>
    public readonly struct SeasonLook
    {
        const double DaysPerYear = 365;

        /// <summary>Young, light green leaves and grass.</summary>
        public readonly float Fresh;
        /// <summary>Leaves turned yellow, red and brown.</summary>
        public readonly float Autumn;
        /// <summary>Leaves fallen.</summary>
        public readonly float Bare;
        /// <summary>Grass dried to straw.</summary>
        public readonly float Dry;

        SeasonLook(float fresh, float autumn, float bare, float dry)
        {
            Fresh = fresh;
            Autumn = autumn;
            Bare = bare;
            Dry = dry;
        }

        public static SeasonLook At(double dayOfYear)
        {
            var day = (float)((dayOfYear % DaysPerYear + DaysPerYear) % DaysPerYear);
            return new SeasonLook(
                Rise(day, -25, 12) * (1 - Rise(day, 45, 110)) + Rise(day, 340, 377),
                // Old leaves are gone by the time new ones come, so the colour can change back unseen.
                Rise(day, 185, 235) * (1 - Rise(day, 338, 350)),
                // What is not yet grown back on the last day of winter goes on into spring.
                Rise(day, 225, 290) * (1 - Rise(day, 340, 395)) + (1 - Rise(day, -25, 30)) * (day < 200 ? 1 : 0),
                0.25f * Rise(day, 95, 170) * (1 - Rise(day, 185, 280)) + Rise(day, 185, 280) * (1 - Rise(day, 335, 385))
                    + (1 - Rise(day, -30, 20)) * (day < 95 ? 1 : 0));
        }

        static float Rise(float day, float from, float to) => HeightField.Smooth((day - from) / (to - from));
    }
}
