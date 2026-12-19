using System;
using System.Collections.Generic;
using System.Linq;
using NUnit.Framework;
using Srishti.Core.Hud;
using Srishti.Core.Protocol;
using Srishti.Core.View;

namespace Srishti.Core.Tests
{
    /// <summary>The cases of <see cref="LifeText"/> are those of apps/web/src/ui/narrate.test.ts.</summary>
    public class InspectorTests
    {
        const int Day = 1440;

        static string Who(long id) => id switch { 0 => "Asha", 1 => "Devan", 2 => "Mira", _ => $"#{id}" };

        static InspectorContext Around(params EntityRecord[] here) => new()
        {
            Status = new WorldStatus { Tick = Day * 400, TicksPerDay = Day, Day = 400 },
            Who = Who,
            IsHere = id => here.Any(e => e.Id == id),
            Buildings = () => here.Where(e => e.Body is StructureBody),
        };

        static Block Find(InspectorCard card, string title) => card.Blocks.SingleOrDefault(b => b.Title == title);
        static string Text(InspectorCard card, string title) => Find(card, title)?.Text;
        static (string, string)[] Numbers(InspectorCard card) => card.Blocks.Single(b => b.Kind == BlockKind.Stats).Stats;

        static EntityRecord Asha() => new()
        {
            Id = 0, Body = new HumanBody { Name = "Asha", Sex = Sex.Female, BirthTick = Day * (400 - 365 * 20) },
            Human = new HumanState
            {
                Activity = new Activity { Kind = ActivityKind.Forage, Reason = "hungry" }, Vitals = new Vitals { Health = 0.2f }, Needs = new Needs { Hunger = 0.5f },
                Emotions = new Emotions { Joy = 0.6f }, Personality = new Personality { Courage = 0.4f }, Life = new Life { Generation = 2, Stats = { Meals = 1, Gathered = 40, Hunts = 3, Kills = 1 } },
                Inventory = new Inventory { Items = { ["stone_tool"] = 1, ["berries"] = 0 } },
                Relations = new Relations { Mother = 9, Partner = 1, Children = { 2 }, Ties = { [1] = new Tie { Affinity = 0.8f }, [2] = new Tie { Affinity = -0.25f } } },
                Knowledge = { ["lean_to"] = new Knowledge { State = KnowledgeState.Mastered, Attempts = 5, Successes = 4 }, ["kiln"] = new Knowledge { State = KnowledgeState.Taught }, ["brick"] = new Knowledge { State = KnowledgeState.Hypothesised, Attempts = 1, Conditions = { Condition.NearWater, Condition.Daylight } } },
                Memory = { new MemoryItem { Tick = Day, Kind = MemoryKind.HuntedWell, Salience = 0.1f }, new MemoryItem { Tick = Day * 2, Kind = MemoryKind.Bereaved, About = 9, Salience = 0.9f } },
                Social = new SocialState { Roles = { Role.RitualLeader }, Goal = new Goal { Kind = GoalKind.Explore, Why = "the stores are low" }, Reputation = 0.7f },
            },
        };

        [Test]
        public void A_person_is_described()
        {
            var card = InspectorCard.Of(Asha(), Around());
            Assert.That((card.Title, card.Subtitle, card.Icon), Is.EqualTo(("Asha", "Woman · adult · keeper of rites", "people")));
            Assert.That(card.Tabs, Is.EqualTo(new[] { InspectorTab.Overview, InspectorTab.Mind, InspectorTab.Life, InspectorTab.Skills }));
            Assert.That(Numbers(card), Is.EqualTo(new[] { ("Age", "20"), ("Health", "20 %"), ("Generation", "2") }));
            Assert.That(Text(card, "Doing"), Is.EqualTo("forage: hungry"));
            Assert.That(Text(card, "Wants to"), Is.EqualTo("explore (the stores are low)"));
            Assert.That(card.Blocks.Where(b => b.Kind == BlockKind.Meter).Select(b => b.Title), Is.EqualTo(new[] { "Health", "Hunger", "Thirst", "Fatigue", "Loneliness", "Danger" }));
            Assert.That((Find(card, "Health").Tone, Find(card, "Health").Share), Is.EqualTo((Tone.Bad, 0.2f)), "low health is bad");
            Assert.That(Find(card, "Hunger").Tone, Is.EqualTo(Tone.Fair));
        }

