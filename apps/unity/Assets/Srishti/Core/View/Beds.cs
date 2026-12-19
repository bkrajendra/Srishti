using System;
using System.Collections.Generic;
using System.Numerics;
using Srishti.Core.Landscape;
using Srishti.Core.Props;
using Srishti.Core.Protocol;
using Srishti.Core.World;

namespace Srishti.Core.View
{
    /// <summary>Where one person lies asleep under a roof.</summary>
    public sealed class Bed
    {
        public long Shelter;
        public int Slot;
        /// <summary>Place in tiles.</summary>
        public Position At;
        /// <summary>Degrees clockwise from north from head to feet, which is the way someone lying on their back faces.</summary>
        public float Yaw;
        /// <summary>The hut is full; whoever else is in it can't be made out from outside.</summary>
        public bool IsHidden;
        /// <summary>Places in tiles from outside to the bed.</summary>
        public Position[] WayIn;

        /// <summary>Degrees clockwise from north to look from outside through the door at whoever lies here.</summary>
        public float LookIn
        {
            get
            {
                var straight = Yaw - 180;
                var door = WayIn.Length > 1 ? WayIn[^2] : At;
                float east = At.X - door.X, north = At.Y - door.Y;
                if (east * east + north * north < 0.0025f) return straight;
                var aside = (float)Math.IEEERemainder(Math.Atan2(east, north) * 180 / Math.PI - straight, 360);
                return straight + Boom.Clamp(aside, -MostAside, MostAside);
            }
        }

        const float MostAside = 40;
    }

    /// <summary>
    /// Who sleeps in which shelter, and where in it. The host has people sleep under a roof by sending each
    /// to a spot of their own some 9 to 15 m from its middle (sleeping_spot in human_ai.rs); this gives them
    /// a place on its floor. Those whom the host lets sleep in the open stay there.
    /// </summary>
    public sealed class Beds
    {
        /// <summary>Tiles from a shelter within which the host counts someone as sleeping in it.</summary>
        public const float Reach = 1.55f;
        /// <summary>How near to the spot the host gives them someone lies who is surely meant to be in that shelter.</summary>
        const float Exact = 0.1f;

        readonly WorldStore _store;
        readonly Dictionary<long, Bed> _beds = new();
        readonly Dictionary<long, SortedDictionary<int, long>> _taken = new();
        readonly List<(long Id, Position At, StructureBody Body)> _shelters = new();
        Func<float, float, float> _ground;

        public Beds(WorldStore store) => _store = store;

        /// <summary>Height of the ground at a place in tiles, which decides the way buildings face; null for level ground.</summary>
        public Func<float, float, float> Ground
        {
            get => _ground;
            internal set
            {
                _ground = value;
                Clear();
            }
        }

        public void Clear()
        {
            _beds.Clear();
            _taken.Clear();
        }

        /// <summary>The bed someone has now, or null.</summary>
        public Bed Of(long person) => _beds.GetValueOrDefault(person);

        /// <summary>Who sleeps in a shelter, by their places in it.</summary>
        public IReadOnlyCollection<long> In(long shelter) => _taken.TryGetValue(shelter, out var slots) ? slots.Values : (IReadOnlyCollection<long>)Array.Empty<long>();

        /// <summary>The shelters with someone asleep in them.</summary>
        public IReadOnlyCollection<long> Occupied => _taken.Keys;

        /// <summary>Gives beds to those who have gone to sleep, and takes them from those who are up.</summary>
        /// <param name="taken">Told who has a bed now; <paramref name="left"/> who had one.</param>
        public void Update(Action<long, Bed> taken, Action<long, Bed> left)
        {
            _shelters.Clear();
            foreach (var entity in _store.Entities.Values)
                if (entity.Record.Body is StructureBody s && Shelters(s)) _shelters.Add((entity.Id, new Position { X = entity.X, Y = entity.Y }, s));

            List<(long, Bed)> up = null;
            foreach (var (id, bed) in _beds)
                if (!_store.Entities.TryGetValue(id, out var person) || person.Activity != ActivityKind.Sleep
                    || !_store.Entities.TryGetValue(bed.Shelter, out var shelter) || !(shelter.Record.Body is StructureBody s && Shelters(s)))
                    (up ??= new()).Add((id, bed));
            if (up != null)
                foreach (var (id, bed) in up)
                {
                    _beds.Remove(id);
                    _taken[bed.Shelter].Remove(bed.Slot);
                    if (_taken[bed.Shelter].Count == 0) _taken.Remove(bed.Shelter);
                    left(id, bed);
                }

            foreach (var entity in _store.Entities.Values)
            {
                if (entity.Activity != ActivityKind.Sleep || !(entity.Record.Body is HumanBody) || _beds.ContainsKey(entity.Id)) continue;
                if (Find(entity) is not { } at) continue;
                if (Make(_shelters[at], entity.Id) is not { } bed) continue;
                _beds[entity.Id] = bed;
                taken(entity.Id, bed);
            }
        }

        static bool Shelters(StructureBody s) => s.Capacity > 0 && s.Complete && s.Condition > 0;

