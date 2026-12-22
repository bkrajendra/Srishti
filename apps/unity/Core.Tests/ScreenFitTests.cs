using NUnit.Framework;
using Srishti.Core.Hud;

namespace Srishti.Core.Tests
{
    public class ScreenFitTests
    {
        static float Unit(float height, ScreenFit fit) => height / ScreenFit.FullHeight * fit.Scale;

        [TestCase(1920, 1080)]
        [TestCase(1366, 768)]
        [TestCase(1603, 932)]
        public void A_computers_screen_stays_as_it_was(float width, float height)
        {
            var fit = ScreenFit.Of(width, height, false);
            Assert.That((fit.Scale, fit.IsUpright, fit.IsLow), Is.EqualTo((1f, false, false)));
        }

        [Test]
        public void A_narrow_window_gets_one_column_at_the_same_size() =>
            Assert.That((ScreenFit.Of(500, 900, false).Scale, ScreenFit.Of(500, 900, false).IsUpright), Is.EqualTo((1f, true)));

        [TestCase(411, 766)]
        [TestCase(360, 640)]
        [TestCase(430, 932)]
        [TestCase(820, 1080)]
        public void Held_upright_it_is_one_column_of_a_size_to_touch(float width, float height)
        {
            var fit = ScreenFit.Of(width, height, true);
            Assert.That(fit.IsUpright);
            var unit = Unit(height, fit);
            Assert.That(unit, Is.InRange(0.78f, 0.95f));
            Assert.That(width / unit, Is.InRange(459.9f, 900));
        }

        [Test]
        public void A_phone_held_across_is_low()
        {
            var fit = ScreenFit.Of(914, 325, true);
            Assert.That((fit.IsUpright, fit.IsLow), Is.EqualTo((false, true)));
            Assert.That(325 / Unit(325, fit), Is.EqualTo(560).Within(0.1));
        }

        [Test]
        public void A_tablet_held_across_has_room_for_everything()
        {
            var fit = ScreenFit.Of(1180, 750, true);
            Assert.That((fit.IsUpright, fit.IsLow), Is.EqualTo((false, false)));
            Assert.That(Unit(750, fit), Is.EqualTo(0.86).Within(0.01));
        }

        [Test]
        public void A_page_without_a_size_yet_does_no_harm() => Assert.That(ScreenFit.Of(0, 0, true).Scale, Is.EqualTo(1));
    }
}
