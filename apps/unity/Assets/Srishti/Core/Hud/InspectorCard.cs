using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using Srishti.Core.Props;
using Srishti.Core.Protocol;
using Srishti.Core.View;

namespace Srishti.Core.Hud
{
    public enum InspectorTab { Overview, Mind, Life, Skills, People, Buildings, Stock }

    /// <summary>What an inspector needs to know of the world around the selection.</summary>
    public sealed class InspectorContext
    {
        public WorldStatus Status;
        /// <summary>Gives the name of an entity, also of one that is gone.</summary>
        public Func<long, string> Who;
        /// <summary>Whether an entity is in the world now, so that a name can lead to it.</summary>
        public Func<long, bool> IsHere = _ => false;
        /// <summary>All buildings this client knows.</summary>
        public Func<IEnumerable<EntityRecord>> Buildings = Enumerable.Empty<EntityRecord>;
        /// <summary>Who lies asleep in a shelter.</summary>
        public Func<long, IReadOnlyCollection<long>> SleepersIn = _ => Array.Empty<long>();
        /// <summary>The card has a way to change the model, so the Mind tab need not name it.</summary>
        public bool CanChooseModel;
    }

    /// <summary>What the inspector says about the selection, as in the web observer (apps/web/src/ui/Inspector.tsx and shell/Settlement.tsx).</summary>
    public sealed class InspectorCard
    {
        const double DaysPerYear = 365;
        const int MostNames = 6, MostMemories = 5, MostFriends = 3, MostInLedger = 3;

        static readonly InspectorTab[] NoTabs = Array.Empty<InspectorTab>();

        public string Title = "", Subtitle = "", Icon = "target";
        /// <summary>Empty when everything fits on one page.</summary>
        public IReadOnlyList<InspectorTab> Tabs { get; private set; } = NoTabs;
        /// <summary>The tab <see cref="Blocks"/> belongs to.</summary>
        public InspectorTab Tab { get; private set; }
        public readonly List<Block> Blocks = new();

        InspectorContext _around;

        WorldStatus Status => _around.Status;
        long TicksPerDay => Math.Max(1, Status.TicksPerDay);
        Population Population => Status.Population;

        InspectorCard() { }

        /// <param name="record">As the host last told, at best fetched just now.</param>
        /// <param name="tab">Where the viewer was; the overview is shown when this card has no such tab.</param>
        public static InspectorCard Of(EntityRecord record, InspectorContext around, InspectorTab tab = InspectorTab.Overview)
        {
            var card = new InspectorCard { _around = around };
            switch (record.Body)
            {
                case HumanBody b: card.Person(record, b, tab); break;
                case AnimalBody b: card.Animal(b, record.Animal); break;
                case StructureBody b: card.Building(record.Id, record.Position, b); break;
                case ResourceBody b: card.Resource(b); break;
                default: card.Title = $"#{record.Id}"; break;
            }
            return card;
        }

        /// <param name="settlement">Null when it is no longer there.</param>
        public static InspectorCard Of(SettlementSummary settlement, InspectorContext around, InspectorTab tab = InspectorTab.Overview)
        {
            var card = new InspectorCard { _around = around, Icon = "settlement" };
            if (settlement != null) card.Settlement(settlement, tab);
            else
            {
                (card.Title, card.Subtitle) = ("Settlement", "No longer standing");
                card.Say("This place has been abandoned or has merged with another. The Chronicle tells more.");
            }
            return card;
        }

        void ChooseTab(InspectorTab wanted, params InspectorTab[] tabs) => (Tabs, Tab) = (tabs, tabs.Contains(wanted) ? wanted : InspectorTab.Overview);

