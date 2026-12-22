using System.Linq;
using System.Numerics;
using NUnit.Framework;
using Srishti.Core.Hud;
using Srishti.Core.Protocol;
using Srishti.Core.View;

namespace Srishti.Core.Tests
{
    /// <summary>The narrator's cases are those of apps/web/src/ui/narrate.test.ts.</summary>
    public class PanelTests
    {
        static string Who(long id) => id switch { 0 => "Asha", 1 => "Devan", 2 => "Mira", _ => $"#{id}" };
        static string Tell(HistoryEvent e) => Narrator.Tell(e, Who);

        [Test]
        public void Lives_are_told()
        {
            var born = new BornEvent { Entity = 2, Name = "Mira", Mother = 0, Father = 1, Generation = 1 };
            Assert.That(Tell(born), Is.EqualTo("Mira was born to Asha and Devan (generation 1)"));
            Assert.That(Narrator.IsNotable(born), Is.True);
            Assert.That(Narrator.IsNotable(new BornEvent { Species = Species.Rabbit }), Is.False);
            Assert.That(Tell(new DiedEvent { Name = "Asha", AgeDays = 365 * 61 + 3, Cause = DeathCause.OldAge, Children = { 2, 3 } }), Is.EqualTo("Asha died of old age at 61, leaving 2 children"));
            Assert.That(Tell(new RoleRecognisedEvent { Name = "Asha", Role = Role.Craftsperson }), Is.EqualTo("Asha is now known as a craftsperson"));
        }

        [Test]
        public void Crafts_and_trade_are_told()
        {
            var first = new DiscoveredEvent { Name = "Asha", Recipe = "brick", FirstInWorld = true };
            Assert.That(Tell(first), Is.EqualTo("Asha worked out how to make sun-dried bricks, a first for this world"));
            Assert.That(Narrator.IsNotable(first), Is.True);
            Assert.That(Narrator.IsNotable(new DiscoveredEvent { Name = "Asha", Recipe = "brick" }), Is.False);
            Assert.That(Tell(new TaughtEvent { Teacher = 0, Learner = 1, Recipe = "stone_tool" }), Is.EqualTo("Asha showed Devan how to make a stone tool, though not every detail"));
            Assert.That(Tell(new StructureCompletedEvent { Structure = "lean_to", Builders = { 0, 2 } }), Is.EqualTo("A lean-to was finished by Asha, Mira"));
            Assert.That(Tell(new StructureRuinedEvent { Structure = "brick_hut" }), Is.EqualTo("A brick hut nobody kept up fell to ruin"));
            Assert.That(Tell(new ExchangedEvent { A = 0, B = 1, Gave = ResourceKind.StoneTool, GaveN = 1, Got = ResourceKind.Berries, GotN = 4 }), Is.EqualTo("Asha swapped a stone tool with Devan for 4 berries"));
            Assert.That(Tell(new MoneyEmergedEvent { Good = ResourceKind.Pot }), Is.EqualTo("People now take pots mostly to pass on: it has become money"));
            Assert.That(Tell(new InsightEvent { Name = "Asha", Recipe = "copper", Tried = { ResourceKind.Wood, ResourceKind.Ore } }), Is.EqualTo("Asha tried wood with ore and thought of making copper from ore"));
        }

        [Test]
        public void Places_and_conflicts_are_told()
        {
            Assert.That(Tell(new LeaderElectedEvent { Name = "Sarghar", Leader = 1, Voters = 9, Tally = { new Tally { Candidate = 0, Votes = 3 }, new Tally { Candidate = 1, Votes = 4 } } }),
                Is.EqualTo("Sarghar chose Devan to lead (Devan 4, Asha 3 of 9 votes)"));
            Assert.That(Tell(new LeadershipEndedEvent { Name = "Sarghar", Leader = 1, Reason = "lost support" }), Is.EqualTo("Devan, leader of Sarghar, lost the trust of the people"));
            Assert.That(Tell(new StoleEvent { Thief = 1, Amount = 4, NoticedBy = { 2 } }), Is.EqualTo("Devan took 4 food from another household's home, and Mira saw it"));
            var killed = new FoughtEvent { A = 0, B = 1, Cause = FightCause.Grudge, Killed = 1 };
            Assert.That(Tell(killed), Is.EqualTo("Asha and Devan came to blows (bad blood between them), and Devan died of it"));
            Assert.That(Narrator.IsNotable(killed), Is.True);
            Assert.That(Narrator.IsNotable(new FoughtEvent { Hurt = { 1 } }), Is.False);
            Assert.That(Tell(new AnimalsArrivedEvent { Species = Species.Wolf, Count = 2 }), Is.EqualTo("2 wolves wandered into the valley"));
            Assert.That(Tell(new RitualHeldEvent { Host = 1, Ritual = RitualKind.Mourning, ForWhom = 2 }), Is.EqualTo("Devan gathered people to mourn Mira; nobody came"));
        }