        [Test]
        public void A_mind_is_described()
        {
            var asha = Asha();
            var card = InspectorCard.Of(asha, Around(), InspectorTab.Mind);
            Assert.That(card.Blocks[0].Text, Is.EqualTo("Has not stopped to think yet; lives by habit."));
            Assert.That(Text(card, "Thinks with"), Is.EqualTo("built-in rules"));
            Assert.That(Find(card, "Joy").Tone, Is.EqualTo(Tone.Plain), "a feeling is neither good nor bad");

            asha.Human.Social.Thought = new Thought { Tick = Day * 3, Trigger = Trigger.Bereaved, Goal = GoalKind.BeWithPeople, Target = 1, Accepted = true, Text = "I want Devan near.", Model = "small" };
            asha.Human.Social.Model = "large";
            card = InspectorCard.Of(asha, Around(), InspectorTab.Mind);
            Assert.That(card.Blocks[0].Text, Is.EqualTo("Day 4, grieving: chose to be among people (Devan). “I want Devan near.” (small)"));
            Assert.That(Text(card, "Thinks with"), Is.EqualTo("large"));
            asha.Human.Social.Thought = new Thought { Tick = Day * 3, Trigger = Trigger.Quarrel, Text = "the reply made no sense", Model = "small" };
            Assert.That(InspectorCard.Of(asha, Around(), InspectorTab.Mind).Blocks[0].Text, Is.EqualTo("Day 4, after a quarrel: thought it over, but the reply made no sense (small)"));
        }

        [Test]
        public void A_life_is_described_and_leads_to_the_living()
        {
            var around = Around(new EntityRecord { Id = 1, Body = new HumanBody { Name = "Devan" } });
            around.Status.Population.Settlements.Add(new SettlementSummary { Id = 4, Name = "Devgaon", Leader = 0, Acceptance = 0.6f, Priority = GoalKind.BuildShelter });
            var card = InspectorCard.Of(Asha(), around, InspectorTab.Life);
            Assert.That((Text(card, "Partner"), Find(card, "Partner").Link), Is.EqualTo(("Devan", new Link(Pick.Entity(1)))));
            Assert.That((Text(card, "Mother"), Find(card, "Mother").Link.IsSet), Is.EqualTo(("#9", false)), "the dead cannot be visited");
            Assert.That(Text(card, "Child"), Is.EqualTo("Mira"));
            Assert.That(Text(card, "Closest"), Is.EqualTo("Devan (+0.80), Mira (-0.25)"));
            Assert.That(Text(card, "Home"), Is.EqualTo("sleeps wherever night falls"));
            Assert.That(Text(card, "Leads"), Is.EqualTo("Devgaon, trusted 60 %; asked for building homes"));
            Assert.That(Text(card, "Carrying"), Is.EqualTo("a stone tool"));
            Assert.That(Text(card, "So far"), Is.EqualTo("1 meal, 40 gathered, caught something on 1 of 3 hunts"));
            Assert.That(Text(card, "Seen as"), Is.EqualTo("keeper of rites"));
            Assert.That(card.Blocks.Where(b => b.Kind == BlockKind.Item).Select(b => b.Title), Is.EqualTo(new[] { "Remembers losing #9", "Remembers a good hunt" }), "what mattered most comes first");
        }

        [Test]
        public void Crafts_are_described()
        {
            var card = InspectorCard.Of(Asha(), Around(), InspectorTab.Skills);
            Assert.That(Text(card, "Lean-to"), Is.EqualTo("mastered · 4 of 5 tries worked"));
            Assert.That(Text(card, "Kiln"), Is.EqualTo("taught · not tried yet"));
            Assert.That(Text(card, "Sun-dried bricks"), Is.EqualTo("hypothesised · 0 of 1 try worked · believes it needs water near by and daylight"));
        }

