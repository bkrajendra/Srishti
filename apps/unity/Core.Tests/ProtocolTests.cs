using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.RegularExpressions;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;
using NUnit.Framework;
using Srishti.Core.Json;
using Srishti.Core.Protocol;

namespace Srishti.Core.Tests
{
    public class ProtocolTests
    {
        [Test]
        public void EveryRecordedMessageTypeParses()
        {
            var messages = Fixtures.Messages("replay.json").Concat(Fixtures.Messages("events.json")).ToList();
            Assert.That(messages.Select(m => m.Message.GetType()).Distinct(), Is.EquivalentTo(new[]
            {
                typeof(SnapshotMessage), typeof(FrameMessage), typeof(StatusMessage), typeof(EventMessage), typeof(ErrorMessage),
            }));
            Assert.That(messages, Has.All.Matches<ServerEnvelope>(m => m.V == 2 && m.WorldId == "fixture" && m.Seq > 0));
        }

        [Test]
        public void SnapshotHoldsTheWorld()
        {
            var snapshot = (SnapshotMessage)Fixtures.Messages("replay.json")[0].Message;
            Assert.That(snapshot.Status.Seed, Is.EqualTo(42));
            Assert.That(snapshot.Terrain.Tiles, Has.Length.EqualTo(snapshot.Terrain.Width * snapshot.Terrain.Height));
            Assert.That(snapshot.Terrain.Tiles, Has.None.EqualTo(TerrainKind.Unknown));
            Assert.That(snapshot.Entities.Count(e => e.Body is HumanBody), Is.EqualTo(snapshot.Status.Humans));
            Assert.That(snapshot.Entities.Count(e => e.Body is AnimalBody), Is.EqualTo(snapshot.Status.Animals.Values.Sum()));
            Assert.That(snapshot.Entities, Has.None.Matches<EntityRecord>(e => e.Body is UnknownBody));

            var person = snapshot.Entities.First(e => e.Human != null);
            Assert.That(((HumanBody)person.Body).Name, Is.Not.Empty);
            Assert.That(((HumanBody)person.Body).Sex, Is.Not.EqualTo(Sex.Unknown));
            Assert.That(person.Human.Activity.Kind, Is.Not.EqualTo(ActivityKind.Unknown));
            Assert.That(person.Human.Vitals.Health, Is.GreaterThan(0));
            Assert.That(person.Human.Genome.Strength, Is.GreaterThan(0));
        }

        /// <summary>The app ignores fields it does not know; this shows which ones those are.</summary>
        [TestCase("replay.json")]
        [TestCase("events.json")]
        public void NoRecordedFieldIsMissingFromTheTypes(string fixture)
        {
            var reader = new EnvelopeReader(Strict());
            foreach (var message in Fixtures.Raw(fixture)) Assert.DoesNotThrow(() => reader.Read(message));
        }

        [TestCase("api-person.json", typeof(EntityRecord))]
        [TestCase("api-chronicle.json", typeof(List<HistoryEvent>))]
        [TestCase("api-models.json", typeof(ModelsResponse))]
        [TestCase("api-llm-calls.json", typeof(CallsPage))]
        [TestCase("api-llm-call.json", typeof(LlmCall))]
        public void NoApiFieldIsMissingFromTheTypes(string fixture, Type type)
        {
            Assert.That(JsonConvert.DeserializeObject(Fixtures.Text(fixture), type, Strict()), Is.Not.Null);
        }

        [Test]
        public void InspectedPersonHasWhatTheStreamLeavesOut()
        {
            var person = SrishtiJson.Parse<EntityRecord>(Fixtures.Text("api-person.json")).Human;
            Assert.That(person.Relations.Ties, Is.Not.Empty);
            Assert.That(person.Memory, Is.Not.Empty);
            Assert.That(person.Memory, Has.None.Matches<MemoryItem>(m => m.Kind == MemoryKind.Unknown));
            Assert.That(person.Social.Evidence.Behaviour, Is.Not.Empty);
        }

