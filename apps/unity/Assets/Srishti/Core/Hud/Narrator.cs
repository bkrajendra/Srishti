using System;
using System.Collections.Generic;
using System.Linq;
using Srishti.Core.Protocol;

namespace Srishti.Core.Hud
{
    /// <summary>Tells history in plain words, line for line as the web observer does (apps/web/src/ui/narrate.ts).</summary>
    public static class Narrator
    {
        /// <param name="who">Names an entity.</param>
        public static string Tell(HistoryEvent happened, Func<long, string> who)
        {
            string All(IEnumerable<long> ids, string between = " and ") => string.Join(between, ids.Select(who));
            switch (happened)
            {
                case WorldCreatedEvent e: return $"World created (seed {e.Seed}) with {e.Humans} humans and {e.Animals} animals";
                case ResourceDepletedEvent e: return $"{who(e.Entity)} was exhausted";
                case ResourceReplenishedEvent e: return $"{who(e.Entity)} grew back";
                case BornEvent { Name: null } e: return $"A {Animal(e.Species)} was born";
                case BornEvent e:
                    var parents = All(new[] { e.Mother, e.Father }.OfType<long>());
                    return $"{e.Name} was born{(parents.Length > 0 ? $" to {parents}" : "")} (generation {e.Generation})";
                case DiedEvent e:
                    var legacy = e.Name != null && e.Children.Count > 0 ? $", leaving {Wording.Count(e.Children.Count, "child", "children")}" : "";
                    return $"{e.Name ?? $"A {Animal(e.Species)}"} died {Death(e.Cause)} at {e.AgeDays / 365}{legacy}";
                case MaturedEvent e: return $"{e.Name} came of age";
                case PairBondedEvent e: return $"{who(e.A)} and {who(e.B)} became partners";
                case HuntedEvent e: return e.Success ? $"{who(e.Hunter)} hunted a {HudText.Words(e.Species)}" : $"{who(e.Hunter)} was hurt hunting a {HudText.Words(e.Species)}";
                case IntervenedEvent e: return "Observer intervention: " + Act(e.Intervention, who);
                case RevealedEvent e:
                    var urge = e.Revelation switch
                    {
                        GoalRevelation goal => $"urging them to {Wording.Goal(goal.Goal)}",
                        BeliefRevelation { Cause: Cause.Drought } => "about the failing land",
                        BeliefRevelation belief => $"about {HudText.Words(belief.Cause)}",
                        _ => "they could not put into words",
                    };
                    return $"{e.Name} had {(e.Vision ? "a vision" : "a dream")} {urge}, and {e.Why}";
                case OmenSeenEvent e: return $"A sign in the sky during the {(e.During == "drought" ? "drought" : "time of plenty")}: {e.Saw} saw it, and it moved {e.Moved}";
                case PopulationLimitChangedEvent e:
                    var limits = new List<string>();
                    if (e.Humans is { Length: 2 } humans && humans[0] != humans[1]) limits.Add($"people from {humans[0]} to {humans[1]}");
                    if (e.Animals is { Length: 2 } animals && animals[0] != animals[1]) limits.Add($"animals from {animals[0]} to {animals[1]}");
                    return $"Population limit changed: {string.Join(", ", limits)}";
                case InterventionModeChangedEvent e: return $"Intervention mode raised from {HudText.Words(e.From)} to {HudText.Words(e.To)}; this world is now marked as influenced";
                case DiscoveredEvent e:
                    return e.FirstInWorld
                        ? $"{e.Name} worked out how to make {Wording.Recipe(e.Recipe)}, a first for this world"
                        : $"{e.Name} made {Wording.Recipe(e.Recipe)} for the first time";
                case TaughtEvent e: return $"{who(e.Teacher)} showed {who(e.Learner)} how to make {Wording.Recipe(e.Recipe)}{(e.Faithful ? "" : ", though not every detail")}";
                case KnowledgeLostEvent e: return $"Nobody left alive knows how to make {Wording.Recipe(e.Recipe)}";
                case InsightEvent e: return $"{e.Name} tried {string.Join(" with ", e.Tried.Select(k => Wording.Goods(k)))} and thought of making {Wording.Recipe(e.Recipe)}";
                case RecordedEvent e: return $"{e.Name} marked how to make {Wording.Recipe(e.Recipe)} into the records";
                case StudiedEvent e: return $"{e.Name} learned {Wording.Recipe(e.Recipe)} from the records{(e.Recovered ? ", a craft nobody living knew" : "")}";
                case StructureStartedEvent e: return $"{who(e.Founder)} started building {Wording.Recipe(e.Structure)}";
                case StructureCompletedEvent e: return $"{HudText.Capital(Wording.Recipe(e.Structure))} was finished by {All(e.Builders, ", ")}";
                case QuarrelledEvent e: return $"{who(e.A)} and {who(e.B)} quarrelled";
                case SharedEvent e: return $"{who(e.Giver)} shared with {who(e.Receiver)}";
                case RoleRecognisedEvent e: return $"{e.Name} is now known as a {Wording.Role(e.Role)}";
                case RoleLostEvent e: return $"{e.Name} is no longer seen as a {Wording.Role(e.Role)}";
                case GoalAdoptedEvent e: return $"{who(e.Entity)} now wants to {Wording.Goal(e.Goal)}";
                case DeliberatedEvent e:
                    return e.Accepted
                        ? $"{who(e.Entity)} resolved to {Wording.Goal(e.Goal ?? GoalKind.BeWithPeople)}{(e.Target is long target ? $" ({who(target)})" : "")}: “{e.Text}”"
                        : $"{who(e.Entity)} thought it over, but {e.Text}";
                case HarvestedEvent e: return $"{who(e.Entity)} picked {e.Amount} berries from a field";
                case TamedEvent e: return $"{who(e.Entity)} fed a young {HudText.Words(e.Species)} until it lost its fear of people";
                case SlaughteredEvent e: return $"{who(e.Entity)} killed a {HudText.Words(e.Species)} from the pen for meat";
                case FieldWentWildEvent _: return "A field nobody tended went back to wild bushes";
                case StructureRuinedEvent e: return $"{HudText.Capital(Wording.Recipe(e.Structure))} nobody kept up fell to ruin";
                case RuinClearedEvent e: return $"The last of {Wording.Recipe(e.Structure)} was carried away";
                case StoleEvent e: return $"{who(e.Thief)} took {e.Amount} food from another household's home{(e.NoticedBy.Count > 0 ? $", and {All(e.NoticedBy)} saw it" : ", unseen")}";
                case BeliefFormedEvent e: return $"{who(e.Entity)} came to believe in {e.Name}, {Wording.Cause(e.Cause)}";
                case RitualHeldEvent e:
                    var came = e.Attendees.Count == 0 ? "nobody came" : $"{e.Attendees.Count} came";
                    return e.Ritual == RitualKind.Mourning
                        ? $"{who(e.Host)} gathered people to mourn {(e.ForWhom is long dead ? who(dead) : "the dead")}; {came}"
                        : $"{who(e.Host)} held a rite for {e.Belief ?? "the unseen"}; {came}";
                case NormBrokenEvent e: return $"{who(e.Entity)} went against \"{Wording.Norm(e.Norm)}\", and {All(e.SeenBy)} saw it";
                case CaredEvent e: return $"{who(e.Carer)} sat with {who(e.Patient)} through a sickness";
                case ExchangedEvent e: return $"{who(e.A)} swapped {Wording.Goods(e.Gave, e.GaveN)} with {who(e.B)} for {Wording.Goods(e.Got, e.GotN)}";
                case MarketRecognisedEvent e: return $"So much trading happens in one spot that it has become a meeting place ({e.Exchanges} swaps in two months)";
                case MoneyEmergedEvent e: return $"People now take {Wording.Goods(e.Good)} mostly to pass on: it has become money";
                case FactionLeftEvent e: return $"{who(e.Head)} and {Wording.Count(Math.Max(0, e.Members.Count - 1), "other")} left {e.Name} to start a new place: {e.Reason}";
                case StanceChangedEvent e: return $"{e.AName} and {e.BName} {NewStance(e.Stance)}";
                case FoughtEvent e:
                    var how = e.Killed is long killed ? $", and {who(killed)} died of it" : e.Hurt.Count > 0 ? $"; {All(e.Hurt)} hurt" : "";
                    return $"{who(e.A)} and {who(e.B)} came to blows ({FightCause(e.Cause)}){how}";
                case DroveOffEvent e: return $"{All(e.Defenders)} drove off a {HudText.Words(e.Species)} going for {who(e.Prey)}{(e.Wounded ? ", wounding it" : "")}";
                case RaidedEvent e: return $"{e.Raiders.Count} from {e.FromName} set out to take food from {e.TargetName}";
                case WarBeganEvent e: return $"{e.AName} and {e.BName} are at war after {Wording.Count(e.Raids, "raid")} in a year";
                case PeaceMadeEvent e: return $"A year without raids: {e.AName} and {e.BName} are at peace";
                case RuleDeclaredEvent e: return $"{who(e.By)} declared \"{Wording.Norm(e.Norm)}\" a rule of {e.Name}";
                case HearingHeldEvent e:
                    var verdict = e.Verdict switch
                    {
                        Verdict.Exile => "and sent them away from the place",
                        Verdict.Compensation => $"and had them give back {e.Returned} food",
                        _ => "and let them off with a warning",
                    };
                    return $"{who(e.Judge)} heard how {who(e.Accused)} went against \"{Wording.Norm(e.Norm)}\", {verdict}";
                case SchoolFoundedEvent e: return $"{who(e.Teacher)} teaches {Wording.Count(e.Pupils, "pupil")} so regularly in {e.Name} that it is known as a school";
                case SchoolPassedEvent e: return $"{who(e.To)} took over the school in {e.Name} from {who(e.From)}";
                case FederationFormedEvent e: return $"{string.Join(", ", e.Names)} are now a federation of allies";
                case SucceededEvent e: return $"{who(e.To)} took over from {who(e.From)} in {e.Name}: {e.Reason}";
                case GovernanceChangedEvent e: return $"{e.Name} {Government(e.Form)}: {e.Reason}";
                case AnimalsArrivedEvent e: return $"{(e.Count == 1 ? $"A {HudText.Words(e.Species)}" : $"{e.Count} {Herd(e.Species)}")} wandered into the valley";
                case SettlementFoundedEvent e: return $"{e.Residents} people living around {e.Structures} buildings are now known as {e.Name}";
                case SettlementAbandonedEvent e: return $"{e.Name} {e.Reason}";
                case LeadershipProposedEvent e: return $"{who(e.Proposer)} asked {e.Name} to choose a leader, because {e.Reason}";
                case LeaderElectedEvent e:
                    var votes = string.Join(", ", e.Tally.OrderByDescending(t => t.Votes).Select(t => $"{who(t.Candidate)} {t.Votes}"));
                    return $"{e.Name} chose {who(e.Leader)} to lead ({votes} of {e.Voters} votes)";
                case LeadershipEndedEvent e: return $"{who(e.Leader)}, leader of {e.Name}, {Ended(e.Reason)}";
                case PriorityChosenEvent e: return $"{who(e.Leader)} asked {e.Name} to focus on {Wording.Priority(e.Priority)}: “{e.Text}”";
                case ModelAssignedEvent e: return $"{who(e.Entity)} now thinks with {e.Model ?? "the world default"}";
                // A newer host may tell of things this client has no words for.
                default: return HudText.Capital(HudText.Words(happened.Kind ?? "something happened"));
            }
        }

