using System;
using NUnit.Framework;
using Srishti.Core.View;

namespace Srishti.Core.Tests
{
    public class SharpnessTests
    {
        /// <summary>Draws for a while; a frame takes as long as its pixels, but never less than the screen's 16.7 ms.</summary>
        static int Draw(Sharpness sharp, double seconds, double fullMs)
        {
            var changes = 0;
            for (var t = 0.0; t < seconds;)
            {
                var frame = Math.Max(16.7, fullMs * sharp.Share * sharp.Share) / 1000;
                t += frame;
                if (sharp.Drew(frame)) changes++;
            }
            return changes;
        }

        [Test]
        public void AFastMachineDrawsEveryPixel()
        {
            var sharp = new Sharpness();
            Assert.That(Draw(sharp, 60, 10), Is.Zero);
            Assert.That(sharp.Share, Is.EqualTo(1));
        }

        [Test]
        public void ASlowOneGetsFewerPixelsAndSettles()
        {
            var sharp = new Sharpness();
            Draw(sharp, 10, 60);
            Assert.That(60 * sharp.Share * sharp.Share, Is.LessThan(37));
            Assert.That(sharp.Share, Is.GreaterThan(Sharpness.Least));
            Assert.That(Draw(sharp, 50, 60), Is.Zero, "no going up and down");
        }

        [Test]
        public void TheSlowestStopsAtTheLeast()
        {
            var sharp = new Sharpness();
            Draw(sharp, 30, 1000);
            Draw(sharp, 30, 200);
            Assert.That(sharp.Share, Is.EqualTo(Sharpness.Least));
        }

        [Test]
        public void ItSharpensAgainWhenThereIsLessToDraw()
        {
            var sharp = new Sharpness();
            Draw(sharp, 10, 80);
            Assert.That(sharp.Share, Is.LessThan(0.8f));
            Draw(sharp, 90, 10);
            Assert.That(sharp.Share, Is.EqualTo(1));
        }

        [Test]
        public void APageInTheBackgroundIsNotSlow()
        {
            var sharp = new Sharpness();
            for (var i = 0; i < 50; i++) Assert.That(sharp.Drew(1), Is.False);
            Assert.That(sharp.Share, Is.EqualTo(1));
        }
    }
}