        void Person(EntityRecord record, HumanBody body, InspectorTab tab)
        {
            var (state, age) = (record.Human, Years(body.BirthTick));
            Title = body.Name ?? "Person";
            Icon = "people";
            Subtitle = (body.Sex switch { Sex.Female => "Woman", Sex.Male => "Man", _ => "Person" }) + " · " + LifeStage(age);
            if (state?.Social?.Roles is { Count: > 0 } roles) Subtitle += " · " + string.Join(", ", roles.Select(Wording.Role));
            ChooseTab(tab, InspectorTab.Overview, InspectorTab.Mind, InspectorTab.Life, InspectorTab.Skills);
            if (state == null)
            {
                Fact("Age", $"{age} years");
                Say("Loading…");
                return;
            }
            switch (Tab)
            {
                case InspectorTab.Mind: Mind(state); break;
                case InspectorTab.Life: Life(record.Id, state); break;
                case InspectorTab.Skills: Crafts(state); break;
                default:
                    Numbers(("Age", $"{age}"), ("Health", HudText.Percent(state.Vitals?.Health ?? 0)), ("Generation", $"{state.Life?.Generation ?? 0}"));
                    Doing(state.Activity);
                    Fact("Wants to", state.Social?.Goal is { } goal ? Wording.Goal(goal.Kind) + (string.IsNullOrEmpty(goal.Why) ? "" : $" ({goal.Why})") : "no settled aim");
                    Place(record.Position);
                    Condition(state.Vitals, state.Needs);
                    break;
            }
        }

        void Mind(HumanState state)
        {
            if (state.Social?.Thought is { } t)
            {
                var start = $"Day {Wording.Day(t.Tick, Status)}, {Wording.Trigger(t.Trigger)}: ";
                Say(start + (t.Accepted
                    ? $"chose to {Wording.Goal(t.Goal ?? GoalKind.BeWithPeople)}{(t.Target is long target ? $" ({_around.Who(target)})" : "")}. “{t.Text}”"
                    : $"thought it over, but {t.Text}") + $" ({t.Model})");
            }
            else Say("Has not stopped to think yet; lives by habit.");
            if (!_around.CanChooseModel) Fact("Thinks with", state.Social?.Model ?? (Status.Cognition is { Enabled: true } c ? $"world default ({c.DefaultModel})" : "built-in rules"));
            if (state.Emotions is { } e)
            {
                Heading("Feelings");
                Meters(("Joy", e.Joy), ("Sadness", e.Sadness), ("Fear", e.Fear), ("Anger", e.Anger), ("Affection", e.Affection));
            }
            if (state.Personality is not { } p) return;
            Heading("Personality");
            Meters(("Curiosity", p.Curiosity), ("Courage", p.Courage), ("Empathy", p.Empathy), ("Aggression", p.Aggression), ("Patience", p.Patience), ("Sociability", p.Sociability));
        }

        void Life(long id, HumanState state)
        {
            var (social, who) = (state.Social, _around.Who);
            Heading("Family and home");
            if (state.Relations is { } kin)
            {
                Leads("Mother", kin.Mother);
                Leads("Father", kin.Father);
                Leads("Partner", kin.Partner);
                if (kin.Children.Count == 1) Leads("Child", kin.Children[0]);
                else Fact("Children", Names(kin.Children));
            }
            if (state.Life?.Pregnancy is { } expecting)
                Fact("Expecting", $"in about {Wording.Count((long)Math.Max(0, Math.Ceiling((expecting.DueTick - Status.Tick) / (double)TicksPerDay)), "day")}");
            if (state.Relations?.Ties is { Count: > 0 } ties)
                Fact("Closest", string.Join(", ", ties.OrderByDescending(t => t.Value.Affinity).Take(MostFriends)
                    .Select(t => $"{who(t.Key)} ({t.Value.Affinity.ToString("+0.00;-0.00;0.00", CultureInfo.InvariantCulture)})")));
            if (social?.Home is long home) Leads("Home", home);
            else Fact("Home", "sleeps wherever night falls");
            if (Population.Settlements.Find(s => s.Leader == id) is { } led)
                Fact("Leads", $"{led.Name}, trusted {HudText.Percent(led.Acceptance ?? 0)}{(led.Priority is { } focus ? $"; asked for {Wording.Priority(focus)}" : "")}", new Link(Pick.Settlement(led.Id)));

            Heading("Life");
            Fact("Carrying", Amounts(state.Inventory?.Items) ?? "nothing");
            if (state.Life?.Stats is { } stats) Fact("So far", LifeText.SoFar(stats));
            if (social != null) Society(social);

            Heading("Standing and memories");
            if (social != null)
            {
                Meters(("Reputation", social.Reputation));
                Fact("Seen as", social.Roles.Count > 0 ? string.Join(", ", social.Roles.Select(Wording.Role)) : "no particular role yet");
            }
            foreach (var memory in state.Memory.OrderByDescending(m => m.Salience).Take(MostMemories))
                Blocks.Add(Block.Item($"Remembers {LifeText.Recall(memory, who)}", $"Day {Wording.Day(memory.Tick, Status)}"));
        }

