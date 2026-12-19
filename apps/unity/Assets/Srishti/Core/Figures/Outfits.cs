using System.Collections.Generic;
using Srishti.Core.Protocol;

namespace Srishti.Core.Figures
{
    /// <summary>
    /// The clothes of one age, in one or more looks for each sex. assets/blender/human-mpfb/outfits.json says
    /// which pieces a look is made of; every piece hangs on the same bones, so a new age needs new pieces,
    /// a set there and one here, and no other change.
    /// </summary>
    public sealed class OutfitSet
    {
        public readonly string Name;
        public readonly int MaleLooks, FemaleLooks;

        public OutfitSet(string name, int maleLooks, int femaleLooks)
        {
            Name = name;
            MaleLooks = maleLooks;
            FemaleLooks = femaleLooks;
        }

        public int Looks(Sex sex) => sex == Sex.Female ? FemaleLooks : MaleLooks;
    }

    /// <summary>Which model shows a person.</summary>
    public static class Outfits
    {
        public static readonly OutfitSet StoneAge = new("StoneAge", 2, 1);

        public static readonly OutfitSet[] All = { StoneAge };

        /// <summary>The model file with the body and the clips of this sex. Those of unknown sex look like men.</summary>
        public static string Body(Sex sex) => sex == Sex.Female ? "HumanFemale" : "HumanMale";

        /// <summary>The mesh of a look within the model file, without its level of detail.</summary>
        public static string Mesh(OutfitSet set, int look) => $"{set.Name}_{look}";

        public static string Prefab(Sex sex, OutfitSet set, int look) => $"{Body(sex)}_{Mesh(set, look)}";

        /// <summary>What this person wears of a set; it stays the same for life.</summary>
        public static int LookOf(long id, Sex sex, OutfitSet set) => (int)(FigureLook.Dice(id, 10) * set.Looks(sex));

        /// <summary>Every prefab that there has to be.</summary>
        public static IEnumerable<string> Prefabs(Sex sex)
        {
            foreach (var set in All)
                for (var look = 0; look < set.Looks(sex); look++)
                    yield return Prefab(sex, set, look);
        }
    }
}
