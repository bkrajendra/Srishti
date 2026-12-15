using System.Collections.Generic;
using Newtonsoft.Json;

namespace Srishti.Core.Protocol
{
    // Bodies of the host's HTTP API (services/srishti-host/src/api.rs).

    /// <summary>The clock after a control command.</summary>
    public sealed class RuntimeState
    {
        public long Tick;
        public bool Paused;
        public double Speed;
        public bool MaxSpeed;
    }

    public sealed class OkResponse
    {
        public bool Ok;
    }

    public sealed class ApiError
    {
        public string Error;
    }

    public sealed class SpeedRequest
    {
        public double? Multiplier;
        public bool Max;
    }

    public sealed class StepRequest
    {
        public long Ticks;
    }

    /// <summary>A null limit keeps its current value.</summary>
    public sealed class PopulationLimitsRequest
    {
        public int? MaxHumans;
        public int? MaxAnimals;
    }

    public sealed class InterventionModeRequest
    {
        public InterventionMode Mode;
    }

    public sealed class SpendCapRequest
    {
        /// <summary>0 removes the cap; null goes back to the host's configured cap.</summary>
        [JsonProperty(NullValueHandling = NullValueHandling.Include)]
        public double? MonthlyCapInr;
    }

    public sealed class AssignModelRequest
    {
        /// <summary>Null returns the person to the world default.</summary>
        [JsonProperty(NullValueHandling = NullValueHandling.Include)]
        public string Model;
    }

    public sealed class ModelsResponse
    {
        public bool Enabled;
        public string DefaultModel;
        public List<string> Fallback = new();
        public List<ModelInfo> Models = new();
    }

    public sealed class ModelInfo
    {
        public string Id;
        public string Provider;
        public string Model;
        public bool Available;
        public bool Paid;
        public string Reason;
        public bool Default;
    }

    public sealed class CallsPage
    {
        public List<LlmCall> Calls = new();
        public long? NextBefore;
    }

    /// <summary>One model call from the audit log. Listings leave out the prompt and reply text.</summary>
    public sealed class LlmCall
    {
        public long Id;
        public long Entity;
        public string Name;
        public Trigger Trigger;
        public long Tick;
        public long? AppliedTick;
        public long WallMs;
        public string Model;
        public string Provider;
        public string ModelName;
        public int PromptVersion;
        public CallOutcome Outcome;
        public int TokensIn;
        public int TokensOut;
        public int LatencyMs;
        public GoalKind? Goal;
        public long? Target;
        public string Detail;
        public string SystemPrompt;
        public string UserPrompt;
        public string Response;
        public string Reasoning;
        public string RawResponse;
        public string FirstResponse;
        public string FinishReason;
        public int Attempts;
        public bool FromReasoning;
        public bool Redacted;
        public double CostInr;
        public string AnsweredBy;
        public string FallbackFrom;
    }
}
