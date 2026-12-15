namespace Srishti.Core.Protocol
{
    // Wire names are the snake_case form of each member. Every enum starts with Unknown, which is
    // what a value added to the host later reads as.

    public enum Sex { Unknown, Female, Male }

    public enum Species { Unknown, Deer, Rabbit, Boar, Wolf }

    public enum ResourceKind
    {
        Unknown, Water, Berries, Wood, Stone, Clay, Fibre, Meat, Brick, StoneTool, Cord, StoneAxe, DiggingStick,
        Pot, Ore, Copper, CopperAxe, Wheel, Cart, TallyStick,
    }

    public enum TerrainKind : byte { Unknown, Grass, Forest, Water, Rock, Clay, Hill, Mountain }

    public enum Season { Unknown, Spring, Summer, Autumn, Winter }

    public enum ActivityKind
    {
        Unknown, Idle, Wander, Drink, Forage, Eat, Sleep, Flee, Socialise, Hunt, Feed, Court, Follow, Graze, Gather,
        Craft, Build, Store, Fetch, Tend, Harvest, Tame, Salvage, Ritual, Care, Defend, Experiment, Record, Study,
    }

    public enum DeathCause { Unknown, OldAge, Starvation, Dehydration, Illness, Predation, Hunted, Injury, Violence }

    public enum InterventionMode { Unknown, Observer, Nature, Deity }

    public enum KnowledgeState { Unknown, Hypothesised, Taught, Discovered, Reproduced, Mastered }

    public enum Condition { Unknown, NearWater, Daylight, Tool, AtKiln }

    public enum MemoryKind
    {
        Unknown, ChildBorn, Bereaved, Partnered, Discovered, WasTaught, Taught, Built, Quarrel, Injured, HuntedWell,
        WasHelped, Robbed, Gathered, Fought, SawKilling, DroveOff,
    }

    public enum FightCause { Unknown, Quarrel, Grudge, Theft, Raid }

    public enum GoalKind
    {
        Unknown, ProvideFamily, MasterCraft, BuildShelter, TeachOthers, BeWithPeople, Explore, HonourBelief,
    }

    public enum GoalSource { Unknown, Routine, Deliberated, Revealed }

    public enum Role
    {
        Unknown, Gatherer, Hunter, Craftsperson, Builder, Teacher, Researcher, Farmer, Healer, RitualLeader,
    }

    public enum Cause { Unknown, Drought, Sickness, Death, Predator }

    public enum Norm { Unknown, ShareWithKin, LeaveOthersStores }

    public enum RitualKind { Unknown, Mourning, Rite }

    public enum Topic { Unknown, Food, Danger }

    public enum Verdict { Unknown, Warned, Compensation, Exile }

    public enum Stance { Unknown, Hostile, Wary, Neutral, Friendly, Allied }

    public enum GovernanceForm { Unknown, None, Chief, Council, Hereditary }

    public enum Trigger { Unknown, Lead, Bereaved, Discovered, Quarrel, Reconsider }

    public enum CallOutcome { Unknown, Accepted, Rejected, Unparsable, Timeout, Error, Skipped }

    public enum DurabilityState { Unknown, Pending, Durable, Degraded, Failed }
}