        [Test]
        public void EveryRecordedEventKindHasItsOwnType()
        {
            var events = Fixtures.Messages("events.json").Select(m => ((EventMessage)m.Message).Event).ToList();
            Assert.That(events, Has.Count.GreaterThan(15));
            Assert.That(events, Has.None.InstanceOf<UnknownEvent>());
            Assert.That(events, Has.All.Matches<HistoryEvent>(e => e.Seq > 0 && e.Tick > 0));
        }

        [Test]
        public void UnknownVariantsValuesAndFieldsAreTolerated()
        {
            var reader = new EnvelopeReader();

            var e = (EventMessage)reader.Read(Envelope(@"""type"":""event"",""event"":{""seq"":7,""tick"":9,""kind"":""comet_seen"",""by"":[1]}")).Message;
            Assert.That(e.Event, Is.InstanceOf<UnknownEvent>());
            Assert.That((e.Event.Seq, e.Event.Tick, e.Event.Kind), Is.EqualTo((7L, 9L, "comet_seen")));
            Assert.That((int)((UnknownEvent)e.Event).Raw["by"][0], Is.EqualTo(1));

            var frame = (FrameMessage)reader.Read(Envelope(
                @"""type"":""frame"",""tick"":5,""new"":{""a"":[1,2]},""movers"":[{""id"":1,""x"":2,""y"":3.5,""a"":""fly"",""z"":[0]},{""id"":2,""x"":0,""y"":0,""a"":""gather"",""h"":""wood"",""t"":""stone_axe""}]," +
                @"""spawned"":[{""id"":4,""position"":{""x"":1,""y"":1},""body"":{""type"":""ghost""}}]")).Message;
            Assert.That(frame.Movers[0].A, Is.EqualTo(ActivityKind.Unknown));
            Assert.That(frame.Movers[0].Y, Is.EqualTo(3.5f));
            Assert.That(frame.Movers[0].Tx, Is.Null);
            Assert.That((frame.Movers[0].H, frame.Movers[0].T), Is.EqualTo(((ResourceKind?)null, (ResourceKind?)null)));
            Assert.That((frame.Movers[1].H, frame.Movers[1].T), Is.EqualTo(((ResourceKind?)ResourceKind.Wood, (ResourceKind?)ResourceKind.StoneAxe)));
            Assert.That(frame.Spawned[0].Body, Is.InstanceOf<UnknownBody>());
            Assert.That(frame.Full, Is.False);

            Assert.That(((UnknownMessage)reader.Read(Envelope(@"""type"":""weather""")).Message).Type, Is.EqualTo("weather"));
        }

        [Test]
        public void AnotherProtocolVersionIsNotRead()
        {
            var envelope = new EnvelopeReader().Read(@"{""v"":3,""world_id"":""w"",""seq"":1,""type"":""frame"",""movers"":""changed""}");
            Assert.That(envelope.V, Is.EqualTo(3));
            Assert.That(envelope.Message, Is.Null);
        }

        [TestCase(@"[]")]
        [TestCase(@"{""v"":2,""seq"":1,""type"":""status""}")]
        [TestCase(@"{""v"":2,""seq"":1,""type"":""frame"",""movers"":[")]
        [TestCase(@"{""v"":2,""seq"":1,""type"":""frame""")]
        public void DamagedMessagesThrowJsonErrors(string json)
        {
            Assert.That(() => new EnvelopeReader().Read(json), Throws.InstanceOf<JsonException>());
        }

        [Test]
        public void RequestsAreWrittenTheWayTheHostReadsThem()
        {
            Assert.That(SrishtiJson.Write(new SpeedRequest { Multiplier = 2.5 }), Is.EqualTo(@"{""multiplier"":2.5,""max"":false}"));
            Assert.That(SrishtiJson.Write(new PopulationLimitsRequest { MaxHumans = 300 }), Is.EqualTo(@"{""max_humans"":300}"));
            Assert.That(SrishtiJson.Write(new SpendCapRequest()), Is.EqualTo(@"{""monthly_cap_inr"":null}"));
            Assert.That(SrishtiJson.Write(new AssignModelRequest()), Is.EqualTo(@"{""model"":null}"));
            Assert.That(SrishtiJson.Write(new InterventionModeRequest { Mode = InterventionMode.Deity }), Is.EqualTo(@"{""mode"":""deity""}"));

            var act = JObject.Parse(SrishtiJson.Write(new SpawnResourceAct { Kind = ResourceKind.StoneTool, X = 1, Y = 2 }));
            Assert.That(JToken.DeepEquals(act, JObject.Parse(@"{""act"":""spawn_resource"",""kind"":""stone_tool"",""x"":1.0,""y"":2.0}")), act.ToString());
            var message = JObject.Parse(SrishtiJson.Write(new MessageAct { Entity = 5, Revelation = new BeliefRevelation { Cause = Cause.Drought } }));
            Assert.That(JToken.DeepEquals(message, JObject.Parse(@"{""act"":""message"",""entity"":5,""revelation"":{""type"":""belief"",""cause"":""drought""}}")), message.ToString());
        }

        [Test]
        public void ProtocolVersionMatchesTheHost()
        {
            var version = Regex.Match(Fixtures.Source("crates/srishti-protocol/src/lib.rs"), @"PROTOCOL_VERSION: u32 = (\d+);").Groups[1].Value;
            Assert.That(version, Is.EqualTo(ProtocolInfo.PROTOCOL_VERSION.ToString()));
        }

        [Test]
        public void EveryRustEventKindHasAType()
        {
            var rust = Regex.Matches(Fixtures.Source("crates/srishti-domain/src/event.rs"), @"EventKind::\w+ \{ \.\. \} => ""(\w+)""")
                .Select(m => m.Groups[1].Value).ToList();
            Assert.That(rust, Has.Count.GreaterThan(60));
            Assert.That(HistoryEventConverter.Kinds.Keys, Is.EquivalentTo(rust));
        }

        [TestCase("entity", "Sex", typeof(Sex))]
        [TestCase("entity", "Species", typeof(Species))]
        [TestCase("entity", "ResourceKind", typeof(ResourceKind))]
        [TestCase("terrain", "Terrain", typeof(TerrainKind))]
        [TestCase("time", "Season", typeof(Season))]
        [TestCase("agent", "ActivityKind", typeof(ActivityKind))]
        [TestCase("agent", "DeathCause", typeof(DeathCause))]
        [TestCase("agent", "InterventionMode", typeof(InterventionMode))]
        [TestCase("agent", "KnowledgeState", typeof(KnowledgeState))]
        [TestCase("agent", "Condition", typeof(Condition))]
        [TestCase("social", "MemoryKind", typeof(MemoryKind))]
        [TestCase("social", "FightCause", typeof(FightCause))]
        [TestCase("social", "GoalKind", typeof(GoalKind))]
        [TestCase("social", "GoalSource", typeof(GoalSource))]
        [TestCase("social", "Role", typeof(Role))]
        [TestCase("social", "Cause", typeof(Cause))]
        [TestCase("social", "Norm", typeof(Norm))]
        [TestCase("social", "RitualKind", typeof(RitualKind))]
        [TestCase("social", "Topic", typeof(Topic))]
        [TestCase("settlement", "Verdict", typeof(Verdict))]
        [TestCase("settlement", "Stance", typeof(Stance))]
        [TestCase("settlement", "GovernanceForm", typeof(GovernanceForm))]
        [TestCase("cognition", "Trigger", typeof(Trigger))]
        [TestCase("cognition", "CallOutcome", typeof(CallOutcome))]
        public void EnumsMatchTheRustOnes(string file, string name, Type type)
        {
            var source = Fixtures.Source($"crates/srishti-domain/src/{file}.rs");
            var body = Regex.Match(source, $@"pub enum {name} \{{\n(.*?)\n\}}", RegexOptions.Singleline).Groups[1].Value;
            var rust = Regex.Matches(body, @"^    (\w+),", RegexOptions.Multiline).Select(m => m.Groups[1].Value);
            Assert.That(Enum.GetNames(type).Where(n => n != "Unknown"), Is.EquivalentTo(rust));
        }

        static string Envelope(string fields) => @"{""v"":2,""world_id"":""w"",""seq"":1," + fields + "}";

        static JsonSerializerSettings Strict()
        {
            var settings = SrishtiJson.Settings();
            settings.MissingMemberHandling = MissingMemberHandling.Error;
            return settings;
        }
    }
}
