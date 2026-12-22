using System;
using System.Linq;
using System.Numerics;
using NUnit.Framework;
using Srishti.Core.View;

namespace Srishti.Core.Tests
{
    public class TouchTests
    {
        const float Slop = 10;
        TouchGesture _touch;

        [SetUp]
        public void Start() => _touch = new TouchGesture();

        void Read(params (int Id, float X, float Y)[] fingers) => Read(true, fingers);
        void Read(bool onWorld, params (int Id, float X, float Y)[] fingers) =>
            _touch.Read(fingers.Select(f => new Finger(f.Id, new Vector2(f.X, f.Y))).ToList(), Slop, _ => onWorld);
        void Lift(int id, float x, float y) => _touch.Read(new[] { new Finger(id, new Vector2(x, y), true) }, Slop, _ => true);

        void AssertStill()
        {
            Assert.That(_touch.Drag, Is.EqualTo(Vector2.Zero));
            Assert.That(_touch.Slide, Is.EqualTo(Vector2.Zero));
            Assert.That(_touch.Spread, Is.EqualTo(1));
            Assert.That(_touch.Twist, Is.EqualTo(0));
        }

        [Test]
        public void A_short_touch_is_a_tap()
        {
            Read((1, 100, 100));
            Read((1, 104, 100));
            AssertStill();
            Assert.That(_touch.Tap, Is.Null);
            Lift(1, 104, 100);
            Assert.That(_touch.Tap, Is.EqualTo(new Vector2(104, 100)));
            Read();
            Assert.That(_touch.Tap, Is.Null);
        }

        [Test]
        public void A_touch_that_comes_and_goes_within_a_slow_frame_is_a_tap()
        {
            Lift(1, 50, 60);
            Assert.That(_touch.Tap, Is.EqualTo(new Vector2(50, 60)));
        }

        [Test]
        public void A_drag_moves_by_what_the_finger_moved_and_is_no_tap()
        {
            Read((1, 100, 100));
            Read((1, 120, 100));
            AssertStill();
            Read((1, 125, 103));
            Assert.That(_touch.Drag, Is.EqualTo(new Vector2(5, 3)));
            Lift(1, 125, 103);
            Assert.That(_touch.Tap, Is.Null);
        }

        [Test]
        public void A_touch_on_a_panel_leaves_the_world_alone()
        {
            Read(false, (1, 100, 100));
            Read((1, 150, 100));
            Read((1, 200, 100));
            AssertStill();
            Lift(1, 200, 100);
            Assert.That(_touch.Tap, Is.Null);
        }

        [Test]
        public void Fingers_that_part_pinch()
        {
            Read((1, 100, 100), (2, 200, 100));
            Read((1, 80, 100), (2, 220, 100));
            Read((2, 290, 100), (1, 10, 100));
            Assert.That(_touch.Spread, Is.EqualTo(2).Within(1e-4));
            Assert.That(_touch.Twist, Is.EqualTo(0).Within(1e-4));
            Assert.That(_touch.Middle, Is.EqualTo(new Vector2(150, 100)));
            Assert.That(_touch.Slide, Is.EqualTo(Vector2.Zero));
        }

        [Test]
        public void Fingers_that_turn_twist_clockwise()
        {
            Read((1, 100, 100), (2, 200, 100));
            Read((1, 100, 130), (2, 200, 70));
            var turned = _touch.Twist;
            Assert.That(turned, Is.GreaterThan(0));
            Read((1, 100, 100), (2, 200, 100));
            Assert.That(_touch.Twist, Is.EqualTo(-turned).Within(1e-3));
        }

        [Test]
        public void Fingers_that_go_together_slide()
        {
            Read((1, 100, 100), (2, 200, 100));
            Read((1, 100, 115), (2, 202, 115));
            Read((1, 100, 135), (2, 204, 135));
            Assert.That(_touch.Slide, Is.EqualTo(new Vector2(1, 20)));
            Assert.That(_touch.Spread, Is.EqualTo(1));
        }

        [Test]
        public void A_finger_more_or_less_never_jumps()
        {
            Read((1, 100, 100));
            Read((1, 130, 100));
            Read((1, 135, 100), (2, 400, 500));
            AssertStill();
            Read((1, 135, 100), (2, 440, 540));
            Read((2, 440, 540));
            AssertStill();
            Read((2, 443, 540));
            Assert.That(_touch.Drag, Is.EqualTo(new Vector2(3, 0)));
            Read((3, 10, 10));
            AssertStill();
        }
    }
}
