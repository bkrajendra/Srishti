using System;
using System.Numerics;
using Srishti.Core.Protocol;

namespace Srishti.Core.Figures
{
    /// <summary>
    /// How one person or animal differs from the model: size, and what the colour of each part is
    /// multiplied by. It belongs to the entity, so every viewer sees the same one.
    /// </summary>
    public readonly struct FigureLook
    {
        /// <summary>Parts of the human: skin, hair, chest or shoulder wrap, skirt, belt, eyes. Of an animal: coat, underside, the rest.</summary>
        public const int Parts = 6;
        const float YearsGrown = 16, YearsGreying = 45, YearsGrey = 70;

        public readonly float Size;
        public readonly Vector3[] Tints;

        FigureLook(float size, Vector3[] tints)
        {
            Size = size;
            Tints = tints;
        }

        /// <summary>Share of adult height at this age. Children are small adults until they have bodies of their own.</summary>
        public static float HumanGrowth(float years) => 0.55f + 0.45f * Math.Clamp(years / YearsGrown, 0, 1);

        public static float AnimalGrowth(Species species, float years) => 0.5f + 0.5f * Math.Clamp(years / AnimalClips.Of(species).Grown, 0, 1);

        public static FigureLook OfHuman(long id, Sex sex, float years)
        {
            // Over the model's own 1.745 m.
            var size = HumanGrowth(years) * (sex == Sex.Female ? 0.93f : 0.99f) * (0.95f + 0.1f * Dice(id, 0));
            // People of one land: skin from light to dark brown.
            var skin = Vector3.Lerp(new Vector3(1.25f, 1.3f, 1.35f), new Vector3(0.42f, 0.36f, 0.32f), Dice(id, 1));
            var hair = Vector3.Lerp(new Vector3(0.7f), new Vector3(2.6f, 1.9f, 1.5f), Dice(id, 2) * Dice(id, 3));
            var grey = Math.Clamp((years - YearsGreying - 10 * Dice(id, 4)) / (YearsGrey - YearsGreying), 0, 0.9f);
            hair = Vector3.Lerp(hair, new Vector3(16, 25, 34), grey);
            return new FigureLook(size, new[] { skin, hair, Cloth(5), Cloth(7), new Vector3(0.7f + 0.6f * Dice(id, 9)), Vector3.One });

            // Hide and plant fibre, pale to dark, some reddened with ochre.
            Vector3 Cloth(int dice) => Vector3.Lerp(new Vector3(0.55f), new Vector3(1.9f, 1.8f, 1.7f), Dice(id, dice))
                                       * (Dice(id, dice + 1) < 0.25f ? new Vector3(1.05f, 0.82f, 0.72f) : Vector3.One);
        }

        public static FigureLook OfAnimal(long id, Species species, Sex sex, float years)
        {
            var size = AnimalGrowth(species, years) * (sex == Sex.Female ? 0.92f : 1) * (0.94f + 0.12f * Dice(id, 0));
            var shade = 0.7f + 0.6f * Dice(id, 1);
            // Reddish to greyish.
            var coat = new Vector3(shade) * Vector3.Lerp(new Vector3(0.95f, 1, 1.05f), new Vector3(0.75f, 0.98f, 1.15f), Dice(id, 2));
            return new FigureLook(size, new[] { coat, new Vector3((shade + 1) / 2), Vector3.One, Vector3.One, Vector3.One, Vector3.One });
        }

        /// <summary>0 to 1, always the same for one entity and question.</summary>
        internal static float Dice(long id, int question)
        {
            var h = (ulong)id * 0x9E3779B97F4A7C15UL + (ulong)(question + 1) * 0xD1B54A32D192ED03UL;
            h = (h ^ (h >> 30)) * 0xBF58476D1CE4E5B9UL;
            h = (h ^ (h >> 27)) * 0x94D049BB133111EBUL;
            return ((h ^ (h >> 31)) >> 40) / (float)(1 << 24);
        }
    }
}