        void Society(SocialState social)
        {
            var who = _around.Who;
            Fact("Knows of", LifeText.KnowsOf(social.Lore, who));
            Fact("Says", LifeText.Words(social.Lexicon));
            Fact("Alert", LifeText.WarnedBy(social.Lore, Status.Tick, TicksPerDay / 24, who));
            Fact("Believes in", LifeText.Believes(social.Beliefs));
            Fact("Holds that", LifeText.HoldsTo(social.Norms));
            if (social.BoundFor != null) Fact("Heading to", "a new place with their faction");
            if (social.Raid != null) Fact("Raiding", "another place's store");
            if (social.Hosting is not { } g || Status.Tick >= g.UntilTick) return;
            var what = g.Kind == RitualKind.Mourning ? "a mourning" + (g.ForWhom is long dead ? $" for {who(dead)}" : "") : $"a rite for {(string.IsNullOrEmpty(g.Belief) ? "the unseen" : g.Belief)}";
            Fact("Gathering", $"has called {what}; {g.Attendees.Count} came so far");
        }

        void Crafts(HumanState state)
        {
            if (state.Skills is { } s)
            {
                Heading("Skills");
                Meters(("Toolmaking", s.Toolmaking), ("Brickmaking", s.Brickmaking), ("Farming", s.Farming), ("Building", s.Building), ("Metalwork", s.Metalwork));
            }
            Heading("Knows how to make");
            if (state.Knowledge.Count == 0) Say("Knows no crafts yet.");
            foreach (var (recipe, known) in state.Knowledge.OrderBy(k => k.Key, StringComparer.Ordinal))
                Blocks.Add(Block.Item(HudText.Capital(Wording.Thing(recipe)), HudText.Words(known.State) + (known.Attempts == 0 ? " · not tried yet" : $" · {known.Successes} of {Wording.Count(known.Attempts, "try", "tries")} worked")
                    + (known.Conditions.Count > 0 ? $" · believes it needs {string.Join(" and ", known.Conditions.Select(Need))}" : "")));
        }

        static string Need(Protocol.Condition condition) => condition switch
        {
            Protocol.Condition.NearWater => "water near by",
            Protocol.Condition.Tool => "a tool",
            Protocol.Condition.AtKiln => "a kiln",
            _ => HudText.Words(condition),
        };

        void Animal(AnimalBody body, AnimalState state)
        {
            Title = HudText.Capital(HudText.Words(body.Species));
            Icon = "paw";
            Subtitle = "Animal" + (body.Sex == Sex.Unknown ? "" : $" · {HudText.Words(body.Sex)}") + (state?.Tame != null ? " · tamed" : "");
            var age = $"{Years(body.BirthTick)}";
            if (state == null)
            {
                Fact("Age", $"{age} years");
                return;
            }
            Numbers(("Age", age), ("Health", HudText.Percent(state.Vitals?.Health ?? 0)));
            Doing(state.Activity);
            if (state.Tame is { } tame)
            {
                Fact("Tameness", HudText.Percent(tame.Level));
                if (tame.Pen is long pen) Leads("Kept in", pen);
                else Leads("Fed by", tame.Keeper);
            }
            Condition(state.Vitals, state.Needs);
        }

