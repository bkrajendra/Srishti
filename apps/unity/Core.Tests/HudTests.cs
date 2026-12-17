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
        static string Name(long id) => $"#{id}";
        static string Text(InspectorCard card, string row) => card.Rows.Where(r => r.Name == row).Select(r => r.Text).SingleOrDefault();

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

        [Test]
        public void A_person_is_described()
        {
            var card = InspectorCard.Of(new EntityRecord
            {
                Id = 5, Body = new HumanBody { Name = "Asha", Sex = Sex.Female, BirthTick = 1440 * (400 - 365 * 20) },
                Human = new HumanState
                {
                    Activity = new Activity { Kind = ActivityKind.Forage, Reason = "hungry" }, Vitals = new Vitals { Health = 0.9f }, Needs = new Needs { Hunger = 0.5f },
                    Inventory = new Inventory { Items = { ["stone_tool"] = 1, ["berries"] = 0 } }, Relations = new Relations { Partner = 7 },
                },
            }, Status(), Name);
            Assert.That((card.Title, card.Subtitle), Is.EqualTo(("Asha", "Woman · adult")));
            Assert.That(Text(card, "Age"), Is.EqualTo("20 years"));
            Assert.That(Text(card, "Doing"), Is.EqualTo("forage: hungry"));
            Assert.That(Text(card, "Partner"), Is.EqualTo("#7"));
            Assert.That(Text(card, "Carries"), Is.EqualTo("1 stone tool"));
            Assert.That(card.Meters.Select(m => m.Name), Is.EqualTo(new[] { "Health", "Hunger", "Thirst", "Fatigue", "Loneliness", "Danger" }));
            Assert.That(card.Meters[0].IsNeed, Is.False);
        }

        [Test]
        public void What_the_stream_leaves_out_is_left_out()
        {
            Assert.That(InspectorCard.Of(new EntityRecord { Body = new HumanBody { Name = "Ravi" } }, Status(), Name).Meters, Is.Empty);
            Assert.That(InspectorCard.Of(new EntityRecord { Body = new AnimalBody { Species = Species.Wolf }, Animal = new AnimalState() }, Status(), Name).Title, Is.EqualTo("Wolf"));
            Assert.That(InspectorCard.Of(new EntityRecord { Id = 3, Body = new UnknownBody() }, Status(), Name).Title, Is.EqualTo("#3"));
        }

        [Test]
        public void Buildings_tell_their_state_and_place()
        {
            var status = Status();
            status.Population.Settlements.Add(new SettlementSummary { Id = 1, Name = "Devgaon", X = 10, Y = 10, Radius = 3 });
            InspectorCard Of(StructureBody body, float x = 12) => InspectorCard.Of(new EntityRecord { Position = new Position { X = x, Y = 10 }, Body = body }, status, Name);
            var site = Of(new StructureBody { Kind = "brick_hut", Progress = 0.5f, Needed = { ["brick"] = 8 }, Delivered = { ["brick"] = 3 } });
            Assert.That((site.Title, site.Subtitle), Is.EqualTo(("Brick hut", "Under construction · Devgaon")));
            Assert.That(Text(site, "Materials"), Is.EqualTo("3 of 8 brick"));
            var crowd = Of(new StructureBody { Kind = "kiln", Complete = true, Condition = 9, Builders = { 1, 2, 3, 4, 5, 6, 7, 8 } });
            Assert.That(Text(crowd, "Builders"), Is.EqualTo("#1, #2, #3, #4, #5, #6 and 2 more"));
            Assert.That(Of(new StructureBody { Kind = "lean_to", Complete = true, Condition = 50 }, 40).Subtitle, Is.EqualTo("Building"));
            Assert.That(Of(new StructureBody { Kind = "lean_to", Complete = true }).Subtitle, Does.StartWith("Ruin"));
            Assert.That(Text(Of(new StructureBody { Kind = "field", Complete = true, Condition = 1, Crop = new Crop { Growth = 0.4f } }), "Crop"), Is.EqualTo("growing, 40 % grown"));
        }

        [Test]
        public void Every_entity_of_a_real_world_can_be_described()
        {
            var snapshot = Fixtures.Messages("replay.json").Select(m => m.Message).OfType<SnapshotMessage>().First();
            foreach (var entity in snapshot.Entities)
            {
                var card = InspectorCard.Of(entity, snapshot.Status, Name);
                Assert.That(card.Title, Is.Not.Empty);
                Assert.That(card.Rows, Is.Not.Empty);
            }
        }
    }
}
