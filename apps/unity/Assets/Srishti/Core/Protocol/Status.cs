using System.Collections.Generic;

namespace Srishti.Core.Protocol
{
    // Mirror of WorldStatus and what it holds in crates/srishti-protocol/src/lib.rs.

    public sealed class WorldStatus
    {
        public string WorldId;
        public string Name;
        public ulong Seed;
        public string SimVersion;
        public long Tick;
        public long Day;
        public int MinuteOfDay;
        public bool IsDaylight;
        /// <summary>Years since the world began, from 0; a year is 365 days.</summary>
        public long Year;
        public Season Season = Season.Spring;
        public bool Paused;
        public double Speed;
        public bool MaxSpeed;
        public int TicksPerDay;
        public double BaseTicksPerSecond;
        public double MeasuredTicksPerSecond;
        public long DroppedTicks;
        public int Humans;
        public Dictionary<string, int> Animals = new();
        public Dictionary<string, int> Resources = new();
        public Population Population = new();
        public int MaxHumans;
        public int MaxAnimals;
        public InterventionMode InterventionMode = InterventionMode.Observer;
        public bool Influenced;
        public int Observers;
        public Durability Durability;
        /// <summary>Why the host paused itself, when it did.</summary>
        public string Notice;
        /// <summary>Null when the host has no agent runtime.</summary>
        public CognitionStatus Cognition;
    }

    public sealed class Durability
    {
        public DurabilityState State;
        public string Backend;
        public long? LastCheckpointTick;
        public long? LastCheckpointWallMs;
        public long? LastCheckpointDurationMs;
        public string LastError;
    }

    public sealed class CognitionStatus
    {
        public bool Enabled;
        public string DefaultModel;
        public int InFlight;
        public int Waiting;
        public long Accepted;
        public long Rejected;
        public long Failed;
        public long Skipped;
        public long ThoughtsToday;
        public long DailyCeiling;
        public long HeldBack;
        public long TokensToday;
        public long TokensPerDay;
        public long TokensTotal;
        public long AuditRecorded;
        public long AuditDropped;
        /// <summary>UTC month of <see cref="SpentMonthInr"/>, as YYYY-MM.</summary>
        public string Month = "";
        public double SpentMonthInr;
        /// <summary>0 means no cap.</summary>
        public double MonthlyCapInr;
        public string CapSource = "";
        public List<string> Fallback = new();
        public List<ModelHealth> Models = new();
    }

    public sealed class ModelHealth
    {
        public string Id;
        public int Strikes;
        public long RestingSecs;
        public string LastFailure;
    }

    public sealed class Population
    {
        /// <summary>Living people by life stage: infant, child, adolescent, adult, elder.</summary>
        public Dictionary<string, int> Stages = new();
        public int Pregnancies;
        public int MaxGeneration;
        public WorldStats Totals = new();
        public Dictionary<string, int> Structures = new();
        public int Sites;
        public int Ruins;
        public Dictionary<string, int> Knowledge = new();
        public List<string> Discoveries = new();
        public Dictionary<string, int> Roles = new();
        public List<SettlementSummary> Settlements = new();
        public int StoredFood;
        public TradeSummary Trade = new();
    }

    public sealed class WorldStats
    {
        public int HumanBirths;
        public int HumanDeaths;
        public int AnimalBirths;
        public int AnimalDeaths;
        public Dictionary<string, int> DeathsByCause = new();
    }

    public sealed class TradeSummary
    {
        public long Exchanges;
        public int Markets;
        public ResourceKind? Money;
    }

    public sealed class SettlementSummary
    {
        public int Id;
        public string Name;
        public float X;
        public float Y;
        public float Radius;
        public int Residents;
        public int Structures;
        public int StoredFood;
        public long FoundedTick;
        public float Pressure;
        public long? Leader;
        public float? Acceptance;
        public GoalKind? Priority;
        public long? ElectionTick;
        public List<int> Factions = new();
        public List<StanceSummary> Relations = new();
        public GovernanceForm Form = GovernanceForm.None;
        public List<long> Council = new();
        public long? Heir;
        public List<Norm> Rules = new();
        public List<long> Schools = new();
        public int Exiled;
        public int? Federation;
    }

    public sealed class StanceSummary
    {
        public int Other;
        public Stance Stance;
        public int Raids;
        public bool AtWar;
    }

    public sealed class Tally
    {
        public long Candidate;
        public int Votes;
    }
}