        [Test]
        public void What_the_stream_leaves_out_is_left_out()
        {
            foreach (var tab in new[] { InspectorTab.Overview, InspectorTab.Mind, InspectorTab.Life, InspectorTab.Skills })
                Assert.That(InspectorCard.Of(new EntityRecord { Body = new HumanBody { Name = "Ravi" } }, Around(), tab).Blocks.Last().Text, Is.EqualTo("Loading…"));
            foreach (var tab in new[] { InspectorTab.Overview, InspectorTab.Mind, InspectorTab.Life, InspectorTab.Skills })
                Assert.That(InspectorCard.Of(new EntityRecord { Body = new HumanBody { Name = "Ravi" }, Human = new HumanState() }, Around(), tab).Blocks, Is.Not.Empty);
            Assert.That(InspectorCard.Of(new EntityRecord { Body = new AnimalBody { Species = Species.Wolf }, Animal = new AnimalState() }, Around()).Title, Is.EqualTo("Wolf"));
            Assert.That(InspectorCard.Of(new EntityRecord { Id = 3, Body = new UnknownBody() }, Around()).Title, Is.EqualTo("#3"));
        }

        [Test]
        public void Buildings_tell_their_state_and_place()
        {
            var around = Around();
            around.Status.Population.Settlements.Add(new SettlementSummary { Id = 1, Name = "Devgaon", X = 10, Y = 10, Radius = 3 });
            InspectorCard Of(StructureBody body, float x = 12) => InspectorCard.Of(new EntityRecord { Position = new Position { X = x, Y = 10 }, Body = body }, around);
            var site = Of(new StructureBody { Kind = "brick_hut", Progress = 0.5f, Needed = { ["brick"] = 8 }, Delivered = { ["brick"] = 3 } });
            Assert.That((site.Title, site.Subtitle, Text(site, "Settlement")), Is.EqualTo(("Brick hut", "Under construction", "Devgaon")));
            Assert.That(site.Tabs, Is.Empty);
            Assert.That(Text(site, "Materials"), Is.EqualTo("3 of 8 brick"));
            var crowd = Of(new StructureBody { Kind = "kiln", Complete = true, Condition = 9, Builders = { 11, 12, 13, 14, 15, 16, 17, 18 } });
            Assert.That(Text(crowd, "Builders"), Is.EqualTo("#11, #12, #13, #14, #15, #16 and 2 more"));
            Assert.That(Find(Of(new StructureBody { Kind = "lean_to", Complete = true, Condition = 50 }, 40), "Settlement"), Is.Null);
            Assert.That(Of(new StructureBody { Kind = "lean_to", Complete = true }).Subtitle, Is.EqualTo("Ruin"));
            var field = Of(new StructureBody { Kind = "field", Complete = true, Condition = 1, Crop = new Crop { Growth = 0.4f, TendedTick = Day * 397 } });
            Assert.That((Text(field, "Crop"), Text(field, "Last tended")), Is.EqualTo(("growing, 40 % grown", "3 days ago")));
            var store = Of(new StructureBody { Kind = "store_pit", Complete = true, Condition = 9, StoreCapacity = 60, Stock = { ["berries"] = 5, ["meat"] = 2, ["pot"] = 1 }, Given = { new long[] { 0, 4 }, new long[] { 1, 30 } } });
            Assert.That((store.Title, Text(store, "Holds"), Text(store, "Put in most"), Text(store, "Took out most")), Is.EqualTo(("Storage pit", "7 of 60 food", "Devan 30, Asha 4", (string)null)));
            Assert.That(Text(store, "In store"), Is.EqualTo("5 berries, 2 meat, a pot"));
        }

