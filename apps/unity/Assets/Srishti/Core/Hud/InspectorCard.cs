using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using Srishti.Core.Props;
using Srishti.Core.Protocol;

namespace Srishti.Core.Hud
{
    /// <summary>What the inspector says about the selection; a shorter form of the web observer's Inspector.tsx.</summary>
    public sealed class InspectorCard
    {
        const double DaysPerYear = 365;
        const int MostNames = 6;

        public readonly struct Row
        {
            public readonly string Name, Text;
            public Row(string name, string text) => (Name, Text) = (name, text);
        }

        /// <summary>A share from 0 to 1.</summary>
        public readonly struct Meter
        {
            public readonly string Name;
            public readonly float Value;
            /// <summary>High is bad, as for hunger.</summary>
            public readonly bool IsNeed;
            public Meter(string name, float value, bool isNeed = true) => (Name, Value, IsNeed) = (name, value, isNeed);
        }

        public string Title = "", Subtitle = "";
        public readonly List<Row> Rows = new();
        public readonly List<Meter> Meters = new();

        /// <param name="record">As the host last told, at best fetched just now.</param>
        /// <param name="describe">Gives the name of an entity.</param>
        public static InspectorCard Of(EntityRecord record, WorldStatus status, Func<long, string> describe)
        {
            var card = new InspectorCard();
            switch (record.Body)
            {
                case HumanBody b: card.Person(b, record.Human, status, describe); break;
                case AnimalBody b: card.Animal(b, record.Animal, status, describe); break;
                case StructureBody b: card.Building(record.Position, b, status, describe); break;
                case ResourceBody b: card.Resource(b); break;
                default: card.Title = $"#{record.Id}"; break;
            }
            return card;
        }

        public static InspectorCard Of(SettlementSummary s, WorldStatus status, Func<long, string> describe)
        {
            var card = new InspectorCard { Title = s.Name ?? "Settlement", Subtitle = "Settlement" };
            card.Add("Residents", $"{s.Residents}");
            card.Add("Buildings", $"{s.Structures}");
            card.Add("Stored food", $"{s.StoredFood}");
            card.Add("Founded", $"day {s.FoundedTick / Math.Max(1, status.TicksPerDay) + 1}");
            card.Add("Leader", s.Leader is long leader ? describe(leader) : "none");
            return card;
        }

        static string LifeStage(int years) => years < 3 ? "infant" : years < 12 ? "child" : years < 16 ? "adolescent" : years < 55 ? "adult" : "elder";

        static int Years(long birth, WorldStatus status) => (int)Math.Max(0, Math.Floor((status.Tick - birth) / (Math.Max(1, status.TicksPerDay) * DaysPerYear)));

        void Add(string name, string text)
        {
            if (!string.IsNullOrEmpty(text)) Rows.Add(new Row(name, text));
        }

        void Person(HumanBody body, HumanState state, WorldStatus status, Func<long, string> describe)
        {
            var age = Years(body.BirthTick, status);
            Title = body.Name ?? "Person";
            Subtitle = (body.Sex switch { Sex.Female => "Woman", Sex.Male => "Man", _ => "Person" }) + " · " + LifeStage(age);
            Add("Age", $"{age} years");
            if (state == null) return;
            if (state.Social?.Roles is { Count: > 0 } roles) Add("Known as", string.Join(", ", roles.Select(r => HudText.Words(r))));
            Doing(state.Activity);
            if (state.Social?.Goal is { } goal) Add("Goal", HudText.Words(goal.Kind));
            if (state.Social?.Home is long home) Add("Home", describe(home));
            if (state.Relations is { } kin)
            {
                if (kin.Partner is long partner) Add("Partner", describe(partner));
                if (kin.Children is { Count: > 0 } children) Add("Children", Names(children, describe));
            }
            Add("Carries", Amounts(state.Inventory?.Items));
            Condition(state.Vitals, state.Needs);
        }

