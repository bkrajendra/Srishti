using System.Collections.Generic;
using System.IO;
using Newtonsoft.Json;
using Srishti.Core.Protocol;

namespace Srishti.Core.Json
{
    /// <summary>
    /// Reads host messages in one forward pass, without building a document in memory: a snapshot
    /// of a large world is several megabytes. Not thread-safe; use one per connection.
    /// </summary>
    public sealed class EnvelopeReader
    {
        readonly JsonSerializer _serializer;

        public EnvelopeReader() : this(SrishtiJson.Settings()) { }

        internal EnvelopeReader(JsonSerializerSettings settings) => _serializer = JsonSerializer.Create(settings);

        public ServerEnvelope Read(string json) => Read(new StringReader(json));

        public ServerEnvelope Read(TextReader json)
        {
            using var r = new JsonTextReader(json) { DateParseHandling = DateParseHandling.None };
            if (!r.Read() || r.TokenType != JsonToken.StartObject) throw new JsonSerializationException("message is not a JSON object");

            var envelope = new ServerEnvelope();
            string type = null, message = null;
            WorldStatus status = null;
            TerrainGrid terrain = null;
            HistoryEvent historyEvent = null;
            List<EntityRecord> entities = null;
            var frame = new FrameMessage();

            // The message's fields sit beside the envelope's, and no two message types use one name
            // for different things, so they can be read before the type is known.
            while (Tokens.Property(r, out var name))
            {
                if (r.TokenType == JsonToken.Null) continue;
                switch (name)
                {
                    case "v":
                        envelope.V = (int)Tokens.Long(r);
                        // The host writes it first; nothing after it can be trusted in another version.
                        if (envelope.V != ProtocolInfo.PROTOCOL_VERSION) return envelope;
                        break;
                    case "world_id": envelope.WorldId = r.Value as string; break;
                    case "seq": envelope.Seq = Tokens.Long(r); break;
                    case "type": type = r.Value as string; break;
                    case "status": status = _serializer.Deserialize<WorldStatus>(r); break;
                    case "terrain": terrain = _serializer.Deserialize<TerrainGrid>(r); break;
                    case "entities": entities = _serializer.Deserialize<List<EntityRecord>>(r); break;
                    case "tick": frame.Tick = Tokens.Long(r); break;
                    case "movers": frame.Movers = BulkReaders.Movers(r); break;
                    case "resources": frame.Resources = BulkReaders.Levels(r); break;
                    case "spawned": frame.Spawned = _serializer.Deserialize<List<EntityRecord>>(r); break;
                    case "despawned": frame.Despawned = _serializer.Deserialize<List<long>>(r); break;
                    case "full": frame.Full = _serializer.Deserialize<bool>(r); break;
                    case "event": historyEvent = _serializer.Deserialize<HistoryEvent>(r); break;
                    case "message": message = r.Value as string; r.Skip(); break;
                    default: r.Skip(); break;
                }
            }
            if (r.TokenType != JsonToken.EndObject) throw new JsonSerializationException("message ends early");

            switch (type)
            {
                case "snapshot" when status != null && terrain != null && entities != null:
                    envelope.Message = new SnapshotMessage { Status = status, Terrain = terrain, Entities = entities };
                    break;
                case "frame": envelope.Message = frame; break;
                case "status" when status != null: envelope.Message = new StatusMessage { Status = status }; break;
                case "event" when historyEvent != null: envelope.Message = new EventMessage { Event = historyEvent }; break;
                case "error": envelope.Message = new ErrorMessage { Message = message }; break;
                case "snapshot":
                case "status":
                case "event":
                    throw new JsonSerializationException($"incomplete {type} message");
                default: envelope.Message = new UnknownMessage { Type = type }; break;
            }
            return envelope;
        }
    }
}