        /// <summary>The spot near a shelter to which the host sends someone for the night, in tiles.</summary>
        public static Position SpotBeside(Position shelter, long person)
        {
            var h = unchecked((ulong)person * 0x9E3779B97F4A7C15ul);
            float angle = h % 6283 / 1000f, radius = 0.9f + (h >> 16) % 600 / 1000f;
            return new Position { X = shelter.X + MathF.Cos(angle) * radius, Y = shelter.Y + MathF.Sin(angle) * radius };
        }

        int? Find(WorldEntity person)
        {
            var here = new Position { X = person.X, Y = person.Y };
            var goal = person.Target ?? here;
            int? found = null;
            var nearest = Reach;
            for (var i = 0; i < _shelters.Count; i++)
            {
                var at = _shelters[i].At;
                var away = Away(at, goal);
                if (away > Reach) continue;
                if (Away(SpotBeside(at, person.Id), goal) < Exact)
                {
                    found = i;
                    break;
                }
                if (found != null && away >= nearest) continue;
                (found, nearest) = (i, away);
            }
            // Still on the way there.
            return found is int f && Away(_shelters[f].At, here) <= Reach ? found : null;
        }

        static float Away(Position a, Position b) => MathF.Sqrt((a.X - b.X) * (a.X - b.X) + (a.Y - b.Y) * (a.Y - b.Y));

        Bed Make((long Id, Position At, StructureBody Body) shelter, long person)
        {
            if (!_taken.TryGetValue(shelter.Id, out var slots)) slots = new SortedDictionary<int, long>();
            var places = PlacesIn(shelter.Body.Kind);
            // Each has a favourite, and the next one that is free when another lies there.
            var slot = (int)(person % places.Count);
            for (var i = 0; i < places.Count && slots.ContainsKey(slot); i++) slot = (slot + 1) % places.Count;
            var isOpen = shelter.Body.Kind == "lean_to";
            var isFull = slots.ContainsKey(slot);
            if (isFull && isOpen)
            {
                // Beside the fire in front of it, and then under the sky where the host has them.
                slot = places.Count;
                while (slot < places.Count + 2 && slots.ContainsKey(slot)) slot++;
                if (slot == places.Count + 2) return null;
            }
            else if (isFull)
                while (slots.ContainsKey(slot)) slot++;
            var place = slot < places.Count ? places[slot] : isOpen ? new Vector2(slot == places.Count ? -1.35f : 1.35f, -2.1f) : places[slot % places.Count];
            slots[slot] = person;
            _taken[shelter.Id] = slots;

            Func<float, float, float> ground = _ground == null ? null : (east, north) => _ground(shelter.At.X + TileSpace.ToTiles(east), shelter.At.Y + TileSpace.ToTiles(north));
            var turn = StructureLayout.TurnOf(shelter.Body, shelter.Id, ground);
            float sin = MathF.Sin(turn), cos = MathF.Cos(turn);
            Position World(Vector2 p) => new()
            {
                X = shelter.At.X + TileSpace.ToTiles(p.X * cos + p.Y * sin),
                Y = shelter.At.Y + TileSpace.ToTiles(p.Y * cos - p.X * sin),
            };
            // Around the corners that are in the way, to the open side or the door, which look south before the building is turned.
            var spot = SpotBeside(shelter.At, person);
            float dx = TileSpace.ToMetres(spot.X - shelter.At.X), dy = TileSpace.ToMetres(spot.Y - shelter.At.Y);
            var from = new Vector2(dx * cos - dy * sin, dx * sin + dy * cos);
            var side = from.X < 0 ? -1 : 1;
            var way = new List<Position>();
            if (from.Y > 2.6f && Math.Abs(from.X) < 3.4f) way.Add(World(new Vector2(side * 3.4f, 2.6f)));
            if (from.Y > -2.8f) way.Add(World(new Vector2(side * 3.4f, -2.8f)));
            if (isOpen) way.Add(World(new Vector2(place.X, -1.5f)));
            else
            {
                way.Add(World(new Vector2(0, -2.9f)));
                way.Add(World(new Vector2(0, -0.9f)));
            }
            way.Add(World(place));
            return new Bed
            {
                Shelter = shelter.Id,
                Slot = slot,
                At = World(place),
                // Feet to the way out.
                Yaw = (180 + turn * 180 / MathF.PI) % 360,
                IsHidden = isFull && !isOpen,
                WayIn = way.ToArray(),
            };
        }

        /// <summary>The middles of those who lie in a shelter, in metres east and north of its middle before it is turned.</summary>
        public static IReadOnlyList<Vector2> PlacesIn(string kind) => kind == "lean_to" ? UnderLeanTo : InHut;

        static readonly Vector2[] UnderLeanTo = { new(-0.4f, 0.55f), new(0.4f, 0.55f), new(-1.2f, 0.55f), new(1.2f, 0.55f) };
        static readonly Vector2[] InHut = { new(-0.3f, 0.35f), new(0.3f, 0.35f), new(-0.9f, 0.35f), new(0.9f, 0.35f), new(-1.5f, 0.35f), new(1.5f, 0.35f) };
    }
}
