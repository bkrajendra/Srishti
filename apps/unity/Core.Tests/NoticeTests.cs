using System.Linq;
using NUnit.Framework;
using Srishti.Core.Hud;
using Srishti.Core.Protocol;

namespace Srishti.Core.Tests
{
    /// <summary>The alert cases are those of apps/web/src/ui/alerts.test.ts.</summary>
    public class NoticeTests
    {
        static WorldStatus Status(bool daylight = true, Season season = Season.Spring, double speed = 1, bool max = false, string world = "w", long year = 0) => new()
        {
            WorldId = world, Tick = 100, Day = 3, Year = year, Season = season, IsDaylight = daylight, Speed = speed, MaxSpeed = max, TicksPerDay = 1440, BaseTicksPerSecond = 1,
        };

        static Alert Toast(string text = "t") => new() { Kind = AlertKind.Chronicle, Text = text };
        static Alert Banner(string text = "b") => new() { Kind = AlertKind.Milestone, IsBanner = true, Text = text };

        [Test]
        public void World_firsts_take_the_banner()
        {
            var founded = Alerts.Classify(new SettlementFoundedEvent { Settlement = 1, Name = "Asha", Residents = 6 }, "t");
            Assert.That((founded.Kind, founded.IsBanner, founded.Title), Is.EqualTo((AlertKind.Milestone, true, "A settlement is born")));
            var first = Alerts.Classify(new DiscoveredEvent { Entity = 4, Name = "Ira", Recipe = "pot", FirstInWorld = true }, "t");
            Assert.That((first.Kind, first.IsBanner, first.Subject), Is.EqualTo((AlertKind.Milestone, true, (long?)4)));
            Assert.That(Alerts.Classify(new WarBeganEvent { A = 1, B = 2 }, "t").Title, Is.EqualTo("War"));
        }

        [Test]
        public void Achievements_and_losses_are_toasts()
        {
            var role = Alerts.Classify(new RoleRecognisedEvent { Entity = 2, Name = "Ira", Role = Role.Healer }, "t");
            Assert.That((role.Kind, role.IsBanner, role.Subject), Is.EqualTo((AlertKind.Achievement, false, (long?)2)));
            Assert.That(Alerts.Classify(new DiedEvent { Entity = 2, Name = "Ira", AgeDays = 9000, Cause = DeathCause.OldAge }, "t").Kind, Is.EqualTo(AlertKind.Loss));
            var missed = Alerts.Classify(new HuntedEvent { Hunter = 3, Prey = 9, Species = Species.Boar }, "t");
            Assert.That((missed.Kind, missed.Subject), Is.EqualTo((AlertKind.Loss, (long?)3)));
            var left = Alerts.Classify(new FactionLeftEvent { Settlement = 1, Name = "Asha", Members = { 1, 2 }, Head = 1, Reason = "r" }, "t");
            Assert.That((left.Kind, left.Subject), Is.EqualTo((AlertKind.Chronicle, (long?)1)));
        }

        [Test]
        public void Routine_events_are_not_announced()
        {
            Assert.That(Alerts.Classify(new SharedEvent { Giver = 1, Receiver = 2 }, "t"), Is.Null);
            Assert.That(Alerts.Classify(new DiedEvent { Entity = 7, Species = Species.Deer, Cause = DeathCause.Hunted }, "t"), Is.Null);
            Assert.That(Alerts.Classify(new FoughtEvent { A = 1, B = 2, Cause = FightCause.Quarrel, Hurt = { 2 } }, "t"), Is.Null);
        }

        [Test]
        public void Killings_wars_and_drive_offs_name_their_subject()
        {
            Assert.That(Alerts.SubjectOf(new PairBondedEvent { A = 5, B = 6 }), Is.EqualTo(5));
            Assert.That(Alerts.SubjectOf(new MoneyEmergedEvent { Good = ResourceKind.Cord }), Is.Null);
            var killed = Alerts.Classify(new FoughtEvent { A = 1, B = 2, Cause = FightCause.Grudge, Killed = 2 }, "t");
            Assert.That((killed.Kind, killed.Subject), Is.EqualTo((AlertKind.Loss, (long?)2)));
            var drove = Alerts.Classify(new DroveOffEvent { Animal = 9, Species = Species.Wolf, Prey = 3, Defenders = { 1 } }, "t");
            Assert.That((drove.Kind, drove.Subject), Is.EqualTo((AlertKind.Achievement, (long?)3)));
        }

