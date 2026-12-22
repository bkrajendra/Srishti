using System;
using System.Collections.Generic;
using System.Text;
using System.Threading;
using Newtonsoft.Json;
using Srishti.Core.Json;
using Srishti.Core.Net;
using Srishti.Core.Protocol;
using UnityEngine;
using UnityEngine.Networking;

namespace Srishti.Runtime.Net
{
    /// <summary>The host refused a call or could not be reached.</summary>
    public sealed class HostApiException : Exception
    {
        /// <summary>HTTP status; 0 when there was no answer.</summary>
        public long Status { get; }

        public HostApiException(long status, string message) : base(message) => Status = status;
    }

    /// <summary>
    /// Single calls to the host: details the stream leaves out, and commands. Commands need the admin
    /// token when the host has one. Call from the main thread.
    /// </summary>
    public sealed class HostApi
    {
        const int TimeoutSeconds = 15;

        readonly HostAddress _host;

        public HostApi(HostAddress host) => _host = host;

        /// <summary>Sent with commands only; null or empty sends none.</summary>
        public string AdminToken { get; set; }

        /// <summary>One entity with everything the host knows about it.</summary>
        public Awaitable<EntityRecord> Entity(long id, CancellationToken cancel = default) =>
            Get<EntityRecord>($"v1/world/entities/{id}", cancel);

        /// <summary>The world's most memorable events, oldest first.</summary>
        public Awaitable<List<HistoryEvent>> Chronicle(CancellationToken cancel = default) =>
            Get<List<HistoryEvent>>("v1/world/chronicle", cancel);

        public Awaitable<ModelsResponse> Models(CancellationToken cancel = default) =>
            Get<ModelsResponse>("v1/cognition/models", cancel);

        /// <summary>
        /// Model calls, newest first: the world's, or one person's when <paramref name="entity"/> is set.
        /// Pass a page's <see cref="CallsPage.NextBefore"/> as <paramref name="before"/> for the next page.
        /// </summary>
        public Awaitable<CallsPage> LlmCalls(long? entity = null, string outcome = null, long? before = null, int limit = 20, CancellationToken cancel = default)
        {
            var path = new StringBuilder(entity is long id ? $"v1/agents/{id}/llm-calls" : "v1/world/llm-calls");
            path.Append("?limit=").Append(limit);
            if (outcome != null) path.Append("&outcome=").Append(Uri.EscapeDataString(outcome));
            if (before is long b) path.Append("&before=").Append(b);
            return Get<CallsPage>(path.ToString(), cancel);
        }

        /// <summary>One model call with its prompt and reply.</summary>
        public Awaitable<LlmCall> LlmCall(long id, CancellationToken cancel = default) =>
            Get<LlmCall>($"v1/world/llm-calls/{id}", cancel);

        public Awaitable<RuntimeState> Pause() => Post<RuntimeState>("v1/world/pause");
        public Awaitable<RuntimeState> Resume() => Post<RuntimeState>("v1/world/resume");
        public Awaitable<RuntimeState> Speed(double multiplier) => Post<RuntimeState>("v1/world/speed", new SpeedRequest { Multiplier = multiplier });
        public Awaitable<RuntimeState> MaxSpeed() => Post<RuntimeState>("v1/world/speed", new SpeedRequest { Max = true });
        /// <summary>Advances a paused world.</summary>
        public Awaitable<RuntimeState> Step(long ticks) => Post<RuntimeState>("v1/world/step", new StepRequest { Ticks = ticks });
        public Awaitable<RuntimeState> Checkpoint() => Post<RuntimeState>("v1/world/checkpoint");

        /// <summary>Refused unless the world's mode allows the act.</summary>
        public Awaitable<OkResponse> Intervene(Intervention act) => Post<OkResponse>("v1/world/interventions", act);
        public Awaitable<OkResponse> SetInterventionMode(InterventionMode mode) =>
            Post<OkResponse>("v1/world/intervention-mode", new InterventionModeRequest { Mode = mode });
        public Awaitable<OkResponse> SetPopulationLimits(int? maxHumans, int? maxAnimals) =>
            Post<OkResponse>("v1/world/population-limits", new PopulationLimitsRequest { MaxHumans = maxHumans, MaxAnimals = maxAnimals });
        /// <summary>Monthly cap on priced models in rupees: 0 for no cap, null for the host's configured one.</summary>
        public Awaitable<OkResponse> SetSpendCap(double? monthlyInr) =>
            Post<OkResponse>("v1/cognition/spend-cap", new SpendCapRequest { MonthlyCapInr = monthlyInr });
        /// <summary>Chooses the model that thinks for a person; null returns them to the world default.</summary>
        public Awaitable<OkResponse> AssignModel(long person, string model) =>
            Post<OkResponse>($"v1/agents/{person}/model", new AssignModelRequest { Model = model });

        /// <summary>Whether the host takes commands with this token, or with none; Unknown when it gives no clear answer.</summary>
        public async Awaitable<AdminAccess> Check(string token)
        {
            try
            {
                await Post<RuntimeState>("v1/world/step", new StepRequest { Ticks = 0 }, token);
            }
            catch (HostApiException e)
            {
                return Admin.Read(e.Status, !string.IsNullOrEmpty(token));
            }
            return AdminAccess.Unknown;
        }

        async Awaitable<T> Get<T>(string path, CancellationToken cancel)
        {
            using var request = UnityWebRequest.Get(new Uri(_host.Http, path));
            return await Send<T>(request, cancel);
        }

        Awaitable<T> Post<T>(string path, object body = null) => Post<T>(path, body, AdminToken);

        async Awaitable<T> Post<T>(string path, object body, string token)
        {
            using var request = new UnityWebRequest(new Uri(_host.Http, path), UnityWebRequest.kHttpVerbPOST);
            request.downloadHandler = new DownloadHandlerBuffer();
            if (body != null)
            {
                request.uploadHandler = new UploadHandlerRaw(Encoding.UTF8.GetBytes(SrishtiJson.Write(body)));
                request.SetRequestHeader("Content-Type", "application/json");
            }
            if (!string.IsNullOrEmpty(token)) request.SetRequestHeader("Authorization", "Bearer " + token);
            // A command may already have taken effect, so it is never abandoned halfway.
            return await Send<T>(request, CancellationToken.None);
        }

        static async Awaitable<T> Send<T>(UnityWebRequest request, CancellationToken cancel)
        {
            cancel.ThrowIfCancellationRequested();
            request.timeout = TimeoutSeconds;
            // Following a redirect could hand the admin token to another server.
            request.redirectLimit = 0;
            using (cancel.Register(request.Abort)) await request.SendWebRequest();
            cancel.ThrowIfCancellationRequested();

            var text = request.downloadHandler?.text;
            if (request.result != UnityWebRequest.Result.Success)
                throw new HostApiException(request.responseCode, ErrorText(text) ?? request.error);
            try
            {
                return SrishtiJson.Parse<T>(text);
            }
            catch (JsonException e)
            {
                throw new HostApiException(request.responseCode, $"the host's answer could not be read: {e.Message}");
            }
        }

        /// <summary>The host explains a refusal as <c>{"error": "..."}</c>; a proxy in between may not.</summary>
        static string ErrorText(string body)
        {
            if (string.IsNullOrEmpty(body)) return null;
            try
            {
                return SrishtiJson.Parse<ApiError>(body)?.Error;
            }
            catch (JsonException)
            {
                return null;
            }
        }
    }
}