        void Building(long id, Position at, StructureBody body)
        {
            var isRuin = StructureLayout.IsRuin(body);
            Title = HudText.Capital(Wording.Thing(body.Kind));
            Icon = "home";
            Subtitle = isRuin ? "Ruin" : body.Complete ? "Building" : "Under construction";
            if (!body.Complete)
            {
                Blocks.Add(Block.Meter("Built", body.Progress));
                Fact("Materials", string.Join(", ", body.Needed.Select(n => $"{(body.Delivered.TryGetValue(n.Key, out var got) ? got : 0)} of {n.Value} {HudText.Words(n.Key)}")));
            }
            else if (isRuin) Fact("Left to salvage", Amounts(body.Delivered) ?? "nothing");
            else if (body.Crop is { } crop)
            {
                Fact("Crop", crop.Ripe > 0 ? $"ripe, {crop.Ripe} berries to pick" : $"growing, {HudText.Percent(crop.Growth)} grown");
                var days = Math.Max(0, (Status.Tick - crop.TendedTick) / TicksPerDay);
                Fact("Last tended", days == 0 ? "today" : $"{Wording.Count(days, "day")} ago");
            }
            else
            {
                if (body.Capacity > 0) Fact("Shelters", Wording.Count(body.Capacity, "person", "people"));
                if (body.PenCapacity > 0) Fact("Room for", Wording.Count(body.PenCapacity, "animal"));
                if (body.StoreCapacity > 0) Fact("Holds", $"{body.Stock.GetValueOrDefault("berries") + body.Stock.GetValueOrDefault("meat")} of {body.StoreCapacity} food");
                if (body.Kind is "workshop" or "kiln") Fact("Use", "crafts here go faster and are watched by others");
            }
            if (!isRuin) Fact("In store", Amounts(body.Stock));
            Fact("Records", string.Join(", ", body.Records.Select(Wording.Thing)));
            if (Population.Settlements.Find(s => IsIn(s, at)) is { } place) Fact("Settlement", place.Name, new Link(Pick.Settlement(place.Id)));
            var sleepers = _around.SleepersIn(id);
            Leads("Started by", body.Founder);
            Fact("Builders", Names(body.Builders));
            Fact("Put in most", Ledger(body.Given));
            Fact("Took out most", Ledger(body.Taken));
            if (sleepers.Count == 0) return;
            Heading("Asleep here");
            foreach (var person in sleepers) Item(_around.Who(person), "asleep", person);
        }

        void Resource(ResourceBody body)
        {
            Title = HudText.Capital(HudText.Words(body.Kind));
            Icon = "leaf";
            Subtitle = "Resource · " + (body.Depleted ? "exhausted" : "available");
            Numbers(("Left", body.Quantity.ToString("0.#", CultureInfo.InvariantCulture)), ("At most", body.Capacity.ToString("0.#", CultureInfo.InvariantCulture)));
            Fact("Regrowth", body.RegenPerDay > 0 ? body.RegenPerDay.ToString("0.##", CultureInfo.InvariantCulture) + " a day" : "none");
        }

        void Settlement(SettlementSummary s, InspectorTab tab)
        {
            Title = s.Name ?? "Settlement";
            Subtitle = $"Settlement · since day {Wording.Day(s.FoundedTick, Status)}";
            ChooseTab(tab, InspectorTab.Overview, InspectorTab.People, InspectorTab.Buildings, InspectorTab.Stock);
            switch (Tab)
            {
                case InspectorTab.People: Offices(s); break;
                case InspectorTab.Buildings: Built(s); break;
                case InspectorTab.Stock: Stock(s); break;
                default: Society(s); break;
            }
        }

