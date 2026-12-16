using System;
using System.Collections.Generic;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;

namespace Srishti.Core.Props
{
    /// <summary>
    /// What a resource looks like, and how it dwindles: each part says down to how much of the resource it
    /// is there. The same resource always looks the same.
    /// </summary>
    public static class ResourceLayout
    {
        const int Tufts = 16, Bushes = 4, Stones = 7, Chips = 6, Lumps = 6;

        /// <summary>How much of what fits is left, from 0 to 1.</summary>
        public static float Share(float quantity, float capacity) => capacity > 0 ? Math.Clamp(quantity / capacity, 0, 1) : 0;

        /// <summary>
        /// How many trees of a stand are still up; the rest are stumps. The last one goes with the last wood.
        /// </summary>
        public static int TreesUp(int trees, float share)
        {
            var up = 0;
            while (up < trees && share > up / (float)trees) up++;
            return up;
        }

        /// <param name="trees">For wood, the wild trees on its tile. The first of them is felled last.</param>
        public static List<Prop> Of(ResourceKind kind, long id, int tileX, int tileY, IReadOnlyList<Plant> trees = null)
        {
            var into = new List<Prop>();
            var dice = new TileDice((ulong)id, tileX, tileY);
            // Hard things lie to one side of the tile's middle, between the lines that people walk along.
            var side = (MathF.Floor(dice.Next() * 8) + 0.5f) * MathF.PI / 4;
            float sideX = MathF.Sin(side) * 3.1f, sideY = MathF.Cos(side) * 3.1f;
            switch (kind)
            {
                case ResourceKind.Wood:
                    for (var i = 0; i < (trees?.Count ?? 0); i++)
                        into.Add(new Prop(PropShape.Stump, TileSpace.ToMetres(trees[i].X - tileX - 0.5f), TileSpace.ToMetres(trees[i].Y - tileY - 0.5f), trees[i].Turn, trees[i].Size)
                        { UpTo = i / (float)trees.Count });
                    if (into.Count > 0) break;
                    // Where no tree can stand there is dead wood.
                    for (var i = 0; i < 3; i++) into.Add(new Prop(PropShape.Log, sideX + (i - 1) * 0.5f, sideY, dice.Next() * 0.4f) { Lies = true, Above = i / 3f });
                    break;

                case ResourceKind.Berries:
                    for (var i = 0; i < Bushes; i++)
                    {
                        float turn = side + i * 1.6f + dice.Next() * 0.5f, away = 1.1f + dice.Next() * 1.1f;
                        var bush = new Prop(PropShape.Bush, MathF.Sin(turn) * away, MathF.Cos(turn) * away, dice.Next() * 6.28f, 0.75f + dice.Next() * 0.3f);
                        into.Add(bush);
                        // Two pickings on each bush.
                        bush.Shape = PropShape.Fruit;
                        for (var k = 0; k < 2; k++)
                        {
                            bush.Turn += 2;
                            bush.Above = (k * Bushes + i) / (2f * Bushes);
                            into.Add(bush);
                        }
                    }
                    break;

                case ResourceKind.Fibre:
                    for (var i = 0; i < Tufts; i++)
                    {
                        float turn = dice.Next() * 6.28f, away = 2.6f * MathF.Sqrt(dice.Next());
                        var tuft = new Prop(PropShape.Fibre, MathF.Sin(turn) * away, MathF.Cos(turn) * away, dice.Next() * 6.28f, 0.75f + dice.Next() * 0.5f) { Above = i / (float)Tufts };
                        into.Add(tuft);
                        tuft.Shape = PropShape.Stubble;
                        (tuft.Above, tuft.UpTo) = (-1, tuft.Above);
                        into.Add(tuft);
                    }
                    break;

                case ResourceKind.Stone:
                case ResourceKind.Ore:
                    var ore = kind == ResourceKind.Ore;
                    var loose = ore ? PropShape.OreStone : PropShape.Stone;
                    // The big one goes last, and chips stay behind.
                    into.Add(Rock(ore ? PropShape.OreBoulder : PropShape.Boulder, 0.25f, 0.7f + dice.Next() * 0.25f, 0));
                    for (var i = 0; i < Stones; i++) into.Add(Rock(loose, 1.35f, 1 + dice.Next() * 0.9f, (i + 1f) / (Stones + 1)));
                    for (var i = 0; i < Chips; i++) into.Add(Rock(loose, 1.5f, 0.3f + dice.Next() * 0.3f, -1));
                    break;

                case ResourceKind.Clay:
                    into.Add(new Prop(PropShape.ClayPit, sideX, sideY, side, 0.75f) { Lies = true });
                    for (var i = 0; i < Lumps; i++)
                    {
                        var turn = i * 1.05f + dice.Next() * 0.6f;
                        into.Add(new Prop(PropShape.ClayLump, sideX + MathF.Sin(turn) * 1.25f, sideY + MathF.Cos(turn) * 1.25f, dice.Next() * 6.28f, 0.6f + dice.Next() * 0.6f) { Lies = true, Above = i / (float)Lumps });
                    }
                    break;

                // The water itself is there to see.
                case ResourceKind.Water:
                    break;

                // Something left on the ground.
                default:
                    into.Add(new Prop(PropShape.Basket, 0, 0) { Lies = true, Above = 0 });
                    break;
            }
            return into;

            Prop Rock(PropShape shape, float spread, float size, float above)
            {
                float turn = dice.Next() * 6.28f, away = spread * (0.6f + 0.4f * dice.Next());
                return new Prop(shape, sideX + MathF.Sin(turn) * away, sideY + MathF.Cos(turn) * away, dice.Next() * 6.28f, size) { Variant = (int)(dice.Next() * Stone.Shapes), Lies = true, Above = above };
            }
        }
    }
}