        [Test]
        public void Minds_and_the_observer_are_told()
        {
            var choice = new DeliberatedEvent { Entity = 0, Trigger = Trigger.Bereaved, Goal = GoalKind.BeWithPeople, Target = 1, Accepted = true, Text = "I want Devan near." };
            Assert.That(Tell(choice), Is.EqualTo("Asha resolved to be among people (Devan): “I want Devan near.”"));
            Assert.That(Narrator.IsNotable(choice), Is.True);
            choice.Trigger = Trigger.Reconsider;
            Assert.That(Narrator.IsNotable(choice), Is.False);
            Assert.That(Tell(new PopulationLimitChangedEvent { Humans = new[] { 200, 500 }, Animals = new[] { 80, 80 } }), Is.EqualTo("Population limit changed: people from 200 to 500"));
        }

        [Test]
        public void Every_kind_of_event_has_words_even_with_nothing_in_it()
        {
            foreach (var (kind, make) in HistoryEventConverter.Kinds)
            {
                var e = make();
                e.Kind = kind;
                Assert.That(Tell(e), Is.Not.Empty, kind);
                // Only what has no words of its own falls back to the bare wire name.
                Assert.That(Tell(e), Is.Not.EqualTo(HudText.Capital(HudText.Words(kind))), kind);
            }
            Assert.That(Tell(new UnknownEvent { Kind = "comet_seen" }), Is.EqualTo("Comet seen"));
        }

        [Test]
        public void Numbers_and_money_read_as_in_the_web_observer()
        {
            Assert.That(Wording.Count(1234567), Is.EqualTo("12,34,567"));
            Assert.That(Wording.Rupees(0), Is.EqualTo("₹0"));
            Assert.That(Wording.Rupees(0.00001), Is.EqualTo("<₹0.0001"));
            Assert.That(Wording.Rupees(0.01234), Is.EqualTo("₹0.012"));
            Assert.That(Wording.Rupees(123456.789), Is.EqualTo("₹1,23,456.79"));
        }

        static WorldStatus RealStatus() => Fixtures.Messages("replay.json").Select(m => m.Message).OfType<SnapshotMessage>().First().Status;

        [Test]
        public void Panels_fill_from_a_real_world()
        {
            var status = RealStatus();
            foreach (var blocks in new[] { WorldPanels.Overview(status), WorldPanels.People(status), WorldPanels.Settlements(status, Pick.None), WorldPanels.Nature(status), WorldPanels.Minds(status), WorldPanels.Details(status) })
            {
                Assert.That(blocks, Is.Not.Empty);
                foreach (var block in blocks) Assert.That(block.Icon == null || IconPaths.Names.Contains(block.Icon), block.Icon);
            }
            Assert.That(WorldPanels.Overview(status)[0].Text, Is.EqualTo(Wording.Count(status.Humans)));
            for (var panel = PanelId.Overview; panel <= PanelId.Settings; panel++) Assert.That(IconPaths.Names, Does.Contain(WorldPanels.Icon(panel)));
        }

        [Test]
        public void Settlements_lead_to_themselves_and_tell_of_war()
        {
            var status = new WorldStatus { TicksPerDay = 1440 };
            status.Population.Settlements.Add(new SettlementSummary { Id = 4, Name = "Devgaon", Residents = 9, Structures = 1, StoredFood = 12, FoundedTick = 2880, Relations = { new StanceSummary { AtWar = true } } });
            var block = WorldPanels.Settlements(status, Pick.Settlement(4)).Single();
            Assert.That(block.Text, Is.EqualTo("9 living · 1 building · 12 food · since day 3 · at war"));
            Assert.That(block.Link.Pick, Is.EqualTo(Pick.Settlement(4)));
            Assert.That(block.Chosen, Is.True);
        }

        [Test]
        public void Spend_warns_before_and_at_the_cap()
        {
            var c = new CognitionStatus { Enabled = true, SpentMonthInr = 79, MonthlyCapInr = 100 };
            Assert.That(WorldPanels.SpendTone(c), Is.EqualTo(Tone.Plain));
            c.SpentMonthInr = 80;
            Assert.That(WorldPanels.SpendTone(c), Is.EqualTo(Tone.Fair));
            c.SpentMonthInr = 100;
            Assert.That(WorldPanels.SpendTone(c), Is.EqualTo(Tone.Bad));
            Assert.That(WorldPanels.Minds(new WorldStatus { Cognition = c }).Any(b => b.Tone == Tone.Bad), Is.True);
            Assert.That(WorldPanels.Spend(new CognitionStatus { Enabled = true }), Is.Null);
        }