        void Society(SettlementSummary s)
        {
            Numbers(("People", Wording.Count(s.Residents)), ("Buildings", Wording.Count(s.Structures)), ("Food", Wording.Count(s.StoredFood)));
            Fact("Led by", Leader(s), s.Leader is long leader && _around.IsHere(leader) ? new Link(Pick.Entity(leader)) : default);
            if (s.Priority is { } focus) Fact("Focus", Wording.Priority(focus));
            Fact("Rules", string.Join("; ", s.Rules.Select(Wording.Norm)));
            if (s.Factions.Count > 1) Fact("Factions", $"{s.Factions.Count} ({string.Join(", ", s.Factions)} people)");
            Blocks.Add(Block.Need("Pressure", s.Pressure));
            if (s.Exiled > 0) Fact("Sent away", Wording.Count(s.Exiled, "person", "people"));
            if (s.Federation != null)
            {
                var allies = Population.Settlements.Where(o => o.Id != s.Id && o.Federation == s.Federation).Select(o => o.Name).ToList();
                Fact("Federation", allies.Count > 0 ? "with " + string.Join(", ", allies) : "yes");
            }
            var relations = s.Relations.Where(r => r.AtWar || r.Stance != Stance.Neutral && r.Stance != Stance.Unknown).ToList();
            if (relations.Count > 0) Heading("Neighbours");
            foreach (var r in relations)
            {
                var other = Population.Settlements.Find(o => o.Id == r.Other);
                Fact(other?.Name ?? "Another place", (r.AtWar ? "at war" : HudText.Words(r.Stance)) + (r.Raids > 0 ? $", {Wording.Count(r.Raids, "raid")} sent" : ""),
                    other == null ? default : new Link(Pick.Settlement(other.Id)));
            }
        }

        string Leader(SettlementSummary s)
        {
            if (s.Leader is not long leader) return "nobody yet" + (s.ElectionTick is long at ? $"; choosing on day {Wording.Day(at, Status)}" : "");
            var rule = s.Form == GovernanceForm.Hereditary ? ", for life" : s.Council.Count > 0 ? $" and a council of {s.Council.Count}" : "";
            return $"{_around.Who(leader)}{rule} (trusted {HudText.Percent(s.Acceptance ?? 0)})";
        }

        void Offices(SettlementSummary s)
        {
            Say($"{Wording.Count(s.Residents, "person lives", "people live")} here.");
            var offices = new List<(long Who, string Role)>();
            if (s.Leader is long leader) offices.Add((leader, s.Form == GovernanceForm.Hereditary ? "Ruler" : "Leader"));
            offices.AddRange(s.Council.Select(c => (c, "Council")));
            if (s.Heir is long heir) offices.Add((heir, "Heir"));
            offices.AddRange(s.Schools.Select(t => (t, "Teacher")));
            if (offices.Count == 0) Say("Nobody holds an office yet. Pick a resident from People in the left rail.");
            // One line for someone with several offices.
            foreach (var person in offices.GroupBy(o => o.Who)) Item(_around.Who(person.Key), HudText.Capital(string.Join(", ", person.Select(p => p.Role)).ToLowerInvariant()), person.Key);
        }

        void Built(SettlementSummary s)
        {
            var buildings = BuildingsOf(s);
            if (buildings.Count == 0)
            {
                Say("No buildings known here yet.");
                return;
            }
            Say(string.Join(", ", buildings.GroupBy(b => b.Body.Kind).OrderByDescending(g => g.Count()).Select(g => $"{g.Count()} × {Wording.Thing(g.Key)}")));
            foreach (var (id, body) in buildings)
                Item(HudText.Capital(Wording.Thing(body.Kind)), StructureLayout.IsRuin(body) ? $"#{id} · ruin" : body.Complete ? $"#{id}" : $"#{id} · under construction", id);
        }

        void Stock(SettlementSummary s)
        {
            var stores = BuildingsOf(s).Where(b => b.Body.Kind == "store_pit" && b.Body.Complete && !StructureLayout.IsRuin(b.Body)).ToList();
            Numbers(("Food stored", Wording.Count(s.StoredFood)), ("Stores", Wording.Count(stores.Count)));
            if (Population.Trade is { Exchanges: > 0 } trade)
                Say($"Across the world: {WorldPanels.Trade(trade)}.");
            foreach (var (id, _) in stores) Item("Storage pit", $"#{id} · open it to see what it holds", id);
        }

        /// <summary>Nearest to the middle first.</summary>
        List<(long Id, StructureBody Body)> BuildingsOf(SettlementSummary s) =>
            _around.Buildings().Where(b => IsIn(s, b.Position)).OrderBy(b => Away(s, b.Position)).ThenBy(b => b.Id).Select(b => (b.Id, (StructureBody)b.Body)).ToList();

