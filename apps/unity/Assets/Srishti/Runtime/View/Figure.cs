using Srishti.Core.Props;
using Srishti.Core.Protocol;

namespace Srishti.Runtime.View
{
    /// <summary>Sizes of things at true scale, in metres.</summary>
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
            StructureBody structure => StructureLayout.HeightOf(structure),
            ResourceBody { Kind: ResourceKind.Wood } => 5,
            _ => 1,
        };

        /// <summary>Around a resource or building, for marking it on the ground.</summary>
        public static float RadiusOf(Body body) => body switch
        {
            StructureBody or ResourceBody { Kind: ResourceKind.Wood } => 6,
            _ => 4.5f,
        };
    }
}
