// The only statics here are lookup tables that never change, so Play mode has nothing to reset.
#pragma warning disable UAL0010, UAL0013

using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using Newtonsoft.Json;
using Newtonsoft.Json.Serialization;

namespace Srishti.Core.Json
{
    /// <summary>Reads enums from their snake_case names. A name this client does not know becomes <c>Unknown</c>.</summary>
    public sealed class SnakeCaseEnumConverter : JsonConverter
    {
        sealed class Names
        {
            // Boxed once, so reading a value allocates nothing.
            public readonly Dictionary<string, object> ByName = new();
            public readonly Dictionary<object, string> ByValue = new();
            public object Unknown;
        }

        static readonly SnakeCaseNamingStrategy Snake = new();
        static readonly ConcurrentDictionary<Type, Names> Cache = new();

        public override bool CanConvert(Type type) => (Nullable.GetUnderlyingType(type) ?? type).IsEnum;

        public override object ReadJson(JsonReader reader, Type type, object existing, JsonSerializer serializer)
        {
            var inner = Nullable.GetUnderlyingType(type);
            if (reader.TokenType == JsonToken.Null && inner != null) return null;
            return Parse(inner ?? type, reader.Value as string);
        }

        public override void WriteJson(JsonWriter writer, object value, JsonSerializer serializer) =>
            writer.WriteValue(For(value.GetType()).ByValue[value]);

        internal static object Parse(Type type, string name)
        {
            var names = For(type);
            return name != null && names.ByName.TryGetValue(name, out var value) ? value : names.Unknown;
        }

        static Names For(Type type) => Cache.GetOrAdd(type, t =>
        {
            var names = new Names { Unknown = Enum.Parse(t, "Unknown") };
            foreach (var value in Enum.GetValues(t))
            {
                var name = Snake.GetPropertyName(value.ToString(), false);
                names.ByName[name] = value;
                names.ByValue[value] = name;
            }
            return names;
        });
    }
}
