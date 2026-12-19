using System.Collections.Generic;
using Newtonsoft.Json;
using Srishti.Core.Json;

namespace Srishti.Core.Protocol
{
    /// <summary>One message from the host with its per-connection sequence number.</summary>
    public sealed class ServerEnvelope
    {
        public int V;
        public string WorldId;
        public long Seq;
        /// <summary>Null when <see cref="V"/> is not the version this client understands.</summary>
        public ServerMessage Message;
    }

    public abstract class ServerMessage { }

    /// <summary>Full state, sent on connect and after a resync.</summary>
    public sealed class SnapshotMessage : ServerMessage
    {
        public WorldStatus Status;
        public TerrainGrid Terrain;
        public List<EntityRecord> Entities;
    }

    /// <summary>
    /// What changed since the last frame on this connection. Only a <see cref="Full"/> frame lists
    /// every mover in view; in the others a missing mover simply has not changed.
    /// </summary>
    public sealed class FrameMessage : ServerMessage
    {
        public long Tick;
        public List<MoverDto> Movers = new();
        public List<ResourceLevel> Resources = new();
        /// <summary>Entities that appeared or changed shape; each replaces any copy held.</summary>
        public List<EntityRecord> Spawned = new();
        public List<long> Despawned = new();
        public bool Full;
    }

    public sealed class StatusMessage : ServerMessage
    {
        public WorldStatus Status;
    }

    public sealed class EventMessage : ServerMessage
    {
        public HistoryEvent Event;
    }

    public sealed class ErrorMessage : ServerMessage
    {
        public string Message;
    }

    /// <summary>A message type this client does not know yet.</summary>
    public sealed class UnknownMessage : ServerMessage
    {
        public string Type;
    }

    /// <summary>Where a person or animal is now, and what they are doing.</summary>
    public struct MoverDto
    {
        public long Id;
        public float X;
        public float Y;
        /// <summary>Where they are heading, when they are going somewhere.</summary>
        public float? Tx;
        public float? Ty;
        public ActivityKind? A;
        /// <summary>What a person has in hand or carries for that activity; absent from older hosts.</summary>
        public ResourceKind? H;
        /// <summary>The tool a person works with for that activity; absent from older hosts.</summary>
        public ResourceKind? T;
    }

    public struct ResourceLevel
    {
        public long Id;
        public float Quantity;
    }

    /// <summary>Row-major tile grid; elevation is in metres per tile.</summary>
    [JsonConverter(typeof(TerrainGridConverter))]
    public sealed class TerrainGrid
    {
        public int Width;
        public int Height;
        public TerrainKind[] Tiles;
        public float[] Elevation;

        public TerrainKind TileAt(int x, int y) =>
            x < 0 || y < 0 || x >= Width || y >= Height ? TerrainKind.Unknown : Tiles[y * Width + x];
    }
}
