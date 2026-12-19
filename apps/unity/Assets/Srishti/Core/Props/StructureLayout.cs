using System;
using System.Collections.Generic;
using Srishti.Core.Protocol;

namespace Srishti.Core.Props
{
    /// <summary>
    /// What a building site, building, field or ruin is put together from. It stays within its own tile and
    /// faces a way that belongs to it, so every viewer sees the same village.
    /// </summary>
    public static class StructureLayout
    {
        /// <summary>Half the side of a field and of a pen, in metres.</summary>
        const float Half = 4.2f;
        const int Rows = 6, PerRow = 6;
        /// <summary>Height of a full-grown crop, as a share of a wild bush.</summary>
        const float GrownCrop = 0.6f;

        /// <summary>As the host decides it; a field has none, it turns wild.</summary>
        public static bool IsRuin(StructureBody s) => s.Complete && s.Condition <= 0 && s.Crop == null;

        /// <summary>Metres around its middle where the ground is bare.</summary>
        public static float Trodden(StructureBody s) => s.Kind switch
        {
            "field" => 5.2f,
            "pen" or "palisade" => 4.8f,
            "records" => 4.6f,
            _ => 4,
        };

        /// <summary>Metres around its middle that it fills, so that nothing else can be seen there.</summary>
        public static float Filled(StructureBody s) => s.Kind switch
        {
            "field" => Half,
            "pen" or "palisade" => 0,
            _ => 3.2f,
        };

        /// <summary>Metres to its top.</summary>
        public static float HeightOf(StructureBody s)
        {
            if (IsRuin(s)) return 1.5f;
            return s.Kind switch
            {
                "field" => 1,
                "pen" => 1.4f,
                _ when !s.Complete => 2,
                "brick_hut" => 3.5f,
                "records" => 3.2f,
                "palisade" => 3,
                _ => 2.5f,
            };
        }

        /// <summary>Changes when the building must be put together anew.</summary>
        public static int LookOf(StructureBody s)
        {
            var look = new HashCode();
            look.Add(s.Kind);
            look.Add(s.Complete);
            look.Add(IsRuin(s));
            if (s.Complete)
            {
                if (s.Crop == null) return look.ToHashCode();
                look.Add((int)(s.Crop.Growth * 12));
                look.Add(s.Crop.Ripe);
                return look.ToHashCode();
            }
            look.Add(s.Progress >= 0.25f);
            foreach (var (kind, count) in s.Delivered)
                if (count > 0) look.Add(kind);
            return look.ToHashCode();
        }

        /// <param name="groundAt">Height of the ground at metres east and north of it; null for level ground.</param>
        public static List<Prop> Of(StructureBody s, long id, Func<float, float, float> groundAt = null)
        {
            var into = new List<Prop>();
            if (!s.Complete) Site(s, into);
            else if (IsRuin(s)) Ruin(s.Kind, into);
            else Building(s, into);
            var turn = TurnOf(s, id, groundAt);
            for (var i = 0; i < into.Count; i++) into[i] = into[i].Turned(turn);
            if (groundAt != null) Footing.Set(into, groundAt);
            return into;
        }

        /// <summary>The way it is turned, in radians clockwise; doors look south before that.</summary>
        public static float TurnOf(StructureBody s, long id, Func<float, float, float> groundAt = null)
        {
            // Fields and pens lie along the tile.
            var ways = s.Kind is "field" or "pen" ? 4 : 8;
            var turn = (ulong)id * 2654435761UL / 65536 % (ulong)ways * 2 * MathF.PI / ways;
            return groundAt != null && s.Kind is not ("field" or "pen" or "palisade") ? Footing.Uphill(groundAt, ways) ?? turn : turn;
        }

        static void Building(StructureBody s, List<Prop> into)
        {
            switch (s.Kind)
            {
                case "lean_to":
                    into.Add(new Prop(PropShape.LeanTo, 0, 0.4f));
                    into.Add(new Prop(PropShape.Hearth, 0, -2.1f) { Lies = true });
                    break;
                case "brick_hut": into.Add(new Prop(PropShape.BrickHut, 0, 0)); break;
                case "store_pit": into.Add(new Prop(PropShape.StorePit, 0, 0)); break;
                case "records": into.Add(new Prop(PropShape.RecordHouse, 0, 0)); break;
                case "workshop":
                    into.Add(new Prop(PropShape.Workshop, 0, 0));
                    into.Add(new Prop(PropShape.LogPile, 3.5f, 0.4f, 0.1f) { Lies = true });
                    break;
                case "kiln":
                    into.Add(new Prop(PropShape.Kiln, 0, 0.5f));
                    into.Add(new Prop(PropShape.BrickPile, 2.4f, -0.8f, 0.3f) { Lies = true });
                    into.Add(new Prop(PropShape.LogPile, -2.5f, -0.4f, -0.2f, 0.7f) { Lies = true });
                    break;
                // A bow of stakes; the way in is at its back.
                case "palisade": Bow(PropShape.Stakes, 1, into); break;
                case "pen":
                    for (var side = 0; side < 4; side++)
                        for (var i = -1; i <= 1; i++)
                            // One piece is left out as the way in.
                            if (side != 0 || i != 0)
                                into.Add(new Prop(PropShape.Fence, i * Half * 2 / 3, Half).Turned(side * MathF.PI / 2));
                    into.Add(new Prop(PropShape.Log, -1.5f, -2.6f, 1.5f) { Lies = true });
                    break;
                case "field": Field(s.Crop, into); break;
                // A building this client does not know yet.
                default: into.Add(new Prop(PropShape.Frame, 0, 0)); break;
            }
        }