        /// <summary>Worth a place in the event list; everything else is routine.</summary>
        public static bool IsNotable(HistoryEvent happened) => happened switch
        {
            BornEvent e => e.Name != null,
            DiedEvent e => e.Name != null,
            DiscoveredEvent e => e.FirstInWorld,
            // Scuffles are common; only a killing is part of the story.
            FoughtEvent e => e.Killed != null,
            RitualHeldEvent e => e.Attendees.Count > 0,
            // A considered choice after a death, a quarrel or a discovery. A leader's is told by the priority chosen.
            DeliberatedEvent e => e.Accepted && e.Trigger != Trigger.Reconsider && e.Trigger != Trigger.Lead,
            CaredEvent or ExchangedEvent or QuarrelledEvent or SharedEvent or GoalAdoptedEvent or HarvestedEvent or SlaughteredEvent
                or ModelAssignedEvent or ResourceDepletedEvent or ResourceReplenishedEvent => false,
            _ => true,
        };

        static string Animal(Species? species) => species is { } known && known != Species.Unknown ? HudText.Words(known) : "creature";

        static string Herd(Species species) => species switch { Species.Rabbit => "rabbits", Species.Wolf => "wolves", _ => HudText.Words(species) };

        static string Act(Intervention act, Func<long, string> who) => act switch
        {
            MessageAct m => $"a message to {who(m.Entity)}",
            OmenAct _ => "an omen",
            DroughtAct d => $"drought for {d.Days} days",
            BountyAct b => $"bounty for {b.Days} days",
            _ => HudText.Words(act?.Act ?? "something new"),
        };

