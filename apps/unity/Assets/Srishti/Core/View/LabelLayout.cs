using System;
using System.Collections.Generic;

namespace Srishti.Core.View
{
    /// <summary>A name that wants to be shown on screen, in pixels.</summary>
    public struct LabelWish
    {
        public long Id;
        /// <summary>Middle of the label.</summary>
        public float X, Y;
        public float Width, Height;
        /// <summary>Those with more go first.</summary>
        public float Weight;
    }

    /// <summary>Picks the names that can be shown without covering each other, the weightiest first.</summary>
    public static class LabelLayout
    {
        /// <summary>Least pixels between two names.</summary>
        const float Gap = 4;

        public static void Choose(List<LabelWish> wishes, List<LabelWish> shown)
        {
            shown.Clear();
            // The same order every frame, so that equal ones don't flicker.
            wishes.Sort((a, b) => a.Weight != b.Weight ? b.Weight.CompareTo(a.Weight) : a.Id.CompareTo(b.Id));
            foreach (var wish in wishes)
                if (!shown.Exists(s => Math.Abs(s.X - wish.X) < (s.Width + wish.Width) / 2 + Gap && Math.Abs(s.Y - wish.Y) < (s.Height + wish.Height) / 2 + Gap))
                    shown.Add(wish);
        }
    }
}
