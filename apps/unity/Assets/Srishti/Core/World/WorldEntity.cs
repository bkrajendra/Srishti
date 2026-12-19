using Srishti.Core.Protocol;

namespace Srishti.Core.World
{
    /// <summary>One thing in the world as last reported by the host.</summary>
    public sealed class WorldEntity
    {
        public long Id { get; private set; }

        /// <summary>The record from the last snapshot or spawn. Frames update the members below, not this.</summary>
        public EntityRecord Record { get; private set; }

        /// <summary>Position in tiles.</summary>
        public float X { get; internal set; }
        public float Y { get; internal set; }

        /// <summary>Where it is heading, when it is going somewhere.</summary>
        public Position? Target { get; internal set; }

        /// <summary>What a person or animal is doing; Unknown for everything else.</summary>
        public ActivityKind Activity { get; internal set; }

        /// <summary>What a person has in hand or carries, and the tool they work with; null from older hosts.</summary>
        public ResourceKind? Held { get; internal set; }
        public ResourceKind? Tool { get; internal set; }

        /// <summary>Units left in a resource; 0 for everything else.</summary>
        public float Quantity { get; internal set; }

        public bool IsMover => Record.Body is HumanBody || Record.Body is AnimalBody;

        internal void Set(EntityRecord record)
        {
            Id = record.Id;
            Record = record;
            X = record.Position.X;
            Y = record.Position.Y;
            Target = record.Locomotion?.Target;
            Activity = (record.Human?.Activity ?? record.Animal?.Activity)?.Kind ?? ActivityKind.Unknown;
            Quantity = record.Body is ResourceBody resource ? resource.Quantity : 0;
        }
    }
}