        static void Field(Crop crop, List<Prop> into)
        {
            const float apart = Half * 2 / Rows, piece = Half * 2 / 4;
            var ripe = crop?.Ripe ?? 0;
            var grown = ripe > 0 ? 1 : Math.Clamp(crop?.Growth ?? 0, 0, 1);
            for (var row = 0; row < Rows; row++)
            {
                var east = -Half + (row + 0.5f) * apart;
                for (var i = 0; i < 4; i++) into.Add(new Prop(PropShape.Furrow, east, -Half + (i + 0.5f) * piece) { Lies = true });
                if (grown < 0.03f) continue;
                for (var i = 0; i < PerRow; i++)
                {
                    // Plants differ a little, but not from one look at the field to the next.
                    var own = (row * 7 + i * 13) % 10 / 10f;
                    var size = GrownCrop * (0.12f + 0.88f * grown) * (0.85f + 0.3f * own);
                    var plant = new Prop(PropShape.Bush, east, -Half + (i + 0.5f) * Half * 2 / PerRow + (own - 0.5f) * 0.3f, own * 6.28f, size) { Variant = 1, Lift = 0.1f };
                    into.Add(plant);
                    // Picked plant by plant, here and there.
                    if ((row * PerRow + i) * 5 % (Rows * PerRow) >= ripe) continue;
                    plant.Shape = PropShape.Fruit;
                    // The second bush is the lower one.
                    plant.Size *= 0.7f;
                    into.Add(plant);
                }
            }
            foreach (var x in new[] { -1, 1 })
                foreach (var y in new[] { -1, 1 }) into.Add(new Prop(PropShape.Post, x * (Half + 0.25f), y * (Half + 0.25f)));
        }

        static void Bow(PropShape shape, int step, List<Prop> into)
        {
            for (var i = -5; i <= 5; i += step) into.Add(new Prop(shape, 0, 4.1f).Turned(i * 0.37f));
        }

        static void Site(StructureBody s, List<Prop> into)
        {
            foreach (var x in new[] { -1, 1 })
                foreach (var y in new[] { -1, 1 }) into.Add(new Prop(PropShape.Post, x * 2.6f, y * 2.3f, 0, 0.8f));
            if (s.Progress >= 0.25f && s.Kind is not ("field" or "pen" or "palisade")) into.Add(new Prop(PropShape.Frame, 0, 0));
            // What has been brought lies ready beside it.
            var spot = 0;
            foreach (var (kind, pile) in Piles)
                if (s.Delivered.TryGetValue(kind, out var count) && count > 0)
                    into.Add(new Prop(pile, 0, -3.5f, 0.2f, 0.85f) { Lies = true }.Turned((spot++ - 1.5f) * 0.75f));
        }

        static readonly (string, PropShape)[] Piles =
        {
            ("wood", PropShape.LogPile), ("stone", PropShape.StonePile), ("brick", PropShape.BrickPile),
            ("clay", PropShape.ClayPile), ("fibre", PropShape.FibrePile),
        };

        static void Ruin(string kind, List<Prop> into)
        {
            switch (kind)
            {
                case "brick_hut" or "records" or "kiln":
                    into.Add(new Prop(PropShape.BrokenWalls, 0, 0, 0, kind == "kiln" ? 0.6f : 1));
                    into.Add(new Prop(PropShape.Rubble, 1.2f, -2.6f) { Lies = true });
                    into.Add(new Prop(PropShape.Rubble, -2.7f, 0.5f, 1) { Lies = true });
                    into.Add(new Prop(PropShape.FallenPoles, 0.2f, 0.1f, 0, 0.9f) { Lift = 0.1f });
                    break;
                case "palisade": Bow(PropShape.BrokenStakes, 2, into); break;
                case "pen":
                    for (var side = 0; side < 4; side++) into.Add(new Prop(PropShape.Post, Half, Half, 0, 0.7f).Turned(side * MathF.PI / 2));
                    into.Add(new Prop(PropShape.FallenPoles, 2, 3) { Lies = true });
                    break;
                default:
                    into.Add(new Prop(PropShape.FallenPoles, 0, 0) { Lies = true });
                    into.Add(new Prop(PropShape.Post, 1.6f, -1.1f, 0.4f, 0.9f));
                    if (kind == "store_pit") into.Add(new Prop(PropShape.StonePile, -1.2f, 0.6f) { Lies = true });
                    break;
            }
        }
    }
}
