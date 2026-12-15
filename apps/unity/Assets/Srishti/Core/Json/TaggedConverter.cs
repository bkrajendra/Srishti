using System;
using System.Collections.Generic;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;

namespace Srishti.Core.Json
{
    /// <summary>Reads a union whose variant is named by one of its own fields (serde's internally tagged enums).</summary>
    public abstract class TaggedConverter<TBase> : JsonConverter where TBase : class
    {
        readonly string _tag;
        readonly IReadOnlyDictionary<string, Func<TBase>> _variants;
        readonly Func<JObject, TBase> _unknown;

        protected TaggedConverter(string tag, IReadOnlyDictionary<string, Func<TBase>> variants, Func<JObject, TBase> unknown)
        {
            _tag = tag;
            _variants = variants;
            _unknown = unknown;
        }

        // Variants hold their own tag, so the default writer already produces the right JSON.
        public override bool CanWrite => false;

        public override bool CanConvert(Type type) => typeof(TBase).IsAssignableFrom(type);

        public override object ReadJson(JsonReader reader, Type type, object existing, JsonSerializer serializer)
        {
            if (reader.TokenType == JsonToken.Null) return null;
            var json = JObject.Load(reader);
            var value = json[_tag]?.Type == JTokenType.String && _variants.TryGetValue((string)json[_tag], out var create)
                ? create()
                : _unknown(json);
            // An unknown variant still gets the fields every variant shares, such as an event's seq and tick.
            using var fields = json.CreateReader();
            serializer.Populate(fields, value);
            return value;
        }

        public override void WriteJson(JsonWriter writer, object value, JsonSerializer serializer) =>
            throw new NotSupportedException();
    }
}