        [Test]
        public void A_settlement_is_described()
        {
            var place = new SettlementSummary
            {
                Id = 1, Name = "Devgaon", X = 10, Y = 10, Radius = 3, Residents = 12, Structures = 2, StoredFood = 1500, Leader = 1, Acceptance = 0.75f, Council = { 0, 2 }, Form = GovernanceForm.Council,
                Schools = { 0 }, Relations = { new StanceSummary { Other = 2, Stance = Stance.Wary, AtWar = true, Raids = 1 }, new StanceSummary { Other = 3, Stance = Stance.Neutral } },
            };
            EntityRecord Built(long id, string kind, float x) => new() { Id = id, Position = new Position { X = x, Y = 10 }, Body = new StructureBody { Kind = kind, Complete = true, Condition = 9 } };
            var around = Around(new EntityRecord { Id = 0, Body = new HumanBody() }, Built(20, "store_pit", 13), Built(21, "lean_to", 10), Built(22, "lean_to", 30));
            around.Status.Population.Settlements.AddRange(new[] { place, new SettlementSummary { Id = 2, Name = "Sarghar" }, new SettlementSummary { Id = 3, Name = "Bhipur" } });

            var card = InspectorCard.Of(place, around, InspectorTab.Skills);
            Assert.That(card.Tab, Is.EqualTo(InspectorTab.Overview), "a place has no skills");
            Assert.That((card.Title, card.Subtitle), Is.EqualTo(("Devgaon", "Settlement · since day 1")));
            Assert.That(Numbers(card), Is.EqualTo(new[] { ("People", "12"), ("Buildings", "2"), ("Food", "1,500") }));
            Assert.That(Text(card, "Led by"), Is.EqualTo("Devan and a council of 2 (trusted 75 %)"));
            Assert.That((Text(card, "Sarghar"), Find(card, "Sarghar").Link), Is.EqualTo(("at war, 1 raid sent", new Link(Pick.Settlement(2)))));
            Assert.That(Find(card, "Bhipur"), Is.Null, "nothing to tell of a neutral neighbour");

            card = InspectorCard.Of(place, around, InspectorTab.People);
            Assert.That(card.Blocks.Skip(1).Select(b => (b.Title, b.Text, b.Link.IsSet)), Is.EqualTo(new[] { ("Devan", "Leader", false), ("Asha", "Council, teacher", true), ("Mira", "Council", false) }));

            card = InspectorCard.Of(place, around, InspectorTab.Buildings);
            Assert.That(card.Blocks.Select(b => b.Text), Is.EqualTo(new[] { "1 × lean-to, 1 × storage pit", "#21", "#20" }), "from the middle outwards, and none that stand elsewhere");
            Assert.That(Numbers(InspectorCard.Of(place, around, InspectorTab.Stock)), Is.EqualTo(new[] { ("Food stored", "1,500"), ("Stores", "1") }));

            place.Leader = null;
            place.ElectionTick = Day * 401;
            Assert.That(Text(InspectorCard.Of(place, around), "Led by"), Is.EqualTo("nobody yet; choosing on day 402"));
            Assert.That(InspectorCard.Of((SettlementSummary)null, around).Subtitle, Is.EqualTo("No longer standing"));
        }

        [Test]
        public void Everything_in_a_real_world_can_be_described()
        {
            var snapshot = Fixtures.Messages("replay.json").Select(m => m.Message).OfType<SnapshotMessage>().First();
            var around = Around(snapshot.Entities.ToArray());
            around.Status = snapshot.Status;
            foreach (InspectorTab tab in System.Enum.GetValues(typeof(InspectorTab)))
            {
                foreach (var entity in snapshot.Entities)
                {
                    var card = InspectorCard.Of(entity, around, tab);
                    Assert.That(card.Title, Is.Not.Empty);
                    Assert.That(card.Blocks, Is.Not.Empty);
                }
                foreach (var place in snapshot.Status.Population.Settlements) Assert.That(InspectorCard.Of(place, around, tab).Blocks, Is.Not.Empty);
            }
        }

        [Test]
        public void Memories_are_recalled_in_plain_words()
        {
            Assert.That(LifeText.Recall(new MemoryItem { Kind = MemoryKind.Bereaved, About = 1 }, Who), Is.EqualTo("losing Devan"));
            Assert.That(LifeText.Recall(new MemoryItem { Kind = MemoryKind.Discovered, Detail = "brick" }, Who), Is.EqualTo("first making sun-dried bricks"));
            Assert.That(LifeText.Recall(new MemoryItem { Kind = MemoryKind.Robbed, About = 1 }, Who), Is.EqualTo("Devan taking food from their home"));
            Assert.That(LifeText.Recall(new MemoryItem { Kind = MemoryKind.Gathered, About = 0, Detail = "Tesu" }, Who), Is.EqualTo("a rite for Tesu"));
        }

