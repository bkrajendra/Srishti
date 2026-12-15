using System;
using System.Collections.Generic;

namespace Srishti.Core.View
{
    public enum PickKind { None, Entity, Settlement }

    /// <summary>What the viewer has chosen: an entity, a settlement, or nothing.</summary>
    public readonly struct Pick : IEquatable<Pick>
    {
        public readonly PickKind Kind;
        public readonly long Id;

        Pick(PickKind kind, long id)
        {
            Kind = kind;
            Id = id;
        }

        public static Pick None => default;
        public static Pick Entity(long id) => new Pick(PickKind.Entity, id);
        public static Pick Settlement(long id) => new Pick(PickKind.Settlement, id);

        public bool Equals(Pick other) => Kind == other.Kind && Id == other.Id;
        public override bool Equals(object other) => other is Pick pick && Equals(pick);
        public override int GetHashCode() => ((int)Kind * 397) ^ Id.GetHashCode();
    }

    /// <summary>Something that could be meant by a click, as seen on screen in pixels.</summary>
    public struct PickCandidate
    {
        public Pick Pick;
        public float X, Y;
        /// <summary>Half its size on screen.</summary>
        public float Size;
        /// <summary>Distance from the camera.</summary>
        public float Depth;
        /// <summary>People and animals are 0, other things 1, settlements 2: a lower rank wins when both are near the click.</summary>
        public int Rank;
    }

    public static class Picker
    {
        /// <summary>Pixels by which each rank must be nearer the click to win from the one before it.</summary>
        const float RankPixels = 8;

        /// <summary>
        /// The best match for a click: the nearest on screen within <paramref name="reach"/> pixels of its
        /// edge, the one in front when several are equally near. <paramref name="visible"/> is asked, best
        /// first, so things behind a hill can be passed over.
        /// </summary>
        public static Pick Choose(List<PickCandidate> candidates, float x, float y, float reach, Func<PickCandidate, bool> visible = null)
        {
            var near = new List<(float Score, PickCandidate Candidate)>();
            foreach (var c in candidates)
            {
                var away = (float)Math.Sqrt((c.X - x) * (c.X - x) + (c.Y - y) * (c.Y - y)) - c.Size;
                if (away <= reach) near.Add((Math.Max(away, 0) + c.Rank * RankPixels, c));
            }
            near.Sort((a, b) => a.Score != b.Score ? a.Score.CompareTo(b.Score) : a.Candidate.Depth.CompareTo(b.Candidate.Depth));
            foreach (var (_, candidate) in near)
                if (visible == null || visible(candidate)) return candidate.Pick;
            return Pick.None;
        }
    }
}
