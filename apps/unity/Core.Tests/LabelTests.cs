using System.Collections.Generic;
using System.Linq;
using NUnit.Framework;
using Srishti.Core.View;

namespace Srishti.Core.Tests
{
    public class LabelTests
    {
        static LabelWish Wish(long id, float x, float y, float weight) => new() { Id = id, X = x, Y = y, Width = 100, Height = 20, Weight = weight };

        static List<long> Chosen(params LabelWish[] wishes)
        {
            var shown = new List<LabelWish>();
            LabelLayout.Choose(wishes.ToList(), shown);
            return shown.Select(s => s.Id).ToList();
        }

        [Test]
        public void Names_never_cover_each_other_and_the_largest_place_wins()
        {
            Assert.That(Chosen(Wish(1, 0, 0, 5), Wish(2, 50, 10, 80), Wish(3, 0, 300, 1)), Is.EqualTo(new long[] { 2, 3 }));
            Assert.That(Chosen(Wish(1, 0, 0, 5), Wish(2, 110, 0, 80)), Has.Count.EqualTo(2), "side by side");
        }

        [Test]
        public void Equal_places_keep_their_order()
        {
            Assert.That(Chosen(Wish(2, 0, 0, 5), Wish(1, 10, 0, 5)), Is.EqualTo(new long[] { 1 }));
            Assert.That(Chosen(Wish(1, 10, 0, 5), Wish(2, 0, 0, 5)), Is.EqualTo(new long[] { 1 }));
        }
    }
}