        [Test]
        public void The_clock_tells_dawn_night_and_seasons()
        {
            Assert.That(Alerts.FromClock(null, Status()), Is.Empty);
            Assert.That(Alerts.FromClock(Status(daylight: false, world: "a"), Status(world: "b")), Is.Empty);
            Assert.That(Alerts.FromClock(Status(daylight: false), Status()).Select(a => (a.Kind, a.IsBanner, a.Text)), Is.EqualTo(new[] { (AlertKind.Dawn, false, "Dawn, day 4") }));
            Assert.That(Alerts.FromClock(Status(), Status(daylight: false)).Single().Kind, Is.EqualTo(AlertKind.Night));
            Assert.That(Alerts.FromClock(Status(season: Season.Autumn), Status(season: Season.Winter, year: 1)).Single().Text, Is.EqualTo("Winter has come, year 2"));
        }

        [Test]
        public void Dawn_and_night_are_left_out_when_days_fly_by()
        {
            Assert.That(Alerts.FromClock(Status(daylight: false, speed: 100), Status(speed: 100)), Is.Empty);
            Assert.That(Alerts.FromClock(Status(max: true), Status(max: true, season: Season.Summer, daylight: false)), Has.Count.EqualTo(1));
        }

        [Test]
        public void Toasts_come_apart_and_go_in_time()
        {
            var board = new NoticeBoard();
            Assert.That(board.Announce(Toast("a")), Is.True);
            Assert.That(board.Announce(Toast("b")), Is.False, "too soon after the last");
            board.Advance(0.6);
            Assert.That(board.Announce(Toast("c")), Is.True);
            Assert.That(board.Toasts.Select(n => n.Alert.Text), Is.EqualTo(new[] { "a", "c" }));
            board.Advance(6.5);
            Assert.That(board.Toasts.Select(n => n.Alert.Text), Is.EqualTo(new[] { "c" }));
            board.Advance(0.5);
            Assert.That(board.Toasts, Is.Empty);
        }

        [Test]
        public void Only_so_many_toasts_are_shown_and_the_oldest_go_for_good()
        {
            var board = new NoticeBoard();
            for (var i = 0; i < 6; i++)
            {
                board.Announce(Toast($"{i}"));
                board.Advance(1);
            }
            Assert.That(board.Toasts.Select(n => n.Alert.Text), Is.EqualTo(new[] { "3", "4", "5" }));
            board.MostShown = 5;
            board.Dismiss(board.Toasts[2]);
            Assert.That(board.Toasts.Select(n => n.Alert.Text), Is.EqualTo(new[] { "3", "4" }));
            board.MostShown = 0;
            Assert.That(board.Toasts, Is.Empty);
            board.Advance(1);
            board.Announce(Toast());
            Assert.That(board.Toasts, Is.Empty, "notices are off");
        }

        [Test]
        public void Banners_wait_their_turn_and_more_become_toasts()
        {
            var board = new NoticeBoard { MostShown = 5 };
            for (var i = 0; i < 3; i++) Assert.That(board.Announce(Banner($"{i}")), Is.True);
            Assert.That(board.Announce(Banner("3")), Is.True, "too many waiting, so it is shown as a toast");
            Assert.That(board.Toasts.Single().Alert.Text, Is.EqualTo("3"));
            Assert.That(board.Banner.Alert.Text, Is.EqualTo("0"));
            board.Advance(5.5);
            Assert.That(board.Banner.Alert.Text, Is.EqualTo("1"), "the next waits until the first has gone");
            Assert.That(board.Banner.SecondsLeft, Is.EqualTo(5.5));
        }

        [Test]
        public void A_notice_stays_while_the_pointer_rests_on_it()
        {
            var board = new NoticeBoard();
            board.Announce(Toast());
            var toast = board.Toasts[0];
            board.Advance(6.9);
            board.Hold(toast, true);
            board.Advance(60);
            Assert.That(board.Toasts, Has.Count.EqualTo(1));
            board.Hold(toast, false);
            board.Advance(0.7);
            Assert.That(board.Toasts, Has.Count.EqualTo(1), "time to read it after letting go");
            board.Advance(0.2);
            Assert.That(board.Toasts, Is.Empty);
        }

        [Test]
        public void The_map_has_the_web_colours()
        {
            Assert.That(MapColours.Of(TerrainKind.Mountain, 300, 1, 1), Is.EqualTo((0.93f, 0.94f, 0.96f)));
            var tints = Enumerable.Range(0, 200).Select(i => MapColours.Tint(i * 7, i * 13)).ToList();
            Assert.That(tints.Min(), Is.GreaterThanOrEqualTo(0.92f));
            Assert.That(tints.Max(), Is.LessThan(1.08f));
            Assert.That(tints.Distinct().Count(), Is.GreaterThan(100));
            // As the web computes it: h = imul(h ^ (h >>> 13), 1274126177) with h = (3 * 374761393 + 5 * 668265263) | 0.
            Assert.That(MapColours.Tint(3, 5), Is.EqualTo(0.92f + 0.16f * 0.608f).Within(1e-6));
        }
    }
}
