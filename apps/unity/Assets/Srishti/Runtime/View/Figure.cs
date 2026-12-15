using Srishti.Core.Protocol;

namespace Srishti.Runtime.View
{
    /// <summary>Sizes of things at true scale, in metres, until they have models.</summary>
    static class Figure
    {
        public static float HeightOf(Body body) => body switch
        {
            HumanBody => 1.7f,
            AnimalBody animal => animal.Species switch
            {
                Species.Deer => 1.3f,
                Species.Rabbit => 0.3f,
                Species.Boar => 0.9f,
                Species.Wolf => 0.8f,
                _ => 1,
            },
            StructureBody => 2.5f,
            _ => 1,
        };
    }
}
