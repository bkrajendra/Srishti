using System;
using System.Collections.Generic;
using System.Text;
using Srishti.Core.Protocol;

namespace Srishti.Core.World
{
    /// <summary>
    /// The client's copy of the world: apply host messages in order, read state, listen for changes.
    /// It never invents state. Use it from one thread; notifications are raised there, after the
    /// change is in place.
    /// </summary>
    public sealed class WorldStore
    {
        /// <summary>Events kept in <see cref="RecentEvents"/>.</summary>
        public const int MaxEvents = 500;

        readonly Dictionary<long, WorldEntity> _entities = new();
        readonly Dictionary<long, string> _names = new();
        readonly Queue<HistoryEvent> _events = new();

        public string WorldId { get; private set; }
        /// <summary>Null until the first snapshot.</summary>
        public WorldStatus Status { get; private set; }
        public TerrainGrid Terrain { get; private set; }
        /// <summary>Tick of the newest snapshot or frame.</summary>
        public long Tick { get; private set; }
        public bool HasWorld => Terrain != null;
        public IReadOnlyDictionary<long, WorldEntity> Entities => _entities;
        /// <summary>Oldest first.</summary>
        public IReadOnlyCollection<HistoryEvent> RecentEvents => _events;

        /// <summary>Everything was replaced; rebuild from <see cref="Entities"/> and <see cref="Terrain"/>.</summary>
        public event Action SnapshotApplied;
        /// <summary>A new entity appeared.</summary>
        public event Action<WorldEntity> Spawned;
        /// <summary>A known entity was replaced by a new record, for example a finished building.</summary>
        public event Action<WorldEntity> Reshaped;
        /// <summary>An entity is gone; the argument holds its last state.</summary>
        public event Action<WorldEntity> Despawned;
        /// <summary>A resource's level changed.</summary>
        public event Action<WorldEntity> QuantityChanged;
        /// <summary>
        /// A frame was applied. The flag is true when the world ticked: between ticks the host repeats
        /// the same positions, and restarting movement on those would make figures stutter.
        /// </summary>
        public event Action<FrameMessage, bool> FrameApplied;
        /// <summary>Arguments are the previous status and the new one.</summary>
        public event Action<WorldStatus, WorldStatus> StatusChanged;
        public event Action<HistoryEvent> EventReceived;
        public event Action<string> HostError;

        public void Apply(ServerEnvelope envelope)
        {
            switch (envelope.Message)
            {
                case SnapshotMessage m: ApplySnapshot(envelope.WorldId, m); break;
                case FrameMessage m when HasWorld: ApplyFrame(m); break;
                case StatusMessage m when HasWorld: ApplyStatus(m.Status); break;
                case EventMessage m when HasWorld: ApplyEvent(m.Event); break;
                case ErrorMessage m: HostError?.Invoke(m.Message); break;
            }
        }

        /// <summary>A name for an entity, also for those that have gone since this client connected.</summary>
        public string Describe(long id) => _names.TryGetValue(id, out var name) ? name : $"#{id}";

        void ApplySnapshot(string worldId, SnapshotMessage m)
        {
            if (worldId != WorldId)
            {
                _names.Clear();
                _events.Clear();
                WorldId = worldId;
            }
            _entities.Clear();
            foreach (var record in m.Entities) Put(record);
            Terrain = m.Terrain;
            Status = m.Status;
            Tick = m.Status.Tick;
            SnapshotApplied?.Invoke();
        }

        void ApplyFrame(FrameMessage m)
        {
            // A frame older than the snapshot only repeats what the snapshot already holds.
            if (m.Tick < Tick) return;
            var ticked = m.Tick != Tick;
            Tick = m.Tick;

            foreach (var record in m.Spawned)
            {
                var isNew = !_entities.ContainsKey(record.Id);
                var entity = Put(record);
                if (isNew) Spawned?.Invoke(entity);
                else Reshaped?.Invoke(entity);
            }
            foreach (var id in m.Despawned)
                if (_entities.Remove(id, out var gone)) Despawned?.Invoke(gone);

            foreach (var mover in m.Movers)
            {
                if (!_entities.TryGetValue(mover.Id, out var entity)) continue;
                entity.X = mover.X;
                entity.Y = mover.Y;
                entity.Target = mover.Tx is float tx && mover.Ty is float ty ? new Position { X = tx, Y = ty } : (Position?)null;
                if (mover.A is ActivityKind activity) entity.Activity = activity;
                entity.Held = mover.H;
                entity.Tool = mover.T;
            }
            foreach (var level in m.Resources)
            {
                if (!_entities.TryGetValue(level.Id, out var entity) || entity.Quantity == level.Quantity) continue;
                entity.Quantity = level.Quantity;
                QuantityChanged?.Invoke(entity);
            }
            FrameApplied?.Invoke(m, ticked);
        }

        void ApplyStatus(WorldStatus status)
        {
            var previous = Status;
            Status = status;
            StatusChanged?.Invoke(previous, status);
        }

        void ApplyEvent(HistoryEvent e)
        {
            // The event can arrive before the frame that brings the child.
            if (e is BornEvent born && born.Name != null) _names[born.Entity] = born.Name;
            _events.Enqueue(e);
            while (_events.Count > MaxEvents) _events.Dequeue();
            EventReceived?.Invoke(e);
        }

        /// <summary>
        /// Takes in what the host answered when asked about a building. The answer can have crossed with
        /// frames: a building that is gone or finished by now stays so.
        /// </summary>
        public void Refresh(EntityRecord record)
        {
            if (!_entities.TryGetValue(record.Id, out var entity) || entity.Record.Body is not StructureBody held) return;
            if (record.Body is not StructureBody now || now.Kind != held.Kind || held.Complete && !now.Complete) return;
            Put(record);
            Reshaped?.Invoke(entity);
        }

        WorldEntity Put(EntityRecord record)
        {
            if (!_entities.TryGetValue(record.Id, out var entity)) _entities[record.Id] = entity = new WorldEntity();
            entity.Set(record);
            _names[record.Id] = record.Body switch
            {
                HumanBody human => human.Name,
                AnimalBody animal => $"{Words(animal.Species.ToString())} #{record.Id}",
                ResourceBody resource => $"{Words(resource.Kind.ToString())} #{record.Id}",
                StructureBody structure => $"{structure.Kind?.Replace('_', ' ')} #{record.Id}",
                _ => $"#{record.Id}",
            };
            return entity;
        }

        /// <summary>"StoneTool" becomes "stone tool".</summary>
        static string Words(string pascal)
        {
            var text = new StringBuilder();
            foreach (var c in pascal)
            {
                if (char.IsUpper(c) && text.Length > 0) text.Append(' ');
                text.Append(char.ToLowerInvariant(c));
            }
            return text.ToString();
        }
    }
}