        static string Death(DeathCause cause) => cause switch
        {
            DeathCause.OldAge => "of old age",
            DeathCause.Starvation => "of hunger",
            DeathCause.Dehydration => "of thirst",
            DeathCause.Illness => "of illness",
            DeathCause.Predation => "killed by a wolf",
            DeathCause.Hunted => "hunted",
            DeathCause.Injury => "of injuries",
            DeathCause.Violence => "killed by another person",
            _ => "of unknown causes",
        };

        static string FightCause(FightCause cause) => cause switch
        {
            Protocol.FightCause.Quarrel => "a quarrel went too far",
            Protocol.FightCause.Grudge => "bad blood between them",
            Protocol.FightCause.Theft => "caught taking food",
            Protocol.FightCause.Raid => "defending the store against raiders",
            _ => "nobody knows why",
        };

        static string NewStance(Stance stance) => stance switch
        {
            Stance.Hostile => "are now hostile to each other",
            Stance.Wary => "now keep a wary distance",
            Stance.Neutral => "are on ordinary terms again",
            Stance.Friendly => "are now on friendly terms",
            Stance.Allied => "are now close allies",
            _ => "see each other differently now",
        };

        static string Government(GovernanceForm form) => form switch
        {
            GovernanceForm.None => "has no one in office",
            GovernanceForm.Chief => "is led by one chosen leader",
            GovernanceForm.Council => "is led by a council",
            GovernanceForm.Hereditary => "is now ruled by one family, for life",
            _ => "is led in a new way",
        };

        static string Ended(string reason) => reason switch
        {
            "term ended" => "came to the end of their term",
            "lost support" => "lost the trust of the people",
            "died" => "died in office",
            _ => reason,
        };
    }
}