        [Test]
        public void Panels_fade_when_nobody_is_at_them()
        {
            var presence = new Presence();
            Assert.That(presence.Advance(3.9, false, true, true, 4), Is.False);
            Assert.That(presence.Advance(4, false, true, true, 4), Is.True);
            Assert.That(presence.Now, Is.EqualTo(Presence.State.Asleep));
            presence.Advance(5, true, true, true, 4);
            Assert.That(presence.Now, Is.EqualTo(Presence.State.Awake));
            presence.Advance(6, false, false, true, 4);
            Assert.That(presence.Now, Is.EqualTo(Presence.State.Away));
            presence.Advance(60, false, true, true, 4);
            Assert.That(presence.Now, Is.EqualTo(Presence.State.Away), "back in the window, but still");
            presence.Advance(61, false, false, false, 4);
            Assert.That(presence.Now, Is.EqualTo(Presence.State.Awake), "never fades when told not to");
        }

        [Test]
        public void Icons_are_read_and_stay_on_their_grid()
        {
            foreach (var name in IconPaths.Names)
                foreach (var line in IconPaths.Of(name))
                {
                    Assert.That(line.Curves, Is.Not.Empty, name);
                    foreach (var (_, _, end) in line.Curves) Assert.That(end.X >= -0.1f && end.X <= 24.1f && end.Y >= -0.1f && end.Y <= 24.1f, $"{name} {end}");
                }
        }

        [Test]
        public void Arcs_run_along_their_circle()
        {
            // A disc of radius 5 around (12, 12), in two halves.
            var line = IconPaths.Parse("M12 17a5 5 0 1 0 0-10 5 5 0 0 0 0 10Z").Single();
            Assert.That(line.IsClosed, Is.True);
            Assert.That(Vector2.Distance(line.Curves.Last().End, new Vector2(12, 17)), Is.LessThan(1e-3));
            var at = line.Start;
            foreach (var (a, b, end) in line.Curves)
            {
                Assert.That(Vector2.Distance((at + 3 * a + 3 * b + end) / 8, new Vector2(12, 12)), Is.EqualTo(5).Within(0.01));
                at = end;
            }
        }

        [TestCase(false)]
        [TestCase(true)]
        public void TheKeysCardListsEveryKey(bool inPage)
        {
            var rows = KeyHelp.Groups(inPage).SelectMany(g => g.Rows).ToList();
            Assert.That(rows.Select(r => r.Keys), Is.Unique);
            Assert.That(rows.Select(r => r.Keys), Does.Contain("?").And.Contain("Space").And.Contain("F1"));
            Assert.That(rows.Any(r => r.Keys == "Ctrl+Q"), Is.EqualTo(!inPage));
            Assert.That(IconPaths.Names, Does.Contain("help"));
        }

        [Test]
        public void WhoOnlyWatchesIsNotToldOfThePlayKey()
        {
            var rows = KeyHelp.Groups(false, canRun: false).SelectMany(g => g.Rows).Select(r => r.Keys).ToList();
            Assert.That(rows, Does.Not.Contain("Space").And.Contain("1 to 7"));
            Assert.That(WorldPanels.Keys(canExit: true, canRun: false).Count, Is.EqualTo(WorldPanels.Keys(canExit: true, canRun: true).Count - 1));
        }

        [Test]
        public void ATouchScreenGetsTheFingerMovesInsteadOfTheKeys()
        {
            var rows = KeyHelp.Groups(true, byTouch: true).SelectMany(g => g.Rows).ToList();
            Assert.That(rows.Select(r => r.Keys), Is.Unique);
            Assert.That(rows.Select(r => r.Keys), Does.Contain("Tap").And.Contain("Pinch").And.Not.Contain("Space"));
        }

        [Test]
        public void EveryPartOfTheInterfaceHasItsOwnName()
        {
            // The interface finds its parts by name and takes the first; a second "keys" broke the web client.
            var uxml = System.IO.Path.Combine(TestContext.CurrentContext.TestDirectory, "../../../../Assets/Srishti/Art/Hud/Hud.uxml");
            var names = System.Text.RegularExpressions.Regex.Matches(System.IO.File.ReadAllText(uxml), " name=\"([^\"]+)\"")
                .Cast<System.Text.RegularExpressions.Match>().Select(m => m.Groups[1].Value).ToList();
            Assert.That(names, Is.Not.Empty);
            Assert.That(names, Is.Unique);
        }
    }
}