        static bool IsIn(SettlementSummary s, Position at) => Away(s, at) <= s.Radius + 1;
        static double Away(SettlementSummary s, Position at) => Math.Sqrt((s.X - at.X) * (s.X - at.X) + (s.Y - at.Y) * (s.Y - at.Y));

        static string LifeStage(int years) => years < 3 ? "infant" : years < 12 ? "child" : years < 16 ? "adolescent" : years < 55 ? "adult" : "elder";

        int Years(long birth) => (int)Math.Max(0, Math.Floor((Status.Tick - birth) / (TicksPerDay * DaysPerYear)));

        void Heading(string text) => Blocks.Add(Block.Heading(text));
        void Say(string text) => Blocks.Add(Block.Note(text));
        void Numbers(params (string, string)[] stats) => Blocks.Add(Block.Numbers(stats));
        void Item(string title, string text, long id) => Blocks.Add(Block.Item(title, text, _around.IsHere(id) ? new Link(Pick.Entity(id)) : default));

        void Meters(params (string Name, float Share)[] meters)
        {
            foreach (var (name, share) in meters) Blocks.Add(Block.Meter(name, share));
        }

        /// <summary>Leaves out what there is nothing to say about.</summary>
        void Fact(string name, string text, Link link = default)
        {
            if (!string.IsNullOrEmpty(text)) Blocks.Add(Block.Fact(name, text, link));
        }

        /// <summary>Names an entity; a way to it when it is still in the world.</summary>
        void Leads(string name, long? id)
        {
            if (id is long there) Fact(name, _around.Who(there), _around.IsHere(there) ? new Link(Pick.Entity(there)) : default);
        }

        void Place(Position at) => Fact("Position", string.Format(CultureInfo.InvariantCulture, "{0:0.0}, {1:0.0}", at.X, at.Y));

        void Doing(Activity activity)
        {
            if (activity == null) return;
            var isIdle = activity.Kind == ActivityKind.Idle && activity.Timer == 0;
            Fact("Doing", isIdle ? "deciding what to do" : HudText.Words(activity.Kind) + (string.IsNullOrEmpty(activity.Reason) || activity.Reason == HudText.Words(activity.Kind) ? "" : $": {activity.Reason}"));
        }

        void Condition(Vitals vitals, Needs needs)
        {
            if (vitals == null && needs == null) return;
            Heading("Condition");
            if (vitals != null)
            {
                Blocks.Add(Block.Vital("Health", vitals.Health));
                if (vitals.Illness > 0) Blocks.Add(Block.Need("Illness", vitals.Illness));
            }
            if (needs == null) return;
            Blocks.Add(Block.Need("Hunger", needs.Hunger));
            Blocks.Add(Block.Need("Thirst", needs.Thirst));
            Blocks.Add(Block.Need("Fatigue", needs.Fatigue));
            Blocks.Add(Block.Need("Loneliness", needs.Social));
            Blocks.Add(Block.Need("Danger", needs.Safety));
        }

        string Names(List<long> ids) =>
            string.Join(", ", ids.Take(MostNames).Select(_around.Who)) + (ids.Count > MostNames ? $" and {ids.Count - MostNames} more" : "");

        /// <summary>Who moved most food, from pairs of person and amount.</summary>
        string Ledger(List<long[]> pairs) =>
            string.Join(", ", pairs.Where(p => p.Length == 2).OrderByDescending(p => p[1]).Take(MostInLedger).Select(p => $"{_around.Who(p[0])} {Wording.Count(p[1])}"));

        /// <summary>Null when there is nothing.</summary>
        static string Amounts(Dictionary<string, int> items)
        {
            var text = items == null ? "" : string.Join(", ", items.Where(i => i.Value > 0).Select(i => Enum.TryParse<ResourceKind>(i.Key.Replace("_", ""), true, out var kind) ? Wording.Goods(kind, i.Value) : $"{i.Value} {HudText.Words(i.Key)}"));
            return text.Length > 0 ? text : null;
        }
    }
}