        [Test]
        public void Places_and_warnings_name_who_told_of_them()
        {
            Assert.That(LifeText.KnowsOf(null, Who), Is.EqualTo("no food places in mind"));
            var lore = new List<Lore> { new() { Topic = Topic.Food }, new() { Topic = Topic.Food, HeardFrom = 7, Hops = 3 }, new() { Topic = Topic.Danger } };
            Assert.That(LifeText.KnowsOf(lore, Who), Is.EqualTo("2 food places, 1 heard from #7 (up to 3 tellings away)"));
            var warning = new List<Lore> { new() { Topic = Topic.Danger, SeenTick = 100, HeardFrom = 4, Hops = 1 } };
            Assert.That(LifeText.WarnedBy(warning, 120, 60, Who), Is.EqualTo("warned of a wolf by #4"));
            Assert.That(LifeText.WarnedBy(warning, 200, 60, Who), Is.Null);
        }

        [Test]
        public void Words_beliefs_and_norms_are_listed()
        {
            Assert.That(LifeText.Words(null), Is.EqualTo("no words yet"));
            Assert.That(LifeText.Words(new Dictionary<string, string> { ["water"] = "mika", ["wolf"] = "tesu", ["clay"] = "bodo", ["berries"] = "kalo" }, 3), Is.EqualTo("wolf: tesu, water: mika, berries: kalo"));
            Assert.That(LifeText.Believes(null), Is.Null);
            Assert.That(LifeText.Believes(new Dictionary<string, Belief> { ["Tesu"] = new() { Cause = Cause.Sickness, Strength = 0.3f }, ["Mora"] = new() { Cause = Cause.Predator, Strength = 0.9f } }),
                Is.EqualTo("Mora, who sends the wolves (strong); Tesu, who sends sickness (faint)"));
            Assert.That(LifeText.HoldsTo(new Dictionary<string, float> { ["share_with_kin"] = 0.5f, ["leave_others_stores"] = 0.1f }), Is.EqualTo("food is shared with one's own"));
            Assert.That(LifeText.HoldsTo(new Dictionary<string, float>()), Is.Null);
        }

        [Test]
        public void Model_calls_are_told()
        {
            var status = Around().Status;
            var call = new LlmCall { Entity = 0, Trigger = Trigger.Quarrel, Tick = Day, Model = "small", TokensIn = 900, TokensOut = 40, LatencyMs = 350, Outcome = CallOutcome.Accepted, Goal = GoalKind.Explore, Detail = "Far is better.", CostInr = 0.02, Attempts = 2 };
            Assert.That(CallText.Line(call, status, Who), Is.EqualTo("Day 2 · Asha · after a quarrel · small · 900/40 tok · 350 ms · ₹0.02 · retried"));
            Assert.That(CallText.Summary(call, Who), Is.EqualTo("goal: explore. “Far is better.”"));
            Assert.That(CallText.Total(new[] { call, call }), Is.EqualTo("2 shown, 1,880 tokens, ₹0.04"));
            call.Response = "";
            Assert.That(CallText.Details(call).Select(b => b.Text), Has.Some.EqualTo("(empty: the model returned no answer text)"));
        }

        [Test]
        public void A_shelter_lists_who_is_asleep_in_it()
        {
            var hut = new EntityRecord { Id = 5, Body = new StructureBody { Kind = "brick_hut", Complete = true, Condition = 1, Capacity = 6 } };
            var around = Around(hut, Asha());
            Assert.That(InspectorCard.Of(hut, around).Blocks.Any(b => b.Title == "Asleep here"), Is.False);
            around.SleepersIn = id => id == 5 ? new long[] { 0, 1 } : Array.Empty<long>();
            var blocks = InspectorCard.Of(hut, around).Blocks;
            Assert.That(blocks.SkipWhile(b => b.Title != "Asleep here").Skip(1).Select(b => b.Title), Is.EqualTo(new[] { "Asha", "Devan" }));
        }
    }
}
