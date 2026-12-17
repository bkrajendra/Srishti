using System;
using System.Linq;
using NUnit.Framework;
using Srishti.Core.Hud;
using Srishti.Core.Net;
using Srishti.Core.Protocol;

namespace Srishti.Core.Tests
{
    public class HudTests
    {
        static WorldStatus Status(double speed = 1) => new() { Tick = 1440 * 400, TicksPerDay = 1440, Day = 400, MinuteOfDay = 485, Year = 1, Season = Season.Summer, Speed = speed };

        [Test]
        public void The_date_counts_from_one()
        {
            Assert.That(HudText.Date(Status()), Is.EqualTo("Year 2 · Summer · Day 401, 08:05"));
            Assert.That(HudText.Clock(0), Is.EqualTo("00:00"));
            Assert.That(HudText.Clock(1439), Is.EqualTo("23:59"));
        }

        [Test]
        public void Speed_is_shown_as_the_host_runs_it()
        {
            Assert.That(HudText.Speeds.Select(HudText.Speed), Is.EqualTo(new[] { "0.1×", "1×", "10×", "100×", "1000×" }));
            Assert.That(HudText.Pace(Status(0.1)), Is.EqualTo("0.1×"));
            Assert.That(HudText.IsSpeed(Status(0.1), 0.1), Is.True);
            Assert.That(HudText.IsSpeed(Status(3), 1), Is.False);
            var paused = Status();
            paused.Paused = true;
            Assert.That(HudText.Pace(paused), Is.EqualTo("Paused"));
            var fastest = Status();
            fastest.MaxSpeed = true;
            Assert.That(HudText.Pace(fastest), Is.EqualTo("Max speed"));
            Assert.That(HudText.IsSpeed(fastest, 1), Is.False);
        }

        [Test]
        public void The_connection_is_in_words()
        {
            Assert.That(HudText.Connection(new ConnectionState { Phase = ConnectionPhase.Connected }), Is.EqualTo("Live"));
            Assert.That(HudText.Connection(new ConnectionState { Phase = ConnectionPhase.Connecting }), Is.EqualTo("Connecting"));
            Assert.That(HudText.Connection(new ConnectionState { Phase = ConnectionPhase.Connecting, Attempt = 2 }), Is.EqualTo("Reconnecting, try 3"));
            Assert.That(HudText.Connection(new ConnectionState { Phase = ConnectionPhase.Disconnected, RetryIn = TimeSpan.FromSeconds(1.2) }), Is.EqualTo("Offline, next try in 2 s"));
        }
    }
}