        void Animal(AnimalBody body, AnimalState state, WorldStatus status, Func<long, string> describe)
        {
            Title = HudText.Capital(HudText.Words(body.Species));
            Subtitle = "Animal" + (body.Sex == Sex.Unknown ? "" : $" · {HudText.Words(body.Sex)}") + (state?.Tame != null ? " · tamed" : "");
            Add("Age", $"{Years(body.BirthTick, status)} years");
            if (state == null) return;
            Doing(state.Activity);
            if (state.Tame is { } tame)
                Add("Tameness", HudText.Percent(tame.Level) + (tame.Pen is long pen ? $", kept in {describe(pen)}" : tame.Keeper is long keeper ? $", fed by {describe(keeper)}" : ""));
            Condition(state.Vitals, state.Needs);
        }

        void Building(Position at, StructureBody body, WorldStatus status, Func<long, string> describe)
        {
            var isRuin = StructureLayout.IsRuin(body);
            Title = HudText.Capital(HudText.Words(body.Kind));
            var place = status.Population?.Settlements?.Find(s => Math.Sqrt((s.X - at.X) * (s.X - at.X) + (s.Y - at.Y) * (s.Y - at.Y)) <= s.Radius + 1)?.Name;
            Subtitle = (isRuin ? "Ruin" : body.Complete ? "Building" : "Under construction") + (place != null ? $" · {place}" : "");
            if (!body.Complete)
            {
                Add("Built", HudText.Percent(body.Progress));
                Add("Materials", string.Join(", ", body.Needed.Select(n => $"{(body.Delivered.TryGetValue(n.Key, out var got) ? got : 0)} of {n.Value} {HudText.Words(n.Key)}")));
            }
            else if (isRuin) Add("Left to salvage", Amounts(body.Delivered) ?? "nothing");
            else if (body.Crop is { } crop) Add("Crop", crop.Ripe > 0 ? $"ripe, {crop.Ripe} berries to pick" : $"growing, {HudText.Percent(crop.Growth)} grown");
            else
            {
                if (body.Capacity > 0) Add("Shelters", $"{body.Capacity}");
                if (body.PenCapacity > 0) Add("Room for", $"{body.PenCapacity} animals");
                if (body.StoreCapacity > 0) Add("Holds", $"up to {body.StoreCapacity} food");
            }
            if (!isRuin) Add("In store", Amounts(body.Stock));
            Add("Started by", describe(body.Founder));
            Add("Builders", Names(body.Builders, describe));
        }

        void Resource(ResourceBody body)
        {
            Title = HudText.Capital(HudText.Words(body.Kind));
            Subtitle = "Resource · " + (body.Depleted ? "exhausted" : "available");
            Add("Left", string.Format(CultureInfo.InvariantCulture, "{0:0.#} of {1:0.#}", body.Quantity, body.Capacity));
            Add("Regrowth", body.RegenPerDay > 0 ? body.RegenPerDay.ToString("0.##", CultureInfo.InvariantCulture) + " a day" : "none");
        }

        void Doing(Activity activity)
        {
            if (activity == null) return;
            var isIdle = activity.Kind == ActivityKind.Idle && activity.Timer == 0;
            Add("Doing", isIdle ? "deciding what to do" : HudText.Words(activity.Kind) + (string.IsNullOrEmpty(activity.Reason) ? "" : $": {activity.Reason}"));
        }

        void Condition(Vitals vitals, Needs needs)
        {
            if (vitals != null)
            {
                Meters.Add(new Meter("Health", vitals.Health, false));
                if (vitals.Illness > 0) Meters.Add(new Meter("Illness", vitals.Illness));
            }
            if (needs == null) return;
            Meters.Add(new Meter("Hunger", needs.Hunger));
            Meters.Add(new Meter("Thirst", needs.Thirst));
            Meters.Add(new Meter("Fatigue", needs.Fatigue));
            Meters.Add(new Meter("Loneliness", needs.Social));
            Meters.Add(new Meter("Danger", needs.Safety));
        }

        static string Names(List<long> ids, Func<long, string> describe) =>
            string.Join(", ", ids.Take(MostNames).Select(describe)) + (ids.Count > MostNames ? $" and {ids.Count - MostNames} more" : "");

        /// <summary>Null when there is nothing.</summary>
        static string Amounts(Dictionary<string, int> items)
        {
            var text = items == null ? "" : string.Join(", ", items.Where(i => i.Value > 0).Select(i => $"{i.Value} {HudText.Words(i.Key)}"));
            return text.Length > 0 ? text : null;
        }
    }
}
