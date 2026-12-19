using System;
using System.Collections.Generic;
using System.Globalization;
using Newtonsoft.Json;
using Srishti.Core.Protocol;

namespace Srishti.Core.Json
{
    // Hand-written readers for the lists that dominate the stream (tens of thousands of tiles,
    // over a thousand movers a frame), so they are read without reflection.

    static class Tokens
    {
        public static long Long(JsonReader r) => Convert.ToInt64(r.Value, CultureInfo.InvariantCulture);

        public static float Float(JsonReader r) => Convert.ToSingle(r.Value, CultureInfo.InvariantCulture);

        /// <summary>Moves into the next property of the current object and on to its value; false at the end.</summary>
        public static bool Property(JsonReader r, out string name)
        {
            name = null;
            if (!r.Read() || r.TokenType != JsonToken.PropertyName) return false;
            name = (string)r.Value;
            if (!r.Read()) throw new JsonSerializationException("unexpected end of JSON");
            return true;
        }

        /// <summary>Moves to the next array item; false at the end of the array.</summary>
        public static bool Item(JsonReader r)
        {
            if (!r.Read()) throw new JsonSerializationException("unexpected end of JSON");
            return r.TokenType != JsonToken.EndArray;
        }
    }

    static class BulkReaders
    {
        public static List<MoverDto> Movers(JsonReader r)
        {
            var list = new List<MoverDto>();
            while (Tokens.Item(r)) list.Add(Mover(r));
            return list;
        }

        static MoverDto Mover(JsonReader r)
        {
            var m = new MoverDto();
            while (Tokens.Property(r, out var name))
            {
                if (r.TokenType == JsonToken.Null) continue;
                switch (name)
                {
                    case "id": m.Id = Tokens.Long(r); break;
                    case "x": m.X = Tokens.Float(r); break;
                    case "y": m.Y = Tokens.Float(r); break;
                    case "tx": m.Tx = Tokens.Float(r); break;
                    case "ty": m.Ty = Tokens.Float(r); break;
                    case "a": m.A = (ActivityKind)SnakeCaseEnumConverter.Parse(typeof(ActivityKind), r.Value as string); break;
                    case "h": m.H = (ResourceKind)SnakeCaseEnumConverter.Parse(typeof(ResourceKind), r.Value as string); break;
                    case "t": m.T = (ResourceKind)SnakeCaseEnumConverter.Parse(typeof(ResourceKind), r.Value as string); break;
                    default: r.Skip(); break;
                }
            }
            return m;
        }

        /// <summary>Reads a list of <c>[id, quantity]</c> pairs.</summary>
        public static List<ResourceLevel> Levels(JsonReader r)
        {
            var list = new List<ResourceLevel>();
            while (Tokens.Item(r))
            {
                var level = new ResourceLevel();
                for (var i = 0; Tokens.Item(r); i++)
                {
                    if (i == 0) level.Id = Tokens.Long(r);
                    else if (i == 1) level.Quantity = Tokens.Float(r);
                    else r.Skip();
                }
                list.Add(level);
            }
            return list;
        }
    }

    public sealed class TerrainGridConverter : JsonConverter<TerrainGrid>
    {
        public override bool CanWrite => false;

        public override TerrainGrid ReadJson(JsonReader reader, Type type, TerrainGrid existing, bool hasExisting, JsonSerializer serializer)
        {
            if (reader.TokenType == JsonToken.Null) return null;
            var grid = new TerrainGrid();
            var tiles = new List<TerrainKind>();
            var elevation = new List<float>();
            while (Tokens.Property(reader, out var name))
            {
                switch (name)
                {
                    case "width": grid.Width = (int)Tokens.Long(reader); break;
                    case "height": grid.Height = (int)Tokens.Long(reader); break;
                    case "tiles":
                        while (Tokens.Item(reader)) tiles.Add((TerrainKind)SnakeCaseEnumConverter.Parse(typeof(TerrainKind), reader.Value as string));
                        break;
                    case "elevation":
                        while (Tokens.Item(reader)) elevation.Add(Tokens.Float(reader));
                        break;
                    default: reader.Skip(); break;
                }
            }
            var size = grid.Width * grid.Height;
            if (tiles.Count != size || elevation.Count != size)
                throw new JsonSerializationException($"terrain is {grid.Width}x{grid.Height} but has {tiles.Count} tiles and {elevation.Count} elevations");
            grid.Tiles = tiles.ToArray();
            grid.Elevation = elevation.ToArray();
            return grid;
        }

        public override void WriteJson(JsonWriter writer, TerrainGrid value, JsonSerializer serializer) =>
            throw new NotSupportedException();
    }
}
